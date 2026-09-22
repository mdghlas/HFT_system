#!/usr/bin/env python3
"""For every position: identify the 'signal wallet' and its timing relative to the target's entry.
Signal wallet candidates: (a) the 0x1c trigger wallets W of the same trigger id; (b) the token creator; (c) any wallet from the
global set of 0x1c trigger wallets (82) trading the mint in the entry slot +/-1; (d) the largest same-window buyer.
Reports slot/txi deltas (negative = wallet's trade BEFORE the target in block order; positive = target landed BEFORE the wallet's trade).
Usage: trigger_wallet_timing.py positions.json create_slots.json token_ctx trigger_ids.json out.json"""
import json, sys, os, collections, struct

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"

def dist(xs):
    xs = sorted(x for x in xs if x is not None)
    if not xs: return {"n": 0}
    q = lambda p: xs[min(len(xs) - 1, int((len(xs) - 1) * p))]
    return {"n": len(xs), "min": xs[0], "p10": q(.1), "p25": q(.25), "p50": q(.5), "p75": q(.75), "p90": q(.9), "max": xs[-1]}

def main():
    pos = json.load(open(sys.argv[1])); cs = json.load(open(sys.argv[2])); ctx_dir = sys.argv[3]; tid_info = json.load(open(sys.argv[4])); out_path = sys.argv[5]
    tid_w = {int(k): set(v.keys()) for k, v in tid_info['x1c_trigger_wallets'].items()}
    all_w = set().union(*tid_w.values()) if tid_w else set()
    # also gather the full W set from the top_tids details
    res = {"by_kind": collections.defaultdict(list)}
    rows = []
    for m, p in pos.items():
        if not p['buys']: continue
        b0 = sorted(p['buys'], key=lambda b: (b['slot'], b['txi'] or 0))[0]
        tail = b0.get('cb_tail_hex'); tid = struct.unpack_from('<I', bytes.fromhex(tail), 0)[0] if tail and len(tail) >= 8 else None
        c = cs.get(m) or {}; creator = c.get('creator') or c.get('dev_user')
        path = os.path.join(ctx_dir, m + '.json')
        if not os.path.exists(path): continue
        cx = json.load(open(path)); es = b0['slot']; et = b0['txi'] or 0
        slot0 = cx.get('create_slot') == es
        trades = []  # (slot, txi, user, is_buy, sol)
        for t in cx['txs']:
            if t.get('err') is not None or t.get('missing'): continue
            for e in t.get('events', []):
                if 'sol_amount' in e and e.get('mint') == m and e.get('user') != TARGET:
                    trades.append((t['slot'], t.get('txi') or 0, e['user'], e['is_buy'], e['sol_amount']))
        def rel(tr):  # relative order key: (slot delta, txi delta)
            return (tr[0] - es, tr[1] - et)
        row = {"mint": m, "tid": tid, "slot0": slot0, "route": b0['route'], "opcode": b0.get('opcode'), "entry_slot": es, "entry_txi": et}
        # (a) W of same tid
        ws = tid_w.get(tid, set())
        wt = [tr for tr in trades if tr[2] in ws and abs(tr[0] - es) <= 3]
        if wt:
            first = min(wt, key=lambda tr: (tr[0], tr[1]))
            row['W_same_tid'] = {"wallet": first[2], "dslot": first[0] - es, "dtxi": first[1] - et, "is_buy": first[3], "sol": first[4], "n_trades_pm3": len(wt)}
        # (c) any known trigger wallet in entry slot +/-1
        anyw = [tr for tr in trades if tr[2] in all_w and abs(tr[0] - es) <= 1]
        if anyw:
            first = min(anyw, key=lambda tr: (tr[0], tr[1]))
            row['anyW'] = {"wallet": first[2], "dslot": first[0] - es, "dtxi": first[1] - et, "is_buy": first[3], "sol": first[4]}
        # (b) creator trades around entry
        ct = [tr for tr in trades if creator and tr[2] == creator and abs(tr[0] - es) <= 1]
        if ct:
            first = min(ct, key=lambda tr: (tr[0], tr[1]))
            row['creator'] = {"wallet": creator, "dslot": first[0] - es, "dtxi": first[1] - et, "is_buy": first[3], "sol": first[4]}
        # (d) largest buy in [es-1, es] (before or after target)
        win = [tr for tr in trades if tr[3] and es - 1 <= tr[0] <= es]
        if win:
            big = max(win, key=lambda tr: tr[4])
            row['largest_buy_window'] = {"wallet": big[2], "dslot": big[0] - es, "dtxi": big[1] - et, "sol": big[4], "before_target": (big[0] < es) or (big[0] == es and big[1] < et)}
        # (e) same-slot buys landing AFTER the target (did the target front-run a wave?)
        after = [tr for tr in trades if tr[3] and tr[0] == es and tr[1] > et]
        row['same_slot_buys_after_target'] = {"n": len(after), "sol": sum(tr[4] for tr in after), "unique": len(set(tr[2] for tr in after))}
        before = [tr for tr in trades if tr[3] and (tr[0] == es - 1 or (tr[0] == es and tr[1] < et))]
        row['window_buys_before_target'] = {"n": len(before), "sol": sum(tr[4] for tr in before), "unique": len(set(tr[2] for tr in before))}
        rows.append(row)
    out = {"n": len(rows)}
    for kind in ('W_same_tid', 'anyW', 'creator', 'largest_buy_window'):
        g = [r for r in rows if r.get(kind)]
        out[kind] = {"n_positions_with": len(g), "share": len(g) / len(rows) if rows else None,
                     "dslot_hist": dict(collections.Counter(r[kind]['dslot'] for r in g)),
                     "dtxi_same_slot": dist([r[kind]['dtxi'] for r in g if r[kind]['dslot'] == 0]),
                     "target_before_wallet_share_same_slot": (sum(1 for r in g if r[kind]['dslot'] == 0 and r[kind]['dtxi'] > 0) / max(1, sum(1 for r in g if r[kind]['dslot'] == 0))),
                     "wallet_is_buy_share": sum(1 for r in g if r[kind].get('is_buy', True)) / len(g) if g else None,
                     "by_bucket": {b: {"n": sum(1 for r in g if r['slot0'] == (b == 'SLOT0')), "dslot_hist": dict(collections.Counter(r[kind]['dslot'] for r in g if r['slot0'] == (b == 'SLOT0'))), "dtxi_same_slot": dist([r[kind]['dtxi'] for r in g if r['slot0'] == (b == 'SLOT0') and r[kind]['dslot'] == 0])} for b in ('SLOT0', 'CUTIN')}}
    out['largest_buy_window_before_target_share'] = sum(1 for r in rows if r.get('largest_buy_window') and r['largest_buy_window']['before_target']) / max(1, sum(1 for r in rows if r.get('largest_buy_window')))
    out['same_slot_buys_after_target'] = {"n": dist([r['same_slot_buys_after_target']['n'] for r in rows]), "sol": dist([r['same_slot_buys_after_target']['sol'] / 1e9 for r in rows])}
    out['window_buys_before_target'] = {"n": dist([r['window_buys_before_target']['n'] for r in rows]), "sol": dist([r['window_buys_before_target']['sol'] / 1e9 for r in rows])}
    # cut-ins without any W/creator signal: what preceded?
    cut = [r for r in rows if not r['slot0']]
    out['cutin_signal_coverage'] = {"n": len(cut), "with_W_same_tid": sum(1 for r in cut if r.get('W_same_tid')), "with_anyW": sum(1 for r in cut if r.get('anyW')), "with_creator_trade": sum(1 for r in cut if r.get('creator')),
                                    "with_none": sum(1 for r in cut if not r.get('W_same_tid') and not r.get('anyW') and not r.get('creator'))}
    s0 = [r for r in rows if r['slot0']]
    out['slot0_signal_coverage'] = {"n": len(s0), "with_creator_trade_pm1": sum(1 for r in s0 if r.get('creator')), "creator_before_target": sum(1 for r in s0 if r.get('creator') and (r['creator']['dslot'] < 0 or (r['creator']['dslot'] == 0 and r['creator']['dtxi'] < 0))), "with_anyW": sum(1 for r in s0 if r.get('anyW'))}
    # wallets most often trading in the entry slot BEFORE the target across cut-ins (candidate followed wallets)
    cnt = collections.Counter()
    for r in cut:
        lb = r.get('largest_buy_window')
        if lb and lb['before_target']: cnt[lb['wallet']] += 1
    out['cutin_largest_prior_buyer_top'] = cnt.most_common(30)
    out['cutin_largest_prior_buyer_concentration'] = {"distinct": len(cnt), "top10_share": sum(c for _, c in cnt.most_common(10)) / max(1, sum(cnt.values())), "top50_share": sum(c for _, c in cnt.most_common(50)) / max(1, sum(cnt.values()))}
    out['rows_sample'] = rows[:5]
    json.dump(out, open(out_path, 'w'), indent=1)
    print(json.dumps({k: v for k, v in out.items() if k != 'rows_sample'}, indent=1)[:9000])

main()
