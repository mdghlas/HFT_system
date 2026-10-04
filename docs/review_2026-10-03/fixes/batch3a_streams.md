# Fix batch 3a — the streams and how they stay in sync (2026-10-03)

Findings: `docs/review_2026-10-03/A_streams/` (A2, A3, A4, A5, A7), `G_scorer/tests/bot_preproc_empty_list.rs` (G2),
`B_hotpath/patches/P3_laser_stamp_first.diff` (B3 part), the triage's "stall KILL" row. Prompt: `fixes/batch3a_prompt.md`.
Batches 1 and 2 had landed (`fixes/batch1_book.md`, `fixes/batch2_money.md`); their code was read and kept. Method per
item: the test first, run on the unchanged tree to see it fail, then the fix, then the pass. Every compile:
`nice -n 10 cargo … --jobs 2`, one at a time, on the laptop (no box reachable). No network, no keys, nothing committed.

## Progress

- started: read the prompt, batch 1's and 2's logs, A's findings / notes / patches / tests, G's empty-list test, B's P3
  patch, the code paths (`streams/laser.rs`, `ws.rs`, `merge.rs`, `rpc.rs`, `replay.rs`; `main.rs` start-up, reloader,
  watchdogs; `ingest/mod.rs` gap handling; `runtime/mod.rs` `on_gap`; `decide.rs` gap / stale checks; `runtime/build.rs`
  age gate; `metrics.rs` KillSwitch; `tools.rs` feed-lead).
- design notes before the tests:
  - A5: the head must be read AFTER the new subscription (a head read when the session ends misses every slot of the
    backoff, 1–30 s, which the replay then delivers un-voided). The head is read once the subscription is up and before
    the first update is read off the stream, so the Gap carrying it is in the channel ahead of every replayed record.
  - A5: the Gap gets an optional `through_slot` (serde default, skipped when absent: every Gap written so far keeps its
    exact JSON, old recordings parse). `frame.rs` is outside the prompt's file list; the item ("carry the server's
    current slot in the Gap") needs it.
  - A7: the raw request builders keep building an empty include: `hft-bot feed-lead` subscribes pump-wide on purpose
    (`tools.rs:347,357`, the 2026-10-03 feed-lead measurement). The rule sits on the LIST path (`DynamicInclude`, the
    session's `request_dynamic`), which every run uses.
- tests written first (16), against the unchanged behaviour. Hooks the tests needed were added INERT first (today's
  behaviour exactly, batch 2's method): `laser.rs` `Task::session_lost` (the old `run` error arm, factored out, no
  `session_ended`), `Task::replay_head_gap` (does nothing), `fallback_head` (returns `from`); `merge.rs` `set` returns
  a `ListUpdate` (always `Changed`, as today); `ws.rs` `request_dynamic` returns `Option` (always `Some`); `frame.rs`
  `Control::Gap.through_slot` (nothing reads it); `main.rs` `StallWatch` (the old watchdog loop on a caller's clock,
  same writes) and `apply_list_to_feeds` (the old `set` calls). Runs: `nice -n 10 cargo test --features
  laserstream,live --jobs 2 --lib --bin hft-bot -- <names>` (logs `bot/logs/batch3a_streams_prefix_20261003.log`,
  `…_prefix_bin_20261003.log`) → **0 passed, 16 failed**, each on its intended assertion:

| test | item | failure seen before the fix |
|---|---|---|
| `laser::review_a2_a_healthy_session_resets_the_backbone_reconnect_delay` | A2 | an hour-long session, next delay 30 s (expected 1) |
| `laser::review_a3_a_record_lost_to_a_full_channel_owes_a_gap_before_the_next` | A3 | after a drop the consumer got `["laser:103"]`, no gap |
| `laser::review_a5_a_replaying_resubscription_voids_through_the_servers_head` | A5 | no `gap:1075` ahead of the replayed records |
| `laser::review_a5_the_fallback_span_overestimates_the_outage` | A5 | span 1000 (expected 1125) |
| `runtime::review_a5_a_trigger_replayed_after_a_backbone_reconnect_is_never_sent` | A5 | BUYs SENT for the replayed triggers `[1020, 1030]`; the live one at 1032 found no nonce (`no_nonce`) |
| `merge::a_reload_with_the_same_addresses_does_not_end_the_session` (A's) | A4 | `Changed` for the same addresses |
| `merge::review_a4_a_reordered_list_is_the_same_subscription` | A4 | `Changed` for a reordered list |
| `merge::an_empty_reload_never_reaches_a_trigger_subscription` (A's) | A7 | `Changed` for an empty list |
| `merge::review_a7_a_reload_of_muted_addresses_only_keeps_the_last_list` | A7 | `Changed` for a list left empty by the mutes |
| `ws::a_preconf_request_never_goes_out_without_a_signer_list` (A's, adapted) | A7 | a request with an empty `signerInclude` |
| `ws::an_empty_follow_list_never_subscribes_the_whole_program` (G's, adapted) | G2 | a request with an empty `accountInclude` |
| `ws::review_a7_a_list_feed_waits_for_an_address_before_it_connects` | A7 | a `connect` within 400 ms on an empty list |
| `main::review_a7_an_empty_reload_keeps_each_feeds_last_list_and_alarms_once` | A7 | no feed kept its list, nothing counted |
| `main::review_stall_the_watchdog_lifts_its_own_kill_after_30_s_of_frames` | stall | KILL's first line "stall: every feed silent…" (no marker), never lifted |
| `main::review_stall_an_operators_kill_is_never_touched` | stall | the operator's KILL overwritten |
| `main::review_stall_the_third_stall_kill_of_a_run_stays` | stall | no lift after 30 s of frames |

  Tests adapted from the reviewers', and why: A's `a_preconf_request_never_goes_out_without_a_signer_list` and G's
  `an_empty_follow_list_never_subscribes_the_whole_program` asserted that a request BUILT from an empty list carries a
  non-empty list — no builder can do that; they now assert the list path refuses to build one (`None`). The raw
  builders keep an empty include for `feed-lead` (above). A's same-list test also checks the `ListUpdate`.
  Found on the way: the reviewer's A4 patch compared `len` + "every new address is in the old list", so `[a, b, b]`
  read as the same as `[a, b, c]` (an address lost, no re-subscribe); the reorder test covers it.

## The fixes (lines as of the end of the batch)

**A2 (high) — fixed.** `streams/laser.rs:373` `Task::session_lost` calls `Backoff::session_ended(streamed_for)` before
`next_delay()`. `streamed_for` is measured as on the WebSocket (`ws.rs` `session`): from the subscription, and 0 when
the session delivered no data update (`SessionEnd::after`, `:318`; `on_update` returns whether the update was data).
Deviation from the reviewer's patch (it timed from before the connect): a connect that hangs for a minute and then
fails must not reset the delay. Test `review_a2_a_healthy_session_resets_the_backbone_reconnect_delay`.

**A3 (medium) — fixed.** `laser.rs:302-310` `Task.gap_pending` (+ `gap_through`, A5): a session's Gap and a dropped
record both OWE a Gap; `flush_gap` (`:388`) puts it in the channel ahead of the next record that fits; while it cannot,
that record is dropped too (counted, `count_drop` `:558`, warned on the first and every power of two, as `ws.rs`) and
the gap stays owed. An owed gap is not counted in `control_drops` (it is not lost); `WsStats.gaps` now counts the
LaserStream gaps delivered. Test `review_a3_a_record_lost_to_a_full_channel_owes_a_gap_before_the_next` (a drop, and a
session ending on a full channel).

**A5 (medium) — fixed (the head read).** `frame.rs:122-131` `Control::Gap.through_slot: Option<u64>` (serde default,
skipped when `None`: every Gap written so far keeps its JSON; test `frame::a_gap_without_a_head_keeps_its_json_and_old_recordings_parse`
uses a gap row of the smoke runs). `laser.rs:468` — a session whose subscription replays (`from_slot` set: every
reconnect after data) reads the server's head once the subscription is up (`read_head` `:431`: `getSlot` at processed
through the bot's `RpcClient` on `streams.backfill.url`, metered 1 credit, `HEAD_READ_TIMEOUT` 2 s) and `replay_head_gap`
(`:411`) puts `Gap { through_slot: head }` in the channel BEFORE the first update is read off the stream (the replay
waits in the gRPC stream meanwhile). A failed read voids `fallback_head` (`:99`): `from` + one slot per 300 ms of the
outage since the last data record (a started slot counted; faster than the cluster's ~400 ms, so it errs high) + 25
slots (`FALLBACK_SLOT_MS`, `FALLBACK_MARGIN_SLOTS`, `:87-97`), counted in `WsStats.head_read_failures` (`head_reads` beside
it; both in `run_summary.json` → `laserstream`) and warned. `ingest/mod.rs:401-411` hands the slot to
`runtime/mod.rs:884` `on_gap(slot, through)`: `gap_through_slot = max(slot, last boundary, through) + 1` — the head and
the slot after it, as for any gap. `main.rs:781` spawns LaserStream with the head read
(`LiveLaserSource::spawn_with_head`, `laser.rs:232`); `spawn` (no head: the fallback span) is kept for `feed-lead`,
which decides nothing. Why the head is read AFTER the new subscription and not when the session ends: the backoff
(1–30 s) and the connect lie between the two, and every slot of them is replayed too. Tests: the scripted reconnect at
the pipeline (`runtime::review_a5_a_trigger_replayed_after_a_backbone_reconnect_is_never_sent`: a live runtime,
LaserStream records built from signed pump buys, the session's close + gap, the resubscription's gap through 1,030,
the replayed market buy and the lead's buys at 1,020 and 1,030, then live 1,031 / 1,032 — before: BUYs sent for 1,020
and 1,030 and the live one starved of a nonce; after: `gap` ×2, one BUY, for 1,032), and at the source
(`laser::review_a5_a_replaying_resubscription_voids_through_the_servers_head`, the channel order and the failed-read
span; `laser::review_a5_the_fallback_span_overestimates_the_outage`).

**A4 (medium) — fixed.** `streams/merge.rs:110` `DynamicInclude::set` returns `ListUpdate` (`:143`: `Changed` /
`Same` / `RefusedEmpty`) and bumps the version only when the address SET changed (`same_subscription` `:132`: set
equality in any order and with any repeats; a list beyond the pre-confirmation filter's 500 (`ws::PRECONF_LIST_CAP`
`ws.rs:59`, the old inline `take(500)`) is compared in order, since the order picks the 500 that go out). The
`main.rs` comment that claimed this behaviour was rewritten (`spawn_list_reloader`: the sha changes on EVERY rewrite,
`set` decides). Tests: A's `a_reload_with_the_same_addresses_does_not_end_the_session`,
`review_a4_a_reordered_list_is_the_same_subscription` (also pins the reviewer's patch's hole, above). Existing test
`dynamic_include_bumps_its_version` unchanged and passing.

**A7 / G2 (medium) — fixed; choice at start: the feed is NOT SUBSCRIBED, the run starts.** Never an empty include:
(1) `merge.rs:110` — `set` refuses a list that leaves nothing once the mutes are out (`RefusedEmpty`, the last
non-empty set stays; the mute's own rule extended to the list path); (2) `ws.rs:276` — `request_dynamic` (the list
path every run uses) returns `None` for an empty list, and the session refuses to subscribe on it; the raw builders
keep an empty include for `feed-lead`'s deliberate pump-wide subscriptions; (3) `ws.rs:485,538` — a list feed whose
list is empty does not connect at all (no subscription, no connection credit) and waits, polling every 200 ms
(`LIST_WAIT_POLL`), for a reload with an address, then subscribes; (4) start, `main.rs:618,667`: a loud `WARNING
preconf|preprocessed: … the feed stays UNSUBSCRIBED until a reload brings one`; the preprocessed feed's old refusal
(list AND programs both empty) is subsumed by this rule and removed; the recorder header records "(not subscribed …)";
(5) reload, `main.rs:1613` `apply_list_to_feeds`: a refused feed keeps its list; ONE count per reload
(`list.empty_refusals` in `run_summary.json`), one loud `ALARM 3` line and one level-3 alarm `follow_list_empty`
naming the feeds (`RunOps.metrics`, a clone of the run's metrics producer, reaches the side threads). Why not refuse
the run: the empty list comes from a scorer restarted on an old state and fills at its next round; a run that waits
picks it up without a restart, while the backbone, the book and the exits need no list, and a list with no address has
no trigger to act on. Tests: A's `an_empty_reload_never_reaches_a_trigger_subscription`,
`review_a7_a_reload_of_muted_addresses_only_keeps_the_last_list`, A's (adapted) `a_preconf_request_never_goes_out_without_a_signer_list`,
G's (adapted) `an_empty_follow_list_never_subscribes_the_whole_program`, `review_a7_a_list_feed_waits_for_an_address_before_it_connects`
(a real `LiveWsSource` on an endpoint scheme no client speaks: no socket ever opens), and in `main.rs`
`review_a7_an_empty_reload_keeps_each_feeds_last_list_and_alarms_once` (+ the A4 rule on the reload path).

**The stall watchdog's KILL (medium) — fixed.** `main.rs:1372-1530`: the watchdog's logic is `StallWatch::step` on a
caller's clock (the thread passes ms since its start). Its KILL is written only where no KILL is
(`metrics.rs:431` `KillSwitch::place_kill_if_absent`, created exclusively: an operator's, the guard's or a drain's KILL
is never overwritten) and its first line starts with `stall-watchdog:` (`STALL_MARKER`, `stall_kill_text` `:1525`). After
`STALL_RESUME_MS` (30 s) of unbroken backbone frames (`STALL_FRAME_GAP_MS`: a stretch is broken by more than 1 s without a
frame, i.e. two missed 500 ms ticks) it is removed — only while its first line is still the marker
(`metrics.rs:447` `KillSwitch::lift_kill_if_marked`; a KILL written over it, or a bare `touch`, stays), with an
`ALARM 3` line and a level-3 alarm `buys_resumed`; a KILL that no longer carries the marker raises `stall_kill_kept`.
A stall while the watchdog's KILL is still down places no second one. The third stall KILL of a run
(`STALL_KILLS_KEPT`) says it STAYS and is never lifted. Stall alarms now also reach the console (`stall_kill`, level
4; before: a stderr line only). Tests (fake clock, real files in a temp dir):
`review_stall_the_watchdog_lifts_its_own_kill_after_30_s_of_frames`, `review_stall_an_operators_kill_is_never_touched`
(before the stall, and written over the watchdog's own), `review_stall_the_third_stall_kill_of_a_run_stays` (+ the
1.5 s hole that restarts the count, + a stall during a KILL still down); `metrics::a_kill_is_placed_only_where_none_is_and_lifted_only_by_its_writer`.

**B3 part (P3) — applied.** `laser.rs:520-524` `on_update` takes the record's receive stamp first, before the slot match
and the ~10 KB `encode_to_vec`, so a LaserStream trigger's receive → send interval covers the re-encode (the stamp used
to be taken after it, understating the in-box time by the encode). No test: two statements changed order and the effect
is a timing one; the replay below is unaffected (a replay reads the recorded stamps).

## After the fixes

- `nice -n 10 cargo test --features laserstream,live --jobs 2 --no-fail-fast --lib --bin hft-bot -- <the names>` →
  **21 passed, 0 failed** (the 16 failing-first tests, the KILL helper test and four existing tests named in the
  filter; the Gap-format test was written after this run and passes in the suites below), no warnings
  (`logs/batch3a_streams_after_20261003.log`).
- The final runs, one after another (logs `bot/logs/batch3a_streams_*_20261003.log`):

| run | after batch 2 | after batch 3a |
|---|---|---|
| `cargo test --features laserstream,live --jobs 2` | 490 passed / 0 failed | **508 / 0** |
| `cargo test --features laserstream --jobs 2` | 466 / 0 | **484 / 0** |
| `cargo test --jobs 2` | 461 / 0 | **474 / 0** |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean | **clean** |
| `cargo clippy --all-targets --features laserstream --jobs 2 -- -D warnings` | — | **clean** |

  +18 with LaserStream: the 16 failing-first tests, `metrics::a_kill_is_placed_only_…` and
  `frame::a_gap_without_a_head_…`; +13 without it (the four `laser.rs` tests and the A5 pipeline test need the feature).
  Existing tests changed: `runtime::gap_over_open_position_censors_the_window` (`on_gap(1_002)` → `on_gap(1_002, None)`,
  the signature only); `ws::the_preconf_request_carries_only_buys_and_launches_of_listed_signers` (`request_dynamic`
  returns `Option`: `.expect("a list")`); every `Control::Gap { … }` literal in tests (`through_slot: None`). None
  encoded a defect.

- **The replay check** (as the lead asked, with the coordinator's note): `bot/target/debug/hft-bot --config
  <scratch>/config.tiers.replay.json replay --pace fast --out <scratch>/replay_4
  bot/out_tiers_smoke/run_4/frames/{preproc,ws}_20261003T130000Z.hftf.gz`, from the repo root, scratch =
  `/tmp/claude-1000/…/scratchpad/batch3a_replay/`. The scratch config is `bot/config.tiers.json` with two changes:
  `list.max_age_s` 7,200 → 2,000,000 (batch 2 counts the list's age from its `generated_at`, 2026-09-21T15:28:15Z, so
  at 7,200 every trigger of the 2026-10-03 recordings is `list_stale`) and a dummy 64-hex `keys.shadow_seed` (the file
  holds a `REPLACE_WITH…` placeholder and the replay refuses it; run 4 itself used an earlier session's
  `config.smoke.json`, which differs from `config.tiers.json` in stream wiring, defaults, folders and that seed — none of
  which a replay reads for its trigger or decision rows; the seed shows only in intent signatures, not compared).
  Result: 39,084 records, 58 triggers, 0 gaps. **Trigger rows: 5,409 of 5,409 identical, in order**, to
  `bot/out_tiers_smoke/replay_4` and to the live run's own `run_4` rows. **Decision rows: 29 of 29 in the same order;
  23 identical; the 6 others are exactly the 6 `act` rows and differ in one field, `risk_veto`: `max_sol_per_position`
  then, none now.** Cause: batch 2's C4 (the shadow veto is now the live veto, on the size clamped to the 0.01 SOL cap;
  batch 2's log: the old veto "marked every shadow act `max_sol_per_position` (44 of 44 in `bot/out_tiers_smoke`)").
  Nothing from this batch shows in a row: no gap in the run, and a Gap without a head writes the JSON it always wrote.
  Counters differ only in fields added since `replay_4` was written (`leads_muted`, `leads_unmuted`,
  `sightings_first_preconf`, all 0) and `max_rss_kb`.

## Not changed / left open

- **The replay's catch-up tail (A5) [pending: the box].** The head is read once the new subscription is up; records of
  the slots produced WHILE the replay catches up (head + 2 onward) arrive late by the catch-up time, pass the gap, and on
  a LaserStream-only run their slot is the clock's. How long a LaserStream catch-up takes is not measured. To measure on
  the box: force a reconnect after a known outage and time the first record of a slot above the head; and check whether
  LaserStream fills `SubscribeUpdate.created_at` (proto field 11) with the server's creation time — an age gate on it
  would close the tail without any estimate.
- A failing reconnect loop writes one Gap per attempt (as before the batch); each re-marks the cache stale and is a
  `gap` row. Kept: each attempt is an honest hole.
- The exit loop during a replay (boundaries run through the outage's slots at replay speed) was not examined here.
- A `drain` KILL written between the watchdog's read and its removal (microseconds) would be removed; noted in
  `lift_kill_if_marked`'s doc.
- `check-config` does not yet say when the configured filters leave a trigger feed no address (the start line does).
- Docs (the docs batch): `bot/SPEC.md` §3.4 (a Gap may carry `through_slot`) and §9.4 (the stall KILL lifts itself after
  30 s of frames, the third stays); `docs/TUI_SPEC.md` alarm list (`follow_list_empty`, `stall_kill`, `buys_resumed`,
  `stall_kill_kept`, `stall_kill_file`); the runbook (a stall KILL that stays is read and removed by hand — J5's start
  rule refuses until then).
- Files: `bot/src/streams/laser.rs`, `streams/ws.rs`, `streams/merge.rs`, `frame.rs` (the Gap field, the item's own
  requirement), `ingest/mod.rs` (gap handling only), `runtime/mod.rs` (`on_gap` and its field doc only), `metrics.rs`
  (two KillSwitch functions + `KillLift`), `main.rs` (start-up, reloader, stall watchdog, LaserStream spawn, summary,
  tests), `runtime/tests.rs`, `streams/recorder.rs` / `streams/replay.rs` / `tests/{replay,detector,shred_tier}.rs`
  (`through_slot: None` in Gap literals only). No detector, outcome-rule, relay, config, engine or doc file touched
  (beyond this log and `bot/BUILD_LOG.md`). Nothing committed.
- 2026-10-03 — batch 3a done.
