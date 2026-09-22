# Skip-rule edge over k = 0..90, follow-list restricted — full pass

**Status: full corpus pass. EXPLORATORY.** Declared before looking, `PRE_REGISTRATION.md`:371-393
(§8.1) and §6.1. It may not change the live engine, and the confirmatory H1/H2 verdicts at the
2026-09-16 17:52 UTC stop are computed independently of anything here. The recording was **still
running** while this ran — this is an interim look on partial data.

- Script: `skip_edge.py` (this directory). Phases `scan` → `measure` → `report`.
- Outputs: `scan.json`, `measure.json`, `RESULT_TABLES.md` (full 480-cell grid), `measure_full.log`.

---

## Bottom line — a null result

**No interpretable edge is established.** Three statements survive the full pass:

1. **The direction is consistent and negative.** Every one of the **105** separated non-provisional
   split-arm cells is negative — lane W 62 of 64, lane C 43 of 48, all four triggers, every band and
   every horizon. **Not one separated cell is positive.** Taken at face value that says the skip
   rule's triggers predict *lower* forward return, i.e. the momentum-hold is backwards.
2. **But that sign is exactly what mechanical mean reversion produces, and this design has no
   control for it.** All four triggers select slots where price has just risen or buy flow has just
   been positive, so forward return is measured *from a locally elevated price*. A negative forward
   return measured from such slots is the expected microstructure artifact. **Separating a real
   reversal from post-impact reversion needs a reversion control this study does not have.** That
   control is the thing to pre-register for the next recording; until then statement 1 must not be
   read as "the skip rule is backwards".
3. **The magnitude is not identified.** On one cell (`W·rows·H1a_all_cum·h=5`) defensible estimators
   span an order of magnitude: cluster-weighted **−0.0708**, slot-pooled **−0.0062**, discordant-rows-only
   **−0.1259**. Across non-provisional cells the cluster-weighted / slot-pooled ratio has median
   **4.63×** (p10 0.92, p90 12.11). **No figure here should be quoted without naming its estimator.**

**What the review predicted vs what the data said.** F13 (the k confound) was real but *small*:
k-demeaning moved the estimate by a median of **4%** (p90 21%), not "the single largest correction".
F3/F12 (discordant-row conditioning) was real and larger: median **1.79×** inflation (p10 1.22,
p90 2.63). The dominant sensitivity was **neither** — it was cluster-equal weighting vs slot
weighting, which **no finding raised**. The k-stratified estimate tracks the pooled one (median 18%
apart), confirming they are one family and the cluster-weighted figure is the outlier.

**The one separation that holds.** On lane W every tie set is the singleton `{H1a_all_cum}` — the
pre-registered **PRIMARY** all-wallet cumulative-flow trigger is separated at 2 clustered SEs from
the other three, and it is the **most negative**, not the best. With median **K = 884** mints on lane
W the SEs are small enough that separation is cheap, so this is a claim about ordering and direction
only. On lane C (median **K = 45**), **11 of 16 tie sets contain every live trigger** — there the
four triggers are not distinguishable at all.

---

## 0. What changed since the build phase, and why

A review raised 21 findings against the first build. **I verified each one against the script and
the data before changing anything. None of the 21 was wrong on the code**, but one was wrong about
its *reachability* (F20 below) and one was wrong about *whose* claim it was (F7). Everything else
was confirmed and is fixed. Two of them changed the numbers materially rather than cosmetically.

| # | Finding | Verdict | What it was worth |
|---|---|---|---|
| F1 | Lane C's "≥ 5 second-half mints" filter counted the **cluster** (= the creator itself), not the mint | **Confirmed, fixed** | Decisive. Max distinct clusters per creator = **1**, max distinct mints = **11**; **0** creators could ever clear the floor vs **8** in a 1.4 h window. Lane C split membership went **0 → 80**. The old run would have reported "lane C has no data". |
| F2 | Cumulative flow is sign-locked long before k = 21, so the tails band had no contrast | **Confirmed, fixed** | Mechanism evidence from the **bounded matched-window test** (2 row + 2 tail files, median overridden — *not* full-pass numbers): `split\|C\|tails\|H1a_naff_cum` had 2,665 firing slots, **0** non-firing, K = 0. Adding the trailing-5-slot trigger (the target's rule is "since the previous chunk", `PRE_REGISTRATION.md`:44-45) turned the same cell into K = 15, 30 discordant rows. Full-pass values are in §4. |
| F3 / F12 | Headline conditioned on rows crossing the trigger boundary, discarding ~56% of in-arm rows | **Confirmed, fixed** | Now three estimators side by side; the discordant-only one is demoted, not deleted. **Full pass: it inflates the estimate by a median 1.79×** (p10 1.22, p90 2.63). It does *not* flip the sign — a sign flip appeared only in the bounded test and did not survive (0 of 128 cells disagree in sign with both separated). |
| F4 | Split vs naive differed in **time window** as well as membership | **Confirmed, fixed** | Added a third arm `naive_late` = current follow list restricted to `s > median`, isolating membership from period. |
| F5 | `to_end` compares systematically different holding lengths between arms | **Confirmed, fixed** | Removed by k-demeaning: within a fixed k the horizon length is identical by construction. |
| F6 / F14 | H1a used `net_lam_k`, the **secondary** arm, unlabelled | **Confirmed, fixed** | `PRE_REGISTRATION.md`:75-77 makes `buys_all_k − sells_all_k` primary. Both now computed; `buys_all_k`/`sells_all_k` are present on **rows and tails alike**, so the primary was always available. Flow is summed in **micro-SOL integers** so "a flow that rounds to 0 counts as ≤ 0" is exact. |
| F7 | Tail coverage overstated ~4× | **Confirmed, fixed — but misattributed** | Measured: rows span **104.9 h**, tails **19.5 h** = **18.6%**, not ~53%. The "~3 days against 5.7 / ~54%" in `TAILS_ANALYSIS_PLAN.md`:41-43 is a *projection to the 2026-09-16 stop*, which is defensible; the build-phase RESULT.md restated it as a fact about interim data, which is not. |
| F8 / F19 | Median computed over **all** rows including excluded venues | **Confirmed, fixed** | Not cosmetic: all-rows median 446,399,085 vs in-scope median **446,242,971** — a **156,114-slot (13.7 h)** shift in the derive/score boundary. `PRE_REGISTRATION.md`:273 says "median slot of each row-set". |
| F9 | Membership conditions on second-half activity (survivorship) | **Confirmed** — pre-registered, so kept | Disclosed in §6 below instead of changed. |
| F10 | Promised `report` phase did not exist; no tie sets computed | **Confirmed, fixed** | `report` phase added; renders the full grid at 2 clustered SEs. |
| F11 | Membership ignored the registry **role** | **Confirmed, fixed** | Roles are now a union bitmask; lane W needs a `wallet` registration, lane C a `creator` one. **25** dual-role addresses in the universe, **5** in the follow list, **17** role conflicts between registry and archive. |
| F13 | Firing/non-firing slots compared across different k, with no k control | **Confirmed, fixed — but the effect was small** | k-demeaned headline + a k-stratified point estimate. **Full pass: k-demeaning moves the estimate by a median of only 4%** (p10 0%, p90 21%). The finding predicted "the single largest correction"; it was the *smallest* of the three. Its stated signature — the effect scaling with horizon — persists *after* demeaning, so that scaling is not diagnostic of a k confound: log returns accumulate with h under a real per-slot effect too. |
| F15 | H1a evaluated at k = 0, the wallet's own entry slot | **Confirmed, fixed** | `PRE_REGISTRATION.md`:94 defines H1 over k in `1 … H−h`. All triggers now start at k ≥ 1. |
| F16 | Censoring discarded silently, violating §5.6 | **Confirmed, fixed** | `n_censored` and the censored share are now reported per cell **and per condition** (`PRE_REGISTRATION.md`:283-286). |
| F17 | Lane W clustered on mint only; SE not CR1; provisional gate keyed on rows | **Confirmed, fixed with a caveat** | Added a wallet-clustered SE for lane W, a CR1 correction on the pooled SE, and a provisional gate on clusters as well as rows. **Caveat: `se_twoway_upper` = max(mint SE, wallet SE) is a conservative proxy, not the Cameron-Gelbach-Miller two-way estimator**, which needs the intersection term. |
| F18 | Duplicate tails double-counted; row join-key collisions overwrote | **Confirmed, fixed** | Both now detected, skipped and counted. |
| F20 | `quote_is_sol` untested when the `venue` key is absent | **Confirmed in code, NOT REACHABLE on this corpus** | The 202,887 rows with no `venue` key are **exactly** the 202,887 rows with no `quote_is_sol` key — the two arrived in the same schema version, so there is no row the old test could have let through. Fixed anyway; the counter proves it. |
| F21 | Null conflated with zero in packing | **Confirmed, latent** | A null flow slot now makes cumulative flow *unobserved* from that slot on rather than "no flow". No null price or flow slots were observed in sampling. |

---

## 1. How it streams and bounds memory

The box has ~1.2 GB free, swap full, and a live scorer holding ~712 MB. `out/` is read-only.

- **One file open at a time, one line in memory at a time.** No file is slurped; the 767 MB
  gzipped row corpus never lands in RAM.
- **The accumulator is the one structure that scales with the corpus**, so it is a flat
  `array.array('d')` behind an int→int dict index (~184 B/entry) rather than Python lists of floats
  (~480 B/entry, which would have been ~600 MB at this corpus size and would have breached the
  floor). The `scan` phase computes the **exact** accumulator projection before `measure` runs.
- **MemAvailable re-read every 2,000 lines**, abort below **400 MB**, nothing written on abort.
  Hard caps abort rather than thrash. `--arms` shards the measure by arm if the projection is ever
  too large — it was not needed here.
- Passes are **strictly sequential**; never two data passes at once. Run under `nice -n 19 ionice -c3`.
  No cargo, no compiles, no network.

## 2. Scope, universe and the split (full corpus)

| Quantity | Value |
|---|---|
| Row files / tail files | 96 / 19 |
| Rows read (`scan` pass) | **725,420** |
| Rows read (`measure` pass, ~9 min later) | 725,830 — **the live scorer appended 410 rows between the two passes**; the measure counters (437,553 in scope, 48,485 holder-reward) exceed the scan's for the same reason. Membership and the median come from the `scan` snapshot, so the extra rows are scored but never selected on. |
| `pump_curve` / `launchlab` / `pump_curve_custom_quote` | 503,446 / 136,819 / 85,155 |
| Rows in scope | **437,365** (lane W 407,487 · lane C 29,878) |
| Excluded: holder-reward | 48,377 |
| Excluded: unlabelled (create never seen) | 16,569 |
| Excluded: zero-key creator | 1,135 |
| In the unlabelable 09-12 15:24→18:38 window (kept, counted) | 5,576 |
| Rows whose subject is a known address | 91,980 |
| Corpus slot range | 445,759,199 → 446,953,444 (~2026-09-10 01:32 → 09-14 10:26 UTC) |
| **Median slot used (in-scope row-set)** | **446,242,971** (~2026-09-11 20:02 UTC) |
| Median over all rows (rejected, F8) | 446,399,085 (~2026-09-12 09:45 UTC) — 13.7 h later |
| Universe (registry ∪ archive, with `first_registered_slot`) | **3,057** (registry 1,080 · archive 2,177 · 25 dual-role) |
| Registered before the median | 2,273 |
| Eligible (lane, subject) pairs at ≥ 5 second-half mints | **1,605** (W 1,503 · C 102) |
| **Split members** | **1,233** (W 1,153 · **C 80**) |
| Naive members (deployed follow list) | 500 entries → 495 unique → 306 W + 194 C role-keys |
| In-arm rows | split 29,650 · naive 13,198 · naive_late 5,511 |

`follow_list.json` remains **truncated**: `counts.total` 1,061 but `counts.written` **500**
(`cut_by_top` 561). The naive arm scores the *deployed* list, not the full ranking.

## 3. Method

- **Triggers.** All evaluated at k ≥ 1 only (`PRE_REGISTRATION.md`:94).
  - `H1a_all_cum` — **PRIMARY**: cumulative all-wallet flow `buys_all_k − sells_all_k` > 0, summed in
    micro-SOL integers (`PRE_REGISTRATION.md`:75-77).
  - `H1a_naff_cum` — **SECONDARY**: cumulative non-affiliated `net_lam_k` > 0, integer lamports.
    This is what the task spec directed; it is labelled as the substitution §1.2 names.
  - `H1a_all_w5` — **EXPLORATORY**: all-wallet flow over the trailing 5 slots > 0. Closest to the
    target's actual rule ("since the previous chunk"), and the only flow trigger that does not
    sign-lock past k = 21.
  - `H1b_price` — `price_end_k / price_end_{k−1} ≥ 1.10`, undefined at k = 0 and wherever k−1 has no
    usable price, and then not evaluated.
- **Estimators**, reported side by side because they disagree — that disagreement is the result:
  - `mu_kdemeaned` — **HEADLINE**. Per cluster, mean forward log return on trigger slots minus on
    non-trigger slots, after subtracting the per-(cell, k) mean so the **k main effect cannot
    enter**; then the mean across clusters. Per-mint means first, then across mints.
  - `mu_cluster` — the same without k-demeaning. **The gap to `mu_kdemeaned` is the k confound.**
  - `mu_pooled_cr1` — `PRE_REGISTRATION.md`:96-103 as written: pooled slot-level difference between
    the two conditions, CR1 cluster-robust SE.
  - `mu_rowpaired` — the build phase's within-row paired difference on **discordant rows only**.
    Retained for continuity and explicitly **not** the headline.
  - `mu_kstrat` — k-stratified point estimate, equal weight per k. No SE.
- **Clusters.** Lane W on the mint, lane C on the creator (`PRE_REGISTRATION.md`:24-26). Lanes are
  never pooled; venues are never pooled. Lane W additionally carries a wallet-clustered SE.
- **Provisional** = under 30 discordant rows **or** under 30 clusters (§5.5 plus F17). Provisional
  cells enter no ranking and are marked ᵖ.
- **Tie sets at 2 clustered SEs, never an argmax** (`PRE_REGISTRATION.md`:27, :278). A `*` marks a
  cell whose 2-SE interval excludes 0.
- **Bands**: `rows` (k 0-20), `tails` (21-90), `joined` (0-90), plus `rows_tailsub` — the k 0-20 band
  recomputed on the tail-joined subset only, so the tail selection effect is measured, not assumed.
- **`to_end` is band-relative and is NOT comparable across bands.** It is `20 − k` in the `rows` and
  `rows_tailsub` bands but `90 − k` in `tails` and `joined`, so the identically-labelled `to_end`
  column means a different horizon on different rows of the same grid. Compare `to_end` only *within*
  a band. Within a fixed k the two conditions always share the same horizon length, which is what
  makes the k-demeaned figure safe — it is the raw `mu_cluster` column that F5 contaminates, because
  there the firing and non-firing slots sit at systematically different k and therefore carry
  systematically different holding lengths.

## 4. Results (full corpus)

Run: 96 row files, 19 tail files, 725,830 rows read, 38,490 in-arm rows, 7,109 clusters, 247,520 accumulator entries. Peak RSS **182 MB**, MemAvailable floor **896 MB** (abort threshold 400 MB), 509 s.

`*` = the 2-clustered-SE interval excludes 0. `ᵖ` = provisional (under 30 discordant rows or under 30 clusters) and enters no ranking.

### 4.1 The five estimators agree in sign and disagree in magnitude by up to 12×

Same cells, five ways of computing "the effect". `mu_kdemeaned` is the headline; `mu_cluster` is the
same figure with the k main effect left in, so the gap between those two columns is the k confound;
`mu_rowpaired` is the build phase's discordant-rows-only estimator.

**Read this table for the spread, not for a number.** On full data the five **agree in sign**
(114/128 cells; **zero** cells where two estimators disagree in sign and both are separated). What
they disagree about is **magnitude, by up to an order of magnitude**, and the decomposition is:

| source of spread | size | raised by the review? |
|---|---|---|
| **cluster-equal weighting vs slot weighting** (`mu_kdemeaned` vs `mu_pooled_cr1`) | median **4.63×** (p10 0.92, p90 12.11) | **no — missed entirely** |
| discordant-rows-only conditioning (`mu_rowpaired` vs headline) | median **1.79×** (p10 1.22, p90 2.63) | yes, F3/F12 |
| k main effect (`mu_kdemeaned` vs `mu_cluster`) | median **4%** (p90 21%) | yes, F13 — but overstated as "largest" |

`mu_kstrat` tracks `mu_pooled_cr1` (median 18% apart): they are one family, and the cluster-weighted
headline is the outlier. **Which estimator is "right" is a real modelling choice, not a bug** — the
task spec asks for "per-mint means first, then across mints" (cluster-weighted), while
`PRE_REGISTRATION.md`:96-103 specifies the pooled slot-level difference. They answer different
questions: cluster-weighted asks "what happens on the typical mint", pooled asks "what happens on the
typical slot". Small mints dominate the first and large ones the second.

| cell (split arm) | k-demeaned **[headline]** | not demeaned | pooled CR1 | row-paired | k-strat |
|---|---|---|---|---|---|
| W·rows·H1a_all_cum·h=5 | -0.0708 ± 0.0045* | -0.0724 ± 0.0045* | -0.0062 ± 0.0026* | -0.1259 ± 0.0048* | -0.0056 |
| W·rows·H1a_all_cum·h=to_end | -0.1029 ± 0.0055* | -0.1119 ± 0.0057* | -0.0121 ± 0.0044* | -0.1824 ± 0.0054* | -0.0088 |
| W·rows·H1a_naff_cum·h=5 | -0.0539 ± 0.0045* | -0.0543 ± 0.0045* | -0.0038 ± 0.0029* | -0.1171 ± 0.0057* | -0.0036 |
| W·rows·H1a_naff_cum·h=to_end | -0.0753 ± 0.0056* | -0.0777 ± 0.0057* | -0.0071 ± 0.0049* | -0.1608 ± 0.0064* | -0.0054 |
| W·rows·H1a_all_w5·h=5 | -0.0343 ± 0.0032* | -0.0366 ± 0.0032* | -0.0047 ± 0.0027* | -0.0473 ± 0.0033* | -0.0037 |
| W·rows·H1a_all_w5·h=to_end | -0.0573 ± 0.0035* | -0.0696 ± 0.0036* | -0.0139 ± 0.0034* | -0.0841 ± 0.0034* | -0.0068 |
| W·rows·H1b_price·h=5 | -0.0184 ± 0.0051* | -0.0191 ± 0.0051* | -0.0003 ± 0.0073 | -0.0393 ± 0.0049* | +0.0009 |
| W·rows·H1b_price·h=to_end | -0.0505 ± 0.0054* | -0.0559 ± 0.0055* | -0.0135 ± 0.0100* | -0.0883 ± 0.0045* | -0.0068 |
| W·tails·H1a_all_cum·h=5 | -0.0406 ± 0.0073* | -0.0408 ± 0.0073* | -0.0036 ± 0.0027* | -0.0764 ± 0.0081* | -0.0035 |
| W·tails·H1a_all_cum·h=to_end | -0.1390 ± 0.0168* | -0.1440 ± 0.0171* | -0.0214 ± 0.0158* | -0.2367 ± 0.0162* | -0.0197 |
| W·tails·H1a_naff_cum·h=5 | -0.0243 ± 0.0051* | -0.0244 ± 0.0051* | -0.0027 ± 0.0025* | -0.0694 ± 0.0075* | -0.0027 |
| W·tails·H1a_naff_cum·h=to_end | -0.0912 ± 0.0140* | -0.0943 ± 0.0143* | -0.0199 ± 0.0157* | -0.2110 ± 0.0147* | -0.0185 |
| W·tails·H1a_all_w5·h=5 | -0.0084 ± 0.0039* | -0.0084 ± 0.0039* | +0.0005 ± 0.0034 | -0.0099 ± 0.0039* | +0.0006 |
| W·tails·H1a_all_w5·h=to_end | -0.0461 ± 0.0075* | -0.0500 ± 0.0077* | -0.0099 ± 0.0109 | -0.0553 ± 0.0073* | -0.0085 |
| W·tails·H1b_price·h=5 | -0.0013 ± 0.0081 | -0.0016 ± 0.0081 | +0.0026 ± 0.0096 | -0.0061 ± 0.0080 | +0.0008 |
| W·tails·H1b_price·h=to_end | -0.0536 ± 0.0148* | -0.0607 ± 0.0150* | -0.0209 ± 0.0368 | -0.0861 ± 0.0133* | -0.0138 |
| W·joined·H1a_all_cum·h=5 | -0.0652 ± 0.0080* | -0.0688 ± 0.0081* | -0.0047 ± 0.0025* | -0.0958 ± 0.0082* | -0.0038 |
| W·joined·H1a_all_cum·h=to_end | -0.1783 ± 0.0150* | -0.2005 ± 0.0155* | -0.0271 ± 0.0156* | -0.2707 ± 0.0145* | -0.0207 |
| W·joined·H1a_naff_cum·h=5 | -0.0417 ± 0.0066* | -0.0425 ± 0.0067* | -0.0030 ± 0.0023* | -0.0846 ± 0.0090* | -0.0023 |
| W·joined·H1a_naff_cum·h=to_end | -0.1265 ± 0.0139* | -0.1323 ± 0.0146* | -0.0223 ± 0.0163* | -0.2379 ± 0.0163* | -0.0174 |
| W·joined·H1a_all_w5·h=5 | -0.0205 ± 0.0046* | -0.0239 ± 0.0047* | -0.0015 ± 0.0032 | -0.0248 ± 0.0047* | -0.0001 |
| W·joined·H1a_all_w5·h=to_end | -0.0733 ± 0.0085* | -0.0935 ± 0.0090* | -0.0188 ± 0.0118* | -0.0974 ± 0.0085* | -0.0110 |
| W·joined·H1b_price·h=5 | -0.0073 ± 0.0080 | -0.0101 ± 0.0081* | +0.0021 ± 0.0091 | -0.0138 ± 0.0081* | +0.0018 |
| W·joined·H1b_price·h=to_end | -0.0802 ± 0.0148* | -0.1004 ± 0.0152* | -0.0374 ± 0.0373* | -0.1168 ± 0.0131* | -0.0193 |
| C·rows·H1a_all_cum·h=5 | -0.0326 ± 0.0164* | -0.0331 ± 0.0164* | -0.0095 ± 0.0068* | -0.2036 ± 0.0382* | -0.0083 |
| C·rows·H1a_all_cum·h=to_end | -0.0437 ± 0.0250* | -0.0552 ± 0.0252* | -0.0170 ± 0.0123* | -0.2664 ± 0.0458* | -0.0126 |
| C·rows·H1a_naff_cum·h=5 | -0.0147 ± 0.0245 | -0.0150 ± 0.0245 | +0.0015 ± 0.0197 | -0.0166 ± 0.0400 | +0.0051 |
| C·rows·H1a_naff_cum·h=to_end | -0.0283 ± 0.0598 | -0.0157 ± 0.0596 | +0.0195 ± 0.0344 | -0.0057 ± 0.0501 | +0.0121 |
| C·rows·H1a_all_w5·h=5 | -0.0144 ± 0.0100* | -0.0148 ± 0.0100* | -0.0075 ± 0.0065* | -0.0555 ± 0.0143* | -0.0094 |
| C·rows·H1a_all_w5·h=to_end | -0.0255 ± 0.0138* | -0.0403 ± 0.0140* | -0.0240 ± 0.0106* | -0.1003 ± 0.0152* | -0.0146 |
| C·rows·H1b_price·h=5 | -0.0097 ± 0.0276 | -0.0094 ± 0.0277 | -0.0110 ± 0.0148 | -0.0512 ± 0.0222* | -0.0126 |
| C·rows·H1b_price·h=to_end | -0.0317 ± 0.0207* | -0.0369 ± 0.0217* | -0.0232 ± 0.0229* | -0.1042 ± 0.0180* | -0.0201 |
| C·tails·H1a_all_cum·h=5 | -0.0293 ± 0.0170* | -0.0297 ± 0.0169* | -0.0031 ± 0.0039 | -0.0721 ± 0.0232* | -0.0031 |
| C·tails·H1a_all_cum·h=to_end | -0.0776 ± 0.0436* | -0.0817 ± 0.0438* | -0.0090 ± 0.0181 | -0.1980 ± 0.0396* | -0.0080 |
| C·tails·H1a_naff_cum·h=5 | -0.0040 ± 0.0237ᵖ | -0.0035 ± 0.0237ᵖ | +0.0025 ± 0.0102ᵖ | -0.0243 ± 0.0468ᵖ | +0.0006 |
| C·tails·H1a_naff_cum·h=to_end | +0.0890 ± 0.1469ᵖ | +0.0948 ± 0.1543ᵖ | +0.0577 ± 0.0871ᵖ | -0.0326 ± 0.3950ᵖ | +0.0407 |
| C·tails·H1a_all_w5·h=5 | -0.0081 ± 0.0056* | -0.0081 ± 0.0056* | -0.0022 ± 0.0034 | -0.0135 ± 0.0062* | -0.0023 |
| C·tails·H1a_all_w5·h=to_end | -0.0354 ± 0.0225* | -0.0378 ± 0.0226* | -0.0268 ± 0.0211* | -0.0592 ± 0.0140* | -0.0245 |
| C·tails·H1b_price·h=5 | -0.0141 ± 0.0193 | -0.0146 ± 0.0194 | -0.0133 ± 0.0176 | -0.0193 ± 0.0187* | -0.0027 |
| C·tails·H1b_price·h=to_end | -0.0542 ± 0.0363* | -0.0592 ± 0.0367* | -0.0794 ± 0.0534* | -0.0840 ± 0.0266* | -0.0721 |
| C·joined·H1a_all_cum·h=5 | -0.0481 ± 0.0300* | -0.0511 ± 0.0300* | -0.0061 ± 0.0037* | -0.1105 ± 0.0336* | -0.0051 |
| C·joined·H1a_all_cum·h=to_end | -0.1300 ± 0.0754* | -0.1446 ± 0.0739* | -0.0205 ± 0.0217 | -0.2623 ± 0.0568* | -0.0155 |
| C·joined·H1a_naff_cum·h=5 | -0.0085 ± 0.0316ᵖ | -0.0013 ± 0.0315ᵖ | -0.0036 ± 0.0117ᵖ | -0.0034 ± 0.0351ᵖ | -0.0038 |
| C·joined·H1a_naff_cum·h=to_end | +0.0649 ± 0.0899ᵖ | +0.1126 ± 0.0920*ᵖ | +0.0814 ± 0.1119ᵖ | +0.0845 ± 0.0966ᵖ | +0.0518 |
| C·joined·H1a_all_w5·h=5 | -0.0167 ± 0.0124* | -0.0202 ± 0.0126* | -0.0084 ± 0.0042* | -0.0332 ± 0.0140* | -0.0063 |
| C·joined·H1a_all_w5·h=to_end | -0.0385 ± 0.0229* | -0.0565 ± 0.0238* | -0.0396 ± 0.0207* | -0.0980 ± 0.0249* | -0.0285 |
| C·joined·H1b_price·h=5 | -0.0162 ± 0.0153* | -0.0200 ± 0.0152* | -0.0188 ± 0.0199 | -0.0318 ± 0.0180* | -0.0079 |
| C·joined·H1b_price·h=to_end | -0.0520 ± 0.0361* | -0.0733 ± 0.0361* | -0.0877 ± 0.0506* | -0.1059 ± 0.0286* | -0.0772 |

### 4.2 Headline grid — split arm (primary), k-demeaned, ±2 clustered SE

**Lane W** (cluster = mint)

| band | trigger | h=5 | h=10 | h=20 | h=40 | to_end | K | disc | cens |
|---|---|---|---|---|---|---|---|---|---|
| k 0–20 (rows) | H1a all-wallet cum **[PRIMARY]** | -0.0708 ± 0.0045* | -0.0821 ± 0.0054* | — | — | -0.1029 ± 0.0055* | 3725 | 13276 | 21% |
| k 0–20 (rows) | H1a non-affil cum *[secondary]* | -0.0539 ± 0.0045* | -0.0631 ± 0.0057* | — | — | -0.0753 ± 0.0056* | 3232 | 10667 | 21% |
| k 0–20 (rows) | H1a all-wallet trailing-5 *[exploratory]* | -0.0343 ± 0.0032* | -0.0484 ± 0.0040* | — | — | -0.0573 ± 0.0035* | 4696 | 26930 | 21% |
| k 0–20 (rows) | H1b price ≥1.10× | -0.0184 ± 0.0051* | -0.0400 ± 0.0061* | — | — | -0.0505 ± 0.0054* | 2148 | 11133 | 21% |
| k 0–20 (tail-joined subset) | H1a all-wallet cum **[PRIMARY]** | -0.0716 ± 0.0092* | -0.0878 ± 0.0118* | — | — | -0.1038 ± 0.0116* | 904 | 3177 | 21% |
| k 0–20 (tail-joined subset) | H1a non-affil cum *[secondary]* | -0.0548 ± 0.0089* | -0.0647 ± 0.0121* | — | — | -0.0761 ± 0.0113* | 776 | 2534 | 21% |
| k 0–20 (tail-joined subset) | H1a all-wallet trailing-5 *[exploratory]* | -0.0314 ± 0.0063* | -0.0498 ± 0.0084* | — | — | -0.0546 ± 0.0072* | 1140 | 6245 | 21% |
| k 0–20 (tail-joined subset) | H1b price ≥1.10× | -0.0110 ± 0.0096* | -0.0372 ± 0.0116* | — | — | -0.0428 ± 0.0099* | 514 | 2626 | 21% |
| k 21–90 (tails) | H1a all-wallet cum **[PRIMARY]** | -0.0406 ± 0.0073* | -0.0678 ± 0.0106* | -0.0965 ± 0.0137* | -0.1069 ± 0.0160* | -0.1390 ± 0.0168* | 711 | 2657 | 6% |
| k 21–90 (tails) | H1a non-affil cum *[secondary]* | -0.0243 ± 0.0051* | -0.0418 ± 0.0078* | -0.0613 ± 0.0105* | -0.0700 ± 0.0142* | -0.0912 ± 0.0140* | 683 | 2224 | 6% |
| k 21–90 (tails) | H1a all-wallet trailing-5 *[exploratory]* | -0.0084 ± 0.0039* | -0.0183 ± 0.0054* | -0.0293 ± 0.0068* | -0.0384 ± 0.0078* | -0.0461 ± 0.0075* | 981 | 5974 | 6% |
| k 21–90 (tails) | H1b price ≥1.10× | -0.0013 ± 0.0081 | -0.0141 ± 0.0108* | -0.0299 ± 0.0139* | -0.0435 ± 0.0171* | -0.0536 ± 0.0148* | 473 | 3074 | 6% |
| k 0–90 (continuous join) | H1a all-wallet cum **[PRIMARY]** | -0.0652 ± 0.0080* | -0.0974 ± 0.0102* | -0.1309 ± 0.0123* | -0.1551 ± 0.0139* | -0.1783 ± 0.0150* | 1004 | 4386 | 4% |
| k 0–90 (continuous join) | H1a non-affil cum *[secondary]* | -0.0417 ± 0.0066* | -0.0618 ± 0.0084* | -0.0883 ± 0.0109* | -0.1107 ± 0.0132* | -0.1265 ± 0.0139* | 886 | 3637 | 4% |
| k 0–90 (continuous join) | H1a all-wallet trailing-5 *[exploratory]* | -0.0205 ± 0.0046* | -0.0350 ± 0.0061* | -0.0505 ± 0.0072* | -0.0691 ± 0.0088* | -0.0733 ± 0.0085* | 1179 | 6437 | 4% |
| k 0–90 (continuous join) | H1b price ≥1.10× | -0.0073 ± 0.0080 | -0.0280 ± 0.0103* | -0.0462 ± 0.0122* | -0.0667 ± 0.0144* | -0.0802 ± 0.0148* | 652 | 4048 | 4% |

**Lane C** (cluster = creator)

| band | trigger | h=5 | h=10 | h=20 | h=40 | to_end | K | disc | cens |
|---|---|---|---|---|---|---|---|---|---|
| k 0–20 (rows) | H1a all-wallet cum **[PRIMARY]** | -0.0326 ± 0.0164* | -0.0449 ± 0.0304* | — | — | -0.0437 ± 0.0250* | 55 | 370 | 21% |
| k 0–20 (rows) | H1a non-affil cum *[secondary]* | -0.0147 ± 0.0245 | -0.0266 ± 0.0380 | — | — | -0.0283 ± 0.0598 | 40 | 137 | 21% |
| k 0–20 (rows) | H1a all-wallet trailing-5 *[exploratory]* | -0.0144 ± 0.0100* | -0.0192 ± 0.0159* | — | — | -0.0255 ± 0.0138* | 80 | 1652 | 21% |
| k 0–20 (rows) | H1b price ≥1.10× | -0.0097 ± 0.0276 | -0.0405 ± 0.0251* | — | — | -0.0317 ± 0.0207* | 77 | 739 | 21% |
| k 0–20 (tail-joined subset) | H1a all-wallet cum **[PRIMARY]** | -0.0615 ± 0.0398*ᵖ | -0.0783 ± 0.0546*ᵖ | — | — | -0.0649 ± 0.0467*ᵖ | 28 | 73 | 21% |
| k 0–20 (tail-joined subset) | H1a non-affil cum *[secondary]* | -0.0147 ± 0.0340ᵖ | -0.0509 ± 0.0608ᵖ | — | — | -0.0279 ± 0.0463ᵖ | 17 | 37 | 21% |
| k 0–20 (tail-joined subset) | H1a all-wallet trailing-5 *[exploratory]* | -0.0281 ± 0.0205* | -0.0526 ± 0.0282* | — | — | -0.0373 ± 0.0183* | 52 | 392 | 21% |
| k 0–20 (tail-joined subset) | H1b price ≥1.10× | -0.0271 ± 0.0156* | -0.0754 ± 0.0343* | — | — | -0.0365 ± 0.0203* | 42 | 160 | 21% |
| k 21–90 (tails) | H1a all-wallet cum **[PRIMARY]** | -0.0293 ± 0.0170* | -0.0412 ± 0.0226* | -0.0603 ± 0.0349* | -0.0864 ± 0.0492* | -0.0776 ± 0.0436* | 33 | 93 | 6% |
| k 21–90 (tails) | H1a non-affil cum *[secondary]* | -0.0040 ± 0.0237ᵖ | -0.0040 ± 0.0319ᵖ | -0.0160 ± 0.0917ᵖ | +0.0482 ± 0.1349ᵖ | +0.0890 ± 0.1469ᵖ | 6 | 4 | 6% |
| k 21–90 (tails) | H1a all-wallet trailing-5 *[exploratory]* | -0.0081 ± 0.0056* | -0.0177 ± 0.0119* | -0.0312 ± 0.0179* | -0.0402 ± 0.0284* | -0.0354 ± 0.0225* | 50 | 319 | 6% |
| k 21–90 (tails) | H1b price ≥1.10× | -0.0141 ± 0.0193 | -0.0258 ± 0.0204* | -0.0502 ± 0.0301* | -0.0689 ± 0.0437* | -0.0542 ± 0.0363* | 41 | 124 | 6% |
| k 0–90 (continuous join) | H1a all-wallet cum **[PRIMARY]** | -0.0481 ± 0.0300* | -0.0620 ± 0.0341* | -0.0914 ± 0.0576* | -0.1131 ± 0.0637* | -0.1300 ± 0.0754* | 39 | 152 | 4% |
| k 0–90 (continuous join) | H1a non-affil cum *[secondary]* | -0.0085 ± 0.0316ᵖ | -0.0273 ± 0.0385ᵖ | -0.0177 ± 0.0437ᵖ | -0.0192 ± 0.0649ᵖ | +0.0649 ± 0.0899ᵖ | 18 | 41 | 4% |
| k 0–90 (continuous join) | H1a all-wallet trailing-5 *[exploratory]* | -0.0167 ± 0.0124* | -0.0237 ± 0.0154* | -0.0295 ± 0.0173* | -0.0385 ± 0.0200* | -0.0385 ± 0.0229* | 52 | 392 | 4% |
| k 0–90 (continuous join) | H1b price ≥1.10× | -0.0162 ± 0.0153* | -0.0336 ± 0.0208* | -0.0431 ± 0.0269* | -0.0476 ± 0.0314* | -0.0520 ± 0.0361* | 45 | 198 | 4% |

### 4.3 Split vs naive_late vs naive — membership effect separated from period effect

`naive` is the deployed follow list on **all** rows (biased: scored on the rows that selected it). `naive_late` is that same list restricted to `s > median`. So **naive → naive_late is the period effect** and **naive_late → split is the membership effect**. The build phase reported only naive vs split, which confounded the two (F4).

| lane·band·trigger·h | split | naive_late | naive |
|---|---|---|---|
| W·rows·H1a_all_cum·h=5 | -0.0708 ± 0.0045* | -0.0846 ± 0.0103* | -0.0763 ± 0.0068* |
| W·rows·H1a_all_cum·h=to_end | -0.1029 ± 0.0055* | -0.1308 ± 0.0127* | -0.1175 ± 0.0087* |
| W·rows·H1a_naff_cum·h=5 | -0.0539 ± 0.0045* | -0.0710 ± 0.0115* | -0.0616 ± 0.0070* |
| W·rows·H1a_naff_cum·h=to_end | -0.0753 ± 0.0056* | -0.1034 ± 0.0130* | -0.0909 ± 0.0085* |
| W·rows·H1a_all_w5·h=5 | -0.0343 ± 0.0032* | -0.0272 ± 0.0043* | -0.0268 ± 0.0033* |
| W·rows·H1a_all_w5·h=to_end | -0.0573 ± 0.0035* | -0.0481 ± 0.0047* | -0.0501 ± 0.0038* |
| W·rows·H1b_price·h=5 | -0.0184 ± 0.0051* | -0.0129 ± 0.0070* | -0.0176 ± 0.0052* |
| W·rows·H1b_price·h=to_end | -0.0505 ± 0.0054* | -0.0451 ± 0.0076* | -0.0447 ± 0.0054* |
| W·joined·H1a_all_cum·h=5 | -0.0652 ± 0.0080* | -0.0722 ± 0.0133* | -0.0722 ± 0.0133* |
| W·joined·H1a_all_cum·h=to_end | -0.1783 ± 0.0150* | -0.2174 ± 0.0290* | -0.2174 ± 0.0290* |
| W·joined·H1a_naff_cum·h=5 | -0.0417 ± 0.0066* | -0.0598 ± 0.0149* | -0.0598 ± 0.0149* |
| W·joined·H1a_naff_cum·h=to_end | -0.1265 ± 0.0139* | -0.1830 ± 0.0296* | -0.1830 ± 0.0296* |
| W·joined·H1a_all_w5·h=5 | -0.0205 ± 0.0046* | -0.0153 ± 0.0070* | -0.0153 ± 0.0070* |
| W·joined·H1a_all_w5·h=to_end | -0.0733 ± 0.0085* | -0.0780 ± 0.0142* | -0.0780 ± 0.0142* |
| W·joined·H1b_price·h=5 | -0.0073 ± 0.0080 | -0.0049 ± 0.0087 | -0.0049 ± 0.0087 |
| W·joined·H1b_price·h=to_end | -0.0802 ± 0.0148* | -0.0672 ± 0.0172* | -0.0672 ± 0.0172* |
| C·rows·H1a_all_cum·h=5 | -0.0326 ± 0.0164* | -0.0613 ± 0.0224* | -0.0504 ± 0.0181* |
| C·rows·H1a_all_cum·h=to_end | -0.0437 ± 0.0250* | -0.0625 ± 0.0272* | -0.0584 ± 0.0205* |
| C·rows·H1a_naff_cum·h=5 | -0.0147 ± 0.0245 | -0.0641 ± 0.0722ᵖ | -0.0575 ± 0.0405* |
| C·rows·H1a_naff_cum·h=to_end | -0.0283 ± 0.0598 | -0.0631 ± 0.0725ᵖ | -0.0988 ± 0.0741* |
| C·rows·H1a_all_w5·h=5 | -0.0144 ± 0.0100* | -0.0383 ± 0.0145* | -0.0334 ± 0.0107* |
| C·rows·H1a_all_w5·h=to_end | -0.0255 ± 0.0138* | -0.0514 ± 0.0166* | -0.0360 ± 0.0114* |
| C·rows·H1b_price·h=5 | -0.0097 ± 0.0276 | -0.0312 ± 0.0154* | -0.0242 ± 0.0100* |
| C·rows·H1b_price·h=to_end | -0.0317 ± 0.0207* | -0.0431 ± 0.0184* | -0.0296 ± 0.0127* |
| C·joined·H1a_all_cum·h=5 | -0.0481 ± 0.0300* | -0.0562 ± 0.0381* | -0.0562 ± 0.0381* |
| C·joined·H1a_all_cum·h=to_end | -0.1300 ± 0.0754* | -0.1672 ± 0.0992* | -0.1672 ± 0.0992* |
| C·joined·H1a_naff_cum·h=5 | -0.0085 ± 0.0316ᵖ | -0.0576 ± 0.1688ᵖ | -0.0576 ± 0.1688ᵖ |
| C·joined·H1a_naff_cum·h=to_end | +0.0649 ± 0.0899ᵖ | +0.0019 ± 0.1064ᵖ | +0.0019 ± 0.1064ᵖ |
| C·joined·H1a_all_w5·h=5 | -0.0167 ± 0.0124* | -0.0161 ± 0.0127* | -0.0161 ± 0.0127* |
| C·joined·H1a_all_w5·h=to_end | -0.0385 ± 0.0229* | -0.0624 ± 0.0263* | -0.0624 ± 0.0263* |
| C·joined·H1b_price·h=5 | -0.0162 ± 0.0153* | -0.0101 ± 0.0150 | -0.0101 ± 0.0150 |
| C·joined·H1b_price·h=to_end | -0.0520 ± 0.0361* | -0.0688 ± 0.0372* | -0.0688 ± 0.0372* |

### 4.4 Tie sets at 2 clustered SEs (never an argmax)

Within each (lane, band, horizon), the triggers that **cannot be separated from the leader** at 2 SEs
of the difference. A tie set containing every trigger means the data does not distinguish them.

**"Leader" here means largest |effect|, and since every separated effect is negative, the leader is
the MOST NEGATIVE trigger — not the best one.** A singleton tie set on lane W therefore says the
primary all-wallet cumulative-flow trigger is the most strongly negative of the four, separated from
the rest. Separation is cheap at lane W's median K = 884 clusters and hard at lane C's median K = 45,
which is most of why the two lanes look so different below.

| lane · band · h | leader | tie set (cannot be separated from the leader) |
|---|---|---|
| W · rows · h=5 | H1a_all_cum | H1a_all_cum |
| W · rows · h=10 | H1a_all_cum | H1a_all_cum |
| W · rows · h=to_end | H1a_all_cum | H1a_all_cum |
| W · rows_tailsub · h=5 | H1a_all_cum | H1a_all_cum |
| W · rows_tailsub · h=10 | H1a_all_cum | H1a_all_cum |
| W · rows_tailsub · h=to_end | H1a_all_cum | H1a_all_cum |
| W · tails · h=5 | H1a_all_cum | H1a_all_cum |
| W · tails · h=10 | H1a_all_cum | H1a_all_cum |
| W · tails · h=20 | H1a_all_cum | H1a_all_cum |
| W · tails · h=40 | H1a_all_cum | H1a_all_cum |
| W · tails · h=to_end | H1a_all_cum | H1a_all_cum |
| W · joined · h=5 | H1a_all_cum | H1a_all_cum |
| W · joined · h=10 | H1a_all_cum | H1a_all_cum |
| W · joined · h=20 | H1a_all_cum | H1a_all_cum |
| W · joined · h=40 | H1a_all_cum | H1a_all_cum |
| W · joined · h=to_end | H1a_all_cum | H1a_all_cum |
| C · rows · h=5 | H1a_all_cum | H1a_all_cum, H1a_naff_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · rows · h=10 | H1a_all_cum | H1a_all_cum, H1a_naff_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · rows · h=to_end | H1a_all_cum | H1a_all_cum, H1a_naff_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · rows_tailsub · h=5 | H1a_all_w5 | H1a_all_w5, H1b_price  ← **all tied** |
| C · rows_tailsub · h=10 | H1b_price | H1a_all_w5, H1b_price  ← **all tied** |
| C · rows_tailsub · h=to_end | H1a_all_w5 | H1a_all_w5, H1b_price  ← **all tied** |
| C · tails · h=5 | H1a_all_cum | H1a_all_cum, H1b_price |
| C · tails · h=10 | H1a_all_cum | H1a_all_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · tails · h=20 | H1a_all_cum | H1a_all_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · tails · h=40 | H1a_all_cum | H1a_all_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · tails · h=to_end | H1a_all_cum | H1a_all_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · joined · h=5 | H1a_all_cum | H1a_all_cum, H1a_all_w5, H1b_price  ← **all tied** |
| C · joined · h=10 | H1a_all_cum | H1a_all_cum, H1b_price |
| C · joined · h=20 | H1a_all_cum | H1a_all_cum, H1b_price |
| C · joined · h=40 | H1a_all_cum | H1a_all_cum, H1b_price |
| C · joined · h=to_end | H1a_all_cum | H1a_all_cum, H1b_price |

### 4.5 How much is actually separated

- Split-arm cells with an estimate: **128**
- Of those, provisional (under 30 discordant rows or under 30 clusters): **16**
- Non-provisional cells whose 2-clustered-SE interval excludes 0: **105**
- Tie sets computed: **32**, of which **11** contain every live trigger (i.e. the triggers are not distinguishable there).

## 5. Join, censoring and selection accounting

| quantity | value |
|---|---|
| Tail slot range | 446,731,572 → 446,955,125 |
| In-arm rows retained for the join | 7,283 |
| …inside the tails' own slot range | 7,283 |
| …of which joined to a tail | 7,183 (**98.63%**) |
| **Rows in range with NO tail** (broken ~1%, gap-voided, or open at restart) | **100** |
| Tails read | 156,160 |
| Tails not matching a retained row (out of scope/arm — *not* a defect rate) | 148,977 |
| **Duplicate tail join keys** (F18) | **0** |
| **Row join-key collisions** (F18) | **0** |
| Rows retained inside the hibernation gap | 0 |
| Joined rows whose curve had completed/migrated (`complete_slot`) | 50 |
| Tail records with a bad vector length (never padded) | 0 |
| Tail records with an unexpected schema version | 0 |
| Rows with a null non-affiliated flow slot (F21) | 0 |
| Rows with a null all-wallet flow slot (F21) | 0 |
| Null price slots (F21) | 0 |
| Rows excluded for a non-SOL quote | 0 |
| **…of which had no `venue` key** (F20 reachability) | **0** |
| Malformed JSON lines (live file being appended during the run) | 0 |
| Row vectors with an unexpected length | 0 |

**Censoring (F16).** Reported per cell and per condition in `measure.json` as `n_eval_fire` / `n_censored_fire` / `n_eval_nofire` / `n_censored_nofire` and `censored_share`. In the `rows` band (k ≤ 20) the h=20 and h=40 horizons are **fully censored by construction** — with triggers starting at k ≥ 1 there is no slot with 20 or 40 further slots inside the band — which is why those columns are empty above rather than zero.


## 6. What this does **not** show

- **It is exploratory and cannot be confirmatory.** Restricting to the follow list and running
  k = 0..90 are both departures from the registered design (§8.1). It may not change the live engine.
- **It shows no PnL.** H1 tests only whether the triggers predict forward return. No PnL is attached
  to the skip rule anywhere (`PRE_REGISTRATION.md`:51).
- **Split-arm membership is conditional on persistent second-half activity** (F9). The ≥ 5
  second-half-mints filter is pre-registered (`PRE_REGISTRATION.md`:188) and gate-rejected wallets'
  triggers are still recorded (:404), so rejection does not silently remove rows — but a wallet that
  was profitable pre-median and then stopped after 4 second-half mints is excluded while a churner is
  kept. **No split-arm figure can be read as the edge over the registered population.**
- **The naive arm shows nothing about edge** — it scores a list on the rows that selected it. With
  `naive_late` now present, the naive-vs-naive_late gap is the *period* effect and the
  naive_late-vs-split gap is the *membership* effect; the old naive-vs-split gap confounded the two.
- **The two-way SE is a conservative proxy, not CGM** (F17). The wallet dependence is bounded, not
  estimated.
- **Tail figures rest on a 19.5 h slice** (18.6% of the row window, and a *later* slice), so
  regime drift between the bands is uncontrolled and the `rows` vs `rows_tailsub` contrast is the
  only handle on it.
- **Broken (~1%) and gap-voided tails are absent by construction** — a selection effect, not noise.
  The 2026-09-14 01:23-02:54 UTC hibernation voided a block; rows retained inside it are counted.
- **A completed or migrated curve holds its final state**, so a flat tail is not a quiet market;
  `complete_slot` is counted.
- **It cannot show anything about the long ladders** (40late, TWAP, 20×5), which exceed k = 90 in part.
- **The follow-list restriction makes every figure conditional on the scorer's own selection**, which
  is itself under test as W0-W3. If W0 fails, the restriction has no forward meaning.
- **It has no mean-reversion control, and that is the binding limitation.** Every trigger conditions
  on a recent up-move or recent net buying, so forward return is measured from a locally elevated
  price. The uniformly negative result is consistent with ordinary post-impact reversion and
  consistent with a genuinely inverted skip rule, and **this design cannot tell those apart.**
- **No magnitude may be quoted without its estimator** — defensible choices span a median 4.63× and
  up to ~12× on the same cell.
- **Separation is cheap here.** Lane W cells rest on a median of 884 mint clusters, so a 2-SE
  interval excludes 0 easily; 105 separated cells is not 105 discoveries. Lane C's median K = 45 is
  why 11 of its 16 tie sets contain every trigger.
- **Wallet clustering did not widen anything.** The lane-W two-way upper proxy equals the mint-clustered
  SE (median ratio 1.00), so the wallet dependence F17 feared did not bite on this corpus — but the
  proxy is an upper bound, not the CGM estimator, so this is weak evidence, not a clean result.
- **The recording was still running**, and the last trigger file was being appended to during the
  run, so this pass is not byte-for-byte reproducible against a later corpus.
