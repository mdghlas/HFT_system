#!/usr/bin/env python3
"""15 - descriptive: the walk-forward 'hot' wallet class (recorder rule, known at trigger time) on EVERY in-scope
lane-W trigger in the window: edge per SOL by copy size (1/2/3 SOL) and by fill position, per half. No selection,
no new rule: the class and the sims are the recorder's own. SE clustered by coin."""
import gzip, json, os, sys, collections
D = os.path.dirname(os.path.abspath(__file__)); R = os.path.dirname(D); sys.path.insert(0, R)
import studylib as L
SP = json.load(open(os.path.join(R, "00_data_layer", "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]; STOP = SP["window"]["to_slot"]; MED = SP["median_slot_in_scope"]
ARMS = ["s1p0_flip", "s1p1_flip", "s2p1_flip", "s3p1_flip", "s1p1_hold5", "s2p1_hold5", "s3p1_hold5", "s1p2_flip", "s1p2_hold5", "s1pL_flip", "s1pL_hold5"]
acc = collections.defaultdict(lambda: ([], []))
with gzip.open(os.path.join(R, "00_data_layer", "rows_slim.tsv.gz"), "rt") as fh:
    cols = fh.readline().rstrip("\n").split("\t"); ci = {c: i for i, c in enumerate(cols)}
    for line in fh:
        p = line.rstrip("\n").split("\t")
        if p[ci["lane"]] != "W" or p[ci["in_scope"]] != "1" or p[ci["hot"]] != "1": continue
        s = int(p[ci["s"]])
        if s < WFROM or s > STOP or s == MED: continue
        half = "first" if s < MED else "second"
        age = p[ci["age"]]; ab = "age0_or_unknown" if age in ("", "0") else "age>=1"
        for a in ARMS:
            v = p[ci[a]]
            if v == "": continue
            for key in ((half, "all", a), (half, ab, a)):
                xs, gs = acc[key]; xs.append(float(v)); gs.append(p[ci["m"]])
out = {}
for (half, ab, a), (xs, gs) in sorted(acc.items()):
    m, se, n, G = L.cr1_mean(xs, gs)
    out[f"{half}|{ab}|{a}"] = {"mean": m, "se": se, "n": n, "coins": G, "win": sum(1 for x in xs if x > 0) / n}
json.dump(out, open(os.path.join(D, "hot_size_result.json"), "w"), indent=1)
W = ["# 15 — hot-wallet triggers (walk-forward class, every in-scope trigger): edge per SOL by size and fill\n",
     "Descriptive. `hot` = the recorder's walk-forward rule at trigger time (≥ 2 prior triggers, median net inflow over the next 5 slots ≥ 1 SOL, price ≥ 1.10× after 5 slots on ≥ 50% of them). Fill positions are all inside the trigger's slot: p0 directly behind the trigger, p1 behind it and its own side wallets, p2 one other buyer also ahead, pL the end of the slot. SE clustered by coin.\n"]
for ab in ("all", "age>=1", "age0_or_unknown"):
    W.append(f"\n## {ab}\n\n| size / fill / exit | first half | second half |\n|---|---|---|")
    for a in ARMS:
        r = []
        for half in ("first", "second"):
            st = out.get(f"{half}|{ab}|{a}")
            r.append("—" if not st else f"{st['mean']:+.4f} ± {st['se']:.4f} (n {st['n']:,}, coins {st['coins']:,}, win {st['win']:.2f})")
        W.append(f"| {a} | {r[0]} | {r[1]} |")
open(os.path.join(D, "RESULT.md"), "w").write("\n".join(W) + "\n")
print("DONE")
