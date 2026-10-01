# S1 — Step 3C (feeds) and 3D (decision thread): change list for the implementer

Survey of 2026-09-30, read-only, no cargo. Line numbers are today's (`git status` of 2026-09-30). Plan: `docs/NEXT_SESSION.md`
step 3C/3D; evidence: `docs/PLACEMENT_LEVERS.md` §2, §4, §5. Order of work: C2 (delete) → C1 → D2 → D1 → D3, replaying the same
frames after each step (`tests/replay.rs::replay_fast_equals_paced`, `hft-replay-join --diff`).

## 0. What the survey found that the plan did not say

1. **The first-arrived copy is already the one acted on.** `ingest/mod.rs:725` `if self.seen_triggers.insert(&view.signature)`
   decides once per signature, on the first record the consumer sees; the merge (`streams/merge.rs:201-227`) hands records out
   by `recv_mono_ns`, which every source stamps at receipt inside its task (`ws.rs:552`, `laser.rs:368`). So "ordered" and
   "first" are the same copy — the hold only delays it. No dedup change is needed for 3C's first bullet; only the hold goes.
2. **Two holds, not one.** Besides `MERGE_SETTLE` (500 µs, `merge.rs:84`), the consumer sleeps **1 ms** whenever no head is
   waiting (`merge.rs:223`), so a trigger arriving on an idle feed waits up to 1 ms (median 0.5 ms) on the pinned core.
   Together they are most of the "1.0 ms in-box path" of `PLACEMENT_LEVERS.md` §4.
3. **`paper.open_trigger` runs before `build_buy`** on the trigger path (`runtime/mod.rs:880-882`): two paper positions and
   ten `ArmSpec`s (Vec allocations) are built between the decision and the send.
4. **Node1 kind-9 data records never reached the node1 recorder**: `frame.rs:157` routes kind 9 (`_ => StreamId::Ws`) to the
   WS recorder, so the 2026-09-23 hour's datagrams sit inside `ws_*.hftf`; the `node1_*.hftf` files hold only the header and
   control records (`stream: Node1`). Replay compatibility is therefore two separate cases (C2).
5. **The 900-line rule** is not in `bot/SPEC.md` (no such text there); it is the BUILD_LOG's standing rule
   (`bot/BUILD_LOG.md:395-398`, "every file under bot/src ≤ 900 lines"). Four files already break it: `main.rs` 1,367,
   `runtime/mod.rs` 1,133, `book.rs` 1,065, `config.rs` 1,047. New code below goes into new files; C2 and D2 shorten two of them.
6. **Core pinning exists**: `main.rs:392-410 pin_this_thread` (`sched_setaffinity`), applied at `:747` to the consumer thread
   from `ops.hot_core` (`config.rs:541`); `config.live*.json` set `hot_core: 7, require_pinning: true`; the old box had
   `isolcpus=7 nohz_full=7 rcu_nocbs=7` (`deploy/VPS_RUNBOOK.md:149`). The new server must carry that kernel line: without
   `isolcpus`, the tokio workers (`main.rs:514`, 2 threads), the four recorders, the writer and the chain reader may be
   scheduled onto core 7 — nothing in the code keeps them off it.

## C1. Remove the merge hold and the idle sleep — `streams/merge.rs`

**Today** (`merge.rs:80-84, 176-188, 201-227`): `pub const MERGE_SETTLE: Duration = Duration::from_micros(500);` and in
`next()`: `if !self.awaiting() || self.clock.mono_ns().saturating_sub(mono) >= MERGE_SETTLE.as_nanos() as u64 { return
self.heads[i].take(); } std::thread::sleep(Duration::from_micros(100));`. `awaiting()` is true while **any** open live source has
no head, and the pre-confirmation feed is sparse (SPEC §3.2), so with preconf on every LaserStream record waits 500–600 µs in
steady state; with no head at all: `std::thread::sleep(Duration::from_millis(1))` (`:223`).

**After**: emit the smallest head as soon as it exists; keep a wait only for the injector while `armed` is true (a list reload,
`merge.rs:99-107`, sub-millisecond and rare) — `awaiting()` keeps just its injector clause. Replace the idle sleep by a spin
(`std::hint::spin_loop()`) for up to ~200 µs, then `std::thread::yield_now()`, and never `sleep` when `hot_core >= 0` (pass a
`spin: bool` into `MergedLive::with_injector`; the laptop keeps the yield). Add two counters to `ingest::Counters` via the merge
(expose `MergedLive::reordered()`): `merge_reordered` = a head emitted with a stamp older than the last emitted stamp, and
`merge_reorder_max_ns`. `MERGE_SETTLE` is deleted, not tuned to 0.

**Tests** (`merge.rs` tests, `Canned` source): `merged_live_emits_a_lone_head_without_waiting` — source A holds one record, B
is open and empty; `next()` returns in under 100 µs of wall time (`Instant`), not ≥ 500 µs. `merged_live_still_orders_two_present_heads`
— both heads present → the smaller stamp first (keeps `merged_live_emits_in_recv_mono_order`). `merged_live_counts_a_reordered_head`
— A emits stamp 10, then B produces stamp 5 → 5 is still emitted and `reordered == 1`, `reorder_max_ns == 5`.
`merged_live_waits_only_for_an_armed_injector` — armed injector → the frame waits; unarmed → it does not.

**Risks.** *Replay contract (SPEC §11, 0 differing lines)*: replay sorts the per-stream files by `recv_mono_ns`
(`replay.rs:114-116, 178`), so live and replay can now differ on a trigger both feeds deliver within the stamp-to-channel skew
(tens of µs; the preconf lead is p50 7–8 ms, decision 70). The decision itself is feed-independent — both paths decide on the
cache before applying the transaction's events (`ingest/mod.rs:393-397`, `:554-560`) — but `first_seen`, `first_seen_recv_ns`
and the `xcheck` fields on the trigger line can differ. Write that tolerance into `bot/EXIT_CRITERION.md` and the join
(`hft-replay-join --diff` ignores `first_seen*` on rows whose signature `merge_reordered` names; count them). Recorder order is
unaffected: files are per stream. *Hot path*: the spin burns the isolated core — that is what it is for; on the laptop the
yield keeps `cargo test` cheap. *Shadow contract*: untouched.

## C2. Remove the node1 Tx Stream code (node1 stays as a relay)

**Today**: `streams/udp.rs` (146 lines, `LiveUdpSource`, kind-9 re-framing) declared at `streams/mod.rs:17 pub mod udp;`;
`main.rs:541-552` spawns it (`if cfg.streams.node1_txstream.enabled { … Recorder::spawn(&frames_dir, StreamId::Node1 …`),
`:614-617` recorder + stats, `:634` its stop flag in `stops`, `:703-705` stall-watchdog sources, `:762-764` pushed into the merge,
`:779-782` summary, `:842` `"node1_txstream": node1_summary…`; `config.rs:192-201` `pub struct UdpEndpoint { enabled, bind_port }`,
`:296-299` `pub node1_txstream: UdpEndpoint` (`#[serde(default)]`, inside a `deny_unknown_fields` struct); `types.rs:57,68,79,90`
`StreamId::Node1` (`ALL: [StreamId; 6]`, index 5); `clock.rs:14 per_stream: [AtomicU64; 6]`; `frame.rs:36-40` `pub const NODE1: u8 = 9;`
and `kind::ALL: [u8; 10]`, `:240` `stream_name`; `ingest/mod.rs:249` `kind::NODE1 => self.on_preconf(rec, StreamId::Node1)`,
`:407-413` `frames_node1 / bytes_node1`, `:728` `triggers_first_node1`; `ingest/lines.rs:156-158, 201` the counters;
`README.md:5` ("optional node1"); SPEC §3.2 "the four live sources".

**After**: all of the above deleted; `StreamId::ALL` has five entries and `clock.rs` five slots; `kind::ALL` nine kinds with
**byte 9 and stream byte 5 reserved, never reused** (a comment at each constant block). `Streams` drops the field; because of
`deny_unknown_fields` a config carrying `"node1_txstream"` is refused at load with the existing unknown-field error. Measured
2026-09-30: no `bot/config*.json` and nothing under `deploy/` carries the key (`grep -l` finds none), so only a hand-written config
or an old run's `config_effective.json` reused as input would trip it — the refusal message names the field, which is enough.
`scripts/analysis/node1_ab.py` stays (it reads the 2026-09-23 run's outputs, not the bot).

**Replay of old recordings** — two cases, both must be clean: (a) a kind-9 record inside a `ws_*.hftf` file → `Pipeline::handle`'s
`_ => {}` arm (`ingest/mod.rs:268`) skips it and `records_by_kind[9]` counts it — nothing else to do; (b) a `node1_*.hftf` file →
`recorder.rs:36-38 stream_from_byte(5)` is `None`, `read_prefix` returns "bad stream kind" and `ReplaySource::open` (`replay.rs:121-125`)
fails the **whole run**; its kind-0 header also carries `"stream":"Node1"`, which serde can no longer parse. Change `open` to skip
such a file with a warning and a `files_skipped` entry in `stats()`, and make `run_id_of` (`:145-160`) skip it too.

**Tests**: `replay_skips_a_retired_stream_file` (`streams/replay.rs` tests: write a ws file plus a file with prefix byte 5 and a
header JSON containing `"stream":"Node1"` and one kind-9 record; `open` succeeds, ws records replay, `files_skipped == 1`);
`kind_9_record_is_skipped_by_the_pipeline` (`ingest` tests: `records_by_kind[9] == 1`, `frames_preconf == 0`, no trigger line);
`stream_id_indexes_are_dense_and_five` (`types.rs`: `ALL[i].index() == i`, `ALL.len() == 5`); `config_with_node1_key_is_refused`
(`config_tests.rs`); `recorder_roundtrip_all_kinds` unchanged (`all_kinds` never held a kind 9).

**Risks.** *Hot path*: none. *Shadow contract*: none. *900-line rule*: `main.rs` loses ~25 lines (still 1,340; not fixed here).
*Serde*: `StreamId` is serialised by name in headers, clock marks, trigger lines and metrics; only the old node1 header case
above matters, the trigger logs are read as `serde_json::Value` (`ingest/mod.rs:1024`) and by Python.

## C3. Act on whichever copy arrives first — mostly configuration, plus a measurement

**Today**: dedup already picks the first consumed copy (§0.1). What stops it live is config: `config.live.json` has
`preconf.enabled = false` (decision 70: ~650k credits/h with BAM for a p50 7–8 ms lead); `config.live_preconf.json` has it on
with `regions: []`. The duplicate only bumps `dup_trigger_feed` (`ingest/mod.rs:736`): the lead of the first copy over the second
is not written anywhere per trigger.

**After**: (1) the live config for step 4/5 enables preconf with the regions the letter asks about — **the credit budget and the
plan upgrade are the user's decision** (`NEXT_SESSION.md` step 2.4 and the letter); do not flip it silently. (2) Record the lead:
keep, beside `seen_triggers`, a bounded map `sig → (first_seen, recv_mono_ns)` (same `SigRing` shape, `ingest/mod.rs:1036-1059`,
plus a stamp) and on the duplicate emit a `"duplicate_feed"` trigger line with `first_seen`, `second_seen`, `lead_ns`, and a
histogram counter `feed_lead_ms_hist` per pair. That is exactly the pair Helius asked for (step 2.4) and the input to the
"acted on first" claim in the trial report. (3) `on_laser` (`ingest/mod.rs:457-564`) reads `SubscribeUpdate.created_at` from the
decoded proto and writes `feed_created_at_unix_ns` on the trigger line (step 2.4 wants it; it costs nothing on this path).

**Tests**: `second_sighting_writes_a_duplicate_feed_line_with_its_lead` (preconf record then laser record of one signature →
one `trigger` line, one `duplicate_feed` line with `lead_ns == Δ recv_mono_ns`, `dup_trigger_feed == 1`, one `on_trigger` call);
`preconf_first_then_laser_applies_events_once` (already the design: `seen_events` — assert `apply_events` ran exactly once, from
the laser copy). **Risks**: the map is one more `HashSet` insert per listed-signer frame (µs); replay-clean unaffected (the same
frames produce the same duplicate lines, modulo C1's tolerance). No shadow change.

## D1. Replace the whole-book write before every send by a journal append — `runtime/build.rs:217, :636`, `runtime/mod.rs:1004-1024`

**Today**: `self.queue_book_write();` runs after the intent is pushed as `Built` (`build.rs:204-217`) and before
`send_copies` (`:218`), and again for SELLs (`:636`). `queue_book_write` does `serde_json::to_vec_pretty(&self.book.to_file())`
and the same for `NonceFile`, then `self.writer.file(…)` (`writer.rs:99-111`, `try_send` into a 64-slot queue; the fsync + rename
run on the writer thread). `to_file()` clones every position and intent (bounded at `BOOK_HISTORY = 2_000` each,
`runtime/mod.rs:975-993`) and `seeds_used` (one 12-byte string per intent, never pruned by design, §6.3) — hundreds of KB
serialised and allocated on the decision thread per send, once the book is full. The crash rule it serves (SPEC §7.6, test
`intent_checkpointed_before_send`, `runtime/tests.rs:355-376`): the intent with its seed, nonce and copy signatures is queued to
disk as `Built` before the first copy leaves.

**After**: a journal `<out_dir>/book_journal.jsonl`. Before the send, serialise one line — `{"seq", "run_id", "intent": BookIntent,
"next_intent_id", "nonce_slot": NonceSlot (the leased one, InFlight)}` (~400 bytes) — and queue `Job::Append { path, line }`
(new job kind in `writer.rs`; the writer keeps the file open and does `write_all` + `flush`; ordering stays FIFO with the snapshot
jobs). The periodic `checkpoint()` (`runtime/mod.rs:978-998`, every `ops.book_checkpoint_interval_s` = 10 s) still writes the
full `book.json` and `nonces.json`, now carrying `journal_seq_applied`, followed by `Job::Truncate(journal)` — FIFO guarantees the
snapshot lands first. Restart (`runtime/mod.rs:340 Book::load_checked`): load the snapshot, then fold journal lines with
`seq > journal_seq_applied`: push the intent (phase `Built`), add its seed to `seeds_used`, set `next_intent_id`, restore the nonce
slot as `InFlight` so §7.3 decides it. A torn **last** line is tolerated and counted; a torn earlier line refuses the start, exactly
like a bad `book.json` (`book.rs:772-790`). The five `queue_book_write` calls in `runtime/live.rs` (`:362, :383, :928, :1003, :1261`)
are chain-verdict paths at the boundary, not the trigger path — leave them as snapshots. Phase moves after the send
(`build.rs:228`) stay un-journaled: the next snapshot carries them, and a crash in between leaves `Built`, which §7.3 already
resolves (unchanged design). Put the journal in a new `src/runtime/journal.rs` (`runtime/mod.rs` is over the line already).

**Tests**: `intent_journaled_before_send` (replaces the body of `intent_checkpointed_before_send`: after `on_trigger`, finish the
writer, read the journal — the intent is there as `built` with its seed; `book.json` need not exist yet);
`journal_folds_onto_the_snapshot_at_restart` (snapshot `next_intent_id = 5`, journal with 5 and 6 → loaded book has both intents,
both seeds in `seeds_used`, `next_intent_id == 7`, the nonce `InFlight`); `a_torn_last_line_is_tolerated_a_torn_middle_line_refuses`;
`checkpoint_truncates_the_journal_after_the_snapshot` (writer order); `trigger_path_serialises_under_1_kib` (journal line length for
a five-copy intent); `no_snapshot_on_the_trigger_path` (a `book_snapshots` counter unchanged across an acted `on_trigger`).

**Risks.** *Crash rule*: identical semantics — queued-before-send, FIFO (today's write is also only queued, not completed, before
the send). *Replay*: `book.json` is outside the replay-clean diff (`runtime/mod.rs:439`). *Other readers*: `hft-amm-sell.rs:79`
reads positions from `book.json` — positions are snapshot-only, unaffected. *Shadow*: file under `out_dir`, allowed. *Hot path*:
one small `String` per send instead of a whole-book clone; `nonces.json` no longer serialised per send.

## D2. Precompute a coin's addresses at first sight; one message per intent, patched per copy

**Today**: `templates/buy.rs:230-239` derives `seeded` (`wire::seeded`, one sha256), `uva`, `bonding_curve`,
`associated_bonding_curve`, `creator_vault`, `bonding_curve_v2` — five `find_program_address` loops — **per copy**, because
`runtime/build.rs:132-170` calls `build_buy(&params)` once per relay target (`for target in targets { … match build_buy(&params)`),
then builds the eight instructions (`:242-276`, `Vec`s of `AccountMeta`, `ix_data`) and compiles + signs per copy. `build.rs:112`
derives the lead's ATA when the detector did not carry it; `:126 Recipients::rotate`, `:127 rent.exempt_minimum` per intent.
`CurveCache::insert` (`book.rs:165-167`) already derives `bonding_curve` once per coin for `pda_to_mint`.

**After**: a `CoinAddrs { bonding_curve, associated_bonding_curve, creator_vault, bonding_curve_v2 }` stored beside the
`CurveState` in `CurveCache` (new `src/coin_addrs.rs`; a second `HashMap<Pubkey, CoinAddrs>` in the cache, filled in `insert` from
`c.token_program` and the stored creator, and in `seed_from_account` / lane C `seed_lane_c` (`runtime/fees.rs:62`) — one derivation
per coin, at first sight; recomputed in `follow_account` (`book.rs:78`) when the creator moves. Per-run constants (`uva`,
`pump_global`, `event_authority`, fee config PDAs) computed once in `Runtime::new`. `BuyParams` gains `addrs: &CoinAddrs`;
`build_buy` derives only `seeded` (per intent). One instruction list and one `Message` per **intent**; per **copy** patch the tip
instruction's account and lamports (and, after 3B, the CU price) and sign — `finish` runs per copy, the metas do not. Memory: 128 B ×
`CURVE_CACHE_CAP` 50,000 = 6.4 MB.

**Tests**: `coin_addrs_at_insert_equal_the_wire_derivations` (`Create` → `addrs == wire::bonding_curve(mint)` etc. for both token
programs); `a_moved_creator_recomputes_creator_vault` (`follow_account` with a new creator); `build_buy_derives_no_pda_with_cached_addrs`
(a `pda_derivations` counter in `wire`, asserted 0 across `build_buy`); `copies_of_one_intent_differ_only_in_tip_and_signature`
(two relay targets → message bytes equal except the tip transfer's account and lamports); `tests/templates_golden.rs` byte-identical
before and after — the regression gate for this whole step; `holder_reward_creator_vault_follows_the_stored_creator` (decide.rs:39-41).

**Risks.** *Replay-clean*: identical bytes → the golden test proves it; any difference is a bug. *Shadow*: unchanged (throw-away
key signs the same bytes). *Hot path*: removes 5×N PDA loops and N instruction-list builds per intent; `seeded` and signing stay.
*Correctness*: `creator_vault` must follow the curve's stored creator, not the launcher (DECISIONS 52); the cache invalidation on
creator moves is the one new failure mode — the test above covers it.

## D3. Move paper arms and logging off the decision thread; keep it pinned

**Today**, on the consumer thread (`main.rs:753-771`, pinned at `:747`): per record `self.record(rec.clone())` (`ingest/mod.rs:193`,
a payload clone per record for the recorder), the parse, the trigger log `emit` (`:225-230`, `BufWriter` 64 KiB → a write syscall
whenever it fills), `emit_decision` / `emit_intent` / `write_live_line` (`runtime/mod.rs:908-920`, three `BufWriter<File>`s,
`:232-245`), the drift `KitSample` with `base64_of(wire_bytes)` on every listed-signer discard (`ingest/mod.rs:761-773`), and the
paper book: `paper.open_trigger` between decision and build (§0.3, `paper.rs:554-586`: 2 positions × `arm_specs()`), `paper.on_trade`
for every backbone trade (`runtime/mod.rs:657-667`), and at every slot boundary `paper.on_slot_boundary` (`boundary.rs:136` →
`paper.rs:667-700` → `run_all` = 10 arms × ≤ 91 slots + serde + a file write) **before** the live exit evaluation (`boundary.rs:140-145`),
so a SELL decision queues behind paper valuation.

**After**: (1) reorder `on_trigger`: `build_buy` + send first, `paper.open_trigger` after (it reads only `t`, `curve`, `plan` —
identical lines). (2) The paper book on its own thread (`src/paper_thread.rs`): the decision thread pushes `PaperMsg::{Open{…},
Trade{mint, slot, txi, trade}, Complete, Gap, Boundary(slot), Finish}` on a bounded `sync_channel` (capacity 65,536; ~37k backbone
messages/h today) with `try_send`; a full channel counts `paper_dropped` and marks the open positions `censored` for that window —
it never blocks. The thread owns `PaperBook` and its file; `finish_writes` (`runtime/mod.rs:1037-1047`) sends `Finish`, joins, and
takes `written / broken / censored / unpriced` back for the counters. (3) The four log files become writer jobs:
`Job::Log { file: LogId, line }` in `writer.rs` (per-file `BufWriter`s owned by the writer thread, FIFO with the book jobs,
`Job::Flush` at checkpoint); the decision thread keeps `serde_json::to_string` (a `String` per line — acceptable now). (4) Optional,
after a measurement: feed each stream's recorder from its source task instead of the consumer's `rec.clone()` (recorder files are
per stream, so their order does not change) — measure first by extending `age_bucket` (`build.rs:192`) with stamps at
`decided`, `built`, `queued`. (5) Pinning: keep `pin_this_thread`; add a start-up check that `/sys/devices/system/cpu/isolated`
contains `hot_core` and refuse under `require_pinning` when it does not; spawn the paper thread, the writer and the tokio runtime
with the complement CPU mask so they stay off the core even without `isolcpus`.

**Tests**: `paper_open_after_the_send_writes_identical_lines` (the fixture of `a_hot_trigger_opens_and_flips_a_paper_position`
against `tests/fixtures/paper_positions_sample.jsonl`); `paper_thread_reproduces_the_inline_book` (one message sequence, inline vs
threaded → byte-identical files); `a_full_paper_channel_censors_and_never_blocks` (capacity 2, five pushes → `paper_dropped == 3`,
`on_trigger` returns); `writer_log_jobs_keep_per_file_order`; `an_acted_trigger_does_no_file_io_on_the_decision_thread` (after a full
`on_trigger` Act, the decisions and intents files are empty until `finish_writes`); `complement_mask_excludes_the_hot_core` (pure
function); `replay_fast_equals_paced` still byte-identical.

**Risks.** *Replay-clean*: log content and per-file order are unchanged (FIFO), so the diff holds; the paper thread sees
`Boundary` after the trades of that slot exactly as today because one producer pushes in program order. *Shadow contract*:
untouched. *Hot path*: a `try_send` per backbone trade replaces a direct call — cheaper, not free; measure with the new stamps.
*Shutdown*: `finish_writes` must drain the paper channel before counters are written (today `paper.finish()` is inline).
*900-line rule*: nothing new goes into `runtime/mod.rs` or `main.rs`; `writer.rs` (165) and the two new files carry it.
