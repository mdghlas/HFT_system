#!/usr/bin/env python3
"""Where would a REVERTED buy copy have filled?  A copy that reverted 6042 still landed in the block, so the frames
name its slot and index.  For every buy intent of a run: our copy's (slot, txi) from the recorded LaserStream frames
(by signature), the trigger's (slot, txi), and the coin's OTHER buyers between the two (TradeEvents in the frames),
split into the lead's SIDE WALLETS (rule S1: same compute-budget configuration as the lead) and STRANGERS.
A send behind side wallets only is the study's position 1 (its `p1` arm is "behind the trigger and its own side
wallets"); a send behind a stranger is not.  Usage: reverted_position.py <run_out_dir>
"""
import sys, os, glob, gzip, struct, json, collections
sys.path.insert(0, os.path.dirname(__file__))
from buyers_ahead_fees import fields, sub, decode_update, budget, b58
from preconf_ab import trade_events

def main():
    run = sys.argv[1]
    dec = {}
    for f in glob.glob(os.path.join(run, 'decisions_*.jsonl')):
        for l in open(f):
            try:
                r = json.loads(l)
            except json.JSONDecodeError:
                continue
            if r.get('ev') == 'decision' and r.get('intent_id') is not None:
                dec[r['intent_id']] = r
    copies = {}   # sig -> intent
    for f in glob.glob(os.path.join(run, 'intents_*.jsonl')):
        for l in open(f):
            try:
                r = json.loads(l)
            except json.JSONDecodeError:
                continue
            if r.get('template') == 'buy':
                for c in r.get('copies', []):
                    copies[c['sig']] = r['intent_id']
    outcome = collections.defaultdict(list)
    for f in glob.glob(os.path.join(run, 'live_*.jsonl')):
        for l in open(f):
            r = json.loads(l)
            if r.get('event') in ('buy_landed', 'copy_failed') and r.get('kind', 'buy') == 'buy':
                outcome[r['intent_id']].append(r)
    trig_sigs = {d['sig']: iid for iid, d in dec.items()}
    want_slots = {d['slot'] for d in dec.values()} | {d['slot'] + 1 for d in dec.values()}
    seen = {}          # sig -> (slot, txi, keys, ixs, v1)
    buys = collections.defaultdict(list)   # (slot, mint) -> [(txi, user, sig)]
    for fpath in sorted(glob.glob(os.path.join(run, 'frames', 'laser_*.hftf*'))):
        opener = gzip.open if fpath.endswith('.gz') else open
        with opener(fpath, 'rb') as fh:
            if fh.read(7)[:4] != b'HFTF':
                continue
            while True:
                raw = fh.read(4)
                if len(raw) < 4:
                    break
                (ln,) = struct.unpack('<I', raw)
                body = fh.read(ln)
                if len(body) < ln:
                    break
                if body[0] != 3:
                    continue
                d = decode_update(body[25:])
                if not d:
                    continue
                slot, txi, sig, keys, ixs, v1 = d
                if slot not in want_slots:
                    continue
                if sig not in seen:
                    seen[sig] = (slot, txi, keys, ixs, v1)
                    for mint, is_buy, user in trade_events(body[25:]):
                        if is_buy:
                            buys[(slot, mint)].append((txi if txi is not None else -1, user, sig))
    def fee_key(sig):
        s = seen.get(sig)
        if not s:
            return None
        slot, txi, keys, ixs, v1 = s
        limit, price = budget(keys, ixs)
        if v1 and v1.get('priority_fee') is not None:
            lim = v1.get('compute_unit_limit') or limit or 200_000
            return (int(v1['priority_fee'] * 1e6 / lim), True)
        return (price, False)
    print('intent feed   lane class result      our(slot,txi)  trig txi  side  strangers  first stranger')
    summary = collections.Counter()
    for iid, d in sorted(dec.items()):
        ours = [(s, seen[s]) for s in copies if copies[s] == iid and s in seen]
        res = 'FILL' if any(o.get('event') == 'buy_landed' for o in outcome.get(iid, [])) else (','.join(o.get('code', '') for o in outcome.get(iid, [])) or 'unlanded')
        if not ours:
            print('%6d %-8s %-4s %-7s %-10s  not in the frames' % (iid, d.get('first_seen'), d.get('lane'), d.get('class'), res))
            summary[(d.get('first_seen'), 'not landed')] += 1
            continue
        s, (oslot, otxi, keys, ixs, v1) = ours[0]
        # the trigger's block index: a preconf-sighted trigger carries index 0 (no index before block assembly),
        # so the LaserStream copy of the same signature gives the real one
        tslot, ttxi = d['slot'], d.get('lead_txi', 0)
        if d['sig'] in seen and seen[d['sig']][1] is not None:
            ttxi = seen[d['sig']][1]
        lead_key = fee_key(d['sig'])
        between = []
        for (bs, mint), lst in buys.items():
            if mint != d['mint']:
                continue
            for (txi, user, sig) in lst:
                if user == d['lead'] or sig == s or sig == d['sig']:
                    continue
                if (bs == tslot and txi > ttxi and (oslot != tslot or txi < otxi)) or (bs == oslot and bs != tslot and txi < otxi):
                    between.append((bs, txi, user, sig))
        between.sort()
        # a lead without a known priority fee has no usable signature: nobody is tagged side (2026-09-22: the
        # target wallet and a lead, both without a priority fee, compared equal and he was counted as her side wallet)
        side = [b for b in between if lead_key and lead_key[0] is not None and fee_key(b[3]) == lead_key]
        strangers = [b for b in between if b not in side]
        cls = 'no one' if not between else ('side only' if not strangers else 'stranger')
        summary[(d.get('first_seen'), cls)] += 1
        first_str = '-' if not strangers else '%d/%d' % (strangers[0][0] - tslot, strangers[0][1])
        print('%6d %-8s %-4s %-7s %-10s  %d,%-5s %8d  %4d %9d  %s' % (iid, d.get('first_seen'), d.get('lane'), d.get('class'), res, oslot - tslot, otxi, ttxi, len(side), len(strangers), first_str))
    print()
    print('sends by the feed that sighted the trigger and who was between the lead and our copy:')
    for k, v in sorted(summary.items(), key=lambda kv: str(kv[0])):
        print('  %-8s %-11s %d' % (k[0], k[1], v))

if __name__ == '__main__':
    main()
