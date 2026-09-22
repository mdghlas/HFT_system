#!/usr/bin/env python3
"""What share of landed SOL-quote pump trades sit on a holder-rewards coin?

The exposure figure promised in bot/out/analysis/holder_rewards_fee.md §0.5.  Reported with
n, the number of coin clusters, and a coin-clustered standard error (the cluster-robust SE of
a mean of a 0/1 indicator: sqrt( sum_c (S_c - p*n_c)^2 ) / N ).
"""
import json, sys, math
from collections import defaultdict
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from holder_rewards_scan import b58dec, decode_trade, EVENT_CPI, TRADE_DISC, PUMP

SOL = "11111111111111111111111111111111"
per_coin = defaultdict(lambda: [0, 0])  # mint -> [n_trades, n_holder_reward]
n = hr = 0
with open(sys.argv[1]) as f:
    for line in f:
        try:
            o = json.loads(line)
        except Exception:
            continue
        res = o.get("result")
        if not res:
            continue
        meta = res.get("meta") or {}
        if meta.get("err") is not None:
            continue
        keys = list(((res.get("transaction") or {}).get("message") or {}).get("accountKeys") or [])
        la = meta.get("loadedAddresses") or {}
        keys += list(la.get("writable") or []) + list(la.get("readonly") or [])
        for grp in meta.get("innerInstructions") or []:
            for ins in grp.get("instructions") or []:
                pid = ins.get("programId")
                if pid is None:
                    pi = ins.get("programIdIndex")
                    pid = keys[pi] if pi is not None and pi < len(keys) else None
                if pid != PUMP:
                    continue
                d = ins.get("data")
                if not d:
                    continue
                raw = b58dec(d)
                if raw is None or len(raw) < 16 or raw[:8] != EVENT_CPI or raw[8:16] != TRADE_DISC:
                    continue
                ev = decode_trade(raw[16:])
                if ev is None or ev["quote_mint"] != SOL:
                    continue
                n += 1
                isr = 1 if ev["holder_rewards"] > 0 else 0
                hr += isr
                per_coin[ev["mint"]][0] += 1
                per_coin[ev["mint"]][1] += isr

p = hr / n if n else 0.0
ss = sum((c[1] - p * c[0]) ** 2 for c in per_coin.values())
se = math.sqrt(ss) / n if n else 0.0
print(json.dumps({
    "landed_sol_quote_pump_trades": n,
    "on_holder_reward_coins": hr,
    "share": round(p, 5),
    "coin_clusters": len(per_coin),
    "holder_reward_coins": sum(1 for c in per_coin.values() if c[1] > 0),
    "coin_clustered_se": round(se, 5),
}, indent=1))
