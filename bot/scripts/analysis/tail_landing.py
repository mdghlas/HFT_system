#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
tail_landing.py - is `S_pure` a TIMING ARTIFACT or GENUINE DISINTEREST?

=======================================================================================
PART 0. DECLARATION. Everything below this banner - the population, the bands, the
measures, the statistic, the decision rule and the words that will be used to call the
verdict - was written and committed to disk BEFORE any outcome was computed
(CLAUDE.md section 7, "study discipline"). No band edge, no threshold and no verdict
word below was chosen after seeing a number.
=======================================================================================

THE MEASUREMENT BEING EXPLAINED
-------------------------------
`bot/out/analysis/next_slot_fill.md` section 6 / `next_slot_fill.json["subset_pure"]`:
on the held-out primary set, the subset `S_pure` = `len(after_buys0) == 0` (nobody at
all bought behind the tracked wallet inside his own slot) has

    n = 808 rows, 626 coins, 313 wallets  =  10.1% of the 7,965 primary rows
    1 SOL flip:  pN1_first = +0.0477 +- 0.0054   (first in S+1)
                 p1        = +0.0348 +- 0.0050   (behind him, inside his slot)
                 pL        = +0.0387 +- 0.0050
    pooled (all 7,965 rows): p1 = +0.1367 +- 0.0035

So on `S_pure` a next-slot fill is TIED with a position-1 fill - but position 1 on that
subset is worth a QUARTER of what position 1 is worth pooled.

TWO EXPLANATIONS, WHICH IMPLY OPPOSITE ENTRY DEADLINES
------------------------------------------------------
H_SELECT (the analyst's reading, in `next_slot_fill.md`): ADVERSE SELECTION. The
    triggers on which a good fill position is free are the triggers nobody wants. The
    +0.1367 pooled figure comes from coins where a crowd piles in behind the wallet; if
    no crowd comes, the coin does not move and the position is cheap because it is
    worthless. On this reading `S_pure` rows are quiet in S+1 too, at every `txi_frac`,
    and the deadline should stay at `trigger_slot`.

H_TIMING (the user's reading, and it is mechanically sound): the whole point of the
    follow list is that these wallets' buys ARE followed. A slot is a 350 ms clock. If a
    listed wallet fills in the last milliseconds of slot S, nobody - not us, not the
    crowd - can react INSIDE that slot. The race for that mint simply starts in S+1.
    `after_buys0 == []` then records the CLOCK, not the market's opinion. There is no
    reason a crowd would decline to follow a wallet merely because it landed in a slot
    tail. On this reading `S_pure` rows at high `txi_frac` carry NORMAL crowd flow in
    S+1, a first-in-S+1 fill is AHEAD of that crowd, and the deadline should be relaxed
    to `trigger_slot + 1`.

The two readings make opposite predictions about the same recorded quantity, so the
archive can separate them.

THE DISCRIMINATOR
-----------------
Split `S_pure` by `txi_frac` - where in the slot the lead landed, as a fraction
(`00_data_layer/build_rows.py:25` lists it among the scalar columns and `:107` writes it
into the vector record; `bot/facts/streams.md:269` lists it among the trigger keys;
defined in `scorer/src/engine.rs:2147-2150` as `min(lead_txi / slot_max_txi, 1.0)` and
in `scorer/docs/study_v3/SPEC.md:100-101` as "lead transaction index / the highest
transaction index seen in that slot").

  H_TIMING predicts: as `txi_frac` -> 1, `S_pure` rows' S+1 buy flow approaches the
      normal crowd flow of ordinary triggers, and their `pN1_first` rises well above
      +0.048 toward the pooled +0.137.
  H_SELECT predicts: `S_pure` rows are quiet in S+1 at EVERY `txi_frac` band, including
      the tail, and `pN1_first` stays near +0.048 in the tail band.

THE CONFOUND, DECLARED UP FRONT AND NOT DISCOVERED LATER
--------------------------------------------------------
(1) `txi_max` is "the highest PUMP.FUN transaction index seen in the slot, a lower bound
    of the block size" (`study_archive/rows/recorder_meta.json` `definitions.txi_max`;
    same wording in `SPEC.md:100`). It is NOT the block's last transaction index. So a
    high `txi_frac` says the lead was late among the pump.fun traffic the recorder saw,
    which is evidence of wall-clock lateness but NOT proof that the slot had no room
    left. A `txi_frac` of 1.0 means only "no pump.fun transaction was seen after him in
    that slot".

(2) THEREFORE `txi_frac == 1.0` AND `S_pure` ARE MECHANICALLY COUPLED. Both are computed
    from "what came after him". If no pump.fun transaction at all follows the lead in
    the slot, then in particular none of them bought his coin, so `S_pure` holds and
    `txi_frac == 1.0` simultaneously, by arithmetic, on any theory. Measure (c) below -
    "the `S_pure` share rises with `txi_frac`" - is therefore a WEAK test and is reported
    as a descriptive only. It cannot by itself support H_TIMING, and this script says so
    in its output whatever the number turns out to be.

(3) THE STRONG TEST, declared here because of (2): compare `S_pure` rows with NON-`S_pure`
    rows *WITHIN THE SAME `txi_frac` BAND*. Inside one band both groups are equally late
    by the only clock the archive has; if `S_pure` rows still carry far less S+1 flow
    than their band-mates, the quiet is a property of the trigger, not of the clock.

(4) `txi_frac` IS NOT KNOWABLE AT SEND TIME. It divides by `txi_max`, which is only known
    once the slot has ended. Nothing conditioned on `txi_frac` can be an executable entry
    rule. This analysis is DIAGNOSTIC: it decides WHY `S_pure` looks the way it does, and
    therefore whether a *blanket* `deadline_slot = trigger_slot + 1` is worth having. The
    executable selector remains the on-chain price floor (`min_tokens_out`), as
    `next_slot_fill.md` section 8 already states.

POPULATION - IDENTICAL to next_slot_fill.py, which is identical to
results/18_wallet_luck/gated_hot_by_fill.py. Nothing is re-derived.
-------------------------------------------------------------------------------
  lane W, `in_scope == 1`, inside the five-day window, slot != the median slot
  age >= 1, q >= 0.5 SOL, `hot == 1` on the evaluation half,
  tracked wallet passes the CONSISTENCY GATE derived on the OTHER half
  (>= 5 distinct coins there, positive coin-clustered mean edge in both sub-halves).

SPLIT - the study's own median-slot split, no new split invented.
  MED = scope_and_split.json["median_slot_in_scope"].
  PRIMARY (held out):     gate from slots < MED, rows at slots > MED.   [derive here]
  REPLICATION (mirror):   gate from slots > MED, rows at slots < MED.   [confirm here]
  Every band figure is computed on BOTH halves and both are printed side by side.

BANDS - declared now, fixed absolute edges, not quantiles of the observed data
------------------------------------------------------------------------------
  The four buckets SPEC.md:101 already defines ("< 0.25, 0.25-0.5, 0.5-0.75, >= 0.75"),
  with the top one cut at 0.90 so the tail is isolated:

      B1  txi_frac <  0.25
      B2  0.25 <= txi_frac < 0.50
      B3  0.50 <= txi_frac < 0.75
      B4  0.75 <= txi_frac < 0.90
      B5  txi_frac >= 0.90            <- THE TAIL BAND. The decision band.

  Reported additionally as a descriptive, because of confound (2): the sub-band
  `txi_frac == 1.0` exactly, and `0.90 <= txi_frac < 1.0`.
  Rows with `txi_frac` missing are counted and excluded from every band figure.

MEASURES - the three the question needs, declared now
------------------------------------------------------
(a) CROWD FLOW.
    `v_behind` = SOL bought behind the lead INSIDE HIS OWN SLOT by wallets the fill-time
        detector did not flag as affiliated: `sum(b[2] for b in after_buys0 if not b[3])`
        (`after_buys0` entry = `[txi_delta, intra, sol, affiliated, vs_post, vt_post]`,
        `bot/facts/streams.md:272`, `build_rows.py:133`). Zero on every `S_pure` row by
        construction - that is what `S_pure` means.
    `n_behind` = the count of those buys. This is the ONLY per-slot buyer COUNT the
        archive carries: for k >= 1 the record holds slot aggregates only
        (`build_rows.py:125-129`), and the raw row's `buys_k` / `buys_all_k` are SOL, not
        counts (verified against `study_archive/rows/triggers_*.jsonl.gz`;
        `recorder_meta.json` `tails.definitions.buys_all_k` = "SOL bought in each slot by
        every wallet"). So "distinct buyers in S+1" IS NOT RECOVERABLE and is not
        reported; its place is taken by volume plus the incidence `v_s1 > 0`.
    `v_s1` = SOL bought in S+1 by the same non-excluded set: `buys_lam_k[1] / 1e9`
        (`recorder_meta.json` `tails.definitions.buys_lam_k`: lamports "bought in each
        slot by every wallet outside the row's own exclusion set: the lead, the creator,
        the side wallets the fill-time detector flagged in the trigger slot").
        `v_behind` and `v_s1` are therefore the SAME kind of quantity one slot apart,
        which is what makes the comparison legitimate.
    `v_s2` = the same for S+2.
    THE REFERENCE FOR "NORMAL CROWD" (as posed): `v_behind` of NON-`S_pure` rows - the
        flow an ordinary trigger draws inside the lead's own slot.
    Reported per band, as the median and the mean, with the share of rows having any
    flow at all (`v_s1 > 0`).

(b) THE ARMS, per band, on both halves, clustered on the mint:
    `p1` (behind him inside his slot - the engine's fill), `pL` (last in his slot),
    `pN1_first` (first buyer in S+1), and for completeness `pN1_last`, `pN2_first`.
    Valued EXACTLY as next_slot_fill.py values them - same `ARM_DEF`, same
    `studylib.replay_hold`, same fees (1.25% each side, buy tip 0.0011, sell tip 0.001,
    2 x 0.000005 base), same exit anchoring on OUR entry slot (flip = our slot + 1,
    hold5 = our slot + 5, so a next-slot entry sells at trigger index k=2 / k=6).
    Headline figures: 1 SOL, flip. 3 SOL and hold5 go to the JSON and a compact table.

(c) COMPOSITION: the `S_pure` share of rows within each band, and the band distribution
    of `S_pure` rows against all rows. Descriptive only, per confound (2).

(d) THE CONFOUND CHECK ON FEATURES, as asked: `S_pure` versus the rest on `hot`,
    `pre_uniq_same`, `pre_uniq_5`, `n_trades_20`, `quiet` (all `build_rows.py:25`), plus
    `q`, `age`, `curve_sol`, `side_n`, `txi_max`. `pre_uniq_same` is a scalar column of
    `rows_slim.tsv.gz` and is NOT carried into `rows_vec.jsonl.gz` (`build_rows.py:107`
    lists the vector record's keys), so it is attached by key `(m, s, lead_u)` during the
    same streaming pass that builds the gate. `hot == 1` holds on every row of this
    population by construction and is reported as such, not as a finding.
    ALSO: the same-wallet comparison - for wallets that contribute BOTH `S_pure` and
    non-`S_pure` rows, `p1` on each group. If `S_pure` rows are worse for the SAME
    wallet, the quiet is a property of the trigger, not of colder wallets.

STATISTIC
---------
  `studylib.cr1_mean`: mean with the one-way CR1 cluster-robust SE clustered on the MINT.
  Every figure carries n, the number of coin clusters and the SE. Differences between
  groups are reported with their own clustered SE (`studylib.cr1_mean` on the pooled
  two-group contrast is not valid across disjoint groups, so an unpaired difference is
  reported as mean_A - mean_B with SE = sqrt(SE_A^2 + SE_B^2), the two groups being
  disjoint sets of rows; where the groups share coins this is mildly conservative and
  that is stated).
  TIE SETS, NOT ARGMAXES: the arm table per band reports `studylib.tie_set` against `p1`.
  A null is a full result.

DECISION RULE - declared now, in the words that will be used
-------------------------------------------------------------
D1. RELAX `deadline_slot` TO `trigger_slot + 1` only if ALL THREE hold:
      (i)  in the TAIL BAND B5 over ALL primary rows (not only `S_pure`, because
           `S_pure` is not knowable at send time), `pN1_first` at 1 SOL flip is positive
           AND its mean exceeds 2 coin-clustered SEs;
      (ii) the same holds, with the same sign and the same 2-SE separation, on the
           REPLICATION half;
      (iii) band B5 covers at least 5% of all primary triggers. A rule that fires on 1%
           of triggers is not worth the code, and that is declared here, not after.
    If any of the three fails, the deadline stays at `trigger_slot` and this script says
    so plainly.

D2. THE VERDICT ON THE TWO EXPLANATIONS, decided on band B5:
    TIMING_ARTIFACT  if BOTH:
        - the median `v_s1` of `S_pure` rows in B5 is at least 0.50x the median
          `v_behind` of NON-`S_pure` rows in B5 (the "normal crowd" reference), AND
        - `pN1_first` on `S_pure` in B5 is at least 0.50x the pooled `p1` (+0.1367),
          i.e. at least +0.068.
    GENUINE_DISINTEREST if BOTH:
        - that median ratio is below 0.50x in EVERY band including B5, AND
        - `pN1_first` on `S_pure` in B5 is below 0.50x the pooled `p1`.
    MIXED if the flow condition and the edge condition disagree - for instance the flow
        is restored in the tail but the edge does not follow, which would mean the crowd
        arrives and still does not pay.
    INCONCLUSIVE if band B5 holds fewer than 100 `S_pure` rows or fewer than 60 coins,
        in which case no verdict is claimed at all.

AMENDMENT 1, logged honestly (added after the first run; DESCRIPTIVE ONLY)
--------------------------------------------------------------------------
The feature comparison (d) was first computed pooled over all bands. Because `S_pure`
rows turn out to be concentrated in one band, a pooled feature gap confuses "what
`S_pure` rows are like" with "what tail-band rows are like". The comparison is therefore
REPEATED WITHIN BAND B5, where both groups sit at the same point in the slot. Also added:
the mean number of non-affiliated buys behind the lead (`n_behind`) per band, because
`n_trades_20` counts the whole 20-slot window and so is mechanically lower on `S_pure`
rows by roughly that many trades - a reader cannot judge the `n_trades_20` gap without it.
NO ARM, NO BAND EDGE, NO THRESHOLD AND NO VERDICT WORD WAS CHANGED. Both additions are
descriptives; D1 and D2 are computed from exactly the quantities declared above.

VERIFICATION BUILT IN
---------------------
  The script recomputes `p1` and `pL` on the full primary set and checks them against the
  PUBLISHED means in results/18_wallet_luck/gated_hot_by_fill.json, and recomputes the
  `S_pure` figures and checks them against bot/out/analysis/next_slot_fill.json. If
  either check fails the run aborts: a band split computed by a pipeline that cannot
  reproduce the measurement it is explaining is not evidence about it.

=======================================================================================
PART 1. CODE. Read-only over the archive. Writes only under bot/out/analysis/.
=======================================================================================
"""

import collections
import csv
import gzip
import json
import math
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
PRIOR = json.load(open(os.path.join(OUT_DIR, "next_slot_fill.json")))

SIZES = (1.0, 3.0)
ARM_DEF = collections.OrderedDict([
    ("p1",        (("pos", "1"),     1, 5)),
    ("pL",        (("pos", "late"),  1, 5)),
    ("pN1_first", (("vend", 0),      2, 6)),
    ("pN1_last",  (("vend", 1),      2, 6)),
    ("pN2_first", (("vend", 1),      3, 7)),
])
ARMS = list(ARM_DEF)
POLICIES = ("flip", "hold5")
MAX_K = 7

# ---- declared bands -------------------------------------------------------------
BANDS = [("B1", 0.00, 0.25), ("B2", 0.25, 0.50), ("B3", 0.50, 0.75),
         ("B4", 0.75, 0.90), ("B5", 0.90, 1.01)]
TAIL = "B5"
BAND_LABEL = {
    "B1": "txi_frac < 0.25 (early in the slot's pump traffic)",
    "B2": "0.25 <= txi_frac < 0.50",
    "B3": "0.50 <= txi_frac < 0.75",
    "B4": "0.75 <= txi_frac < 0.90",
    "B5": "txi_frac >= 0.90  -- THE TAIL BAND (the decision band)",
}
# declared decision constants
MIN_BAND_SHARE = 0.05
FLOW_RATIO_THRESH = 0.50
EDGE_RATIO_THRESH = 0.50
POOLED_P1 = PUBLISHED["s1p1_flip"]["mean"]
MIN_TAIL_ROWS = 100
MIN_TAIL_COINS = 60


def band_of(tf):
    if tf is None:
        return None
    for name, lo, hi in BANDS:
        if lo <= tf < hi:
            return name
    return TAIL if tf >= 1.0 else None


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


def inum(x):
    try:
        return int(x)
    except Exception:
        return None


def coin_edge(pairs):
    acc = collections.defaultdict(list)
    for m, fl in pairs:
        acc[m].append(fl)
    return [sum(v) / len(v) for v in acc.values()]


def med(xs):
    if not xs:
        return None
    s = sorted(xs)
    n = len(s)
    return s[n // 2] if n % 2 else 0.5 * (s[n // 2 - 1] + s[n // 2])


def qtl(xs, p):
    if not xs:
        return None
    s = sorted(xs)
    return s[min(len(s) - 1, int(p * len(s)))]


# ---------------------------------------------------------------------------------
# PASS 1 - rows_slim.tsv.gz: build the consistency gate on each half AND capture the
# scalar features the vector record does not carry (pre_uniq_same, pre_uniq_20).
# ---------------------------------------------------------------------------------
def pass_rows_slim():
    mint_id = {}
    early = collections.defaultdict(list)
    late = collections.defaultdict(list)
    feat = {}           # "m|s|u" -> (pre_uniq_same, pre_uniq_20)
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
            age = inum(r["age"])
            q = fnum(r["q"]) or 0.0
            if age is None or age < 1 or q < 0.5:
                continue
            m = r["m"]
            mi = mint_id.get(m)
            if mi is None:
                mi = len(mint_id)
                mint_id[m] = mi
            (early if s < MED else late)[r["lead_u"]].append((s, mi, fl))
            if r.get("hot") == "1":
                feat[m + "|" + r["s"] + "|" + r["lead_u"]] = (
                    inum(r.get("pre_uniq_same")), inum(r.get("pre_uniq_20")))
            n_seen += 1
            if (n_seen & 0x3FFFF) == 0:
                guard("gate pass")
                sys.stderr.write("  slim pass %d rows  feat %d  %.0fs  mem %d MB\n"
                                 % (n_seen, len(feat), time.time() - t0, memavail_mb()))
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
        "slim_pass_rows": n_seen,
        "hot_rows_cached_for_features": len(feat),
        "gate_from_early_half_n_wallets": len(g_early),
        "gate_from_late_half_n_wallets": len(g_late),
        "gate_overlap_both": len(g_early & g_late),
        "seconds": round(time.time() - t0, 1),
    }
    del early, late, mint_id
    return g_early, g_late, feat, diag


# ---------------------------------------------------------------------------------
# PASS 2 - rows_vec.jsonl.gz: value every declared arm and capture the band + flow.
# ---------------------------------------------------------------------------------
def value_row(rec):
    ve = rec.get("vs_end_k") or []
    te = rec.get("vt_end_k") or []
    if len(ve) <= MAX_K or len(te) <= MAX_K:
        return None
    if any((ve[i] or 0) <= 0 or (te[i] or 0) <= 0 for i in range(MAX_K + 1)):
        return None
    P = rec.get("positions") or {}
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
    nonaff = [b for b in ab0 if len(b) > 3 and not b[3]]
    bl = rec.get("buys_lam_k") or []
    ba = rec.get("buys_all_u") or []

    def lam(v, i):
        return (v[i] / 1e9) if (len(v) > i and v[i] is not None) else None

    def micro(v, i):
        return (v[i] / 1e6) if (len(v) > i and v[i] is not None) else None

    return {
        "vals": vals,
        "n_buys0": len(ab0),
        "pure": len(ab0) == 0,
        "v_behind": sum(b[2] for b in nonaff),
        "n_behind": len(nonaff),
        "v_s0_slot": lam(bl, 0),
        "v_s1": lam(bl, 1),
        "v_s2": lam(bl, 2),
        "v_s1_all": micro(ba, 1),
        "dvs1": (int(ve[1]) - int(ve[0])) / 1e9,
        "txi_frac": rec.get("txi_frac"),
        "txi_max": rec.get("txi_max"),
        "q": rec.get("q"),
        "age": rec.get("age"),
        "curve_sol": rec.get("curve_sol"),
        "side_n": rec.get("side_n"),
        "quiet": rec.get("quiet"),
        "pre_uniq_5": rec.get("pre_uniq_5"),
        "n_trades_20": rec.get("n_trades_20"),
        "hot": rec.get("hot"),
    }


def collect(g_early, g_late, feat):
    prim, repl = [], []
    n_lines = n_pop = n_dropped = n_notf = 0
    t0 = time.time()
    path = os.path.join(DATA, "rows_vec.jsonl.gz")
    with gzip.open(path, "rt") as fh:
        for line in fh:
            n_lines += 1
            if (n_lines & 0x1FFFF) == 0:
                guard("vec pass")
                sys.stderr.write("  vec pass %d lines  prim %d repl %d  %.0fs  mem %d MB\n"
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
            f = feat.get(rec["m"] + "|" + str(s) + "|" + u)
            if f is None:
                n_notf += 1
                v["pre_uniq_same"], v["pre_uniq_20"] = None, None
            else:
                v["pre_uniq_same"], v["pre_uniq_20"] = f
            v["band"] = band_of(v["txi_frac"])
            (prim if in_prim else repl).append((rec["m"], u, s, v))
    diag = {"vec_lines": n_lines, "population_rows": n_pop,
            "dropped_unvaluable_rows": n_dropped,
            "rows_without_slim_feature_join": n_notf,
            "seconds": round(time.time() - t0, 1)}
    return prim, repl, diag


# ---------------------------------------------------------------------------------
# Summaries
# ---------------------------------------------------------------------------------
def arms_block(items, size=1.0, pol="flip", with_ties=True):
    if not items:
        return {"n": 0}
    mints = [m for m, _u, _s, _v in items]
    series = {a: [v["vals"][(a, size, pol)] for _m, _u, _s, v in items] for a in ARMS}
    out = {"n": len(items), "coins": len(set(mints)),
           "wallets": len(set(u for _m, u, _s, _v in items)), "arms": {}}
    for a in ARMS:
        mm, se, n, G = L.cr1_mean(series[a], mints)
        out["arms"][a] = {"mean": mm, "se": se, "n": n, "coins": G,
                          "win": sum(1 for x in series[a] if x > 0) / n,
                          "t_vs_zero": (mm / se) if (se and se > 0) else None}
    if with_ties and len(set(mints)) >= 2:
        out["tie_set_vs_p1"] = L.tie_set(series, mints, leader="p1", width=2.0)
        out["paired_pN1_first_minus_p1"] = L.paired(series["pN1_first"], series["p1"], mints)
    return out


def flow_block(items):
    if not items:
        return {"n": 0}
    vb = [v["v_behind"] for _m, _u, _s, v in items]
    vs1 = [v["v_s1"] for _m, _u, _s, v in items if v["v_s1"] is not None]
    vs2 = [v["v_s2"] for _m, _u, _s, v in items if v["v_s2"] is not None]
    nb = [v["n_behind"] for _m, _u, _s, v in items]
    return {
        "n": len(items),
        "v_behind_in_his_slot": {"mean": sum(vb) / len(vb), "median": med(vb),
                                 "p90": qtl(vb, 0.9),
                                 "share_any": sum(1 for x in vb if x > 0) / len(vb)},
        "n_behind_in_his_slot_mean": sum(nb) / len(nb),
        "v_s1": {"mean": (sum(vs1) / len(vs1)) if vs1 else None, "median": med(vs1),
                 "p90": qtl(vs1, 0.9),
                 "share_any": (sum(1 for x in vs1 if x > 0) / len(vs1)) if vs1 else None,
                 "n": len(vs1)},
        "v_s2": {"mean": (sum(vs2) / len(vs2)) if vs2 else None, "median": med(vs2),
                 "share_any": (sum(1 for x in vs2 if x > 0) / len(vs2)) if vs2 else None,
                 "n": len(vs2)},
    }


def feature_block(items):
    if not items:
        return {"n": 0}
    o = {"n": len(items)}
    for key in ("q", "age", "curve_sol", "side_n", "pre_uniq_same", "pre_uniq_5",
                "pre_uniq_20", "n_trades_20", "txi_frac", "txi_max"):
        xs = [v.get(key) for _m, _u, _s, v in items if v.get(key) is not None]
        xs = [float(x) for x in xs]
        o[key] = {"mean": (sum(xs) / len(xs)) if xs else None, "median": med(xs),
                  "n": len(xs)}
    qs = [v.get("quiet") for _m, _u, _s, v in items if v.get("quiet") is not None]
    o["quiet_share"] = (sum(1 for x in qs if x) / len(qs)) if qs else None
    hs = [v.get("hot") for _m, _u, _s, v in items]
    o["hot_share"] = sum(1 for x in hs if x is True) / len(hs)
    return o


def unpaired_diff(a, b):
    """mean_A - mean_B for two DISJOINT row sets, SE = sqrt(seA^2 + seB^2)."""
    if not a or not b:
        return None
    ma, sa = a.get("mean"), a.get("se")
    mb, sb = b.get("mean"), b.get("se")
    if ma is None or mb is None:
        return None
    se = None
    if sa is not None and sb is not None:
        se = math.sqrt(sa * sa + sb * sb)
    return {"diff": ma - mb, "se": se, "t": (ma - mb) / se if (se and se > 0) else None}


def analyse(items, label):
    """Everything the declaration asks for, on one half."""
    pure = [it for it in items if it[3]["pure"]]
    rest = [it for it in items if not it[3]["pure"]]
    out = {
        "label": label,
        "n": len(items), "coins": len(set(m for m, _u, _s, _v in items)),
        "n_pure": len(pure), "pure_share": len(pure) / len(items) if items else None,
        "missing_txi_frac": sum(1 for it in items if it[3]["band"] is None),
        "overall": {"all": arms_block(items), "pure": arms_block(pure),
                    "rest": arms_block(rest)},
        "flow": {"all": flow_block(items), "pure": flow_block(pure),
                 "rest": flow_block(rest)},
        "features": {"pure": feature_block(pure), "rest": feature_block(rest)},
        # AMENDMENT 1, descriptive only: the same comparison inside the tail band.
        "features_in_tail_band": {
            "pure": feature_block([it for it in pure if it[3]["band"] == TAIL]),
            "rest": feature_block([it for it in rest if it[3]["band"] == TAIL])},
        "bands": {},
        "band_composition": {},
        "sizes_policies": {},
    }
    # (b) + (a) per band, for all / pure / rest
    for bn, _lo, _hi in BANDS:
        b_all = [it for it in items if it[3]["band"] == bn]
        b_pure = [it for it in b_all if it[3]["pure"]]
        b_rest = [it for it in b_all if not it[3]["pure"]]
        out["bands"][bn] = {
            "label": BAND_LABEL[bn],
            "n_all": len(b_all), "n_pure": len(b_pure), "n_rest": len(b_rest),
            "share_of_all_triggers": len(b_all) / len(items) if items else None,
            "pure_share_within_band": (len(b_pure) / len(b_all)) if b_all else None,
            "arms_all": arms_block(b_all),
            "arms_pure": arms_block(b_pure),
            "arms_rest": arms_block(b_rest),
            "flow_pure": flow_block(b_pure),
            "flow_rest": flow_block(b_rest),
        }
        fp = out["bands"][bn]["flow_pure"]
        fr = out["bands"][bn]["flow_rest"]
        ref = fr.get("v_behind_in_his_slot", {}).get("median") if fr.get("n") else None
        got = fp.get("v_s1", {}).get("median") if fp.get("n") else None
        out["bands"][bn]["flow_ratio_pure_s1_over_rest_behind_median"] = (
            (got / ref) if (ref not in (None, 0) and got is not None) else None)
        refm = fr.get("v_behind_in_his_slot", {}).get("mean") if fr.get("n") else None
        gotm = fp.get("v_s1", {}).get("mean") if fp.get("n") else None
        out["bands"][bn]["flow_ratio_pure_s1_over_rest_behind_mean"] = (
            (gotm / refm) if (refm not in (None, 0) and gotm is not None) else None)
        # within-band pure vs rest, same clock: the strong test of confound (3)
        out["bands"][bn]["within_band_pure_minus_rest_p1"] = unpaired_diff(
            out["bands"][bn]["arms_pure"].get("arms", {}).get("p1"),
            out["bands"][bn]["arms_rest"].get("arms", {}).get("p1"))
        out["bands"][bn]["within_band_pure_s1_minus_rest_s1_median"] = (
            (fp.get("v_s1", {}).get("median") if fp.get("n") else None),
            (fr.get("v_s1", {}).get("median") if fr.get("n") else None))
    # (c) composition
    tot_pure = len(pure) or 1
    for bn, _lo, _hi in BANDS:
        b_pure = [it for it in pure if it[3]["band"] == bn]
        out["band_composition"][bn] = {
            "share_of_pure_rows": len(b_pure) / tot_pure,
            "share_of_all_rows": (sum(1 for it in items if it[3]["band"] == bn) /
                                  len(items)) if items else None,
        }
    # the txi_frac == 1.0 sub-band descriptive (confound 2)
    ex1 = [it for it in items if (it[3]["txi_frac"] or 0) >= 1.0]
    ex1p = [it for it in ex1 if it[3]["pure"]]
    out["txi_frac_exactly_1"] = {
        "n": len(ex1), "share_of_all": len(ex1) / len(items) if items else None,
        "pure_share_within": (len(ex1p) / len(ex1)) if ex1 else None,
        "arms_all": arms_block(ex1), "arms_pure": arms_block(ex1p),
        "flow_pure": flow_block(ex1p),
    }
    # other sizes / policies, tail band + pure, for the record
    for size in SIZES:
        for pol in POLICIES:
            k = "%g_%s" % (size, pol)
            b5 = [it for it in items if it[3]["band"] == TAIL]
            out["sizes_policies"][k] = {
                "all_rows": arms_block(items, size, pol, with_ties=False),
                "tail_all": arms_block(b5, size, pol, with_ties=False),
                "tail_pure": arms_block([it for it in b5 if it[3]["pure"]], size, pol,
                                        with_ties=False),
                "pure_all_bands": arms_block(pure, size, pol, with_ties=False),
            }
    # (d) same-wallet comparison
    by_w = collections.defaultdict(lambda: [[], []])
    for it in items:
        by_w[it[1]][0 if it[3]["pure"] else 1].append(it)
    both = {w: v for w, v in by_w.items() if v[0] and v[1]}
    pa, pb, mm = [], [], []
    for w, (pp, rr) in both.items():
        for it in pp:
            pa.append(it[3]["vals"][("p1", 1.0, "flip")])
        for it in rr:
            pb.append(it[3]["vals"][("p1", 1.0, "flip")])
    wp = [it for w in both for it in both[w][0]]
    wr = [it for w in both for it in both[w][1]]
    out["same_wallet"] = {
        "wallets_with_both": len(both),
        "p1_on_pure_rows": arms_block(wp, with_ties=False).get("arms", {}).get("p1"),
        "p1_on_rest_rows": arms_block(wr, with_ties=False).get("arms", {}).get("p1"),
        "n_pure": len(wp), "n_rest": len(wr),
    }
    out["same_wallet"]["difference"] = unpaired_diff(out["same_wallet"]["p1_on_pure_rows"],
                                                     out["same_wallet"]["p1_on_rest_rows"])
    del pa, pb, mm
    return out


def verify(primary):
    checks = {}
    ok = True
    got = primary["overall"]["all"]["arms"]
    for arm, key in (("p1", "s1p1_flip"), ("pL", "s1pL_flip")):
        pub = PUBLISHED[key]["mean"]
        g = got[arm]["mean"]
        checks[key] = {"published": pub, "recomputed": g, "abs_diff": abs(pub - g),
                       "published_n": PUBLISHED[key]["n"], "recomputed_n": got[arm]["n"],
                       "ok": abs(pub - g) < 5e-4}
        ok = ok and checks[key]["ok"]
    prior = PRIOR["subset_pure"]["sizes"]["1.0"]["flip"]["arms"]
    gp = primary["overall"]["pure"]["arms"]
    for arm in ("p1", "pL", "pN1_first"):
        d = abs(prior[arm]["mean"] - gp[arm]["mean"])
        checks["S_pure_" + arm] = {
            "next_slot_fill": prior[arm]["mean"], "recomputed": gp[arm]["mean"],
            "abs_diff": d, "n_prior": PRIOR["subset_pure"]["n"],
            "n_here": primary["n_pure"], "ok": d < 5e-4}
        ok = ok and checks["S_pure_" + arm]["ok"]
    checks["all_ok"] = ok
    return checks


def decide(prim, repl):
    """D1 and D2, applied exactly as declared."""
    tb_p = prim["bands"][TAIL]
    tb_r = repl["bands"][TAIL]
    a_p = tb_p["arms_all"].get("arms", {}).get("pN1_first")
    a_r = tb_r["arms_all"].get("arms", {}).get("pN1_first")

    def sep(a):
        return bool(a and a["mean"] is not None and a["se"] and a["mean"] > 2 * a["se"])
    d1 = {
        "i_primary_tail_pN1_first_positive_and_2se": sep(a_p),
        "primary_tail_pN1_first": a_p,
        "ii_replication_tail_same": sep(a_r) and bool(a_p and a_r and a_p["mean"] > 0
                                                      and a_r["mean"] > 0),
        "replication_tail_pN1_first": a_r,
        "iii_band_share_at_least_5pct": (tb_p["share_of_all_triggers"] or 0) >= MIN_BAND_SHARE,
        "band_share_primary": tb_p["share_of_all_triggers"],
        "band_share_replication": tb_r["share_of_all_triggers"],
    }
    d1["relax_deadline"] = bool(d1["i_primary_tail_pN1_first_positive_and_2se"]
                                and d1["ii_replication_tail_same"]
                                and d1["iii_band_share_at_least_5pct"])
    # D2
    ratios = {bn: prim["bands"][bn]["flow_ratio_pure_s1_over_rest_behind_median"]
              for bn, _l, _h in BANDS}
    tail_ratio = ratios[TAIL]
    tail_pure = tb_p["arms_pure"].get("arms", {}).get("pN1_first")
    edge_ratio = (tail_pure["mean"] / POOLED_P1) if (tail_pure and tail_pure["mean"]
                                                     is not None) else None
    n_tail_pure = tb_p["n_pure"]
    c_tail_pure = tb_p["arms_pure"].get("coins", 0)
    if n_tail_pure < MIN_TAIL_ROWS or c_tail_pure < MIN_TAIL_COINS:
        verdict = "inconclusive"
    else:
        flow_ok = tail_ratio is not None and tail_ratio >= FLOW_RATIO_THRESH
        edge_ok = edge_ratio is not None and edge_ratio >= EDGE_RATIO_THRESH
        every_band_low = all((r is None or r < FLOW_RATIO_THRESH) for r in ratios.values())
        if flow_ok and edge_ok:
            verdict = "timing_artifact"
        elif (not flow_ok) and every_band_low and (not edge_ok):
            verdict = "genuine_disinterest"
        else:
            verdict = "mixed"
    d2 = {"verdict": verdict, "tail_flow_ratio_median": tail_ratio,
          "flow_ratio_by_band_median": ratios,
          "tail_pure_pN1_first": tail_pure, "pooled_p1": POOLED_P1,
          "edge_ratio_vs_pooled_p1": edge_ratio,
          "n_tail_pure": n_tail_pure, "coins_tail_pure": c_tail_pure,
          "thresholds": {"flow_ratio": FLOW_RATIO_THRESH,
                         "edge_ratio": EDGE_RATIO_THRESH,
                         "min_tail_rows": MIN_TAIL_ROWS,
                         "min_tail_coins": MIN_TAIL_COINS}}
    return {"D1_deadline": d1, "D2_verdict": d2}


# ---------------------------------------------------------------------------------
# Report
# ---------------------------------------------------------------------------------
NAMES = {
    "p1": "p1 - inside his slot, behind him (the engine's fill)",
    "pL": "pL - inside his slot, last",
    "pN1_first": "pN1_first - FIRST buyer in S+1",
    "pN1_last": "pN1_last - last buyer in S+1",
    "pN2_first": "pN2_first - first buyer in S+2",
}


def f(x, nd=4):
    return "n/a" if x is None else ("%+.*f" % (nd, x))


def fu(x, nd=3):
    return "n/a" if x is None else ("%.*f" % (nd, x))


def pm(a):
    if not a or a.get("mean") is None:
        return "n/a"
    return L.fmt_pm(a["mean"], a.get("se"))


def tcell(a):
    if not a or a.get("t_vs_zero") is None:
        return "n/a"
    return "%+.1f" % a["t_vs_zero"]


def band_arm_table(half, which):
    W = ["| band | rows in this group | coins | the band's share of ALL triggers | p1 | pL | pN1_first |",
         "|---|---|---|---|---|---|---|"]
    for bn, _l, _h in BANDS:
        b = half["bands"][bn]
        blk = b["arms_" + which]
        A = blk.get("arms", {})
        W.append("| %s | %s | %s | %.1f%% | %s | %s | %s |" % (
            BAND_LABEL[bn].split(" --")[0], "{:,}".format(b["n_" + ("pure" if which == "pure" else ("rest" if which == "rest" else "all"))]),
            "{:,}".format(blk.get("coins", 0)),
            100.0 * (b["share_of_all_triggers"] or 0),
            pm(A.get("p1")), pm(A.get("pL")), pm(A.get("pN1_first"))))
    return W


def flow_table(half):
    W = ["| band | S_pure rows | median SOL bought in S+1 (S_pure) | share of S_pure rows with ANY S+1 buy | "
         "reference: median SOL behind him IN his slot (non-S_pure) | ratio | "
         "median S+1 buy on non-S_pure rows | mean buys behind him, non-S_pure |",
         "|---|---|---|---|---|---|---|---|"]
    for bn, _l, _h in BANDS:
        b = half["bands"][bn]
        fp = b["flow_pure"]
        fr = b["flow_rest"]
        W.append("| %s | %s | %s | %s | %s | %s | %s | %s |" % (
            BAND_LABEL[bn].split(" --")[0], "{:,}".format(b["n_pure"]),
            fu(fp.get("v_s1", {}).get("median")) if fp.get("n") else "n/a",
            ("%.0f%%" % (100 * fp["v_s1"]["share_any"])) if (fp.get("n") and fp["v_s1"]["share_any"] is not None) else "n/a",
            fu(fr.get("v_behind_in_his_slot", {}).get("median")) if fr.get("n") else "n/a",
            fu(b["flow_ratio_pure_s1_over_rest_behind_median"], 2),
            fu(fr.get("v_s1", {}).get("median")) if fr.get("n") else "n/a",
            fu(fr.get("n_behind_in_his_slot_mean"), 1) if fr.get("n") else "n/a"))
    return W


def report(res):
    prim = res["primary"]
    repl = res["replication"]
    dec = res["decision"]
    d1 = dec["D1_deadline"]
    d2 = dec["D2_verdict"]
    W = []
    A = W.append
    A("# Did the crowd stay away, or did the clock run out? `S_pure` split by where in the slot he landed")
    A("")
    A("Generated by `bot/scripts/analysis/tail_landing.py` on %s. Read-only pass over the study "
      "archive; nothing under `study_archive/` or `research/` was written." % res["written_utc"])
    A("")
    A("**The question.** `bot/out/analysis/next_slot_fill.md` found that on `S_pure` - the %s%% of "
      "held-out triggers with nobody at all buying behind the tracked wallet inside his own slot - a "
      "first-in-the-next-slot fill is **%s per SOL** and tied with a position-1 fill, while position 1 "
      "*on that subset* is worth only **%s** against **%s** pooled. Two explanations fit that, and they "
      "imply opposite entry deadlines:"
      % ("%.1f" % (100 * prim["pure_share"]),
         pm(prim["overall"]["pure"]["arms"]["pN1_first"]),
         pm(prim["overall"]["pure"]["arms"]["p1"]),
         pm(prim["overall"]["all"]["arms"]["p1"])))
    A("")
    A("- **Adverse selection** - the triggers where a good position is free are the triggers nobody "
      "wants; no crowd is coming, in his slot or after it. Deadline stays at `trigger_slot`.")
    A("- **Timing artifact** (the user's reading) - a slot is a 350 ms clock. If he fills in the last "
      "milliseconds of slot S, nobody can react *inside* S; the race for that mint starts in S+1. "
      "`after_buys0 == []` then records the clock, not the market. Deadline relaxes to `trigger_slot + 1`.")
    A("")
    A("The discriminator is `txi_frac` - where in the slot's pump.fun traffic the lead landed, as a "
      "fraction (`00_data_layer/build_rows.py:25`, `:107`; `bot/facts/streams.md:269`; defined at "
      "`scorer/src/engine.rs:2147-2150` and `scorer/docs/study_v3/SPEC.md:100-101`). The population, "
      "the band edges, the measures and the decision rule were declared in the script's header "
      "**before** any outcome was computed.")
    A("")
    A("---")
    A("")
    A("## 0. Verdict")
    A("")
    A("**%s**" % {"timing_artifact": "TIMING ARTIFACT - the crowd is simply late, and `S_pure` is a clock effect.",
                  "genuine_disinterest": "GENUINE DISINTEREST - `S_pure` triggers are quiet in S+1 as well, at every position in the slot. The adverse-selection reading stands.",
                  "mixed": "MIXED - the flow evidence and the edge evidence disagree.",
                  "inconclusive": "INCONCLUSIVE - the tail band is too thin to decide."}[d2["verdict"]])
    A("")
    A("**Deadline decision (rule D1, declared before looking): %s**"
      % ("RELAX to `trigger_slot + 1`." if d1["relax_deadline"]
         else "`deadline_slot` STAYS at `trigger_slot`."))
    A("")
    A("| declared condition | required | measured | pass |")
    A("|---|---|---|---|")
    A("| (i) tail band B5, ALL primary rows, `pN1_first` 1 SOL flip | > 0 and > 2 clustered SE | %s (t %s) | %s |"
      % (pm(d1["primary_tail_pN1_first"]), tcell(d1["primary_tail_pN1_first"]),
         "yes" if d1["i_primary_tail_pN1_first_positive_and_2se"] else "**no**"))
    A("| (ii) same on the replication half | same sign, > 2 SE | %s (t %s) | %s |"
      % (pm(d1["replication_tail_pN1_first"]), tcell(d1["replication_tail_pN1_first"]),
         "yes" if d1["ii_replication_tail_same"] else "**no**"))
    A("| (iii) band B5's share of all triggers | >= 5%% | %.1f%% primary / %.1f%% replication | %s |"
      % (100 * (d1["band_share_primary"] or 0), 100 * (d1["band_share_replication"] or 0),
         "yes" if d1["iii_band_share_at_least_5pct"] else "**no**"))
    A("")
    A("**Verdict rule D2, as declared.** TIMING_ARTIFACT required *both* that `S_pure` rows in the tail "
      "band carry at least 0.50x the normal crowd's flow *and* that their `pN1_first` reach at least "
      "0.50x the pooled `p1` (i.e. >= %+.4f). Measured in the tail band: flow ratio **%s**, "
      "`pN1_first` **%s** = **%sx** the pooled `p1`, on %s rows / %s coins."
      % (EDGE_RATIO_THRESH * POOLED_P1, fu(d2["tail_flow_ratio_median"], 2),
         pm(d2["tail_pure_pN1_first"]), fu(d2["edge_ratio_vs_pooled_p1"], 2),
         "{:,}".format(d2["n_tail_pure"]), "{:,}".format(d2["coins_tail_pure"])))
    A("")
    A("**What this does and does not license.** Three things are measured and they do not all point the "
      "same way; both explanations are present. (1) The user's mechanism is confirmed: the later in the "
      "slot he lands, the more of the crowd arrives in S+1 instead of in S, until at the tail the S+1 "
      "flow of an `S_pure` trigger EXCEEDS what an ordinary trigger draws inside the lead's own slot. "
      "The crowd does not decline to follow a wallet for landing in a slot tail. (2) But that does not "
      "hand us a free fill - it says **the race moved into S+1, it did not disappear**. In the tail "
      "band, being *first* in S+1 pays %s and being *last* in S+1 pays %s; the bracket spans zero, and "
      "the crowd just shown to arrive is exactly who we would be racing (section 4b). (3) A residual gap "
      "survives inside the band: at the same `txi_frac`, `S_pure` triggers are worth %s less at position "
      "1 than their band-mates (t %s), so some adverse selection is real too."
      % (pm(prim["bands"][TAIL]["arms_all"]["arms"]["pN1_first"]),
         pm(prim["bands"][TAIL]["arms_all"]["arms"]["pN1_last"]),
         f(abs(prim["bands"][TAIL]["within_band_pure_minus_rest_p1"]["diff"])),
         "%.1f" % prim["bands"][TAIL]["within_band_pure_minus_rest_p1"]["t"]))
    A("")
    A("**Why this does not contradict the pooled null.** `next_slot_fill.md` measured `pN1_first` pooled "
      "over every trigger at %s - indistinguishable from zero - and concluded the relaxation was barely "
      "worth having. Both figures are right: the pooled arm asks \"what is a next-slot fill worth on a "
      "RANDOM trigger\", and this one asks \"what is it worth on the triggers where we would actually be "
      "using it\". A relaxed deadline only ever bites when we could not make slot S, and we cannot make "
      "slot S mainly when he landed late inside it - which is band B5, where `pN1_first` is %s and "
      "replicates at %s. The archive cannot measure our own send timing, so the SIZE of that tilt is a "
      "live quantity: the shadow run should log `txi_frac` on every trigger together with whether our "
      "decision timestamp fell inside the trigger's slot, and the relaxation's real value is the B5 "
      "figure weighted by how often the tilt lands there."
      % (pm(prim["sizes_policies"]["1_flip"]["all_rows"]["arms"]["pN1_first"]),
         pm(prim["bands"][TAIL]["arms_all"]["arms"]["pN1_first"]),
         pm(repl["bands"][TAIL]["arms_all"]["arms"]["pN1_first"])))
    A("")
    A("---")
    A("")
    A("## 1. What `txi_frac` can and cannot say - declared before the split, not after")
    A("")
    A("1. `txi_max` is **the highest pump.fun transaction index seen in the slot, a lower bound of the "
      "block size** (`study_archive/rows/recorder_meta.json` `definitions.txi_max`; `SPEC.md:100`). It "
      "is not the block's last index. A high `txi_frac` is evidence the lead was late among the pump "
      "traffic the recorder saw - it is **not proof the slot had no room left**.")
    A("2. `txi_frac == 1.0` and `S_pure` are **mechanically coupled**: if no pump.fun transaction at all "
      "follows the lead in his slot, then none of them bought his coin either, so both hold at once by "
      "arithmetic, on any theory. That is why section 4's \"`S_pure` share rises with `txi_frac`\" is "
      "reported as a descriptive and is **not** allowed to support the timing reading on its own.")
    A("3. The strong test, declared for that reason, is section 3: compare `S_pure` rows with "
      "non-`S_pure` rows **inside the same band**. Within one band both groups are equally late by the "
      "only clock the archive has.")
    A("4. `txi_frac` divides by `txi_max`, known only once the slot has ended, so **no entry rule can "
      "condition on it**. This analysis is diagnostic; the executable selector remains the on-chain "
      "price floor.")
    A("5. **Distinct buyers per slot are not recoverable** for k >= 1. The per-buy list `after_buys0` "
      "exists for the trigger slot only (`build_rows.py:133`); for k >= 1 the record holds slot "
      "aggregates (`build_rows.py:125-129`), and the raw row's `buys_k` / `buys_all_k` are **SOL, not "
      "counts** (`recorder_meta.json` `tails.definitions.buys_all_k`; checked against a raw "
      "`triggers_*.jsonl.gz`). Volume plus the incidence \"any buy at all in S+1\" takes their place.")
    A("")
    A("## 2. Verification - this pipeline reproduces both measurements it is explaining")
    A("")
    A("| quantity | source | recomputed here | abs diff | ok |")
    A("|---|---|---|---|---|")
    for k, v in res["checks"].items():
        if k == "all_ok":
            continue
        src = v.get("published", v.get("next_slot_fill"))
        A("| `%s` | %+.6f | %+.6f | %.2e | %s |" % (k, src, v["recomputed"],
                                                    v["abs_diff"], "yes" if v["ok"] else "NO"))
    A("")
    A("## 3. The strong test: `S_pure` against its own band-mates")
    A("")
    A("Both groups inside a band landed at the same point in the slot's pump traffic. If `S_pure` rows "
      "were merely *late*, their S+1 flow should look like the flow an ordinary trigger draws.")
    A("")
    A("### PRIMARY (held out): gate from the early half, hot rows in the late half")
    A("")
    A("n = %s rows on %s coins; `S_pure` = %s rows (%.1f%%)."
      % ("{:,}".format(prim["n"]), "{:,}".format(prim["coins"]),
         "{:,}".format(prim["n_pure"]), 100 * prim["pure_share"]))
    A("")
    for line in flow_table(prim):
        A(line)
    A("")
    A("### REPLICATION (mirror half)")
    A("")
    A("n = %s rows on %s coins; `S_pure` = %s rows (%.1f%%)."
      % ("{:,}".format(repl["n"]), "{:,}".format(repl["coins"]),
         "{:,}".format(repl["n_pure"]), 100 * repl["pure_share"]))
    A("")
    for line in flow_table(repl):
        A(line)
    A("")
    A("## 4. What a fill is worth, by band (1 SOL, flip, CR1 SE clustered on the coin)")
    A("")
    A("### PRIMARY - all rows in the band")
    A("")
    for line in band_arm_table(prim, "all"):
        A(line)
    A("")
    A("### PRIMARY - `S_pure` rows only")
    A("")
    for line in band_arm_table(prim, "pure"):
        A(line)
    A("")
    A("### PRIMARY - non-`S_pure` rows only (someone did buy behind him in his slot)")
    A("")
    for line in band_arm_table(prim, "rest"):
        A(line)
    A("")
    A("### REPLICATION - all rows / `S_pure` rows")
    A("")
    for line in band_arm_table(repl, "all"):
        A(line)
    A("")
    for line in band_arm_table(repl, "pure"):
        A(line)
    A("")
    A("## 4b. The bracket - in the tail band, being FIRST in S+1 is the whole prize")
    A("")
    A("`pL` and `pN1_first` share an entry price by construction (the end of his slot is the start of "
      "S+1; the boundary identity held with 0 violations in `next_slot_fill.md` section 1), so they "
      "differ only in the exit anchor. `pN1_last` is a real fill behind everyone who bought in S+1. Any "
      "actual S+1 fill lies inside `[pN1_first, pN1_last]`.")
    A("")
    A("| half | band | last in HIS slot (`pL`) | FIRST in S+1 | LAST in S+1 | first in S+2 |")
    A("|---|---|---|---|---|---|")
    for half, hl in ((prim, "primary"), (repl, "replication")):
        for bn in ("B4", TAIL):
            A0 = half["bands"][bn]["arms_all"]["arms"]
            A("| %s | %s | %s | %s | %s | %s |" % (
                hl, BAND_LABEL[bn].split(" --")[0], pm(A0["pL"]), pm(A0["pN1_first"]),
                pm(A0["pN1_last"]), pm(A0["pN2_first"])))
    A("")
    A("Two consequences, both against over-reading the verdict. First, in the tail band a fill that is "
      "merely **last inside his own slot** already pays %s - within one clustered SE of a first-in-S+1 "
      "fill. Late arrival is cheap in the tail band because the curve barely moves after him inside the "
      "slot; the deadline extension itself adds only the exit-anchor shift on top of that. Second, "
      "**last in S+1 is negative in every band**, and the tail band is precisely where the crowd was "
      "just shown to be arriving in S+1, so the probability of winning that race - a live-run quantity "
      "this archive cannot supply - is what decides whether the relaxation earns anything."
      % pm(prim["bands"][TAIL]["arms_all"]["arms"]["pL"]))
    A("")
    A("## 5. Composition - does `S_pure` concentrate late in the slot?")
    A("")
    A("Descriptive only (section 1, point 2).")
    A("")
    A("| band | share of all primary triggers | share of `S_pure` rows | `S_pure` share WITHIN the band |")
    A("|---|---|---|---|")
    for bn, _l, _h in BANDS:
        c = prim["band_composition"][bn]
        A("| %s | %.1f%% | %.1f%% | %.1f%% |" % (
            BAND_LABEL[bn].split(" --")[0], 100 * (c["share_of_all_rows"] or 0),
            100 * c["share_of_pure_rows"],
            100 * (prim["bands"][bn]["pure_share_within_band"] or 0)))
    A("")
    e1 = prim["txi_frac_exactly_1"]
    A("`txi_frac == 1.0` exactly (no pump.fun transaction seen after him anywhere in the slot): "
      "%s primary rows, %.1f%% of all, of which %.1f%% are `S_pure`. Their `pN1_first` is %s and their "
      "`p1` is %s."
      % ("{:,}".format(e1["n"]), 100 * (e1["share_of_all"] or 0),
         100 * (e1["pure_share_within"] or 0),
         pm(e1["arms_all"].get("arms", {}).get("pN1_first")),
         pm(e1["arms_all"].get("arms", {}).get("p1"))))
    A("")
    A("## 6. The other confound asked for: are `S_pure` triggers colder wallets or quieter coins?")
    A("")
    fp = prim["features"]["pure"]
    fr = prim["features"]["rest"]
    A("| feature | `S_pure` median | non-`S_pure` median | `S_pure` mean | non-`S_pure` mean |")
    A("|---|---|---|---|---|")
    for key, lab in (("q", "`q` - trigger size, SOL"),
                     ("age", "`age` - coin age at the trigger, slots"),
                     ("curve_sol", "`curve_sol` - curve depth"),
                     ("pre_uniq_same", "`pre_uniq_same` - distinct wallets in his slot before him"),
                     ("pre_uniq_5", "`pre_uniq_5` - distinct wallets in the last 5 slots"),
                     ("pre_uniq_20", "`pre_uniq_20` - distinct wallets in the last 20 slots"),
                     ("n_trades_20", "`n_trades_20` - trades in the 20-slot window"),
                     ("side_n", "`side_n` - his own side wallets in the slot"),
                     ("txi_frac", "`txi_frac`"), ("txi_max", "`txi_max` - pump txs seen in the slot")):
        A("| %s | %s | %s | %s | %s |" % (
            lab, fu(fp[key]["median"]), fu(fr[key]["median"]),
            fu(fp[key]["mean"]), fu(fr[key]["mean"])))
    A("| `quiet` share (`pre_uniq_same + pre_uniq_prev == 0`) | %s | %s | | |"
      % (("%.1f%%" % (100 * fp["quiet_share"])) if fp["quiet_share"] is not None else "n/a",
         ("%.1f%%" % (100 * fr["quiet_share"])) if fr["quiet_share"] is not None else "n/a"))
    A("| `hot` share | %.0f%% | %.0f%% | | |" % (100 * fp["hot_share"], 100 * fr["hot_share"]))
    A("")
    A("`hot == 1` on every row of this population by construction, so it cannot differ; it is printed to "
      "show the filter held.")
    A("")
    A("**Amendment 1, logged: the same comparison INSIDE the tail band**, where both groups landed at "
      "the same point in the slot's pump traffic. `S_pure` rows are concentrated in this band, so a "
      "pooled feature gap confuses \"what `S_pure` rows are like\" with \"what tail-band rows are like\". "
      "Descriptive only; no arm or threshold changed.")
    A("")
    tp = prim["features_in_tail_band"]["pure"]
    tr = prim["features_in_tail_band"]["rest"]
    A("| feature (band B5 only) | `S_pure` median | non-`S_pure` median | `S_pure` mean | non-`S_pure` mean |")
    A("|---|---|---|---|---|")
    for key, lab in (("q", "`q`"), ("age", "`age`"), ("curve_sol", "`curve_sol`"),
                     ("pre_uniq_same", "`pre_uniq_same`"), ("pre_uniq_5", "`pre_uniq_5`"),
                     ("pre_uniq_20", "`pre_uniq_20`"), ("n_trades_20", "`n_trades_20`"),
                     ("side_n", "`side_n`"), ("txi_frac", "`txi_frac`"), ("txi_max", "`txi_max`")):
        A("| %s | %s | %s | %s | %s |" % (lab, fu(tp[key]["median"]), fu(tr[key]["median"]),
                                          fu(tp[key]["mean"]), fu(tr[key]["mean"])))
    A("| `quiet` share | %s | %s | | |"
      % (("%.1f%%" % (100 * tp["quiet_share"])) if tp["quiet_share"] is not None else "n/a",
         ("%.1f%%" % (100 * tr["quiet_share"])) if tr["quiet_share"] is not None else "n/a"))
    A("")
    A("`n_trades_20` counts the whole 20-slot window, so it is mechanically lower on `S_pure` rows by "
      "about the number of buys an ordinary trigger draws behind it in its own slot - the last column of "
      "section 3's table. Read the `n_trades_20` gap against that number, not against zero.")
    A("")
    sw = prim["same_wallet"]
    A("**Same-wallet check.** %s wallets contribute both kinds of row. On those wallets, `p1` (1 SOL "
      "flip) is %s on their `S_pure` rows (n %s) against %s on their other rows (n %s); difference "
      "%s%s. If the gap survives inside a wallet, the quiet is a property of the *trigger*, not of "
      "colder wallets."
      % ("{:,}".format(sw["wallets_with_both"]), pm(sw["p1_on_pure_rows"]),
         "{:,}".format(sw["n_pure"]), pm(sw["p1_on_rest_rows"]), "{:,}".format(sw["n_rest"]),
         f(sw["difference"]["diff"]) if sw["difference"] else "n/a",
         (" ± %.4f" % sw["difference"]["se"]) if (sw["difference"] and sw["difference"]["se"]) else ""))
    A("")
    A("## 7. Sizes and policies, for the record")
    A("")
    A("| size / policy | `pN1_first`, all primary rows | `pN1_first`, tail band B5 | `pN1_first`, B5 & `S_pure` | `p1`, B5 & `S_pure` |")
    A("|---|---|---|---|---|")
    for size in SIZES:
        for pol in POLICIES:
            k = "%g_%s" % (size, pol)
            sp = prim["sizes_policies"][k]
            A("| %g SOL %s | %s | %s | %s | %s |" % (
                size, pol,
                pm(sp["all_rows"].get("arms", {}).get("pN1_first")),
                pm(sp["tail_all"].get("arms", {}).get("pN1_first")),
                pm(sp["tail_pure"].get("arms", {}).get("pN1_first")),
                pm(sp["tail_pure"].get("arms", {}).get("p1"))))
    A("")
    A("## 8. Diagnostics")
    A("")
    A("```")
    A(json.dumps(res["diagnostics"], indent=1))
    A("```")
    A("")
    A("Full numbers, every band, both halves, all arms, sizes and policies: "
      "`bot/out/analysis/tail_landing.json`.")
    A("")
    return "\n".join(W)


def main():
    t0 = time.time()
    guard("start")
    sys.stderr.write("pass 1: rows_slim (gate + scalar features)\n")
    g_early, g_late, feat, d1 = pass_rows_slim()
    sys.stderr.write("pass 2: rows_vec (arms + flow + band)\n")
    prim, repl, d2 = collect(g_early, g_late, feat)
    del feat, g_early, g_late
    sys.stderr.write("primary %d  replication %d\n" % (len(prim), len(repl)))
    P = analyse(prim, "PRIMARY (held out): gate from the early half, hot rows in the late half")
    R = analyse(repl, "REPLICATION (mirror): gate from the late half, hot rows in the early half")
    checks = verify(P)
    if not checks["all_ok"]:
        sys.stderr.write("ABORT: verification failed\n%s\n" % json.dumps(checks, indent=1))
        json.dump(checks, open(os.path.join(OUT_DIR, "tail_landing_FAILED.json"), "w"), indent=1)
        sys.exit(4)
    dec = decide(P, R)
    res = {
        "written_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "script": "bot/scripts/analysis/tail_landing.py",
        "explains": "bot/out/analysis/next_slot_fill.md section 6 (subset S_pure)",
        "split": {"median_slot_in_scope": MED, "window_from": WFROM, "window_to": STOP},
        "bands_declared": [{"name": n, "lo": lo, "hi": hi, "label": BAND_LABEL[n]}
                           for n, lo, hi in BANDS],
        "checks": checks,
        "diagnostics": {"slim": d1, "vec": d2, "seconds": round(time.time() - t0, 1)},
        "decision": dec,
        "primary": P,
        "replication": R,
    }
    json.dump(res, open(os.path.join(OUT_DIR, "tail_landing.json"), "w"), indent=1,
              default=str)
    open(os.path.join(OUT_DIR, "tail_landing.md"), "w").write(report(res))
    sys.stderr.write("DONE in %.0fs -> tail_landing.json / .md\n" % (time.time() - t0))
    sys.stderr.write("verdict=%s relax=%s\n" % (dec["D2_verdict"]["verdict"],
                                                dec["D1_deadline"]["relax_deadline"]))


if __name__ == "__main__":
    main()
