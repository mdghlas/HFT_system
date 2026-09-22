#!/usr/bin/env python3
"""Decide the arm declared in bot/out/analysis/holder_rewards_fee.md §0.1 on the rows that
holder_rewards_scan.py extracted, by exact-lamport arithmetic.

Tests, per trade:
  A. is `creator_fee == holder_rewards` and `creator_fee_bps == holder_rewards_bps`? (REDIRECT)
  B. is `creator_fee == 0` while `holder_rewards > 0`?                                (REPLACE)
  C. are both > 0 and different?                                                      (ADDITIVE candidate)
  D. does the account credited with `creator_fee` equal PDA(["holder-rewards", mint], pump)?
  E. is any *other* account credited exactly `holder_rewards` lamports in the same tx?
  F. does the creator_vault credit equal creator_fee to the lamport?

Split: coins sorted by mint, odd rank = derive, even rank = confirm.
"""
import json, sys, math
from collections import defaultdict
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from holder_rewards_scan import find_pda, b58dec, PUMP

rows = json.load(open(sys.argv[1]))["rows"]
SEED = "NL8xRZMt"

pda_cache = {}


def hr_pda(mint):
    if mint not in pda_cache:
        pda_cache[mint] = find_pda([b"holder-rewards", b58dec(mint)], PUMP)[0]
    return pda_cache[mint]


def cv_pda(creator):
    k = ("cv", creator)
    if k not in pda_cache:
        pda_cache[k] = find_pda([b"creator-vault", b58dec(creator)], PUMP)[0]
    return pda_cache[k]


coins = sorted({r["mint"] for r in rows})
rank = {m: i for i, m in enumerate(coins)}

res = defaultdict(int)
per = []
for r in rows:
    cf, hr = r["creator_fee"], r["holder_rewards"]
    cfb, hrb = r["creator_fee_bps"], r["holder_rewards_bps"]
    d = r["deltas"]
    tag = "A_redirect" if (cf == hr and cfb == hrb) else ("B_replace" if cf == 0 else "C_additive")
    res[tag] += 1
    res["buy" if r["is_buy"] else "sell"] += 1
    creator_is_hr_pda = (r["creator"] == hr_pda(r["mint"]))
    res["creator_is_hr_pda" if creator_is_hr_pda else "creator_NOT_hr_pda"] += 1
    vault = cv_pda(r["creator"])
    vd = d.get(vault, 0)
    res["vault_eq_creator_fee" if vd == cf else "vault_NE_creator_fee"] += 1
    # any OTHER account credited exactly holder_rewards, excluding the creator vault
    others = [k for k, v in d.items() if v == hr and k != vault]
    res["extra_hr_credit" if others else "no_extra_hr_credit"] += 1
    # gross-vs-net: is holder_rewards exactly hrb bps of some clean base?
    per.append({
        "sig": r["sig"], "slot": r["slot"], "mint": r["mint"], "is_buy": r["is_buy"],
        "ix": r["ix_name"], "sol": r["sol_amount"], "fee": r["fee"], "fee_bps": r["fee_bps"],
        "cf": cf, "cfb": cfb, "hr": hr, "hrb": hrb, "tag": tag,
        "creator": r["creator"], "creator_is_hr_pda": creator_is_hr_pda,
        "vault": vault, "vault_delta": vd, "extra": others[:3],
        "half": "derive" if rank[r["mint"]] % 2 == 1 else "confirm",
        "fwd_ok": r.get("forward_end_ok"), "back_match": (r["hr_bps_back"] == hrb and r["hr_back"] == hr),
        "n_shareholders": r.get("n_shareholders"),
        "seed": r["sig"].startswith(SEED),
    })

res["coins"] = len(coins)
res["n"] = len(rows)
res["back_parse_disagree"] = sum(1 for p in per if not p["back_match"])
res["forward_end_mismatch"] = sum(1 for p in per if not p["fwd_ok"])
for h in ("derive", "confirm"):
    sub = [p for p in per if p["half"] == h]
    res[f"{h}_n"] = len(sub)
    res[f"{h}_coins"] = len({p["mint"] for p in sub})
    for t in ("A_redirect", "B_replace", "C_additive"):
        res[f"{h}_{t}"] = sum(1 for p in sub if p["tag"] == t)
    res[f"{h}_buys"] = sum(1 for p in sub if p["is_buy"])
    res[f"{h}_sells"] = sum(1 for p in sub if not p["is_buy"])
    res[f"{h}_vault_eq"] = sum(1 for p in sub if p["vault_delta"] == p["cf"])
    res[f"{h}_creator_is_hr_pda"] = sum(1 for p in sub if p["creator_is_hr_pda"])

# bps distribution
bps = defaultdict(int)
for p in per:
    bps[(p["fee_bps"], p["cfb"], p["hrb"])] += 1
res["bps_combos"] = {str(k): v for k, v in sorted(bps.items(), key=lambda x: -x[1])}
res["ix_names"] = dict(sorted(((k, sum(1 for p in per if p["ix"] == k)) for k in {p["ix"] for p in per}), key=lambda x: -x[1]))

json.dump({"counters": dict(res), "per_trade": per}, open(sys.argv[2], "w"), indent=1)
for k, v in res.items():
    if k not in ("bps_combos", "ix_names"):
        print(f"{k}: {v}")
print("bps (fee,creator,holder):", res["bps_combos"])
print("ix:", res["ix_names"])
