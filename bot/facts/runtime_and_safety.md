# Runtime and safety — the non-negotiables the bot code obeys, and its operational shape

Fact sheet for `bot/SPEC.md` (Phase 2, W-A). Written 2026-09-19 from the sources named in each line. Tags: **[measured]** = code or data in
this tree; **[doc]** = a design document in this tree; **[helius]** = Helius docs fetched 2026-09-19; **[design]** = a proposal for the
spec, with its reason; **[open]** = not established. Paths are relative to `/home/mdghlas/HFT_system/`. Sibling sheets: `streams.md`
(feeds, recorder, replay), `templates.md` (transactions), `terminals.md` (detector), `list_and_engine.md` (follow list, engine JSON).

## 0. The five rules everything below serves

| rule | source |
|---|---|
| Nothing that moves money is written before the study's verdict; the bot **decides and builds, sends nothing** in Phase 2 | `CLAUDE.md:249-256` [doc], `docs/archive/BUILD_PLAN.md:19-25` [doc], `bot/PHASE2_PLAN.md:11` [doc] |
| The laptop never trades; it compiles (`--jobs 2`, `--jobs 1` for the bot's Solana tree) and shadow-tests only | `docs/DECISIONS.md:40` [doc], `CLAUDE.md:262-265` [doc], `bot/PHASE2_PLAN.md:4-5` [doc] |
| Every rule that moves money comes from `FINAL_MATH_ENGINE.json`, never a hand-typed constant; the bot never scores wallets | `CLAUDE.md:160-162` [doc], `docs/DECISIONS.md:27-31` [doc] |
| The hot path (decode → decide → sign → send) never blocks, logs synchronously or allocates per message | `CLAUDE.md:157-158` [doc], `docs/ARCHITECTURE.md:27-30` [doc] |
| Secrets: the Helius key is never printed or committed; hot keys never leave the VPS | `CLAUDE.md:275` [doc] |

## 1. (a) The shadow contract

**Shadow = the whole pipeline with the sender replaced by a recorder.** "Landing engine with sending **disabled**" is the phase's definition
(`docs/archive/BUILD_PLAN.md:21-22` [doc]); it "builds the exact SPEC_CORE §7 transactions, records the instruction-index map per intent, signs
with a throw-away key" (`bot/PHASE2_PLAN.md:16-18` [doc]); lane C is shadow-only even after Phase 2 until its tests pass
(`program/SPEC.md:621-625` [doc]).

| shadow MAY | shadow MUST NOT |
|---|---|
| subscribe to the Enhanced WebSocket now, `preconfSubscribe` and LaserStream when the plan allows (`docs/DECISIONS.md:183-185` [doc]) | send any transaction anywhere: no relay client is constructed, no `sendTransaction`, no bundle, no simulateTransaction against a relay [design] |
| decode every envelope (legacy, v0, v1 `0x81`) and run both detector tiers (`CLAUDE.md:134-144` [doc]) | hold a funded key: the signing key is generated in memory at start, never written to disk, its pubkey logged once with "never fund"; a `keys.hot_keypair_path` set while `shadow = true` is a fatal config error, exit 2 [design] |
| decide (class, size, fill position ≤ 1, the fail-closed key check of `program/SPEC.md:787-791` [doc]) | read anything from `scorer/.env` except `HELIUS_API_KEY` — the loader copied from `scorer/src/config.rs:931-957` [measured] matches only that name and ignores every other line; `scorer/.env` holds only that variable today [measured: key names only] |
| build every template (BUY nonce lane, SELL, MIGRATED SELL, FALLBACK, RECLAIM, SWEEP) and sign it with the throw-away key | write under `study_archive/` (read-only, `CLAUDE.md:19` [doc]) or under `research/` (`CLAUDE.md:284-285` [doc]); the bot writes only under its own `out_dir` and `recorder_dir` |
| record every raw frame and every decision (`bot/facts/streams.md:294-330` [doc]) and replay them | create durable-nonce accounts or any on-chain state (they cost rent; `docs/PROGRAM_AND_BOT_DESIGN.md:197-199` [doc]); shadow's nonce pool is a list of pubkeys it never funds [design] |
| simulate its BUY/SELL through the `program/svm-tests` harness with the accounts of that slot (`docs/archive/PHASE2_START_HERE.md:21-23` [doc]) | run on the laptop against a live key at any gate (`docs/DECISIONS.md:40` [doc]) |
| run the paper exit arms in parallel on every paper position (`bot/PHASE2_PLAN.md:22-23` [doc]) | pretend coverage over a stream gap: a gap voids the window exactly as the scorer voids rows (`docs/STREAMS_AND_LATENCY.md:51-56` [doc]) |

**How "sends nothing" is enforced in code [design]:** one `Sender` trait; the shadow implementation records `{intent_id, relay, unsigned_hash,
bytes_len}` and returns; the live implementation is not compiled into the shadow binary (a cargo feature `live`, off by default), so a
configuration mistake cannot reach a relay. A unit test asserts the shadow binary opens no TCP connection to any relay host.

**The kill switch [doc → design].** Required: "a kill switch (file or signal) that stops sending within one slot and lets open positions exit
by rule" (`docs/ARCHITECTURE.md:116` [doc]); the exit loop ends by the operator's hand only through it, shown by the TUI as a paused position
(`program/SPEC.md:954-957` [doc]). Proposal, following the pollers' `touch … STOP` convention (`CLAUDE.md:29-30` [doc]):

| control | effect | how the hot thread sees it |
|---|---|---|
| file `<out_dir>/KILL` present | no new intents; every open position keeps exiting by rule (SELL, RECLAIM, SWEEP still go out) | a side thread polls the file every 100 ms and stores `kill_state` in an `AtomicU8`; the hot thread does one relaxed load per decision — no syscall on the hot path (`docs/ARCHITECTURE.md:27-30`) |
| file `<out_dir>/HALT` present | also stops every sell: positions are "paused" (SPEC §5.2 end condition iii), alarm level stays raised until removed | same atomic, value 2 |
| `SIGINT` / `SIGTERM` | orderly shutdown: book and meter written, streams closed, exit 0 (fatal config → exit 2), as the scorer does (`scorer/src/main.rs:563-594`, `scorer/src/shutdown.rs:1-4` [measured]) | shutdown handle (`scorer/src/shutdown.rs:39-64` [measured]: first reason wins) |
| `SIGHUP` | ignored when inherited as ignored (`nohup`), otherwise = SIGTERM (`scorer/src/main.rs:563-566` [measured]) | — |

A shutdown with open positions is **not** a kill: on restart the book is re-read and every exit loop resumes (§8). The status line and the
`Status` event print `kill_state` every minute so a forgotten `KILL` file is visible.

**Risk caps — "all zero = nothing acts".** The engine JSON carries `risk { max_open_positions 0, max_sol_per_position 0.0, max_sol_per_hour 0.0,
credits_per_day 0, note "filled by the user, never by the study" }` (`research/docs/study_final/results/FINAL_MATH_ENGINE.json:3101-3107`
[measured]) and `landing.failed_copy_budget_sol_per_hour 0.0` (`:3082-3100` [measured]); the design lists the same five caps plus the
kill switch, "the user sets every number" (`docs/ARCHITECTURE.md:113-117` [doc]). Proposal [design]:

- the bot config has a `[risk]` block with the same key names; the **effective cap is the minimum** of the engine value and the config value
  per key, so the config can only tighten what the user wrote into the engine file, never loosen it;
- `0` anywhere in a dimension = that dimension is closed: `max_open_positions 0` → no BUY is built for sending; `credits_per_day 0` → the
  entry stream is not subscribed. This is what `list_and_engine.md:219-220` [doc] already states ("a bot that reads them as caps opens nothing");
- in **live** mode a veto blocks the intent and is logged as `Skip { risk_cap: <key> }`; in **shadow** the veto is written on the decision row
  (`risk_veto`) and the paper position opens regardless, so the paired exit arms keep their full n and the caps' would-be effect is measured;
- caps are read at load and re-read on reload; a reload that lowers a cap stops new buys only, never an open position's exit (the pinning rule
  of `program/SPEC.md:789-791` [doc] applied to risk);
- the spend gates are outside the code: shadow → 0.01 SOL round trip → 0.05–0.10 SOL → ≤ 0.75 SOL per position, each approved by the user
  (`CLAUDE.md:188-190` [doc], `docs/archive/BUILD_PLAN.md:33-37` [doc]).

## 2. (b) The hot-path rules, and what is allowed off it

Budget [doc, `docs/STREAMS_AND_LATENCY.md:58-69`]: trigger packed at t = 0; pre-confirmation reaches the bot +20–80 ms [test]; tier-1 + tier-2
< 0.2 ms; decide + build from template + sign < 0.5 ms; send to N relays < 0.5 ms; relay → leader 5–30 ms [test]. A slot is 350 ms
(`:18-20`); a same-slot landing needs the trigger in roughly the first 60–70% of the slot (`:71-72`). Target: Candidate-in to bytes-on-the-wire
under 1 ms (`docs/ARCHITECTURE.md:29-30` [doc]).

| on the hot thread (one pinned core) | never on it | where it goes instead |
|---|---|---|
| pop `Candidate` from an SPSC ring; tier-2 fields already attached by ingest | frame parsing, JSON, base64, bincode | ingest threads, one per stream (`docs/ARCHITECTURE.md:18-22` [doc]) |
| decide: class lookup in a pre-indexed list, age/busy-ness reads, risk atomics, fail-closed flags | follow-list reload, engine reload | a side thread swaps an `Arc` snapshot; the hot thread loads the pointer once per candidate [design] |
| fill the pre-built template: nonce value, size, `min_tokens_out`, deadline; sign (ed25519, `docs/ARCHITECTURE.md:132-133` [doc]) | building account lists, PDA derivation, rent reads | template pre-build per (mint, nonce) on the ingest side when tier 1 fires [design] |
| `send` = write bytes to pre-connected sockets (live) or push to the recorder ring (shadow) | any `tracing` macro, `println!`, file write, `Instant::now()` for decisions | metrics: atomics + `try_push` to a bounded ring (`CLAUDE.md:157-158` [doc]); the clock comes from the frame (`streams.md:318-320` [doc]) |
| bump atomic counters; `try_push` one `Event` | locks shared with ingest, `Mutex`, `RwLock`, `Arc::clone` per message, `String`/`Vec` growth | SPSC rings, arenas, fixed-size structs (`docs/ARCHITECTURE.md:27-29` [doc]) |
| — | blockhash / nonce refresh, LaserStream book updates, backfill, RECLAIM (`program/SPEC.md:857-880` [doc]), the orphan sweep (`:886-900` [doc]), the credit meter, the socket writer, checkpoints | side threads / tokio tasks, supervised like the scorer's (`scorer/src/supervisor.rs:14-50` [measured]: restart after panic with a growing delay, stop on shutdown) |

Ingest sizing [doc, `docs/STREAMS_AND_LATENCY.md:51-56`]: the scorer lost 127,909 notifications to catch-up bursts (~138 messages/s measured)
over a 4,096-slot channel under memory starvation; the bot's ingest must not share memory pressure with anything else, must size channels to a
full burst, and must backfill a gap by signature history rather than pretend coverage. Positions opened during a gap are managed on backfilled
state. The scorer's channel default is 4,096 (`scorer/src/config.rs:633-635` [measured]); its drop pattern — `try_send`, count the drop, mark the
next frame as a gap for the affected feeds, warn at powers of two — is `scorer/src/ws.rs:783-827` [measured] and is the pattern the ingest copies.

## 3. (c) The credit meter

Per-stream prices [helius, https://www.helius.dev/docs/billing/credits fetched 2026-09-19; the same figures in `bot/facts/streams.md:11-14`]:

| stream | price | counter the meter keeps |
|---|---|---|
| `preconfSubscribe` | **10 credits per message**, Professional and higher; a signature delivered by both sources bills twice (`streams.md:149-150` [doc]) | `preconf_messages` × 10 |
| `preprocessedSubscribe` (a stand-in candidate, `streams.md:161-168` [doc]) | 0.1 credits per message, all paid plans | `preprocessed_messages` × 0.1 |
| Enhanced WebSocket `transactionSubscribe` | 2 credits per 0.1 MB uncompressed + 1 per connection (the scorer's constants `CREDITS_PER_MB 20.0`, `CREDITS_PER_CONNECTION 1.0`, `scorer/src/config.rs:45-48` [measured]) | `ws_bytes` × 20 / 1e6 + `ws_connections` |
| LaserStream gRPC | 2 credits per 0.1 MB uncompressed (Business/Professional on mainnet) | `laser_bytes` × 20 / 1e6 |
| JSON-RPC backfill (`getSignaturesForAddress`, `getTransaction`, `getSignatureStatuses`, `getAccountInfo`, `getTokenAccountsByOwner`) | 1 credit per call | `rpc_calls` × 1 |

Measured scale [measured]: the scorer's meter read 36,857 credits/h with both feeds at the stop, 6,111,075 in 68.8 h
(`study_archive/STOP_REPORT.md:15`); the probe was ~24,000/h pump-only (`scorer/src/config.rs:49-50`). Planned for the bot's key: ~35 M/month
(scorer ~27 M, preconf ~4.5 M), worst case ~65 M of a 200 M Professional plan (`docs/archive/PHASE2_START_HERE.md:30-32` [doc]). A program-level
pre-confirmation filter would be ~27 M/day and is ruled out (`docs/STREAMS_AND_LATENCY.md:41-42` [doc]).

The scorer's precedent [measured]: bytes are counted on every received frame including control frames (`scorer/src/metrics.rs:215-232`);
`credits_this_run()` and `credits()` add what earlier runs spent, carried from the checkpoint in micro-credits (`:244-260`); `credits_per_hour()`
is over uptime (`:267-275`); the watchdog compares `credits()` with `cli.credit_budget()` every second and **stops the process** when reached
(`scorer/src/watchdog.rs:206-216`); the budget is a lifetime cap, not monthly (`scorer/src/config.rs:316-325`).

**The bot's stop is different, by design:** the bot may hold positions, and "nothing else ends" an exit loop while tokens remain
(`program/SPEC.md:951-957` [doc]). So [design]:
- the meter keeps a per-stream lifetime total (carried across restarts like the scorer's) **and** a rolling 24 h window per stream;
- `risk.credits_per_day` (engine JSON, min'd with the config) is compared with the 24 h window every second; on breach the bot **unsubscribes
  the entry streams** (`preconfSubscribe` first, then the WS trigger feed) and builds no new intents — LaserStream, backfill and every open
  position's exit loop keep running; alarm level 2; the status line shows `CREDIT STOP`; the operator re-arms by raising the cap or by restart
  after the window has cleared;
- a second, lifetime `credit_budget` in the bot config (the scorer's semantics) is a hard stop that also exits the process, meant for the laptop
  shadow runs where no position is real;
- counters on the status line and in `Status`: `credits_total`, `credits_24h`, `per_hour`, and per stream `messages`, `bytes`, `credits`.

## 4. (d) The metrics / TUI socket contract — a versioned event enum

What the monitor must be able to show (`CLAUDE.md:194-199` [doc], `docs/ARCHITECTURE.md:121-127` [doc]): stream health (slot age, messages/s,
gaps, reconnects per stream), list size and last reload, triggers seen / acted / skipped with the reason (last 50), open positions (coin, entry
slot and price, size, chunks done, tokens held, unrealised P&L, next tick), landing per relay (sent, landed, failed, index in block, ms from
trigger), fees and tips spent (and failed-copy fees, credits), P&L per hour / day / since start, the last 20 errors. The TUI is a separate
process reading a bounded, lossy channel over a Unix socket; "if it disconnects, the bot notices nothing" (`docs/ARCHITECTURE.md:121-122`,
`docs/DECISIONS.md:24-26` [doc]).

Transport [design]: Unix `SOCK_STREAM` at `<out_dir>/hft-bot.sock`; newline-delimited JSON, one `Event` per line, `serde` with
`#[serde(tag = "ev", rename_all = "snake_case")]`; the first line on every connection is `Hello`. Producer side: every stage `try_push`es a
compact struct into a bounded MPSC ring (capacity in config, default 8,192); one metrics thread drains it, serialises, and writes to a
**non-blocking** socket; `EAGAIN` or a full ring drops the event and bumps `events_dropped`, reported in the next `Status` (the scorer's rule for
its recorder: "must never be able to stall the engine it is measuring", `scorer/src/config.rs:527-530` [measured]). One client at a time; a
second connection replaces the first. Serialisation never happens on the hot thread.

```rust
pub const EVENT_SCHEMA: u16 = 1;                       // bump on any breaking change; the TUI refuses a newer major
pub enum Event {
  Hello    { schema: u16, bot_version: String, git: String, started_unix_ns: u64, shadow: bool, host: String, out_dir: String },
  Status   { /* the whole minute line of §5 as fields */ uptime_s, slot, slot_age_ms, kill_state: u8, shadow: bool,
             streams: Vec<StreamStat>, list: ListStat, triggers: TriggerStat, positions_open: u32, credits: CreditStat,
             costs: CostStat, pnl: PnlStat, events_dropped: u64, last_error: String },
  Stream   { stream: StreamId, state: StreamState, slot: u64, slot_age_ms: u64 },      // Connected | Subscribed{n} | Silence{ms} | Gap{from,to} | Reconnecting{attempt} | Closed{reason}
  ListReload { path: String, entries: u32, wallets: u32, creators: u32, sha256: String, generated_at: String, at_slot: u64 },
  Trigger  { key: TriggerKey /* lane, mint, slot, lead, lead_txi */, first_seen: StreamId, recv_unix_ns: u64, terminal: String,
             side: Side, size_lamports: u64, class: String, decision: Decision /* Act{intent_id,size_lamports,fill_pos} | Skip{reason} | Discard{terminal} */,
             risk_veto: Option<String> },
  Intent   { intent_id: u64, mint: String, template: Template /* Buy | Sell | Fallback | AmmSell | Reclaim | Sweep */, copies: u8,
             unsigned_hash: String, deadline_slot: u64, nonce: Option<String> },
  Landing  { intent_id: u64, relay: String, copy_sig: String, outcome: LandingOutcome /* Sent | Landed{slot,index,err:Option<String>} | Dropped | Dead */,
             ms_from_trigger: u32, fee_lamports: u64, tip_lamports: u64, tip_paid: bool },
  Position { id: u64, mint: String, state: PositionState /* Opened{entry_slot,entry_price,tokens,sol_in} | Tick{slot,price,unrealised_lamports,next_tick,overlay_stay:bool} | Closed{slot,sol_out,pnl_lamports} | Paused | Reconciled{note} */,
             chunks_done: u8, paper: bool },
  Alarm    { level: u8 /* 1..5 of program/SPEC.md:958-959 */, code: String, text: String, position: Option<u64> },
  Error    { unix_ns: u64, module: String, text: String },
  Dropped  { since_last: u64 },                        // the socket's own losses, so the TUI can say "N events lost"
}
```
`paper: bool` on `Position` and `shadow` on `Hello`/`Status` are what lets the same TUI serve Phase 2 and Phase 4. Alarm levels are the exit
loop's: 1 two consecutive `6003`, 2 slow phase, 3 timeout interrupt on a running loop, 4 `215`/`213`/template code, 5 `6005` before T-M1
(`program/SPEC.md:958-959` [doc]).

## 5. (e) Logging conventions

Copied from the scorer [measured, `scorer/src/logging.rs`]: a `tracing` registry with two layers — a terminal layer at INFO and above, and a
**non-blocking** file layer (`tracing_appender::non_blocking`) writing `<log_dir>/<name>.log.<UTC date>` through a daily rolling appender that
keeps `LOG_KEEP_DAYS = 14` files (`logging.rs:62-71`, `scorer/src/config.rs:72`); `RUST_LOG` narrows or widens the **file** layer only, default
`info` (`logging.rs:72-73`); the transport crates (`tungstenite`, `tokio_tungstenite`, `rustls`) are capped at INFO whatever `RUST_LOG` says,
because tungstenite's handshake TRACE prints the request line with the API key (`logging.rs:7-11`, `:35-46`, test `:149-170`); the bot adds
`tonic`, `h2` and `hyper` to that cap [design]. `stdout_line` / `stderr_line` ignore write errors so a closed pipe never panics a task
(`logging.rs:12-14`, `:93-107`).

Never logged: the API key (also stripped from every recorded URL, `streams.md:314` [doc]); private key bytes; signed transaction bytes (only
`intent_id`, `unsigned_hash`, the signature — `streams.md:314-315` [doc]). The hot thread never calls a `tracing` macro (§2).

**One status line a minute [design; the scorer's is every 30 s, `scorer/src/config.rs:313-315`, built in `scorer/src/watchdog.rs:42-172`
and emitted by `:217-226` [measured]].** Same shape — `status | up … | slot … age … | … | last error: …` — with the counters of
`CLAUDE.md:194-199`, so that a `grep status` over the log reconstructs the run:

```
status[ SHADOW][ KILL|HALT][ CREDIT STOP] | up 1h02m03s | slot 447583873 age 0.3s
 | preconf 41.2 msg/s hit 0.71 gaps 0 reconn 0 | laser 1,204 upd/s age 0.4s gaps 1 reconn 1 | ws 63.6 notif/s gaps 0 | backfill 12 calls
 | list 500 (w 412 c 88) reloaded 14m ago | triggers seen 8,412 acted 37 skipped 8,375 (class 6,100 fill 1,904 risk 12 discard 359 …)
 | positions open 2 paper 2 | landing sender 37/29/8 jito 37/31/6 idx p50 612 ms p50 41 | fees 0.0123 tips 0.0341 failed 0.0042 SOL
 | credits 412,331 (24h 388,002, 17,090/h; preconf 15,010/h laser 1,900/h ws 0/h rpc 12/h) | pnl 1h +0.031 24h +0.412 all +0.412 SOL
 | events dropped 0 | last error: -
```
`silence` per stream is measured on data frames only, with a monotonic clock, exactly as `scorer/src/metrics.rs:1-8`, `:234-241` [measured]:
warn at 20 s, force a reconnect at 60 s (`scorer/src/config.rs:53-56`, `watchdog.rs:190-205` [measured]) — per stream in the bot.

## 6. (f) Config precedent, and the proposed bot config

The scorer's precedent [measured, `scorer/src/config.rs`]: one `clap` `Parser` struct `Cli` (`:289-296`) holds every operational setting as a
long flag with a default and a doc comment (`--report-interval 15m`, `--checkpoint-interval 10m`, `--status-interval 30s`, `:298-315`);
durations parse as `30s`/`5m`/`1.5h` (`parse_duration`, `:909-929`); `--credit-budget` is optional with a venue-dependent default
(`:316-325`, `:810-819`); `--out-dir out`, `--log-dir logs` (`:564-569`); `state.json` in the out dir is resumed automatically, `--fresh` moves
it aside (`:570-578`); the recorder is switched on by a directory flag with rotate / gzip / keep / queue settings (`:492-530`);
`Cli::validate()` rejects what the engine cannot honour (`:672-680`); `prepare_dirs` creates the directories at start so an unwritable path fails
in the first second (`:959-972`); `load_api_key` reads `HELIUS_API_KEY` from the environment, then from `./.env`, never logs it
(`:931-957`; the module "never touches the network", `:1-6`); hidden test hooks exist (`:664-669`). There is no config file.

Proposal [design]: the bot keeps the same `clap` shape for scalars and adds **one TOML file** (`--config <path>`, default `bot/config.toml`)
for the structured parts (streams, relays, risk); a flag given on the command line overrides the file; `Cli::validate()` runs after the merge;
the effective config (key redacted) is written to `<out_dir>/config_effective.json` at start and into the recorder's header
(`streams.md:303-305` [doc]). The API key comes **only** from `HELIUS_API_KEY` (environment, else the one variable in `./.env`), never from
the TOML.

```toml
# bot/config.toml — proposed; every value below is a default the spec may change, none moves money.
[mode]
shadow = true                        # false only in a `--features live` build, Phase 4, after the user's go at the gate
[paths]
follow_list = "../scorer/out/follow_list.json"                          # start from study_archive/state/follow_list.json (read-only copy)
engine_json = "../research/docs/study_final/results/FINAL_MATH_ENGINE.json"
out_dir     = "out"                  # book.json, nonces.json, meter.json, decisions_<stamp>.jsonl, hft-bot.sock, KILL/HALT, config_effective.json
log_dir     = "logs"
recorder_dir = "out/frames"          # raw frames per stream, rotate 1h, gzip, keep 48 (streams.md §6)
[streams]
ws = { enabled = true,  url = "wss://mainnet.helius-rpc.com" }         # the trigger feed on the current plan
preconf = { enabled = false, url = "wss://beta.helius-rpc.com" }        # Professional plan; ≤ 500 addresses; re-subscribed on list reload
laserstream = { enabled = false, url = "https://laserstream-mainnet-fra.helius-rpc.com" }
backfill = { enabled = true, url = "https://mainnet.helius-rpc.com" }
max_supported_transaction_version = 1                                   # every subscription and fetch (CLAUDE.md:123-124)
channel_capacity = 16384             # per ingest channel; sized to a catch-up burst (STREAMS_AND_LATENCY.md:51-56)
silence_warn = "20s"
silence_reconnect = "60s"
[risk]                               # min'd with the engine JSON `risk` block; 0 = closed
max_open_positions = 0
max_sol_per_position = 0.0
max_sol_per_hour = 0.0
failed_copy_fees_sol_per_hour = 0.0
credits_per_day = 0
credit_budget = 8_500_000            # lifetime hard stop (the scorer's semantics), exits the process
[keys]
hot_keypair_path = ""                # must be empty while shadow = true (fatal otherwise); on the VPS only, mode 0600
nonce_pool = []                      # pubkeys of the durable-nonce accounts (2–8, SPEC.md §5.1b); empty in shadow
[ops]
status_interval = "60s"
metrics_ring = 8192
socket = "out/hft-bot.sock"
hot_core = -1                        # -1 = no pinning (laptop); the isolated core index on the box
require_pinning = false              # true on the box: a failed pin is fatal
orphan_sweep_interval_s = 60         # SPEC.md:888 (operational cadence, not an engine rule)
reclaim_wait_slots = 8               # SPEC.md:867 [open: value]
book_checkpoint_interval = "10s"
```
Environment: `HELIUS_API_KEY` (required), `RUST_LOG` (file layer only), `HFT_CONFIG` as an alternative to `--config` [design].

## 7. (g) The exit-criterion metrics the shadow run must emit

Written before shadow runs (`docs/archive/PHASE2_START_HERE.md:26-28` [doc], `docs/DECISIONS.md:189-190` item 7 [doc]); the two measurements that gate
the build are 24 h of shadow and the landing test (`docs/DECISIONS.md:55-58` [doc]). Each row below is a number the bot's own files must make
computable, with n and a coin-clustered SE where it is a mean (`CLAUDE.md:271-272` [doc]).

| criterion | what the bot emits | how it is computed | pass rule (declared) |
|---|---|---|---|
| **replay-clean** (24 h) | `decisions_<stamp>.jsonl` (one line per trigger: join key, `first_seen_stream`, tier-1/tier-2 fields, class, decision + reason, `intent_id`, `unsigned_hash`, every exit tick with the curve state read — `streams.md:328-330` [doc]) + the frame files | replay the same 24 h of frames `--pace fast` and `--pace slot`; diff against the live decision log | byte-identical decision logs (signatures excluded: the throw-away key is per run); first divergence reported otherwise (`streams.md:317-320` [doc]) |
| **decisions vs study replay** | the same log, keyed (lane, m, s, lead_u, lead_txi) (`streams.md:283`, `:287-290` [doc]) | join to the scorer's rows for the same hours (the scorer must be running with `--record-triggers`, v1-capable); compare recognised-as-trigger, `class`/`hot`, fill arithmetic (`positions[k].vs/vt` after our size), exit tick, `act` against `classes[]` (`FINAL_MATH_ENGINE.json:128-342` `act` flags [measured]) | mismatch count per field with n; the bot's exit base per class equals the engine's (`flip` W, `hold5` C); every mismatch explained or fixed (`docs/archive/BUILD_PLAN.md:23-25` [doc]) |
| **curve state vs scorer rows** | per open paper position, per slot: `vs_end_k`, `vt_end_k`, `price_end_k`, `net_lam_k`, `lead_sell_lam_k`, `creator_sell_lam_k` | integer equality against the row (k ≤ 20) and the tail (k = 21..90) of the joined trigger (`docs/ARCHITECTURE.md:108-111` [doc]: "must compute identical numbers") | mismatches 0 on windows without a gap; every gap-touched window voided on both sides |
| **pre-confirmation hit rate** | per listed-wallet trigger seen on the backbone (ground truth): whether a `preconfSubscribe` message with the same signature arrived, `recv_ns` delta, slot, `tx_index`; plus preconf messages that never landed | `hit = preconf_seen / triggers_total`, by hour and by trigger lane; latency distribution ms before/after the backbone | reported, not gated: it is the number the design depends on (`docs/archive/BUILD_PLAN.md:66-70`, `docs/DECISIONS.md:63` [doc]); also `credits/h` of the feed |
| **paired exit arms** | per paper position, the P&L per SOL of every arm on the same fills and slots: plain flip, hold5, flow(cap 10), one-green-deferral, his ladder (`docs/PROGRAM_AND_BOT_DESIGN.md:576-578` [doc]), each priced gross and under the three landing-cost scenarios (`docs/DECISIONS.md:125-128` [doc]) | paired difference arm − acting base, mean and CR1 coin-clustered SE (`research/docs/study_final/results/studylib.py:75-84` `paired`, cluster = mint [measured]); n, discordant, both halves of the shadow period | adoption only if ≥ +2 clustered SE on ≥ 2,000 paired triggers, positive in both halves, ≥ 0 after landing costs at his median level (`docs/DECISIONS.md:170-177` #37, `docs/PROGRAM_AND_BOT_DESIGN.md:395-398` [doc]); otherwise the arm stays paper |
| **engine keys shadow must fill** | per BUY: `1 − fill / t_quote`; per SELL tick: `1 − realised_net / projected_net`; per failed first tick: the slot-to-slot drop of the net payout | the distributions of `program/SPEC.md:797-799` [doc], quantile declared by the engine owner before looking | the keys are written by the engine owner, not by the bot (`program/SPEC.md:1324-1329` [doc]) |
| **detector health** | discards per terminal per hour (`docs/DECISIONS.md:201-208` #41 [doc]); unknown-layout share | against the recorded baseline (Axiom 59.7%, direct 15.3%, Padre 11.9%, GMGN 3.3%, mobile 2.4% of hot buys) | an alarm fires when a terminal's discard rate rises above baseline |

## 8. (h) Portability to the Frankfurt box, and restart / resume

**The box** [doc, `docs/archive/BUILD_PLAN.md:44-54`]: Frankfurt bare metal or dedicated, 8 dedicated cores with two isolated for the hot thread
(`isolcpus` / `nohz_full`), 32 GB, NVMe, static public IPv4, Ubuntu 24.04, `chrony` or PTP; the scorer runs on the same box in its own cgroup
with a memory limit (~1 GB, one websocket); node1 is not used (`docs/DECISIONS.md:37-39` [doc]). The laptop compiles and shadow-tests, never
trades (`:40`). Nothing here is built for the laptop (`CLAUDE.md:262-265` [doc]).

What must stay portable [design]:
- no path, endpoint, core index or key location compiled in: all from the config of §6; `hot_core = -1` on the laptop, the isolated core on the
  box with `require_pinning = true` (`core_affinity`, `docs/ARCHITECTURE.md:134` [doc]);
- one static binary per crate; the program builds with `cargo build-sbf` in its own crate, never in the same `cargo build` as the bot
  (`docs/ARCHITECTURE.md:134-135` [doc]); the bot's tree compiles with `--jobs 1` on the laptop (`bot/PHASE2_PLAN.md:4-5` [doc]);
- the frame files and decision logs are host-independent (header carries host, endpoint, git, list sha — `streams.md:303-305` [doc]) so a
  laptop recording replays on the box and vice versa;
- the same binary runs shadow on the box before the landing test (`docs/archive/BUILD_PLAN.md:27-31` [doc]); only the `live` feature build sends.

**What is persisted, and where** [design, following the scorer's atomic write `scorer/src/report.rs:1514-1546` [measured]: temp file in the
same directory, `.<name>.<pid>.<seq>.tmp`, rename over the target]:

| file (`<out_dir>/`) | content | written |
|---|---|---|
| `book.json` | every open position (id, mint, seeded account, entry slot/price/tokens/sol_in, exit spec **pinned at open**, loop state `n6003`/`sends`/`phase`/`template`, paper flag), every open intent (id, nonce pubkey + value `N`, copy signatures, deadline) | on every change and every `book_checkpoint_interval`; on shutdown |
| `nonces.json` | the pool: pubkey, last known value, state (free / in-flight intent id / in reclaim) | on every change; the chain is the truth (`program/SPEC.md:840-850` [doc]) |
| `meter.json` | lifetime credits per stream and the 24 h ring; fees, tips, failed-copy fees per hour/day; P&L since start | every minute; carried at start like `scorer/src/metrics.rs:126-131`, `:255-260` [measured] |
| `decisions_<stamp>.jsonl`, `frames/` | the decision log and raw frames (`streams.md:294-330` [doc]) | streaming, off the hot path |
| `config_effective.json` | the merged config, key redacted | at start |

**Start-up order** [design, from `program/SPEC.md` §5.1b–§5.3 [doc]]: (1) config merge + `validate` + `prepare_dirs`; (2) engine JSON: the
complete fail-closed key check (`program/SPEC.md:787-791`) — missing keys → shadow may run, live may not build a BUY; (3) follow list (path,
size, sha logged; > 500 entries truncated to the top 500 with a warning, `CLAUDE.md:94-95` [doc]); (4) `book.json`, `nonces.json`, `meter.json`
re-read; the kill-switch files checked; (5) **chain reconciliation before any stream is trusted**: every open intent through the nonce
procedure (`:857-876`: read `nonce_now`, RECLAIM or `getSignatureStatuses` on its copy signatures), the orphan sweep (`:886-900`: every token
account `hot` owns vs the book; unknown with balance → booked retroactively and exited with the fallback template; empty → SWEEP), then
`getMultipleAccounts` of every book position's seeded account; (6) streams: LaserStream first with `from_slot` replay from the book's last
slot (`streams.md:212` [doc]), then the entry feed; a gap overlapping `[trigger_slot, deadline_slot + 1]` of any intent voids stream evidence
for it (`:877-880`); (7) exit loops resume for every open position from the slot clock (a tick already passed → SELL now, `:874-875`);
(8) only then the hot thread arms. In shadow the same order runs against the paper book, steps (5) reduced to reading the paper state (no
chain calls on the throw-away key except an optional `getBalance` that must return 0 [design]).

A restart therefore never assumes continuity: stream silence proves nothing (`program/SPEC.md:966-971` [doc]); the nonce account decides an
intent, the token account decides a position.

## 9. Open questions for the spec

1. The risk caps in shadow: this sheet proposes "veto logged, paper position opens anyway" (§1); the alternative (caps enforced on paper too)
   gives fewer arms but rehearses the live book exactly. Decide in `bot/SPEC.md`. [design]
2. `reclaim_wait_slots` value and the nonce-pool size for shadow's paper intents (which never touch chain). [open]
3. Whether the credit-stop should also unsubscribe the WS trigger feed when it is the only entry feed (it costs by bytes, not by message). [open]
4. The metrics socket: one client or a broadcast to several (tmux + a remote TUI); one client is proposed. [design]
5. The status line's `hit` figure needs the backbone as ground truth; on the current plan (WS only) it is undefined and prints `-`. [measured:
   plan state `docs/DECISIONS.md:183-185`]
6. The throw-away key in shadow is random per run, so replay determinism is asserted on `unsigned_hash`, not on signatures; if the sync test
   needs stable signatures across runs, a config seed would be required, with the "never fund" banner. [design]
