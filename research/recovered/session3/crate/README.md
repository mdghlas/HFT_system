# pump-scorer

A long-running Rust program that streams every successful pump.fun bonding-curve transaction
from the Helius Enhanced WebSocket, replays each curve from the program's own `TradeEvent` /
`CreateEvent` / `CompleteEvent` self-CPIs, and continuously ranks **wallets and creators to
follow** with the statistics of `SIGNAL_STUDY_AND_EXECUTION.md` (the reference implementation is
`recovered/session3/scripts/replay_signals.py`; the engine reproduces its definitions online).

## Run

```
cp .env.example .env            # put your Helius Developer API key in it (or export HELIUS_API_KEY)
cargo build --release --jobs 2  # --jobs 2 only limits the compiler; the running scorer uses every core
target/release/pump-scorer      # or: cargo run --release --jobs 2
```

The key is read from `HELIUS_API_KEY` in the environment, then from `./.env`. It is never logged.
`.env`, `out/`, `logs/` and `target/` are git-ignored.

A restart continues where the previous run stopped: `out/state.json` (accumulators, engine
counters, credit meter) is reloaded automatically whenever it exists, no flag needed, and the
start prints `resumed checkpoint: wallets N, creators M, credits C, last slot S`. `--fresh` moves
it to `out/state.json.bak` (or to `state.json.<utc>.bak` when that name is already taken, so a
second `--fresh` never overwrites the backup of the first) and starts a new analysis. A checkpoint
written by an older build (format version 3 or later) is migrated in memory at load and resumed
as the current version: the log says `migrated <path> from checkpoint version 3 to 4: ...` and
names what was defaulted (the all-time history of every entry is derived from its retained
outcomes, with the UTC day of each outcome computed from its slot distance to `last_slot` against
`saved_at` at 2.5 slots per second; a creator row without `g_others` reads it as `g`, as that build
did). Only a file older than version 3, or a corrupt one, is refused with a message naming `--fresh`
(exit 2); nothing is ever silently discarded.

**Importing another checkpoint.** `--import-checkpoint PATH` merges the checkpoint file at `PATH`
(any version from 3 up, migrated the same way) into the accumulators right after `out/state.json`
has been resumed (or when there is none), and the run then continues normally, so the merged state
is persisted at the next checkpoint write. A wallet or creator present only in the imported file is
inserted as it is (through the map caps: when a map is full the imported entries are inserted
newest-seen first, the rest are dropped and counted, and no live entry is evicted); one present in
both has its outcome lists unioned (deduplicated on slot and mint, sorted by slot, the newest 50
kept) and its all-time histories merged (counters and sums add, minus the duplicates; first seen
takes the earliest, last seen the latest; the 30-day ring merges per UTC day). `last_slot` takes the
maximum, the engine counters, `credits_used` and `bytes_streamed` add (both runs really spent them).
The import is **idempotent**: the imported file's identity (its `saved_at` and `last_slot`) is
recorded in `state.json` (`imports`), and a file already recorded is skipped with
`import of <path> skipped: already applied`, so the flag can be left on a permanent command line
and survives `run_forever.sh` restarts unchanged. The log carries one summary line:
`imported <path> (saved ... at slot ...): wallets N inserted, M merged, D dropped ...; creators ...;
K duplicate outcomes deduplicated; credits added C`. An unreadable file is a configuration error
(exit 2). The flag may be repeated. To fold the version-3 history that an earlier build left behind
into the current analysis:

```bash
./run_forever.sh --import-checkpoint out/state.json.v3.bak
```

The **registry** (`out/registry.json` plus the append-only `out/registry_archive.jsonl`, the
permanent record of every wallet and creator ever registered, see
[Registry and follow list](#registry-and-follow-list)) is loaded before the checkpoint
(`registry: N wallets, M creators loaded; archive: K records read, J indexed, C corrupt`) and
merged into the accumulators after it (`registry merged: ...`); the engine's slot starts at the
newer of the files' slots, so nothing is aged against slot 0. `--fresh` keeps both files; only
`--fresh-registry` moves them to `registry.json.bak` and `registry_archive.jsonl.bak`
(timestamped names when those exist, so no earlier backup is ever overwritten) and starts an
empty registry. An unreadable `registry.json` is refused with a message naming
`--fresh-registry` (exit 2); a corrupt line in the archive is counted and skipped, never fatal.

Useful flags (all optional; `--help` lists everything):

| flag | default | meaning |
|---|---|---|
| `--commitment` | `processed` | subscription commitment (`processed`, `confirmed`, `finalized`) |
| `--report-interval` | `15m` | rewrite the report files (JSON, CSV, timestamped snapshots) |
| `--checkpoint-interval` | `10m` | rewrite `out/state.json` (the checkpoint a restart resumes from; also written on shutdown) |
| `--table-interval` | `5m` | print the top tables to the terminal |
| `--status-interval` | `30s` | one-line status |
| `--credit-budget` | `8500000` | stop (with final reports, exit 0) when the metered credits reach this |
| `--min-samples` | `3` | outcomes needed before a wallet / creator is listed (below: candidate) |
| `--min-followers` | `0` | listing additionally requires a median `followers_5` of at least this many distinct other wallets buying behind the trigger |
| `--confirmed-only` | off | keep only `confirmed` entries in the ranked lists and the CSVs (the hidden provisional ones are counted); candidates are unaffected |
| `--min-trigger-sol` | `0.5` | wallet trigger: minimum buy size |
| `--max-curve-sol` | `60` | wallet trigger: maximum real SOL in the curve before the buy |
| `--min-dev-buy-sol` | `0.3` | creator trigger: minimum dev buy (the study's candidate floor) |
| `--horizon` | `20` | outcome window `H` in slots (10 to 38) |
| `--out-dir`, `--log-dir` | `out`, `logs` | output locations |
| `--fresh` | off | ignore an existing `out/state.json` (moved to `state.json.bak` first): new analysis, empty credit meter; the registry and its archive are kept |
| `--import-checkpoint PATH` | none | merge the checkpoint file at `PATH` (version 3 or later, migrated on the fly) into the resumed state, once: its identity is recorded in `state.json` and a repeat is skipped, so the flag can stay on the command line; may be repeated |
| `--fresh-registry` | off | move an existing `out/registry.json` to `registry.json.bak` and `out/registry_archive.jsonl` to `registry_archive.jsonl.bak` (timestamped names when those are taken) and start an empty registry |
| `--registry-bar` | `confirmed` | when a wallet or creator gets its registry entry: `confirmed` = the first report round that finds it listed and `confirmed`, whatever its class; `listed` = the first round that finds it listed with class hot / strict / good / strong, or listed and confirmed (about twice as many entries per day). Entries already in the file are kept whatever the bar |
| `--registry-interval` | `1h` | rewrite `out/registry.json` / `registry.csv` (also on shutdown); every write round first appends the dormant entries to `registry_archive.jsonl` and drops them from memory |
| `--registry-dormant-hours` | `168` | hours without a trigger after which a registry entry is `dormant` (`active` up to 24 h, `idle` in between): dormant entries leave the follow list and the eviction shield and are archived at the next registry write |
| `--follow-top` | `500` | entries written into `follow_list.json` / `.csv` after the grouping and ranking (`0` = all); `counts` keeps the full totals |
| `--resume` | off | accepted as a no-op alias: the checkpoint is resumed automatically whenever it exists |
| `--max-wallets`, `--max-creators` | `300000`, `100000` | map caps, least-recently-seen eviction |
| `--channel-capacity` | `4096` | socket-to-engine queue; frames beyond it are dropped, counted, and the affected slots voided |
| `--top-wallets`, `--top-creators`, `--top-follow` | `20`, `10`, `10` | rows in the three terminal tables |
| `--snapshot-keep` | `24` | timestamped `wallets_<utc>.json` / `creators_<utc>.json` files kept per kind (six hours at the default report interval) |
| `--snapshot-top` | `500` | listed entries written into each timestamped snapshot (`0` = all); the snapshots are compact JSON, `*_latest.json` always holds everything |
| `--ws-url` | `wss://mainnet.helius-rpc.com` | WebSocket endpoint; the key is appended as `?api-key=` |
| `--exclude-mayhem-program` | off | add the Mayhem program to `accountExclude` (drops every creation, see below) |
| `--decode-file FILE` | | decode a `getTransaction` (base64) JSON file, print its events, exit |

Stop with Ctrl-C, `kill <pid>` (SIGTERM) or by closing the terminal (SIGHUP): the final tables are
printed, every report file and the checkpoint are rewritten (after any periodic write that was
still in flight has finished), the paths are listed, and the process exits 0. A second
signal sent at least 2 s after the first aborts immediately (duplicates within 2 s, such as GNU
`timeout` signalling the pid and then its process group, are ignored). Terminal output never
panics on a closed pipe (`| head`, a dead `tee`), so the shutdown path works even when stdout is
gone.

To leave a run going after you log out, start it detached: `nohup cargo run --release &` (or under
`tmux` / `screen` / `setsid`). When SIGHUP was inherited as ignored (that is what `nohup` does)
the program leaves it ignored instead of installing its handler, so a closed terminal does not end
the run; the banner's `stop` line says which mode is active. The inherited disposition is read from
`/proc/self/status` (Linux); elsewhere SIGHUP is always handled.

Exit codes: `0` after a signal or the credit budget (final reports written); `2` on a configuration
error, including an unreadable checkpoint and an endpoint that keeps rejecting the key or the
subscription (see below); `130` on a second signal.

## Running 24/7

`run_forever.sh` at the repository root keeps the scorer up around the clock:

```
cargo build --release --jobs 2
nohup ./run_forever.sh > /dev/null 2>&1 &        # or run it inside tmux / screen
tail -f logs/scorer.log.$(date -u +%F)           # the daily log keeps appending across restarts
```

The script starts `target/release/pump-scorer` with whatever flags you pass it (for example
`./run_forever.sh --confirmed-only --min-followers 2`) and restarts it 5 s after any exit other
than `0` (a deliberate stop: Ctrl-C, SIGTERM, the credit budget) or `2` (a configuration error:
the loop stops and `logs/run_forever.log` says why). Each restart appends one line to
`logs/run_forever.log`. Ctrl-C or SIGTERM sent to the script is forwarded to the child, which
writes its final reports, and the loop exits with the child's code. Thanks to auto-resume, every
restart continues the same analysis and the same credit meter; the report files are rewritten in
place and the daily log file keeps appending. `PUMP_SCORER_BIN`, `PUMP_SCORER_LOG_DIR` and
`PUMP_SCORER_RESTART_DELAY` override the binary, the log directory and the delay.

`./run_forever.sh --fresh ...` applies `--fresh` (and likewise `--fresh-registry`) to the first
launch only: that launch moves the old checkpoint to `state.json.bak` (the registry and its
archive to `registry.json.bak` / `registry_archive.jsonl.bak`) and starts empty, and the script then drops the flag from the arguments (one
line in `run_forever.log` says so), so a crash restart resumes the checkpoint and registry the run
has been writing instead of discarding them again and resetting the credit meter. Do not wrap the
binary in a loop of your own that re-passes either flag on every start. `--import-checkpoint` is
passed through unchanged on every launch: the import is idempotent, so a restart that repeats it
merely logs that the file was already applied.

`--jobs 2` on the `cargo` commands only limits the compiler's parallelism (a full parallel build
can overwhelm a small WSL box); the running scorer starts one worker thread per core, so it uses every core the machine has.

WSL2 notes: the distribution keeps running as long as some background process exists in it,
so a `nohup`ed loop survives a closed terminal window; `wsl --shutdown` or a Windows reboot ends
it (start the loop again afterwards: the checkpoint resumes). Laptop sleep drops the socket; the
backoff loop reconnects and re-subscribes when the machine wakes, the slots missed meanwhile are
recorded as a gap, and the trigger windows touching it are voided rather than mis-scored.

## What it does

1. **Stream.** `transactionSubscribe` on `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`,
   `vote: false`, `failed: false`, base64 encoding, full transaction details. A ping goes out every
   30 s; any close, error or 60 s of silence reconnects with exponential backoff (1 s doubling to
   30 s) and re-subscribes. A *rejection* (an HTTP 4xx handshake answer, e.g. `401 Unauthorized`
   on a wrong key, or a JSON-RPC error reply to `transactionSubscribe`, e.g. a plan without the
   method) is retried on the same backoff but not forever: three in a row before any subscription
   has worked (about 3 s) end the process with exit 2 and a message naming the cause; after a
   working subscription the limit is twenty in a row (about eight minutes at the 30 s cap, so a
   gateway hiccup is survived but a revoked key or an exhausted plan is not retried for days).
   Refused connections, timeouts, 408 / 429 and 5xx answers are transient and stay on the
   unbounded loop. Silence is measured on data frames only
   (pongs keep the socket alive but do not prove the subscription still delivers) with a
   monotonic clock (wall-clock steps cannot fake or hide a stall). The backoff returns to 1 s only
   after a session that streamed for 60 s, so a server that acknowledges and then closes keeps
   doubling instead of reconnecting every second. The Mayhem autotrader program is **not** put in
   `accountExclude` by default: every `create_v2` transaction references it, so excluding it drops
   all creations (verified live: 0 creates in 3 minutes). Mayhem trades are dropped by their
   `mayhem_mode` flag instead. `--exclude-mayhem-program` restores the exclusion (about 8% fewer
   bytes) if you only care about wallets.
   **Gaps.** Whenever notifications may have been missed (a lost connection, a frame dropped
   because the engine queue was full) the engine records the slot range from the last slot it saw
   to the first slot after the stream resumed, and every trigger whose outcome window touches that
   range is *voided* (counted, never scored) instead of being recorded as a dead mint with a fee
   loss. The status line shows `gaps N voided N`; the JSON `counts.engine` block carries the same.
2. **Meter.** Credits are metered locally as `bytes received × 20 / 1e6 + 1 per connection`
   (Helius bills 2 credits per 0.1 MB of uncompressed streamed data). When the budget is reached
   the stream stops and the final reports are written. The status line shows credits so far, per
   hour, and the projected hours left. The meter is carried across restarts by the checkpoint:
   a restart that resumes `out/state.json` continues the same count, so the budget covers the
   whole month whatever the number of restarts; `--fresh` resets it to zero.
3. **Decode.** `meta.innerInstructions[*].instructions[*].data` is read: the event-CPI
   discriminator `e445a52e51cb9a1d`, the event discriminator, then the Borsh event. The
   `TradeEvent` fixed prefix (through `last_update_timestamp`) is required; the tail (`ix_name`,
   `mayhem_mode`, cashback / buyback, shareholders, quote fields) is parsed best-effort. Mayhem
   trades and non-SOL quote curves are skipped (SOL curves report the zero key as `quote_mint`).
   **Route.** `meta.logMessages` gives every event its route, the program the wallet executes
   through: the n-th line of the exact form `Program <id> invoke [1]` is top-level instruction n,
   and the inner-instruction group's `index` picks it. `6EF8rr...` (pump.fun itself) is `direct`;
   the routers are labelled from `docs/verified/pump_invoker_census.json`: `axiom` (`FLASHX8...`),
   `padre` (`term9YP...`), `dflow` (`DF1ow4...`), `pump-mobile` (`6Vo324...`), `jupiter`
   (`JUP6Lk...`), `mayhem` (`MAyhSm...`), `target-router` (`3hGfVc...`), `gmgn` (`GMgnVF...` and the
   `GMGNre...` vanity twin), `photon` (`BSfD6S...`), `okx` (`proVF4...`); any other program is
   labelled by the first 8 characters of its id; a truncated log (`Log truncated`) or an index
   outside the list gives `unknown`.
4. **Engine.** Per mint: creation info, an ordered trade log of the last 40 slots, completion.
   Triggers: the creator's first buy in the creation slot (dev trigger) and any buy of at least
   0.5 SOL by a non-creator on a curve holding at most 60 SOL real before the trade (wallet
   trigger). A trigger is evaluated once the stream reaches slot `s + H + 1` (dev triggers also wait
   for the 30-slot rug window), using only the trades that were on the log.
5. **Outcomes** (per `replay_signals.py`): `G` = net SOL (buys minus sells) landing behind the
   trigger in its own slot, counting every trade after it, the trigger wallet's own later trades
   included ("other wallets" means everyone but our simulated copy; that is what the reference
   `outcomes()` computes and what the hot / strict / cold thresholds were calibrated on);
   `F1 / F5 / F10` cumulative net flow on the same definition; `px5 / px10` end-of-slot price over the trigger price;
   `maxx`; creator sells; `dead` (no trade within 10 slots); the simulated **one-slot flip `T1`**
   (buy 1 SOL exact-in on the fill reserves, `s_net = 1e9 / 1.0125`, tokens
   `vt - floor(vs·vt / (vs + s_net)) - 1`, sell everything on the end-of-slot reserves of `s + 1`
   adjusted for our own fill, proceeds × 0.9875, minus 0.00211 SOL of tips and base fees); and the
   **`flow` policy** (hold from `s + 1`, sell on the first slot with net flow ≤ 0 or price ≤ 0.90 ×
   peak, or at `s + 10`).
   **Noise filters** per trigger, where "other wallets" means wallets other than the trigger
   wallet (the calibrated `G` / `F5` above are unchanged): `uniq_before` = distinct other buyers
   in slot `s - 1` and in slot `s` before the trigger; `followers_g` = distinct other wallets
   buying behind the trigger in slot `s`; `followers_5` = distinct other wallets buying after the
   trigger through `s + 5`; `g_others`, `f5_others` = `G` and `F5` without the trigger wallet's
   own later trades. For a dev trigger the creator is the trigger wallet.
6. **Scores.** Wallets: last 50 outcomes, `F5` median, `P(G ≥ 1)`, hit rate `px5 ≥ 1.10`, mean / std
   of `T1` at position 1, win rate, mean `flow`, mean curve depth and size, creator-sold share,
   plus the noise filters: mean and median `followers_5`, `P(followers_5 ≥ 2)`, `f5_others`
   median, `g_others` median, mean `uniq_before`.
   Creators: last 50 launches, `F5` median after the dev buy, `P(G ≥ 1)`, reach (real SOL at
   `s + 10`), rug rate (creator sold ≥ 50% of the dev-buy tokens within 30 slots), `T1` mean and win
   rate at positions 1 to 6, mean `followers_g` and `followers_5`, `f5_others` median. Every
   weighted mean uses a 24-hour (216,000-slot) half-life.
   `sharpe = mean(T1_pos1) / max(std, 0.02)` ranks both lists, ties broken by the edge.
   **Confidence.** `t_stat = sharpe × sqrt(n)` over the `n` retained outcomes. An entry is
   `confirmed` when `n ≥ 5`, `t_stat ≥ 2.0`, its `f5_others` median is ≥ 1.0 SOL and its median
   `followers_5` is ≥ 2; otherwise it is `provisional`. `conf`, `followers` and `F5oth` are the
   noise filters: a wallet whose inflow comes from its own follow-up buys or from a single
   follower stays provisional however good its `sharpe` looks.
   **Routes.** Each wallet keeps a bounded histogram of the routes of its triggers (a fixed
   array of known labels plus one bucket for every other program, labelled by the most frequent
   of them); each creator keeps the same for its launch transactions (`launch_route`).
7. **All-time history.** Besides the 50-outcome ring every accumulator keeps aggregates that are
   updated on every outcome and never trimmed: `first_seen_slot`, `n_total`, `wins_total`, the
   sum of `T1` and of its square, the counts of outcomes with `G ≥ 1`, `f5_others ≥ 1` and
   `followers_5 ≥ 2`, the sum of `g_others`, and a ring of the last 30 UTC days (the day of the
   trigger's chain timestamp) with per-day `n`, wins, `sum_t1` and `n_f5_others_ge1`. Derived:
   `mean_all`, `std_all` (population), `sharpe_all = mean_all / max(std_all, 0.02)`,
   `t_all = sharpe_all × sqrt(n_total)`, `win_all`, `p_g_ge1_all`, `p_f5_others_ge1_all`,
   `p_followers_ge2_all`, `days_active` (days in the ring with at least one outcome),
   `days_positive` (days with at least two outcomes and a positive mean `T1`),
   `triggers_per_active_day` (ring outcomes per active day) and `hours_since_seen`
   (`(current slot − last_seen_slot) / 2.5 / 3600` while the stream is live; the wall clock
   against the last trigger's chain time before the first notification of a run). These survive
   the ring, the checkpoint (version 4; a version-3 file, written before the history block
   existed, is migrated at load with every history derived from the retained outcomes, so it
   does not undercount the all-time figures for the life of each entry) and, through the
   registry, even a `--fresh` start.
8. **Stability, motion, follow score.**
   * **stable** = `conf` confirmed AND `days_active ≥ 2` AND `days_positive ≥ 2` AND
     `t_all ≥ 2.5`. A wallet that is only good today is not stable.
   * **motion** = `g_others_median ≥ 0.5` SOL AND `followers_5_median ≥ 2` AND
     `p_f5_others_ge1 ≥ 0.5` over the 50-outcome ring: real inflow from other wallets behind the
     wallet's buys, which is what a copy landing behind it captures.
   * **follow_score** =
     `(clip(sharpe_all, 0, 5) / 5 × 0.5 + p_g_ge1_all × 0.3 + (1 if motion else 0) × 0.2) × min(1, days_active / 3) × 0.5 ^ (hours_since_seen / 48)`,
     in `[0, 1]`: the all-time sharpe at half weight, the all-time `P(G ≥ 1)` at 0.3, motion at
     0.2, scaled by an activity ramp that is full at three active days and halved for every 48
     hours since the entry was last seen. The formula is carried as a string in every JSON file
     (`follow_score_definition`). It ranks the follow list; the wallet and creator tables keep
     their `sharpe` ranking.

## Positions

`position k` means our 1 SOL copy is the k-th trade after the trigger: position 1 fills right
behind the trigger, position 2 behind one further buy, position 3 behind two. This is the
convention of `SIGNAL_STUDY_AND_EXECUTION.md` section 4 (`pos +1 = +0.34`, `+2 = +0.22`, ...).
The study's raw `T1_pos{N}` columns (behind N further buys) equal position N + 1 here.

## Classes and listing

* **HOT** wallet: ≥ 2 triggers on ≥ 2 distinct mints, `F5` median ≥ 1.0 SOL, hit ≥ 0.5.
  **STRICT**: ≥ 3 triggers, median ≥ 1.5, hit ≥ 0.6. **COLD**: ≥ 2 triggers, median < 0.5.
* **GOOD** creator: ≥ 1 launch with `F5` median ≥ 1.0. **STRONG**: ≥ 2 launches, `P(G ≥ 1)` ≥ 0.8,
  rug rate ≤ 0.4. **BAD**: median < 0.5.
* **Listed** (in the ranked list and the CSV): ≥ `--min-samples` outcomes on ≥ 2 distinct mints,
  and a median `followers_5` ≥ `--min-followers` (0 by default, so no extra condition). Below
  that an entry is a *candidate*, shown separately and never in the top list.
* **Confirmed** / **provisional** (`conf`): the confidence rule above. Ranking is unchanged
  (`sharpe`, then edge); `--confirmed-only` restricts the ranked lists and the CSVs to confirmed
  entries and reports how many provisional ones it hid (`wallets_hidden_provisional`).
* **Stable** / **motion**: the two flags of section 8 above, shown as `stb` / `mot` in the tables
  and as booleans in every file.

## Registry and follow list

`out/registry.json` (and `registry.csv`) is a **permanent record** of every wallet and creator
that has ever passed the registration bar (`--registry-bar`): by default the first report round
that finds it listed and `confirmed`, whatever its class; under `listed` also the first round
that finds it listed with class hot, strict, good or strong. An entry is added the first time its
accumulator qualifies and updated at every report round while the accumulator exists; when the
accumulator is evicted from the capped maps the entry stays with its last values and only its
age keeps moving. A wallet that turns cold after having been hot is kept and marked: `class` =
`cold`, `best_class` = `hot` (or `strict`) with `best_class_utc` / `best_class_slot`,
`demoted = true`. Entries are sorted by `follow_score` descending. Entries that go `dormant`
move to the append-only **archive** `registry_archive.jsonl` (below), so `registry.json` holds
the entries seen within `--registry-dormant-hours` and stays small; the record of an archived
wallet is never lost.

Entry fields: `address`, `role` (`wallet` | `creator`), `status`, `first_registered_utc` /
`first_registered_slot`, `first_seen_slot`, `last_seen_slot`, `last_seen_utc` (chain time of the
last trigger), `hours_since_seen`, `class`, `best_class`, `best_class_utc`, `best_class_slot`,
`demoted`, `conf`, `stable`, `motion`, `follow_score`, `reactivations` (how many times the entry
came back from the archive), `n` and `mints` (the current ring),
`all_time` (`n_total`, `wins_total`, `win_all`, `mean_all`, `std_all`, `sharpe_all`, `t_all`,
`p_g_ge1_all`, `p_f5_others_ge1_all`, `p_followers_ge2_all`, `g_others_mean_all`, `days_active`,
`days_positive`, `triggers_per_active_day`, `days_active_total`; in this file the 30-day ring is
carried once, as the raw rows `history.d`, and `all_time.days` is the marker string
`see history.d`; the `wallets_latest.json` / `creators_latest.json` blocks keep the ring as
`{day, n, wins, mean_t1, n_f5_others_ge1}`), `current` (the recency-weighted `edge_pos1`,
`std_pos1`, `sharpe`, `t_stat`, `win`, `p_g_ge1`, `f5_median`, `hit`, `flow`,
`f5_others_median`, `g_others_median`, `followers_5_median`, `p_f5_others_ge1`), `wallet`
(`curve_sol`, `size_sol`, `size_median`, `curve_p90`, `creator_sold`, `route`, `route_share`) or
`creator` (`edge_by_position`, `win_by_position` for positions 1 to 6, `reach_sol`, `rug_rate`,
`dev_buy_sol`, `dev_buy_median`, `launch_route`, `launch_route_share`), `history` (the raw
all-time sums the merge uses, with the short checkpoint keys explained by `history_definition`;
`da` is the lifetime day counter), `updated_slot` and `live` (whether a live accumulator backed
the last round). The file header carries `registry_bar`, `dormant_hours`, the rule and
definition strings and a `counts` block (`wallets`, `creators`, `stable`, `active`, `idle`,
`dormant`, `follow_list`, `archive_index`, `archived`, `reactivated`). A file written before
`reactivations` and `history.da` existed loads with the defaults (the day counter floored by
the ring).

**Status**: `active` = last trigger within 24 h, `idle` = 24 h to `--registry-dormant-hours`
(168 h = 7 days by default; a bound below 24 h caps the active band too), `dormant` = older,
from `hours_since_seen`; a dormant entry keeps ageing after its accumulator is gone. The age is
the slot distance at 2.5 slots/s while the stream is live; before the first notification of a
run (a start, or an exit before the socket delivered anything) it is the wall clock against
`last_seen_utc`, and an entry without a chain time keeps its stored age, so a start or an early
exit never rewrites the files with every entry `active` at a zero age.

**Archive.** At every registry write round (every `--registry-interval`, and on shutdown) each
in-memory entry whose status is `dormant` is appended to `out/registry_archive.jsonl` as one
JSON line: the full entry plus `archived_utc` and `archived_slot` (its `reactivations` counter
is part of the entry). The file is append-only and never rewritten; a key that goes dormant
again after coming back is appended again, and readers take the last line of a key (the highest
`archived_slot`). The entry is then removed from memory and only a compact **index record** stays
(about 160 bytes with its key, under 200 with the hash-map overhead; a unit test pins the size):
`first_registered` (UTC and slot), `first_seen_slot`, `last_seen_slot` and the chain time of
the last trigger, the best class with its date and slot, `reactivations`, and the all-time sums
without the 30-day ring (`n_total`, `wins_total`, the sums of `T1` and its square, the
`G ≥ 1` / `f5_others ≥ 1` / `followers_5 ≥ 2` counts, the sum of `g_others`, and
`days_active_total`, a lifetime counter every accumulator keeps: it steps whenever a new UTC day
opens a bucket in the ring and is never trimmed with it). At start the archive is streamed line
by line (a corrupt or partial line is counted and skipped, never fatal), the index is built with
the last record of each key winning, and when a key is in both `registry.json` and the archive
the newer of the entry's `updated_slot` and the record's `archived_slot` wins (a crash between
the append and the rewrite leaves both, and the next start resolves it the same way); the start
logs `registry: N wallets, M creators loaded; archive: K records read, J indexed, C corrupt`.
When an archived wallet triggers again, its new accumulator starts from the index record's sums,
`days_active_total` and `first_seen` with an empty ring (`engine.reattached_from_archive` counts
these, `engine.reseeded` the re-attachments from in-memory entries), and while it is below the
bar the index record follows the accumulator's record at every report round; when it qualifies
again its new entry takes `first_registered` and the best class from the index, gets
`reactivations` = index value + 1, and the index record is dropped (it lives in `registry.json`
again until it goes dormant again). The startup merge also takes an index record's longer sums
over an older checkpoint's accumulator (`registry merged: ... N histories refreshed from the
archive index`). The archive file is the only registry file that grows without bound, by
appends only; `--fresh-registry` moves it aside together with `registry.json`.

**Continuity and merge.** At start the registry is loaded before the checkpoint and merged into
the accumulators once the checkpoint is in, with the eviction protection already in place: where
an entry holds more all-time outcomes than its accumulator (the checkpoint is older than the
registry) the entry's history replaces the accumulator's; where the accumulator has more (the
checkpoint is newer) it is kept; an `active` or `idle` entry without an accumulator (evicted, or
a `--fresh` start) seeds one that carries only the history, so the all-time record continues
while the 50-outcome ring, the listing rule's `n` and the recency-weighted columns start again.
Seeding never evicts anything (the map may sit a little over its cap until the next regular
insert). A `dormant` entry is not seeded: its history is re-attached the moment its wallet
triggers again, and the same re-attachment covers a registered wallet whose accumulator was
evicted at runtime (the engine looks every new accumulator up in the registry and in the archive
index; `engine.reseeded` and `engine.reattached_from_archive` count them). An entry never accepts
a history with fewer outcomes than the one it holds (logged once, counted). The start logs
`registry: N wallets, M creators loaded; archive: ...` and `registry merged: S accumulators
seeded from active or idle registry entries, R histories refreshed (checkpoint older), K kept
(checkpoint newer), D dormant entries left for re-attachment on their next trigger, A histories
refreshed from the archive index`. An older `registry.json` that still contains dormant entries
keeps them in memory until the first registry write round archives them. `--fresh` keeps the
registry; `--fresh-registry` moves it aside. `registry.json` / `registry.csv` are written
atomically every `--registry-interval` (1 h) and on shutdown, not at every report round.

**Eviction protection.** Accumulators whose entry is `active` or `idle` are skipped by the
least-recently-seen eviction of the capped maps. Only when every remaining entry is protected
does the eviction fall back to plain least-recently-seen order over all of them; that is logged
once per map and counted (`counts.protected_fallbacks`; `wallets_protected` /
`creators_protected` give the protected set sizes).

`out/follow_list.json` (and `follow_list.csv`) is **what the bot loads**: the in-memory registry
entries (active and idle; the archive is never consulted, so the list is bounded by construction)
grouped **stable first, then confirmed, then provisional**, each group ranked by `follow_score`
descending, excluding `dormant` entries and anything whose current class is `cold` or `bad`,
honouring `--confirmed-only` and `--min-followers`, and cut to the first `--follow-top` entries
(500 by default; `0` = all). It is rewritten at report rounds only when the registry changed
since the last write (an entry added, an entry's record changed by a new outcome or a class /
confidence / stability / motion change, a status transition, or an archive round; the log line
of the round says `follow_list: written` or `unchanged, skipped`), and always on shutdown.
Each entry carries `rank`, `address`, `role`,
`group`, `class`, `conf`, `stable`, `motion`, `follow_score`, `edge` (at the landing position),
`edge_pos1`, `sharpe_all`, `t_all`, `n_total`, `days_active`, `days_positive`,
`triggers_per_active_day`, `hours_since_seen`, `status`, `last_seen_utc` and a `bot_hints`
object that maps onto the target system's mechanism (`ANALYSIS_REPORT.md` sections 1, 4, 8: a
tracker that races for block position behind tracked creators' launches and tracked whales'
buys, with on-chain guards):

| role | `bot_hints` |
|---|---|
| wallet | `trigger`: `buy >= <size_median SOL> by <address> on a curve with <= <curve_p90> SOL real`; `guard`: `lamports(<address>) < its balance before the pending buy (the target's 0x1c guard)`; `land_at_position`: `1` (wallets are measured at position 1 only); `expected_g_sol_p50`: the median `g_others` (SOL of other-wallet inflow behind the trigger in its slot); `deadline_slots`: `1`; `size_hint_sol`: `min(size_median, 1.0)` (the edge was simulated with a 1 SOL copy: the impact cap) |
| creator | `trigger`: `create_v2 by <address> with dev buy about <dev_buy_median> SOL`; `guard`: `clock.slot <= create_slot + 1`; `land_at_position`: the largest `k` in 1..6 with `edge_by_position[k] >= 0.02` (`0` when no position pays); `expected_g_sol_p50`: the median `g_others`; `rug_rate`; `deadline_slots`: `1`; `size_hint_sol`: `1.0` |

How the bot should read it: read the **top** of `entries` (they are already ranked, and the
file holds only the first `--follow-top`; a bot that arms a few dozen entries needs only the
head of the file); skip `land_at_position == 0`; arm the `trigger`, verify the `guard` on chain,
land within `deadline_slots` at or before `land_at_position`, size the copy by `size_hint_sol`,
expect about `expected_g_sol_p50` SOL of flow behind you and sell at the end of the next slot
(the one-slot flip the `edge` measures). `follow_score` and `hours_since_seen` decide how much
of the list to arm; `group` says how much evidence stands behind each entry. The file also
carries the definitions (`ranking`, `filters`, `bot_hints_definition`,
`follow_score_definition`) and `counts`: `total`, `stable`, `confirmed`, `provisional` (the full
totals before the cap, so the bot knows how many were cut), `excluded_dormant`,
`excluded_negative_class`, `excluded_by_flags`, `written` (entries in the file) and `cut_by_top`.

**Registry growth.** Measured on the six-hour study dataset, the `listed` bar registers about
7,460 entries per day; at about 2 KB per entry (compact JSON with the 30-day ring written once:
about 1,700 bytes with a one-day ring, 2,300 with a full ring) a registry that never forgot
would reach about 450 MB after a month and, rewritten at every 15-minute report round, cost
about 43 GB of writes per day on a WSL2 virtual disk. The `confirmed` bar registers about 3,300
per day. Hence the three mechanisms above: the bar (`confirmed` by default), the write interval
(`registry.json` / `registry.csv` every hour instead of every report round, the follow list
only when something changed), and the archive (dormant entries leave memory and the JSON file
after `--registry-dormant-hours`). Steady state at the defaults: `registry.json` holds seven
days of registrations, about 23,000 entries and 45 MB under the `confirmed` bar (about 52,000
entries and 100 MB under `listed`), rewritten 24 times a day (about 1 GB of writes per day
instead of 43); `follow_list.json` is at most 500 entries, about 1 MB; the archive index costs
under 200 bytes per archived key in memory (about 100,000 keys = 20 MB after a month under
`confirmed`); `registry_archive.jsonl` grows by appends only, about 7 MB per day under
`confirmed` (15 MB under `listed`), and is the one file that keeps growing (it is never read
back except at start, line by line). `registry.json` is streamed entry by entry straight to the
temp file in the order the round fixed, 500 entries per short engine lock, never built as one
buffer or cloned as a whole; the archive round works the same way (500 entries per lock,
appended and flushed before they leave the map). `--fresh-registry` moves both files aside.

## Outputs

Terminal: a banner, a status line every 30 s (uptime, slot and its age in seconds since the last
data frame, notifications per second and per slot, MB streamed, credits so far / per hour / hours
left, mints, wallets and creators tracked, hot and good counts, registry size with the follow-list,
stable and archived counts, reconnects, dropped frames, stream gaps and voided triggers, decode failures,
engine backlog, last error), three tables every 5 minutes (the top-20 wallets, the top-10
creators, and `FOLLOW LIST (registry)`: the top-10 of the follow list with address, role, class,
conf, `stb`, `mot`, score, edge at the landing position, `pos`, hours since seen, active days,
triggers per active day, expected `G`, size hint and status), warnings on any 20 s silence.

Files in `out/` (rewritten atomically: a uniquely named temp file, flushed, then renamed into
place; every writer, the periodic ones and the final reports on shutdown, holds one output lock,
so the final files always come after a write that was still in flight and a periodic write can
never rename an older file over them; temp files left by a killed process are removed at start):

| file | content |
|---|---|
| `wallets_latest.json` | ranked listed wallets with every statistic, top candidates, counts, definitions |
| `creators_latest.json` | same for creators, with `edge_by_position` and `win_by_position` (positions 1 to 6) |
| `wallets_latest.csv`, `creators_latest.csv` | one line per listed entry for spreadsheets (every column below, the all-time ones included) |
| `registry.json`, `registry.csv` | the registry (see above): every entry seen within `--registry-dormant-hours`, sorted by `follow_score`; rewritten every `--registry-interval` (1 h) and on shutdown |
| `registry_archive.jsonl` | the append-only archive of the registry: one JSON line per entry that went dormant (the full entry plus `archived_utc`, `archived_slot`), appended at every registry write, never rewritten; the last line of an address wins |
| `follow_list.json`, `follow_list.csv` | the bot's ranked follow list with `bot_hints` (see above), the top `--follow-top` entries; rewritten at report rounds when the registry changed, and on shutdown |
| `registry.json.bak`, `registry_archive.jsonl.bak` | the previous registry and archive after a `--fresh-registry` start (timestamped when those names are taken) |
| `wallets_<utc>.json`, `creators_<utc>.json` | compact timestamped snapshots of the top `--snapshot-top` listed entries plus candidates and counts, one pair per report interval, the `--snapshot-keep` newest kept (about 150 KB per file at the defaults, so under 10 MB in total) |
| `state.json` | compact checkpoint of the accumulators (with their route histograms), the engine counters, the credit meter and the identities of the checkpoints merged in by `--import-checkpoint` (`imports`), resumed automatically at the next start (an older format version is migrated); rewritten every `--checkpoint-interval` (10 minutes) and on shutdown; about 140 bytes per retained wallet outcome and 190 per creator outcome plus 150 per accumulator (measured on a live checkpoint), so tens of MB after a day and roughly 660 MB at the accumulator caps (3,000,000 wallet and 1,000,000 creator outcomes); the write goes through a temp file next to the old one, so allow twice that on disk |
| `state.json.bak` | the previous checkpoint after a `--fresh` start; a later `--fresh` writes `state.json.<utc>.bak` instead of overwriting it |

`logs/scorer.log.<YYYY-MM-DD>` (UTC date, a new file every day, the 14 newest kept): every
warning, reconnect, gap, table and report event (non-blocking appender; `RUST_LOG=debug` adds
decode failures by signature). The transport crates (`tungstenite`, `tokio-tungstenite`,
`rustls`) are never logged below `info` whatever `RUST_LOG` says: their handshake trace would
print the connection URL, key included. The banner and the exit message print the current file
name.

### Columns

Terminal headers first, then the JSON / CSV field names where they differ.

| column | meaning |
|---|---|
| `n` / `launches` | evaluated triggers (wallets) or launches (creators) |
| `mints` | distinct mints among the retained outcomes |
| `class` | `HOT` / `STRICT` / `COLD` / `-` for wallets, `GOOD` / `STRONG` / `BAD` / `-` for creators (below) |
| `conf` | `CONF` (JSON / CSV `confirmed`) or `prov` (`provisional`): the confidence rule, `n ≥ 5`, `t_stat ≥ 2`, `f5_others_median ≥ 1`, median `followers_5 ≥ 2` |
| `t`, `t_stat` | `sharpe × sqrt(n retained outcomes)` |
| `edge@1`, `edge_pos1` | recency-weighted mean `T1` at position 1, SOL of profit per 1 SOL of position |
| `std_pos1` (JSON, CSV) | recency-weighted standard deviation of `T1` at position 1 |
| `pos1..pos6` (creators), `edge_by_position`, `edge_pos1..6` | the same edge at each fill position: the decay tells you how early you must land |
| `sharpe` | `edge_pos1 / max(std_pos1, 0.02)`, the ranking key |
| `win`, `win@1`, `win_by_position`, `win_pos1..6` | share of outcomes with `T1 > 0` (per position for creators) |
| `P(G>=1)`, `p_g_ge1` | share of triggers with ≥ 1 SOL of net flow (buys minus sells, every trade after the trigger, the trigger wallet's own included) landing behind them in the same slot |
| `F5med`, `f5_median` | median net SOL on the same definition from the trigger through slot `s + 5` |
| `F5oth`, `f5_others_median` | median `F5` counting other wallets only (the trigger wallet's, or the creator's, own later trades left out) |
| `g_others_median` (wallets, JSON / CSV) | median `G` counting other wallets only |
| `fol`, `followers_5` | mean number of distinct other wallets that bought after the trigger through `s + 5` |
| `followers_5_median`, `p_followers_ge2` (JSON / CSV) | median of the same, and the share of triggers with at least 2 such followers |
| `followers_g` (creators) | mean distinct other wallets buying behind the dev buy in the create slot |
| `uniq_before` (wallets) | mean distinct other buyers already present in slot `s - 1` and in slot `s` before the trigger |
| `stb`, `stable` | the stability flag (section 8): confirmed, active and positive on at least two of the last 30 days, `t_all ≥ 2.5` |
| `mot`, `motion` | the motion flag: `g_others_median ≥ 0.5`, `followers_5_median ≥ 2`, `p_f5_others_ge1 ≥ 0.5` |
| `score`, `follow_score` | the follow score (formula in section 8 and in every JSON file) |
| `days`, `days_active` / `days_positive` (JSON, CSV) | days of the 30-day ring with an outcome / with at least two outcomes and a positive mean `T1` |
| `days_active_total` (JSON, CSV) | UTC days with an outcome over the whole life of the entry: a lifetime counter that steps whenever a new day opens a bucket in the ring, never trimmed with it (floored by the ring for records written before it existed) |
| `act/d`, `triggers_per_active_day` | ring outcomes per active day |
| `reactivations` (registry files) | how many times the entry came back from the archive after going dormant |
| `since(h)`, `hours_since_seen` | hours since the last trigger / launch, from the slot distance at 2.5 slots/s |
| `last_seen_utc` (JSON, CSV) | chain time of the last trigger / launch |
| `all_time` (JSON), `n_total`, `wins_total`, `win_all`, `mean_all`, `std_all`, `sharpe_all`, `t_all`, `p_g_ge1_all`, `p_f5_others_ge1_all`, `p_followers_ge2_all`, `g_others_mean_all`, `first_seen_slot` (CSV) | the all-time record of section 7; the JSON block also carries the 30-day ring `days` |
| `p_f5_others_ge1` (JSON, CSV) | recency-weighted share of outcomes with at least 1 SOL of other-wallet inflow through `s + 5` |
| `size_median`, `curve_p90` (wallets, JSON / CSV) | median trigger size and the 90th percentile of the curve depth: the bot's trigger description |
| `dev_buy_median`, `land_at_position` (creators, JSON / CSV) | median dev buy; the latest position whose edge is still ≥ 0.02 |
| `route`, `route_share`, `routes` | where the wallet executes: the dominant route label of its triggers (`direct` = a top-level pump.fun instruction, else `axiom` / `padre` / `dflow` / `pump-mobile` / `jupiter` / `mayhem` / `target-router` / `gmgn` / `photon` / `okx`, another program's first 8 characters, or `unknown`), its share (`axiom 80%` in the tables), and the JSON histogram `{label: count}` (one bucket for all other programs, labelled by the most frequent of them) |
| `launch_route`, `launch_route_share`, `launch_routes` (creators) | the same for the launch transactions (table column `route`) |
| `hit`, `hit_px5_1_10` | share with end-of-slot price at `s + 5` ≥ 1.10 × trigger price |
| `flow` | mean profit of the `flow` exit policy |
| `curve`, `size`, `curve_sol`, `size_sol` | mean real SOL in the curve before the trigger, mean trigger size (wallets) |
| `csold`, `creator_sold` (wallets) | share of triggers where the creator sold within the horizon |
| `dead` (wallets, JSON / CSV) | share of triggers with no trade at all within 10 slots |
| `reach`, `rug`, `dev`, `reach_sol`, `rug_rate`, `dev_buy_sol` | real SOL at `s + 10`, rug rate, mean dev buy (creators) |
| `creator_sold_sol` (creators) | mean SOL the creator sold within the horizon after the dev buy |
| `slots_since_seen` / `slots_since_launch` (JSON, CSV) | slots between the last trigger / launch and the report slot |
| `last_seen` / `last_launch` (JSON), `last_seen_slot` / `last_launch_slot` (CSV) | slot of the last trigger / launch |
| `listed` (JSON) | whether the entry meets the listing rule (`true` in `listed`, `false` in `candidates`) |

The JSON files also carry `generated_at`, `slot`, the ranking / position / confidence / route /
unit definitions and a `counts` block: `mints_tracked`, `pending_triggers` (windows still open),
`wallets_tracked`, `creators_tracked`, `wallets_listed`, `creators_listed`, `wallets_confirmed`,
`creators_confirmed`, `wallets_hidden_provisional`, `creators_hidden_provisional` (listed but
left out by `--confirmed-only`), `wallets_stable`, `creators_stable`, `hot`, `strict`, `cold`,
`good`, `strong`, `bad`, `wallets_evicted`, `creators_evicted`, `registry_wallets`,
`registry_creators`, `registry_stable`, `registry_active`, `registry_idle`, `registry_dormant`,
`registry_archive_index` (archive index records in memory), `registry_archived` and
`registry_reactivated` (this run), `follow_list`, `wallets_protected`, `creators_protected`,
`protected_fallbacks` and `engine`, the engine counters since the first start of
the analysis (they are carried by the checkpoint): `trades`, `creates`, `completes`, `skipped_mayhem`,
`skipped_quote` (non-SOL curves), `skipped_completed` (trades after graduation or on skipped
curves), `out_of_order`, `missing_txi` (notifications without `transactionIndex`),
`triggers_wallet`, `triggers_dev`, `evaluated_wallet`, `evaluated_dev`, `lost` (the mint or trade
was gone when the window closed), `voided` (window overlapped a stream gap), `gaps`,
`sim_impossible` (no tokens left to buy), `mints_pruned`, `reseeded` (new accumulators that
inherited a registry entry's all-time history) and `reattached_from_archive` (new accumulators
that inherited an archive index record's sums).

## Engineering notes

* Tasks: socket (read loop, ping timer, byte meter, backoff, gap markers), engine (bounded
  channel, drop and count on overflow), reporter (timers), watchdog (status, silence, budget). All
  are supervised: a task that panics or exits is logged and restarted; the process exits only on a
  termination signal, the credit budget, or a configuration error.
* Memory: per-mint logs are pruned (40 slots of trades; mint dropped 300 slots after its last trade
  or on graduation); wallet and creator maps are capped with least-recently-seen eviction by entry
  count (`--max-wallets`, `--max-creators`) and by retained outcomes (3,000,000 wallet outcomes of
  64 B and 1,000,000 creator outcomes of 88 B, 280 MB of rows at the caps; with the 88 B route
  histogram, the 88 B all-time history and the hash-map overhead per entry the accumulators take
  about 385 MB on the worst day, plus 20 B per active day in each 30-day ring: at most 600 B per
  entry, 625 MB in total if every entry were active on all 30 days, which the recency eviction
  makes implausible; unit tests pin every struct size); the registry keeps about 1 KB per
  in-memory entry (entries seen within `--registry-dormant-hours`) and under 200 bytes per
  archived key in its index, so it is bounded by the registration rate times the dormant
  bound rather than by the life of the analysis; outcome vectors are sized to exactly 50; the
  checkpoint is streamed from the live maps into a buffered temp file, never cloned or built as
  one string, taking the engine lock for 500 accumulators at a time (a few milliseconds) so the
  engine task is never stalled for the seconds a 660 MB checkpoint takes to serialise (each
  outcome is a 140 to 190 byte JSON row); outcomes are stored as positional JSON rows
  (checkpoint version 4: version 3 added the follower and route fields, version 4 the all-time
  history block `h` and the creator row's 15th element `g_others`; a version-3 file is migrated
  at load, its histories derived from the retained outcomes, so it never resumes with empty
  histories that would undercount every all-time figure for the life of each entry; anything
  older is refused with a message naming `--fresh`); the checkpoint is parsed through a
  buffered reader rather than loaded whole, and `--import-checkpoint` peeks the identity from
  the header first so a file already merged is skipped without parsing it. The registry files are streamed
  the same way (see [Registry and follow list](#registry-and-follow-list)). Route histograms are a fixed array of 12
  counters plus one id and two counters for the "other" bucket, never a map, so they cost 88
  bytes per entry.
* Disk: the report files are rewritten in place; the timestamped snapshots are bounded by
  `--snapshot-keep` × `--snapshot-top`; the checkpoint and the registry are the large files and
  are written at their own, longer intervals (`--checkpoint-interval`, `--registry-interval`);
  the follow list is rewritten only when the registry changed; the archive is appended, never
  rewritten (see [Registry growth](#registry-and-follow-list)).
* No `unwrap` / `expect` on network data; decode failures are counted and logged at debug level.
* Tests: `cargo test --jobs 2` decodes the three fixtures under `tests/fixtures/` (fetched with
  `getTransaction`, expected values produced by `recovered/session2/scripts/decode.py` in
  `expected.json`; their routes are `direct`, `axiom` and `dflow`, plus a truncated-log case),
  replays a synthetic scenario whose reference numbers come from the Python functions of
  `replay_signals.py` (followers, `f5_others` and `uniq_before` included, with a trigger wallet
  that buys again behind itself), checks the confidence rule, exercises auto-resume, `--fresh`
  and the refusal of an older checkpoint, and covers the all-time history (aggregates and the
  daily ring rolling over at UTC midnight), the stable and motion rules, the follow-score
  formula, the registry (add / update / demotion / ageing, the streamed file round trip and
  atomic write, the startup merge with a checkpoint older and newer than the registry, `--fresh`
  keeping it and `--fresh-registry` moving both files aside without overwriting an earlier
  backup, a merge into a book at its cap evicting nothing and skipping dormant entries, the
  refusal of a shorter history and the re-attachment of an entry's history to a new
  accumulator, wall-clock ageing before the stream is live, the `confirmed` bar against the
  `listed` bar, a dormant entry archived as one JSON line with `archived_utc` / `archived_slot`
  and moved to the index, the archive load with duplicate records (last by `archived_slot`
  wins), corrupt lines and the precedence against `registry.json`, the re-attachment from the
  index seeding the sums, `days_active_total` and `first_seen` and the reactivation count on
  re-qualification, the index record size, the `--follow-top` cap and the dirty-flag skip of
  the follow list, the registry round being due on its own interval only, and
  `days_active_total` stepping across a UTC day boundary), eviction protection with its
  plain-LRU fallback, the follow-list grouping and filters, and the `bot_hints` values
  including `land_at_position` for a creator whose edge drops below 0.02 at position 3.
