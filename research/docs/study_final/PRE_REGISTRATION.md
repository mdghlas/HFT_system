# Final study: pre-registration (v2)

**Written 2026-09-12, while the five-day recording is still running (day 1 of 5, ends ~2026-09-16
17:52 UTC). Nothing here was chosen after looking at the five-day rows, because they cannot be read
yet.**

Version 2 replaces the first draft, which was red-teamed on 2026-09-12 by five independent
adversarial lenses with per-finding verification (20 agents, 14 findings confirmed: 3 fatal,
11 serious; full text in the session scratchpad as `redteam_findings.md`). **The first draft's
primary hypothesis was not testable as written** — see §7 for what changed and why. That failure is
recorded rather than quietly fixed, because a pre-registration that can be silently rewritten is
worth nothing.

Standing constraint this document exists to satisfy, in the user's words: *throwing 50 agents at
that doesn't find more edge — it finds more noise, and it finds it confidently.*

---

## 0. The standard this study is held to

`docs/study_v3/RATIO_TEST.md` already set it, and the first draft of this document fell below it.
It is adopted here verbatim:

- **Rows are not independent.** Lane C rows cluster on the creator, lane W rows on the mint. Every
  paired difference carries a **CR1 standard error clustered on creator (lane C) or mint (lane W)**,
  and the clustered error is the one every tie, separation and verdict uses.
- **A tie set is read at 2 clustered standard errors**, not 1.
- **Any statistic that is the maximum of a search is corrected by a sign-flip permutation** (1,000
  draws, statistic = the max over the searched arms of the paired *t*), reported as a family-wise
  *p*.
- **Out of sample means splitting the row-set at its median slot**, choosing on the earlier half and
  scoring that choice on the later half.

**The tie-set width is 2 clustered standard errors, as stated above.** v3's older
one-iid-standard-error count (`n_within_1se`) is kept only for comparison; it is neither a tie-set
width here nor an adoption bar — 1 SE cannot simultaneously fail to separate a v3 winner from its
runner-up and suffice to put a rule into the live engine.

---

## 1. What the skip rule actually is, and what its evidence actually covers

The target's exit is a fixed tick clock with one conditional element, and that element is a
**hold, never an early sell**: a scheduled chunk is skipped when the price at the tick is ≥ ~1.1×
the previous chunk's price, or net buy flow since the previous chunk is still positive
(`math_engine_blueprint.json` → `exit_engine.momentum_hold_skip_rule`, confidence *strong*).

**Its measured support is narrower than the first draft claimed.** The evidence is a *skip
frequency* on the **TWAP arm only** — 186 of 1,210 TWAP intervals, skip rate 41/71 (57.7%) at
≥ 1.1×, median net flow +1.63 SOL on skipped ticks against ≤ 0 on fired ticks. The verifier logged
it under `twap_existing_curves`. **No PnL is attached to the rule anywhere**, and the TWAP class is
the target's weakest (261 positions, +6.78 SOL, 40% win). Applying it to the short ladders is an
**extrapolation, not an out-of-sample confirmation**, and this document says so wherever it matters.

### 1.1 Constants, honestly tagged

| Constant | Value | Provenance |
|---|---|---|
| Price ratio | 1.10× | **measured** on the target (blueprint, *strong*) |
| Flow trigger | net flow > 0 | **measured** on the target (blueprint, *strong*) |
| Deferral cap | **1** | **`[design]`** — tagged as such in `MATH_ENGINE_V2.md` §6. Not measured. |

The cap is set to **1**, not 2, because the only evidence that bears on it — intervals stretching to
15–18 slots, i.e. a single skip — supports one. **Cap = 2 is a named secondary arm and is
exploratory under §4 whatever it yields.** The first draft called all three constants "measured" and
forbade tuning them; that was wrong about the cap.

### 1.2 The flow quantity is a substitution, and it is named

The target's rule fires on **all-wallet** net buy flow. Our rows carry non-affiliated `net_lam_k`
(lead, creator and flagged side wallets excluded). Because the trigger is a bare sign test (`> 0`),
that exclusion changes *which ticks skip* — a larger change than tuning the constant we just forbade
tuning.

**Pre-registered: all-wallet flow is primary**, computed as `buys_all_k − sells_all_k` (SOL, rounded
to 1e-6 by the recorder; a flow that rounds to 0 counts as ≤ 0). Non-affiliated flow, `net_lam_k`
(= `buys_lam_k − sells_lam_k`, integer lamports), is the named secondary arm.

*Corrected 2026-09-13, before any confirmatory analysis:* the first wording said all-wallet flow was
recoverable as `buys_lam_k − sells_lam_k`. That is the non-affiliated flow again — it equals
`net_lam_k` on every row checked (24,219 of 24,219 and 1,763 of 1,763). The all-wallet vectors are
`buys_all_k` / `sells_all_k` (`recorder.rs`: `o.buys_all_lam` / `o.sells_all_lam` written through
`sol6`), and their net differs from `net_lam_k` on 36-60% of rows in the same two checks.

---

## 2. H1 (primary): the mechanism, not the policy

The first draft made the *policy re-simulation* primary. It was not computable (§7). The mechanism
underneath it is, and it is the thing actually worth knowing.

**H1: do the skip rule's two triggers predict forward return?**

For every row and every observable slot `k` in `1 … H−h`, with `h = 4` slots forward:

- **H1a (flow):** is `price_end_{k+h} / price_end_k` higher on rows where cumulative net flow through
  `k` is **> 0** than where it is **≤ 0**?
- **H1b (price):** is it higher where `price_end_k / price_end_{k−1} ≥ 1.10` than where it is not?

Estimator: the difference in mean forward log-return between the two conditions, with CR1 clustered
standard errors per §0, pooled across `k` and **clustered on the creator (lane C) / mint (lane W)**.
The row is the unit of observation, never the cluster unit; cross-`k` dependence within a row is
absorbed by the creator/mint cluster, which is strictly wider.

This needs **no tick grid, no chunk ladder and no previous-chunk reference**. It is fully defined on
the rows we are already recording, it fits entirely inside **H = 20**, and it is a direct test of the
claim the rule rests on: *that positive flow and a live rally predict the next few slots*. If the
mechanism is absent, no policy built on it can work, and no amount of policy search will change that.

### 2.1 H2 (secondary): the hold-extension policy test

Stated in the only form the rows support — a single-decision extension, not a ladder:

> At the base policy's exit slot `k`, defer the exit by **+1 slot** when
> `price_end_k ≥ 1.10 × price_end_{k−1}` **or** `net_lam_k > 0`; at most **1** deferral; the fire
> slot is clamped to `min(k + 1, H)` so **no arm is ever truncated by the horizon**.

Here `net_lam_k > 0` stands for "the slot's net flow is positive": per §1.2 the primary arm reads it
as all-wallet flow (`buys_all_k − sells_all_k > 0`) and the secondary arm as `net_lam_k > 0`
(clarified 2026-09-13 with the §1.2 correction; nothing about H2 had been computed).

Reference price at the first (only) tick is `price_end_{k−1}` — named explicitly, because with a
single-exit base there is no previous chunk. This is a substitution the target's data does not cover.

**Power, stated before the result:** v3's unconditional hold curve moves **+0.000 ± 0.005 from
k = 5 to k = 6 on n = 576** (`EXIT_VARIANTS.md` Finding 2 — this is the `k → k+1` step at the
curve's peak; the `k → k+2` step on the same curve is **−0.006**). H2's effect is a
*conditional-subset* difference and is **not** bounded by that number in either direction; the
unconditional curve is quoted only to show the scale of fixed-k differences this dataset can
resolve. This study may simply lack the power to separate H2, and **that is a legitimate and
expected outcome**, not a failure to be searched around.

### 2.2 Base policies, named now

The first draft said "the class default of `MATH_ENGINE_V3.md` §4.1", which is not a unique policy —
§4.1 has nine rows, five of which have no fixed-k hold at all, and it has no venue dimension. H2 is
therefore **restricted in writing to the cells whose §4.1 default is a hold**, with the base named
from `EXIT_VARIANTS.md`'s vocabulary as a **pure** policy carrying **no fill rule** (no quick chunk,
no `G < 0.5 → s+1` leg), so that H2 and H3 cannot confound:

| Cell (pump_curve only) | Base policy B |
|---|---|
| lane C, class good | `hold_6` (pure) |
| lane C, class unknown | `hold_6` (pure) |
| lane W, hot × active ≥ 2 SOL | `hold_7` (pure) |

Cells whose §4.1 default is the flip or the flow (lane C `mid`, lane C `bad`, lane W cold 2–3 SOL)
carry **no H2 test**, because there is no hold to extend.

---

## 3. The confirmation hypotheses (H3–H5)

From `MATH_ENGINE_V3.md` §6.4. **These are descriptive confirmations. They may not change the live
engine on their own**; they exist to tell us whether the v3 gates still hold.

- **H3 — the G rule is conditional.** Selling at `s+1` on `G < 0.5` pays only where G is observed;
  applied blanket it cost −0.019 per SOL on lane C good.
- **H4 — the creator class gate holds** (`good` positive, `bad` negative at position 1).
- **H5 — the hot flag still separates** (hot − cold ≈ +0.07 to +0.12 per SOL, paired within context).

Each is reported as a point estimate with its clustered SE and n. A confirmation "passes" if its sign
matches the v3 prediction and the v3 point estimate lies inside its 2-clustered-SE interval.

### 3.1 Wallet-list confirmations (W0–W3), added 2026-09-13

Added before the five-day dataset is complete, after one forward look on rows 2026-09-10 01:32 →
2026-09-13 08:00 UTC (`crowd_forward_check.py`, beside this file). Like H3–H5 these are
**confirmations**. They govern the wallet follow list (since 2026-09-13 10:13 UTC the scorer's own
wallet gates, `score::WALLET_GATES_DEF`; `pump_scorer/sidecar/crowd_filter.py` re-derives them
independently from the rows as an audit), not the
exit engine, and none may change the live engine on its own. They answer the user's question of
2026-09-13: does a wallet that buys into an already-hyped coin (FOMO) add anything, and does a wallet's
own profitability matter?

Definitions, fixed now:

- **Excess (crowd-adjusted edge)**: a wallet trigger's 1 SOL flip at position 1 (`sim["1"]["1"].flip`)
  minus the mean flip of every *other* wallet's lane-W trigger in the same cell: activity in
  [s − 5, s] (`pre_uniq_5` 0 / 1–2 / 3–5 / 6+) × trigger size (0.5–1 / 1–2 / 2–3 / 3–5 / 5+ SOL) × mint
  age (1 / 2 / 3–5 / 6–20 / 21–300 / > 300 slots / unknown). `pump_curve` SOL rows only, age-0 rows
  out, holder-reward rows out per §4.2. A wallet's figure is the mean of its per-mint means.
- **Own entry**: the wallet's own buy sold whole into the curve at the end of s + 20 (1.25% fee each
  side), per SOL paid; per-mint means first.
- **Busy share**: the share of the wallet's triggers with `pre_uniq_5` ≥ 3.
- **Universe and split**: every wallet with `first_registered_slot` before the dataset's median slot
  (dropped and demoted wallets included, so no survivorship), judged on its triggers after the
  median slot only; ≥ 5 second-half mints to count.

Hypotheses (look values in brackets; wallet-level SEs there ignore shared coins and are too small):

- **W0 — registration carries forward excess.** Universe mean second-half excess > 0
  [+0.065 ± 0.002, n = 1,744].
- **W1 — the crowd-entry habit costs nothing.** Busy share ≥ 0.75 minus < 0.25; predicted ≈ 0
  [+0.060 vs +0.063]. Passes if the 2-SE interval contains 0. If crowd-entry wallets instead sit
  separated below, the filter gains a busy-share gate.
- **W2 — own entries under water predict less excess.** First-half own entry ≤ 0 vs > 0 (≥ 3
  first-half mints); predicted negative [+0.019, n = 97, vs +0.038, n = 313].
- **W3 — creation-slot history predicts less excess.** Any age-0 trigger in the first half vs none;
  predicted negative [+0.036, n = 209, vs +0.069, n = 1,535].

SEs are clustered two-way on wallet and mint (or a mint-cluster bootstrap), which will widen them. W0,
W2 and W3 pass under the §3 rule; W1 passes as stated. A failed W2 or W3 removes that gate from the
filter. A failed W0 means the scorer's registration has no forward value, and the list is not used.

---

## 4. The cell list is closed

The first draft closed the policy list but left the cell list open, which rebuilt best-of-N one level
up: ~9 §4.1 cells × 3 venues × 3 sizes × several positions is up to ~216 applications of a decision
bar, at which point a pure-noise rule passes somewhere with probability ≈ 1.

**The primary cell, named before the data:**

> **lane C × class `good` × venue `pump_curve` × size 1 SOL × position 1.**

H1's verdict turns on that cell alone. It is chosen as the largest-n cell with a hold base
(n = 576 in v3).

**Secondary cells** (reported with margin, clustered SE, n and discordant share — carrying **no**
adopt decision): lane C `unknown` and lane W hot × active ≥ 2 SOL, both on `pump_curve`, at size
1 SOL, position 1.

**Every other cell — every other size, position, class, and both non-pump venues — is exploratory
under §6.**

### 4.1 Venue scope

The skip rule was derived on the target's pump.fun SOL-quoted bonding-curve dataset
(`_meta.window_utc` 2026-09-01/02, 2,200 positions). It was **never measured on LaunchLab or on
custom-quote curves**. Therefore:

> **H1 and H2 are confirmatory on `pump_curve` SOL-quoted rows only. On `pump_curve_custom_quote`
> and `launchlab` the rule has no derivation; those arms are exploratory under §6 and cannot change
> the live engine.**

### 4.2 Pre-registered exclusion: holder-reward coins

Added 2026-09-12, before any outcome on these rows was examined. From about 15:24 UTC on
2026-09-12, pump.fun offers "holder rewards coins" (`is_holder_reward`). On those coins the recorder
mis-attributes the launch: the row's `creator` is a per-coin stand-in rather than the launcher, so
the dev buy reads as absent, the creator class reads "unknown", and the real dev's own trades are
counted as outside flow (`recovered/RESUME_STATE.md`, "A REAL SCORER BUG"). The per-slot vectors
store totals, not per-wallet trades, so these rows cannot be repaired. Therefore:

- Every pump.fun row (both `pump_curve` and `pump_curve_custom_quote`) is labelled from byte 124 of
  its BondingCurve account — the row's `pool`, or when `pool` is null the curve PDA derived from the
  mint (seeds `["bonding-curve", mint]`, validated 40/40 per venue) — **before any outcome is
  computed**. The rule is validated on both venues and both curve layouts against the create event's
  own flag and against the coin's trades (`holder_rewards_bps` > 0), with no disagreement once every
  coin is labelled directly. Labels are computed per coin at analysis time, never inherited from a
  list made earlier: coins keep launching, and an unlisted coin is not a normal coin.
- Scale, for the record (rows written 15:24 → 18:05 UTC on 2026-09-12): holder-reward coins are
  69.4% of pump.fun rows; on the confirmatory `pump_curve` venue they are 28.5% of launch rows and
  39.6% of wallet-trigger rows, so the confirmatory set shrinks from that time but survives.
- **Holder-reward rows are excluded from every confirmatory figure (H1–H5).** They are reported
  separately — count and share per day — and any result computed on them is exploratory under §6.1.
- The scorer was fixed on 2026-09-12 at 18:39:47 UTC (rows schema v5). The pre-fix holder-reward
  rows (15:24 → 18:38 UTC, 19,215 rows) were moved to `out/rows_quarantine/holder_rewards/` before any
  outcome was computed; the originals are kept there. A post-fix row on a holder-reward coin is
  admissible only when `is_holder_reward` is true **and** `creator` is a real wallet. A row whose
  `creator` is the zero key `11111111111111111111111111111111` — a holder coin first seen through a
  trade, i.e. launched before the fix or dropped from memory — is excluded like the pre-fix rows.
- On `pump_curve_custom_quote` rows, `dev_buy_sol` (and therefore `dev_bucket`) is in the quote
  asset's units, not SOL. It is recomputed in SOL from the row's price block before any custom-quote
  figure is produced. `pump_curve` rows are unaffected.

---

## 5. Analysis protocol

1. **Split by time, not at random** — median slot of each row-set, derive on the earlier half, score
   on the later half (§0). Regime drift is the threat model; the target's own operator retuned its
   ladders *inside* a 48-hour window.
2. **Never pool venues**, and never pool a confirmatory venue with an exploratory one.
3. **Clustered SEs everywhere** (§0); report the iid SE only where the two are being compared.
4. **Tie sets at 2 clustered SEs**, reported as a set, never as an argmax.
5. **n, clustered SE and the discordant count on every figure.** A cell below **30 discordant rows**
   in the held-out half — rows on which the two arms actually differ — is provisional and enters no
   ranking. Rows where no tick ever trips the trigger contribute an identical 0 to both arms and are
   **not** informative; counting them was a defect of the first draft.
6. **Censoring is specified in advance.** With the fire slot clamped to `min(k + 1, H)`, H2 is
   uncensored by construction. Any exploratory arm with a longer cap must report `n_censored` and the
   censored share per cell, because deferral is triggered by exactly the rally condition — so
   whatever is done at the horizon *is* the estimator.
7. **The comparison list is closed**: H1, H2, H3–H5 and the named base policies of §2.2. Adding an
   arm after seeing the data makes it exploratory (§6).
8. **Agents are for refutation, not breadth.** Fan-out attacks a finding from independent angles;
   it never widens a search over strategies.

---

## 6. The decision rule

**Adopt into the live exit engine only if, in the primary cell of §4:**

- the effect is **positive in the derive half**, and
- in the **held-out** half it clears a **sign-flip permutation test at family-wise α = 0.05**
  (1,000 draws, statistic = the max paired *t* over every arm searched, per §0), and
- it rests on **≥ 30 discordant rows** in the held-out half.

With a single pre-declared primary cell this is a family-wise false-adopt probability of **0.05**.
The first draft's bar — "positive in both halves and > 1 SE in the held-out half" — has a per-cell
false-positive rate of **7.9%**, which across a 24-cell grid adopts a pure-noise rule somewhere with
probability **0.86**. That is the defect this section exists to fix.

**A tied or negative result is a publishable outcome** and will be written down as such. Reporting
"the mechanism is not detectable at this sample size" is a successful study.

### 6.1 What may not be claimed

Anything outside §2–§4's named hypotheses and cells is **exploratory**: it may be written down, it
may motivate the *next* recording, and it may **not** change the live engine without its own
out-of-sample confirmation on data collected afterwards. This includes cap = 2, the non-affiliated
flow arm, every non-pump venue, every other size and position, and any policy invented during the
analysis. Exploratory results are reported in a separate section and never with the same visual
weight as a confirmatory one.

---

## 7. What changed from v1, and why

| # | Finding | Change |
|---|---|---|
| F4, F7, F9, F13 (fatal ×2) | `B` was a single-exit hold, so "previous chunk", "next tick" and "2 consecutive deferrals" had **no referent**. H1 was vacuous or silently redefined. Base `B` was also not unique — §4.1 has no venue axis and five cells with no hold. | Mechanism promoted to primary (§2); policy test restated as a single-decision extension with the reference price named (§2.1); base policies tabulated per cell, pure, no fill rule (§2.2). |
| F12 (fatal) | The rule's entire measured support is the **TWAP arm**, which v1 admitted it cannot test at H = 20 — so v1 privileged a hypothesis on evidence it could not reach. No PnL was ever attached to the rule. | §1 restates the provenance honestly; "privileged" framing dropped; mechanism test substituted. |
| F1 (fatal) | The adopt bar did not control the false-positive rate (0.86 across the grid) and used 1 SE in two contradictory roles. `RATIO_TEST.md` had already solved this and v1 fell below that standard. | §0 adopts the established standard; §6 uses sign-flip permutation at family-wise 5%. |
| F2, F10 | Cell list open, no primary cell, H2–H4 had no pass/fail criterion. | §4 closes the cell list and names one primary cell; §3 gives the confirmations explicit criteria and bars them from changing the engine. |
| F3 | The ≥ 30-row floor counted uninformative rows; the SE computation was unspecified. | §5.5 requires **discordant** rows; §0 specifies clustered CR1 and permutation. |
| F5 | Flow quantity silently substituted (all-wallet → non-affiliated). | §1.2 names the substitution and pre-registers all-wallet as primary. |
| F6, F11 | Deferral cap `2` was `[design]`, presented as measured, and evidence supports 1. | §1.1 re-tags it and sets the cap to **1**; cap 2 is exploratory. |
| F8 | §1.3's horizon arithmetic was **wrong**: several of the target's ladders already exceed T+20 with zero deferrals, and censoring was unspecified. | §7.1 below; censoring fixed by clamping (§2.1, §5.6). |
| F14 | The venue axis reintroduced best-of-N on venues the rule was never derived on. | §4.1 restricts confirmatory status to `pump_curve`. |

### 7.1 The horizon, corrected

v1 claimed the short ladders "fit inside H = 20". Measured per-family offsets from
`exit_engine.exit_classes` say otherwise:

| Family | Tick offsets (p50) | Inside H = 20? |
|---|---|---|
| quick, then rest-all-early | 0–2, then 10 (p90 15) | yes |
| dump | 2–7 | yes |
| late60 | 11, 15.5 | yes |
| quick, then sell-60 + moonbag | 11, +5 | at the median; p90 (17.6 + 13.8) **no** |
| 40late (40/20/20/20) | 7, 13, 18.5, **28** | **no** |
| TWAP | 10, 19, **28, 39, 49, 58** | **no** |
| 20×5 / 17×5+15 | 13, 20, **28.5…** / 18, **27…** | **no** |

So H = 20 covers the quick, dump and late60 families and the median path of 35/60/rest; it does not
cover 40late, TWAP or the long ladders. **This does not change the recommendation to leave the
running recorder at H = 20**, because H1 as now specified is a forward-return test computable
entirely within `k ≤ 20 − h`, and H2 is clamped to be uncensored. It does mean the long-ladder arm of
the rule is **untestable on this dataset and is not claimed** — and that a future recording aimed at
it should start at `--horizon 38` (the flag maximum; 60 requires changing `MAX_HORIZON` and a
rebuild).

---

## 8. Provenance

- Skip rule and exit-engine figures: `math_engine_blueprint.json` → `exit_engine`;
  `ANALYSIS_REPORT.md` §7 (target's 48 h, pump.fun SOL curves, 2026-09-01/02).
- Statistical standard: `docs/study_v3/RATIO_TEST.md`.
- v3 baselines, tie sets, caveats: `MATH_ENGINE_V3.md`, `STUDY_V3_RESULTS.md`, `EXIT_VARIANTS.md`.
- Row schema, flow units, `H = 20`: `docs/study_v3/SPEC.md`.
- Test set: five days from 2026-09-11 17:52 UTC, rows v4 / checkpoint v9, three venues.
- Red-team record: 20 agents, 5 lenses, 14 confirmed findings (`redteam_findings.md`).

### 8.1 Interim looks and corrections after registration (logged)

Disclosed so the confirmatory analysis can be read against them. None of them changed a hypothesis,
a constant, a cell or a decision rule.

- **2026-09-13 ~10:50 UTC — W2 in effect.** A read-only investigation of the `buys_tops` gate split
  lane-W rows at the median slot (2026-09-11 09:41 UTC) and compared second-half crowd-adjusted
  excess of wallets with first-half own entry ≤ 0 against > 0: −0.034 ± 0.006 among wallets that
  pass every other gate (wallet-level SE, which §3.1 says understates the uncertainty). The second
  half is almost entirely test-set rows, so this is an early look at W2. No gate was changed on it;
  W2 is evaluated at the end of the run exactly as §3.1 specifies, with two-way clustering.
- **2026-09-13 ~10:50 UTC — H1.** A script in the same investigation printed interim H1a/H1b point
  estimates once on test rows. They were not used and were redacted from the scratch copy. The same
  pass printed own-entry descriptives on test rows (share > 0 = 0.473, mean +0.022).
- **2026-09-13 — §1.2 correction** (all-wallet flow is `buys_all_k − sells_all_k`, not
  `buys_lam_k − sells_lam_k`) and the matching clarification in §2.1. Made before any confirmatory
  analysis and not informed by any H1 or H2 result.
- **2026-09-14 ~09:00 UTC — declared BEFORE looking: a follow-list-restricted, continuous
  0-to-90-slot look at H1's two triggers.** Requested by the user. Two departures from the registered
  design, both of which make this **exploratory** under §5.7 and §6.1, not confirmatory:
  (i) the universe is restricted to the wallet follow list rather than the registered cell list, and
  (ii) the measurement runs continuously over k = 0..90 by joining each row's slots 0-20 to its tail's
  slots 21-90, whereas H1 as registered is computable on the 20-slot rows alone.
  To avoid the circularity of scoring a list on the same rows that selected it, membership is taken as
  `first_registered_slot` before the dataset's median slot - including wallets since dropped, demoted
  or gate-rejected, read from `registry_archive.jsonl` as well as `registry.json`, so there is no
  survivorship - and only triggers after the median slot are scored. The naive same-sample version is
  computed alongside purely to show what the bias is worth. **This look may not change the live engine,
  and the confirmatory H1/H2 verdicts at the 2026-09-16 stop are computed exactly as §2 specifies,
  independently of anything found here.** Tail coverage is ~3 days against the rows' 5.7 and excludes
  broken (~1%) and gap-voided tails; both are selection effects and are reported with every figure.
- **2026-09-14 ~10:30 UTC — what that look found, logged because it has now been seen.** Result and
  script preserved at `docs/study_final/interim_skip_edge/`. **All 105 separated non-provisional
  split-arm cells were negative and none positive** (lane W 62/64, lane C 43/48, all four triggers,
  every band and horizon; 128 cells, 16 provisional). **The sign is NOT interpretable and is not
  treated as evidence about H1**: every trigger conditions on a recent up-move or recent net buying, so
  forward return is measured from a locally elevated price, and uniform negativity is equally
  consistent with ordinary post-impact mean reversion as with an inverted rule. **The design has no
  reversion control.** Magnitude is likewise not identified — the same cell reads −0.0708 ± 0.0045
  cluster-weighted, −0.0062 ± 0.0026 slot-pooled and −0.1259 ± 0.0048 discordant-only, a ~20x spread
  driven by a weighting choice that the adversarial review missed entirely. Tie sets: lane W is the
  singleton `{H1a_all_cum}` — the primary all-wallet trigger separates as the **most negative**, not
  the best; lane C is undistinguishable, 11 of 16 tie sets containing every live trigger. Tail coverage
  at run time was **18.6%** (rows 104.9 h, tails 19.5 h), not the ~3 days projected for the stop.
  **A reversion control is hereby the pre-registered hypothesis for the NEXT recording**, not for this
  one. Nothing here changes H1/H2, whose confirmatory verdicts at the stop are computed per §2 alone.
- **2026-09-14 ~11:00 UTC — ESTIMAND CORRECTION to the entry above, raised by the user.** That run
  measured the **H1 mechanism** estimand (does the trigger predict forward return, comparing slots
  where the condition holds against slots where it does not) and **NOT the H2 policy** estimand
  (does deferring the base exit by one slot beat not deferring, on the same row). These are different
  quantities and a negative H1 does not mechanically imply a negative H2:
  (i) H1 is a **between-condition** difference across different populations of slots, while H2 is a
  **within-row** difference between two exit policies, so the generic post-pop price decay that
  contaminates H1 largely cancels in H2 — the base policy sells into the same decay;
  (ii) H2 is bounded by construction to **one deferral of +1 slot**, clamped to `min(k+1, H)`, so its
  effect lives at the scale of a single-slot hold difference — §2.1 quotes the unconditional curve
  moving **+0.000 ± 0.005 from k = 5 to k = 6 (n = 576)** — whereas the interim run reported
  −0.0062 to −0.1259 per SOL, i.e. **1x to 25x that scale**, which is itself evidence it was not
  measuring the policy.
  **H2 has still never been computed** (§2.1 records that nothing about H2 had been computed as of the
  §1.2 correction, and the interim run computed trigger variants, not policies). It is computable on
  the rows alone within H = 20 with the base policies named in §2.2, and it is **deliberately left
  uncomputed until the stop**, because H2 is a confirmatory hypothesis and an early look would burn it.
  The standing caution from §2 still holds in the other direction: *"if the mechanism is absent, no
  policy built on it can work"* — but the interim H1 estimate is itself uninterpretable, so it
  establishes neither presence nor absence.
- **2026-09-14 ~11:30 UTC — declared before looking: a full POLICY replay of the target's exit
  families with and without his skip rule, on follow-list triggers, over slots 0-90.** Requested by
  the user in plain terms (`TAILS_ANALYSIS_PLAN.md` §1a). This is the comparison the user has wanted
  all along: base exit versus base + skip, on the same trade, at 1/2/3 SOL. It is **exploratory** on
  partial data (tails cover ~20 h at run time), restricted to the deployed follow list (circular by
  construction; a registered-before-median split is reported beside it), and it may not change the
  live engine. It differs from §2.1's H2 in three ways, all stated now: the full chained-tick ladders
  rather than a single +1 deferral; the user's uncapped "until the buying fades" arm beside the
  capped ones; and the target's decoded schedules as bases rather than the pure holds of §2.2. The
  confirmatory verdicts at the stop are unaffected and computed per §2 and §6 alone.
- **2026-09-14 ~13:30 UTC — what the policy replay found, logged because it has now been seen.**
  Artifacts preserved at `docs/study_final/interim_exit_replay/`. 4,566 follow-list trades replayed
  over 91 slots on ~21 h of tails (64,958 joinable in-scope rows), 18 exit families x 3 deferral caps
  x 2 flow windows x 2 protections x 3 sizes x 2 positions x 3 universes; the pricing reproduced the
  rows' own stored flip/hold/ladder figures on 18,000 comparisons with 0 mismatches.
  **Result: adding the target's skip rule to his own schedules adds nothing separable in the positive
  direction at this sample size.** Of 639 rankable cells (faithful base, 1 SOL, position 1, all-wallet
  flow), 5 separate above zero and 122 below, against ~32 chance separations expected under no effect.
  The five positives are one-extra-slot effects on our own reference holds (flip cap 1: +0.0035 ±
  0.0026 SOL/SOL, 704 discordant) and **none repeats at 2 SE on the non-circular universes**. Nothing
  on the target's families (twap, 17x5+15, 20x5, 40late, quick, dump) separates above zero on any
  universe, window or cap. Where the rule separates it is negative: lane C uncapped (hold5 −0.060 ±
  0.029, quick40 −0.038 ± 0.023), quick on W under caps (−0.007 to −0.014) — same sign on deployed,
  deployed-2h and split, so not circularity. Position 2 and 2/3 SOL move every figure by < 0.003.
  **Two findings about the design, not the rule:** (i) the uncapped since-previous-chunk arm ("hold
  until the buying fades") is mostly the slot-90 clamp — 1,090 of 1,306 twap trades censored — because
  a cumulative flow sign locks and never releases; it measures hold-to-90 minus the ladder. The
  per-slot flow window censors 532/1,306 and its diffs shrink toward zero. A "buying fades" rule needs
  a decline criterion, not a sign. (ii) **The base schedules earn +0.079 to +0.099 SOL/SOL on the
  deployed (circular) list but only +0.014 to +0.027 on the registered-before-median list: the
  deployed follow list is flattered about 5x by having been selected on these rows.** That is the most
  consequential number in the run and it is about the list, not the skip rule; W0 must be read with it.
  Not replayed: the target's adaptive checkpoints (fixed p50 clocks only). Exploratory; changes nothing
  in the live engine; the stop's verdicts are computed per §2 and §6 alone.
- **2026-09-13 09:58 and 10:13 UTC — scorer wallet gates went live.** The rows are unchanged by them
  (same 105 / 104 keys per lane, schema v5; the rows' prior facts read the unfiltered wallet ring;
  rejected wallets' triggers are still recorded). The study uses every row since 2026-09-10 inside
  the windows above; check at the end that `wallets_evicted` is still 0.
- **2026-09-13 — H2 definitions fixed by the exit engine** (`pump_scorer` `src/exit_engine.rs`, built
  and tested on synthetic outcomes only; no row was replayed). (a) The cap-2 secondary arm's second
  evaluation of a deferred chunk keeps the first chunk's reference at `price_end_{k−1}` (the slot
  before the chunk first came due); it is not re-based to `price_end_k`. With the primary cap of 1
  the two readings coincide. (b) When slot `k−1` was never observed, the price trigger is not
  evaluated for that chunk and only the flow trigger can defer it. (c) The all-wallet flow is taken
  at the recorder's 1e-6 SOL rounding, exactly as §1.2 reads it off the rows.
- **2026-09-13 — 90-slot tail records added, before any exist.** From the swap that installs them,
  every trigger also gets a separate tail record (slots 21-90 after the trigger), joined to its row
  by lane, mint, slot and lead. The rows themselves, their fields, their evaluation at s + 20 and
  everything H1-H5 and W0-W3 read are unchanged, so **every confirmatory analysis stays at k ≤ 20
  on the rows exactly as registered**. Tail data is **exploratory under §6.1**: it covers only part
  of the test set, and no confirmatory claim may rest on it. Its uses (the target's long ladders,
  the skip rule with more than one deferral, each tracked wallet's own profit to slot 90) get their
  own written analysis plan before anyone looks at tail outcomes.

- **2026-09-16, after the stop, instrumentation (no outcome data read):** transaction version 1 found
  absent from the recording from ~09-15 06:00 UTC (`TX_VERSION_1_BLINDNESS.md`). Handled as a coverage
  flag on that window and a sensitivity rerun on the window before it; no hypothesis, cell or decision
  rule changes.

- **2026-09-16 23:35 UTC — the confirmatory analysis starts.** Stop report read: Problems 1 (the
  price sidecar's late exit, cosmetic), Integrity verdict PASS, eviction 0/0, 1,370,337 rows, 789,235
  tails, 100% join. Reading order of `START_HERE.md` followed. Nothing in §2–§6 changes. Declared before
  any outcome is read: (i) the confirmatory row set is the pre-declared five days, 2026-09-11 17:52 →
  2026-09-16 17:52 UTC; rows before it (the v3-era recorder from 09-10 01:32) serve only as prior history
  for wallet features and are reported as a sensitivity, never as outcomes; (ii) the in-scope median slot
  (trap 2) is computed after the scope filter on that window; (iii) the crowd baseline for W0–W3 is built
  from the second-half in-scope lane-W rows themselves, leave-own-wallet-out, with the all-rows baseline
  of `crowd_forward_check.py` as a sensitivity; (iv) the hourly coverage series and the version-1 blind
  window (09-15 06:00 → stop) are carried as flags and every headline is rerun on the clean period
  (09-11 17:52 → 09-14 16:00) and on the pre-v1 period; (v) the follow-list snapshot embedded in every
  list-restricted figure is `study_archive/state/follow_list.json`, generated 2026-09-16T17:52:15Z, slot
  447583931, 500 entries. The target-behaviour study (Part B of the session brief) is exploratory
  reverse engineering under §6.1 and `TARGET_EXIT_TRIGGER_PLAN.md`; its candidate lists are declared in
  `results/STUDY_PLAN.md` before his transactions are joined to the recordings.

- **2026-09-16 21:31 UTC — session 2 (the client crashed at 21:28 UTC; the analysis resumed from disk).**
  Nothing in §2–§6 changes. Two data-handling rules added while looking only at his transactions, not at
  outcomes: (i) a landed sell that closes the token account with keep 0 is a full dump (share 1.0; 3,329 of
  his sells, `docs/DECISIONS.md` 26); (ii) his exit types are replayed on our tails one by one plus a
  lane-weighted mix, because our triggers carry no signal id (decision 27). The B.4 fetch of the 260
  uncovered positions is deferred behind the report (decision 28) and is not part of any confirmatory figure.
