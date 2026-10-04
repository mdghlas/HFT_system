# Batch 8b — what still assumed a single open position (2026-10-04)

Crate: `/home/mdghlas/HFT_system/bot`. Instruction: `batch8b_prompt.md`. Starting point: `batch8_bot_selection.md`,
"What assumed a single open position". Since 2026-10-04 the live configs allow three positions
(`risk.max_open_positions` 3 in `config.live_tiers.json`, its shadow twin and `config.burst.json`; 0.05 SOL a position;
engine L1's own ceiling is 3); every live run before had at most one. Laptop rules: one `nice -n 10 cargo … --jobs 2` at
a time; no network, no `.env`, no key, nothing committed. Before: 573 / 527 / 517 passed, clippy clean.

Method per item: the test first, seen to FAIL on the current code (the new names stubbed with the old behaviour so the
tests compile), then the change, then the pass. Fail-first logs: `bot/logs/batch8b_failfirst_20261004.log` (12 of 12
failed), `…_failfirst_nonces_…` (1), `…_failfirst_start_…` (1).

## Summary

| item | result |
|---|---|
| 1. the balance the next buy may use | **fixed** — sized and vetoed against the balance less what the buys in flight have committed |
| 2. the loss stop with buys in flight | **was wrong, fixed** — only what the balance was debited for is added back; two more holes in the same arithmetic closed (a buy booked without its frame; principal already out at the start) |
| 3. one position per coin | **built** — `risk.max_positions_per_mint` (default 1), skip `mint_held`, live and shadow |
| 4. the `cap_held` alarm | **fixed** — once per holder past 150 slots, at the boundary, whether or not the cap is full |
| 5. nonces against positions | **built** — a live config with fewer nonce accounts than positions is refused, naming both; so is an installed pool below the cap |
| 6. wording | done — four test doc comments, six code comments, one `SPEC.md` §15 line |

## 1. The balance the next buy may use

**As found.** `RiskSnapshot::clamp_size` / `veto` (`decide.rs`) compared one buy's `size + fixed cost` with
`hot_lamports`. That number moves only when a transaction of ours lands (`on_own_tx`, the frame's own delta) or a
`getBalance` reply arrives. Three triggers of one slot were each approved against the same lamports.

**Now.** Each BUY in flight that the balance has not been debited for commits its size plus one buy's cost
(`Runtime::buy_cost_lamports`: the bid, the base fee, the seeded account's rent, the volume accumulator — the floor's
cost term without the reserve). The snapshot carries the sum (`in_flight_committed_lamports`), and
`RiskSnapshot::spendable_lamports` = balance − that sum is what `clamp_size` and `veto` read. The reserve
(`risk.min_balance_reserve_sol`) stays inside the new buy's own `fixed_cost_lamports`: it is held **once** for the sum
of what is out, not once per buy in flight [design — the prompt's "the same cost term the floor already uses" includes
the reserve; counting it per buy would ask for 0.01 SOL more on three buys and contradict "the reserve holds for the
sum"].

What that means in SOL on `config.live_tiers.json` + engine L1 [computed from `check-config`'s `max bid 2900000`]:
one buy's cost is 2,900,000 + 5,000 + 1,600,000 + 1,400,000 = 5,905,000 lamports, the reserve 5,000,000. The hot key
funds one 0.05 SOL buy from 0.0609 SOL, two at once from 0.1168 SOL, **three at once from 0.1727 SOL**. Below that the
third trigger of a burst is a `risk_cap:balance_floor` skip instead of a landed failure.

**Tests.** `decide::tests::review_b8b_the_floor_and_the_clamp_take_the_buys_in_flight_off_the_balance` (the
snapshot alone: funded for two, one lamport short of three, funded for three, more committed than held, shadow);
`runtime::tests::review_b8b_three_triggers_in_one_slot_against_a_key_that_funds_two` (three listed buys in one slot:
two go out, the third is `Skip(RiskCap(BalanceFloor))`, the chain balance is untouched; a key that funds three takes
three). Failed first: the third acted.

## 2. The loss stop with buys in flight

**The arithmetic as found** (`runtime/mod.rs`, in `on_trigger`):

```
loss = max(0, start − (H + P + F))
start = the first good getBalance reply of the run
H     = hot_lamports: that read, plus the delta of every own-transaction frame (on_own_tx),
        overwritten by every later good getBalance reply (the 60 s orphan sweep's, the re-read
        after a "closed externally" verdict)
P     = Σ sol_in of the live positions that are open or selling
F     = Σ size of EVERY BUY in live.sent
```

**When the balance is debited, and when a buy stops being in flight.** Both happen in the same call: `on_own_tx`
applies the frame's delta to `H`, and for a BUY whose frame carries our fill it then removes the intent from
`live.sent` and books the position (`P` grows by the size). So a BUY that is still in `live.sent` has taken nothing
from `H`, and `F` made the loss read one size smaller per buy in flight: three 0.05 SOL buys → **0.15 SOL low against
the 0.25 SOL stop**, for as long as they are in flight (a slot or two; the length of a close-out when a copy goes
missing). The add-back was right for one case only: a BUY whose frame landed without a TradeEvent of ours — `H` is
debited, the intent stays listed while its fill is fetched.

**The arithmetic now** (`Runtime::risk_snapshot`):

```
loss = max(0, (start + P0) − (H + P + D))
D  = Σ size of the BUYs in live.sent whose OWN frame already moved H (SentBuy::debited — the
     landed-without-a-readable-fill case); a BUY that has not landed adds nothing
P0 = the principal already out when the start balance was read (hot_start_principal)
```

Two more holes in the same sum, found while working out when `H` is debited, and closed:

- **A BUY booked without its frame** (the frame was lost; a status named the landed copy and `getTransaction`
  returned the fill, or — review F1 — the seeded account's balance booked it). Nothing had moved `H`, yet the
  position's size went into `P`: the loss read (size + landing cost) low, and the balance floor counted lamports the
  chain no longer held, until the next 60 s read — per buy, and a reconnect loses the frames of all three at once. The
  fetched fill's own delta (its size, when booked from the seeded balance) now comes off `H` at the booking, once
  (never for a BUY whose frame already did), and the balance is read again (`debit_unframed_buy`).
- **Principal already out at the start** — a live position carried over a restart (re-armed in `Runtime::new` before
  any read). The start balance never held its size, yet the size was added back while it was open, and its sale's
  proceeds then read as a gain: the stop stayed loose by about that position's size for the rest of the run (three
  carried positions: up to 0.15 SOL). The starting point is now the first balance read plus the principal out at
  that moment.

**Tests** (`runtime::tests`): `…the_loss_stop_adds_nothing_back_for_buys_that_have_not_landed` (three in flight, none
landed, the chain balance 0.10 SOL down: reads 0.10 — it read 0.07 — and the 0.10 stop refuses the next buy);
`…the_loss_stop_adds_back_only_what_the_balance_was_debited_for` (one landed and booked: 0.0022 SOL, the landing's
cost; a second landed with an unreadable fill: 0.0044, still listed, commits nothing more; its fill then reads back:
booked, no second debit); `…a_buy_booked_from_a_fetched_fill_takes_its_delta_off_the_balance`;
`…a_buy_booked_from_its_seeded_balance_takes_its_size_off_the_balance`;
`…the_loss_stop_counts_the_principal_that_was_out_at_the_start`. Each failed first on the old numbers.

## 3. One position per coin

`risk.max_positions_per_mint` (`config::Risk`, default 1, validated 1..=`max_open_positions`; beside a closed cap of 0
only the default stands). The snapshot carries `mint_positions` — the positions on the trigger's coin that are open
or selling plus the BUYs in flight for it, counted in the one pass `risk_snapshot` makes over the book — and
`decide` returns `Skip(SkipReason::MintHeld)` (`mint_held` on the row and in `by_reason`) at step 9a, after the
population gates and the fail-closed checks, ahead of the caps, **in shadow too** (a skip, not a recorded veto).
`Book::position_of_mint`, which nobody called, is gone. The key is written out in the three three-position configs
(`config.live_tiers.json`, `config.shadow_live_tiers.json`, `config.burst.json`); the others take the default.

**Tests.** `decide::tests::review_b8b_a_held_coin_is_a_named_skip_live_and_shadow`;
`runtime::tests::review_b8b_a_coin_already_held_is_not_bought_again` (a BUY in flight holds the coin; a different coin
is bought; a BUY that landed and reverted frees it; an open position holds it; with the number at 2 a second is
taken, a third not); `…a_held_coin_is_skipped_in_shadow_too` (free again once the paper sale settles);
`config::tests::positions_per_mint_defaults_to_one_and_stays_within_the_position_cap`.

**Measured on two recorded shadow windows** (`out_tiers_smoke/run_7`, `run_8`, replayed with the final binary against
batch 8's outputs): **3 of the 25 acted triggers become `mint_held`** (1 of 7, 2 of 18) — two were a second listed
wallet buying the same coin in the same slot as the first, one a listed wallet buying four slots after a listed
creator's launch the bot still held (hold 5). Trigger rows identical (17,547 and 1,906); every other decision row
differs only in a shifted intent id; intents 15 → 13 and 36 → 32, paper-position rows 14 → 12 and 36 → 32.

## 4. The stuck-holder alarm

`recovery.rs` `note_stuck_holders` (was `note_cap_refusal`): every holder of a slot — a live position that is open or
selling, a BUY in flight — that has kept it for more than `CAP_HOLD_ALARM_SLOTS` (150) raises one level-4 `cap_held`
alarm naming it and its state, **once per holder**, whether or not the cap is full. It runs at every live boundary
(and still on a refusal for the cap). A position counts from its entry slot, or from this run's first look when it was
carried over a restart; a BUY from the slot it was sent. The text says how many slots are held of how many. Nothing is
allocated unless it fires (the alarmed holders are a `Vec` that grows only then).

**Test.** `runtime::tests::review_b8b_a_stuck_holder_alarms_while_other_slots_are_free`: three slots, a position whose
sell never lands and a BUY nobody rules on, one slot free — no trigger is refused for the cap, both are named once,
a third coin is still bought. Failed first with no alarm at all. The existing
`review_f_a_stuck_cap_holder_raises_one_alarm` passes unchanged.

## 5. Nonces against positions

- `Config::live_rules`: `keys.nonce_pool.len() < risk.max_open_positions` →
  `ConfigError::NoncePoolBelowPositions { nonces, positions }` — "keys.nonce_pool has 2 nonce accounts and
  risk.max_open_positions is 3 — each buy in flight holds one nonce account until its verdict …". It is where every
  live rule is, so the start, `check-config` and `probe-lanes` refuse alike. The config's own cap is compared (the
  engine can only lower it).
- `Runtime::nonces_ready` / `live_nonces`: the pool the start-up read INSTALLS (an account that is not an
  initialised nonce of the hot key is left out) must hold two accounts and one for every position the effective cap
  allows; `main` refuses the start otherwise, naming both numbers.

**Tests.** `config::tests::a_live_config_needs_a_nonce_account_for_every_open_position` (also on the two shipped
three-position live configs: two accounts refused, three pass);
`runtime::tests::review_b8b_the_installed_nonce_pool_covers_the_position_cap`.

## 6. Wording

Test doc comments: `review_f_a_failed_fill_fetch…`, `review_f_an_airdropped_token…`,
`review_f_a_stuck_cap_holder…`, `review_f_an_empty_seeded_account…`. Code comments: `runtime/recovery.rs` (module,
the constant), `runtime/live.rs` (two), `exit_loop.rs`, `exit_loop_tests.rs`. `bot/SPEC.md` §15: one line.

## Existing tests

No assertion of an existing test was changed. What was touched in test code, and why:

- seven `config::Risk { … }` literals and two `RiskSnapshot { … }` literals take the new fields (they would not
  compile);
- `relay/probe_tests.rs` `world()`: the fixture's nonce pool goes from two accounts to three. It was the shipped live
  config (three positions) with two nonce accounts — the configuration item 5 refuses — and the probe runs
  `live_rules()` by its own rule ("everything a live run would be refused on is a refusal of the probe too");
- the helper `review_a5_trade_bytes` loses its `#[cfg(feature = "laserstream")]` (two new tests of every build use
  it).

## Final runs (laptop, one at a time, `nice -n 10 … --jobs 2`)

| command | result |
|---|---|
| `cargo test --features laserstream,live --jobs 2` | **587 passed, 0 failed**, 2 ignored |
| `cargo test --features laserstream --jobs 2` | **541 passed, 0 failed**, 2 ignored |
| `cargo test --jobs 2` | **531 passed, 0 failed**, 2 ignored |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean |
| `cargo clippy --all-targets --jobs 2 -- -D warnings` | clean |

Each test build + 14 (2 in `decide::tests`, 2 in `config::tests`, 10 in `runtime::tests`). Logs:
`bot/logs/batch8b_multi_{test_live,test_laser,test_default,clippy_live,clippy_default}_20261004.log`.

Hand check with the built binary (files only, a dummy `HELIUS_API_KEY` so no `.env` is opened): `check-config` on a
scratch copy of the shadow twin exits 0; the same with `max_positions_per_mint` 4 exits 2 with `FATAL
risk.max_positions_per_mint: must be 1..=risk.max_open_positions …`. The nonce refusal needs a `live` build, so it is
pinned by the test, not by hand.

## Files touched

`bot/src/decide.rs`, `runtime/mod.rs`, `runtime/live.rs`, `runtime/recovery.rs`, `runtime/build.rs`, `book.rs`,
`config.rs`, `main.rs` (the start's nonce message), `config_tests.rs`, `runtime/tests.rs`, `engine_json.rs` (a test
literal), `relay/probe_tests.rs` (the fixture), `exit_loop.rs` and `exit_loop_tests.rs` (a comment each);
`bot/config.live_tiers.json`, `config.shadow_live_tiers.json`, `config.burst.json` (the new key); `bot/SPEC.md` §15,
`bot/BUILD_LOG.md`.

## For the lead

1. **`mint_held` in shadow costs the paper arms 3 of 25 acted triggers on the two recorded windows** (above). The
   decision was "live and shadow alike", and it is built that way; if the arms should keep sampling every trigger,
   the alternative is to record it in shadow as a would-be veto, as the caps are.
2. **Choices made here that belong in `docs/DECISIONS.md`:** the reserve is held once, not per buy in flight; the
   nonce rule compares the config's own cap, and `probe-lanes` refuses with it; the installed pool must cover the
   effective cap at the start; a BUY booked without its frame debits the balance and asks a re-read; the loss stop's
   starting point includes the principal out at the start; `mint_held` is named ahead of the position cap.
3. **Found, not changed:**
   - a balance read that already includes a landing whose frame arrives after it: the frame's delta is applied on
     top, and the balance reads (size + cost) low until the next 60 s read. Both the floor and the stop err on the
     safe side. Fixing it needs the read's context slot and an assumption about the RPC's `processed` view that
     cannot be checked here; wrong, it would err the other way;
   - a failed copy (BUY or SELL) or a landed SELL learned through the status poll never moves the running balance —
     it is right again at the next 60 s read — and the failed-fee meter (`failed_copy_fees_sol_per_hour`) is fed by
     frames only: the fee of a failed copy found by the poll is never metered;
   - a `Paused` live position's size is not added back, so it reads as a loss while it is paused (the safe side);
   - `counters.live.realised_delta_lamports` still counts frames only (a report number, not a rule).
4. `docs/HOW_IT_WORKS.md`, `deploy/VPS_RUNBOOK.md` and `docs/TUI_SPEC.md` do not name
   `risk.max_positions_per_mint`, `mint_held` or the nonce rule yet (`TUI_SPEC.md` §2.2 check 4 says "the nonce
   accounts exist and belong to it" — now also: at least as many as `risk.max_open_positions`).
5. The hot key must hold **0.1727 SOL** for three 0.05 SOL buys at once on the live config (0.1168 for two); with
   less, the later triggers of a burst are `balance_floor` skips.

Nothing committed. No network call, no `.env`, no key file, no SOL.
