# Fix batch 5 — the stale-nonce lane probe, `hft-bot probe-lanes` (2026-10-04)

Prompt: `fixes/batch5_prompt.md`. The reviewer's draft: `E_relays/patches/relay_probe.rs`, `probe_cli.rs`,
`probe_wiring.diff` (not compiled), with `E_relays/notes.md` and `vendor_pages.md`. Batches 1, 2, 3a, 3b and 4 had landed
(`fixes/batch1_book.md`, `batch2_money.md`, `batch3a_streams.md`, `batch3b_padre_outcome.md`, `batch4_send_ops.md`);
their code was read and kept. Every compile: `nice -n 10 cargo … --jobs 2`, one at a time, on the laptop (no box
reachable). The probe was NOT run against the network: no Helius, RPC or relay call, no key, no `.env` opened; every
test is offline (a loopback HTTP server, an injected chain reader, pure functions). Nothing committed.

## Progress

- started: read the prompt, the five batch logs, the draft (module, driver, wiring), E's notes and vendor pages, and
  the code the probe reuses (`relay/mod.rs`, `http.rs`, `quic.rs`, `wire.rs`, `warm.rs`, `relay/tests.rs`; `burst.rs`,
  `burst_tests.rs`; `templates/mod.rs`, `templates/buy.rs`; `landing.rs`; `runtime/build.rs` — how a live BUY is built;
  `config.rs` — the CLI, the keys, `live_rules`, `redact`; `main.rs` — the dispatch, `lock_out_dir`, `check-config`;
  `tools.rs`; `streams/rpc.rs`; `metrics.rs` — the socket and the brake files; `cores.rs`; `program/src/guard.rs`),
  the shipped live config (`bot/config.live_tiers.json`: 33 relays, 35 lanes) and its engine's burst table (35 paths).
- design notes before the code (where the draft is changed, and why — the full list is under "The draft, changed"):
  - the copy's deadline: the draft set `bot_slot = deadline_slot = slot − 1,000`, which the BUY builder refuses
    (`check_deadline`: the deadline must lie AFTER the bot's slot) — every copy would have been refused. The builder is
    not changed: the probe names the slot before the deadline as the bot's.
  - "the bot is not running" is checked on the run's own lock first (`<out_dir>/.hft-bot.lock`, the `flock` a run
    holds): a connect to the metrics socket of a RUNNING bot replaces its client (`SocketWriter::poll_accept`), i.e. the
    draft's check would have thrown the console off the bot it was looking for. The probe holds the lock for its round,
    so no bot starts under it either; the socket is tried only once the lock is ours.
  - the chain reads sit behind a trait (`ChainReads`): the Helius RPC in a run, an injected reader in the tests; the
    lanes are an input of the round, so the tests run it against a loopback server; `wire::lanes_from_config` got a
    twin that takes the relay keys from a function instead of the environment (no test reads `.env` or races another
    test's `set_var`).
  - the round is `relay::probe::run` in the library (testable); `tools.rs` holds only what touches the machine.
- written: `bot/src/relay/probe.rs` (the construction, checks 3–5, the plan, the lane round, pacing, the verdicts),
  `bot/src/relay/probe/run.rs` (the reads, the run lock, `run`, the files), `bot/src/relay/probe_tests.rs`; the wiring
  (`config.rs` `Cmd::ProbeLanes` + two file-name constants, `main.rs`, `tools.rs` `probe_lanes`), `HttpLane::send_with_body`
  and `QuicLane::send_with_body` (the live `send` of each is unchanged in what it does), `wire::lanes_from_config_with`.
- first compile of the tests: no error, no warning; first run of the probe's tests: 21 passed
  (`bot/logs/batch5_probe_first_20261004.log`); with the CLI test and the command's own test: 26 passed.
- the tests were made to fail on purpose (new code has no "before"): twelve rules broken one by one in the source,
  each caught by a named test, the sources restored after each run (`bot/logs/batch5_probe_mutations*_20261004.log`) —
  the table is under "The tests bite".
- clippy on the live build: one `type_complexity` in the test file (a type alias); clean after it.
- offline hand checks of the REAL binary against a loopback stand-in (below, "Hand checks"): the full 35-lane config,
  dry and sending. They found one bug the unit tests had not: after a QUIC connect fails the lane's reconnect gate
  doubles (1 s, 2 s, 4 s …) and the probe waited a fixed 1.2 s, so the third copy of a dead node1 lane failed on the
  gate ("reconnect backoff, 799 ms left") instead of on the relay. Fixed: the probe reads the lane's own gate
  (`QuicLane::gate_left`) and waits it out; the QUIC test now sends three copies and asserts no row names the gate.
  Also from the hand check: plainer words in the plan and the row lines ("the lane's first copy" / "a later copy";
  no "on the open connection" for a copy that never connected).
- after the hand checks, one more rule in the rows: a relay that simulates the copy on a FRESH blockhash of its own
  gets past the nonce check and stops at the probe's second or third layer — our guard's custom error 211 (`0xd3`) or
  pump's 6042 (`0x179a`). That is the same proof as a blockhash refusal and is classed `refused_after_parse` too (the
  code as a whole word within a few words of `custom`; any other custom error stays `failed`).
- the final runs on the final tree, the build log entry, this log.

## What was built

**The command.** `hft-bot --config <live config> probe-lanes --mint <a live pump mint> [--nonce-account A]
[--lanes a,b] [--envelopes legacy,v1] [--out bot/out_probe_lanes] [--yes]`. Without `--yes`: the chain reads, every
safety check, the plan — nothing sent. Exit 0 every lane accepted or refused after parse (dry run: every check
passed); 1 a lane failed; 2 a bad flag or file; 3 a safety check refused, nothing sent; 4 the nonce alarm.

**The round** (`relay/probe/run.rs:451` `run`; lines as of the end of the batch):
1. *Check 1* — a live config that passes `live_rules`, an engine that allows a live buy, the hot key (`run.rs:242`
   `prepare`; `tools.rs:501` `probe_lanes` first refuses everything a live start refuses: `validate`, the relay rule,
   the burst plan resolved live, `send_minimums_at_start`, the hot key file, the Helius key, a relay key missing).
2. *Check 2* — `run.rs:184` `hold_out_dir`: the run's own `flock` on `<paths.out_dir>/.hft-bot.lock`
   (`config::OUT_DIR_LOCK_FILE`, the constant `main.rs` `lock_out_dir` now reads too) taken and HELD for the round, then
   the metrics socket must refuse. A KILL / HALT file is printed with its reason and does not stop the probe.
3. The plan — `probe.rs:367` `plan_jobs`: one job per lane of `lanes_for_probe` (`run.rs:166`: `wire::lanes_from_config`
   on a legacy view of the config, so the v1 gate cannot stop the probe that fills it). A lane's targets are what a
   live copy on it carries: every burst path that resolves to it (`burst_targets` with no leader and with each region
   as the leader — the seven regional Sender lanes each get the leader path and their fixed path), else the engine's
   SELL tip and rung on a lane only sells use (`jito_fra`), else the BUY's (no burst), else no tip and no priority (a
   service lane outside the burst).
4. *Check 3* — the nonce account: in the pool (refused before any read otherwise), read at processed, confirmed and
   finalized; each read must be owned by the System program, an initialised current-version nonce, authority = the hot
   key; the three values must agree (`probe.rs:254` `nonce_value_of`, `:271` `check_nonce`).
5. The chain: `getLatestBlockhash`, `getSlot`, pump `Global`, the mint (its owner is the token program), the bonding
   curve (pump's, open, not mayhem, SOL-quoted), the rent sysvar — nine reads through `ChainReads` (`run.rs:44`;
   `RpcReads` `:56` is the Helius RPC: three read methods, every error redacted).
6. *Check 4* — one value per copy, `probe.rs:235` `probe_value = sha256("hft-bot/stale-nonce-probe/v1" ‖ account ‖
   current ‖ stamp ‖ k)`, none equal to the account's value at any commitment or to the latest blockhash (`:288`).
7. *Check 5* — every copy built (`probe.rs:423` `build_probe_copy`: the same `BuyParams` → `BuyCopyBuilder::new` at the
   engine's rung → `build` with the target's own fees as `runtime/build.rs`) and then RE-READ from `built.wire`
   (`:473` `check_probe_copy`): the envelope asked for, `recent_blockhash` = its probe value, ix0 =
   `AdvanceNonceAccount [nonce, SysvarRecentBlockhashes, hot]`, one signer (the hot key) and a signature that verifies,
   the guard's deadline ≥ 1,000 slots behind the chain and ahead of the buy, the buy = 0.001 SOL for `u64::MAX` tokens,
   the tip = the target's account and amount as the last instruction (none on a tipless lane), the priority = the
   target's over the engine's CU limit (legacy: the two ComputeBudget instructions; v1: the message config, with a
   loaded-data limit).
8. Without `--yes` it stops here (exit 0). With it: the rows file is opened first, then lane by lane
   (`probe.rs:741` `probe_lane`): ONE lane object per lane — `HttpLane::new` / `QuicLane::new` on the lane's own
   `LaneCfg`, the objects a `LiveSender` worker runs — and its copies one after the other (legacy 0, 1, v1 0, 1) through
   `send_with_body`. One copy at a time over the whole round; after each, nothing is sent for the lane's quiet time
   (`:702` `gap_for`: 1.1 s for a 1-a-second relay or a per-minute budget, 1.5 / tps otherwise, 0.1 s with no limit);
   before a QUIC copy the lane's reconnect gate is waited out.
9. *Check 6* — `run.rs:423` `after_read`: after `settle` (3 s) the nonce account is read at processed and confirmed;
   another value, a missing account, or three failed tries → exit 4, loud, with the command to look at the account.
10. The files (`--out`): `probe_<stamp>.jsonl` (one row per copy, appended lane by lane), `summary_<stamp>.json`,
    `accepts_v1.suggested.json` (`probe.rs:836` `accepts_v1_verdicts`; not written after an alarm). Every printed line and
    every row passes `scrub` (`:639`; the outcome is `classify`, `:623`): each lane key, the Helius key and every `api-key=` value → `<redacted>`.

**A row**: `stamp, lane, relay, protocol, wire, path, fees_of, envelope, attempt, cold, sig, tip_account, tip_lamports,
priority_fee_lamports, bytes_len, outcome (accepted | refused_after_parse | failed), status, body (≤ 400 chars), error,
rtt_us, total_us, reconnected (QUIC), retries, unix_ns`.

**Wiring.** `config.rs:194` `Cmd::ProbeLanes` (in every build; its doc comment is the `--help` text); `main.rs:117`
(live: `tools::probe_lanes`; without `live`: "REFUSED … built without --features live", exit 3); `tools.rs:482-589`.
In the existing lane code, three additions and no change of behaviour: `http.rs:117` `HttpLane::send_with_body` (the
old `send` body, returning the reply text beside the `Attempt`; `send` is `send_with_body(..).0`), `quic.rs:338`
`QuicLane::send_with_body` and `:230` `gate_left`, `wire.rs:83` `lanes_from_config_with` (the key lookup as a
parameter; `lanes_from_config` passes `load_named_key`). `relay/mod.rs`: `pub mod probe`.

## The draft, changed — and why

| # | the draft | what is built | why |
|---|---|---|---|
| 1 | `bot_slot = deadline_slot = slot − 1,000` | `deadline = slot − 1,000`, `bot_slot = deadline − 1` | the BUY builder's `check_deadline` refuses a deadline that is not after the bot's slot (`DeadlineNotAhead`): every copy of the draft would have been refused. The builder is not touched |
| 2 | "bot not running" = a connect to `hft-bot.sock` | the run's `flock` first, held for the round; the socket only when the lock is ours | `SocketWriter::poll_accept` hands the socket to the newest client: the draft's check would have taken the console's place on a RUNNING bot. The lock asks nothing of the bot and also keeps one from starting mid-round |
| 3 | `min_tokens_out = 1` | `u64::MAX` | a third layer at no cost: if a copy ever executed past the guard, pump itself refuses the fill. Same byte length |
| 4 | the nonce is judged on its data alone; `current = reads[0]` | the owner must be the System program; the three commitments must agree (`NonceInMotion`) | nonce-shaped bytes under another program are not a nonce; a value that differs between processed and finalized was advanced seconds ago — something is using the account, and the after-read would be ambiguous |
| 5 | check 5: `recent_blockhash`, ix0's program and first account, on the builder's `tx` | the wire bytes are deserialised and checked: + the authority and the sysvar of ix0, the signature, the guard's deadline and its place before the buy, the buy's amounts, the tip, the priority, the envelope | the second and third layers were never verified on a built copy; and the check is on what a relay receives |
| 6 | exit 4 returned BEFORE the files were written; a failed after-read was `?` → exit 2 | the rows are appended as the round goes; exit 4 keeps them; three tries of the after-read, unknown = exit 4 | the rows are the evidence exactly when the alarm rings; "could not read" is not "did not move" |
| 7 | `names_the_lifetime`: `expired` among the words, any status | `blockhash` / `nonce` only; never on 401 / 403 / 404 / 405 / 429; plus the probe's own 211 / 6042 as a custom error | "your key has expired" on a 401 would have been a passed lane |
| 8 | `accepts_v1` true when the rows PRESENT are ok | true only when every lane of the relay (of the whole config) sent both copies in both envelopes | the key is per relay: a `--lanes jito_fra` round would have cleared `jito_fra/bundle` |
| 9 | `--lanes` filter by `contains`; an unknown name → zero lanes → exit 0 | an unknown name is exit 2 with the config's lane names; zero lanes is a refusal | a typo would have "passed" |
| 10 | one sleep of the lane's gap after each lane-envelope | one copy at a time, a quiet time after EVERY copy; the QUIC gate waited out | the same protection, stated per copy; the gate (1 s, 2 s, 4 s …) made a dead node1 lane's later copies fail on the gate, not on the relay (found by the hand check) |
| 11 | two lane objects per lane (one per envelope) | one per lane | fewer handshakes and logins; one cold copy per lane, three on the open connection |
| 12 | redaction of the lane's own key | every lane key + the Helius key, on every row AND every printed line; RPC errors through `without_url()` | a relay that echoes a URL or a header; reqwest's errors name the URL (which carries the key) |
| 13 | `rtt_us` only | + `total_us` | on QUIC the connect and login are before the wire stamp: the cold cost was invisible |
| 14 | the RPC reader inside the CLI function | `ChainReads` trait, `RpcReads` in the library | the refusals and the alarm are driven by an injected reader in the tests; the real reader is tested against a loopback server |
| 15 | targets: the first path found per lane | every path of the lane, the copies rotating over them | the leader path and each regional fixed path are both built, checked and sent |
| 16 | a service lane outside the burst: tipless at the BUY rung | tipless, priority 0 | what a RECLAIM / SWEEP carries (DECISIONS 67(c)) |
| 17 | refusal of a config a live run would not start on: partly `Err` (exit 2) | exit 3 | "any failure: exit 3, nothing sent" |
| 18 | `accepts_v1.suggested_<stamp>.json` | `accepts_v1.suggested.json` (the stamp inside) + `summary_<stamp>.json` | the name the prompt and the docs use |

## The tests (all offline)

`bot/src/relay/probe_tests.rs` (21), `config::the_cli_carries_probe_lanes_with_its_flags_and_help`, and the command's
own `tools::probe_lanes_refuses_before_any_key_on_a_config_a_live_run_would_not_start_on` (live build). The chain is an
injected `FakeChain`; the relays are a loopback HTTP server on 127.0.0.1 with a scripted answer per request; the keys
are test keys; the relay keys come from a table, not the environment.

| test | what it holds |
|---|---|
| `a_probe_value_is_never_current_and_differs_per_copy` | 2,000 values: distinct, never the current value, never its durable-nonce hash, never the un-prefixed hash; other stamp / account / value → other values; check 4 refuses a value equal to a read at any commitment or to the latest blockhash |
| `the_nonce_account_is_judged_at_every_commitment` | not in the pool; absent at one commitment; another owner; uninitialised; too short; another authority; in motion |
| `every_probe_copy_of_every_burst_path_of_l1_passes_the_copy_checks` | the shipped live config on engine L1: 35 lanes, each of the 35 paths on a lane with the table's tip and priority, the leader path on all seven regional Sender lanes on another tip account, `jito_fra` with the sell's fees; 84 copies (42 lane-paths × 2 envelopes) built and checked — probe value, ix0, nonce lifetime, deadline 1,000 slots back, 1,097 / 1,071 B, distinct signatures |
| `without_the_burst_the_engine_relays_carry_the_buy_and_the_service_lane_nothing` | the plan without the burst; an empty tip list is refused by name |
| `a_copy_that_is_not_a_probe_copy_is_refused` | another value, another nonce account, a deadline that is not in the past, another tip amount / account / tipless, another priority or CU limit, the wrong envelope, another signer, a flipped byte, a cut wire; the builder's own refusals (a low slot, a completed curve, v1 without the limit) |
| `a_probe_copy_differs_from_a_live_copy_only_where_stated` | against a BUY built as `runtime/build.rs` builds one: the same length, map, header, key count, per-instruction account and data lengths; the data differs in the guard, the seed and the buy's amounts only; a probe seed is never hex |
| `a_reply_is_accepted_refused_after_parse_or_failed` | the classification table, the excluded statuses, the probe's own 211 / 6042 |
| `a_row_never_carries_a_key`, `a_key_in_the_url_never_reaches_a_row` | a key by value, in a URL (`api-key=`, Nozomi's `?c=`), echoed by a relay, inside a transport error |
| `the_quiet_time_keeps_every_relay_inside_its_limit` | the gaps; on the shipped config no lane's rate reaches its declared limit |
| `the_v1_suggestion_needs_every_lane_of_the_relay_in_both_envelopes` | true / a v1 copy failed / v1 not sent / legacy fails too / a `--lanes` subset |
| `a_lane_round_records_what_the_relay_said_and_redacts_the_key` | one bloXroute lane, four scripted answers: the accept's body, the `Blockhash not found` body, a 401 that echoes the Authorization header (`<redacted>` in the row), a 400; the bytes received = the built copy; one connection for four copies |
| `two_copies_on_a_rate_limited_lane_are_paced` | two Jito bundle copies ≥ 1.1 s apart; the next lane waits Jito's quiet time out; Sender's own is 50 ms; the two Sender copies are the leader path and the fixed path |
| `a_quic_lane_that_cannot_connect_fails_every_copy_by_name` | three copies, none fails on the reconnect gate (≥ 3 s) |
| `a_dry_run_checks_everything_and_sends_nothing` | exit 0, 12 copies built, nine reads, no connection to a relay, no file, a KILL file reported and not obeyed, no key in any line |
| `a_round_sends_only_probe_copies_and_writes_its_rows` | every transaction the relays received is on one of the round's probe values (never the current one), ix0 advances, the deadline is in the past; the three files; 11 reads; a `--lanes` + v1-only round clears nothing |
| `a_failed_lane_ends_the_round_1_and_a_parse_refusal_does_not` | exit 1 with all rows written; only parse refusals → exit 0 |
| `every_refusal_is_exit_3_with_nothing_sent` | a value equal to a read (the latest blockhash); the account missing (everywhere / at finalized); another authority; another owner; in motion; not in the pool (no read made); a failed read; a completed curve / no curve / a mint that is no token; a shadow config; an empty pool; engine keys missing; v1 alone without the engine key — each: exit 3, no connection to a relay, no row, no file |
| `a_running_bot_refuses_the_probe_and_an_unknown_lane_is_a_usage_error` | the run lock held (dry and `--yes`: refused before any read); the socket answering; a stale socket file is fine; an unknown lane is exit 2 |
| `a_nonce_that_moved_during_the_round_is_exit_4` | moved / gone / unreadable three times → exit 4 with the rows and the summary written and no suggestion; one failed read then a good one → no alarm |
| `the_rpc_reader_reads_parses_and_never_leaks_the_key` | `RpcReads` against a loopback JSON-RPC server: the three methods and their parameters, an absent account, an RPC error that echoes the URL, a dead endpoint — no error text carries the key |

**The tests bite.** The code is new, so there was no "before" to fail on; instead twelve rules were broken in the
source, one batch at a time, the tests run, and the sources restored (`bot/logs/batch5_probe_mutations*_20261004.log`):

| rule broken | tests that failed |
|---|---|
| check 4 never refuses | `a_probe_value_…`, `every_refusal_…` |
| `scrub` does nothing | `a_row_never_carries_a_key`, `a_lane_round_…`, `a_key_in_the_url_…` |
| the pacer never waits | `two_copies_on_a_rate_limited_lane_are_paced`, the QUIC test |
| check 6 always passes | `a_nonce_that_moved_…` |
| the run lock is never refused | `a_running_bot_refuses_…` |
| check 5 without the deadline | `a_copy_that_is_not_a_probe_copy_is_refused` |
| check 3 without the owner | `the_nonce_account_is_judged_…` (and the refusal round) |
| the verdict ignores a lane without rows | `the_v1_suggestion_…`, `a_round_sends_…` |
| any status may be a parse refusal | `a_reply_is_…` |
| the builder sets a LIVE deadline (ahead) | check 5 refuses every copy: ten tests fail, nothing is sent in any of them |
| the probe value without its domain prefix | `a_probe_value_…` |
| the dry run sends | `a_dry_run_…`, `a_running_bot_…` |

## Hand checks (the real binary, offline; `bot/logs/batch5_probe_handchecks_20261004.log`)

`bot/target/debug/hft-bot` (features `laserstream,live`) against a LOOPBACK stand-in only: a scratch copy of
`bot/config.live_tiers.json` whose every endpoint was rewritten to 127.0.0.1 and asserted so (the stand-in — a small
local HTTP server — answered the three RPC reads and every HTTP relay; the five QUIC lanes pointed at a closed loopback
port), a throw-away hot key generated for the check and deleted after it, two made-up nonce accounts, dummy relay keys
in the environment (so no `.env` was opened). No network, no real key, no relay.

- `hft-bot --help` lists `probe-lanes`; `hft-bot probe-lanes --help` is the usage text with the exit codes.
- the shipped `config.live_tiers.json` as it is in the tree (empty pool): `probe-lanes REFUSED, nothing sent: … live
  mode needs keys.hot_keypair_path and 2..=8 keys.nonce_pool entries`, exit 3 — before any key is read. The shadow
  twin: refused, exit 3. A mint that is no address: `FATAL`, exit 2. The DEFAULT build: `REFUSED … built without
  --features live`, exit 3.
- dry run, all lanes: checks 1–5 ok, **35 lanes × 2 envelopes × 2 = 140 copies** built and checked (1,097 B legacy,
  1,071 B v1; the plain path 1,048 / 1,021), "about 72 s", exit 0; the stand-in saw **9 reads and 0 relay posts**.
- `--yes`, all lanes, 169 s: **120 posts** reached the stand-in (the 30 HTTP lanes × 4), **0 of them carrying the
  account's current nonce value**, all 120 naming the nonce account, 60 of them v1; the bloXroute posts carried the
  Authorization header, the Nozomi and Sender posts their key in the URL; **the smallest gap between any two Jito
  posts was 1.102 s, between any two bloXroute posts 1.103 s**. Rows: 84 accepted, 32 refused after parse (the
  stand-in's bundle endpoints answered `Blockhash not found`), 24 failed (`bloxroute_global`, which the stand-in
  refused as its page says it would, and the five node1 lanes: no QUIC server) → exit 1; check 6 ok; the three files;
  27 relays suggested `accepts_v1: true`, six named `false` with the lane and the reason. **No file and no line
  carried any of the five dummy keys.**
- that round showed the QUIC gate bug (above): `node1_fra v1 #0 … reconnect backoff, 799 ms left`. After the fix:
  the four node1 copies each say `node1: handshake timeout`.
- a passing subset with a `KILL` in the config's out_dir: the brake is reported, exit 0. A held run lock
  (`flock -n …/.hft-bot.lock sleep`): `REFUSED … a bot is running … it holds …/.hft-bot.lock`, 0 reads, exit 3. A nonce
  account outside the pool: exit 3 with 0 reads. An unknown lane: exit 2 with the lane names. The stand-in changing the
  nonce after the third read: `ALARM … it MOVED …`, rows and summary written, no suggestion, exit 4.

## Not changed / left open

- **The probe has never met a relay.** Every relay's answer to a stale-nonce copy — and to a v1 one — is [pending: the
  box]; the runbook section's per-relay table is the vendors' pages, not a measurement. node1's accepted-reply body
  (`QuicLane::send_with_body`) is the one path no offline test reaches (there is no local QUIC server).
- **It cannot see a silent drop**: node1's 0.002 SOL tip floor against our 1.1M (RELAY_FACTS), a Nozomi tip under its
  minimum, a relay that takes the bytes and forwards nothing. And an accept from a relay that answers before it
  parses (Nozomi's API v2) says little about v1.
- **Sells are probed as lanes, not as templates.** The copy is always a nonce BUY. A SELL-template probe is possible
  the same way (a made-up blockhash is as unlandable as a made-up nonce value, and needs no nonce account) and is not
  built; a lane that carries buys and sells is probed with the buy's fees.
- **Another bot on the same hot key under another out_dir** (the run lock is per folder) is not seen before the round;
  the three-commitment rule and the after-read (exit 4) are what catch it.
- `accepts_v1` is still a key per relay (E-07); the suggestion is strict about it, the gate in `wire.rs` is unchanged.
- The live `HttpLane` (and so the probe) lets reqwest honour proxy variables of the environment, as before; the box
  sets none.
- A relay may keep re-sending an accepted probe copy for a while; it can never become valid.
- No replay check was run: nothing the pipeline executes was touched (`relay/` is the live sender, which no replay
  links; `config.rs` gained a subcommand and two constants; `main.rs` one match arm and two literals replaced by those
  constants with the same values).
- Docs for the lead (none edited here but the two logs and the runbook section file): `deploy/VPS_RUNBOOK.md` section C
  ← `fixes/probe_runbook_section.md`; `docs/TUI_SPEC.md` check 8 ("to be built") — built, and its exit codes;
  `docs/HOW_IT_WORKS.md` / `docs/PROJECT_MAP.md` (new files `src/relay/probe.rs`, `probe/run.rs`, `probe_tests.rs`;
  the probe line already matches the flags); `bot/SPEC.md` (the subcommand; `OUT_DIR_LOCK_FILE`); `docs/DECISIONS.md` —
  the routine decisions taken here: the exit codes; the run lock before the socket; `min_tokens_out = u64::MAX` as a
  third layer; the three commitments must agree; the narrow reading of "refused after parse"; the suggestion per relay
  needs every lane in both envelopes; one copy at a time with a quiet time per lane.

## After

- The final runs, one after another, on the final tree (`bot/logs/batch5_probe_*_20261004.log`):

| run | after batch 4 | after batch 5 |
|---|---|---|
| `cargo test --features laserstream,live --jobs 2` | 543 passed / 0 failed | **566 / 0** |
| `cargo test --features laserstream --jobs 2` | 519 / 0 | **520 / 0** |
| `cargo test --jobs 2` | 509 / 0 | **510 / 0** |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean | **clean** |
| `cargo clippy --all-targets --jobs 2 -- -D warnings` | clean | **clean** |

  +23 with `live`: the 21 tests of `relay::probe`, the CLI test (`config`), the command's test (`tools`, the binary's
  own target). +1 without it: the CLI test (the subcommand exists in every build; `no_relay_strings` still passes on
  the default binary). No existing test was changed.
- Files: new `bot/src/relay/probe.rs` (874 lines), `bot/src/relay/probe/run.rs` (653), `bot/src/relay/probe_tests.rs`
  (1,417); changed `bot/src/relay/mod.rs` (`pub mod probe`), `relay/http.rs` (`send_with_body`), `relay/quic.rs`
  (`send_with_body`, `gate_left`), `relay/wire.rs` (`lanes_from_config_with`), `src/config.rs` (the subcommand, two
  file-name constants), `src/config_tests.rs` (one test), `src/main.rs` (the dispatch, the usage line, the two
  constants), `src/tools.rs` (`probe_lanes` + its test), `bot/BUILD_LOG.md`; `docs/review_2026-10-03/fixes/
  probe_runbook_section.md` (new), this log. No config, engine, template, landing, runtime, stream or detector file
  touched. No network, no keys, nothing committed.
- 2026-10-04 — batch 5 done.
