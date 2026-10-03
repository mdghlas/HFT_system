# HFT_system — the pump.fun copy-trading system

This directory holds the live system: the off-chain bot, the on-chain executor program, the monitor, and the wallet
scorer that feeds them. Everything learned before it — the reverse engineering of the target wallet, the five-day
recording, the study — lives under `research/` and is the evidence the design cites.

Every claim here is tagged: **[measured]** = computed from data in this tree, with the file named; **[design]** = a
decision, with its reason; **[pending]** = not yet known. Do not promote a [design] or [pending] item to fact. If a
number here disagrees with its source file, the source file wins and this file gets corrected.

This file holds the current state, the map and the rules only. The dated history is `docs/STATUS_LOG.md`. The full
previous version of this file is `docs/archive/CLAUDE_until_2026-09-27.md`: citations such as "CLAUDE.md §3.2" or
"CLAUDE.md:188" written before 2026-09-27 refer to that copy.

## 0. State and map (2026-10-03)

| path | what | state |
|---|---|---|
| `research/` | the research archive (reverse engineering, the study and its results) | read; never delete |
| `study_archive/` → `~/study_archive/` | the five-day recordings, verified, **read-only** | the only analysis input |
| `scorer/` → `~/pump_scorer` | the scorer (its own git repo, GitHub `mdghlas/pump_scorer`) | stopped since 2026-09-22 14:21Z; restart only when asked; the listing requirements of decision 92 built 2026-10-03, uncommitted, not yet running |
| `target_wallet/` → `~/target_wallet_live/` | the target wallet's transactions (46,985 decoded) | pollers stopped 2026-09-22 17:50 (STOP files present) |
| `program/` | the on-chain executor (pinocchio) | deployed `3yNH6Tcw…` at slot 449,216,440; upgrade authority = the user's cold key |
| `bot/` | the off-chain bot (Rust) | built and trialled live; step 3 of `docs/NEXT_SESSION.md` (3A–3F) built on the laptop 2026-09-30 and reviewed; the shred tier (decision 91) built on the laptop 2026-10-03; all of it uncommitted and never run on a box; what remains is step 4 there |
| `deploy/` | VPS runbook, systemd units, scripts | for the box |
| `tui/` | the operator console: one command (`hft`) that runs everything around a live run — questions and checks before, the live monitor during, the close-out after (`docs/TUI_SPEC.md`) | designed 2026-10-03, not built; built in the code repository, used for live runs only after the live test passes |

**Right now:** the old VPS was replaced on 2026-09-27 and, per the user, its disk is gone with the trial's per-copy run
files (`bot/out_probe`, `bot/out_live`, `bot/out_shadow`); the trial's numbers survive in `docs/TRIAL_REPORT_2026-09-22.md`,
`bot/BUILD_LOG.md` and `docs/DECISIONS.md` 67–71. A new server is to be set up (`docs/NEXT_SESSION.md` step 1). The hot key was swept to the user and the nonce accounts closed on
2026-09-22. Helius is on the Developer plan since the trial ended. No Shred Delivery seat is bought. Planned, on the
user's go: the running system's code (`bot/`, `program/`, `deploy/`, `tui/` and the documents that describe the running
system) moves to its own GitHub repository; the scorer stays in its own; this directory keeps the research. The next
session is the whole-system review (`docs/REVIEW_PROMPT_2026-10-03.md`). **The queued work is `docs/NEXT_SESSION.md`.**

**What to read** — current: `docs/HOW_IT_WORKS.md` (the plain version: the parts, one trade, the commands and flags, which configs are in use; 2026-10-03), `docs/TUI_SPEC.md` (the operator console), `docs/PROJECT_MAP.md` (every component, its size, why it exists, whether the live run uses it, how to run by hand, the folders; 2026-10-02), `docs/NEXT_SESSION.md` (the queued work), `docs/PLACEMENT_LEVERS.md` (why we land late
and the ranked levers), `docs/SHRED_FEED.md` (the three feed tiers, the deshredder, what was verified and measured; 2026-10-03), `docs/TRIAL_REPORT_2026-09-22.md` (the live trial), `docs/DECISIONS.md` (every decision, 1–92;
the newest wins), `docs/STATUS_LOG.md` (history), `docs/TARGET_WALLET.md` (the target dossier), `docs/LANDING_TEST_CRITERION.md`
(the signed criterion), `docs/GLOSSARY.md`, `research/docs/study_final/results/FINAL_MATH_ENGINE.md` (the study's verdict;
the bot reads its `.json`), `program/SPEC_CORE.md`, `bot/SPEC.md`, `bot/BUILD_LOG.md`, `bot/facts/`.
Partly stale — the documents above win where they disagree: `docs/ARCHITECTURE.md` and `docs/STREAMS_AND_LATENCY.md`
(assume a pre-confirmation feed far ahead of processed; measured 7–9 ms, decision 70), `docs/PROGRAM_AND_BOT_DESIGN.md`
(its `buy_guarded` design was superseded by `program/SPEC_CORE.md`). Historical: `docs/archive/` (index inside).

## 1. Purpose, and the bar

Build a system that copies the trades of a small, measured list of wallets and creators on pump.fun, lands them fast
enough to matter, and exits them by rules confirmed on recorded data — and be **at least as good as the reversed target
wallet** `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`.

**The bar is his net edge: about +8.1% per SOL after fees and tips** (about +14% gross; 42% of gross goes to fees and
tips) [measured: `research/docs/target_live/CENSUS_RESULT.md` + the 2026-09-14 review of his public record]. Every policy
comparison and every go / no-go is judged against that number, not against zero. A positive edge that still loses to him
is not a success.

## 2. The system in one picture

```
 Helius pre-confirmations (trigger, tier 1)   ─┐
 Helius shreds, raw or decoded (trigger, 2)   ─┼─► bot (Rust, on the box) ───────────────► relays: Helius Sender (regions,
 Helius LaserStream gRPC (backbone, trigger 3)─┤   detector → decision → landing              tiers, bundles), Jito, node1,
 Helius RPC (reads, backfill)                 ─┘   position book → exit engine                 others ──► the slot's leader
 scorer ── follow_list.json (≤ 500, gated, bot_hints) ──►┘   metrics ──► console (TUI)   our program: guard, sell_keep, sell_keep_amm
```

- The **scorer** decides *who* to follow, and rewrites `follow_list.json` every report round.
- The **bot** decides *whether, when, how much, and how to exit*, using the study's rules, and sends through several relays.
- The **program** executes one guard or one sell atomically, and nothing else.
- The **operator console** (TUI) runs the system around a live run — the questions and checks before it, the monitor
  during it, the close-out after — and can never slow the bot.

## 3. Components and their non-negotiables

**3.1 Scorer** (`scorer/`). The only producer of the list: up to 500 entries (the pre-confirmation filter caps a list at
500), each with role (creator | wallet), class, group, tier, the consistency flag and `bot_hints` (expected inflow, first
rival gap, side-wallet buys) [measured: `scorer/src/report.rs`, `registry.rs`]. Wallet gates, in order: creation_buyer,
dev_side, thin, buys_tops, crowd_rider, leader vs unseparated, same_entity (`scorer/src/score.rs` `WALLET_GATES_DEF`);
the consistency gate and the tiers are in (decision 54b). It must subscribe with `maxSupportedTransactionVersion: 1` and
parse the version-1 envelope (first byte `0x81`) [measured: `research/docs/study_final/TX_VERSION_1_BLINDNESS.md`]. It is
compiled and run on the box under `nice`. The bot never scores. `research/docs/study_final/strict_list_design/DESIGN.md`
must not be implemented.

**3.2 Streams — Helius only, in three tiers** [design, the user's decisions 73a and 91; `docs/SHRED_FEED.md`].
*Backbone:* LaserStream at processed commitment — pump transactions and events, our own transactions, nonces, block
meta, bonding-curve accounts, confirmations, the slot boundary — and the trigger when nothing earlier showed it.
*Trigger tier 1:* Helius pre-confirmations: they lead LaserStream by p50 7–9 ms (p90 14–38), cost 10 credits a message,
showed no fill-rate effect in the trial (every frame there reported success; Helius now documents BAM frames as
status "unknown", which the bot treats as a sighting — decision 91(q), (t)) [measured: decision 70,
`docs/TRIAL_REPORT_2026-09-22.md`], and exist only for
leaders that forward to Helius or run BAM — 49.55% of stake on 2026-10-03 [measured: `getPreConfCoverage`].
*Trigger tier 2:* shreds, for every leader — Helius-decoded over a WebSocket (0.1 credit a message) or raw Shred
Delivery over UDP with our own deshredder ($1,000 a month per IP; no seat is bought). From the laptop the decoded feed
showed every transaction the processed WebSocket showed, and its median lead ranged from 1.4 ms behind to 9.7 ms ahead
over eleven connection pairs: no latency gain is established, and the lead against LaserStream at the box is [pending]
[measured: `bot/facts/feed_lead_2026-10-03/RESULTS.md`]. **A shred carries no outcome**, so a shred copy is a
`sighting` — measured, not decided — and the decision is made on the first copy whose outcome is known
(`streams.act_without_outcome = false`; `true` is refused on a config that sends until the user decides, decision
91(m)). Rules [design]: one decision per signature and every other copy only logged; every feed has its own thread and
bounded queue; only the backbone moves the slot boundary, voids a window on a gap, or feeds the stall watchdog. The
trigger feeds carry only what the bot acts on — a listed signer's pump buy or launch, through no bot program the
detector cannot read, not failed — and a listed wallet whose transactions keep failing is muted on them (decision
91(n), (o)). Every subscription and fetch asks for transaction version 1. Out: node1's Tx Stream, a program-level pre-confirmation filter.

**3.3 Bot** (`bot/`). In the order a trigger flows: **detector** in two tiers — tier 1 layout-free (pump program +
bonding curve + listed signer), tier 2 from the verified terminal layouts; a trigger whose layout cannot be decoded is
discarded, never entered late (decision 41) — **decision engine** reading the study's `.json`, the list's class and hints,
the coin's age; **landing** — buys on a durable-nonce lane, sells on the blockhash lane, several relays per intent;
**position book** booked from the chain, never from the send (decision 67); **exit engine** from the engine file (lane C
hold5, lane W flip, no skip overlay); **risk** — caps, loss stop, failed-fee meter, kill switch, credit budget; **metrics**
on a bounded channel that drops when full. Non-negotiables [design]: the hot path runs on a pinned core with pre-built
templates; every rule that moves money comes from the study's results file, never a hand-typed constant; the bot never
scores wallets.

**3.4 Program** (`program/`, pinocchio). As built and tested: `guard` (deadline + tracked-wallet check, 175–311 CU),
`sell_keep`, `sell_keep_amm`; the buy is pump's own top-level `buy_exact_sol_in` with our guard before it. Binding spec:
`program/SPEC_CORE.md`; tests: `program/TEST_REPORT.md`. **No follow-list logic on chain** and **no plaintext signal
tags** [design]. Parity with the target's program is queued (decision 73a, `docs/NEXT_SESSION.md`).

**3.5 Sending — any relay that closes the gap** [design, decision 73a]: Helius Sender (seven regions, Sender Max /
SWQoS-only, `sendBundle`), Jito, node1 and the other relays the target pays, built to match his sending lane
(`docs/PLACEMENT_LEVERS.md`). Relay tip minimums are live vendor state: re-read them before any run that spends SOL.

**3.6 Treasury and keys** [design]. A **hot trading key** on the box holding learning-size funds only; the **program
upgrade authority** on a cold key the user holds; a **cold treasury** that sweeps profits and tops the hot key up. Spend
gates the user approves one by one. Hot keys never leave the box.

**3.7 Operator console** (`tui/`, ratatui; specification `docs/TUI_SPEC.md`, the user's, 2026-10-03). A separate
process reading a bounded, lossy channel over a Unix socket — never a render loop in the bot's process. One command,
`hft`, opens it in tmux; closing it never stops the bot or the scorer (systemd runs them). Three screens, in the order
of a run: **Before** — questions answered by choices, never typed money numbers (which run, how long, the risk preset,
the feeds, whether to act before a result is known, the send paths, which shadow arms run beside the live run, the
scorer), then the pre-live checks that used to be typed on the VPS (the box, binaries and program bytes, keys present,
balance and nonce accounts, the scorer and the list's age, `check-config`, each feed, every send path probed with a
stale nonce, the leader map, the balance guard, credits), with "GO LIVE" disabled until all pass and then a typed
confirmation; **Live** — the god-mode monitor (feeds and their leads, triggers, sends and which path landed,
positions, money, the shadow arms, alarms) with KILL / HALT / drain keys; **After** — drain or stop, the run report,
copy the run off the box, profits to the cold address and closing nonce accounts (each a typed confirmation). It reads
the bot's own event types from the bot's crate, never a re-typed copy; it never shows a secret key; it adds no new way
to trade. Out of scope: research tools, program deployment, building and testing code. It is used for live runs only
after the live test has passed without it; until then Claude runs the same steps on the box from the command line.

## 4. The target, in short (dossier: `docs/TARGET_WALLET.md`)

All [measured]. Lanes 1/0 (coin age 0–1) select on the **creator**; lane 16 copies tracked **wallets** — all his on-chain
tracked-wallet guards sit on lane 16 (decision 61; the 2026-09-16 "copies of tracked wallets" reading is withdrawn). On his
placed copy fills he is the next buyer behind the lead 86.5% of the time (decision 55) and first on 82% of contested slots;
the winning copy went through node1 24%, a no-tip high-priority lane 23%, Jito bundles 16%, Helius Sender 11%; his bid
grows with the crowd; about 5% of his copies execute before the lead's buy (decision 72,
`research/docs/study_final/results/21_placement_levers/`). Costs ≈ 66.5 SOL a day; 57.6% of his transactions fail
(`research/docs/target_live/CENSUS_RESULT.md`). What older files call "Meteora" is Raydium LaunchLab, with no edge
measured there (decision 51).

## 5. What the study and the trial settled

- **Study** (`research/docs/study_final/results/FINAL_MATH_ENGINE.md`): the list's selection carries forward out of sample;
  the consistency gate replicates; fixed exits (creators hold5, wallets flip); no skip overlay; go, conditional on landing.
- **Trial** (`docs/TRIAL_REPORT_2026-09-22.md`): a clean position-1 fill pays, but the bot reached it on 7–13% of guarded
  sends and the misses cost more than the fills earned. Not an edge to run for money as it stands.
- **Placement review** (`docs/PLACEMENT_LEVERS.md`, decision 72): contested leads are the edge, held out — the
  most-contested third earns +0.166 per SOL at position 1 against +0.038 for the least-contested third. Arrival at the
  leader is the lever: at the trial's arrival that third makes +0.073 per SOL deployed, +0.090 at the target's. The
  ~50 ms gap to the crowd opens after the lead's buy executes and is not yet split between our feed, our relays and the
  leader's queue — the first measurement of the next session.

## 6. Build order and environment

Done: the study; the program (deployed); the bot core, shadow mode and the live lifecycle; the two-day landing trial; the
placement review; step 3 of `docs/NEXT_SESSION.md` (the send lane, the transaction, the feeds, the decision thread, the
guard plumbing, the parity document) on the laptop, 2026-09-30, with the review's fixes (DECISIONS 82); the shred tier on
the laptop, 2026-10-03 (DECISIONS 91). **Next:** step 4
of `docs/NEXT_SESSION.md` on the new server — the send-path probes, the shadow run with the burst, the SVM harness on a
recorded intents line, the per-lane v1 probe that fills `accepts_v1`, the feed tiers measured at the box
(`deploy/VPS_RUNBOOK.md` §13) — and live only on the user's approval. Before that: the whole-system review
(`docs/REVIEW_PROMPT_2026-10-03.md`). The operator console (`docs/TUI_SPEC.md`) is built in the code repository after
the review, with its small bot-side additions (a landing event, switches for the paper arms, the stale-nonce probe,
acting before a result per lane), tested on recorded runs and a shadow window on the box, and adopted once the live
test has passed.

**The box is where the work happens** (the user's rule, 2026-09-22): every build, test, replay, analysis and measurement
runs on the server (`ssh hft-vps`, `nice -n 10 cargo build --release --features laserstream,live`, `cargo test --features
laserstream --lib`); the bot's hot path keeps one isolated core to itself. Target machine [design]: Frankfurt bare metal
or dedicated, 8 dedicated cores with two isolated for the hot path, 32 GB RAM, NVMe, static public IPv4, Ubuntu 24.04. The
3.7 GB WSL laptop edits and reads; it compiles or analyses only when no box is reachable, then under §7's laptop limits.

## 7. Rules for every session

- **Work on the box, not the laptop** (2026-09-22). The laptop limits apply only when no box is reachable: 3.7 GB, stream
  files, one heavy job at a time, `cargo … --jobs 2`, never compile while anything is recording there. The study archive
  (`study_archive/`, `research/…/00_data_layer/*.gz`) lives on the laptop; copy what an analysis needs to the box.
- **Study discipline:** few declared hypotheses; derive on one half, confirm on the other; tie sets, never an argmax; n
  and clustered standard error on every figure; agents refute, they do not search wider.
- **Reporting:** plain comparisons — which choice against which, on which trades, what it means per SOL. No H1 / W0 labels.
- **Secrets:** never print or commit the Helius key (`scorer/.env`, `.env`). Hot keys never leave the box.
- **Git:** this tree's repository is `github.com/mdghlas/HFT_system` (origin); `scorer/` pushes only to
  `github.com/mdghlas/pump_scorer`. Commit or push only when the user asks.
- **Ask only about what matters.** The user asked not to be interrupted: decide routine matters, log them in
  `docs/DECISIONS.md`, and ask only about spending SOL, mainnet deploys, keys, repositories, deleting under `research/`,
  and the go at each phase boundary.
- **Correct the user.** When a request departs from what the study measured, from the pre-registered design, or from how
  the target is known to behave, say so with the evidence and propose the alternative instead of executing the drift.
- **Never delete** anything under `research/` until the study is done and the user has agreed what nothing references.
- **Status goes to `docs/STATUS_LOG.md`**, one dated entry per milestone; this file keeps only the current state.


## 8. How the system runs, A to Z

[design, the user's 2026-10-03; the steps marked "console" run inside the operator console once it is adopted — until
then Claude runs the same commands on the box.]

- **A. The scorer runs all the time** on the box (`hft-scorer.service`, its flags explained in `docs/HOW_IT_WORKS.md`
  §3), rewriting `follow_list.json` every report round; the bot stops new buys when the list is older than
  `list.max_age_s` (2 h), so the scorer must be running whenever the bot is.
- **B. The code is built and tested on the box** from the code repository (`cargo build --release --features
  laserstream,live`; the three test builds), never on a box that is trading.
- **C. Keys and chain state:** `.env` with the four API keys, typed by the user on the box; the hot key made on the
  box and funded by the user with learning-size funds; the durable-nonce accounts; the executor program deployed, its
  upgrade key cold with the user.
- **D. Before every run (console, Before):** choose the run from checked presets, then pass every pre-live check
  (`docs/TUI_SPEC.md` §2.2).
- **E. Shadow first:** every change to the bot, the scorer or a config runs a shadow window before it runs live.
- **F. The live run:** `hft-bot.service` reads `bot/.run.env` (config, duration, folder). The feeds show a listed
  wallet's buy or a listed creator's launch (pre-confirmations, the shred tier, LaserStream as the backbone); the bot
  decides once per transaction on the engine file's rules, sends one guarded buy on every path of the burst (one
  nonce, so only one copy lands), books the position from the chain and sells by time (wallets: flip; creators:
  hold 5). Risk caps, the loss stop, the failed-fee meter and the credit stop run inside the bot; KILL / HALT files and
  the balance guard (cron) stop it from outside.
- **G. During the run (console, Live):** the live monitor; nothing in it can slow the bot.
- **H. After the run (console, After):** drain or stop, the run report, the run copied off the box; profits to the
  cold address and closing nonce accounts only with the user's typed confirmation.
- **I. Learning from it:** what a live run shows becomes a decision (`docs/DECISIONS.md`), a change, a shadow window,
  and only then the next live run; the console and the system both change the same way.
