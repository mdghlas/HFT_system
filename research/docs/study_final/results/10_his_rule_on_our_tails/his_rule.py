#!/usr/bin/env python3
"""B.6 — the target's exit strategy replayed on our follow-list tails, against the fixed strategies.

His strategy = one base schedule per exit type (D, L40, L35, L30) read from the DERIVE half of his positions
(09_target_exits/exits_result.json median_entry_slot; 07_target_positions/positions.jsonl): first-sell delay
(modal slots after entry), chunk shares (modal share of the remaining tokens per chunk, converted to units of the
original position), tick spacing (modal gap), plus the late-sell condition from B.5 (the confirm-half tie-set leader
if CONFIRMED, else "price >= 1.10 x previous chunk OR per-slot net buying > 0"). Our triggers carry no signal id, so
the Q2 assignment cannot be applied to them: every type is replayed on every row, and "his_mix" weights the four
types by their share among his derive-half positions of the same lane (creation snipes -> lane C, copies -> lane W).

Entry: our fill at position 1 right behind the trigger, 1, 2 and 3 SOL priced through the curve, 1.25% fee each side,
study tips (studylib). Rows: the same universe as 06 (deployed list at the stop; registered-before-median wallets
judged after it), tails era, age-0 lane-W rows excluded. The condition is evaluated only with information up to the
tick (the volume median is the running median since entry, not the whole-position median 09 used descriptively).
Arms per his family: base, +cond (defers while the condition holds), +cond cap 1 (one deferral), +protect (sell
all on the lead's or creator's >= 0.5 SOL sell). Fixed comparators on the same rows: 06's families, base arm.
Split: our tails in half by trigger slot within each cell; every figure carries n, two-way clustered SE
(coin x wallet/creator), win rate, fired share, censored share at slot 90; tie sets at 2 SE, never an argmax.
One pass over rows (compact arrays), one pass over tails, replay on the fly. Output: his_rule_result.json, RESULT.md.
"""
import gzip, json, os, sys, time, math, array, collections, statistics
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); DL = os.path.join(RES, "00_data_layer")
sys.path.insert(0, RES); sys.path.insert(0, os.path.join(RES, "06_tails_exit_replay"))
import studylib as L
import tails_replay as T          # replay(), FAM, _prep, load_universes, constants (module main() is guarded)

SP = T.SP; UNI = T.UNI; MED = T.MED; WFROM = T.WFROM; V1 = T.V1; SIZES = T.SIZES; K1 = T.K1
EX = json.load(open(os.path.join(RES, "09_target_exits", "exits_result.json")))
POS = [json.loads(l) for l in open(os.path.join(RES, "07_target_positions", "positions.jsonl"))]
LAM_U = 1_000_000   # rows' buys/sells are in 1e-6 SOL units
AGE_SEL = os.environ.get("AGE_SEL", ""); SUF = ("_" + AGE_SEL) if AGE_SEL else ""

# ---------------------------------------------------------------- his schedules from the derive half
def his_schedules():
    med = EX["median_entry_slot"]
    der = [p for p in POS if p["entry_venue"] == "pump_curve" and not p["unclosed"] and not p["reentry"] and p["chunks"]
           and p["quote_mint"] in ("SOL", None) and p["entry_slot"] < med and p["exit_type"] in ("D", "L40", "L35", "L30")]
    sched = {}; shares_by_lane = {}
    for t in ("D", "L40", "L35", "L30"):
        ps = [p for p in der if p["exit_type"] == t]
        if len(ps) < 30: continue
        first_delay = collections.Counter(p["chunks"][0]["slot"] - p["entry_slot"] for p in ps).most_common(1)[0][0]
        n_chunks = collections.Counter(p["n_chunks"] for p in ps).most_common(1)[0][0]
        gaps = [c2["slot"] - c1["slot"] for p in ps for c1, c2 in zip(p["chunks"], p["chunks"][1:])]
        gap = collections.Counter(gaps).most_common(1)[0][0] if gaps else 8
        # modal share of the remaining tokens at chunk i (rounded to 5 points), over positions with that chunk
        rem_shares = []
        for i in range(n_chunks - 1):
            xs = [round((p["chunks"][i]["share"] or 0) * 20) * 5 for p in ps if len(p["chunks"]) > i and p["chunks"][i]["share"] is not None]
            rem_shares.append(collections.Counter(xs).most_common(1)[0][0] if xs else 100)
        # convert to units of the original position
        chunks = []; remaining = 100.0; due = max(1, first_delay)
        for i, sh in enumerate(rem_shares):
            sold = remaining * sh / 100.0; chunks.append((due, max(1, int(round(sold))))); remaining -= sold; due += gap
        chunks.append((due, "rest"))
        if n_chunks == 1: chunks = [(max(1, first_delay), 100)]
        sched[t] = {"chunks": chunks, "n_positions": len(ps), "first_delay_mode": first_delay, "n_chunks_mode": n_chunks, "gap_mode": gap, "remaining_shares_mode": rem_shares}
    for lane, lanes in (("C", (0, 1)), ("W", (16,))):
        ps = [p for p in der if p["entry_lane"] in lanes]; c = collections.Counter(p["exit_type"] for p in ps); n = sum(c.values())
        shares_by_lane[lane] = {t: c[t] / n for t in sched} if n else {}
    return sched, shares_by_lane, med, len(der)

# ---------------------------------------------------------------- the late-sell condition from B.5
def condition_spec():
    late = EX["B5_late_sell_condition"]; ts = late.get("tie_set_confirm") or {}
    lead = ts.get("leader"); v = late["candidates"].get(lead, {}).get("verdict") if lead else None
    if lead and v == "CONFIRMED": return lead, f"B.5 confirm-half tie-set leader, CONFIRMED: {lead} (tie set {ts.get('members')})"
    return "P3_P1_or_P2", f"nothing CONFIRMED in B.5 (leader {lead}: {v}); the declared fallback price>=1.10xprev OR per-slot net buying>0"

class S2:
    """the market series a replay needs, plus the per-slot vectors the condition reads; ints in arrays"""
    __slots__ = ("vs", "vt", "pre_all", "pre_net", "k_protect", "k_complete", "fill", "lane", "m", "s", "addr", "hor", "buys", "vol", "lead", "cre", "net")
    def __init__(self, c, t):
        vs = c["vs"] + array.array("q", (int(x) for x in t["vs_end_k"])); vt = c["vt"] + array.array("q", (int(x) for x in t["vt_end_k"]))
        ba = c["ba"] + array.array("q", (int(x or 0) for x in t["buys_all_u"])); sa = c["sa"] + array.array("q", (int(x or 0) for x in t["sells_all_u"]))
        nl = c["nl"] + array.array("q", (int(x or 0) for x in t["net_lam_k"])); ls = c["ls"] + array.array("q", (int(x or 0) for x in t["lead_sell_lam_k"])); cs = c["cs"] + array.array("q", (int(x or 0) for x in t["creator_sell_lam_k"]))
        n = len(vs); self.vs = vs; self.vt = vt; self.hor = n - 1
        pa = array.array("q", [0] * n); pn = array.array("q", [0] * n); kp = None
        for k in range(1, n):
            pa[k] = pa[k - 1] + (ba[k] - sa[k]); pn[k] = pn[k - 1] + nl[k]
            if kp is None and (ls[k] >= T.HALF_LAM or cs[k] >= T.HALF_LAM): kp = k
        self.pre_all = pa; self.pre_net = pn; self.k_protect = kp
        cs_ = t.get("complete_slot"); self.k_complete = (cs_ - c["s"]) if cs_ else (20 if c["complete_20"] else None)
        self.fill = c["fill"]; self.lane = c["lane"]; self.m = c["m"]; self.s = c["s"]; self.addr = c["addr"]
        self.buys = ba; self.vol = array.array("q", (ba[k] + sa[k] for k in range(n))); self.lead = ls; self.cre = cs; self.net = nl

def make_hook(S, cond):
    """returns hooks(k, kref, landed, by_price) -> True to defer this tick. Only information up to slot k."""
    def p2(k): return S.net[k] > 0
    def allf(k): return (S.pre_all[k] - S.pre_all[k - 1]) > 0 if k >= 1 else False
    def large(k): return any(S.buys[j] >= LAM_U for j in range(max(0, k - 2), k + 1))
    def volmed(k):
        w = [sum(S.vol[max(0, j - 2):j + 1]) for j in range(1, k + 1)]
        return sum(S.vol[max(0, k - 2):k + 1]) > (statistics.median(w) if w else 0)
    def leads(k): return any(S.lead[j] > 0 for j in range(max(0, k - 2), k + 1))
    def cres(k): return any(S.cre[j] > 0 for j in range(max(0, k - 2), k + 1))
    def t30(k): return k >= 30
    table = {"P1_price_ge_110_prev_chunk": lambda k, bp: bp, "P2_flow_slot_positive": lambda k, bp: p2(k), "c_all_flow_positive": lambda k, bp: allf(k),
             "c_large_buy_last3": lambda k, bp: large(k), "c_volume_last3_above_median": lambda k, bp: volmed(k), "c_lead_sold_last3": lambda k, bp: leads(k),
             "c_creator_sold_last3": lambda k, bp: cres(k), "c_time_since_entry_ge30": lambda k, bp: t30(k), "P3_P1_or_P2": lambda k, bp: bp or p2(k)}
    f = table[cond]
    def hooks(k, kref, landed, by_price): return bool(f(k, by_price))
    return hooks

def main():
    t0 = time.time()
    sched, shares_by_lane, med_his, n_der = his_schedules(); cond, cond_note = condition_spec()
    print("his schedules:", json.dumps(sched), "\nlane mix:", shares_by_lane, "\ncondition:", cond, "-", cond_note, flush=True)
    HIS = {f"his_{t}": T._prep(v["chunks"]) for t, v in sched.items()}
    T.FAM.update(HIS)
    FIXED = ["flip", "hold5", "hold6", "hold7", "twap", "20x5", "17x5_15", "35_30_30", "40late", "quick35_t1", "late60"]
    # arms: (label, fam, protect, use_cond, cap)
    ARMS = []
    for h in HIS: ARMS += [(f"{h}", h, False, False, None), (f"{h}+cond", h, False, True, None), (f"{h}+cond_cap1", h, False, True, 1), (f"{h}+protect", h, True, False, None), (f"{h}+cond+protect", h, True, True, None)]
    for f in FIXED: ARMS.append((f, f, False, False, None))
    ARMS.append(("hold6+cond", "hold6", False, True, None)); ARMS.append(("flip+cond", "flip", False, True, None))
    labels = [a[0] for a in ARMS]
    fl_w, fl_c, first, meta, reg_meta = T.load_universes()
    def membership(r):
        out = []; role = "creator" if r["lane"] == "C" else "wallet"; addr = r["creator"] if r["lane"] == "C" else r["lead_u"]
        if (role == "wallet" and addr in fl_w) or (role == "creator" and addr in fl_c):
            m = meta.get((role, addr), {}); out.append(("deployed", [f"group:{m.get('group')}", f"class:{m.get('class')}", f"stable:{str(m.get('stable')).lower()}", f"conf:{m.get('conf')}"]))
        fr = first.get(f"{role}:{addr}")
        if fr is not None and fr < MED and r["s"] > MED:
            m = reg_meta.get((role, addr), {}); out.append(("split", [f"class:{m.get('class')}", f"stable:{str(m.get('stable')).lower()}", f"conf:{m.get('conf')}"]))
        return out
    # pass 1: compact candidates
    cands = {}; counts = collections.Counter()
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line)
            if not r["in_scope"] or r["s"] < WFROM or r["s"] < SP["tails_from"]["slot"]: continue
            # AGE_SEL (env): "" = the plan's row set (lane W age >= 1; note: this also drops unknown-age rows, as 06 did);
            # "age0" = ONLY lane-W rows at age 0 (the coin's creation slot: the target's lane 1); exploratory, declared 2026-09-16 22:40 UTC.
            if AGE_SEL == "age0":
                if r["lane"] != "W" or r.get("age") != 0: continue
            elif r["lane"] == "W" and ((r.get("age") or 0) < 1): counts["age0_skipped"] += 1; continue
            mem = membership(r)
            if not mem: continue
            p1 = (r.get("positions") or {}).get("1", {})
            if not p1.get("vs"): counts["no_position_1"] += 1; continue
            A = lambda key: array.array("q", (int(x or 0) for x in r[key]))
            cands[(r["lane"], r["m"], r["s"], r["lead_u"], r["lead_txi"])] = {
                "vs": A("vs_end_k"), "vt": A("vt_end_k"), "ba": A("buys_all_u"), "sa": A("sells_all_u"), "nl": A("net_lam_k"), "ls": A("lead_sell_lam_k"), "cs": A("creator_sell_lam_k"),
                "fill": (p1["vs"], p1["vt"], p1.get("G_lam") or 0, p1.get("F5_lam") or 0), "lane": r["lane"], "m": r["m"], "s": r["s"],
                "addr": r["creator"] if r["lane"] == "C" else r["lead_u"], "complete_20": bool(r.get("complete_20")), "mem": mem}
            counts["candidate_rows"] += 1
    print(f"candidates {len(cands):,} {dict(counts)} {time.time()-t0:.0f}s", flush=True)
    # pass 2: tails, replay on the fly
    cells = {}
    def cell(u, lane, size):
        k = (u, lane, size)
        if k not in cells:
            cells[k] = {"mint": [], "addr": [], "tiers": [], "s": [], "arms": {a: array.array("f") for a in labels + ["his_mix"]},
                        "cens": collections.Counter(), "fired": collections.Counter(), "n_def": collections.Counter()}
        return cells[k]
    n_join = 0
    with gzip.open(os.path.join(DL, "tails_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            t = json.loads(line); key = (t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])
            c = cands.pop(key, None)
            if c is None: continue
            n_join += 1; S = S2(c, t); hook = make_hook(S, cond)
            for size in SIZES:
                res = {}
                for (label, fam, prot, use_cond, cap) in ARMS:
                    res[label] = T.replay(S, size, fam, prot, None, None, cap, False, hooks=(hook if use_cond else None))
                if res["flip"] is None: counts["fill_impossible"] += 1; continue
                mix = shares_by_lane.get(S.lane, {})
                for u, tiers in c["mem"]:
                    cc = cell(u, S.lane, size)
                    cc["mint"].append(S.m); cc["addr"].append(S.addr); cc["tiers"].append(tiers); cc["s"].append(S.s)
                    for label in labels:
                        x = res[label]; cc["arms"][label].append((x["pnl"] / size) if x else float("nan"))
                        if x: cc["cens"][label] += x["censored"]; cc["fired"][label] += 1 if x["n_def"] > 0 else 0; cc["n_def"][label] += x["n_def"]
                    m = sum(mix.get(tname, 0) * (res[f"his_{tname}+cond"]["pnl"] / size) for tname in sched if res.get(f"his_{tname}+cond")) if mix else float("nan")
                    cc["arms"]["his_mix"].append(m)
            if n_join % 4000 == 0: print(f"joined {n_join:,} {time.time()-t0:.0f}s", flush=True)
    print(f"joined {n_join:,}; rows without a tail {len(cands):,}; {time.time()-t0:.0f}s", flush=True)
    # ---------------------------------------------------------------- report
    out = {"definition": __doc__, "his_schedules": sched, "his_lane_mix": shares_by_lane, "his_median_entry_slot": med_his, "his_derive_positions": n_der,
           "condition": cond, "condition_note": cond_note, "n_joined": n_join, "counts": dict(counts), "cells": {}}
    def summarise(c, idx):
        if len(idx) < 30: return None
        g1 = [c["mint"][i] for i in idx]; g2 = [c["addr"][i] for i in idx]
        vals = {}
        for a in c["arms"]:
            v = [c["arms"][a][i] for i in idx]
            if all(x == x for x in v): vals[a] = v
        res = {"n": len(idx), "mints": len(set(g1)), "entities": len(set(g2)), "arms": {}}
        for a, v in vals.items():
            m, se, n, G = L.cr1_mean_2way(v, g1, g2)
            res["arms"][a] = {"mean": m, "se": se, "win": sum(1 for x in v if x > 0) / n}
        # his families (+cond) against flip, and against the fixed leader; paired
        fixed = {a: vals[a] for a in FIXED if a in vals}
        ts_fixed = L.tie_set(fixed, g1); res["fixed_tie_set"] = ts_fixed
        his_all = {a: vals[a] for a in vals if a.startswith("his_")}
        ts_his = L.tie_set(his_all, g1); res["his_tie_set"] = ts_his
        ts_all = L.tie_set(vals, g1); res["all_tie_set"] = {"leader": ts_all["leader"], "tie_set": ts_all["tie_set"]}
        lead_f = ts_fixed["leader"]
        res["his_vs_fixed_leader"] = {}
        for a in his_all:
            p = L.paired(vals[a], vals[lead_f], g1)
            res["his_vs_fixed_leader"][a] = {"fixed_leader": lead_f, "diff": p["mean"], "se": p["se"], "discordant": p["discordant"], "provisional": p["discordant"] < 30,
                                             "separated": (None if not p["se"] else ("+" if p["mean"] > 2 * p["se"] else ("-" if p["mean"] < -2 * p["se"] else "0")))}
        res["cond_effect"] = {}
        for h in HIS:
            if h in vals and f"{h}+cond" in vals:
                p = L.paired(vals[f"{h}+cond"], vals[h], g1); p1 = L.paired(vals[f"{h}+cond_cap1"], vals[h], g1) if f"{h}+cond_cap1" in vals else None
                res["cond_effect"][h] = {"cond_minus_base": {"diff": p["mean"], "se": p["se"], "discordant": p["discordant"]},
                                         "cap1_minus_base": ({"diff": p1["mean"], "se": p1["se"], "discordant": p1["discordant"]} if p1 else None)}
        for a in ("hold6", "flip"):
            if a in vals and f"{a}+cond" in vals:
                p = L.paired(vals[f"{a}+cond"], vals[a], g1); res["cond_effect"][a] = {"cond_minus_base": {"diff": p["mean"], "se": p["se"], "discordant": p["discordant"]}}
        return res
    for (u, lane, size), c in cells.items():
        n = len(c["mint"])
        if n == 0: continue
        med_here = sorted(c["s"])[n // 2]
        views = {"all": [i for i in range(n)], "first_half": [i for i in range(n) if c["s"][i] < med_here], "second_half": [i for i in range(n) if c["s"][i] >= med_here],
                 "pre_v1": [i for i in range(n) if c["s"][i] < V1]}
        tiers = collections.Counter(t for ts in c["tiers"] for t in ts)
        for t_, cnt_ in tiers.items():
            if cnt_ >= 30: views[t_] = [i for i in range(n) if t_ in c["tiers"][i]]
        key = f"{u}|{lane}|{size}"
        out["cells"][key] = {v: summarise(c, idx) for v, idx in views.items()}
        out["cells"][key]["shares"] = {a: {"censored": c["cens"][a] / n, "fired": c["fired"][a] / n, "deferrals_per_row": c["n_def"][a] / n} for a in labels}
        print(f"cell {key} n {n} done {time.time()-t0:.0f}s", flush=True)
    json.dump(out, open(os.path.join(D, f"his_rule_result{SUF}.json"), "w"), indent=1, default=str)
    # markdown
    with open(os.path.join(D, f"RESULT{SUF}.md"), "w") as fh:
        fh.write("# His exit rule on our follow-list tails (B.6)\n\n")
        fh.write(f"Condition used: **{cond}** — {cond_note}.\n\nHis schedules (derive half of his positions, n {n_der}, median entry slot {med_his}):\n\n")
        for t_, v in sched.items(): fh.write(f"- {t_}: chunks {v['chunks']} (n {v['n_positions']}, first-sell delay mode {v['first_delay_mode']}, chunks mode {v['n_chunks_mode']}, gap mode {v['gap_mode']})\n")
        fh.write(f"\nLane mix of his exit types (derive half): {json.dumps(shares_by_lane)}\n\n")
        fh.write("P&L per SOL at position 1; SE two-way clustered (coin × wallet/creator); 'his_mix' = his four types with the condition, weighted by his lane mix. "
                 "diff = his family − the fixed leader on the same rows. cond − base = what the late-sell condition adds to his base schedule.\n\n")
        for key, views in out["cells"].items():
            fh.write(f"## {key}\n\n")
            for v, res in views.items():
                if v == "shares" or res is None: continue
                fh.write(f"**{v}**: n {res['n']}, coins {res['mints']}, entities {res['entities']}. Fixed tie set: {res['fixed_tie_set']['tie_set']} (leader {res['fixed_tie_set']['leader']}); "
                         f"his tie set: {res['his_tie_set']['tie_set']} (leader {res['his_tie_set']['leader']}); overall leader {res['all_tie_set']['leader']}, overall tie set {res['all_tie_set']['tie_set']}.\n\n")
                fh.write("| arm | mean/SOL ± SE | win | vs fixed leader ± SE | disc | sep |\n|---|---|---|---|---|---|\n")
                for a, d in sorted(res["arms"].items(), key=lambda kv: -kv[1]["mean"]):
                    hv = res["his_vs_fixed_leader"].get(a)
                    fh.write(f"| {a} | {d['mean']:+.4f} ± {d['se'] or 0:.4f} | {d['win']:.2f} | " + (f"{hv['diff']:+.4f} ± {hv['se'] or 0:.4f}{' (prov)' if hv['provisional'] else ''} | {hv['discordant']} | {hv['separated']} |" if hv else " | | |") + "\n")
                fh.write("\ncondition effect: " + "; ".join(f"{h}: cond−base {e['cond_minus_base']['diff']:+.4f} ± {e['cond_minus_base']['se'] or 0:.4f} (disc {e['cond_minus_base']['discordant']})" + (f", cap1 {e['cap1_minus_base']['diff']:+.4f} ± {e['cap1_minus_base']['se'] or 0:.4f}" if e.get('cap1_minus_base') else "") for h, e in res["cond_effect"].items()) + "\n\n")
            sh = views["shares"]; fh.write("censored at 90 / condition fired / deferrals per row: " + ", ".join(f"{a} {x['censored']:.2f}/{x['fired']:.2f}/{x['deferrals_per_row']:.2f}" for a, x in sh.items() if "cond" in a or a in ("flip", "hold6")) + "\n\n")
    print(f"DONE {time.time()-t0:.0f}s cells {len(out['cells'])}", flush=True)

if __name__ == "__main__":
    main()
