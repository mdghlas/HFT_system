#!/usr/bin/env python3
"""Position-level analysis: PnL, hold time, chunking, exit patterns.
Usage: analyze_positions.py positions.json out.json [token_ctx_dir]
If token_ctx_dir is given, adds creation slot (slot-0 classification) from the oldest signature / create tx."""
import json, sys, os, collections, statistics, struct

def u64(h, o):
    return struct.unpack_from('<Q', bytes.fromhex(h), o)[0]

def pct(xs, p):
    if not xs:
        return None
    xs = sorted(xs)
    k = (len(xs) - 1) * p
    f = int(k); c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

def main():
    pos = json.load(open(sys.argv[1]))
    ctx_dir = sys.argv[3] if len(sys.argv) > 3 else None
    rows = []
    for m, p in pos.items():
        if not p['buys']:
            continue
        buys = sorted(p['buys'], key=lambda b: b['slot'])
        sells = sorted(p['sells'], key=lambda s: s['slot'])
        sol_in = -sum(b['sol_delta'] for b in buys if b['sol_delta'] is not None)  # lamports out of wallet incl fees/tips/rent
        sol_out = sum(s['sol_delta'] for s in sells if s['sol_delta'] is not None)
        tok_in = sum(b['tok_delta'] for b in buys)
        tok_out = -sum(s['tok_delta'] for s in sells)
        # quote from events (gross)
        gross_in = sum((b['event'] or {}).get('sol_amount') or (b['event'] or {}).get('quote_amount_in') or (b['event'] or {}).get('user_quote_amount_in') or 0 for b in buys)
        gross_out = sum((s['event'] or {}).get('sol_amount') or (s['event'] or {}).get('quote_amount_out') or (s['event'] or {}).get('user_quote_amount_out') or 0 for s in sells)
        entry_slot = buys[0]['slot']
        exit_slot = sells[-1]['slot'] if sells else None
        hold = (exit_slot - entry_slot) if exit_slot else None
        # chunk fractions (of tokens held at the time)
        fr = []
        held = tok_in
        for s in sells:
            amt = -s['tok_delta']
            fr.append(round(amt / held, 4) if held else None)
            held -= amt
        keep_fields = []
        for s in sells:
            if s['opcode'] in (7, 31) and s['data_hex'] and len(s['data_hex']) >= 18:
                keep_fields.append(u64(s['data_hex'], 1))
            elif s['opcode'] == 9 and s['data_hex'] and len(s['data_hex']) >= 18:
                keep_fields.append(u64(s['data_hex'], 1))
        ev0 = buys[0]['event'] or {}
        row = {
            "mint": m, "venue": buys[0]['venue'], "route_buy": buys[0]['route'], "opcode_buy": buys[0]['opcode'], "pump_ix_buy": buys[0]['pump_ix'],
            "n_buys": len(buys), "n_sells": len(sells), "entry_slot": entry_slot, "exit_slot": exit_slot, "hold_slots": hold,
            "sell_slots_rel": [s['slot'] - entry_slot for s in sells], "sell_routes": [s['opcode'] for s in sells],
            "buy_sol_gross": gross_in, "sell_sol_gross": gross_out, "sol_in_wallet": sol_in, "sol_out_wallet": sol_out,
            "pnl_wallet": sol_out - sol_in, "pnl_gross": gross_out - gross_in,
            "tok_in": tok_in, "tok_out": tok_out, "remaining": tok_in - tok_out, "chunk_fracs": fr, "keep_fields": keep_fields,
            "entry_vsol": ev0.get('virtual_sol_reserves'), "entry_rsol": ev0.get('real_sol_reserves'), "entry_sol_amount": ev0.get('sol_amount'),
            "pre_entry_real_sol": (ev0.get('real_sol_reserves') - ev0.get('sol_amount')) if ev0.get('real_sol_reserves') is not None and ev0.get('sol_amount') is not None else None,
            "buy_fee": buys[0]['fee'], "buy_cu_price": buys[0]['cu_price'], "buy_cu_limit": buys[0]['cu_limit'], "buy_tips": buys[0]['tips'],
            "buy_nonce": buys[0]['nonce'], "buy_lighthouse": buys[0]['lighthouse'],
            "failed_buy_attempts": p['failed_buy_attempts'], "failed_sell_attempts": p['failed_sell_attempts'],
            "quote_mint": p.get('quote_mint'),
        }
        if ctx_dir:
            cp = os.path.join(ctx_dir, m + '.json')
            if os.path.exists(cp):
                c = json.load(open(cp))
                cr = [t for t in c['txs'] if t.get('create')]
                row['create_slot'] = cr[0]['slot'] if cr else None
                row['oldest_seen_slot'] = (c.get('oldest_seen') or {}).get('slot')
                row['history_exhausted'] = c.get('history_exhausted')
                row['ctx_n'] = c['n_sigs']
        rows.append(row)
    rows.sort(key=lambda r: r['entry_slot'])
    out = {"n_positions": len(rows)}
    closed = [r for r in rows if r['n_sells'] > 0 and r['remaining'] <= 0]
    out['closed'] = len(closed)
    out['open_or_partial'] = len(rows) - len(closed)
    out['pnl_wallet_total_lamports'] = sum(r['pnl_wallet'] for r in rows)
    out['pnl_gross_total_lamports'] = sum(r['pnl_gross'] for r in rows)
    out['win_rate_closed'] = sum(1 for r in closed if r['pnl_wallet'] > 0) / len(closed) if closed else None
    out['hold_slots'] = {"p10": pct([r['hold_slots'] for r in closed], .1), "p50": pct([r['hold_slots'] for r in closed], .5), "p90": pct([r['hold_slots'] for r in closed], .9), "max": max((r['hold_slots'] for r in closed), default=None)}
    out['n_sells_hist'] = dict(collections.Counter(r['n_sells'] for r in rows))
    out['buy_size_hist'] = dict(collections.Counter(r['entry_sol_amount'] for r in rows).most_common(15))
    out['pre_entry_real_sol_hist'] = dict(collections.Counter((r['pre_entry_real_sol'] // 100000000) / 10 if r['pre_entry_real_sol'] is not None else None for r in rows).most_common(25))
    out['venue_route'] = dict(collections.Counter((r['venue'], r['route_buy'], r['pump_ix_buy'], r['opcode_buy']) for r in rows).items())
    out['venue_route'] = {"|".join(map(str, k)): v for k, v in out['venue_route'].items()}
    out['chunk_pattern_top'] = collections.Counter(tuple(r['chunk_fracs']) for r in closed).most_common(30)
    out['first_chunk_frac_hist'] = dict(collections.Counter(round(r['chunk_fracs'][0], 2) for r in closed if r['chunk_fracs']).most_common(20))
    out['same_slot_exit'] = sum(1 for r in closed if r['hold_slots'] == 0)
    out['pnl_by_nsells'] = {k: {"n": len(v), "pnl": sum(v), "win": sum(1 for x in v if x > 0) / len(v)} for k, v in collections.defaultdict(list, {}).items()}
    byn = collections.defaultdict(list)
    for r in closed:
        byn[r['n_sells']].append(r['pnl_wallet'])
    out['pnl_by_nsells'] = {k: {"n": len(v), "pnl": sum(v), "win": sum(1 for x in v if x > 0) / len(v)} for k, v in sorted(byn.items())}
    json.dump({"summary": out, "positions": rows}, open(sys.argv[2], 'w'), indent=1)
    print(json.dumps(out, indent=1)[:8000])

main()
