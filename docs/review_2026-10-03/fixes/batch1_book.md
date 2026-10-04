# Fix batch 1 — the position book, exits and recovery (2026-10-03)

Findings: `docs/review_2026-10-03/F_book/findings.json` (F1–F8), `refute/C_money__C2.md` (C2), the reviewers'
cross notes (the stuck-slot alarm). Tests: `bot/src/runtime/tests.rs`, section "review F (2026-10-03)"
(`review_f_*`), plus the pool's own test in `bot/src/landing_tests.rs`. Method per finding: the test first, run on
the unchanged tree to see it fail, then the fix, then the pass. Every compile: `nice -n 10 cargo … --jobs 2`, one
at a time, on the laptop (no box reachable).

## Progress

- started: read the findings, the refuter notes, the reviewer's tests and patches, and the code paths
  (`runtime/live.rs`, `boundary.rs`, `mod.rs`, `book.rs`, `exit_loop.rs`, `landing.rs` NoncePool,
  `ingest/status.rs`, `runtime/build.rs` read only).
- tests written first (19, `review_f_*` in `bot/src/runtime/tests.rs`, only the API of the unchanged tree), run on
  the unchanged tree: `nice -n 10 cargo test --features laserstream,live --jobs 2 --lib review_f` →
  **0 passed, 19 failed**, each on its intended assertion (lines of `runtime/tests.rs` as first written):

| test | finding | failure seen before the fix |
|---|---|---|
| `review_f_a_failed_fill_fetch_after_a_landed_status_is_asked_again` | F1 | :2040 "the landed BUY's fill is never fetched again …" |
| `review_f_a_fill_that_never_reads_books_from_the_seeded_balance` | F1 | :2083 `expect` "the landed BUY is booked from the seeded account's balance" (no position, ever) |
| `review_f_the_close_out_polls_once_a_slot_and_the_seeded_read_ends_it` | F1 | :2108 "an empty poll is asked again at the next boundary, never inside its own reply" |
| `review_f_an_empty_seeded_account_ends_the_close_out` | F1 | :2170 "an empty seeded account must end the close-out, not hold the slot for the run" |
| `review_f_a_sell_verdict_during_halt_does_not_strand_the_position` | F2 | :2198 "after HALT the position never sells again: state Selling, sends 1" |
| `review_f_a_stale_nonce_read_never_rolls_the_pool_back` | F3 | :2219 "the pool took the spent value back" (left 0x11.., right 0x33..) |
| `review_f_a_stray_nonce_reply_never_reclaims_a_fresh_buy` | F3 | :2246 "a RECLAIM went out against a BUY that is still inside its deadline" |
| `review_f_a_fresh_buy_leases_the_nonce_freed_longest_ago` | F3 | :2263 "B took the nonce freed most recently" (a0, not a1) |
| `review_f_a_late_buy_copy_frees_the_nonce_and_ends_its_reclaim` | F4 | :2293 "the nonce is never returned to the pool" (left `Reclaiming(1)`) |
| `review_f_a_reclaim_reads_the_nonce_before_each_resend` | F4 | :2324 "the same bytes went out again without a look at the account" (left 1) |
| `review_f_a_replayed_failed_sell_copy_is_counted_once` | F5 | :2360 "one copy seen twice was read as 'every copy failed'" |
| `review_f_an_airdropped_token_never_blocks_the_book` | F6 | :2385 "an unsellable airdrop holds an open-position slot for ever" (left 1) |
| `review_f_an_untradable_orphan_is_recorded_once_and_never_rebooked` | F6 | :2402 "not booked before its curve is seen" |
| `review_f_our_own_orphan_is_booked_and_sold_without_a_market_trade` | F6 (+ new, below) | :2463 sends 0, refusals `{"price_sell:Refused(MinSolOutZero)": 1}` |
| `review_f_a_carried_position_without_a_curve_is_paused_not_counted` | F6 | :2490 "no curve: paused for the operator, Open" |
| `review_f_the_first_live_sweep_runs_at_start_up` | F7 | :2513 "the sweep runs at start-up: []" |
| `review_f_one_nonce_read_polls_the_statuses_once` | F8 | :2539 "one nonce read, 2 status polls" |
| `review_f_a_failed_balance_read_keeps_the_last_good_balance` | C2 | :2556 left `Some(0)`, right `Some(2000000000)` |
| `review_f_a_stuck_cap_holder_raises_one_alarm` | stuck-slot alarm | :2584 "one alarm for one stuck holder: []" |

  Found on the way (the `f6-ours` failure above): a position booked without a fill — an orphan, a position re-armed
  at restart — starts its observation on ZERO reserves (`book_orphan`, `runtime/mod.rs` re-arm), the live sale is
  priced on the observation (`build.rs` `build_sell`), so `price_sell` refuses (`MinSolOutZero`) every slot until
  a market trade on the coin arrives — on a dead coin, never; and it holds the cap meanwhile. Fixed with F6.
- the reviewer's F3b test was adapted: with F3's own least-recently-freed lease the fresh BUY takes a1, so a1 is
  made busy and the BUY can only take a0 (the nonce whose read is still out) — the ownership rule is what it pins.

## The fixes (lines as of the end of the batch)

**F1 (high) — fixed.** Tests: `…_a_failed_fill_fetch_after_a_landed_status_is_asked_again` (the reviewer's),
`…_a_fill_that_never_reads_books_from_the_seeded_balance`, `…_the_close_out_polls_once_a_slot_and_the_seeded_read_ends_it`,
`…_an_empty_seeded_account_ends_the_close_out`.
- `runtime/live.rs:816-824` — a BUY with a landed signature and no read in flight is fetched again every slot
  (`refetch_fill`, `:924`), whatever its deadline (the timeout used to re-ask only a BUY with no landed signature).
- `live.rs:125` `FILL_FETCH_MAX = 4`: failed / empty fetches are counted in the close-out (`exit_loop.rs:559`
  `CloseOut.fetch_failures`) by `note_fill_fetch_failed` (`live.rs:940`) — on an error reply (`:1307-1319`, the fetch is
  over, asked at the next boundary instead of after the 25-slot timeout), a `null`/unreadable reply (`:1537`), a timeout
  (`:787`). At the limit the seeded account is read and its balance books the position: `open_from_seeded`
  (`live.rs:1238`) — tokens = the balance, `sol_in` = the size, entry slot = the status's landed slot, reserves = the
  cache's (a curve read when not cached); the `fill_index_unknown` and `buy_landed` rows carry
  `fill_source: seeded_balance`; counter `fills_from_seeded`.
- `live.rs:1405` — `on_seeded` with tokens books from the balance at once; it used to poll the statuses again, which
  with no status naming the copy bounced statuses ↔ seeded read at the RPC's pace for ever.
- `exit_loop.rs:629` `on_seeded(Some(0))` → `Dead { "seeded account empty" }` (was an alarm and a wait for ever);
  `live.rs:1409` alarm 4 + `seeded_empty`. A seeded account absent after a status said "landed" → dead with alarm 4 (the
  orphan sweep books any tokens).
- `live.rs:971` / `:826` — `PollStatusesAgain` sets `CloseOut.poll_due`; the next boundary asks: one poll a slot (the
  `reclaim_wait_slots` empty polls used to run out within one RPC round trip each).
- `live.rs:877-907` `clock_slot` / `mark_read` — every read records the CURRENT slot: `read_asked_slot` took a landed
  status's slot, or 0 after an empty poll, so the 25-slot timeout fired at the next boundary.
- `book.rs:671` `live_open` books a fill whose reserves are unknown (entry price 0, as an orphan).
- `live.rs:1307` a reply that is not a JSON object (a non-JSON body the reader recorded as text) is a failed read, not
  an empty answer.

**F2 (medium) — fixed.** `runtime/boundary.rs:60-75` `leave_halt`: a live position restored to `Selling`/`SellingAmm`
with no `Sell` intent of it still listed resumes `Open` (the next boundary sends). Test
`…_a_sell_verdict_during_halt_does_not_strand_the_position` (the reviewer's).

**F3 (medium) — fixed.** `landing.rs:350` `NoncePool::observe(account, value, slot, NonceSeen)` keeps the slot of the
value held (`NonceSlot.seen_slot`, `:271`, serde default): an older observation is `Observed::Stale` (counted,
`nonce_stale_seen`), and a READ at the slot of the held value is stale too (a node that has not replayed that slot's
write; the stream's update is the write). `live.rs:1356-1380` — a nonce read's reply steps ONLY the intent that asked
it (`asked_nonce_read` `:157`: `CloseOut.nonce_read` / `SentReclaim.nonce_read`), once, on the pool's newest value.
`landing.rs:378/400` — `lease` takes the free slot freed longest ago (`freed_seq`; synthetic slots keep the first free
one, so shadow is unchanged). Tests: `…_a_stale_nonce_read_never_rolls_the_pool_back` (the reviewer's + a same-slot read
+ a newer read), `…_a_stray_nonce_reply_never_reclaims_a_fresh_buy` (adapted, above),
`…_a_fresh_buy_leases_the_nonce_freed_longest_ago`. Existing test changed: `landing_tests.rs` (live pool) asserted
the first-free lease — F3's defect — and the old `observe` signature; it now asserts the new order and the stale cases.

**F4 (medium) — fixed.** `live.rs:1134` `drop_reclaims_of`, called wherever a BUY resolves: its frame landed
(`:657`), a copy failed (`:709`), the close-out's `Dead` (`:995`), the seeded booking (`open_from_seeded`).
`live.rs:858-871` — an overdue RECLAIM READS its nonce before the same bytes go out again: still `N` → `resend_reclaim`;
moved → `reclaim_overtaken` (`:1116`): not re-sent, the RECLAIM is over, the BUY's statuses decide (no status = the
RECLAIM landed; the seeded account confirms), or the nonce goes back if the BUY is gone; counter `reclaims_overtaken`.
Tests: `…_a_late_buy_copy_frees_the_nonce_and_ends_its_reclaim` (the reviewer's),
`…_a_reclaim_reads_the_nonce_before_each_resend`.

**F5 (medium) — fixed.** `live.rs:231` `LiveState.applied_sigs`; `live.rs:599` — `on_own_tx` applies a signature once,
before any meter, balance or verdict (counter `own_tx_duplicate`); `live.rs:769` pruned at the boundary to the intents
still listed. Test `…_a_replayed_failed_sell_copy_is_counted_once` (+ the fee metered once, the balance moved once).
Existing test changed: `live_late_sell_verdicts_close_once` — its two sells are the SAME bytes in that fixture (one
blockhash, one price, the test `Global`'s recipients equal at both intent ids), so the "late landed verdict" it
injected for the second sell was the signature already applied as the first's; it now asserts that delivery is
ignored as a duplicate, and drives the late-verdict path with a signature of its own.

**F6 (high) — fixed** (new file `runtime/recovery.rs`, 284 lines — `live.rs` was already past the ~900-line rule).
- `live.rs:1599-1608` — the sweep books an orphan only when it is OURS or its mint shows a live pump curve
  (`classify_orphan`, `recovery.rs:190`): ours = `create_with_seed(hot, seed, token_program)` of a BUY intent in
  `book.intents`, journal-folded ones included (`orphan_is_ours`, `:213`; only BUY seeds create token accounts, and
  nobody else can create an account at that address — the base signs); a live curve = the mint in the cache and not
  complete, else a curve read. Neither → `ignore_orphan` (`:237`): recorded ONCE (alarm 3 `orphan_not_tradable`,
  counter `orphans_ignored`), never booked, never re-checked this run.
- Seeds and crashes, as asked: a seed enters `book.intents` and `seeds_used` at the build; it reaches the disk in the
  journal line, which is QUEUED before the send and fsynced by the writer thread after it, and in `book.json` at the
  checkpoint; `book.intents` is pruned at `BOOK_HISTORY` (2,000). So a crash can lose the newest intent's seed — such an
  account of ours is still booked when its mint shows a live curve (and on a completed curve it is recorded for a sale
  by hand on PumpSwap, which no template can make anyway).
- `recovery.rs:68` `drive_curve_reads` — a curve read the runtime waits on is asked until the chain answers: one ask a
  slot, timeouts re-asked, at most `CURVE_READ_TRIES` = 6 asks (then alarm 3 and the next sweep re-queues a held
  position's read, `live.rs:1593`); `CURVE_ABSENT_MAX` = 3 "absent" answers settle "no pump curve": orphans recorded,
  held positions `Paused { NoCurve }` (new reason, `exit_loop.rs:247`; `pause_no_curve` `:159`, alarm 4) — no longer
  counted against `max_open_positions`; a position an older run booked on an airdrop is paused this way at the next
  start. `runtime/mod.rs:605` routes replies of pending curve reads to the live handler.
- `boundary.rs:191` — the silent `build_sell` refusal (coin not in the cache) is counted as `sell_no_curve`; the position
  stays `Open` without a send.
- Found on the way (the `f6-ours` failure): a position booked without a fill starts its observation on ZERO reserves
  and its sale was refused until a market trade came. `book.rs:428` `SlotObsBuilder::seed_reserves` +
  `recovery.rs:178` `seed_held_obs` fill an empty open slot from the cache / the curve read, at booking and on every
  curve read (re-armed carry-overs included).
- Tests: `…_an_airdropped_token_never_blocks_the_book` (the reviewer's), `…_an_untradable_orphan_is_recorded_once_and_never_rebooked`,
  `…_our_own_orphan_is_booked_and_sold_without_a_market_trade`, `…_a_carried_position_without_a_curve_is_paused_not_counted`.

**F7 (low) — fixed.** `ingest/status.rs:36-50` — live, the first sweep goes out on the first record after the chain
reader is installed, then every interval. The reviewer's patch swept on the very first record, but `main` feeds the
start-up records BEFORE it installs the reader, so that sweep would have been dropped (`reads_dropped`) and the next
one still a full interval in. A replay (no reader) asks nothing; shadow is unchanged. Test
`…_the_first_live_sweep_runs_at_start_up`.

**F8 (low) — fixed.** `live.rs:528` `nonce_seen` steps a holder on the STREAM only (`:563`); a read's reply steps its
asker once (`:1366-1380`). Test `…_one_nonce_read_polls_the_statuses_once` (the reviewer's).

**C2 (low) — fixed.** `runtime/mod.rs:625-634` — a `getBalance` reply without `result.value` is a failed read
(`reads_failed`); the last good balance stands. Test `…_a_failed_balance_read_keeps_the_last_good_balance`.

**The stuck-slot alarm — added.** `recovery.rs:248` `note_cap_refusal`, called from `on_trigger` on a live
`Skip(RiskCap(MaxOpenPositions))` (`mod.rs:1030`): it follows the OLDEST holder of the cap (a live position by entry
slot, a BUY in flight by its sent slot); when the same holder is still the oldest more than `CAP_HOLD_ALARM_SLOTS` =
150 slots (≈ 60 s; `recovery.rs:39`) after the first refusal that found it, ONE level-4 alarm `cap_held` names it and
its state (position: state, sends, mint; BUY: sent and deadline slots, close-out state, landed signature, read in
flight); counter `cap_held_alarms`; once per holder; nothing allocated unless it fires. The bound: a flip holds ~2
slots, a hold5 ~6, a BUY's close-out with a few RECLAIM re-sends ~30; a position in the slow sell phase (~1,000 slots
before it pauses) deserves the operator long before. Test `…_a_stuck_cap_holder_raises_one_alarm`.

**Not in this batch / left open.** F9 (KILL folder, a doc), F10 (recovered P&L, report only). Residuals seen while
fixing, not changed: a RECLAIM whose own send is refused (allocate / build / send) leaves the BUY's close-out waiting
with no RECLAIM listed (never seen; the stuck-cap alarm now names it); an empty token account whose SWEEP keeps
failing (e.g. a Token-2022 account someone else created) is re-swept every interval at a base fee — not booked, not
counted; `bot/SPEC.md` §7.5 says an unknown account "is booked retroactively" — now conditional (F6), for the docs
batch.

## After the fixes

- `nice -n 10 cargo test --features laserstream,live --jobs 2 --lib review_f` → **19 passed, 0 failed** (first compile
  after the fixes, no warnings). The whole lib suite then showed one existing test failing,
  `live_late_sell_verdicts_close_once` (the F5 duplicate guard, explained above); changed, then the final runs.
- The final runs, one after another (logs `bot/logs/batch1_book_*_20261003.log`, the pre-fix run
  `batch1_book_prefix_review_f_20261003.log`):

| run | before the batch | after |
|---|---|---|
| `cargo test --features laserstream,live --jobs 2` | 452 passed / 0 failed | **471 / 0** |
| `cargo test --features laserstream --jobs 2` | 428 / 0 | **447 / 0** |
| `cargo test --jobs 2` | 423 / 0 | **442 / 0** |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean | **clean** |

- Files: `bot/src/runtime/live.rs`, `runtime/recovery.rs` (new), `runtime/boundary.rs`, `runtime/mod.rs`,
  `book.rs`, `exit_loop.rs` (+ `exit_loop_tests.rs`, one assertion), `landing.rs` (NoncePool + `NonceSlot` only;
  + `landing_tests.rs`, the live-pool test), `ingest/status.rs`, `runtime/tests.rs`. `runtime/build.rs` not touched (the
  silent `build_sell` refusal is counted at its caller, `boundary.rs`). Shadow paths unchanged (synthetic nonces keep
  the first-free lease; `leave_halt`, the no-curve refusal, the sweep's start and the C2 rule act live only). Nothing
  committed.
- 2026-10-03 — batch 1 done.
