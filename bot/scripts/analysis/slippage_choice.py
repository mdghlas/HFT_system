#!/usr/bin/env python3
"""Choosing `landing.buy_slippage_bps` by expected edge per SOL, net of the cost of aborted sends.

====================================================================================================
METHOD — declared in full BEFORE any outcome was computed (CLAUDE.md §7 study discipline).
Nothing below was written after seeing a number; the grid, the scenarios, the objective, the tie-set
rule and the sensitivity axes are all fixed here.
====================================================================================================

WHAT THIS DECIDES.  `landing.buy_slippage_bps` is the fail-closed engine key that sets the on-chain
token floor (`program/SPEC.md:517-535`):

      min_tokens_out = floor(t_quote x (10,000 - landing.buy_slippage_bps) / 10,000)

A buy whose realised fill falls below that floor aborts on chain with `Custom(6042)`.  The allowance
is therefore a FILL-POSITION SELECTOR: tighter refuses more bad fills and pays more abort fees;
looser admits fills whose measured edge is lower or negative.  This script prices that trade-off.

THE OBJECTIVE, derived.  Over N triggers we send on, a share P_a(A) abort and the rest fill.
Capital is committed ONLY on a fill, so the comparable denominator is SOL deployed:
    SOL deployed      = N x (1 - P_a) x S
    gross SOL earned  = N x (1 - P_a) x S x E[a_k | admitted]
    abort fees paid   = N x P_a x c_abort            (base fee + priority on the CU limit; the tip
                                                      reverts - program/SPEC_CORE.md:292, :302)
Dividing by SOL deployed, at S = 1 SOL:

      E(A) = E[a_k | admitted] - c_abort x P_a(A) / (1 - P_a(A))

i.e. the aborted attempts are paid for by the fills that do land.  The ratio P_a/(1-P_a) is exactly
`r_buy`, "included-but-unfilled buys per filled position", in the landing test's cost formula
(`docs/LANDING_TEST_CRITERION.md:119`).  So the full per-SOL edge at rung L is

      E_net(A) = E[a_k | admitted] - C_fixed(L) - c_abort(L) x r_buy(A)

with C_fixed = tip_buy + P_buy + base + m_sell x (tip_sell + P_sell + base), the part that does not
move with A.  Decomposition check against `LANDING_TEST_CRITERION.md:154`: L0 with m_sell = 2
(`PROV_SELL_RETRY_MAX_ATTEMPTS = 2`, :17) gives C_fixed = 0.002225 and c_abort = 0.000205, summing
at r = 1 to 0.00243 = the doc's L0 figure.  Asserted in code.

EDGE VALUES a_k — imported, not invented (`LANDING_TEST_CRITERION.md:55`, hold5 at 1 SOL with the
study's own cost STUDY added back): a1 = +0.13373, a2 = +0.08013, a_L = -0.00501, with SEs from the
arms at :13 (0.004744 / 0.004339 / 0.003284).  The mapping is the pre-registered one at :51-53:
k buyers ahead of our fill (excluding the trigger and its frozen side-wallet set) ->
    k = 0 -> a1     k = 1 -> a2     k >= 2 -> a_L.
That mapping lines up index-for-index with the impact stage's j: a fill with j further buyers ahead
is the study's arm s1p(j+1).

THE SHORTFALL THE GUARD ACTUALLY TESTS — a correction to the impact stage, declared here.
`program/SPEC.md:517-529` builds `t_quote` on reserves R_bot = last processed reserves plus the
TRIGGER'S OWN buy, with the trigger's side wallets deliberately NOT projected (they are invisible
pre-confirmation).  In the study's row file that is `positions["0"]` = `e[VS], e[VT]`
(`study_v3.py:649-687`, the `key == "0"` branch; `fill_at:306-312`).  The impact stage instead
quoted against R1 = the reserves AFTER the last affiliated buy, which is the fill reserves of arm
s1p1, not the bot's quote.  Both are computed here:
    sf_R1(j)  = 10,000 x (1 - t_fill(R_j) / t_quote(R1))       <- the impact stage's number
    sf_bot(j) = 10,000 x (1 - t_fill(R_j) / t_quote(R_bot))    <- what Custom(6042) compares
sf_bot(0) > 0 whenever the trigger has side wallets: that is the side-wallet displacement, a cost
the live guard sees and the impact stage did not measure.  sf_bot is the PRIMARY here because it is
the quantity the deployed key is compared against; sf_R1 is reported beside it for continuity.

OUR OWN FILL POSITION IS UNKNOWN, AND IS NOT ASSUMED.  The archive records how many same-coin buyers
landed behind the trigger's side-wallet run (`n_further`) - the pool that CAN get ahead of us.  It
does not record how many would get ahead of US, which only the landing test settles.  So the race is
carried as an explicit parameter: a draw r in {0, 1, 2+} with probabilities (g, h, 1-g-h) meaning
"nobody beats us" / "exactly one does" / "we are last", capped by what is actually there:
    k = min(r, n_further),  with r = 2+ read as k = n_further.
Four scenarios are declared now, and a full sweep over g is reported as sensitivity:
    WORST          (0, 0, 1)                - we are always last of the slot's buyers of that coin
    AT_MOST_ONE    (0, 1, 0)                - at most one buyer beats us
    TARGET_LIKE    (0.865, 0.113, 0.022)    - the reversed target's measured mix (decision 55,
                                              LANDING_TEST_CRITERION.md:83)
    EVEN           (1/3, 1/3, 1/3)          - an uninformed prior
The mixture is applied as weights at the row level, which is the exact expectation over an
independent race draw - no sampling.

GRID: 1, 25, 50, 100, 150, 200, 250, 300, 400, 500, 650, 750, 900, 1000, 1150, 1250, 1500, 2000,
3000 bps, plus "no guard" (admit everything).  A = 1 bps is the tightest meaningful setting: it
admits only fills whose shortfall is 0, i.e. position 1 exactly.

POPULATION AND SPLIT: identical to the impact stage by construction - `pass1` and the gate learner
are IMPORTED from `slippage_position.py`, not re-typed.  Consistency-gated hot lane-W triggers,
`venue == pump_curve`, the study's own median-slot split run both directions:
    FOLD A (derive)  gate learned on s > median, measured on s < median;
    FOLD B (confirm) gate learned on s < median, measured on s > median (the study's deployed
                     construction).
Every conclusion must hold in both folds or it is not reported as a conclusion.

STATISTICS.  E(A) is a ratio of two cluster means, so its CR1 SE uses the linearised residual
    z_i = (y_i - E x d_i) / mean(d),   y_i = payoff of trigger i, d_i = 1 if admitted,
clustered by coin with the study's own G/(G-1) correction (`studylib.cr1_mean`, replicated in
`slippage_position.py` and imported).  Differences between two allowances are computed PAIRED on the
same rows (w_i = z_i(A) - z_i(A*)), which is the comparison that matters and is far tighter than
differencing two marginal SEs.

TIE SET, not an argmax.  Two layers, both reported:
 (1) SAMPLING tie set: every A whose paired difference from the best is within 1 CR1 SE of that
     difference, plus the a_k reweighting term sum_k (dp_k)^2 SE(a_k)^2 - the part of the arm
     uncertainty that does NOT cancel between two allowances.
 (2) SYSTEMATIC tie set: `LANDING_TEST_CRITERION.md:117` puts a declared floor of 0.005 per SOL on
     the cell-level uncertainty of the a_k table.  Any two allowances whose E differ by less than
     that floor are indistinguishable on the evidence this project has agreed to accept, full stop.
     Reported explicitly so the recommendation cannot be read as a resolved maximum.

SENSITIVITY, declared now: (a) fill rate halved - P(fill) does not enter E(A) at all (never-included
sends cost nothing, `LANDING_TEST_CRITERION.md:125`), so the axis is reported as throughput
(SOL/hour) instead, at the shadow's 27.1 W-hot acts/h and the audit's 2.4/h; (b) priority fee 10x -
c_abort at L1 (0.0018) and at node1's p50 (0.0079, `PROGRAM_AND_BOT_DESIGN.md:348,:365-366`);
(c) live position shares differing from the archive's - the g sweep above, plus a reweighting of the
n_further distribution by +/-50% of its 3+ mass.

INPUTS (read-only): the two data-layer files via the imported passes; the a_k and cost rungs from
docs/LANDING_TEST_CRITERION.md.
OUTPUT: bot/out/analysis/slippage_choice.json, rows cache slippage_choice_rows.json, and an appended
section on bot/out/analysis/slippage_position.md.
"""
import os, sys, json, math, collections

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slippage_position as SPMOD
from slippage_position import (pass1, buy_quote_tokens, cr1_mean, log,
                               SIZE_LAMPORTS, PROTOCOL_BPS, CREATOR_BPS, HOME, OUT, MED, SP)

import gzip, re, json as _json

ROWS_CACHE = os.path.join(OUT, "slippage_choice_rows.json")

# ---- imported constants, every one cited -----------------------------------------------------
A1, A2, AL = 0.13373, 0.08013, -0.00501            # LANDING_TEST_CRITERION.md:55 (hold5, 1 SOL)
SE1, SE2, SEL = 0.004744, 0.004339, 0.003284       # LANDING_TEST_CRITERION.md:13 (hold5 arms)
SYST_FLOOR = 0.005                                 # LANDING_TEST_CRITERION.md:117
BASE = 0.000005                                    # 5,000 lamports/signature, SPEC_CORE.md:207
BAR = 0.081                                        # CLAUDE.md §1

# rung = (name, tip_buy, P_buy, tip_sell, P_sell, m_sell) ; LANDING_TEST_CRITERION.md:128-130, :17
RUNGS = {
    "L0": dict(tip_buy=0.001,  P_buy=0.0002, tip_sell=0.000005, P_sell=0.0005, m_sell=2),
    "L1": dict(tip_buy=0.0028, P_buy=0.0018, tip_sell=0.000005, P_sell=0.0005, m_sell=2),
    "L2_node1": dict(tip_buy=0.002, P_buy=0.0079, tip_sell=0.000005, P_sell=0.0005, m_sell=2),
}


def rung_costs(r):
    c_abort = r["P_buy"] + BASE
    c_fixed = r["tip_buy"] + r["P_buy"] + BASE + r["m_sell"] * (r["tip_sell"] + r["P_sell"] + BASE)
    return c_fixed, c_abort


ALLOW = [1, 25, 50, 100, 150, 200, 250, 300, 400, 500, 650, 750, 900,
         1000, 1150, 1250, 1500, 2000, 3000, 10 ** 9]

SCEN = {
    "WORST_we_are_last":  (0.0, 0.0, 1.0),
    "AT_MOST_ONE_ahead":  (0.0, 1.0, 0.0),
    "TARGET_LIKE":        (0.865, 0.113, 0.022),
    "EVEN":               (1 / 3, 1 / 3, 1 / 3),
}


# ---- pass 2, re-derived so both shortfall bases are carried -----------------------------------
HEAD = re.compile(rb'^\{"lane":"W","m":"([1-9A-HJ-NP-Za-km-z]+)","s":(\d+),.*?"lead_txi":(\d+),')
DL = os.path.join(HOME, "research/docs/study_final/results/00_data_layer")
VEC = os.path.join(DL, "rows_vec.jsonl.gz")


def pass2_both(folds):
    want = {}
    for fk, v in folds.items():
        for key, (venue, w) in v["keys"].items():
            want.setdefault(key, []).append((fk, venue))
    log(f"pass 2: looking for {len(want):,} distinct rows in rows_vec")
    per = {fk: [] for fk in folds}
    seen = parsed = bad_aff = 0
    with gzip.open(VEC, "rb") as fh:
        for line in fh:
            seen += 1
            mo = HEAD.match(line[:220])
            if mo is None:
                continue
            key = (mo.group(1).decode(), int(mo.group(2)), int(mo.group(3)))
            hits = want.get(key)
            if hits is None:
                continue
            r = _json.loads(line)
            parsed += 1
            ab = r["after_buys0"]; la = int(r["last_aff"]); n_ab = len(ab)
            if any(b[3] for b in ab[la:]):
                bad_aff += 1
                continue
            p0 = r["positions"].get("0")
            if p0 is None:
                continue
            vsb, vtb = p0["vs"], p0["vt"]                       # SPEC R_bot: no side wallets
            vs1, vt1 = (vsb, vtb) if la == 0 else (ab[la - 1][4], ab[la - 1][5])
            tq_bot = buy_quote_tokens(SIZE_LAMPORTS, vsb, vtb)
            tq_r1 = buy_quote_tokens(SIZE_LAMPORTS, vs1, vt1)
            if not tq_bot or not tq_r1:
                continue
            nf = n_ab - la
            # fill token amounts at j = 0 (= R1), j = 1, and end-of-slot
            t0 = tq_r1
            t1 = None
            if la < n_ab:
                t1 = buy_quote_tokens(SIZE_LAMPORTS, ab[la][4], ab[la][5])
            tend = None
            if n_ab > la:
                tend = buy_quote_tokens(SIZE_LAMPORTS, ab[-1][4], ab[-1][5])

            def bps(t, base):
                return None if (t is None) else 10_000.0 * (base - t) / base

            rec = {"m": key[0], "nf": nf,
                   "bot0": bps(t0, tq_bot), "bot1": bps(t1, tq_bot), "botE": bps(tend, tq_bot),
                   "r1_0": 0.0, "r1_1": bps(t1, tq_r1), "r1_E": bps(tend, tq_r1),
                   "side_n": la}
            for fk, venue in hits:
                per[fk].append((venue, rec))
            if parsed % 2000 == 0:
                log(f"  pass 2: {seen:,} lines, {parsed:,} matched")
    log(f"pass 2: {seen:,} lines, {parsed:,} matched, {bad_aff} rejected for a flagged buy past last_aff")
    return per


# ---- the objective ----------------------------------------------------------------------------
def row_terms(rec, basis):
    """Per row: for each race outcome r in {0,1,2+}, the (shortfall, a_k) it produces."""
    nf = rec["nf"]
    s0 = rec["bot0"] if basis == "bot" else rec["r1_0"]
    s1 = rec["bot1"] if basis == "bot" else rec["r1_1"]
    sE = rec["botE"] if basis == "bot" else rec["r1_E"]
    out = []
    for r in (0, 1, 2):
        k = min(r, nf) if r < 2 else nf
        if k == 0:
            out.append((s0, A1, 0))
        elif k == 1:
            out.append((s1 if s1 is not None else sE, A2, 1))
        else:
            out.append((sE, AL, 2))
    return out


def evaluate(rows, basis, weights, allowances):
    """Returns per-allowance: mean payoff per trigger sent, admitted share, E per SOL deployed,
    its CR1 SE, the admitted fill mix, and the per-row linearised residuals (for paired tests)."""
    terms = [row_terms(r, basis) for r in rows]
    coins = [r["m"] for r in rows]
    res = {}
    for A in allowances:
        y = []; d = []; mix = [0.0, 0.0, 0.0]
        for t in terms:
            yi = 0.0; di = 0.0
            for w, (sf, a, kk) in zip(weights, t):
                if w == 0.0:
                    continue
                ok = (sf is not None) and (sf < A)
                if ok:
                    yi += w * a; di += w
                    mix[kk] += w
                # abort cost is added later, it depends on the rung
            y.append(yi); d.append(di)
        n = len(rows)
        my = sum(y) / n; md = sum(d) / n
        tot = sum(mix) or 1.0
        res[A] = {"mean_payoff_per_sent": my, "admitted": md,
                  "mix": [m / tot for m in mix], "y": y, "d": d, "coins": coins, "n": n}
    return res


def cr1_from_resid(z, g):
    n = len(z)
    sums = collections.defaultdict(float)
    for zi, gi in zip(z, g):
        sums[gi] += zi
    G = len(sums)
    if G < 2:
        return None, G
    v = sum(u * u for u in sums.values()) / (n * n) * (G / (G - 1.0))
    return math.sqrt(v), G


def finish(res, A, c_abort):
    """E per SOL deployed at this allowance and rung, with its CR1 SE (ratio estimator)."""
    d = res[A]
    md = d["admitted"]
    if md <= 0:
        return None
    n = d["n"]
    y = [yi - c_abort * (1.0 - di) for yi, di in zip(d["y"], d["d"])]
    my = sum(y) / n
    E = my / md
    z = [(yi - E * di) / md for yi, di in zip(y, d["d"])]
    se, G = cr1_from_resid(z, d["coins"])
    return {"E": E, "se": se, "coins": G, "admitted": md, "mix": d["mix"], "resid": z,
            "per_sent": my}


def syst_reweight_se(mixA, mixB):
    """The part of the a_k uncertainty that does NOT cancel between two allowances."""
    dp = [a - b for a, b in zip(mixA, mixB)]
    return math.sqrt((dp[0] * SE1) ** 2 + (dp[1] * SE2) ** 2 + (dp[2] * SEL) ** 2)


def main():
    os.makedirs(OUT, exist_ok=True)
    if os.path.exists(ROWS_CACHE):
        log("using cached rows")
        per = json.load(open(ROWS_CACHE))
        folds_meta = per.pop("_meta")
    else:
        folds = pass1()
        per_raw = pass2_both(folds)
        per = {fk: [r for venue, r in v if venue == "pump_curve"] for fk, v in per_raw.items()}
        folds_meta = {fk: {"gate_half": v["gate_half"], "measure_half": v["measure_half"],
                           "n_pump_curve": v["n_pump_curve"]} for fk, v in folds.items()}
        json.dump({**per, "_meta": folds_meta}, open(ROWS_CACHE, "w"))
        log(f"wrote {ROWS_CACHE}")

    out = {"method": "see slippage_choice.py docstring",
           "a_k": {"a1": A1, "a2": A2, "aL": AL, "se": [SE1, SE2, SEL],
                   "source": "docs/LANDING_TEST_CRITERION.md:55, :13"},
           "rungs": {}, "folds": {}, "median_slot": MED}
    for rn, r in RUNGS.items():
        cf, ca = rung_costs(r)
        out["rungs"][rn] = {"C_fixed": cf, "c_abort": ca, "C_at_r1": cf + ca, **r}
    assert abs(out["rungs"]["L0"]["C_at_r1"] - 0.00243) < 1e-9, out["rungs"]["L0"]

    for fk in ("A_derive", "B_confirm"):
        rows = per[fk]
        fo = {"meta": folds_meta[fk], "n_rows": len(rows),
              "coins": len({r["m"] for r in rows}),
              "side_wallet_displacement_bps": {}, "basis": {}}
        # the side-wallet term: what the impact stage did not measure
        sw = sorted(r["bot0"] for r in rows if r["bot0"] is not None)
        mm, se, n, G = cr1_mean([r["bot0"] for r in rows if r["bot0"] is not None],
                                [r["m"] for r in rows if r["bot0"] is not None])
        def q(v, p):
            k = (len(v) - 1) * p / 100.0
            lo, hi = int(math.floor(k)), int(math.ceil(k))
            return v[lo] if lo == hi else v[lo] + (v[hi] - v[lo]) * (k - lo)
        fo["side_wallet_displacement_bps"] = {
            "mean": mm, "se": se, "n": n, "coins": G,
            "share_zero": sum(1 for x in sw if x <= 0.0) / len(sw),
            **{f"p{p}": q(sw, p) for p in (10, 25, 50, 75, 90, 99)}}

        for basis in ("bot", "r1"):
            bo = {}
            for sn, w in SCEN.items():
                res = evaluate(rows, basis, w, ALLOW)
                rows_out = {}
                for rn in RUNGS:
                    cf, ca = rung_costs(RUNGS[rn])
                    tab = {}
                    for A in ALLOW:
                        f = finish(res, A, ca)
                        if f is None:
                            continue
                        tab[str(A)] = {"E_gross": f["E"], "se": f["se"],
                                       "E_net": f["E"] - cf,
                                       "admitted": f["admitted"], "mix": f["mix"],
                                       "r_buy": (1 - f["admitted"]) / f["admitted"] if f["admitted"] > 0 else None,
                                       "abort_cost_per_sol": ca * (1 - f["admitted"]) / f["admitted"] if f["admitted"] > 0 else None,
                                       "per_sent_net": f["per_sent"] - cf * f["admitted"],
                                       "coins": f["coins"]}
                    # tie set against the best E_net, paired
                    best = max(tab, key=lambda k: tab[k]["E_net"])
                    fb = finish(res, int(best), rung_costs(RUNGS[rn])[1])
                    for A in tab:
                        fa = finish(res, int(A), rung_costs(RUNGS[rn])[1])
                        w_i = [a - b for a, b in zip(fa["resid"], fb["resid"])]
                        sed, _ = cr1_from_resid(w_i, rows_out.get("coins") or [r["m"] for r in rows])
                        ssy = syst_reweight_se(fa["mix"], fb["mix"])
                        diff = tab[A]["E_net"] - tab[best]["E_net"]
                        setot = math.sqrt((sed or 0) ** 2 + ssy ** 2)
                        tab[A].update({"diff_vs_best": diff, "se_diff": setot,
                                       "in_tie_set_sampling": bool(abs(diff) <= (setot or 0)),
                                       "in_tie_set_systematic": bool(abs(diff) <= SYST_FLOOR)})
                    bo.setdefault(sn, {})[rn] = {"best": best, "table": tab}
            fo["basis"][basis] = bo
        out["folds"][fk] = fo

    # g-sweep sensitivity on the confirming fold, bot basis, L0
    rows = per["B_confirm"]
    cf, ca = rung_costs(RUNGS["L0"])
    sweep = {}
    for g in (0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.865, 0.9, 1.0):
        h = min(0.113 / 0.135 * (1 - g), 1 - g) if g < 1 else 0.0
        w = (g, h, max(0.0, 1 - g - h))
        res = evaluate(rows, "bot", w, ALLOW)
        t = {}
        for A in ALLOW:
            f = finish(res, A, ca)
            if f:
                t[str(A)] = {"E_net": f["E"] - cf, "admitted": f["admitted"], "se": f["se"]}
        sweep[f"{g:.3f}"] = {"weights": w, "best": max(t, key=lambda k: t[k]["E_net"]), "table": t}
    out["g_sweep_B_confirm_bot_L0"] = sweep

    # n_further reweighting sensitivity: +/-50% of the 3+ mass moved to/from the 0 bucket
    rw = {}
    for name, shift in (("archive", 0.0), ("crowd_plus50", +0.5), ("crowd_minus50", -0.5)):
        wts = []
        for r in rows:
            b = min(r["nf"], 3)
            if b == 3:
                wts.append(1.0 + shift)
            elif b == 0:
                wts.append(max(0.0, 1.0 - shift * 1.5))
            else:
                wts.append(1.0)
        # weighted evaluation via row duplication weights inside evaluate is not supported;
        # done by direct weighted means here for E_net only, scenario WORST and TARGET_LIKE
        for sn in ("WORST_we_are_last", "TARGET_LIKE"):
            res = evaluate(rows, "bot", SCEN[sn], ALLOW)
            t = {}
            for A in ALLOW:
                d = res[A]
                sy = sum(w * (yi - ca * (1 - di)) for w, yi, di in zip(wts, d["y"], d["d"]))
                sd = sum(w * di for w, di in zip(wts, d["d"]))
                if sd > 0:
                    t[str(A)] = {"E_net": sy / sd - cf, "admitted": sd / sum(wts)}
            rw.setdefault(name, {})[sn] = {"best": max(t, key=lambda k: t[k]["E_net"]), "table": t}
    out["n_further_reweight_B_confirm_bot_L0"] = rw

    json.dump(out, open(os.path.join(OUT, "slippage_choice.json"), "w"), indent=1)
    log("wrote slippage_choice.json")


if __name__ == "__main__":
    main()
