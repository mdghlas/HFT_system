#!/usr/bin/env python3
"""The pre-confirmation A/B window (2026-09-22, the user's instruction): can a copy sent on the pre-confirmation
sighting of a listed wallet's buy be in front of the crowd that lands behind that buy in its slot?

Inputs: a shadow run directory with `frames/` (kind 2 = preconf frames: version u8 | slot u64 | tx_index u64 |
status u8 | wire tx; kind 3 = LaserStream SubscribeUpdate prost bytes, with meta.inner_instructions) and the run's
`triggers_*.jsonl` (the detector's own rows: ev trigger, stream, sig, slot, side, lane, mint, lead).

Measures, per DISTINCT trigger signature (first copy per feed wins; later duplicates dropped):
  A. lead: LaserStream arrival − first preconf arrival (ms), by preconf status byte (Helius = with status, BAM = without);
  B. coverage: share of listed-wallet pump BUY triggers first seen on preconf, and seen on preconf at all;
  C. the crowd: for each trigger, the coin's OTHER buyers in the SAME slot with a higher block index (from the
     LaserStream TradeEvents), when they were first seen (preconf or LaserStream) relative to the trigger's first
     preconf sighting; a contender first seen more than SEND_MS after our sighting is one a copy sent at sighting +
     SEND_MS could have been in front of (its own arrival at the leader was later than ours would have been —
     an arrival proxy, not a guarantee: the leader's queue decides);
  D. the block-index view: the trigger's tx_index from the preconf frame vs the contenders' indices.
Usage: preconf_ab.py <run_out_dir> [--send-ms 10]
"""
import sys, os, glob, gzip, struct, json, collections
sys.path.insert(0, os.path.dirname(__file__))
from buyers_ahead_fees import records, fields, sub, decode_update, b58, varint

PUMP = '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P'
EVENT_TAG = bytes([0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d])
TRADE = bytes([0xbd, 0xdb, 0x7f, 0xd3, 0x4e, 0xe6, 0x61, 0xee])

def trade_events(payload):
    """(mint, is_buy, user) for every TradeEvent CPI in a LaserStream update's meta."""
    tx_upd = sub(payload, 4)
    if not tx_upd:
        return []
    info = sub(tx_upd[0], 1)
    if not info:
        return []
    meta = sub(info[0], 4)
    if not meta:
        return []
    out = []
    for inner in sub(meta[0], 5):
        for ix in sub(inner, 2):
            data = next((v for f, wt, v in fields(ix) if f == 3 and wt == 2), b'')
            if len(data) >= 97 and data[:8] == EVENT_TAG and data[8:16] == TRADE:
                out.append((b58(data[16:48]), data[64] == 1, b58(data[65:97])))
    return out

def preconf_frame(payload):
    if len(payload) < 18:
        return None
    slot = struct.unpack('<Q', payload[1:9])[0]
    txi = struct.unpack('<Q', payload[9:17])[0]
    status = payload[17]
    tx = payload[18:]
    nsig, i = varint(tx, 0)
    sig = b58(tx[i:i + 64])
    return slot, txi, status, sig

def main():
    run = sys.argv[1]
    send_ms = float(sys.argv[sys.argv.index('--send-ms') + 1]) if '--send-ms' in sys.argv else 10.0
    # 1. the detector's triggers: sig → first arrival per feed, and the trigger's coin/lead/side/slot
    trig = {}
    for path in sorted(glob.glob(os.path.join(run, 'triggers_*.jsonl'))):
        for line in open(path):
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                continue
            if r.get('ev') not in ('trigger', 'duplicate_feed') or not r.get('sig'):  # duplicate_feed = the second feed's copy (bot, 2026-09-30)
                continue
            t = trig.setdefault(r['sig'], {'slot': r.get('slot'), 'mint': r.get('mint'), 'lead': r.get('lead'), 'side': r.get('side'), 'lane': r.get('lane'), 'first': {}})
            st = r.get('stream') or r.get('first_seen')
            ts = r.get('recv_unix_ns', 0)
            if st and (st not in t['first'] or ts < t['first'][st]):
                t['first'][st] = ts
    # 2. the frames: preconf first arrival + tx_index + status per sig; LaserStream first arrival, index and TradeEvents per sig
    pre = {}      # sig -> (recv, slot, txi, status)
    las = {}      # sig -> (recv, slot, txi)
    buyers = collections.defaultdict(list)   # (slot, mint) -> [(txi, user, sig)] buys
    seen_any = {}  # sig -> earliest arrival on any feed
    for fpath in sorted(glob.glob(os.path.join(run, 'frames', '*.hftf*'))):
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
                kind = body[0]
                recv = struct.unpack('<Q', body[1:9])[0]
                payload = body[25:]
                if kind == 2:
                    p = preconf_frame(payload)
                    if not p:
                        continue
                    slot, txi, status, sig = p
                    if sig not in pre:
                        pre[sig] = (recv, slot, txi, status)
                    seen_any[sig] = min(seen_any.get(sig, recv), recv)
                elif kind == 3:
                    d = decode_update(payload)
                    if not d:
                        continue
                    slot, txi, sig, keys, ixs, v1 = d
                    if sig not in las:
                        las[sig] = (recv, slot, txi)
                        for mint, is_buy, user in trade_events(payload):
                            if is_buy:
                                buyers[(slot, mint)].append((txi if txi is not None else -1, user, sig))
                    seen_any[sig] = min(seen_any.get(sig, recv), recv)
    # A. lead by status
    lead_by_status = collections.defaultdict(list)
    for sig, (rp, s, txi, status) in pre.items():
        if sig in las:
            lead_by_status[status].append((las[sig][0] - rp) / 1e6)
    print(f'preconf frames (distinct sigs) {len(pre)}, laser sigs {len(las)}, both {sum(1 for s in pre if s in las)}')
    for status, v in sorted(lead_by_status.items()):
        v.sort()
        print(f'  A. status {status}: n {len(v)}, laser − preconf ms p10 {v[len(v)//10]:.0f} p50 {v[len(v)//2]:.0f} p90 {v[int(len(v)*0.9)]:.0f} (negative = laser first)')
    # B. coverage on listed-wallet BUY triggers
    buys_trig = {s: t for s, t in trig.items() if str(t.get('side')).lower() == 'buy'}
    n = len(buys_trig)
    on_pre = sum(1 for s in buys_trig if s in pre)
    pre_first = sum(1 for s in buys_trig if s in pre and (s not in las or pre[s][0] <= las[s][0]))
    print(f'  B. listed-wallet BUY triggers {n}: on preconf {on_pre} ({on_pre / n * 100 if n else 0:.0f}%), preconf FIRST {pre_first} ({pre_first / n * 100 if n else 0:.0f}%)')
    by_lane = collections.Counter(t['lane'] for t in buys_trig.values())
    by_lane_pre = collections.Counter(t['lane'] for s, t in buys_trig.items() if s in pre)
    print('     by lane: ' + ', '.join(f"{l}: {by_lane_pre[l]}/{by_lane[l]}" for l in by_lane))
    # C/D. the crowd, for triggers first seen on preconf
    beat_all = beat_some = no_contender = 0
    rows = []
    gaps = []
    for sig, t in buys_trig.items():
        if sig not in pre:
            continue
        rp, slot, txi, status = pre[sig]
        if sig in las and las[sig][0] < rp:
            continue   # laser was first: not a preconf sighting
        send_at = rp + send_ms * 1e6
        cont = [(i, u, s) for (i, u, s) in buyers.get((slot, t['mint']), []) if i > txi and u != t['lead'] and s != sig]
        if not cont:
            no_contender += 1
            rows.append((sig[:8], slot, txi, 0, 0, 0))
            continue
        later = 0
        arrivals = []
        for i, u, s in cont:
            seen = seen_any.get(s)
            if seen is None:
                continue
            arrivals.append((seen - rp) / 1e6)
            if seen > send_at:
                later += 1
        gaps.extend(arrivals)
        if later == len(cont):
            beat_all += 1
        elif later > 0:
            beat_some += 1
        rows.append((sig[:8], slot, txi, len(cont), later, min(arrivals) if arrivals else None))
    m = no_contender + beat_all + beat_some + sum(1 for r in rows if r[3] > 0 and r[4] == 0)
    print(f'  C. preconf-first BUY triggers with the crowd measured: {m}; no contender in the slot {no_contender}; '
          f'every contender first seen > {send_ms:.0f} ms after our sighting {beat_all}; some {beat_some}; none {m - no_contender - beat_all - beat_some}')
    if gaps:
        gaps.sort()
        print(f'     contender first-seen minus our preconf sighting (ms): p10 {gaps[len(gaps)//10]:.0f} p50 {gaps[len(gaps)//2]:.0f} p90 {gaps[int(len(gaps)*0.9)]:.0f} (n {len(gaps)})')
    print('  D. sig      slot       trig_txi  contenders  seen_after_send  first_contender_ms')
    for r in rows[:40]:
        print('     %s %d %8d %6d %10d  %s' % (r[0], r[1], r[2], r[3], r[4], '-' if r[5] is None else '%.0f' % r[5]))
    json.dump({'triggers': len(buys_trig), 'on_preconf': on_pre, 'preconf_first': pre_first, 'rows': rows,
               'lead_by_status': {str(k): v for k, v in lead_by_status.items()}, 'contender_gaps_ms': gaps},
              open(os.path.join(run, 'preconf_ab.json'), 'w'))

if __name__ == '__main__':
    main()
