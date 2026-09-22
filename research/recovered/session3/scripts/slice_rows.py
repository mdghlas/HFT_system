#!/usr/bin/env python3
"""Second pass on signals_rows.jsonl: threshold sweeps and walk-forward scores. Usage: slice_rows.py signals_rows.jsonl out.json"""
import json, sys, collections, math, statistics as st, itertools

rows = [json.loads(l) for l in open(sys.argv[1])]
print("rows", len(rows), file=sys.stderr)

def q(xs, p):
    xs = sorted(xs)
    if not xs: return None
    k = (len(xs) - 1) * p; f = math.floor(k); c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

def summ(sub, pols=("T1", "T5", "v2", "v2_late", "trail", "oracle")):
    if not sub: return {"n": 0}
    o = {"n": len(sub)}
    for pol in pols:
        xs = [r[pol] for r in sub if r.get(pol) is not None]
        if xs: o[pol] = {"mean": round(sum(xs) / len(xs), 4), "win": round(sum(1 for x in xs if x > 0) / len(xs), 3), "p50": round(q(xs, 0.5), 4)}
    o["F5_p50"] = round(q([r["F5"] for r in sub], 0.5), 3)
    o["F0_p50"] = round(q([r["F0"] for r in sub], 0.5), 3)
    o["maxx_p50"] = round(q([r["maxx"] for r in sub], 0.5), 3)
    o["px5_p50"] = round(q([r["px5"] for r in sub], 0.5), 3)
    return o

out = {}
nonmh = [r for r in rows if not r["mh"]]
conv = [r for r in nonmh if not r["cr"] and (r["age"] is None or r["age"] >= 1)]

# ---- 1. threshold sweep for the conviction class (min n = 150), ranked by v2 mean pnl per 1 SOL
grid = []
for qmin in (1, 2, 3, 5):
    for cmin in (0, 0.1, 0.3, 0.5):
        for vmax in (10, 20, 40, 1000):
            for quiet in (0, 1):
                for age_max in (50, 300, 100000):
                    sub = [r for r in conv if r["q"] >= qmin and (cmin == 0 or (r["conv"] is not None and r["conv"] >= cmin)) and r["V"] <= vmax and (not quiet or (r["nb"] == 0 and r["ns"] == 0)) and (r["age"] is None and age_max == 100000 or (r["age"] is not None and r["age"] <= age_max))]
                    if len(sub) < 150: continue
                    s = summ(sub, ("T1", "v2", "trail", "oracle"))
                    grid.append({"q_min": qmin, "share_min": cmin, "V_max": vmax, "quiet": quiet, "age_max": age_max, **s})
grid.sort(key=lambda g: -(g["v2"]["mean"] if "v2" in g else -9))
out["conviction_grid_top20_by_v2"] = grid[:20]
grid.sort(key=lambda g: -(g["T1"]["mean"] if "T1" in g else -9))
out["conviction_grid_top20_by_T1"] = grid[:20]
out["conviction_grid_n"] = len(grid)

# ---- 2. creation: walk-forward creator score
dev = [r for r in nonmh if r["cr"] and r["age"] == 0]
dev.sort(key=lambda r: (r["s"], r["i"]))
hist = collections.defaultdict(list)
for r in dev:
    h = [x for x in hist[r["u"]] if x[0] + 10 < r["s"]]
    r["c_n"] = len(h); r["c_F5med"] = st.median([x[1] for x in h]) if h else None; r["c_hit"] = (sum(1 for x in h if x[2] >= 1.1) / len(h)) if h else None
    hist[r["u"]].append((r["s"], r["F5"], r["px5"]))
out["creation_first_launch_in_data"] = summ([r for r in dev if r["c_n"] == 0])
out["creation_repeat_creator_any"] = summ([r for r in dev if r["c_n"] >= 1])
out["creation_repeat_creator_good"] = summ([r for r in dev if r["c_n"] >= 1 and r["c_F5med"] >= 1.0])
out["creation_repeat_creator_bad"] = summ([r for r in dev if r["c_n"] >= 1 and r["c_F5med"] < 0.5])
out["creation_repeat_creator_ge2_good"] = summ([r for r in dev if r["c_n"] >= 2 and r["c_F5med"] >= 1.0 and r["c_hit"] >= 0.5])
g = collections.defaultdict(list)
for r in dev: g[str(r["c_n"])].append(r)
out["creation_by_prior_launch_count"] = {k: summ(v) for k, v in sorted(g.items(), key=lambda kv: int(kv[0]))[:8]}
# creation grid: dev buy size x buys ahead x prior score
cg = []
for dmin, dmax in ((0, 0.5), (0.5, 1), (1, 2), (2, 3), (3, 5), (5, 100)):
    for amax in (0, 1, 3, 100):
        sub = [r for r in dev if dmin <= r["q"] < dmax and r["ahead"] <= amax]
        if len(sub) < 100: continue
        cg.append({"devbuy": f"{dmin}-{dmax}", "ahead_max": amax, **summ(sub, ("T1", "v2", "trail", "oracle"))})
out["creation_grid"] = cg

# ---- 3. what decides the outcome after the fill: G (same-slot flow behind) buckets
def bucket_G(sub, label):
    g = collections.defaultdict(list)
    for r in sub:
        G = r["F0"]
        b = "<0" if G < 0 else "0" if G == 0 else "0-0.5" if G < 0.5 else "0.5-1" if G < 1 else "1-2" if G < 2 else "2-5" if G < 5 else ">=5"
        g[b].append(r)
    return {k: summ(v, ("T1", "T5", "v2", "oracle")) for k, v in g.items()}
out["G_behind_buckets_creation"] = bucket_G(dev, "creation")
out["G_behind_buckets_conviction_ge2"] = bucket_G([r for r in conv if r["q"] >= 2], "conviction")

# ---- 4. exit policy comparison on the best classes + reason breakdown
def reasons(sub):
    c = collections.Counter(r.get("v2_reason") for r in sub)
    pn = collections.defaultdict(list)
    for r in sub: pn[r.get("v2_reason")].append(r["v2"])
    return {k: {"n": v, "mean_pnl": round(sum(pn[k]) / len(pn[k]), 4)} for k, v in c.most_common()}
out["v2_reasons_creation"] = reasons(dev)
out["v2_reasons_conviction_ge2"] = reasons([r for r in conv if r["q"] >= 2])

# ---- 5. hot wallets: how many, how fast they appear
hot_ids = collections.Counter()
for r in nonmh:
    if not r["cr"] and r["w_n"] >= 2 and r.get("w_F5med") is not None and r["w_F5med"] >= 1.0 and (r.get("w_hit") or 0) >= 0.5:
        hot_ids[r["u"]] += 1
out["hot_wallets"] = {"distinct": len(hot_ids), "triggers_from_hot": sum(hot_ids.values()), "top10": hot_ids.most_common(10)}
wallets_with_ge3 = collections.Counter(r["u"] for r in nonmh if not r["cr"])
out["wallets_with_ge3_triggers"] = sum(1 for k, v in wallets_with_ge3.items() if v >= 3)
out["wallets_with_ge2_triggers"] = sum(1 for k, v in wallets_with_ge3.items() if v >= 2)

# ---- 6. target benchmark: its fills vs copying behind it
tg = [r for r in rows if r["tgt"]]
out["target_fills"] = summ(tg)
out["target_fills_creation"] = summ([r for r in tg if r["age"] == 0])
out["target_fills_cutin"] = summ([r for r in tg if r["age"] != 0])

json.dump(out, open(sys.argv[2], "w"), indent=1)
print(json.dumps({k: (v if not isinstance(v, list) else v[:5]) for k, v in out.items()}, indent=0)[:8000], file=sys.stderr)
