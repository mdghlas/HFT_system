#!/usr/bin/env python3
"""TAILS_ANALYSIS_PLAN.md sections 1a / 1b: the target's exit families replayed on follow-list triggers
over slots 0-90 (row 0-20 + tail 21-90), with and without his skip rule. Exploratory (PRE_REGISTRATION 6.1).

Conventions are those of the interim replay (interim_exit_replay/exit_replay.py, validated 18,000
comparisons / 0 mismatches against the rows' own stored figures): fill at position 1 on the row's reserves;
our own fill carried on the constant product; sales priced on end-of-slot reserves; chunk = unit x P with
unit = tokens // 100, the last chunk sells the rest; ticks chained from the previous LANDED chunk; the T+5
checkpoint dumps if price < 1.14 x entry or F5 < 2 SOL else passes without a sale; protection (lead or
creator sells >= 0.5 SOL in a slot, from slot 1) is a variant beside the faithful no-stop base; the price
test anchors on the previous landed chunk (first chunk: the slot before); flow per slot or since the
previous landed chunk; a completed curve's frozen reserves price later sales (the reference convention).
Arms per family and size: base; base + protect; price-only overlay (the 1b headline, uncapped); all-wallet
flow per slot, uncapped / cap 1 / cap 2; all-wallet flow since the previous chunk, uncapped (degenerate,
censoring reported); net_lam flow per slot, uncapped. Universes: deployed = the follow list at the stop
(circular); split = registered before the in-scope median and judged after it. Two-way CR1 SE (mint x wallet)
on every paired difference; tie sets at 2 SE; provisional under 30 discordant trades."""
import gzip, json, os, sys, math, array, collections, time
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); DL = os.path.join(os.path.dirname(D), "00_data_layer")
SP = json.load(open(os.path.join(DL, "scope_and_split.json"))); UNI = json.load(open(os.path.join(DL, "universe.json")))
MED = SP["median_slot_in_scope"]; WFROM = SP["window"]["from_slot"]; V1 = SP["v1_blind_from"]["slot"]
FEE = L.FEE; LAM = L.LAM; TIP_BUY = L.TIP_BUY; TIP_SELL = L.TIP_SELL; BASE = L.BASE; HALF_LAM = L.HALF_LAM
K1 = 90; DUMP_PX = 1.14; DUMP_F5_LAM = 2 * LAM; SKIP_NUM, SKIP_DEN = 11, 10
SIZES = (1.0, 2.0, 3.0)
FAMILIES = [("flip", [(1, 100)]), ("hold5", [(5, 100)]), ("hold6", [(6, 100)]), ("hold7", [(7, 100)]),
            ("quick35_t0", [(0, 35), (10, "rest")]), ("quick40_t0", [(0, 40), (11, "rest")]), ("quick35_t1", [(1, 35), (10, "rest")]), ("quick40_t1", [(1, 40), (11, "rest")]),
            ("dump_twap", [(5, "check"), (10, 30), (19, 17), (28, 17), (39, 17), (49, 17), (58, "rest")]), ("dump_h30", [(5, "check"), (19, 30), (29, 30), (39, "rest")]),
            ("twap", [(10, 30), (19, 17), (28, 17), (39, 17), (49, 17), (58, "rest")]), ("40late", [(7, 40), (13, 20), (19, 20), (28, "rest")]),
            ("20x5", [(13, 20), (20, 20), (29, 20), (35, 20), (42, "rest")]), ("17x5_15", [(18, 17), (27, 17), (35, 17), (43, 17), (51, 17), (60, "rest")]),
            ("35_60", [(0, 35), (11, 60), (19, "rest")]), ("40_30", [(0, 40), (14, 30), (22, "rest")]), ("late60", [(11, 60), (16, "rest")]), ("35_30_30", [(0, 35), (19, 30), (29, 30), (39, "rest")])]
def _prep(chunks):
    n = len(chunks); gaps = [chunks[0][0]] + [chunks[i][0] - chunks[i - 1][0] for i in range(1, n)]; ticks = []
    for i in range(n):
        if n == 1 or chunks[i][1] == "check": ticks.append(1)
        elif i + 1 < n: ticks.append(max(1, gaps[i + 1]))
        else: ticks.append(max(1, gaps[i]))
    return chunks, gaps, ticks
FAM = {nm: _prep(ch) for nm, ch in FAMILIES}; FAM_NAMES = [f[0] for f in FAMILIES]
# arms: (label, protect, flow, window, cap, price_only)
ARMS = [("base", False, None, None, None, False), ("base_protect", True, None, None, None, False),
        ("skip_price_only", False, "all", "slot", None, True),
        ("skip_all_slot", False, "all", "slot", None, False), ("skip_all_slot_cap1", False, "all", "slot", 1, False), ("skip_all_slot_cap2", False, "all", "slot", 2, False),
        ("skip_all_since", False, "all", "since", None, False), ("skip_net_slot", False, "net", "slot", None, False)]
EXTRA_ARMS = []   # B.6 appends the target's derived rule here (see his_rule.py)

class Series:
    __slots__ = ("vs", "vt", "pre_all", "pre_net", "k_protect", "k_complete", "fill", "lane", "m", "s", "addr", "cls", "grp", "stable", "conf", "hor")
    def __init__(self, r, t):
        vs = list(r["vs_end_k"]) + list(t["vs_end_k"]); vt = list(r["vt_end_k"]) + list(t["vt_end_k"])
        ba = list(r["buys_all_u"]) + list(t["buys_all_u"]); sa = list(r["sells_all_u"]) + list(t["sells_all_u"])
        nl = list(r["net_lam_k"]) + list(t["net_lam_k"]); ls = list(r["lead_sell_lam_k"]) + list(t["lead_sell_lam_k"]); cs = list(r["creator_sell_lam_k"]) + list(t["creator_sell_lam_k"])
        self.vs = [int(x) for x in vs]; self.vt = [int(x) for x in vt]; self.hor = len(vs) - 1
        pa = [0] * len(vs); pn = [0] * len(vs); kp = None
        for k in range(1, len(vs)):
            pa[k] = pa[k - 1] + (ba[k] - sa[k]); pn[k] = pn[k - 1] + (nl[k] or 0)
            if kp is None and ((ls[k] or 0) >= HALF_LAM or (cs[k] or 0) >= HALF_LAM): kp = k
        self.pre_all = pa; self.pre_net = pn; self.k_protect = kp
        c = t.get("complete_slot"); self.k_complete = (c - r["s"]) if c else (20 if r.get("complete_20") else None)
        p1 = r["positions"]["1"]; self.fill = (p1["vs"], p1["vt"], p1.get("G_lam") or 0, p1.get("F5_lam") or 0)
        self.lane = r["lane"]; self.m = r["m"]; self.s = r["s"]; self.addr = r["creator"] if r["lane"] == "C" else r["lead_u"]

def replay(S, size, fam, protect, flow, window, cap, price_only=False, hz=K1, hooks=None):
    fill_vs, fill_vt, g_lam, f5_lam = S.fill
    s_lam = int(size * LAM); s_net = int(s_lam / (1 + FEE))
    if fill_vs + s_net == 0: return None
    t_us = fill_vt - (fill_vs * fill_vt) // (fill_vs + s_net) - 1
    if t_us <= 0 or fill_vt - t_us <= 0: return None
    p_entry = (fill_vs + s_net) / (fill_vt - t_us)
    vs_end, vt_end = S.vs, S.vt; hz = min(hz, S.hor)
    pre = None if flow is None else (S.pre_all if flow == "all" else S.pre_net)
    kp = S.k_protect if protect else None
    chunks, gaps, ticks = FAM[fam]; n = len(chunks); unit = t_us // 100
    st = {"remaining": t_us, "sold": 0.0, "n_sells": 0, "out_gross": 0, "sales": [], "unpriced": 0}
    n_sched = n_skipped = n_def = censored = maxdef = 0
    ci, due, used = 0, chunks[0][0], 0; kref = None; landed = 0; n_landed = 0
    def live(k):
        vs = vs_end[k] + s_net - st["out_gross"]
        if vs <= 0: return None
        vt = (vs_end[k] * vt_end[k]) // vs
        return (vs, vt) if vt > 0 else None
    def do_sell(k, amt):
        amt = min(st["remaining"], amt)
        if amt <= 0: return False
        lv = live(k)
        if lv is None: st["unpriced"] += 1; return False
        vs, vt = lv; gross = vs - (vs * vt) // (vt + amt)
        st["out_gross"] += gross; st["sold"] += gross * (1 - FEE) / LAM; st["remaining"] -= amt; st["n_sells"] += 1; st["sales"].append((k, amt)); return True
    def deferred(k):
        by_price = False
        if kref is not None:
            vs_r, vt_r, vs_k, vt_k = vs_end[kref], vt_end[kref], vs_end[k], vt_end[k]
            if vs_r > 0 and vt_r > 0 and vt_k > 0: by_price = SKIP_DEN * vs_k * vt_r >= SKIP_NUM * vs_r * vt_k
        if price_only: return by_price
        if hooks is not None: return hooks(k, kref, landed, by_price)
        wf = (pre[k] - pre[landed]) if window == "since" else ((pre[k] - pre[k - 1]) if k >= 1 else 0)
        return by_price or wf > 0
    while True:
        if due > hz: censored = 1; k = hz
        else: k = due
        if kp is not None and kp <= k: do_sell(kp, st["remaining"]); break
        tag = chunks[ci][1]; last = ci == n - 1
        if tag == "check":
            if used == 0:
                lv = live(k); px = (lv[0] / lv[1]) / p_entry if lv is not None else 0.0
                if not (px < DUMP_PX or f5_lam < DUMP_F5_LAM):
                    ci += 1; due = k + gaps[ci]; continue
            last = True
        if used == 0:
            n_sched += 1
            if n_landed == 0: kref = k - 1 if k >= 1 else None
        if (pre is not None or price_only or hooks is not None) and (cap is None or used < cap):
            if deferred(k):
                to = k + ticks[ci]
                if to > hz: to = hz; censored = 1
                if to > k:
                    if used == 0: n_skipped += 1
                    used += 1; n_def += 1; maxdef = max(maxdef, used); due = to; continue
                censored = 1
        if last or k >= hz: do_sell(k, st["remaining"]); break
        do_sell(k, unit * tag)
        kref, landed, n_landed, ci, used = k, k, n_landed + 1, ci + 1, 0
        if ci >= n: break
        due = k + gaps[ci]
    pnl = st["sold"] - (size + TIP_BUY + BASE + st["n_sells"] * (TIP_SELL + BASE))
    return {"pnl": pnl, "sales": tuple(st["sales"]), "n_sched": n_sched, "n_skipped": n_skipped, "n_def": n_def, "censored": censored, "maxdef": maxdef, "unpriced": st["unpriced"]}

def load_universes():
    fl_w = set(UNI["follow_list"]["wallets"]); fl_c = set(UNI["follow_list"]["creators"])
    first = UNI["first_registered_slot"]
    fl = json.load(open("/home/mdghlas/HFT_system/study_archive/state/follow_list.json"))
    meta = {(e["role"], e["address"]): {"group": e.get("group"), "class": e.get("class"), "stable": e.get("stable"), "conf": e.get("conf")} for e in fl["entries"]}
    reg_meta = {}
    reg = json.load(open("/home/mdghlas/HFT_system/study_archive/state/registry.json"))
    for e in reg["entries"]: reg_meta[(e["role"], e["address"])] = {"class": e.get("class"), "stable": e.get("stable"), "conf": e.get("conf")}
    with open("/home/mdghlas/HFT_system/study_archive/state/registry_archive.jsonl") as fh:
        for line in fh:
            e = json.loads(line); k = (e["role"], e["address"])
            reg_meta.setdefault(k, {"class": e.get("class"), "stable": e.get("stable"), "conf": e.get("conf")})
    return fl_w, fl_c, first, meta, reg_meta

def main():
    t0 = time.time()
    fl_w, fl_c, first, meta, reg_meta = load_universes()
    def membership(r):
        out = []
        role = "creator" if r["lane"] == "C" else "wallet"; addr = r["creator"] if r["lane"] == "C" else r["lead_u"]
        if (role == "wallet" and addr in fl_w) or (role == "creator" and addr in fl_c):
            m = meta.get((role, addr), {}); out.append(("deployed", [f"group:{m.get('group')}", f"class:{m.get('class')}", f"stable:{str(m.get('stable')).lower()}", f"conf:{m.get('conf')}"]))
        fr = first.get(f"{role}:{addr}")
        if fr is not None and fr < MED and r["s"] > MED:
            m = reg_meta.get((role, addr), {}); out.append(("split", [f"class:{m.get('class')}", f"stable:{str(m.get('stable')).lower()}", f"conf:{m.get('conf')}"]))
        return out
    # pass 1: candidate rows (in scope, window, tails era, member of a universe, position 1 present)
    cands = {}; counts = collections.Counter()
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line)
            if not r["in_scope"] or r["s"] < WFROM or r["s"] < SP["tails_from"]["slot"]: continue
            if r["lane"] == "W" and ((r.get("age") or 0) < 1): counts["age0_skipped"] += 1; continue
            mem = membership(r)
            if not mem: continue
            if not (r.get("positions") or {}).get("1", {}).get("vs"): counts["no_position_1"] += 1; continue
            r["mem"] = mem; cands[(r["lane"], r["m"], r["s"], r["lead_u"], r["lead_txi"])] = r; counts["candidate_rows"] += 1
    print(f"candidates {len(cands):,} {dict(counts)} {time.time()-t0:.0f}s", flush=True)
    # pass 2: tails, replay on the fly
    all_arms = ARMS + EXTRA_ARMS
    cells = {}   # (universe, lane, size, fam) -> {"rows": [(mint, addr, tier_list)], arm -> array of pnl}
    def cell(u, lane, size, fam):
        k = (u, lane, size, fam)
        if k not in cells:
            cells[k] = {"mint": [], "addr": [], "tiers": [], "s": [], "arms": {a[0]: array.array("f") for a in all_arms},
                        "cens": {a[0]: 0 for a in all_arms}, "fired": {a[0]: 0 for a in all_arms}, "sales_diff": {a[0]: 0 for a in all_arms}}
        return cells[k]
    n_join = 0
    with gzip.open(os.path.join(DL, "tails_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            t = json.loads(line); key = (t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])
            r = cands.pop(key, None)
            if r is None: continue
            n_join += 1
            S = Series(r, t)
            for size in SIZES:
                for fam in FAM_NAMES:
                    res = {}
                    for (label, prot, flow, window, cap, ponly) in all_arms:
                        res[label] = replay(S, size, fam, prot, flow, window, cap, ponly)
                    if res["base"] is None: counts["fill_impossible"] += 1; continue
                    for u, tiers in r["mem"]:
                        c = cell(u, S.lane, size, fam)
                        c["mint"].append(S.m); c["addr"].append(S.addr); c["tiers"].append(tiers); c["s"].append(S.s)
                        for label in res:
                            x = res[label]
                            c["arms"][label].append((x["pnl"] / size) if x else float("nan"))
                            if x: c["cens"][label] += x["censored"]; c["fired"][label] += 1 if x["n_def"] > 0 else 0; c["sales_diff"][label] += 1 if x["sales"] != res["base"]["sales"] else 0
            if n_join % 2000 == 0: print(f"joined {n_join:,} {time.time()-t0:.0f}s", flush=True)
    print(f"joined {n_join:,}; rows without a tail {len(cands):,}; {time.time()-t0:.0f}s", flush=True)
    # report
    out = {"definition": __doc__, "median_slot": MED, "follow_list_snapshot": {"generated_at": UNI["follow_list"]["generated_at"], "slot": UNI["follow_list"]["slot"]},
           "n_joined": n_join, "n_without_tail": len(cands), "counts": dict(counts), "cells": {}}
    def summarise(c, mask, label):
        idx = [i for i in range(len(c["mint"])) if mask(i)]
        if len(idx) < 2: return None
        g1 = [c["mint"][i] for i in idx]; g2 = [c["addr"][i] for i in idx]
        base = [c["arms"]["base"][i] for i in idx]
        m, se, n, G = L.cr1_mean_2way(base, g1, g2)
        res = {"n": n, "mints": len(set(g1)), "entities": len(set(g2)), "base": {"mean": m, "se": se, "win": sum(1 for x in base if x > 0) / n}, "arms": {}}
        for label2 in c["arms"]:
            if label2 == "base": continue
            v = [c["arms"][label2][i] for i in idx]
            ok = [i for i, x in enumerate(v) if x == x]
            if len(ok) < 2: continue
            d = [v[i] - base[i] for i in ok]
            dm, dse, dn, dG = L.cr1_mean_2way(d, [g1[i] for i in ok], [g2[i] for i in ok])
            disc = sum(1 for x in d if x != 0.0)
            res["arms"][label2] = {"mean": L.mean([v[i] for i in ok]), "diff": dm, "se": dse, "n": dn, "discordant": disc, "provisional": disc < 30,
                                   "win": sum(1 for i in ok if v[i] > 0) / len(ok),
                                   "separated": (None if not dse else ("+" if dm > 2 * dse else ("-" if dm < -2 * dse else "0")))}
        return res
    for (u, lane, size, fam), c in cells.items():
        # per cell: whole, split halves by slot (tails-era rows only), tiers
        n = len(c["mint"])
        if n == 0: continue
        med_here = sorted(c["s"])[n // 2]
        views = {"all": lambda i: True, "first_half": lambda i, m_=med_here: c["s"][i] < m_, "second_half": lambda i, m_=med_here: c["s"][i] >= m_,
                 "pre_v1": lambda i: c["s"][i] < V1}
        tiers = collections.Counter(t for ts in c["tiers"] for t in ts)
        for t_, cnt_ in tiers.items():
            if cnt_ >= 30: views[t_] = lambda i, t2=t_: t2 in c["tiers"][i]
        out["cells"][f"{u}|{lane}|{size}|{fam}"] = {v: summarise(c, f, v) for v, f in views.items()}
        # cell-level censoring / fired shares
        out["cells"][f"{u}|{lane}|{size}|{fam}"]["shares"] = {a: {"censored": c["cens"][a] / n, "fired": c["fired"][a] / n, "sales_changed": c["sales_diff"][a] / n} for a in c["cens"]}
    # base tie sets per (universe, lane, size)
    out["base_tie_sets"] = {}
    for (u, lane, size, fam), c in cells.items():
        key = f"{u}|{lane}|{size}"
        out["base_tie_sets"].setdefault(key, {})[fam] = None
    for key in list(out["base_tie_sets"]):
        u, lane, size = key.split("|"); size = float(size)
        fams = {fam: cells[(u, lane, size, fam)] for fam in FAM_NAMES if (u, lane, size, fam) in cells}
        if not fams: continue
        # align rows: all families share the same row order in a cell (same joins)
        n = min(len(c["mint"]) for c in fams.values())
        vals = {fam: [c["arms"]["base"][i] for i in range(n)] for fam, c in fams.items()}
        anyc = next(iter(fams.values()))
        out["base_tie_sets"][key] = L.tie_set(vals, [anyc["mint"][i] for i in range(n)])
        for arm in ("base_protect", "skip_price_only", "skip_all_slot", "skip_all_slot_cap1"):
            vals2 = {fam: [c["arms"][arm][i] for i in range(n)] for fam, c in fams.items()}
            out["base_tie_sets"][key + "|" + arm] = L.tie_set(vals2, [anyc["mint"][i] for i in range(n)])
    json.dump(out, open(os.path.join(D, "tails_replay_result.json"), "w"), indent=1, default=str)
    # markdown
    with open(os.path.join(D, "RESULT_TABLES.md"), "w") as fh:
        fh.write("# Tails exit replay — every cell\n\nP&L per SOL. diff = arm − base on the same trades; SE two-way clustered (coin × wallet); disc = trades whose sales changed; cens = share hitting slot 90.\n\n")
        for key, views in out["cells"].items():
            fh.write(f"## {key}\n\n")
            for v, res in views.items():
                if v == "shares" or res is None: continue
                fh.write(f"**{v}**: n {res['n']}, coins {res['mints']}, entities {res['entities']}; base {res['base']['mean']:+.4f} ± {res['base']['se'] or 0:.4f} win {res['base']['win']:.2f}\n\n| arm | mean | diff ± SE | disc | win | sep |\n|---|---|---|---|---|---|\n")
                for a, d in res["arms"].items():
                    fh.write(f"| {a} | {d['mean']:+.4f} | {d['diff']:+.4f} ± {d['se'] or 0:.4f}{' (prov)' if d['provisional'] else ''} | {d['discordant']} | {d['win']:.2f} | {d['separated']} |\n")
                fh.write("\n")
            sh = views["shares"]; fh.write("censored / fired shares: " + ", ".join(f"{a}: {x['censored']:.2f}/{x['fired']:.2f}" for a, x in sh.items()) + "\n\n")
    print(f"DONE {time.time()-t0:.0f}s cells {len(out['cells'])}")

if __name__ == "__main__":
    main()
