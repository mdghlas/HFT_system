# Study v3 status (resume note)

Written 2026-09-09 by the session that ran the study. Update as work lands.

## What exists

| File | What it is |
|---|---|
| `SPEC.md` | The study contract (lanes, positions, exits, row schema, outputs) |
| `study_v3.py` | The simulator: reads the six one-hour windows, writes rows + tables + readings |
| `rows_v3.jsonl.gz` | One self-sufficient row per trigger (per-slot flow vectors, fill-slot buy list, features, `sim`) |
| `study_v3.json` | Every table, with `n` on each cell and a `definitions` block |
| `STUDY_V3_RESULTS.md` | The same tables in readable form with a reading under each |
| `exit_variants.py/.json`, `EXIT_VARIANTS.md` | Exit sweep simulated from the rows alone (hold curves, flow rules, harvest family, per creator) |
| `run_meta.json` | Per-window counts, sanity check, fixes applied, and the generated `self_checks` / `runtime_seconds_breakdown` blocks (written by `study_v3.py` and `exit_variants.py`, so a rerun regenerates them instead of deleting them) |

Engine write-up landed 2026-09-10 as `../../MATH_ENGINE_V3.md` and `../../math_engine_v3.json` (written from the outputs of the third correction pass; every number carries its n and the path in `study_v3.json` / `exit_variants.json` it comes from, and `math_engine_v3.json` carries a `recorder_row_schema` block describing every field of these rows).

## Reproduce

```
cd docs/study_v3
python3 study_v3.py . ../../recovered/session3/data/w_*.jsonl.gz   # rows 2 min + tables 1 min, ~1 GB, one window at a time
python3 study_v3.py . --tables-only                                # rebuild the tables and readings from the rows (~1 min)
python3 exit_variants.py [rows_dir]                                # ~80 s, reads the rows only
```
One window at a time; never two study processes at once on this 3.7 GB machine.

## State: the fix pass has landed (2026-09-09)

Every defect below was fixed and every output regenerated; `run_meta.json` carries the `fixes_applied`
list, `study_v3.json` names each change in `definitions`, `STUDY_V3_RESULTS.md` keeps a `Fixes applied`
and a `Deviations from SPEC.md` section, and `SPEC.md` carries the amendments as `[A1]`..`[A5]`.

Fixed: decoder-broken zero-reserve mints scored as fills (608 mints, 85,092 trade records, dropped from
both lanes); creates with no trade in the window kept in the tables although their mayhem status is
unknowable (392, dropped); the valid range truncating the 30-slot rug window; no age split in lane W;
the detector's sells-with-lead rule (30-slot hindsight) moving the fill and the exclusion set; the
contiguous-run flag reaching past the 8 candidates; prices and the trailing peak computed without our
own position on the constant product; `flowx_t1` not lagged on its majority path; `costfirst_a50`
inheriting a flow exit in its covered phase; flows rounded so flow exits were not exactly re-simulable
(now integer lamports, and a row re-simulates bit-for-bit); the dev bucket mixing "no dev buy" with dust
buys; `prior_rug_rate` counting launches whose rug window had not closed; the tip sensitivity carrying a
policy whose decisions read the tip and no win rate; and three readings that contradicted their own
tables (every reading is now generated from the table it sits under).

Added: position 0 (the fill directly behind the lead, ahead of the side wallets - the old study's "+1"),
`flowx_rel`, the pure `harvest_aX` family beside the renamed `flowx_harvest_aX`, and, in
`exit_variants.py`, `hold_5` / `hold_6` with the lead-sell exit and with the 0.85 x peak stop over
sizes 1/2/3 x positions 0/1/2.

## Findings after the fix pass

Self-checks: exit_measure.py's dev-trigger figure still reproduces exactly (n = 2,799, +0.0059, 23.69%,
with its own detector, arithmetic and unfiltered population); the old study's "+1" reproduces at
position 0 on its own population (launches with a dev buy >= 0.3 SOL, n = 2,708) at +0.213 / 61% against
the +0.225 it reported; 200 random rows re-simulate flip / hold5 / flowx / harvest_a50 exactly at every
size and position; no table cell has n = 0 and no capture exceeds 1.

Lane C, 4,614 launches (576 by scored creators). Position 0 carries the whole creation
figure: flip +0.181 / 42% over all launches, +0.367 / 90% for good creators, +0.213 / 61% on the dev-buy >= 0.3
population; one position later - behind the affiliated run - it is +0.021, +0.112 and +0.029.
**That position-0 figure is not a property of the population, and it is not an available return.** Split
on whether the detector flags an affiliated run, the dev-buy >= 0.3 group gives +0.019 at position 0 on
the 51% of launches with NO run (n = 1,388) against +0.416 on the 49% that have one (n = 1,320); lane-wide it is
+0.008 (n = 3,210) against +0.576 (n = 1,404). The number is carried entirely by launches with a contiguous
side-wallet run - exactly the launches where reaching position 0 means beating that run to the index
right after the create. It is an auction price, and SIGNAL_STUDY_AND_EXECUTION.md's own caveat still
applies: treat +2 as the realistic target and +1 as the prize of a backrun-bundle auction.
The same split fixes the cross-study mapping: position 1 EQUALS position 0 - the old "+1" - on the
70% of lane C rows the detector flags nothing on, so the position-1 column is a mixture of two
depths, not uniformly deeper than the old "+2". Only position 0 is a single comparable depth.
**Fixed 5-6 slot holds lead in lane C and in the hot lane W cells only.** Lane C all classes hold5
+0.034 against flowx +0.022 at position 1, good creators +0.142 against +0.116, and `hold_6` with a lead-sell
exit ranks first in lane C (+0.145 / 57% for good creators, n = 576) - but that is the largest of
45 correlated means and it is NOT a separated winner. In every COLD lane W cell and in the pooled
lane W >= 2 SOL population - the biggest lane W group in the study - the flip or the flow leads instead
and every fixed horizon is below both: all >= 2 SOL (n = 4,550) flow +0.051 / flip +0.051 against hold5
+0.046 and hold_6 +0.042; active x cold (n = 2,794) flow +0.048 against hold5 +0.039; quiet x cold
(n = 1,142) flip +0.023 against hold5 +0.017. The `lane_W_all_ge2` horizon curve peaks at
k = 2 (+0.048) and never rises above the flip (+0.051). Any engine spec that uses a fixed
hold must gate it on the hot flag.

Lane W, 26,917 triggers. Age is the dimension that was missing: at >= 2 SOL with a hot wallet, an age-0
buy (inside the mint's own create slot, i.e. one of lane C's side wallets) returns +0.029 / 47% on the
flip (n = 502) while the same cut at age >= 1 returns +0.124 / 63% (n = 614); active x hot at age >= 1 is
+0.114 / 62% (n = 494) against +0.083 for the age-mixed cell, and quiet x hot at age >= 1 is +0.162 / 68%
(n = 120) against +0.075. "age >= 1" means every bucket except 0, the unknown-age mints included. At the hot cut
quiet's point estimate is HIGHER than active's (+0.162, n = 120 against +0.114, n = 494), but the difference is
+0.048 +/- 0.038 and the two are not separated at this sample size; at the all-wallet cut active leads
(+0.056, n = 3,288 against +0.036, n = 1,262). The honest statement is that quiet and active are not
separated where it matters - the hot flag, not quiet, is the lane's selector.

## State: second correction pass (2026-09-09, after a defect review of the fix pass)

Nine defects in the *outputs of the fix pass* were found and fixed; `study_v3.py` and `exit_variants.py`
were changed and every output regenerated (`python3 study_v3.py . --tables-only`, 63 s, then
`python3 exit_variants.py .`, 77 s). `run_meta.json` `fixes_applied` items `8a`..`8i` carry the list.

- **W.2 was all-ages under an "age >= 1" heading.** The lane W age sub-tables were built only for the
  `ge1` / `ge2` / `ge3` cuts, so the four size buckets fell back to the all-ages key. `quiet 1-2` printed
  n = 5,882 / +0.024 (all ages) where the heading promised n = 4,920 / +0.018; `active 3-5` printed
  +0.105 (n = 1,385) instead of +0.129 (n = 1,034). The age keys are now built for every cut and every
  hot flag, W.2 reads `ge1` with no fallback, and the table's rows partition again (the four quiet size
  buckets now sum to 6,182 = the quiet `ge1` row, against 7,639 before).
- **The age dimension now really reaches the five tables fix 2 named**: `main` (all cuts, all hot flags),
  `active_sub`, `alt_quiet`, `timing` and `exits_comparison` all carry all / ge1 / 0 / 1-300 / >300 /
  unknown.
- **`exit_variants.py`'s hold curves and G splits dropped the age filter**, so one label carried two
  populations in the same document: Finding 1 said lane W hot x active >= 2 SOL n = 494 / flip +0.114
  while Finding 2's curve said n = 812 / +0.083. They are age >= 1 now (494 / 120 / 4,550; the hot G
  buckets sum to 614 again), and the all-ages curves are kept explicitly as `*_allages`.
- **Every "best" now carries a multiplicity guard.** The bolded argmax over 45 correlated policies is
  gone; each best cell records the runner-up, the paired margin over it and how many policies are not
  separated from it at one standard error, and the hold curve's peak carries the same guard (lane W hot
  x active peaks at k = 7 by +0.003 +/- 0.004 over k = 6).
- **C.3 and the per-creator reading now report a label-permutation baseline.** 35 of 190 creators with
  n >= 5 clear +0.05 against a shuffled-label null of 33.3 [26-41], and 62 of 346 at n >= 3 against
  62.5 [52-72]: indistinguishable from random label assignment, so the causal clause is gone. In
  `exit_variants.py` the same null runs the other way - 92 of 190 creators are positive under their best
  policy against a null of 143.5 [134-153], i.e. creator identity concentrates the *losing* books.
- **Readings that contradicted their tables**: C.6 / W.7 no longer list `flowx_t1` among the fill-slot
  rules that collapse to the flip at `late` (fix 4b lags its exit to s + 2; it differs from the flip on
  15,043 of 31,531 rows there, +0.025 against +0.021 at position 1); C.1 says flowx takes the same
  *decisions* at 1 and 2 SOL rather than being identical; `definitions.flowx_rel` says that at 2 SOL it
  is byte-identical to flowx (0 differing cells) and at 1 SOL looser, not stricter; C.0's look-ahead
  claim rests on the mean and the share (+0.095 buys, 6.7% of lane C rows move) instead of two equal
  medians.
- **`run_meta.json` regenerates complete.** `self_checks` and `runtime_seconds_breakdown` are generated
  by `study_v3.py`'s `write_run_meta()` and `exit_variants.py`'s `update_run_meta()`; only the two
  figures the shipped rows cannot reproduce (the pre-hygiene population and the `flip_legacy`
  arithmetic) are frozen in `SELF_CHECKS_FROZEN` with their provenance. The recomputed
  new-arithmetic line reproduces the old hand-written one exactly (n = 2,708, +0.2128, 60.78%).


## State: third correction pass (2026-09-09, after a defect review of the second pass)

Fourteen defects in the *outputs of the second pass* were found and fixed; `study_v3.py` and
`exit_variants.py` were changed and every output regenerated (`python3 study_v3.py . ../../recovered/session3/data/w_*.jsonl.gz`,
113.2 s for the rows and 63.9 s for the tables, then `python3 exit_variants.py .`, 174.9 s).
`run_meta.json` `fixes_applied` items `9a`..`9k` carry the list.

- **`definitions.flowx_rel` asserted the opposite of the change log.** It said flowx_rel is stricter than
  flowx on both sides at S = 3 SOL; at 3 SOL the quick-chunk thresholds are identical
  (0.5 x 3 = 1.5 SOL = max(0.5 S, 1 SOL)) and only the immediate exit is stricter (0.75 against
  0.5 SOL) - which is what `fixes_applied[8d]` already said. Numbers unaffected; the risk was a reader
  implementing a tighter size-3 gate than flowx's.
- **C.8's cross-study mapping was false for the majority of the rows it compared** (above).
  `lane_C.position_decomposition` now carries a `no run` / `run` split for the `all`, `dev buy >= 0.3`
  and `good` groups, printed in the C.8 table and stated in its reading.
- **"Fixed holds beat every flow rule in every cell that makes money" was contradicted by four shipped
  lane W cells, the largest one included** (above). The claim is scoped to lane C and the hot lane W
  cells now, and `exit_variants.py` prints the `lane_W_all_ge2` hold curve - computed since the second
  pass but never emitted, and the one curve in the file where no horizon beats the flip.
- **Conclusions were quoted from cells down to n = 3 with no marking.** Every generated reading now tags
  a cell below 30 rows as `PROVISIONAL: below 30 rows`, `_rank` drops such cells so no enumerated
  ranking is decided by them, and `exit_variants.py`'s headline lines carry the same tag (the
  `W_ge3_quiet_hot` line is n = 22).
- **C.4 mis-attributed a 0.12 jump to the dust split.** The pre-fix bucket rule was `dev_buy_sol <= 0`
  and did not contain the dust buys; on this run's population that same rule already gives the bucket's
  figure to within the dust rows. The reading now decomposes it and the counterfactual is computed live
  from the rows instead of quoted.
- **The lane W >= 2 / >= 3 SOL cuts were taken on the 6-decimal-rounded `q`** while the size buckets used
  the raw trigger size, so W.0 / W.2 did not partition and this file published a ">= 3 SOL" population
  one row larger than `exit_variants.py`'s. Both cut on `size_bucket` now.
- **STATUS's "quiet is still not better than active" was the wrong sign at the hot cut** (above).
- **No before/after record of what the fix pass did to the headline.** `run_meta.json` and
  `STUDY_V3_RESULTS.md` now carry a `fix_impact` table over a fixed set of headline cells; the largest
  single effect is lane C class good at 1 SOL / position 1, which went from +0.0595 (n = 584)
  to +0.1117 (n = 576) - 1.88x on 8 fewer launches.
- **Minor:** `exit_variants.json` `definitions.best_guard` counts the advice policies live instead of the
  stale "~42"; the C.3 permutation-null sentence is built once for the two thresholds instead of joining
  two fully formed clauses that printed the same verdict twice; the phantom `SCORER_V3_PLAN.md` row is
  gone from the table above; and both files compact the sims as float64 rather than float32, so a table
  cell is the mean of the values the row file actually stores.
