# Whole-system review 2026-10-03 — session log

The prompt is `docs/REVIEW_PROMPT_2026-10-03.md`. This folder holds every intermediate result of the review; a new
session resumes from this file alone. One dated line per completed step.

- 2026-10-03 — started. `hft-fra` does not resolve (box not set up): laptop limits hold (3.7 GB, one heavy job at a
  time, `cargo --jobs 2`). Reviewers in the workflow read code only and never compile; builds and tests run serially
  afterwards.
- 2026-10-03 — read: CLAUDE.md, HOW_IT_WORKS, NEXT_SESSION, TUI_SPEC, SHRED_FEED, DECISIONS 67–93, PROJECT_MAP §5–6,
  feed_lead RESULTS, the scorer dry-run log. Facts found while mapping: both repositories were committed and pushed at
  2026-10-03 20:00 (+03:00) — CLAUDE.md's "uncommitted" lines are stale; `scorer/out_v1/follow_list.json` is from
  2026-09-21 18:28; the dry run on the saved state listed 0 entries (1,186 dormant, 737 by gates); the release
  `hft-bot` binary is older than four source files (the debug one is current); recorded frames on the laptop:
  `bot/out_tiers_smoke/*/frames` (2026-10-03, decoded shreds + WebSocket) and `bot/out/*/frames` (2026-09-19/21, WS).
- Plan: one workflow, nine read-only reviewers (A streams, B hot path, C decision/money, D program, E relays + the
  stale-nonce probe design, F book/exits/recovery, G scorer/list, HI server+configs+ops, J console spec), each
  writing to `docs/review_2026-10-03/<surface>/`; every high/critical finding goes to an independent refuter. No agent
  compiles. Afterwards, serially: tests, fixes, the probe tool, the live config + check-config, the scorer dry run,
  the deliverables.
- 2026-10-03 — workflow launched: run `wf_bb6e5d62-c65` (script under ~/.claude/projects/-home-mdghlas-HFT-system/
  1b9a9224-…/workflows/scripts/). Resume with Workflow({scriptPath, resumeFromRunId}). Reviewers write to
  `docs/review_2026-10-03/<surface>/`, refuters to `docs/review_2026-10-03/refute/`. Meanwhile, serially: the baseline
  test builds at HEAD.
- 2026-10-03 17:25Z — baseline at HEAD green: bot tests 452 (live) / 428 (laserstream) / 423 (default), 0 failed; clippy
  `-D warnings` clean on the three builds; scorer 363 / 0, clippy clean (`baseline/summary.txt`).
- 2026-10-03 — workflow done: 24 agents, 0 errors, 69 findings over nine surfaces, 15 high/critical refuted-or-confirmed.
  Summary and the full journal copied to `workflow_summary.json`, `workflow_journal.jsonl`. Next: triage, then fixes.
- 2026-10-03 — triage written (`TRIAGE.md`). Lead's own checks: L1 Padre decodes nothing since ~09-21 (1,922/day on
  09-20 → 0, all `layout_drift`, all v1) — background agent diagnosing into `padre_drift/`; L2 the hourly cap charged
  with all 35 tips per intent; L3 decide/check_deadline disagree on slot S+1 (no cost seen); L4 refuted.
  Next: sequential fix batches (one compile at a time): F book/recovery → money/safety → streams+Padre → send/ops →
  probe tool → configs/deploy → scorer → full suite → measurements → documents.
- 2026-10-03 — batch 1 (book/recovery: F1 F6 F2 F3 F4 F5 F7 F8 C2 + a stuck-slot alarm) running as a background agent;
  prompts for batches 2 (money/safety), 4 (send/ops), 5 (probe tool) written to `fixes/batch*_prompt.md`. Padre agent's
  first finding (`padre_drift/census_today.txt`): Route now has 39/36 accounts (was 36/33) → the pinned count fails on
  2,293 of 2,293 v1 Routes; positions of mint/curve/user unchanged; sells exact; BUY declared size > executed on
  1,226/1,226 (now a bound → size from the TradeEvent). HI's guard.sh reviewed: adopt (book.json shape verified).
- 2026-10-03 — Padre agent done (`padre_drift/REPORT.md`, `fix.diff`): Padre charges a 1% platform fee since between
  2026-09-21 16:35Z and 2026-10-03 12:26Z (u16 at len-5 = 100); +3 accounts; buy size = declared − ⌊declared·1%⌋
  (1,226/1,226); the drift alarm stayed silent (≥ 50 per closed hour, runs were 3–20 min). Batch 3b prompt written
  (Padre fix + A1 ring + per-cell outcome switch + drift-alarm floor). Deploy fixes applied: hft-bot.service (no
  [Install], Wants=hft-scorer, KILL path), hft-scorer.service (--exclude-wallet-file hot.pubkey), guard.sh replaced
  (sandbox dry run: arms, counts live positions only, KILLs on credits).
- 2026-10-03 — batch 1 done (`fixes/batch1_book.md`): F1 F2 F3 F4 F5 F6 F7 F8 C2 + cap-held alarm fixed, 19 tests failed
  before / pass after; extra defect fixed (a position booked without a fill had zero reserves → its sale refused until a
  market trade). Suites 471 / 447 / 442 passed, 0 failed; clippy clean. New file bot/src/runtime/recovery.rs.
  Launching batch 2 (money/safety).
- 2026-10-03 — while batch 2 runs: scorer G5 applied in ~/pump_scorer/src/registry.rs (creators fail the consistency
  gate at listing time; test `a_creator_that_fails_the_consistency_gate_leaves_the_list`, NOT yet compiled — compile
  after batch 2). Docs corrected: RELAY_FACTS (re-read 2026-10-03 section; its E-03 line assumes batch 4 lands),
  PARITY §2.2 (the guards ask different questions), SPEC_CORE §8 (212 unreachable; curve 6004 row), TUI_SPEC (J's diff;
  revisit "to add" lines after batches 2 and 4).
- 2026-10-03 — batch 2 done (`fixes/batch2_money.md`): L2 C4 A6/C5/HI-5 G1/J1 J5 L3 D1/D2/D3 fixed (15 failing-first
  tests); suites 490 / 466 / 461, clippy clean; new file bot/src/runtime/verdicts.rs. Notes: a live start now refuses a
  leftover drain KILL (runbook!); v2 credits_per_day 1.5M now active. Next: scorer tests + dry run, then batch 3a.
- 2026-10-03 20:14Z — scorer after G5 (`baseline/scorer_after_G5.log`): 364 passed / 0, clippy clean; dry run on the
  2026-09-21 state (archive copied): 0 written, excluded_dormant 1,176, excluded_by_gates 747 (creator_inconsistent 10,
  no_motion 358, not_leader 227, undecodable 125, same_entity 27). Batch 3a (streams) launched.
- 2026-10-03 — batch 3a done (`fixes/batch3a_streams.md`): A2 A3 A5 A4 A7/G2, the stall watchdog's KILL, the laser
  stamp; 16 failing-first tests; suites 508 / 484 / 474, clippy clean; run_4 replay: 5,409/5,409 trigger rows identical,
  the 6 act rows differ only in risk_veto (batch 2's C4). Open for the box: the catch-up tail after a reconnect.
  Running the config batch (`fixes/batch6_configs.py`) in the gap, then batch 3b.
- 2026-10-03 — config batch done: bot/config.live_tiers.json (35-path send + three feeds, 0.05 SOL cap, proposed spend
  gates) and its shadow twin bot/config.shadow_live_tiers.json created; config.burst.json fixed (3 unused bloXroute
  relays out, spend gates, classes hot+strict); deployed program id in every config but the replay one; engines:
  creator_sell 0.5 SOL. Tests added in config_tests.rs (relay rule over every shipped config; approved size + true
  twin): pass. check-config evidence in `configs/`: HEAD's burst config FATAL bloxroute_ny (reproduced); the new live
  config as shipped FATAL on the empty nonce pool (by design); with placeholders filled OK, 35 paths, max bid 2.9M of
  10M lamports, WARN stale list. Launching batch 3b (Padre, ring, per-cell outcome switch, drift floor).
- 2026-10-03 — runbook restructured (A: the new box; B: before every run; C: the probe — placeholder until batch 5;
  §10/§12/§13 corrected; the trial's §0–§9, §11 under History). Decoded-feed credits recomputed from the run meters:
  140–300 credits/min with the exclusions (0.20–0.43M/day), 390–1,020 without (0.56–1.47M/day).
- 2026-10-04 — batch 3b done (`fixes/batch3b_padre_outcome.md`): Padre fee form decodes (replay of runs 1–8: 48 Padre
  intents, 46 decided once, 2 never shown by the backbone and not decided, cross-check vs TradeEvent 46/46; 0
  layout_drift); the Padre ring marks only decided intents (deviation from the reviewer's patch, which failed its own
  second test); act_without_outcome per cell (new bot/src/outcome.rs, ingest/outcome.rs) with per-cell counters; drift
  floor alarm (`decode_floor`). Suites 527 / 503 / 493, clippy clean (live + default). Left open: Padre nonce reuse
  inside the ring (a lost trigger, never a double); the blind-entry paper arm not built. Launching batch 4 (send/ops).
- 2026-10-04 — batch 4 done (`fixes/batch4_send_ops.md`): E-03 minimums for every send kind (live refused, shadow
  warned), E-09 leader map age, J2 per-core lock (bot/src/cores.rs), HI-8 isolation check, J4 commit in the version
  (`hft-bot 0.1.0 (commit …-dirty, features …)`), B2 in-box 50 µs histograms (`in_box_first_us_hist`,
  `in_box_last_us_hist`) + bounded ShadowSender, G5 lane C reads `consistent`. Suites 543 / 519 / 509, clippy clean
  (live + default); run_7/run_8 replays byte-identical to 3b's. Notes: the shadow twin shares hot_core 7 with the live
  config (runs before it, not beside it); a live start is refused until the box's cores are isolated. Launching batch 5.
- 2026-10-04 — docs while batch 5 runs: bot/SPEC.md §7.5/§7.6 inline + §15 review log; HOW_IT_WORKS (probe command,
  brakes, configs table, scorer flag); PROJECT_MAP (§5 state table, §6 steps 10 and 12–14, §7 note); REVIEW §3.7–3.10,
  §5 (the user's decisions), §6 (console). Still to write after batch 5: DECISIONS 94, STATUS_LOG, NEXT_SESSION,
  CLAUDE.md, the runbook's section C, review §7–§8, the harness run.
- 2026-10-04 — batch 5 done (`fixes/batch5_probe.md`): `hft-bot probe-lanes` (bot/src/relay/probe.rs, probe/run.rs,
  probe_tests.rs), 23 offline tests, exit codes 0/1/2/3/4; a loopback hand check of the real binary (140 copies built,
  120 posts to 30 HTTP lanes, Jito gap ≥ 1.102 s, no key in any row). Suites 566 / 520 / 510, clippy clean. Never run
  against a relay. Next: runbook C, the harness, the final verification, the documents.
- 2026-10-04 — harness 1 (laptop, release; `measure/hotpath_laptop.log`): BuyCopyBuilder::new p50 5.3 µs; first batch
  of 7 p50 308 µs (p99 1.35 ms); second batch of 28 p50 1,221 µs; all 35 p50 1.58 ms; per copy 44.8 µs of which ed25519
  20.3 µs and base58 4.7 µs. Harness 2 (replay of run_8 frames) running. Docs done so far: CLAUDE.md, NEXT_SESSION head,
  HOW_IT_WORKS, PROJECT_MAP, TUI_SPEC, RELAY_FACTS, SPEC §15, runbook A–C, REVIEW §0–§9 (numbers pending in §3.6).
  DECISIONS 94 drafted in `fixes/DECISIONS_94_draft.md` (placeholders {TESTS}, {HARNESS}). Extract files removed from
  padre_drift/ (regenerable).
- 2026-10-04 — harness 2: a replayed acting record p50 2.04 ms (18 buys, max 4.4 ms); 21 of 25,545 records > 1 ms, four
  at 9–10 ms (list record 9.0 ms). FINAL VERIFICATION on the settled tree (`final/summary.txt`): bot 566 / 520 / 510
  passed, 0 failed; clippy clean on the three builds (one lint in my own harness fixed, first attempt kept as
  `final/summary_first_attempt_clippy_lint.txt`); scorer 364, clippy clean. check-config on the final binary for the
  four configs: OK (`configs/check_config_final_*.txt`). DECISIONS 94 appended, STATUS_LOG entry, NEXT_SESSION counts,
  REVIEW filled. Remaining: a last read of the review document, the hand-over message.
- 2026-10-04 — DONE. Review document proofread (three inexact lines fixed: the hourly-cap arithmetic, the break-even
  size, the reconnect delays; what the probe can and cannot measure; the mute and filter section added). Memory note on
  node1 updated (tip floor open). Nothing committed, nothing sent, no key read. Hand-over: docs/REVIEW_2026-10-03.md
  (§5 = the user's decisions), docs/NEXT_SESSION.md (the box's steps), DECISIONS 94.
- 2026-10-04 (later) — the user's answers (DECISIONS 95): 0.05 SOL stays; node1's floor is 0.001 SOL (RELAY_FACTS,
  memory, NEXT_SESSION updated); act only on triggers with edge → the neutral row `act: false` in the five live-family
  engines (v2 keeps it on paper), test `only_rows_above_the_bar_act_in_the_engines_that_send`. Full verification
  rerun: 567 / 521 / 511, clippy clean, scorer 364 (`final/summary.txt`; the pre-95 summary kept beside it). Open with
  the user: the hourly cap's number (recommended 3 SOL/h + 0.15 failed fees), the contested-third selection build.
- 2026-10-04 (later 2) — the user's second message: do NOT remove wallets below the bar (my reading in decision 95(c)
  was wrong — to be reverted), but take nothing that loses to fees; test other exits on the least-contested leads and
  ignore them if nothing pays; the scorer must export the lead's side wallets and we check whether landing behind lead
  + side wallets pays; optimal ranking for our use; more than one position; raise the hourly cap (number delegated to
  me); "position 1 behind an uncontested lead has no edge — check and tell me"; keep the target's exit arms as shadow
  arms in the live test. Plan: (1) declared study `research/docs/study_final/results/22_edge_only_selection/`
  (DECLARATION.md written first; `select.py` running in the background, output RESULT_tables.md / result.json);
  (2) scorer: contention export, side wallets, ranking, the uncontested gate — from the study's results; (3) bot:
  contention filter from the engine, guard per the study, target exit arms on paper + on the live fill, arms report;
  (4) configs: positions and hourly cap; (5) revert 95(c); DECISIONS 96.
- 2026-10-04 (later 3) — study 22 done (`research/docs/study_final/results/22_edge_only_selection/`: DECLARATION.md
  + addendum, select.py, RESULT_tables.md (run 2; run 1 kept), result.json, RESULT.md). Held-out results, hot lane W:
  (1) position-1 FLIP behind the least-contested third nets +0.005 / −0.001 per SOL filled at arrival 113 / 175 and is
  47–50% of all position-1 fills — the user's claim confirmed; (2) hold5 on that third nets +0.032 / +0.028 (chosen
  first half, confirmed second); (3) side wallets: 32–40% of triggers, persistent per lead; fills behind them pay less;
  the side-inclusive floor (lead's own median side volume over all triggers, cap 5 SOL, no stranger) gains +0.0054 ±
  0.0008 / +0.0033 ± 0.0005 per send (mid / high, paired) at the same net per SOL filled — adopted; (4) ranking by the
  lead's own EV per send at our arrival: top third +0.058 per send, +0.097 / +0.092 net per SOL filled at 113 / 175;
  the gate "score ≤ 0 → not listed" refuses 87 leads that earn +0.003 ± 0.002 — adopted.
  Config/engine edits done by the lead (not yet compiled): neutral row acts again in the five live-family engines
  (95(c) reverted), test `every_shipped_engine_keeps_the_studys_three_acting_rows`; risk: max_open_positions 3 (engine
  L1 too), max_sol_per_hour 8.0, failed_copy_fees 0.15 in live_tiers / twin / burst; config test updated.
  Batches: 7 (scorer: ev_arrival, order, gate, contention, exit, side wallets) RUNNING; 8 (bot: list hints, exit by
  third from the engine, side reference from the list + per_lead in the live configs, k_strangers, landing report by
  third) and 9 (target exit arms, switches, arms on the live fill, arms report) prompts written in `fixes/`.
- 2026-10-04 (later 4) — batch 7 (scorer) first pass done (`fixes/batch7_scorer.md`): flags, `arrival_stats`
  (ev_arrival, fill share, contention share/third, assigned exit), gate `no_edge_at_arrival`, list order by
  ev_arrival, bot_hints (incl. side_wallets identities via a bounded SideBook, side_sol_p50_all), a 25th optional
  element `strangers0` in the outcome extension (checkpoint-compatible; a checkpoint written by the new build is not
  readable by the old one), `--backfill-rows` fills the stranger count; our own excluded keys no longer count as
  strangers. 383 tests, clippy clean. Dry run: 296 scored wallets carry ev_arrival (headline set ≥ 2 SOL).
  Sent back for a follow-up: (A) compute the arrival statistics over triggers ≥ 0.5 SOL (the bot's floor and the
  study's rows) — decided by the lead; (B) check why side_sol_p50_all > 0 on only 2 of 1,126 leads when the study's
  rows show 108 of 363 hot leads. Batch 8 (bot) starts after the follow-up reports.
- 2026-10-04 (later 5) — THE STUDY WAS CORRECTED. The scorer follow-up's cross-check found study 22's (and 21e/21f's)
  hot population kept creation-slot (age 0) rows the bot never acts on. Reran on the bot's population (age 1–300,
  curve ≤ 60 SOL): runs 3 and 4 (`RESULT_tables.md` = run 4; runs 1–3 kept; RESULT.md rewritten; the run-2 page kept as
  RESULT_run2_superseded.md). What survives: the least-contested third earns little at our arrival (+0.024 / +0.013
  net per SOL filled at 113 / 175 vs +0.094 / +0.089 most contested; 41–44% of P1 fills); ranking by the lead's own
  EV per send at arrival (flip) is the best of four (top third +0.082 / +0.070 net per SOL filled). What does NOT
  survive: hold5 on the low third (not confirmed: +0.009 ± 0.007), the side-inclusive floor (gains nothing: 6 of 143
  leads), the size of the ranking's gain. The gate "score ≤ 0" fails the declared test at 113 (refused leads +0.0045 ±
  0.0019 per send) — kept ON as the user's rule (break-even leads), one flag to re-admit.
  Scorer follow-up 2 RUNNING (flip-only score, bounds 0.70/0.88, unknown age left out, texts). Batch 8 prompt
  rewritten: no exit change, guard stays tight; list hints, k_strangers, third on rows, landing report by third,
  check-config prints, engine derivation notes. Batch 9 (arms) unchanged.
- 2026-10-04 (later 6) — batch 7 complete after follow-up 2 (`fixes/batch7_scorer.md`): flip-only `ev_arrival` over the
  bot's population (age 1–300 known, curve ≤ 60, trigger ≥ 0.5 SOL; flags `--arrival-trigger-min-sol`,
  `--arrival-max-age-slots`), bounds 0.70 / 0.88, gate `no_edge_at_arrival` ON with the plain text, order by ev_arrival,
  hints incl. side_wallets identities. Scorer 384 tests, clippy clean. Dry run on the 2026-09-21 state: 759 registered
  wallets pass every gate (dormancy ignored), 79 carry an ev_arrival, 31 refused by the arrival gate. Batch 8 launched.
- 2026-10-04 (later 7) — batch 8 done (`fixes/batch8_bot_selection.md`): list hints read; `k_strangers` / `side_ahead`;
  the lead's third and ev_arrival on the rows; landing report prints the middle + most-contested thirds first (the
  pass line's population), judged also on k_strangers; check-config prints the hints' coverage; engine derivation notes.
  573 / 527 / 517, clippy clean, replays of run_7 / run_8 byte-identical. It listed what assumed a single open
  position → batch 8b launched (balance committed by buys in flight, the loss stop's in-flight add-back, one position
  per coin, the cap_held alarm per holder, nonces ≥ positions). Docs done meanwhile: DECISIONS 96, CLAUDE.md,
  PLACEMENT_LEVERS correction, REVIEW §5, NEXT_SESSION, HOW_IT_WORKS, runbook, STATUS_LOG. Batch 9 (arms) after 8b.
- 2026-10-04 (later 8) — batch 8b done (`fixes/batch8b_multi_position.md`): the balance a new buy uses subtracts what
  buys in flight committed (three 0.05 SOL buys at once need 0.1727 SOL on the key); the loss stop no longer adds back
  buys that have not debited the balance (it read up to 0.15 SOL low with three in flight); one position per coin
  (`risk.max_positions_per_mint` 1, skip `mint_held`); `cap_held` per holder; nonce accounts ≥ positions
  (`NoncePoolBelowPositions`). 587 / 541 / 531, clippy clean. Batch 9 (target exit arms, switches, arms on the live
  fill, arms report) launched.
- 2026-10-04 (later 9) — batch 9 done (`fixes/batch9_arms.md`): 17 target exit arms (27 in all), verified bit for bit
  against the study's replay on 8 recorded rows (272 runs); switches `paper.arms.study|target`, `paper.late_default`;
  `paper_live_fill` rows on our own fills; `arms_report.py` (tie sets). FINAL VERIFICATION on the settled tree
  (`final/summary.txt`; earlier summaries kept beside it): bot 602 / 556 / 546, scorer 384, 0 failed, clippy clean on all
  builds. check-config on the final binary: OK for the live config and its twin (`configs/check_config_final2_*.txt`).
  Docs: DECISIONS 96 complete ((a)–(j)), STATUS_LOG, NEXT_SESSION, HOW_IT_WORKS, REVIEW §10, CLAUDE.md, PLACEMENT_LEVERS
  correction, runbook. DONE for this turn; nothing committed.

## 2026-10-04 — the user's third message (coin age, between side wallets, least size)
- Declared (22 `DECLARATION.md`, third addendum F, G; H; I) then ran `between_and_age0.py`, `breakeven.py`,
  `older_coins.py` and the fill-position table. Results page: `22_edge_only_selection/RESULT_addenda_F_to_I.md`.
- Findings: in-between fills are real (+0.118 per SOL) but rare at our arrival (+0.0005 per send at 113); creation-slot
  wallet buys come from wallets the scorer gates off (no change); coins older than 300 slots look as good at our arrival
  (15,347 triggers against 23,541) → paper family `paper.age_out` (batch 10, prompt `fixes/batch10_prompt.md`);
  break-even size 0.02–0.045 SOL with perfect landing, 0.08–0.105 at the bar's arrival; "every trade loses to fees at
  0.05" corrected (DECISIONS 96(b) note, 97(c), memory).
- Docs: DECISIONS 97, CLAUDE.md §5 + "1–97", NEXT_SESSION, REVIEW pointer, RESULT.md pointer. Nothing committed.
- Batch 10 done (`fixes/batch10_age_out.md`; logs `bot/logs/batch10_*`): `paper.age_out` built; decide proven unchanged
  (600,000 seeded draws vs the verbatim old function); replay byte-identical off, only added rows on. Counted from the
  logs myself: 613 / 567 / 557 passed, 0 failed; both clippy runs finished clean. DECISIONS 97 note, NEXT_SESSION,
  STATUS_LOG updated. Turn DONE; nothing committed.

## 2026-10-04 — the user: "we need to act as fast as possible for all our triggers"
- Checked first: lane-W buys carry the guard's tracked-wallet check (`tracked_min` 1 in every live engine row), so a
  false wallet sighting usually reverts on chain (≈0.0018 SOL) — my earlier "bigger risk on wallets" was overstated;
  the residual case is a lead that already held the coin.
- Tried to lift the live refusal of `streams.act_without_outcome` (`Config::live_rules`), update its tests and switch
  all four cells on in the live config and its twin: REFUSED by the session's permission classifier (it removes a
  safety check). Nothing was changed; left for the user to approve or do. Not to be attempted another way.

## 2026-10-04 — first sight approved; commits; SYSTEM_LIVE
- The user approved first sight on the condition that only buys/creates can trigger; verified in `detector::detect`
  (launch or tier-2 trade of pump/PumpSwap or the four terminals; routers discarded; sells never open). Lifted the live
  refusal, all four cells on in the live config + twin; tests 613/567/557, clippy clean, check-config OK
  (`configs/check_config_d98_*`). DECISIONS 98 + doc corrections.
- Committed HFT_system `fe50f6d` and pump_scorer `696da2e` (user's identity via -c, global config untouched). No push.
- `~/SYSTEM_LIVE`: clone of fe50f6d filtered to bot/ program/ deploy/ + 11 docs (6 commits); study engine copied to
  bot/engine/FINAL_MATH_ENGINE.json and tests/configs repointed (the six engine files left byte-identical: a sed had
  touched their provenance note, restored); scorer -> ../pump_scorer link; deploy paths; new CLAUDE.md/README/tui
  README; DECISIONS 99, STATUS_LOG, queue note. Tests there 613/567/557, clippy clean, check-config OK. Committed
  `008d300`, no remote. Here: frozen notices, CLAUDE.md §0, DECISIONS pointer, queue pointer.

## 2026-10-04 — bids like the target (capped), 0.75 SOL (SYSTEM_LIVE decisions 101, 102)
- Batch 11 (agent; brief `~/SYSTEM_LIVE/docs/batches/batch11_bid_ladder_prompt.md`, log `batch11_bid_ladder.md`): his
  bid shares (21g, `RESULT_bid_shares.md`), the capped ladder, two bid levels on the fastest paths, money accounting on
  the costliest copy, rivals' fees on landing rows, ALT cache across restarts, market floors (Jito tip floor p75, Helius
  high), size 0.75 + risk scaled (sent mid-batch). 645/599/589.
- Size: study 22 J declared (no size ≤ 1 SOL under stress), J-sens (misses ≤ 0.0046 → 0.75), J2 on the built ladder
  (0.5 passes (a) but top bid 0.028 < 0.039; 0.75 → 0.042). Chosen 0.75; loss stop 0.6, 120 SOL/h, 0.3 SOL/h fees.
- My brief's error fixed: W = the hot lead's own third, not the LOWER (edge_per_sol_by_third_classes ["hot"]); unit tests
  read no .env (ENV_FILES). Tests 646/600/590, clippy clean, check-config OK. DECISIONS 102, CLAUDE.md, HOW_IT_WORKS,
  runbook funding (≈3.1 SOL), NEXT_SESSION. Nothing committed (SYSTEM_LIVE: the console prompt's step 0 commits).
- 2026-10-04: K (our edge with the built bids by size and exit, beside the target): 22_edge_only_selection/RESULT_realistic_table.md; summary in RESULT_addenda_F_to_I.md §K.
- 2026-10-04: L (scenarios: landing speed x size x lane, per day): 22_edge_only_selection/RESULT_scenarios.md (+ creator volume note: ~590 launches/day for a 100-creator list).
