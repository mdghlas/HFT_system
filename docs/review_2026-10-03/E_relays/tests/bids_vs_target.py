#!/usr/bin/env python3
"""Review E (2026-10-03): per-path bid of the live burst table against the target's measured landed bids.
Reads bot/engine/FINAL_MATH_ENGINE_L1.json (landing.burst, rung, cu_limit_buy). Target numbers are
research/docs/study_final/results/21_placement_levers/RESULT_target_copies.md (tables 'by contention'
and 'which relay's copy was included'), typed here with their source. Run from the repo root."""
import json, math
e = json.load(open('bot/engine/FINAL_MATH_ENGINE_L1.json'))
L = e['landing']; rung = L['priority_fee_lamports']['buy']; cu = L['cu_limit_buy']
BASE = 5000  # one signature (hot = payer = nonce authority = seed base)
his_ladder = {'0 others': 1_303_611, '1 other': 10_381_330, '2-3 others': 21_922_977, '4+ others': 47_362_731}  # cu_price p50, RESULT_target_copies.md:17-20
his_by_relay = {'node1': (43_956_154, 1_100_000), 'none': (564_379_511, 0), 'jito': (0, 103_000_000), 'helius_sender': (0, 31_240_000), 'nozomi': (587_592, 1_100_000), 'bloom': (1_384_408, 1_100_000)}  # RESULT_target_copies.md:45-50
fam = lambda v: {'quic': 'node1', 'plain': 'none', 'jito_bundle': 'jito', 'sender_max': 'helius_sender', 'sender_swqos': 'helius_sender', 'nozomi': 'nozomi', 'bloxroute': 'bloom'}[v]
rows = []
for p in L['burst']['buy']:
    prio = max(p.get('priority_floor_lamports', 0), round(rung * p['priority_multiplier']))
    cu_price = math.ceil(prio * 1_000_000 / cu) if prio else 0
    his_price, his_tip = his_by_relay[fam(p['variant'])]
    his_total = his_tip + his_price * 97_290 / 1e6  # his CU limit per RESULT_target_copies / fee rule derivation
    rows.append((p['path'], p['variant'], p['tip_lamports'], prio, cu_price, p['tip_lamports'] + prio + BASE, his_price, his_tip, round(his_total)))
print(f"rung {rung} lamports, cu_limit_buy {cu} -> {math.ceil(rung*1e6/cu):,} micro-lamports/CU on every rung-1.0 path")
print("path variant tip prio cu_price winner_cost | his_cu_price_p50 his_tip_p50 his_total_bid_lamports")
seen=set()
for r in rows:
    if r[1] in seen and not r[0].startswith('sender_swqos'): continue
    seen.add(r[1]); print(*r)
print("winning-copy cost range (one nonce -> one copy lands):", min(r[5] for r in rows), "to", max(r[5] for r in rows), "lamports")
ours = math.ceil(rung*1e6/cu)
for k, v in his_ladder.items():
    print(f"his landed cu_price p50 at {k}: {v:,}  ours/his = {ours/v:.2f}")
