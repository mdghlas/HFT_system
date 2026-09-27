# HFT_system — the final pump.fun copy-trading system

This directory is where the live system gets built: the off-chain bot, the on-chain executor program,
the monitor, and the modified wallet scorer that feeds them. Everything that was learned before it —
the reverse engineering of the target wallet, the five-day recording, the study — lives under
`research/` and is the evidence every design choice below cites.

Every claim in this file is tagged: **[measured]** = computed from data in this tree, with the file
named; **[design]** = a decision, with its reason; **[pending: study]** = decided by the day-5 study,
not yet known. Do not promote a [design] or [pending] item to fact. If a number here disagrees with
its source file, the source file wins and this file gets corrected.

## 0. Where things are, and what is live

| path | what | state |
|---|---|---|
| `research/` | the whole research archive (was `~/hft_system_decoded`; a symlink at the old path still resolves) | read; never delete |
| `research/docs/study_final/START_HERE.md` | the study's entry point: reading order, steps, file map | the study session starts here |
| `study_archive/` → `~/study_archive/` | the five-day recordings, verified, **read-only** | the only analysis input |
| `scorer/` → `~/pump_scorer` | the scorer (its own git repo, GitHub `mdghlas/pump_scorer`) | stopped since 09-16 17:52 UTC; restart only when asked |
| `target_wallet/` → `~/target_wallet_live/` | the target wallet's transactions, **still being polled and fetched** | two processes running; leave them |
| `docs/` | the design: `ARCHITECTURE`, `TARGET_WALLET`, `STREAMS_AND_LATENCY`, `STUDY_TO_ENGINE`, `BUILD_PLAN`, `DECISIONS`, `GLOSSARY` | authoritative for the build |
| `program/` | the on-chain executor (its own crate) | empty until the study verdict |
| `bot/` | the off-chain bot (its own crate) | empty until the study verdict |
| `tui/` | the monitor (its own crate, separate process) | empty until the bot exists |

Live processes right now, both tiny and both detached from any session: `target_wallet/target_watch/record_sigs.py`
(one Helius call a minute) and `target_wallet/target_bodies/batch_fetch.sh` (≤300 bodies every 20 min,
skips rounds when memory is short). Stop them with `touch target_wallet/target_watch/STOP` and
`touch target_wallet/target_bodies/STOP_BATCH`.

## 1. Purpose, and the bar

Build a system that copies the trades of a small, measured list of wallets and creators on pump.fun,
lands them fast enough to matter, and exits them by rules that were confirmed on recorded data — and be
**at least as good as the reversed target wallet** `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`.

**The bar is his net edge: about +8.1% per SOL after fees and tips** (about +14% gross; 42% of gross
goes to fees and tips) [measured: `research/docs/target_live/CENSUS_RESULT.md` costs + the 2026-09-14
review of his public all-time record]. Every policy comparison and the GO / NO-GO are judged against that
number, not against zero. A positive edge that still loses to him is not a success.

## 2. The system in one picture

```
 Helius pre-confirmation stream ─┐                                    ┌─► relays: Helius Sender (FRA), Jito FRA,
 (entry trigger, ≤500 addresses)  │   ┌─────────── bot (Rust, FRA VPS) ─┤     node1 (if trialled), others
 node1 Tx Stream (optional, UDP) ─┼──►│ detector → decision → landing  │──► our program: buy_guarded / sell_keep
 LaserStream gRPC (backbone) ─────┤   │ position book → exit engine     │
 backfill: getSignatures/getTx ───┘   │ metrics → bounded channel ──────┼──► hft-tui (separate process, Unix socket)
                                      └──────────────▲─────────────────┘
 scorer (pump_scorer) ── follow_list.json (≤500, gated, with bot_hints) ┘   ← rewritten every report round
```

- The **scorer** decides *who* to follow. It runs continuously, watches the pump.fun and LaunchLab
  streams, scores wallets and creators, and rewrites `out/follow_list.json`.
- The **bot** decides *whether, when, how much, and how to exit*, using rules the study confirmed, and
  lands transactions through several relays at once.
- The **program** executes one buy or one sell atomically, with a guard, and nothing else.
- The **TUI** watches; it can never slow the bot.

## 3. Components and their non-negotiables

### 3.1 The scorer (`scorer/`, existing, to be modified after the study)

What it produces [measured: `study_archive/state/follow_list.json`]: up to **500 entries**
(`--follow-top 500`), each with `role` (creator | wallet), `group`, `class`, `conf`, `stable`, `motion`,
`follow_score`, `edge`, `edge_pos1`, `best_exit`, `exit_edge`, `exit_win`, `capture`, `exit_means`
(flip / flow / ladder / trail / hold5 / hold10 / hold_k_lead …), `sharpe_all`, `n_total`, `days_active`,
`triggers_per_active_day`, `status`, and `bot_hints` (what to wait for, and the on-chain guard). At the
stop it listed 2,623 wallets of 124,337 tracked (1,106 confirmed, 752 stable) and 5,333 creators of
34,572 (264 confirmed, 168 stable); the registry held 1,765 entries.

The wallet gates it applies, in order, verdict naming the first that failed [measured:
`scorer/src/score.rs` `WALLET_GATES_DEF`]: **creation_buyer** (bought in a coin's creation slot without
being its creator), **dev_side** (≥3 coins and ≥half from ONE creator), **thin** (<5 distinct coins with
context-bearing triggers), **buys_tops** (its own buy, sold whole at slot s+20 with 1.25% fees each side,
under water on average over ≥3 coins), **crowd_rider** (crowd-adjusted excess not positive: its t1_reach
minus other wallets' in the same cell of busy-ness × size × coin age), **leader** (excess − 1.96·SE > 0,
on ≥30 coins) versus **unseparated**, and **same_entity** (≥5 and ≥half of its triggers land in the same
slot as another listable wallet's; only the member that buys first stays). Forward check behind the gates
(1,744 wallets judged only on trades after registration): excess +0.065 ± 0.002 per SOL.

**Modifications the study decides** [pending: study]: the **consistency gate** (profitable in both halves
of its own prior history) replacing depth as the strictness lever — measured on 4.5 days at lane W ≥5
coins **+0.0701 ± 0.0029** for consistent against **−0.0074 ± 0.0009** for not, lane C **+0.0722 ± 0.0062**
against −0.0103, while depth past ~10 coins decays to zero [measured:
`research/docs/study_final/strict_list_design/measurements.json`]; the exit spec written into
`bot_hints`; and which venues to score beyond pump.fun. The spec in
`research/docs/study_final/strict_list_design/DESIGN.md` **must not be implemented** (17 red-team
findings; thresholds chosen after looking; a promotion rule that is unfalsifiable). Rebuild it with every
threshold declared before looking at the day-5 slice.

Non-negotiables [design]: the scorer stays the only producer of the list; the bot never scores; the
list is capped at 500 because the pre-confirmation filter is capped at 500 (§7); the scorer is compiled on
the VPS (`nice`), where it also runs — the "never on a box that is recording" clause was the laptop's.

**Before it runs again** [measured: `research/docs/study_final/TX_VERSION_1_BLINDNESS.md`]: the scorer
must subscribe with `maxSupportedTransactionVersion: 1` and parse the version-1 envelope (first byte
`0x81`; compute budget may sit in the message's `transactionConfig`). Mainnet has carried v1 since
~2026-09-15 06:00 UTC; a version-0 subscriber receives v1 transactions as empty frames, and the target
moved 80% of his traffic to v1 within a day.

### 3.2 Streams (see `docs/STREAMS_AND_LATENCY.md`)

[measured, target] He lands **89.5% of creation snipes in the creation slot** (index p50 +25 behind the
first sniper) and **52% of wallet copies in the tracked wallet's own slot** (+33% the next slot; index
p50 +362; never ahead) — `research/docs/target_live/ENTRY_LATENCY.md`. Slots are **350 ms**. That is
not reachable from a post-execution RPC stream, which delivers 100–400 ms after the leader executes.

[design] Therefore:
- **Entry trigger: a pre-confirmation-class feed.** Helius `preconfSubscribe`
  (`wss://beta.helius-rpc.com`; **500 addresses per list**; **10 credits per message**; Professional or
  higher; coverage **not continuous** — Helius says slots whose leader does not forward to Helius produce
  no messages) [measured: `research/docs/final_system/STREAM_LIMITS.md`], (node1's Tx Stream was
  researched — `research/docs/final_system/NODE1_PROBE.md` — and **not adopted**, by the user's decision:
  Helius only). Pre-confirmation delivers the raw transaction: **no logs, no events, no inner instructions**, so the bot decodes the
  terminals' top-level instruction data itself (§3.3).
- **Backbone: LaserStream gRPC** at processed commitment (10M address includes; 100 connections on
  Professional). It confirms entries, feeds positions and exits, carries the bonding-curve state, and is
  the system of record. Exits do not need shred speed: his ladder ticks are 5–60 slots apart.
- **Backfill:** `getSignaturesForAddress` + `getTransaction` (or LaserStream replay) after any gap.
- **Every subscription and every fetch asks for transaction version 1** [measured]; a version-0 request
  gets an error from `getTransaction` and an empty frame from the websocket.
- **Ruled out:** a program-level pre-confirmation filter (~27M credits/day) [measured:
  `research/docs/final_system/feasibility_redteam.json`].
- **Measure before relying:** the pre-confirmation hit rate on our own list, read from the bot's counters
  during shadow mode.
- **Correction 2026-09-22 [measured, `docs/DECISIONS.md` 70–71, `bot/BUILD_LOG.md`]:** the pre-confirmation feed is
  NOT a shred-class feed from our box. Helius's `preconfSubscribe` / `subscribePreprocessed` lead LaserStream (processed)
  by **p50 7–8 ms** (p90 14–38), cost 10 credits a message, and cover 10.6% of listed-wallet triggers without BAM
  (44–69% with BAM, all regions; 12% fra+ams); Helius's own docs say "roughly 8 ms ahead of processed". It is OFF for the
  trial; LaserStream (pump transactions + our own transactions + nonces + block meta + bonding-curve accounts) is both
  trigger feed and backbone. The probes then measured where that lands us: **fills in the trigger's own slot 60% of the
  time, but behind 2–7 other buyers of the coin** who pay a median 0.9M µlamports/CU against our 12.9M — ahead by
  ARRIVAL, not by fee (about 40% of them the lead's own side wallets). The only Helius product at shred latency is raw
  Shred Delivery (UDP, client-side deshredding, $800/month/IP on Pro); node1's Tx Stream is the declined alternative.
  This paragraph supersedes the "entry trigger: a pre-confirmation-class feed" line above until the design is rewritten.

### 3.3 The bot (`bot/`, Rust, to be built)

Responsibilities, in the order a trigger flows through them:

1. **Detector** — two tiers, so it survives terminal updates 24/7 [design]. Tier 1, layout-free: a
   top-level instruction whose account list contains the pump.fun program
   `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` (or PumpSwap `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`),
   a bonding-curve account, and a listed wallet as signer is a pump trade by that wallet on that coin,
   whatever router it went through. Tier 2, layout: side and size from the verified terminal layouts
   (`research/docs/verified/axiom_verified.json`, `padre_verified.json`, `pumpfun_mobile_verified.json`,
   the pump.fun IDL in `research/docs/idls/`). If tier 2 fails: wait for the LaserStream trade event
   (next slot) or enter with a conservative default size; alarm when the unknown-layout rate rises.
   The parser must accept the **version-1 envelope** (first byte `0x81`, `transactionConfig` in the
   message) as well as legacy and v0 [measured]. Creator launches are detected from the pump.fun `create` instruction (CreateEvent discriminator
   `1b72a94ddeeb6376`; trade `bddb7fd34ee661ee`; complete `5f72619cd42e9808` — `scorer/src/decode.rs`).
2. **Decision engine** — which triggers to act on, at what size, at what fill position
   [pending: study; see `docs/STUDY_TO_ENGINE.md`]. It reads the list's `class`, `group`, `bot_hints`
   and the coin's age and busy-ness.
3. **Landing engine** — builds one transaction per intent, signs it, and multicasts it to several
   relays with the tip each relay expects; the first landed copy wins and the on-chain guard aborts the
   rest [design, copied from the target: §5].
4. **Position book** — one entry per landed buy, reconciled against LaserStream: entry price, size,
   chunks done, tokens held, unrealised P&L.
5. **Exit engine** — the scorer's `ExitSpec { base, overlay: SkipOverlay { price_ratio 1.10, max_deferrals 1 },
   protect }` (`scorer/src/exit_engine.rs`) is the shared implementation; which base per class, and whether the overlay is on, is [pending: study].
6. **Risk** — hard caps on open positions, size per trade, SOL per hour, and a kill switch, all set by
   the user; a credit meter with a budget stop like the scorer's.
7. **Metrics** — every event to a bounded channel that **drops when full**; nothing on the hot path
   blocks, logs synchronously, or allocates per message.

Non-negotiables [design]: the hot path (decode → decide → sign → send) runs on a pinned core with
pre-built transaction templates; every rule that moves money comes from the study's results file, not
from a hand-typed constant; the bot never scores wallets.

### 3.4 The program (`program/`, pinocchio, to be built)

**A thin executor, nothing else** [design]. Two instructions:
- `buy_guarded { deadline_slot, sol_in, min_tokens_out, tracked_wallet, tracked_balance_min }` — buys
  on the curve (or PumpSwap after graduation), aborts if the current slot is past the deadline, if the
  tracked wallet's token balance is below the snapshot (they did not buy, or already sold), or if the
  output is below `min_tokens_out`. Copied from the target's opcode 0x1c: deadline at byte 1, size at 9,
  min-out at 17, tracked-wallet balance snapshot at 26, the tracked wallet at account 19; 694 of his 739
  guarded copies carried a positive snapshot [measured: `research/docs/target_live/CENSUS_RESULT.md`,
  `research/docs/verified/target_system.json`].
- `sell_keep { tokens_to_keep, min_sol_out }` — sells everything except `tokens_to_keep`. Copied from
  his 0x07/0x09/0x1f/0x0c/0x12: keep at byte 1; `post_balance == tokens_to_keep` held on **2,647 of
  2,647** of his landed chunks.
- The relay tip is a plain system transfer in the same transaction.

**No follow-list logic on-chain** [design]: the list changes every scoring round; on-chain state
changes cost SOL and time. **No plaintext signal tags** [design]: his compute-budget tail (7 bytes on
buys — signal id, lane, attempt, class — 5 on sells) is exactly what let us decode him; keep our
intent ↔ signature map off-chain.

### 3.5 Treasury and keys [design, from `research/docs/final_system/README.md`]

A **hot trading key** on the VPS holding learning-size funds only; the **program upgrade authority** on a
cold key the user holds; a **cold treasury** that sweeps profits and tops the hot key up. The target
runs the same shape (treasury `9BhkaAyb…`; 113.56 SOL of sweeps in 25 h that are not tips). Spend
gates the user approves one by one: shadow mode → one 0.01 SOL round trip → 0.05–0.10 SOL → at most
0.75 SOL per position until the study's sizing rule is confirmed.

### 3.6 The monitor (`tui/`, ratatui, separate process)

A TUI cannot hurt latency **if and only if** it is a separate process reading a bounded, lossy channel
over a Unix socket — never a render loop in the bot's process [design]. It shows: stream health (slot
age, messages/s, gaps, reconnects per stream), list size and last reload, triggers seen / acted /
skipped with the reason, open positions (coin, entry slot and price, size, chunks done, tokens held,
unrealised P&L, next tick), landing per relay (sent, landed, failed, index in block, ms from trigger),
fees and tips spent, P&L per hour and per day, and the last errors.

## 4. The reversed wallet — what the design copies (full dossier: `docs/TARGET_WALLET.md`)

All [measured] unless marked. Sources: `research/docs/target_live/CENSUS_RESULT.md` (11,663
transactions, 09-13 16:08 → 09-14 17:04 UTC), `ENTRY_LATENCY.md` (42,057 transactions, 73 h; reproduced on the complete 46,985),
`research/ANALYSIS_REPORT.md` (the 48-hour decode of 2026-09-01/02).

- **Two strategies, labelled by the lane byte in his own transactions:** creation snipes (lane 1/0;
  84% of those landings in the creation slot) and wallet copies on older coins (lane 16). Roughly half
  of his landings each. The scorer's lane C and lane W are the analogues.
- **Entries:** nine buy paths; discrete sizes 1.2 / 1.8 / 2.0 / 2.5 / 3.0 / 3.5 / 4.0 / 4.2 / 4.5 / 5.0 /
  6.0 / 20.0 SOL; by intent the guarded route lands 11% (4 of 36), direct `buy_exact_sol_in` 40%
  (277 of 691), router 0x0e 99% (172 of 173). He multicasts: ~20 copies per guarded intent, 1.5 per
  direct buy; sells 1–3 copies per chunk.
- **Exits:** chunked ladders through his router with "tokens to keep"; families
  [30,17,17,17,17], [35,30,30], [40,20,20], [40], [60], [35,60], [40,40], [17×5], [20×4]; ticks ~8 slots
  apart (mode 8 of 1,930 intervals), chained from the previous landed chunk; hold p50/p90/p99 =
  17/67/114 slots; ~780 complete positions a day. First-sell share: 100% (single dump) 30%, 40% 22%,
  30% 19%, 35% 14%. Exit type is only partly fixed by the signal (65% of positions use their signal's
  usual type). The momentum-hold skip rule (skip a tick when price ≥ 1.10× the previous chunk or buying
  is still positive) is **visible but not confirmed**, and on our own rows it added nothing.
- **Costs:** ≈66.5 SOL a day — 27.9 fees + 28.1 tips on landed transactions + 12.6 burned on failures;
  57.6% of his transactions fail; tips on failed transactions revert. Relays by volume: node1-prefixed
  tip accounts (7,679 transfers), Jito (738, but 17.3 of the 28.1 SOL of tips), Helius Sender (590),
  Nozomi (580), plus seven smaller ones. Tip constants: 1,000,000 lamports (node1 sell), 1,100,000
  (buy), 110,000 (Jito sell), 1,500,000 and 100,000; priced one-offs up to 97,270,000.
- **Landing:** same slot as the trigger (§3.2); position in block p50 ~600 absolute; never ahead of the
  wallet he copies; no backrun bundles any more (the 09-01 decode saw index +1 on a bundle lane).
- **Breadth we do not copy yet** [design]: 13 live opcodes, **Raydium LaunchLab (= stonk.fun)** and Raydium CPMM
  sells (1,724 in 25 h), 42 quote mints (USDC 1.3%), quote-inventory funding. Build the pump.fun SOL version, prove it,
  then widen. **Correction 2026-09-19 [measured]**: what this line and `docs/TARGET_WALLET.md` call "Meteora" is
  `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` = **Raydium LaunchLab**, whose traffic is 99.2% stonk.fun — the
  mislabel comes from `research/docs/target_live/decode_v3.py:67`, which names that constant `METEORA`. He sends
  **12.9% of all his transactions there** (6,055 attempts, 2,804 landed in 75 h) on his wallet-copy lane, and the study
  measured **no edge** on it: its scope line admits only `pump_curve` + SOL, so all 223,871 recorded LaunchLab rows were
  excluded and even his own positions there were never reconstructed. Read `docs/DECISIONS.md` 51 and
  `bot/facts/other_venues.md` before treating that lane as opportunity.

## 5. The study → the engine (see `docs/STUDY_TO_ENGINE.md`)

The study runs from `research/docs/study_final/START_HERE.md` on the archive only. What it decides:
which trigger classes pay after landing cost and at which fill position; entry size; which base exit per
class and whether the skip overlay stays; whether the consistency gate replaces the deployed list; the
GO / NO-GO of `research/docs/study_final/DAY5_EXECUTION_PLAN.md` §C2, stated against +8.1%.

Known before the study [measured]: the deployed list's own-selection edge (+0.079 to +0.099 SOL per SOL)
is flattered ~5× by circularity; the honest pre-registered list earned +0.014 to +0.027; reachable-fill
edges were +0.006 to +0.017 (creators) and +0.037 to +0.048 (hot wallets) against a round-trip cost of
2.5–2.7%; the skip rule added nothing on rows (5 of 639 cells positive against 122 negative). "Not enough
clean data to decide" is its own verdict. The same-slot landing test (C2 criterion 3) needs real SOL and
the user's approval; the study names it as pending, never runs it.

Its outputs land in `research/docs/study_final/results/FINAL_MATH_ENGINE.md` and `.json`; the bot reads
the `.json`. Until they exist, every number in §3.3 items 2 and 5 is [pending: study].

## 6. Build order and environment (see `docs/BUILD_PLAN.md`)

1. **Study first.** Nothing that moves money is written before its verdict.
2. **Program first, then bot.** The program is small, its interface is stable, it needs auditing and one
   deployment, and the landing test needs it.
3. **Bot core:** streams + detector + landing + position book, in **shadow mode** (decide, do not send).
4. **Landing test** (0.01 SOL, user-approved): can we land in the trigger's slot at a usable rate? The
   only test besides shadow mode that gates the build (`docs/DECISIONS.md` #19).
5. **Engine rules** from the study's `.json`; TUI; then scale through the spend gates.

**Target machine [design]:** a Frankfurt bare-metal or dedicated VPS (Frankfurt holds ~35% of leader
slots, ~52% with Amsterdam; ~1.2 ms to Frankfurt clusters from Equinix FR5 / Falkenstein
[`research/docs/final_system/COLOCATION_AND_LANDING.md`, provisional]); 8 dedicated cores with two
isolated for the hot path, 32 GB RAM, NVMe, a static public IPv4 (node1 delivers over UDP to a
whitelisted address), Ubuntu 24.04. The scorer runs on the same box in its own cgroup. **The box is where
the work happens** (the user's rule, 2026-09-22): every build, test, replay, analysis and measurement runs on
the VPS (`ssh hft-vps`, `nice -n 10 cargo build --release --features laserstream,live`, `cargo test --features
laserstream --lib`); the bot's hot path keeps core 7 to itself and the other cores are free for that work. The
3.7 GB WSL laptop edits and reads; it compiles or analyses only when the box is unreachable, and then under §7's
laptop limits.

## 7. Rules for every session in this directory

- **Work on the box, not the laptop** (2026-09-22): builds, tests, analyses and measurements run on the VPS
  (§6). The laptop limits below apply only when the box is unreachable: 3.7 GB, stream files, one heavy job at
  a time, `cargo … --jobs 2`, never compile while anything is recording there. The study archive
  (`study_archive/`, `research/…/00_data_layer/*.gz`) still lives on the laptop; copy what an analysis needs to
  the box rather than running it here.
- **Study discipline:** few declared hypotheses; derive on one half, confirm on the other; tie sets, never
  an argmax; n and clustered standard error on every figure; agents refute, they do not search wider.
- **Reporting:** plain comparisons — which choice against which, on which trades, what it means per SOL.
  No H1 / W0 labels.
- **Secrets:** never print or commit the Helius key (`scorer/.env`). Hot keys never leave the VPS.
- **Git:** `scorer/` pushes only to `github.com/mdghlas/pump_scorer`, only when asked. The repository
  for this tree is decided with the user before the first commit; never create one unasked.
- **Ask only about what matters.** The user asked not to be interrupted: decide routine matters, log
  them in `docs/DECISIONS.md`, and ask only about spending SOL, mainnet deploys, keys, repositories,
  deleting under `research/`, and the go at each phase boundary.
- **Correct the user.** The user asked for it: when a request departs from what the study measured, from
  the pre-registered design, or from how the target is known to behave, say so with the evidence and
  propose the alternative instead of executing the drift.
- **Never delete** anything under `research/` until the study is done and the user has agreed what
  nothing references.

## 8. Status log

- 2026-09-16 17:52 UTC — five-day recording stopped cleanly; archive verified (1,370,337 rows,
  789,235 tails, 100% join, eviction 0/0). Report: `study_archive/STOP_REPORT.md`.
- 2026-09-16 — entry latency measured against the recordings; pre-confirmation-class sight
  confirmed and quantified (`research/docs/target_live/ENTRY_LATENCY.md`).
- 2026-09-16 — this directory created; research moved in; target-wallet polling relocated to
  `~/target_wallet_live`; his complete transaction set fetched and decoded (46,985 rows).
- 2026-09-16 — **transaction version 1** found: live on mainnet since ~09-15 06:00 UTC, invisible to the
  version-0 scorer (~1% of successful pump.fun trades, a third of the target's sells after 09-16 04:33);
  every stream and parser in this system must support v1 (`research/docs/study_final/TX_VERSION_1_BLINDNESS.md`).
- 2026-09-16 22:10 UTC — **Phase 0 study delivered**: `research/docs/study_final/results/FINAL_MATH_ENGINE.md` + `.json`.
  Verdict **GO, conditional on the same-slot landing test** (C2 criterion 3, needs SOL). W0 passes
  (+0.055 ± 0.001), the consistency gate replicates (+0.067 vs −0.010 held-out), fixed exits (lane C hold5, lane W
  flip), no skip overlay, his late-sell rule rejected on our tails. Session log: `results/SESSION_LOG.md`.
- 2026-09-16 — ~~**correction to §4 [measured, `results/08_target_entries_sizing`]**: his lane 1/0 "creation snipes"
  are copies of ~177 tracked wallets that buy at age 0–1 (85–98% of his entries in every lane follow a tracked
  wallet's buy, same slot, same size); he does not react to creations or creators as such.~~
  **WITHDRAWN 2026-09-20 — this correction was itself wrong on lanes 1/0, which are 55.5% of his landed entries.
  See `docs/DECISIONS.md` 61.** Three independent defects: (i) `results/08_target_entries_sizing/entries.py:57-62`
  **never compared the copied wallet's address against the creator's** — the wallet class is tested first and makes
  the creator class unreachable, so "creators explain ~0%" is a class-priority residual, not a measured alternative;
  (ii) the archive's lane W **excludes creators by construction** (`scorer/src/engine.rs:1314-1328` assigns lane C
  when `trade.user == creator` and lane W only otherwise), so asking "was the copied wallet the creator?" on lane W
  returns 0% whatever the truth — verified, 0 of 1,283,723 lane-W rows; (iii) **the target's own address is inside
  his own inferred tracked-wallet list**, so 92–94% of his age-0/1 entries "copied" only himself, and the celebrated
  "same size, ratio p50 1.01" is his own size divided by his own size (99.5% within 2% of 1.0).
  **What replaces it**: on lanes 1/0 at coin age 0–1 he **selects on the CREATOR** — strictly forward-looking, a
  creator he has bought behind before is **~8× more likely** (25× on a narrower definition) to have their next launch
  bought, and ~70% of his age-0/1 entries are on a creator he had already bought behind. Decisive independent
  evidence: **all 2,065 of his on-chain `tracked_wallet` guards sit on lane 16; zero on lanes 1/0** — his own program
  says which lane uses wallet-tracking. The wallet-copy story survives **only on lane 16** (44.5% of entries), where
  it is correct.
  **Two things NOT established, and they must not be over-read**: (a) "he does not react to *creations*" and "he does
  not react to *creators*" are different claims — **only the second is refuted**; the creations half is **untested in
  either direction**. "He lands behind the dev 100% of the time" is a population constant (99.78% of all 57,587
  age-0/1 buyers are, since you cannot buy before the coin exists) and is **not** a personal signature.
  **(a2) CORRECTION, same day — the "+102 vs +3 index gap, so he is slow at age 0–1" inference is WITHDRAWN, mine and
  the refutation's alike.** That gap is a **transaction index within the BLOCK**, which counts every unrelated
  transaction in between, and **decision 55 already established that block index is the wrong measure** — on the
  coin's own buyers the target is the next buyer behind his trigger **86.5%** of the time. Whether he is fast or slow
  at age 0–1 is therefore **unmeasured**: the question that would settle it is how many buyers *of that coin* land
  between the dev's buy and his, and nobody has run it. Do not cite +102 for anything.
  (b) **Nobody has measured whether following creators is PROFITABLE.** The lift establishes that he does
  it, not that it pays, and the bar is +8.1% per SOL. No edge number exists for a creator arm.
- 2026-09-17 — **session 3 [measured, `results/14`–`19`]**: fill positions are all inside the trigger's slot (report
  wording corrected); a post-execution "congestion" entry is rejected (no positive cell); wallet records repeat
  (before ↔ after +0.71; hot buys of gated wallets +0.137 ± 0.004 held-out); the target's all-in landing cost is 4.5% of
  entry (0.1225 SOL per position), at which only gated-hot entries of ≥ 3 SOL clear the bar (+0.086); his green-candle
  deferral is worth +1.8% per chunk to him and did not transfer to our triggers; B.4 fetch done (254/260, 117k of 300k
  ledger credits).
- 2026-09-17 — **Phase 1 program built and tested** [measured, `program/BUILD_LOG.md`, `program/TEST_REPORT.md`]: pinocchio,
  three instructions (`guard`, `sell_keep`, `sell_keep_amm`; the buy is a top-level pump `buy_exact_sol_in` — supersedes
  §3.4's `buy_guarded`; binding spec `program/SPEC_CORE.md`), 11,736-byte ELF, 30 host + 60 SVM tests against the real
  pump.fun / fee / PumpSwap binaries and real accounts (Mollusk + LiteSVM, whole transactions incl. nonce lane and v1).
  Measured CU limits 105k/81k/127k; `min_tokens_out ≥ 1`. Not deployed (user's approval + cold key).
- 2026-09-21/22 — **Phase 2–3 on the Nuremberg VPS under the two-day Professional trial** (criterion §9, signed 23:51Z):
  scorer + sidecar on the box (pump only); program `3yNH6Tcw…` deployed with the cold key as authority (slot 449,216,440);
  the user's hot key `SWATm6pT…` funded 2.7 SOL; the live lifecycle built and audited (`bot/src/runtime/live.rs`); shadow
  windows measured the pre-confirmation feed (OFF, decision 70); **first real round trips 01:38Z**; probes at 0.01 SOL
  through 04:xxZ (decisions 71: refused-copy verdicts, the bonding-curve account filter, `hft-amm-sell`); interim σ ≈ 0.13
  pre-registered (≈ 0.3 with the lead's side wallets excluded, rule S1), Ê ≈ +0.02 per SOL — far from the +8.1% bar; the
  arrival-time finding above. Results: `bot/out_probe/probes_1/landing_report.json`, `bot/BUILD_LOG.md`.
- 2026-09-22 13:30Z — **Trial ended; report `docs/TRIAL_REPORT_2026-09-22.md`.** 254 sends, 77 fills; trade P&L −0.163
  (all in the six 1-SOL fills), landing fees 0.339, reverted copies 0.361. Position 1 reached on 7–13% of guarded sends;
  a clean position-1 fill pays (+13% on run 3's five at 1 SOL) but the misses cost more than the fills earn. The target
  is not faster: he is placed in front — ~~a private node1 lane (his four undocumented tip accounts are paid almost only
  by him)~~ **(withdrawn 2026-09-27: node1 runs 20 tip accounts open to any customer, including his four — the user, from
  node1)** and Jito bundles on the fills that matter. Verdict: not an edge to run for money as it stands; the levers are
  placement (a dedicated relay lane, a bundle lane) ~~and a list scored for landability~~ **(withdrawn 2026-09-27: held out,
  contested leads pay 4× more; see the 09-27 entry)**. 14:21Z: hot key swept to the
  user (1.7028 SOL), nonces closed, scorer stopped; the executor stays deployed under the cold key.
- Next (if resumed): node1's dedicated tier and a Jito bundle lane, tested with the same 5-position run; the scorer's
  side-wallet export; the design rewrite of §3.2 / `docs/STREAMS_AND_LATENCY.md` on the measured facts.
- 2026-09-27 — **Placement review, `docs/PLACEMENT_LEVERS.md` + `docs/DECISIONS.md` 72** [measured, `research/docs/study_final/
  results/21_placement_levers/`]. Contested leads are the edge, held out: the most-contested third of hot leads earns +0.166
  per SOL at position 1 on the second half against +0.038 for the least-contested third (z 22.9), which never clears the bar
  at any speed. Arrival at the leader is the lever: with the trial's guard and costs the most-contested third makes +0.073 per
  SOL deployed at our index gap of 175, +0.081 at 113 and +0.090 at the target's 64 (~15–30 ms of block time). Feeds are
  within ~10 ms of each other and are not the lever; the ~40–50 ms deficit sits between our send and execution and is not yet
  split (first job when the VPS answers, no SOL). The target wins contested slots with a fee-diverse burst under one nonce
  (node1 24% of his wins, a tipless high-priority lane 23%, Jito bundles 16% at a 0.103 SOL tip, Sender 11%); ~5% of his
  copies execute before the lead's buy (pre-execution presence, mechanism unknown). Next: the no-SOL steps of §6, then the
  code (burst, bundle lane, tipless lane, per-lead guard), then live runs on the user's approval.
