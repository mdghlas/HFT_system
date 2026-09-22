#!/usr/bin/env python3
"""H3-H5, the v3 confirmations (PRE_REGISTRATION.md section 3). Descriptive; they may not change the engine.
A confirmation passes when its sign matches the v3 prediction and the v3 point estimate lies inside the
2-clustered-SE interval. 1 SOL, fill position 1, pump_curve SOL, holder-reward rows out, five-day window.
  H3  the G rule is conditional (MATH_ENGINE_V3 4.2.2): on lane C good, (a) rows with G < 0.5 SOL: hold5 - flip
      (v3: +0.047 - 0.017 = +0.030, n = 279); (b) the blanket rule "flip when G < 0.5 else hold5" minus hold5
      over every good row (v3: -0.019).
  H4  the creator class gate: lane C flip at position 1, good (v3 +0.1117) > 0 and bad (v3 -0.0161) < 0.
  H5  the hot flag: lane W age >= 1, size >= 2 SOL: hot minus cold flip at position 1, paired within context
      (quiet x size bucket), v3 +0.07 to +0.12.
SE: CR1 clustered on the creator (lane C) / the mint (lane W)."""
import gzip, csv, json, os, sys, math, collections
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); DL = os.path.join(os.path.dirname(D), "00_data_layer")
csv.field_size_limit(1 << 26)
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
MED = SP["median_slot_in_scope"]; WFROM = SP["window"]["from_slot"]; CLEAN = SP["clean_until"]["slot"]; V1 = SP["v1_blind_from"]["slot"]
def f(x): return float(x) if x not in ("", None) else None

def grouped_diff(rows, key_group, key_ctx, key_val, key_cl, g1, g0):
    """Weighted within-context difference of means g1 - g0 with CR1 SE clustered on key_cl."""
    ctx = collections.defaultdict(lambda: {g1: [], g0: []})
    for r in rows:
        if r[key_group] in (g1, g0): ctx[r[key_ctx]][r[key_group]].append(r)
    usable = {c: d for c, d in ctx.items() if len(d[g1]) >= 5 and len(d[g0]) >= 5}
    if not usable: return None
    wsum = sum(len(d[g1]) + len(d[g0]) for d in usable.values())
    D_ = 0.0; u = collections.defaultdict(float); n1 = n0 = 0; per_ctx = {}
    for c, d in usable.items():
        w = (len(d[g1]) + len(d[g0])) / wsum
        m1 = L.mean([r[key_val] for r in d[g1]]); m0 = L.mean([r[key_val] for r in d[g0]])
        D_ += w * (m1 - m0); n1 += len(d[g1]); n0 += len(d[g0]); per_ctx[str(c)] = {"n_hot": len(d[g1]), "n_cold": len(d[g0]), "diff": m1 - m0}
        for r in d[g1]: u[r[key_cl]] += w * (r[key_val] - m1) / len(d[g1])
        for r in d[g0]: u[r[key_cl]] -= w * (r[key_val] - m0) / len(d[g0])
    G = len(u); v = sum(x * x for x in u.values()) * (G / (G - 1.0)) if G > 1 else 0
    return {"diff": D_, "se": math.sqrt(v) if v > 0 else None, "n_hot": n1, "n_cold": n0, "clusters": G, "contexts": per_ctx}

def passes(diff, se, pred_sign, v3_point):
    if diff is None or se is None: return None
    sign_ok = (diff > 0) if pred_sign > 0 else (diff < 0)
    inside = abs(diff - v3_point) <= 2 * se if v3_point is not None else True
    return bool(sign_ok and inside)

def main():
    C = []; W = []
    vec_hold6 = {}
    # hold6 for lane C from the vectors (the rows carry hold5/hold10 only)
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line)
            if r["lane"] != "C" or not r["in_scope"] or r["s"] < WFROM: continue
            p1 = (r.get("positions") or {}).get("1") or {}
            if p1.get("vs") and p1.get("vt") and len(r["vs_end_k"]) >= 21:
                vec_hold6[(r["m"], r["s"], r["lead_txi"])] = L.replay_hold(p1["vs"], p1["vt"], 1.0, r["vs_end_k"], r["vt_end_k"], 6)
    with gzip.open(os.path.join(DL, "rows_slim.tsv.gz"), "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            if r["in_scope"] != "1": continue
            s = int(r["s"])
            if s < WFROM: continue
            flip = f(r["s1p1_flip"]); hold5 = f(r["s1p1_hold5"])
            if flip is None or hold5 is None: continue
            if r["lane"] == "C":
                C.append({"s": s, "cl": r["creator"], "cls": r["creator_class"], "flip": flip, "hold5": hold5, "G": f(r["G1_lam"]) or 0.0,
                          "hold6": vec_hold6.get((r["m"], s, int(r["lead_txi"]) if r["lead_txi"] else None))})
            else:
                age = int(r["age"]) if r["age"] else None; q = f(r["q"]) or 0
                if age is None or age < 1 or q < 2.0: continue
                W.append({"s": s, "cl": r["m"], "hot": "hot" if r["hot"] == "1" else "cold", "ctx": (r["quiet"], r["size_bucket"]), "flip": flip})
    def run(Cs, Ws, label):
        out = {"label": label, "n_C": len(Cs), "n_W": len(Ws)}
        good = [r for r in Cs if r["cls"] == "good"]
        lowG = [r for r in good if r["G"] < 0.5 * L.LAM]
        pa = L.paired([r["hold5"] for r in lowG], [r["flip"] for r in lowG], [r["cl"] for r in lowG]) if len(lowG) > 2 else None
        rule = [r["flip"] if r["G"] < 0.5 * L.LAM else r["hold5"] for r in good]
        pb = L.paired(rule, [r["hold5"] for r in good], [r["cl"] for r in good]) if len(good) > 2 else None
        out["H3a_lowG_hold5_minus_flip"] = dict(pa, v3=0.030, passes=passes(pa["mean"], pa["se"], +1, 0.030), share_lowG=len(lowG) / max(len(good), 1)) if pa else None
        out["H3b_blanket_rule_minus_hold5"] = dict(pb, v3=-0.019, passes=passes(pb["mean"], pb["se"], -1, -0.019)) if pb else None
        h6 = [r for r in good if r["hold6"] is not None]
        if len(h6) > 2:
            out["H3_hold6_minus_hold5_good"] = L.paired([r["hold6"] for r in h6], [r["hold5"] for r in h6], [r["cl"] for r in h6])
        out["H4_class"] = {}
        for cls, v3, sign in (("good", 0.1117, +1), ("bad", -0.0161, -1), ("mid", 0.0321, 0), ("unknown", 0.0420, 0)):
            sub = [r for r in Cs if r["cls"] == cls]
            if len(sub) < 2: out["H4_class"][cls] = {"n": len(sub)}; continue
            m, se, n, G = L.cr1_mean([r["flip"] for r in sub], [r["cl"] for r in sub])
            win = sum(1 for r in sub if r["flip"] > 0) / n
            out["H4_class"][cls] = {"mean": m, "se": se, "n": n, "clusters": G, "win": win, "v3": v3, "passes": passes(m, se, sign, v3) if sign else None,
                                    "hold5_mean": L.mean([r["hold5"] for r in sub])}
        out["H5_hot_minus_cold"] = grouped_diff(Ws, "hot", "ctx", "flip", "cl", "hot", "cold")
        if out["H5_hot_minus_cold"]:
            d = out["H5_hot_minus_cold"]; d["v3"] = "+0.07 to +0.12"; d["passes"] = passes(d["diff"], d["se"], +1, 0.095) if d["se"] else None
            d["passes_range"] = (d["se"] is not None and d["diff"] > 0 and (d["diff"] - 2 * d["se"] <= 0.12) and (d["diff"] + 2 * d["se"] >= 0.07))
        for g in ("hot", "cold"):
            sub = [r for r in Ws if r["hot"] == g]
            if len(sub) > 2:
                m, se, n, G = L.cr1_mean([r["flip"] for r in sub], [r["cl"] for r in sub]); out[f"H5_{g}_mean"] = {"mean": m, "se": se, "n": n, "clusters": G}
        return out
    res = {"definition": __doc__, "median_slot": MED, "slices": {}}
    for name, lo, hi in (("whole window", WFROM, 1 << 62), ("derive (s < median)", WFROM, MED), ("confirm (s > median)", MED + 1, 1 << 62),
                         ("clean period", WFROM, CLEAN), ("pre-v1", WFROM, V1)):
        res["slices"][name] = run([r for r in C if lo <= r["s"] < hi], [r for r in W if lo <= r["s"] < hi], name)
    json.dump(res, open(os.path.join(D, "h3h5_result.json"), "w"), indent=1, default=str)
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write("# H3–H5 — do the v3 gates still hold?\n\nDescriptive confirmations (section 3); none may change the engine on its own. A confirmation passes when the sign matches v3 and v3's point estimate sits inside the 2-clustered-SE interval. 1 SOL at fill position 1, pump.fun SOL curves, holder-reward rows out.\n\n")
        for name, o in res["slices"].items():
            fh.write(f"## {name} (lane C rows {o['n_C']:,}, lane W ≥2 SOL rows {o['n_W']:,})\n\n")
            a = o.get("H3a_lowG_hold5_minus_flip"); b = o.get("H3b_blanket_rule_minus_hold5")
            if a: fh.write(f"- **H3a** lane C good, rows with G < 0.5 SOL ({a['share_lowG']:.0%} of good rows): hold5 − flip = {L.fmt_pm(a['mean'], a['se'])} (n {a['n']}, creators {a['clusters']}); v3 +0.030; passes = {a['passes']}\n")
            if b: fh.write(f"- **H3b** the blanket G rule minus hold5 on every good row: {L.fmt_pm(b['mean'], b['se'])} (n {b['n']}, discordant {b['discordant']}); v3 −0.019; passes = {b['passes']}\n")
            h6 = o.get("H3_hold6_minus_hold5_good")
            if h6: fh.write(f"- hold6 − hold5 on good (information): {L.fmt_pm(h6['mean'], h6['se'])} (n {h6['n']})\n")
            fh.write("- **H4** creator class, flip at position 1:\n\n| class | mean/SOL | ± SE | win | n | creators | v3 | passes |\n|---|---|---|---|---|---|---|---|\n")
            for cls, d in o["H4_class"].items():
                if "mean" in d: fh.write(f"| {cls} | {d['mean']:+.4f} | {d['se']:.4f} | {d['win']:.2f} | {d['n']} | {d['clusters']} | {d['v3']:+.4f} | {d['passes']} |\n")
                else: fh.write(f"| {cls} | — | | | {d['n']} | | | |\n")
            h = o.get("H5_hot_minus_cold")
            if h: fh.write(f"\n- **H5** hot − cold within (quiet × size) contexts, lane W ≥2 SOL: {L.fmt_pm(h['diff'], h['se'])} (hot {h['n_hot']}, cold {h['n_cold']}, mints {h['clusters']}); v3 +0.07 to +0.12; sign and v3 midpoint inside 2 SE = {h['passes']}; interval overlaps the v3 range = {h['passes_range']}\n")
            for g in ("hot", "cold"):
                d = o.get(f"H5_{g}_mean")
                if d: fh.write(f"  - {g} mean flip {L.fmt_pm(d['mean'], d['se'])} (n {d['n']})\n")
            fh.write("\n")
    print(json.dumps({k: {"H3a": (v.get("H3a_lowG_hold5_minus_flip") or {}).get("passes"), "H3b": (v.get("H3b_blanket_rule_minus_hold5") or {}).get("passes"),
                          "H4_good": v["H4_class"].get("good", {}).get("passes"), "H4_bad": v["H4_class"].get("bad", {}).get("passes"),
                          "H5": (v.get("H5_hot_minus_cold") or {}).get("passes")} for k, v in res["slices"].items()}, indent=1))

if __name__ == "__main__":
    main()
