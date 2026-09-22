# START HERE — the day-5 study

> Paths in this file are relative to `HFT_system/research/` (this folder). The system's map is
> `HFT_system/CLAUDE.md`; the design is in `HFT_system/docs/`.

Written 2026-09-16, before the recording stopped. This is the only entry point. It says what to read, in
what order, what to do, and which files to ignore. A fresh session should need nothing else to begin.

## The purpose, in one paragraph

Produce the **final math engine** for the live copy-trading system: which triggers to enter on, at what
size and fee, and how to exit — plus a **GO / NO-GO** on building the system at all. The bar is the
reversed target wallet (`2CQgjcdN…`): about **+8.1% net per SOL** after fees and tips
(`docs/target_live/CENSUS_RESULT.md`). A positive edge that still loses to him is not a success. The
analysis is pre-registered: the questions, the split, and the decision rules were fixed before the data
was complete, and they are not changed now.

## Where everything is

| What | Where |
|---|---|
| The five-day recordings (read-only; the ONLY source for analysis) | `/home/mdghlas/study_archive/day5_2026-09-16/rows/` |
| Scorer state at the stop (registry, follow list, checkpoint) | `/home/mdghlas/study_archive/day5_2026-09-16/state/` |
| Scorer logs (gap ranges, final counters) | `/home/mdghlas/study_archive/day5_2026-09-16/logs/` |
| Stop report | `/home/mdghlas/study_archive/day5_2026-09-16/STOP_REPORT.md` |
| Target wallet's own transactions (still being polled) | `/home/mdghlas/target_wallet_live/target_bodies/bodies.jsonl` (decode with `docs/target_live/decode_v3.py`) |
| The scorer program (gates, exit engine, row schema) | `/home/mdghlas/pump_scorer/src/` — `score.rs`, `exit_engine.rs`, `recorder.rs` |
| Study code to reuse | `docs/study_v3/study_v3.py`, `exit_variants.py`, `ratio_test.py`; `docs/study_final/interim_exit_replay/exit_replay.py` |
| Results you write | `docs/study_final/results/<step>/` |

**Never read `/home/mdghlas/pump_scorer/out/rows/`.** Never restart the scorer or change its code without
asking the user.

## Read these, in this order

1. `/home/mdghlas/study_archive/day5_2026-09-16/STOP_REPORT.md` — must say **Problems: 0** and
   **Integrity verdict: PASS**. If not, stop and tell the user what it says.
2. `docs/study_final/PRE_REGISTRATION.md` — the binding rules: closed cell list (§4), protocol (§5),
   decision rule (§6), what may not be claimed (§6.1), interim looks already logged (§8.1).
3. `docs/study_final/DAY5_EXECUTION_PLAN.md` — section B (the order), C (with its **five traps**, all of
   which fired on real data), C2 (GO / NO-GO), D (scope), E (other tasks).
4. `docs/study_final/DATA_QUALITY_FOR_ANALYSIS.md`, `DATA_LOSS_INCIDENTS.md` and
   **`TX_VERSION_1_BLINDNESS.md`** — the coverage problems (the 09-14 stalls, and the version-1 transactions
   invisible from ~09-15 06:00) and what they require.
5. `docs/study_final/TAILS_ANALYSIS_PLAN.md` — especially §1a and the price-only skip arm of §1b.
6. `docs/study_final/TARGET_EXIT_TRIGGER_PLAN.md` — the target exit-trigger study.
7. `docs/target_live/CENSUS_RESULT.md` — the target's measured entries, exits, fees, tips and failures.
8. `recovered/RESUME_STATE.md` — **only** these sections (the file is 107 KB): "TARGET WALLET EXIT STUDY",
   "DAY-5 STOP IS AUTOMATED", "ROW COMPOSITION AND THE ORACLE CEILING", "Row schema v4".

## What to do, in this order

Write each step's results to `docs/study_final/results/<step>/` as soon as it finishes, in plain language
plus the script and a JSON of every table. A session can die; files survive.

0. **Confirm the stop report.** Log the start of the analysis in `PRE_REGISTRATION.md` §8.1.
1. **Data layer.** A streaming reader over the archive; the scope filter; the **in-scope** median split
   (trap 2); the follow-list snapshot from `state/follow_list.json` embedded in every list-restricted
   result (trap 3); the **hourly coverage series** from observed versus expected slots, not from row counts
   (`DATA_QUALITY_FOR_ANALYSIS.md`), plus a flag on the window from 09-15 06:00 UTC where version-1
   transactions are absent (`TX_VERSION_1_BLINDNESS.md`).
2. **Confirmatory analysis in section B's order:** H1, H2, H3–H5, then W0–W3. Lane C counts distinct
   **mints**, and the lane-C member count is asserted non-zero (trap 1). Flow deferrals use a per-slot
   window or a decline criterion (trap 4). Every list figure says which list (trap 5).
3. **The consistency gate** (C2, stop criterion 2): derive on the first half, confirm on the second.
4. **Exploratory, reported separately:** `TAILS_ANALYSIS_PLAN.md` §1a/§1b, then
   `TARGET_EXIT_TRIGGER_PLAN.md` Q1–Q4.
5. **Entries, sizing and fees:** what the confirmed results imply, set beside the target's measured
   practice (discrete entry sizes, flat tips per relay, failure cost). Label which parts are measured and
   which are design.
6. **Rebuild the stricter follow-list spec** (section E), every threshold declared before the data is
   looked at. `strict_list_design/DESIGN.md` must NOT be implemented; `redteam.json` there says why.
7. **`results/FINAL_MATH_ENGINE.md` and `.json`**, and the **GO / NO-GO** of section C2, stated against the
   +8.1% bar. "Not enough clean data to decide" is its own verdict. The same-slot landing test (C2 stop
   criterion 3) needs real SOL, so it is the user's decision: name it as pending, do not run it.

Before running anything heavy, tell the user the plan and the expected running time.

## Rules for this session

- **Memory.** 3.7 GB of RAM. Stream files line by line; never load the corpus. One heavy job at a time.
  `cargo --jobs 2` at most, one compile at a time.
- **Search discipline.** Few declared hypotheses; split-half out of sample; tie sets, never an argmax; n,
  clustered standard error and the discordant count on every figure. Agents are for trying to **refute**
  a finding, not for searching wider.
- **Coverage.** Carry the coverage series as a covariate, check the split against the 2026-09-14
  degradation, and rerun headline results on the clean period alone.
- **Reporting to the user.** Plain comparisons: which choice against which, on which trades, what it means
  per SOL. No H1 / W0 labels.
- **Secrets and git.** Never print the Helius key (`~/pump_scorer/.env`). Push only to
  `github.com/mdghlas/pump_scorer`, only when asked.

## The file map

**Read for the study** — the eight files above.

**Open only when a step needs it**
- `MATH_ENGINE_V3.md`, `math_engine_v3.json` — the engine currently deployed; what the final one replaces.
- `docs/study_v3/` — the study code and `rows_v3.jsonl.gz`, the frozen baseline corpus.
- `docs/study_final/interim_exit_replay/`, `interim_skip_edge/` — interim looks, already logged; reuse the
  code, do not re-derive conclusions from their numbers.
- `docs/study_final/strict_list_design/measurements.json` and `depth_study/` — the evidence behind the
  consistency finding.
- `docs/EXIT_ENGINE_SKIP_OVERLAY.md` — the exit engine as deployed in the scorer.
- `ANALYSIS_REPORT.md`, `math_engine_blueprint.json`, `docs/verified/target_system.json` — the original
  48-hour decode of the target. Where they disagree with `CENSUS_RESULT.md`, the census wins.
- `docs/target_live/` — census data, decoder, fetcher.
- `docs/launchlab/`, `docs/custom_pairs/` — only if a step touches non-pump venues (exploratory only).
- `/home/mdghlas/pump_scorer/CLAUDE.md` — the scorer's own guide, for questions about its code.

**History — keep on disk, never base a decision on it**
- `MATH_ENGINE_V2.md`, `math_engine_v2.json`, `SIGNAL_STUDY_AND_EXECUTION.md`, `docs/signal_study/` —
  superseded by v3; built on six hours and 48 hours of data and over-confident as a result. Kept because
  scorer code cites them for its constants.
- `docs/study_final/audit_findings.md`, `redteam_findings.md` — fixes already applied to the pre-registration.
- `docs/target_live/superseded/` — the 200-transaction sample whose failure cost was wrong by 18×.
- `recovered/session2`, `session3`, `agent_partials`, `workflows`, `scratchpad`, `launchlab_reverify_*` —
  raw reverse-engineering evidence.
- `math_engine_blueprint.json.pre_audit_bak`, `docs/decoding/`, `base58-2.1.1-py3-none-any.whl`.

**After the verdict, for building the live system**
- `docs/final_system/` — landing, colocation, stream limits, node1 (`FEASIBILITY_ANSWERS_DRAFT.md` is a
  draft; read it with `feasibility_redteam.json`).
- `LIVE_SYSTEM_DESIGN.md` — the 2026-09-09 design, older than the feasibility work.
- `docs/idls/` and `docs/verified/target_system.json` — instruction layouts for our own program.
