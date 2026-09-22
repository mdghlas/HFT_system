#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
next_slot_fill.py - what is a fill in the slot AFTER the trigger's slot worth?

=======================================================================================
PART 0. DECLARATION. Everything below this banner was written and committed to disk
BEFORE any outcome was computed. The arms, the population, the split, the statistic
and the pass/fail language are fixed here so that no threshold can be chosen after
looking (CLAUDE.md section 7, "study discipline").
=======================================================================================

WHY THIS IS ASKED
-----------------
A slot is a 350 ms clock, not a price. What sets the price we pay is how much SOL went
through the bonding curve between the trigger's buy and ours. If the tracked wallet
fills in the last milliseconds of slot S and we fill FIRST in slot S+1 with nobody in
between, we pay essentially his price - economically a position-1 fill, not a "late"
one.

The study's existing arms are slot-shaped only because the recorder stores the trigger
slot's buys as a per-buy list (`after_buys0`, bot/facts/streams.md:272) and keys
`positions` on that list, so `p0 / p1 / p2 / pL` are ALL INSIDE the trigger slot and
`pL` means "every buyer in his slot got ahead of us"
[recorder_meta.json definitions.positions: "position k = the reserves after the last
affiliated buy and k - 1 further non-affiliated buys of THE FILL SLOT; late = the end
of the slot"].

A next-slot fill was never measured. docs/LANDING_TEST_CRITERION.md:23 states it
plainly: "rows_slim.tsv.gz carries arms s1p0/s1p1/s1p2/s1pL only - all inside the
trigger's slot; there is no s1pN", and section 3 of that document sets
`deadline_slot = trigger_slot` "so that a later-slot arrival aborts at 211 and the
unmeasured category cannot occur". That choice deliberately throws those fills away.
If they are worth having, it is costing us hit rate.

THE COMPLICATION, HANDLED AND NOT ASSUMED AWAY
----------------------------------------------
Our exit is anchored to our ENTRY, not to the trigger. The published arms sell at the
end of (entry slot + k). A fill one slot later shifts the whole holding window, so this
is NOT "the same trade, one slot later" and it may NOT be valued by re-using a
trigger-anchored figure. Every next-slot arm below is therefore valued end to end on
its own anchor, with the same exit RULE:

    flip  = sell everything at the end of (our entry slot) + 1
    hold5 = sell everything at the end of (our entry slot) + 5

so a next-slot entry's flip sells at trigger-slot index k=2, and its hold5 at k=6.

POPULATION (identical to results/18_wallet_luck/gated_hot_by_fill.py, so the numbers
are directly comparable with the published p0/p1/p2/pL table)
--------------------------------------------------------------------------------
  lane W, `in_scope == 1` (pump curve, SOL-quoted, not a holder-reward mint,
  creator != system program)          [00_data_layer/build_rows.py:91]
  inside the five-day window, slot != the median slot
                                      [00_data_layer/scope_and_split.json]
  age >= 1, q >= 0.5 SOL              [18_wallet_luck/gated_hot_by_fill.py:26]
  `hot == 1` on the evaluation half   [gated_hot_by_fill.py:28]
  tracked wallet passes the CONSISTENCY GATE, derived on the OTHER half:
     >= 5 distinct coins in that half, and its own history split in two by slot with a
     positive coin-clustered mean edge in BOTH sub-halves
                                      [gated_hot_by_fill.py:30-36, verbatim]

SPLIT (the study's own median-slot split, no new split invented)
----------------------------------------------------------------
  MED = scope_and_split.json["median_slot_in_scope"] = 447073190.
  PRIMARY  (held out, the direction the published table uses):
      gate derived on slots < MED, arms evaluated on hot rows at slots > MED.
  REPLICATION (the mirror, so both halves are reported separately):
      gate derived on slots > MED, arms evaluated on hot rows at slots < MED.
  The replication uses a gate fitted on later data than it is evaluated on. It is a
  test that the ORDERING OF FILL POSITIONS replicates on independent rows. It is NOT a
  forward-trading claim, and it is labelled as such in the output.

ARMS - declared now, six of them, at 1 SOL and at 3 SOL, flip and hold5
-----------------------------------------------------------------------
All entry reserves are the recorded constant-product state (vs, vt); all exits are
`studylib.replay_hold`, the study's own pricing (FEE 1.25% each side, TIP_BUY 0.0011,
TIP_SELL 0.001, BASE 0.000005 x 2) - i.e. net of exactly the fees the published table
nets. `k` below indexes slots from the TRIGGER slot s.

  name          entry reserves                       flip k   hold5 k   meaning
  ----          --------------                       ------   -------   -------
  p1            positions["1"].vs/vt                    1        5      REFERENCE. The
                                                                        engine's fill:
                                                                        behind the lead
                                                                        and its own side
                                                                        wallets, inside
                                                                        his slot.
  pL            positions["late"].vs/vt                 1        5      Second reference.
                = vs_end_k[0], vt_end_k[0]                              Last in his slot.
  pN1_first     vs_end_k[0], vt_end_k[0]                2        6      (b) FIRST buyer of
                                                                        the coin in S+1.
  pN1_last      vs_end_k[1], vt_end_k[1]                2        6      (c) pN1_any, worst
                                                                        case: LAST buyer
                                                                        of the coin in S+1.
  pN2_first     vs_end_k[1], vt_end_k[1]                3        7      (d) first buyer in
                                                                        S+2.
  pN2_last      vs_end_k[2], vt_end_k[2]                3        7      (d) worst case in
                                                                        S+2.

  Note that pN1_first and pL share an entry price by construction (the end of his slot
  IS the start of S+1): they differ ONLY in the exit anchor. Their paired difference is
  therefore a clean measurement of what shifting the holding window by one slot costs
  or earns, with the entry held fixed. That is reported.

  `pN1_any` as literally posed - "any fill in S+1 regardless of who bought in between" -
  is NOT a single number the archive can produce (see PART 1). It is reported as the
  BRACKET [pN1_first, pN1_last], with the share of rows on which the bracket is empty.

DECLARED SUBSETS of the primary set (declared before looking, not carved after)
-------------------------------------------------------------------------------
  S_pure   : `len(after_buys0) == 0` - nobody at all bought after the tracked wallet
             inside his own slot. This is exactly the user's scenario: our first-in-S+1
             fill pays his own post-fill price. On this subset p1 == pL == pN1_first's
             entry by construction, so the arms differ ONLY by the exit anchor.
  S_quiet1 : `vs_end_k[1] == vs_end_k[0]` - nothing moved the curve during S+1 at all,
             so pN1_first == pN1_last exactly and the bracket is a point.

AMENDMENT, logged honestly: after the first run, ONE DESCRIPTIVE was added - the count of
NON-AFFILIATED buys behind the lead inside his own slot (`after_buys0[i][3]` is the
`affiliated` flag). It answers precondition 11(b) of docs/LANDING_TEST_CRITERION.md, "the
share of triggers with no other buyer in the slot at all is the ceiling on how often a
good fill is free". It is a DESCRIPTIVE ONLY: no arm, no subset used for valuation and no
threshold depends on it, and the declared arms above were not changed.

STATISTIC
---------
  studylib.cr1_mean: mean and one-way CR1 cluster-robust SE clustered on the MINT.
  Every figure carries n (rows), the number of coin clusters, and the SE.
  Arm comparison: studylib.tie_set at 2 clustered SEs on the paired rows. TIE SETS ARE
  REPORTED, NOT ARGMAXES.
  Paired differences of interest, declared now:
      pN1_first - p1    (what missing his slot costs, honestly anchored)
      pN1_first - pL    (the exit-anchor shift alone, entry held fixed)
      pN1_last  - pN1_first  (the width of the S+1 ordering bracket)

WHAT WOULD MAKE THE LANDING TEST'S `deadline_slot = trigger_slot` WRONG
-----------------------------------------------------------------------
  Declared before looking: the deadline should be relaxed to `trigger_slot + 1` only if
  pN1_first's held-out mean is positive AND separated from zero at 2 clustered SEs on
  the primary half AND reproduces with the same sign on the replication half. If
  pN1_first is at or below zero, the current deadline is throwing away nothing and the
  category is correctly deleted. A null is a full result either way.

VERIFICATION BUILT IN
---------------------
  This script recomputes p1 and pL from the raw reserve vectors with studylib and
  checks them against the PUBLISHED means in
  results/18_wallet_luck/gated_hot_by_fill.json. If the recomputation does not match
  the published table, the run aborts: a new arm computed by a pipeline that cannot
  reproduce the old one is not comparable with it.

=======================================================================================
PART 1. FEASIBILITY - established before any arm was valued.
=======================================================================================
Question asked of the archive: is the per-buy ORDER within slot S+1 recoverable, so
that "first in S+1" is well defined, or only the slot aggregate?

Answer, from the record schema itself:

  (1) ORDER WITHIN S+1 IS NOT RECOVERABLE. `after_buys0` - the per-buy list
      `[txi_delta, intra, sol, affiliated, vs_post, vt_post]` - exists for SLOT 0 ONLY
      (build_rows.py:133; bot/facts/streams.md:272). For k >= 1 the record carries only
      slot aggregates: `buys_lam_k`, `sells_lam_k`, `net_lam_k`, `buys_all_k`,
      `sells_all_k`, `price_end_k`, `vs_end_k`, `vt_end_k` (build_rows.py:125-129).
      There is no way to place a hypothetical fill in the middle of S+1.

  (2) BUT "FIRST IN S+1" NEEDS NO ORDER, AND IS EXACT, NOT A BOUND. The first buyer in
      S+1 transacts against the curve state at the S/S+1 boundary, which is recorded
      exactly as `vs_end_k[0] / vt_end_k[0]`. Verified on the data: for every row
      checked, `positions["late"].vs == vs_end_k[0]` and `positions["late"].vt ==
      vt_end_k[0]` (see `checks.boundary_identity` in the output JSON). So `pN1_first`
      is an exact valuation, computed from a recorded state, with no invented ordering.
      The same holds for `pN2_first` at `vs_end_k[1] / vt_end_k[1]`.

  (3) THE LAST BUYER IN S+1 IS ALSO EXACT: `vs_end_k[1] / vt_end_k[1]`.

  (4) THEREFORE `pN1_any` IS REPORTED AS A BRACKET, not a mean: any real fill in S+1
      lies between `pN1_first` and `pN1_last`. No mid-slot number is invented. The share
      of rows on which the bracket is degenerate (nothing moved the curve in S+1) is
      reported so the reader can see how often the ambiguity even exists.

  (5) The price path after the trigger slot exists out to k=20 in the rows, and k=21..90
      in the tails, so every exit anchor this script needs (k <= 7) is inside the rows.

Honest modelling caveats, identical in kind to the published table and stated so the
comparison stays like-for-like:
  - The observed reserve path `vs_end_k` is the path WITHOUT us. Our own size is added
    into the pool from the slot we query onward by `studylib.Position.live`, but the
    other traders' reactions to our buy are not modelled - for ANY arm, old or new.
  - A first-in-S+1 fill would in reality have pushed the S+1 buyers to worse prices;
    that feedback is not modelled, which if anything flatters `pN1_first` slightly
    relative to `pN1_last`, and the bracket already contains that uncertainty.
  - This measures the VALUE of a next-slot fill, conditional on getting one. It says
    nothing about the PROBABILITY of being first in S+1; that is a live-run quantity.

=======================================================================================
PART 2. CODE. Read-only. Streams every archive file. No archive file is written.
=======================================================================================
"""

import collections
import csv
import gzip
import json
import os
import sys
import time

RES = "/home/mdghlas/HFT_system/research/docs/study_final/results"
DATA = os.path.join(RES, "00_data_layer")
OUT_DIR = "/home/mdghlas/HFT_system/bot/out/analysis"
sys.path.insert(0, RES)
import studylib as L  # noqa: E402

csv.field_size_limit(1 << 26)

SP = json.load(open(os.path.join(DATA, "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]
STOP = SP["window"]["to_slot"]
MED = SP["median_slot_in_scope"]

PUBLISHED = json.load(open(os.path.join(RES, "18_wallet_luck", "gated_hot_by_fill.json")))

SIZES = (1.0, 3.0)
# arm -> (entry source, flip k, hold5 k).  Entry source: ("pos", key) or ("vend", index)
ARM_DEF = collections.OrderedDict([
    ("p1",        (("pos", "1"),     1, 5)),
    ("pL",        (("pos", "late"),  1, 5)),
    ("pN1_first", (("vend", 0),      2, 6)),
    ("pN1_last",  (("vend", 1),      2, 6)),
    ("pN2_first", (("vend", 1),      3, 7)),
    ("pN2_last",  (("vend", 2),      3, 7)),
])
ARMS = list(ARM_DEF)
POLICIES = ("flip", "hold5")
MAX_K = 7


def memavail_mb():
    try:
        with open("/proc/meminfo") as fh:
            for line in fh:
                if line.startswith("MemAvailable:"):
                    return int(line.split()[1]) // 1024
    except Exception:
        pass
    return 1 << 30


def guard(tag):
    ma = memavail_mb()
    if ma < 400:
        sys.stderr.write("ABORT: memory %d MB at %s\n" % (ma, tag))
        sys.exit(3)
    return ma


def fnum(x):
    return float(x) if x not in ("", None) else None


def coin_edge(pairs):
    """Mean edge per coin, exactly as gated_hot_by_fill.py:22-25."""
    acc = collections.defaultdict(list)
    for m, fl in pairs:
        acc[m].append(fl)
    return [sum(v) / len(v) for v in acc.values()]


def build_gates():
    """One streaming pass over rows_slim.tsv.gz.

    Returns (gate_from_early, gate_from_late, diag).  The gate rule is
    gated_hot_by_fill.py:30-36 verbatim, applied once to each wallet's early-half
    history and once to its late-half history.
    """
    mint_id = {}
    early = collections.defaultdict(list)
    late = collections.defaultdict(list)
    n_seen = 0
    t0 = time.time()
    path = os.path.join(DATA, "rows_slim.tsv.gz")
    with gzip.open(path, "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            if r["lane"] != "W" or r["in_scope"] != "1":
                continue
            s = int(r["s"])
            if s < WFROM or s > STOP or s == MED:
                continue
            fl = fnum(r["s1p1_flip"])
            if fl is None:
                continue
            age = int(r["age"]) if r["age"] else None
            q = fnum(r["q"]) or 0.0
            if age is None or age < 1 or q < 0.5:
                continue
            m = r["m"]
            mi = mint_id.get(m)
            if mi is None:
                mi = len(mint_id)
                mint_id[m] = mi
            (early if s < MED else late)[r["lead_u"]].append((s, mi, fl))
            n_seen += 1
            if (n_seen & 0x3FFFF) == 0:
                guard("gate pass")
                sys.stderr.write("  gate pass %d rows  %.0fs  mem %d MB\n"
                                 % (n_seen, time.time() - t0, memavail_mb()))
                sys.stderr.flush()

    def apply_gate(hist):
        out = set()
        for w, lst in hist.items():
            if len({mi for _, mi, _ in lst}) < 5:
                continue
            lst.sort()
            h = (len(lst) + 1) // 2
            e1 = coin_edge([(mi, x) for _, mi, x in lst[:h]])
            e2 = coin_edge([(mi, x) for _, mi, x in lst[h:]])
            if e1 and e2 and sum(e1) / len(e1) > 0 and sum(e2) / len(e2) > 0:
                out.add(w)
        return out

    g_early = apply_gate(early)
    g_late = apply_gate(late)
    diag = {
        "gate_pass_rows": n_seen,
        "wallets_with_early_history": len(early),
        "wallets_with_late_history": len(late),
        "gate_from_early_half_n_wallets": len(g_early),
        "gate_from_late_half_n_wallets": len(g_late),
        "gate_overlap_both": len(g_early & g_late),
        "seconds": round(time.time() - t0, 1),
    }
    del early, late, mint_id
    return g_early, g_late, diag


def value_row(rec):
    """Every declared arm for one recorded trigger, or None if the row cannot carry them.

    Returns dict {(arm, size, policy): pnl_per_sol} plus diagnostics.
    """
    ve = rec.get("vs_end_k") or []
    te = rec.get("vt_end_k") or []
    if len(ve) <= MAX_K or len(te) <= MAX_K:
        return None
    if any((ve[i] or 0) <= 0 or (te[i] or 0) <= 0 for i in range(MAX_K + 1)):
        return None
    P = rec.get("positions") or {}
    p1 = P.get("1")
    pl = P.get("late")
    if not p1 or not pl:
        return None
    if not p1.get("vs") or not p1.get("vt") or not pl.get("vs") or not pl.get("vt"):
        return None

    entries = {}
    for arm, (src, _kf, _kh) in ARM_DEF.items():
        if src[0] == "pos":
            pos = P.get(src[1])
            if not pos or not pos.get("vs") or not pos.get("vt"):
                return None
            entries[arm] = (int(pos["vs"]), int(pos["vt"]))
        else:
            entries[arm] = (int(ve[src[1]]), int(te[src[1]]))

    vals = {}
    for arm, (_src, kf, kh) in ARM_DEF.items():
        fvs, fvt = entries[arm]
        for size in SIZES:
            for pol, k in (("flip", kf), ("hold5", kh)):
                v = L.replay_hold(fvs, fvt, size, ve, te, k)
                if v is None:
                    return None
                vals[(arm, size, pol)] = v

    ab0 = rec.get("after_buys0") or []
    # after_buys0 entry = [txi_delta, intra, sol, affiliated, vs_post, vt_post]
    n_nonaff = sum(1 for b in ab0 if len(b) > 3 and not b[3])
    return {
        "vals": vals,
        "n_buys0": len(ab0),
        "n_buys0_nonaff": n_nonaff,
        "boundary_identity": (int(pl["vs"]) == int(ve[0]) and int(pl["vt"]) == int(te[0])),
        "quiet1": int(ve[1]) == int(ve[0]),
        "dvs1_lam": int(ve[1]) - int(ve[0]),
        "dvs2_lam": int(ve[2]) - int(ve[1]),
    }


def collect(g_early, g_late):
    """One streaming pass over rows_vec.jsonl.gz.  Builds the two evaluation sets."""
    prim = []   # held out: gate from early half, rows in late half
    repl = []   # mirror:   gate from late half,  rows in early half
    n_lines = 0
    n_pop = 0
    n_dropped = 0
    bad_identity = 0
    t0 = time.time()
    path = os.path.join(DATA, "rows_vec.jsonl.gz")
    with gzip.open(path, "rt") as fh:
        for line in fh:
            n_lines += 1
            if (n_lines & 0x1FFFF) == 0:
                guard("vec pass")
                sys.stderr.write("  vec pass %d lines  prim %d  repl %d  %.0fs  mem %d MB\n"
                                 % (n_lines, len(prim), len(repl), time.time() - t0,
                                    memavail_mb()))
                sys.stderr.flush()
            if '"lane":"W"' not in line:
                continue
            rec = json.loads(line)
            if rec.get("lane") != "W" or not rec.get("in_scope"):
                continue
            if rec.get("hot") is not True:
                continue
            s = rec.get("s")
            if s is None or s < WFROM or s > STOP or s == MED:
                continue
            age = rec.get("age")
            q = rec.get("q") or 0.0
            if age is None or age < 1 or q < 0.5:
                continue
            u = rec.get("lead_u")
            in_prim = (s > MED) and (u in g_early)
            in_repl = (s < MED) and (u in g_late)
            if not (in_prim or in_repl):
                continue
            n_pop += 1
            v = value_row(rec)
            if v is None:
                n_dropped += 1
                continue
            if not v["boundary_identity"]:
                bad_identity += 1
            item = (rec["m"], u, s, v)
            if in_prim:
                prim.append(item)
            else:
                repl.append(item)
    diag = {
        "vec_lines": n_lines,
        "population_rows": n_pop,
        "dropped_unvaluable_rows": n_dropped,
        "boundary_identity_violations": bad_identity,
        "seconds": round(time.time() - t0, 1),
    }
    return prim, repl, diag


def summarise(items, label):
    """Per-arm CR1 figures, tie sets and the declared paired differences."""
    if not items:
        return {"label": label, "n": 0}
    mints = [m for m, _u, _s, _v in items]
    out = {"label": label, "n": len(items), "coins": len(set(mints)),
           "wallets": len(set(u for _m, u, _s, _v in items)),
           "sizes": {}}
    for size in SIZES:
        sz = {}
        for pol in POLICIES:
            series = {a: [v["vals"][(a, size, pol)] for _m, _u, _s, v in items] for a in ARMS}
            arms = {}
            for a in ARMS:
                mm, se, n, G = L.cr1_mean(series[a], mints)
                arms[a] = {"mean": mm, "se": se, "n": n, "coins": G,
                           "win": sum(1 for x in series[a] if x > 0) / n,
                           "t_vs_zero": (mm / se) if (se and se > 0) else None}
            ts = L.tie_set(series, mints, leader="p1", width=2.0)
            pairs = {}
            for a, b in (("pN1_first", "p1"), ("pN1_first", "pL"),
                         ("pN1_last", "pN1_first"), ("pN2_first", "pN1_first"),
                         ("pL", "p1")):
                pr = L.paired(series[a], series[b], mints)
                pairs["%s_minus_%s" % (a, b)] = pr
            sz[pol] = {"arms": arms, "tie_set_vs_p1": ts, "paired": pairs}
        out["sizes"][str(size)] = sz
    return out


def describe(items):
    n = len(items)
    if n == 0:
        return {}
    nb0 = collections.Counter(min(v["n_buys0"], 5) for _m, _u, _s, v in items)
    nba = collections.Counter(min(v["n_buys0_nonaff"], 5) for _m, _u, _s, v in items)
    quiet = sum(1 for _m, _u, _s, v in items if v["quiet1"])
    d1 = sorted(v["dvs1_lam"] for _m, _u, _s, v in items)
    d2 = sorted(v["dvs2_lam"] for _m, _u, _s, v in items)

    def pct(a, p):
        return a[min(len(a) - 1, int(p * len(a)))] / 1e9
    return {
        "rows": n,
        "share_no_buy_after_lead_in_his_slot": sum(1 for _m, _u, _s, v in items
                                                   if v["n_buys0"] == 0) / n,
        "n_buys_after_lead_in_his_slot_hist_capped_at_5": {str(k): nb0[k]
                                                           for k in sorted(nb0)},
        "share_no_NON_AFFILIATED_buy_after_lead_in_his_slot": sum(
            1 for _m, _u, _s, v in items if v["n_buys0_nonaff"] == 0) / n,
        "n_nonaffiliated_buys_after_lead_hist_capped_at_5": {str(k): nba[k]
                                                             for k in sorted(nba)},
        "share_curve_unmoved_during_S_plus_1": quiet / n,
        "net_sol_through_curve_during_S_plus_1": {
            "p10": pct(d1, 0.10), "p50": pct(d1, 0.50), "p90": pct(d1, 0.90)},
        "net_sol_through_curve_during_S_plus_2": {
            "p10": pct(d2, 0.10), "p50": pct(d2, 0.50), "p90": pct(d2, 0.90)},
    }


def verify(primary):
    """Abort unless the recomputed p1 / pL match the published table."""
    checks = {}
    ok = True
    pub_map = {("p1", "flip"): "s1p1_flip", ("pL", "flip"): "s1pL_flip",
               ("p1", "hold5"): "s1p1_hold5", ("pL", "hold5"): "s1pL_hold5"}
    got = primary["sizes"]["1.0"]
    for (arm, pol), key in pub_map.items():
        pubm = PUBLISHED[key]["mean"]
        gotm = got[pol]["arms"][arm]["mean"]
        d = abs(pubm - gotm)
        checks[key] = {"published": pubm, "recomputed": gotm, "abs_diff": d,
                       "published_n": PUBLISHED[key]["n"],
                       "recomputed_n": got[pol]["arms"][arm]["n"],
                       "ok": d < 5e-4}
        ok = ok and checks[key]["ok"]
    checks["all_ok"] = ok
    return checks


NAMES = {
    "p1": "REFERENCE - inside his slot, behind him and his side wallets (the engine's fill)",
    "pL": "REFERENCE - inside his slot, last (every buyer in his slot ahead of us)",
    "pN1_first": "NEXT SLOT S+1, first buyer of the coin in it",
    "pN1_last": "NEXT SLOT S+1, last buyer of the coin in it (worst case of 'any fill in S+1')",
    "pN2_first": "SLOT S+2, first buyer of the coin in it",
    "pN2_last": "SLOT S+2, last buyer of the coin in it",
}


def arm_table(block, pol):
    W = ["| where we land | edge per SOL +- CR1 SE | t | win | n | coins |",
         "|---|---|---|---|---|---|"]
    for a in ARMS:
        o = block[pol]["arms"][a]
        t = o["t_vs_zero"]
        se = o["se"]
        if se is not None and se < 1e-12:
            tcell = "n/a (SE = 0: the arm is a deterministic constant on this subset)"
        elif t is None:
            tcell = "n/a"
        else:
            tcell = "%+.1f" % t
        W.append("| %s | %s | %s | %.2f | %s | %s |"
                 % (NAMES[a], L.fmt_pm(o["mean"], o["se"]), tcell,
                    o["win"], "{:,}".format(o["n"]), "{:,}".format(o["coins"])))
    return W


def main():
    t0 = time.time()
    sys.stderr.write("mem at start %d MB\n" % guard("start"))
    sys.stderr.write("pass 1/2: consistency gates from rows_slim.tsv.gz\n")
    g_early, g_late, gdiag = build_gates()
    sys.stderr.write("  %s\n" % json.dumps(gdiag))

    sys.stderr.write("pass 2/2: arm values from rows_vec.jsonl.gz\n")
    prim, repl, cdiag = collect(g_early, g_late)
    sys.stderr.write("  %s\n" % json.dumps(cdiag))

    primary = summarise(prim, "PRIMARY (held out): gate from the early half, hot rows in the late half")
    replic = summarise(repl, "REPLICATION (mirror): gate from the late half, hot rows in the early half")
    checks = verify(primary)

    pure = [x for x in prim if x[3]["n_buys0"] == 0]
    quiet = [x for x in prim if x[3]["quiet1"]]
    s_pure = summarise(pure, "SUBSET S_pure of the primary set: nobody bought after him inside his own slot")
    s_quiet = summarise(quiet, "SUBSET S_quiet1 of the primary set: the curve did not move during S+1")

    result = {
        "written_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "script": os.path.abspath(__file__),
        "split": {"median_slot_in_scope": MED, "window_from_slot": WFROM, "window_to_slot": STOP,
                  "source": os.path.join(DATA, "scope_and_split.json")},
        "arms_declared": {a: {"entry": ARM_DEF[a][0], "flip_k": ARM_DEF[a][1],
                              "hold5_k": ARM_DEF[a][2], "meaning": NAMES[a]} for a in ARMS},
        "feasibility": {
            "per_buy_order_within_S_plus_1_recoverable": False,
            "reason": "after_buys0 is slot 0 only (build_rows.py:133); k>=1 carries slot "
                      "aggregates only (build_rows.py:125-129)",
            "first_in_S_plus_1_is_exact": True,
            "first_in_S_plus_1_priced_on": "vs_end_k[0]/vt_end_k[0], the recorded state at "
                                           "the S/S+1 boundary",
            "pN1_any_reported_as": "bracket [pN1_first, pN1_last]",
        },
        "checks": checks,
        "diagnostics": {"gate": gdiag, "collect": cdiag},
        "descriptives": {"primary": describe(prim), "replication": describe(repl)},
        "primary": primary,
        "replication": replic,
        "subset_pure": s_pure,
        "subset_quiet1": s_quiet,
        "seconds": round(time.time() - t0, 1),
    }
    os.makedirs(OUT_DIR, exist_ok=True)
    json.dump(result, open(os.path.join(OUT_DIR, "next_slot_fill.json"), "w"), indent=1)

    if not checks["all_ok"]:
        sys.stderr.write("VERIFICATION FAILED - recomputed p1/pL do not match the published table\n")
        sys.stderr.write(json.dumps(checks, indent=1) + "\n")
        sys.exit(4)

    # ------------------------------------------------------------------ report
    W = []
    W.append("# What a fill in the slot AFTER the trigger's slot is worth")
    W.append("")
    W.append("Generated by `bot/scripts/analysis/next_slot_fill.py` on %s. Read-only pass over the "
             "study archive; nothing under `study_archive/` or `research/` was written."
             % result["written_utc"])
    W.append("")
    W.append("**The question.** A slot is a 350 ms clock, not a price. If the tracked wallet fills in "
             "the last milliseconds of slot S and we fill first in S+1 with nobody in between, we pay "
             "essentially his price. The study's published arms `p0/p1/p2/pL` are all *inside* his slot "
             "(`recorder_meta.json` `definitions.positions`), and `docs/LANDING_TEST_CRITERION.md:23` "
             "records that a later-slot fill was never measured, which is why the landing test sets "
             "`deadline_slot = trigger_slot` and discards the category. This measures it.")
    W.append("")
    W.append("Arms, population, split, statistic and the rule for what would change the deadline were "
             "all declared in the script's header **before** any outcome was computed.")
    W.append("")
    W.append("## 1. Feasibility - can the archive answer it?")
    W.append("")
    W.append("**Partly, and the part that matters is exact.**")
    W.append("")
    W.append("- **Per-buy order inside S+1 is NOT recoverable.** The per-buy list `after_buys0` "
             "(`[txi_delta, intra, sol, affiliated, vs_post, vt_post]`) exists for the trigger slot "
             "only (`00_data_layer/build_rows.py:133`). For k >= 1 the record carries slot aggregates "
             "only - `buys_lam_k`, `sells_lam_k`, `net_lam_k`, `price_end_k`, `vs_end_k`, `vt_end_k` "
             "(`build_rows.py:125-129`). A fill cannot be placed in the middle of S+1.")
    W.append("- **But 'first in S+1' needs no order.** The first buyer in S+1 transacts against the "
             "curve state at the S/S+1 boundary, recorded exactly as `vs_end_k[0]/vt_end_k[0]`. "
             "Checked on every row valued here: `positions[\"late\"].vs/vt == vs_end_k[0]/vt_end_k[0]` "
             "with **%d violations in %s rows**. So `pN1_first` is an exact valuation, not a bound."
             % (cdiag["boundary_identity_violations"], "{:,}".format(cdiag["population_rows"])))
    W.append("- **The last buyer in S+1 is also exact** (`vs_end_k[1]/vt_end_k[1]`). Therefore "
             "`pN1_any` is reported as the **bracket** `[pN1_first, pN1_last]`. No mid-slot ordering "
             "is invented.")
    W.append("- The price path runs to k=20 in the rows, so every exit anchor needed here (k <= 7) is "
             "inside them; the tails were not required.")
    W.append("")
    W.append("## 2. The arms, as declared")
    W.append("")
    W.append("Our exit is anchored to **our** entry, not to the trigger, so a next-slot fill is not "
             "\"the same trade, one slot later\". Each arm is valued end to end on its own anchor with "
             "the same exit rule: `flip` = sell at the end of (our entry slot)+1, `hold5` = +5. "
             "Pricing is `studylib.replay_hold` - the study's own constant-product fill and the same "
             "fees the published table nets (1.25% each side, buy tip 0.0011, sell tip 0.001, "
             "2 x 0.000005 base).")
    W.append("")
    W.append("| arm | entry reserves | flip sells at k | hold5 sells at k |")
    W.append("|---|---|---|---|")
    for a in ARMS:
        src, kf, kh = ARM_DEF[a]
        e = ('positions["%s"]' % src[1]) if src[0] == "pos" else ("vs_end_k[%d]/vt_end_k[%d]" % (src[1], src[1]))
        W.append("| `%s` - %s | `%s` | %d | %d |" % (a, NAMES[a], e, kf, kh))
    W.append("")
    W.append("`pN1_first` and `pL` share an entry price by construction (the end of his slot *is* the "
             "start of S+1); they differ only in the exit anchor, so their paired difference isolates "
             "what shifting the holding window by one slot is worth.")
    W.append("")
    W.append("## 3. Verification - this pipeline reproduces the published table")
    W.append("")
    W.append("| published arm | `gated_hot_by_fill.json` | recomputed here | abs diff | n published / here |")
    W.append("|---|---|---|---|---|")
    for key in ("s1p1_flip", "s1pL_flip", "s1p1_hold5", "s1pL_hold5"):
        c = checks[key]
        W.append("| `%s` | %+.6f | %+.6f | %.2e | %s / %s |"
                 % (key, c["published"], c["recomputed"], c["abs_diff"],
                    "{:,}".format(c["published_n"]), "{:,}".format(c["recomputed_n"])))
    W.append("")
    W.append("A new arm computed by a pipeline that could not reproduce the old one would not be "
             "comparable with it; the script aborts if this table does not match.")
    W.append("")
    W.append("## 4. Results")
    W.append("")
    for block, key in ((primary, "primary"), (replic, "replication")):
        W.append("### %s" % block["label"])
        W.append("")
        if block["n"] == 0:
            W.append("No rows.")
            W.append("")
            continue
        W.append("n = %s rows on %s coins, %s tracked wallets."
                 % ("{:,}".format(block["n"]), "{:,}".format(block["coins"]),
                    "{:,}".format(block["wallets"])))
        for size in SIZES:
            for pol in POLICIES:
                W.append("")
                W.append("**%.0f SOL, %s**" % (size, pol))
                W.append("")
                W.extend(arm_table(block["sizes"][str(size)], pol))
        W.append("")
        W.append("Tie sets against the reference `p1` at 2 coin-clustered SEs, paired on identical rows:")
        W.append("")
        for size in SIZES:
            for pol in POLICIES:
                ts = block["sizes"][str(size)][pol]["tie_set_vs_p1"]
                W.append("- %.0f SOL %s: `%s`" % (size, pol, "`, `".join(ts["tie_set"])))
        W.append("")
        W.append("Declared paired differences (mean +- CR1 SE, clustered on coin):")
        W.append("")
        W.append("| comparison | 1 SOL flip | 1 SOL hold5 | 3 SOL flip | 3 SOL hold5 |")
        W.append("|---|---|---|---|---|")
        for pname in ("pN1_first_minus_p1", "pN1_first_minus_pL", "pN1_last_minus_pN1_first",
                      "pN2_first_minus_pN1_first", "pL_minus_p1"):
            cells = []
            for size in SIZES:
                for pol in POLICIES:
                    pr = block["sizes"][str(size)][pol]["paired"][pname]
                    cells.append(L.fmt_pm(pr["mean"], pr["se"]))
            W.append("| `%s` | %s | %s | %s | %s |" % (pname, cells[0], cells[1], cells[2], cells[3]))
        W.append("")
    W.append("## 5. Declared subsets")
    W.append("")
    for block in (s_pure, s_quiet):
        W.append("### %s" % block["label"])
        W.append("")
        if block["n"] < 2:
            W.append("n = %d - too few rows to report." % block["n"])
            W.append("")
            continue
        W.append("n = %s rows on %s coins."
                 % ("{:,}".format(block["n"]), "{:,}".format(block["coins"])))
        W.append("")
        W.append("**1 SOL, flip**")
        W.append("")
        W.extend(arm_table(block["sizes"]["1.0"], "flip"))
        W.append("")
        W.append("**1 SOL, hold5**")
        W.append("")
        W.extend(arm_table(block["sizes"]["1.0"], "hold5"))
        W.append("")
    W.append("## 6. Descriptives - how often the ambiguity exists")
    W.append("")
    for nm, d in (("primary (held-out) set", result["descriptives"]["primary"]),
                  ("replication set", result["descriptives"]["replication"])):
        if not d:
            continue
        W.append("**%s** (n = %s)" % (nm, "{:,}".format(d["rows"])))
        W.append("")
        W.append("- share with **no buyer at all after him inside his own slot**: %.3f"
                 % d["share_no_buy_after_lead_in_his_slot"])
        W.append("- share with **no NON-AFFILIATED buyer after him inside his own slot**: %.3f "
                 "- this is the ceiling on how often a position-1 fill is uncontested, which "
                 "`docs/LANDING_TEST_CRITERION.md` precondition 11(b) asks for (descriptive, "
                 "added after the first run; no arm depends on it)"
                 % d["share_no_NON_AFFILIATED_buy_after_lead_in_his_slot"])
        W.append("- non-affiliated buyers after him inside his own slot (capped at 5): %s"
                 % json.dumps(d["n_nonaffiliated_buys_after_lead_hist_capped_at_5"]))
        W.append("- share where **the curve did not move during S+1** (so first == last in S+1): %.3f"
                 % d["share_curve_unmoved_during_S_plus_1"])
        W.append("- net SOL through the curve during S+1: p10 %+.4f, p50 %+.4f, p90 %+.4f"
                 % (d["net_sol_through_curve_during_S_plus_1"]["p10"],
                    d["net_sol_through_curve_during_S_plus_1"]["p50"],
                    d["net_sol_through_curve_during_S_plus_1"]["p90"]))
        W.append("- net SOL through the curve during S+2: p10 %+.4f, p50 %+.4f, p90 %+.4f"
                 % (d["net_sol_through_curve_during_S_plus_2"]["p10"],
                    d["net_sol_through_curve_during_S_plus_2"]["p50"],
                    d["net_sol_through_curve_during_S_plus_2"]["p90"]))
        W.append("- buyers after him inside his own slot (capped at 5): %s"
                 % json.dumps(d["n_buys_after_lead_in_his_slot_hist_capped_at_5"]))
        W.append("")
        W.append("  *Read the 0.13 correctly.* It is the share of triggers on which position 1 is "
                 "**free** - nobody outside the tracked wallet's own side set bought behind him in his "
                 "slot. It is **not** a cap on the achievable good-fill share `f1`: "
                 "`bot/out/analysis/target_fill_position.md` measures the reversed target at **85.4% "
                 "+- 1.3pp** with no buyer between him and the wallet he copied, on 728 placeable "
                 "copy-lane buys. So on roughly seven triggers in eight the position has to be **won** "
                 "against at least one other buyer, and he wins it five times out of six. 0.13 is the "
                 "floor you get for turning up; the rest is the race.")
        W.append("")
    W.append("## 7. Caveats, stated so the comparison stays like-for-like")
    W.append("")
    W.append("- The reserve path `vs_end_k` is the path **without us**. `studylib.Position.live` adds "
             "our own size into the pool from the slot we query onward, but other traders' reactions "
             "to our buy are not modelled - for any arm, new or published.")
    W.append("- A first-in-S+1 fill would in reality have pushed the S+1 buyers to worse prices. That "
             "feedback is unmodelled, which if anything flatters `pN1_first` relative to `pN1_last`; "
             "the bracket already contains that uncertainty.")
    W.append("- This measures the **value** of a next-slot fill conditional on getting one. It says "
             "nothing about the **probability** of being first in S+1 - that is a live-run quantity, "
             "measurable only on the pre-confirmation feed.")
    W.append("- The replication half's gate is fitted on later data than it is evaluated on. It tests "
             "that the ordering of fill positions replicates on independent rows; it is not a "
             "forward-trading claim.")
    W.append("")
    W.append("## 8. Verdict against the rule declared before looking")
    W.append("")
    W.append("The rule, from the script header: *relax `deadline_slot` to `trigger_slot + 1` only "
             "if `pN1_first`'s held-out mean is positive AND separated from zero at 2 clustered SEs "
             "AND reproduces with the same sign on the replication half.*")
    W.append("")
    W.append("| test | flip | hold5 |")
    W.append("|---|---|---|")
    pf = primary["sizes"]["1.0"]
    rf = replic["sizes"]["1.0"]
    W.append("| `pN1_first` on the held-out half | %s | %s |"
             % (L.fmt_pm(pf["flip"]["arms"]["pN1_first"]["mean"], pf["flip"]["arms"]["pN1_first"]["se"]),
                L.fmt_pm(pf["hold5"]["arms"]["pN1_first"]["mean"], pf["hold5"]["arms"]["pN1_first"]["se"])))
    W.append("| positive? | %s | %s |"
             % ("YES" if pf["flip"]["arms"]["pN1_first"]["mean"] > 0 else "**NO**",
                "YES" if pf["hold5"]["arms"]["pN1_first"]["mean"] > 0 else "**NO**"))
    W.append("| separated from zero at 2 SE? | %s | %s |"
             % ("YES" if abs(pf["flip"]["arms"]["pN1_first"]["t_vs_zero"] or 0) > 2 else "**NO**",
                "YES" if abs(pf["hold5"]["arms"]["pN1_first"]["t_vs_zero"] or 0) > 2 else "**NO**"))
    W.append("| same sign on the replication half | %s | %s |"
             % (L.fmt_pm(rf["flip"]["arms"]["pN1_first"]["mean"], rf["flip"]["arms"]["pN1_first"]["se"]),
                L.fmt_pm(rf["hold5"]["arms"]["pN1_first"]["mean"], rf["hold5"]["arms"]["pN1_first"]["se"])))
    W.append("")
    ok = (pf["flip"]["arms"]["pN1_first"]["mean"] > 0
          and abs(pf["flip"]["arms"]["pN1_first"]["t_vs_zero"] or 0) > 2
          and rf["flip"]["arms"]["pN1_first"]["mean"] > 0)
    W.append("**The rule is %s.** `deadline_slot = trigger_slot` %s."
             % ("MET" if ok else "NOT met",
                "should be relaxed to `trigger_slot + 1`" if ok
                else "stands, and section 3 of `docs/LANDING_TEST_CRITERION.md` needs no change "
                     "on this account"))
    W.append("")
    W.append("Machine-readable results: `bot/out/analysis/next_slot_fill.json`.")

    open(os.path.join(OUT_DIR, "next_slot_fill.md"), "w").write("\n".join(W) + "\n")
    sys.stderr.write("DONE in %.0fs -> %s\n" % (time.time() - t0, OUT_DIR))
    print("\n".join(W))


if __name__ == "__main__":
    main()
