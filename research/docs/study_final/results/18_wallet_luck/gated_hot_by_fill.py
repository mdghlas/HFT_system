#!/usr/bin/env python3
"""18b - hot buys of consistency-gated wallets (gate from the first half only), second half, by fill position.
Same row selection and gate as luck.py; adds the recorder's other fills: directly behind the trigger (p0), one other
buyer ahead (p2), end of the trigger's slot (pL). Descriptive."""
import gzip, csv, json, os, sys, collections
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); sys.path.insert(0, RES)
import studylib as L
csv.field_size_limit(1 << 26)
SP = json.load(open(os.path.join(RES, "00_data_layer", "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]; STOP = SP["window"]["to_slot"]; MED = SP["median_slot_in_scope"]
ARMS = ["s1p0_flip", "s1p1_flip", "s1p2_flip", "s1pL_flip", "s1p1_hold5", "s1p2_hold5", "s1pL_hold5"]
def f(x): return float(x) if x not in ("", None) else None
def coin_edge(lst):
    acc = collections.defaultdict(list)
    for m, fl in lst: acc[m].append(fl)
    return [sum(v) / len(v) for v in acc.values()]
pre = collections.defaultdict(list); post = collections.defaultdict(list)
with gzip.open(os.path.join(RES, "00_data_layer", "rows_slim.tsv.gz"), "rt") as fh:
    for r in csv.DictReader(fh, delimiter="\t"):
        if r["lane"] != "W" or r["in_scope"] != "1": continue
        s = int(r["s"])
        if s < WFROM or s > STOP or s == MED: continue
        fl = f(r["s1p1_flip"])
        if fl is None: continue
        age = int(r["age"]) if r["age"] else None; q = f(r["q"]) or 0
        if age is None or age < 1 or q < 0.5: continue
        if s < MED: pre[r["lead_u"]].append((s, r["m"], fl))
        elif r["hot"] == "1": post[r["lead_u"]].append((r["m"], [f(r[a]) for a in ARMS]))
gated = set()
for w, lst in pre.items():
    if len({m for _, m, _ in lst}) < 5: continue
    lst.sort(); h = (len(lst) + 1) // 2
    e1 = coin_edge([(m, x) for _, m, x in lst[:h]]); e2 = coin_edge([(m, x) for _, m, x in lst[h:]])
    if e1 and e2 and sum(e1) / len(e1) > 0 and sum(e2) / len(e2) > 0: gated.add(w)
out = {}
for i, a in enumerate(ARMS):
    xs = []; gs = []
    for w in gated:
        for m, vals in post.get(w, []):
            if vals[i] is not None: xs.append(vals[i]); gs.append(m)
    mm, se, n, G = L.cr1_mean(xs, gs)
    out[a] = {"mean": mm, "se": se, "n": n, "coins": G, "win": sum(1 for x in xs if x > 0) / n}
json.dump(out, open(os.path.join(D, "gated_hot_by_fill.json"), "w"), indent=1)
names = {"s1p0_flip": "directly behind the tracked wallet's buy, next-slot sale", "s1p1_flip": "behind it and its own side wallets (the engine's fill), next-slot sale",
         "s1p2_flip": "one other buyer also ahead of us, next-slot sale", "s1pL_flip": "end of the tracked wallet's slot, next-slot sale",
         "s1p1_hold5": "the engine's fill, hold 5 slots", "s1p2_hold5": "one other buyer ahead, hold 5 slots", "s1pL_hold5": "end of the slot, hold 5 slots"}
W = ["# 18b — hot buys of consistency-gated wallets, second half, by where we land (1 SOL, net of pump.fun fees and study tips)\n", "| where we land / exit | edge per SOL ± SE | win | n | coins |", "|---|---|---|---|---|"]
for a in ARMS:
    o = out[a]; W.append(f"| {names[a]} | {o['mean']:+.4f} ± {o['se']:.4f} | {o['win']:.2f} | {o['n']:,} | {o['coins']:,} |")
open(os.path.join(D, "RESULT_by_fill.md"), "w").write("\n".join(W) + "\n")
print("\n".join(W))
