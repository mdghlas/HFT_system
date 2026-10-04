# Fix batch 3b — the Padre decoder, the Padre ring, the outcome rule per cell, the drift floor (2026-10-03/04)

Findings: `docs/review_2026-10-03/padre_drift/REPORT.md` + `fix.diff` (the Padre fee form), `A_streams/` A1 (the ring
against the outcome rule; `patches/A1_padre_ring_vs_outcome_rule.diff`, `tests/padre_cross_feed.rs`),
`A_streams/design_act_without_outcome.md` (the outcome rule per source and lane), `padre_drift/REPORT.md` §8c (the
drift alarm's floor). Prompt: `fixes/batch3b_prompt.md`. Batches 1, 2 and 3a had landed (`fixes/batch1_book.md`,
`batch2_money.md`, `batch3a_streams.md`); their code was read and kept. Method per item: the test first, run on the
unchanged behaviour to see it fail, then the fix, then the pass. Every compile: `nice -n 10 cargo … --jobs 2`, one at
a time, on the laptop (no box reachable). No network, no keys, nothing committed.

## Progress

- started: read the prompt, the three batch logs, `padre_drift/REPORT.md`, `notes.md`, `fix.diff`,
  `counters_by_terminal.txt`, `bot_padre_rows_mapped.json`; A's findings, notes, the A1 patch and test, the design of
  the outcome rule per cell; the code paths (`detector/mod.rs`, `routers.rs`, `tier2.rs`, `drift.rs`,
  `ingest/mod.rs`, `ingest/lines.rs`, `ingest/status.rs`, `config.rs` streams + `live_rules`, `config_tests.rs`,
  `tests/{detector_route,detector_guards,detector,shred_tier,common}.rs`, `writer.rs`, `types.rs` StreamId).
- `git apply --check padre_drift/fix.diff` passes on the current tree.
- design notes before the tests:
  - A1: the reviewer's patch (`Duplicate` for every copy of a decided key) does not pass the reviewer's own second
    test: the backbone copy of a Padre buy decided on a pre-confirmation success comes back `Duplicate`, which the
    ingest arm does not confirm, so it is still swept as `triggers_unconfirmed`. The ring is made to tell the two
    kinds of copy apart instead: `mark_decided(key, signature)`; ANOTHER transaction of a decided intent is a
    `Duplicate` (the multicast), the SAME transaction on a second feed stays a trigger for ingest's per-signature
    rule (`duplicate_feed`, the feed lead measured, the backbone copy confirms) — as for every other terminal.
  - A1, the multicast: with "Duplicate only once decided" alone, each of the 2–3 copies of one intent would be its
    own held sighting, and the 1–2 that never land would be swept as false sightings (counted toward the mute and
    the suspension, and into item 3's false rates). Ingest therefore keeps ONE waiting copy per intent
    (`padre_waiting`, bounded by the 16-slot confirmation window): a further copy without an outcome is a
    `duplicate` row, the first copy WITH an outcome — whichever transaction of the intent it is — decides, and the
    backbone's copy of any transaction of the intent confirms it.
  - item 3, "per source" is per copy: a copy in a cell that is on may decide a sighting that an earlier copy from a
    cell that is off only held (reason `observe`); a sighting held for a per-lead reason stays held until a copy with
    an outcome, so both bool forms behave exactly as before.
  - item 3, the per-cell counters count BUYS and LAUNCHES only (what the bot acts on); a listed sell opens nothing
    and stays in the old totals.
  - the type lives in a new module `bot/src/outcome.rs` (`config.rs` is 1,750 lines, far past the ~900-line rule) and
    is re-exported from `config`; `lib.rs` gets its `pub mod` line and `main.rs` the one print that read the bool.
- tests written first (15 new or changed), against the unchanged behaviour. Hooks the tests needed were added INERT
  first (today's behaviour exactly, batch 2's method): `Detector::mark_decided` (does nothing), the config type
  `outcome::ActWithoutOutcome` (parsed, but `set_outcome_rule` keeps only the bool form and `live_rules` refuses only
  `true`), the per-cell maps and `drift_floor_alarms` in `Counters` (never written), `DriftWatch::note_trigger`
  (= `note_decoded`), `take_kits` (empty), `DriftAlarm.level`, `DriftCfg.floor_*` (unread). Run:
  `nice -n 10 cargo test --features laserstream,live --jobs 2 --no-fail-fast --lib --test detector_route --test detector
  --test detector_guards --test padre_cross_feed --test outcome_cells -- padre floor outcome cell`
  (log `bot/logs/batch3b_padre_outcome_prefix_20261004.log`) → **15 failed, each on its intended assertion** (14 other
  tests named by the filter passed: the existing Padre tests and the two tests of the config type's own parsing):

| test | item | failure seen before the fix |
|---|---|---|
| `detector_route::padre_route_fee_forms_decode_on_real_v1_bytes` (the Padre agent's) | 1 | "expected a trigger, got Discard { terminal: Padre, why: LayoutDrift }" |
| `detector_route::padre_route_fee_block_is_pinned` (the Padre agent's) | 1 | "buy_fee: the untouched bytes decode" |
| `padre_cross_feed::a_padre_buy_sighted_on_the_decoded_feed_is_decided_on_the_backbone_copy` (A's) | 2 | rows `sighting Preproc`, `duplicate Ws`: never decided |
| `padre_cross_feed::a_padre_buy_decided_on_a_preconf_success_is_confirmed_by_the_backbone` (A's) | 2 | rows `trigger Preconf`, `duplicate Ws`, `unconfirmed Preconf` |
| `padre_cross_feed::padre_multicast_copies_are_one_sighting_and_one_decision` | 2 | the landed copy is `duplicate Ws`; the sighting ends `unconfirmed` |
| `padre_cross_feed::a_padre_intent_acted_on_without_an_outcome_is_confirmed_by_whichever_copy_lands` | 2 | the acted intent is `unconfirmed … it had been decided`; the lead's next buy held `lead_pending` and never decided |
| `detector_route::padre_route_intent_dedup_before_sizing` (changed) | 2 | "the copy that carries the outcome was swallowed by the ring" |
| `detector::padre_duplicate_nonce_skipped` (changed) | 2 | "not decided yet: the copy reaches ingest" |
| `outcome_cells::each_cell_decides_its_own_copies_and_holds_the_others` | 3 | `bam/C` on: the BAM launch copy is a `sighting`, not a `trigger` |
| `outcome_cells::a_copy_in_a_cell_that_is_on_decides_a_sighting_another_cell_only_held` | 3 | the shred copy is `duplicate_feed`, never decided |
| `outcome_cells::the_counters_per_cell_on_a_scripted_sequence` | 3 | `sightings_first_by_cell` empty |
| `config::the_outcome_switch_loads_per_cell_and_a_config_that_sends_refuses_each_cell_by_name` | 3 | "bam/C: a config that sends accepted a cell that acts without an outcome: Ok(())" |
| `drift::the_floor_speaks_inside_the_hour_for_a_terminal_that_decodes_nothing` | 4 | "the floor fires inside the hour": 0 alarms |
| `drift::the_floor_is_on_the_decode_share_and_stays_silent_on_a_terminal_that_works` | 4 | 0 alarms at 11 decoded of 23 |
| `detector_guards::a_terminal_that_decodes_nothing_raises_the_floor_alarm_inside_the_hour` | 4 | `(drift_floor_alarms, drift_alarms)` = (0, 0) after 12 `layout_drift` discards |

  The two detector tests marked "changed" encoded the defect (they asserted `Duplicate` for the second sight of a key
  whatever had been done with the first — the very answer that swallowed the copy carrying the outcome); they now
  assert: a copy before any decision is a trigger, another transaction of a DECIDED intent is a duplicate, the decided
  transaction itself on a second feed is a trigger (ingest's `duplicate_feed`).
- fixes written; `nice -n 10 cargo test --features laserstream,live --jobs 2 --no-fail-fast --lib --test detector_route
  --test detector --test detector_guards --test padre_cross_feed --test outcome_cells --test shred_tier -- padre floor
  outcome cell shred sighting bam mute` → the 15 pass, with every existing Padre / shred-tier test named by the
  filter (first compile after the fixes, no warnings; `bot/logs/batch3b_padre_outcome_after_20261004.log`). Two more
  Padre tests added after that run (a sighting decided by a pre-confirmation success of ANOTHER transaction of the
  intent; an intent held in one cell and acted on in another) — they pass in the suites below.
- `bot/facts/padre_route.md`: the dated section "The fee form — 2026-10-03" appended (F.1–F.6, the counts of REPORT §2–§3).

## The fixes (lines as of the end of the batch)

**Item 1 — the Padre decoder (high) — fixed.** `padre_drift/fix.diff` applied as written (tests and fixture first,
then the source hunks; it compiled and passed without a change). `detector/routers.rs:260` `padre_route`: the fee gate
`fee_bps = u16@len-5` (`:280`) — 0 → the old account count, 100 (`tier2.rs:96` `PADRE_FEE_BPS`) → the old count + 3
(`tier2.rs:100` `PADRE_FEE_BLOCK`), any other rate → `unknown`; a count that does not fit the declared fee stays
`layout_drift` (`:293`); the block's shape is pinned (`:296`: `ta[n-2]` the same index as `ta[6]`, `ta[n-3]` and
`ta[n-1]` WSOL when they resolve; the fee wallet is not pinned); the buy size is `declared − ⌊declared·bps/10⁴⌋` in
u128 (`:358`), the sell size unchanged; every earlier check kept. Checked against the current code: the hunks apply
on the unchanged context; on the four recorded v1 transactions the decoded buy size equals the frame's own
`sol + fee + creator_fee` and the cut equals the fee wallet's credit (the test); on the replays below the cross-check
against the backbone's `TradeEvent` is `match` on 46 of 46 decided Padre triggers of the eight runs. Tests:
`padre_route_fee_forms_decode_on_real_v1_bytes`, `padre_route_fee_block_is_pinned` (the Padre agent's), fixture
`bot/tests/fixtures/padre_route_fee_20261003.jsonl` (identical to `padre_drift/fixture.jsonl`). The fee section is
appended to `bot/facts/padre_route.md` ("The fee form — 2026-10-03", F.1–F.6).

**Item 2 — A1, the Padre ring against the outcome rule (high once item 1 lands) — fixed.**
- `detector/mod.rs:254` `Detector.decided` (key → the signature the decision was taken on, bounded like the ring) and
  `:542` `mark_decided(key, sig)`. In `detect` (`:431-449`): the ring still remembers every key (`remember`), a trade
  copy is a `Duplicate` only when its intent was DECIDED and it is ANOTHER transaction of it; the decided transaction
  itself on a second feed goes on to ingest as a trigger (its `duplicate_feed`, its feed lead, the backbone's
  confirmation — as for every other terminal). A later copy of a Padre trade that the validity checks REJECT is still
  one discard and then duplicates (`reject`, `:446` — the ring's first purpose, `padre_copies_of_a_rejected_trade_…`
  unchanged and passing). The discard path is unchanged.
- `ingest/mod.rs:1079` — ingest calls `mark_decided` when it decides. `:86` `padre_waiting` (intent → the ONE
  signature of it that waits for the backbone, bounded by the 16-slot window): `:890` a further transaction of an
  intent that waits is judged as a later copy of the first — without an outcome it is a `duplicate` row (`:913`,
  never a second sighting: the copies that do not land are neither false sightings nor failures counted toward the
  mute or the suspension); WITH an outcome it decides, whichever transaction it is (the row carries the lead over
  the intent's first copy and says so; `feed_lead` is not fed by two different transactions), and what waits for the
  backbone is then that transaction (`outcome.rs:152` `requeue_as`). `:1151-1177` the `Duplicate` arm: another
  transaction of a decided intent on the BACKBONE confirms the intent's waiting copy (an intent acted on with no
  outcome is not reported as never landed because a different one of its copies landed).
- Tests: A's two (`padre_cross_feed.rs`; the second also asserts the `duplicate_feed` row and `feed_lead`), and
  `padre_multicast_copies_are_one_sighting_and_one_decision`, `a_padre_intent_acted_on_without_an_outcome_is_confirmed_by_whichever_copy_lands`,
  `a_padre_sighting_is_decided_by_a_success_of_another_of_its_transactions`,
  `a_padre_intent_held_in_one_cell_is_acted_on_in_another_and_confirmed_by_either_transaction`; the two detector tests
  changed as said above.
- Deviation from the reviewer's patch, and why: the patch returned `Duplicate` for EVERY copy of a decided key, so
  the backbone copy of a Padre buy decided on a pre-confirmation success was still swept as unconfirmed (the patch
  fails the reviewer's second test), and it left each multicast copy its own held sighting.

**Item 3 — `act_without_outcome` per source and per lane — built; the blind-entry paper arm is NOT in this batch.**
- (a) the type: new module `bot/src/outcome.rs` — `OutcomeCell` (`:29`; `of(stream, preconf_status, lane)` `:64` is
  the test ingest has made since 2026-10-03, pinned for every stream and status), `ActWithoutOutcome` (`:111`; a bool
  or `{"bam_preconf": {"C", "W"}, "shreds": {"C", "W"}}`, a cell left out = off, an unknown key refused BY NAME — a
  hand-written visitor instead of `serde(untagged)`, whose error would be "did not match any variant"; it serialises
  as it was read, so `config_effective.json` of an old config is unchanged). `config.rs:665`
  `Streams.act_without_outcome: ActWithoutOutcome`, re-exported from `config`. "shreds" = `StreamId::Shred` and
  `StreamId::Preproc`; a pre-confirmation whose status is not 1 = "bam_preconf".
- (b) `ingest/outcome.rs:79` `hold_reason(lead, stream, preconf_status, lane)`: a cell that is off → `observe` (as
  before), a cell that is on → the per-lead limits of before (`lead_suspended`, `lead_pending`, `unconfirmed_full`).
  Per source is per COPY (`ingest/mod.rs:899-912`): a later copy with no outcome in a cell that is on decides a
  sighting that was held ONLY by a cell that is off (`Sighting.observe_only`); a sighting held for a per-lead reason
  waits for a copy with an outcome. With either bool form nothing changes: `false` leaves no cell on, `true` leaves
  no sighting held as `observe`.
- (c) `config.rs:1438` `live_rules` refuses every cell that is on in a config that sends: the bool form under
  `streams.act_without_outcome` (as before), a cell under its own path, e.g.
  `streams.act_without_outcome.shreds.C` (DECISIONS 91(m)). The lead's config test
  `the_next_live_configs_carry_the_approved_size_and_a_true_shadow_twin` keeps its raw comparison and now also parses
  the file and asserts no cell is on, so the object form cannot slip a cell past it.
- (d) counters per cell (`ingest/lines.rs:316-343`, keys `bam/C`, `bam/W`, `shred/C`, `shred/W`; BUYS and LAUNCHES
  only — a listed sell opens nothing and stays in the old totals; a Padre intent counts once):
  `sightings_first_by_cell` (the copy with no outcome was the trigger's first copy, held or acted on),
  `sighting_lead_ms_by_cell` (first copy → first copy WITH an outcome — a pre-confirmation success or the backbone —
  in the `feed_lead` bins, recorded when the backbone confirms: `outcome.rs:118` `note_outcome_copy`, `:129`
  `confirm`), `sightings_false_by_cell` (never shown by the backbone within `CONFIRM_SLOTS`, the backbone whole),
  `sightings_unjudged_by_cell` (never shown, but a backbone gap overlapped the wait: `outcome.rs:203`, the entry's
  `counters.gaps` at queueing against its value at the sweep), `acted_without_outcome_by_cell` (by the cell of the
  copy acted on), `triggers_unconfirmed_by_cell` (acted and never shown, gap windows left out as for the false
  count). The old totals are untouched (`sightings_held`, `sightings_first_{shred,preproc,preconf}`,
  `sightings_decided_later`, `sightings_unconfirmed`, `acted_without_outcome`, `triggers_unconfirmed`), and the mute's
  rate and the suspension count as before.
- `ingest/outcome.rs` (new, 285 lines) holds the outcome rule's bookkeeping — `hold_reason`, `await_confirmation`,
  `confirm`, `sweep_unconfirmed` and their types MOVED out of `ingest/mod.rs` (1,630 → 1,588 lines with the new
  code), plus `Pending` (what waits under one signature: the lead, how it waits, its cells, its first stamp, its
  lead, the gap count, its Padre intent).
- Tests: `outcome_cells.rs` — `each_cell_decides_its_own_copies_and_holds_the_others` (the four cells one at a time,
  raw and decoded shreds as one cell, and both bool forms), `a_copy_in_a_cell_that_is_on_decides_a_sighting_another_cell_only_held`,
  `the_counters_per_cell_on_a_scripted_sequence` (a first sighting confirmed with its lead, a launch timed to a
  pre-confirmation success, a false sighting, one inside a gap window, a sell left out; then the same with cells on);
  `config::the_outcome_switch_loads_per_cell_and_a_config_that_sends_refuses_each_cell_by_name`;
  `outcome::tests` (2). Old bool configs: every shipped `config*.json` still parses (`shipped_configs_pass_the_relay_rule`),
  `"act_without_outcome": true` loads as `All(true)`; `shred_tier.rs` (7 tests, `set_outcome_rule(true|false, …)`)
  passes unchanged.
- Outside the listed files, required by the type: `src/lib.rs` (`pub mod outcome;`), `src/main.rs:743-747` (the one
  start-up print that read the bool now names the cells that are on).

**Item 4 — the drift alarm's floor — fixed.** `drift.rs`: `FLOOR_REASONS` = `layout_drift`, `unknown` (`:67`);
per terminal the RUN's counts (`RunCounts`: triggers, the two reasons; never reset at the hour); `:494` `check_floor`,
called on each such discard: at least `floor_min_discards` (10) of them in the run and a decoded share
`triggers / (triggers + layout_drift + unknown)` below `floor_decode_share` (0.5) → ONE alarm `decode_floor`, level 3
(`FLOOR_ALARM_LEVEL`), once per terminal per hour, named after the larger of the two reasons, counted
(`DriftWatch.floor_alarms`, `counters.drift_floor_alarms`, and in `drift_alarms`). The two thresholds are `DriftCfg`
keys with those defaults (every config loads unchanged; 0 turns the floor off). `:474` `note_trigger` — ingest now
calls it for a trigger (`ingest/mod.rs:926`); duplicates and ignores stay `note_decoded` and do not lift the share.
The decode kit: the same contents as the hourly kit (`kit_of` `:631`, shared), this hour's samples of both reasons
(the ring now also keeps `layout_drift` samples), serialised in `queue_floor_kit` (`:538`) and handed back through
`take_kits` (`:487`); `ingest/mod.rs:1188` `drain_drift` gives the bytes to the pipeline's writer thread
(`Writer::file`), so the file write is never on the decision thread (the hourly kit is written where it always was,
at the hour's close). `ingest/mod.rs:1201` `raise_drift` sends each alarm at its own level (`DriftAlarm.level`: 4 the
hourly ones, 3 the floor) and writes the `drift_alarm` row. The hourly alarm is unchanged. Tests:
`drift::the_floor_speaks_inside_the_hour_for_a_terminal_that_decodes_nothing` (9 discards silent, the 10th fires at
once, the kit's bytes and path, once per hour, again in the next hour),
`drift::the_floor_is_on_the_decode_share_and_stays_silent_on_a_terminal_that_works` (80% decoded silent; 11 of 22
silent, 11 of 23 fires; classifications never count; duplicates do not lift the share; 0 = off; the hourly alarm
untouched), `detector_guards::a_terminal_that_decodes_nothing_raises_the_floor_alarm_inside_the_hour` (through the
pipeline: one alarm after the tenth discard, its row, the kit on disk with 10 samples). Existing tests: the six
hourly-alarm tests of `drift.rs` (in `drift_tests.rs` since this batch) now build their config with the floor off (`cfg()`, `floor_min_discards: 0`) — not
because they encoded a defect: they model an hour as discards followed by `note_decoded` calls, with no trigger at
all and the discards first, which is exactly the stream the floor speaks on (three of them failed on the first full
run: an extra alarm inside the hour). What they pin, the hourly rule, is unchanged; the floor's tests use
`floor_cfg()`.

## The replays

`bot/target/debug/hft-bot --config <scratch>/config.tiers.replay.json replay --pace fast --out <scratch>/replay_N
bot/out_tiers_smoke/run_N/frames/*.hftf.gz`, from the repo root, scratch =
`/tmp/claude-1000/…/scratchpad/batch3b/` (`replay_1` … `replay_8`, each with its `.log`). The scratch config is
`bot/config.tiers.json` with two changes, as batch 3a found necessary: `list.max_age_s` 7,200 → 2,000,000 (the list's
`generated_at` is 2026-09-21) and a dummy 64-hex `keys.shadow_seed` for the file's placeholder. The replay opens no
`.env` and no socket (`main.rs` `replay`). A replay takes 3–4 s.

| run | Padre intents | decided once | never shown by the backbone | decided twice | Padre discards (before) | `duplicate` rows (multicast) | `duplicate_feed` | cross-check with the frame's `TradeEvent` |
|---|---|---|---|---|---|---|---|---|
| run_7 | 16 | **15** (9 buys → `trigger`, 6 sells → `listed_sell`) | 1 (sighted on the decoded feed, held, swept `unconfirmed`, not decided) | 0 | **0** (16 `layout_drift`) | 23 | 2 | 15 / 15 `match` |
| run_8 | 14 | **14** (6 buys, 8 sells) | 0 | 0 | **0** (14 `layout_drift`) | 17 | 6 | 14 / 14 `match` |
| runs 1–8 | 48 | **46** (26 buys, 20 sells) | 2 | 0 | **0** (48 `layout_drift`) | 69 | 16 | 46 / 46 `match` |

- The 48 discarded Padre intents of the eight runs are trades again: 46 are decided, each exactly once, on the
  backbone's copy (the config's default: no cell on); the other 2 were sighted on the decoded feed and never shown by
  the backbone — the intent failed — and are not decided, as the outcome rule requires. Every decided size equals the
  frame's own `TradeEvent` (the cross-check, 46 of 46; the buys are the fee form's net amount).
- Row patterns per intent (run_7): `sighting Preproc → trigger|listed_sell Ws → duplicate Preproc (×1–2)` on 11,
  `trigger Ws (→ duplicate_feed Preproc → duplicate Preproc ×1–2)` on 4, and `sighting → duplicate → duplicate` on the
  one that never landed. Before this batch the same 52 rows were 16 `discard` + 36 `duplicate`.
- Decisions: run_7 40 → 55 rows, run_8 63 → 77; the new rows are the Padre ones (run_7: 1 `act`, 8 `age_unknown`,
  6 `listed_but_sell`; run_8: 3 `act`, 3 `age_unknown`, 8 `listed_but_sell`). Every decision row of the live runs is
  still there, differing only in `risk_veto` (batch 2's C4) and `intent_id` (the Padre acts take ids).
- Nothing else moved: the trigger rows of every signature that is not Padre's are identical in order to the live
  runs' own rows — **17,493 of 17,493** (run_7) and **1,861 of 1,861** (run_8) — the sequence number and the one `muted`
  row aside (the live runs were made when the mute was "20 in a row"; it is "100 within 225 slots" since DECISIONS
  91(s), so that row sits 7 and 6 slots later — not this batch).
- Per cell, both runs (all four cells off): run_7 `sightings_first_by_cell` shred/W 8,577 (the spam lead `7ovu7sqY…`
  is 8,5xx of them), shred/C 1; `sightings_false_by_cell` shred/W 8,552; `sighting_lead_ms_by_cell` shred/W n 25, mean
  6.9 ms, shred/C n 1, 7.3 ms. run_8: first shred/W 277, shred/C 2; false shred/W 267; lead shred/W n 10, mean 6.5 ms,
  shred/C n 2, 2.8 ms. (The laptop's decoded feed against its WebSocket — not the box's figures.)
- No drift alarm and no floor alarm in any of the eight replays (the floor would have spoken in run_7 and run_8
  under the old decoder: 16 and 14 `layout_drift` discards, 0 triggers — the pipeline test reproduces that case).
- Sanity, not a measurement — the same two runs with the switch on (scratch configs `…replay_act.json`,
  `act_without_outcome: true`, and `…replay_shredC.json`, only `shreds.C`): one decision per Padre intent in every
  case (16 / 16 and 14 / 14 with `true`, never two); with `true` the intent that never landed is the one
  `unconfirmed … it had been decided` row; with `shreds.C` alone only the launches act
  (`acted_without_outcome_by_cell` = `{"shred/C": 1}` and `{"shred/C": 2}`), every wallet buy is held `observe`.

## Not changed / left open

- **The blind-entry paper arm is not in this batch** (design §4 item 4: a paper position opened at the moment of
  every sighting a cell would act on, false ones included, so the shadow run prices acting blind against waiting, per
  SOL). The counters built here give the count, the lead and the false rate per cell; they do not give the P&L of a
  false lane-W entry. It needs the runtime's paper book (outside this batch's files).
- **Found on the way — Padre nonces repeat.** The `ValidateNonce` u16 is not a counter: one payer's nonces on
  2026-10-03 read 49966, 31619, 56109, 9611, 41325 (`padre_drift/bot_padre_rows_mapped.json`). The ring holds 4,096
  keys with no time bound, so a payer who draws a value again while its earlier intent is still among the last 4,096
  DECIDED Padre intents has the new trade swallowed as a `Duplicate` (before this batch: among the last 4,096 keys
  SEEN — the same order of exposure). If the values are uniform, with k of a payer's intents in the ring the chance
  per new intent is k / 65,536 (0.15% at k = 100) [design estimate, not measured]. It loses a trigger, never doubles
  a position. A slot bound on the key (copies of one intent
  arrive within a slot or two, and none can land after its blockhash expires, ~150 slots) would close it; not done
  here, to be decided (the same 48 intents: no copy later than 5 slots after the first).
- The mute's rate and the lead's suspension still count a sighting the backbone never showed even when a backbone
  gap overlapped its wait (as before); only the new per-cell counters leave those windows out
  (`sightings_unjudged_by_cell`). One WebSocket-backbone reconnect can therefore still suspend the leads that had a
  sighting waiting.
- A further transaction of a Padre intent that arrives AFTER its held sighting was swept (more than 16 slots later)
  is a new sighting. In the smoke runs the copies of one intent span 0 slots on 26 of the 48 intents, 1 slot on 16
  and 3–5 slots on 6 (at most 1.4 s), well inside the window, so this was not built around.
- The floor is judged on the RUN's counts, as specified: at the very start of a run ten undecodable trades of a
  terminal before its first decoded one raise it (level 3, "decoded 0 of 10"), and in a long run a terminal that
  breaks late is the hourly alarm's to catch (the run share stays above one half for a long time). A floor on a
  sliding window would cover both; not built.
- `main.rs` prints which cells are on only where it printed before (when a shred feed is enabled); a config with
  only `bam_preconf` cells on and no shred feed starts without that line. `check-config` does not print the cells.
- Docs (the docs batch): `bot/SPEC.md` (the `streams.act_without_outcome` key's two forms and the per-cell counters;
  the Padre row of §4.3 — the fee form; §11 "detector discards" — the floor, alarm code `decode_floor` at level 3,
  `drift.floor_min_discards` / `drift.floor_decode_share`), `docs/TUI_SPEC.md` (the alarm list: `decode_floor`; the
  Before screen's "act before a result" question maps to the four cells), `bot/config.example.json` (the object
  form), `docs/DECISIONS.md` (91(m): the switch per cell; 47: one decision per intent is ingest's, the ring answers
  only for decided intents), `docs/HOW_IT_WORKS.md`.
- Scorer (REPORT §8d, unchanged): DECISIONS 92's `undecodable` gate counted Padre as decodable throughout the outage.

## After the fixes

- The first full run after the fixes (`--features laserstream,live`) showed 3 existing tests failing — the hourly
  alarm's tests in `drift.rs`, on the floor's extra alarm (explained under item 4; their config now has the floor
  off). The first clippy runs showed two `needless_borrows_for_generic_args` in the new config test (fixed) and, in
  the DEFAULT build only, a `type_complexity` error at `src/main.rs:1045` that is not this batch's: batch 3a added the
  head-read pair to the `laser_summary` tuple and ran clippy on the live and laserstream builds only, so the default
  build's stand-in annotation went over the limit unseen. Fixed with a local type alias (`LaserSummary`, default
  build only, no behaviour). The `drift.rs` tests moved to `src/drift_tests.rs` (the file was 983 lines with them;
  672 now), the pattern of `config_tests.rs` / `landing_tests.rs`. Then the final runs.
- The final runs, one after another (logs `bot/logs/batch3b_padre_outcome_*_20261004.log`; the pre-fix run
  `…_prefix_…`):

| run | after batch 3a (+ the lead's 2 config tests) | after batch 3b |
|---|---|---|
| `cargo test --features laserstream,live --jobs 2` | 508 (+2) passed / 0 failed | **527 / 0** |
| `cargo test --features laserstream --jobs 2` | 484 (+2) / 0 | **503 / 0** |
| `cargo test --jobs 2` | 474 (+2) / 0 | **493 / 0** |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean | **clean** |
| `cargo clippy --all-targets --jobs 2 -- -D warnings` | not run before (one error, above) | **clean** |

  +17 in each: `detector_route` 2 (the fee form), `padre_cross_feed` 6, `outcome_cells` 3, `outcome` 2, `config` 1,
  `drift` 2, `detector_guards` 1. Existing tests changed: `detector_route::padre_route_intent_dedup_before_sizing`
  and `detector::padre_duplicate_nonce_skipped` (they encoded A1's defect, above); the `drift.rs` hourly tests'
  shared config (the floor off); `config_tests.rs` (three assertions on the old bool field moved to the new type —
  the same meaning — and the lead's next-live-configs test also asserts no cell on the parsed config);
  `ingest/mod.rs` `sig_ring_tests` (two `Sighting` literals: the new field). `shred_tier.rs` unchanged and passing.
- The replays were run again on the final tree (the binary of the final `laserstream,live` build): run_7 and run_8
  write the same trigger and decision logs byte for byte as the replays reported above, and the same counters
  (`max_rss_kb` aside).
- Files: `bot/src/detector/{mod,routers,tier2}.rs`, `src/drift.rs`, `src/drift_tests.rs` (new: the moved tests),
  `src/outcome.rs` (new: the switch's type), `src/ingest/mod.rs`, `src/ingest/outcome.rs` (new: the outcome rule's
  bookkeeping, moved + the per-cell and Padre-intent code), `src/ingest/lines.rs` (the counters), `src/config.rs`
  (the field's type, `live_rules`), `src/config_tests.rs`, `src/lib.rs` (one `pub mod`), `src/main.rs` (the start-up
  print; the default build's type alias), `bot/tests/{detector_route,detector,detector_guards}.rs`,
  `tests/padre_cross_feed.rs` and `tests/outcome_cells.rs` (new), `tests/fixtures/padre_route_fee_20261003.jsonl`
  (new), `bot/facts/padre_route.md` (the fee section), `bot/BUILD_LOG.md`. No relay, runtime, config, engine or other
  doc file touched. No network, no keys, nothing committed.
- 2026-10-04 — batch 3b done.
