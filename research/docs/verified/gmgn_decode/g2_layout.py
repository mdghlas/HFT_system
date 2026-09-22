#!/usr/bin/env python3
"""GMGNreQc `swap` (f8c69e91e17587c8): test the fixed-header hypothesis
  [8..16]  u64 amount_in   (raw units of the input token of the FIRST leg)
  [16..24] u64 expected_out(raw units of the output token of the LAST leg)
  [24..32] u64 min_out
  [32..36] u32 n (=1 in every sample)
  [36..44] u64 amount_in repeated
against the inner pump / PumpSwap CPI args and events."""
import gzip, json, os, sys, collections
import idl

HERE = os.path.dirname(os.path.abspath(__file__))
G2 = "GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"
PUMP, AMM = idl.PUMP, idl.AMM

rows = []
for p in sys.argv[1:]:
    for l in gzip.open(p, "rt"):
        r = json.loads(l)
        if r["prog"] == G2:
            rows.append(r)

IN_ARG = ("spendable_quote_in", "base_amount_in", "spendable_sol_in", "amount", "max_quote_amount_in")
OUT_EV = {"BuyEvent": "base_amount_out", "SellEvent": "quote_amount_out", "TradeEvent": "token_amount"}

c = collections.Counter()
per_len = collections.Counter()
mismatch = []
for r in rows:
    if r["err"]:
        c["failed"] += 1
        continue
    d = r["u64_at"]
    a_in = d.get("8"); a_exp = d.get("16"); a_min = d.get("24"); a_rep = d.get("36")
    n32 = int(r["tail_hex"][2 * 24:2 * 28][:8][::1], 16) if False else None
    per_len[r["dlen"]] += 1
    c["_n"] += 1
    c["u64@8 == u64@36"] += (a_in == a_rep)
    legs = [i for i in r["inner"] if i["program"] in (PUMP, AMM) and i.get("name")]
    if not legs:
        c["no pump/amm leg"] += 1
        continue
    c["has pump/amm leg"] += 1
    first = legs[0]
    fv = next((first["args"][k] for k in IN_ARG if k in first["args"]), None)
    if fv is not None:
        c["u64@8 == first pump-leg input amount"] += (a_in == fv)
        if a_in != fv and len(mismatch) < 5:
            mismatch.append({"sig": r["sig"], "a_in": a_in, "first_leg": first["name"],
                             "first_leg_args": {k: v for k, v in first["args"].items() if isinstance(v, int)},
                             "n_legs": len(legs), "tail": r["tail_hex"]})
    evs = r["events"]
    if evs:
        last = evs[-1]
        f = OUT_EV.get(last["name"])
        if f and isinstance(last["fields"].get(f), int):
            ov = last["fields"][f]
            c["u64@16 == last event output amount"] += (a_exp == ov)
            c["u64@24 <= last event output amount"] += (a_min <= ov)
            c["u64@24 <= u64@16"] += (a_min <= a_exp)
    c["single pump/amm leg"] += (len(legs) == 1)

out = {"counts": dict(c), "dlen": dict(per_len), "mismatch_examples": mismatch}
print(json.dumps(out, indent=1)[:4000])
json.dump(out, open(os.path.join(HERE, "g2_layout.json"), "w"), indent=1)
