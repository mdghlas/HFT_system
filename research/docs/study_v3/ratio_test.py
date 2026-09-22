#!/usr/bin/env python3
"""ratio_test.py - the buy/sell-ratio exit family, tested on the LIVE recorded rows.

The user's proposal: after our fill, watch the buy/sell ratio of each slot and sell a chunk when
that ratio declines against the previous slot, instead of holding a fixed number of slots.

    r_k = buys_lam_k / (buys_lam_k + sells_lam_k)          (a slot with no flow at all is undefined)

Two conventions for the undefined slot, both implemented and both reported:
    _a  carry the previous slot's ratio forward (an empty slot is neither a decline nor a rise)
    _b  an empty slot IS a decline (stagnation is bad news); for the sizing rules an empty slot
        counts as r_k = 0.

Every policy here re-uses study_v3.py's arithmetic verbatim - the fill (buy_tokens on the position's
own reserves), FEE 0.0125 per side, TIP_BUY 0.0011, TIP_SELL 0.001, BASE 0.000005 per signature,
unit = original_tokens // 100 for the chunk arithmetic, and fix 4a's live constant-product pricing
(K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross, vt_live = K // vs_live) - so a
policy differs from the baselines only in WHEN and HOW MUCH it sells. The identity is proved before
anything is reported: flip and hold5 are re-simulated from the row's own vectors and matched against
the row's stored sim (written independently by the Rust recorder).

Usage:  python3 ratio_test.py [rows_dir] [--out DIR] [--identity N]
Reads:  /home/mdghlas/pump_scorer/out/rows/triggers_*.jsonl(.gz)   (never writes there)
Writes: <out>/ratio_test.json, <out>/RATIO_TEST.md
Python 3 standard library only; the row files are streamed line by line.
"""
import gzip
import json
import math
import os
import random
import sys
import time
from array import array
from operator import mul

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import study_v3 as sv                                     # noqa: E402  (the reference simulator)

from study_v3 import (FEE, LAM, LAM_I, HALF_LAM, TIP_BUY, TIP_SELL, BASE, H,   # noqa: E402
                      buy_tokens, sell_sol)

ROWS_DIR = "/home/mdghlas/pump_scorer/out/rows"
OUT_DIR = HERE
IDENTITY_N = 1000
MIN_N = 30              # a cell below this is PROVISIONAL and never a result
SPLIT_MIN_N = 60        # below this a cell cannot be cut in half and still be measured
N_PERM = 1000           # sign-flip draws of the family-wise max-t test
PERM_SEED = 20260910
SEP_SE = 2.0            # a leader is "separated" only at this many CLUSTERED standard errors
NAN = float("nan")

# ---------------------------------------------------------------------------------------------
# policies
BASE_POLS = ("flip", "hold_4", "hold_5", "hold_6", "hold_6_lead", "hold_8", "flow", "oracle")
RATIO_BASE = ("ratio_full", "ratio_chunk_25", "ratio_chunk_40", "ratio_chunk_50", "ratio_prop",
              "ratio_level_50", "ratio_level_60", "ratio_two", "ratio_hold6", "ratio_g", "ratio_cum",
              "ratio_full_r05")
RATIO_POLS = tuple(f"{p}_{c}" for p in RATIO_BASE for c in ("a", "b"))
POLICIES = BASE_POLS + RATIO_POLS
NPOL = len(POLICIES)
IDX = {p: i for i, p in enumerate(POLICIES)}
ADVICE = tuple(p for p in POLICIES if p != "oracle")
RATIO_A = tuple(p for p in RATIO_POLS if p.endswith("_a"))
RATIO_B = tuple(p for p in RATIO_POLS if p.endswith("_b"))

COMBOS_C = (("1", "1"), ("1", "0"), ("3", "1"), ("3", "0"))
COMBOS_W = (("1", "1"), ("3", "1"))
CK_C = tuple(f"s{s}_p{p}" for s, p in COMBOS_C)
CK_W = tuple(f"s{s}_p{p}" for s, p in COMBOS_W)
G_LABELS = ("<0.5", "0.5-1", ">=1")
W_SIZE_BUCKETS = ("2-3", "3-5", ">=5")
C_CLASSES = ("good", "mid", "unknown", "bad", "all")
# MATH_ENGINE_V3.md section 4.1's chosen policy per cell, measured on the six-hour study, with the
# mean it had there. hot 2-3 SOL was hold_7 in the study and hold_7 is not in this file's policy set;
# hold_8 is its nearest neighbour and the study's own tie set covers 4..8 slots there.
STUDY_V3_POLICY = {
    ("C", "good"): ("hold_6_lead", 0.1453, 576),
    ("C", "unknown"): ("hold_6_lead", 0.0420, 2164),
    ("C", "mid"): ("flip", 0.0321, 195),
    ("C", "bad"): (None, None, None),
    ("W", "hot.2-3"): ("hold_8", 0.1242, 494),
    ("W", "hot.3-5"): ("hold_4", 0.2197, 189),
    ("W", "hot.>=5"): ("hold_4", 0.2197, 189),
    ("W", "cold.2-3"): ("flow", 0.0477, 2794),
    ("W", "cold.3-5"): ("flow", 0.1021, 1006),
    ("W", "cold.>=5"): ("flow", 0.1021, 1006),
}
# a cell that is the union of other cells in the same table - never counted as its own evidence
ROLLUP_CELLS = {("C", "all"), ("W", "hot.all"), ("W", "cold.all")}
CANON_COMBO = "s1_p1"   # the one (size, position) combo the headline counts are taken over
KMAX = 10               # the hard deadline of every ratio policy and of flow

DEFINITIONS = {
    "source": "the live rows written by the running pump_scorer recorder (rows_v3 schema, SPEC.md section 4); every policy is re-simulated from the row's own per-slot vectors",
    "arithmetic": "study_v3.py verbatim: FEE 0.0125 per side, TIP_BUY 0.0011, TIP_SELL 0.001, BASE 0.000005 per signature, unit = original_tokens // 100 (chunk floor 5%), and the live constant-product price K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross, vt_live = K // vs_live. Every flow test reads the row's integer lamports",
    "r_k": "r_k = buys_lam_k / (buys_lam_k + sells_lam_k), the non-affiliated other wallets' flow of slot k, netted per wallet inside the slot as the schema does. A slot with buys_lam_k + sells_lam_k == 0 is undefined",
    "convention_a": "_a: carry the previous slot's ratio forward. An empty slot repeats the last known ratio, so it is neither a decline nor a rise. Before any slot with flow the ratio has no value and no decline can fire",
    "convention_b": "_b: an empty slot is a decline (stagnation is bad news). For the sizing rules (ratio_prop, ratio_level_*, ratio_hold6) an empty slot counts as r_k = 0; the previous ratio is still the last known one",
    "hard_exits": "every ratio policy also sells everything on the first slot k = 1..10 with lead_sell_lam_k >= 500,000,000 (0.5 SOL), or creator_sell_lam_k > 0 (the row's creator sell, taken literally as the brief asks; the engine's own rug rule uses >= 0.5 SOL instead, and ratio_full_r05 is the same policy under that threshold so the choice can be priced), or an end price <= 0.90 x the running peak (peak seeded with the entry price and the fill slot's end), and unconditionally at k = 10. ratio_hold6 is the stated exception: a 6-slot hold with the lead-sell exit only",
    "ratio_full": "sell everything on the first slot k >= 1 with r_k < r_{k-1}",
    "ratio_chunk_X": "on each declining slot sell X% of the ORIGINAL token amount (X x unit tokens, unit = original // 100, floor 5%), keep the rest",
    "ratio_prop": "on a declining slot sell pct = round(100 x (r_{k-1} - r_k)) percent of the original amount, clipped to [5, 100]; under _b an empty slot is r_k = 0, so pct = round(100 x r_{k-1})",
    "ratio_level_L": "sell everything on the first slot whose r_k is below L/100, whatever the previous slot did",
    "ratio_two": "sell everything only after two consecutive declining slots (one decline sells nothing)",
    "ratio_hold6": "hold six slots with the lead-sell exit, but sell everything early when r_k < 0.5 in two consecutive slots (the pair may include the fill slot)",
    "ratio_g": "ratio_chunk_40, armed only when G_lam >= 1e9 (at least 1 SOL landed behind our fill in the fill slot); otherwise flip",
    "ratio_full_r05": "ratio_full with the creator-sell hard exit at >= 0.5 SOL (the engine's rug threshold) instead of > 0; the gap between it and ratio_full is the price of reading the brief's creator-sell exit literally",
    "ratio_cum": "the cumulative ratio R_k = sum(buys_lam_0..k) / sum(buys_lam_0..k + sells_lam_0..k) with the same decline rule as ratio_full; under _b a slot with no flow of its own is a decline",
    "baselines": "flip = sell at the end of s+1; hold_k = sell everything at the end of s+k and nothing else; hold_6_lead = hold_6 with the lead-sell exit armed for k = 1..5; flow = the engine's (sell all on the first slot with net_lam_k <= 0, or price <= 0.90 x peak, or k = 10); oracle = the best single end-of-slot sale inside k = 0..20, the ceiling. None of the ratio policies carries flowx's fill-slot rules (no quick chunk, no G < 0.5 flip) except ratio_g's arming gate",
    "cells": "mean, win rate, p10 / p50 / p90, n, capture (see `capture`), se, and the paired difference against hold_5 and against flip (d, its iid standard error, its mint/creator-clustered standard error, and the share of rows where the policy is ahead)",
    "se_cluster": "rows are NOT independent: the same launch is triggered many times, so its per-slot flow vectors - and therefore its paired differences - are shared. Every paired difference carries a CR1 cluster-robust standard error alongside the iid one: se_cluster = sqrt(G/(G-1) x sum_g (sum_{i in g} (d_i - dbar))^2) / n, clustered on the MINT in lane W and on the CREATOR in lane C (lane C has one row per mint but repeat creators). se_cluster is the one every separation and tie decision in this file uses; se is printed only so the two can be compared",
    "tie_set": "n_within_2se_cluster = how many of the other advice policies are NOT separated from the leader at two CLUSTERED standard errors of the PAIRED difference; that is the bar a leader has to clear to be called separated, because the leader is itself the argmax of 31 correlated candidates. n_within_1se is the old one-iid-standard-error count, kept only for comparison. A non-empty tie set means the cell's honest answer is the tied family, not the argmax",
    "best_ratio": "the argmax of the 24 ratio variants INSIDE the cell. It is selected to be the cell's maximum, so its mean, its paired differences and its 1-SE marks are the maximum of a 24-way search and are biased upward - the winner's curse. Judge it by `p_familywise_*` and by the `split_half` block, never by the 1-SE marks",
    "p_familywise": "a sign-flip permutation test that corrects for exactly that search. Statistic: max over the 24 ratio variants of the paired t against the reference. Under the null that a row's paired difference is symmetric about zero, flipping its sign leaves the distribution unchanged, and sum(d_i^2) is invariant under a flip, so only sum(s_i d_i) moves. p_familywise = (1 + #{draws with max-t >= observed}) / (1 + draws), " + str(N_PERM) + " draws, seed " + str(PERM_SEED) + ". It answers: could the BEST of the 24 variants look this good by chance?",
    "split_half": "the out-of-sample test. Sort the cell's rows by slot `s`, pick the argmax over the 24 ratio variants on the earlier half, and measure THAT variant on the later half against hold_5 and against flip. `repeats` says whether the same variant is also the later half's argmax. Nothing else in this file is out of sample",
    "capture": "capture = mean(policy) / mean(oracle) on the same rows, reported ONLY when both means are positive. Where the policy loses money the ratio is negative and is not a share of a ceiling, so it is published as null and printed as n/a rather than as a negative share",
    "row_sets": "the 34-36 cells are not 34-36 independent tests. Each lane-C cell is the same rows at 4 (size, position) combos and each lane-W cell at 2, so a combo is the same rows RE-PRICED, not more data (measured: see row_sets.combo_paired_difference_correlation). On top of that lane C `all` is the union of good/mid/unknown/bad and lane W `hot.all` / `cold.all` are the unions of their size buckets. The counts in section 0.1 are therefore taken over DISJOINT row-sets: the canonical combo s1_p1 only, rollup cells excluded",
    "positions": "lane C position 1 = the fill behind the lead's affiliated run, position 0 = directly behind the lead and ahead of its side wallets; lane W position 1. Sizes 1 and 3 SOL",
    "money": "SOL of profit per 1 SOL of position, net of the fees and tips above, with our own fill priced into every later price on the constant product",
}


# ---------------------------------------------------------------------------------------------
def row_o(r):
    """The self-sufficient row -> the `o` that study_v3.simulate reads (integer lamports)."""
    st = list(zip(r["vs_end_k"], r["vt_end_k"]))
    return {"st_end": st, "K": [a * b for a, b in st], "pend": r["price_end_k"],
            "nb_lam": r["buys_lam_k"], "ns_lam": r["sells_lam_k"], "net_lam": r["net_lam_k"],
            "lead_lam": r["lead_sell_lam_k"], "cre_lam": r["creator_sell_lam_k"]}


def ratio_features(r):
    """Everything the ratio policies read, computed once per row (both conventions).

    raw[k]   r_k when the slot has flow, else None
    eff[k]   the carried-forward ratio (convention a's r_k, and the 'previous' of both conventions)
    dec_x[k] the slot declines under convention x (k >= 1)
    mag_x[k] the size of that decline, r_{k-1} - r_k (0 when there is no decline)
    lvl_x[k] the r_k the level rules read (a: the carried ratio, may be None; b: 0 on an empty slot)
    """
    nb, ns = r["buys_lam_k"], r["sells_lam_k"]
    n = len(nb)
    raw, eff = [None] * n, [None] * n
    prev = None
    for k in range(n):
        tot = nb[k] + ns[k]
        if tot > 0:
            raw[k] = nb[k] / tot
            prev = raw[k]
        eff[k] = prev
    dec_a = [False] * n
    dec_b = [False] * n
    mag_a = [0.0] * n
    mag_b = [0.0] * n
    for k in range(1, n):
        p = eff[k - 1]
        # a: both sides must exist; an empty slot repeats the previous value, so it never declines
        if p is not None and eff[k] is not None and eff[k] < p:
            dec_a[k] = True
            mag_a[k] = p - eff[k]
        # b: an empty slot is a decline; a slot with flow declines when it is below the last known r
        if raw[k] is None:
            dec_b[k] = True
            mag_b[k] = p if p is not None else 0.0
        elif p is not None and raw[k] < p:
            dec_b[k] = True
            mag_b[k] = p - raw[k]
    lvl_a = eff
    lvl_b = [(raw[k] if raw[k] is not None else 0.0) for k in range(n)]
    # the cumulative ratio
    cb = cs = 0
    R = [None] * n
    effR = [None] * n
    prevR = None
    for k in range(n):
        cb += nb[k]
        cs += ns[k]
        if cb + cs > 0:
            R[k] = cb / (cb + cs)
            prevR = R[k]
        effR[k] = prevR
    decR_a = [False] * n
    decR_b = [False] * n
    for k in range(1, n):
        p = effR[k - 1]
        if p is not None and effR[k] is not None and effR[k] < p:
            decR_a[k] = True
        if nb[k] + ns[k] == 0:                 # the slot itself carried no flow
            decR_b[k] = True
        elif p is not None and R[k] is not None and R[k] < p:
            decR_b[k] = True
    return {"raw": raw, "eff": eff, "dec_a": dec_a, "dec_b": dec_b, "mag_a": mag_a, "mag_b": mag_b,
            "lvl_a": lvl_a, "lvl_b": lvl_b, "decR_a": decR_a, "decR_b": decR_b}


def sim_pol(o, fill_vs, fill_vt, policy, g_lam, S, ft):
    """study_v3.simulate's fill and sell arithmetic, copied verbatim; only the exit logic is new.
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
    cre_lam = o["cre_lam"]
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

    # ---------------- baselines -------------------------------------------------------------
    if policy == "oracle":
        best = None
        for k in range(H + 1):
            stt = {"remaining": t_us, "sold": 0.0, "n_sells": 0, "out_gross": 0, "tok_sold": 0}
            sell(t_us, k, stt)
            v = pnl(stt)
            best = v if best is None or v > best else best
        return best
    if policy == "flip":
        sell(t_us, 1)
        return pnl()
    if policy in ("hold_4", "hold_5", "hold_6", "hold_8"):
        sell(t_us, int(policy.split("_")[1]))
        return pnl()
    if policy == "hold_6_lead":
        for k in range(1, 6):
            if lead_lam[k] >= HALF_LAM:
                sell(t_us, k)
                return pnl()
        sell(t_us, 6)
        return pnl()
    maxp = max(p_entry, px(0))
    if policy == "flow":
        for k in range(1, KMAX + 1):
            p = px(k)
            if p > maxp:
                maxp = p
            if net_lam[k] <= 0 or p <= 0.90 * maxp or k == KMAX:
                sell(t_us, k)
                break
        if state["remaining"] > 0:
            sell(t_us, H)
        return pnl()

    # ---------------- the ratio family ------------------------------------------------------
    base, conv = policy.rsplit("_", 1)
    if base.endswith("_r05"):
        base = base[:-4]
        cre_thr = HALF_LAM              # the engine's rug threshold
    else:
        cre_thr = 1                     # the brief's literal "the creator's sell, where the row has one"
    dec = ft["dec_a"] if conv == "a" else ft["dec_b"]
    mag = ft["mag_a"] if conv == "a" else ft["mag_b"]
    lvl = ft["lvl_a"] if conv == "a" else ft["lvl_b"]
    decR = ft["decR_a"] if conv == "a" else ft["decR_b"]

    if base == "ratio_hold6":
        # the stated exception: a 6-slot hold with the lead-sell exit, out early on two slots in a
        # row with r_k < 0.5 (the pair may include the fill slot)
        def low(k):
            v = lvl[k]
            return (v is not None) and v < 0.5
        for k in range(1, 6):
            if lead_lam[k] >= HALF_LAM:
                sell(t_us, k)
                return pnl()
            if low(k) and low(k - 1):
                sell(t_us, k)
                return pnl()
        sell(t_us, 6)
        return pnl()

    if base == "ratio_g" and g_lam < LAM_I:          # not armed -> flip
        sell(t_us, 1)
        return pnl()

    two = 0
    for k in range(1, KMAX + 1):
        p = px(k)
        if p > maxp:
            maxp = p
        # the engine's hard exits, kept by every ratio policy
        if lead_lam[k] >= HALF_LAM or cre_lam[k] >= cre_thr or p <= 0.90 * maxp or k == KMAX:
            sell(t_us, k)
            break
        if base == "ratio_cum":
            if decR[k]:
                sell(t_us, k)
                break
            continue
        if base in ("ratio_level_50", "ratio_level_60"):
            thr = 0.50 if base == "ratio_level_50" else 0.60
            v = lvl[k]
            if v is not None and v < thr:
                sell(t_us, k)
                break
            continue
        d = dec[k]
        if base == "ratio_full":
            if d:
                sell(t_us, k)
                break
            continue
        if base == "ratio_two":
            two = two + 1 if d else 0
            if two >= 2:
                sell(t_us, k)
                break
            continue
        if d and unit > 0:
            if base == "ratio_prop":
                pct = int(round(100.0 * mag[k]))
                pct = 5 if pct < 5 else (100 if pct > 100 else pct)
            elif base == "ratio_g":
                pct = 40
            else:
                pct = int(base.rsplit("_", 1)[1])
                pct = max(5, pct)
            sell(pct * unit, k)
            if state["remaining"] <= 0:
                break
    if state["remaining"] > 0:
        sell(t_us, H)
    return pnl()


# ---------------------------------------------------------------------------------------------
def row_files(d):
    fs = [os.path.join(d, f) for f in os.listdir(d)
          if f.startswith("triggers_") and (f.endswith(".jsonl") or f.endswith(".jsonl.gz"))]
    return sorted(fs)


# `--venue <name>` (SPEC.md section 4.1), spelled as study_v3.py spells it. Every row this script
# reads passes through iter_rows, so one filter here covers the whole script. A rows schema v4 row
# names its `venue`; a row without the key is pump_curve, as every v3 row is. Without it a mixed
# rows file folded LaunchLab and custom-quote rows into pump.fun figures.
VENUE = {"name": "pump_curve", "skipped": 0}


def iter_rows(files):
    for p in files:
        op = gzip.open if p.endswith(".gz") else open
        with op(p, "rt") as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    r = json.loads(line)
                except ValueError:               # a torn last line of the file being written
                    continue
                if r.get("venue", "pump_curve") != VENUE["name"]:
                    VENUE["skipped"] += 1
                    continue
                yield p, r


def identity_check(files, n_target=IDENTITY_N, seed=7):
    """Prove the identity before reporting anything: re-simulate flip and hold5 from the row's own
    vectors with study_v3.simulate and match them against the row's stored sim, which the Rust
    recorder computed independently. The stored sims are rounded to 5 decimals, so the raw deviation
    is bounded by 5e-6 and the deviation after rounding the recomputation to 5 decimals must be 0."""
    rng = random.Random(seed)
    pols = ("flip", "hold5", "hold10", "flow", "oracle", "trail", "flowx", "harvest_a50")
    dev_raw = {p: 0.0 for p in pols}
    dev_5 = {p: 0.0 for p in pols}
    cmp_n = {p: 0 for p in pols}
    ours_vs_stored = {"flip": 0.0, "hold_5": 0.0}          # this file's own code against the row
    n = 0
    # a per-file quota, so the identity is proved on EVERY row file - including the one the live
    # scorer is still appending to - and not only on the first
    quota = max(1, n_target // max(1, len(files)))
    per_file = {}
    for path in files:
        got = 0
        for _, r in iter_rows([path]):
            if got >= quota:
                break
            if rng.random() > 0.35:
                continue
            got += 1
            n += 1
            o = row_o(r)
            ft = ratio_features(r)
            combos = COMBOS_C if r["lane"] == "C" else COMBOS_W
            for sz, pos in combos:
                pp = r["positions"].get(pos)
                if pp is None:
                    continue
                stored = r["sim"].get(sz, {}).get(pos, {})
                for pol in pols:
                    v = sv.simulate(o, pp["vs"], pp["vt"], pol, pp["G_lam"], pp["F5_lam"], float(sz))
                    if v is None or stored.get(pol) is None:
                        continue
                    x = v / float(sz)
                    cmp_n[pol] += 1
                    dev_raw[pol] = max(dev_raw[pol], abs(x - stored[pol]))
                    dev_5[pol] = max(dev_5[pol], abs(round(x, 5) - stored[pol]))
                for mine, ref in (("flip", "flip"), ("hold_5", "hold5")):
                    v = sim_pol(o, pp["vs"], pp["vt"], mine, pp["G_lam"], float(sz), ft)
                    if v is None or stored.get(ref) is None:
                        continue
                    ours_vs_stored[mine] = max(ours_vs_stored[mine],
                                               abs(round(v / float(sz), 5) - stored[ref]))
        per_file[os.path.basename(path)] = got
    return {"n_rows": n, "rows_per_file": per_file, "per_file_quota": quota,
            "comparisons": cmp_n, "policies": list(pols),
            "sizes": ["1", "3"], "positions": ["1", "0 (lane C)"],
            "max_abs_deviation_raw": {k: round(v, 9) for k, v in dev_raw.items()},
            "max_abs_deviation_after_5dp_rounding": {k: round(v, 9) for k, v in dev_5.items()},
            "this_file_vs_stored_after_5dp": {k: round(v, 9) for k, v in ours_vs_stored.items()},
            "passed": (max(dev_5["flip"], dev_5["hold5"]) == 0.0
                       and max(ours_vs_stored.values()) == 0.0),
            "note": "the recorder stores every sim rounded to 5 decimals, so the raw deviation is "
                    "bounded by 5e-6; after rounding the recomputation to 5 decimals every policy "
                    "must match exactly. this_file_vs_stored is ratio_test.py's OWN flip / hold_5 "
                    "against the same stored figures, which proves the fill, the fees, the tips and "
                    "the pricing of this file are the study's",
            "provenance": "sampled under a per-file quota, so every row file - including the one the "
                          "live scorer was still appending to while this ran - contributes rows; "
                          "rows_per_file above is the count taken from each"}


# ---------------------------------------------------------------------------------------------
def q(sx, p):
    if not sx:
        return NAN
    i = (len(sx) - 1) * p
    lo = int(math.floor(i))
    hi = min(lo + 1, len(sx) - 1)
    return sx[lo] + (sx[hi] - sx[lo]) * (i - lo)


def paired(xs, ys, gid=None):
    """The paired difference xs - ys.

    Returns the mean, its iid standard error and - when cluster ids are supplied - a CR1
    cluster-robust standard error. Rows are not independent: the same launch is triggered many
    times, so its paired differences are shared. The `_`-prefixed keys are the unrounded values the
    decisions in this file are taken on; they are stripped before the JSON is written."""
    if gid is None:
        d = [x - y for x, y in zip(xs, ys) if x == x and y == y]
        g = None
    else:
        pr = [(x - y, k) for x, y, k in zip(xs, ys, gid) if x == x and y == y]
        d = [t[0] for t in pr]
        g = [t[1] for t in pr]
    n = len(d)
    if n < 2:
        return None
    m = sum(d) / n
    var = sum((v - m) ** 2 for v in d) / (n - 1)
    se = math.sqrt(var / n)
    out = {"d": round(m, 4), "se": round(se, 4),
           "share_better": round(sum(1 for v in d if v > 0) / n, 3), "n": n,
           "_d": m, "_se": se, "_se_c": se}
    if g is not None:
        agg = {}
        for v, k in zip(d, g):
            agg[k] = agg.get(k, 0.0) + (v - m)
        G = len(agg)
        sec = (math.sqrt(sum(v * v for v in agg.values()) * G / (G - 1)) / n) if G > 1 else se
        out["se_cluster"] = round(sec, 4)
        out["clusters"] = G
        out["t"] = round(m / se, 2) if se > 0 else None
        out["t_cluster"] = round(m / sec, 2) if sec > 0 else None
        out["_se_c"] = sec
    return out


def strip_private(o):
    """Drop the unrounded `_`-prefixed working values before anything is published."""
    if isinstance(o, dict):
        return {k: strip_private(v) for k, v in o.items() if not str(k).startswith("_")}
    if isinstance(o, list):
        return [strip_private(v) for v in o]
    return o


def maxt_perm(cols, ref, fam, ndraw=N_PERM, seed=PERM_SEED):
    """Family-wise sign-flip permutation over a family of policies against one reference.

    Statistic: max over the family of the paired t of (policy - reference). Under the null that a
    row's paired difference is symmetric about zero, flipping the sign of any subset of rows leaves
    the distribution unchanged. sum(d_i^2) is invariant under a sign flip, so a draw only has to
    recompute sum(s_i d_i). The p it returns is the probability that the BEST of the family looks
    this good by chance - the multiplicity correction the 1-SE marks do not have."""
    fam = [p for p in fam if p != ref]
    if not fam:
        return None
    ok = []
    for i in range(len(cols[ref])):
        v = cols[ref][i]
        if v != v:
            continue
        if all(cols[p][i] == cols[p][i] for p in fam):
            ok.append(i)
    n = len(ok)
    if n < 2:
        return None
    ds = {p: [cols[p][i] - cols[ref][i] for i in ok] for p in fam}
    sq = {p: sum(v * v for v in d) for p, d in ds.items()}

    def tstat(p, sm):
        m = sm / n
        var = (sq[p] - n * m * m) / (n - 1)
        return (m / math.sqrt(var / n)) if var > 0 else 0.0

    tobs = {p: tstat(p, sum(ds[p])) for p in ds}
    bp = max(tobs, key=lambda p: tobs[p])
    t0 = tobs[bp]
    rng = random.Random(seed)
    items = list(ds.items())
    ge = 0
    for _ in range(ndraw):
        sgn = [1.0 if rng.random() < 0.5 else -1.0 for _ in range(n)]
        tmax = -1e18
        for p, d in items:
            t = tstat(p, sum(map(mul, sgn, d)))
            if t > tmax:
                tmax = t
        if tmax >= t0:
            ge += 1
    return {"reference": ref, "family_size": len(ds), "n": n, "argmax": bp, "t": round(t0, 2),
            "p_one_sided_uncorrected": round(0.5 * math.erfc(t0 / math.sqrt(2)), 4),
            "p_familywise": round((ge + 1) / (ndraw + 1), 4), "draws": ndraw}


def cell_stats(vals, oracle_vals):
    xs = [v for v in vals if v == v]
    if not xs:
        return {"n": 0}
    n = len(xs)
    m = sum(xs) / n
    sx = sorted(xs)
    out = {"n": n, "mean": round(m, 4), "win": round(sum(1 for x in xs if x > 0) / n, 4),
           "p10": round(q(sx, 0.1), 4), "p50": round(q(sx, 0.5), 4), "p90": round(q(sx, 0.9), 4)}
    if n >= 2:
        out["se"] = round(math.sqrt(sum((v - m) ** 2 for v in xs) / (n - 1) / n), 4)
    ox = [v for v in oracle_vals if v == v]
    om = sum(ox) / len(ox) if ox else 0.0
    # a share of the ceiling only means anything when the policy itself makes money; where it loses,
    # mean / mean(oracle) is a negative number that is NOT a share of anything (see DEFINITIONS)
    out["capture"] = round(m / om, 4) if (om > 0 and m > 0) else None
    out["capture_defined"] = bool(om > 0 and m > 0)
    if om > 0 and m <= 0:
        out["mean_over_oracle_undefined_because"] = "the policy's own mean is not positive"
    return out


def cells(recs, ci, perm=False):
    base = ci * NPOL
    gid = [rec.get("g") for rec in recs]
    if any(g is None for g in gid):
        gid = None
    cols = {}
    for pol in POLICIES:
        cols[pol] = [rec["sim"][base + IDX[pol]] for rec in recs]
    oracle = cols["oracle"]
    h5 = cols["hold_5"]
    h6 = cols["hold_6"]
    fl = cols["flip"]
    out = {}
    for pol in POLICIES:
        c = cell_stats(cols[pol], oracle)
        if pol != "oracle" and c.get("n", 0) >= 2:
            c["vs_hold_5"] = paired(cols[pol], h5, gid)
            c["vs_hold_6"] = paired(cols[pol], h6, gid)
            c["vs_flip"] = paired(cols[pol], fl, gid)
        out[pol] = c
    # ranking and the tie set.  The leader is itself the argmax of 31 correlated candidates, so the
    # bar for calling it separated is two CLUSTERED standard errors, not one iid one.
    adv = [p for p in ADVICE if out[p].get("n", 0) >= 2]
    if adv:
        bp = max(adv, key=lambda p: out[p]["mean"])
        tied1, tied2, margins = [], [], []
        for p in adv:
            if p == bp:
                continue
            d = paired(cols[p], cols[bp], gid)
            if d is None:
                continue
            margins.append((d["_d"], p, d))
            if d["_d"] >= -d["_se"]:
                tied1.append(p)
            if d["_d"] >= -SEP_SE * d["_se_c"]:
                tied2.append(p)
        margins.sort(key=lambda t: -t[0])
        ru = margins[0] if margins else None
        rank = sorted(adv, key=lambda p: -out[p]["mean"])
        out["leader"] = {
            "policy": bp, "mean": out[bp]["mean"], "n": out[bp]["n"],
            "n_candidates": len(adv),
            "runner_up": ru[1] if ru else None,
            "margin_over_runner_up": ({"d": round(-ru[2]["_d"], 4), "se": ru[2]["se"],
                                       "se_cluster": ru[2].get("se_cluster"),
                                       "t": round(-ru[2]["_d"] / ru[2]["_se"], 2) if ru[2]["_se"] > 0 else None,
                                       "t_cluster": round(-ru[2]["_d"] / ru[2]["_se_c"], 2) if ru[2]["_se_c"] > 0 else None}
                                      if ru else None),
            "n_within_1se": len(tied1),
            "within_1se": sorted(tied1, key=lambda p: -out[p]["mean"]),
            "n_within_2se_cluster": len(tied2),
            "within_2se_cluster": sorted(tied2, key=lambda p: -out[p]["mean"]),
            "separated": len(tied2) == 0,
            "rank_top8": [(p, out[p]["mean"]) for p in rank[:8]],
            "provisional": out[bp]["n"] < MIN_N,
        }
        best_ratio = max((p for p in RATIO_POLS if out[p].get("n", 0) >= 2),
                         key=lambda p: out[p]["mean"], default=None)
        if best_ratio:
            br = {
                "policy": best_ratio, "mean": out[best_ratio]["mean"],
                "selected_from": len(RATIO_POLS),
                "vs_hold_5": out[best_ratio].get("vs_hold_5"),
                "vs_hold_6": out[best_ratio].get("vs_hold_6"),
                "vs_flip": out[best_ratio].get("vs_flip"),
                "capture": out[best_ratio].get("capture"),
                "is_cell_leader": best_ratio == bp,
                "tied_with_leader": best_ratio in tied2 or best_ratio == bp,
                "winners_curse": "selected as the maximum of " + str(len(RATIO_POLS)) + " correlated "
                                 "variants inside this very cell; its mean and its paired differences "
                                 "are biased upward and its 1-SE marks are not a test",
            }
            if perm and out[best_ratio]["n"] >= MIN_N:
                br["p_familywise_vs_hold_5"] = maxt_perm(cols, "hold_5", RATIO_POLS)
                br["p_familywise_vs_hold_6"] = maxt_perm(cols, "hold_6", RATIO_POLS)
                br["p_familywise_vs_flip"] = maxt_perm(cols, "flip", RATIO_POLS)
                br["p_familywise_all_advice_vs_hold_5"] = maxt_perm(
                    cols, "hold_5", [q for q in ADVICE if q != "hold_5"])
            out["best_ratio"] = br
        # what each family captures of the oracle ceiling
        def famcap(pols):
            # the family's best policy BY MEAN; its capture is null where its own mean is not
            # positive, because a negative mean / a positive ceiling is not a share of anything
            cands = [p for p in pols if out[p].get("n", 0) >= 2]
            if not cands:
                return None
            b = max(cands, key=lambda p: out[p]["mean"])
            return {"policy": b, "mean": out[b]["mean"], "capture": out[b].get("capture"),
                    "capture_defined": bool(out[b].get("capture_defined"))}
        out["family_capture"] = {
            "oracle_mean": out["oracle"].get("mean"),
            "ratio_a": famcap(RATIO_A), "ratio_b": famcap(RATIO_B),
            "ratio_all": famcap(RATIO_POLS),
            "baseline": famcap([p for p in BASE_POLS if p != "oracle"]),
            "flip": out["flip"].get("capture"), "flow": out["flow"].get("capture"),
            "hold_5": out["hold_5"].get("capture"),
        }
    out["n"] = len(recs)
    return out


def split_half(recs, ci):
    """Out of sample. Sort the cell by slot, choose the best ratio variant on the earlier half and
    measure THAT variant on the later half. Nothing else in this file is out of sample."""
    n = len(recs)
    if n < SPLIT_MIN_N:
        return None
    ss = sorted(recs, key=lambda r: (r["s"] if r.get("s") is not None else 0))
    h = n // 2
    A, B = ss[:h], ss[h:]
    base = ci * NPOL

    def colsof(sub):
        return {p: [r["sim"][base + IDX[p]] for r in sub] for p in POLICIES}

    def gidof(sub):
        g = [r.get("g") for r in sub]
        return None if any(x is None for x in g) else g

    ca, cb = colsof(A), colsof(B)
    ga, gb = gidof(A), gidof(B)

    def mn(c, p):
        xs = [x for x in c[p] if x == x]
        return (sum(xs) / len(xs)) if len(xs) >= 2 else None

    ra = [p for p in RATIO_POLS if mn(ca, p) is not None]
    rb = [p for p in RATIO_POLS if mn(cb, p) is not None]
    if not ra or not rb:
        return None
    a1 = max(ra, key=lambda p: mn(ca, p))
    a2 = max(rb, key=lambda p: mn(cb, p))
    advb = [p for p in ADVICE if mn(cb, p) is not None]
    rankb = sorted(advb, key=lambda p: -mn(cb, p))
    l1c = [p for p in ADVICE if mn(ca, p) is not None]
    l1 = max(l1c, key=lambda p: mn(ca, p)) if l1c else None
    return {
        "n": n, "n_train": len(A), "n_test": len(B),
        "split_slot": B[0].get("s") if B else None,
        "train_best_ratio": a1, "test_best_ratio": a2, "repeats": a1 == a2,
        "train_leader_any": l1,
        "train_vs_hold_5": paired(ca[a1], ca["hold_5"], ga),
        "train_vs_flip": paired(ca[a1], ca["flip"], ga),
        "test_vs_hold_5": paired(cb[a1], cb["hold_5"], gb),
        "test_vs_hold_6": paired(cb[a1], cb["hold_6"], gb),
        "test_vs_flip": paired(cb[a1], cb["flip"], gb),
        "test_rank_of_train_best": (rankb.index(a1) + 1) if a1 in rankb else None,
        "n_advice_ranked": len(rankb),
        "test_mean_train_best": round(mn(cb, a1), 4),
        "test_mean_hold_5": round(mn(cb, "hold_5"), 4) if mn(cb, "hold_5") is not None else None,
        "test_mean_flip": round(mn(cb, "flip"), 4) if mn(cb, "flip") is not None else None,
    }


def combo_corr(sub, ci_a, ci_b, pol, ref="hold_5"):
    """Correlation of the per-row paired difference (pol - ref) between two (size, position) combos
    of the SAME rows. Near 1 means the second combo is the first re-priced, not further evidence."""
    ia = ci_a * NPOL + IDX[pol]
    ib = ci_b * NPOL + IDX[pol]
    ra = ci_a * NPOL + IDX[ref]
    rb = ci_b * NPOL + IDX[ref]
    xs, ys = [], []
    for r in sub:
        v = r["sim"]
        a1, a2, b1, b2 = v[ia], v[ra], v[ib], v[rb]
        if a1 == a1 and a2 == a2 and b1 == b1 and b2 == b2:
            xs.append(a1 - a2)
            ys.append(b1 - b2)
    n = len(xs)
    if n < 3:
        return None
    mx, my = sum(xs) / n, sum(ys) / n
    sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    sxx = sum((x - mx) ** 2 for x in xs)
    syy = sum((y - my) ** 2 for y in ys)
    if sxx <= 0 or syy <= 0:
        return None
    return round(sxy / math.sqrt(sxx * syy), 4)


def g_bucket(g):
    return "<0.5" if g < 0.5 else ("0.5-1" if g < 1.0 else ">=1")


# ---------------------------------------------------------------------------------------------
def main():
    args = [a for a in sys.argv[1:]]
    rows_dir = ROWS_DIR
    out_dir = OUT_DIR
    ident_n = IDENTITY_N
    md_only = False
    i = 0
    while i < len(args):
        if args[i] == "--md-only":
            md_only = True
            i += 1
        elif args[i] == "--out":
            out_dir = args[i + 1]
            i += 2
        elif args[i] == "--identity":
            ident_n = int(args[i + 1])
            i += 2
        elif args[i] == "--venue":
            if i + 1 >= len(args):
                sys.exit("--venue needs a value: pump_curve, pump_curve_custom_quote or launchlab")
            VENUE["name"] = args[i + 1]
            if VENUE["name"] not in ("pump_curve", "pump_curve_custom_quote", "launchlab"):
                sys.exit(f"--venue {VENUE['name']}: expected pump_curve, pump_curve_custom_quote or launchlab")
            i += 2
        else:
            rows_dir = args[i]
            i += 1
    if md_only:
        res = json.load(open(os.path.join(out_dir, "ratio_test.json")))
        write_md(res, os.path.join(out_dir, "RATIO_TEST.md"))
        print("rebuilt RATIO_TEST.md from ratio_test.json", file=sys.stderr)
        return 0
    files = row_files(rows_dir)
    if not files:
        print(f"no rows in {rows_dir}", file=sys.stderr)
        return 1
    print(f"venue {VENUE['name']}: rows of any other venue are skipped", file=sys.stderr, flush=True)
    t0 = time.time()
    print(f"identity check on {ident_n} rows ...", file=sys.stderr, flush=True)
    ident = identity_check(files, ident_n)
    print(json.dumps(ident["max_abs_deviation_after_5dp_rounding"]), file=sys.stderr, flush=True)
    if not ident["passed"]:
        print("IDENTITY CHECK FAILED - refusing to report", file=sys.stderr)
        json.dump({"identity_check": ident, "aborted": True},
                  open(os.path.join(out_dir, "ratio_test.json"), "w"), indent=1)
        return 2

    recs_C, recs_W = [], []
    per_file = {}
    smin = smax = None
    n_rows = 0
    mint_id, cre_id = {}, {}               # interned cluster keys, to keep the row store small
    seen = {"C": {"m": set(), "c": set()}, "W": {"m": set(), "c": set()}}

    # ---- structural counters, kept for TWO populations ---------------------------------------
    #   all = every row read;  sim = only the rows the tables of sections 1-3 actually simulate
    #   (the lane W filter below). Section 0.1 reasons about the second one, so both are published.
    def new_st():
        return {"rows": 0, "slots": 0, "net_pos": 0, "net_nonpos": 0, "empty": 0, "cre_pos": 0,
                "cre_lt_half": 0, "lead_ge_half": 0,
                "dec_a": 0, "dec_b": 0, "dec_a_net_pos": 0, "dec_b_net_pos": 0,
                "dec_a_net_nonpos": 0, "dec_b_net_nonpos": 0,
                "rise_a_net_nonpos": 0, "rise_b_net_nonpos": 0}

    def new_fc():
        return {"ratio_earlier": 0, "same_slot": 0, "flow_earlier": 0, "neither": 0,
                "ratio_only": 0, "flow_only": 0, "ratio_first_or_only": 0, "rows": 0}

    ST = {"all": new_st(), "sim": new_st()}
    FC = {pop: {cv: {fd: new_fc() for fd in ("net_leg_only", "full_flow_rule")}
                for cv in ("a", "b")} for pop in ("all", "sim")}

    for p, r in iter_rows(files):
        n_rows += 1
        per_file[os.path.basename(p)] = per_file.get(os.path.basename(p), 0) + 1
        s = r.get("s")
        if s is not None:
            smin = s if smin is None else min(smin, s)
            smax = s if smax is None else max(smax, s)
        ft = ratio_features(r)
        nb, ns, net = r["buys_lam_k"], r["sells_lam_k"], r["net_lam_k"]
        pe = r["price_end_k"]
        lane = r["lane"]
        # the lane filter of the tables, decided BEFORE the counters so both populations are kept
        in_sim = not (lane == "W" and (r.get("age_bucket") == "0"
                                       or r.get("size_bucket") not in W_SIZE_BUCKETS))
        pops = ("all", "sim") if in_sim else ("all",)
        for pop in pops:
            ST[pop]["rows"] += 1
        # ---- structural question 1 (slots k = 1..10, before any exit) -------------------------
        fa = fb = ff_net = ff_full = None
        peak = pe[0]
        for k in range(1, KMAX + 1):
            npos = net[k] > 0
            empty = (nb[k] + ns[k] == 0)
            cre = r["creator_sell_lam_k"][k]
            lead_hi = r["lead_sell_lam_k"][k] >= HALF_LAM
            for pop in pops:
                T = ST[pop]
                T["slots"] += 1
                T["net_pos" if npos else "net_nonpos"] += 1
                if empty:
                    T["empty"] += 1
                if cre > 0:
                    T["cre_pos"] += 1
                    if cre < HALF_LAM:
                        T["cre_lt_half"] += 1
                if lead_hi:
                    T["lead_ge_half"] += 1
                for cv, dec in (("a", ft["dec_a"]), ("b", ft["dec_b"])):
                    if dec[k]:
                        T["dec_" + cv] += 1
                        T["dec_" + cv + ("_net_pos" if npos else "_net_nonpos")] += 1
                    elif not npos:
                        T["rise_" + cv + "_net_nonpos"] += 1
            if fa is None and ft["dec_a"][k]:
                fa = k
            if fb is None and ft["dec_b"][k]:
                fb = k
            # two readings of "when would the flow rule fire":
            #   net_leg_only    the first k with net_lam_k <= 0 (the leg the earlier draft used)
            #   full_flow_rule  the `flow` policy as this file defines it - net <= 0, OR an end price
            #                   at or below 0.90 x the running peak, OR the k = 10 deadline. The price
            #                   leg is read off the row's own end prices, without our fill's impact,
            #                   because this counter is position-free; inside sim_pol the same leg is
            #                   evaluated on the live constant product with our fill priced in.
            px_k = pe[k]
            if px_k > peak:
                peak = px_k
            if ff_net is None and net[k] <= 0:
                ff_net = k
            if ff_full is None and (net[k] <= 0 or px_k <= 0.90 * peak or k == KMAX):
                ff_full = k
        for cv, fk in (("a", fa), ("b", fb)):
            for fd, ffk in (("net_leg_only", ff_net), ("full_flow_rule", ff_full)):
                for pop in pops:
                    c = FC[pop][cv][fd]
                    c["rows"] += 1
                    if fk is None and ffk is None:
                        c["neither"] += 1
                    elif fk is None:
                        c["flow_only"] += 1
                    elif ffk is None:
                        c["ratio_only"] += 1
                        c["ratio_first_or_only"] += 1
                    elif fk < ffk:
                        c["ratio_earlier"] += 1
                        c["ratio_first_or_only"] += 1
                    elif fk == ffk:
                        c["same_slot"] += 1
                    else:
                        c["flow_earlier"] += 1
        # ---- the simulations ---------------------------------------------------------------
        if not in_sim:
            continue
        combos = COMBOS_C if lane == "C" else COMBOS_W
        o = row_o(r)
        a = array("d")
        gs = []
        for sz, pos in combos:
            pp = r["positions"].get(pos)
            S_ = float(sz)
            gs.append(pp["G"] if pp else NAN)
            for pol in POLICIES:
                if pp is None:
                    a.append(NAN)
                    continue
                v = sim_pol(o, pp["vs"], pp["vt"], pol, pp["G_lam"], S_, ft)
                a.append(NAN if v is None else v / S_)
        mk, ck = r.get("m"), r.get("creator")
        if mk not in mint_id:
            mint_id[mk] = len(mint_id)
        if ck not in cre_id:
            cre_id[ck] = len(cre_id)
        seen[lane]["m"].add(mint_id[mk])
        seen[lane]["c"].add(cre_id[ck])
        rec = {"sim": a, "G": gs, "s": s}
        if lane == "C":
            rec["cls"] = r.get("creator_class")
            rec["g"] = cre_id[ck]      # one row per mint in lane C; the repeat unit is the creator
            recs_C.append(rec)
        else:
            rec["hot"] = bool(r.get("hot"))
            rec["sb"] = r.get("size_bucket")
            rec["g"] = mint_id[mk]     # lane W triggers the same launch again and again
            recs_W.append(rec)
        if n_rows % 10000 == 0:
            print(f"  {n_rows} rows, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)

    print(f"{n_rows} rows read, C {len(recs_C)}, W {len(recs_W)}, {time.time() - t0:.0f}s",
          file=sys.stderr, flush=True)

    # ---- cells --------------------------------------------------------------------------
    # `perm` runs the family-wise sign-flip test inside the cell; `split_half` re-selects the best
    # ratio variant on the earlier half of the cell and scores it on the later half.
    sh_list = []
    row_sets = {}
    subs = {}
    res_C = {}
    for cls in C_CLASSES:
        sub = recs_C if cls == "all" else [x for x in recs_C if x["cls"] == cls]
        row_sets[("C", cls)] = len(sub)
        subs[("C", cls)] = sub
        res_C[cls] = {}
        for ci, ck in enumerate(CK_C):
            res_C[cls][ck] = cells(sub, ci, perm=(len(sub) >= MIN_N))
            sh = split_half(sub, ci)
            if sh:
                sh_list.append(dict(lane="C", cell=cls, combo=ck,
                                    rollup=(("C", cls) in ROLLUP_CELLS),
                                    canonical=(ck == CANON_COMBO), **sh))
        print(f"  cells C.{cls} done, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)
    res_W = {}
    for hot in (True, False):
        for sb in W_SIZE_BUCKETS + ("all",):
            key = f"{'hot' if hot else 'cold'}.{sb}"
            sub = [x for x in recs_W if x["hot"] == hot and (sb == "all" or x["sb"] == sb)]
            row_sets[("W", key)] = len(sub)
            subs[("W", key)] = sub
            res_W[key] = {}
            for ci, ck in enumerate(CK_W):
                res_W[key][ck] = cells(sub, ci, perm=(len(sub) >= MIN_N))
                sh = split_half(sub, ci)
                if sh:
                    sh_list.append(dict(lane="W", cell=key, combo=ck,
                                        rollup=(("W", key) in ROLLUP_CELLS),
                                        canonical=(ck == CANON_COMBO), **sh))
            print(f"  cells W.{key} done, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)

    # ---- the two best cells of each lane, split by the flow behind the fill --------------
    def two_best(res, prim, pool):
        cands = [(k, v[prim]["leader"]["mean"]) for k, v in res.items()
                 if v[prim].get("leader") and v[prim]["n"] >= MIN_N and k not in pool]
        cands.sort(key=lambda t: -t[1])
        return [k for k, _ in cands[:2]]

    best_C = two_best(res_C, "s1_p1", ("all",))
    best_W = two_best(res_W, "s1_p1", ("hot.all", "cold.all"))
    gsplit = {"C": {}, "W": {}}
    for cls in best_C:
        sub0 = [x for x in recs_C if x["cls"] == cls]
        gsplit["C"][cls] = {}
        for ci, ck in enumerate(CK_C):
            gsplit["C"][cls][ck] = {lab: cells([x for x in sub0 if g_bucket(x["G"][ci]) == lab], ci)
                                    for lab in G_LABELS}   # no permutation: descriptive split
    for key in best_W:
        hot = key.startswith("hot")
        sb = key.split(".", 1)[1]
        sub0 = [x for x in recs_W if x["hot"] == hot and (sb == "all" or x["sb"] == sb)]
        gsplit["W"][key] = {}
        for ci, ck in enumerate(CK_W):
            gsplit["W"][key][ck] = {lab: cells([x for x in sub0 if g_bucket(x["G"][ci]) == lab], ci)
                                    for lab in G_LABELS}

    # ---- structural answers --------------------------------------------------------------
    # Both populations are published: "all_rows" is every row read, "simulated_rows" is only the
    # rows the tables of sections 1-3 actually simulate. Section 0.1 reasons about the second.
    def q1_block(pop):
        T = ST[pop]
        tot = max(1, T["slots"])
        blk = {"rows": T["rows"], "row_slots_examined": T["slots"],
               "share_slots_net_positive": round(T["net_pos"] / tot, 4),
               "share_slots_empty": round(T["empty"] / tot, 4)}
        for cv in ("a", "b"):
            blk[f"convention_{cv}"] = {
                "share_declining": round(T[f"dec_{cv}"] / tot, 4),
                "share_declining_and_net_positive": round(T[f"dec_{cv}_net_pos"] / tot, 4),
                "share_of_declines_that_are_net_positive":
                    round(T[f"dec_{cv}_net_pos"] / max(1, T[f"dec_{cv}"]), 4),
                "share_of_net_positive_slots_that_decline":
                    round(T[f"dec_{cv}_net_pos"] / max(1, T["net_pos"]), 4),
                "first_trigger_vs_flow": FC[pop][cv],
            }
        return blk

    def hx_block(pop):
        T = ST[pop]
        return {"rows": T["rows"], "row_slots": T["slots"],
                "slots_with_a_creator_sell": T["cre_pos"],
                "of_them_below_0.5_SOL": T["cre_lt_half"],
                "share_of_creator_sells_below_0.5_SOL":
                    round(T["cre_lt_half"] / max(1, T["cre_pos"]), 4),
                "slots_with_a_lead_sell_ge_0.5_SOL": T["lead_ge_half"]}

    structural = {
        "populations": {
            "all_rows": ST["all"]["rows"],
            "simulated_rows": ST["sim"]["rows"],
            "note": "all_rows is every row read; simulated_rows is the subset the tables of sections "
                    "1-3 simulate (lane C in full, lane W only age >= 1 and trigger >= 2 SOL). The "
                    "two populations are not interchangeable and both are given for every counter",
        },
        "q1_ratio_declines_while_net_flow_positive": {
            "note": "every row, slots k = 1..10, before any exit; this is the population of decisions "
                    "the two rules can disagree on. first_trigger_vs_flow is given against two "
                    "readings of the flow rule: net_leg_only (the first k with net_lam_k <= 0) and "
                    "full_flow_rule (the `flow` policy of this file - net <= 0, or an end price at or "
                    "below 0.90 x the running peak, or the k = 10 deadline). The price leg is read "
                    "off the row's own end prices, without our fill's impact, because this counter is "
                    "position-free; under full_flow_rule the flow rule always fires by k = 10, so "
                    "`ratio_only` and `neither` are empty there by construction",
            "all_rows": q1_block("all"),
            "simulated_rows": q1_block("sim"),
        },
        "hard_exit_frequency": {
            "note": "the brief's creator-sell exit fires on any creator sell; ratio_full_r05 re-runs "
                    "ratio_full with the engine's >= 0.5 SOL threshold so the difference is priced",
            "all_rows": hx_block("all"),
            "simulated_rows": hx_block("sim"),
        },
        "clustering": {
            "note": "rows are not independent. Lane C carries one row per mint but repeat creators, "
                    "so lane C paired differences are clustered on the CREATOR; lane W triggers the "
                    "same launch again and again, so lane W is clustered on the MINT. Every paired "
                    "difference in this file carries se_cluster next to the iid se",
            "lane_C": {"rows": len(recs_C), "distinct_mints": len(seen["C"]["m"]),
                       "distinct_creators": len(seen["C"]["c"]),
                       "rows_per_mint": round(len(recs_C) / max(1, len(seen["C"]["m"])), 2),
                       "rows_per_creator": round(len(recs_C) / max(1, len(seen["C"]["c"])), 2),
                       "cluster_used": "creator"},
            "lane_W": {"rows": len(recs_W), "distinct_mints": len(seen["W"]["m"]),
                       "distinct_creators": len(seen["W"]["c"]),
                       "rows_per_mint": round(len(recs_W) / max(1, len(seen["W"]["m"])), 2),
                       "rows_per_creator": round(len(recs_W) / max(1, len(seen["W"]["c"])), 2),
                       "cluster_used": "mint"},
        },
    }

    # capture summary over the reported cells
    cap = []
    for lane, res, cks in (("C", res_C, CK_C), ("W", res_W, CK_W)):
        for key, v in res.items():
            for ck in cks:
                c = v[ck]
                if c.get("n", 0) < MIN_N or not c.get("family_capture"):
                    continue
                fc = c["family_capture"]
                cap.append({"lane": lane, "cell": key, "combo": ck, "n": c["n"],
                            "oracle_mean": fc["oracle_mean"],
                            "ratio_best": fc["ratio_all"], "baseline_best": fc["baseline"],
                            "flip_capture": fc["flip"], "flow_capture": fc["flow"],
                            "hold_5_capture": fc["hold_5"]})
    structural["q2_oracle_capture"] = {
        "note": "capture = mean(policy) / mean(oracle) on the same rows; the oracle is the best single "
                "end-of-slot sale inside k = 0..20 with our own fill priced in, i.e. the ceiling a "
                "perfect-foresight single exit reaches",
        "cells": cap,
    }

    # how much of a second combo is new information: the correlation of the per-row paired difference
    # of the cell's own best ratio variant between s1_p1 and s3_p1
    combo_rho = {}
    for (lane, key), sub in subs.items():
        if len(sub) < MIN_N:
            continue
        c0 = (res_C if lane == "C" else res_W)[key][CANON_COMBO]
        br = (c0.get("best_ratio") or {}).get("policy")
        if not br:
            continue
        ci_b = CK_C.index("s3_p1") if lane == "C" else CK_W.index("s3_p1")
        rho = combo_corr(sub, 0, ci_b, br)
        if rho is not None:
            combo_rho[f"{lane}.{key}"] = rho

    sh_index = {(x["lane"], x["cell"], x["combo"]): x for x in sh_list}
    h2h = []
    for lane, r_, cks in (("C", res_C, CK_C), ("W", res_W, CK_W)):
        for key, v in r_.items():
            for ck in cks:
                c = v[ck]
                if c.get("n", 0) == 0 or not c.get("leader"):
                    continue
                ld = c["leader"]
                br = c.get("best_ratio") or {}
                rollup = (lane, key) in ROLLUP_CELLS
                sh = sh_index.get((lane, key, ck))
                h2h.append({
                    "lane": lane, "cell": key, "combo": ck, "n": c["n"],
                    "provisional": c["n"] < MIN_N,
                    # the bookkeeping that stops these being counted as independent tests
                    "row_set": f"{lane}.{key}",
                    "canonical_combo": ck == CANON_COMBO,
                    "rollup": rollup,
                    "disjoint": (ck == CANON_COMBO) and not rollup,
                    "leader": ld["policy"], "leader_mean": ld["mean"],
                    "n_within_1se": ld["n_within_1se"],
                    "n_within_2se_cluster": ld["n_within_2se_cluster"],
                    "separated": ld["separated"], "n_candidates": ld["n_candidates"],
                    "runner_up": ld["runner_up"], "margin": ld["margin_over_runner_up"],
                    "best_ratio": br.get("policy"), "best_ratio_mean": br.get("mean"),
                    "best_ratio_vs_hold_5": br.get("vs_hold_5"),
                    "best_ratio_vs_hold_6": br.get("vs_hold_6"),
                    "best_ratio_vs_flip": br.get("vs_flip"),
                    "best_ratio_is_leader": br.get("is_cell_leader"),
                    "best_ratio_tied_with_leader": br.get("tied_with_leader"),
                    "p_familywise_vs_hold_5": (br.get("p_familywise_vs_hold_5") or {}).get("p_familywise"),
                    "p_familywise_vs_hold_6": (br.get("p_familywise_vs_hold_6") or {}).get("p_familywise"),
                    "p_familywise_vs_flip": (br.get("p_familywise_vs_flip") or {}).get("p_familywise"),
                    "p_familywise_all_advice_vs_hold_5":
                        (br.get("p_familywise_all_advice_vs_hold_5") or {}).get("p_familywise"),
                    "split_half_test_vs_hold_5": (sh or {}).get("test_vs_hold_5"),
                    "split_half_test_vs_hold_6": (sh or {}).get("test_vs_hold_6"),
                    "split_half_test_vs_flip": (sh or {}).get("test_vs_flip"),
                    "split_half_repeats": (sh or {}).get("repeats"),
                    "hold_5_mean": c["hold_5"].get("mean"),
                    "hold_6_mean": c["hold_6"].get("mean"), "flip_mean": c["flip"].get("mean"),
                    "flow_mean": c["flow"].get("mean"), "oracle_mean": c["oracle"].get("mean"),
                })

    res = {
        "generated_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "rows_dir": rows_dir,
        "files": [os.path.basename(f) for f in files],
        "rows_per_file": per_file,
        "rows_total": n_rows,
        "rows_lane_C": len(recs_C),
        "rows_lane_W_selected": len(recs_W),
        "slot_min": smin, "slot_max": smax,
        "slot_span": (smax - smin) if (smin is not None and smax is not None) else None,
        "approx_hours": round((smax - smin) * 0.4 / 3600.0, 2) if smin is not None else None,
        "identity_check": ident,
        "definitions": DEFINITIONS,
        "policies": list(POLICIES),
        "lane_C": res_C,
        "lane_W": res_W,
        "best_cells": {"C": best_C, "W": best_W},
        "g_split": gsplit,
        "head_to_head": h2h,
        "split_half": sh_list,
        "row_sets": {
            "note": "the distinct row populations behind the cells. A (size, position) combo is the "
                    "same rows re-priced, not more data; a rollup cell is the union of the cells "
                    "under it. The counts in section 0.1 use only the canonical combo "
                    + CANON_COMBO + " of the non-rollup cells",
            "canonical_combo": CANON_COMBO,
            "rollup_cells": sorted(f"{a}.{b}" for a, b in ROLLUP_CELLS),
            "n_cell_combos": len(h2h),
            "n_distinct_row_sets": len(row_sets),
            "n_disjoint_row_sets": sum(1 for k in row_sets if k not in ROLLUP_CELLS),
            "combo_paired_difference_correlation": {
                "note": "correlation, across the rows of the cell, between the per-row paired "
                        "difference (best ratio variant - hold_5) at s1_p1 and the same at s3_p1. "
                        "Near 1 means the second combo is the same rows re-priced, not more evidence",
                "per_row_set": combo_rho,
                "min": min(combo_rho.values()) if combo_rho else None,
                "max": max(combo_rho.values()) if combo_rho else None,
            },
            "sizes": {f"{a}.{b}": v for (a, b), v in sorted(row_sets.items())},
        },
        "structural": structural,
        "seconds": round(time.time() - t0, 1),
    }
    with open(os.path.join(out_dir, "ratio_test.json"), "w") as f:
        json.dump(strip_private(res), f, indent=1)
    write_md(res, os.path.join(out_dir, "RATIO_TEST.md"))
    print(f"wrote ratio_test.json and RATIO_TEST.md in {out_dir} ({time.time() - t0:.0f}s)",
          file=sys.stderr)
    return 0


# ---------------------------------------------------------------------------------------------
def f4(x):
    return "-" if x is None or x != x else f"{x:+.4f}"


def fcap(c):
    """A share of the oracle ceiling, or n/a where the policy's own mean is not positive."""
    if not c:
        return "-"
    v = c.get("capture")
    if v is None:
        return "n/a" if c.get("mean") is not None else "-"
    return format(v, ".3f")


def sec(d):
    """The standard error every decision in this file is taken on: clustered where it exists."""
    if not d:
        return None
    return d.get("se_cluster", d.get("se"))


def fpm(d):
    """d +/- its CLUSTERED standard error."""
    if not d:
        return "-"
    return f"{d['d']:+.4f} +/- {sec(d):.4f}"


def fpm_both(d):
    if not d:
        return "-"
    return f"{d['d']:+.4f} +/- {d['se']:.4f}i / {sec(d):.4f}c"


def fp(x):
    return "-" if x is None else f"{x:.3f}"


def better(d, k=1.0):
    return bool(d) and sec(d) is not None and d["d"] > k * sec(d)


def worse(d, k=1.0):
    return bool(d) and sec(d) is not None and d["d"] < -k * sec(d)


def md_table(md, cell, title, note=None):
    n = cell.get("n", 0)
    md.append(f"#### {title}  (n = {n}{'  **PROVISIONAL**' if n < MIN_N else ''})")
    md.append("")
    if note:
        md.append(note)
        md.append("")
    if n == 0:
        md.append("_empty cell_")
        md.append("")
        return
    md.append("| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |")
    md.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    lead = cell.get("leader", {})
    tie = lead.get("within_2se_cluster", lead.get("within_1se", []))
    order = [p for p in POLICIES if p != "oracle"]
    order.sort(key=lambda p: -(cell[p].get("mean") if cell[p].get("n", 0) else -9))
    order.append("oracle")
    for p in order:
        c = cell.get(p, {})
        if not c.get("n"):
            continue
        mark = " **<-**" if p == lead.get("policy") else (" *~*" if p in tie else "")
        md.append(f"| `{p}`{mark} | {c['n']} | {f4(c.get('mean'))} | {c.get('win', 0):.3f} | "
                  f"{f4(c.get('p10'))} | {f4(c.get('p50'))} | {f4(c.get('p90'))} | "
                  f"{fcap(c)} | {fpm(c.get('vs_hold_5'))} | {fpm(c.get('vs_hold_6'))} | "
                  f"{fpm(c.get('vs_flip'))} |")
    md.append("")
    md.append("_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; "
              "`capture` is n/a wherever the policy's own mean is not positive._")
    md.append("")
    if lead:
        nt = lead.get("n_within_2se_cluster", 0)
        md.append(f"Leader `{lead['policy']}` {f4(lead['mean'])}; runner-up `{lead['runner_up']}` "
                  f"by {fpm(lead['margin_over_runner_up'])} "
                  f"(t {lead['margin_over_runner_up']['t_cluster'] if lead.get('margin_over_runner_up') else '-'} "
                  f"clustered); **{nt} of {lead['n_candidates']} policies are within "
                  f"{SEP_SE:.0f} clustered standard errors of it**"
                  + (" - the cell's answer is the tied set, not the argmax."
                     if nt > 0 else " - the winner is separated."))
        br = cell.get("best_ratio")
        if br:
            pf5 = (br.get("p_familywise_vs_hold_5") or {}).get("p_familywise")
            pff = (br.get("p_familywise_vs_flip") or {}).get("p_familywise")
            md.append(f"Best ratio variant `{br['policy']}` {f4(br['mean'])} - **the argmax of "
                      f"{br.get('selected_from', len(RATIO_POLS))} variants inside this cell, so its "
                      f"margins are the maximum of a search and are biased upward**: "
                      f"vs hold_5 {fpm(br['vs_hold_5'])}, vs hold_6 {fpm(br.get('vs_hold_6'))}, "
                      f"vs flip {fpm(br['vs_flip'])}, capture {fcap(cell.get(br['policy'], {}))}. "
                      f"Family-wise sign-flip p (corrected for the 24-way search): "
                      f"vs hold_5 {fp(pf5)}, vs flip {fp(pff)}.")
    md.append("")


def reading(cell, label):
    """Two or three sentences, generated from the cell under it."""
    if cell.get("n", 0) == 0:
        return "_no rows._"
    lead = cell.get("leader")
    br = cell.get("best_ratio")
    h5, h6, fl = cell["hold_5"], cell["hold_6"], cell["flip"]
    s = []
    if lead:
        nt = lead.get("n_within_2se_cluster", 0)
        s.append(f"{label}: the argmax is `{lead['policy']}` at {f4(lead['mean'])} per SOL over "
                 f"{cell['n']} rows, with {nt} of {lead['n_candidates']} policies inside "
                 f"{SEP_SE:.0f} clustered standard errors of it"
                 + (", so this is a tie and not a win." if nt > 0 else "."))
    if br:
        d5, d6, dfl = br.get("vs_hold_5"), br.get("vs_hold_6"), br.get("vs_flip")
        pf5 = (br.get("p_familywise_vs_hold_5") or {}).get("p_familywise")
        pff = (br.get("p_familywise_vs_flip") or {}).get("p_familywise")
        s.append(f"The best of the {br.get('selected_from', len(RATIO_POLS))} ratio variants here is "
                 f"`{br['policy']}` at {f4(br['mean'])} - chosen as this cell's own maximum, so read "
                 f"it as an upper bound: vs hold_5 {fpm(d5)}, vs hold_6 {fpm(d6)}, vs flip {fpm(dfl)}, "
                 f"and once the 24-way search is corrected for, family-wise p {fp(pf5)} against hold_5 "
                 f"and {fp(pff)} against flip"
                 + (" - it clears neither at 5%." if (pf5 is None or pf5 > 0.05) and (pff is None or pff > 0.05)
                    else (" - it clears hold_5 but not flip at 5%." if (pf5 is not None and pf5 <= 0.05) and (pff is None or pff > 0.05)
                          else (" - it clears flip but not hold_5 at 5%." if (pff is not None and pff <= 0.05) and (pf5 is None or pf5 > 0.05)
                                else " - it clears both at 5%."))))
    fc = cell.get("family_capture") or {}
    ra, bb = fc.get("ratio_all") or {}, fc.get("baseline") or {}
    s.append(f"The fixed reference points are hold_5 {f4(h5.get('mean'))} (win {h5.get('win', 0):.2f}), "
             f"hold_6 {f4(h6.get('mean'))} and flip {f4(fl.get('mean'))} (win {fl.get('win', 0):.2f}); "
             f"the ceiling `oracle` is {f4(cell['oracle'].get('mean'))}, and the best ratio variant "
             f"captures {fcap(ra) if ra else '-'} of it against {fcap(bb) if bb else '-'} for the best "
             f"baseline (n/a where the policy's own mean is not positive).")
    return " ".join(s)


def write_md(res, path):
    md = []
    A = md.append
    cl = res["structural"].get("clustering", {})
    rs = res.get("row_sets", {})
    _rho = rs.get("combo_paired_difference_correlation", {}) or {}
    rho_lo = f"{_rho['min']:.3f}" if _rho.get("min") is not None else "-"
    rho_hi = f"{_rho['max']:.3f}" if _rho.get("max") is not None else "-"
    A("# RATIO_TEST - selling on the buy/sell ratio's decline, tested on the live rows")
    A("")
    A(f"Generated {res['generated_utc']} by `docs/study_v3/ratio_test.py` from "
      f"`{res['rows_dir']}` - **{res['rows_total']:,} rows** in {len(res['files'])} files "
      f"(slots {res['slot_min']}..{res['slot_max']}, {res['slot_span']:,} slots ~ "
      f"{res['approx_hours']} h). Lane C rows {res['rows_lane_C']:,}; lane W rows kept for the "
      f"tables (age >= 1, trigger >= 2 SOL) {res['rows_lane_W_selected']:,}.")
    A("")
    A(f"**Rows are not independent and every standard error here says so.** Lane W's "
      f"{cl.get('lane_W', {}).get('rows', 0):,} rows sit on "
      f"{cl.get('lane_W', {}).get('distinct_mints', 0):,} distinct mints "
      f"({cl.get('lane_W', {}).get('rows_per_mint', 0)} rows per mint) and "
      f"{cl.get('lane_W', {}).get('distinct_creators', 0):,} creators; lane C's "
      f"{cl.get('lane_C', {}).get('rows', 0):,} rows sit on "
      f"{cl.get('lane_C', {}).get('distinct_mints', 0):,} mints but only "
      f"{cl.get('lane_C', {}).get('distinct_creators', 0):,} creators "
      f"({cl.get('lane_C', {}).get('rows_per_creator', 0)} rows per creator). Every paired difference "
      f"below therefore carries a CR1 standard error clustered on the mint (lane W) or the creator "
      f"(lane C), and **that clustered error is the one every tie, separation and verdict uses**; the "
      f"iid one is shown only where the two are compared.")
    A("")
    A(f"**The cells are not independent either.** {rs.get('n_cell_combos', 0)} (cell, combo) rows in "
      f"section 5 rest on {rs.get('n_distinct_row_sets', 0)} distinct row populations, of which "
      f"{rs.get('n_disjoint_row_sets', 0)} are pairwise disjoint: a (size, position) combo is the SAME "
      f"rows re-priced (the per-row paired difference of a cell's own best ratio variant correlates "
      f"{rho_lo} to {rho_hi} between `s1_p1` and `s3_p1`), and "
      f"{', '.join('`' + x + '`' for x in rs.get('rollup_cells', []))} are the "
      f"unions of the cells under them. Every count in section 0.1 is taken over the disjoint set "
      f"(canonical combo `{rs.get('canonical_combo', 's1_p1')}`, rollups excluded).")
    A("")
    A("## 0. What was tested and how the identity was proved")
    A("")
    A("The proposal under test: **after our fill, watch each slot's buy/sell ratio and sell when it "
      "declines against the previous slot, instead of holding a fixed number of slots.** "
      "`r_k = buys_lam_k / (buys_lam_k + sells_lam_k)` over the non-affiliated other wallets' flow. "
      "A slot with no flow at all is undefined and both conventions are carried through every table: "
      "**`_a`** carries the previous slot's ratio forward, **`_b`** treats the empty slot as a decline.")
    A("")
    for k in ("hard_exits", "ratio_full", "ratio_chunk_X", "ratio_prop", "ratio_level_L",
              "ratio_two", "ratio_hold6", "ratio_g", "ratio_cum", "baselines"):
        A(f"- **{k}** - {res['definitions'][k]}")
    A("")
    ic = res["identity_check"]
    pf = ic.get("rows_per_file", {})
    A(f"**Identity check.** {ic['n_rows']} live rows were re-simulated from their own per-slot vectors "
      f"with `study_v3.simulate`, at sizes 1 and 3 SOL and the positions used below, and matched "
      f"against the row's stored `sim`, which the Rust recorder computed independently. The sample is "
      f"drawn under a **per-file quota of {ic.get('per_file_quota', '-')} rows**, so every row file "
      f"contributes - including the last one, which the live scorer may still have been appending to "
      f"while this ran "
      f"({', '.join(f'{k} {v}' for k, v in sorted(pf.items()))}). The stored "
      f"figures are rounded to 5 decimals, so the raw deviation is bounded by 5e-6; after rounding the "
      f"recomputation to 5 decimals the deviation is **exactly zero** for every policy compared "
      f"(`flip` {ic['max_abs_deviation_after_5dp_rounding']['flip']}, "
      f"`hold5` {ic['max_abs_deviation_after_5dp_rounding']['hold5']}, raw maxima "
      f"{ic['max_abs_deviation_raw']['flip']} / {ic['max_abs_deviation_raw']['hold5']}). "
      f"This file's own `flip` and `hold_5` - written in `sim_pol`, the same function every ratio "
      f"policy runs through - match the stored figures to the same zero "
      f"({ic['this_file_vs_stored_after_5dp']}). The fill, the fees, the tips, the chunk arithmetic "
      f"and the constant-product own-impact pricing are therefore the study's, and a policy below "
      f"differs from the baselines only in when and how much it sells.")
    A("")

    # ---------------- the verdict -------------------------------------------------------------
    def cellof(c):
        return (res["lane_C"] if c["lane"] == "C" else res["lane_W"])[c["cell"]][c["combo"]]

    h = [c for c in res["head_to_head"] if not c["provisional"]]
    canon = [c for c in h if c.get("canonical_combo")]
    dis = [c for c in canon if not c.get("rollup")]
    n_lead = sum(1 for c in dis if c["best_ratio_is_leader"])
    n_tied = sum(1 for c in dis if c["best_ratio_tied_with_leader"])
    n_sep = sum(1 for c in dis if c.get("separated"))
    n_sep_all = sum(1 for c in h if c.get("separated"))
    n_b5 = sum(1 for c in dis if better(c["best_ratio_vs_hold_5"]))
    n_w5 = sum(1 for c in dis if worse(c["best_ratio_vs_hold_5"]))
    n_b6 = sum(1 for c in dis if better(c.get("best_ratio_vs_hold_6")))
    n_bf = sum(1 for c in dis if better(c["best_ratio_vs_flip"]))
    n_wf = sum(1 for c in dis if worse(c["best_ratio_vs_flip"]))
    n_both = sum(1 for c in dis if better(c["best_ratio_vs_hold_5"]) and better(c["best_ratio_vs_flip"]))
    # the same counts on the whole 1-SE-iid basis the earlier draft used, for comparison
    def old_better(c, key):
        d = c.get(key)
        return bool(d) and d["d"] > d["se"]
    o_b5 = sum(1 for c in h if old_better(c, "best_ratio_vs_hold_5"))
    o_bf = sum(1 for c in h if old_better(c, "best_ratio_vs_flip"))
    o_both = sum(1 for c in h if old_better(c, "best_ratio_vs_hold_5")
                 and old_better(c, "best_ratio_vs_flip"))

    def fw_ok(c, key, thr=0.05):
        p = c.get(key)
        return p is not None and p <= thr
    fw5 = [c for c in canon if fw_ok(c, "p_familywise_vs_hold_5")]
    fw6 = [c for c in canon if fw_ok(c, "p_familywise_vs_hold_6")]
    fwf = [c for c in canon if fw_ok(c, "p_familywise_vs_flip")]
    fwboth = [c for c in canon if fw_ok(c, "p_familywise_vs_hold_5") and fw_ok(c, "p_familywise_vs_flip")]
    fw5d = [c for c in fw5 if not c.get("rollup")]
    fwfd = [c for c in fwf if not c.get("rollup")]

    shc = [x for x in res.get("split_half", []) if x.get("canonical")]
    sh_b5 = [x for x in shc if better(x.get("test_vs_hold_5"))]
    sh_bf = [x for x in shc if better(x.get("test_vs_flip"))]
    sh_wf = [x for x in shc if worse(x.get("test_vs_flip"))]
    sh_rep = [x for x in shc if x.get("repeats")]

    A("## 0.1 The verdict in one paragraph")
    A("")
    # does anything that clears both bars in sample also survive the out-of-sample half?
    sh_by = {f"{x['lane']}.{x['cell']}": x for x in shc}
    fwboth_oos = [c for c in fwboth
                  if not worse((sh_by.get(c["row_set"]) or {}).get("test_vs_flip"))]
    if len(fw5) == 0 and len(fwf) == 0:
        head = ("**No. On the live rows the declining-ratio family beats neither a fixed hold nor the "
                "flip anywhere, once the search that picked it is corrected for.**")
    elif len(fwboth) == 0:
        head = (f"**Mostly no. Once the search that picked it is corrected for, the declining-ratio "
                f"family clears a family-wise 5% bar against `hold_5` in {len(fw5)} of the "
                f"{len(canon)} distinct row-sets and against `flip` in {len(fwf)}, but in none of them "
                f"against both - and where it beats a hold it is beating a hold the engine should not "
                f"be running in that cell anyway.**")
    elif not fwboth_oos:
        head = (f"**No, on the evidence that matters. In {len(fwboth)} of the {len(canon)} distinct "
                f"row-sets ("
                + ", ".join(f"`{c['row_set']}`" for c in fwboth)
                + f") the family clears a family-wise 5% bar against both `hold_5` and `flip` in "
                f"sample - but in every one of them the out-of-sample half then puts `flip` back more "
                f"than one clustered standard error ahead of the chosen variant, so nothing survives "
                f"both corrections at once.**")
    else:
        head = (f"**Qualified yes in {len(fwboth_oos)} of the {len(canon)} distinct row-sets, and no "
                f"anywhere else: only there does the family clear a family-wise 5% bar against both "
                f"`hold_5` and `flip` and hold that up out of sample ("
                + ", ".join(f"`{c['row_set']}`" for c in fwboth_oos) + ").**")
    A(head + f" Read over the "
      f"{len(dis)} DISJOINT non-provisional cells (canonical combo `{rs.get('canonical_combo')}`, "
      f"rollups excluded), the cell's best ratio variant is the cell argmax in **{n_lead}** and is "
      f"inside the leader's tie set in **{n_tied}**; against the fixed references it is more than one "
      f"clustered standard error ahead of `hold_5` in **{n_b5}** cells and behind it in **{n_w5}**, "
      f"ahead of `hold_6` in **{n_b6}**, ahead of `flip` in **{n_bf}** and behind it in **{n_wf}**, "
      f"and ahead of BOTH in **{n_both}**. Those marks are not tests: `best_ratio` is the argmax of "
      f"{len(RATIO_POLS)} correlated variants chosen inside the very cell it is then judged in, so a "
      f"one-standard-error bar calibrated for a single comparison is being applied to the maximum of "
      f"{len(RATIO_POLS)}. The sign-flip permutation that corrects for exactly that search "
      f"({N_PERM} draws, statistic = max over the {len(RATIO_POLS)} variants of the paired t) gives, "
      f"over the {len(canon)} distinct row-sets: the best ratio variant beats `hold_5` at a family-wise "
      f"5% level in **{len(fw5)}** ({len(fw5d)} of them disjoint"
      + (": " + ", ".join(f"`{c['lane']}.{c['cell']}` p={fp(c['p_familywise_vs_hold_5'])}" for c in fw5d)
         if fw5d else "") + f"), beats `hold_6` in **{len(fw6)}**, beats `flip` in **{len(fwf)}**"
      + ((": " + ", ".join(f"`{c['lane']}.{c['cell']}` p={fp(c['p_familywise_vs_flip'])}" for c in fwf))
         if fwf else "") + f", and beats BOTH in **{len(fwboth)}**. "
      f"Out of sample: splitting each row-set at its median slot, choosing the best "
      f"ratio variant on the earlier half and scoring THAT variant on the later half, the chosen "
      f"variant beats `hold_5` by more than one clustered standard error in **{len(sh_b5)} of "
      f"{len(shc)}** row-sets but beats `flip` in **{len(sh_bf)}**, is beaten by `flip` in "
      f"**{len(sh_wf)}**, and is still the later half's own best variant in only **{len(sh_rep)}**. "
      f"For the record, the uncorrected in-sample counts over all {len(h)} (cell, combo) rows - the "
      f"way an earlier draft of this document reported them - are {o_b5} ahead of hold_5, {o_bf} "
      f"ahead of flip and {o_both} ahead of both; they are the maximum of a {len(RATIO_POLS)}-variant "
      f"search counted two-to-four times over overlapping cells, and they are not evidence. "
      f"The pattern underneath is structural, not statistical: section 4.1 shows the ratio rule can "
      f"only act where the flow rule would not on a small minority of rows, and under the `_b` "
      f"convention it collapses onto the flow rule almost exactly.")
    A("")
    if fw5:
        lanes = sorted({c["lane"] for c in fw5})
        flipwin = [c for c in fw5 if better(cellof(c)["flip"].get("vs_hold_5"))]
        A(f"Where the ratio family does clear a family-wise 5% bar against `hold_5` - "
          + ("all of it in lane " + lanes[0] if len(lanes) == 1 else "in lanes " + " and ".join(lanes))
          + f" - the plain `flip` beats `hold_5` in {len(flipwin)} of those {len(fw5)} cells by more "
          f"than one clustered standard error too, and the ratio variant clears the same bar against "
          f"`flip` in {len(fwboth)} of them. So where the ratio family wins it is mostly because "
          f"`hold_5` is the wrong baseline in that cell, not because the ratio signal is right.")
    else:
        A("No cell clears a family-wise 5% bar against `hold_5` at all once the 24-variant search is "
          "corrected for, so there is nothing to explain away.")
    A("")
    A(f"**{n_sep} of the {len(dis)} disjoint cells ({n_sep_all} of all {len(h)}) have a leader "
      f"separated from the whole field at {SEP_SE:.0f} clustered standard errors**, so in effectively "
      f"every cell the honest reading is a tied set of policies rather than a winning one.")
    A("")
    A(f"Marks in the tables: **<-** the cell's argmax, *~* a policy not separated from it at "
      f"{SEP_SE:.0f} CLUSTERED standard errors of the paired difference. Cells under {MIN_N} rows are "
      f"marked PROVISIONAL and are not results.")
    A("")

    A("## 1. Lane C by creator class")
    A("")
    for cls in C_CLASSES:
        v = res["lane_C"][cls]
        A(f"### 1.{C_CLASSES.index(cls) + 1} class `{cls}`"
          + ("  (ROLLUP - the union of good/mid/unknown/bad, not extra evidence)" if cls == "all" else ""))
        A("")
        for ck in CK_C:
            sz, pos = ck[1], ck[-1]
            md_table(md, v[ck], f"lane C, class {cls}, {sz} SOL at position {pos}",
                     None if ck == CANON_COMBO else
                     "_The same rows as the canonical cell above, re-priced at another size / fill "
                     "position - not an independent cell._")
        A(reading(v["s1_p1"], f"Lane C class `{cls}` at 1 SOL, position 1"))
        A("")

    A("## 2. Lane W, age >= 1, position 1, hot / cold x size bucket")
    A("")
    for key in sorted(res["lane_W"].keys()):
        v = res["lane_W"][key]
        A(f"### 2.{key}"
          + ("  (ROLLUP - the union of the size buckets, not extra evidence)"
             if key.endswith(".all") else ""))
        A("")
        for ck in CK_W:
            sz = ck[1]
            md_table(md, v[ck], f"lane W {key}, {sz} SOL at position 1",
                     None if ck == CANON_COMBO else
                     "_The same rows as the canonical cell above, re-priced at 3 SOL - not an "
                     "independent cell._")
        A(reading(v["s1_p1"], f"Lane W `{key}` at 1 SOL, position 1"))
        A("")

    A("## 3. The two best cells of each lane, split by the flow behind the fill (G)")
    A("")
    A(f"Best lane C cells by the argmax's mean at 1 SOL / position 1: "
      f"{', '.join('`' + c + '`' for c in res['best_cells']['C'])}. "
      f"Best lane W cells: {', '.join('`' + c + '`' for c in res['best_cells']['W'])}. "
      "G is the net non-affiliated SOL that landed behind our fill inside the fill slot. "
      "These sub-cells are descriptive: they are cut out of cells already reported above, they carry "
      "no family-wise test, and their argmaxes are searched twice over.")
    A("")
    for lane, ck_prim in (("C", "s1_p1"), ("W", "s1_p1")):
        for key, byck in res["g_split"][lane].items():
            A(f"### 3.{lane}.{key}")
            A("")
            for lab in G_LABELS:
                md_table(md, byck[ck_prim][lab], f"lane {lane} {key}, 1 SOL position 1, G {lab}")
            A(reading(byck[ck_prim][">=1"], f"Lane {lane} `{key}`, G >= 1 SOL"))
            A("")

    # ---------------- 3.5 out of sample --------------------------------------------------------
    A("## 3.5 Does the winner survive out of sample?")
    A("")
    A(res["definitions"]["split_half"][0].upper() + res["definitions"]["split_half"][1:] + ".")
    A("")
    A("| lane | cell | rollup | n | train | test | best ratio on the earlier half | best on the later half | repeats | test d vs hold_5 | test d vs hold_6 | test d vs flip |")
    A("|---|---|:--:|---:|---:|---:|---|---|:--:|---:|---:|---:|")
    for x in shc:
        A(f"| {x['lane']} | {x['cell']} | {'yes' if x.get('rollup') else ''} | {x['n']} | "
          f"{x['n_train']} | {x['n_test']} | `{x['train_best_ratio']}` | `{x['test_best_ratio']}` | "
          f"{'YES' if x['repeats'] else 'no'} | {fpm(x.get('test_vs_hold_5'))} | "
          f"{fpm(x.get('test_vs_hold_6'))} | {fpm(x.get('test_vs_flip'))} |")
    A("")
    A(f"Reading: over the {len(shc)} distinct row-sets the variant chosen on the earlier half beats "
      f"`hold_5` on the later half by more than one clustered standard error in **{len(sh_b5)}**, "
      f"beats `flip` in **{len(sh_bf)}** and is beaten by `flip` in **{len(sh_wf)}**; the identity of "
      f"the winner replicates in only **{len(sh_rep)}** of {len(shc)}"
      + ((" (" + ", ".join(f"`{x['lane']}.{x['cell']}` {x['train_best_ratio']}" for x in sh_rep) + ")")
         if sh_rep else "")
      + ". "
      + ("A family whose best member cannot be identified from one half of the data, and whose "
         "out-of-sample edge is against the wrong fixed hold rather than against the flip, is not a "
         "rule; it is a substitute for a badly chosen hold."
         if len(sh_bf) <= len(sh_b5) else
         "The out-of-sample edge against the flip is the one that would matter, and it is the one to "
         "watch as more rows arrive."))
    A("")

    A("## 4. The two structural questions")
    A("")
    q1w = res["structural"]["q1_ratio_declines_while_net_flow_positive"]
    pops = res["structural"]["populations"]
    A("### 4.1 How often does the ratio decline while the net flow is still positive?")
    A("")
    A("That is the only situation in which the user's rule can differ from the flow rule the engine "
      "already runs: when the net flow is non-positive the flow rule is already out.")
    A("")
    A(f"Two populations are given for every counter, because they are not the same rows: **all rows** "
      f"({pops['all_rows']:,}) is every trigger the recorder wrote, and **simulated rows** "
      f"({pops['simulated_rows']:,}) is the subset every table in sections 1-3 actually prices "
      f"(lane C in full, lane W only age >= 1 and trigger >= 2 SOL). Section 0.1 reasons about the "
      f"second column.")
    A("")
    for popk, popname in (("all_rows", "all rows"), ("simulated_rows", "simulated rows")):
        q1 = q1w[popk]
        A(f"**{popname}** - {q1['rows']:,} rows, {q1['row_slots_examined']:,} row-slots (k = 1..10, "
          f"before any exit); {q1['share_slots_net_positive']:.1%} carry a positive net flow and "
          f"{q1['share_slots_empty']:.1%} carry no flow at all.")
        A("")
        A("| convention | slots declining | declining AND net > 0 | share of declines that are net-positive | share of net-positive slots that decline |")
        A("|---|---:|---:|---:|---:|")
        for cv in ("a", "b"):
            c = q1[f"convention_{cv}"]
            A(f"| `_{cv}` | {c['share_declining']:.1%} | {c['share_declining_and_net_positive']:.1%} | "
              f"{c['share_of_declines_that_are_net_positive']:.1%} | "
              f"{c['share_of_net_positive_slots_that_decline']:.1%} |")
        A("")
    A("Which slot each rule fires on first, under two readings of the flow rule. `net leg only` is the "
      "first k with `net_lam_k <= 0`; `full flow rule` is the `flow` policy this document defines - "
      "net <= 0, OR an end price at or below 0.90 x the running peak, OR the k = 10 deadline - and "
      "under it the flow rule always fires by k = 10, so `ratio only` and `neither` are empty by "
      "construction. The price leg is read off the row's own end prices without our fill's impact, "
      "because this counter is position-free.")
    A("")
    A("| population | flow rule read as | convention | rows | ratio fires first | same slot | flow fires first | ratio only | flow only | neither |")
    A("|---|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for popk, popname in (("all_rows", "all"), ("simulated_rows", "simulated")):
        for fd, fdn in (("net_leg_only", "net leg only"), ("full_flow_rule", "full flow rule")):
            for cv in ("a", "b"):
                f = q1w[popk][f"convention_{cv}"]["first_trigger_vs_flow"][fd]
                A(f"| {popname} | {fdn} | `_{cv}` | {f['rows']:,} | {f['ratio_earlier']:,} | "
                  f"{f['same_slot']:,} | {f['flow_earlier']:,} | {f['ratio_only']:,} | "
                  f"{f['flow_only']:,} | {f['neither']:,} |")
    A("")
    qa = q1w["simulated_rows"]
    ca, cb = qa["convention_a"], qa["convention_b"]
    fa_n = ca["first_trigger_vs_flow"]["net_leg_only"]
    fa_f = ca["first_trigger_vs_flow"]["full_flow_rule"]
    fb_f = cb["first_trigger_vs_flow"]["full_flow_rule"]
    ea_n = fa_n["ratio_first_or_only"]
    ea_f = fa_f["ratio_first_or_only"]
    eb_f = fb_f["ratio_first_or_only"]
    A(f"Reading (on the simulated rows, the population every table prices): a slot with a positive net "
      f"flow always has flow in it, so the two conventions can only differ on empty slots and the "
      f"answer to the question is the same under both - **{ca['share_declining_and_net_positive']:.1%} "
      f"of the row-slots have a declining ratio while the net flow is still positive**, which is "
      f"{ca['share_of_net_positive_slots_that_decline']:.1%} of every net-positive slot, "
      f"{ca['share_of_declines_that_are_net_positive']:.1%} of the declines under `_a` and "
      f"{cb['share_of_declines_that_are_net_positive']:.1%} of them under `_b`. At row level the ratio "
      f"rule fires strictly before the flow rule on {ea_f:,} of {fa_f['rows']:,} rows "
      f"({ea_f / max(1, fa_f['rows']):.1%}) under `_a` and {eb_f:,} ({eb_f / max(1, fb_f['rows']):.1%}) "
      f"under `_b` when the flow rule is read in full; against the net leg alone the same figure is "
      f"{ea_n:,} ({ea_n / max(1, fa_n['rows']):.1%}), which is why the net-leg-only column overstates "
      f"the disagreement - it forgets that the flow rule also sells on a 10% drawdown and at k = 10. "
      f"Those rows are the only ones on which the user's rule can act where the engine's flow rule "
      f"would not. Everywhere else the ratio rule is either the same decision "
      f"({fa_f['same_slot']:,} rows under `_a`, {fb_f['same_slot']:,} under `_b`) or the later one "
      f"({fa_f['flow_earlier'] + fa_f['flow_only']:,} rows under `_a`, "
      f"{fb_f['flow_earlier'] + fb_f['flow_only']:,} under `_b`): `_a` is a slower flow rule, `_b` is "
      f"very nearly the flow rule itself.")
    A("")
    A("### 4.2 How much of the oracle ceiling does each family capture?")
    A("")
    A(res["structural"]["q2_oracle_capture"]["note"])
    A("")
    A("**capture is published only where the policy's own mean is positive.** Where a policy loses "
      "money, mean(policy) / mean(oracle) is a negative number and is not a share of a ceiling - it is "
      "printed `n/a`, and the means are what should be read instead. In cells where every policy "
      "loses, this section's ranking of families carries no information at all.")
    A("")
    A("| lane | cell | combo | n | oracle | best ratio | mean | capture | best baseline | mean | capture | flip | flow | hold_5 |")
    A("|---|---|---|---:|---:|---|---:|---:|---|---:|---:|---:|---:|---:|")
    for c in res["structural"]["q2_oracle_capture"]["cells"]:
        rb = c["ratio_best"] or {}
        bb = c["baseline_best"] or {}
        A(f"| {c['lane']} | {c['cell']} | {c['combo']} | {c['n']} | {f4(c['oracle_mean'])} | "
          f"`{rb.get('policy', '-')}` | {f4(rb.get('mean'))} | {fcap(rb)} | "
          f"`{bb.get('policy', '-')}` | {f4(bb.get('mean'))} | {fcap(bb)} | "
          f"{'n/a' if c['flip_capture'] is None else format(c['flip_capture'], '.3f')} | "
          f"{'n/a' if c['flow_capture'] is None else format(c['flow_capture'], '.3f')} | "
          f"{'n/a' if c['hold_5_capture'] is None else format(c['hold_5_capture'], '.3f')} |")
    A("")
    hxw = res["structural"]["hard_exit_frequency"]
    A("### 4.3 What the hard exits themselves fire on")
    A("")
    for popk, popname in (("all_rows", "all rows"), ("simulated_rows", "simulated rows")):
        hx = hxw[popk]
        A(f"**{popname}** - over {hx['row_slots']:,} row-slots, {hx['slots_with_a_creator_sell']:,} "
          f"carry a creator sell and {hx['of_them_below_0.5_SOL']:,} of those "
          f"({hx['share_of_creator_sells_below_0.5_SOL']:.1%}) are below 0.5 SOL, so reading the "
          f"brief's creator-sell exit literally (any sell) rather than at the engine's rug threshold "
          f"matters on a minority of the sells; `ratio_full_r05` is the same policy at >= 0.5 SOL and "
          f"prices that choice in every table. {hx['slots_with_a_lead_sell_ge_0.5_SOL']:,} row-slots "
          f"carry a lead sell of at least 0.5 SOL.")
        A("")
    A("## 5. Head to head: the best ratio variant against hold_5 and against flip, in every cell")
    A("")
    A("`disj` marks the cells the section 0.1 counts are taken over: the canonical combo of a "
      "non-rollup cell. The other rows are the same rows at another size / fill position, or a union "
      "of cells already listed. `p_fw` are the family-wise sign-flip p-values that correct for the "
      "24-variant search; `oos` is the split-half out-of-sample paired difference of the variant "
      "chosen on the earlier half. All +/- are clustered standard errors.")
    A("")
    A("| lane | cell | combo | disj | n | leader | mean | within 2 SE | best ratio | mean | vs hold_5 | vs flip | p_fw h5 | p_fw flip | oos vs h5 | oos vs flip |")
    A("|---|---|---|:--:|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|")
    for c in res["head_to_head"]:
        tag = " (PROV)" if c["provisional"] else ""
        A(f"| {c['lane']} | {c['cell']}{tag} | {c['combo']} | {'*' if c.get('disjoint') else ''} | "
          f"{c['n']} | `{c['leader']}` | {f4(c['leader_mean'])} | "
          f"{c.get('n_within_2se_cluster', '-')}/{c['n_candidates']} | "
          f"`{c['best_ratio']}` | {f4(c['best_ratio_mean'])} | "
          f"{fpm(c['best_ratio_vs_hold_5'])} | {fpm(c['best_ratio_vs_flip'])} | "
          f"{fp(c.get('p_familywise_vs_hold_5'))} | {fp(c.get('p_familywise_vs_flip'))} | "
          f"{fpm(c.get('split_half_test_vs_hold_5'))} | {fpm(c.get('split_half_test_vs_flip'))} |")
    A("")
    A(f"Reading: over the {len(dis)} disjoint non-provisional cells the best ratio variant is the cell "
      f"argmax in {n_lead}, is more than one clustered standard error ahead of hold_5 in {n_b5} and of "
      f"flip in {n_bf}, and behind them in {n_w5} and {n_wf} - but every one of those marks is the "
      f"maximum of a {len(RATIO_POLS)}-way search judged at a one-comparison bar. Corrected, the "
      f"family clears 5% family-wise against hold_5 in {len(fw5)} of the {len(canon)} distinct "
      f"row-sets and against flip in {len(fwf)}. {len(dis) - n_sep} of the {len(dis)} disjoint cells "
      f"have at least one other policy inside {SEP_SE:.0f} clustered standard errors of the argmax, so "
      f"in those the answer is the tied set and not the winner.")
    A("")
    # ---------------- 6 definitions -----------------------------------------------------------
    A("## 6. Definitions")
    A("")
    for k in sorted(res["definitions"]):
        A(f"- **{k}** - {res['definitions'][k]}")
    A("")

    # ---------------- 7 what this means -------------------------------------------------------
    # how much the clustered standard error moves the headline t-statistics
    shrink = []
    for c in h:
        d = c.get("best_ratio_vs_hold_5") or {}
        if d.get("t") and d.get("t_cluster") and abs(d["t"]) > 0.5:
            shrink.append(1.0 - abs(d["t_cluster"]) / abs(d["t"]))
    shrink.sort()
    if shrink:
        med = shrink[len(shrink) // 2]
        shr = (f"a median of {med:.0%} and by up to {shrink[-1]:.0%}"
               + (f"; in {sum(1 for v in shrink if v < 0)} of the {len(shrink)} cells it moves the "
                  f"other way, by as much as {-shrink[0]:.0%}, where the differences inside a mint "
                  f"offset each other" if shrink[0] < 0 else ""))
    else:
        shr = "n/a"

    # a PRE-DECLARED variant: the one that is the argmax in the most disjoint cells, then scored
    # everywhere WITHOUT being re-selected inside each cell
    votes = {}
    for c in dis:
        if c.get("best_ratio"):
            votes[c["best_ratio"]] = votes.get(c["best_ratio"], 0) + 1
    pre = min(sorted(votes), key=lambda p: -votes[p]) if votes else None
    pre_rows = []
    if pre:
        for c in canon:
            cc = cellof(c).get(pre) or {}
            pre_rows.append({"lane": c["lane"], "cell": c["cell"], "n": c["n"],
                             "rollup": c.get("rollup"), "mean": cc.get("mean"),
                             "d5": cc.get("vs_hold_5"), "d6": cc.get("vs_hold_6"),
                             "df": cc.get("vs_flip")})
    pre_d = [r for r in pre_rows if not r["rollup"]]
    pre_b5 = sum(1 for r in pre_d if better(r["d5"]))
    pre_w5 = sum(1 for r in pre_d if worse(r["d5"]))
    pre_bf = sum(1 for r in pre_d if better(r["df"]))
    pre_wf = sum(1 for r in pre_d if worse(r["df"]))

    A("## 7. What this means for the engine")
    A("")
    A("### Does the declining-ratio rule beat holding five or six slots?")
    A("")
    A(f"**In sample the best-of-{len(RATIO_POLS)} ratio variant is ahead of `hold_5` in {n_b5} of the "
      f"{len(dis)} disjoint cells and of `hold_6` in {n_b6}; corrected for its own search it clears a "
      f"family-wise 5% bar against `hold_5` in {len(fw5)} of the {len(canon)} row-sets, against "
      f"`hold_6` in {len(fw6)}, against `flip` in {len(fwf)} and against both `hold_5` and `flip` in "
      f"{len(fwboth)}; out of sample it beats `hold_5` in {len(sh_b5)} of {len(shc)} row-sets and "
      f"`flip` in {len(sh_bf)}"
      + (", so on this data the answer is no - the holds and the flip still win.**"
         if len(fwboth) == 0 else
         (f", and the {len(fwboth)} row-set{'' if len(fwboth) == 1 else 's'} that "
          f"{'clears' if len(fwboth) == 1 else 'clear'} both bars in sample "
          f"{'is' if len(fwboth) == 1 else 'are'} put back behind `flip` by the out-of-sample "
          f"half, so the answer is still no.**"
          if not fwboth_oos else ".**"))
      + f" The honest table is short. Over the {len(canon)} "
      f"distinct row-sets, the best of the {len(RATIO_POLS)} ratio variants clears a family-wise 5% "
      f"bar against `hold_5` in {len(fw5)}"
      + ((" - " + ", ".join(f"`{c['lane']}.{c['cell']}` (n={c['n']}, d {fpm(c['best_ratio_vs_hold_5'])}, "
                            f"p_fw {fp(c['p_familywise_vs_hold_5'])})" for c in fw5)) if fw5 else "")
      + f" - and against `hold_6` in {len(fw6)}"
      + ((" - " + ", ".join(f"`{c['lane']}.{c['cell']}`" for c in fw6)) if fw6 else "")
      + f". Against `flip` it clears that bar in {len(fwf)}"
      + ((" (" + ", ".join(f"`{c['lane']}.{c['cell']}` p_fw {fp(c['p_familywise_vs_flip'])}" for c in fwf) + ")")
         if fwf else "")
      + f", and against hold_5 and flip together in {len(fwboth)}."
      + ((" In {} of those {} hold_5-beating cells the plain `flip` beats `hold_5` by more than one "
          "clustered standard error as well, so what the ratio family is mostly detecting there is "
          "that a five-slot hold is the wrong default in that cell - not a signal of its own."
          ).format(sum(1 for c in fw5 if better(cellof(c)["flip"].get("vs_hold_5"))), len(fw5))
         if fw5 else ""))
    A("")
    if pre:
        A(f"The same question asked without the search: `{pre}` is the variant that comes out best in "
          f"the most disjoint cells ({votes.get(pre, 0)} of {len(dis)}), so take it as a PRE-DECLARED "
          f"policy and score it everywhere without re-choosing. It is then more than one clustered "
          f"standard error ahead of `hold_5` in {pre_b5} of the {len(pre_d)} disjoint cells and behind "
          f"it in {pre_w5}; ahead of `flip` in {pre_bf} and behind it in {pre_wf}.")
        A("")
        A(f"| lane | cell | rollup | n | `{pre}` mean | vs hold_5 | vs hold_6 | vs flip |")
        A("|---|---|:--:|---:|---:|---:|---:|---:|")
        for r in pre_rows:
            A(f"| {r['lane']} | {r['cell']} | {'yes' if r['rollup'] else ''} | {r['n']} | "
              f"{f4(r['mean'])} | {fpm(r['d5'])} | {fpm(r['d6'])} | {fpm(r['df'])} |")
        A("")
    A("### Is any of it separated from noise, or is it all a tie set?")
    A("")
    A(f"It is a tie set. {len(dis) - n_sep} of the {len(dis)} disjoint cells have at least one rival "
      f"policy within {SEP_SE:.0f} clustered standard errors of the argmax, and across all {len(h)} "
      f"reported (cell, combo) rows only {n_sep_all} have a separated leader. Three separate things "
      f"are inflating any margin that looks real: the leader is the argmax of "
      f"{dis[0]['n_candidates'] if dis else 31} correlated policies; `best_ratio` is on top of that "
      f"the argmax of {len(RATIO_POLS)} correlated variants chosen inside the same cell it is judged "
      f"in; and the standard errors were, until this revision, computed as if rows were independent "
      f"when lane W carries {cl.get('lane_W', {}).get('rows_per_mint', 0)} rows per mint and lane C "
      f"{cl.get('lane_C', {}).get('rows_per_creator', 0)} rows per creator - clustering alone moves "
      f"the headline best-ratio-vs-hold_5 t-statistic down by {shr}.")
    A("")
    A("### Does the live data agree with the six-hour study?")
    A("")
    A("Broadly yes on the shape, and it does not overturn `MATH_ENGINE_V3.md` section 4.1. The live "
      "rows put the same families on top in the same cells and, like the study, put almost everything "
      "in a tie set. The levels are lower here because this is a different (and mostly quieter) "
      "stretch of the day and because these cells price the fill at position 1 of the live recorder's "
      "rows. Column `study` is the six-hour study's chosen policy for that cell with its mean there.")
    A("")
    A("| lane | cell | n (live) | study_v3 pick | study mean | live mean of that pick | live argmax | live argmax mean | pick inside the live tie set? |")
    A("|---|---|---:|---|---:|---:|---|---:|:--:|")
    for c in canon:
        key = (c["lane"], c["cell"])
        pick = STUDY_V3_POLICY.get(key)
        if not pick:
            continue
        pol, sm, sn = pick
        cc = cellof(c)
        ld = cc.get("leader") or {}
        tie = set(ld.get("within_2se_cluster", [])) | {ld.get("policy")}
        A(f"| {c['lane']} | {c['cell']} | {c['n']} | "
          f"{('`' + pol + '`') if pol else 'no position'} | {f4(sm)} | "
          f"{f4((cc.get(pol) or {}).get('mean')) if pol else '-'} | `{ld.get('policy', '-')}` | "
          f"{f4(ld.get('mean'))} | {('yes' if pol in tie else 'no') if pol else '-'} |")
    A("")
    agree = [c for c in canon if STUDY_V3_POLICY.get((c["lane"], c["cell"]), (None,))[0]
             and STUDY_V3_POLICY[(c["lane"], c["cell"])][0] in
             (set((cellof(c).get("leader") or {}).get("within_2se_cluster", []))
              | {(cellof(c).get("leader") or {}).get("policy")})]
    scored = [c for c in canon if STUDY_V3_POLICY.get((c["lane"], c["cell"]), (None,))[0]]
    A(f"The study's pick is still inside the live tie set in **{len(agree)} of the {len(scored)}** "
      f"cells the study rules on, so nothing here asks the engine to change its exit. Where the live "
      f"rows are sharper than the study is lane W, where a five-slot hold is clearly the wrong "
      f"default - `flip`, `flow` and the ratio family all beat it - which is exactly where the ratio "
      f"family's best family-wise results appear. That agrees with the study's own instruction not to "
      f"run a fixed hold on a cold lane W trigger of 2-3 SOL; it is not new evidence for the ratio "
      f"rule.")
    A("")
    A("### What would have to be true for the ratio rule to win?")
    A("")
    A(f"1. **The decline would have to carry information the net-flow sign does not.** It mostly "
      f"cannot: on the simulated rows the ratio rule fires strictly before the full flow rule on "
      f"{ea_f / max(1, fa_f['rows']):.1%} of rows under `_a` and "
      f"{eb_f / max(1, fb_f['rows']):.1%} under `_b`. On every other row it is the flow rule's "
      f"decision, or a later one. A rule that can only act on about one row in "
      f"{round(max(1, fa_f['rows']) / max(1, ea_f))} has to be right by a very large margin on those "
      f"rows to move a cell mean, and it is not.")
    A(f"2. **One variant would have to be identifiable in advance.** It is not: the best variant of "
      f"the earlier half is still the best variant of the later half in {len(sh_rep)} of {len(shc)} "
      f"row-sets, and the label rotates between level rules, cumulative rules and chunked rules with "
      f"no pattern. Until a variant is picked on principle rather than by argmax, every number the "
      f"family produces is a maximum of {len(RATIO_POLS)}.")
    A(f"3. **The edge would have to be against the flip, not against a badly chosen hold.** Out of "
      f"sample the chosen variant beats `hold_5` in {len(sh_b5)} of {len(shc)} row-sets and `flip` in "
      f"{len(sh_bf)}. Beating a five-slot hold in lane W is not an achievement; the flip already does "
      f"it, at one signature and one tip.")
    A("")
    A("### What to measure next as more live rows arrive")
    A("")
    lw = cl.get("lane_W", {})
    A(f"- **Count mints, not rows.** Lane W's effective sample is its "
      f"{lw.get('distinct_mints', 0):,} mints, not its {lw.get('rows', 0):,} rows. The cells worth "
      f"re-testing are the ones that already have a disjoint row-set and a real n; re-run this file "
      f"unchanged when lane W has roughly three times the mints it has now and see whether any "
      f"family-wise p moves below 5% against `flip` rather than against `hold_5`.")
    A(f"- **Score `{pre}` (or whatever is pre-declared) and nothing else.** The moment the variant is "
      f"fixed in advance, the 1-SE bars in the tables become real tests again and the required sample "
      f"drops by roughly the square of the search width.")
    A("- **Keep the split-half as the standing gate.** Section 3.5 is regenerated on every run; a "
      "ratio variant is worth a second look only when it is the earlier half's argmax AND still beats "
      "`flip` on the later half, in the same cell, twice in a row on different days.")
    A("- **Watch the two structural counters in 4.1.** If the share of rows where the ratio rule fires "
      "strictly before the full flow rule rises well above its current level, the rule starts to have "
      "room to differ from what the engine already does; while it sits near it, no amount of extra "
      "data can make the two rules meaningfully different.")
    A("")
    A("### Should it be wired into the scorer's advice?")
    A("")
    if len(fwboth_oos) > 0 and len(sh_bf) > len(shc) / 2:
        A(f"**Not yet, but this is the first run that argues for it.** The family clears both "
          f"family-wise bars in {len(fwboth)} row-set(s) and beats the flip out of sample in "
          f"{len(sh_bf)} of {len(shc)}. The right next step is a single PRE-DECLARED variant behind a "
          f"flag - never the whole {len(RATIO_POLS)}-variant family - re-tested on the next batch of "
          f"rows before it is allowed to become a default, and only in the cells that produced the "
          f"result.")
        A("")
        A("For the record, the case against wiring it in today is unchanged and is the reason for the "
          "flag: it is not separated from the flow rule it would replace (4.1) and not separated from "
          "the tie set it sits in (0.1).")
        A("")
        with open(path, "w") as f:
            f.write("\n".join(md) + "\n")
        return
    A(f"**No - keep it a research policy.** It is not separated from the flow rule it would replace "
      f"(4.1), it is not separated from the tie set it sits in (0.1), its only family-wise-significant "
      f"wins are against a baseline the engine does not use in those cells anyway, and out of sample "
      f"it loses to a plain flip in {len(sh_wf)} of {len(shc)} row-sets while beating it in "
      f"{len(sh_bf)}. Wiring it in would add {len(RATIO_POLS)} tunable variants, a second exit "
      f"precedence and a per-slot ratio computation to the hot path in exchange for a difference this "
      f"data cannot distinguish from zero. The engine's current answer - the hold family gated on "
      f"class and hot in `MATH_ENGINE_V3.md` 4.1, with the lead-sell exit and the flow rule where the "
      f"hold is wrong - still stands. Leave `ratio_test.py` in the repository as the standing test, "
      f"re-run it on each new batch of rows, and revisit only if a PRE-DECLARED variant beats `flip` "
      f"out of sample in a disjoint cell.")
    A("")
    with open(path, "w") as f:
        f.write("\n".join(md) + "\n")


if __name__ == "__main__":
    sys.exit(main())
