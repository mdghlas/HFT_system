# Fix batch 2 — money and safety rules (2026-10-03)

Findings: `docs/review_2026-10-03/TRIAGE.md` (L2, L3), `C_money/` (C4, C5), `HI_ops/` (HI-5), `G_scorer/` (G1),
`J_console/` (J1, J5), `D_program/` (D1, D2, D3). Prompt: `fixes/batch2_prompt.md`. Batch 1 (`fixes/batch1_book.md`) had
landed; its code was read and kept. Method per item: the test first, run on the unchanged tree to see it fail, then the
fix, then the pass. Every compile: `nice -n 10 cargo … --jobs 2`, one at a time, on the laptop (no box reachable).

## Progress

- started: read the prompt, batch 1's log, the findings / notes / patches / tests of C, D, G, J, HI-5, the refuter
  notes G1 / J1, and the code paths (`decide.rs`, `runtime/build.rs`, `runtime/mod.rs`, `runtime/live.rs`,
  `classify.rs`, `list.rs`, `ingest/mod.rs`, `ingest/status.rs`, `main.rs`, `metrics.rs` KillSwitch, `streams/rpc.rs`
  CreditMeter read only, `templates` `check_deadline` read only).
- tests written first (15: `decide.rs` 2, `list.rs` 2, `metrics.rs` 1, `runtime/tests.rs` 10, section "review batch 2"),
  against the unchanged tree. Two items needed a hook that did not exist, added INERT first so the test could compile
  and fail on the behaviour (today's behaviour exactly): `Runtime::set_credit_meter` stores the meter and nothing
  reads it (C5); `metrics::brakes_at_start` / `KillSwitch::brake_files` report nothing and refuse nothing (J5). Run:
  `nice -n 10 cargo test --features laserstream,live --jobs 2 --lib -- <the 15 names>` (log
  `bot/logs/batch2_money_prefix_20261003.log`, 1 m 08 s compile) → **0 passed, 15 failed**, each on its intended assertion:

| test | item | failure seen before the fix |
|---|---|---|
| `review_l2_a_35_copy_buy_charges_its_size_and_one_copy` | L2 | charged 0.048500595 SOL (size + all 35 tips); size + one copy = 0.011115034 |
| `decide::review_c4_the_shadow_veto_is_the_live_veto_on_the_clamped_size` | C4 | shadow `risk_veto` `Some(MaxSolPerPosition)`, live would send (None) |
| `review_c5_the_credit_meter_feeds_the_daily_credit_cap` | A6/C5/HI-5 | a meter at 1,200 credits vs a 1,000 cap: `Act` (the snapshot read 0.0) |
| `list::a_twelve_day_old_list_is_stale_at_load` (G's) | G1 | "age_s = 60 s: the 2-hour stop counts from the load" |
| `list::a_stale_list_file_is_stale_when_loaded` (J's) | J1 | "a file generated 11.4 days earlier is reported 0 s old" |
| `review_g1_the_status_line_reports_the_files_age` | G1/J1 | `ListStat { reloaded_s_ago: 60, stale: false }` |
| `metrics::a_live_start_refuses_over_a_brake_file` | J5 | a live start over `KILL` ("drain: …") is not refused |
| `decide::review_l3_a_live_trigger_at_its_deadline_slot_is_stale` | L3 | `Act` at now = trigger + 1 (the build refuses that slot) |
| `review_l3_a_trigger_decided_at_its_deadline_is_a_named_skip` | L3 | `Act`, then `build_buy:Refused(DeadlineNotAhead { bot_slot: 1007, deadline_slot: 1007 })` |
| `live_sell_frozen_215_pauses_and_never_resends` (D's) | D1 | "215 must pause, got Open" |
| `live_sell_template_bug_213_pauses_and_never_resends` (D's) | D1 | "213 must pause, got Open" |
| `live_curve_sell_6004_is_not_slippage` (D's) | D1 | `n6003` 1 (curve 6004 widened as slippage) |
| `review_d1_the_most_severe_copy_decides_the_sell_verdict` | D1 | 213 + a later 6003 → "the last copy's 6003 decided: Open" |
| `review_d2_a_guard_template_bug_stops_the_buy_lane` | D2 | 213 at the guard: kill state 0, no KILL |
| `review_d3_custom_0_is_read_at_its_instruction` | D3 | `Custom(0)` at InitializeAccount3 (index 5): kill state 1 (false `seeded_in_use`) |

## The fixes (lines as of the end of the batch)

**L2 (high with an approved-size hourly cap) — fixed.** `runtime/build.rs:877` `hour_charge_lamports`: an intent charges
`max_sol_per_hour` its size plus its costliest SINGLE copy (that copy's tip + its priority + `LAMPORTS_PER_SIGNATURE` ×
the copy's signatures; `runtime/mod.rs:387`, also used by `fixed_cost_lamports` now, `:830`), never every copy's tip — one
durable nonce, one landing; the rule is stated in the doc comment. Live `build.rs:393`; paper `build.rs:464-465`, where
the charged size is the one LIVE would have sent (`RiskSnapshot::clamp_size` on the effective caps, the clamp `decide`'s
shadow veto reads): left at the paper 1 SOL, C4's fix would only have moved the saturation from `max_sol_per_position`
to `max_sol_per_hour` (one paper buy > a 0.4 SOL/h cap). The paper position keeps the engine's size. Test
`review_l2_a_35_copy_buy_charges_its_size_and_one_copy` (a 35-path burst, live and paper): 0.011115034 SOL charged, not
0.048500595.

**C4 (medium) — fixed.** `decide.rs:497-505`: `live_size = clamp_size(size)`; live sends it, and the veto — recorded in
shadow, a skip live — is computed on it in both modes (the patch's form). Test
`decide::review_c4_the_shadow_veto_is_the_live_veto_on_the_clamped_size` (no veto at a 0.01 cap; the hour cap's
would-be veto visible again; the same key live). Existing test changed: `decide::failed_copy_cap_vetoes_and_slows`
asserted `MaxSolPerPosition` for a 1 SOL paper size against a 0.5 cap — the defect; it now asserts no veto with the
engine's size kept, and `MaxSolPerPosition` for a cap of 0 (the closed dimension).

**A6 / C5 / HI-5 (medium) — fixed.** `runtime/mod.rs:841` `set_credit_meter` (reads the meter's last-24-hour total at
start), `:847` `refresh_credits` (called at every checkpoint, `:1263`, `ops.book_checkpoint_interval_s` = 10 s), `:1040`
the snapshot reads the cached total — the meter's mutex is never taken on the trigger path. Wired in `main.rs:350`
(`start_run_mode`, live and shadow; one line outside the prompt's main.rs scope, required by the item: the runtime needs
the meter). A replay installs none and keeps 0, said in the comment: the meter counts wall-clock spend, so a shadow row
the cap marked `credits_per_day` replays without the mark. Test `review_c5_the_credit_meter_feeds_the_daily_credit_cap`
(live skip `risk_cap:credits_per_day` at 1,200 credits vs 1,000; shadow: empty meter no veto, the checkpoint picks up new
spend, would-be veto recorded).

**G1 / J1 (medium after refutation) — fixed (the generated_at form).** `list.rs:130` `ListSnapshot.generated_unix_ns`
(parsed at `parse`, so a file load, a reload and a replay's kind-6 record all carry it); `:388` `unix_ns_of_rfc3339` (the
scorer's chrono `to_rfc3339_opts(Secs, true)` form, fractions and offsets; `days_from_civil` `:431`); `:227`
`age_from_unix_ns` = `min(generated_at, load)` — from the load when the file carries no parseable stamp, and a stamp in
the future cannot make a list younger than the time since it was read; `:233` `ListSnapshot::age_s`, `:379`
`ListHandle::age_s` delegates. `ingest/mod.rs:1125` the trigger's `list_age_s` is `list.age_s(rec.recv_unix_ns)` (the
record's stamp: a replay reproduces it); `ingest/status.rs:168-172` the status line's age and `stale` are the same
figure (the field keeps its socket name `reloaded_s_ago`: `metrics::ListStat` was outside this batch's scope). `main.rs:538`
prints `generated_at` and the age at start and warns when the list is already past `list.max_age_s`; check-config prints
both and warns when stale (`main.rs:1684` — check-config lives in `main.rs`, not `tools.rs` as the prompt said). Tests:
G's `list::a_twelve_day_old_list_is_stale_at_load`, J's `list::a_stale_list_file_is_stale_when_loaded` (as a unit test,
not a new integration binary), `review_g1_the_status_line_reports_the_files_age`, plus the reader's own
`list::generated_at_parses_as_rfc3339` (round-trips every stamp `streams::civil_from_unix` prints over four centuries)
and `list::the_age_counts_from_generated_at_never_less_than_since_the_load`. Checked by hand: check-config on a scratch
copy of `config.tiers.json` (dummy seed, `HELIUS_API_KEY` set to a dummy so no `.env` is opened, no network) reports
"scorer/out_v1/follow_list.json: 500 entries, generated_at 2026-09-21T15:28:15Z — 1053277 s old" and the stale warning.

**J5 (medium) — fixed.** `metrics.rs:418` `KillSwitch::brake_files` (HALT then KILL, each with its content as the reason)
and `:465` `brakes_at_start`: LIVE refuses while either file exists, the error naming the path and the reason; shadow
returns them for a warning. `main.rs:492` calls it for `run` before the out_dir lock (a refusal is `FATAL …`, exit 2); a
shadow run prints a WARNING per file. check-config prints the brake files it finds (`main.rs:1674`). Test
`metrics::a_live_start_refuses_over_a_brake_file`. Consequence: every live run's drain leaves `KILL` ("drain: …"), so
the next live start now refuses until the operator reads and removes it — the console's pre-live checks (J5) and the
runbook step that removes it by hand must say so (docs batch).

**L3 (low) — fixed.** `decide.rs:492`: live `TriggerStale` at `now_slot >= trigger_slot + deadline_offset_slots`
(saturating), the slot `templates::check_deadline` refuses; nothing that is sent changes (the build refused that slot
already, after a nonce lease and a seed allocation it then returned). Tests `decide::review_l3_a_live_trigger_at_its_deadline_slot_is_stale`
(also asserts `check_deadline` refuses exactly that slot) and `review_l3_a_trigger_decided_at_its_deadline_is_a_named_skip`
(no `DeadlineNotAhead` refusal, nothing built, nothing leased).

**D1 / D2 / D3 (medium / low) — fixed, routed through `classify::classify`.** The live types fit without contortion:
`SentIntent` carries the build-time map (`live.rs:157` `index_map`, set at every construction: BUY / SELL `build.rs:426,
825`, RECLAIM and SWEEP in `live.rs`) and every failed copy's `meta.err` TEXT (`:152` `failed_errors`, was the bare code
`failed_codes`); `classify.rs:50` `instruction_error` reads the JSON-RPC shape (the one LaserStream's `decode_tx_error`
renders too) into `(index, IxError)`, `:68` `classify_failed` classifies it on the map (a transaction-level error: alarm
4, no row). `fill_from_get_transaction` returns the error text (`live.rs:1658`), the poll keeps it (`:1371`), and
`on_own_failed(ix, slot, err, code, …)` (`:618`) passes it on. The verdicts moved to a new `runtime/verdicts.rs` (197
lines; live.rs, already past the 900-line rule, is 1,740 lines now, 1,777 before the batch — batch 1's `recovery.rs`
precedent):
- D3: `verdicts.rs:162` `classify_copy` → `classify.rs`. `Custom(0)` at the create (index 4 legacy) is
  `StopBuyLane{audit_signatures}` → `seeded_in_use` KILL as before; at `InitializeAccount3` (index 5) it is the
  not-opened alarm (level 3), no KILL. The same code at another instruction is not our program's (213 at the sell's
  close re-arms; 213 at the BUY's own index stops nothing).
- D2: `verdicts.rs:123` `buy_failed_verdict` (from `on_own_failed` and from the status poll, `live.rs:1409-1415`: a BUY
  whose frame was lost gets the same verdict): `StopBuyLane` at the guard (213 / 215 / 216 / 201–204; 204 added to the
  guard row in `classify.rs`, the guard cannot return it today) → the kill flag, `<out_dir>/KILL` with
  "guard_template_bug: code … on intent … at slot …", one level-4 alarm `guard_template_bug` (the D patch's form);
  211 / 212 / 6042 silent; the other rows alarm at the table's level (not opened 3, CU 4, unmapped / system 4).
- D1: `verdicts.rs:33` `sell_failed_verdict`: the MOST SEVERE verdict across the copies decides (`:53`, `sell_severity`
  `:175`: template bug / AMM-persistent 6 > 215 5 > 6005 4 > operator check 3 > widen 2 > other re-send 1 > 214 0;
  all-214 still closes externally). `PauseTemplateBug(code)` for 201–204 / 213 / 221 / 222 / 224–226 and pump's curve
  6004 (`MintDoesNotMatchBondingCurve`, `classify.rs:43`, added to the `sell_keep` row with 224–226), `Frozen215` for 215,
  both with a level-4 `sell_paused` alarm and no further send; 6004 widens only at `sell_keep_amm` (the AMM's slippage)
  — keyed on the role the map names rather than the position state the patch used (equivalent: no AMM sell is built
  live); 6005 pauses as before; 2006 (an operator-check row) still re-reads the curve; every other code re-arms, alarmed
  at the table's level (`rearm_alarm_level` `:190`).
- Tests: D's `live_sell_frozen_215_pauses_and_never_resends`, `live_sell_template_bug_213_pauses_and_never_resends`,
  `live_curve_sell_6004_is_not_slippage` (one assertion added: paused `TemplateBug(6004)`), and
  `review_d1_the_most_severe_copy_decides_the_sell_verdict`, `review_d2_a_guard_template_bug_stops_the_buy_lane`,
  `review_d3_custom_0_is_read_at_its_instruction`; `classify::meta_err_is_read_at_its_instruction`,
  `classify::our_codes_and_pump_6004_are_template_bugs_at_sell_keep`. Every existing verdict test passes unchanged
  (6005 → `AmmPersistent`, 2006 → curve re-read, 6003 widening, the F2 / F4 / F5 cases). Existing test changed:
  `live::tests::a_get_transaction_reply_yields_the_fill_and_the_delta` asserted the bare code "6003" from
  `fill_from_get_transaction` — the code-alone reading; it now asserts the error text (index kept) and its `error_code`.

**Not changed / left open.** `exit_loop.rs` `PauseReason::TemplateBug` doc and `bot/SPEC.md` §6.4 / §7.4 rows still list
only 201–204 / 213 / 221 / 222 at `sell_keep` (add 224–226 and curve 6004; the live path now uses the classifier) — out
of scope (docs batch). `metrics::ListStat.reloaded_s_ago` now carries the list's age (the stop's figure); its name is for
the console batch. Residuals seen, not changed: a live sell failing 223 (`NothingToSell`) or at the close (`DropClose`)
re-arms the same template (the live sell has no "without the close" or SWEEP step); a BUY failing 6005 alarms but does not
mark the coin complete in the cache (the `curves` filter does). With the meter wired, the shipped engine v2 cap
(`credits_per_day` 1,500,000; the live L1 and `config.burst.json` carry 1e8) can now be reached by a three-feed shadow
(1.2–1.8 M a day, HI-6) — recorded as a would-be veto; the cap to run with is the user's (HI-6).

## After the fixes

- `nice -n 10 cargo test --features laserstream,live --jobs 2 --lib` → **409 passed, 0 failed** (the 15 failing-first
  tests pass; first compile after the fixes; `logs/batch2_money_lib_live_iter1_20261003.log`, and `_iter2_` after the
  verdicts moved to their own module).
- The final runs, one after another (logs `bot/logs/batch2_money_*_20261003.log`; the pre-fix run
  `batch2_money_prefix_20261003.log`):

| run | after batch 1 | after batch 2 |
|---|---|---|
| `cargo test --features laserstream,live --jobs 2` | 471 passed / 0 failed | **490 / 0** |
| `cargo test --features laserstream --jobs 2` | 447 / 0 | **466 / 0** |
| `cargo test --jobs 2` | 442 / 0 | **461 / 0** |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean | **clean** |

  +19 in each: the 15 failing-first tests and 4 tests of the new readers (`classify` 2, `list` 2).
- Files: `bot/src/decide.rs`, `runtime/build.rs` (899 lines), `runtime/mod.rs`, `runtime/live.rs`, `runtime/verdicts.rs`
  (new), `classify.rs`, `list.rs`, `ingest/mod.rs` and `ingest/status.rs` (list age only), `main.rs` (start-up
  refusal, list age at start, check-config prints, the meter wiring), `metrics.rs` (brake-file reading only),
  `runtime/tests.rs`. No config, engine, stream, relay or detector file touched. Nothing committed.
- 2026-10-03 — batch 2 done.
