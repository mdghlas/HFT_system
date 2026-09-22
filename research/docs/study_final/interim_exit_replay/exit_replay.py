#!/usr/bin/env python3
"""exit_replay.py (v2) - replay the target wallet's exit schedules (base) and the same schedules
with his momentum-hold skip rule on top, on follow-list wallets' (lane W) and follow-list
creators' (lane C) triggers, over the 91-slot series a row (k = 0..20) + its tail (k = 21..90).

EXPLORATORY (PRE_REGISTRATION.md section 8.1 / 6.1, TAILS_ANALYSIS_PLAN.md section 1a). It may not
change the live engine.

v2 changes against the bounded-test build (each one a reviewed finding, see RESULT.md):
  * completion: NO gate. A sale at or after `complete_slot` is priced on the tail's frozen final
    reserves, exactly as the reference simulators do (curve.rs:1644-1663 Position::live/sell refuse
    a sale only when the pool cannot hold the position; tail.rs:326-330 holds vs/vt at the final
    state). The strict convention (tokens stranded at completion) is carried as a secondary figure
    per cell (`*_strict`) with the count of trades it touches (`postc`).
  * the dump-or-hold checkpoint is DECIDED at its slot and never deferred; only the resulting 100%
    sale passes through the overlay, so the overlay can only delay (exit_engine.rs:1474 invariant).
    A passed checkpoint is not a landed chunk: it anchors nothing and resets no flow window.
  * a `flow_window` axis: `since` (cumulative since the previous landed chunk, the target's form,
    exit_engine.rs FlowWindow::SinceLastChunk) and `slot` (the slot being decided,
    FlowWindow::Slot, the engine's pre-registered form and the literal "until the buying fades").
  * the price test is the exact integer form 10*vs_k*vt_ref >= 11*vs_ref*vt_k of
    price_end_k >= 1.10 * price_end_ref (price_end_k is vs/vt by definition, curve.rs:259-265,
    curve.rs:1432, tail.rs:242).
  * standard errors are one-way on mint, one-way on wallet/creator, and two-way (mint + wallet -
    their intersection); the two-way SE drives every flag and tie set.
  * a third universe `deployed_2h`: the deployed list scored on second-half rows only, the
    like-for-like comparison for the split universe.
  * blueprint half-slot p50 offsets are rounded half up everywhere (15.5 -> 16, 18.5 -> 19,
    28.5 -> 29, 41.5 -> 42); the 20x5 final then agrees with the blueprint timeout block's 42.
  * refcheck also reproduces the row's stored multi-sale `ladder` policy (study_v3.py:500-552)
    through this script's live()/do_sell(), so the carried position is gated too.
  * `conf` is carried as a tier; tie sets name no leader; sd and share-positive are printed.

Streaming contract (3.7 GB box, ~1.2 GB free, swap full, a live scorer holding ~712 MB):
  * one file open at a time, one line in memory at a time; no file is ever slurped;
  * only small aggregates are retained: per-cell accumulators (flat array.array('d')), the
    follow-list / registry address maps, and - during the measure pass - the compact
    universe rows still waiting for their tail (bounded by --max-pending, ~1.5 KB each);
  * the clustered SEs need per-cluster sums; mint (and mint x wallet) partials are folded as
    soon as every universe row of the mint has been seen (the scan counts them); wallet partials
    live until the end (one 41 KB array per (universe, lane, wallet, position));
  * MemAvailable is re-read every MEM_CHECK_EVERY lines and the run aborts below MEM_FLOOR_KB;
  * cells are written as raw doubles to measure.bin (indexed from measure.json), so neither the
    measure nor the report phase holds a JSON copy of ~10 M numbers.

Phases (never two data passes at once): refcheck, scan, measure, report.
"""
from __future__ import annotations

import argparse
import array
import collections
import glob
import gzip
import hashlib
import json
import math
import os
import re
import sys
import time

# ---------------------------------------------------------------- paths (out/ is READ-ONLY)
ROWS_DIR = "/home/mdghlas/pump_scorer/out/rows"
FOLLOW_PATH = "/home/mdghlas/pump_scorer/out/follow_list.json"
REG_PATH = "/home/mdghlas/pump_scorer/out/registry.json"
ARCH_PATH = "/home/mdghlas/pump_scorer/out/registry_archive.jsonl"
OUTDIR = os.path.dirname(os.path.abspath(__file__))

# ---------------------------------------------------------------- safety
MEM_FLOOR_KB = 400 * 1024
MEM_CHECK_EVERY = 2000
MAX_PENDING_DEFAULT = 60_000          # compact universe rows waiting for a tail (~1.5 KB each)
MAX_PARTIALS = 1_500                  # open multi-row mint partials (up to ~330 KB each)

# ---------------------------------------------------------------- reference constants
# study_v3.py:33-39 and curve.rs:85-118: fee per side, tips, base fee.
FEE = 0.0125
LAM = 1e9
TIP_BUY = 0.0011
TIP_SELL = 0.001
BASE = 0.000005
H_ROW = 20                            # the row's horizon (study_v3.py:40 H = 20)
K0, K1 = 21, 90                       # the tail's offsets (recorder_meta.json tails.k0/k1)
NK = K1 + 1                           # 91 slots, 0..90
CLAMP_K = K1
HALF_LAM = 500_000_000                # curve.rs:139 FLOWX_LEAD_SELL_LAMPORTS, the protect threshold
SIZES = (1.0, 2.0, 3.0)
POSITIONS = ("1", "2")
SKIP_NUM, SKIP_DEN = 11, 10           # blueprint exit_engine.momentum_hold_skip_rule: ~1.1x
DUMP_PX = 1.14                        # task spec; blueprint T5_6 rule range 1.13-1.15 (curve.rs:146 uses 1.13)
DUMP_F5_LAM = 2 * 1_000_000_000       # curve.rs:151 LADDER_T5_F5_LAMPORTS (blueprint range 1.9-2.6 SOL)
GAP_SLOTS = (446850342, 446867724)    # hibernation, DAY5_EXECUTION_PLAN.md A.6
MIN_DISC = 30                         # a cell under this many discordant trades is provisional
UNIVERSES = ("deployed", "deployed_2h", "split")

# ---------------------------------------------------------------- the base families
# Fixed schedules: the blueprint's p50 offsets (exit_engine.exit_classes.*.offsets_p50,
# schedule_after_quick_chunk, timeout.final_chunk_p50_p90_max), half slots rounded HALF UP,
# chunks chained from the previous LANDED chunk (exit_engine.tick_schedule.rule). Percentages
# are of the ORIGINAL position: unit = R // 100, chunk = unit x P (exit_engine.chunk_arithmetic);
# the last chunk sells everything left (keep = 0). "check" is the T+5 dump-or-hold checkpoint:
# sell 100% if live price < DUMP_PX x entry or F5 < 2 SOL, else pass without a sale.
FAMILIES = [
    # our simple bases for reference
    ("flip",       [(1, 100)]),
    ("hold5",      [(5, 100)]),
    ("hold6",      [(6, 100)]),
    ("hold7",      [(7, 100)]),
    # quick class: 35% / 40% at T+0 (63% of quick chunks) or T+1, rest at the 35/65 / 40/60
    # final-chunk p50 (10 / 11)
    ("quick35_t0", [(0, 35), (10, "rest")]),
    ("quick40_t0", [(0, 40), (11, "rest")]),
    ("quick35_t1", [(1, 35), (10, "rest")]),
    ("quick40_t1", [(1, 40), (11, "rest")]),
    # dump-or-hold checkpoint at T+5, then the target's two documented continuations
    ("dump_twap",  [(5, "check"), (10, 30), (19, 17), (28, 17), (39, 17), (49, 17), (58, "rest")]),
    ("dump_h30",   [(5, "check"), (19, 30), (29, 30), (39, "rest")]),
    # TWAP 30/17x4/rest at the absolute p50 offsets
    ("twap",       [(10, 30), (19, 17), (28, 17), (39, 17), (49, 17), (58, "rest")]),
    # 40late = 40/20/20/rest at T+7, 13, 18.5 -> 19, 28 (blueprint offsets_p50; the timeout
    # block's final p50 for 40/20/20/20 is also 28; ANALYSIS_REPORT.md:205's "+7,+6,+5,+5" would
    # give 23 - medians of gaps do not add up to the median of the sum)
    ("40late",     [(7, 40), (13, 20), (19, 20), (28, "rest")]),
    # 20x5 at 13, 20, 28.5 -> 29, 35, 41.5 -> 42 (= the timeout block's 42)
    ("20x5",       [(13, 20), (20, 20), (29, 20), (35, 20), (42, "rest")]),
    ("17x5_15",    [(18, 17), (27, 17), (35, 17), (43, 17), (51, 17), (60, "rest")]),
    ("35_60",      [(0, 35), (11, 60), (19, "rest")]),
    ("40_30",      [(0, 40), (14, 30), (22, "rest")]),
    ("late60",     [(11, 60), (16, "rest")]),            # 15.5 -> 16
    ("35_30_30",   [(0, 35), (19, 30), (29, 30), (39, "rest")]),
]
FAM_NAMES = [f[0] for f in FAMILIES]
NF = len(FAMILIES)
MULTI = {n for n, ch in FAMILIES if sum(1 for c in ch if c[1] != "check") > 1}   # multi-chunk ladders


def _prep(chunks):
    n = len(chunks)
    assert chunks[-1][1] != "check", "a checkpoint cannot be the last chunk"
    gaps = [chunks[0][0]] + [chunks[i][0] - chunks[i - 1][0] for i in range(1, n)]
    ticks = []
    for i in range(n):
        if n == 1 or chunks[i][1] == "check":
            ticks.append(1)                       # single-sale base / the T+5 -> T+6 checkpoint
        elif i + 1 < n:
            ticks.append(max(1, gaps[i + 1]))     # gap to the next chunk
        else:
            ticks.append(max(1, gaps[i]))         # last chunk: gap from its predecessor
    return chunks, gaps, ticks


FAM = {name: _prep(chunks) for name, chunks in FAMILIES}
PROTS = (False, True)
FLOWS = ("all", "net")                 # primary: all-wallet (sol6 grid); secondary: net_lam_k
WINDOWS = ("since", "slot")            # since the previous landed chunk (target) / the slot decided (engine H2)
CAPS = (None, 1, 2)                    # uncapped within 90 (the user's), cap 1, cap 2
ARMS = [(fl, w, c) for fl in FLOWS for w in WINDOWS for c in CAPS]
NARM = len(ARMS)
NCOMBO = len(SIZES) * NF * len(PROTS) * NARM   # 3 x 18 x 2 x 12 = 1296


def combo_idx(si, fi, pi, ai):
    return ((si * NF + fi) * len(PROTS) + pi) * NARM + ai


def arm_idx(flow, window, cap):
    return ARMS.index((flow, window, cap))


# cell fields: the direct ones, then 8 per cluster level (m = mint, a = wallet/creator,
# p = mint x wallet pair): G, sum n_g^2, and (sum S_g^2, sum n_g S_g) for b, s, d.
DIRECT = ("n", "sum_b", "sum_s", "sum_d", "sumsq_d", "wins_b", "wins_s", "n_disc", "n_sched",
          "n_skipped", "n_def", "n_cens", "n_postc", "n_unpr", "sum_b_strict", "sum_s_strict", "sum_d_strict")
LEVELS = ("m", "a", "p")
LEVEL_FIELDS = ("G", "ng2", "Sb2", "ngSb", "Ss2", "ngSs", "Sd2", "ngSd")
FIELDS = DIRECT + tuple(f"{lf}_{lv}" for lv in LEVELS for lf in LEVEL_FIELDS)
NDIRECT = len(DIRECT)
NFIELD = len(FIELDS)
F = {name: i for i, name in enumerate(FIELDS)}
LOFF = {lv: NDIRECT + 8 * i for i, lv in enumerate(LEVELS)}
HIST_LO, HIST_STEP, HIST_N = -1.5, 0.005, 600      # diff histogram among discordant trades


# ---------------------------------------------------------------- helpers
def mem_available_kb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1])
    return 0


def mem_guard(where):
    kb = mem_available_kb()
    if kb < MEM_FLOOR_KB:
        sys.stderr.write(f"ABORT: MemAvailable {kb // 1024} MB < {MEM_FLOOR_KB // 1024} MB at {where}\n")
        sys.exit(3)
    return kb


def open_text(path):
    if not os.path.exists(path) and os.path.exists(path + ".gz"):
        path = path + ".gz"          # the scorer rotated the live file between two phases
    return gzip.open(path, "rt") if path.endswith(".gz") else open(path, "r")


def path_size(path):
    if not os.path.exists(path) and os.path.exists(path + ".gz"):
        path = path + ".gz"
    return os.path.getsize(path)


def iter_json_lines(path, counts, tag):
    """One line at a time; a truncated last line (a file the scorer is still writing) is counted."""
    with open_text(path) as fh:
        for line in fh:
            try:
                yield json.loads(line)
            except ValueError:
                counts[f"{tag}_bad_json_lines"] += 1


def file_ts(path):
    m = re.search(r"_(\d{8}T\d{6})Z", os.path.basename(path))
    return m.group(1) if m else ""


def key_hash(lane, m, s, lead_u, lead_txi):
    h = hashlib.blake2b(f"{lane}|{m}|{s}|{lead_u}|{lead_txi}".encode(), digest_size=8).digest()
    return int.from_bytes(h, "big")


def r5(x):
    """recorder.rs:1150 r5 = (x * 1e5).round() / 1e5, Rust round = half away from zero."""
    v = x * 1e5
    if v >= 0:
        r = math.floor(v)
        if v - r >= 0.5:
            r += 1
    else:
        r = -math.floor(-v)
        if (-v) - (-r) >= 0.5:
            r -= 1
    return r / 1e5


def micro(x):
    """A sol6 float (lamports / 1e9 rounded to 6 places, recorder.rs:1156) as an exact micro-SOL int."""
    if x is None:
        return None
    return int(round(x * 1e6))


def in_scope(r, counts):
    """pump_curve, SOL-quoted, not a holder-reward coin. A row without `venue` is pump_curve
    (SPEC.md 4.1 lines 203-204); `quote_is_sol` is tested whenever present."""
    venue = r.get("venue", "pump_curve")
    if venue != "pump_curve":
        counts["excluded_venue"] += 1
        return False
    if "quote_is_sol" in r and r["quote_is_sol"] is not True:
        counts["excluded_non_sol"] += 1
        return False
    if r.get("is_holder_reward") is True:
        counts["excluded_holder_reward"] += 1
        return False
    if r.get("sim") is None:
        counts["excluded_null_sim"] += 1
        return False
    return True


def row_key(r):
    return key_hash(r["lane"], r["m"], r["s"], r["lead_u"], r["lead_txi"])


def tail_ok(t, counts):
    if t.get("tail_schema_version") != 1 or t.get("k0") != K0 or t.get("k1") != K1:
        counts["tail_bad_header"] += 1
        return False
    for v in ("vs_end_k", "vt_end_k", "price_end_k", "buys_all_k", "sells_all_k", "net_lam_k",
              "lead_sell_lam_k", "creator_sell_lam_k"):
        if not isinstance(t.get(v), list) or len(t[v]) != K1 - K0 + 1:
            counts["tail_bad_vector"] += 1
            return False
    return True


# ---------------------------------------------------------------- the position (reference arithmetic)
def open_position(fill_vs, fill_vt, size):
    """curve.rs:1612-1633 Position::open_with (PumpStudy) == study_v3.py:365-370.
    s_lam = int(size * 1e9); s_net = int(s_lam / 1.0125) (FillModel::net_in, curve.rs:347);
    t_us = vt - vs*vt // (vs + s_net) - 1 (buy_tokens, curve.rs:268-275 / study_v3.py:82-83)."""
    s_lam = int(size * LAM)
    s_net = int(s_lam / (1 + FEE))
    if fill_vs + s_net == 0:
        return None
    t_us = fill_vt - (fill_vs * fill_vt) // (fill_vs + s_net) - 1
    if t_us <= 0:
        return None
    denom = fill_vt - t_us
    if denom <= 0:
        return None
    p_entry = (fill_vs + s_net) / denom
    return s_net, t_us, p_entry


class Series:
    """The 91-slot series of one row + tail, compacted: integer reserves, prefix sums of the two
    flow arms, the first protective slot, the completion offset, the fills."""
    __slots__ = ("vs", "vt", "pre_all", "pre_net", "k_protect", "k_complete", "pos",
                 "s", "lane", "mint", "addr", "meta", "horizon", "zero_px")

    def __init__(self):
        self.vs = array.array("q")
        self.vt = array.array("q")
        # pre_x[k] = sum of the arm's flow over slots 1..k (slot 0 excluded: its vectors count
        # the whole trigger slot, trades ahead of our fill included). pre_x[0] = 0.
        self.pre_all = array.array("q")
        self.pre_net = array.array("q")
        self.k_protect = None
        self.k_complete = None
        self.horizon = H_ROW
        self.zero_px = 0

    def extend(self, vs, vt, buys_all, sells_all, net, lead, cre, k_start):
        n0 = len(self.vs)
        for i in range(len(vs)):
            k = k_start + i
            self.vs.append(int(vs[i]))
            self.vt.append(int(vt[i]))
            if int(vt[i]) <= 0 or int(vs[i]) <= 0:
                self.zero_px += 1
            b, sl = micro(buys_all[i]), micro(sells_all[i])
            fa = (b - sl) if (b is not None and sl is not None) else 0
            nl = int(net[i]) if net[i] is not None else 0
            prev_a = self.pre_all[-1] if len(self.pre_all) else 0
            prev_n = self.pre_net[-1] if len(self.pre_net) else 0
            self.pre_all.append(prev_a + (fa if k >= 1 else 0))
            self.pre_net.append(prev_n + (nl if k >= 1 else 0))
            assert len(self.pre_all) == k + 1
            # protection from slot 1: the engine's replay reports nothing sold at k = 0
            # (exit_engine.rs:786-797 slot_obs `after_fill`, :641-643)
            if k >= 1 and self.k_protect is None:
                if (lead[i] or 0) >= HALF_LAM or (cre[i] or 0) >= HALF_LAM:
                    self.k_protect = k
        assert len(self.vs) == n0 + len(vs)


class Res:
    __slots__ = ("pnl", "sales", "n_sched", "n_skipped", "n_def", "censored", "unpriced", "maxdef",
                 "pnl_strict", "n_postc")

    def __init__(self, *a):
        (self.pnl, self.sales, self.n_sched, self.n_skipped, self.n_def, self.censored, self.unpriced,
         self.maxdef, self.pnl_strict, self.n_postc) = a


def replay(S, P, size, fam, protect, flow, window, cap, horizon=None):
    """One base family, optionally with protection and the skip overlay (flow None = no overlay).
    Returns a Res or None when the fill is impossible (curve.rs:1615-1620).
    Sales are priced on the end-of-slot reserves of the sale slot with our position carried
    (curve.rs:1644-1680 Position::live / sell == study_v3.py:376-401); a completed / migrated
    curve's frozen final reserves price a later sale exactly as in the reference (no completion
    gate); the strict convention is carried beside it."""
    fill_vs, fill_vt, g_lam, f5_lam = S.pos[P]
    op = open_position(fill_vs, fill_vt, size)
    if op is None:
        return None
    s_net, t_us, p_entry = op
    hz = S.horizon if horizon is None else horizon
    vs_end, vt_end = S.vs, S.vt
    pre = None if flow is None else (S.pre_all if flow == "all" else S.pre_net)
    kc = S.k_complete
    kp = S.k_protect if protect else None
    chunks, gaps, ticks = FAM[fam]
    n = len(chunks)
    unit = t_us // 100                                   # blueprint chunk_arithmetic: unit = R // 100
    remaining, sold, n_sells, out_gross = t_us, 0.0, 0, 0
    sold_strict, n_sells_strict, n_postc = 0.0, 0, 0
    sales = []
    n_sched = n_skipped = n_def = censored = unpriced = maxdef = 0
    ci, due, used = 0, chunks[0][0], 0
    kref = None          # the slot whose market price anchors the price test (None: no anchor)
    landed = 0           # the slot the previous chunk landed (0 = none: flow since the fill)
    n_landed = 0
    dump_verdict = False

    def live(k):
        vs = vs_end[k] + s_net - out_gross
        if vs <= 0:
            return None
        vt = (vs_end[k] * vt_end[k]) // vs
        return (vs, vt) if vt > 0 else None

    def do_sell(k, amt):
        nonlocal remaining, sold, n_sells, out_gross, unpriced, sold_strict, n_sells_strict, n_postc
        amt = min(remaining, amt)
        if amt <= 0:
            return False
        lv = live(k)
        if lv is None:
            unpriced += 1                                # the reference's only refusal
            return False
        vs, vt = lv
        gross = vs - (vs * vt) // (vt + amt)             # sell_sol, curve.rs:278-284
        out_gross += gross
        proceeds = gross * (1 - FEE) / LAM               # curve.rs:1672-1675 / study_v3.py:399
        sold += proceeds
        remaining -= amt
        n_sells += 1
        sales.append((k, amt))
        if kc is None or k < kc:
            sold_strict += proceeds
            n_sells_strict += 1
        else:
            n_postc += 1
        return True

    def deferred(k):
        """The overlay's two triggers at slot k (exit_engine.rs:665-680 skip_signals)."""
        by_price = False
        if kref is not None:
            vs_r, vt_r, vs_k, vt_k = vs_end[kref], vt_end[kref], vs_end[k], vt_end[k]
            if vs_r > 0 and vt_r > 0 and vt_k > 0:
                by_price = SKIP_DEN * vs_k * vt_r >= SKIP_NUM * vs_r * vt_k   # vs_k/vt_k >= 1.1 vs_r/vt_r
        if window == "since":
            wf = pre[k] - pre[landed]
        else:
            wf = (pre[k] - pre[k - 1]) if k >= 1 else 0
        return by_price or wf > 0

    while True:
        if due > hz:
            censored = 1
            k = hz
        else:
            k = due
        # 1. protective exits first, never skipped (exit_engine.rs:641-660 order of precedence)
        if kp is not None and kp <= k:
            do_sell(kp, remaining)
            break
        tag = chunks[ci][1]
        last = ci == n - 1
        # 2. the dump-or-hold checkpoint: decided at its slot, never deferred. A dump verdict
        #    turns it into the (last) 100% sale, which the overlay may then delay; a pass lands
        #    nothing and is not a chunk (no anchor, no flow reset).
        if tag == "check":
            if used == 0:
                lv = live(k)
                px = (lv[0] / lv[1]) / p_entry if lv is not None else 0.0
                dump_verdict = px < DUMP_PX or f5_lam < DUMP_F5_LAM
                if not dump_verdict:
                    ci += 1
                    due = k + gaps[ci]
                    continue
            last = True
        if used == 0:
            n_sched += 1
            if n_landed == 0:
                kref = k - 1 if k >= 1 else None           # first chunk: price_end_{k-1}; none at T+0
        # 3. the skip overlay
        if pre is not None and (cap is None or used < cap):
            if deferred(k):
                to = k + ticks[ci]
                if to > hz:
                    to = hz
                    censored = 1
                if to > k:
                    if used == 0:
                        n_skipped += 1
                    used += 1
                    n_def += 1
                    if used > maxdef:
                        maxdef = used
                    due = to
                    continue
                censored = 1                                # blocked at the clamp: fires here
        # 4. the chunk fires at k
        if last or k >= hz:
            do_sell(k, remaining)
            break
        do_sell(k, unit * tag)
        kref, landed, n_landed, ci, used = k, k, n_landed + 1, ci + 1, 0
        if ci >= n:
            break
        due = k + gaps[ci]
    pnl = sold - (size + TIP_BUY + BASE + n_sells * (TIP_SELL + BASE))   # curve.rs:1692-1695
    pnl_strict = sold_strict - (size + TIP_BUY + BASE + n_sells_strict * (TIP_SELL + BASE))
    return Res(pnl, tuple(sales), n_sched, n_skipped, n_def, censored, unpriced, maxdef, pnl_strict, n_postc)


def oracle_ref(S, P, size, hz):
    """curve.rs simulate_oracle / study_v3.py:416-423: the best single sale over k = 0..hz."""
    fill_vs, fill_vt, _, _ = S.pos[P]
    op = open_position(fill_vs, fill_vt, size)
    if op is None:
        return None
    s_net, t_us, _ = op
    best = None
    for k in range(hz + 1):
        vs = S.vs[k] + s_net
        sold, n_sells = 0.0, 0
        if vs > 0:
            vt = (S.vs[k] * S.vt[k]) // vs
            if vt > 0:
                gross = vs - (vs * vt) // (vt + t_us)
                sold = gross * (1 - FEE) / LAM
                n_sells = 1
        v = sold - (size + TIP_BUY + BASE + n_sells * (TIP_SELL + BASE))
        best = v if best is None or v > best else best
    return best


def ladder_ref(S, r, P, size):
    """The row's stored `ladder` policy (study_v3.py:437, 500-552; curve.rs simulate_ladder
    1777-1848): its decisions transcribed, executed through THIS script's live()/sell arithmetic
    with the reference's int(t_us x frac) chunk sizing. Gates the multi-sale carry (out_gross,
    vt = K // vs_live after our own sales, one tip per sell)."""
    fill_vs, fill_vt, g_lam, f5_lam = S.pos[P]
    op = open_position(fill_vs, fill_vt, size)
    if op is None:
        return None
    s_net, t_us, p_entry = op
    vs_end, vt_end = S.vs, S.vt
    st = {"remaining": t_us, "sold": 0.0, "n_sells": 0, "out_gross": 0}
    hz = H_ROW

    def live(k):
        vs = vs_end[k] + s_net - st["out_gross"]
        if vs <= 0:
            return None
        vt = (vs_end[k] * vt_end[k]) // vs
        return (vs, vt) if vt > 0 else None

    def sell(k, amt):
        amt = min(st["remaining"], amt)
        if amt <= 0:
            return
        lv = live(k)
        if lv is None:
            return
        vs, vt = lv
        gross = vs - (vs * vt) // (vt + amt)
        st["out_gross"] += gross
        st["sold"] += gross * (1 - FEE) / LAM
        st["remaining"] -= amt
        st["n_sells"] += 1

    def px(k):
        lv = live(k)
        return (lv[0] / lv[1]) if lv is not None else 0.0

    s_lam = int(size * LAM)
    nb_lam = r["buys_lam_k"]
    cre_lam = r["creator_sell_lam_k"]
    LAM_I = 1_000_000_000
    maxp = p_entry
    quick = False
    moon_k = None
    for k in range(hz + 1):
        p = px(k)
        if p > maxp:
            maxp = p
        if k == 0:
            if g_lam >= max(s_lam // 2, LAM_I):
                sell(0, int(t_us * 0.40)); quick = True
            elif g_lam >= s_lam // 4:
                sell(0, int(t_us * 0.25)); quick = True
            continue
        if cre_lam[k] >= HALF_LAM:
            sell(k, t_us); break
        pxr = p / p_entry
        if k >= 2:
            if p <= 0.85 * maxp and pxr <= 1.0:
                sell(k, t_us); break
            if k >= 6 and pxr < 1.05 and all(nb_lam[kk] == 0 for kk in range(k - 5, k + 1)):
                sell(k, t_us); break
        if k == 5:
            dump = (pxr < 0.955) if quick else (pxr < 1.13 or f5_lam < 2 * LAM_I)
            if dump:
                sell(k, t_us); break
        if k == 10 and st["remaining"] > 0:
            if pxr < 1.10:
                sell(k, t_us); break
            sell(k, int(t_us * (0.60 * st["remaining"] / t_us)))
            moon_k = 15
        if moon_k == k and st["remaining"] > 0:
            sell(k, t_us); break
    if st["remaining"] > 0:
        sell(hz, t_us)
    pnl = st["sold"] - (size + TIP_BUY + BASE + st["n_sells"] * (TIP_SELL + BASE))
    return pnl, st["n_sells"]


# ---------------------------------------------------------------- row -> Series
def series_from_row(r):
    S = Series()
    S.extend(r["vs_end_k"], r["vt_end_k"], r["buys_all_k"], r["sells_all_k"],
             r["net_lam_k"], r["lead_sell_lam_k"], r["creator_sell_lam_k"], 0)
    S.pos = {}
    for P in ("0", "1", "2"):
        p = r["positions"].get(P)
        if p and p.get("vs") and p.get("vt"):
            S.pos[P] = (int(p["vs"]), int(p["vt"]), int(p.get("G_lam") or 0), int(p.get("F5_lam") or 0))
    S.s, S.lane, S.mint = r["s"], r["lane"], r["m"]
    S.addr = r["lead_u"] if r["lane"] == "W" else r["creator"]
    return S


def attach_tail(S, t):
    S.extend(t["vs_end_k"], t["vt_end_k"], t["buys_all_k"], t["sells_all_k"],
             t["net_lam_k"], t["lead_sell_lam_k"], t["creator_sell_lam_k"], K0)
    assert len(S.vs) == NK, f"series length {len(S.vs)} != {NK} (21 + 70)"
    S.horizon = K1
    cs = t.get("complete_slot")
    if cs is not None:
        S.k_complete = int(cs) - S.s


# ---------------------------------------------------------------- the follow list and the registry
def load_follow():
    with open(FOLLOW_PATH) as fh:
        d = json.load(fh)
    out = {"wallet": {}, "creator": {}}
    for e in d["entries"]:
        out[e["role"]][e["address"]] = {"group": e.get("group"), "class": e.get("class"),
                                        "stable": e.get("stable"), "conf": e.get("conf")}
    meta = {"generated_at": d.get("generated_at"), "slot": d.get("slot"), "counts": d.get("counts")}
    del d
    return out, meta


def load_registry_union():
    """(address, role) -> earliest first_registered_slot over registry.json UNION the archive,
    plus the entry's class / conf / stable as last seen (registry wins over the archive)."""
    reg = {}
    with open(REG_PATH) as fh:
        d = json.load(fh)
    for e in d["entries"]:
        k = (e["address"], e["role"])
        reg[k] = {"first": int(e["first_registered_slot"]), "class": e.get("class"),
                  "conf": e.get("conf"), "stable": e.get("stable"), "src": "registry"}
    del d
    n_arch = 0
    with open(ARCH_PATH) as fh:
        for line in fh:
            try:
                e = json.loads(line)
            except ValueError:
                continue
            if "address" not in e or "role" not in e:
                continue
            n_arch += 1
            k = (e["address"], e["role"])
            fs = int(e["first_registered_slot"])
            if k in reg:
                if fs < reg[k]["first"]:
                    reg[k]["first"] = fs
            else:
                reg[k] = {"first": fs, "class": e.get("class"), "conf": e.get("conf"),
                          "stable": e.get("stable"), "src": "archive"}
    return reg, n_arch


def tiers_for(u, e):
    if u == "split":
        return ["all", f"class:{e['class']}", f"stable:{str(e['stable']).lower()}", f"conf:{e['conf']}"]
    return ["all", f"group:{e['group']}", f"class:{e['class']}", f"stable:{str(e['stable']).lower()}",
            f"conf:{e['conf']}"]


# ---------------------------------------------------------------- phase: refcheck
def phase_refcheck(args):
    counts = collections.Counter()
    checked = mism = 0
    maxabs = 0.0
    per_policy = collections.Counter()
    mism_examples = []
    n_rows = 0
    multi_sell = 0
    FAM["_hold10"] = _prep([(10, 100)])
    for path in args.rows:
        for r in iter_json_lines(path, counts, "rows"):
            counts["lines"] += 1
            if counts["lines"] % MEM_CHECK_EVERY == 0:
                mem_guard("refcheck")
            if not in_scope(r, counts):
                continue
            S = series_from_row(r)
            sim = r["sim"]
            n_rows += 1
            for P in ("0", "1", "2"):
                if P not in S.pos or P not in sim.get("1", {}):
                    continue
                for size in SIZES:
                    sk = f"{int(size)}"
                    blk = sim.get(sk, {}).get(P)
                    if not blk:
                        continue
                    got = {}
                    for pol, fam in (("flip", "flip"), ("hold5", "hold5"), ("hold10", "_hold10")):
                        res = replay(S, P, size, fam, False, None, None, None, horizon=H_ROW)
                        got[pol] = None if res is None else r5(res.pnl / size)
                    o = oracle_ref(S, P, size, H_ROW)
                    got["oracle"] = None if o is None else r5(o / size)
                    lad = ladder_ref(S, r, P, size)
                    got["ladder"] = None if lad is None else r5(lad[0] / size)
                    if lad is not None and lad[1] >= 2:
                        multi_sell += 1
                    for pol, v in got.items():
                        if pol not in blk:
                            continue
                        checked += 1
                        per_policy[pol] += 1
                        want = blk[pol]
                        if v is None or want is None:
                            same = v is None and want is None
                        else:
                            same = v == want
                            maxabs = max(maxabs, abs(v - want))
                        if not same:
                            mism += 1
                            per_policy[pol + "_mismatch"] += 1
                            if len(mism_examples) < 10:
                                mism_examples.append({"m": r["m"], "s": r["s"], "P": P, "size": size,
                                                      "policy": pol, "got": v, "want": want,
                                                      "complete_20": r.get("complete_20")})
            if n_rows >= args.n:
                break
        if n_rows >= args.n:
            break
    del FAM["_hold10"]
    out = {"rows_checked": n_rows, "comparisons": checked, "mismatches": mism,
           "max_abs_diff_after_r5": maxabs, "per_policy": dict(per_policy),
           "ladder_cases_with_2plus_sales": multi_sell,
           "mismatch_examples": mism_examples, "counts": dict(counts)}
    with open(os.path.join(OUTDIR, "refcheck.json"), "w") as fh:
        json.dump(out, fh, indent=1)
    print(json.dumps(out, indent=1))


# ---------------------------------------------------------------- phase: scan
def phase_scan(args):
    t0 = time.time()
    counts = collections.Counter()
    follow, follow_meta = load_follow()
    reg, n_arch = load_registry_union()
    counts["registry_union_entries"] = len(reg)
    counts["archive_lines"] = n_arch
    mem_guard("scan:loaded")
    file_sizes = {os.path.basename(p): path_size(p) for p in args.rows + args.tails}

    # pass over the tails: join keys only
    tail_keys = set()
    for path in args.tails:
        for t in iter_json_lines(path, counts, "tails"):
            counts["tail_lines"] += 1
            if counts["tail_lines"] % MEM_CHECK_EVERY == 0:
                mem_guard("scan:tails")
            if not tail_ok(t, counts):
                continue
            if t.get("venue", "pump_curve") != "pump_curve":
                counts["tail_non_pump"] += 1
                continue
            if t.get("complete_slot") is not None:
                counts["tail_pump_with_complete_slot"] += 1
            k = key_hash(t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])
            if k in tail_keys:
                counts["tail_duplicate_key"] += 1
            else:
                tail_keys.add(k)
    counts["tail_keys"] = len(tail_keys)

    # pass over the rows
    S_arr = array.array("q")
    lane_arr = array.array("b")
    addr_ids, mint_ids = {}, {}
    addr_arr = array.array("i")
    mint_arr = array.array("i")
    seen_rows = set()
    ts_min = ts_max = None
    for path in args.rows:
        for r in iter_json_lines(path, counts, "rows"):
            counts["row_lines"] += 1
            if counts["row_lines"] % MEM_CHECK_EVERY == 0:
                mem_guard("scan:rows")
            counts["rows_lane_" + r.get("lane", "?")] += 1
            if not in_scope(r, counts):
                continue
            counts["rows_in_scope"] += 1
            k = row_key(r)
            if k in seen_rows:
                counts["row_duplicate_key"] += 1
                continue
            seen_rows.add(k)
            if k not in tail_keys:
                counts["rows_in_scope_no_tail"] += 1
                s = r["s"]
                if GAP_SLOTS[0] - K1 <= s <= GAP_SLOTS[1]:
                    counts["rows_no_tail_in_hibernation_window"] += 1
                continue
            counts["rows_in_scope_joinable"] += 1
            ts = r.get("ts")
            if ts is not None:
                ts_min = ts if ts_min is None else min(ts_min, ts)
                ts_max = ts if ts_max is None else max(ts_max, ts)
            addr = r["lead_u"] if r["lane"] == "W" else r["creator"]
            S_arr.append(r["s"])
            lane_arr.append(1 if r["lane"] == "W" else 2)
            addr_arr.append(addr_ids.setdefault(addr, len(addr_ids)))
            mint_arr.append(mint_ids.setdefault(r["m"], len(mint_ids)))
    del seen_rows, tail_keys
    n = len(S_arr)
    if n == 0:
        sys.exit("scan: no in-scope joinable rows")
    ss = sorted(S_arr)
    median = ss[n // 2] if n % 2 == 1 else (ss[n // 2 - 1] + ss[n // 2]) // 2
    s_min, s_max = ss[0], ss[-1]
    del ss
    counts["median_slot_in_scope_joinable"] = median

    # split universe: registered before the median, >= 5 distinct MINTS on triggers after it
    addr_by_id = {v: k for k, v in addr_ids.items()}
    mint_by_id = {v: k for k, v in mint_ids.items()}
    second_half_mints = collections.defaultdict(set)      # (lane, addr_id) -> set(mint_id)
    for i in range(n):
        if S_arr[i] > median:
            second_half_mints[(lane_arr[i], addr_arr[i])].add(mint_arr[i])
    split = {"wallet": {}, "creator": {}}
    role_of_lane = {1: "wallet", 2: "creator"}
    for (lane_i, aid), mints in second_half_mints.items():
        role = role_of_lane[lane_i]
        addr = addr_by_id[aid]
        e = reg.get((addr, role))
        if e is None:
            counts["second_half_addr_unregistered_" + role] += 1
            continue
        if e["first"] >= median:
            counts["second_half_addr_registered_after_median_" + role] += 1
            continue
        if len(mints) < args.min_mints:
            counts["second_half_addr_below_mint_floor_" + role] += 1
            continue
        split[role][addr] = {"class": e["class"], "conf": e["conf"], "stable": e["stable"],
                             "first_registered_slot": e["first"], "n_mints_2h": len(mints), "src": e["src"]}
    counts["lane_c_split_members"] = len(split["creator"])
    counts["lane_w_split_members"] = len(split["wallet"])
    if len(split["creator"]) == 0 and counts["rows_lane_C"] > 0:
        msg = "lane C split membership is zero (DAY5_EXECUTION_PLAN.md C trap 1)"
        if not args.allow_empty_lane_c:
            sys.exit("REFUSE: " + msg + " - pass --allow-empty-lane-c only for a bounded subset")
        sys.stderr.write("WARNING: " + msg + " - allowed because --allow-empty-lane-c (bounded subset)\n")
        counts["lane_c_split_empty_allowed"] = 1

    # per-(universe, lane, mint) counts of universe rows: the measure pass folds clusters on them
    cnt = collections.Counter()
    u_rows = collections.Counter()
    for i in range(n):
        lane_i, aid, mid = lane_arr[i], addr_arr[i], mint_arr[i]
        role = role_of_lane[lane_i]
        addr = addr_by_id[aid]
        if addr in follow[role]:
            cnt[("deployed", lane_i, mid)] += 1
            u_rows[("deployed", role)] += 1
            if S_arr[i] > median:
                cnt[("deployed_2h", lane_i, mid)] += 1
                u_rows[("deployed_2h", role)] += 1
        if addr in split[role] and S_arr[i] > median:
            cnt[("split", lane_i, mid)] += 1
            u_rows[("split", role)] += 1
    counts_u = {f"{u}_{role}_rows": v for (u, role), v in u_rows.items()}
    cnt_list = [[u, "W" if lane_i == 1 else "C", mint_by_id[mid], c] for (u, lane_i, mid), c in cnt.items()]
    out = {
        "generated_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "rows_files": args.rows, "tails_files": args.tails, "file_sizes_at_scan": file_sizes,
        "median_slot": median, "slot_min": s_min, "slot_max": s_max, "min_mints": args.min_mints,
        "ts_min": ts_min, "ts_max": ts_max,
        "counts": dict(counts), "universe_rows": counts_u,
        "follow_meta": follow_meta,
        "deployed": follow, "split": split,
        "cluster_counts": cnt_list,
        "seconds": round(time.time() - t0, 1),
    }
    with open(args.out, "w") as fh:
        json.dump(out, fh)
    summary = {k: v for k, v in out.items() if k not in ("deployed", "split", "cluster_counts", "file_sizes_at_scan")}
    summary["deployed_n"] = {r: len(v) for r, v in follow.items()}
    summary["split_n"] = {r: len(v) for r, v in split.items()}
    print(json.dumps(summary, indent=1))


# ---------------------------------------------------------------- phase: measure
class Cells:
    def __init__(self):
        self.cells = {}            # (u, lane, tier, pos) -> array('d', NCOMBO * NFIELD)
        self.hist = {}             # (u, lane, pos) -> array('i', NCOMBO * (HIST_N + 2))  tier 'all' only

    def cell(self, key):
        a = self.cells.get(key)
        if a is None:
            a = array.array("d", bytes(8 * NCOMBO * NFIELD))
            self.cells[key] = a
        return a

    def hist_arr(self, key):
        a = self.hist.get(key)
        if a is None:
            a = array.array("i", bytes(4 * NCOMBO * (HIST_N + 2)))
            self.hist[key] = a
        return a


def fold_level(a, part, off):
    """Fold one cluster's sums (ng, Sb, Ss, Sd per combo) into the cell's level-`off` Sigma terms."""
    for c in range(NCOMBO):
        ng = part[4 * c]
        if ng == 0:
            continue
        Sb, Ss, Sd = part[4 * c + 1], part[4 * c + 2], part[4 * c + 3]
        b = c * NFIELD + off
        a[b] += 1
        a[b + 1] += ng * ng
        a[b + 2] += Sb * Sb
        a[b + 3] += ng * Sb
        a[b + 4] += Ss * Ss
        a[b + 5] += ng * Ss
        a[b + 6] += Sd * Sd
        a[b + 7] += ng * Sd


def add_part(part, vals):
    for c in range(NCOMBO):
        v = vals[c]
        if v is None:
            continue
        b = 4 * c
        part[b] += 1
        part[b + 1] += v[0]
        part[b + 2] += v[1]
        part[b + 3] += v[2]


def fold_mint(cells, u, lane, d, tiers_of):
    """A completed mint: every (addr, P) partial is one mint x wallet pair cluster for each of the
    wallet's tiers; their per-tier sums are the mint cluster."""
    mint_sum = {}
    for (addr, P), part in d.items():
        tiers = tiers_of[(u, lane, addr)] if P == "1" else ["all"]
        for tier in tiers:
            fold_level(cells.cell((u, lane, tier, P)), part, LOFF["p"])
            ms = mint_sum.get((tier, P))
            if ms is None:
                mint_sum[(tier, P)] = array.array("d", part)
            else:
                for i in range(len(ms)):
                    ms[i] += part[i]
    for (tier, P), ms in mint_sum.items():
        fold_level(cells.cell((u, lane, tier, P)), ms, LOFF["m"])


def measure_row(S, cells, partials, addr_parts, tiers_of, expected, seen, counts):
    """Replay every combo on one joined row and accumulate."""
    for P in POSITIONS:
        if P not in S.pos:
            counts[f"no_position_{P}"] += 1
            continue
        delta = array.array("d", bytes(8 * NCOMBO * NFIELD))
        vals = [None] * NCOMBO
        disc_d = []
        for si, size in enumerate(SIZES):
            for fi, fam in enumerate(FAM_NAMES):
                for pi, prot in enumerate(PROTS):
                    base = replay(S, P, size, fam, prot, None, None, None)
                    if base is None:
                        counts["fill_impossible"] += 1
                        continue
                    pb, pbs = base.pnl / size, base.pnl_strict / size
                    unc = None
                    for ai, (flow, window, cap) in enumerate(ARMS):
                        if cap is None:
                            unc = replay(S, P, size, fam, prot, flow, window, None)
                            skip = unc
                        else:
                            skip = unc if unc.maxdef <= cap else replay(S, P, size, fam, prot, flow, window, cap)
                        c = combo_idx(si, fi, pi, ai)
                        ps, pss = skip.pnl / size, skip.pnl_strict / size
                        dd = ps - pb
                        disc = skip.sales != base.sales
                        vals[c] = (pb, ps, dd)
                        b = c * NFIELD
                        delta[b + F["n"]] = 1.0
                        delta[b + F["sum_b"]] = pb
                        delta[b + F["sum_s"]] = ps
                        delta[b + F["sum_d"]] = dd
                        delta[b + F["sumsq_d"]] = dd * dd
                        delta[b + F["wins_b"]] = 1.0 if pb > 0 else 0.0
                        delta[b + F["wins_s"]] = 1.0 if ps > 0 else 0.0
                        delta[b + F["n_disc"]] = 1.0 if disc else 0.0
                        delta[b + F["n_sched"]] = skip.n_sched
                        delta[b + F["n_skipped"]] = skip.n_skipped
                        delta[b + F["n_def"]] = skip.n_def
                        delta[b + F["n_cens"]] = skip.censored
                        delta[b + F["n_postc"]] = 1.0 if (base.n_postc or skip.n_postc) else 0.0
                        delta[b + F["n_unpr"]] = 1.0 if (base.unpriced or skip.unpriced) else 0.0
                        delta[b + F["sum_b_strict"]] = pbs
                        delta[b + F["sum_s_strict"]] = pss
                        delta[b + F["sum_d_strict"]] = pss - pbs
                        # the single-row-mint case: the row is its own mint and pair cluster
                        for off in (LOFF["m"], LOFF["p"]):
                            delta[b + off] = 1.0
                            delta[b + off + 1] = 1.0
                            delta[b + off + 2] = pb * pb
                            delta[b + off + 3] = pb
                            delta[b + off + 4] = ps * ps
                            delta[b + off + 5] = ps
                            delta[b + off + 6] = dd * dd
                            delta[b + off + 7] = dd
                        if disc:
                            disc_d.append((c, dd))
        if not any(v is not None for v in vals):
            continue
        for u, tiers in S.meta:
            tiers_p = tiers if P == "1" else ["all"]
            pk = (u, S.lane, S.mint)
            single = expected.get(pk, 1) == 1
            for tier in tiers_p:
                a = cells.cell((u, S.lane, tier, P))
                if single:
                    for i in range(len(a)):
                        a[i] += delta[i]
                else:
                    for c in range(NCOMBO):
                        b = c * NFIELD
                        for j in range(NDIRECT):
                            a[b + j] += delta[b + j]
                if tier == "all" and disc_d:
                    h = cells.hist_arr((u, S.lane, P))
                    for c, dd in disc_d:
                        bi = int(math.floor((dd - HIST_LO) / HIST_STEP))
                        bi = 0 if bi < 0 else (HIST_N + 1 if bi >= HIST_N else bi + 1)
                        h[c * (HIST_N + 2) + bi] += 1
            if not single:
                d = partials.setdefault(pk, {})
                part = d.get((S.addr, P))
                if part is None:
                    part = array.array("d", bytes(8 * 4 * NCOMBO))
                    d[(S.addr, P)] = part
                add_part(part, vals)
            ak = (u, S.lane, S.addr, P)
            part = addr_parts.get(ak)
            if part is None:
                part = array.array("d", bytes(8 * 4 * NCOMBO))
                addr_parts[ak] = part
            add_part(part, vals)
    # cluster completion (once per row, after both positions)
    for u, _ in S.meta:
        pk = (u, S.lane, S.mint)
        exp = expected.get(pk, 1)
        if exp > 1:
            seen[pk] += 1
            if seen[pk] == exp:
                d = partials.pop(pk, None)
                if d:
                    fold_mint(cells, u, S.lane, d, tiers_of)
            elif seen[pk] > exp:
                counts["rows_beyond_expected_cluster_count"] += 1
        else:
            seen[pk] += 1
            if seen[pk] > 1:
                counts["rows_beyond_expected_cluster_count"] += 1


def phase_measure(args):
    t0 = time.time()
    with open(args.scan) as fh:
        scan = json.load(fh)
    median = scan["median_slot"]
    deployed, split = scan["deployed"], scan["split"]
    expected = {}
    for u, lane, mint, c in scan["cluster_counts"]:
        expected[(u, lane, mint)] = c
    del scan["cluster_counts"]
    counts = collections.Counter()
    cells = Cells()
    partials, seen = {}, collections.Counter()
    addr_parts = {}
    tiers_of = {}
    pending = {}
    role_of = {"W": "wallet", "C": "creator"}
    n_rows_replayed = 0
    lane_u_rows = collections.Counter()
    mints_by_u = collections.defaultdict(set)
    addrs_by_u = collections.defaultdict(set)
    postc_rows = collections.Counter()

    # Every rows file first, then every tails file: a tail is written ~36 s after its row, but a
    # tails file can start before the rows file that holds its row (rotation clocks differ), so
    # a time-merged order can see a tail before its row is pending.
    files = sorted((file_ts(p), 0, p) for p in args.rows) + sorted((file_ts(p), 1, p) for p in args.tails)
    file_sizes = {}
    for ts, kind, path in files:
        file_sizes[os.path.basename(path)] = path_size(path)
        sys.stderr.write(f"[measure] {'rows ' if kind == 0 else 'tails'} {os.path.basename(path)} pending={len(pending)} "
                         f"partials={len(partials)} mem={mem_guard('measure:file') // 1024}MB t={time.time() - t0:.0f}s\n")
        for obj in iter_json_lines(path, counts, "rows" if kind == 0 else "tails"):
            counts["lines"] += 1
            if counts["lines"] % MEM_CHECK_EVERY == 0:
                mem_guard("measure:lines")
            if kind == 0:
                r = obj
                if not in_scope(r, counts):
                    continue
                lane = r["lane"]
                role = role_of[lane]
                addr = r["lead_u"] if lane == "W" else r["creator"]
                universes = []
                e = deployed[role].get(addr)
                if e is not None:
                    universes.append(("deployed", tiers_for("deployed", e)))
                    if r["s"] > median:
                        universes.append(("deployed_2h", tiers_for("deployed_2h", e)))
                e = split[role].get(addr)
                if e is not None and r["s"] > median:
                    universes.append(("split", tiers_for("split", e)))
                if not universes:
                    continue
                for u, tiers in universes:
                    tiers_of[(u, lane, addr)] = tiers
                k = row_key(r)
                if k in pending:
                    counts["row_duplicate_key"] += 1
                    continue
                if len(pending) >= args.max_pending:
                    sys.stderr.write("ABORT: pending rows exceed --max-pending\n")
                    sys.exit(4)
                S = series_from_row(r)
                S.meta = universes
                if r.get("complete_20"):
                    counts["universe_rows_complete_20"] += 1
                pending[k] = S
                counts["universe_rows_seen"] += 1
            else:
                t = obj
                if not tail_ok(t, counts):
                    continue
                k = key_hash(t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])
                S = pending.pop(k, None)
                if S is None:
                    counts["tails_without_pending_row"] += 1
                    continue
                attach_tail(S, t)
                if S.k_complete is not None:
                    counts["joined_rows_with_complete_slot"] += 1
                    if S.k_complete <= H_ROW:
                        counts["joined_rows_complete_within_20"] += 1
                    for u, _ in S.meta:
                        postc_rows[f"{u}_{S.lane}"] += 1
                if S.zero_px:
                    counts["joined_rows_zero_reserve_slot"] += 1
                for u, _ in S.meta:
                    lane_u_rows[(u, S.lane)] += 1
                    mints_by_u[(u, S.lane)].add(S.mint)
                    addrs_by_u[(u, S.lane)].add(S.addr)
                measure_row(S, cells, partials, addr_parts, tiers_of, expected, seen, counts)
                n_rows_replayed += 1
                if n_rows_replayed % 100 == 0:
                    sys.stderr.write(f"[measure] replayed {n_rows_replayed} pending={len(pending)} partials={len(partials)} "
                                     f"addr_parts={len(addr_parts)} mem={mem_guard('measure:row') // 1024}MB t={time.time() - t0:.0f}s\n")
                if len(partials) > MAX_PARTIALS:
                    sys.stderr.write("ABORT: open cluster partials exceed MAX_PARTIALS\n")
                    sys.exit(5)
                if args.max_rows and n_rows_replayed >= args.max_rows:
                    break
        if args.max_rows and n_rows_replayed >= args.max_rows:
            break
    counts["universe_rows_without_tail_at_end"] = len(pending)
    for S in pending.values():
        if GAP_SLOTS[0] - K1 <= S.s <= GAP_SLOTS[1]:
            counts["universe_rows_no_tail_in_hibernation_window"] += 1
    pending.clear()
    # fold whatever mint partials remain (clusters whose expected count was never reached)
    counts["mint_partials_folded_at_end"] = len(partials)
    for (u, lane, mint), d in partials.items():
        fold_mint(cells, u, lane, d, tiers_of)
    partials.clear()
    # the wallet / creator clusters: one partial per (universe, lane, address, position)
    counts["addr_partials"] = len(addr_parts)
    for (u, lane, addr, P), part in addr_parts.items():
        tiers = tiers_of[(u, lane, addr)] if P == "1" else ["all"]
        for tier in tiers:
            fold_level(cells.cell((u, lane, tier, P)), part, LOFF["a"])
    addr_parts.clear()
    mem_guard("measure:end")

    # cells and histograms as raw bytes, indexed from the JSON
    bin_path = os.path.splitext(args.out)[0] + ".bin"
    index = {"cells": {}, "hists": {}}
    with open(bin_path, "wb") as fb:
        for key, a in cells.cells.items():
            index["cells"]["|".join(key)] = [fb.tell(), len(a)]
            fb.write(a.tobytes())
        for key, h in cells.hist.items():
            index["hists"]["|".join(key)] = [fb.tell(), len(h)]
            fb.write(h.tobytes())
    out = {
        "generated_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "scan": {k: v for k, v in scan.items() if k not in ("deployed", "split")},
        "rows_files": args.rows, "tails_files": args.tails, "file_sizes_at_measure": file_sizes,
        "rows_replayed": n_rows_replayed,
        "rows_by_universe_lane": {f"{u}_{l}": v for (u, l), v in lane_u_rows.items()},
        "mints_by_universe_lane": {f"{u}_{l}": len(v) for (u, l), v in mints_by_u.items()},
        "addrs_by_universe_lane": {f"{u}_{l}": len(v) for (u, l), v in addrs_by_u.items()},
        "complete_rows_by_universe_lane": dict(postc_rows),
        "counts": dict(counts),
        "fields": FIELDS, "families": FAMILIES, "sizes": SIZES, "positions": POSITIONS,
        "flows": FLOWS, "windows": WINDOWS, "caps": CAPS, "prots": PROTS, "arms": ARMS,
        "hist": {"lo": HIST_LO, "step": HIST_STEP, "n": HIST_N},
        "bin": os.path.basename(bin_path), "index": index,
        "seconds": round(time.time() - t0, 1),
    }
    with open(args.out, "w") as fh:
        json.dump(out, fh)
    summary = {k: v for k, v in out.items() if k not in ("index", "families", "fields", "arms", "file_sizes_at_measure")}
    print(json.dumps(summary, indent=1))


# ---------------------------------------------------------------- phase: report
def cell_stats(a, c):
    b = c * NFIELD
    n = a[b + F["n"]]
    if n == 0:
        return None
    mb, ms, md = a[b + F["sum_b"]] / n, a[b + F["sum_s"]] / n, a[b + F["sum_d"]] / n

    def var(lv, x, mu):
        """CR1 variance of the mean at cluster level lv: G/(G-1) * sum_g (S_g - n_g mu)^2 / n^2."""
        o = b + LOFF[lv]
        G = a[o]
        if G < 2:
            return float("nan"), int(G)
        S2, ngS = a[o + LEVEL_FIELDS.index("S%s2" % x)], a[o + LEVEL_FIELDS.index("ngS%s" % x)]
        ss = S2 - 2 * mu * ngS + mu * mu * a[o + 1]
        return G / (G - 1) * max(ss, 0.0) / (n * n), int(G)

    def se_all(x, mu):
        vm, Gm = var("m", x, mu)
        va, Ga = var("a", x, mu)
        vp, Gp = var("p", x, mu)
        if math.isnan(vm):
            se2 = float("nan")
        elif math.isnan(va) or math.isnan(vp):
            se2 = math.sqrt(vm)                     # one wallet: two-way collapses to the mint SE
        else:
            v2 = vm + va - vp
            if v2 <= 0:
                v2 = max(vm, va)                    # non-PSD case: the larger one-way variance
            se2 = math.sqrt(v2)
        return {"se_m": math.sqrt(vm) if not math.isnan(vm) else float("nan"),
                "se_a": math.sqrt(va) if not math.isnan(va) else float("nan"),
                "se_2w": se2, "G_m": Gm, "G_a": Ga, "G_p": Gp}

    sd = se_all("d", md)
    sb = se_all("b", mb)
    ss_ = se_all("s", ms)
    var_d = max(a[b + F["sumsq_d"]] / n - md * md, 0.0)
    n_sched = a[b + F["n_sched"]]
    return {
        "n": int(n), "G_m": sd["G_m"], "G_a": sd["G_a"], "G_p": sd["G_p"],
        "mean_b": mb, "mean_s": ms, "mean_d": md,
        "se_d": sd["se_2w"], "se_d_m": sd["se_m"], "se_d_a": sd["se_a"],
        "se_b": sb["se_2w"], "se_s": ss_["se_2w"], "sd_d": math.sqrt(var_d),
        "win_b": a[b + F["wins_b"]] / n, "win_s": a[b + F["wins_s"]] / n,
        "n_disc": int(a[b + F["n_disc"]]),
        "skip_rate": (a[b + F["n_skipped"]] / n_sched) if n_sched > 0 else float("nan"),
        "n_def": int(a[b + F["n_def"]]), "n_cens": int(a[b + F["n_cens"]]),
        "n_postc": int(a[b + F["n_postc"]]), "n_unpr": int(a[b + F["n_unpr"]]),
        "mean_b_strict": a[b + F["sum_b_strict"]] / n, "mean_s_strict": a[b + F["sum_s_strict"]] / n,
        "mean_d_strict": a[b + F["sum_d_strict"]] / n,
        "provisional": a[b + F["n_disc"]] < MIN_DISC,
    }


def hist_quantiles(h, c, qs=(0.10, 0.50, 0.90)):
    base = c * (HIST_N + 2)
    tot = sum(h[base:base + HIST_N + 2])
    if tot == 0:
        return None
    out = []
    for q in qs:
        target = q * tot
        acc = 0
        val = None
        for i in range(HIST_N + 2):
            acc += h[base + i]
            if acc >= target:
                if i == 0:
                    val = HIST_LO
                elif i == HIST_N + 1:
                    val = HIST_LO + HIST_STEP * HIST_N
                else:
                    val = HIST_LO + HIST_STEP * (i - 1) + HIST_STEP / 2
                break
        out.append(val)
    pos = sum(h[base + i] for i in range(1, HIST_N + 2) if HIST_LO + HIST_STEP * (i - 1) >= 0)
    return {"p10": out[0], "p50": out[1], "p90": out[2], "share_positive": pos / tot, "n": tot}


def f4(x):
    return "nan" if x is None or (isinstance(x, float) and math.isnan(x)) else f"{x:+.4f}"


def f4u(x):
    return "nan" if x is None or (isinstance(x, float) and math.isnan(x)) else f"{x:.4f}"


def cap_name(cap):
    return "uncapped" if cap is None else f"cap{cap}"


def arm_label(flow, window, cap):
    return (f"flow {'all-wallet' if flow == 'all' else 'net_lam_k'} · window {'since-last-chunk' if window == 'since' else 'slot'} · {cap_name(cap)}")


def phase_report(args):
    with open(args.measure) as fh:
        M = json.load(fh)
    bin_path = os.path.join(os.path.dirname(os.path.abspath(args.measure)), M["bin"])
    cells, hists = {}, {}
    with open(bin_path, "rb") as fb:
        for k, (off, ln) in M["index"]["cells"].items():
            fb.seek(off)
            a = array.array("d")
            a.frombytes(fb.read(8 * ln))
            cells[tuple(k.split("|"))] = a
        for k, (off, ln) in M["index"]["hists"].items():
            fb.seek(off)
            h = array.array("i")
            h.frombytes(fb.read(4 * ln))
            hists[tuple(k.split("|"))] = h
    mem_guard("report:loaded")
    counts = M["counts"]
    scan = M["scan"]
    sc = scan["counts"]
    stats = {}
    for key, a in cells.items():
        for c in range(NCOMBO):
            st = cell_stats(a, c)
            if st is not None:
                stats[key + (c,)] = st

    def combos_for(size, prot, flow, window, cap):
        si = SIZES.index(size); pi = PROTS.index(prot); ai = arm_idx(flow, window, cap)
        return [(fam, combo_idx(si, fi, pi, ai)) for fi, fam in enumerate(FAM_NAMES)]

    def tie_set(entries):
        """entries: list of (label, mean, se). Members not separable from the largest mean at 2 SE
        (conservative unpaired combination sqrt(se_i^2 + se_top^2)). Returns the set and its
        mean range; it names no leader."""
        ok = [e for e in entries if not math.isnan(e[2])]
        if not ok:
            return [], None
        top = max(ok, key=lambda e: e[1])
        ts = [e for e in ok if top[1] - e[1] <= 2.0 * math.sqrt(e[2] ** 2 + top[2] ** 2)]
        lo = min(e[1] for e in ts)
        return [e[0] for e in ts], (lo, top[1])

    def cens_share(u, lane, fam, flow, window, cap, size=1.0, prot=False):
        c = combo_idx(SIZES.index(size), FAM_NAMES.index(fam), PROTS.index(prot), arm_idx(flow, window, cap))
        st = stats.get((u, lane, "all", "1", c))
        return None if st is None else (st["n_cens"], st["n"])

    L, T = [], []
    # ------------------------------------------------ RESULT.md
    L.append("# Exit replay: the target's exit schedules with and without his skip rule, on follow-list trades\n")
    L.append(f"Generated {M['generated_utc']} (v2 script, full pass over every rows file that can have a tail). "
             "**EXPLORATORY** (`PRE_REGISTRATION.md` §8.1 / §6.1, `TAILS_ANALYSIS_PLAN.md` §1a). Nothing here may change the live engine.\n")
    if args.subset_note:
        L.append(f"> **{args.subset_note}**\n")
    # the censoring facts the summary must carry
    cs_lines = []
    for u in ("deployed", "split"):
        for lane in ("W", "C"):
            parts = []
            for fam in ("twap", "17x5_15", "20x5", "40late", "hold5"):
                r_ = cens_share(u, lane, fam, "all", "since", None)
                if r_ is not None:
                    parts.append(f"{fam} {r_[0]}/{r_[1]}")
            if parts:
                cs_lines.append(f"{u}·{lane}: " + ", ".join(parts))
    L.append("## Plain-language summary\n")
    L.append(
        "**What is compared.** For every trade our follow list would have copied — a tracked wallet's buy "
        "(lane W) or a tracked creator's launch (lane C) — we pretend to buy 1, 2 or 3 SOL immediately behind "
        "it (fill position 1; position 2 as a sensitivity), through pump.fun's bonding curve with its 1.25% fee "
        "per side and the study's tips. We then sell that position two ways on the same recorded price path "
        "(the row's 21 slots plus its 70-slot tail: 91 slots, about 36 seconds):\n\n"
        "1. **Base** — the target wallet's decoded exit schedules, as fixed slot clocks: a 35%/40% quick sale "
        "in the buy's own slot (or the next) and the rest ~10 slots later; a sell-everything-or-hold checkpoint at "
        "T+5 followed by a TWAP or a 30/30/rest; the 30/17/17/17/17/rest TWAP at T+10/19/28/39/49/58; the 40/20/20/rest, 20×5, 17×5+15, "
        "35/60/rest, 40/30/rest, 60/rest and 35/30/30/rest ladders at their median offsets; plus our own "
        "plain holds (sell all at slot 1, 5, 6, 7) for reference. The target has no stop-loss, so the faithful "
        "base has none; a variant that bails out when the lead wallet or the creator sells ≥ 0.5 SOL is shown "
        "beside it and is **ours, not his**.\n"
        "2. **Base + skip** — the same clock, but at each scheduled sale the sale is *postponed* when the market "
        "price is ≥ 1.10× what it was at the previous sale (first sale: the slot before) **or** net buying is "
        "positive. It is re-checked one tick later and the schedule resumes when the condition fails; later sales "
        "keep their spacing from the postponed one. The skip only ever delays a sale — it never sells early, and "
        "the T+5 dump-or-hold verdict is taken on time and never postponed (only the resulting sale can be). "
        "Two readings of \"net buying is positive\" are run: **since the previous sale** (the target's own form, "
        "cumulative) and **in the slot being decided** (\"the buying has faded\" read literally, the live engine's "
        "pre-registered form). Three deferral limits each: postpone as long as the condition holds, up to slot 90 "
        "(the user's \"until the buying fades\"); at most once; at most twice.\n\n"
        "**What the number means.** Every figure is **SOL of profit per SOL entered** (so +0.02 on a 1 SOL "
        "entry is +0.02 SOL). The headline per cell is the **difference** (base + skip) − (base) on the same "
        "trades, its standard error clustered two-way on the tracked wallet and on the coin, how many trades the "
        "skip actually changed (\"discordant\"), and the spread of that difference across the changed trades. A "
        "difference within 2 SE of zero is a tie. A cell with fewer than 30 discordant trades is provisional and is not ranked.\n\n"
        "**Read this first.** With the target's cumulative flow window the uncapped arm is not \"until the buying "
        "fades\" on most multi-chunk trades: once net buying since the last sale is positive it tends to stay "
        "positive, so the sale is pushed to the 90-slot end of the recording. On those trades the uncapped "
        "difference is *hold-to-slot-90 minus the ladder*. The share of trades censored that way (all-wallet flow, "
        "since-window, uncapped, 1 SOL, position 1): " + ("; ".join(cs_lines) if cs_lines else "n/a") + ". "
        "The slot-window arm is the one that expresses \"postpone while this slot still shows net buying\".\n")
    # computed bottom line over the headline cells (faithful, all-wallet, 1 SOL, position 1)
    pos_cells, neg_cells, n_cells, n_ranked = [], [], 0, 0
    for u in UNIVERSES:
        for lane in ("W", "C"):
            for window in WINDOWS:
                for cap in CAPS:
                    for fam, c in combos_for(1.0, False, "all", window, cap):
                        st = stats.get((u, lane, "all", "1", c))
                        if st is None:
                            continue
                        n_cells += 1
                        if st["provisional"] or math.isnan(st["se_d"]):
                            continue
                        n_ranked += 1
                        lab = (f"{u}·{lane}·{window}·{cap_name(cap)}: `{fam}` {f4(st['mean_d'])} ± {f4u(2 * st['se_d'])} "
                               f"(n {st['n']}, disc {st['n_disc']}, share+ ")
                        hq = hist_quantiles(hists[(u, lane, "1")], c) if (u, lane, "1") in hists else None
                        lab += (f"{hq['share_positive']:.2f})" if hq else "n/a)")
                        if st["mean_d"] - 2 * st["se_d"] > 0:
                            others = []
                            for u2 in UNIVERSES:
                                if u2 == u:
                                    continue
                                s2 = stats.get((u2, lane, "all", "1", c))
                                if s2 is not None:
                                    others.append(f"{u2} {f4(s2['mean_d'])} ± {f4u(2 * s2['se_d'])}{' prov' if s2['provisional'] else ''}")
                            pos_cells.append(lab + " — same family and arm on the other universes: " + ("; ".join(others) if others else "none"))
                        elif st["mean_d"] + 2 * st["se_d"] < 0:
                            neg_cells.append(lab)
    L.append(f"**Bottom line (computed from the tables below).** Of {n_cells} family × arm cells on the faithful base at 1 SOL, "
             f"position 1, all-wallet flow ({n_ranked} of them with ≥ 30 discordant trades and therefore ranked), "
             f"**{len(pos_cells)} are separated above zero** at 2 two-way clustered SEs and **{len(neg_cells)} below zero**; every other "
             f"cell is a tie with zero. Under no effect at all, about {0.05 * n_ranked:.0f} of {n_ranked} cells would separate by chance at this "
             f"threshold (fewer, since the cells are strongly correlated), so a positive cell counts only if the same family and arm "
             f"repeats across the three universes.\n")
    L.append("Separated above zero:\n")
    L.extend([f"- {x}" for x in pos_cells] or ["- none"])
    L.append("\nSeparated below zero:\n")
    L.extend([f"- {x}" for x in neg_cells] or ["- none"])
    L.append("")
    L.append("## Data actually used\n")
    files_rows = [os.path.basename(p) for p in M["rows_files"]]
    files_tails = [os.path.basename(p) for p in M["tails_files"]]
    L.append(f"- Rows files ({len(files_rows)}): `{files_rows[0]}` … `{files_rows[-1]}`; tails files ({len(files_tails)}): `{files_tails[0]}` … `{files_tails[-1]}`. "
             f"The last rows and tails files were still being written by the scorer; they were read to their size at scan time "
             f"(rows {scan.get('file_sizes_at_scan', {}).get(files_rows[-1], '?'):,} B, tails {scan.get('file_sizes_at_scan', {}).get(files_tails[-1], '?'):,} B) "
             f"and a truncated final line is counted (`rows_bad_json_lines` {sc.get('rows_bad_json_lines', 0)}, `tails_bad_json_lines` {sc.get('tails_bad_json_lines', 0)}).")
    L.append(f"- Row lines read in the scan: {sc.get('row_lines', 0):,}; in scope (pump_curve, SOL, not holder-reward, sim present): "
             f"{sc.get('rows_in_scope', 0):,}; with a joinable tail: **{sc.get('rows_in_scope_joinable', 0):,}** "
             f"(join rate {100.0 * sc.get('rows_in_scope_joinable', 0) / max(1, sc.get('rows_in_scope', 1)):.1f}%); "
             f"in scope but no tail: {sc.get('rows_in_scope_no_tail', 0):,} (of which inside the hibernation window {sc.get('rows_no_tail_in_hibernation_window', 0):,}; the rest are rows before the first tail, the last ~36 s of the live file, and broken/voided tails).")
    L.append(f"- Excluded: venue ≠ pump_curve {sc.get('excluded_venue', 0):,}; non-SOL quote {sc.get('excluded_non_sol', 0):,}; "
             f"holder-reward {sc.get('excluded_holder_reward', 0):,}; null sim {sc.get('excluded_null_sim', 0):,}.")
    L.append(f"- Tail lines: {sc.get('tail_lines', 0):,}; pump-curve tails {sc.get('tail_keys', 0):,} (with a completion slot inside the window {sc.get('tail_pump_with_complete_slot', 0):,}); bad header {sc.get('tail_bad_header', 0)}; bad vector length "
             f"{sc.get('tail_bad_vector', 0)}; duplicate keys {sc.get('tail_duplicate_key', 0)}; duplicate row keys {sc.get('row_duplicate_key', 0)}.")
    L.append(f"- In-scope joinable slot range {scan.get('slot_min')}–{scan.get('slot_max')}; median (the split boundary): **{scan['median_slot']}**; trigger time span "
             f"{scan.get('ts_min')}–{scan.get('ts_max')} (unix s).")
    L.append(f"- Universe rows replayed: **{M['rows_replayed']:,}** — by universe×lane: "
             + ", ".join(f"{k} {v}" for k, v in sorted(M["rows_by_universe_lane"].items()))
             + "; distinct mints: " + ", ".join(f"{k} {v}" for k, v in sorted(M["mints_by_universe_lane"].items()))
             + "; distinct wallets/creators: " + ", ".join(f"{k} {v}" for k, v in sorted(M["addrs_by_universe_lane"].items())) + ".")
    L.append(f"- Universe rows whose tail never arrived in these files: {counts.get('universe_rows_without_tail_at_end', 0)} "
             f"(of which in the hibernation window {counts.get('universe_rows_no_tail_in_hibernation_window', 0)}); "
             f"tails with no pending universe row {counts.get('tails_without_pending_row', 0):,} (non-universe rows, expected).")
    L.append(f"- Joined universe rows with a completion slot inside 0..90: {counts.get('joined_rows_with_complete_slot', 0)} "
             f"(within 0..20: {counts.get('joined_rows_complete_within_20', 0)}; by universe×lane: "
             + ", ".join(f"{k} {v}" for k, v in sorted(M.get("complete_rows_by_universe_lane", {}).items()))
             + f"). Sales at or after it are priced on the frozen final reserves, as the reference does; the `postc` column counts trades with such a sale in either arm and `diff_strict` re-books them as stranded. "
             f"Rows with a zero-reserve slot: {counts.get('joined_rows_zero_reserve_slot', 0)}. Fill impossible (no tokens): {counts.get('fill_impossible', 0)}. "
             f"Rows past their cluster's expected count: {counts.get('rows_beyond_expected_cluster_count', 0)}; mint partials folded at the end: {counts.get('mint_partials_folded_at_end', 0)}.")
    L.append(f"- Deployed follow list: `generated_at` {scan['follow_meta'].get('generated_at')} at slot {scan['follow_meta'].get('slot')} (the snapshot embedded in scan.json); "
             f"split universe: registry ∪ archive ({sc.get('registry_union_entries', 0):,} entries, {sc.get('archive_lines', 0):,} archive lines), "
             f"registered before the median, ≥ {scan['min_mints']} distinct MINTS on triggers after it — "
             f"unregistered second-half wallets {sc.get('second_half_addr_unregistered_wallet', 0)}, creators {sc.get('second_half_addr_unregistered_creator', 0)}; "
             f"registered after the median: wallets {sc.get('second_half_addr_registered_after_median_wallet', 0)}, creators {sc.get('second_half_addr_registered_after_median_creator', 0)}; "
             f"below the mint floor: wallets {sc.get('second_half_addr_below_mint_floor_wallet', 0)}, creators {sc.get('second_half_addr_below_mint_floor_creator', 0)}; "
             f"members: wallets {sc.get('lane_w_split_members', 0)}, creators {sc.get('lane_c_split_members', 0)}.")
    L.append("- **Three universes.** `deployed` = the live follow list on every joinable row (what the user asked for; **circular**: the list was selected on these very rows). "
             "`deployed_2h` = the same list on second-half rows only (the like-for-like row set for the split universe, so that universe selection is not confounded with time period). "
             "`split` = wallets/creators registered before the median slot, scored on second-half rows only, ≥ 5 second-half mints (out of sample for the registration, still in-sample for the row set).\n")

    L.append("## Biases carried by every figure\n")
    L.append("- **Tails cover ~21 h of the rows' ~5 days** (tails began 2026-09-13 14:59:44 UTC; this pass ends at the scan time) and a *later* slice, so regime drift between the row-only and tail eras is uncontrolled.")
    L.append("- **Broken tails (~1%) and gap-voided tails are absent**, not zero: a row without a tail is one whose later slots were not fully observed. The 2026-09-14 01:24–02:54 UTC hibernation voided a block of tails (slots 446850342–446867724).")
    L.append("- **The study is still running** (stop 2026-09-16 17:52 UTC): this is an interim look on partial data, and the live follow list keeps being rewritten by the scorer (the snapshot used is named above).")
    L.append("- **Completion.** A sale at or after a coin's `complete_slot` is priced on the tail's frozen final reserves — the reference simulators' convention (`curve.rs:1644-1663` refuses a sale only when the pool cannot hold the position; `tail.rs:326-330` holds vs/vt at the final state). Migration to PumpSwap is not modelled, so this values stranded tokens at the completion price. The opposite convention (tokens worthless at completion) is `diff_strict`; it biases *against* the arm that holds longer, i.e. against the skip, on exactly the strongest trades. Both are printed; `postc` says how many trades it touches.")
    L.append("- **Flow windows.** `since` nets the flow from the slot after the previous landed sale (first sale: from slot 1) through the slot decided — the target's form; once positive it can stay positive after buying has faded, so the uncapped `since` arm holds to slot 90 on the `cens` share of trades. `slot` nets only the slot being decided. The 90-slot clamp censors both (`cens`).")
    L.append("- **The all-wallet flow sits on the row's sol6 grid** (`buys_all_k`, `sells_all_k` are lamports rounded to 1e-6 SOL, `recorder.rs:1156`, the same grid the live engine reads, `exit_engine.rs` header); a net flow within ~1e-6 SOL of zero can round to the other sign of the exact lamport net. The `net_lam_k` arm is integer lamports and exact.")
    L.append("- **The price test is exact**: `10·vs_k·vt_ref ≥ 11·vs_ref·vt_k` on the stored integer reserves, the integer form of `price_end_k ≥ 1.10 × price_end_ref` (`price_end_k` is `vs/vt` by definition, `curve.rs:259-265`, `:1432`, `tail.rs:242`).")
    L.append("- The base schedules are the blueprint's **p50 offsets** (half slots rounded half up), not the target's adaptive checkpoints; the dump checkpoint's continuation (TWAP or hold-then-30/30/rest) is our pairing of two blueprint-documented schedules, since the blueprint does not say which follows a passed checkpoint.")
    L.append("- Quick-family chunks at T+0 are never skipped (there is no slot before the fill and slot 0's flow includes trades ahead of our fill), and the first chunk's price reference is held while it is deferred (`exit_engine.rs` module header and `:665-672`, the pinned interpretation).")
    L.append("- **Standard errors** are CR1, clustered two-way on the tracked wallet/creator and the coin (mint): `V = V_mint + V_wallet − V_pair`; when that is not positive the larger one-way variance is used, and with a single wallet in the cell the mint SE stands alone. The one-way mint and wallet SEs are printed beside it. Cells with few wallets (tier cuts) are where the wallet clustering widens the most.\n")

    # ------------------------------------------------ headline tables
    L.append("## Headline: the difference the skip makes, per family (faithful base, position 1, tier = all, all-wallet flow)\n")
    L.append("Columns: base P&L/SOL, base+skip P&L/SOL, **diff** ± 2 two-way clustered SE, then the one-way ±2SE on mint / on wallet, n, "
             "clusters (mints / wallets), win rates, skip-fire rate (share of scheduled chunks postponed at least once), discordant trades, "
             "share of discordant trades with a positive diff, diff p10/p50/p90 and sd among discordant trades, censored trades, trades with a "
             "post-completion sale, and the diff under the strict completion convention. `prov` = fewer than 30 discordant trades (not ranked). "
             "`sep0` = the diff is separated from zero at 2 two-way SEs (+ / −).\n")
    HDR = ("| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |")
    SEP = "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    for u in UNIVERSES:
        for lane in ("W", "C"):
            for prot in PROTS:
                for flow in FLOWS:
                    for window in WINDOWS:
                        for cap in CAPS:
                            for size in SIZES:
                                key = (u, lane, "all", "1")
                                rows_out = []
                                for fam, c in combos_for(size, prot, flow, window, cap):
                                    st = stats.get(key + (c,))
                                    if st is None:
                                        continue
                                    hq = hist_quantiles(hists[(u, lane, "1")], c) if (u, lane, "1") in hists else None
                                    rows_out.append((fam, c, st, hq))
                                if not rows_out:
                                    continue
                                hdr = (f"### {u} · lane {lane} · {'protected (ours)' if prot else 'faithful (no protection)'} · "
                                       f"{arm_label(flow, window, cap)} · {size:.0f} SOL\n")
                                block = [hdr, HDR, SEP]
                                entries = []
                                for fam, c, st, hq in rows_out:
                                    sep = ""
                                    if not math.isnan(st["se_d"]) and not st["provisional"]:
                                        if st["mean_d"] - 2 * st["se_d"] > 0:
                                            sep = "sep0+"
                                        elif st["mean_d"] + 2 * st["se_d"] < 0:
                                            sep = "sep0−"
                                    flag = "prov" if st["provisional"] else sep
                                    block.append(
                                        f"| {fam} | {f4(st['mean_b'])} | {f4(st['mean_s'])} | **{f4(st['mean_d'])}** | {f4u(2 * st['se_d'])} | "
                                        f"{f4u(2 * st['se_d_m'])} | {f4u(2 * st['se_d_a'])} | {st['n']} | {st['G_m']}/{st['G_a']} | {st['win_b']:.2f} | {st['win_s']:.2f} | "
                                        f"{st['skip_rate']:.2f} | {st['n_disc']} | {hq['share_positive']:.2f} | "
                                        f"{f4(hq['p10'])} | {f4(hq['p50'])} | {f4(hq['p90'])} | {st['sd_d']:.4f} | {st['n_cens']} | {st['n_postc']} | {f4(st['mean_d_strict'])} | {flag} |"
                                        if hq else
                                        f"| {fam} | {f4(st['mean_b'])} | {f4(st['mean_s'])} | **{f4(st['mean_d'])}** | {f4u(2 * st['se_d'])} | "
                                        f"{f4u(2 * st['se_d_m'])} | {f4u(2 * st['se_d_a'])} | {st['n']} | {st['G_m']}/{st['G_a']} | {st['win_b']:.2f} | {st['win_s']:.2f} | "
                                        f"{st['skip_rate']:.2f} | {st['n_disc']} | - | - | - | - | {st['sd_d']:.4f} | {st['n_cens']} | {st['n_postc']} | {f4(st['mean_d_strict'])} | {flag} |")
                                    if not st["provisional"]:
                                        entries.append((fam, st["mean_d"], st["se_d"]))
                                ts, rng = tie_set(entries)
                                if ts:
                                    block.append(f"\nDiff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, "
                                                 f"conservative unpaired SE): {{{', '.join(ts)}}} — {len(ts)} of {len(entries)} ranked families; "
                                                 f"means inside the set span {f4(rng[0])} … {f4(rng[1])}.\n")
                                else:
                                    block.append("\nNo family has ≥ 30 discordant trades in this cell: nothing ranked.\n")
                                T.extend(block)
                                if flow == "all" and not prot and size == 1.0:
                                    L.extend(block)
                                    L.append("")

    # ------------------------------------------------ circular vs second-half vs split
    L.append("## Circular vs second-half vs split, side by side (faithful, 1 SOL, position 1, all-wallet flow)\n")
    L.append("Diff ± 2 two-way SE (n, discordant). `deployed_2h` and `split` score the same second-half row window, so their gap is universe selection alone; `deployed` vs `deployed_2h` is the time-period effect.\n")
    for window in WINDOWS:
        for cap in CAPS:
            L.append(f"### window {window} · {cap_name(cap)}\n")
            L.append("| lane | family | deployed | deployed_2h | split |")
            L.append("|---|---|---|---|---|")
            for lane in ("W", "C"):
                for fam, c in combos_for(1.0, False, "all", window, cap):
                    cells_row = []
                    any_ = False
                    for u in UNIVERSES:
                        st = stats.get((u, lane, "all", "1", c))
                        if st is None:
                            cells_row.append("-")
                        else:
                            any_ = True
                            cells_row.append(f"{f4(st['mean_d'])}±{f4u(2 * st['se_d'])} ({st['n']}, {st['n_disc']}{', prov' if st['provisional'] else ''})")
                    if any_:
                        L.append(f"| {lane} | {fam} | " + " | ".join(cells_row) + " |")
            L.append("")

    # ------------------------------------------------ tier cuts
    for window in WINDOWS:
        L.append(f"## Tier cuts (all-wallet flow, window {window}, uncapped, faithful base, 1 SOL, position 1)\n")
        L.append("Diff ± 2 two-way SE per family, by the registry tier of the tracked wallet / creator: n, discordant; `prov` marks < 30 discordant trades. A tier with one wallet carries the mint SE only.\n")
        for u in UNIVERSES:
            for lane in ("W", "C"):
                tiers = sorted({k[2] for k in cells if k[0] == u and k[1] == lane and k[3] == "1"})
                if not tiers:
                    continue
                L.append(f"### {u} · lane {lane}\n")
                L.append("| family | " + " | ".join(tiers) + " |")
                L.append("|---|" + "---|" * len(tiers))
                for fam, c in combos_for(1.0, False, "all", window, None):
                    cells_row = []
                    for tier in tiers:
                        st = stats.get((u, lane, tier, "1", c))
                        if st is None:
                            cells_row.append("-")
                        else:
                            cells_row.append(f"{f4(st['mean_d'])}±{f4u(2 * st['se_d'])} n{st['n']} w{st['G_a']} d{st['n_disc']}{' prov' if st['provisional'] else ''}")
                    L.append(f"| {fam} | " + " | ".join(cells_row) + " |")
                L.append("")
    # ------------------------------------------------ position 2 and sizes
    L.append("## Position-2 and size sensitivity (all-wallet flow, since-window, uncapped, faithful base, tier = all)\n")
    L.append("| universe | lane | family | pos1 1 SOL | pos2 1 SOL | pos1 2 SOL | pos1 3 SOL |")
    L.append("|---|---|---|---|---|---|---|")

    def fmt(st):
        return "-" if st is None else f"{f4(st['mean_d'])}±{f4u(2 * st['se_d'])} ({st['n']}, {st['n_disc']}{', prov' if st['provisional'] else ''})"

    for u in UNIVERSES:
        for lane in ("W", "C"):
            for fi, fam in enumerate(FAM_NAMES):
                ai = arm_idx("all", "since", None)
                c1 = combo_idx(0, fi, 0, ai); c2 = combo_idx(1, fi, 0, ai); c3 = combo_idx(2, fi, 0, ai)
                s1 = stats.get((u, lane, "all", "1", c1)); s2 = stats.get((u, lane, "all", "2", c1))
                s12 = stats.get((u, lane, "all", "1", c2)); s13 = stats.get((u, lane, "all", "1", c3))
                if s1 is None and s2 is None:
                    continue
                L.append(f"| {u} | {lane} | {fam} | {fmt(s1)} | {fmt(s2)} | {fmt(s12)} | {fmt(s13)} |")
    L.append("")
    # ------------------------------------------------ base level tie sets
    L.append("## Base-level tie sets (which exit families are indistinguishable on P&L/SOL, faithful, 1 SOL, position 1)\n")
    L.append("Conservative unpaired 2-SE tie set (two-way clustered) on the **base** P&L/SOL and on the **base+skip (all-wallet, since, uncapped)** P&L/SOL. "
             "The set is the honest reading of the row; no member is named a winner. Families with n < 30 are left out.\n")
    for u in UNIVERSES:
        for lane in ("W", "C"):
            key = (u, lane, "all", "1")
            eb, es = [], []
            for fam, c in combos_for(1.0, False, "all", "since", None):
                st = stats.get(key + (c,))
                if st is None or st["n"] < 30:
                    continue
                eb.append((fam, st["mean_b"], st["se_b"]))
                es.append((fam, st["mean_s"], st["se_s"]))
            tb, rb = tie_set(eb)
            tsk, rs = tie_set(es)
            if eb:
                L.append(f"- **{u} · lane {lane}** — base: tie set {{{', '.join(tb)}}} of {len(eb)}, means {f4(rb[0])} … {f4(rb[1])}; "
                         f"base+skip: tie set {{{', '.join(tsk)}}} of {len(es)}, means {f4(rs[0])} … {f4(rs[1])}.")
    L.append("")
    L.append("## Data facts, deviations from the task spec, and interpretation choices\n")
    hr = sc.get("excluded_holder_reward", 0); rl = max(1, sc.get("row_lines", 1))
    L.append(f"- **Holder-reward coins are {hr:,} of {rl:,} row lines ({100.0 * hr / rl:.1f}%)** in this window and are excluded as the spec asks; "
             f"non-pump venues are {sc.get('excluded_venue', 0):,} ({100.0 * sc.get('excluded_venue', 0) / rl:.1f}%). The in-scope share is far below the raw row count.")
    L.append("- **The uncapped since-window arm is mostly the 90-slot clamp on multi-chunk ladders** (see the summary's censored shares and the `cens` column). The `slot` window is the arm that isolates \"buying has faded this slot\"; cap 1 with either window isolates one deferral.")
    L.append("- **The dump-or-hold checkpoint is decided at T+5 and never deferred**; only its 100% sale passes through the overlay (which then re-checks at T+6, T+7, …). A passed checkpoint is not a landed chunk: the next sale (T+10 on `dump_twap`, T+19 on `dump_h30`) is the ladder's *first* chunk, anchored on `price_end_{k−1}` with flow since the fill, like every other family's first chunk. The bounded-test build deferred the verdict itself and could sell everything at T+6 where the base laddered — an early sale the overlay must never make (`exit_engine.rs:1474` invariant); that is fixed here.")
    L.append("- **The first chunk's price reference is held while it is deferred** (`price_end` at the slot before it first came due; `exit_engine.rs:665-672`). For the plain holds this makes \"≥ 1.10× the slot-0 close\" a hold condition for as long as the price stays there.")
    L.append("- **A T+0 quick chunk is never skipped**: there is no slot −1 to anchor on and slot 0's flow vectors include trades ahead of our fill (`exit_engine.rs:786-797`: the replay reports nothing at k = 0).")
    L.append("- **Base schedules are the blueprint's p50 offsets, half slots rounded half up** (`exit_classes.*.offsets_p50`, `schedule_after_quick_chunk`, `timeout.final_chunk_p50_p90_max`): TWAP 10/19/28/39/49/58; 40late 7/13/19/28 (18.5 → 19; the blueprint's final 28 is also the timeout block's p50 for 40/20/20/20, whereas `ANALYSIS_REPORT.md:205`'s \"+7,+6,+5,+5\" would give 23 — gap medians do not add to the median of the sum; the blueprint's offset is used as the spec says); 20x5 13/20/29/35/42 (28.5 → 29, 41.5 → 42 = the timeout block's 42); 17x5+15 18/27/35/43/51/60; 35/rest → 0/10, 40/rest → 0/11, 35/60/rest → 0/11/19, 40/30/rest → 0/14/22, 60/rest → 11/16 (15.5 → 16), 35/30/30/rest → 0/19/29/39 (the `hold_then_30_30_rest` offsets). The target's clock is +8 chained with jitter; the p50 gaps of 9–11 embed his skips, so the base already carries some of his holding.")
    L.append("- **The dump checkpoint's continuation is our pairing.** The blueprint documents the T+5/6 dump-or-hold rule and, separately, the schedules that exist; it does not say which schedule follows a passed checkpoint. `dump_twap` (TWAP) and `dump_h30` (hold-then-30/30/rest at 19/29/39) are both reported. The checkpoint reads the live price / entry (< 1.14) and `positions[P].F5_lam` (< 2 SOL, non-affiliated, the reference simulator's `f5_lam`).")
    L.append("- **Chunk arithmetic is the target's** (`unit = R // 100`, chunk = `unit × P`), not the reference simulator's `int(t_us × frac)` (`curve.rs:1689`); the two differ by < 100 raw token units per chunk. The refcheck's ladder comparison uses the reference's sizing, so it gates the carried-position arithmetic, not the chunk rounding.")
    L.append("- **Protection (ours) from slot 1**: the engine's replay reports nothing sold in the fill slot (`exit_engine.rs:786-797` `slot_obs` `after_fill`, `:641-643`), because the row's slot-0 vectors cover the whole trigger slot including sells ahead of our fill. A lead/creator sell between the trigger and our fill in slot 0 is therefore ignored by this variant.")
    L.append("- **Two clocks in the recorder**: rows rotate on their own schedule and tails on theirs, so the measure pass ingests every rows file before any tails file rather than merging by timestamp.")
    L.append("- **The follow list is rewritten by the scorer during the run**; the scan embeds the snapshot it used in `scan.json`, and the measure pass reads only that snapshot.")
    L.append("- **Split universe**: the median is computed over the in-scope joinable rows of the files passed (DAY5_EXECUTION_PLAN.md C trap 2), and membership counts distinct mints (trap 1). The split universe's second-half window is the same as `deployed_2h`'s.")
    L.append("- `skip rate` counts chunks postponed at least once over chunks that came due (a passed checkpoint is not a chunk); `disc` counts trades whose sale list (slot, tokens) differs between the two arms; `cens` counts trades in which any deferral or chunk was cut to slot 90; `postc` counts trades with a sale at or after the completion slot in either arm.")
    L.append("")
    L.append("## Review findings: what was verified against the sources, and what changed in v2\n")
    L.append("Every finding was re-checked against the file and line it cites before anything was changed. \"Confirmed\" means the cited code says what the finding says.\n")
    L.append("| # | Finding (lens, severity) | Verdict | Evidence checked | What v2 does |")
    L.append("|---|---|---|---|---|")
    L.append("| 1 | Completion gate is not the reference's convention and biases the skip arm on the strongest trades (arithmetic, major) | **Confirmed** | `curve.rs:1660-1663` `Position::sell` refuses a sale only when `live()` is `None`; `study_v3.py:388-395` the same; `tail.rs:326-330` holds `vs_end_k`/`vt_end_k`/`price_end_k` at the final state after `complete_slot`. Data: the first tails file has 21 of 6,391 pump tails with a `complete_slot`; the sampled ones completed at k = 0 with reserves 115.005 SOL / 279.9 M tokens — priceable, so the reference sells there while the v1 gate booked −1.0011 on every arm. The full pass has 1,056 such tails. | Gate removed; a post-completion sale is priced on the frozen reserves as the reference does. The strict convention is kept as `diff strict` beside every `diff`, with `postc` = trades it touches, and its bias direction is stated. |")
    L.append("| 2 | The refcheck establishes agreement only at r5 resolution and only for single-sale policies (arithmetic, minor) | **Confirmed** | `recorder.rs:1150` `r5`; v1 compared flip/hold5/hold10/oracle only. | The refcheck now also reproduces the row's stored multi-sale `ladder` (`study_v3.py:500-552`, reference `int(t_us × frac)` sizing) through this script's `live()`/sell arithmetic: 18,000 comparisons, 3,600 ladder (513 with ≥ 2 sales), **0 mismatches**. Identity beyond r5 rests on the reviewer's `review_carry_check.py` (bit-exact vs `study_v3.simulate`), whose arithmetic this build did not change. |")
    L.append("| 3 | The all-wallet flow arm decides on the micro-SOL grid (arithmetic, minor) | **Confirmed** | `recorder.rs:1156` `sol6`, `:1291-1292`; `tail.rs:275-301`; no `buys_all_lam_k` on the row (`recorder.rs:1883`); the live engine reads the same grid (`exit_engine.rs` header). | Stated in the biases; the exact `net_lam_k` arm is reported beside it. |")
    L.append("| 4 | The price test is the only float comparison on a decision boundary (arithmetic, minor) | **Confirmed** | `curve.rs:259-265` `price = vs / vt`; `curve.rs:1432`, `tail.rs:242`. | Integer form `10·vs_k·vt_ref ≥ 11·vs_ref·vt_k`; `invariant_check.json` agrees with the float form on 200,000 random draws away from ties. |")
    L.append("| 5 | Chunk sizing is the blueprint's, not the simulator's (arithmetic, minor) | Confirmed as a design choice | blueprint `chunk_arithmetic`; `curve.rs:1688-1690`; < 100 raw units apart. | No change; stated. |")
    L.append("| 6 | \"Protected from slot 1\" was not established by the citation (arithmetic, minor) | **Confirmed** (citation) | `exit_engine.rs:786-797` `slot_obs` `after_fill` zeroes k = 0 lead/creator sells; `:641-643`. | Citation corrected; the choice and what it ignores are stated. |")
    L.append("| 7 | The overlay on the dump checkpoint made the skip arm sell EARLIER than the base (schedule, major) | **Confirmed** | v1 `:374-400` deferred the verdict and re-evaluated it at the deferred slot; the reviewer's synthetic scenario dumped 100% at T+6 while the base laddered from T+10; `exit_engine.rs:1474` asserts `sold_through(skip) ≤ sold_through(base)`; blueprint: \"there is never an early sell\". | Verdict decided at T+5, never deferred; only a dump verdict's sale passes through the overlay; a passed checkpoint is not a chunk. `invariant_check.json`: the scenario no longer sells early on any arm; 129,600 randomized family × protection × arm replays with 0 early sales, all fully sold by 90. |")
    L.append("| 8 | The uncapped since-landed arm is hold-to-90 on most ladder trades; no arm had the engine's per-slot window (schedule, major) | **Confirmed** | v1 tables: deployed-W twap 81/96 censored; `exit_engine.rs:236-244` `FlowWindow::Slot` (\"Pre-registered for H2\") beside `SinceLastChunk`; `:675-679`. | A `flow_window` axis (`since`, `slot`) × flow arm × cap; the summary states the censored shares and names the slot arm as the literal \"until the buying fades\". |")
    L.append("| 9 | SEs clustered on mint only; the wallet is the other, more concentrated cluster (schedule, major) | **Confirmed** | `DAY5_EXECUTION_PLAN.md:96` prescribes two-way; v1 subset split-W 40 rows / 27 mints / 6 wallets. | Three cluster levels (mint, wallet/creator, pair); the two-way CR1 SE drives every flag and tie set; both one-way SEs printed. |")
    L.append("| 10 | Circular and split universes compared on different row sets (schedule, minor) | **Confirmed** | v1 `:896-904`. | `deployed_2h` universe added and shown side by side. |")
    L.append("| 11 | A passed dump checkpoint was treated as a landed chunk (schedule, minor) | **Confirmed** | v1 `:395-407`. | A passed checkpoint anchors nothing and resets no window. |")
    L.append("| 12 | Half-slot p50 offsets rounded inconsistently; 40late's final differs between sources (schedule, minor) | **Confirmed** | blueprint `late60` [11, 15.5], `40late` [7, 13, 18.5, 28], `20x5` [13, 20, 28.5, 35, 41.5], timeout finals 42 / 28; `ANALYSIS_REPORT.md:205` \"+7,+6,+5,+5\". | Round half up everywhere: late60 11/16, 40late 7/13/19/28, 20x5 13/20/29/35/42; 23-vs-28 named; the blueprint's offset used as the spec says. |")
    L.append("| 13 | The multi-sale carry was not cross-checked (schedule, minor) | **Confirmed** (= #2) | as #2 | as #2. |")
    L.append("| 14 | Tie sets named a leader; no `conf` tier; sd / share-positive not printed (schedule, minor) | **Confirmed** | v1 `:1264-1265`, `:898-903`, `:1009`, `:1041`. | No leader named (set + mean range); `conf` tier everywhere; `d sd` and `share+` columns. |")
    L.append("\nFound while building v2, not in the review: (a) the first full-pass launch selected rows files with a shell glob that skipped `triggers_20260913T145920Z.jsonl.gz` (the first hour with tails); it was stopped before any output and relaunched with a name comparison (`full.log` lists the files); (b) the scorer rotates the live `.jsonl` into `.jsonl.gz` between phases, so the reader falls back to the gzipped name and counts a truncated final line instead of failing.\n")
    L.append("## Reference checks that gate the arithmetic\n")
    try:
        with open(os.path.join(OUTDIR, "refcheck.json")) as fh:
            rc = json.load(fh)
        L.append(f"- `refcheck.json`: {rc['rows_checked']} in-scope rows × positions 0/1/2 × sizes 1/2/3 × {{flip, hold5, hold10, oracle, ladder}} = "
                 f"{rc['comparisons']:,} comparisons against the row's own `sim` block, **{rc['mismatches']} mismatches**, max |diff| {rc['max_abs_diff_after_r5']} after the recorder's `r5` rounding "
                 f"(`recorder.rs:1150`, 1e-5 SOL per SOL). Per policy: " + ", ".join(f"{k} {v}" for k, v in sorted(rc['per_policy'].items()))
                 + f". Ladder cases with ≥ 2 sales: {rc.get('ladder_cases_with_2plus_sales', 0):,} — the multi-sale carry (`out_gross`, `vt = K // vs_live`, one tip per sell) is gated at the stored resolution.")
    except (OSError, KeyError, ValueError):
        L.append("- refcheck.json not found beside the script: not established.")
    L.append("- `invariant_check.json` (synthetic, no data): for every family × protection × arm the skip arm never sells more than the base through any slot, both arms sell everything by slot 90, and the base equals the arm with the overlay switched off.")
    L.append("")
    L.append("## What this does not show\n")
    L.append("- It does not show the skip rule's value on the target's own trades: the rule is replayed on *our* follow list's trades, with the target's schedules as fixed clocks, not his adaptive checkpoints.")
    L.append("- It does not separate a real momentum effect from post-impact mean reversion: the skip fires on slots where the price just rose or buying was just positive, so the comparison inherits whatever reversion those slots carry.")
    L.append("- It does not cover the rows without tails (broken, voided, restart-lost, hibernation) — a selection on unobserved later slots, not noise.")
    L.append("- It does not model landing later than the fire slot, partial fills, or selling after migration (a post-completion sale is valued at the completion price; `diff_strict` values it at zero).")
    L.append("- It says nothing about the *live* engine: this list of arms was not pre-registered (`PRE_REGISTRATION.md` §5.7), so any positive cell is a hypothesis for the next recording, not an adoption.")
    L.append("- With 18 families × 12 arms × 2 protections × 3 sizes × 2 positions × 3 universes, best-of-N noise is large: read tie sets and the sign consistency across arms and universes, never a single best cell. The deployed universe is in-sample by construction.")
    L.append("")
    L.append("## Definitions used\n")
    L.append("- Entry: `s_net = int(size·1e9 / 1.0125)`, tokens `t = vt − vs·vt // (vs + s_net) − 1` on `positions[P].vs/vt` (`curve.rs:1612-1633`, `study_v3.py:365-370`).")
    L.append("- Sale at slot k: live reserves `vs' = vs_end_k + s_net − Σgross`, `vt' = vs_end_k·vt_end_k // vs'`; `gross = vs' − vs'·vt' // (vt' + amt)`; proceeds `gross·(1−0.0125)/1e9` (`curve.rs:1644-1680`, `study_v3.py:376-401`). P&L = proceeds − (size + 0.0011 + 0.000005 + n_sells·(0.001 + 0.000005)) (`curve.rs:1692-1695`). No sale only when `vs' ≤ 0` or `vt' = 0` (the reference's rule).")
    L.append("- Chunk: `unit = t // 100`, chunk = `unit × P`; last chunk sells the remainder (blueprint `exit_engine.chunk_arithmetic`).")
    L.append("- Skip: at the due slot k, postpone when `10·vs_k·vt_ref ≥ 11·vs_ref·vt_k` (price ≥ 1.10 × ref) or the window's net flow `> 0`; ref = the slot the previous chunk landed (first chunk: slot k−1 at first evaluation, held while deferred; none at T+0). Flow: `all` = `Σ(buys_all_k − sells_all_k)` in micro-SOL, `net` = `Σ net_lam_k`; window `since` = slots (landed+1 .. k), `slot` = slot k. Tick: 1 on single-sale bases and the T+5 checkpoint's dump sale; on ladders the gap to the next chunk (last: from its predecessor). Later chunks are re-based on the actual landing slot. Clamp 90.")
    L.append("- Dump checkpoint (T+5): sell all if live price / entry < 1.14 or `positions[P].F5_lam` < 2 SOL (`curve.rs:1823-1829` uses 1.13 / 2 SOL; blueprint range 1.13–1.15 / 1.9–2.6). Decided on time; the sale may be deferred.")
    L.append("- Protection (ours): sell all at the first slot k ≥ 1 with `lead_sell_lam_k ≥ 0.5 SOL` or `creator_sell_lam_k ≥ 0.5 SOL` (`exit_engine.rs:300-318` Protect, `:786-797`, `curve.rs:139`).")
    L.append("- Clustered SE: CR1 at each level, `sqrt(G/(G−1) · Σ_g (S_g − n_g μ)²) / n`; two-way = mint + wallet − (mint × wallet) pair.")
    with open(os.path.join(OUTDIR, "RESULT.md"), "w") as fh:
        fh.write("\n".join(L) + "\n")
    with open(os.path.join(OUTDIR, "RESULT_TABLES.md"), "w") as fh:
        fh.write("# Exit replay: every headline cell (tier = all, position 1)\n\n")
        if args.subset_note:
            fh.write(f"> **{args.subset_note}**\n\n")
        fh.write("Generated from measure.json / measure.bin; see RESULT.md for definitions and biases. Units: SOL per SOL entered. "
                 "Every universe × lane × protection × flow arm × window × cap × size.\n\n")
        fh.write("\n".join(T) + "\n")
    print(f"wrote {os.path.join(OUTDIR, 'RESULT.md')} and RESULT_TABLES.md; cells with data: {len(stats)}")


# ---------------------------------------------------------------- main
def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="phase", required=True)
    p = sub.add_parser("refcheck")
    p.add_argument("--rows", nargs="+", required=True)
    p.add_argument("--n", type=int, default=300)
    p = sub.add_parser("scan")
    p.add_argument("--rows", nargs="+", required=True)
    p.add_argument("--tails", nargs="+", required=True)
    p.add_argument("--min-mints", type=int, default=5)
    p.add_argument("--allow-empty-lane-c", action="store_true",
                   help="bounded-subset test only: do not refuse when no creator clears the mint floor")
    p.add_argument("--out", default=os.path.join(OUTDIR, "scan.json"))
    p = sub.add_parser("measure")
    p.add_argument("--scan", default=os.path.join(OUTDIR, "scan.json"))
    p.add_argument("--rows", nargs="+", required=True)
    p.add_argument("--tails", nargs="+", required=True)
    p.add_argument("--max-pending", type=int, default=MAX_PENDING_DEFAULT)
    p.add_argument("--max-rows", type=int, default=0)
    p.add_argument("--out", default=os.path.join(OUTDIR, "measure.json"))
    p = sub.add_parser("report")
    p.add_argument("--measure", default=os.path.join(OUTDIR, "measure.json"))
    p.add_argument("--subset-note", default="")
    args = ap.parse_args()
    mem_guard("start")
    {"refcheck": phase_refcheck, "scan": phase_scan, "measure": phase_measure, "report": phase_report}[args.phase](args)


if __name__ == "__main__":
    main()
