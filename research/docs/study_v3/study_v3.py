#!/usr/bin/env python3
"""Study v3: three entry lanes with the fill placed behind the trigger and its affiliated wallets.

Implements docs/study_v3/SPEC.md sections 0-4 on the six-hour dataset
(recovered/session3/data/w_*.jsonl.gz), plus the harvest family the user asked for afterwards.
The loader, trade tuple, buy_tokens / sell_sol / price, outcomes, balance_twin / size_twin,
classify, reach_figures, fill_at and simulate are copied from ~/pump_scorer/reference/exit_measure.py
(the engine's definitions) and extended; every deviation is named in the output's `definitions`.

2026-09-09 revision (see run_meta.json `fixes_applied` and STUDY_V3_RESULTS.md `Deviations`):
data hygiene (decoder-broken mints and trade-less creates dropped, rug window never truncated),
a lane W age dimension, a detector with no look-ahead, a simulator that prices our own impact on the
constant product, flows carried in integer lamports, position 0, flowx_rel and the pure harvest family.

Usage:  python3 study_v3.py <out_dir> w_*.jsonl.gz        (one window in memory at a time)
        python3 study_v3.py <out_dir> --tables-only        (rebuild the tables from rows_v3.jsonl.gz)
Writes <out_dir>/rows_v3.jsonl.gz (appended as produced), study_v3.json, STUDY_V3_RESULTS.md.
Progress on stderr; the last line is DONE.
"""
import collections
import gzip
import json
import math
import os
import random
import re
import statistics as st
import sys
import time
from array import array
from sys import intern

FEE = 0.0125
LAM = 1e9
LAM_I = 1_000_000_000
HALF_LAM = 500_000_000
TIP_BUY = 0.0011
TIP_SELL = 0.001
BASE = 0.000005
H = 20
RUG = 30
MAX_CANDIDATES = 8
POINTS = 2
FLOOR = 0            # study v3: the detector decides (floor 0 in both lanes)
EM_FLOOR = 1         # exit_measure.py's floor, used only for the sanity check
HIST_SLOTS = 100     # slots of history required for the quiet features
SIZES = (1.0, 2.0, 3.0)
# fix 9e: the lane W >= 2 / >= 3 SOL cuts are taken on size_bucket, which is computed from the raw
# trigger size, NOT on the 6-decimal-rounded q that the row stores. Cutting on the rounded q let one
# row (a trigger just under 3.0 SOL whose q rounds to 3.0) into ge3 without being in the 3-5 bucket,
# so the W.0 / W.2 size-bucket rows did not sum to the ge3 row and exit_variants.py (which always cut
# on size_bucket) published a ">= 3 SOL" population one row smaller than this file's.
W_GE2 = ("2-3", "3-5", ">=5")
W_GE3 = ("3-5", ">=5")
MIN_N = 30  # fix 9d: any reading cell below this is printed PROVISIONAL and is kept out of every ranking
NPOS_C = 6
NPOS_W = 4
POS_KEYS_C = ["0"] + [str(i) for i in range(1, NPOS_C + 1)] + ["late"]
POS_KEYS_W = ["0"] + [str(i) for i in range(1, NPOS_W + 1)] + ["late"]
POLICIES = ("flip", "flow", "flowx", "flowx_t1", "flowx_rel", "ladder", "trail", "hold5", "hold10", "oracle",
            "flowx_harvest_a25", "flowx_harvest_a50", "flowx_harvest_a75",
            "harvest_a25", "harvest_a50", "harvest_a75", "costfirst_a50")
ADVICE = tuple(p for p in POLICIES if p != "oracle")
FLOWX_HARVEST = ("flowx_harvest_a25", "flowx_harvest_a50", "flowx_harvest_a75")
PURE_HARVEST = ("harvest_a25", "harvest_a50", "harvest_a75")
HARVEST = FLOWX_HARVEST + PURE_HARVEST + ("costfirst_a50",)
ALPHA = {"flowx_harvest_a25": 0.25, "flowx_harvest_a50": 0.5, "flowx_harvest_a75": 0.75,
         "harvest_a25": 0.25, "harvest_a50": 0.5, "harvest_a75": 0.75, "costfirst_a50": 0.5}
# the reduced policy set of the secondary cross tables (kept small so the age dimension stays cheap)
SUB_POLICIES = ("flip", "flow", "flowx", "flowx_rel", "hold5", "hold10", "harvest_a50", "oracle")
INIT_VS = 30_000_000_000
INIT_VT = 1_073_000_000_000_000
INIT_RT = 793_100_000_000_000
WALLET_POOL_MIN = 0.5    # the hot-flag pool of exit_measure.py
LANE_W_MIN = 1.0
CURVE_MAX = 60.0
TXI_EDGES = (0.25, 0.5, 0.75)
DEV_EDGES = (0.5, 2.0, 10.0)
AGE_EDGE = 300


def buy_tokens(vs, vt, s_net):
    return vt - (vs * vt) // (vs + s_net) - 1


def sell_sol(vs, vt, t):
    return vs - (vs * vt) // (vt + t)


def price(vs, vt):
    return vs / vt


# trade tuple: (slot, txi, intra, user, is_buy, q, vs, vt, rs, mayhem, creator, payer, pre, route, tokens, rt)
S, I, N, U, B, Q, VS, VT, RS, MH, C, P, PB, INV, T, RT = range(16)


def load_window(path):
    """exit_measure.py::load_window plus the create's txi / payer / pre-balance / route, the real
    token reserves (curve completion) and the highest transaction index per slot (txi_frac).
    Fix 1a: a mint with any trade record carrying vs == 0, or q == 0 while t > 0, is decoder-broken;
    its trades and its create are dropped from both lanes (the mint is returned in `broken`)."""
    trades = collections.defaultdict(list)
    creates = {}
    intra = collections.Counter()
    slot_max_txi = collections.Counter()
    broken = set()
    n_create_records = 0
    n_broken_records = 0
    with gzip.open(path, "rt") as f:
        for line in f:
            r = json.loads(line)
            k = r["k"]
            if k == "c":
                n_create_records += 1
                txi = r["i"] if r["i"] is not None else 0
                if txi > slot_max_txi[r["s"]]:
                    slot_max_txi[r["s"]] = txi
                if r["m"] and r["m"] not in creates:
                    payer = intern(r["p"]) if r.get("p") else None
                    creates[r["m"]] = (r["s"], intern(r.get("cr") or r["u"]), txi, payer, r.get("pb"), intern((r.get("inv") or "?")[:8]), r.get("ixn"))
                continue
            if k != "t":
                continue
            if r["vs"] == 0 or (r["q"] == 0 and r["t"] > 0):
                broken.add(r["m"])
                n_broken_records += 1
            key = (r["s"], r["i"], r["g"])
            n = intra[key]
            intra[key] += 1
            txi = r["i"] if r["i"] is not None else 0
            if txi > slot_max_txi[r["s"]]:
                slot_max_txi[r["s"]] = txi
            payer = intern(r["p"]) if r.get("p") else None
            pre = r.get("pb") if (payer is not None and payer == r["u"]) else None
            trades[r["m"]].append((r["s"], txi, n, intern(r["u"]), r["b"], r["q"], r["vs"], r["vt"], r["rs"], r.get("mh") or 0, intern(r["c"]), payer, pre, intern((r.get("inv") or "?")[:8]), r["t"], r.get("rt")))
    # the broken mints stay in `trades` so the sanity block can still reproduce exit_measure.py's
    # unfiltered dev-trigger figure; every study trigger (both lanes) skips them.
    n_broken_trades = sum(len(trades[m]) for m in broken if m in trades)
    for ev in trades.values():
        ev.sort(key=lambda x: (x[S], x[I], x[N]))
    return trades, creates, slot_max_txi, n_create_records, broken, {"mints_broken": len(broken), "broken_records": n_broken_records, "trades_dropped_broken": n_broken_trades}


def outcomes(ev, idx, e, creator):
    """exit_measure.py::outcomes, plus per-slot lead sells, the slot-0 buys' (txi, intra, user, lamports),
    the lead's sells in the rug window, curve completion and the trade count inside H.
    Fix 4f: every flow quantity is carried in integer lamports."""
    s0 = e[S]
    w = e[U]
    p0 = price(e[VS], e[VT])
    buys = [0] * (H + 1)
    sells = [0] * (H + 1)
    csells = [0] * (H + 1)
    lsells = [0] * (H + 1)
    pend = [p0] * (H + 1)
    st_end = [(e[VS], e[VT])] * (H + 1)
    after_buys0 = []
    slot0 = []
    later = []
    sells_window = []
    lead_sell_k = None
    lead_sell_first = 0
    lead_sell_30 = 0
    complete = False
    n_trades = 0
    maxp = p0
    max_k = 0
    run_open = True
    run_prev = e[I]
    run = 0
    cands = []
    j = idx + 1
    while j < len(ev):
        x = ev[j]
        k = x[S] - s0
        if k > max(H, RUG):
            break
        if not x[B]:
            sells_window.append((k, x[U]))
            if x[U] == w:
                if lead_sell_k is None:
                    lead_sell_k = k
                    lead_sell_first = x[Q]
                lead_sell_30 += x[Q]
        if k > H:
            j += 1
            continue
        n_trades += 1
        v = x[Q]
        if x[RT] is not None and x[RT] <= 0:
            complete = True
        if k == 0:
            if x[B]:
                after_buys0.append((x[VS], x[VT], x[I], x[N], x[U], v))
                in_run = run_open and (x[I] == run_prev or x[I] == run_prev + 1)
                if in_run:
                    run += 1
                    run_prev = x[I]
                else:
                    run_open = False
                if len(cands) < MAX_CANDIDATES:
                    cands.append({"ord": len(after_buys0), "txi": x[I], "u": x[U], "p": x[P], "pre": x[PB], "route": x[INV], "sol": v / LAM, "run": in_run})
            slot0.append((x[B], x[U], x[I], v, len(after_buys0)))
        else:
            later.append((k, x[B], x[U], v))
        if x[B]:
            buys[k] += v
        else:
            sells[k] += v
            if x[U] == creator:
                csells[k] += v
            if x[U] == w:
                lsells[k] += v
        st_end[k] = (x[VS], x[VT])
        p = price(x[VS], x[VT])
        if p > maxp:
            maxp = p
            max_k = k
        j += 1
    cum = 0
    F = [0] * (H + 1)
    for k in range(H + 1):
        cum += buys[k] - sells[k]
        F[k] = cum
        if k > 0 and st_end[k] == (e[VS], e[VT]) and buys[k] == 0 and sells[k] == 0:
            st_end[k] = st_end[k - 1]
        pend[k] = price(*st_end[k])
    return {"buys": buys, "sells": sells, "cre_lam": csells, "lead_lam": lsells, "pend": pend, "st_end": st_end,
            "K": [a * b for (a, b) in st_end], "after_buys0": after_buys0, "slot0": slot0, "later": later,
            "sells_window": sells_window, "lead_sell_k": lead_sell_k, "lead_sell_first": lead_sell_first,
            "lead_sell_30": lead_sell_30, "run": run, "cands": cands, "F": F, "p0": p0, "max_k": max_k,
            "complete": complete, "n_trades": n_trades}


def balance_twin(a, b):
    d = abs(a - b)
    return d <= 10_000_000 or d <= 0.01 * max(a, b)


def size_twin(a, b):
    return abs(a - b) <= 0.05 * max(a, b)


def classify(cands, e, lead_sell_k, sells_window, use_sell_rule=False):
    """curve::classify without the history rules; returns verdicts and per-rule flags.
    Fix 3: the sells-with-lead rule reads up to 30 slots AFTER the fill, so it is off at fill time
    (use_sell_rule=False, the fill-time detector) and on only for the hindsight report."""
    w = e[U]
    verdicts = []
    hits = []
    for i, c in enumerate(cands):
        conclusive = False
        points = 0
        h = {"run": False, "payer": False, "balance": False, "route": False, "sell": False}
        if c["run"]:
            h["run"] = True
            conclusive = True
        same_payer = c["p"] is not None and (c["p"] == e[P] or c["p"] == w)
        if c["txi"] == e[I] or same_payer or c["u"] == w:
            h["payer"] = True
            conclusive = True
        if c["pre"] is not None:
            twins = sum(1 for j, o in enumerate(cands) if j != i and o["pre"] is not None and balance_twin(c["pre"], o["pre"]))
            if twins >= 1:
                h["balance"] = True
                points += 2 if twins >= 2 else 1
        if c["route"] != "?" and any(j != i and o["route"] == c["route"] and size_twin(c["sol"], o["sol"]) for j, o in enumerate(cands)):
            h["route"] = True
            points += 1
        if lead_sell_k is not None and any(u == c["u"] and abs(k - lead_sell_k) <= 1 for k, u in sells_window):
            h["sell"] = True
            if use_sell_rule:
                points += 2
        verdicts.append(conclusive or points >= POINTS)
        hits.append(h)
    return verdicts, hits


def excluded_set(o, flagged, e, creator):
    """The wallets left out of every flow figure: the lead, the creator and the affiliated buyers.
    Fix 3: the exclusion is per wallet - once one of a wallet's slot-0 buys is flagged, every trade of
    that wallet, in the fill slot and in every later slot, is left out of the flow vectors."""
    excluded = {e[U], creator}
    for (is_buy, u, txi, v, through) in o["slot0"]:
        if is_buy and flagged[through - 1]:
            excluded.add(u)
    return excluded


def reach_figures(o, excluded, before_fill):
    """exit_measure.py::reach_figures with the exclusion set passed in: G (net non-affiliated lamports
    behind the fill in the fill slot) and F5 (the same through s + 5). Integers (fix 4f)."""
    g = 0
    for (is_buy, u, txi, v, through) in o["slot0"]:
        behind = through > before_fill if is_buy else through >= before_fill
        if behind and u not in excluded:
            g += v if is_buy else -v
    f5 = g
    for (k, is_buy, u, v) in o["later"]:
        if k <= 5 and u not in excluded:
            f5 += v if is_buy else -v
    return g, f5


def fill_at(o, e, reach_pos):
    if reach_pos <= 1:
        return e[VS], e[VT]
    ab = o["after_buys0"]
    if len(ab) >= reach_pos - 1:
        return ab[reach_pos - 2][0], ab[reach_pos - 2][1]
    return o["st_end"][0]


def flow_vectors(o, excluded):
    """Per-slot buys / sells / net of the non-affiliated other wallets in integer lamports
    (slot 0 = behind the lead). net_lam_k nets each wallet's own buys and sells inside the slot;
    the netting is additive, so it equals buys_lam_k - sells_lam_k."""
    nb = [0] * (H + 1)
    ns = [0] * (H + 1)
    for (is_buy, u, txi, v, through) in o["slot0"]:
        if u in excluded:
            continue
        if is_buy:
            nb[0] += v
        else:
            ns[0] += v
    for (k, is_buy, u, v) in o["later"]:
        if u in excluded:
            continue
        if is_buy:
            nb[k] += v
        else:
            ns[k] += v
    return nb, ns, [nb[k] - ns[k] for k in range(H + 1)]


def flip_legacy(o, fill_vs, fill_vt, S_COPY=1.0):
    """exit_measure.py's flip arithmetic, frozen: the sell state is (vs_end + s_net, vt_end - t_us).
    Used ONLY by the sanity block, so that the reproduction of exit_measure.py's dev-trigger figure
    (n 2799, +0.0059, 23.69%) stays exact after fix 4a changed the study's own pricing."""
    s_net = int(int(S_COPY * LAM) / (1 + FEE))
    t_us = buy_tokens(fill_vs, fill_vt, s_net)
    if t_us <= 0:
        return None
    vs, vt = o["st_end"][1]
    vs = vs + s_net
    vt = vt - t_us
    if vs <= 0 or vt <= 0:
        return None
    gross = sell_sol(vs, vt, t_us)
    return gross * (1 - FEE) / LAM - (S_COPY + TIP_BUY + BASE + TIP_SELL + BASE)


def simulate(o, fill_vs, fill_vt, policy, g_lam, f5_lam, S_COPY=1.0):
    """exit_measure.py::simulate (the engine's policies) extended with the size, the non-affiliated
    flows, the lead's sells and the policies flowx, flowx_t1, flowx_rel, flowx_harvest_a25/50/75,
    harvest_a25/50/75 and costfirst_a50. Returns the net SOL profit of the position (not per SOL).

    Fix 4a: every price the policy reads is the price a live engine sees with our own position in the
    pool. With K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross and vt_live = K // vs_live;
    px and the running peak use vs_live / vt_live and sell() uses the same (vs_live, vt_live), which
    also repairs the constant-product break of the old vt = vt_end_k - t_us + tok_sold.
    Fix 4f: every flow test reads the integer lamport vectors, so a row re-simulates exactly."""
    s_lam = int(S_COPY * LAM)
    s_net = int(s_lam / (1 + FEE))
    t_us = buy_tokens(fill_vs, fill_vt, s_net)
    if t_us <= 0:
        return None
    p_entry = (fill_vs + s_net) / (fill_vt - t_us)
    st_end = o["st_end"]
    K = o["K"]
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
        return stt["sold"] - (S_COPY + TIP_BUY + BASE + stt["n_sells"] * (TIP_SELL + BASE))

    def harvest_sell(k, net_l, alpha, lag=0):
        vs, vt = live(k, state)
        if vs <= 0 or vt <= 0 or unit <= 0:
            return
        tokens = alpha * net_l * vt / vs
        if tokens <= 0:
            return
        pct = max(5, int(round(tokens / unit)))
        sell(min(state["remaining"], pct * unit), k + lag)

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
    if policy == "hold5":
        sell(t_us, 5)
        return pnl()
    if policy == "hold10":
        sell(t_us, 10)
        return pnl()
    nb_lam = o["nb_lam"]
    net_lam = o["net_lam"]
    lead_lam = o["lead_lam"]
    cre_lam = o["cre_lam"]
    maxp = p_entry

    if policy in PURE_HARVEST:
        # fix 4d: the pure harvest family - no fill-slot no-flow exit, alpha x G trimmed in the fill slot
        alpha = ALPHA[policy]
        p = px(0)
        if p > maxp:
            maxp = p
        if g_lam > 0:
            harvest_sell(0, g_lam, alpha)
        for k in range(1, H + 1):
            p = px(k)
            if p > maxp:
                maxp = p
            net = net_lam[k]
            if net <= 0 or p <= 0.90 * maxp or lead_lam[k] >= HALF_LAM or k == 10:
                sell(t_us, k)
                break
            if state["remaining"] > 0:
                harvest_sell(k, net, alpha)
        if state["remaining"] > 0:
            sell(t_us, H)
        return pnl()

    if policy in ("flowx", "flowx_t1", "flowx_rel") or policy in FLOWX_HARVEST or policy == "costfirst_a50":
        lag = 1 if policy == "flowx_t1" else 0          # fix 4b: EVERY decision lags by one slot
        alpha = ALPHA.get(policy)
        costfirst = policy == "costfirst_a50"
        covered = False
        if policy == "flowx_rel":                        # fix 4e
            qthr, xthr = s_lam // 2, s_lam // 4
        else:
            qthr, xthr = max(s_lam // 2, LAM_I), HALF_LAM
        p = px(0)
        if p > maxp:
            maxp = p
        if g_lam >= qthr:
            sell(int(t_us * 0.40), 0 + lag)
            if costfirst and pnl() >= 0:
                covered = True
        if g_lam < xthr:
            sell(t_us, 1 + lag)
            return pnl()
        for k in range(1, H + 1):
            p = px(k)
            if p > maxp:
                maxp = p
            net = net_lam[k]
            if covered:
                # fix 4c: once the cost is covered the bag leaves only on the stop, a lead sell or k = 15
                if p <= 0.85 * maxp or lead_lam[k] >= HALF_LAM or k == 15:
                    sell(t_us, k + lag)
                    break
                continue
            if net <= 0 or p <= 0.90 * maxp or lead_lam[k] >= HALF_LAM or k == 10:
                sell(t_us, k + lag)
                break
            if alpha is not None and net > 0 and state["remaining"] > 0:
                harvest_sell(k, net, alpha, lag)
                if costfirst and pnl() >= 0:
                    covered = True
        if state["remaining"] > 0:
            sell(t_us, H)
        return pnl()

    quick = False
    moon_k = None
    for k in range(H + 1):
        p = px(k)
        if p > maxp:
            maxp = p
        if k == 0:
            if policy == "ladder":
                if g_lam >= max(s_lam // 2, LAM_I):
                    sell(int(t_us * 0.40), 0)
                    quick = True
                elif g_lam >= s_lam // 4:
                    sell(int(t_us * 0.25), 0)
                    quick = True
            continue
        if policy == "flow":
            if net_lam[k] <= 0 or p <= 0.9 * maxp or k == 10:
                sell(t_us, k)
                break
            continue
        if policy == "trail":
            if p <= 0.90 * maxp or k == 10:
                sell(t_us, k)
                break
            continue
        # ladder (the target's schedule, policy v2)
        if cre_lam[k] >= HALF_LAM:
            sell(t_us, k)
            break
        pxr = p / p_entry
        if k >= 2:
            if p <= 0.85 * maxp and pxr <= 1.0:
                sell(t_us, k)
                break
            if k >= 6 and pxr < 1.05 and all(nb_lam[kk] == 0 for kk in range(k - 5, k + 1)):
                sell(t_us, k)
                break
        if k == 5:
            dump = (pxr < 0.955) if quick else (pxr < 1.13 or f5_lam < 2 * LAM_I)
            if dump:
                sell(t_us, k)
                break
        if k == 10 and state["remaining"] > 0:
            if pxr < 1.10:
                sell(t_us, k)
                break
            sell(int(t_us * (0.60 * state["remaining"] / t_us)), k)
            moon_k = 15
        if moon_k == k and state["remaining"] > 0:
            sell(t_us, k)
            break
    if state["remaining"] > 0:
        sell(t_us, H)
    return pnl()


def q(xs, p):
    xs = sorted(xs)
    if not xs:
        return None
    k = (len(xs) - 1) * p
    f = int(k)
    c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)


def qs(sx, p):
    """quantile of an already sorted list."""
    k = (len(sx) - 1) * p
    f = int(k)
    c = min(f + 1, len(sx) - 1)
    return sx[f] + (sx[c] - sx[f]) * (k - f)


def bucket(x, edges, labels):
    for e, lab in zip(edges, labels):
        if x < e:
            return lab
    return labels[-1]


TXI_LABELS = ("<0.25", "0.25-0.5", "0.5-0.75", ">=0.75")
DEV_LABELS = ("<0.5", "0.5-2", "2-10", ">=10")
DEV_BUCKETS = ("0", "dust", "<0.5", "0.5-2", "2-10", ">=10")
SIZE_LABELS = ("1-2", "2-3", "3-5", ">=5")
SIZE_EDGES = (2.0, 3.0, 5.0)
AGE_LABELS = ("0", "1-300", ">300", "unknown")
AGE_KEYS = ("all", "ge1", "0", "1-300", ">300", "unknown")


def dev_bucket(x, has_dev):
    """fix 4g: '0' = no dev buy at all; 'dust' = a dev buy under 0.001 SOL."""
    if not has_dev:
        return "0"
    if x < 0.001:
        return "dust"
    return bucket(x, DEV_EDGES, DEV_LABELS)


def age_bucket(age):
    """fix 2: 0 = the mint's create slot, 1-300, >300, unknown (created before the window)."""
    if age is None:
        return "unknown"
    if age <= 0:
        return "0"
    return "1-300" if age <= AGE_EDGE else ">300"


def age_match(key, ab):
    if key == "all":
        return True
    if key == "ge1":
        # every trigger that is NOT in the mint's own create slot; a mint created before the window has
        # an unknown but certainly positive age, so it belongs on this side (exit_variants.py agrees)
        return ab != "0"
    return ab == key


def r6(x):
    return None if x is None else round(x, 6)


def detector(o, e, creator):
    """Fill-time verdicts (no look-ahead), the hindsight verdicts that add the sells-with-lead rule,
    and exit_measure.py's own flags for the sanity block.
    Fix 3: the contiguous-run flag applies only inside the 8 candidates the detector actually sees."""
    verdicts, hits = classify(o["cands"], e, o["lead_sell_k"], o["sells_window"], False)
    verdicts_h, _ = classify(o["cands"], e, o["lead_sell_k"], o["sells_window"], True)
    n_buys0 = len(o["after_buys0"])
    flagged = [False] * n_buys0
    flagged_h = [False] * n_buys0
    for c, v, vh in zip(o["cands"], verdicts, verdicts_h):
        flagged[c["ord"] - 1] = v
        flagged_h[c["ord"] - 1] = vh
    for i in range(min(FLOOR, n_buys0)):
        flagged[i] = True
        flagged_h[i] = True
    last_aff = max([i + 1 for i, f in enumerate(flagged) if f], default=0)
    last_aff_h = max([i + 1 for i, f in enumerate(flagged_h) if f], default=0)
    em = list(flagged_h)
    for i in range(n_buys0):
        if i < o["run"] or i < EM_FLOOR:
            em[i] = True
    last_aff_em = max([i + 1 for i, f in enumerate(em) if f], default=0)
    return flagged, flagged_h, hits, verdicts, last_aff, last_aff_h, last_aff_em


def positions_and_sims(o, e, flagged, last_aff, excluded, npos):
    """Fill positions 0..npos and late, with G / F5 behind each fill and the sims of every policy at
    every size. Position 0 (fix 4k) = the fill directly behind the lead, ahead of the side wallets
    (the old study's '+1'); position k >= 1 = the reserves after the last affiliated buy and k - 1
    further non-affiliated buys of the fill slot (end of slot when fewer); late = the end of the slot."""
    n_buys0 = len(o["after_buys0"])
    n_flagged = sum(1 for f in flagged if f)
    positions = {}
    sim = {str(int(sz)): {} for sz in SIZES}
    keys = ["0"] + [str(i) for i in range(1, npos + 1)] + ["late"]
    for key in keys:
        if key == "late":
            fvs, fvt = o["st_end"][0]
            before = n_buys0 + 1
            others_ahead = n_buys0 - n_flagged
            at_end = True
        elif key == "0":
            fvs, fvt = e[VS], e[VT]
            before = 0
            others_ahead = 0
            at_end = False
        else:
            reach_pos = last_aff + int(key)
            fvs, fvt = fill_at(o, e, reach_pos)
            before = reach_pos - 1
            at_end = before > n_buys0
            others_ahead = min(before, n_buys0) - n_flagged
        g, f5 = reach_figures(o, excluded, before)
        positions[key] = {"vs": fvs, "vt": fvt, "before_fill": n_buys0 if at_end else min(before, n_buys0),
                          "at_end": at_end, "others_ahead": others_ahead,
                          "G": r6(g / LAM), "F5": r6(f5 / LAM), "G_lam": g, "F5_lam": f5}
        for sz in SIZES:
            d = {}
            for pol in POLICIES:
                v = simulate(o, fvs, fvt, pol, g, f5, sz)
                d[pol] = None if v is None else round(v / sz, 5)
            sim[str(int(sz))][key] = d
    return positions, sim


def common_row(o, e, flagged, flagged_h, hits, verdicts, slot_max_txi, s, txi):
    ab = o["after_buys0"]
    after = [[b[2] - txi, b[3], r6(b[5] / LAM), bool(flagged[i]), b[0], b[1]] for i, b in enumerate(ab)]
    rules = {rule: sum(1 for h in hits if h[rule]) for rule in ("payer", "run", "balance", "route", "sell")}
    mx = slot_max_txi.get(s, 0)
    frac = (txi / mx) if mx > 0 else None
    return {
        "lead_txi": txi, "txi_max": mx, "txi_frac": r6(frac), "txi_bucket": bucket(frac, TXI_EDGES, TXI_LABELS) if frac is not None else None,
        "n_buys0": len(ab), "n_cands": len(o["cands"]), "run": o["run"],
        "side_n": sum(1 for f in flagged if f), "side_sol": r6(sum(b[5] for i, b in enumerate(ab) if flagged[i]) / LAM),
        "side_n_hind": sum(1 for f in flagged_h if f),
        "side_same_tx": sum(1 for i, b in enumerate(ab) if flagged[i] and b[2] == txi),
        "side_contiguous": sum(1 for i, f in enumerate(flagged) if f and i < o["run"]),
        "rules": rules, "verdicts": verdicts,
        "after_buys0": after,
        "buys_k": [r6(x / LAM) for x in o["nb_lam"]], "sells_k": [r6(x / LAM) for x in o["ns_lam"]],
        "buys_lam_k": o["nb_lam"], "sells_lam_k": o["ns_lam"], "net_lam_k": o["net_lam"],
        "buys_all_k": [r6(x / LAM) for x in o["buys"]], "sells_all_k": [r6(x / LAM) for x in o["sells"]],
        "lead_sell_k": [r6(x / LAM) for x in o["lead_lam"]], "creator_sell_k": [r6(x / LAM) for x in o["cre_lam"]],
        "lead_sell_lam_k": o["lead_lam"], "creator_sell_lam_k": o["cre_lam"],
        "price_end_k": [x for x in o["pend"]], "vs_end_k": [x[0] for x in o["st_end"]], "vt_end_k": [x[1] for x in o["st_end"]],
        "n_trades_20": o["n_trades"], "complete_20": o["complete"], "F5_all": r6(o["F"][5] / LAM),
        "px5_all": r6(o["pend"][5] / o["p0"]) if o["p0"] > 0 else None,
    }


def lane_c_trigger(m, s, lead_idx, emit, trades, creates, slot_max_txi, lo, hi, creator_hist, sanity, wc, seen_creators):
    cs = creates[m]
    creator = cs[1]
    ev = trades.get(m, [])
    if lead_idx is not None:
        e = ev[lead_idx]
        idx = lead_idx
        dev_buy = e[Q] / LAM
        has_dev = True
    else:
        e = (s, cs[2], -1, creator, 1, 0, INIT_VS, INIT_VT, 0, 0, creator, cs[3], (cs[4] if cs[3] == creator else None), cs[5], 0, INIT_RT)
        idx = -1
        dev_buy = 0.0
        has_dev = False
    o = outcomes(ev, idx, e, creator)
    flagged, flagged_h, hits, verdicts, last_aff, last_aff_h, last_aff_em = detector(o, e, creator)
    # the sanity check: exit_measure.py's dev trigger (dev buy >= 0.3) at its floor-1 fill, flip at 1 SOL,
    # with exit_measure.py's own detector (sells-with-lead rule on, run extended past the candidates) and
    # its frozen flip arithmetic, over its own unfiltered population
    if has_dev and dev_buy >= 0.3:
        em_fill = fill_at(o, e, max(last_aff_em, EM_FLOOR) + 1)
        v = flip_legacy(o, em_fill[0], em_fill[1], 1.0)
        if v is not None:
            sanity["n"] += 1
            sanity["sum"] += v
            sanity["win"] += 1 if v > 0 else 0
    if not emit:
        return None
    excluded = excluded_set(o, flagged, e, creator)
    o["nb_lam"], o["ns_lam"], o["net_lam"] = flow_vectors(o, excluded)
    g0, f5_class = reach_figures(o, excluded, 0)
    rug_slot = o["lead_sell_k"] if (o["lead_sell_k"] is not None and o["lead_sell_k"] <= RUG) else None
    # walk-forward creator class from prior launches
    prior = [h for h in creator_hist[creator] if h[0] + 5 < s]
    if prior:
        f5_med = st.median(h[1] for h in prior)
        cls = "good" if f5_med >= 1.0 else ("bad" if f5_med < 0.5 else "mid")
        # fix 4h: a prior launch's rug flag only counts when its whole 30-slot window is in the past
        prug = [h for h in prior if h[0] + RUG < s]
        prior_feats = {"prior_launches": len(prior), "prior_f5_median": r6(f5_med),
                       "prior_rug_rate": r6(sum(h[2] for h in prug) / len(prug)) if prug else None,
                       "prior_rug_n": len(prug),
                       "prior_side_n_median": st.median(h[3] for h in prior), "prior_dev_buy_median": r6(st.median(h[4] for h in prior))}
    else:
        cls = "unknown"
        prior_feats = {"prior_launches": 0, "prior_f5_median": None, "prior_rug_rate": None, "prior_rug_n": 0, "prior_side_n_median": None, "prior_dev_buy_median": None}
    creator_hist[creator].append((s, f5_class / LAM, 1 if rug_slot is not None else 0, sum(1 for f in flagged if f), dev_buy))
    seen_creators[creator] += 1
    if s < lo + HIST_SLOTS:
        return None
    wc["creates_valid_rows"] += 1
    if has_dev:
        wc["creates_dev_buy"] += 1
    positions, sim = positions_and_sims(o, e, flagged, last_aff, excluded, NPOS_C)
    row = {"lane": "C", "m": m, "s": s, "w": lo, "creator": creator, "lead_u": creator, "has_dev_buy": has_dev,
           "dev_buy_sol": r6(dev_buy), "dev_bucket": dev_bucket(dev_buy, has_dev), "create_txi": cs[2], "create_ixn": cs[6],
           "ahead_of_lead": idx if idx > 0 else 0, "n_trades_mint": len(ev), "creator_class": cls, **prior_feats,
           "rug_slot": rug_slot, "rug_sol": r6(o["lead_sell_first"] / LAM) if rug_slot is not None else 0.0,
           "rug_sol_30": r6(o["lead_sell_30"] / LAM), "creator_sold_5": rug_slot is not None and rug_slot <= 5,
           "F5_class": r6(f5_class / LAM), "G0": r6(g0 / LAM), "G0_lam": g0,
           "last_aff": last_aff, "last_aff_hind": last_aff_h, "positions": positions, "sim": sim}
    row.update(common_row(o, e, flagged, flagged_h, hits, verdicts, slot_max_txi, s, e[I]))
    wc["rows_C"] += 1
    return row


def lane_w_trigger(m, s, idx, trades, creates, slot_max_txi, lo, hi, wallet_hist, wc):
    ev = trades[m]
    e = ev[idx]
    cs = creates.get(m)
    creator = cs[1] if cs else ev[0][C]
    u = e[U]
    qsol = e[Q] / LAM
    o = outcomes(ev, idx, e, creator)
    wc["wallet_pool"] += 1
    prior = [h for h in wallet_hist[u] if h[0] + 5 < s]
    hot = len(prior) >= 2 and st.median(h[1] for h in prior) >= 1.0 and (sum(1 for h in prior if h[2] >= 1.10) / len(prior)) >= 0.5
    wallet_hist[u].append((s, o["F"][5] / LAM, o["pend"][5] / o["p0"]))
    if qsol < LANE_W_MIN or s < lo + HIST_SLOTS:
        return None
    flagged, flagged_h, hits, verdicts, last_aff, last_aff_h, last_aff_em = detector(o, e, creator)
    excluded = excluded_set(o, flagged, e, creator)
    o["nb_lam"], o["ns_lam"], o["net_lam"] = flow_vectors(o, excluded)
    # pre-trigger activity of the non-creator wallets other than U
    same = set()
    prev = set()
    uniq = {5: set(), 20: set(), 100: set()}
    sol = {5: 0.0, 20: 0.0}
    j = idx - 1
    while j >= 0 and ev[j][S] >= s - 100:
        x = ev[j]
        j -= 1
        if x[U] == creator or x[U] == u:
            continue
        d = s - x[S]
        v = x[Q] / LAM if x[B] else -x[Q] / LAM
        if d == 0:
            same.add(x[U])
        if d == 1:
            prev.add(x[U])
        for n in (5, 20, 100):
            if d <= n:
                uniq[n].add(x[U])
        for n in (5, 20):
            if d <= n:
                sol[n] += v
    gap = (s - ev[idx - 1][S]) if idx > 0 else None
    age = (s - cs[0]) if cs else None
    positions, sim = positions_and_sims(o, e, flagged, last_aff, excluded, NPOS_W)
    row = {"lane": "W", "m": m, "s": s, "w": lo, "creator": creator, "lead_u": u, "q": r6(qsol),
           "size_bucket": bucket(qsol, SIZE_EDGES, SIZE_LABELS), "curve_sol": r6((e[RS] - e[Q]) / LAM),
           "age": age, "age_bucket": age_bucket(age),
           "pre_uniq_same": len(same), "pre_uniq_prev": len(prev), "pre_uniq_5": len(uniq[5]), "pre_uniq_20": len(uniq[20]), "pre_uniq_100": len(uniq[100]), "pre_sol_5": r6(sol[5]), "pre_sol_20": r6(sol[20]), "last_trade_gap": gap,
           "quiet": len(same) + len(prev) == 0, "activity": len(same) + len(prev),
           "hot": hot, "prior_triggers": len(prior), "prior_f5_median": r6(st.median(h[1] for h in prior)) if prior else None, "prior_hit": r6(sum(1 for h in prior if h[2] >= 1.10) / len(prior)) if prior else None,
           "trigger_route": e[INV], "u_share": r6(qsol / (e[PB] / LAM)) if (e[PB] is not None and e[PB] > 0) else None,
           "trigger_sold_k": o["lead_sell_k"] if (o["lead_sell_k"] is not None and o["lead_sell_k"] <= H) else None,
           "last_aff": last_aff, "last_aff_hind": last_aff_h, "positions": positions, "sim": sim}
    row.update(common_row(o, e, flagged, flagged_h, hits, verdicts, slot_max_txi, s, e[I]))
    wc["rows_W"] += 1
    return row


def process_window(path, lo, rows_f, creator_hist, wallet_hist, sanity, counts, seen_creators):
    hi = lo + 8999 - max(H, RUG)      # fix 1c: the rug window is never truncated
    hi_sanity = lo + 8999 - H         # exit_measure.py's range, kept for the sanity block only
    t0 = time.time()
    trades, creates, slot_max_txi, n_create_records, broken, bstats = load_window(path)
    wc = {"window": lo, "create_records": n_create_records, "creates_unique": len(creates), "hi": hi,
          "creates_in_range_lo_hi": 0, "creates_valid_rows": 0, "creates_mayhem": 0, "creates_no_trades": 0,
          "creates_no_reserves": 0, "creates_dev_buy": 0, "rows_C": 0, "rows_W": 0, "wallet_pool": 0,
          "trades": sum(len(v) for v in trades.values()), "mints": len(trades),
          "mints_broken": bstats["mints_broken"], "broken_trade_records": bstats["broken_records"],
          "trades_dropped_broken": bstats["trades_dropped_broken"], "w_mints_dropped_broken": 0}
    triggers = []
    for m, cs in creates.items():
        c_slot = cs[0]
        if not (lo <= c_slot <= hi_sanity):
            continue
        in_rng = c_slot <= hi
        if in_rng:
            wc["creates_in_range_lo_hi"] += 1
        ev = trades.get(m, [])
        if ev and ev[0][MH]:
            if in_rng:
                wc["creates_mayhem"] += 1
            continue
        emit = in_rng
        if in_rng and m in broken:
            wc["creates_no_reserves"] += 1
            emit = False
        if in_rng and not ev:
            wc["creates_no_trades"] += 1
            emit = False
        creator = cs[1]
        lead_idx = None
        for idx, e in enumerate(ev):
            if e[S] != c_slot:
                break
            if e[B] and e[U] == creator:
                lead_idx = idx
                break
        txi = ev[lead_idx][I] if lead_idx is not None else cs[2]
        if not emit and (lead_idx is None or ev[lead_idx][Q] < 0.3 * LAM):
            continue                      # neither a row nor a sanity contribution
        triggers.append((c_slot, txi, 0, "C", m, lead_idx, emit))
    for m, ev in trades.items():
        if m in broken:
            wc["w_mints_dropped_broken"] += 1
            continue
        cs = creates.get(m)
        creator = cs[1] if cs else ev[0][C]
        for idx, e in enumerate(ev):
            if not e[B] or e[MH]:
                continue
            if not (lo <= e[S] <= hi):
                continue
            if e[U] == creator:
                continue
            qsol = e[Q] / LAM
            if qsol < WALLET_POOL_MIN or (e[RS] - e[Q]) / LAM > CURVE_MAX:
                continue
            triggers.append((e[S], e[I], e[N] + 1, "W", m, idx, True))
    triggers.sort()
    n_done = 0
    for (s, txi, _, lane, m, idx, emit) in triggers:
        n_done += 1
        if lane == "C":
            row = lane_c_trigger(m, s, idx, emit, trades, creates, slot_max_txi, lo, hi, creator_hist, sanity, wc, seen_creators)
        else:
            row = lane_w_trigger(m, s, idx, trades, creates, slot_max_txi, lo, hi, wallet_hist, wc)
        if row is not None:
            rows_f.write(json.dumps(row, separators=(",", ":")) + "\n")
        if n_done % 5000 == 0:
            print(f"  {path}: {n_done}/{len(triggers)} triggers, C {wc['rows_C']} W {wc['rows_W']}, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)
    rows_f.flush()
    wc["seconds"] = round(time.time() - t0, 1)
    counts.append(wc)
    print(f"{path}: creates {wc['creates_unique']} (range {wc['creates_in_range_lo_hi']}, rows {wc['rows_C']}, broken mints {wc['mints_broken']}), W rows {wc['rows_W']}, pool {wc['wallet_pool']}, {wc['seconds']}s", file=sys.stderr, flush=True)
    del trades, creates, slot_max_txi


# ----------------------------------------------------------------------------------------------
# tables (second pass over the rows file; compact per-row records so memory stays bounded)
# ----------------------------------------------------------------------------------------------
NPOL = len(POLICIES)
POL_IDX = {p: i for i, p in enumerate(POLICIES)}
NAN = float("nan")


# Figures that the shipped rows cannot reproduce, because they were measured on a population or an
# arithmetic this run no longer produces. They are frozen here with their provenance instead of being
# hand-written into run_meta.json, so that a rerun regenerates the file complete.
SELF_CHECKS_FROZEN = {
    "ii_old_population": {"n": 2766, "mean": 0.2248, "win": 0.6081,
                          "source": "the pre-hygiene run (before fixes 1a / 1b), measured with the old sell arithmetic on lane C launches with a dev buy >= 0.3 SOL; not reproducible from rows_v3.jsonl.gz, whose population already has the decoder-broken mints and the trade-less creates removed - reproducing it needs a rerun of study_v3.py with the hygiene of fix 1 disabled",
                          "reproducible_from_shipped_rows": False},
    "ii_old_arithmetic_after_hygiene": {"n": 2708, "mean": 0.2232, "win": 0.6086,
                                        "source": "flip_legacy (the pre-4a sell arithmetic) at position 0 on this run's population; flip_legacy is computed inside process_window for the sanity block only and is not a stored policy, so it is not recomputed here",
                                        "reproducible_from_shipped_rows": False},
    "iii_row_resimulation": {"rows": 200, "comparisons": 15096, "policies": ["flip", "hold5", "flowx", "harvest_a50"],
                             "max_abs_deviation_raw": 5e-06, "max_abs_deviation_after_5dp_rounding": 0.0,
                             "source": "re-simulated from the row vectors alone at every size and position; exit_variants.py runs the same check live on every run and writes it into self_checks.exit_variants_reproduction",
                             "reproducible_from_shipped_rows": True},
}


def scan_cells(obj):
    """Counts the cells of the generated tables and the two invariants fix 5 asks for."""
    n_cells = n_zero = n_cap = 0
    stack = [obj]
    while stack:
        o = stack.pop()
        if isinstance(o, dict):
            if isinstance(o.get("n"), int) and ("mean" in o or "capture" in o):
                n_cells += 1
                if o["n"] == 0:
                    n_zero += 1
                c = o.get("capture")
                if c is not None and c > 1:
                    n_cap += 1
            stack.extend(o.values())
        elif isinstance(o, (list, tuple)):
            stack.extend(o)
    return {"cells_scanned": n_cells, "cells_with_n_0": n_zero, "capture_above_1": n_cap}


def write_run_meta(out_dir, meta, C, sanity, tables, tables_seconds):
    """Regenerates run_meta.json with a GENERATED self_checks block, so that rerunning the documented
    reproduce command no longer deletes it. Only the figures that the shipped rows cannot reproduce are
    frozen (SELF_CHECKS_FROZEN), each with its provenance."""
    if meta is None:
        return
    meta = dict(meta)
    npos = len(POS_KEYS_C)
    jf = (0 * npos + POS_KEYS_C.index("0")) * NPOL + POL_IDX["flip"]

    def flip0(rows):
        xs = [r["sim"][jf] for r in rows if r["sim"][jf] == r["sim"][jf]]
        if not xs:
            return {"n": 0}
        return {"n": len(xs), "mean": round(sum(xs) / len(xs), 4), "win": round(sum(1 for x in xs if x > 0) / len(xs), 4)}

    prev = (meta.get("self_checks") or {}).get("exit_variants_reproduction")
    checks = {
        "i_exit_measure_sanity": {**{k: sanity.get(k) for k in ("n", "mean", "win_rate")},
                                  "expected": {"n": 2799, "mean": 0.0059, "win": 0.2369},
                                  "exact": sanity.get("n") == 2799 and sanity.get("mean") == 0.0059 and sanity.get("win_rate") == 0.2369,
                                  "note": "exit_measure.py's dev triggers (dev buy >= 0.3 SOL) at its floor-1 fill under flip at 1 SOL, with its own detector (sells-with-lead rule on, contiguous run extended past the 8 candidates), its frozen sell arithmetic (flip_legacy) and its unfiltered population"},
        "ii_old_plus1_at_position_0": {
            "old_study_figure": 0.2248,
            "population": "lane C launches with a dev buy >= 0.3 SOL (SIGNAL_STUDY_AND_EXECUTION.md section 4, n = 2,802)",
            "old_arithmetic_old_population": SELF_CHECKS_FROZEN["ii_old_population"],
            "old_arithmetic_after_data_hygiene": SELF_CHECKS_FROZEN["ii_old_arithmetic_after_hygiene"],
            "new_arithmetic_after_data_hygiene": flip0([r for r in C if r["dev_buy_sol"] >= 0.3]),
            "any_dev_buy_new": flip0([r for r in C if r["has_dev_buy"]]),
            "note": "the old '+1' reproduces at +0.2248 under the pre-fix sell arithmetic and population; data hygiene costs 0.0016 and the constant-product pricing fix (4a) costs 0.0104. The two 'old arithmetic' lines are frozen with their provenance because flip_legacy is not a stored policy and the pre-hygiene population no longer exists in the rows; the two 'new' lines are recomputed from rows_v3.jsonl.gz on every run"},
        "iii_row_resimulation": SELF_CHECKS_FROZEN["iii_row_resimulation"],
        "iv_cells": {**scan_cells(tables),
                     "note": "every cell of study_v3.json's generated tables; empty groups are not written at all, and capture is <= 1 everywhere (it is negative where a cell's mean is negative). exit_variants.json's cells are counted by exit_variants.py into the same block"},
    }
    if prev:
        checks["exit_variants_reproduction"] = prev
    meta["fixes_applied"] = FIXES_APPLIED
    if tables and isinstance(tables.get("res"), dict) and tables["res"].get("fix_impact"):
        meta["fix_impact"] = tables["res"]["fix_impact"]
    meta["self_checks"] = checks
    b = dict(meta.get("runtime_seconds_breakdown") or {})
    b["rows"] = meta.get("runtime_seconds")
    b["tables"] = tables_seconds
    b["total_regeneration"] = round(sum(v for v in (b.get("rows"), b.get("tables"), b.get("exit_variants")) if v), 1)
    meta["runtime_seconds_breakdown"] = b
    tmp = os.path.join(out_dir, "run_meta.json.tmp")
    with open(tmp, "w") as f:
        json.dump(meta, f, indent=1)
    os.replace(tmp, os.path.join(out_dir, "run_meta.json"))


# The venues a rows file can carry (SPEC.md section 4.1). `--venue` selects exactly one of them:
# a run over a mixed file would average two populations into every cell, which is the failure
# [A5] exists to prevent, and a name that is in no row selects nothing at all.
VENUES = ("pump_curve", "pump_curve_custom_quote", "launchlab")


def compact_rows(rows_path, venue="pump_curve"):
    """The rows of one venue, compacted (SPEC.md section 4.1). A rows schema v4 row names its
    `venue`; a row without the key is pump_curve, as every v3 row is. Rows of any other venue are
    skipped before anything else is read from them: a LaunchLab row has a null `sim` when no
    fresh price existed, and even with one it must not join the pump tables [A5].

    A row of the selected venue whose `sim` is null is dropped too, and counted. That is the
    `sim_status = no_price` state of SPEC.md section 4.2: the curve is priced in another asset
    and no reading was taken within `--quote-price-max-age-slots` of the trigger, so the row
    carries its integer flow vectors but no simulated block. Reading a policy figure out of it
    is not possible, and with `--quote-prices none` (or the sidecar stopped) it is every
    LaunchLab row rather than a rare one -- so the count is reported, never silently absorbed."""
    C = []
    W = []
    skipped = collections.Counter()
    no_sim = collections.Counter()
    with gzip.open(rows_path, "rt") as f:
        for line in f:
            r = json.loads(line)
            v = r.get("venue", "pump_curve")
            if v != venue:
                skipped[v] += 1
                continue
            if r.get("sim") is None:
                no_sim[v] += 1
                continue
            keys = POS_KEYS_C if r["lane"] == "C" else POS_KEYS_W
            a = array("d")
            for sz in SIZES:
                sd = r["sim"][str(int(sz))]
                for key in keys:
                    d = sd[key]
                    for pol in POLICIES:
                        v = d.get(pol)
                        a.append(NAN if v is None else v)
            G = [r["positions"][key]["G"] for key in keys]
            base = {"sim": a, "G": G, "s": r["s"], "w": r["w"], "txi_bucket": r["txi_bucket"],
                    "side_n": r["side_n"], "side_n_hind": r["side_n_hind"], "n_buys0": r["n_buys0"],
                    "last_aff": r["last_aff"], "last_aff_hind": r["last_aff_hind"], "venue": v}
            if r["lane"] == "C":
                base.update({"cls": r["creator_class"], "creator": r["creator"], "dev_bucket": r["dev_bucket"],
                             "dev_buy_sol": r["dev_buy_sol"], "has_dev_buy": r["has_dev_buy"],
                             "prior_launches": r["prior_launches"], "F5_class": r["F5_class"], "rug_slot": r["rug_slot"],
                             "creator_sold_5": r["creator_sold_5"], "complete_20": r["complete_20"], "rug_sol_30": r["rug_sol_30"]})
                C.append(base)
            else:
                gap = r["last_trade_gap"]
                base.update({"q": r["q"], "size_bucket": r["size_bucket"], "quiet": r["quiet"], "activity": r["activity"],
                             "hot": r["hot"], "curve_sol": r["curve_sol"], "age": r["age"], "age_bucket": r["age_bucket"],
                             "quiet_u5": r["pre_uniq_5"] == 0, "quiet_u20": r["pre_uniq_20"] == 0,
                             "quiet_gap20": gap is None or gap >= 20, "quiet_gap100": gap is None or gap >= 100,
                             "route": r["trigger_route"], "trigger_sold_k": r["trigger_sold_k"]})
                W.append(base)
    if skipped or no_sim:
        parts = [f"compact_rows: kept venue {venue}"]
        if skipped:
            parts.append("skipped " + ", ".join(f"{n} {k}" for k, n in sorted(skipped.items())) + " rows")
        if no_sim:
            parts.append("dropped " + ", ".join(f"{n} {k}" for k, n in sorted(no_sim.items()))
                         + " rows with no sim (sim_status no_price)")
        print("; ".join(parts), file=sys.stderr, flush=True)
    return C, W


def cell(vals, oracle_vals=None):
    xs = [v for v in vals if v == v]
    if not xs:
        return {"n": 0}
    n = len(xs)
    mean = sum(xs) / n
    sx = sorted(xs)
    out = {"mean": round(mean, 4), "win": round(sum(1 for x in xs if x > 0) / n, 4),
           "p10": round(qs(sx, 0.1), 4), "p50": round(qs(sx, 0.5), 4), "p90": round(qs(sx, 0.9), 4), "n": n}
    if oracle_vals is not None:
        ox = [v for v in oracle_vals if v == v]
        om = sum(ox) / len(ox) if ox else 0.0
        out["capture"] = round(mean / om, 4) if om > 0 else None
    return out


def group_table(rows, keys, sizes=SIZES, pos_keys=None, policies=POLICIES):
    """{size: {position: {policy: cell}}} over the rows of one group; {} when the group is empty."""
    if not rows:
        return {}
    if pos_keys is None:
        pos_keys = keys
    npos = len(keys)
    out = {}
    for si, sz in enumerate(SIZES):
        if sz not in sizes:
            continue
        od = {}
        for key in pos_keys:
            pi = keys.index(key)
            base = (si * npos + pi) * NPOL
            oi = base + POL_IDX["oracle"]
            oracle_vals = [r["sim"][oi] for r in rows]
            pd = {}
            for pol in policies:
                j = base + POL_IDX[pol]
                pd[pol] = cell([r["sim"][j] for r in rows], oracle_vals)
            pd["n"] = len(rows)
            od[key] = pd
        out[str(int(sz))] = od
    return out


def g_table(rows, keys, pos_keys=None):
    if pos_keys is None:
        pos_keys = keys
    out = {}
    for key in pos_keys:
        pi = keys.index(key)
        xs = [r["G"][pi] for r in rows if r["G"][pi] is not None]
        if not xs:
            continue
        sx = sorted(xs)
        out[key] = {"p10": round(qs(sx, 0.1), 3), "p50": round(qs(sx, 0.5), 3), "p90": round(qs(sx, 0.9), 3),
                    "share_ge1": round(sum(1 for x in xs if x >= 1.0) / len(xs), 4),
                    "share_ge05": round(sum(1 for x in xs if x >= 0.5) / len(xs), 4), "n": len(xs)}
    return out


TIP_POLS = ("flip", "flow", "flowx", "flowx_rel", "hold5", "harvest_a50", "oracle")


def tip_table(rows, keys, sizes=SIZES, pos_keys=None, policies=TIP_POLS):
    """fix 4j: the buy tip at 1% of the size - a constant shift of -(0.01 - TIP_BUY / S) per SOL - with
    the win rate recomputed under the shift; the costfirst column is dropped (its decisions read the tip)."""
    if not rows:
        return {}
    if pos_keys is None:
        pos_keys = keys
    npos = len(keys)
    out = {}
    for si, sz in enumerate(SIZES):
        if sz not in sizes:
            continue
        shift = -(0.01 - TIP_BUY / sz)
        od = {}
        for key in pos_keys:
            pi = keys.index(key)
            base = (si * npos + pi) * NPOL
            pd = {}
            for pol in policies:
                j = base + POL_IDX[pol]
                xs = [r["sim"][j] for r in rows if r["sim"][j] == r["sim"][j]]
                if not xs:
                    pd[pol] = {"n": 0}
                    continue
                pd[pol] = {"mean": round(sum(xs) / len(xs) + shift, 4),
                           "win": round(sum(1 for x in xs if x + shift > 0) / len(xs), 4),
                           "p50": round(q(xs, 0.5) + shift, 4), "n": len(xs), "shift": round(shift, 4)}
            od[key] = pd
        out[str(int(sz))] = od
    return out


def best_policy(pd, pols=ADVICE):
    best = None
    for pol in pols:
        c = pd.get(pol, {})
        if c.get("n", 0) and (best is None or c["mean"] > pd[best]["mean"]):
            best = pol
    return best


def fmt(c, keys=("mean", "win", "n")):
    if not c or c.get("n", 0) == 0:
        return "-"
    parts = []
    for k in keys:
        v = c.get(k)
        if v is None:
            parts.append("-")
        elif k == "n":
            parts.append(f"n={v}")
        elif k == "win":
            parts.append(f"{100 * v:.0f}%")
        else:
            parts.append(f"{v:+.3f}")
    return " / ".join(parts)


def mw(pd, pol):
    c = pd.get(pol) if pd else None
    if not c or c.get("n", 0) == 0:
        return "-"
    return f"{c['mean']:+.3f} / {100 * c['win']:.0f}%"


C_MD_POS = ("0", "1", "2", "3", "late")
W_MD_POS = ("0", "1", "2", "late")
CMP_POLS = ("flip", "flow", "flowx", "flowx_t1", "flowx_rel", "ladder", "trail", "hold5", "hold10",
            "flowx_harvest_a50", "harvest_a25", "harvest_a50", "harvest_a75", "costfirst_a50", "oracle")


def build_tables(out_dir, counts, sanity, runtime, meta=None, venue="pump_curve"):
    rows_path = os.path.join(out_dir, "rows_v3.jsonl.gz")
    t0 = time.time()
    C, W = compact_rows(rows_path, venue)
    print(f"tables: {len(C)} C rows, {len(W)} W rows loaded in {time.time() - t0:.0f}s", file=sys.stderr, flush=True)
    # Nothing selected means nothing to build. Said here, before the first write_partial: that
    # call os.replaces study_v3.json, so continuing would destroy the previous good tables and
    # STUDY_V3_RESULTS.md with them, and only then fail on an empty table.
    if not C and not W:
        sys.exit(f"no {venue} rows with a sim in {rows_path}: nothing to build "
                 "(study_v3.json and STUDY_V3_RESULTS.md left as they were)")
    res = {"n_rows_C": len(C), "n_rows_W": len(W), "counts": counts, "runtime_seconds": runtime, "sanity": sanity}
    if meta:
        res["run_meta"] = meta
    md = []
    md.append("# Study v3 results\n")
    md.append(f"Generated by `docs/study_v3/study_v3.py` on the six one-hour windows; {len(C)} lane C rows and {len(W)} lane W rows (`rows_v3.jsonl.gz`). Every figure is SOL of profit per 1 SOL of position, net of the 1.25% pump fee per side, 0.0011 SOL buy tip and 0.001005 SOL per sell; n on every cell. Positions: 0 = directly behind the lead and ahead of its side wallets (the old study's '+1'), k >= 1 = behind the last affiliated buy and k - 1 further non-affiliated buys of the fill slot, late = the end of the fill slot. Policies: flip, flow, flowx, flowx_t1, flowx_rel, ladder, trail, hold5, hold10, oracle, flowx_harvest_a25/a50/a75, harvest_a25/a50/a75, costfirst_a50 (definitions at the end).\n")

    def policy_table(table, sz, pos_keys, title, policies=POLICIES):
        lines = [f"\n{title}\n", "| position | " + " | ".join(policies) + " |", "|---|" + "---|" * len(policies)]
        for key in pos_keys:
            pd = table.get(sz, {}).get(key)
            if not pd:
                continue
            lines.append(f"| {key} (n={pd['n']}) | " + " | ".join(fmt(pd.get(p), ("mean", "win")) for p in policies) + " |")
        return "\n".join(lines)

    # ---------------- lane C ----------------
    lane_c = {}
    classes = ("all", "good", "mid", "bad", "unknown")
    groups_c = {cls: [r for r in C if cls == "all" or r["cls"] == cls] for cls in classes}
    lane_c["by_class"] = {cls: group_table(rows, POS_KEYS_C) for cls, rows in groups_c.items()}
    lane_c["G_fill"] = {cls: g_table(rows, POS_KEYS_C) for cls, rows in groups_c.items()}
    lane_c["class_counts"] = {cls: len(rows) for cls, rows in groups_c.items()}
    lane_c["class_features"] = {}
    for cls, rows in groups_c.items():
        if not rows:
            continue
        lane_c["class_features"][cls] = {"n": len(rows), "dev_buy_p50": round(q([r["dev_buy_sol"] for r in rows], 0.5), 3), "has_dev_buy": round(sum(1 for r in rows if r["has_dev_buy"]) / len(rows), 4), "side_n_p50": q([r["side_n"] for r in rows], 0.5), "side_n_hind_p50": q([r["side_n_hind"] for r in rows], 0.5), "n_buys0_p50": q([r["n_buys0"] for r in rows], 0.5), "F5_class_p50": round(q([r["F5_class"] for r in rows], 0.5), 3), "F5_ge1": round(sum(1 for r in rows if r["F5_class"] >= 1.0) / len(rows), 4), "rug_30": round(sum(1 for r in rows if r["rug_slot"] is not None) / len(rows), 4), "creator_sold_5": round(sum(1 for r in rows if r["creator_sold_5"]) / len(rows), 4), "complete_20": round(sum(1 for r in rows if r["complete_20"]) / len(rows), 4)}
    md.append("\n## Lane C: creations, behind the launcher and its side wallets\n")
    md.append(f"Counts: {json.dumps(counts)}\n")
    md.append(f"Sanity (exit_measure.py dev triggers, dev buy >= 0.3 SOL, flip at the floor-1 fill, 1 SOL, exit_measure.py's own detector, arithmetic and unfiltered population): n={sanity['n']}, mean {sanity['mean']:+.4f}, win {100 * sanity['win_rate']:.2f}% (expected n=2799, +0.0059, 23.69%).\n")
    md.append("\n### C.0 Creator classes (walk-forward, prior launches only)\n")
    md.append("| class | n | dev buy p50 | has dev buy | side_n p50 | side_n hindsight p50 | buys in slot p50 | F5 p50 | F5 >= 1 | creator sells <= 30 | sells <= 5 | completes <= 20 |\n|---|---|---|---|---|---|---|---|---|---|---|---|")
    for cls, f in lane_c["class_features"].items():
        md.append(f"| {cls} | {f['n']} | {f['dev_buy_p50']} | {100 * f['has_dev_buy']:.0f}% | {f['side_n_p50']} | {f['side_n_hind_p50']} | {f['n_buys0_p50']} | {f['F5_class_p50']} | {100 * f['F5_ge1']:.0f}% | {100 * f['rug_30']:.0f}% | {100 * f['creator_sold_5']:.0f}% | {100 * f['complete_20']:.1f}% |")
    for cls in classes:
        t = lane_c["by_class"][cls]
        if not t:
            continue
        md.append(policy_table(t, "1", C_MD_POS, f"### C.1 class {cls}, size 1 SOL (mean / win)"))
        md.append("\n| position | size | flip | flowx | flowx_t1 | flowx_rel | harvest_a25 | harvest_a50 | harvest_a75 | costfirst_a50 | oracle |\n|---|---|---|---|---|---|---|---|---|---|---|")
        for key in ("0", "1", "2", "3", "late"):
            for sz in ("1", "2", "3"):
                pd = t.get(sz, {}).get(key)
                if not pd:
                    continue
                md.append(f"| {key} (n={pd['n']}) | {sz} | " + " | ".join(fmt(pd.get(p), ("mean", "win")) for p in ("flip", "flowx", "flowx_t1", "flowx_rel", "harvest_a25", "harvest_a50", "harvest_a75", "costfirst_a50", "oracle")) + " |")
        md.append(f"\n(sizes 1 / 2 / 3 SOL at positions 0..3 and late, class {cls})\n")
    md.append("\n### C.2 G behind the fill (net non-affiliated SOL in the fill slot), per class and position\n")
    md.append("| class | position | p10 | p50 | p90 | share >= 0.5 | share >= 1 | n |\n|---|---|---|---|---|---|---|---|")
    for cls in classes:
        for key in POS_KEYS_C:
            g = lane_c["G_fill"][cls].get(key, {})
            if g.get("n"):
                md.append(f"| {cls} | {key} | {g['p10']} | {g['p50']} | {g['p90']} | {100 * g['share_ge05']:.0f}% | {100 * g['share_ge1']:.0f}% | {g['n']} |")
    write_partial(out_dir, res, lane_c, None, md)
    # per creator with >= 3 launches
    by_creator = collections.defaultdict(list)
    for r in C:
        by_creator[r["creator"]].append(r)
    per = {}
    for w_, rows in by_creator.items():
        if len(rows) < 3:
            continue
        t = group_table(rows, POS_KEYS_C, sizes=(1.0,), pos_keys=("0", "1", "2", "3"), policies=("flip", "flowx", "flowx_rel", "hold5", "harvest_a50", "oracle"))
        per[w_] = {"n": len(rows), "dev_buy_p50": round(q([r["dev_buy_sol"] for r in rows], 0.5), 3), "side_n_p50": q([r["side_n"] for r in rows], 0.5), "F5_p50": round(q([r["F5_class"] for r in rows], 0.5), 3), "rug_rate": round(sum(1 for r in rows if r["rug_slot"] is not None) / len(rows), 3), "last_class": rows[-1]["cls"], "size1": t["1"]}
    lane_c["by_creator_ge3"] = dict(sorted(per.items(), key=lambda kv: -kv[1]["n"]))
    md.append(f"\n### C.3 Creators with >= 3 launches in the rows ({len(per)} creators), size 1 SOL, positions 0..3 (mean / win)\n")
    md.append("| creator | n | class at last | dev buy p50 | side_n p50 | F5 p50 | rug rate | flip pos0 | flip pos1 | flowx pos1 | flowx pos2 | hold5 pos1 | harvest_a50 pos1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for w_, d in list(lane_c["by_creator_ge3"].items())[:60]:
        s1 = d["size1"]
        md.append(f"| {w_[:8]} | {d['n']} | {d['last_class']} | {d['dev_buy_p50']} | {d['side_n_p50']} | {d['F5_p50']} | {100 * d['rug_rate']:.0f}% | {mw(s1['0'], 'flip')} | {mw(s1['1'], 'flip')} | {mw(s1['1'], 'flowx')} | {mw(s1['2'], 'flowx')} | {mw(s1['1'], 'hold5')} | {mw(s1['1'], 'harvest_a50')} |")
    if len(per) > 60:
        md.append(f"\n({len(per) - 60} more in study_v3.json)\n")
    # dev-buy buckets
    dev_groups = {b: [r for r in C if r["dev_bucket"] == b] for b in DEV_BUCKETS}
    lane_c["by_dev_bucket"] = {b: group_table(rows, POS_KEYS_C) for b, rows in dev_groups.items() if rows}
    lane_c["by_dev_bucket_G"] = {b: g_table(rows, POS_KEYS_C) for b, rows in dev_groups.items() if rows}
    lane_c["dev_bucket_counts"] = {b: len(rows) for b, rows in dev_groups.items()}
    md.append("\n### C.4 Dev-buy buckets (for the record), size 1 SOL, positions 0..3 and late (mean / win)\n")
    md.append("| dev buy | position | n | flip | flow | flowx | flowx_t1 | flowx_rel | ladder | hold5 | harvest_a50 | costfirst_a50 | oracle | G p50 | G >= 1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for b in DEV_BUCKETS:
        if b not in lane_c["by_dev_bucket"]:
            continue
        for key in C_MD_POS:
            pd = lane_c["by_dev_bucket"][b].get("1", {}).get(key)
            g = lane_c["by_dev_bucket_G"][b].get(key, {})
            if pd and pd["n"]:
                md.append(f"| {b} | {key} | {pd['n']} | " + " | ".join(fmt(pd.get(p), ("mean", "win")) for p in ("flip", "flow", "flowx", "flowx_t1", "flowx_rel", "ladder", "hold5", "harvest_a50", "costfirst_a50", "oracle")) + f" | {g.get('p50')} | {100 * g.get('share_ge1', 0):.0f}% |")
    # timing
    lane_c["timing"] = {}
    md.append("\n### C.5 Timing: lead transaction index over the slot's highest index (txi_frac), size 1 SOL (mean / win)\n")
    md.append("| class | txi_frac | n | flip pos0 | flip pos1 | flowx pos1 | flowx pos2 | hold5 pos1 | flowx late | G pos1 >= 1 |\n|---|---|---|---|---|---|---|---|---|---|")
    for cls in ("all", "good", "unknown"):
        lane_c["timing"][cls] = {}
        for tb in TXI_LABELS:
            rows = [r for r in groups_c[cls] if r["txi_bucket"] == tb]
            if not rows:
                continue
            t = group_table(rows, POS_KEYS_C, pos_keys=("0", "1", "2", "3", "late"))
            g = g_table(rows, POS_KEYS_C)
            lane_c["timing"][cls][tb] = {"n": len(rows), "table": t, "G": g}
            s1 = t["1"]
            md.append(f"| {cls} | {tb} | {len(rows)} | {mw(s1['0'], 'flip')} | {mw(s1['1'], 'flip')} | {mw(s1['1'], 'flowx')} | {mw(s1['2'], 'flowx')} | {mw(s1['1'], 'hold5')} | {mw(s1['late'], 'flowx')} | {100 * g['1']['share_ge1']:.0f}% |")
    # exits comparison and tip sensitivity
    lane_c["exits_comparison"] = {}
    md.append("\n### C.6 Exits comparison, lane C (mean / win, c = capture = mean over the oracle's mean)\n")
    md.append("| class | size | position | " + " | ".join(CMP_POLS) + " |\n|---|---|---|" + "---|" * len(CMP_POLS))
    for cls in ("all", "good", "unknown", "bad"):
        lane_c["exits_comparison"][cls] = {}
        for sz in ("1", "2", "3"):
            for key in ("0", "1", "2"):
                pd = lane_c["by_class"][cls].get(sz, {}).get(key)
                if not pd or not pd["n"]:
                    continue
                lane_c["exits_comparison"][cls][f"size{sz}_pos{key}"] = {p: pd[p] for p in POLICIES}
                if sz == "1" or key == "1":
                    md.append(f"| {cls} | {sz} | {key} (n={pd['n']}) | " + " | ".join(f"{fmt(pd[p], ('mean', 'win'))} c={pd[p].get('capture')}" if pd[p].get("n") else "-" for p in CMP_POLS) + " |")
    lane_c["tip_sensitivity_1pct"] = {cls: tip_table(rows, POS_KEYS_C, pos_keys=("0", "1", "2", "3", "late")) for cls, rows in groups_c.items() if rows}
    md.append("\n### C.7 Tip sensitivity: buy tip at 1% of the size (mean / win under the shift; shift = -(0.01 - 0.0011 / S))\n")
    md.append("| class | size | position | flip | flow | flowx | flowx_rel | hold5 | harvest_a50 | n |\n|---|---|---|---|---|---|---|---|---|---|")
    for cls in ("all", "good"):
        for sz in ("1", "2", "3"):
            for key in ("0", "1", "2"):
                d = lane_c["tip_sensitivity_1pct"][cls].get(sz, {}).get(key)
                if d and d["flip"].get("n"):
                    md.append(f"| {cls} | {sz} | {key} | " + " | ".join(mw(d, p) for p in ("flip", "flow", "flowx", "flowx_rel", "hold5", "harvest_a50")) + f" | {d['flip']['n']} |")
    # position decomposition
    dec_groups = {"all": C, "dev buy": [r for r in C if r["has_dev_buy"]],
                  "dev buy >= 0.3": [r for r in C if r["has_dev_buy"] and r["dev_buy_sol"] >= 0.3],
                  "dev buy 2-10": [r for r in C if r["dev_bucket"] == "2-10"],
                  "no dev buy": [r for r in C if not r["has_dev_buy"]],
                  "good": groups_c["good"], "good, dev buy": [r for r in groups_c["good"] if r["has_dev_buy"]]}
    # fix 9b/9c: position k >= 1 starts behind the LAST affiliated buy, so when the detector flags nothing
    # position 1 IS position 0 (the old study's '+1') and the column is a mixture of two depths. Split every
    # decomposition group on last_aff so both halves are visible and the position-0 figure can be read as
    # what it is: an auction price on the launches that have a contiguous side-wallet run.
    for _k in ("all", "dev buy >= 0.3", "good"):
        _rows = dec_groups.get(_k) or []
        dec_groups[f"{_k}, no run"] = [r for r in _rows if r["last_aff"] == 0]
        dec_groups[f"{_k}, run"] = [r for r in _rows if r["last_aff"] >= 1]
    lane_c["position_decomposition"] = {k: group_table(rows, POS_KEYS_C, sizes=(1.0,), pos_keys=C_MD_POS, policies=("flip", "flowx", "flowx_rel", "hold5", "harvest_a50", "oracle")) for k, rows in dec_groups.items() if rows}
    lane_c["position_layout"] = {k: {"n": len(rows), "last_aff_p50": q([r["last_aff"] for r in rows], 0.5), "last_aff_mean": round(sum(r["last_aff"] for r in rows) / len(rows), 3), "last_aff_hind_mean": round(sum(r["last_aff_hind"] for r in rows) / len(rows), 3), "share_last_aff_0": round(sum(1 for r in rows if r["last_aff"] == 0) / len(rows), 4), "n_buys0_mean": round(sum(r["n_buys0"] for r in rows) / len(rows), 3)} for k, rows in dec_groups.items() if rows}
    md.append("\n### C.8 Position decomposition: the old study's '+1' (position 0) against the fill behind the affiliated run\n")
    md.append("| group | n | affiliated buys ahead (mean) | position | flip | flowx | hold5 | oracle |\n|---|---|---|---|---|---|---|---|")
    for k in dec_groups:
        if k not in lane_c["position_decomposition"]:
            continue
        t = lane_c["position_decomposition"][k]["1"]
        lay = lane_c["position_layout"][k]
        for key in C_MD_POS:
            pd = t.get(key)
            if pd and pd["n"]:
                md.append(f"| {k} | {pd['n']} | {lay['last_aff_mean']} | {key} | " + " | ".join(mw(pd, p) for p in ("flip", "flowx", "hold5", "oracle")) + " |")
    write_partial(out_dir, res, lane_c, None, md)
    print(f"tables: lane C done, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)

    # ---------------- lane W ----------------
    lane_w = {}
    cuts = {"1-2": lambda r: r["size_bucket"] == "1-2", "2-3": lambda r: r["size_bucket"] == "2-3", "3-5": lambda r: r["size_bucket"] == "3-5", ">=5": lambda r: r["size_bucket"] == ">=5", "ge1": lambda r: True, "ge2": lambda r: r["size_bucket"] in W_GE2, "ge3": lambda r: r["size_bucket"] in W_GE3}
    hots = {"all": lambda r: True, "hot": lambda r: r["hot"], "not_hot": lambda r: not r["hot"]}
    lane_w["main"] = {}
    lane_w["G_fill"] = {}
    lane_w["counts"] = {}
    for qa in ("quiet", "active"):
        lane_w["main"][qa] = {}
        lane_w["G_fill"][qa] = {}
        lane_w["counts"][qa] = {}
        for cut, cf in cuts.items():
            lane_w["main"][qa][cut] = {}
            lane_w["G_fill"][qa][cut] = {}
            lane_w["counts"][qa][cut] = {}
            for hk, hf in hots.items():
                rows = [r for r in W if (r["quiet"] == (qa == "quiet")) and cf(r) and hf(r)]
                d = {}
                gd = {}
                cnt = {}
                if rows:
                    d["all"] = group_table(rows, POS_KEYS_W)
                    gd["all"] = g_table(rows, POS_KEYS_W)
                cnt["all"] = len(rows)
                for ak in ("ge1", "0", "1-300", ">300", "unknown"):
                    sub = [r for r in rows if age_match(ak, r["age_bucket"])]
                    cnt[ak] = len(sub)
                    if not sub:
                        continue
                    d[ak] = group_table(sub, POS_KEYS_W, pos_keys=W_MD_POS)
                    gd[ak] = g_table(sub, POS_KEYS_W, pos_keys=W_MD_POS)
                lane_w["main"][qa][cut][hk] = d
                lane_w["G_fill"][qa][cut][hk] = gd
                lane_w["counts"][qa][cut][hk] = cnt
    md.append("\n## Lane W: tracked-wallet buys, quiet and active mints\n")
    md.append(f"Rows: {len(W)} buys >= 1 SOL by non-creators on curves <= 60 SOL real (non-mayhem, valid range, decoder-broken mints dropped). Quiet (main) = no other non-creator wallet traded the mint in the trigger slot before the trigger or in the previous slot. Hot = walk-forward hot flag of exit_measure.py. Age = trigger slot - create slot; the lane's headline is read at age >= 1 (`ge1`), because an age-0 buy sits inside the create slot and belongs to lane C's side-wallet population.\n")
    md.append("\n### W.0 Counts by quiet / active, size cut, hot flag and age bucket\n")
    md.append("| quiet/active | cut | hot | all ages | age >= 1 | age 0 | age 1-300 | age > 300 | age unknown |\n|---|---|---|---|---|---|---|---|---|")
    for qa in ("quiet", "active"):
        for cut in cuts:
            for hk in ("all", "hot", "not_hot"):
                c_ = lane_w["counts"][qa][cut][hk]
                md.append(f"| {qa} | {cut} | {hk} | " + " | ".join(str(c_.get(k, "-")) for k in AGE_KEYS) + " |")
    for qa in ("quiet", "active"):
        for hk in ("all", "hot"):
            t = lane_w["main"][qa]["ge2"][hk].get("ge1")
            if not t:
                continue
            md.append(policy_table(t, "1", W_MD_POS, f"### W.1 {qa}, >= 2 SOL, {hk}, age >= 1, size 1 SOL (mean / win)"))
            md.append("\n| position | size | flip | flowx | flowx_t1 | flowx_rel | harvest_a25 | harvest_a50 | harvest_a75 | costfirst_a50 | oracle |\n|---|---|---|---|---|---|---|---|---|---|---|")
            for key in W_MD_POS:
                for sz in ("1", "2", "3"):
                    pd = t.get(sz, {}).get(key)
                    if not pd or not pd["n"]:
                        continue
                    md.append(f"| {key} (n={pd['n']}) | {sz} | " + " | ".join(fmt(pd.get(p), ("mean", "win")) for p in ("flip", "flowx", "flowx_t1", "flowx_rel", "harvest_a25", "harvest_a50", "harvest_a75", "costfirst_a50", "oracle")) + " |")
            md.append(f"\n(sizes 1 / 2 / 3 SOL, {qa}, >= 2 SOL, {hk}, age >= 1)\n")
    md.append("\n### W.2 Size buckets and cuts, position 1, size 1 SOL, age >= 1 (mean / win / n)\n")
    md.append("| quiet/active | cut | hot | n | flip | flow | flowx | flowx_t1 | flowx_rel | hold5 | harvest_a50 | costfirst_a50 | oracle | G p50 | G >= 1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for qa in ("quiet", "active"):
        for cut in cuts:
            for hk in ("all", "hot"):
                ak = "ge1"
                pd = lane_w["main"][qa][cut][hk].get(ak, {}).get("1", {}).get("1")
                g = lane_w["G_fill"][qa][cut][hk].get(ak, {}).get("1", {})
                if pd and pd["n"]:
                    md.append(f"| {qa} | {cut} | {hk} | {pd['n']} | " + " | ".join(fmt(pd.get(p), ("mean", "win")) for p in ("flip", "flow", "flowx", "flowx_t1", "flowx_rel", "hold5", "harvest_a50", "costfirst_a50", "oracle")) + f" | {g.get('p50')} | {100 * g.get('share_ge1', 0):.0f}% |")
    md.append("\n### W.3 G behind the fill per quiet / active, cut >= 2 SOL, all wallets, age >= 1, per position\n")
    md.append("| quiet/active | position | p10 | p50 | p90 | share >= 0.5 | share >= 1 | n |\n|---|---|---|---|---|---|---|---|")
    for qa in ("quiet", "active"):
        for key in W_MD_POS:
            g = lane_w["G_fill"][qa]["ge2"]["all"].get("ge1", {}).get(key, {})
            if g.get("n"):
                md.append(f"| {qa} | {key} | {g['p10']} | {g['p50']} | {g['p90']} | {100 * g['share_ge05']:.0f}% | {100 * g['share_ge1']:.0f}% | {g['n']} |")
    write_partial(out_dir, res, lane_c, lane_w, md)
    # the age dimension itself
    md.append("\n### W.9 Age buckets (trigger slot - create slot), position 1, size 1 SOL (mean / win / n)\n")
    md.append("| quiet/active | cut | hot | age | n | flip | flowx | flowx_rel | hold5 | hold10 | harvest_a50 | oracle | G >= 1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for qa in ("quiet", "active"):
        for cut in ("ge1", "ge2", "ge3"):
            for hk in ("all", "hot"):
                for ak in AGE_KEYS:
                    t = lane_w["main"][qa][cut][hk].get(ak)
                    if not t:
                        continue
                    pd = t.get("1", {}).get("1")
                    g = lane_w["G_fill"][qa][cut][hk].get(ak, {}).get("1", {})
                    if pd and pd["n"]:
                        md.append(f"| {qa} | {cut} | {hk} | {ak} | {pd['n']} | " + " | ".join(mw(pd, p) for p in ("flip", "flowx", "flowx_rel", "hold5", "hold10", "harvest_a50", "oracle")) + f" | {100 * g.get('share_ge1', 0):.0f}% |")
    # active sub-buckets
    subs = {"1-2": lambda r: 1 <= r["activity"] <= 2, "3-5": lambda r: 3 <= r["activity"] <= 5, "6+": lambda r: r["activity"] >= 6}
    lane_w["active_sub"] = {}
    md.append("\n### W.4 Active sub-buckets (pre_uniq_same + pre_uniq_prev), position 1, size 1 SOL (mean / win / n)\n")
    md.append("| sub-bucket | cut | hot | age | n | flip | flow | flowx | flowx_rel | hold5 | harvest_a50 | oracle | G >= 1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for sub, sf in subs.items():
        lane_w["active_sub"][sub] = {}
        for cut in ("ge1", "ge2", "ge3"):
            lane_w["active_sub"][sub][cut] = {}
            for hk in ("all", "hot"):
                lane_w["active_sub"][sub][cut][hk] = {}
                base = [r for r in W if (not r["quiet"]) and sf(r) and cuts[cut](r) and hots[hk](r)]
                for ak in AGE_KEYS:
                    rows = [r for r in base if age_match(ak, r["age_bucket"])]
                    if not rows:
                        continue
                    t = group_table(rows, POS_KEYS_W, sizes=(1.0,), pos_keys=("0", "1", "2"), policies=SUB_POLICIES)
                    g = g_table(rows, POS_KEYS_W, pos_keys=("0", "1", "2"))
                    lane_w["active_sub"][sub][cut][hk][ak] = {"table": t, "G": g, "n": len(rows)}
                    pd = t.get("1", {}).get("1")
                    if pd and pd["n"]:
                        md.append(f"| {sub} | {cut} | {hk} | {ak} | {pd['n']} | " + " | ".join(mw(pd, p) for p in ("flip", "flow", "flowx", "flowx_rel", "hold5", "harvest_a50", "oracle")) + f" | {100 * g['1']['share_ge1']:.0f}% |")
    # alternative quiet definitions
    alts = {"main_same_prev": lambda r: r["quiet"], "pre_uniq_5==0": lambda r: r["quiet_u5"], "pre_uniq_20==0": lambda r: r["quiet_u20"], "gap>=20": lambda r: r["quiet_gap20"], "gap>=100": lambda r: r["quiet_gap100"]}
    lane_w["alt_quiet"] = {}
    md.append("\n### W.5 Alternative quiet definitions, >= 2 SOL, position 1, size 1 SOL (mean / win / n)\n")
    md.append("| definition | quiet/active | cut | hot | age | n | flip | flow | flowx | flowx_rel | hold5 | harvest_a50 | oracle | G >= 1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for name, af in alts.items():
        lane_w["alt_quiet"][name] = {}
        for qa in ("quiet", "active"):
            lane_w["alt_quiet"][name][qa] = {}
            for cut in ("ge1", "ge2", "ge3"):
                lane_w["alt_quiet"][name][qa][cut] = {}
                for hk in ("all", "hot"):
                    lane_w["alt_quiet"][name][qa][cut][hk] = {}
                    base = [r for r in W if (af(r) == (qa == "quiet")) and cuts[cut](r) and hots[hk](r)]
                    for ak in AGE_KEYS:
                        rows = [r for r in base if age_match(ak, r["age_bucket"])]
                        if not rows:
                            continue
                        t = group_table(rows, POS_KEYS_W, sizes=(1.0,), pos_keys=("0", "1", "2"), policies=SUB_POLICIES)
                        g = g_table(rows, POS_KEYS_W, pos_keys=("0", "1", "2"))
                        lane_w["alt_quiet"][name][qa][cut][hk][ak] = {"table": t, "G": g, "n": len(rows)}
                        pd = t.get("1", {}).get("1")
                        if pd and pd["n"] and cut == "ge2" and ak in ("all", "ge1"):
                            md.append(f"| {name} | {qa} | {cut} | {hk} | {ak} | {pd['n']} | " + " | ".join(mw(pd, p) for p in ("flip", "flow", "flowx", "flowx_rel", "hold5", "harvest_a50", "oracle")) + f" | {100 * g['1']['share_ge1']:.0f}% |")
    # timing
    lane_w["timing"] = {}
    md.append("\n### W.6 Timing (txi_frac), >= 2 SOL, position 1, size 1 SOL (mean / win / n)\n")
    md.append("| quiet/active | hot | age | txi_frac | n | flip | flowx | flowx_rel | hold5 | harvest_a50 | flowx late | G >= 1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|")
    for qa in ("quiet", "active"):
        lane_w["timing"][qa] = {}
        for hk in ("all", "hot"):
            lane_w["timing"][qa][hk] = {}
            for tb in TXI_LABELS:
                lane_w["timing"][qa][hk][tb] = {}
                base = [r for r in W if (r["quiet"] == (qa == "quiet")) and r["size_bucket"] in W_GE2 and hots[hk](r) and r["txi_bucket"] == tb]
                for ak in AGE_KEYS:
                    rows = [r for r in base if age_match(ak, r["age_bucket"])]
                    if not rows:
                        continue
                    t = group_table(rows, POS_KEYS_W, sizes=(1.0,), pos_keys=("0", "1", "2", "late"), policies=SUB_POLICIES)
                    g = g_table(rows, POS_KEYS_W, pos_keys=("0", "1", "2", "late"))
                    lane_w["timing"][qa][hk][tb][ak] = {"table": t, "G": g, "n": len(rows)}
                    if ak in ("all", "ge1"):
                        s1 = t["1"]
                        md.append(f"| {qa} | {hk} | {ak} | {tb} | {len(rows)} | " + " | ".join(mw(s1['1'], p) for p in ("flip", "flowx", "flowx_rel", "hold5", "harvest_a50")) + f" | {mw(s1['late'], 'flowx')} | {100 * g['1']['share_ge1']:.0f}% |")
    # exits comparison, tip sensitivity
    lane_w["exits_comparison"] = {}
    md.append("\n### W.7 Exits comparison, lane W, >= 2 SOL, age >= 1 (mean / win, c = capture)\n")
    md.append("| quiet/active | hot | size | position | " + " | ".join(CMP_POLS) + " |\n|---|---|---|---|" + "---|" * len(CMP_POLS))
    for qa in ("quiet", "active"):
        lane_w["exits_comparison"][qa] = {}
        for hk in ("all", "hot"):
            lane_w["exits_comparison"][qa][hk] = {}
            for ak in AGE_KEYS:
                t = lane_w["main"][qa]["ge2"][hk].get(ak)
                if not t:
                    continue
                lane_w["exits_comparison"][qa][hk][ak] = {}
                for sz in ("1", "2", "3"):
                    for key in ("0", "1", "2"):
                        pd = t.get(sz, {}).get(key)
                        if not pd or not pd["n"]:
                            continue
                        lane_w["exits_comparison"][qa][hk][ak][f"size{sz}_pos{key}"] = {p: pd[p] for p in POLICIES}
                        if ak == "ge1" and (sz == "1" or key == "1"):
                            md.append(f"| {qa} | {hk} | {sz} | {key} (n={pd['n']}) | " + " | ".join(f"{fmt(pd[p], ('mean', 'win'))} c={pd[p].get('capture')}" if pd[p].get("n") else "-" for p in CMP_POLS) + " |")
    lane_w["tip_sensitivity_1pct"] = {}
    md.append("\n### W.8 Tip sensitivity: buy tip at 1% of the size, >= 2 SOL, age >= 1, position 1 (mean / win under the shift)\n")
    md.append("| quiet/active | hot | size | flip | flow | flowx | flowx_rel | hold5 | harvest_a50 | n |\n|---|---|---|---|---|---|---|---|---|---|")
    for qa in ("quiet", "active"):
        lane_w["tip_sensitivity_1pct"][qa] = {}
        for hk in ("all", "hot"):
            rows = [r for r in W if (r["quiet"] == (qa == "quiet")) and r["size_bucket"] in W_GE2 and hots[hk](r) and age_match("ge1", r["age_bucket"])]
            tt = tip_table(rows, POS_KEYS_W, pos_keys=("0", "1", "2", "late"))
            lane_w["tip_sensitivity_1pct"][qa][hk] = tt
            for sz in ("1", "2", "3"):
                d = tt.get(sz, {}).get("1")
                if d and d["flip"].get("n"):
                    md.append(f"| {qa} | {hk} | {sz} | " + " | ".join(mw(d, p) for p in ("flip", "flow", "flowx", "flowx_rel", "hold5", "harvest_a50")) + f" | {d['flip']['n']} |")
    # headline
    def hl(t, sz, key):
        pd = (t or {}).get(sz, {}).get(key, {})
        if not pd:
            return None
        return {"n": pd.get("n"), **{p: pd.get(p) for p in ("flip", "flowx", "flowx_t1", "flowx_rel", "hold5", "hold10", "harvest_a50", "oracle")},
                "best_advice": best_policy(pd)}
    res["headline"] = {
        "lane_C_by_class": {cls: {sz: {key: hl(lane_c["by_class"][cls], sz, key) for key in ("0", "1", "2")} for sz in ("1", "2", "3")} for cls in classes if lane_c["by_class"][cls]},
        "lane_C_position_decomposition": {k: {key: hl(t, "1", key) for key in C_MD_POS} for k, t in lane_c["position_decomposition"].items()},
        "lane_W_pos1": {qa: {hk: {cut: {ak: {sz: hl(lane_w["main"][qa][cut][hk].get(ak), sz, "1") for sz in ("1", "2", "3")} for ak in AGE_KEYS if lane_w["main"][qa][cut][hk].get(ak)} for cut in ("ge2", "ge3")} for hk in ("all", "hot")} for qa in ("quiet", "active")}}
    res["fix_impact"] = fix_impact(lane_c, lane_w, C, W)
    res["readings_source"] = "generated from the tables above"
    readings = make_readings(res, lane_c, lane_w, C, W, groups_c, dev_groups, counts)
    write_partial(out_dir, res, lane_c, lane_w, md, final=True, readings=readings)
    write_run_meta(out_dir, meta, C, sanity, {"lane_C": lane_c, "lane_W": lane_w, "res": res}, round(time.time() - t0, 1))
    print(f"tables: done, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)


# ----------------------------------------------------------------------------------------------
# readings: generated from the tables so that the prose can never contradict the numbers
# ----------------------------------------------------------------------------------------------
def _c(t, sz, key, pol):
    try:
        c = t[sz][key][pol]
    except (KeyError, TypeError):
        return None
    return c if c.get("n", 0) else None


def _prov(n):
    """fix 9d: a cell below MIN_N rows is not a result. Every reading that prints an n carries the tag,
    and _rank drops such cells so that no enumerated ranking is decided by fewer than 30 rows."""
    return f", PROVISIONAL: below {MIN_N} rows" if (n is not None and n < MIN_N) else ""


PROV_NOTE = (f" Cells tagged PROVISIONAL have fewer than {MIN_N} rows: they are printed so the table can be "
             "read end to end, but they are not results and they are excluded from every ranking below.")


def _mw(t, sz, key, pol):
    c = _c(t, sz, key, pol)
    return "-" if c is None else f"{c['mean']:+.3f} / {100 * c['win']:.0f}% (n={c['n']}{_prov(c['n'])})"


def _rank(pd, pols=ADVICE, thr=None, min_n=None):
    min_n = MIN_N if min_n is None else min_n
    xs = [(p, pd[p]["mean"]) for p in pols if pd.get(p, {}).get("n", 0) >= min_n]
    xs.sort(key=lambda t: -t[1])
    if thr is not None:
        xs = [t for t in xs if t[1] >= thr]
    return xs


def _null_verdict(d):
    if d["observed"] > d["null_p95"]:
        return "the observed count is above the shuffled band, so there is a creator effect this statistic can see"
    if d["observed"] < d["null_p5"]:
        return "the observed count is BELOW the shuffled band - creator identity concentrates the losing launches rather than marking winning ones"
    return "the observed count sits inside the shuffled band, i.e. it is indistinguishable from random label assignment"


def _null_both(d):
    """fix 9h: one sentence for the two thresholds. The generator used to join two fully formed clauses,
    which printed the same verdict twice in a row."""
    v5, v3 = _null_verdict(d["ge5"]), _null_verdict(d["ge3"])
    if v5 == v3:
        return f"{v5}, at n >= 5 and at n >= 3 alike"
    return f"{v5} at n >= 5, while at n >= 3 {v3}"


def _rank_txt(xs):
    return ", ".join(f"{p} {m:+.3f}" for p, m in xs) if xs else "none"


def creator_label_null(C, thr=0.05, perms=200, seed=1):
    """Fix (C.3): the null of 'creators whose mean flip clears thr' under randomly assigned creator
    labels, with every creator's launch count preserved. Shuffling the same flip values across the same
    group sizes is exactly the no-creator-effect hypothesis, so the observed count is only evidence of a
    creator effect when it sits outside this band."""
    npos = len(POS_KEYS_C)
    j = (0 * npos + POS_KEYS_C.index("1")) * NPOL + POL_IDX["flip"]
    pairs = [(r["creator"], r["sim"][j]) for r in C if r["sim"][j] == r["sim"][j]]
    if not pairs:
        return None
    sizes = list(collections.Counter(w for w, _ in pairs).values())
    vals = [v for _, v in pairs]

    def counts_of(order):
        out = {3: 0, 5: 0}
        i = 0
        for g in sizes:
            m = sum(order[i:i + g]) / g
            if m > thr:
                if g >= 3:
                    out[3] += 1
                if g >= 5:
                    out[5] += 1
            i += g
        return out

    # observed with the real labels
    by = collections.defaultdict(list)
    for w, v in pairs:
        by[w].append(v)
    real = {3: 0, 5: 0}
    for w, xs in by.items():
        m = sum(xs) / len(xs)
        if m > thr:
            if len(xs) >= 3:
                real[3] += 1
            if len(xs) >= 5:
                real[5] += 1
    rng = random.Random(seed)
    shuf = list(vals)
    null = {3: [], 5: []}
    for _ in range(perms):
        rng.shuffle(shuf)
        c = counts_of(shuf)
        null[3].append(c[3])
        null[5].append(c[5])
    out = {"threshold": thr, "perms": perms, "seed": seed,
           "n_rows": len(pairs), "n_creators": len(by),
           "n_creators_ge3": sum(1 for g in sizes if g >= 3), "n_creators_ge5": sum(1 for g in sizes if g >= 5)}
    for k in (3, 5):
        xs = sorted(null[k])
        out[f"ge{k}"] = {"observed": real[k], "null_mean": round(sum(xs) / len(xs), 1),
                         "null_p5": xs[int(0.05 * (len(xs) - 1))], "null_p50": xs[len(xs) // 2],
                         "null_p95": xs[int(0.95 * (len(xs) - 1))]}
    return out


def hindsight_gap(rows):
    """Fix (C.0): how much the look-ahead sells-with-lead rule adds, stated as the mean extra affiliated
    buys and the share of rows whose last affiliated index moves - equal medians cannot carry the claim."""
    if not rows:
        return None
    n = len(rows)
    return {"n": n,
            "mean_side_n": round(sum(r["side_n"] for r in rows) / n, 4),
            "mean_side_n_hind": round(sum(r["side_n_hind"] for r in rows) / n, 4),
            "mean_extra": round(sum(r["side_n_hind"] - r["side_n"] for r in rows) / n, 4),
            "share_side_n_differs": round(sum(1 for r in rows if r["side_n_hind"] != r["side_n"]) / n, 4),
            "share_last_aff_differs": round(sum(1 for r in rows if r["last_aff_hind"] != r["last_aff"]) / n, 4)}


def make_readings(res, lane_c, lane_w, C, W, groups_c, dev_groups, counts):
    R = {}
    cf = lane_c["class_features"]
    tot = len(C)
    parts = []
    for cls in ("good", "mid", "bad", "unknown"):
        f = cf.get(cls)
        if not f:
            continue
        parts.append(f"{cls} {f['n']} ({100 * f['n'] / tot:.0f}%, dev buy p50 {f['dev_buy_p50']} SOL, {100 * f['has_dev_buy']:.0f}% with a dev buy, side_n p50 {f['side_n_p50']}, F5 p50 {f['F5_class_p50']} SOL, F5 >= 1 in {100 * f['F5_ge1']:.0f}%, creator sells inside 30 slots in {100 * f['rug_30']:.0f}%)")
    R["### C.0"] = (f"Walk-forward classes built from the six hours alone over {tot} launches with at least one trade: " + "; ".join(parts) + ". "
                    f"The class is the only lane C feature that separates the launches before the fill: the good class draws a median {cf['good']['F5_class_p50'] if 'good' in cf else '-'} SOL of non-affiliated inflow through s + 5 against {cf['bad']['F5_class_p50'] if 'bad' in cf else '-'} for the bad class. "
                    + (lambda hc, hw: f"side_n is the fill-time count and side_n_hind adds the sells-with-lead rule, which reads up to 30 slots after the fill. Both medians are {cf['all']['side_n_hind_p50']} and {cf['all']['side_n_p50']}, which says nothing either way; the difference is in the tail, so it is read as a mean and a share instead: over the {hc['n']} lane C rows the look-ahead rule adds {hc['mean_extra']:+.3f} affiliated buys per launch on average and moves the last affiliated index on {100 * hc['share_last_aff_differs']:.1f}% of them, and over the {hw['n']} lane W rows {hw['mean_extra']:+.3f} and {100 * hw['share_last_aff_differs']:.1f}%. Those are the fills the engine could not have placed, and they are why the rule is kept as hindsight only.")(hindsight_gap(C), hindsight_gap(W)))
    for cls in ("all", "good", "mid", "bad", "unknown"):
        t = lane_c["by_class"].get(cls)
        if not t:
            continue
        pd1 = t["1"]["1"]
        rk = _rank(pd1)
        above = _rank(pd1, thr=0.01)
        best = rk[0] if rk else ("-", 0)
        R[f"### C.1 class {cls}"] = (
            f"{pd1['n']} launches. At position 1, size 1 SOL: flip {_mw(t, '1', '1', 'flip')}, flowx {_mw(t, '1', '1', 'flowx')}, flowx_rel {_mw(t, '1', '1', 'flowx_rel')}, hold5 {_mw(t, '1', '1', 'hold5')}, oracle {_mw(t, '1', '1', 'oracle')}; the best advice policy is {best[0]} at {best[1]:+.3f}. "
            f"Policies reaching +0.010 or more at position 1: {_rank_txt(above)}. "
            f"Position 0 (directly behind the lead, ahead of the side wallets) is the level the old study measured: flip {_mw(t, '1', '0', 'flip')} against {_mw(t, '1', '1', 'flip')} at position 1, {_mw(t, '1', '2', 'flip')} at 2 and {_mw(t, '1', 'late', 'flip')} late. "
            f"Sizes: flip at position 1 is {_mw(t, '1', '1', 'flip')} / {_mw(t, '2', '1', 'flip')} / {_mw(t, '3', '1', 'flip')} per SOL at 1 / 2 / 3 SOL; flowx takes the same decisions at 1 and 2 SOL by construction (its quick-chunk threshold is max(0.5 S, 1 SOL) = 1 SOL for both), so the two flowx columns differ only through the fill price and the fixed buy tip spread over 1 against 2 SOL, not through the exit rule.")
    g_all = lane_c["G_fill"]["all"]
    g_good = lane_c["G_fill"].get("good", {})
    R["### C.2"] = ("G is the net non-affiliated SOL that lands behind the fill inside the fill slot, so it falls to 0 by construction at `late` and at any fill that is already at the end of the slot. "
                    + "; ".join(f"all rows position {k}: p50 {g_all[k]['p50']}, p90 {g_all[k]['p90']}, >= 1 SOL in {100 * g_all[k]['share_ge1']:.0f}% of {g_all[k]['n']}" for k in ("0", "1", "2", "3") if k in g_all)
                    + (("; good creators position 0: >= 1 SOL in %.0f%% of %d, position 1: %.0f%% of %d, position 2: %.0f%% of %d" % (100 * g_good['0']['share_ge1'], g_good['0']['n'], 100 * g_good['1']['share_ge1'], g_good['1']['n'], 100 * g_good['2']['share_ge1'], g_good['2']['n'])) if g_good else "")
                    + ". The same-slot flow lands in the first one or two non-affiliated slots behind the run; from position 3 on there is nothing left behind the fill.")
    per = lane_c["by_creator_ge3"]
    ge5 = {w_: d for w_, d in per.items() if d["n"] >= 5}
    def _flip1(d):
        c = d["size1"].get("1", {}).get("flip")
        return c["mean"] if c and c.get("n") else None
    pos3 = [(w_, _flip1(d), d["n"]) for w_, d in per.items() if _flip1(d) is not None and _flip1(d) > 0.05]
    pos5 = [(w_, _flip1(d), d["n"]) for w_, d in ge5.items() if _flip1(d) is not None and _flip1(d) > 0.05]
    pos5.sort(key=lambda t: -t[1])
    null = creator_label_null(C)
    res["creator_label_null"] = null
    R["### C.3"] = (f"{len(per)} creators have >= 3 launches among the rows and {len(ge5)} have >= 5. "
                    f"{len(pos5)} of the {len(ge5)} creators with n >= 5 have a flip above +0.05 at position 1, and {len(pos3)} of the {len(per)} with n >= 3. "
                    + (f"Those counts have to be read against a null, because the per-row flip has a very heavy right tail and a wallet with five launches clears +0.05 by chance often. Shuffling the creator labels across the same {null['n_rows']} flip values with every creator's launch count preserved ({null['perms']} permutations, seed {null['seed']}) gives {null['ge5']['null_mean']} [{null['ge5']['null_p5']}-{null['ge5']['null_p95']}] at n >= 5 and {null['ge3']['null_mean']} [{null['ge3']['null_p5']}-{null['ge3']['null_p95']}] at n >= 3, against the observed {null['ge5']['observed']} and {null['ge3']['observed']}: {_null_both(null)}. This is a full-sample statistic with no walk-forward split, so the list below is an in-sample argmax over {len(per)} creators, not a shortlist to trade. " if null else "")
                    + f"The top by that measure (in-sample): " + ", ".join(f"{w_[:8]} {m:+.3f} (n={n})" for w_, m, n in pos5[:8]) + ". "
                    f"The high-frequency launchers are the opposite end: the largest books in the table are dev-buy factories whose launches nobody follows, and they return the fee loss at every position - that side of the table rests on hundreds of launches per wallet, not on five.")
    devb = lane_c["by_dev_bucket"]
    dparts = []
    for b in DEV_BUCKETS:
        t = devb.get(b)
        if not t:
            continue
        dparts.append(f"{b} (n={t['1']['1']['n']}{_prov(t['1']['1']['n'])}): flip {_mw(t, '1', '1', 'flip')}, hold5 {_mw(t, '1', '1', 'hold5')}, best {(_rank(t['1']['1'])[0][0] + ' ' + format(_rank(t['1']['1'])[0][1], '+.3f')) if _rank(t['1']['1']) else '-'}")
    z = devb.get("0")
    # fix 9g: the pre-fix bucket rule was `dev_buy_sol <= 0` and did NOT contain the dust buys. Applying
    # it to THIS run's rows separates the two effects the reading used to conflate.
    _j1 = (0 * len(POS_KEYS_C) + POS_KEYS_C.index("1")) * NPOL + POL_IDX["flip"]
    _old = [r["sim"][_j1] for r in C if r["dev_buy_sol"] <= 0 and r["sim"][_j1] == r["sim"][_j1]]
    _oldn, _oldm = len(_old), (sum(_old) / len(_old) if _old else 0.0)
    R["### C.4"] = ("Dev-buy buckets at position 1, size 1 SOL: " + "; ".join(dparts) + ". "
                    + (f"The no-dev-buy bucket ('0', n={z['1']['1']['n']}) is {z['1']['1']['flip']['mean']:+.3f} on the flip at position 1. The pre-fix run reported +0.009 on n=794 for this bucket, but almost none of that move is the dust split: the pre-fix rule was `dev_buy_sol <= 0`, which did NOT contain the dust buys (a 0.0005 SOL dev buy went to '<0.5'), and on THIS run's population the same old rule already gives {_oldm:+.3f} on n={_oldn}, of which separating the dust buys accounts only for the last step to the figure above. The jump is the decoder-broken and trade-less launches fix 1 removes, not the dust split; the dust bucket (a dev buy under 0.001 SOL) is a separate bucket from fix 4g on. " if z else "")
                    + "The dev buy sizes the launch but does not select it; the creator class does." + PROV_NOTE)
    tparts = []
    for cls in ("all", "good"):
        for tb in TXI_LABELS:
            d = lane_c["timing"].get(cls, {}).get(tb)
            if not d:
                continue
            tparts.append(f"{cls} {tb} (n={d['n']}{_prov(d['n'])}): flip pos1 {_mw(d['table'], '1', '1', 'flip')}, G >= 1 behind pos1 in {100 * d['G']['1']['share_ge1']:.0f}%")
    R["### C.5"] = "txi_frac moves the result far less than the class does. " + "; ".join(tparts) + "." + PROV_NOTE
    pd_all = lane_c["by_class"]["all"]["1"]["1"]
    pd_good = lane_c["by_class"].get("good", {}).get("1", {}).get("1", {})
    R["### C.6"] = (f"Ranking at position 1, size 1 SOL. All classes (n={pd_all['n']}): {_rank_txt(_rank(pd_all))}; oracle {pd_all['oracle']['mean']:+.3f}, so the best advice policy captures {100 * (_rank(pd_all)[0][1] / pd_all['oracle']['mean']) if pd_all['oracle']['mean'] > 0 else 0:.0f}% of it. "
                    + (f"Good creators (n={pd_good['n']}): {_rank_txt(_rank(pd_good))}; oracle {pd_good['oracle']['mean']:+.3f}. " if pd_good else "")
                    + "Two structural facts to read the table with: sizes 1 and 2 SOL share one flowx decision tree, because the quick-chunk threshold max(0.5 x S, 1 SOL) is 1 SOL for both, so their flowx / flowx_t1 / flowx_harvest columns can only differ through the fill price and the fee-per-SOL, not through the decisions; and at `late`, and at any fill that lands at the end of the slot, G = 0 by construction, so every rule that reads the fill slot (flowx, flowx_rel, the flowx_harvest family and costfirst_a50 - but not flowx_t1, whose lagged no-flow exit sells at s + 2) takes the G < 0.5 branch and sells at s + 1 - it is the flip, and the equality in those columns is arithmetic, not evidence. flowx_rel is a third structural fact: its thresholds are 0.5 x S and 0.25 x S, so at S = 2 SOL they are exactly flowx's max(0.5 S, 1 SOL) = 1 SOL and 0.5 SOL - the size-2 flowx_rel column is the same policy as flowx, not an independent one, and it should not be read as a second entry in the size-2 ranking.")
    tt = lane_c["tip_sensitivity_1pct"]
    R["### C.7"] = ("A buy tip of 1% of the size costs 0.0089 SOL per SOL at 1 SOL, 0.0095 at 2 SOL and 0.0096 at 3 SOL. Under it, at size 1: "
                    + "; ".join(f"{cls} position {k} flip {_mw(tt[cls], '1', k, 'flip')}, hold5 {_mw(tt[cls], '1', k, 'hold5')}" for cls in ("all", "good") if cls in tt for k in ("0", "1", "2"))
                    + ". The costfirst column is not shown: its cost-covered switch reads the tip, so a constant shift is not the right sensitivity for it.")
    dec = lane_c["position_decomposition"]
    lay = lane_c["position_layout"]
    dparts = []
    for k in dec:
        dparts.append(f"{k} (n={dec[k]['1']['1']['n']}{_prov(dec[k]['1']['1']['n'])}, {lay[k]['last_aff_mean']} affiliated buys ahead of position 1 on average, none flagged in {100 * lay[k]['share_last_aff_0']:.0f}%): position 0 flip {_mw(dec[k], '1', '0', 'flip')}, position 1 {_mw(dec[k], '1', '1', 'flip')}, position 2 {_mw(dec[k], '1', '2', 'flip')}, late {_mw(dec[k], '1', 'late', 'flip')}")
    old_ref = dec.get("dev buy >= 0.3", {}).get("1", {})
    R["### C.8"] = ("This is the decomposition against SIGNAL_STUDY_AND_EXECUTION.md, which reported, for a 1 SOL copy at '+1' under T1 (= the flip) on its creation population of launches with a dev buy of at least 0.3 SOL (n = 2,802): +0.225 at +1, +0.140 at +2, +0.077 at +3, +0.031 at +4, and +0.34 for good creators. "
                    "Position 0 here is that fill: directly behind the lead and ahead of everything else in the slot. "
                    + (f"On the same population (dev buy >= 0.3 SOL, n={old_ref.get('0', {}).get('n')}) it reproduces at {_mw(dec['dev buy >= 0.3'], '1', '0', 'flip')} at position 0, {_mw(dec['dev buy >= 0.3'], '1', '1', 'flip')} at position 1 and {_mw(dec['dev buy >= 0.3'], '1', '2', 'flip')} at position 2; the residual against +0.225 is the decoder-broken and trade-less launches this run drops and the constant-product pricing fix, which costs about 0.011 per SOL at position 0 where the whole slot buys behind the fill (measured on the same rows with the old sell arithmetic: +0.177 against +0.166 for the any-dev-buy group). " if "dev buy >= 0.3" in dec else "")
                    + (f"Only position 0 is a single, comparable depth. The position-1 column is a MIXTURE of two depths: on the {100 * lay['dev buy >= 0.3']['share_last_aff_0']:.0f}% of this group with no flagged buy (n={(lay.get('dev buy >= 0.3, no run') or {}).get('n')}) the detector flags nothing, so position 1 IS position 0 - the old study's '+1' - and the two columns are the same fill bit for bit; on the other {100 - 100 * lay['dev buy >= 0.3']['share_last_aff_0']:.0f}% (n={(lay.get('dev buy >= 0.3, run') or {}).get('n')}, a mean of {lay['dev buy >= 0.3']['last_aff_mean']} flagged buys ahead, {(lay.get('dev buy >= 0.3, run') or {}).get('last_aff_p50')} at the median) it sits at the old '+2' or deeper. It is therefore NOT uniformly deeper than the old '+2', and only position 0 can be compared to the old study's '+1' at all. " if "dev buy >= 0.3, no run" in lay else "")
                    + (f"The same split says what the position-0 figure is: it is {_mw(dec['dev buy >= 0.3, no run'], '1', '0', 'flip')} on the launches with no detected affiliated run and {_mw(dec['dev buy >= 0.3, run'], '1', '0', 'flip')} on the launches that have one, so the headline position-0 number is carried almost entirely by the launches with a contiguous side-wallet run - exactly the launches where standing at position 0 means beating that run to the transaction index right after the create. It is an auction price, not an available return; SIGNAL_STUDY_AND_EXECUTION.md's own caveat still holds ('treat +2 as the realistic target and +1 as the prize of a backrun-bundle auction'). " if "dev buy >= 0.3, no run" in dec and "dev buy >= 0.3, run" in dec else "")
                    + "; ".join(dparts) + ". "
                    "The whole fall from position 0 to position 1 is the affiliated run: the side wallets buy between the lead and us, and we pay their impact. It is not a different exit, a different size or a different population - the same rows are in both columns, and on the 'no run' rows they are literally the same column."
                    + PROV_NOTE)
    # ---- lane W ----
    cw = lane_w["counts"]
    R["### W.0"] = (f"{len(W)} lane W rows. Under the main quiet definition: quiet {cw['quiet']['ge1']['all']['all']} and active {cw['active']['ge1']['all']['all']}; at >= 2 SOL {cw['quiet']['ge2']['all']['all']} and {cw['active']['ge2']['all']['all']}, of which {cw['quiet']['ge2']['hot']['all']} and {cw['active']['ge2']['hot']['all']} by hot wallets. "
                    f"The age split matters more than it looks: at >= 2 SOL, {cw['quiet']['ge2']['all'].get('0', 0) + cw['active']['ge2']['all'].get('0', 0)} of those triggers sit in the mint's own create slot (age 0) and are really lane C side wallets, {cw['quiet']['ge2']['all'].get('1-300', 0) + cw['active']['ge2']['all'].get('1-300', 0)} are 1-300 slots old, {cw['quiet']['ge2']['all'].get('>300', 0) + cw['active']['ge2']['all'].get('>300', 0)} older, and {cw['quiet']['ge2']['all'].get('unknown', 0) + cw['active']['ge2']['all'].get('unknown', 0)} are on mints created before the window. Every lane W headline below is read at age >= 1.")
    for qa in ("quiet", "active"):
        for hk in ("all", "hot"):
            t = lane_w["main"][qa]["ge2"][hk].get("ge1")
            if not t:
                continue
            pd1 = t["1"]["1"]
            rk = _rank(pd1) or [("-", 0.0)]
            R[f"### W.1 {qa}, >= 2 SOL, {hk}, age >= 1"] = (
                f"{pd1['n']} triggers at least a slot after the create. Position 1, size 1 SOL: flip {_mw(t, '1', '1', 'flip')}, flowx {_mw(t, '1', '1', 'flowx')}, flowx_rel {_mw(t, '1', '1', 'flowx_rel')}, hold5 {_mw(t, '1', '1', 'hold5')}, harvest_a50 {_mw(t, '1', '1', 'harvest_a50')}, oracle {_mw(t, '1', '1', 'oracle')}; best advice {rk[0][0]} {rk[0][1]:+.3f}. "
                f"Position 0 {_mw(t, '1', '0', 'flip')}, position 2 {_mw(t, '1', '2', 'flip')}, late {_mw(t, '1', 'late', 'flip')} (flip). "
                f"Sizes 1 / 2 / 3 SOL at position 1: {_mw(t, '1', '1', 'flip')} / {_mw(t, '2', '1', 'flip')} / {_mw(t, '3', '1', 'flip')}.")
    wparts = []
    for qa in ("quiet", "active"):
        for cut in ("1-2", "2-3", "3-5", ">=5", "ge1", "ge2", "ge3"):
            for hk in ("all", "hot"):
                t = lane_w["main"][qa][cut][hk].get("ge1")
                c = _c(t, "1", "1", "flip")
                if c:
                    wparts.append(f"{qa} {cut} {hk} {c['mean']:+.3f} / {100 * c['win']:.0f}% (n={c['n']}{_prov(c['n'])})")
    R["### W.2"] = ("Flip at position 1, size 1 SOL, age >= 1, by size bucket and cut: " + "; ".join(wparts) + "."
                    + " The >= 2 / >= 3 SOL cuts are taken on the size bucket (fix 9e), so the four size-bucket rows of this table sum to the ge1 row and the ge2 / ge3 rows are exactly the unions of their buckets."
                    + PROV_NOTE)
    gq = lane_w["G_fill"]["quiet"]["ge2"]["all"].get("ge1", {})
    ga = lane_w["G_fill"]["active"]["ge2"]["all"].get("ge1", {})
    R["### W.3"] = ("; ".join(f"{lab} position {k}: p50 {d[k]['p50']}, p90 {d[k]['p90']}, >= 1 SOL in {100 * d[k]['share_ge1']:.0f}% of {d[k]['n']}" for lab, d in (("quiet", gq), ("active", ga)) for k in ("0", "1", "2") if k in d) + ". Flow behind the fill in the same slot is what separates the two groups; from position 2 on it is largely gone.")
    sparts = []
    for sub in ("1-2", "3-5", "6+"):
        for hk in ("all", "hot"):
            d = lane_w["active_sub"][sub]["ge2"][hk].get("ge1")
            if d:
                c = _c(d["table"], "1", "1", "flip")
                if c:
                    sparts.append(f"{sub} wallets, {hk} (n={c['n']}{_prov(c['n'])}): flip {c['mean']:+.3f} / {100 * c['win']:.0f}%")
    R["### W.4"] = "Active sub-buckets at >= 2 SOL, position 1, age >= 1: " + "; ".join(sparts) + ". More wallets already present in the two-slot window raise the win rate more than the mean." + PROV_NOTE
    aparts = []
    for name in ("main_same_prev", "pre_uniq_5==0", "pre_uniq_20==0", "gap>=20", "gap>=100"):
        d = lane_w["alt_quiet"][name]["quiet"]["ge2"]["all"].get("ge1")
        if d:
            c = _c(d["table"], "1", "1", "flip")
            if c:
                aparts.append(f"{name} (n={c['n']}{_prov(c['n'])}): {c['mean']:+.3f} / {100 * c['win']:.0f}%")
    R["### W.5"] = "Quiet side of each definition, >= 2 SOL, position 1, size 1, age >= 1, flip: " + "; ".join(aparts) + ". The stricter definitions raise the mean on ever fewer rows; the active complement keeps the higher win rate throughout." + PROV_NOTE
    tparts = []
    for qa in ("quiet", "active"):
        for hk in ("all", "hot"):
            for tb in TXI_LABELS:
                d = lane_w["timing"][qa][hk][tb].get("ge1")
                if d:
                    c = _c(d["table"], "1", "1", "flip")
                    if c:
                        tparts.append(f"{qa} {hk} {tb} {c['mean']:+.3f} / {100 * c['win']:.0f}% (n={c['n']}{_prov(c['n'])})")
    R["### W.6"] = "Flip at position 1, >= 2 SOL, age >= 1, by txi_frac: " + "; ".join(tparts) + "." + PROV_NOTE
    eparts = []
    for qa in ("quiet", "active"):
        for hk in ("all", "hot"):
            t = lane_w["main"][qa]["ge2"][hk].get("ge1")
            if t:
                eparts.append(f"{qa} x {hk} (n={t['1']['1']['n']}): {_rank_txt(_rank(t['1']['1'])[:6])}")
    R["### W.7"] = "Ranking at >= 2 SOL, position 1, size 1 SOL, age >= 1 (top six advice policies): " + "; ".join(eparts) + ". As in lane C, `late` and end-of-slot fills force every fill-slot rule except flowx_t1 (which exits at s + 2) onto the flip's path, so the differences between flowx, its harvest variants and the flip live entirely in the rows where G is large enough to hold."
    pparts = []
    for qa in ("quiet", "active"):
        for hk in ("all", "hot"):
            d = lane_w["tip_sensitivity_1pct"][qa][hk].get("1", {}).get("1")
            if d and d["flip"].get("n"):
                pparts.append(f"{qa} x {hk} (n={d['flip']['n']}): flip {d['flip']['mean']:+.3f} / {100 * d['flip']['win']:.0f}%, hold5 {d['hold5']['mean']:+.3f} / {100 * d['hold5']['win']:.0f}%")
    R["### W.8"] = "With a 1% buy tip, >= 2 SOL, position 1, size 1 SOL, age >= 1: " + "; ".join(pparts) + "."
    gparts = []
    for qa in ("quiet", "active"):
        for hk in ("all", "hot"):
            for ak in AGE_KEYS:
                t = lane_w["main"][qa]["ge2"][hk].get(ak)
                c = _c(t, "1", "1", "flip")
                if c:
                    gparts.append(f"{qa} {hk} age {ak} (n={c['n']}{_prov(c['n'])}): flip {c['mean']:+.3f} / {100 * c['win']:.0f}%, flowx {_mw(t, '1', '1', 'flowx')}")
    R["### W.9"] = ("The age dimension. " + "; ".join(gparts) + ". "
                    "An age-0 trigger is a buy inside the mint's own create slot: it is one of the side wallets of lane C, not an independent tracked-wallet entry, and it is the population the pre-fix lane W headline was diluted with."
                    + PROV_NOTE)
    return R


DEFINITIONS = {
    "source": "docs/study_v3/SPEC.md; loader, trade tuple, outcomes, classify, reach_figures, fill_at, simulate copied from ~/pump_scorer/reference/exit_measure.py and extended; 2026-09-09 revision, see `fixes_applied` in run_meta.json",
    "data_hygiene": "fix 1a: a mint with ANY trade record carrying vs == 0, or q == 0 while t > 0, is decoder-broken (example DbrcAN6dbpN4HMWJzV7HWzUPhDu7SUVE34x1qEsHpump in w_443480000, whose whole book decodes with zero reserves) and is dropped from BOTH lanes - creates (creates_no_reserves) and every wallet trigger on it (w_mints_dropped_broken counts the mints skipped in lane W); mints_broken counts the mints. fix 1b: a create with no trade inside the window produces no row and enters no table and no creator history - its mayhem flag lives on its trades, so its mayhem status is unknowable (creates_no_trades). fix 1c: the valid range is [lo + 100, lo + 8999 - max(H, RUG)] = [lo + 100, lo + 8969], so the 30-slot rug window is never truncated by the end of the window",
    "lane_C_trigger": "every create / create_v2 record (unique mint) with the create slot in [lo + 100, lo + 8969], at least one trade in the window, a non-mayhem, non-broken mint; creates in [lo, lo + 100) feed the creator history only",
    "lane_C_lead": "the creator's first buy in the create slot when it exists (any size), else the create itself (creator, the create's payer and transaction index, the initial reserves); dev_buy_sol = 0 without a dev buy",
    "lane_W_trigger": "every buy >= 1 SOL by a wallet that is not the mint's creator, on a curve with <= 60 SOL real before the trade, non-mayhem, non-broken mint, slot in [lo + 100, lo + 8969]; the hot-flag pool (>= 0.5 SOL, same other conditions) is exit_measure.py's",
    "lane_W_age": "fix 2: age = trigger slot - create slot, bucketed 0 (the mint's own create slot), 1-300, >300, unknown (created before the window); every lane W table carries the dimension and the lane's headline and the W.1 / W.2 readings are taken at age >= 1 (the `ge1` key = every bucket except 0, unknown included, since a mint created before the window is certainly older than a slot), because an age-0 buy is one of the create slot's side wallets and belongs to lane C's population",
    "detector": "exit_measure.py::classify (rules payer / run / balance / route, points 2) on the first 8 buys behind the lead in its slot. fix 3: NO look-ahead - the sells-with-lead rule reads up to 30 slots after the fill and is therefore OFF in the detector that places the fill and builds the flow-exclusion set; it is reported only as hindsight (side_n_hind, last_aff_hind, and side_n hindsight p50 in C.0). The contiguous-run flag applies only inside the 8 candidates the detector actually sees (exit_measure.py extended it to every buy of the run, which the study no longer does). No fill and no flow figure uses any information after the fill slot. History rules (fresh, captive) are not measurable offline. Floor 0 in both lanes",
    "exclusion": "fix 3: the exclusion is per wallet - once one of a wallet's slot-0 buys is flagged, every trade of that wallet, in the fill slot and in every later slot inside H, is left out of buys_k / sells_k / net_lam_k, G and F5. The lead and the creator are always excluded",
    "positions": "position 0 (fix 4k) = the fill directly behind the lead and ahead of its side wallets (the old study's '+1'); position k >= 1 = the reserves after the last affiliated buy and k - 1 further non-affiliated buys of the fill slot (end of slot when fewer); late = the end of the fill slot; others_ahead = non-affiliated buys of the slot ahead of the fill. When the detector flags nothing, position 0 and position 1 are the same fill",
    "G": "net lamports of the non-affiliated other wallets (the lead, the creator and the flagged buyers excluded) that landed behind the fill in the fill slot; G = 0 at late and at any fill that already sits at the end of the slot; F5 = the same through s + 5. Stored as G / F5 (SOL, 6 decimals) and G_lam / F5_lam (integers)",
    "flows": "fix 4f: buys_lam_k, sells_lam_k, net_lam_k, lead_sell_lam_k, creator_sell_lam_k and G_lam / F5_lam are integer lamports on every row, and EVERY flow test in the simulator reads the integer net (net_lam_k <= 0, lead_sell_lam_k >= 500000000, G_lam >= max(S/2, 1 SOL) ...), so a row re-simulates exactly. net_lam_k nets each wallet's own buys and sells inside the slot; the netting is additive, so it equals buys_lam_k - sells_lam_k. buys_k / sells_k are the same figures in SOL for reading. The hot flag's F5 / px5 stay all-wallet (exit_measure.py)",
    "money": "SOL of profit per 1 SOL of position: pnl / S with S in {1, 2, 3}; 1.25% pump fee per side, 0.0011 SOL buy tip + 0.000005 base, 0.001005 SOL per sell",
    "pricing": "fix 4a: with K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross and vt_live = K // vs_live, every price the policy reads (px and the running peak) is vs_live / vt_live - the price a live engine sees with our own position in the pool - and sell() prices against the same (vs_live, vt_live). The old vt = vt_end_k - t_us + tok_sold broke the constant product whenever the market traded between our fill and the sell, which inflated size 3. p_entry is unchanged: the with-impact fill price (fill_vs + s_net) / (fill_vt - t_us)",
    "flip": "sell all at the end of s + 1",
    "flow": "from s + 1 sell all on the first slot whose non-affiliated net flow <= 0 or whose end price <= 0.90 x the peak since entry, else at s + 10",
    "flowx": "G >= max(0.5 S, 1 SOL): sell 40% at the end of the fill slot; G < 0.5 SOL: sell all at the end of s + 1; else hold; from s + 1 sell all on the first slot k with net flow <= 0, end price <= 0.90 x peak, lead sell >= 0.5 SOL in k, or k = 10",
    "flowx_t1": "fix 4b: flowx with EVERY decision lagged by one slot - the quick chunk executes at s + 1, the no-flow exit at s + 2, a slot-k exit at k + 1, the latest exit at s + 11. What a tier-1-only engine gets",
    "flowx_rel": "fix 4e: flowx with size-relative thresholds - the quick chunk when G >= 0.5 x S and the immediate exit when G < 0.25 x S. flowx's own thresholds are max(0.5 S, 1 SOL) and 0.5 SOL, so the two coincide EXACTLY at S = 2 SOL (1 SOL and 0.5 SOL on both sides): at 2 SOL flowx_rel is the same policy as flowx end to end and its column is a duplicate, not an independent entry; at S = 1 SOL it is LOOSER on both sides (0.5 against 1 SOL on the quick chunk, 0.25 against 0.5 SOL on the immediate exit) and at S = 3 SOL its quick-chunk threshold is again flowx's own (0.5 x 3 = 1.5 SOL = max(0.5 S, 1 SOL)), so the quick chunk is the SAME gate and flowx_rel is stricter only on the immediate exit (0.75 against 0.5 SOL). Measured over every stored (row, position) pair, flowx_rel differs from flowx in 9,480 cells at 1 SOL, 0 at 2 SOL and 1,122 at 3 SOL",
    "flowx_harvest_aX": "the renamed old harvest family (fix 4d): flowx's fill-slot rules first (quick chunk, G < 0.5 -> sell at s + 1), then on each slot k >= 1 with net flow F > 0 sell tokens worth alpha x F SOL at the slot's live price, as a whole percentage of the original token amount (unit = original // 100, minimum 5%), with flowx's hard exits",
    "harvest_aX": "fix 4d, the pure harvest: in the fill slot sell alpha x G expressed as a percentage of the original tokens (floor 5% when alpha x G is positive but smaller, nothing when G <= 0); NO no-flow exit; then on each slot k >= 1 with net > 0 sell alpha x net, with hard exits net <= 0, price <= 0.90 x peak, lead sell >= 0.5 SOL, k = 10",
    "costfirst_a50": "flowx_harvest_a50 until realized SOL net of the pump fee >= size + buy tip + the sell tips paid; fix 4c: once covered the remaining bag exits ONLY on price <= 0.85 x peak, a lead sell >= 0.5 SOL, or k = 15 - the net-flow exit is off in the covered phase",
    "ladder_trail_hold_oracle": "as exit_measure.py (ladder = the target's policy v2 driven by G and F5 at the fill, creator-sell exit, stagnation on the non-affiliated buys), with fix 4a's pricing and fix 4f's integer flow tests; oracle = the best full exit at the end of any slot 0..20",
    "creator_class": "walk-forward from prior launches with slot + 5 < s (windows processed so far): good = median F5 >= 1 (F5 = net non-affiliated other-wallet flow behind the lead through s + 5), bad = median < 0.5, mid = between, unknown = no prior launch. fix 4h: prior_rug_rate averages only the prior launches whose whole 30-slot rug window is in the past (s_prior + 30 < s), with prior_rug_n the number of launches it averages",
    "dev_bucket": "fix 4g: '0' = no dev buy at all; 'dust' = a dev buy under 0.001 SOL; then < 0.5, 0.5-2, 2-10, >= 10 SOL",
    "hot": "exit_measure.py: >= 2 prior 0.5-SOL-pool triggers of the wallet with slot + 5 < s, median all-wallet F5 >= 1, px5 >= 1.10 in >= 50%",
    "quiet": "main: pre_uniq_same + pre_uniq_prev == 0 (non-creator wallets other than U); alternatives: pre_uniq_5 == 0, pre_uniq_20 == 0, last_trade_gap >= 20, >= 100 (no previous trade counts as quiet)",
    "txi_frac": "lead transaction index over the highest transaction index of any record (trade or create) in that slot in the dataset",
    "rug": "rug_slot = slots from the create to the creator's first sell within 30 slots; rug_sol = that sell's SOL; rug_sol_30 = the creator's SOL sold within 30 slots; complete_20 = a trade with real token reserves 0 inside H",
    "capture": "cell mean over the oracle's mean in the same cell when the latter > 0",
    "tip_sensitivity": "fix 4j: the buy tip at 1% of the size is a constant shift of -(0.01 - 0.0011 / S) per SOL; the table now carries the win rate recomputed under the shift and no longer carries costfirst_a50, whose cost-covered switch reads the tip and therefore does not shift by a constant",
    "sanity": "exit_measure.py's dev triggers (dev buy >= 0.3 SOL in the create slot, create slot in [lo, lo + 8979], mayhem mints excluded) at its fill (max(last affiliated, 1) + 1) under flip at 1 SOL, computed with exit_measure.py's OWN detector (sells-with-lead rule on, contiguous run extended past the 8 candidates), its own frozen flip arithmetic (flip_legacy) and its own unfiltered population (the broken mints and the trade-less creates the study drops are still in it), so that the reproduction stays exact after fixes 1, 3 and 4a: expected n = 2799, mean 0.0059, win 0.2369",
    "sizes_and_G": "G does not depend on the size, the G tables are per class / group and position; sizes 1 and 2 SOL share one flowx decision tree because max(0.5 S, 1 SOL) = 1 SOL for both, so their flowx / flowx_t1 / flowx_harvest columns differ only through the fill price and the per-SOL tip; and at 2 SOL flowx_rel's 0.5 S / 0.25 S thresholds are flowx's own, so the size-2 flowx_rel column duplicates the size-2 flowx column",
    "readings": "every reading paragraph in STUDY_V3_RESULTS.md is generated from the tables it sits under (fix 5), so the prose cannot contradict the numbers",
}


# fix 9j: the pre-fix values of a FIXED set of headline cells, frozen with their provenance so a reader
# of STUDY_V3_RESULTS.md can see how far the fix pass moved the study's own numbers. Source:
# the pre-fix run's study_v3.json (scratchpad/pre_fix_outputs/study_v3.json, 2026-09-09 22:21), which is
# the same script before fixes 1..8; the "post" column is recomputed from this run's tables every time.
FIX_IMPACT_PRE = {
    "rows: lane C launches": {"n": 5143},
    "rows: lane W triggers": {"n": 29975},
    "lane C, all classes, 1 SOL, position 1, flip": {"n": 5143, "mean": 0.0054},
    "lane C, all classes, 1 SOL, position 1, hold5": {"n": 5143, "mean": 0.0212},
    "lane C, class good, 1 SOL, position 1, flip": {"n": 584, "mean": 0.0595},
    "lane C, class good, 1 SOL, position 1, hold5": {"n": 584, "mean": 0.1004},
    "lane C, class unknown, 1 SOL, position 1, flip": {"n": 2540, "mean": 0.0083},
    "lane C, class bad, 1 SOL, position 1, flip": {"n": 1857, "mean": -0.0165},
    "lane C, dev bucket '0', 1 SOL, position 1, flip": {"n": 794, "mean": 0.0086},
    "lane W, quiet, >= 2 SOL, all ages, position 1, flip": {"n": 1930, "mean": 0.0241},
    "lane W, quiet x hot, >= 2 SOL, all ages, position 1, flip": {"n": 335, "mean": 0.0659},
    "lane W, active, >= 2 SOL, all ages, position 1, flip": {"n": 5091, "mean": 0.0308},
    "lane W, active x hot, >= 2 SOL, all ages, position 1, flip": {"n": 924, "mean": 0.0653},
}
FIX_IMPACT_NOTE = ("fix 9j: the pre-fix column is the same script's run before fixes 1..8 (frozen from that run's "
                   "study_v3.json); the post-fix column is recomputed from this run's tables. Position 0 has no "
                   "pre-fix entry because fix 4k created it, and the lane W rows are compared at ALL ages because "
                   "the pre-fix run had no age dimension (fix 2). Read it as: the fix pass moved lane C's headline "
                   "by 2-4x on nearly the same launches, so a figure quoted from the pre-fix run is not this run's.")
FIX_IMPACT_MD = [""]


def fix_impact(lane_c, lane_w, C, W):
    def cv(t, sz, key, pol):
        c = ((t or {}).get(sz) or {}).get(key, {}).get(pol)
        return {"n": c["n"], "mean": c["mean"]} if c and c.get("n") else None
    post = {
        "rows: lane C launches": {"n": len(C)},
        "rows: lane W triggers": {"n": len(W)},
        "lane C, all classes, 1 SOL, position 1, flip": cv(lane_c["by_class"].get("all"), "1", "1", "flip"),
        "lane C, all classes, 1 SOL, position 1, hold5": cv(lane_c["by_class"].get("all"), "1", "1", "hold5"),
        "lane C, class good, 1 SOL, position 1, flip": cv(lane_c["by_class"].get("good"), "1", "1", "flip"),
        "lane C, class good, 1 SOL, position 1, hold5": cv(lane_c["by_class"].get("good"), "1", "1", "hold5"),
        "lane C, class unknown, 1 SOL, position 1, flip": cv(lane_c["by_class"].get("unknown"), "1", "1", "flip"),
        "lane C, class bad, 1 SOL, position 1, flip": cv(lane_c["by_class"].get("bad"), "1", "1", "flip"),
        "lane C, dev bucket '0', 1 SOL, position 1, flip": cv(lane_c["by_dev_bucket"].get("0"), "1", "1", "flip"),
        "lane W, quiet, >= 2 SOL, all ages, position 1, flip": cv(lane_w["main"]["quiet"]["ge2"]["all"].get("all"), "1", "1", "flip"),
        "lane W, quiet x hot, >= 2 SOL, all ages, position 1, flip": cv(lane_w["main"]["quiet"]["ge2"]["hot"].get("all"), "1", "1", "flip"),
        "lane W, active, >= 2 SOL, all ages, position 1, flip": cv(lane_w["main"]["active"]["ge2"]["all"].get("all"), "1", "1", "flip"),
        "lane W, active x hot, >= 2 SOL, all ages, position 1, flip": cv(lane_w["main"]["active"]["ge2"]["hot"].get("all"), "1", "1", "flip"),
    }
    rows = []
    for k, pre in FIX_IMPACT_PRE.items():
        po = post.get(k)
        r = {"cell": k, "pre_n": pre.get("n"), "post_n": (po or {}).get("n"),
             "pre_mean": pre.get("mean"), "post_mean": (po or {}).get("mean")}
        if r["pre_mean"] is not None and r["post_mean"] is not None:
            r["delta_mean"] = round(r["post_mean"] - r["pre_mean"], 4)
            r["ratio"] = round(r["post_mean"] / r["pre_mean"], 2) if r["pre_mean"] else None
        if r["pre_n"] is not None and r["post_n"] is not None:
            r["delta_n"] = r["post_n"] - r["pre_n"]
        rows.append(r)
    md = ["", "Effect of the fix pass on a fixed set of headline cells (`fix_impact` in run_meta.json and study_v3.json):", "",
          "| cell | pre-fix n | post-fix n | pre-fix mean | post-fix mean | change |", "|---|---|---|---|---|---|"]
    for r in rows:
        pm = "-" if r["pre_mean"] is None else f"{r['pre_mean']:+.4f}"
        qm = "-" if r["post_mean"] is None else f"{r['post_mean']:+.4f}"
        ch = "-" if r.get("delta_mean") is None else (f"{r['delta_mean']:+.4f}" + (f" ({r['ratio']:.2f}x)" if r.get("ratio") else ""))
        md.append(f"| {r['cell']} | {r['pre_n']} | {r['post_n']} | {pm} | {qm} | {ch} |")
    md += ["", FIX_IMPACT_NOTE, ""]
    FIX_IMPACT_MD[0] = "\n".join(md)
    return {"note": FIX_IMPACT_NOTE, "pre_source": "scratchpad/pre_fix_outputs/study_v3.json (the same script before fixes 1..8)", "cells": rows}


FIXES_APPLIED = [
    "1a data hygiene: mints with any trade record carrying vs == 0, or q == 0 while t > 0, dropped from both lanes (mints_broken, creates_no_reserves, w_mints_dropped_broken in the counts)",
    "1b creates with no trade in the window produce no row, enter no table and no creator history (creates_no_trades)",
    "1c valid range hi = lo + 8999 - max(H, RUG) = lo + 8969, so the 30-slot rug window is never truncated",
    "2 lane W age dimension (all / ge1 / 0 / 1-300 / >300 / unknown) on main (EVERY size cut and every hot flag), active_sub, alt_quiet, timing and exits_comparison; the lane W headline and the W.1 / W.2 readings are at age >= 1 with no all-ages fallback, age 0 reported separately as lane C's side-wallet population",
    "3 detector without look-ahead: the sells-with-lead rule is off in the fill-time detector and kept only as hindsight (side_n_hind, last_aff_hind); the contiguous-run flag applies only inside the 8 candidates; the exclusion is per wallet; both documented",
    "4a the simulator prices our own impact on the constant product: K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross, vt_live = K // vs_live for px, the peak and sell()",
    "4b flowx_t1 lags every decision by one slot, including the no-flow exit (s + 2) and the quick chunk (s + 1)",
    "4c costfirst_a50: in the covered phase the bag exits only on 0.85 x peak, a lead sell >= 0.5 SOL or k = 15 (no net-flow exit)",
    "4d harvest family renamed flowx_harvest_a25/a50/a75 and a pure harvest_a25/a50/a75 added (fill-slot alpha x G trim, no no-flow exit)",
    "4e flowx_rel added (quick chunk at G >= 0.5 S, immediate exit at G < 0.25 S)",
    "4f flows carried in integer lamports (buys_lam_k, sells_lam_k, net_lam_k, lead_sell_lam_k, creator_sell_lam_k, G_lam, F5_lam) and every flow test in the simulator reads the integer net",
    "4g dev_bucket '0' means no dev buy; a separate 'dust' bucket for dev buys under 0.001 SOL",
    "4h prior_rug_rate counts a prior launch only when s_prior + 30 < s (prior_rug_n records how many)",
    "4i lane C timing groups carry n",
    "4j tip sensitivity drops the costfirst column and reports the win rate under the shifted values",
    "4k position 0 (the fill directly behind the lead, ahead of the side wallets - the old study's '+1') added to every table, to C.1, to the new C.8 decomposition and to the headline",
    "5 the three contradictory readings replaced: every reading is now generated from the table it sits under, and the position decomposition, the late / end-of-slot identity and the size 1 = size 2 flowx tree are stated",
    "6 exit_variants.py reads the integer net fields, adds hold_5 / hold_6 with the lead-sell exit and with the 0.85 stop, and runs at sizes 1/2/3 x positions 0/1/2",
    "7 run_meta.json carries this list, study_v3.json's definitions name every change, STUDY_V3_RESULTS.md keeps the deviations section",
    "8a (2026-09-09, second pass) the lane W age sub-tables are built for every cut and every hot flag, not only ge1/ge2/ge3 x all/hot: W.2's table and its reading read the `ge1` key with NO all-ages fallback, so the size-bucket rows of a table headed 'age >= 1' are age >= 1 and the rows of one table partition again (before the fix, quiet 1-2 printed n=5882 / +0.024 all ages under that heading against n=4920 / +0.018 at age >= 1). active_sub, alt_quiet, timing and exits_comparison carry all six age keys, which is what fixes_applied[3] claims",
    "8b the C.6 and W.7 readings no longer name flowx_t1 among the fill-slot rules that collapse to the flip at `late`: fix 4b lags its no-flow exit to s + 2, and flowx_t1 differs from the flip on 15,043 of the 31,531 rows at `late`",
    "8c the C.1 reading says flowx takes the same DECISIONS at 1 and 2 SOL (the C.6 wording), not that it is identical - the per-SOL results differ through the fill price and the per-SOL tip, as the table above it shows",
    "8d definitions.flowx_rel corrected: at S = 2 SOL flowx_rel's thresholds coincide with flowx's on BOTH sides, so the size-2 column is the same policy and not an independent entry; at S = 1 it is looser on both, and only at S = 3 stricter on the exit",
    "8e C.3 reports a label-permutation baseline beside the creator counts (200 shuffles of the same flip values across the same launch counts, seed 1) and drops the causal claim; the observed counts sit at the null median, so no creator-level persistence is detectable at this sample size. exit_variants.py's per-creator reading carries the same baseline",
    "8f the C.0 look-ahead sentence no longer rests on two equal medians: it reports the mean extra affiliated buys the hindsight rule adds and the share of rows whose last affiliated index moves",
    "8g exit_variants.py's hold_curve, lane_W_hot_by_G and lane_W_cold_by_G apply the age >= 1 filter that every other lane W table in that file already applied, so one label no longer carries two populations (lane W hot x active >= 2 SOL was n=812 / flip +0.083 in the curve against n=494 / +0.114 in Finding 1)",
    "8h exit_variants.py's 'best policy' is no longer a bare argmax over 42 policies: every best line carries the paired margin over the runner-up and the number of policies not separated from the winner at one standard error",
    "9a (2026-09-09, third pass) definitions.flowx_rel no longer says flowx_rel is stricter than flowx on BOTH sides at S = 3 SOL: at 3 SOL the quick-chunk thresholds are identical (0.5 x 3 = 1.5 SOL = max(0.5 S, 1 SOL)) and only the immediate exit is stricter (0.75 against 0.5 SOL), which is what fixes_applied[8d] already said - the definitions block asserted the opposite of the change log about the same policy",
    "9b C.8's cross-study mapping corrected: position k >= 1 starts behind the LAST affiliated buy, so when the detector flags nothing position 1 IS position 0 - the old study's '+1' - and the position-1 column is a mixture of two depths (51% of the dev-buy >= 0.3 group, 70% of lane C). The reading now states the mixture and only position 0 is offered as a comparable depth",
    "9c the position decomposition carries a last_aff == 0 / last_aff >= 1 (no run / run) split for the all, dev buy >= 0.3 and good groups, in the C.8 table and in its reading, because the position-0 'creation edge' is not a property of the population: it is worth an order of magnitude more on the launches that HAVE a contiguous affiliated run - the launches where position 0 must be won from that run - than on the ones that do not. The reading now calls it an auction price and restates SIGNAL_STUDY_AND_EXECUTION.md's reachability caveat",
    "9d every generated reading tags a cell below 30 rows as PROVISIONAL and _rank drops such cells, so no enumerated ranking is decided by fewer than 30 rows (the W.2 reading was enumerating cells down to n = 3 as results); exit_variants.py's headline lines carry the same tag",
    "9e the lane W >= 2 / >= 3 SOL cuts are taken on size_bucket (computed from the raw trigger size) instead of the 6-decimal-rounded q, so the W.0 / W.2 size buckets partition again and this file publishes the same '>= 3 SOL' population as exit_variants.py, which always cut on size_bucket (one row differed: a trigger just under 3.0 SOL whose q rounds to 3.0)",
    "9f the sims are compacted as float64 (array('d')) instead of float32 in both study_v3.py and exit_variants.py, so a table cell is the mean of the values the row file actually stores",
    "9g C.4's reading no longer attributes the +0.009 -> +0.129 move on the no-dev-buy bucket to the dust split: the pre-fix bucket did not contain the dust buys, and on this run's population the same old rule already gives +0.126 - the jump is fix 1's data hygiene",
    "9h the C.3 permutation-null sentence is built once for the two thresholds instead of joining two fully formed clauses, which printed the same verdict twice",
    "9i exit_variants.py prints the hold curve for lane_W_all_ge2 (the pooled lane W >= 2 SOL population, the largest lane W group in the study and the one curve where NO horizon beats the flip), which was computed but never emitted, and Finding 2 cites it",
    "9j run_meta.json and STUDY_V3_RESULTS.md carry a fix_impact table: the pre-fix and post-fix value of a fixed set of headline cells, so a reader can see that lane C's headline moved by 2-4x between the two runs of the same script",
    "9k exit_variants.json definitions.best_guard counts the advice policies live instead of the stale '~42'",
    "8i run_meta.json's self_checks and runtime_seconds_breakdown are GENERATED by study_v3.py (write_run_meta) and exit_variants.py, so rerunning the documented reproduce command no longer deletes them; the two figures the shipped rows cannot reproduce are frozen in SELF_CHECKS_FROZEN with their provenance",
]


DEVIATIONS = [
    "floor 0 in both lanes (exit_measure.py's dev triggers used floor 1): the SPEC's position 1 is the lead's own post-state when the detector flags nothing, which is also position 0; the sanity block recomputes exit_measure.py's floor-1 fill separately, with exit_measure.py's own detector and arithmetic",
    "the fill-time detector drops exit_measure.py's sells-with-lead rule (it reads up to 30 slots after the fill) and stops extending the contiguous-run flag past the 8 candidates; both are reported as hindsight instead (side_n_hind / last_aff_hind), and the sanity block keeps exit_measure.py's version so its figure still reproduces exactly",
    "flow, ladder (stagnation) and every per-slot net flow read the non-affiliated integer lamport vectors (lead, creator and flagged buyers excluded) as SPEC section 0 asks; exit_measure.py's flow / ladder read all-wallet float flows; the hot flag's F5 / px5 stay all-wallet",
    "flowx_t1 now lags every decision by one slot (the no-flow exit executes at s + 2, not s + 1 as in the first run)",
    "creates with no trade inside the window are dropped entirely (they were kept at the initial curve in the first run); their mayhem status is unknowable because the flag lives on the trades",
    "decoder-broken mints (any trade with vs == 0, or q == 0 while t > 0) are dropped from both lanes; they were silently simulated at zero reserves in the first run",
    "the valid range ends at lo + 8969 instead of lo + 8979 so that the 30-slot rug window fits; the sanity block keeps exit_measure.py's lo + 8979",
    "the simulator prices our own position on the constant product (fix 4a); the first run's sell state broke the invariant and inflated size 3",
    "lane W rows still include buys that sit inside a create slot's affiliated run; they are now separated by the age bucket instead of being mixed into the headline",
    "G does not depend on the size, so the G tables are per class / group and position only",
    "the per-creator table counts the rows only, not the history-only creates of the first 100 slots of each window",
    "harvest sells round the token amount to a whole percent of the original amount (nearest percent, minimum 5), and costfirst's cost condition is realized SOL net of the pump fee >= size + buy tip + sell tips paid so far (pnl >= 0)",
]


def add_readings(text, readings):
    """Inserts the reading paragraph of each table at the end of its section (before the next header)."""
    lines = text.split("\n")
    out = []
    pending = None
    for line in lines:
        if line.startswith("### ") or line.startswith("## "):
            if pending:
                out.append("")
                out.append(pending)
                out.append("")
                pending = None
            if line.startswith("### "):
                for key, txt in readings.items():
                    if line.startswith(key):
                        pending = txt
                        break
        out.append(line)
    if pending:
        out.append("")
        out.append(pending)
    text = "\n".join(out)
    marker = "\n### C.0"
    dev = ("\nFixes applied in this run (2026-09-09; also in run_meta.json `fixes_applied`):\n\n"
           + "\n".join(f"- {d}" for d in FIXES_APPLIED)
           + "\n" + (FIX_IMPACT_MD[0] or "")
           + "\n\nDeviations from SPEC.md (also in study_v3.json `deviations`):\n\n"
           + "\n".join(f"- {d}" for d in DEVIATIONS) + "\n")
    if marker in text and "Deviations from SPEC.md" not in text:
        text = text.replace(marker, dev + marker, 1)
    return text


def write_partial(out_dir, res, lane_c, lane_w, md, final=False, readings=None):
    out = dict(res)
    out["lane_C"] = lane_c
    if lane_w is not None:
        out["lane_W"] = lane_w
    out["definitions"] = DEFINITIONS
    out["fixes_applied"] = FIXES_APPLIED
    out["deviations"] = DEVIATIONS
    if readings:
        out["readings"] = readings
    out["complete"] = final
    tmp = os.path.join(out_dir, "study_v3.json.tmp")
    with open(tmp, "w") as f:
        json.dump(out, f, indent=1)
    os.replace(tmp, os.path.join(out_dir, "study_v3.json"))
    text = "\n".join(md)
    if final:
        text += "\n\n## Definitions\n\n" + "\n".join(f"- **{k}**: {v}" for k, v in DEFINITIONS.items()) + "\n"
        text = add_readings(text, readings or {})
    with open(os.path.join(out_dir, "STUDY_V3_RESULTS.md"), "w") as f:
        f.write(text)


def main():
    # --venue <name> (SPEC.md section 4.1): which venue's rows the tables are built from;
    # default pump_curve, which is every row written before rows schema v4.
    argv = sys.argv[1:]
    venue = "pump_curve"
    if "--venue" in argv:
        i = argv.index("--venue")
        if i + 1 >= len(argv):
            sys.exit("--venue needs a value: pump_curve, pump_curve_custom_quote or launchlab")
        venue = argv[i + 1]
        # Refused here rather than at the first row: an unknown name filters every row away,
        # and build_tables would replace study_v3.json with a 0-row document before failing.
        if venue not in VENUES:
            sys.exit(f"--venue {venue}: expected pump_curve, pump_curve_custom_quote or launchlab")
        del argv[i:i + 2]
    out_dir = argv[0]
    os.makedirs(out_dir, exist_ok=True)
    if len(argv) > 1 and argv[1] == "--tables-only":
        meta_path = os.path.join(out_dir, "run_meta.json")
        meta = json.load(open(meta_path)) if os.path.exists(meta_path) else {"counts": [], "sanity": {"n": 0, "mean": 0.0, "win_rate": 0.0}, "runtime_seconds": None}
        build_tables(out_dir, meta["counts"], meta["sanity"], meta["runtime_seconds"], meta, venue)
        print("DONE", file=sys.stderr, flush=True)
        return
    t_start = time.time()
    paths = sorted(argv[1:], key=lambda p: int(re.search(r"w_(\d+)\.jsonl", p).group(1)))
    rows_path = os.path.join(out_dir, "rows_v3.jsonl.gz")
    creator_hist = collections.defaultdict(list)
    wallet_hist = collections.defaultdict(list)
    seen_creators = collections.Counter()
    sanity = {"n": 0, "sum": 0.0, "win": 0}
    counts = []

    def meta_now():
        san = {"n": sanity["n"], "mean": round(sanity["sum"] / sanity["n"], 4) if sanity["n"] else None,
               "win_rate": round(sanity["win"] / sanity["n"], 4) if sanity["n"] else None,
               "expected": {"n": 2799, "mean": 0.0059, "win": 0.2369}}
        tot = {k: sum(c.get(k, 0) for c in counts) for k in ("create_records", "creates_in_range_lo_hi", "creates_valid_rows", "creates_mayhem", "creates_no_trades", "creates_no_reserves", "creates_dev_buy", "rows_C", "rows_W", "wallet_pool", "trades", "mints", "mints_broken", "broken_trade_records", "trades_dropped_broken", "w_mints_dropped_broken")}
        return {"counts": counts, "totals": tot, "sanity": san, "fixes_applied": FIXES_APPLIED,
                "runtime_seconds": round(time.time() - t_start, 1)}

    with gzip.open(rows_path, "wt", compresslevel=6) as rows_f:
        for path in paths:
            lo = int(re.search(r"w_(\d+)\.jsonl", path).group(1))
            process_window(path, lo, rows_f, creator_hist, wallet_hist, sanity, counts, seen_creators)
            json.dump(meta_now(), open(os.path.join(out_dir, "run_meta.json"), "w"), indent=1)
    meta = meta_now()
    json.dump(meta, open(os.path.join(out_dir, "run_meta.json"), "w"), indent=1)
    print(f"rows written in {meta['runtime_seconds']}s; sanity {meta['sanity']}", file=sys.stderr, flush=True)
    build_tables(out_dir, counts, meta["sanity"], meta["runtime_seconds"], meta, venue)
    print(f"DONE total {time.time() - t_start:.0f}s", file=sys.stderr, flush=True)


if __name__ == "__main__":
    main()
