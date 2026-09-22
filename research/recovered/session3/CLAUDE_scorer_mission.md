# MISSION: `pump-scorer` — a production Rust wallet scorer for pump.fun bonding curves

You are the lead Rust engineer on this repository. The previous missions (reverse-engineering the target wallet, the signal study) are complete and their outputs are reference material only. The new and only deliverable is a **long-running, production-grade Rust program** in `src/` (binary crate defined by the root `Cargo.toml`, entry point `src/main.rs`, additional modules as you see fit) that:

1. Connects to the Helius **Enhanced WebSocket** (`transactionSubscribe`) on the user's **Developer plan** and streams every successful pump.fun bonding-curve transaction.
2. Decodes trades and creations from the program's self-CPI events, replays the per-mint bonding-curve state, and runs the **statistics engine** defined below to score wallets and creators exactly as in `SIGNAL_STUDY_AND_EXECUTION.md` and `docs/signal_study/`.
3. Continuously outputs a **ranked list of wallets to follow** (highest to lowest edge, with the fill position it was measured at) to the terminal and to log/report files, without ever going silent, for as long as the user leaves it running.

The user must only supply the Helius Developer API key. Everything else must work out of the box: `cargo run --release`.

Read these before writing code: `SIGNAL_STUDY_AND_EXECUTION.md` (sections 1, 4, 5), `math_engine_v2.json` (`signal_study_calibration`), `docs/signal_study/signal_study_rulesets.json`, `recovered/session3/scripts/replay_signals.py` (the reference implementation of every metric; the Rust engine must reproduce its definitions online), `docs/idls/pumpfunbondingcurve_idl`.

---

## 1. Facts about the stream (verified 2026-09-07 against Helius docs and a live probe)

- Endpoint: `wss://mainnet.helius-rpc.com/?api-key=<KEY>`; method `transactionSubscribe` is available on Developer, Business and Professional plans.
- Subscribe params: `[{ "accountInclude": ["6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"], "accountExclude": ["MAyhSmzXzV1pWgxRM2QhGhV5uzLUgL1J7c2pFy2HwJm"], "vote": false, "failed": false }, { "commitment": "processed", "encoding": "base64", "transactionDetails": "full", "showRewards": false, "maxSupportedTransactionVersion": 0 }]`. If the Mayhem program id above does not match the one observed in the stream (label `MAyhSmz…`, pump.fun's autotrader), leave `accountExclude` empty and filter mayhem trades by the TradeEvent `mayhem_mode` flag instead. Mayhem-mode coins are excluded from scoring (they lose in the study).
- First reply is `{"jsonrpc":"2.0","id":1,"result":<subscription id>}`; then `transactionNotification` messages whose `params.result` has `slot`, `signature`, `transactionIndex`, and `transaction: { transaction: [base64, "base64"], meta: { err, fee, preBalances, postBalances, innerInstructions, logMessages, preTokenBalances, postTokenBalances, loadedAddresses, computeUnitsConsumed }, version }`. `transactionIndex` is the block position; keep it.
- Billing: 1 credit per connection opened plus **2 credits per 0.1 MB of uncompressed streamed data** (20 credits per MB). Live probe: 12.2 notifications per slot, 7.6 KB median (13.6 KB p90), 1.19 GB per hour, about 24,000 credits per hour, so **9,000,000 credits last about 375 hours (15.6 days) of continuous streaming**. The program must meter this itself (bytes received × 20 / 1e6 + connections) and refuse to exceed a configurable credit budget (default 8,500,000 for the month; when reached, stop the stream, write the final report and exit with a clear message).
- 10-minute inactivity timeout: send a WebSocket ping at least every 30 seconds. Reconnect with exponential backoff (1 s → 30 s cap) on close or error, then re-subscribe. Standard RPC (for optional lookups) is 50 requests per second, 1 credit each; the scorer should not need RPC calls in steady state.
- Commitment `processed` gives about 400 ms latency and can, rarely, deliver a slot that is later skipped; the scorer tolerates this (it only aggregates statistics).

## 2. Decoding (no full transaction parsing needed)

Do not parse the base64 message. Everything the scorer needs is in `meta.innerInstructions[*].instructions[*].data` (base58): pump.fun emits events through a self-CPI whose instruction data starts with the 8-byte event-CPI discriminator `e445a52e51cb9a1d` followed by the event discriminator, then the Borsh-encoded event.

- `TradeEvent` discriminator `bddb7fd34ee661ee`; fields in order: `mint pubkey, sol_amount u64, token_amount u64, is_buy bool, user pubkey, timestamp i64, virtual_sol_reserves u64, virtual_token_reserves u64, real_sol_reserves u64, real_token_reserves u64, fee_recipient pubkey, fee_basis_points u64, fee u64, creator pubkey, creator_fee_basis_points u64, creator_fee u64, track_volume bool, total_unclaimed_tokens u64, total_claimed_tokens u64, current_sol_volume u64, last_update_timestamp i64, ix_name string (u32 len + bytes), mayhem_mode bool, cashback_fee_basis_points u64, cashback u64, buyback_fee_basis_points u64, buyback_fee u64, shareholders vec<{address pubkey, share_bps u16}> (u32 len), quote_mint pubkey, quote_amount u64, virtual_quote_reserves u64, real_quote_reserves u64`. Decode defensively: read the fixed prefix through `last_update_timestamp` (the study used only those), then parse the tail best-effort and never fail a trade because the tail is short. `sol_amount` is the SOL that moved into or out of the curve (fee excluded); reserves are post-trade.
- `CreateEvent` discriminator `1b72a94ddeeb6376`; fields: `name string, symbol string, uri string, mint pubkey, bonding_curve pubkey, user pubkey, creator pubkey, timestamp i64, virtual_token_reserves u64, virtual_sol_reserves u64, real_token_reserves u64, token_total_supply u64, token_program pubkey, is_mayhem_mode bool, is_cashback_enabled bool, quote_mint pubkey, virtual_quote_reserves u64`. The creator's own buy in the same transaction is a normal `TradeEvent` with `user == creator`.
- `CompleteEvent` discriminator `5f72619cd42e9808` marks graduation; stop tracking the mint.
- Skip trades whose `quote_mint` is not SOL (`So11111111111111111111111111111111111111112`) when the tail parses; skip mayhem trades. A transaction may contain several TradeEvents (bundled buys); each is a separate trade with the same slot and `transactionIndex` and an increasing intra-transaction index.
- Build unit tests from real transactions: fetch two or three recent pump transactions with `getTransaction` (`encoding: base64`, `maxSupportedTransactionVersion: 0`) using the key from the environment, store the JSON under `tests/fixtures/`, and assert the decoded mint, user, side, amounts and reserves against the values that `recovered/session2/scripts/decode.py` produces for the same signatures (run it once to generate the expected values; commit the expected values, not the key).

## 3. The statistics engine (reproduce `replay_signals.py` online)

Per-mint state: creation info (slot, creator, dev-buy SOL and tokens), ordered trade log for the last 40 slots (slot, transactionIndex, intra index, user, side, sol, tokens, post-trade reserves), and per-slot aggregates (buy SOL, sell SOL, unique buyers, creator sells, end-of-slot reserves). Price = `virtual_sol_reserves / virtual_token_reserves`. Prune a mint 300 slots after its last trade or on `CompleteEvent`.

Triggers (evaluated when their outcome window closes, i.e. when the stream reaches slot `s + H`, `H = 20` slots, and using only data that was available at each step):

- **Dev trigger**: the creator's first buy in the creation slot.
- **Wallet trigger**: any buy of at least 0.5 SOL by a non-creator on a curve whose real SOL before the trade is at most 60 SOL.

Outcomes for a trigger at `(s, txi)` with post-trigger reserves `(vs0, vt0)` and price `p0`:

- `G` = net SOL (buys minus sells, all other wallets) landing on the mint after the trigger in slot `s` (higher `transactionIndex`, or same index and later intra index).
- `F5` = net SOL from all other wallets from the trigger through slot `s + 5`; also `F1`, `F10`.
- `px5`, `px10` = end-of-slot price at `s + 5`, `s + 10` divided by `p0`; `maxx` = max end-of-slot price ratio within `s + 20`.
- `creator_sold` = creator sell SOL within `s + 20`; `dead` = no trade within `s + 10`.
- **Simulated one-slot flip at position `k`** (`k = 1` right behind the trigger, `k = 2, 3, 5` behind that many further buys in the same slot): buy 1 SOL exact-in on the reserves at that position (`s_net = 1e9 / 1.0125`, tokens `= vt - floor(vs*vt/(vs+s_net)) - 1`), sell all tokens on the end-of-slot reserves of `s + 1` adjusted for our own fill (`vs + s_net`, `vt - tokens`), proceeds `× (1 - 0.0125)`, minus 0.0021 SOL of tips and base fees. This is `T1_pos{k}` from the study and is the profit figure the ranking uses (units: SOL per 1 SOL of position).
- **Flow policy** profit (`flow` in the study): hold from slot `s + 1` and sell everything at the end of the first slot whose net flow is `≤ 0`, or when the end-of-slot price is `≤ 0.90 ×` the peak since entry, or at `s + 10`; report it alongside `T1`.

Per-wallet accumulator (buyers): count, distinct mints, list of the last 50 trigger outcomes with slot; from those, `F5` median, `P(G ≥ 1)`, hit rate `px5 ≥ 1.10`, mean and standard deviation of `T1_pos1`, win rate, mean `flow`, mean curve real SOL and mean trigger size, share of triggers where the creator sold within 20 slots, last-seen slot. Apply exponential recency weighting with a 24-hour half-life (216,000 slots) to every weighted mean.

Per-creator accumulator: launches, `F5` median after the dev buy, `P(G ≥ 1)`, launch reach (real SOL at `s + 10`), rug rate (creator sold at least 50% of the dev-buy tokens within 30 slots, tracked from the creator's sell token amounts), `T1_pos1/2/3/5` means and win rates, last launch slot.

Scores (per `SIGNAL_STUDY_AND_EXECUTION.md` section 4 and the `G` rule of section 5):

- `edge_pos1 = mean(T1_pos1)`; `sharpe = mean(T1_pos1) / max(std(T1_pos1), 0.02)`; `win = P(T1_pos1 > 0)`.
- **Hot wallet**: at least 2 triggers on at least 2 distinct mints, `F5` median ≥ 1.0 SOL, hit ≥ 0.5. **Strict**: at least 3 triggers, median ≥ 1.5, hit ≥ 0.6. Cold: median < 0.5.
- **Good creator**: at least 1 completed launch with `F5` median ≥ 1.0; **strong**: ≥ 2 launches and `P(G ≥ 1) ≥ 0.8` and rug rate ≤ 0.4. Bad: median < 0.5.
- Listing requires a minimum of 3 outcomes (configurable `--min-samples`, default 3) and at least 2 distinct mints; below that the wallet is "candidate", shown separately and never in the top list.
- Rank the list by `sharpe` descending, tie-break by `edge_pos1`; show for each entry the position at which the edge was measured and the decay (`pos1 / pos2 / pos3 / pos5` for creators; `pos1` plus `P(G ≥ 1)` for wallets) so the user knows how early they must land.

## 4. Outputs

- **Terminal**: a startup banner (endpoint, plan facts, subscription filter, credit budget, output paths), then a status line at least every 30 seconds: uptime, current slot and its age in seconds, notifications per second, MB streamed, credits used so far and per hour, projected hours left on the budget, mints tracked, wallets and creators tracked, number listed as hot/good, reconnect count, last error. Every 5 minutes (configurable) print the top 20 wallets and top 10 creators as an aligned table. Any silence longer than 20 seconds on the stream is reported as a warning; longer than 60 seconds forces a reconnect. The program must never sit quiet: if there is nothing to say, the status line says so.
- **Files** (directory `out/`, created on start, all paths configurable): `out/wallets_latest.json` and `out/creators_latest.json` rewritten atomically at every report interval (default 15 minutes) and on shutdown; timestamped snapshots `out/wallets_<utc>.json`; `out/wallets_latest.csv` (one line per listed wallet with every statistic) for spreadsheets; `out/state.json` (a compact checkpoint of the accumulators so a restart can reload them with `--resume`); `logs/scorer.log` via a rolling file appender with every warning, reconnect and report event.
- **Shutdown**: on Ctrl-C write all reports, print where they are, exit 0. On the credit budget being reached, same, exit 0 with the reason.

## 5. Engineering requirements

- Rust 2024 edition, `tokio` runtime, `tokio-tungstenite` with rustls, `serde`/`serde_json`, `bs58`, `anyhow`, `tracing` + `tracing-subscriber` + `tracing-appender`, `clap` for flags, `chrono` for timestamps. No Solana SDK dependency is needed. `cargo build --release` must succeed with zero warnings; `cargo clippy` clean; `cargo test` green.
- Configuration: `HELIUS_API_KEY` from the environment or a `.env` file in the working directory (read it manually; never log it; `.env`, `out/`, `logs/`, `target/` are git-ignored). Flags: `--commitment`, `--report-interval`, `--table-interval`, `--credit-budget`, `--min-samples`, `--min-trigger-sol`, `--max-curve-sol`, `--horizon`, `--out-dir`, `--resume`.
- Tasks: one WebSocket task (read loop, ping timer, byte meter, backoff), one engine task fed by a bounded channel (drop-and-count on overflow, never block the socket), one reporter task on timers, one watchdog task. All tasks are supervised: a task that dies is logged and restarted; the process itself only exits on Ctrl-C, on the credit budget, or on an unrecoverable configuration error.
- Memory is bounded: per-mint logs are pruned as above; wallet and creator maps are capped (default 300,000 and 100,000 entries) with least-recently-seen eviction; the engine must run for weeks on a 2 GB box.
- No `unwrap()`/`expect()` on data from the network; decode failures are counted and logged at debug level with the signature, never fatal. Panics anywhere are fatal for the task, not the process (wrap task bodies).
- Keep hot paths allocation-light; decoding one notification must take well under a millisecond; the engine step is O(trades in the slot).
- Document every module with a header comment and keep functions small enough to review; the reviewers will read every line.

## 6. Verification you must run before declaring done

1. `cargo build --release`, `cargo clippy --all-targets`, `cargo test`.
2. A live smoke run of at least 3 minutes with the real key: the banner appears, status lines appear every 30 seconds, notifications flow at roughly 10 to 15 per slot, decode failures are near zero, the credit meter matches bytes received, at least one report is written, Ctrl-C (SIGINT) produces the final reports.
3. A forced reconnect test (kill the connection or use a wrong endpoint for the first attempt) shows backoff and re-subscription in the log.
4. Cross-check: decode the same three fixture transactions with `recovered/session2/scripts/decode.py` and compare field by field.

Deliver the code, an updated `.gitignore`, a short `README.md` (how to set the key, run, read the outputs, what each column means), and nothing else.
