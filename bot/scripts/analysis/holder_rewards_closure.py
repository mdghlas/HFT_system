#!/usr/bin/env python3
"""Exact-lamport closure on SOL-quote holder-rewards trades (§0.2 of the write-up).

For each transaction containing exactly ONE SOL-quote holder-rewards TradeEvent, check:
  buy : bonding_curve delta == +sol_amount ; fee recipients sum == fee ; creator_vault == creator_fee
  sell: bonding_curve delta == -(sol_amount) net of the fees paid straight out of it
and then ask the decisive question: is there ANY account whose lamport gain is not accounted
for by {bonding_curve, fee recipients, buyback recipient, creator_vault, tip, rent} — in
particular a fourth account gaining `holder_rewards`?
"""
import json, sys
from collections import defaultdict
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from holder_rewards_scan import find_pda, b58dec, PUMP

SOL = "11111111111111111111111111111111"
rows = json.load(open(sys.argv[1]))["rows"]
cache = {}


def pda(seeds, key):
    if key not in cache:
        cache[key] = find_pda(seeds, PUMP)[0]
    return cache[key]


bysig = defaultdict(list)
for r in rows:
    bysig[r["sig"]].append(r)

single = [v[0] for v in bysig.values() if len(v) == 1 and v[0]["quote_mint"] == SOL]
print("single-trade SOL-quote transactions:", len(single))

c = defaultdict(int)
bad = []
for r in single:
    d = r["deltas"]
    mint, cr = r["mint"], r["creator"]
    bc = pda([b"bonding-curve", b58dec(mint)], ("bc", mint))
    vault = pda([b"creator-vault", b58dec(cr)], ("cv", cr))
    sol, fee, cf, hr = r["sol_amount"], r["fee"], r["creator_fee"], r["holder_rewards"]
    bcd, vd = d.get(bc, 0), d.get(vault, 0)
    ok_bc = (bcd == sol) if r["is_buy"] else (bcd == -(sol))
    c["bc_eq_sol" if ok_bc else "bc_NE_sol"] += 1
    c["vault_eq_cf" if vd == cf else "vault_NE_cf"] += 1
    # the protocol fee: fee_recipient + buyback recipient, summing to `fee`
    fr = d.get(r["fee_recipient"], 0)
    gains = {k: v for k, v in d.items() if v > 0}
    # candidate buyback recipient: a positive gainer equal to floor(fee/2) that is not fee_recipient
    c["fee_recipient_positive" if fr > 0 else "fee_recipient_zero"] += 1
    # THE decisive test: a gainer of exactly `hr` lamports that is NOT the creator vault
    extra = [k for k, v in gains.items() if v == hr and k != vault]
    c["EXTRA_HOLDER_CREDIT" if extra else "no_extra_holder_credit"] += 1
    # accounted-for gains
    acc = {bc, vault, r["fee_recipient"]}
    resid = {k: v for k, v in gains.items() if k not in acc}
    # residual gains should be: buyback recipient (~fee/2), relay tip, rent-funded accounts
    c["residual_gainers_%d" % min(len(resid), 5)] += 1
    if fr + sum(v for k, v in resid.items() if abs(v - fee // 2) <= 1) != fee and ok_bc:
        c["protocol_split_unmatched"] += 1
    if extra:
        bad.append({"sig": r["sig"], "extra": extra, "hr": hr, "cf": cf, "vault": vault})

for k in sorted(c):
    print(k, c[k])
if bad:
    print("COUNTER-EXAMPLES:", json.dumps(bad[:5], indent=1))
else:
    print("no transaction credits holder_rewards to any account other than the creator vault")
