#!/usr/bin/env python3
"""Position ledger from norm_slim.jsonl (streaming), TARGET-paid txs only.
Output positions.json: mint -> {buys[], sells[] (successful), failed attempt counts, bonding_curve, pool, quote_mint, venues}
Usage: positions2.py norm_slim.jsonl positions.json"""
import json, sys, collections, struct

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"

def u64(h, o):
    return struct.unpack_from('<Q', bytes.fromhex(h), o)[0]

def main():
    src, dst = sys.argv[1], sys.argv[2]
    by_mint = collections.defaultdict(lambda: {"buys": [], "sells": [], "failed_buy_attempts": 0, "failed_sell_attempts": 0, "buy_attempt_slots": set(), "sell_attempt_slots": set(), "venues": set(), "bonding_curve": None, "pool": None, "quote_mint": None, "failed_buy_errs": collections.Counter(), "failed_sell_errs": collections.Counter()})
    n = 0
    for line in open(src):
        r = json.loads(line)
        if r['fee_payer'] != TARGET:
            continue
        m = r.get('mint')
        if not m and r.get('custom') and r['custom'].get('opcode') in (7, 9, 31):
            m = r['custom'].get('mint_acct2')
        if not m:
            continue
        p = by_mint[m]
        for k in ('bonding_curve', 'pool', 'quote_mint'):
            if r.get(k):
                p[k] = r[k]
        if r.get('venue'):
            p['venues'].add(r['venue'])
        side = r.get('side')
        if not side and r.get('custom'):
            op = r['custom'].get('opcode')
            side = 'SELL' if op in (7, 9, 31) else 'BUY' if op in (14, 28, 30, 34) else None
        ok = r['err'] is None
        ev = r.get('trade_event') or r.get('amm_event')
        tokd = (r.get('tok_delta') or {}).get(m, 0)
        entry = {
            "sig": r['sig'], "slot": r['slot'], "txi": r.get('txi'), "blockTime": r['blockTime'], "route": r['route'], "pump_ix": r.get('pump_ix'), "venue": r.get('venue'),
            "opcode": (r['custom'] or {}).get('opcode'), "data_hex": (r['custom'] or {}).get('data_hex'), "custom_prog": r.get('custom_prog'),
            "direct_args": {k: v for k, v in (r['direct'] or {}).items() if k in ('spendable_sol_in', 'min_tokens_out', 'amount', 'max_sol_cost', 'min_sol_output', 'spendable_quote_in', 'min_base_amount_out', 'track_volume')},
            "inner_args": [{k: v for k, v in t.items() if k in ('ix', 'prog', 'spendable_sol_in', 'min_tokens_out', 'amount', 'max_sol_cost', 'min_sol_output', 'spendable_quote_in', 'min_base_amount_out', 'track_volume')} for t in r.get('inner_trades', [])],
            "event": ev, "tok_delta": tokd, "sol_delta": r.get('sol_delta'), "fee": r['fee'], "cu": r['cu'], "cu_limit": r.get('cu_limit'), "cu_price": r.get('cu_price'),
            "tips": r.get('tips'), "nonce": r.get('nonce'), "lighthouse": r.get('lighthouse'), "seeded": r.get('seeded'), "shape": r['shape'], "cb_tail_hex": r.get('cb_tail_hex'),
            "close_account": r.get('close_account'), "custom_inner_token": r.get('custom_inner_token'), "n_top": len(r['top']), "err": r['err'],
        }
        if side == 'BUY':
            if ok:
                p['buys'].append(entry)
            else:
                p['failed_buy_attempts'] += 1
                p['buy_attempt_slots'].add(r['slot'])
                p['failed_buy_errs'][json.dumps(r['err'])] += 1
        elif side == 'SELL':
            if ok:
                p['sells'].append(entry)
            else:
                p['failed_sell_attempts'] += 1
                p['sell_attempt_slots'].add(r['slot'])
                p['failed_sell_errs'][json.dumps(r['err'])] += 1
        n += 1
    out = {}
    for m, p in by_mint.items():
        p['venues'] = sorted(p['venues'])
        p['buy_attempt_slots'] = sorted(p['buy_attempt_slots'])
        p['sell_attempt_slots'] = sorted(p['sell_attempt_slots'])
        p['failed_buy_errs'] = dict(p['failed_buy_errs'].most_common(6))
        p['failed_sell_errs'] = dict(p['failed_sell_errs'].most_common(6))
        p['buys'].sort(key=lambda e: (e['slot'], e['txi'] or 0))
        p['sells'].sort(key=lambda e: (e['slot'], e['txi'] or 0))
        if p['buys'] or p['sells']:
            out[m] = p
    json.dump(out, open(dst, 'w'))
    n_pos = sum(1 for p in out.values() if p['buys'])
    print(f"target trade txs {n}; mints with any successful trade: {len(out)}; with successful buys: {n_pos}; sells-only: {len(out)-n_pos}", file=sys.stderr)
    print("buys per mint:", collections.Counter(min(len(p['buys']), 6) for p in out.values() if p['buys']).most_common(), file=sys.stderr)
    print("sells per mint:", collections.Counter(min(len(p['sells']), 8) for p in out.values() if p['buys']).most_common(), file=sys.stderr)

main()
