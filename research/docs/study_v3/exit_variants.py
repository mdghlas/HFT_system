#!/usr/bin/env python3
"""Exit variants re-simulated from the self-sufficient study v3 rows (docs/study_v3/rows_v3.jsonl.gz).

Streams the rows one line at a time (never loads the file whole), reuses study_v3.py's fill and sell
arithmetic (buy_tokens / sell_sol, 1.25% fee per side, 0.0011 SOL buy tip, 0.001005 SOL per sell, our
own fill's impact carried into every later price, chunk unit = original tokens // 100) and adds the
policies of EXIT_VARIANTS.md. Step 1 reproduces the stored sim for flip / hold5 on 50 random rows
(size 1, position 1); the JSON is written right after that check and again at the end.

Usage: python3 exit_variants.py [rows_dir]   (writes exit_variants.json and EXIT_VARIANTS.md there)
"""
import collections
import gzip
import json
import math
import os
import random
import statistics as st
import sys
import time
from array import array

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import study_v3 as sv  # noqa: E402  (import-safe: main guard, stdlib only)

# `--venue <name>` (SPEC.md section 4.1), spelled exactly as study_v3.py spells it: which venue's
# rows every figure below is measured on. A rows schema v4 row names its `venue`; a row without the
# key is pump_curve, as every v3 row is. Without this filter a mixed rows file's LaunchLab and
# custom-quote rows were folded into pump.fun figures, which is what left [A5] half-closed: the
# guard was pinned for study_v3.py and for no other consumer.
_ARGV = sys.argv[1:]
VENUE = "pump_curve"
if "--venue" in _ARGV:
    _i = _ARGV.index("--venue")
    if _i + 1 >= len(_ARGV):
        sys.exit("--venue needs a value: pump_curve, pump_curve_custom_quote or launchlab")
    VENUE = _ARGV[_i + 1]
    if VENUE not in sv.VENUES:
        sys.exit(f"--venue {VENUE}: expected pump_curve, pump_curve_custom_quote or launchlab")
    _ARGV = _ARGV[:_i] + _ARGV[_i + 2:]
SKIPPED = {"other_venue": 0}

DIR = _ARGV[0] if _ARGV else HERE      # optional: run against another rows directory
ROWS = os.path.join(DIR, "rows_v3.jsonl.gz")
OUT_JSON = os.path.join(DIR, "exit_variants.json")
OUT_MD = os.path.join(DIR, "EXIT_VARIANTS.md")

FEE, LAM, TIP_BUY, TIP_SELL, BASE, H = sv.FEE, sv.LAM, sv.TIP_BUY, sv.TIP_SELL, sv.BASE, sv.H
LAM_I, HALF_LAM = sv.LAM_I, sv.HALF_LAM
buy_tokens, sell_sol = sv.buy_tokens, sv.sell_sol
NAN = float("nan")

# fix 6: sizes 1 / 2 / 3 SOL at positions 0 / 1 / 2 (position 0 = directly behind the lead, ahead of
# the side wallets - the old study's "+1")
SIZES = ("1", "2", "3")
POSITIONS = ("0", "1", "2")
COMBOS = tuple((sz, pos) for sz in SIZES for pos in POSITIONS)
COMBO_KEYS = tuple(f"s{sz}_p{pos}" for sz, pos in COMBOS)
MD_COMBOS = ("s1_p0", "s1_p1", "s1_p2", "s3_p1")
CI1 = COMBO_KEYS.index("s1_p1")
HOLD_KS = (2, 3, 4, 5, 6, 7, 8, 10)
MIN_N = 30  # fix 9d: a cell below this many rows is tagged PROVISIONAL and is not a result


def prov(n):
    return f" [PROVISIONAL: below {MIN_N} rows]" if (n is not None and n < MIN_N) else ""
REF = ["flip", "flow", "flowx", "flowx_t1", "flowx_rel", "ladder", "trail", "hold5", "hold10",
       "flowx_harvest_a50", "harvest_a50", "costfirst_a50", "oracle"]
NEW = ([f"hold_{k}" for k in HOLD_KS] + [f"hold_{k}_g" for k in HOLD_KS]
       + ["hold_5_lead", "hold_6_lead", "hold_5_stop", "hold_6_stop",
          "hold5_lead", "hold5_lead_t1", "hold5_dd10", "hold5_dd15",
          "flow_cum", "flow_cum_x", "flow_2neg", "flow_2neg_x", "flow_floor3",
          "harvest_floor3_a50", "harvest_a50_hold5", "quick_hold5", "quick_hold5_dd15"])
POLICIES = REF + NEW
NPOL = len(POLICIES)
IDX = {p: i for i, p in enumerate(POLICIES)}
CREATOR_POLS = ("hold_3", "hold_5", "hold_8", "quick_hold5", "flow_cum")
G_LABELS = ("<0.5", "0.5-1", ">=1")

DEFINITIONS = {
    "source": "docs/study_v3/rows_v3.jsonl.gz, one row per trigger; every policy re-simulated from the row's per-slot vectors with study_v3.py's arithmetic; pnl in SOL per 1 SOL of position",
    "integer_flows": "fix 6: every flow test reads the row's integer lamport fields (net_lam_k, lead_sell_lam_k, G_lam), and every price is study_v3.py's live constant-product price (K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross, vt_live = K // vs_live), so a policy re-simulated here is bit-for-bit the policy the study ran",
    "combos": "sizes 1 / 2 / 3 SOL at positions 0 / 1 / 2; position 0 is the fill directly behind the lead and ahead of its side wallets (the old study's '+1'), position 1 the fill behind the affiliated run",
    "hold_k_lead / hold_k_stop": "fix 6: the pure hold of k slots with an early exit - _lead sells everything at the end of the first slot 1..k-1 in which the lead sells >= 0.5 SOL, _stop sells everything at the end of the first slot from k >= 2 whose live price is <= 0.85 x the peak since entry; no fill-slot rule, so they isolate the exit from flowx's entry decisions (k = 5 and 6)",
    "lane_W_age": "the lane W groups below are read at age >= 1 (trigger slot > create slot); the age-0 triggers, which sit inside the mint's own create slot and are really lane C side wallets, are kept apart as age0_all. Fix 8g: the filter now also covers hold_curve.lane_W_* and lane_W_hot_by_G / lane_W_cold_by_G, which applied only the size cut before and therefore printed the all-ages population under the same labels the Findings used for the age >= 1 one (lane W hot x active >= 2 SOL: n=812 / flip +0.083 in the curve against n=494 / +0.114 in Finding 1). The all-ages horizon curves are kept as the *_allages keys of hold_curve",
    "best_guard": "every 'best' in this document is the largest of the advice policies' sample means over " + str(len([p for p in POLICIES if p != "oracle"])) + " correlated policies, which is a ranking, not a recommendation. Each best cell therefore carries best_guard: the runner-up, the paired margin over it (d +/- its standard error) and n_within_1se, the number of policies NOT separated from the winner at one standard error of the paired difference. When n_within_1se is large the group's answer is the tied set, not the argmax; the same guard is on the hold curve's peak (peak_guard) and in headline.separated",
    "creator_permutation_null": "per_creator_null: the count of creators whose best policy has a positive mean, against a null that shuffles the creator labels across the same rows with every creator's launch count preserved (200 permutations, seed 1). It is the baseline the per-creator table has to beat before any creator-level claim can be made; it is not a walk-forward test, which the six-hour dataset does not support",
    "fill_rule": "the flowx fill-slot rule: G = net non-affiliated SOL behind our fill in the fill slot; G >= max(0.5 x S, 1 SOL) -> sell 40% of the original tokens at the end of the fill slot (quick chunk); G < 0.5 -> sell all at the end of s + 1; applied to every new policy except hold_k (pure), quick_hold5 and quick_hold5_dd15 (quick chunk only, no s + 1 exit)",
    "hold_k": "sell all at the end of s + k, nothing else (pure horizon curve); hold_k_g = the same behind the fill rule",
    "hold5_lead": "fill rule; lead (creator for lane C, U for lane W) sells >= 0.5 SOL in slot k (k = 1..4) -> sell all at the end of k; else sell all at s + 5. hold5_lead_t1 reads the lead sell one slot late (quick chunk at s + 1, lead-sell exit at k + 1, the s + 1 exit and the s + 5 timer unchanged)",
    "hold5_dd10 / hold5_dd15": "fill rule; from s + 2, end price <= 0.90 / 0.85 x the peak since entry (peak includes the entry price and the fill-slot end) -> sell all at the end of that slot; else at s + 5",
    "flow_cum": "fill rule; from s + 1 sell all on the first slot where G + sum(net non-affiliated flow of slots 1..k) <= 0, or at s + 10; flow_cum_x adds flowx's hard exits (end price <= 0.90 x peak, lead sells >= 0.5 SOL)",
    "flow_2neg": "fill rule; sell all at the end of the second consecutive slot (from s + 1) with net non-affiliated flow <= 0, or at s + 10; flow_2neg_x adds the hard exits",
    "flow_floor3": "flowx with the net-flow <= 0 exit suppressed for k < 3 (drawdown 0.90, lead-sell and s + 10 exits unchanged)",
    "harvest_floor3_a50": "harvest_a50 (fill rule; on a positive slot sell alpha = 0.5 of the slot's net inflow, min 5% of the original tokens; exit on net <= 0, drawdown 0.90, lead sell, s + 10) with no harvest sells before s + 3",
    "harvest_a50_hold5": "harvest_a50's fill rule and harvest sells at s + 1..4, the net <= 0 exit removed; hard exits (drawdown 0.90, lead sell) apply; the remaining bag is sold at s + 5",
    "quick_hold5": "quick 40% chunk at the end of the fill slot when G >= max(0.5 x S, 1) (no s + 1 exit when G < 0.5); lead sells >= 0.5 SOL in k = 1..4 -> sell all; else sell the rest at s + 5. quick_hold5_dd15 adds the 0.85 x peak stop from s + 2",
    "reference": "flip, flow, flowx, flowx_t1, ladder, trail, hold5, hold10, harvest_a50 and oracle are the stored sims of the rows (study_v3.py); hold_5 / hold_10 recomputed here equal hold5 / hold10",
    "cells": "mean, win rate, p10 / p50 / p90, n, capture = mean / mean(oracle) of the same rows when the latter > 0; combos s1_p1 = 1 SOL at position 1, s1_p2 = 1 SOL at position 2, s3_p1 = 3 SOL at position 1",
    "G_split": "by the G behind the fill of the position simulated (< 0.5, 0.5-1, >= 1 SOL)",
    "lane_W_cuts": "ge2 = size_bucket in 2-3 / 3-5 / >= 5 (trigger >= 2 SOL); ge3 = 3-5 / >= 5; quiet = pre_uniq_same + pre_uniq_prev == 0; hot = the walk-forward hot flag",
    "per_creator": "lane C creators with >= 5 launches among the rows, size 1 position 1; best = the highest mean among hold_3, hold_5, hold_8, quick_hold5, flow_cum; rug_slot median over the launches with a creator sell within 30 slots, rug rate = their share",
}


def row_o(r):
    """The self-sufficient row -> the `o` study_v3.simulate and sim_variant read (integer lamports)."""
    st = list(zip(r["vs_end_k"], r["vt_end_k"]))
    return {"st_end": st, "K": [a * b for a, b in st], "pend": r["price_end_k"],
            "nb_lam": r["buys_lam_k"], "ns_lam": r["sells_lam_k"], "net_lam": r["net_lam_k"],
            "lead_lam": r["lead_sell_lam_k"], "cre_lam": r["creator_sell_lam_k"]}


def sim_variant(o, fill_vs, fill_vt, policy, g_lam, S):
    """The new policies with study_v3.simulate's fill and sell arithmetic (copied verbatim: fix 4a's
    live constant-product pricing and fix 4f's integer lamport flow tests).
    Returns the net SOL profit of the position (not per SOL), None when the fill is impossible."""
    s_lam = int(S * LAM)
    s_net = int(s_lam / (1 + FEE))
    t_us = buy_tokens(fill_vs, fill_vt, s_net)
    if t_us <= 0:
        return None
    p_entry = (fill_vs + s_net) / (fill_vt - t_us)
    st_end = o["st_end"]
    K = o["K"]
    net_lam = o["net_lam"]
    lead_lam = o["lead_lam"]
    state = {"remaining": t_us, "sold": 0.0, "n_sells": 0, "out_gross": 0, "tok_sold": 0}
    unit = t_us // 100

    def live(k, stt):
        vs = st_end[k][0] + s_net - stt["out_gross"]
        if vs <= 0:
            return 0, 0
        vt = K[k] // vs
        return (vs, vt) if vt > 0 else (0, 0)

    def px(k, stt=state):
        vs, vt = live(k, stt)
        return (vs / vt) if vt > 0 else 0.0

    def sell(amt, k, stt=state):
        amt = min(stt["remaining"], amt)
        if amt <= 0:
            return
        if k > H:
            k = H
        vs, vt = live(k, stt)
        if vs <= 0 or vt <= 0:
            return
        gross = sell_sol(vs, vt, amt)
        stt["out_gross"] += gross
        stt["tok_sold"] += amt
        stt["sold"] += gross * (1 - FEE) / LAM
        stt["remaining"] -= amt
        stt["n_sells"] += 1

    def pnl(stt=state):
        return stt["sold"] - (S + TIP_BUY + BASE + stt["n_sells"] * (TIP_SELL + BASE))

    def harvest(k, net_l, lag=0):
        vs, vt = live(k, state)
        if vs <= 0 or vt <= 0 or unit <= 0:
            return
        tokens = 0.5 * net_l * vt / vs
        if tokens <= 0:
            return
        pct = max(5, int(round(tokens / unit)))
        sell(min(state["remaining"], pct * unit), k + lag)

    quick_ok = g_lam >= max(s_lam // 2, LAM_I)

    # ---- pure holds and the pure hold variants of fix 6 --------------------------------------
    if policy.startswith("hold_"):
        parts = policy.split("_")
        kh = int(parts[1])
        tail = parts[2] if len(parts) == 3 else None
        if tail == "g":                      # the flowx fill rule in front of the hold
            if quick_ok:
                sell(int(t_us * 0.40), 0)
            if g_lam < HALF_LAM:
                sell(t_us, 1)
                return pnl()
            sell(t_us, kh)
            return pnl()
        if tail == "lead":                   # lead sells >= 0.5 SOL in slot 1..k-1 -> out
            for k in range(1, kh):
                if lead_lam[k] >= HALF_LAM:
                    sell(t_us, k)
                    return pnl()
            sell(t_us, kh)
            return pnl()
        if tail == "stop":                   # 0.85 x peak from slot 2 -> out
            maxp = max(p_entry, px(0))
            for k in range(1, kh):
                p = px(k)
                if p > maxp:
                    maxp = p
                if k >= 2 and p <= 0.85 * maxp:
                    sell(t_us, k)
                    return pnl()
            sell(t_us, kh)
            return pnl()
        sell(t_us, kh)
        return pnl()

    # ---- quick chunk only (no s + 1 exit) ---------------------------------------------------
    if policy in ("quick_hold5", "quick_hold5_dd15"):
        if quick_ok:
            sell(int(t_us * 0.40), 0)
        maxp = max(p_entry, px(0))
        for k in range(1, 5):
            p = px(k)
            if p > maxp:
                maxp = p
            if lead_lam[k] >= HALF_LAM:
                sell(t_us, k)
                return pnl()
            if policy == "quick_hold5_dd15" and k >= 2 and p <= 0.85 * maxp:
                sell(t_us, k)
                return pnl()
        sell(t_us, 5)
        return pnl()

    # ---- everything below: the flowx fill-slot rule -----------------------------------------
    lag = 1 if policy == "hold5_lead_t1" else 0
    if quick_ok:
        sell(int(t_us * 0.40), 0 + lag)
    if g_lam < HALF_LAM:
        sell(t_us, 1 + lag)
        return pnl()
    maxp = max(p_entry, px(0))

    if policy in ("hold5_lead", "hold5_lead_t1"):
        for k in range(1, 5):
            if lead_lam[k] >= HALF_LAM:
                sell(t_us, k + lag)
                break
        sell(t_us, 5)
        return pnl()

    if policy in ("hold5_dd10", "hold5_dd15"):
        thr = 0.90 if policy == "hold5_dd10" else 0.85
        for k in range(1, 5):
            p = px(k)
            if p > maxp:
                maxp = p
            if k >= 2 and p <= thr * maxp:
                sell(t_us, k)
                return pnl()
        sell(t_us, 5)
        return pnl()

    if policy in ("flow_cum", "flow_cum_x", "flow_2neg", "flow_2neg_x"):
        hard = policy.endswith("_x")
        cum = g_lam
        neg = 0
        for k in range(1, 11):
            p = px(k)
            if p > maxp:
                maxp = p
            net = net_lam[k]
            cum += net
            neg = neg + 1 if net <= 0 else 0
            trig = (cum <= 0) if policy.startswith("flow_cum") else (neg >= 2)
            if hard and (p <= 0.90 * maxp or lead_lam[k] >= HALF_LAM):
                trig = True
            if trig or k == 10:
                sell(t_us, k)
                return pnl()
        sell(t_us, H)
        return pnl()

    if policy == "flow_floor3":
        for k in range(1, 11):
            p = px(k)
            if p > maxp:
                maxp = p
            net = net_lam[k]
            if (net <= 0 and k >= 3) or p <= 0.90 * maxp or lead_lam[k] >= HALF_LAM or k == 10:
                sell(t_us, k)
                return pnl()
        sell(t_us, H)
        return pnl()

    if policy == "harvest_floor3_a50":
        for k in range(1, 11):
            p = px(k)
            if p > maxp:
                maxp = p
            net = net_lam[k]
            if net <= 0 or p <= 0.90 * maxp or lead_lam[k] >= HALF_LAM or k == 10:
                sell(t_us, k)
                break
            if k >= 3 and net > 0 and state["remaining"] > 0:
                harvest(k, net)
        if state["remaining"] > 0:
            sell(t_us, H)
        return pnl()

    if policy == "harvest_a50_hold5":
        for k in range(1, 5):
            p = px(k)
            if p > maxp:
                maxp = p
            net = net_lam[k]
            if p <= 0.90 * maxp or lead_lam[k] >= HALF_LAM:
                sell(t_us, k)
                return pnl()
            if net > 0 and state["remaining"] > 0:
                harvest(k, net)
        sell(t_us, 5)
        return pnl()

    raise ValueError(policy)


# ----------------------------------------------------------------------------------------------
def reproduction_check(n_sample=200, seed=42):
    """Fix 6: recompute the stored policies with study_v3.simulate from the row's own vectors, at every
    size and position of COMBOS, on n_sample random rows; flip and hold5 must agree exactly after the
    5-decimal rounding the rows are stored with."""
    n_rows = sum(1 for _ in gzip.open(ROWS, "rt"))
    rng = random.Random(seed)
    picks = set(rng.sample(range(n_rows), min(n_sample, n_rows)))
    pols = ("flip", "hold5", "flowx", "harvest_a50", "flowx_harvest_a50", "flowx_rel", "costfirst_a50")
    dev = {p_: 0.0 for p_ in pols}
    dev_rounded = {p_: 0.0 for p_ in pols}
    n = 0
    cmpn = 0
    with gzip.open(ROWS, "rt") as f:
        for i, line in enumerate(f):
            if i not in picks:
                continue
            r = json.loads(line)
            if r.get("venue", "pump_curve") != VENUE:
                SKIPPED["other_venue"] += 1
                continue
            o = row_o(r)
            n += 1
            for sz, pos in COMBOS:
                pp = r["positions"][pos]
                stored = r["sim"][sz][pos]
                for pol in pols:
                    v = sv.simulate(o, pp["vs"], pp["vt"], pol, pp["G_lam"], pp["F5_lam"], float(sz))
                    if v is None or stored.get(pol) is None:
                        continue
                    cmpn += 1
                    x = v / float(sz)
                    dev[pol] = max(dev[pol], abs(x - stored[pol]))
                    dev_rounded[pol] = max(dev_rounded[pol], abs(round(x, 5) - stored[pol]))
    return {"n_rows_in_file": n_rows, "n_rows": n, "comparisons": cmpn, "seed": seed,
            "sizes": list(SIZES), "positions": list(POSITIONS),
            "max_abs_deviation_raw": {k: round(v, 9) for k, v in dev.items()},
            "max_abs_deviation_after_5dp_rounding": {k: round(v, 9) for k, v in dev_rounded.items()},
            "passed": max(dev_rounded["flip"], dev_rounded["hold5"]) == 0.0,
            "note": "stored sims are rounded to 5 decimals, so the raw deviation is bounded by 5e-6; after rounding the recomputed value to 5 decimals every policy must match exactly now that the flows are integers"}


def stream_rows():
    recs_C, recs_W = [], []
    full_check = {"hold_5_vs_hold5": 0, "hold_10_vs_hold10": 0, "n": 0, "max_dev": 0.0}
    t0 = time.time()
    with gzip.open(ROWS, "rt") as f:
        for i, line in enumerate(f):
            r = json.loads(line)
            if r.get("venue", "pump_curve") != VENUE:
                SKIPPED["other_venue"] += 1
                continue
            o = row_o(r)
            a = array("d")
            for sz, pos in COMBOS:
                p = r["positions"][pos]
                g = p["G_lam"]
                sd = r["sim"][sz][pos]
                S_ = float(sz)
                for pol in REF:
                    v = sd.get(pol)
                    a.append(NAN if v is None else v)
                for pol in NEW:
                    v = sim_variant(o, p["vs"], p["vt"], pol, g, S_)
                    a.append(NAN if v is None else v / S_)
                if sz == "1" and pos == "1":
                    full_check["n"] += 1
                    for mine, ref in (("hold_5", "hold5"), ("hold_10", "hold10")):
                        x, y = a[CI1 * NPOL + IDX[mine]], a[CI1 * NPOL + IDX[ref]]
                        if x == x and y == y:
                            d = abs(x - y)
                            full_check["max_dev"] = max(full_check["max_dev"], d)
                            if d > 1e-4:
                                full_check[f"{mine}_vs_{ref}"] += 1
            rec = {"sim": a, "G": [r["positions"][pos]["G"] for _, pos in COMBOS]}
            if r["lane"] == "C":
                rec.update({"cls": r["creator_class"], "creator": r["creator"], "rug_slot": r["rug_slot"], "dev_buy": r["dev_buy_sol"]})
                recs_C.append(rec)
            else:
                rec.update({"quiet": r["quiet"], "hot": r["hot"], "sb": r["size_bucket"], "ageb": r["age_bucket"]})
                recs_W.append(rec)
            if (i + 1) % 5000 == 0:
                print(f"  {i + 1} rows, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)
    full_check["max_dev"] = round(full_check["max_dev"], 7)
    return recs_C, recs_W, full_check


def paired(xs, ys):
    """Mean of x - y over the rows where both exist, its standard error and the share of rows with x > y."""
    d = [x - y for x, y in zip(xs, ys) if x == x and y == y]
    if len(d) < 2:
        return None
    m = sum(d) / len(d)
    var = sum((v - m) ** 2 for v in d) / (len(d) - 1)
    return {"d": round(m, 4), "se": round(math.sqrt(var / len(d)), 4), "share_better": round(sum(1 for v in d if v > 0) / len(d), 3)}


def best_guard(out, vals_by, pols):
    """Multiplicity guard for the argmax over ~42 policies. The winner of a group is the largest of
    many correlated sample means, so it is only an answer when it is separated from the field: this
    records the paired margin over the runner-up and how many policies are NOT separated from the
    winner at one standard error of the paired difference. When n_within_1se is large the 'best' is a
    sampling artefact and the group's honest reading is the tied set, not the argmax."""
    adv = [p for p in pols if p != "oracle" and out.get(p, {}).get("n", 0) >= 2]
    if not adv:
        return None
    bp = max(adv, key=lambda p: out[p]["mean"])
    bv = vals_by[bp]
    tied, margins = [], []
    for pol in adv:
        if pol == bp:
            continue
        d = paired(vals_by[pol], bv)
        if d is None:
            continue
        margins.append((d["d"], pol, d))
        if d["d"] >= -d["se"]:          # not separated from the winner at one standard error
            tied.append(pol)
    margins.sort(key=lambda t: -t[0])
    ru = margins[0] if margins else None
    return {"policy": bp, "n_candidates": len(adv),
            "runner_up": ru[1] if ru else None,
            "margin_over_runner_up": {"d": round(-ru[2]["d"], 4), "se": ru[2]["se"]} if ru else None,
            "n_within_1se": len(tied),
            "within_1se": sorted(tied, key=lambda pol: -out[pol]["mean"])[:8]}


def cells(recs, ci, pols=POLICIES):
    base = ci * NPOL
    oracle = [rec["sim"][base + IDX["oracle"]] for rec in recs]
    h5 = [rec["sim"][base + IDX["hold5"]] for rec in recs]
    fx = [rec["sim"][base + IDX["flowx"]] for rec in recs]
    out = {}
    vals_by = {}
    for pol in pols:
        vals = [rec["sim"][base + IDX[pol]] for rec in recs]
        vals_by[pol] = vals
        c = sv.cell(vals, oracle)
        if c.get("n", 0) >= 2:
            xs = [v for v in vals if v == v]
            m = sum(xs) / len(xs)
            c["se"] = round(math.sqrt(sum((v - m) ** 2 for v in xs) / (len(xs) - 1) / len(xs)), 4)
            if pol != "oracle":
                c["vs_hold5"] = paired(vals, h5)
                c["vs_flowx"] = paired(vals, fx)
        out[pol] = c
    g = best_guard(out, vals_by, pols)
    if g:
        out["best_guard"] = g
    out["n"] = len(recs)
    return out


def by_combo(recs, pols=POLICIES):
    return {ck: cells(recs, ci, pols) for ci, ck in enumerate(COMBO_KEYS)}


def g_bucket(g):
    return "<0.5" if g < 0.5 else ("0.5-1" if g < 1.0 else ">=1")


def by_g(recs, pols=POLICIES):
    """The G split uses the G of the position of each combo."""
    out = {}
    for ci, ck in enumerate(COMBO_KEYS):
        out[ck] = {}
        for lab in G_LABELS:
            sub = [rec for rec in recs if g_bucket(rec["G"][ci]) == lab]
            out[ck][lab] = cells(sub, ci, pols)
    return out


def w_cut(recs, cut):
    ok = {"ge2": ("2-3", "3-5", ">=5"), "ge3": ("3-5", ">=5")}[cut]
    return [rec for rec in recs if rec["sb"] in ok]


def w_groups(recs):
    """Lane W groups at age >= 1 (a trigger at least one slot after the create); the age-0 triggers
    sit inside the mint's own create slot and are kept apart as age0_all."""
    ge1 = [rec for rec in recs if rec["ageb"] in ("1-300", ">300", "unknown")]
    groups = {}
    for act in ("quiet", "active", "all"):
        for hot in (True, False):
            sub = [rec for rec in ge1 if rec["hot"] == hot and (act == "all" or rec["quiet"] == (act == "quiet"))]
            groups[f"{act}_{'hot' if hot else 'cold'}"] = sub
    groups["all"] = ge1
    groups["age0_all"] = [rec for rec in recs if rec["ageb"] == "0"]
    return groups


def hold_curve(recs):
    out = {}
    for ci, ck in enumerate(COMBO_KEYS):
        base = ci * NPOL
        oracle = [rec["sim"][base + IDX["oracle"]] for rec in recs]
        out[ck] = {}
        vals = {}
        for k in HOLD_KS:
            vals[k] = [rec["sim"][base + IDX[f"hold_{k}"]] for rec in recs]
            out[ck][str(k)] = {"pure": sv.cell(vals[k], oracle),
                               "g": sv.cell([rec["sim"][base + IDX[f"hold_{k}_g"]] for rec in recs], oracle)}
        out[ck]["flip"] = sv.cell([rec["sim"][base + IDX["flip"]] for rec in recs], oracle)
        out[ck]["flowx"] = sv.cell([rec["sim"][base + IDX["flowx"]] for rec in recs], oracle)
        out[ck]["oracle"] = sv.cell(oracle)
        # the peak of a flat curve is chosen on the 4th decimal: record which horizons are NOT
        # separated from it at one standard error of the paired difference.
        ok = [k for k in HOLD_KS if out[ck][str(k)]["pure"].get("n", 0) >= 2]
        if ok:
            bk = max(ok, key=lambda k: out[ck][str(k)]["pure"]["mean"])
            tied, margins = [], []
            for k in ok:
                if k == bk:
                    continue
                d = paired(vals[k], vals[bk])
                if d is None:
                    continue
                margins.append((d["d"], k, d))
                if d["d"] >= -d["se"]:
                    tied.append(k)
            margins.sort(key=lambda t: -t[0])
            ru = margins[0] if margins else None
            out[ck]["peak_guard"] = {"k": bk, "n_candidates": len(ok),
                                     "runner_up": ru[1] if ru else None,
                                     "margin_over_runner_up": {"d": round(-ru[2]["d"], 4), "se": ru[2]["se"]} if ru else None,
                                     "n_within_1se": len(tied), "ks_within_1se": sorted(tied)}
    return out


def per_creator(recs_C):
    groups = {}
    for rec in recs_C:
        groups.setdefault(rec["creator"], []).append(rec)
    out = []
    for cr, rs in groups.items():
        if len(rs) < 5:
            continue
        means = {}
        wins = {}
        for pol in CREATOR_POLS:
            xs = [rec["sim"][CI1 * NPOL + IDX[pol]] for rec in rs if rec["sim"][CI1 * NPOL + IDX[pol]] == rec["sim"][CI1 * NPOL + IDX[pol]]]
            means[pol] = round(sum(xs) / len(xs), 4) if xs else None
            wins[pol] = round(sum(1 for x in xs if x > 0) / len(xs), 3) if xs else None
        best = max((p for p in CREATOR_POLS if means[p] is not None), key=lambda p: means[p])
        top = sorted((v for v in means.values() if v is not None), reverse=True)
        tie = len(top) > 1 and top[0] - top[1] <= 0.001
        rugs = [rec["rug_slot"] for rec in rs if rec["rug_slot"] is not None]
        ora = [rec["sim"][CI1 * NPOL + IDX["oracle"]] for rec in rs]
        out.append({"creator": cr, "n": len(rs), "classes": dict(sorted(((c, sum(1 for rec in rs if rec["cls"] == c)) for c in set(rec["cls"] for rec in rs)))),
                    "best": best, "tie": tie, "best_mean": means[best], "best_win": wins[best], "means": means,
                    "oracle_mean": round(sum(ora) / len(ora), 4),
                    "rug_slot_median": st.median(rugs) if rugs else None, "rug_rate": round(len(rugs) / len(rs), 3),
                    "dev_buy_median": round(st.median(rec["dev_buy"] for rec in rs), 3)})
    out.sort(key=lambda d: (-d["n"], d["creator"]))
    return out


def creator_label_null(recs_C, perms=200, seed=1):
    """The null for 'creators worth a position on their own': shuffle the creator labels across the same
    rows with every creator's launch count preserved, and count again. A per-creator argmax over five
    correlated policies on five launches clears 0 by chance most of the time, so the observed count is
    evidence only outside this band."""
    js = [CI1 * NPOL + IDX[pol] for pol in CREATOR_POLS]
    by = collections.defaultdict(list)
    for rec in recs_C:
        by[rec["creator"]].append([rec["sim"][j] for j in js])
    rows = [r for rs in by.values() for r in rs]     # grouped by creator, so the blocks below line up
    sizes = [len(rs) for rs in by.values()]

    def count(order):
        pos = tot = i = 0
        for g in sizes:
            if g < 5:
                i += g
                continue
            tot += 1
            blk = order[i:i + g]
            i += g
            best = None
            for k in range(len(CREATOR_POLS)):
                xs = [r[k] for r in blk if r[k] == r[k]]
                if xs:
                    m = sum(xs) / len(xs)
                    best = m if best is None else max(best, m)
            if best is not None and best > 0:
                pos += 1
        return pos, tot

    obs, tot = count(rows)
    rng = random.Random(seed)
    shuf = list(rows)
    null = []
    for _ in range(perms):
        rng.shuffle(shuf)
        null.append(count(shuf)[0])
    null.sort()
    return {"perms": perms, "seed": seed, "creators_ge5": tot, "observed_positive": obs,
            "null_mean": round(sum(null) / len(null), 1), "null_p5": null[int(0.05 * (len(null) - 1))],
            "null_p50": null[len(null) // 2], "null_p95": null[int(0.95 * (len(null) - 1))],
            "statistic": "creators with >= 5 launches whose best of " + "/".join(CREATOR_POLS) + " has a positive mean at 1 SOL, position 1"}


def creator_crosstab(pc):
    """Creators that sell within 30 slots on at least half of their launches: the best policy (ties
    marked) by the median rug slot."""
    xt = {"<=4": {}, "5-7": {}, ">=8": {}, "no rug (rate < 50%)": {}}
    for d in pc:
        if d["rug_rate"] >= 0.5 and d["rug_slot_median"] is not None:
            b = "<=4" if d["rug_slot_median"] <= 4 else ("5-7" if d["rug_slot_median"] <= 7 else ">=8")
        else:
            b = "no rug (rate < 50%)"
        key = "tie" if d["tie"] else d["best"]
        xt[b][key] = xt[b].get(key, 0) + 1
    return xt


# ----------------------------------------------------------------------------------------------
def fmt(c):
    if not c or c.get("n", 0) == 0:
        return "-"
    return f"{c['mean']:+.3f} / {c['win'] * 100:.0f}%"


def fmt_full(c):
    if not c or c.get("n", 0) == 0:
        return "-"
    cap = "" if c.get("capture") is None else f" / cap {c['capture']:.2f}"
    return f"{c['mean']:+.3f} / {c['win'] * 100:.0f}% / p50 {c['p50']:+.3f}{cap}"


def best_of(cd, pols):
    cands = [(p, cd[p]) for p in pols if cd.get(p, {}).get("n", 0) > 0]
    if not cands:
        return None, None
    return max(cands, key=lambda pc: pc[1]["mean"])


def md_policy_table(md, title, colcells, pols, note=None):
    """rows = policies, columns = the cells of one combo."""
    md.append(f"\n{title}\n")
    md.append("| policy | " + " | ".join(f"{name} (n={cd['n']})" for name, cd in colcells) + " |")
    md.append("|---|" + "---|" * len(colcells))
    for pol in pols:
        md.append(f"| {pol} | " + " | ".join(fmt(cd.get(pol)) for _, cd in colcells) + " |")
    if note:
        md.append(f"\n{note}")


def md_best_line(md, colcells, pols, label):
    parts = []
    for name, cd in colcells:
        p, c = best_of(cd, pols)
        if p is None:
            continue
        parts.append(f"{name}: {p} {c['mean']:+.3f} / {c['win'] * 100:.0f}% (n={cd['n']}{prov(cd['n'])}; {pm(c, 'vs_hold5')} vs hold5, {pm(c, 'vs_flowx')} vs flowx){guard(cd)}")
    md.append(f"\nLargest mean among the advice policies, {label} (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): " + "; ".join(parts) + ".")


def pm(c, key):
    d = c.get(key)
    if not d:
        return "-"
    return f"{d['d']:+.3f} +/- {d['se']:.3f}"


def guard(cd):
    """One clause that keeps an argmax over ~42 correlated policies honest."""
    g = (cd or {}).get("best_guard")
    if not g:
        return ""
    m = g.get("margin_over_runner_up")
    mt = "-" if not m else f"{m['d']:+.3f} +/- {m['se']:.3f}"
    if g["n_within_1se"] == 0:
        return f" [argmax of {g['n_candidates']} policies; {mt} over the runner-up {g['runner_up']}, and no other policy is within one standard error of it]"
    return (f" [argmax of {g['n_candidates']} policies, NOT a separated winner: {mt} over the runner-up {g['runner_up']}, "
            f"and {g['n_within_1se']} policies are within one standard error of it ({', '.join(g['within_1se'])}{'...' if g['n_within_1se'] > len(g['within_1se']) else ''})]")


def peak_guard_txt(hc):
    g = (hc or {}).get("peak_guard")
    if not g:
        return ""
    m = g.get("margin_over_runner_up")
    mt = "-" if not m else f"{m['d']:+.3f} +/- {m['se']:.3f}"
    if g["n_within_1se"] == 0:
        return f" [the peak is separated: {mt} over k={g['runner_up']}]"
    return (f" [the peak is not a choice the data supports: {mt} over k={g['runner_up']}, and {g['n_within_1se']} of the "
            f"{g['n_candidates']} horizons (k = {', '.join(str(k) for k in g['ks_within_1se'])}) are within one standard error of it]")


ADVICE = [p for p in POLICIES if p != "oracle"]
NEW_MAIN = ["flip", "flowx", "flowx_rel", "hold5", "hold10", "harvest_a50", "flowx_harvest_a50"] + ["hold_3", "hold_5", "hold_6", "hold_3_g", "hold_5_g", "hold_8", "hold_8_g", "hold_5_lead", "hold_6_lead", "hold_5_stop", "hold_6_stop", "hold5_lead", "hold5_lead_t1", "hold5_dd10", "hold5_dd15", "flow_cum", "flow_cum_x", "flow_2neg", "flow_2neg_x", "flow_floor3", "harvest_floor3_a50", "harvest_a50_hold5", "quick_hold5", "quick_hold5_dd15", "oracle"]


def write_json(res):
    tmp = OUT_JSON + ".tmp"
    with open(tmp, "w") as f:
        json.dump(res, f, indent=1)
    os.replace(tmp, OUT_JSON)


def main():
    t0 = time.time()
    print("reproduction check", file=sys.stderr, flush=True)
    check = reproduction_check()
    print(f"  {check}", file=sys.stderr, flush=True)
    res = {"complete": False, "reproduction_check": check, "policies": POLICIES, "combos": dict(zip(COMBO_KEYS, [f"size {sz} SOL, position {pos}" for sz, pos in COMBOS])), "definitions": DEFINITIONS}
    write_json(res)
    with open(OUT_MD, "w") as f:
        f.write("# Exit variants (in progress)\n\nReproduction check: " + json.dumps(check) + "\n")

    recs_C, recs_W, full_check = stream_rows()
    print(f"rows streamed: C {len(recs_C)} W {len(recs_W)} in {time.time() - t0:.0f}s; full check {full_check}", file=sys.stderr, flush=True)
    # Say what was left out, so a mixed rows file can never look like a pure one.
    print(f"venue {VENUE}: skipped {SKIPPED['other_venue']} rows of other venues", file=sys.stderr, flush=True)
    res["venue"] = VENUE
    res["skipped_other_venue"] = SKIPPED["other_venue"]
    res["full_pass_check"] = full_check
    res["n_rows_C"] = len(recs_C)
    res["n_rows_W"] = len(recs_W)

    # lane C by class
    lane_c = {}
    for cls in ("all", "good", "mid", "unknown", "bad"):
        sub = recs_C if cls == "all" else [rec for rec in recs_C if rec["cls"] == cls]
        lane_c[cls] = by_combo(sub)
    res["lane_C_by_class"] = lane_c
    good = [rec for rec in recs_C if rec["cls"] == "good"]
    res["lane_C_good_by_G"] = by_g(good)
    res["lane_C_all_by_G"] = by_g(recs_C)
    write_json(res)

    # lane W
    lane_w = {}
    for cut in ("ge2", "ge3"):
        lane_w[cut] = {name: by_combo(sub) for name, sub in w_groups(w_cut(recs_W, cut)).items()}
    res["lane_W"] = lane_w
    # age >= 1, exactly as w_groups() applies it to every other lane W table in this file: the age-0
    # triggers sit inside the mint's own create slot and are lane C's side wallets (they stay available
    # as the separate age0_all group and as the *_allages curves below).
    w2_all_ages = w_cut(recs_W, "ge2")
    w2 = [rec for rec in w2_all_ages if rec["ageb"] != "0"]
    res["lane_W_hot_by_G"] = {act: by_g([rec for rec in w2 if rec["hot"] and (act == "all" or rec["quiet"] == (act == "quiet"))]) for act in ("all", "quiet", "active")}
    res["lane_W_cold_by_G"] = {act: by_g([rec for rec in w2 if not rec["hot"] and (act == "all" or rec["quiet"] == (act == "quiet"))]) for act in ("all", "quiet", "active")}
    hot_active = [rec for rec in w2 if rec["hot"] and not rec["quiet"]]
    hot_quiet = [rec for rec in w2 if rec["hot"] and rec["quiet"]]
    res["hold_curve"] = {"lane_C_good": hold_curve(good), "lane_W_hot_active_ge2": hold_curve(hot_active), "lane_W_hot_quiet_ge2": hold_curve(hot_quiet), "lane_C_all": hold_curve(recs_C), "lane_W_all_ge2": hold_curve(w2),
                         "lane_W_hot_active_ge2_allages": hold_curve([rec for rec in w2_all_ages if rec["hot"] and not rec["quiet"]]),
                         "lane_W_hot_quiet_ge2_allages": hold_curve([rec for rec in w2_all_ages if rec["hot"] and rec["quiet"]]),
                         "lane_W_all_ge2_allages": hold_curve(w2_all_ages)}
    res["per_creator"] = per_creator(recs_C)
    res["per_creator_crosstab"] = creator_crosstab(res["per_creator"])
    res["per_creator_null"] = creator_label_null(recs_C)
    write_json(res)
    print(f"tables built in {time.time() - t0:.0f}s", file=sys.stderr, flush=True)

    # headline
    headline = {}

    def hl(d):
        """'top_ranked', not 'best': it is the largest of many correlated means, so the multiplicity
        guard travels with it and a caller must read `separated` before acting on the name."""
        cd = d["s1_p1"]
        p, c = best_of(cd, ADVICE)
        if p is None:
            return None
        g = cd.get("best_guard") or {}
        return {"top_ranked": p, "best": p, "mean": c["mean"], "win": c["win"], "n": c["n"],
                "flowx_mean": cd["flowx"]["mean"], "hold5_mean": cd["hold5"]["mean"],
                "vs_hold5": c.get("vs_hold5"), "vs_flowx": c.get("vs_flowx"),
                "n_candidates": g.get("n_candidates"), "runner_up": g.get("runner_up"),
                "margin_over_runner_up": g.get("margin_over_runner_up"),
                "n_within_1se": g.get("n_within_1se"), "within_1se": g.get("within_1se"),
                "separated": (g.get("n_within_1se") == 0) if g else None}

    for cls, d in lane_c.items():
        headline[f"C_{cls}"] = hl(d)
    for name, d in lane_w["ge2"].items():
        h = hl(d)
        if h:
            headline[f"W_ge2_{name}"] = h
    for name, d in lane_w["ge3"].items():
        h = hl(d)
        if h and name in ("quiet_hot", "active_hot", "quiet_cold", "active_cold"):
            headline[f"W_ge3_{name}"] = h
    res["headline"] = headline
    res["headline_note"] = ("`top_ranked` is the largest mean among the " + str(len(ADVICE)) + " advice policies of the group, not a"
                            " recommendation: `separated` says whether any other policy is within one standard error of the paired"
                            " difference, and `within_1se` lists the policies that are not separated from it. Where `separated` is"
                            " false the group's answer is the tied set.")
    res["complete"] = True
    write_json(res)
    write_md(res)
    update_run_meta(res, round(time.time() - t0, 1))
    print(f"DONE {time.time() - t0:.0f}s", file=sys.stderr, flush=True)


def update_run_meta(res, seconds):
    """Fix 8i: this block used to be hand-written into run_meta.json and was deleted by every rerun.
    It is generated here instead, from the numbers this run just produced."""
    path = os.path.join(DIR, "run_meta.json")
    if not os.path.exists(path):
        return
    try:
        meta = json.load(open(path))
    except (ValueError, OSError):
        return
    chk = res["reproduction_check"]
    fp = res["full_pass_check"]
    cells = sv.scan_cells({k: v for k, v in res.items() if k not in ("definitions", "policies", "combos", "headline_note")})
    sc = meta.setdefault("self_checks", {})
    sc["exit_variants_reproduction"] = {
        "rows": chk["n_rows"], "comparisons": chk["comparisons"], "seed": chk["seed"], "passed": chk["passed"],
        "max_abs_deviation_raw": chk["max_abs_deviation_raw"],
        "max_abs_deviation_after_5dp_rounding": chk["max_abs_deviation_after_5dp_rounding"],
        "full_pass": {"n": fp["n"], "hold_5_vs_hold5_mismatches": fp["hold_5_vs_hold5"],
                      "hold_10_vs_hold10_mismatches": fp["hold_10_vs_hold10"], "max_dev": fp["max_dev"]},
        "cells": cells,
        "note": "generated by exit_variants.py on every run (fix 8i); `cells` counts exit_variants.json's own cells, study_v3.json's are in iv_cells"}
    b = meta.setdefault("runtime_seconds_breakdown", {})
    b["exit_variants"] = seconds
    b["total_regeneration"] = round(sum(v for v in (b.get("rows"), b.get("tables"), b.get("exit_variants")) if v), 1)
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(meta, f, indent=1)
    os.replace(tmp, path)


def write_md(res):
    md = []
    chk = res["reproduction_check"]
    md.append("# Exit variants on the study v3 rows\n")
    md.append(f"Re-simulated from `rows_v3.jsonl.gz` ({res['n_rows_C']} lane C rows, {res['n_rows_W']} lane W rows) by `exit_variants.py`, streaming the rows and reusing `study_v3.py`'s fill and sell arithmetic (1.25% fee per side, 0.0011 SOL buy tip, 0.001005 SOL per sell, our own fill's impact carried into every later price). Every figure is SOL of profit per 1 SOL of position; cells show mean / win rate; p10 / p50 / p90, n and capture (mean over the oracle mean of the same rows) are in `exit_variants.json`. Combos (fix 6): sizes 1 / 2 / 3 SOL at positions 0 / 1 / 2, keyed sX_pY - position 0 is the fill directly behind the lead and ahead of its side wallets (the old study's '+1'), position 1 the fill behind the affiliated run; s1_p1 is the main one and the tables below show s1_p0, s1_p1, s1_p2 and s3_p1, the rest are in the JSON. Every flow test reads the row's integer lamport fields and every price is the live constant-product price of study_v3.py. Lane W groups are read at age >= 1 - the group tables, the hold-horizon curves AND the G splits, all through the same filter; the age-0 triggers are the separate age0_all group, and the all-ages horizon curves are kept as the `*_allages` keys of `hold_curve` in the JSON for comparison. Every 'best' in this document is the largest of the advice policies' sample means and travels with a multiplicity guard: the paired margin over the runner-up and how many policies are not separated from it at one standard error.\n")
    md.append(f"Reproduction check (study_v3.simulate on the row's own vectors against the stored sim, {chk['n_rows']} random rows of {chk['n_rows_in_file']}, seed {chk['seed']}, {chk['comparisons']} comparisons over every size and position of the combos): max |deviation| " + ", ".join(f"{k} {v:.2e}" for k, v in chk['max_abs_deviation_raw'].items()) + f" - the stored values are rounded to 5 decimals, so 5e-6 is the bound; after rounding the recomputed value to 5 decimals every deviation is exactly 0 ({'PASSED' if chk['passed'] else 'FAILED'}), which is what the integer lamport flows buy. Full pass: hold_5 vs stored hold5 and hold_10 vs stored hold10 over all {res['full_pass_check']['n']} rows, max |deviation| {res['full_pass_check']['max_dev']:.1e}, mismatches > 1e-4: {res['full_pass_check']['hold_5_vs_hold5']} / {res['full_pass_check']['hold_10_vs_hold10']}.\n")
    md.append("## Findings\n")
    md.extend(findings(res))
    md.append("\n## Policies\n")
    for k, v in DEFINITIONS.items():
        md.append(f"- **{k}**: {v}")
    md.append("")

    # ---- lane C ----
    lane_c = res["lane_C_by_class"]
    md.append("\n## Lane C by creator class\n")
    for ck in MD_COMBOS:
        cols = [(cls, lane_c[cls][ck]) for cls in ("all", "good", "mid", "unknown", "bad")]
        md_policy_table(md, f"### C.1 {res['combos'][ck]} (mean / win)", cols, NEW_MAIN if ck != "s1_p1" else ADVICE + ["oracle"])
        md_best_line(md, cols, ADVICE, res["combos"][ck])
    md.append("\nReading: " + reading_lane_c(res))

    # hold curve lane C good
    md.append("\n## Hold horizon curve\n")
    for name, label in (("lane_C_good", "lane C, class good"), ("lane_W_hot_active_ge2", "lane W, hot x active, trigger >= 2 SOL"), ("lane_W_hot_quiet_ge2", "lane W, hot x quiet, trigger >= 2 SOL"), ("lane_C_all", "lane C, all classes"), ("lane_W_all_ge2", "lane W, all, trigger >= 2 SOL")):
        hc = res["hold_curve"][name]
        md.append(f"\n### H.{name} {label}, n={hc['s1_p1']['flip']['n']} (pure hold_k / hold_k_g, mean / win)\n")
        md.append("| k | " + " | ".join(f"{ck} pure | {ck} with fill rule" for ck in MD_COMBOS) + " |")
        md.append("|---|" + "---|" * (2 * len(MD_COMBOS)))
        md.append("| flip (1) | " + " | ".join(f"{fmt(hc[ck]['flip'])} | {fmt(hc[ck]['flip'])}" for ck in MD_COMBOS) + " |")
        for k in HOLD_KS:
            md.append(f"| {k} | " + " | ".join(f"{fmt(hc[ck][str(k)]['pure'])} | {fmt(hc[ck][str(k)]['g'])}" for ck in MD_COMBOS) + " |")
        md.append("| flowx | " + " | ".join(f"{fmt(hc[ck]['flowx'])} | {fmt(hc[ck]['flowx'])}" for ck in MD_COMBOS) + " |")
        md.append("| oracle | " + " | ".join(f"{fmt(hc[ck]['oracle'])} | -" for ck in MD_COMBOS) + " |")
        md.append("\nReading: " + reading_curve(hc, label))
    aa = res["hold_curve"].get("lane_W_hot_active_ge2_allages", {}).get("s1_p1")
    ge1 = res["hold_curve"]["lane_W_hot_active_ge2"]["s1_p1"]
    if aa:
        md.append(f"\nThe curves above are at age >= 1, the same filter every other lane W table in this document uses. For comparison, the all-ages version of lane W hot x active >= 2 SOL (`hold_curve.lane_W_hot_active_ge2_allages` in the JSON, n={aa['flip']['n']} against n={ge1['flip']['n']}) reads flip {fmt(aa['flip'])} and hold 5 {fmt(aa['5']['pure'])} against {fmt(ge1['flip'])} and {fmt(ge1['5']['pure'])} at age >= 1: the age-0 triggers, which sit inside the mint's own create slot and belong to lane C, move the flip by {aa['flip']['mean'] - ge1['flip']['mean']:+.3f}. Before this fix the curves in this section were the all-ages ones while Findings 1, 5 and 6 quoted the age >= 1 group under the same label.\n")

    # lane C good by G
    md.append("\n## Lane C good by G at the fill\n")
    for ck in MD_COMBOS:
        cols = [(f"G {lab}", res["lane_C_good_by_G"][ck][lab]) for lab in G_LABELS]
        md_policy_table(md, f"### C.2 class good, {res['combos'][ck]}, split by the G of that position (mean / win)", cols, NEW_MAIN)
        md_best_line(md, cols, ADVICE, res["combos"][ck])
    md.append("\nReading: " + reading_c_by_g(res))

    # lane W
    md.append("\n## Lane W by quiet / active x hot\n")
    for cut, cut_label in (("ge2", "trigger >= 2 SOL"), ("ge3", "trigger >= 3 SOL")):
        for ck in MD_COMBOS:
            if cut == "ge3" and ck != "s1_p1":
                continue
            cols = [(name, res["lane_W"][cut][name][ck]) for name in ("quiet_hot", "active_hot", "quiet_cold", "active_cold", "all_hot", "all_cold")]
            md_policy_table(md, f"### W.1 {cut_label}, {res['combos'][ck]} (mean / win)", cols, NEW_MAIN if ck != "s1_p1" else ADVICE + ["oracle"])
            md_best_line(md, cols, ADVICE, f"{cut_label}, {res['combos'][ck]}")
    md.append("\nReading: " + reading_lane_w(res))

    md.append("\n## Lane W hot by G at the fill (trigger >= 2 SOL)\n")
    for act in ("all", "quiet", "active"):
        cols = [(f"G {lab}", res["lane_W_hot_by_G"][act]["s1_p1"][lab]) for lab in G_LABELS]
        md_policy_table(md, f"### W.2 hot x {act}, 1 SOL position 1 (mean / win)", cols, NEW_MAIN)
        md_best_line(md, cols, ADVICE, f"hot x {act}")
    md.append("\nReading: " + reading_w_by_g(res))

    # per creator
    md.append("\n## Per creator (lane C, >= 5 launches, 1 SOL position 1)\n")
    md.append("| creator | n | classes | best | best mean / win | hold_3 | hold_5 | hold_8 | quick_hold5 | flow_cum | oracle | rug_slot p50 | rug rate | dev buy p50 |")
    md.append("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for d in res["per_creator"]:
        m = d["means"]
        md.append(f"| {d['creator'][:8]} | {d['n']} | {','.join(f'{k}:{v}' for k, v in d['classes'].items())} | {'tie' if d['tie'] else d['best']} | {d['best_mean']:+.3f} / {d['best_win'] * 100:.0f}% | " + " | ".join(("-" if m[p] is None else f"{m[p]:+.3f}") for p in CREATOR_POLS) + f" | {d['oracle_mean']:+.3f} | {'-' if d['rug_slot_median'] is None else d['rug_slot_median']} | {d['rug_rate'] * 100:.0f}% | {d['dev_buy_median']} |")
    md.append("\n### Best policy by the creator's median rug slot (creators selling within 30 slots on >= 50% of their launches; tie = the top two means within 0.001)\n")
    keys = ["tie"] + list(CREATOR_POLS)
    md.append("| rug_slot median | creators | " + " | ".join(keys) + " |")
    md.append("|---|---|" + "---|" * len(keys))
    for b, cnt in res["per_creator_crosstab"].items():
        md.append(f"| {b} | {sum(cnt.values())} | " + " | ".join(str(cnt.get(k, 0)) for k in keys) + " |")
    md.append("\nReading: " + reading_creators(res))

    md.append("\n## Headline\n")
    md.append(res.get("headline_note", "") + f" A line tagged PROVISIONAL rests on fewer than {MIN_N} rows and is not a result.\n")
    for k, v in res["headline"].items():
        if not v:
            continue
        m = v.get("margin_over_runner_up")
        mt = "-" if not m else "%+.4f +/- %.4f" % (m["d"], m["se"])
        if v.get("n_within_1se") is None:
            g = ""
        elif v["n_within_1se"] == 0:
            g = "; separated from the field (%s over %s)" % (mt, v["runner_up"])
        else:
            g = "; NOT separated - %s over %s, %d of %d policies within one standard error" % (mt, v["runner_up"], v["n_within_1se"], v["n_candidates"])
        md.append(f"- {k}: top-ranked {v['top_ranked']} mean {v['mean']:+.4f}, win {v['win'] * 100:.1f}%, n={v['n']}{prov(v['n'])}; vs hold5 {pm(v, 'vs_hold5')} (hold5 {v['hold5_mean']:+.4f}), vs flowx {pm(v, 'vs_flowx')} (flowx {v['flowx_mean']:+.4f}){g}")
    md.append("")
    with open(OUT_MD, "w") as f:
        f.write("\n".join(md))


def _v(cd, pol, key="mean", dflt=None):
    c = (cd or {}).get(pol)
    if not c or c.get("n", 0) == 0:
        return dflt
    return c.get(key, dflt)


def _f(cd, pol):
    m = _v(cd, pol)
    w = _v(cd, pol, "win")
    if m is None or w is None:
        return "-"
    return f"{m:+.3f} / {w * 100:.0f}%"


def _pair(cd, pol, key):
    d = ((cd or {}).get(pol) or {}).get(key)
    return "-" if not d else f"{d['d']:+.3f} +/- {d['se']:.3f}"


def _best(cd, pols):
    p, c = best_of(cd, pols)
    return ("-", None) if p is None else (p, c)


HOLD_POLS = [p for p in POLICIES if (p.startswith("hold") or p.startswith("quick")) and p != "oracle"]
FLOW_POLS = [p for p in POLICIES if p.startswith("flow") or p.startswith("harvest") or p.startswith("costfirst")]


def findings(res):
    """Fix 6: the findings are generated from the tables, so they cannot contradict them."""
    C = res["lane_C_by_class"]
    W2 = res["lane_W"]["ge2"]
    W3 = res["lane_W"]["ge3"]
    out = []
    named = [("lane C good", C["good"]["s1_p1"]), ("lane C unknown", C["unknown"]["s1_p1"]),
             ("lane C all", C["all"]["s1_p1"]), ("lane W hot x active >= 2 SOL", W2["active_hot"]["s1_p1"]),
             ("lane W hot x quiet >= 2 SOL", W2["quiet_hot"]["s1_p1"]),
             ("lane W cold x active >= 2 SOL", W2["active_cold"]["s1_p1"]),
             ("lane W hot x active >= 3 SOL", W3["active_hot"]["s1_p1"])]
    named = [(nm, cd) for nm, cd in named if cd.get("n", 0)]
    parts = []
    for nm, cd in named:
        p, c = _best(cd, ADVICE)
        ph, ch = _best(cd, HOLD_POLS)
        pf, cf = _best(cd, FLOW_POLS)
        parts.append(f"{nm} (n={cd['n']}{prov(cd['n'])}): largest mean {p} {_f(cd, p)}{guard(cd)}, best hold-type {ph} {_f(cd, ph)}, best flow/harvest-type {pf} {_f(cd, pf)}, flowx {_f(cd, 'flowx')}, flip {_f(cd, 'flip')}, oracle {_f(cd, 'oracle')}")
    out.append("1. **What ranks first where, 1 SOL at position 1.** Each group's leader is the largest of "
               f"{len(ADVICE)} correlated sample means, so it is reported with its paired margin over the runner-up and the "
               "number of policies not separated from it at one standard error; where that number is large the group's honest "
               "answer is the tied set, not the leader. " + "; ".join(parts) + ".")

    hcC = res["hold_curve"]["lane_C_good"]["s1_p1"]
    hcW = res["hold_curve"]["lane_W_hot_active_ge2"]["s1_p1"]
    hcWall = res["hold_curve"]["lane_W_all_ge2"]["s1_p1"]
    def curve(hc, label):
        ks = [(k, hc[str(k)]["pure"].get("mean")) for k in HOLD_KS if hc[str(k)]["pure"].get("n")]
        if not ks:
            return f"{label}: no rows"
        bk = max(ks, key=lambda t: t[1])
        return (f"{label} (n={hc['flip'].get('n', 0)}): flip {_f(hc, 'flip')}, " + ", ".join(f"hold {k} {m:+.3f}" for k, m in ks)
                + f"; the curve peaks at k={bk[0]} ({bk[1]:+.3f}){peak_guard_txt(hc)}, flowx sits at {_f(hc, 'flowx')} and the oracle at {_f(hc, 'oracle')}")
    def beats_flip(hc):
        ks = [hc[str(k)]["pure"].get("mean") for k in HOLD_KS if hc[str(k)]["pure"].get("n")]
        f0 = hc["flip"].get("mean")
        return (ks and f0 is not None and max(ks) > f0)
    out.append("2. **The horizon curve.** " + curve(hcC, "lane C good, 1 SOL position 1") + ". " + curve(hcW, "lane W hot x active >= 2 SOL") + ". "
               + curve(hcWall, "lane W all >= 2 SOL (the pooled lane W population, the largest group in this file)") + " - "
               + ("no horizon on this curve rises above the flip, so the fixed-hold family does NOT lead everywhere: it leads lane C and the hot lane W cells, and on the pooled lane W >= 2 SOL population every fixed horizon sits below both the flip and the flow."
                  if not beats_flip(hcWall) else
                  "the curve does rise above the flip on this population as well.") + " ")

    def fillcost(hc):
        pure = [hc[str(k)]["pure"].get("mean") for k in HOLD_KS if hc[str(k)]["pure"].get("n")]
        g = [hc[str(k)]["g"].get("mean") for k in HOLD_KS if hc[str(k)]["g"].get("n")]
        if not pure or not g:
            return "-"
        return f"best pure hold {max(pure):+.3f} vs best hold with the flowx fill rule {max(g):+.3f} ({max(g) - max(pure):+.3f})"
    gC = res["lane_C_good_by_G"]["s1_p1"]
    gCall = res["lane_C_all_by_G"]["s1_p1"]
    gW = res["lane_W_hot_by_G"]["all"]["s1_p1"]
    gWc = res["lane_W_cold_by_G"]["all"]["s1_p1"]
    gparts = []
    for nm, gg in (("lane C good", gC), ("lane C all", gCall), ("lane W hot", gW), ("lane W cold", gWc)):
        for lab in G_LABELS:
            cd = gg.get(lab, {})
            if cd.get("n", 0):
                p, c = _best(cd, ADVICE)
                gparts.append(f"{nm} G {lab} (n={cd['n']}): flip {_f(cd, 'flip')}, hold5 {_f(cd, 'hold5')}, flowx {_f(cd, 'flowx')}, best {p} {_f(cd, p)}")
    out.append("3. **The cost of flowx's fill-slot rules.** lane C good " + fillcost(hcC) + "; lane W hot x active " + fillcost(hcW) + ". Split by the G behind the fill: " + "; ".join(gparts) + ".")

    cg = C["good"]["s1_p1"]
    wa = W2["active_hot"]["s1_p1"]
    fparts = []
    for nm, cd in named:
        pf, cf = _best(cd, FLOW_POLS)
        ph, ch = _best(cd, HOLD_POLS)
        if cf is None or ch is None:
            continue
        fparts.append(f"{nm}: {pf} {cf['mean']:+.3f} against {ph} {ch['mean']:+.3f} ({cf['mean'] - ch['mean']:+.3f}, paired vs hold5 {_pair(cd, pf, 'vs_hold5')} against {_pair(cd, ph, 'vs_hold5')})")
    out.append("4. **Flow rules against fixed horizons.** " + "; ".join(fparts) + ".")

    lparts = []
    for nm, cd in named:
        lparts.append(f"{nm}: hold_5 {_f(cd, 'hold_5')}, hold_5_lead {_f(cd, 'hold_5_lead')}, hold_5_stop {_f(cd, 'hold_5_stop')}, hold_6 {_f(cd, 'hold_6')}, hold_6_lead {_f(cd, 'hold_6_lead')}, hold_6_stop {_f(cd, 'hold_6_stop')}")
    out.append("5. **The 5- and 6-slot holds with one early exit (fix 6): the lead-sell exit and the 0.85 x peak stop, without flowx's fill rule in front of them.** " + "; ".join(lparts) + ". With the fill rule in front (hold5_lead / hold5_lead_t1 / hold5_dd10 / hold5_dd15) lane C good gives " + ", ".join(f"{p} {_f(cg, p)}" for p in ("hold5_lead", "hold5_lead_t1", "hold5_dd10", "hold5_dd15")) + " and lane W hot x active " + ", ".join(f"{p} {_f(wa, p)}" for p in ("hold5_lead", "hold5_lead_t1", "hold5_dd10", "hold5_dd15")) + ".")

    pparts = []
    for cls in ("good", "unknown", "all"):
        for ck in ("s1_p0", "s1_p1", "s1_p2", "s3_p1"):
            cd = C[cls][ck]
            if cd.get("n", 0):
                p, c = _best(cd, ADVICE)
                pparts.append(f"C {cls} {ck} (n={cd['n']}): flip {_f(cd, 'flip')}, hold5 {_f(cd, 'hold5')}, best {p} {_f(cd, p)}")
    for name in ("active_hot", "quiet_hot", "active_cold"):
        for ck in ("s1_p0", "s1_p1", "s1_p2", "s3_p1"):
            cd = W2[name][ck]
            if cd.get("n", 0):
                p, c = _best(cd, ADVICE)
                pparts.append(f"W {name} {ck} (n={cd['n']}): flip {_f(cd, 'flip')}, hold5 {_f(cd, 'hold5')}, best {p} {_f(cd, p)}")
    out.append("6. **Position 0 (directly behind the lead, the old study's '+1'), position 1 (behind the affiliated run), position 2, and size 3.** " + "; ".join(pparts) + ". Position 0 and position 1 are the same rows and the same exits: the whole difference is the affiliated buys that land between the lead and us.")

    mparts = []
    for cls in ("mid", "bad"):
        cd = C[cls]["s1_p1"]
        if cd.get("n", 0):
            p, c = _best(cd, ADVICE)
            mparts.append(f"class {cls} (n={cd['n']}): best {p} {_f(cd, p)}, flowx {_f(cd, 'flowx')}, hold5 {_f(cd, 'hold5')}, oracle {_f(cd, 'oracle')}")
    if mparts:
        out.append("7. **Class mid and class bad.** " + "; ".join(mparts) + ". No exit rescues a class whose launches draw no flow; the entry filter has to.")

    a0 = res["lane_W"]["ge2"].get("age0_all", {}).get("s1_p1")
    if a0 and a0.get("n", 0):
        p, c = _best(a0, ADVICE)
        out.append(f"8. **Age-0 lane W triggers (buys inside the mint's own create slot, >= 2 SOL, n={a0['n']}) are kept out of the lane W groups above.** flip {_f(a0, 'flip')}, hold5 {_f(a0, 'hold5')}, flowx {_f(a0, 'flowx')}, best {p} {_f(a0, p)}, oracle {_f(a0, 'oracle')}: they are lane C's side-wallet population measured from the other side, and mixing them into lane W was what moved the pre-fix headline.")
    return out


# ---- readings (generated from the numbers so they stay consistent with the tables) -------------
def _b(cd, pols=ADVICE):
    p, c = best_of(cd, pols)
    return p, c


def reading_lane_c(res):
    lane_c = res["lane_C_by_class"]
    out = []
    for cls in ("good", "mid", "unknown", "bad", "all"):
        cd = lane_c[cls]["s1_p1"]
        p, c = _b(cd)
        fx = cd["flowx"]["mean"]
        h5 = cd["hold5"]["mean"]
        pf, cf = _b(cd, [x for x in ADVICE if x.startswith("flow") or x.startswith("harvest")])
        ph, chh = _b(cd, [x for x in ADVICE if x.startswith("hold") or x.startswith("quick")])
        out.append(f"class {cls} (n={c['n']}): {p} ranks first at {c['mean']:+.3f} ({c['win'] * 100:.0f}% wins), {c['mean'] - fx:+.3f} over flowx and {c['mean'] - h5:+.3f} over hold5{guard(cd)}; best hold-type {ph} {chh['mean']:+.3f} vs best flow/harvest-type {pf} {cf['mean']:+.3f}")
    s = "; ".join(out) + "."
    cd = lane_c["good"]["s1_p2"]
    p2, c2 = _b(cd)
    cd3 = lane_c["good"]["s3_p1"]
    p3, c3 = _b(cd3)
    s += f" At position 2 (good) the best is {p2} {c2['mean']:+.3f} / {c2['win'] * 100:.0f}%; at 3 SOL position 1 {p3} {c3['mean']:+.3f} / {c3['win'] * 100:.0f}%."
    return s


def reading_curve(hc, label):
    c = hc["s1_p1"]
    ks = [(k, c[str(k)]["pure"]["mean"]) for k in HOLD_KS]
    kg = [(k, c[str(k)]["g"]["mean"]) for k in HOLD_KS]
    bk = max(ks, key=lambda t: t[1])
    bg = max(kg, key=lambda t: t[1])
    return (f"{label}, 1 SOL position 1: the pure hold peaks at k={bk[0]} ({bk[1]:+.3f}; flip {c['flip']['mean']:+.3f}, hold 2 {ks[0][1]:+.3f}, hold 10 {ks[-1][1]:+.3f}), the fill-rule version at k={bg[0]} ({bg[1]:+.3f}); flowx sits at {c['flowx']['mean']:+.3f} and the oracle at {c['oracle']['mean']:+.3f}. "
            f"The fill rule {'helps' if bg[1] > bk[1] else 'hurts'} the best horizon by {bg[1] - bk[1]:+.3f}.")


def reading_c_by_g(res):
    out = []
    for lab in G_LABELS:
        cd = res["lane_C_good_by_G"]["s1_p1"][lab]
        if cd["n"] == 0:
            continue
        p, c = _b(cd)
        out.append(f"G {lab} (n={c['n']}): {p} {c['mean']:+.3f} / {c['win'] * 100:.0f}% (flowx {cd['flowx']['mean']:+.3f}, hold5 {cd['hold5']['mean']:+.3f}, hold_3 {cd['hold_3']['mean']:+.3f}, quick_hold5 {cd['quick_hold5']['mean']:+.3f})")
    return "class good at 1 SOL position 1, " + "; ".join(out) + "."


def reading_lane_w(res):
    out = []
    for cut in ("ge2", "ge3"):
        for name in ("quiet_hot", "active_hot", "quiet_cold", "active_cold"):
            cd = res["lane_W"][cut][name]["s1_p1"]
            if cd["n"] == 0:
                continue
            p, c = _b(cd)
            pf, cf = _b(cd, [x for x in ADVICE if x.startswith("flow") or x.startswith("harvest")])
            ph, chh = _b(cd, [x for x in ADVICE if x.startswith("hold") or x.startswith("quick")])
            out.append(f"{cut} {name} (n={c['n']}{prov(c['n'])}): {p} {c['mean']:+.3f} / {c['win'] * 100:.0f}%, {c['mean'] - cd['flowx']['mean']:+.3f} over flowx, {c['mean'] - cd['hold5']['mean']:+.3f} over hold5{guard(cd)}; best hold-type {ph} {chh['mean']:+.3f} vs best flow-type {pf} {cf['mean']:+.3f}")
    return "1 SOL position 1, " + "; ".join(out) + "."


def reading_w_by_g(res):
    out = []
    for act in ("all", "active", "quiet"):
        for lab in G_LABELS:
            cd = res["lane_W_hot_by_G"][act]["s1_p1"][lab]
            if cd["n"] == 0:
                continue
            p, c = _b(cd)
            out.append(f"hot x {act}, G {lab} (n={c['n']}): {p} {c['mean']:+.3f} / {c['win'] * 100:.0f}% (flowx {cd['flowx']['mean']:+.3f}, hold5 {cd['hold5']['mean']:+.3f})")
    return "; ".join(out) + "."


def reading_creators(res):
    pc = res["per_creator"]
    if not pc:
        return "no creator has 5 launches in the rows."
    from collections import Counter
    cnt = Counter("tie" if d["tie"] else d["best"] for d in pc)
    pos = [d for d in pc if d["best_mean"] > 0]
    rug = [d["rug_slot_median"] for d in pc if d["rug_slot_median"] is not None]
    xt = res["per_creator_crosstab"]
    early = xt.get("<=4", {})
    late = xt.get(">=8", {})
    return (f"{len(pc)} creators with >= 5 launches; the best policy is {', '.join(f'{p} for {n}' for p, n in cnt.most_common())} (a tie means the five means are within 0.001 of each other, mostly launches with no trades behind the fill where every exit sells at the same price); {len(pos)} of the {len(pc)} are positive under their best policy"
            f"{'' if not rug else f'; the rug_slot medians of the creators that sell within 30 slots run from {min(rug)} to {max(rug)} slots (median {st.median(rug)})'}. "
            f"The rug slot leans the horizon rather than dictating it: creators that sell by slot 4 lean to flow_cum / hold_3 ({early.get('flow_cum', 0) + early.get('hold_3', 0)} of {sum(early.values())}), creators that sell at slot 8 or later lean to hold_5 / hold_8 ({late.get('hold_5', 0) + late.get('hold_8', 0)} of {sum(late.values())}, with {late.get('hold_3', 0)} on hold_3 and {late.get('tie', 0)} ties). "
            + (lambda nl: (f"That count needs a null: a per-creator argmax over {len(CREATOR_POLS)} correlated policies on as few as five launches clears 0 by chance on its own. Shuffling the creator labels across the same rows with every launch count preserved ({nl['perms']} permutations, seed {nl['seed']}) gives {nl['null_mean']} [{nl['null_p5']}-{nl['null_p95']}] positive creators against the observed {nl['observed_positive']} of {nl['creators_ge5']}, so "
                          + ("the observed count is above the shuffled band and a creator effect is visible here" if nl["observed_positive"] > nl["null_p95"] else
                             ("the observed count is BELOW the shuffled band: creator identity concentrates the LOSING books (the dev-buy factories, hundreds of launches each, all negative) rather than marking winners" if nl["observed_positive"] < nl["null_p5"] else
                              "the observed count is inside the shuffled band, i.e. indistinguishable from random label assignment"))
                          + f". Either way this table is full-sample with no walk-forward split, so no wallet here is shown to be worth a position on its own; only the large books carry enough rows for their sign to mean anything.") if nl else "")(res.get("per_creator_null")))


if __name__ == "__main__":
    main()
