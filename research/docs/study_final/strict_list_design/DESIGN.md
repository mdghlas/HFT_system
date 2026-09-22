## STRICT FOLLOW LIST v1 — specification

**Status: pre-registration document.** Nothing here may be deployed before the day-5 stop (2026-09-16 17:52 UTC). This document *is* the declared candidate set; its constants are frozen at the moment it is written, and the confirmation slice is the data recorded after the stop. `PRE_REGISTRATION.md §5.7/§6.1` requires exactly this for the consistency rule, which is the design's core and is not in the pre-registered W0–W3 set.

**Deployed configuration — verified, not assumed.** The live scorer (pid 294959, 17h31m elapsed, RSS 681 MB) runs:

```
target/release/pump-scorer --venue pump,launchlab --quote-prices prices/latest.json
  --credit-budget 9000000 --dev-trigger-no-buy --record-custom-quote
  --record-triggers out/rows --record-keep 168 --backfill-rows out/rows
```

No `--follow-top`, `--min-samples`, `--registry-bar`, `--report-interval`, `--registry-interval`, `--registry-dormant-hours`, and no `--no-wallet-gates`. So every threshold in the measurements is the `config.rs` default and the wallet gates are on. This closes the open question flagged in measurement 3. It also fixes a scope limit: `--venue pump,launchlab` records launchlab, but the depth curve was derived on pump_curve + SOL-quoted only (141,854 launchlab rows dropped). **Every floor below is validated for pump_curve/SOL only and is unvalidated for launchlab.**

---

## 0. The one-sentence design

No entry is ever traded on the evidence that selected it; every entry is ranked by a lower bound rather than a point estimate; and a hole in the armed set is never backfilled.

Those three rules are the whole fix for `+0.0793..+0.0993 → +0.0139..+0.0272`. Rows 2 and 3 of `RESULT.md` score the same trades and differ only in universe, so the gap is the winner's curse: selecting the max of N correlated sample means and then scoring the selection on the same means. Rule 1 removes the shared data, rule 2 removes the reward for imprecision, rule 3 removes the pressure to reach into the tie set for a replacement.

---

## 1. Admission

### 1.1 Where the depth floor actually is (lane W)

The measured curve is not monotone and the floor cannot be read off its maximum. Working the tie sets properly — the rungs are **nested** populations (≥20 ⊂ ≥10 ⊂ ≥5), so the naive pooled SE `√(se₁²+se₂²)` is wrong; for `B ⊂ A`, `mean_A − mean_B = (1−w)(mean_{A\B} − mean_B)` with `w = n_B/n_A`, which gives a *smaller* SE and therefore more separation than the naive form:

| pair | Δ edge | naive z | nesting-corrected z | verdict |
|---|---|---|---|---|
| 1 vs 5 | 0.0030 | 2.5 | **3.7** | separated, 1 is below |
| 3 vs 5 | 0.0009 | 0.8 | 1.8 | tie |
| 3 vs 10 | 0.0022 | 1.8 | **2.7** | separated |
| 5 vs 10 | 0.0013 | 1.0 | 1.8 | **tie** |
| 10 vs 20 | 0.0012 | 0.9 | 1.4 | **tie** |
| 10 vs 30 | 0.0072 | 5.4 | **6.7** | separated, 30 is below |
| 10 vs 50 | 0.0096 | 8.0 | **>8** | separated, below |
| 10 vs 100 | 0.0217 | 19 | **>19** | separated, below |

**Tie set at the plateau: {5, 10, 20}.** 1 and 3 sit below it; 30, 50, 100 sit below it. (3~5 ties while 3~10 separates — tie sets are not transitive and I am not going to pretend otherwise.)

**Lane W floor = 10 distinct coins carrying the excess.** The justification is deliberately not "10 scored highest", because it did (+0.0218) and that is precisely the pick the standing rule forbids. The floor is the **geometric centre of the tie set**, √(5×20) = 10 — a selection rule that never looks at the scores and lands maximally far from both separated edges. 5 and 20 are equally defensible on this evidence; §6 states what each would cost. If the day-5 slice moves the plateau, the centre moves with it.

**Two things the floor is explicitly not doing.** It is not buying edge: the entire ladder from no floor to the plateau is worth +0.0043/SOL (+0.0175 → +0.0218), against +0.0775/SOL for the consistency test. And it is not a proxy for quality at the top end — forward edge decays to +0.0001 at 100 coins and −0.0045 at 200 triggers, while Pearson *rises* to +0.915. Those two columns are different quantities: rising correlation at depth is estimation precision of a near-zero-dispersion population (`sd_post` 0.0837 → 0.0575), not opportunity. **Depth is an admission precondition and must never enter the rank key or the tier order.**

That last point condemns a live mechanism. `Group::of` (registry.rs:1762-1779) promotes a Leader to tier 0 on `w.gate.measured()`, i.e. `excess_mints >= GATE_MEASURED_MINTS` = 30 (score.rs:3575-3577, 84). Forward edge at ≥30 coins is **+0.0146 ± 0.0010 against +0.0218 ± 0.0009 at 10** — nesting-corrected z = 6.7. The current tier ladder gives its top tier to the depth band the data says is *worse*. That is a measured defect, not a preference.

### 1.2 Lane C depth is not identified, and 30 launches is infeasible

The lane-C ladder is non-monotone and noisy: +0.0256 (1), +0.0166 (3), +0.0171 (5), +0.0139 (10), +0.0248 (20), +0.0210 (30), +0.0346 (50, n=13, provisional). Nesting-corrected, 1~10 ties (z=1.8), 5~20 ties (z=1.6), 20~30 ties, 1~20 ties. Exactly one of the ~21 pairwise comparisons separates at 2 SE (10 vs 20, z=2.7) and it points the opposite way from lane W. **One separated pair out of 21 comparisons is what best-of-N noise looks like. Lane C's depth ladder is one tie set and carries no information about where a floor belongs.**

So the lane-C floor is chosen on an estimation criterion, not an edge criterion:

**Lane C floor = 5 lifetime launches.** Three reasons, all outside the edge sweep:
1. It is the lowest rung at which the consistency split was actually measured in lane C and separated: n=102 consistent at **+0.0722 ± 0.0062** (1,235 clusters) against n=205 at **−0.0103 ± 0.0020**. Both cells clear the 30-row floor.
2. A count-balanced split-half needs ≥2 observations per half with margin; 5 is the smallest count that gives that plus a usable SE.
3. **A 30-launch floor is arithmetically impossible.** The whole study universe holds 39 creators at ≥30 pre-T launches and 13 at ≥50. Apply the ~33% consistency rate and the armed lane-C set is ~13 creators — **below the project's own 30-entity floor, therefore provisional, therefore it ranks nothing**. A floor that produces a population that cannot support a ranking claim is not a strict floor, it is an empty one. This is the concrete form of "one number cannot serve both lanes": 62% of listed wallets have ≥30 trades against 25% of creators.

### 1.3 The admission test itself

Depth is the precondition. **Consistency is the admission test**, and it is ~20× stronger than any depth floor:

| lane / floor | consistent | not consistent | gap |
|---|---|---|---|
| W ≥5 coins | n=1,940 **+0.0701 ± 0.0029** (5,774 clusters) | n=3,439 −0.0074 ± 0.0009 | +0.0775 |
| W ≥10 coins | n=1,203 **+0.0644 ± 0.0019** (5,359 clusters) | n=1,751 −0.0074 ± 0.0010 | +0.0718 |
| C ≥5 launches | n=102 **+0.0722 ± 0.0062** | n=205 −0.0103 ± 0.0020 | +0.0825 |
| C ≥10 launches | n=61 **+0.0626 ± 0.0067** | n=107 −0.0139 ± 0.0037 | +0.0765 |

It works in both directions — the complement is reliably negative, which is what a real filter looks like and what a noise filter does not. It survives age-0 exclusion (+0.0624 ± 0.0025 vs −0.0081 ± 0.0008), which matters because creation-slot snipers are the largest live reject category. And the estimator behind it survived three independent attacks: label placebo (r → −0.002..+0.046), straddling coins (0.4% of lane-W post rows, figures unchanged to 3 dp), coin-demeaning (Pearson +0.834 → +0.814; ~60% of the edge is within-coin timing, not coin selection).

**ADMISSION (must hold in the same round to enter Candidate):**

| # | lane W | lane C |
|---|---|---|
| A1 | every identity gate passes: not `creation_buyer`, `dev_side`, `thin`, `buys_tops`, `crowd_rider`, `same_entity` (score.rs:3741-3755, 3889-3916) | *(no creator gate exists — see §7.4)* |
| A2 | `gate.excess_mints >= 10` | `all_time.n_total >= 5` launches |
| A3 | **consistency**: split the entry's outcome ring into two count-balanced halves in trigger order; the mean raw per-trigger outcome must be **> 0 in both halves**, with ≥3 distinct coins in each half | same, on launches, ≥2 distinct coins per half |
| A4 | margin: `gate.excess_lb > 2 × gate.excess_se` (⇔ t ≥ 3.96) | `edge_reach − 1.96·std_reach/√n > 2·std_reach/√n` |
| A5 | fresh: `status == Active` (≤24 h, registry.rs:111,170-180) | `hours_since_seen <= 72` |

Unit notes, because they are load-bearing. Lane W uses `excess_mints` (ring-window, structurally capped at 50 by `MAX_OUTCOMES`, config.rs:76 / score.rs:2190-2197) — a floor of 10 sits well inside the cap, which is why this design needs no new accumulating state. Lane C uses `all_time.n_total`, a lifetime counter, because creators are slow and a 50-ring would under-count them; and because it is **not** a cluster count it sidesteps the trap that empties lane C (`DAY5_EXECUTION_PLAN.md` §C). A3 runs on the **raw** per-trigger outcome, matching the measurement exactly; A4 runs on **crowd-adjusted excess**, which is what is stored. Two different quantities doing two different jobs — do not conflate them. Whether consistency also holds on the crowd-adjusted excess is the second open question from the depth study and is unanswered; compute it as a shadow field and let day 5 decide.

---

## 2. Two-stage listing

Four states. **WATCH** → **CANDIDATE** (scored, published, *never traded*) → **ARMED-B** (traded, half size) → **ARMED-A** (traded, full size).

**Qualification stamps a boundary.** The round at which A1–A5 first all hold sets `qualified_slot`. Every trigger before it is derivation data and may never again contribute to a promotion decision. Forward accumulators (`fwd_n`, `fwd_mints`, `fwd_sum`, `fwd_sumsq`) start at zero at that instant.

**PROMOTION (Candidate → Armed-B) requires all of:**

| # | rule | lane W | lane C |
|---|---|---|---|
| P1 | dwell in Candidate | ≥ **96 report rounds** (24 h) × `arm_epoch` | ≥ **192 rounds** (48 h) × `arm_epoch` |
| P2 | forward evidence | ≥5 distinct forward coins **and** ≥15 forward triggers | ≥3 forward launches |
| P3 | forward veto | forward mean excess **> 0** | forward mean `edge_reach` **> 0** |
| P4 | pooled margin | t ≥ 4.0 held in **4 consecutive rounds** (1 h) | same |
| P5 | clean window | no identity-gate failure and no staleness event anywhere in the window | same |
| P6 | still consistent | A3 true at the promotion round | same |

**P3 is deliberately weak, and that is the point.** The forward window's job is to **veto**, not to select. Selection already happened at qualification, on a population where the base rate of true positives is high: 1,203 of 2,954 ≥10-coin wallets pass consistency (41%) and that group's forward mean is +0.0644 against −0.0074 for the complement. Running a *strong* forward test would turn the confirmation slice into a second search — at α=0.025 over ~1,200 candidates, ~30 pass on noise alone. A weak one-sided veto applied to a pre-declared, high-base-rate candidate set is a confirmation; the same test applied to all 13,172 wallets would be a search. Ordering matters: consistency first (cheap, +0.078 separation), forward veto second.

**Anti-reuse.** A forward window is consumed by the promotion it supports, or destroyed by a disarm. `arm_epoch` increments and the next window must be entirely new data. Unlimited re-arm attempts are best-of-N over time, so attempt *k* requires *k* × the base dwell (96/192/384 rounds lane W; 192/384/768 lane C). Three attempts is the cap; the fourth is permanent exclusion.

**Why this closes the gap.** The armed set at time *t* is a function only of information strictly before *t* minus the forward window, and the trades scored are strictly after arming. The deployed number should therefore converge on row 3's band (+0.0139..+0.0272 lane W), not row 2's. The consistency filter multiplied the study's forward mean by ~2.95× (+0.0218 → +0.0644 at ≥10 coins) and ~3.42× at ≥5. If that ratio transferred, row 3 would become roughly +0.04..+0.08. **It is an extrapolation across two different estimators** — the study measures the 1-SOL flip at fill position 1, `RESULT.md` measures exit-replay P&L per SOL entered under the target's ladders — **so it is stated as an untested extrapolation, not a prediction.** The house has one precedent for a forward-only number: `WALLET_GATES_DEF` (score.rs:95) records a 2026-09-13 check over 1,744 ever-registered wallets judged only on trades after registration, excess +0.065 ± 0.002/SOL. Same caveat: third estimator, not additive with either of the others.

---

## 3. Ranking

**Key inside a tier, lane W: `gate.excess_lb = excess − 1.96 × SE`** (unchanged; registry.rs:689-694, score.rs:3557-3560).

**Key inside a tier, lane C: change it.** Today every creator ranks by `follow_score` (registry.rs:693, score.rs:2527-2534), which correlates only **+0.396** with the creator's measured edge and **+0.513** with its lower bound. Replace it with `edge_reach − 1.96 × std_reach/√n_launches`, computable entirely from stored fields (`Common.edge_reach`, `Common.std_reach`, registry.rs:266-267). This is a **raw** lower bound, not crowd-adjusted — no crowd baseline exists for lane C and coin-demeaning is structurally degenerate there (one row per coin) — so the two lanes' keys are in incommensurable units and must never be merged into one ordering. The code already guarantees this by splitting on role before comparing keys (registry.rs:2039-2046).

**Why a lower bound, not a point estimate.** Ranking on a point estimate ranks on `true edge + error`, and the selection operator *is* a maximum, which preferentially picks the large-error entries; the max of N correlated sample means is biased upward by roughly one standard error by construction, and the bias grows with N. That bias is the `+0.079 → +0.014` collapse. Subtracting 1.96×SE is a crude shrinkage toward zero proportional to the error scale: an entry can no longer buy rank with noise, only by being good *and* well-measured. Note the price — it systematically disadvantages genuinely good but shallow entries, which is the correct trade here and is why the depth floor exists to catch them at admission instead.

**Where the list is cut.** The measured answer to "where does the lower bound stop being positive" is that **the question is a tautology**: `Leader` is defined as `excess_lb > 0` with `GATE_Z = 1.96` (score.rs:3751, 90) and creators need `CONF_MIN_T = 2.0` (score.rs:98), so 304/304 listed wallets and 193/193 listed creators pass at every rank including 500. The quantity that is not a tautology is the **margin**, and it is thin: median `excess_se` 0.0228, the last Leader wallet at `excess_lb = +0.00043`, and only 55% of listed wallets have a lower bound exceeding two of their own SEs.

**So the cut is a margin, not a rank count: t ≥ 4.0** (equivalently `excess_lb > 2 × excess_se`). Live counts: 167/304 wallets (55%), 121/193 creators (63%) — 288 of the current 500 before any other filter.

The declared alternative is **t ≥ 3.0** (242 wallets, 154 creators = 396). **These two cannot be separated: there is no forward measurement of the margin threshold anywhere in this dataset.** Both are declared; t ≥ 4.0 is adopted because it applies the same 2-SE convention the project uses everywhere else for "separated"; day 5 scores both and only both.

**The rank *count* must go.** The 500 boundary falls inside a homogeneous noise band in the middle of the 359-entry `leader_provisional` block — nine consecutive entries spanning 0.0017 of `rank_key`, and **67.0% of the 594 entries cut below rank 500 are within 2 SE of the rank-500 entry itself**. More generally the ordering is empty almost everywhere: 97.8% of adjacent pairs in the Leader block and 99.4% in leader_provisional are indistinguishable at 2 SE, and even 100 ranks apart only 37.3% separate. Consequences:

- `--follow-top` (config.rs:625-626, confirmed defaulted at 500) becomes a **safety cap that should never bind**, not a target.
- Within-band ordering is **display only**. Position size is a function of *band*, never of rank position.
- The natural structural boundaries, if a boundary is ever needed for reporting, are the tier edges (rank 273 = end of Leader, 335 = end of Confirmed), never a round number.

---

## 4. Promotion and demotion — asymmetric

Report round = 15 min (`--report-interval` defaulted, config.rs:603-604) = 96 rounds/day. Registry round = 1 h (config.rs:597-598).

**IMMEDIATE — same report round, no dwell, no cap, exempt from everything in §5.** These are identity and safety *facts*, not estimates:

| trigger | action |
|---|---|
| verdict ∈ {creation_buyer, dev_side, thin, buys_tops, crowd_rider} | disarm + delist |
| `same_entity_as` set | disarm + delist the member the engine does not keep |
| `status ∈ {Rejected, Dormant}` | disarm + delist |
| address on `--exclude-wallet` | disarm + delist |

Justification: these are 67% + 24% + 11% of observed ejections. Delaying them is the one trade that is unambiguously wrong — you would be knowingly copying a wallet you have identified as the same entity as another you already copy. Residual risk accepted and stated: `same_entity` fires after a **median 97 h** of accumulated co-trading evidence, so a 24–48 h candidate dwell will not catch most of it, and entries will still be armed and then ejected days later. The structural fix (seed the pair graph from the prior run) is §7.4.

**STALENESS — fast, reversible, non-destructive.** Armed → Candidate the round `status != Active` (W) or `hours_since_seen > 72` (C). Re-arming requires a full new forward window; that costs a day and the cost is accepted. This also silently fixes a live defect: a wallet whose accumulator was evicted is never re-judged, keeps its last verdict and `excess_lb` indefinitely, and leaves only at the 168 h dormancy bound (report.rs:197-206, 220-222; registry.rs:741-760, 2021-2027). 22% of listed wallets have not traded in over 24 h and hold their rank unchanged — and `Spearman(excess_lb, hours_since_seen) = +0.175`, so staler wallets currently rank slightly *higher*. Lane C already decays (`0.5^(h/48)`, Spearman −0.698); lane W does not. Fix it with a **state** requirement rather than a decay factor in the key, because multiplying a SOL-per-SOL lower bound by a decay destroys its units and its interpretation.

**DRIFT — slow, confirmed, capped.** Armed → Candidate requires **both**:

1. the condition holds in **8 consecutive report rounds** (2 h), **and**
2. **≥5 new distinct coins** (W) / **≥2 new launches** (C) have entered the window since the flag was first raised.

Conditions: (D6) t < 3.0 — note the hysteresis, entry at 4.0 and exit at 3.0; (D7) ring split-half consistency fails.

**Why both clocks.** A round count alone is nearly meaningless as a persistence test: the outcome ring holds 50 triggers and a ≥10-coin wallet runs at ~16 triggers/day (103,236 post rows / 2,954 wallets over the ~2.2-day post-T window), so the ring turns over in ~3 days and **8 consecutive rounds are 8 looks at almost exactly the same data, not 8 independent looks.** The round count is a flicker filter only; the new-evidence count is the actual confirmation. Any spec that states persistence in rounds alone is fooling itself. Sizing check: the hysteresis band 4.0→3.0 is 1.0 in t = 0.0228 of excess at the median SE, which is ~13× the 0.0017 spread across nine adjacent live entries — comfortably above cosmetic movement.

**Cooldown.** After a drift disarm an entry may not re-enter Candidate for **192 rounds** (48 h), and `arm_epoch` increments.

**Cost of the flicker filter is near zero:** verdict flips run at 0.04–0.10% per 15-min interval (5 and 11 events in 11,392 observations) and class changes at 0.57%. Verdict-level hysteresis is cheap. It is also, on its own, close to useless — see §5.

---

## 5. Churn control

**Honest framing first.** Hysteresis will not reduce the churn that was actually measured. Per-interval turnover is already low (top-50 2.1%, top-500 0.9%; creators 0.2–0.5%), rank jitter is p50 1 / p90 4 ranks, and a ±10-rank band absorbs ~99% of it. The real day-scale instability comes from two sources hysteresis cannot touch: structural gate ejections (1.50%/hour organic, 67% `same_entity`, median 97 h to fire, near-permanent — 2,091 of 2,209 archived entries never reactivate), and **staleness masquerading as stability**. The prompt's depth hypothesis is inverted: deep entries churn *more* (top-500 exit hazard 0.018 at 100+ coins vs 0.007 at <10), because shallow entries are frozen rather than reliable — 78% of sub-10-coin wallets and 93% of sub-10-launch creators have not been seen in 6 h, and once staleness is removed the three lowest depth buckets are one tie set (0.0117 / 0.0126 / 0.0142). **Stability in the current list is mostly absence of information**, and §4's freshness rule deliberately converts that fake stability into visible, honest churn.

**Bands (hysteresis in t, not in rank, because rank is noise):**

| band | enter | leave | size |
|---|---|---|---|
| ARMED-A | t ≥ 6.0 | t < 5.0 | full unit |
| ARMED-B | t ≥ 4.0 | t < 3.0 | half unit |
| CANDIDATE | A1–A5 | any A fails | zero — scored, published, not traded |

Band 6.0 and the A:B size ratio are **judgement calls**; the only sizing evidence is median t by follow-rank band (8.05 in ranks 1-50, 4.79 in 51-100, 2.46 in 251-300, 5.16 in 351-400 — note it is *not* monotone in rank, which is itself an argument for banding on t rather than on position). Band changes obey the §4 drift confirmation (8 rounds + new evidence).

**Display freeze.** Re-order the published list only when a band changes or `|Δ rank_key| > 2 × excess_se`. At the median SE that is a 0.046 move, ~27× the 0.0017 spread across nine adjacent entries, so essentially all cosmetic reordering disappears.

**Per-round cap: at most 5% of the armed set may change per registry round (1 h).** Sized at ~3.3× the measured 1.50%/hour organic ejection rate, so it never throttles normal operation; at a ~100-entry armed set that is 5 entries/hour and a complete replacement takes 20 hours. Its real job is the mass event: 1,858 of 2,197 archived rejections landed in **one minute** at the gates deployment. The cap converts that into a graded transition instead of an instantaneous universe change.

**When the cap binds:**

1. **Identity/safety demotions are exempt and always execute**, cap or no cap. Never keep trading a wallet you have identified.
2. **Statistical demotions queue worst-t-first.** Ordering demotions by score is conservative — it removes the weakest first.
3. **Promotions queue FIFO by `qualified_slot`, never by score.** Picking the best-looking waiting candidate is precisely the maximum-of-N operation the standing rule forbids; FIFO is information-free with respect to the estimate. Waiting costs a candidate nothing — its forward window keeps accumulating, which only strengthens it.
4. **Holes are never backfilled.** The armed set has no target size. It is whatever passes. If it is 40 entries, it is 40 entries. This single rule is what kills the rank-500-drawn-through-a-noise-band failure: there is no cut to reach past, because there is no count to fill.

---

## 6. What this costs

### 6.1 Survivors in the study universe (~2.2-day pre-T window, 470,664 in-scope rows)

**Lane W:** 36,465 wallets with ≥1 pre-T coin → **3,502 at ≥10 coins** (9.6%) → 2,954 still active after T (84%) → **1,203 pass consistency** (40.7%). Candidates ≈ 1,203, i.e. 3.3% of the universe.
*At floor 5:* 6,941 → 5,379 → **1,940 consistent**. *At floor 20:* 1,341 qualify; consistency unmeasured at that rung; interpolating ~41% gives ~550 — but that interpolation is not a measurement.

**Lane C:** 6,297 creators at ≥1 → **464 at ≥5 launches** (7.4%) → 307 active after T (66%) → **102 consistent** (33.2%).
*At floor 10:* 168 → 61. *At floor 30:* 39 → ~13, **below the 30-entity floor, which is why §1.2 rules it out.**

### 6.2 What happens to today's 500

| filter | lane W (304) | lane C (196) | basis |
|---|---|---|---|
| depth floor | ~76% pass (~230) | ~93% pass (~182) | leader_provisional `excess_mints` p10 5 / p50 11 / p90 25 → ~45% of its 165 fail a 10-floor; creator launches p10 = 5 |
| margin t ≥ 4 | 55% (167) | 63% (121) | measured directly |
| freshness | 78% (≤24 h) | 72% (≤72 h) | 22% of wallets >24 h; 28% of creators >72 h |
| consistency | ~41% | ~33% | study rate, **unmeasured on the live set** |
| forward veto | ~80% | ~80% | sign-concordance proxy, 2,372/2,954 at depth 10 — a proxy, not a measurement of this gate |

Under independence the product gives ~32 wallets and ~22 creators. The filters are **positively dependent** (all four reward precise, positive, recent edge), so the true figure is higher; under near-perfect nesting of consistency inside margin it is ~80 and ~67.

**Armed set ≈ 55–150 entries against 500 today, centre near 100.** Plus a Candidate stage of roughly 150–300 tracked-and-scored but untraded. These are bracketed estimates from measured marginals, not a measurement of the joint; the day-5 slice measures the joint directly and this is the single number most likely to move.

**Triggers per day fall by less than headcount, but they do fall.** 34% of the live 500 has not traded in 24 h and contributes essentially nothing, so the effective active list today is ~330, not 500. The entries removed skew heavily toward the inactive: the creator half (196 entries, 53.6% not active yesterday, sub-10-launch creators p50 76.6 h stale) takes the largest cut and carries the least flow. Headcount falls ~3.5–5×; trigger volume plausibly ~2–3×. **That is the trade and it should be stated to the user in those terms: fewer triggers per day, and the ones that remain are the ones that were not selected by the noise that scored them.**

**Two costs that are easy to miss:**

- **Cold start.** On switch-on the armed set is **empty** for the first 96 rounds (lane W) / 192 rounds (lane C), because no forward window exists yet. Mitigation is the same thing as the discipline: declare the candidate set from pre-stop data, start every forward window **at** the day-5 stop, and the first arming happens 24–48 h after it. The two-stage rule and the pre-registration requirement are the same mechanism.
- **Time for a new entrant to reach armed.** Lane W: ~2–3 days to reach 10 coins (only 9.6% of wallets managed it in a 2.2-day window) + 24 h forward + 1 h flicker ≈ **3–4 days from first sighting**. That independently matches the measured median registry tenure of 97 h. Lane C: 7.4% reached 5 launches in 2.2 days, + 48 h forward ≈ **4–6 days for a serial launcher, longer for anyone else**. The list cannot respond quickly. That is the price of not being fooled, and it should be quoted as a feature, not apologised for.

---

## 7. Implementation

### 7.1 The rule that decides where every change goes

**Put all of this in the filter / `Group` / `rank_key` layer. Never in `wallet_gate`.** A non-listable verdict sets `Status::Rejected` (registry.rs:751), which drops the eviction shield (registry.rs:192-199), archives the entry at the next hourly round (registry.rs:1420-1463), and the surviving `IndexRecord` **carries no gate figures at all** (registry.rs:970-987) — so the wallet restarts from nothing and the archive cap can delete it permanently. The `follow_list` filter loop is non-destructive: the entry keeps its full record and returns the moment it qualifies (registry.rs:2018-2035, verified). A strict *filter* and a strict *gate* are not the same operation and only one of them is reversible.

### 7.2 Cheap — pure functions over fields that already exist, zero new state

| # | change | site |
|---|---|---|
| 1 | add else-if branches for A2 depth, A4 margin, A5 freshness, each with its own `FollowCounts` field | registry.rs:2018-2035; counters registry.rs:1980-2005 — the loop already has exactly this shape, five else-ifs each incrementing a named counter |
| 2 | replace `w.gate.measured()` (excess_mints ≥ 30) with the margin band | `Group::of`, registry.rs:1762-1779 |
| 3 | new tier ladder (Armed-A, Armed-B, Candidate, Watch) | `Group::tier`, registry.rs:1795-1803 |
| 4 | lane-C key → `edge_reach − 1.96·std_reach/√n` | `rank_key`, registry.rs:689-694; inputs `Common.edge_reach`/`std_reach`, registry.rs:266-267 |
| 5 | `follow_top` → safety cap; `cut_by_top` should read 0 in steady state | config.rs:625-626; counter already exists |
| 6 | **consistency (A3) needs no new state**: the ring is chronological (`push_capped` appends and removes from the front, score.rs:2190-2197), so a count-balanced split-half is a pure function over `acc.outcomes`. Publish the flag + both half-means as new `WalletGate` fields (`#[serde(default)]`, score.rs:3547-3571) | score.rs, beside `wallet_gate` |

**Item 6 carries one hard constraint: the consistency flag must not join the verdict ladder at score.rs:3741-3755**, or admission becomes destructive per §7.1. It is a published figure that the filter layer reads.

Also cheap and required: `excess_edge`/`excess_se`/`excess_lb` are `Option<f64>` (verified, score.rs:3561-3563) — every margin test must treat `None` as failing, not as zero.

### 7.3 New state — small, per-entry, tolerated by the existing serde

Add to `WalletDetail` / `CreatorDetail` (registry.rs:306-329 / 333-352, both already `#[serde(default)]` precisely so an older `registry.json` still loads): `stage: u8`, `qualified_slot: u64`, `arm_epoch: u32`, `armed_since_slot: u64`, `drift_rounds: u16`, `fwd_n: u32`, `fwd_mints: u32`, `fwd_sum: f64`, `fwd_sumsq: f64`, `last_disarm: u8`. ≈48 bytes/entry, under 100 KB at 2,000 entries, negligible against the scorer's ~712 MB (measured RSS 681 MB).

The forward accumulators genuinely need persistence — they cannot be recovered from the ring, which will roll past the qualification boundary.

**`fingerprint` must be extended** (registry.rs:660-674, verified): it currently carries `n_total`, `last_seen_slot`, `class_rank`, `demoted`, `conf`, `stable`, `motion`, `best_exit`, `status`, `verdict` — and **not** `excess_lb`, `excess_se`, `excess_mints`. Add `stage` and `arm_epoch`, or the list will not be rewritten when an entry arms or disarms.

### 7.4 Structural — needs more than a constant, or cannot be done at all yet

- **Archiving loses the forward window.** `IndexRecord` is a fixed 160-byte struct whose size is asserted by a unit test, as is `HistorySums` at 104 bytes (registry.rs:4613-4623, verified). Recommended resolution: **accept it** — archived ⇒ restart the forward window. That is the conservative direction and needs no edit.
- **`excess_mints` can never exceed 50** (config.rs:76 `MAX_OUTCOMES`, score.rs:2190-2197). Any depth floor above ~50, or any *lifetime* or true split-half excess measure, needs new accumulating state in `History`/`HistorySums` (score.rs:1282-1339), whose size is pinned. **This design was chosen to stay inside the ring** — floors of 10 and 5 need none of that. The honest caveat: the in-scorer consistency test therefore runs on a rolling ≤50-trigger window (~3 days at 16 triggers/day) while the study's ran on the entity's whole 2.2-day pre-T history. Comparable in shape, not identical. Day 5 must check they agree.
- **Creators have no gate whatsoever.** No `creator_gate` function exists and `CreatorDetail` has no gate field (verified: score.rs:4156 lists a creator on `launches >= min_samples && mints >= 2 && followers_reach_median >= min_followers`, with no gate term, unlike the wallet expression at score.rs:4031). **This is the largest unmodelled risk in the whole design** — nothing stops a serial launcher running an identical bundle/dev-buy/rug template from being armed, and lane C cannot be coin-demeaned at all (one row per coin), so within-coin skill is unmeasurable there by construction. One piece of good news found while checking: `CreatorDetail` already stores `rug_rate`, `dev_buy_sol`, `dev_buy_median`, `launch_route`, `launch_route_share`, `dev_bucket_p50`, `others_ahead_p50`, `n_buys0_p50` (registry.rs:335-352). A lane-C identity filter on rug rate and template concentration is therefore **cheap in the filter layer**, not structural. It is not specified here because no forward measurement of those fields exists — declare it as a day-5 hypothesis, do not ship it on plausibility.
- **`same_entity` seeding from the prior run's pair graph** — would remove most observed churn at its source (67% of organic ejections, median 97 h to fire, and 51.3% of ejected wallets still had a separated edge when removed). Structural, post-day-5.

### 7.5 What must wait for the day-5 stop, and what may be done now

**Must wait — everything that touches `src/`.** Two independent reasons: `PRE_REGISTRATION.md §5.7/§6.1` closes the comparison list and states that anything outside §2–§4 may not change the live engine without its own out-of-sample confirmation on data collected afterwards, and the consistency rule is not among W0–W3; and any scoring change mid-study alters the rows being recorded, which destroys the confirmation slice this design depends on. **No item in §7.2 or §7.3 may be deployed before 2026-09-16 17:52 UTC**, including the ones that are one-constant edits.

**May be done now — read-only, outside the engine:**

1. **Start archiving a compact follow-list digest every report round.** Day-scale membership churn is currently *unmeasurable*: one `follow_list.json` exists and `snapshot_keep = 24` (config.rs:992) caps the ranking series at 5.8 h, and the timestamped snapshots rank by sharpe, not follow order (Spearman(follow rank, sharpe rank) = **−0.028** for wallets). A digest of `address, role, group, rank, excess_lb, excess_se, excess_mints, hours_since_seen, verdict` is ~120 B × 500 = **60 KB/round ≈ 5.8 MB/day**, against 1.5 MB/round for the whole file. Without this, §5's cap and §4's round counts cannot be validated after the fact.
2. **Build the offline shadow list** from `out/rows` implementing §1 exactly, and freeze the resulting candidate set before the stop. That frozen set, plus this document's constant table, is the pre-registration artifact the confirmation tests against.

---

## 8. Frozen constant table

| constant | value | basis | status |
|---|---|---|---|
| lane W depth floor | 10 coins (`excess_mints`) | geometric centre of tie set {5,10,20}; 1,3 and 30,50,100 separated below | **measured**, tie set reported |
| lane C depth floor | 5 launches (`all_time.n_total`) | ladder is one tie set → chosen on estimation, not edge; lowest rung where lane-C consistency separates (n=102, 1,235 clusters); ≥30 yields ~13 creators = provisional | **judgement, constrained by measurement** |
| consistency | both count-balanced ring halves > 0, ≥3 coins/half (≥2 lane C) | +0.0701/−0.0074 (W≥5), +0.0722/−0.0103 (C≥5); survives placebo, noshare, coindemean, age-0 | **measured, NOT pre-registered → unproven for adoption** |
| margin (cut) | t ≥ 4.0 ⇔ `excess_lb > 2·SE` | 167/304 W, 121/193 C; rank-count cut is inside a band where 67% of cut entries tie with the boundary | **judgement**; declared alternative t ≥ 3.0 (242 W, 154 C); day 5 scores both |
| hysteresis band | enter 4.0, leave 3.0 | 1.0 t = 0.0228 excess at median SE = ~13× the 0.0017 adjacent-entry spread | judgement |
| band A edge | t ≥ 6.0 | median t 8.05 in ranks 1-50; not sized | **judgement** |
| freshness W | `status == Active` (≤24 h) | reuses `ACTIVE_HOURS = 24.0`, registry.rs:111 — zero new constants | measured band, reused |
| freshness C | ≤72 h | 24 h would disarm 53.6% of creators; 28% exceed 72 h | **judgement** |
| candidate dwell | 96 rounds W / 192 rounds C (×`arm_epoch`) | ~16 triggers/day for a ≥10-coin wallet (103,236/2,954 over 2.2 d); creators 7.4% reach 5 launches in 2.2 d | **judgement**, day 5 measures realized time-to-arm |
| forward evidence | ≥5 coins + 15 triggers W / ≥3 launches C | half the admission floor | **judgement** |
| drift confirmation | 8 rounds **and** ≥5 new coins (≥2 launches) | rounds share ring data → round count is a flicker filter only; the coin count is the real test | **judgement**, mechanism measured |
| promotion flicker | 4 rounds | verdict flips 0.04–0.10%/interval | measured, cheap |
| per-round cap | 5% of armed set / hour | 3.3× the 1.50%/h organic ejection rate; sized for the 1,858-in-one-minute event | **judgement**, rate measured |
| re-entry cooldown | 192 rounds | anti-repeated-testing | **judgement** |
| arm attempts | 3, dwell ×k | repeated arming is best-of-N over time | **judgement** |

---

## 9. What is not claimed

The consistency rule is **not adopted** — it is the strongest candidate this work produced and it is unproven for adoption under `PRE_REGISTRATION.md §6.1` until it is confirmed on post-stop data. The armed-set size in §6.2 is a bracket from measured marginals, not a measurement of the joint distribution. The ~3× lift extrapolated in §2 crosses two different estimators and is not a forecast. The margin threshold has **no** forward evidence at any value, which is why two candidates are declared rather than one chosen. The lane-C design rests on a lane where no identity gate exists, where the edge cannot be coin-demeaned by construction, and where a single separated pair out of 21 comparisons was correctly discarded as noise rather than read as a depth signal. And every floor here is derived on pump_curve/SOL-quoted rows only; launchlab is recorded but out of scope and unvalidated.