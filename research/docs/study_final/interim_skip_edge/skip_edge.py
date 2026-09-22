#!/usr/bin/env python3
"""skip_edge.py - edge attributable to the skip rule's two triggers, continuously over k = 0..90,
restricted to the wallet follow list, on the live recorded rows.

EXPLORATORY under PRE_REGISTRATION.md sections 8.1 and 6.1. It may not change the live engine.

Streaming contract (the box has ~1.2 GB free and a live scorer holding ~712 MB):
  * one file open at a time, one line in memory at a time; no file is ever slurped;
  * only small aggregates are retained. Per-(cell, cluster) accumulators live in a flat
    array.array('d') behind an int->int dict index (~184 B/entry), NOT as Python lists of floats
    (~480 B/entry), because the accumulator is the one structure that scales with the corpus;
  * MemAvailable is re-read every MEM_CHECK_EVERY lines and the run aborts below MEM_FLOOR_KB;
  * hard caps on the two growing structures abort rather than thrash;
  * --arms shards the measure phase by arm when the accumulator projection is too large.

Phases (run one at a time, never two data passes at once):
  scan     pass 0 over triggers_*: exact median slot, per-(lane, wallet) second-half MINT counts,
           role-aware membership, and an exact accumulator-size projection for the measure phase.
  measure  pass A over triggers_* (band k=0..20, retains joinable rows), pass B over tails_*
           (bands k=21..90 and the continuous 0..90 join), then - unless --no-demean - passes
           A2/B2 that repeat both with returns demeaned by the per-(cell, k) mean, which removes
           the k main effect from the estimate.
  report   renders RESULT.md from the measure output(s).

FIX LOG (review round 2; every item verified against the script and the data before changing it):
  F1  lane C second-half mint count counted the CLUSTER (= the creator itself), so every creator
      had exactly 1 "mint" and lane C could never reach the >= 5 floor. Now counts r['m'].
  F2  cumulative flow is sign-locked by k=21, so the tails band had no within-row contrast. The
      between-condition estimators below do not need one, and H1a_all_w5 (trailing-5-slot window,
      PRE_REGISTRATION.md:44-45 "since the previous chunk") stays informative past k=21.
  F3/F12 the headline no longer conditions on rows that cross the trigger boundary. Three
      estimators are reported side by side; the discordant-row one is kept but demoted.
  F4  third arm naive_late = current follow list restricted to s > median, isolating membership
      from period.
  F5/F13 k-demeaned estimator (pass A2/B2) plus a k-stratified point estimate remove the k main
      effect, which is also what made `to_end` incomparable between the arms.
  F6/F14 all-wallet flow (buys_all_k - sells_all_k, micro-SOL ints) is computed as the PRIMARY
      trigger per PRE_REGISTRATION.md:75-77; net_lam_k is kept and labelled SECONDARY.
  F8/F19 the median defaults to the in-scope row-set, not all rows (PRE_REGISTRATION.md:273).
  F11 membership is role-aware: lane W needs a 'wallet' registration, lane C a 'creator' one.
  F15 triggers are evaluated from k >= 1 only (PRE_REGISTRATION.md:94), H1a included.
  F16 n_censored is counted per cell and per condition (PRE_REGISTRATION.md:283-286).
  F17 lane W additionally carries a wallet-clustered SE; CR1 correction on the pooled SE; the
      provisional gate now keys on clusters as well as discordant rows.
  F18 duplicate tail records and row join-key collisions are detected and counted.
  F20 quote_is_sol is tested whenever the key is present, not only when `venue` is present.
  F21 a null flow slot makes cumulative flow unobserved from there on rather than "no flow".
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
import statistics
import struct
import sys
import time

# ---------------------------------------------------------------- paths (out/ is READ-ONLY)
ROWS_DIR = "/home/mdghlas/pump_scorer/out/rows"
REG_PATH = "/home/mdghlas/pump_scorer/out/registry.json"
ARCH_PATH = "/home/mdghlas/pump_scorer/out/registry_archive.jsonl"
FOLLOW_PATH = "/home/mdghlas/pump_scorer/out/follow_list.json"
OUTDIR = os.path.dirname(os.path.abspath(__file__))

# ---------------------------------------------------------------- safety
MEM_FLOOR_KB = 400 * 1024
MEM_CHECK_EVERY = 2000
MAX_ACC_ENTRIES = 1_800_000          # ~184 B/entry -> ~330 MB worst case
MAX_JOIN_ROWS = 400_000              # retained joinable rows

# ---------------------------------------------------------------- study constants
ZERO_KEY = "11111111111111111111111111111111"          # PRE_REGISTRATION.md 4.2
PRICE_MULT = 1.10                                       # PRE_REGISTRATION.md 1.1 / 2 (H1b)
FLOW_WIN = 5                                            # trailing-window slots for H1a_all_w5
HR_TS_START = 1789226640                                # 2026-09-12 15:24 UTC
HR_SLOT_START = 446461668
GAP_SLOTS = (446850342, 446867724)                      # hibernation, DAY5_EXECUTION_PLAN A.6

ARMS = ("split", "naive", "naive_late")
LANES = ("W", "C")
BANDS = ("rows", "rows_tailsub", "tails", "joined")
# H1a_all_cum  PRIMARY   - cumulative all-wallet flow > 0 (PRE_REGISTRATION.md:75-77)
# H1a_naff_cum SECONDARY - cumulative non-affiliated net_lam_k > 0 (what the task spec directed)
# H1a_all_w5   EXPLORATORY - all-wallet flow over the trailing 5 slots > 0; the target's rule is
#              "since the previous chunk" (PRE_REGISTRATION.md:44-45), and unlike the cumulative
#              form it does not sign-lock by k = 21
# H1b_price    price_end_k / price_end_{k-1} >= 1.10
TRIGS = ("H1a_all_cum", "H1a_naff_cum", "H1a_all_w5", "H1b_price")
HS = ("5", "10", "20", "40", "to_end")
HS_INT = (5, 10, 20, 40, None)

BAND_RANGE = {"rows": (0, 20), "rows_tailsub": (0, 20), "tails": (21, 90), "joined": (0, 90)}

A_I = {a: i for i, a in enumerate(ARMS)}
L_I = {l: i for i, l in enumerate(LANES)}
B_I = {b: i for i, b in enumerate(BANDS)}
NT, NH, NB = len(TRIGS), len(HS), len(BANDS)
N_CELLS = len(ARMS) * len(LANES) * NB * NT * NH
NK = 91
CLUSTER_SPACE = 1 << 32
WIDTH = 10        # 0 f_sum 1 f_n 2 nf_sum 3 nf_n 4 rowpair_sum 5 rowpair_n
                  # 6 dm_f_sum 7 dm_f_n 8 dm_nf_sum 9 dm_nf_n
WWIDTH = 4        # wallet-clustered accumulator: f_sum f_n nf_sum nf_n
ROLE_W, ROLE_C = 1, 2
LANE_ROLE_BIT = {"W": ROLE_W, "C": ROLE_C}


def cell_base(a_i: int, l_i: int, b_i: int) -> int:
    return (((a_i * len(LANES) + l_i) * NB + b_i) * NT) * NH


def cell_name(c: int):
    h_i = c % NH; c //= NH
    t_i = c % NT; c //= NT
    b_i = c % NB; c //= NB
    l_i = c % len(LANES); c //= len(LANES)
    return ARMS[c], LANES[l_i], BANDS[b_i], TRIGS[t_i], HS[h_i]


# ---------------------------------------------------------------- memory
def mem_available_kb() -> int:
    with open("/proc/meminfo") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1])
    return 0


def rss_kb() -> int:
    with open("/proc/self/status") as f:
        for line in f:
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    return 0


class Guard:
    def __init__(self, floor_kb=MEM_FLOOR_KB, every=MEM_CHECK_EVERY):
        self.floor = floor_kb
        self.every = every
        self.n = 0
        self.min_avail = mem_available_kb()
        self.peak_rss = rss_kb()

    def tick(self, where=""):
        self.n += 1
        if self.n % self.every:
            return
        avail = mem_available_kb()
        self.min_avail = min(self.min_avail, avail)
        self.peak_rss = max(self.peak_rss, rss_kb())
        if avail < self.floor:
            raise MemoryError(
                f"ABORT: MemAvailable {avail} kB < floor {self.floor} kB at {where}; "
                f"peak RSS {self.peak_rss} kB. Nothing written."
            )


# ---------------------------------------------------------------- io
def iter_jsonl(path, counters=None):
    op = gzip.open if path.endswith(".gz") else open
    try:
        with op(path, "rt") as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    yield json.loads(line)
                except json.JSONDecodeError:
                    if counters is not None:
                        counters["bad_json_lines"] += 1
    except (EOFError, OSError) as e:
        if counters is not None:
            counters["file_errors"] += 1
            counters["file_error_detail"] = f"{os.path.basename(path)}: {e}"


def _pick(prefix, limit=None, explicit=None):
    if explicit:
        return [os.path.join(ROWS_DIR, b.strip()) for b in explicit.split(",") if b.strip()]
    fs = sorted(glob.glob(f"{ROWS_DIR}/{prefix}_*.jsonl.gz")) + sorted(
        glob.glob(f"{ROWS_DIR}/{prefix}_*.jsonl")
    )
    return fs[:limit] if limit else fs


def row_files(limit=None, explicit=None):
    return _pick("triggers", limit, explicit)


def tail_files(limit=None, explicit=None):
    return _pick("tails", limit, explicit)


# ---------------------------------------------------------------- scope
def venue_of(r):
    """SPEC.md:203-204 - a row without the key is pump_curve, which every pre-version-4 row is."""
    v = r.get("venue")
    return "pump_curve" if v is None else v


def in_scope(r, drop_unlabelable=False, keep_unlabelled=False, counters=None):
    """pump_curve, SOL-quoted, non-holder-reward, launcher known. Never pools venues."""
    if venue_of(r) != "pump_curve":
        return False
    # F20: test the quote asset whenever the key is present, regardless of the venue key.
    if "quote_is_sol" in r:
        if r.get("quote_is_sol") is not True:
            if counters is not None:
                counters["excl_quote_not_sol"] += 1
                if r.get("venue") is None:
                    counters["excl_quote_not_sol_on_venueless_row"] += 1
            return False
    elif counters is not None:
        counters["rows_without_quote_is_sol_key"] += 1
    hr = r.get("is_holder_reward")
    if hr is True:
        if counters is not None:
            counters["excl_holder_reward"] += 1
        return False
    if hr is None:
        if "is_holder_reward" in r:
            if counters is not None:
                counters["excl_unlabelled_create_unseen"] += 1
            if not keep_unlabelled:
                return False
        else:
            ts, s = r.get("ts"), r.get("s") or 0
            late = (ts is not None and ts >= HR_TS_START) or (ts is None and s >= HR_SLOT_START)
            if late:
                if counters is not None:
                    counters["rows_in_unlabelable_hr_window"] += 1
                if drop_unlabelable:
                    return False
    if r.get("creator") == ZERO_KEY:
        if counters is not None:
            counters["excl_zero_key_creator"] += 1
        return False
    return True


def wallet_of(r):
    lane = r.get("lane")
    if lane == "W":
        return r.get("lead_u")
    if lane == "C":
        return r.get("creator")
    return None


def cluster_of(r):
    """PRE_REGISTRATION.md:24-26 - lane C clusters on the creator, lane W on the mint."""
    return r.get("creator") if r.get("lane") == "C" else r.get("m")


# ---------------------------------------------------------------- universe
def load_universe():
    """registry.json AND registry_archive.jsonl, so dropped / demoted / gate-rejected wallets are
    included (survivorship). Roles are a UNION bitmask per address: 17 addresses carry different
    roles in the two sources and 5 follow-list addresses are listed under both roles, so a single
    role slot would silently put an address in the wrong lane (F11)."""
    roles = {}
    first = {}
    src = {}

    def add(addr, role, frs, source):
        bit = ROLE_W if role == "wallet" else (ROLE_C if role == "creator" else 0)
        roles[addr] = roles.get(addr, 0) | bit
        if frs is not None:
            first[addr] = min(first[addr], frs) if addr in first else frs
        prev = src.get(addr)
        src[addr] = source if prev is None or prev == source else "both"

    reg = json.load(open(REG_PATH))
    n_reg = 0
    for e in reg.get("entries", []):
        if e.get("first_registered_slot") is None:
            continue
        n_reg += 1
        add(e["address"], e.get("role"), e.get("first_registered_slot"), "registry")
    del reg
    n_arch = 0
    with open(ARCH_PATH) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                e = json.loads(line)
            except json.JSONDecodeError:
                continue
            if e.get("first_registered_slot") is None:
                continue
            n_arch += 1
            add(e["address"], e.get("role"), e.get("first_registered_slot"), "archive")

    fl = json.load(open(FOLLOW_PATH))
    follow_roles = {}
    for e in fl.get("entries", []):
        bit = ROLE_W if e.get("role") == "wallet" else (ROLE_C if e.get("role") == "creator" else 0)
        follow_roles[e["address"]] = follow_roles.get(e["address"], 0) | bit
    fl_counts = fl.get("counts", {})
    n_fl_entries = len(fl.get("entries", []))
    del fl
    meta = {
        "registry_entries_with_frs": n_reg,
        "archive_entries_with_frs": n_arch,
        "universe_unique_addresses": len(roles),
        "universe_dual_role_addresses": sum(1 for v in roles.values() if v == (ROLE_W | ROLE_C)),
        "follow_entries": n_fl_entries,
        "follow_unique_addresses": len(follow_roles),
        "follow_dual_role_addresses": sum(1 for v in follow_roles.values()
                                          if v == (ROLE_W | ROLE_C)),
        "follow_counts": fl_counts,
    }
    return roles, first, follow_roles, meta


# ---------------------------------------------------------------- phase: scan
def phase_scan(args):
    t0 = time.time()
    g = Guard()
    counters = collections.Counter()
    roles, first, follow_roles, meta = load_universe()

    slots_all = array.array("l")
    slots_scope = array.array("l")
    # parallel arrays over in-scope rows whose subject is a known address, one entry per row
    p_lane = array.array("b")
    p_sub = array.array("l")       # subject (wallet/creator) id
    p_mint = array.array("l")      # r['m'] id  -- F1: the MINT, never the cluster
    p_clus = array.array("l")      # cluster id (lane W: mint, lane C: creator)
    p_slot = array.array("l")
    sub_ids, mint_ids, clus_ids = {}, {}, {}
    sub_list = []

    def _id(d, key, lst=None):
        v = d.get(key)
        if v is None:
            v = d[key] = len(d)
            if lst is not None:
                lst.append(key)
        return v

    files = row_files(args.limit_files, args.row_files)
    for p in files:
        for r in iter_jsonl(p, counters):
            g.tick(os.path.basename(p))
            counters["rows_seen"] += 1
            s = r.get("s")
            if s is None:
                continue
            slots_all.append(s)
            counters["venue_" + venue_of(r)] += 1
            if r.get("venue") is None:
                counters["rows_without_venue_key"] += 1
            if not in_scope(r, args.drop_unlabelable, args.keep_unlabelled, counters):
                continue
            counters["rows_in_scope"] += 1
            slots_scope.append(s)
            lane = r.get("lane")
            if lane not in L_I:
                continue
            counters["in_scope_lane_" + lane] += 1
            u = wallet_of(r)
            m = r.get("m")
            cl = cluster_of(r)
            if u is None or m is None or cl is None:
                continue
            need = LANE_ROLE_BIT[lane]
            known = (roles.get(u, 0) & need) or (follow_roles.get(u, 0) & need)
            if not known:
                continue
            p_lane.append(L_I[lane])
            p_sub.append(_id(sub_ids, u, sub_list))
            p_mint.append(_id(mint_ids, m))
            p_clus.append(_id(clus_ids, (lane, cl)))
            p_slot.append(s)
            counters["rows_relevant_subject"] += 1

    if not slots_all:
        raise SystemExit("no rows read")
    med_all = int(statistics.median(slots_all))
    med_scope = int(statistics.median(slots_scope)) if slots_scope else None
    # F8/F19: the row-set of this study is the in-scope one (PRE_REGISTRATION.md:273).
    median_slot = args.median_slot or med_scope or med_all

    # second-half DISTINCT MINT counts per (lane, subject)  -- F1
    second = collections.defaultdict(set)
    n_rel = len(p_sub)
    for i in range(n_rel):
        if p_slot[i] > median_slot:
            second[(p_lane[i], p_sub[i])].add(p_mint[i])
    eligible = {k for k, v in second.items() if len(v) >= args.min_mints}

    # split membership: registered before the median, role-matched, >= min_mints second-half mints
    split_members = set()
    for (l_i, sid) in eligible:
        addr = sub_list[sid]
        frs = first.get(addr)
        if frs is None or frs >= median_slot:
            continue
        if not (roles.get(addr, 0) & LANE_ROLE_BIT[LANES[l_i]]):
            continue
        split_members.add(f"{LANES[l_i]}|{addr}")
    naive_members = sorted(
        f"{lane}|{a}" for a, bits in follow_roles.items()
        for lane in LANES if bits & LANE_ROLE_BIT[lane]
    )

    # exact accumulator projection for the measure phase
    nm = set(naive_members)
    clusters_by_arm_lane = collections.defaultdict(set)
    rows_by_arm = collections.Counter()
    for i in range(n_rel):
        lane = LANES[p_lane[i]]
        key = f"{lane}|{sub_list[p_sub[i]]}"
        late = p_slot[i] > median_slot
        arms = []
        if late and key in split_members:
            arms.append("split")
        if key in nm:
            arms.append("naive")
            if late:
                arms.append("naive_late")
        for a in arms:
            clusters_by_arm_lane[(a, lane)].add(p_clus[i])
            rows_by_arm[a] += 1
    # a rows-band cluster touches NT*NH cells; a joined cluster touches up to 4 bands
    proj_rows_band = sum(len(v) for v in clusters_by_arm_lane.values()) * NT * NH
    proj_total = int(proj_rows_band * 1.6)     # tail-era clusters add up to 3 more bands

    tmin = None
    for p in tail_files(args.limit_tail_files, args.tail_files):
        for t in iter_jsonl(p, counters):
            s = t.get("s")
            if s is not None:
                tmin = s if tmin is None else min(tmin, s)
            break

    out = {
        "phase": "scan",
        "n_files": len(files),
        "files_first": os.path.basename(files[0]) if files else None,
        "files_last": os.path.basename(files[-1]) if files else None,
        "median_slot_all_rows": med_all,
        "median_slot_in_scope_rows": med_scope,
        "median_slot_used": median_slot,
        "median_slot_source": ("override" if args.median_slot else
                               ("in_scope" if med_scope else "all_rows")),
        "n_rows_seen": counters["rows_seen"],
        "n_rows_in_scope": counters["rows_in_scope"],
        "n_rows_relevant_subject": n_rel,
        "slot_min": min(slots_all), "slot_max": max(slots_all),
        "universe_total": len(roles),
        "universe_registered_before_median": sum(1 for a, v in first.items() if v < median_slot),
        "eligible_lane_subject_pairs": len(eligible),
        "eligible_by_lane": {LANES[l]: sum(1 for (ll, _s) in eligible if ll == l)
                             for l in range(len(LANES))},
        "split_members": len(split_members),
        "split_members_by_lane": {ln: sum(1 for k in split_members if k.startswith(ln + "|"))
                                  for ln in LANES},
        "naive_members": len(naive_members),
        "naive_members_by_lane": {ln: sum(1 for k in naive_members if k.startswith(ln + "|"))
                                  for ln in LANES},
        "min_mints": args.min_mints,
        "tail_min_s_seen": tmin,
        "rows_by_arm": dict(rows_by_arm),
        "clusters_by_arm_lane": {f"{a}|{l}": len(v) for (a, l), v in clusters_by_arm_lane.items()},
        "projected_acc_entries_rows_band": proj_rows_band,
        "projected_acc_entries_total": proj_total,
        "projected_acc_mb": round(proj_total * 184 / 1e6, 1),
        "acc_cap": MAX_ACC_ENTRIES,
        "counters": dict(counters),
        "meta": meta,
        "peak_rss_kb": max(g.peak_rss, rss_kb()),
        "min_mem_available_kb": g.min_avail,
        "elapsed_s": round(time.time() - t0, 1),
    }
    with open(os.path.join(OUTDIR, args.scan_out), "w") as f:
        json.dump({**out,
                   "split_member_keys": sorted(split_members),
                   "naive_member_keys": naive_members}, f)
    print(json.dumps(out, indent=1))
    return out


# ---------------------------------------------------------------- estimator core
def prep_series(price, net_naff, buys_all, sells_all):
    """Returns cumulative flow series and the last index at which each is observed.
    F21: a null flow slot makes the cumulative sum unobserved from that slot on; it is NOT zero."""
    n = len(price)
    cum_n = [0] * n
    cum_a = [0] * n
    last_n = n - 1
    last_a = n - 1
    c = 0
    for i in range(n):
        v = net_naff[i]
        if v is None:
            last_n = i - 1
            break
        c += v
        cum_n[i] = c
    else:
        last_n = n - 1
    c = 0
    for i in range(n):
        b, sl = buys_all[i], sells_all[i]
        if b is None or sl is None:
            last_a = i - 1
            break
        # PRE_REGISTRATION.md:75 - SOL rounded to 1e-6 by the recorder; work in micro-SOL ints so
        # "a flow that rounds to 0 counts as <= 0" is exact.
        c += int(round(b * 1e6)) - int(round(sl * 1e6))
        cum_a[i] = c
    else:
        last_a = n - 1
    return cum_n, last_n, cum_a, last_a


def eval_band(price, cum_n, last_n, cum_a, last_a, k_lo, k_end,
              local, ktab, kcens, cell_bases, kbar=None, dm_local=None):
    """One (row, band). Fills `local` (per t,h: f_sum f_n nf_sum nf_n) from raw returns, the
    per-(cell,k) table `ktab` and the censoring counters `kcens`.

    With kbar given (pass 2) it instead fills dm_local[arm_i] with k-demeaned returns.

    PRE_REGISTRATION.md:94 - every observable slot k in 1..H-h. k = 0 is the followed wallet's own
    entry slot and is not an observable prior slot, so no trigger is evaluated there (F15)."""
    n = len(price)
    k_end = min(k_end, n - 1)
    k_start = max(k_lo, 1)
    fires = [0, 0, 0, 0]
    ok = [False, False, False, False]
    for k in range(k_start, k_end):
        pk = price[k]
        if not pk or pk <= 0:
            continue
        pkm = price[k - 1]
        ok[0] = last_a >= k
        fires[0] = 1 if (ok[0] and cum_a[k] > 0) else 0
        ok[1] = last_n >= k
        fires[1] = 1 if (ok[1] and cum_n[k] > 0) else 0
        ok[2] = last_a >= k
        if ok[2]:
            w = cum_a[k] - (cum_a[k - FLOW_WIN] if k >= FLOW_WIN else 0)
            fires[2] = 1 if w > 0 else 0
        ok[3] = bool(pkm and pkm > 0)
        fires[3] = 1 if (ok[3] and (pk / pkm) >= PRICE_MULT) else 0
        for h_i in range(NH):
            hh = (k_end - k) if HS_INT[h_i] is None else HS_INT[h_i]
            censored = False
            if hh < 1 or k + hh > k_end:
                censored = True
                r = 0.0
            else:
                pkh = price[k + hh]
                if not pkh or pkh <= 0:
                    censored = True
                    r = 0.0
                else:
                    r = math.log(pkh / pk)
            for t_i in range(NT):
                if not ok[t_i]:
                    continue
                off = 0 if fires[t_i] else 2
                if kbar is None:          # count censoring once, in the raw pass only
                    for cb in cell_bases:
                        ci = (cb + t_i * NH + h_i) * 4 + off
                        kcens[ci + 1 if censored else ci] += 1
                if censored:
                    continue
                if kbar is None:
                    base = (t_i * NH + h_i) * 4 + off
                    local[base] += r
                    local[base + 1] += 1
                    for cb in cell_bases:
                        cell = cb + t_i * NH + h_i
                        j = (cell * NK + k) * 4 + off
                        ktab[j] += r
                        ktab[j + 1] += 1
                else:
                    base = (t_i * NH + h_i) * 4 + off
                    for ai, cb in enumerate(cell_bases):
                        cell = cb + t_i * NH + h_i
                        dl = dm_local[ai]
                        dl[base] += r - kbar[cell * NK + k]
                        dl[base + 1] += 1


class Acc:
    """(cell, cluster) -> WIDTH doubles, in a flat array behind an int->int dict index."""

    def __init__(self, width, cap):
        self.w = width
        self.cap = cap
        self.idx = {}
        self.arr = array.array("d")
        self._zeros = array.array("d", [0.0] * width)

    def slot(self, key):
        i = self.idx.get(key)
        if i is None:
            if len(self.idx) >= self.cap:
                raise MemoryError(
                    f"ABORT: accumulator cap {self.cap} reached. Re-run sharded, e.g. "
                    f"--arms split then --arms naive then --arms naive_late."
                )
            i = self.idx[key] = len(self.arr)
            self.arr.extend(self._zeros)
        return i

    def __len__(self):
        return len(self.idx)


def push_local(acc, wacc, local, cell_bases, cluster_id, wallet_id, lane, disc, rowcnt, dm=False):
    """Per-row local sums -> per-cluster accumulators. Per-mint means first, then across mints."""
    a = acc.arr
    for t_i in range(NT):
        for h_i in range(NH):
            b = (t_i * NH + h_i) * 4
            fs, fn, nfs, nfn = local[b], local[b + 1], local[b + 2], local[b + 3]
            if not fn and not nfn:
                continue
            mf = fs / fn if fn else None
            mnf = nfs / nfn if nfn else None
            for cb in cell_bases:
                cell = cb + t_i * NH + h_i
                i = acc.slot(cell * CLUSTER_SPACE + cluster_id)
                if dm:
                    a[i + 6] += fs; a[i + 7] += fn
                    a[i + 8] += nfs; a[i + 9] += nfn
                    continue
                a[i] += fs; a[i + 1] += fn
                a[i + 2] += nfs; a[i + 3] += nfn
                if mf is not None and mnf is not None:
                    a[i + 4] += mf - mnf
                    a[i + 5] += 1
                    disc[cell] += 1
                rowcnt[cell] += 1
                if wacc is not None and lane == "W":
                    j = wacc.slot(cell * CLUSTER_SPACE + wallet_id)
                    wa = wacc.arr
                    wa[j] += fs; wa[j + 1] += fn
                    wa[j + 2] += nfs; wa[j + 3] += nfn


def join_key(lane, m, s, lead_u, lead_txi) -> int:
    h = hashlib.blake2b(f"{lane}|{m}|{s}|{lead_u}|{lead_txi}".encode(), digest_size=8).digest()
    return int.from_bytes(h, "big")


# ---------------------------------------------------------------- phase: measure
def phase_measure(args):
    t0 = time.time()
    g = Guard()
    counters = collections.Counter()
    scan = json.load(open(os.path.join(OUTDIR, args.scan_out)))
    median_slot = args.median_slot or scan["median_slot_used"]
    split_members = set(scan["split_member_keys"])
    naive_members = set(scan["naive_member_keys"])
    tail_min_s = args.tail_min_s or (scan.get("tail_min_s_seen") or 0)
    use_arms = [a for a in ARMS if a in set(args.arms.split(","))]
    if not use_arms:
        raise SystemExit("no arms selected")

    acc = Acc(WIDTH, args.max_acc)
    wacc = Acc(WWIDTH, args.max_acc)
    ktab = array.array("d", bytes(8 * N_CELLS * NK * 4))
    kcens = array.array("l", bytes(8 * N_CELLS * 4))
    disc = collections.Counter()
    rowcnt = collections.Counter()
    cl_ids, w_ids = {}, {}
    joinable = {}
    local = [0.0] * (NT * NH * 4)

    def cid(d, key):
        v = d.get(key)
        if v is None:
            v = d[key] = len(d)
        return v

    def arms_of(lane, u, s):
        key = f"{lane}|{u}"
        late = s > median_slot
        out = []
        if late and key in split_members:
            out.append("split")
        if key in naive_members:
            out.append("naive")
            if late:
                out.append("naive_late")
        return [a for a in out if a in use_arms]

    def row_payload(r):
        price = r.get("price_end_k")
        net = r.get("net_lam_k")
        ba = r.get("buys_all_k")
        sa = r.get("sells_all_k")
        if (not isinstance(price, list) or not isinstance(net, list)
                or not isinstance(ba, list) or not isinstance(sa, list)):
            return None
        if len(price) != 21 or len(net) != 21 or len(ba) != 21 or len(sa) != 21:
            return None
        return price, net, ba, sa

    # ---------------- pass A: rows (raw)
    rfs = row_files(args.limit_files, args.row_files)
    for p in rfs:
        for r in iter_jsonl(p, counters):
            g.tick("A:" + os.path.basename(p))
            counters["rows_seen"] += 1
            if not in_scope(r, args.drop_unlabelable, args.keep_unlabelled, counters):
                continue
            lane = r.get("lane")
            if lane not in L_I:
                continue
            counters["rows_in_scope"] += 1
            u, s = wallet_of(r), r.get("s")
            if u is None or s is None:
                continue
            arms = arms_of(lane, u, s)
            if not arms:
                continue
            counters["rows_in_arm"] += 1
            counters["rows_in_arm_" + "+".join(arms)] += 1
            pay = row_payload(r)
            if pay is None:
                counters["bad_row_vector_len"] += 1
                continue
            price, net, ba, sa = pay
            cl = cluster_of(r)
            if cl is None:
                continue
            c_id = cid(cl_ids, (lane, cl))
            w_id = cid(w_ids, u)
            cum_n, last_n, cum_a, last_a = prep_series(price, net, ba, sa)
            if last_n < 20:
                counters["rows_with_null_naff_flow"] += 1
            if last_a < 20:
                counters["rows_with_null_all_flow"] += 1
            counters["row_null_price_slots"] += sum(1 for x in price if x is None)
            bases = [cell_base(A_I[a], L_I[lane], B_I["rows"]) for a in arms]
            for i in range(len(local)):
                local[i] = 0.0
            eval_band(price, cum_n, last_n, cum_a, last_a, 0, 20,
                      local, ktab, kcens, bases)
            push_local(acc, wacc, local, bases, c_id, w_id, lane, disc, rowcnt)
            if s >= tail_min_s:
                if len(joinable) >= MAX_JOIN_ROWS:
                    raise MemoryError(f"ABORT: join map cap {MAX_JOIN_ROWS} reached")
                jk = join_key(lane, r.get("m"), s, r.get("lead_u"), r.get("lead_txi"))
                if jk in joinable:
                    counters["row_join_key_collision"] += 1      # F18
                    continue
                joinable[jk] = (
                    tuple(arms), lane, c_id, w_id, s,
                    struct.pack("<21d", *[(float(x) if x is not None else math.nan)
                                          for x in price]),
                    struct.pack("<21q", *[(int(x) if x is not None else -(1 << 62)) for x in net]),
                    struct.pack("<21d", *[(float(x) if x is not None else math.nan) for x in ba]),
                    struct.pack("<21d", *[(float(x) if x is not None else math.nan) for x in sa]),
                )
                counters["rows_retained_for_join"] += 1
                if GAP_SLOTS[0] <= s <= GAP_SLOTS[1]:
                    counters["rows_retained_inside_hibernation_gap"] += 1
    counters["acc_entries_after_rows_pass"] = len(acc)

    NANS = float("nan")

    def unpack_join(hit, tp, tn, tba, tsa):
        _arms, lane, c_id, w_id, _s, pb, nb, bab, sab = hit
        price = [(x if x == x else None) for x in struct.unpack("<21d", pb)]
        net = [(None if x == -(1 << 62) else x) for x in struct.unpack("<21q", nb)]
        ba = [(x if x == x else None) for x in struct.unpack("<21d", bab)]
        sa = [(x if x == x else None) for x in struct.unpack("<21d", sab)]
        return (price + list(tp), net + list(tn), ba + list(tba), sa + list(tsa))

    # ---------------- pass B: tails (raw)
    seen_keys = set()
    tail_s_min = tail_s_max = None

    def iter_tail_joins(tfs, tag):
        nonlocal tail_s_min, tail_s_max
        for p in tfs:
            for t in iter_jsonl(p, counters):
                g.tick(tag + os.path.basename(p))
                counters[tag + "tails_seen"] += 1
                ts_ = t.get("s")
                if ts_ is not None:
                    tail_s_min = ts_ if tail_s_min is None else min(tail_s_min, ts_)
                    tail_s_max = ts_ if tail_s_max is None else max(tail_s_max, ts_)
                if t.get("tail_schema_version") != 1:
                    counters[tag + "tail_bad_schema"] += 1
                    continue
                tp, tn = t.get("price_end_k"), t.get("net_lam_k")
                tba, tsa = t.get("buys_all_k"), t.get("sells_all_k")
                if (not isinstance(tp, list) or len(tp) != 70 or not isinstance(tn, list)
                        or len(tn) != 70 or not isinstance(tba, list) or len(tba) != 70
                        or not isinstance(tsa, list) or len(tsa) != 70
                        or t.get("k0") != 21 or t.get("k1") != 90):
                    counters[tag + "tail_bad_vector_len"] += 1     # never silently padded
                    continue
                k = join_key(t.get("lane"), t.get("m"), t.get("s"),
                             t.get("lead_u"), t.get("lead_txi"))
                hit = joinable.get(k)
                if hit is None:
                    counters[tag + "tails_not_matched_to_retained_row"] += 1
                    continue
                if k in seen_keys:
                    counters[tag + "tail_duplicate_join_key"] += 1   # F18
                    continue
                seen_keys.add(k)
                counters[tag + "tails_joined"] += 1
                if t.get("complete_slot") is not None:
                    counters[tag + "joined_with_complete_slot"] += 1
                yield hit, unpack_join(hit, tp, tn, tba, tsa)

    tfs = tail_files(args.limit_tail_files, args.tail_files)
    for hit, (price, net, ba, sa) in iter_tail_joins(tfs, ""):
        arms, lane, c_id, w_id, _s = hit[0], hit[1], hit[2], hit[3], hit[4]
        if len(price) != 91:
            counters["joined_bad_len"] += 1
            continue
        cum_n, last_n, cum_a, last_a = prep_series(price, net, ba, sa)
        for band in ("rows_tailsub", "tails", "joined"):
            bases = [cell_base(A_I[a], L_I[lane], B_I[band]) for a in arms]
            for i in range(len(local)):
                local[i] = 0.0
            k_lo, k_end = BAND_RANGE[band]
            eval_band(price, cum_n, last_n, cum_a, last_a, k_lo, k_end,
                      local, ktab, kcens, bases)
            push_local(acc, wacc, local, bases, c_id, w_id, lane, disc, rowcnt)
    counters["acc_entries_after_tails_pass"] = len(acc)

    # ---------------- k-demeaning passes (F5/F13)
    if not args.no_demean:
        kbar = array.array("d", bytes(8 * N_CELLS * NK))
        for cell in range(N_CELLS):
            for k in range(NK):
                j = (cell * NK + k) * 4
                num = ktab[j] + ktab[j + 2]
                den = ktab[j + 1] + ktab[j + 3]
                if den:
                    kbar[cell * NK + k] = num / den
        dm_local = [[0.0] * (NT * NH * 4) for _ in range(len(ARMS))]
        for p in rfs:
            for r in iter_jsonl(p, counters):
                g.tick("A2:" + os.path.basename(p))
                if not in_scope(r, args.drop_unlabelable, args.keep_unlabelled):
                    continue
                lane = r.get("lane")
                if lane not in L_I:
                    continue
                u, s = wallet_of(r), r.get("s")
                if u is None or s is None:
                    continue
                arms = arms_of(lane, u, s)
                if not arms:
                    continue
                pay = row_payload(r)
                if pay is None:
                    continue
                price, net, ba, sa = pay
                cl = cluster_of(r)
                if cl is None:
                    continue
                c_id = cid(cl_ids, (lane, cl))
                w_id = cid(w_ids, u)
                cum_n, last_n, cum_a, last_a = prep_series(price, net, ba, sa)
                bases = [cell_base(A_I[a], L_I[lane], B_I["rows"]) for a in arms]
                for ai in range(len(bases)):
                    for i in range(len(dm_local[ai])):
                        dm_local[ai][i] = 0.0
                eval_band(price, cum_n, last_n, cum_a, last_a, 0, 20,
                          None, None, kcens, bases, kbar=kbar, dm_local=dm_local)
                for ai, cb in enumerate(bases):
                    push_local(acc, None, dm_local[ai], [cb], c_id, w_id, lane,
                               disc, rowcnt, dm=True)
        seen_keys.clear()
        for hit, (price, net, ba, sa) in iter_tail_joins(tfs, "dm_"):
            arms, lane, c_id, w_id = hit[0], hit[1], hit[2], hit[3]
            if len(price) != 91:
                continue
            cum_n, last_n, cum_a, last_a = prep_series(price, net, ba, sa)
            for band in ("rows_tailsub", "tails", "joined"):
                bases = [cell_base(A_I[a], L_I[lane], B_I[band]) for a in arms]
                k_lo, k_end = BAND_RANGE[band]
                for ai in range(len(bases)):
                    for i in range(len(dm_local[ai])):
                        dm_local[ai][i] = 0.0
                eval_band(price, cum_n, last_n, cum_a, last_a, k_lo, k_end,
                          None, None, kcens, bases, kbar=kbar, dm_local=dm_local)
                for ai, cb in enumerate(bases):
                    push_local(acc, None, dm_local[ai], [cb], c_id, w_id, lane,
                               disc, rowcnt, dm=True)

    # ---------------- join accounting
    retained_in_range = retained_in_range_with_tail = 0
    if tail_s_min is not None:
        for k, v in joinable.items():
            if tail_s_min <= v[4] <= tail_s_max:
                retained_in_range += 1
                if k in seen_keys:
                    retained_in_range_with_tail += 1
    join_stats = {
        "tail_s_min": tail_s_min, "tail_s_max": tail_s_max,
        "rows_retained": len(joinable),
        "rows_retained_in_tail_slot_range": retained_in_range,
        "rows_in_range_with_a_tail": retained_in_range_with_tail,
        "row_to_tail_rate_in_range": (retained_in_range_with_tail / retained_in_range
                                      if retained_in_range else None),
        "rows_in_range_without_a_tail": retained_in_range - retained_in_range_with_tail,
        "tails_seen": counters["tails_seen"],
        "tails_joined_to_a_retained_row": counters["tails_joined"],
        "tails_not_matched_to_a_retained_row": counters["tails_not_matched_to_retained_row"],
        "tail_duplicate_join_keys": counters["tail_duplicate_join_key"],
        "row_join_key_collisions": counters["row_join_key_collision"],
        "note": ("tails -> rows is not a defect rate: a tail whose row is out of scope, out of arm "
                 "or in an unscanned file cannot match. rows -> tails inside the tails' own slot "
                 "range is the meaningful direction. A row in range with no tail is broken (~1%), "
                 "gap-voided or open at a restart - a selection effect, not noise "
                 "(TAILS_ANALYSIS_PLAN.md:44-50)."),
    }

    # ---------------- reduce
    per_cell = collections.defaultdict(
        lambda: {"d": [], "dm": [], "pair": [], "f": [], "nf": [],
                 "S1": 0.0, "N1": 0.0, "S0": 0.0, "N0": 0.0, "u": []})
    arr = acc.arr
    for key, i in acc.idx.items():
        cell = key // CLUSTER_SPACE
        b = per_cell[cell]
        fs, fn, nfs, nfn = arr[i], arr[i + 1], arr[i + 2], arr[i + 3]
        if fn:
            b["f"].append(fs / fn)
        if nfn:
            b["nf"].append(nfs / nfn)
        if fn and nfn:
            b["d"].append(fs / fn - nfs / nfn)
        if arr[i + 5]:
            b["pair"].append(arr[i + 4] / arr[i + 5])
        dfn, dnfn = arr[i + 7], arr[i + 9]
        if dfn and dnfn:
            b["dm"].append(arr[i + 6] / dfn - arr[i + 8] / dnfn)
        b["S1"] += fs; b["N1"] += fn
        b["S0"] += nfs; b["N0"] += nfn
        b["u"].append((fs, fn, nfs, nfn))

    wcell = collections.defaultdict(list)
    warr = wacc.arr
    for key, i in wacc.idx.items():
        cell = key // CLUSTER_SPACE
        fn, nfn = warr[i + 1], warr[i + 3]
        if fn and nfn:
            wcell[cell].append(warr[i] / fn - warr[i + 2] / nfn)

    def mu_se(v):
        K = len(v)
        if K == 0:
            return None, None, 0
        mu = sum(v) / K
        se = (statistics.stdev(v) / math.sqrt(K)) if K >= 2 else None
        return mu, se, K

    # k-stratified point estimate, equal weight per k with both conditions present
    def kstrat(cell):
        num = 0.0
        nk = 0
        for k in range(NK):
            j = (cell * NK + k) * 4
            if ktab[j + 1] and ktab[j + 3]:
                num += ktab[j] / ktab[j + 1] - ktab[j + 2] / ktab[j + 3]
                nk += 1
        return (num / nk if nk else None), nk

    results = {}
    for cell, b in per_cell.items():
        arm, lane, band, trig, h = cell_name(cell)
        mu_d, se_d, K_d = mu_se(b["d"])
        mu_dm, se_dm, K_dm = mu_se(b["dm"])
        mu_p, se_p, K_p = mu_se(b["pair"])
        muf, _, Kf = mu_se(b["f"])
        munf, _, Knf = mu_se(b["nf"])
        # pooled difference of means with CR1 cluster-robust SE (PRE_REGISTRATION.md:96-103)
        N1, N0, S1, S0 = b["N1"], b["N0"], b["S1"], b["S0"]
        pooled = pooled_se = None
        if N1 and N0:
            m1, m0 = S1 / N1, S0 / N0
            pooled = m1 - m0
            Kc = len(b["u"])
            if Kc >= 2:
                ss = 0.0
                for (fs, fn, nfs, nfn) in b["u"]:
                    ss += ((fs - fn * m1) / N1 - (nfs - nfn * m0) / N0) ** 2
                pooled_se = math.sqrt(ss * Kc / (Kc - 1))
        ks, ks_nk = kstrat(cell)
        ci = cell * 4
        wv = wcell.get(cell)
        mu_w, se_w, K_w = mu_se(wv) if wv else (None, None, 0)
        se_head = se_dm if se_dm is not None else se_d
        se_two = None
        if lane == "W" and se_head is not None and se_w is not None:
            se_two = max(se_head, se_w)
        nd = disc[cell]
        results[f"{arm}|{lane}|{band}|{trig}|{h}"] = {
            "arm": arm, "lane": lane, "band": band, "trigger": trig, "h": h,
            # HEADLINE: per-cluster (mean on trigger slots - mean on non-trigger slots),
            # k-demeaned, averaged across clusters
            "mu_kdemeaned": mu_dm, "se_kdemeaned": se_dm, "K_kdemeaned": K_dm,
            # same without k-demeaning: the gap against mu_kdemeaned IS the k confound
            "mu_cluster": mu_d, "se_cluster": se_d, "K_cluster": K_d,
            # pre-registered pooled between-condition difference, CR1 clustered
            "mu_pooled_cr1": pooled, "se_pooled_cr1": pooled_se,
            "n_slots_fire": N1, "n_slots_nofire": N0,
            # within-row paired difference over discordant rows only (the old headline)
            "mu_rowpaired": mu_p, "se_rowpaired": se_p, "K_rowpaired": K_p,
            # k-stratified point estimate, no SE
            "mu_kstrat": ks, "n_k_with_both": ks_nk,
            "mean_fire_arm": muf, "K_fire": Kf,
            "mean_nofire_arm": munf, "K_nofire": Knf,
            "se_wallet_cluster": se_w, "K_wallet": K_w,
            "se_twoway_upper": se_two,
            "n_discordant_rows": nd, "n_rows": rowcnt[cell],
            "n_eval_fire": kcens[ci], "n_censored_fire": kcens[ci + 1],
            "n_eval_nofire": kcens[ci + 2], "n_censored_nofire": kcens[ci + 3],
            "censored_share": (
                (kcens[ci + 1] + kcens[ci + 3]) /
                (kcens[ci] + kcens[ci + 1] + kcens[ci + 2] + kcens[ci + 3])
                if (kcens[ci] + kcens[ci + 1] + kcens[ci + 2] + kcens[ci + 3]) else None),
            "provisional": bool(nd < 30 or K_d < 30),
            "provisional_reason": ("discordant<30" if nd < 30 else "") +
                                  ("," if nd < 30 and K_d < 30 else "") +
                                  ("clusters<30" if K_d < 30 else ""),
        }

    out = {
        "phase": "measure",
        "arms_run": use_arms,
        "n_row_files": len(rfs), "n_tail_files": len(tfs),
        "row_files_first": os.path.basename(rfs[0]) if rfs else None,
        "row_files_last": os.path.basename(rfs[-1]) if rfs else None,
        "median_slot_used": median_slot,
        "tail_min_s": tail_min_s,
        "demeaned": not args.no_demean,
        "cluster_unit": "lane W: mint; lane C: creator (PRE_REGISTRATION.md:24-26)",
        "estimators": {
            "mu_kdemeaned": ("HEADLINE. Per cluster, mean forward log return on trigger slots "
                             "minus on non-trigger slots, after subtracting the per-(cell,k) mean "
                             "return so the k main effect cannot enter; then the mean across "
                             "clusters. SE = stdev(cluster values)/sqrt(K)."),
            "mu_cluster": "same, without k-demeaning. The gap to mu_kdemeaned is the k confound.",
            "mu_pooled_cr1": ("PRE_REGISTRATION.md:96-103 as written: the pooled difference in "
                              "mean forward log return between the two conditions, slot-level, "
                              "with a CR1 cluster-robust SE."),
            "mu_rowpaired": ("within-row paired difference on discordant rows only. Reported for "
                             "continuity with the first build; it conditions on rows that cross "
                             "the trigger boundary and is NOT the headline."),
            "mu_kstrat": "k-stratified point estimate, equal weight per k. No SE available.",
        },
        "join": join_stats,
        "counters": dict(counters),
        "acc_entries": len(acc), "wacc_entries": len(wacc),
        "n_clusters_seen": len(cl_ids), "n_wallets_seen": len(w_ids),
        "results": results,
        "peak_rss_kb": max(g.peak_rss, rss_kb()),
        "min_mem_available_kb": g.min_avail,
        "elapsed_s": round(time.time() - t0, 1),
    }
    with open(os.path.join(OUTDIR, args.measure_out), "w") as f:
        json.dump(out, f, indent=1)
    brief = {k: v for k, v in out.items() if k != "results"}
    brief["n_result_cells"] = len(results)
    print(json.dumps(brief, indent=1))
    return out


# ---------------------------------------------------------------- phase: report
def fmt(mu, se, nd=None, K=None):
    if mu is None:
        return "—"
    if se is None:
        return f"{mu:+.4f} (SE n/a)"
    lo, hi = mu - 2 * se, mu + 2 * se
    sep = "" if (lo <= 0 <= hi) else "*"
    return f"{mu:+.4f} ± {2*se:.4f}{sep}"


def phase_report(args):
    files = [x.strip() for x in args.measure_in.split(",") if x.strip()]
    res, meta = {}, None
    for fn in files:
        d = json.load(open(os.path.join(OUTDIR, fn)))
        res.update(d["results"])
        meta = d if meta is None else meta
    scan = json.load(open(os.path.join(OUTDIR, args.scan_out)))
    lines = []
    A = lines.append
    A("<!-- generated by skip_edge.py report -->")
    A("")
    for lane in LANES:
        for band in BANDS:
            A(f"### lane {lane} · band `{band}` (k {BAND_RANGE[band][0]}–{BAND_RANGE[band][1]})")
            A("")
            A("| trigger | h | split μ±2SE | naive_late μ±2SE | naive μ±2SE | K | disc | cens |")
            A("|---|---|---|---|---|---|---|---|")
            for trig in TRIGS:
                for h in HS:
                    row = []
                    K = dd = cs = "—"
                    for arm in ("split", "naive_late", "naive"):
                        c = res.get(f"{arm}|{lane}|{band}|{trig}|{h}")
                        if c is None:
                            row.append("—")
                            continue
                        s = fmt(c["mu_kdemeaned"], c["se_kdemeaned"])
                        if c["provisional"]:
                            s += " ᵖ"
                        row.append(s)
                        if arm == "split":
                            K = c["K_kdemeaned"] or c["K_cluster"]
                            dd = c["n_discordant_rows"]
                            cs = ("—" if c["censored_share"] is None
                                  else f"{100*c['censored_share']:.0f}%")
                    A(f"| {trig} | {h} | {row[0]} | {row[1]} | {row[2]} | {K} | {dd} | {cs} |")
            A("")
    path = os.path.join(OUTDIR, args.report_out)
    with open(path, "w") as f:
        f.write("\n".join(lines))
    print(f"wrote {path} ({len(lines)} lines)")


# ---------------------------------------------------------------- cli
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("phase", choices=["scan", "measure", "report"])
    ap.add_argument("--limit-files", type=int, default=None)
    ap.add_argument("--limit-tail-files", type=int, default=None)
    ap.add_argument("--median-slot", type=int, default=None)
    ap.add_argument("--min-mints", type=int, default=5)
    ap.add_argument("--tail-min-s", type=int, default=None)
    ap.add_argument("--arms", default="split,naive,naive_late")
    ap.add_argument("--max-acc", type=int, default=MAX_ACC_ENTRIES)
    ap.add_argument("--no-demean", action="store_true")
    ap.add_argument("--drop-unlabelable", action="store_true")
    ap.add_argument("--keep-unlabelled", action="store_true")
    ap.add_argument("--row-files", default=None)
    ap.add_argument("--tail-files", default=None)
    ap.add_argument("--scan-out", default="scan.json")
    ap.add_argument("--measure-out", default="measure.json")
    ap.add_argument("--measure-in", default="measure.json")
    ap.add_argument("--report-out", default="RESULT_TABLES.md")
    args = ap.parse_args()
    avail = mem_available_kb()
    if avail < MEM_FLOOR_KB:
        raise SystemExit(f"ABORT before start: MemAvailable {avail} kB < {MEM_FLOOR_KB} kB")
    print(f"# start MemAvailable {avail} kB", file=sys.stderr)
    try:
        if args.phase == "scan":
            phase_scan(args)
        elif args.phase == "measure":
            phase_measure(args)
        else:
            phase_report(args)
    except MemoryError as e:
        raise SystemExit(str(e))


if __name__ == "__main__":
    main()
