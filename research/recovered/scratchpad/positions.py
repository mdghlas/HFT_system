#!/usr/bin/env python3
"""Build the position ledger from norm.jsonl.
Outputs positions.json: per mint -> buys, sells (successful only), plus attempt stats (failed copies).
Usage: positions.py norm.jsonl positions.json"""
import json, sys, collections, struct

def u64(h, o):
    return struct.unpack_from('<Q', bytes.fromhex(h), o)[0]

def main():
    src, dst = sys.argv[1], sys.argv[2]
    recs = [json.loads(l) for l in open(src)]
    recs.sort(key=lambda r: (r['slot'], r['sig']))
    by_mint = collections.defaultdict(lambda: {"buys": [], "sells": [], "failed_buy_attempts": 0, "failed_sell_attempts": 0, "buy_attempt_slots": set(), "sell_attempt_slots": set(), "venues": set(), "bonding_curve": None, "pool": None, "quote_mint": None})
    for r in recs:
        m = r.get('mint')
        if not m:
            continue
        p = by_mint[m]
        if r.get('bonding_curve'):
            p['bonding_curve'] = r['bonding_curve']
        if r.get('pool'):
            p['pool'] = r['pool']
        if r.get('quote_mint'):
            p['quote_mint'] = r['quote_mint']
        if r.get('venue'):
            p['venues'].add(r['venue'])
        side = r.get('side')
        ok = r['err'] is None
        ev = r.get('trade_event') or r.get('amm_event')
        tokd = r.get('tok_delta', {}).get(m, 0)
        entry = {
            "sig": r['sig'], "slot": r['slot'], "blockTime": r['blockTime'], "route": r['route'], "pump_ix": r.get('pump_ix'), "venue": r.get('venue'),
            "opcode": (r['custom'] or {}).get('opcode'), "data_hex": (r['custom'] or {}).get('data_hex'),
            "direct_args": {k: v for k, v in (r['direct'] or {}).items() if k in ('spendable_sol_in', 'min_tokens_out', 'amount', 'max_sol_cost', 'min_sol_output', 'spendable_quote_in', 'min_base_amount_out')},
            "inner_args": [{k: v for k, v in t.items() if k in ('ix', 'prog', 'spendable_sol_in', 'min_tokens_out', 'amount', 'max_sol_cost', 'min_sol_output', 'spendable_quote_in', 'min_base_amount_out')} for t in r.get('inner_trades', [])],
            "event": ev, "tok_delta": tokd, "sol_delta": r.get('sol_delta'), "fee": r['fee'], "cu": r['cu'], "cu_limit": r.get('cu_limit'), "cu_price": r.get('cu_price'),
            "tips": r.get('tips'), "nonce": r.get('nonce'), "lighthouse": None, "seeded": r.get('seeded'), "shape": r['shape'],
            "n_top": len(r['top']),
        }
        for t in r['top']:
            if t['program'].startswith('L2TE') and t['data_len'] >= 12:
                entry['lighthouse'] = u64(t['data_hex'], 3)
        if side == 'BUY':
            if ok:
                p['buys'].append(entry)
            else:
                p['failed_buy_attempts'] += 1
                p['buy_attempt_slots'].add(r['slot'])
        elif side == 'SELL':
            if ok:
                p['sells'].append(entry)
            else:
                p['failed_sell_attempts'] += 1
                p['sell_attempt_slots'].add(r['slot'])
    out = {}
    for m, p in by_mint.items():
        p['venues'] = sorted(p['venues'])
        p['buy_attempt_slots'] = sorted(p['buy_attempt_slots'])
        p['sell_attempt_slots'] = sorted(p['sell_attempt_slots'])
        if p['buys'] or p['sells']:
            out[m] = p
    json.dump(out, open(dst, 'w'))
    n_pos = sum(1 for p in out.values() if p['buys'])
    print(f"mints with any successful trade: {len(out)}; with successful buys: {n_pos}; sells-only: {len(out)-n_pos}", file=sys.stderr)
    print("buys per mint:", collections.Counter(min(len(p['buys']), 6) for p in out.values() if p['buys']).most_common(), file=sys.stderr)
    print("sells per mint:", collections.Counter(min(len(p['sells']), 8) for p in out.values() if p['buys']).most_common(), file=sys.stderr)

main()
