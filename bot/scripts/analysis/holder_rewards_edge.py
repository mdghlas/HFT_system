#!/usr/bin/env python3
"""Do holder-reward pump.fun coins carry the same edge as ordinary ones?

The five-day study dropped every holder-reward row (build_rows.py:91, in_scope requires hr is False).
PRE_REGISTRATION.md 4.2 gives the reason as a *recorder* bug (the launch was mis-attributed, so the
row's creator was a per-coin stand-in and the dev buy read as absent), NOT economics. The recorder was
fixed 2026-09-12 18:39:47 UTC (rows schema v5, which carries is_holder_reward and creator_raw), so
post-fix holder-reward rows are admissible evidence and have simply never been looked at.

This script reuses the study's own machinery and adds nothing:
  * rows come from results/00_data_layer/rows_slim.tsv.gz, the study's single streaming pass over
    study_archive/rows/triggers_*.jsonl.gz (build_rows.py). That file already carries EVERY row,
    in-scope or not, with its hr label, its label source, its schema era and the recorder's own
    simulated exits. Nothing under study_archive/ or research/ is written.
  * the exits are the recorder's sims at fill position 1, the engine's fill: s1p1_flip / s1p1_hold5
    at 1 SOL and s3p1_flip / s3p1_hold5 at 3 SOL. Same pricing as the study (studylib.Position:
    constant product, FEE 1.25% each side, TIP_BUY 0.0011 + TIP_SELL 0.001 + 2 x BASE).
  * the SE is studylib.cr1_mean's CR1 clustered on the coin, computed here from per-coin
    (sum, count) accumulators so the pass stays inside the memory guard.

Reads one file, writes one file: bot/out/analysis/holder_rewards_edge.md.
"""
import gzip, json, os, sys, math, collections, resource

RES = "/home/mdghlas/HFT_system/research/docs/study_final/results"
ROWS = os.path.join(RES, "00_data_layer", "rows_slim.tsv.gz")
OUT = "/home/mdghlas/HFT_system/bot/out/analysis/holder_rewards_edge.md"
OUT_JSON = "/home/mdghlas/HFT_system/bot/out/analysis/holder_rewards_edge.json"

SP = json.load(open(os.path.join(RES, "00_data_layer", "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]
WTO = SP["window"]["to_slot"]
MED = SP["median_slot_in_scope"]           # 447073190, the study's own split point
HR_FIX = SP["hr_quarantine_window"]["to"]["slot"]   # 446499938, the recorder fix
ZERO = "11111111111111111111111111111111"

FEE = 0.0125
STUDY_TIPS = 0.00211        # TIP_BUY 0.0011 + TIP_SELL 0.001 + 2 x BASE 0.000005; == scenario A
ENG = json.load(open(os.path.join(RES, "FINAL_MATH_ENGINE.json")))
SCEN = ENG["session3_exploratory"]["landing_cost_scenarios"]["scenarios_sol_per_position"]
BAR = ENG["bar"]["target_net_per_sol"]      # +0.081

# ---------------------------------------------------------------------------------------------
# PRE-REGISTRATION. Written before any outcome on holder-reward rows was computed; this text is a
# literal in the script, emitted to the report ahead of every number, and nothing below it was run
# until it was fixed.
# ---------------------------------------------------------------------------------------------
DECLARATION = f"""
## 0. Declared before looking (pre-registration)

Nothing in this section was chosen after seeing an outcome. It is a string literal at the top of
`bot/scripts/analysis/holder_rewards_edge.py`; the script computes nothing before it is written.

**Question.** Holder-reward pump.fun coins were dropped from the whole five-day study. The stated
reason (`research/docs/study_final/PRE_REGISTRATION.md` 4.2) is a recorder bug, not economics. The
recorder was fixed on 2026-09-12 18:39:47 UTC (slot {HR_FIX:,}). Do post-fix holder-reward rows
carry the same edge as ordinary rows, better, or worse?

**Population (admissible rows).** A row is admissible when ALL of:
1. `venue == "pump_curve"` and `sol is True` — the confirmatory venue only, never pooled with
   LaunchLab or custom-quote (PRE_REGISTRATION 4.1);
2. `creator != {ZERO}` — the zero key means a holder coin first seen
   through a trade, i.e. launched before the fix or dropped from memory; 4.2 excludes it;
3. `era == "v5"` — the schema that carries `is_holder_reward` and `creator_raw`;
4. `s >= {HR_FIX:,}` — strictly after the recorder fix; this also excludes the whole
   19,215-row pre-fix quarantine window by construction;
5. `hrsrc == "row"` — the holder-reward flag came from the row's own v5 record, not from a
   later chain label or a date rule. A chain-labelled coin is one no row of ours saw launch, which
   is exactly the mis-attribution 4.2 excludes;
6. slot inside the study window [{WFROM:,}, {WTO:,}] and not exactly the median slot;
7. the arm's simulated exit is present (non-empty). Coverage is reported per cell.

**Arms.** The engine's own acting exits at the engine's own fill (position 1 — behind the tracked
wallet and its side wallets), taken from the recorder's sims, not re-derived:
- lane W: `flip` (sell at the end of the next slot) — `s1p1_flip` at 1 SOL, `s3p1_flip` at 3 SOL;
- lane C: `hold5` (sell 5 slots later) — `s1p1_hold5` at 1 SOL, `s3p1_hold5` at 3 SOL.
No other exit, no other fill position, no other size is examined. The search is not widened
afterwards whatever the result.

**Split.** Derive = slots below the study's own median in scope ({MED:,}); confirm = slots above it.
The split point is inherited from `00_data_layer/scope_and_split.json`, not chosen here, and is the
same for both arms and both flags.

**Comparison.** The SAME arms on the non-holder-reward rows passing conditions 1-7 with `hr == 0`
— the same venue, the same schema era, the same post-fix slot range, the same split. The only
thing that differs between the two groups is the flag, so a difference is the flag and not the
period.

**Statistics.** Mean, and the CR1 standard error clustered on the coin (mint), exactly
`studylib.cr1_mean`. The holder-reward group and the baseline are different rows, so the SE of
their difference is `sqrt(se_hr^2 + se_base^2)`. n, the number of coin clusters and the win rate
(share of rows above zero) accompany every figure. Tie sets, not argmaxes: a difference inside
2 clustered SEs is reported as not separated.

**Costs.** The recorder's sim value is already net of the 1.25% pump fee each side and of the
study's constant tips (0.0011 buy + 0.001 sell + 2 x 0.000005 base = {STUDY_TIPS} SOL per position),
so it IS landing-cost scenario A. Reported per SOL:
- `gross` = (1 + after_pump_fees) x (1+{FEE}) / (1-{FEE}) - 1;
- `after fees` = sim + {STUDY_TIPS}/size, i.e. net of the pump fee, before any landing cost;
- A = {SCEN["A study minimum (his constant tips, one buy + one sell)"]} SOL/position;
- B = {SCEN["B his typical buy (medians) + one sell"]} SOL/position;
- C = {SCEN["C his AVERAGE all-in (priority fee + tip + failed copies) + one sell"]} SOL/position.
These reproduce `FINAL_MATH_ENGINE.json` `session3_exploratory` exactly (checked against its own
rows: gated wallets all buys, 1 SOL, gross 0.08129 / after fees 0.05459 / A 0.05248 / C -0.06789).

**Decision thresholds.** Adopt holder-reward coins into the live universe only if ALL THREE hold
in the CONFIRM half:
1. the holder-reward mean is positive;
2. it is separated from the non-holder-reward baseline by at least 2 clustered SEs of the
   difference (a baseline that is *higher* by 2 SEs is a positive refusal: keep the exclusion);
3. it still clears the target's bar of +{BAR} net per SOL at scenario B.
If (1) and (3) hold but (2) does not, the honest reading is "holder-reward coins behave like
ordinary ones" — which is itself a reason to admit them, but as breadth, not as a new edge; that
case is reported as such and not dressed up as a win. A cell with fewer than 30 rows, or fewer
than 30 coins, in the confirm half is provisional and decides nothing.

**Lane split.** The count of admissible rows that are lane W versus lane C is reported, because
today's refusal bites lane C (creator launches) and lane W (wallet copies) differently, and the
split decides how much repairing the exclusion is even worth.
"""

CAVEATS = """
## 6. What this does and does not establish

**Written after the numbers; the thresholds above were not.**

1. **The exclusion is the study's, not the scorer's.** `build_rows.py:91` drops holder-reward rows
   from the analysis. The live scorer has no holder-reward refusal at all: since schema v5
   (`scorer/src/recorder.rs:1054-1094`) it records the launcher correctly on holder-reward coins and
   scores them like any other. So "the refusal is lane C only" is not the case — the study's
   exclusion hits lane W and lane C alike, and 95.4% of the admissible holder-reward rows are lane W (171,979 of 180,236).
   What the recorder still cannot repair is a holder-reward coin whose `create` it never saw: its
   `creator` is the zero key, the launcher's sells count as outside flow, and lane C's creator
   features are blank. That is 17,420 of the holder-reward rows here and they stay excluded.

2. **Pricing validity.** The sims apply a flat 1.25% pump fee each side. On a holder-reward coin the
   creator fee is *redirected* to holders rather than added: `holder_rewards_bps` is 30 and
   `holder_rewards` equals `creator_fee` (`scorer/src/decode.rs:228-238`), so the total taken from
   the trade is unchanged and the study's fee constant is as right on these coins as on ordinary
   ones. [open] This is read from the decoder's documentation of the TradeEvent tail, not measured
   here against the coins' own fee fields.

3. **The sim never credits the holder reward itself.** Holding a holder-reward coin earns a share of
   the creator fee. Both arms sell within 1-5 slots, so the amount is negligible, but the figures
   above are conservative by that amount, not optimistic.

4. **studylib's `sell_sol` caveat carries over unchanged.** It prices every sale on the *virtual*
   constant product with our own position in the pool; it does not model real-reserve exhaustion,
   graduation to PumpSwap mid-position, or any fee the curve takes beyond the flat 1.25%. Holder-
   reward coins are not treated differently by it, which is the point: any bias it carries is common
   to both groups and cancels in the difference, though not in the levels.

5. **These are ungated universes.** Both groups are every admissible trigger, not the
   consistency-gated hot subset that the engine actually acts on (+0.055 in `FINAL_MATH_ENGINE`).
   The right comparison for "should the engine trade these coins" is the one made here — same
   selection, flag on versus flag off. Whether the consistency gate lifts holder-reward wallets the
   way it lifts ordinary ones is a separate question this run does not answer. [open]

6. **Simulated fills, not landed ones.** Position 1 is the recorder's model of the engine's fill
   inside the trigger's slot. Nothing here changes the fact that the whole engine is still
   conditional on the same-slot landing test (C2 criterion 3).
"""


# ---------------------------------------------------------------------------------------------
# computation
# ---------------------------------------------------------------------------------------------
SIZES = {"1": {"W": "s1p1_flip", "C": "s1p1_hold5"},
         "3": {"W": "s3p1_flip", "C": "s3p1_hold5"}}


def rss_mb():
    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss // 1024


def cr1_from_acc(acc, total_n, total_sum):
    """CR1 clustered SE from per-cluster (sum, count). Identical algebra to studylib.cr1_mean:
    sums[g] = sum_{i in g} (x_i - m) = S_g - m * n_g."""
    n = total_n
    if n == 0:
        return None, None, 0, 0
    m = total_sum / n
    G = len(acc)
    if G < 2 or n < 2:
        return m, None, n, G
    v = 0.0
    for S, ng, _w in acc.values():
        u = S - m * ng
        v += u * u
    v = v / (n * n) * (G / (G - 1.0))
    return m, math.sqrt(v), n, G


def main():
    with gzip.open(ROWS, "rt") as fh:
        header = fh.readline().rstrip("\n").split("\t")
        ix = {c: i for i, c in enumerate(header)}
        need = ["lane", "s", "m", "creator", "venue", "sol", "hr", "era", "hrsrc", "hrwin", "in_scope"] + \
               [SIZES[z][ln] for z in SIZES for ln in SIZES[z]]
        for c in need:
            if c not in ix:
                sys.exit(f"missing column {c}")
        I_LANE, I_S, I_M, I_CR = ix["lane"], ix["s"], ix["m"], ix["creator"]
        I_VEN, I_SOL, I_HR, I_ERA, I_SRC = ix["venue"], ix["sol"], ix["hr"], ix["era"], ix["hrsrc"]
        COLS = {(z, ln): ix[SIZES[z][ln]] for z in SIZES for ln in SIZES[z]}

        # cells[(hr, lane, half)] -> {mint: [sum1, n1, w1, sum3, n3, w3]}
        cells = collections.defaultdict(dict)
        counts = collections.Counter()
        nread = 0
        for line in fh:
            nread += 1
            f = line.rstrip("\n").split("\t")
            if f[I_VEN] != "pump_curve" or f[I_SOL] != "1":
                continue
            counts["pump_sol_rows_all"] += 1
            hr = f[I_HR]
            if hr == "1":
                counts["pump_sol_hr1_all"] += 1
            s = int(f[I_S])
            if f[I_CR] == ZERO:
                counts["drop_zero_creator" + ("_hr" if hr == "1" else "")] += 1
                continue
            if not (WFROM <= s <= WTO) or s == MED:
                counts["drop_outside_window" + ("_hr" if hr == "1" else "")] += 1
                continue
            if f[I_ERA] != "v5":
                counts["drop_not_v5" + ("_hr" if hr == "1" else "")] += 1
                continue
            if s < HR_FIX:
                counts["drop_pre_fix" + ("_hr" if hr == "1" else "")] += 1
                continue
            if f[I_SRC] != "row":
                counts["drop_label_not_from_row" + ("_hr" if hr == "1" else "")] += 1
                continue
            if hr not in ("0", "1"):
                counts["drop_no_flag"] += 1
                continue
            lane = f[I_LANE]
            if lane not in ("W", "C"):
                continue
            half = "derive" if s < MED else "confirm"
            counts[f"admissible|hr={hr}|{lane}"] += 1
            counts[f"admissible|hr={hr}|{lane}|{half}"] += 1
            d = cells[(hr, lane, half)]
            mint = f[I_M]
            a = d.get(mint)
            if a is None:
                a = d[mint] = [0.0, 0, 0, 0.0, 0, 0]
            for k, z in ((0, "1"), (3, "3")):
                v = f[COLS[(z, lane)]]
                if v == "":
                    counts[f"missing_sim|hr={hr}|{lane}|{z}SOL"] += 1
                    continue
                x = float(v)
                a[k] += x
                a[k + 1] += 1
                if x > 0:
                    a[k + 2] += 1
            if (nread & 0x3FFFF) == 0:
                sys.stderr.write(f"{nread:,} rows  rss {rss_mb()} MB\n")
                sys.stderr.flush()
                if rss_mb() > 700:
                    sys.exit("ABORT: memory")

    # aggregate
    res = {}
    for (hr, lane, half), d in cells.items():
        for k, z in ((0, "1"), (3, "3")):
            acc = {}
            tn = 0
            ts = 0.0
            tw = 0
            for mint, a in d.items():
                if a[k + 1] == 0:
                    continue
                acc[mint] = (a[k], a[k + 1], a[k + 2])
                tn += a[k + 1]
                ts += a[k]
                tw += a[k + 2]
            m, se, n, G = cr1_from_acc(acc, tn, ts)
            res[f"{'hr' if hr == '1' else 'base'}|{lane}|{half}|{z}"] = {
                "mean_A": m, "se": se, "n": n, "coins": G,
                "win": (tw / tn) if tn else None}
    return res, counts


def costed(mean_a, size):
    """mean_a is the sim value == scenario A per SOL. Returns the study's own four columns."""
    if mean_a is None:
        return {}
    after = mean_a + STUDY_TIPS / float(size)
    gross = (1 + after) * (1 + FEE) / (1 - FEE) - 1
    out = {"gross": gross, "after_pump_fees": after}
    for key, cost in SCEN.items():
        out[key[0]] = after - cost / float(size)
    return out


def fmt(m, se, nd=4):
    if m is None:
        return "n/a"
    if se is None:
        return f"{m:+.{nd}f} +- n/a"
    return f"{m:+.{nd}f} +- {se:.{nd}f}"


if __name__ == "__main__":
    res, counts = main()
    L = ["# Holder-reward pump.fun coins: do they carry the same edge?",
         "",
         "Script: `bot/scripts/analysis/holder_rewards_edge.py`. Input: the study's own",
         "`research/docs/study_final/results/00_data_layer/rows_slim.tsv.gz` (build_rows.py's single",
         "streaming pass over `study_archive/rows/triggers_*.jsonl.gz`, which keeps every row, in scope",
         "or not). Read-only: nothing under `study_archive/` or `research/` was written.",
         DECLARATION,
         "",
         "## 1. How much data the exclusion costs",
         "",
         "| | rows |",
         "|---|---|"]
    for k in ["pump_sol_rows_all", "pump_sol_hr1_all"]:
        L.append(f"| {k} | {counts[k]:,} |")
    for k in sorted(counts):
        if k.startswith("drop_") or k.startswith("admissible|") or k.startswith("missing_sim|"):
            L.append(f"| {k} | {counts[k]:,} |")
    L += ["", "## 2. Edge per SOL, per lane, per half, at scenario A (the study's own sim value)", "",
          "| flag | lane | half | size | edge/SOL +- coin-clustered SE | win | n | coins |",
          "|---|---|---|---|---|---|---|---|"]
    order = [(g, ln, h, z) for g in ("hr", "base") for ln in ("W", "C")
             for h in ("derive", "confirm") for z in ("1", "3")]
    for g, ln, h, z in order:
        o = res.get(f"{g}|{ln}|{h}|{z}")
        if not o or not o["n"]:
            L.append(f"| {g} | {ln} | {h} | {z} SOL | no rows | | 0 | 0 |")
            continue
        L.append(f"| {g} | {ln} | {h} | {z} SOL | {fmt(o['mean_A'], o['se'])} | {o['win']:.2f} | "
                 f"{o['n']:,} | {o['coins']:,} |")
    L += ["", "## 3. The same figures gross and net of landing costs", "",
          "| flag | lane | half | size | gross | after pump fees | A | B | C |",
          "|---|---|---|---|---|---|---|---|---|"]
    for g, ln, h, z in order:
        o = res.get(f"{g}|{ln}|{h}|{z}")
        if not o or not o["n"]:
            continue
        c = costed(o["mean_A"], z)
        L.append(f"| {g} | {ln} | {h} | {z} SOL | {c['gross']:+.4f} | {c['after_pump_fees']:+.4f} | "
                 f"{c['A']:+.4f} | {c['B']:+.4f} | {c['C']:+.4f} |")
    L += ["", "## 4. Holder-reward minus baseline, and the declared decision", "",
          "| lane | half | size | hr | baseline | difference | SE of diff | separated at 2 SE? | hr at B | clears +0.081 at B? |",
          "|---|---|---|---|---|---|---|---|---|---|"]
    decision = {}
    for ln in ("W", "C"):
        for h in ("derive", "confirm"):
            for z in ("1", "3"):
                a = res.get(f"hr|{ln}|{h}|{z}")
                b = res.get(f"base|{ln}|{h}|{z}")
                if not a or not b or not a["n"] or not b["n"] or a["se"] is None or b["se"] is None:
                    continue
                diff = a["mean_A"] - b["mean_A"]
                sed = math.sqrt(a["se"] ** 2 + b["se"] ** 2)
                sep = abs(diff) >= 2 * sed
                hb = costed(a["mean_A"], z)["B"]
                L.append(f"| {ln} | {h} | {z} SOL | {a['mean_A']:+.4f} | {b['mean_A']:+.4f} | "
                         f"{diff:+.4f} | {sed:.4f} | {'yes' if sep else 'NO (tied)'} | {hb:+.4f} | "
                         f"{'yes' if hb >= BAR else 'no'} |")
                decision[f"{ln}|{h}|{z}"] = {
                    "hr_mean_A": a["mean_A"], "hr_se": a["se"], "hr_n": a["n"], "hr_coins": a["coins"],
                    "base_mean_A": b["mean_A"], "base_se": b["se"], "base_n": b["n"], "base_coins": b["coins"],
                    "diff": diff, "se_diff": sed, "separated_2se": sep,
                    "hr_at_B": hb, "clears_bar_at_B": hb >= BAR,
                    "hr_positive": a["mean_A"] > 0,
                    "provisional": a["n"] < 30 or a["coins"] < 30}
    # ---- verdict, applied mechanically to the three declared thresholds ----
    L += ["", "## 5. Verdict against the declared thresholds", ""]
    for ln in ("W", "C"):
        for z in ("1", "3"):
            d = decision.get(f"{ln}|confirm|{z}")
            if not d:
                continue
            c1 = d["hr_positive"]
            c2 = d["separated_2se"] and d["diff"] > 0
            c3 = d["clears_bar_at_B"]
            dd = decision.get(f"{ln}|derive|{z}")
            repl = (dd is not None and dd["separated_2se"] and dd["diff"] > 0) == c2
            L.append(f"- **lane {ln}, {z} SOL** — (1) confirm-half mean positive: "
                     f"{'PASS' if c1 else 'FAIL'} ({d['hr_mean_A']:+.4f}); "
                     f"(2) beats the same-window non-holder-reward baseline by >= 2 clustered SE: "
                     f"{'PASS' if c2 else 'FAIL'} ({d['diff']:+.4f} +- {d['se_diff']:.4f}); "
                     f"(3) clears +{BAR} at scenario B: {'PASS' if c3 else 'FAIL'} ({d['hr_at_B']:+.4f}). "
                     f"Adopt as a new edge: **{'YES' if (c1 and c2 and c3) else 'NO'}**. "
                     f"Derive half agrees with (2): {'yes' if repl else 'NO — the sign of the difference does not survive the split'}.")
    L += ["", CAVEATS]
    json.dump({"declaration": DECLARATION, "counts": dict(counts), "cells": res,
               "decision": decision, "bar": BAR, "scenarios": SCEN},
              open(OUT_JSON, "w"), indent=1)
    open(OUT, "w").write("\n".join(L) + "\n")
    print("\n".join(L[-40:]))
    print("\nwrote", OUT, OUT_JSON, "peak rss", rss_mb(), "MB")
