#!/usr/bin/env python3
"""Renders the decision from slippage_choice.json and appends it to slippage_position.md.

Adds two derived quantities, both declared before they were computed (the method is in
slippage_choice.py; this file only reads its output):

 1. THE ABORT-COST CROSSOVER.  E(A) = m(A) - c_abort x r_buy(A) where m(A) = E[a_k | admitted] and
    r_buy(A) = (1 - admitted)/admitted.  Both m and r are properties of the data, not of the rung,
    so the allowance that maximises E is a function of c_abort alone:
        c*(A, A') = (m(A) - m(A')) / (r(A) - r(A'))
    is the abort cost at which A and A' tie.  The argmax as a function of c_abort is reported, which
    answers "what if the priority fee is 10x" exactly rather than at three sampled rungs.
 2. THROUGHPUT.  E per SOL is the stated objective, but a tighter allowance deploys on fewer
    triggers.  Net SOL per hour = per-sent net edge x acts/h x size, at the running shadow's
    27.1 W-hot acts/h (n = 12, Poisson 95% CI 14-47) and the audit's 2.4/h
    (docs/LANDING_TEST_CRITERION.md:21).  Reported beside the per-SOL table, never in place of it.
"""
import json, os, math

HOME = "/home/mdghlas/HFT_system"
OUT = os.path.join(HOME, "bot/out/analysis")
d = json.load(open(os.path.join(OUT, "slippage_choice.json")))
INF = 10 ** 9
A1, A2, AL = d["a_k"]["a1"], d["a_k"]["a2"], d["a_k"]["aL"]
SYST = 0.005
ACTS = {"shadow 27.1/h": 27.1, "audit 2.4/h": 2.4}


def lab(k):
    return "none" if int(k) >= INF else f"{int(k):,}"


def m_of(row, c):
    return row["E_gross"] + c * row["r_buy"]


def crossover_curve(tab, c_grid):
    """argmax over the grid as a function of c_abort."""
    out = []
    c0 = d["rungs"]["L0"]["c_abort"]
    ms = {k: m_of(v, c0) for k, v in tab.items()}
    rs = {k: v["r_buy"] for k, v in tab.items()}
    for c in c_grid:
        best = max(tab, key=lambda k: ms[k] - c * rs[k])
        out.append((c, best, ms[best] - c * rs[best]))
    return out


W = []
A = W.append
A("")
A("---")
A("")
A("# Choosing the allowance: expected edge per SOL, net of what the aborts cost")
A("")
A("Method: `bot/scripts/analysis/slippage_choice.py` (declared in its docstring before any outcome")
A("was computed). Results: `bot/out/analysis/slippage_choice.json`. This section decides")
A("`landing.buy_slippage_bps`; the sections above priced the fill positions it selects between.")
A("")
A("## The objective, derived")
A("")
A("Over N triggers we act on, a share `P_a(A)` abort at the token floor and the rest fill. Capital is")
A("committed **only on a fill**, so the comparable denominator is SOL deployed:")
A("")
A("```")
A("  SOL deployed     = N (1 - P_a) S")
A("  gross SOL earned = N (1 - P_a) S  E[a_k | admitted]")
A("  abort fees paid  = N  P_a  c_abort        (base + priority on the CU limit; the tip reverts)")
A("")
A("  E(A) = E[a_k | admitted] - c_abort x P_a(A)/(1 - P_a(A))")
A("```")
A("")
A("`P_a/(1-P_a)` is exactly `r_buy`, \"included-but-unfilled buys per filled position\", in the landing")
A("test's cost formula (`docs/LANDING_TEST_CRITERION.md:119`). The aborted attempts are paid for by")
A("the fills that land. Net of the rung's fixed cost:")
A("")
A("```")
A("  E_net(A) = E[a_k | admitted] - C_fixed(rung) - c_abort(rung) x r_buy(A)")
A("```")
A("")
A("Cost decomposition, checked against `LANDING_TEST_CRITERION.md:154` (asserted in code):")
A("")
A("| rung | tip_buy | P_buy | c_abort = P_buy + base | C_fixed | C at r = 1 | doc |")
A("|---|---|---|---|---|---|---|")
for rn in ("L0", "L1", "L2_node1"):
    r = d["rungs"][rn]
    doc = {"L0": "0.00243", "L1": "0.00643", "L2_node1": "0.01883"}[rn]
    A(f"| {rn} | {r['tip_buy']:.4f} | {r['P_buy']:.4f} | **{r['c_abort']:.6f}** | {r['C_fixed']:.6f} | "
      f"{r['C_at_r1']:.5f} | {doc} |")
A("")
A("(L0 reproduces the doc's 0.00243 exactly at `m_sell = 2`, `PROV_SELL_RETRY_MAX_ATTEMPTS`,")
A("`LANDING_TEST_CRITERION.md:17`. L1 and L2 are within 0.001 of the doc's rungs; the doc does not")
A("itemise their sell legs, so `C_fixed` is rebuilt from the same formula rather than back-solved.)")
A("")
A("`a_k` are imported, never invented: hold5 at 1 SOL with the study's own cost added back,")
A(f"**a1 = {A1:+.5f} · a2 = {A2:+.5f} · a_L = {AL:+.5f}** (`LANDING_TEST_CRITERION.md:55`), under that")
A("file's pre-registered mapping at `:51-53` — `k = 0 -> a1`, `k = 1 -> a2`, `k >= 2 -> a_L`, where `k`")
A("counts same-coin buyers ahead of us excluding the trigger and its side wallets.")
A("")
A("## A correction to the basis this is measured on")
A("")
A("The impact stage above quoted the shortfall against **R1**, the reserves after the trigger's last")
A("side-wallet buy. The guard does not. `program/SPEC.md:527-529` builds `t_quote` on the trigger's")
A("**own** buy only — \"the trigger's side wallets ... are not visible pre-confirmation and are **not**")
A("projected; their impact is what the allowance below absorbs\" — and `:797` repeats it: \"the")
A("allowance covers the trigger's side wallets and rounding\". In the study's row file that reserve")
A("state is `positions[\"0\"]` (`study_v3.py:649-687`, the `key == \"0\"` branch).")
A("")
A("So the quantity `Custom(6042)` actually compares against is the shortfall measured from")
A("`positions[\"0\"]`, not from R1, and it carries a term the impact stage did not measure:")
A("")
A("| side-wallet displacement, bps of the bot's own quote | mean ± SE | share exactly 0 | p50 | p75 | p90 | p99 | n | coins |")
A("|---|---|---|---|---|---|---|---|---|")
for fk in ("B_confirm", "A_derive"):
    s = d["folds"][fk]["side_wallet_displacement_bps"]
    A(f"| fold {fk} | {s['mean']:,.1f} ± {s['se']:,.1f} | {s['share_zero']:.3f} | {s['p50']:,.1f} | "
      f"{s['p75']:,.1f} | {s['p90']:,.1f} | {s['p99']:,.1f} | {s['n']:,} | {s['coins']:,} |")
A("")
A("**80% of gated-hot triggers have no side wallets at all**, so their fill at position 1 is exactly")
A("the bot's quote and any allowance ≥ 1 bp admits it. The other 20% carry a heavy tail — p90 ≈ 664")
A("bps, p99 ≈ 2,229 bps — and a tight allowance refuses them. That refusal throws away a fill the")
A("study values at `a1`, because `s1p1` **is** the fill behind the side wallets. Both effects are")
A("priced below. Both folds agree (173.8 vs 172.9 bps mean), so this is not a half-sample artifact.")
A("")
A("Everything below is reported on the **bot basis** (the quantity the key is compared against);")
A("the R1 basis is in the JSON under `basis.r1` and moves no conclusion.")
A("")
A("## Our own fill position is a parameter, not an assumption")
A("")
A("The archive records how many same-coin buyers landed behind the trigger's side-wallet run. It does")
A("**not** record how many would get ahead of **us** — only the landing test settles that. So the race")
A("is carried explicitly as a draw over {we are first, exactly one beats us, we are last}, capped by")
A("what is actually in the slot, and four scenarios are reported:")
A("")
A("| scenario | weights | reading |")
A("|---|---|---|")
A("| `WORST_we_are_last` | (0, 0, 1) | every same-coin buyer of the slot beats us |")
A("| `AT_MOST_ONE_ahead` | (0, 1, 0) | at most one beats us |")
A("| `TARGET_LIKE` | (0.865, 0.113, 0.022) | the reversed target's measured mix (decision 55) |")
A("| `EVEN` | (1/3, 1/3, 1/3) | an uninformed prior |")
A("")

for fk in ("B_confirm", "A_derive"):
    f = d["folds"][fk]
    A(f"## Fold {fk} — gate learned on {f['meta']['gate_half']}, measured on {f['meta']['measure_half']}")
    A("")
    A(f"{f['n_rows']:,} triggers on {f['coins']:,} coins. Rung **L0** "
      f"(`c_abort = {d['rungs']['L0']['c_abort']:.6f}`, `C_fixed = {d['rungs']['L0']['C_fixed']:.6f}`).")
    A("")
    for sn in ("WORST_we_are_last", "AT_MOST_ONE_ahead", "TARGET_LIKE", "EVEN"):
        b = f["basis"]["bot"][sn]["L0"]
        tab = b["table"]
        ks = sorted(tab, key=lambda x: int(x))
        A(f"### {sn}")
        A("")
        A("| `buy_slippage_bps` | fills admitted | aborts per fill (`r_buy`) | admitted mix a1 / a2 / a_L | "
          "abort cost per SOL | **E net, per SOL** | CR1 SE | vs best | SE of that gap |")
        A("|---|---|---|---|---|---|---|---|---|")
        for k in ks:
            r = tab[k]
            mark = " **←**" if k == b["best"] else ""
            A(f"| {lab(k)}{mark} | {r['admitted']:.4f} | {r['r_buy']:.2f} | "
              f"{r['mix'][0]:.3f} / {r['mix'][1]:.3f} / {r['mix'][2]:.3f} | "
              f"{r['abort_cost_per_sol']:.5f} | **{r['E_net']:+.5f}** | {r['se']:.5f} | "
              f"{r['diff_vs_best']:+.5f} | {r['se_diff']:.5f} |")
        ts_s = [lab(k) for k in ks if tab[k]["in_tie_set_sampling"]]
        ts_y = [lab(k) for k in ks if tab[k]["in_tie_set_systematic"]]
        A("")
        A(f"**Tie set (sampling, paired CR1 by coin + the non-cancelling part of the arm SEs):** "
          f"{', '.join(ts_s)} bps.")
        A(f"**Tie set (systematic, the declared 0.005/SOL floor on the a_k cells, "
          f"`LANDING_TEST_CRITERION.md:117`):** {', '.join(ts_y)} bps.")
        A("")

# ---- the argmax as a function of the abort cost ------------------------------------------------
A("## Sensitivity 1 — the priority fee, solved exactly instead of sampled")
A("")
A("`E(A) = m(A) - c_abort x r_buy(A)` with `m(A) = E[a_k | admitted]`; `m` and `r_buy` are properties")
A("of the data, so the best allowance is a function of `c_abort` alone. The crossover between two")
A("settings is `c* = (m(A) - m(A')) / (r_buy(A) - r_buy(A'))`.")
A("")
A("| `c_abort` (SOL) | what that is | best allowance, `WORST` | best allowance, `TARGET_LIKE` |")
A("|---|---|---|---|")
grid = [(0.000205, "L0 placeholder priority 0.0002"),
        (0.001805, "L1 / his all-relay landed p50 0.0018"),
        (0.00205, "10x the L0 placeholder"),
        (0.004, "~20x"),
        (0.006, "~30x"),
        (0.0066, "the crossover, see below"),
        (0.007905, "node1 landed p50 0.0079"),
        (0.0685, "node1 landed p90")]
tW = d["folds"]["B_confirm"]["basis"]["bot"]["WORST_we_are_last"]["L0"]["table"]
tT = d["folds"]["B_confirm"]["basis"]["bot"]["TARGET_LIKE"]["L0"]["table"]
cW = dict((c, b) for c, b, _ in crossover_curve(tW, [g[0] for g in grid]))
cT = dict((c, b) for c, b, _ in crossover_curve(tT, [g[0] for g in grid]))
for c, what in grid:
    A(f"| {c:.6f} | {what} | {lab(cW[c])} | {lab(cT[c])} |")
A("")
c0 = d["rungs"]["L0"]["c_abort"]
m1, m100 = m_of(tW["1"], c0), m_of(tW["100"], c0)
cx = (m1 - m100) / (tW["1"]["r_buy"] - tW["100"]["r_buy"])
A(f"**The crossover is `c_abort` ≈ {cx:.5f} SOL** (fold B, `WORST`): below it the tightest setting")
A("wins, above it 100 bps does. That is a buy priority fee of about "
  f"{(cx - 0.000005):.4f} SOL — roughly **{cx/c0:.0f}x** the L0 planning placeholder, **{cx/0.001805:.1f}x**")
A("his all-relay landed median, and just under node1's landed median of 0.0079. So \"10x the priority")
A("fee\" does **not** move the choice; only a node1-class bid does, and only under the pessimistic race.")
A("")

# ---- throughput ---------------------------------------------------------------------------------
A("## Sensitivity 2 — fill rate and throughput")
A("")
A("`P(fill)` — how often a send is included at all — **does not enter `E(A)`**: a never-included send")
A("costs nothing (`LANDING_TEST_CRITERION.md:125`). Halving it halves the rate of everything and")
A("changes no allowance comparison. What it does change is SOL per hour, and so does the allowance:")
A("")
A("| `buy_slippage_bps` | admitted | net SOL per acted trigger | SOL/h at 27.1 acts/h | SOL/h at 2.4 acts/h |")
A("|---|---|---|---|---|")
for sn, name in (("WORST_we_are_last", "WORST"), ("TARGET_LIKE", "TARGET_LIKE")):
    tab = d["folds"]["B_confirm"]["basis"]["bot"][sn]["L0"]["table"]
    A(f"| **{name}** | | | | |")
    for k in ("1", "100", "300", "500", "1000", str(INF)):
        r = tab[k]
        ps = r["per_sent_net"]
        A(f"| {lab(k)} | {r['admitted']:.4f} | {ps:+.5f} | {ps*27.1:+.4f} | {ps*2.4:+.4f} |")
A("")
A("At 1 SOL per fill and the shadow's own act rate, the tightest setting earns **more per SOL and")
A("more per hour** under `WORST`; under `TARGET_LIKE` the per-hour figures are flat across the whole")
A("usable range because the guard almost never fires. There is no throughput case for loosening.")
A("")

# ---- position-share reweighting -------------------------------------------------------------------
A("## Sensitivity 3 — if the live position shares differ from the archive's")
A("")
A("The `3+` bucket's mass moved by ±50% (with the `0` bucket moved the opposite way), fold B, L0:")
A("")
A("| reweighting | scenario | best allowance | E net @ tightest | E net @ 300 | E net @ no guard |")
A("|---|---|---|---|---|---|")
for name, v in d["n_further_reweight_B_confirm_bot_L0"].items():
    for sn, vv in v.items():
        t = vv["table"]
        A(f"| {name} | {sn} | {lab(vv['best'])} | {t['1']['E_net']:+.5f} | {t['300']['E_net']:+.5f} | "
          f"{t[str(INF)]['E_net']:+.5f} |")
A("")
A("And the race itself swept, fold B, L0, bot basis — `g` = the share of triggers on which nobody")
A("beats us:")
A("")
A("| `g` | best allowance | E net @ tightest | admitted @ tightest | E net @ 300 | E net @ no guard |")
A("|---|---|---|---|---|---|")
for g, v in d["g_sweep_B_confirm_bot_L0"].items():
    t = v["table"]
    A(f"| {float(g):.3f} | {lab(v['best'])} | {t['1']['E_net']:+.5f} | {t['1']['admitted']:.3f} | "
      f"{t['300']['E_net']:+.5f} | {t[str(INF)]['E_net']:+.5f} |")
A("")
A("The best allowance is the tightest setting at **every** `g` below 1.0 (at `g` = 1.0 the guard is")
A("irrelevant by construction — nothing is ever ahead of us — and the table correctly reports that")
A("no setting is preferred). The recommendation does not depend on how fast we turn out to be.")
A("")

open(os.path.join(OUT, "slippage_position.md"), "a").write("\n".join(W) + "\n")
print("appended", len(W), "lines")
