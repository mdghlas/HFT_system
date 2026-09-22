#!/usr/bin/env python3
"""H1 (primary): do the skip rule's two triggers predict forward return? PRE_REGISTRATION.md section 2.

For every in-scope row of the cell and every slot k in 1..H-h (H = 20, h = 4):
  fwd_k = log(price_end_{k+4} / price_end_k)
  H1a: cumulative all-wallet net flow through k (buys_all - sells_all, micro-SOL integers) > 0 vs <= 0
  H1b: price_end_k / price_end_{k-1} >= 1.10 (integer form 10 vs_k vt_{k-1} >= 11 vs_{k-1} vt_k) vs not
Estimator: difference in mean fwd between the two conditions pooled across k, CR1 SE clustered on the
creator (lane C) or the mint (lane W). Split at the in-scope median slot: derive < median, confirm > median.
Adoption bar (section 6): positive on the derive half; family-wise cluster sign-flip p <= 0.05 on the confirm
half over the two arms searched; >= 30 discordant rows (rows with both a firing and a non-firing slot).
Cells: primary lane C x good; secondary lane C x unknown, lane W x hot x active x >= 2 SOL. pump_curve SOL,
holder-reward rows out, five-day window. Reruns: clean period, pre-v1 period, complete_20 rows excluded."""
import gzip, json, os, sys, math, collections, random
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); DL = os.path.join(os.path.dirname(D), "00_data_layer")
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
MED = SP["median_slot_in_scope"]; WFROM = SP["window"]["from_slot"]; CLEAN = SP["clean_until"]["slot"]; V1 = SP["v1_blind_from"]["slot"]
H, HF = 20, 4
CELLS = {
    "primary: lane C x class good": lambda r: r["lane"] == "C" and r.get("creator_class") == "good",
    "secondary: lane C x class unknown": lambda r: r["lane"] == "C" and r.get("creator_class") == "unknown",
    "secondary: lane W x hot x active x >= 2 SOL": lambda r: r["lane"] == "W" and r.get("hot") is True and r.get("quiet") is False and (r.get("q") or 0) >= 2.0 and (r.get("age") or 0) >= 1,
}

def slots_of(r):
    """Yield (k, fwd, condA, condB) for the row's observable slots."""
    pe = r["price_end_k"]; vs = r["vs_end_k"]; vt = r["vt_end_k"]; ba = r["buys_all_u"]; sa = r["sells_all_u"]
    if len(pe) < H + 1 or len(ba) < H + 1: return
    cum = 0
    for j in range(0, H - HF + 1):
        cum += ba[j] - sa[j]
        k = j
        if k < 1: continue
        p0 = pe[k]; p1 = pe[k + HF]
        if not p0 or not p1 or p0 <= 0 or p1 <= 0: continue
        fwd = math.log(p1 / p0)
        a = cum > 0
        b = 10 * vs[k] * vt[k - 1] >= 11 * vs[k - 1] * vt[k] if (vs[k - 1] and vt[k] and vt[k - 1]) else False
        yield k, fwd, a, b

def diff_of_means(obs, cl):
    """obs: list of (y, cond, cluster). Difference of means cond-true minus cond-false with CR1 SE.
    Returns dict and the per-cluster score contributions (for the sign-flip test)."""
    y1 = [y for y, c, g in obs if c]; y0 = [y for y, c, g in obs if not c]
    if len(y1) < 2 or len(y0) < 2: return None, None
    m1 = sum(y1) / len(y1); m0 = sum(y0) / len(y0); n1 = len(y1); n0 = len(y0)
    u = collections.defaultdict(float)
    for y, c, g in obs:
        u[g] += (y - m1) / n1 if c else -(y - m0) / n0
    G = len(u)
    v = sum(x * x for x in u.values()) * (G / (G - 1.0)) if G > 1 else 0.0
    se = math.sqrt(v) if v > 0 else None
    return {"diff": m1 - m0, "se": se, "mean_true": m1, "mean_false": m0, "n_slots_true": n1, "n_slots_false": n0, "clusters": G,
            "t": (m1 - m0) / se if se else None}, u

def k_strat(obs):
    """Within-k difference of means, averaged with equal weight over k with both conditions present."""
    byk = collections.defaultdict(lambda: [[], []])
    for (y, c, g, k) in obs:
        byk[k][0 if c else 1].append(y)
    ds = [sum(a) / len(a) - sum(b) / len(b) for a, b in byk.values() if len(a) >= 5 and len(b) >= 5]
    return (sum(ds) / len(ds), len(ds)) if ds else (None, 0)

def signflip(us, draws=1000, seed=1):
    """us: {arm: {cluster: score}}; family-wise p per arm from cluster-level sign flips of the scores."""
    arms = list(us); clusters = sorted(set().union(*[set(u) for u in us.values()]))
    G = len(clusters)
    def t_of(u):
        s = sum(u.values()); v = sum(x * x for x in u.values()) * (G / (G - 1.0)) if G > 1 else 0
        return s / math.sqrt(v) if v > 0 else 0.0
    obs = {a: t_of(us[a]) for a in arms}
    rng = random.Random(seed); maxes = []
    vec = {a: [us[a].get(c, 0.0) for c in clusters] for a in arms}
    for _ in range(draws):
        f = [1.0 if rng.random() < 0.5 else -1.0 for _ in range(G)]
        best = None
        for a in arms:
            s = sum(x * w for x, w in zip(vec[a], f)); v = sum(x * x for x in vec[a]) * (G / (G - 1.0))
            t = s / math.sqrt(v) if v > 0 else 0.0
            best = t if best is None or t > best else best
        maxes.append(best)
    return {a: {"t": obs[a], "p_familywise": sum(1 for m in maxes if m >= obs[a]) / draws} for a in arms}

def analyse(rows, label):
    out = {"label": label, "n_rows": len(rows), "n_clusters": len({r["cl"] for r in rows})}
    obsA = []; obsB = []; discA = 0; discB = 0
    for r in rows:
        sa = set(); sb = set()
        for k, fwd, a, b in slots_of(r):
            obsA.append((fwd, a, r["cl"], k)); obsB.append((fwd, b, r["cl"], k)); sa.add(a); sb.add(b)
        discA += len(sa) == 2; discB += len(sb) == 2
    res = {}; us = {}
    for arm, obs, disc in (("H1a_flow", obsA, discA), ("H1b_price", obsB, discB)):
        d, u = diff_of_means([(y, c, g) for y, c, g, k in obs], None)
        if d is None: res[arm] = {"note": "too few observations"}; continue
        ks, nk = k_strat(obs)
        d.update({"discordant_rows": disc, "k_stratified_diff": ks, "k_used": nk, "share_slots_true": d["n_slots_true"] / (d["n_slots_true"] + d["n_slots_false"])})
        res[arm] = d; us[arm] = u
    out["arms"] = res
    if len(us) == 2: out["signflip"] = signflip(us)
    return out

def main():
    rows_by_cell = {c: [] for c in CELLS}
    n = 0
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line); n += 1
            if not r["in_scope"] or r["s"] < WFROM: continue
            for c, f in CELLS.items():
                if f(r):
                    r["cl"] = r["creator"] if r["lane"] == "C" else r["m"]
                    rows_by_cell[c].append(r)
    result = {"definition": __doc__, "median_slot": MED, "window_from_slot": WFROM, "cells": {}}
    for c, rows in rows_by_cell.items():
        sub = {}
        sub["derive (s < median)"] = analyse([r for r in rows if r["s"] < MED], "derive")
        sub["confirm (s > median)"] = analyse([r for r in rows if r["s"] > MED], "confirm")
        sub["whole window"] = analyse(rows, "whole")
        sub["clean period (< 09-14 16:00)"] = analyse([r for r in rows if r["s"] < CLEAN], "clean")
        sub["pre-v1 (< 09-15 06:00)"] = analyse([r for r in rows if r["s"] < V1], "pre_v1")
        sub["confirm, complete_20 rows excluded"] = analyse([r for r in rows if r["s"] > MED and not r.get("complete_20")], "confirm_nocomplete")
        # verdict per section 6 on the confirm half
        d = sub["derive (s < median)"]["arms"]; cf = sub["confirm (s > median)"]["arms"]; sf = sub["confirm (s > median)"].get("signflip", {})
        verdict = {}
        for arm in ("H1a_flow", "H1b_price"):
            dd = d.get(arm, {}).get("diff"); cd = cf.get(arm, {}); p = sf.get(arm, {}).get("p_familywise")
            disc = cd.get("discordant_rows", 0)
            passed = (dd is not None and dd > 0) and (p is not None and p <= 0.05) and disc >= 30 and (cd.get("diff") or 0) > 0
            verdict[arm] = {"derive_positive": dd is not None and dd > 0, "confirm_diff": cd.get("diff"), "confirm_se": cd.get("se"),
                            "p_familywise": p, "discordant_rows": disc, "provisional": disc < 30, "adopt": passed}
        sub["verdict"] = verdict
        result["cells"][c] = sub
    json.dump(result, open(os.path.join(D, "h1_result.json"), "w"), indent=1)
    # plain-language result
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write("# H1 — does positive buying, or a rally, predict the next four slots?\n\n")
        fh.write(f"Confirmatory, exactly as pre-registered (section 2). Rows in scope: pump.fun SOL curves, holder-reward coins out, five-day window; split at slot {MED}. Forward return = log price four slots ahead over the price now, at every slot 1–16 after the trigger. Figures are the mean forward log-return when the condition held minus when it did not, with the SE clustered on the creator (lane C) or the coin (lane W). Rows here were read from {n:,} vector rows.\n\n")
        fh.write("**Caveat logged before this run (section 8.1, 2026-09-14):** both conditions select slots right after an up-move or net buying, so the forward return is measured from a locally elevated price. A negative reading is what plain post-impact reversion produces; the design has no reversion control, so the sign says whether the rule's premise holds on these rows, not that the rule is backwards.\n\n")
        for c, sub in result["cells"].items():
            fh.write(f"## {c}\n\n| slice | arm | rows | clusters | slots when true / false | share true | diff (mean fwd log-ret) | ± SE | t | k-stratified | discordant rows |\n|---|---|---|---|---|---|---|---|---|---|---|\n")
            for sl, a in sub.items():
                if sl == "verdict": continue
                for arm, d in a["arms"].items():
                    if "diff" not in d: fh.write(f"| {sl} | {arm} | {a['n_rows']} | {a['n_clusters']} | — | — | too few | | | | |\n"); continue
                    fh.write(f"| {sl} | {arm} | {a['n_rows']} | {a['n_clusters']} | {d['n_slots_true']:,} / {d['n_slots_false']:,} | {d['share_slots_true']:.2f} | {d['diff']:+.4f} | {d['se']:.4f} | {d['t']:+.1f} | {d['k_stratified_diff']:+.4f} ({d['k_used']} k) | {d['discordant_rows']} |\n")
            v = sub["verdict"]
            fh.write("\n**Verdict (section 6 bar, confirm half):**\n\n")
            for arm, x in v.items():
                fh.write(f"- {arm}: derive positive = {x['derive_positive']}; confirm diff {L.fmt_pm(x['confirm_diff'], x['confirm_se'])}; family-wise sign-flip p = {x['p_familywise']}; discordant rows {x['discordant_rows']}{' (PROVISIONAL, under 30)' if x['provisional'] else ''}; **adopt = {x['adopt']}**\n")
            fh.write("\n")
    print(json.dumps({c: sub["verdict"] for c, sub in result["cells"].items()}, indent=1))

if __name__ == "__main__":
    main()
