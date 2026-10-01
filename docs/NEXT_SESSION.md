# Next session — queued 2026-09-27, to run when the Fable limit resets

Written for the session that picks this up. Read this page, then `docs/PLACEMENT_LEVERS.md` and `docs/DECISIONS.md`
72, 73 and 73a. Progress is logged in `research/docs/study_final/results/SESSION_LOG.md`.

## The goal, in the user's words

Optimize the sending lane like the target wallet's "with your full capability", so that no gap remains that comes from
the send path, and bring our on-chain program to parity with his.

## Rules the user set on 2026-09-27

- **Streams:** Helius only — LaserStream and pre-confirmations.
- **Sending:** any relay that closes the gap — node1, Jito, Helius Sender and the other relays the target pays.
- Standing rules from CLAUDE.md still hold: compile and test on the VPS; nothing that spends SOL without the user's
  approval; no mainnet deploy or program upgrade without the user and the cold key.

## Where the evidence is

| topic | files |
|---|---|
| his sending lane: lanes, bids, copies per intent, what wins on contested slots | `research/docs/study_final/results/21_placement_levers/RESULT_target_copies.md`, `research/docs/target_live/CENSUS_RESULT.md`, `research/docs/study_final/results/21_placement_levers/lever_review/` |
| his program: opcodes, account layouts, guards, error codes | `research/docs/verified/target_system.json`, `research/ANALYSIS_REPORT.md` |
| our program and its spec | `program/SPEC_CORE.md`, `program/src/`, `program/TEST_REPORT.md` |
| our send path today | `bot/src/relay/` (`mod.rs`, `http.rs`, `quic.rs`; one file `relay.rs` until 2026-09-30), `bot/src/landing.rs`, `bot/src/runtime/build.rs`, `bot/src/templates/` |
| the ranked levers and the test plan | `docs/PLACEMENT_LEVERS.md` §5 and §6 |
| relay facts | Helius Sender: `docs/DECISIONS.md` 73; node1: decision 59 and the user's vendor facts; Jito: its public docs |

## Agreed on 2026-10-01: the server, the two-day trial, and the relay endpoints (read this first)

Written at the end of the 2026-09-30/10-01 session so the next one starts from it. Measured items name their file.

**The server.** TeraSwitch, Frankfurt, hourly billing (the only Frankfurt box available): AMD EPYC 9474F, 48 cores,
384 GB, 2 × 3.84 TB NVMe, 50 Gbit/s. Every Frankfurt endpoint we use resolves into TeraSwitch's network AS20326
(`fra-sender`, `laserstream-mainnet-fra`, `beta.helius-rpc.com`, `fra.node1.me`, Jito Frankfurt), measured 2026-09-30.
SSH key made for it on the laptop: `~/.ssh/hft_fra_ed25519` (public half given to the user; the private half never leaves
the laptop). Waiting for the user: the IP and the login user. Then add `Host hft-fra` to `~/.ssh/config` and run step 1.
Releasing an hourly box deletes its disk: sync run files and recordings off the box after every run.

**The trial window.** The Pro plan for two days, at most 3M credits. Before the clock starts (Developer key): server set
up, builds and tests, hot key and **eight** nonce accounts made on the box, the leader-map timer, the free stale-nonce
probes through every lane, the scorer run for a day for a fresh list (the scorer stays on the Developer key). Budget:
LaserStream backbone 37k/h × 48 h ≈ 1.8M; pre-confirmations (filtered, all regions, BAM) 17k/h only while measured or used,
about 12 h ≈ 0.2M; probes, reads, leader map ≈ 0.1M; total ≈ 2.1M. Timetable: h 0–6 probes + per-relay v1 check + 2 h
shadow of `config.burst.json`; h 6–16 live run A (fee-diverse race) then run B (bundle-only), most-contested third,
0.01–0.05 SOL, 50 sends each, pass ≥ 24% position 1 or 2, stop < 13% after 50; h 16–30 analysis + one fix round;
h 30–44 second live round; h 44–48 sync off the box, report. The user sets the spend gates before the clock starts.

**Where the ~50 ms is, as measured so far.** The slot leaders of all 252 trial buy copies: Europe 77% (Frankfurt 42%,
Amsterdam 23%, London 11%), US 14%, Asia 9%; guarded fill rate 8% on European leaders against 23% on US leaders
(`docs/helius_support/trial_slot_leaders.md`). So distance to the leader is not the cause, and a US box is not indicated.
The feed can explain at most ~10 ms (no rival sees the trigger before it executes; our pre-confirmation frame is emitted
at execution); the crowd executed ~17 ms after our sighting, we ~67 ms after: **about 40 ms is on the send side**, between
our hand-off and execution at the leader (`docs/PLACEMENT_LEVERS.md` status note and addendum 2026-10-01). Shred Delivery
is not faster than the pre-confirmation on a covered leader; the user's 2026-09-22 decision not to buy it stands.

**Relays and endpoints — the idea to build and test first on the box (config + burst table, little code):**

| relay | today | the idea | quota and constraint |
|---|---|---|---|
| Helius Sender | Max at the leader's region + Max fra + SWQoS-only fra | **one copy to each of the 7 regions** (slc, ewr, lon, fra, ams, sg, tyo) during the probes and the first live round; read which region's copy wins per leader; prune to the winners | 50 TPS; the nonce makes extra copies free (only the winner pays); each copy needs a distinct tip account so signatures differ (10 accounts configured, the burst rotates them) |
| node1 | Frankfurt, QUIC, one copy | **2 copies per intent: Frankfurt + the leader's region** (known regions: fra, ams, ny, lon) | **5 TPS since 2026-10-01** (the user asked node1; all configs updated). Ask node1 whether the quota is per account or per region; per account, 2 copies keep room for a second intent in the same second |
| Jito | Frankfurt, plain send + bundle | **one bundle per region** (ams, fra, lon, ny, slc, sg, tyo) | 1 request/s **per IP per region**, no auth at that rate; each region needs its own config relay (`jito_<region>`) so it gets its own bucket — the code buckets per config relay. A third intent within 2 s loses its Jito copies unless the user gets a higher limit (Jito's form) |
| Helius RPC, tipless | built as a burst path | keep | staked path when the fee ≥ the Priority Fee API's recommendation (VENDOR_FACTS 4.15) |
| missing vs the target | — | **Nozomi, bloXroute (bloom)**, then the smaller ones (LandXXx, J4cL8c22, Sp1x, ste11) in the order of his wins (node1 24%, tipless 23%, Jito 16%, Sender 11%, Nozomi 8%, bloom 5.5%) | needs the user's accounts/keys; stop at about ten paths |

Rules for the burst: paths are sent in priority order (leader-region copy first, extras last) so a quota drop always hits the
least valuable copy; three intents inside two seconds go out whole on Sender and node1 and lose only Jito on the third.
Expected gain: nothing on Frankfurt-led slots; single-digit to low-double-digit ms on far-led slots; the main value is the
measurement — which path reaches each leader first.

## The plan, in order

### Step 1 — the new server

Toolchain, build, the three test suites, the user's `.env`, a new hot key generated on the server, the systemd units from
`deploy/`, the scorer restarted, and the laptop's `hft-vps` entry in `~/.ssh/config` pointed at the new host. Frankfurt is
preferred over the old location: about 1 to 1.5 ms closer to the relays' Frankfurt entry points each way. If the provider
still holds the old disk, copy `bot/out_probe`, `bot/out_live`, `bot/out_shadow` and the scorer's `out/` from it first.

### Step 2 — measure before changing

1. **Stamp every copy when it leaves the socket** and when its relay answers; today the only stamp is taken when the copy
   is queued, so the time to the wire is unknown.
2. **Record each slot's leader** from LaserStream's block data, and map leaders to regions (Helius RPC `getClusterNodes`
   plus an IP-to-region lookup, refreshed daily).
3. **Timing probes, on the user's approval:** a harmless self-transfer sent through each relay path at the moment a trigger
   is seen; where it lands against the trigger gives our send-to-execution time per path and per leader region. A few
   thousandths of a SOL in total.
4. **Helius support (2026-09-29 letter, `docs/helius_support/REPLY_TO_HELIUS_2026-09-29.md`):** once steps 1–3 stamp
   the trigger's receive time on both feeds (with LaserStream's `created_at`), every copy's send time and each relay's
   reply time, send Helius ten fresh pairs in UTC with the NTP offset stated, and fold their answers (Sender pathways,
   leader targeting, tip-buffer hold, pre-confirmation region and status mix, `tx_index`) into 3A and 3C.
5. **Pass line for this step:** the split explains at least half of the ~50 ms gap to the crowd. Report it either way; it
   decides how much of step 3 is worth building first.

### Step 3 — the changes

**State on 2026-09-30:** every part below is built on the laptop, uncommitted and never run on a box (`bot/BUILD_LOG.md` entries of
this date, DECISIONS 75–82); the review of this date found fourteen things and all are fixed (DECISIONS 82). What remains needs the
server — step 4 — or the user: the per-lane v1 probe, the scorer's tercile export, the go at each phase (node1's quota was raised to 5 TPS on 2026-10-01 and is in every config).

**A. Send path** (the largest expected share of the gap):
- Keep every relay connection warm: Helius Sender's `/ping` whenever the lane has been idle for more than 5 seconds (its
  own guidance; the trial's sends were 30 to 80 seconds apart and never pinged), open connections at startup, node1's
  QUIC connection with keep-alive plus reconnect-and-retry inside the send (the trial lost every other node1 copy). —
  **Built 2026-09-30 on the laptop (DECISIONS 78, `bot/src/relay/warm.rs`):** Sender pinged at start and after 5 s idle on
  pooled connections, quinn keep-alive on the QUIC lane with one retry inside the send; the keys are config rules.
- Dispatch all copies of an intent at once. Today each copy passes two thread hand-offs and each lane waits for the
  previous reply before sending. — **Built 2026-09-30 (DECISIONS 77, `bot/src/relay/mod.rs`):** one hand-off, one task per
  copy, wire and reply stamps per copy in `relay_log`, the relay on its own thread; one rate bucket per relay shared by its
  lanes since the review (Jito's limit is per IP, DECISIONS 82).
- Four to six independent paths per intent, one copy each, all under the intent's one durable nonce so only one can
  land: Helius Sender Max in the region nearest the slot's leader; Helius Sender SWQoS-only; node1 over warm QUIC with a
  raised quota; Jito as a bundle; one or two of the other relays the target pays, after checking their access terms.
  Each path carries the fee its relay expects. — **Built 2026-09-30 on the laptop (DECISIONS 79, `bot/src/burst.rs`):** six
  paths (node1 QUIC, Sender Max at the leader's region, Sender SWQoS-only, a Jito bundle, Sender Max fra, the plain tipless
  RPC send) from the engine's `landing.burst` table, off by default (`landing.burst_buys`); the other relays the target pays
  (nozomi, bloom, …) are not in: their access terms are unchecked. node1's quota is 5 TPS since 2026-10-01 (the user asked node1; configs updated).
- Choose the Sender region per slot from the leader schedule (seven regions: slc, ewr, lon, fra, ams, sg, tyo). — **Built
  2026-09-30:** `bot/scripts/ops/leader_regions.py` (daily, `getClusterNodes` + IP geolocation → the nearest Sender city)
  plus `getSlotLeaders` every 30 s in the bot (`bot/src/leader_map.rs`); the leader copy falls back to fra and is dropped
  when it would duplicate the fixed fra copy, and outside fra takes its own Helius tip account so it is never the fra copy's
  bytes (the review of 2026-09-30, DECISIONS 82: two copies of one signature are refused before the send). First run and
  first measurement on the box (`bot/config.burst.json`; its nonce pool is filled there, runbook §12 step 0).

**B. The transaction:**
- Compute-unit limit sized to the measured use plus a margin (today 140,000 for about 78,000 used), and the
  loaded-accounts-data limit set; the same lamports then buy roughly 40 to 75% more priority. Measure both first in the
  SVM harness, on both token programs. — **Built 2026-09-30 on the laptop (DECISIONS 80; corrected by the review, 82):**
  buys and sells can go out as the v1 envelope (`landing.envelope`, `landing.sell_envelope`), but **legacy is the default and
  the shipped value**: v1 is opt-in and a live run needs every lane's relay to record `accepts_v1: true` from the box's
  per-lane probe, since no relay's acceptance of a v1 transaction is known yet; CU
  limits 105,000 / 81,000 / 127,000 = 1.33 × the harness's measured use, above every landed trial transaction's own
  use; the loaded-data limit measured on our landed trial transactions from the chain
  (`bot/scripts/analysis/loaded_data_size.py`, `bot/plan_2026-09-30/loaded_data_size.md`): Token-2022 12,943,360 B,
  legacy Token 11,665,408 by a swap estimate (no legacy-Token trial buy exists; verify on the first). Still for the box:
  whether every relay lane accepts a v1 transaction, and the harness's own T-B1 floor search.
- Priority fee from Helius's fee estimate for the coin's bonding curve, plus a premium read from the lead's expected
  contention in the scorer's hints. Rules come from the engine file, not constants. — **Plumbed 2026-09-30, OFF
  (DECISIONS 80, `bot/src/fee_rule.rs`, engine `landing.priority_fee_rule`):** the estimate is asked for the pump
  program (a new coin has no fee history), off the hot path as a kind-5 record; the premium keys on
  `bot_hints.contention_tercile`, which the scorer must first emit (its own repo). Turn on only after the per-tercile
  join of his fills; the shipped premiums are provisional.

**C. Feeds, Helius only:** — **Built 2026-09-30 on the laptop (DECISIONS 75, `bot/src/streams/merge.rs`, `bot/src/ingest/`):**
- Act on whichever copy of a trigger arrives first, pre-confirmation or LaserStream. — built: the first sighting decides,
  the second writes a `duplicate_feed` line with its lead.
- Remove the 0.5 ms merge hold for trigger frames (`bot/src/streams/merge.rs:84`); keep ordering only for the recorder. — built.
- Remove the node1 Tx Stream code (`bot/src/streams/udp.rs` and its wiring); node1 stays as a relay. — built: the file is
  gone and the config key is refused by name; old recordings with the retired stream are skipped with a warning.

**D. The decision thread:**
- Replace the whole-book JSON written before every send (`bot/src/runtime/build.rs:217`) with a small append of the new
  intent; the crash rule still holds. — **Built 2026-09-30 (DECISIONS 76, `bot/src/runtime/journal.rs`, `bot/src/writer.rs`);**
  the review made the journal's truncation conditional on the snapshot landing (82).
- Precompute each coin's addresses when the coin is first seen and keep message templates ready, so only amount, minimum
  out, nonce and tip change before signing. — **Built 2026-09-30 (76, `bot/src/coin_addrs.rs`):** zero address derivations on
  the acted trigger path, measured by a unit test.
- Move paper arms and logging off the decision thread; pin it to an isolated core. — **Partly: paper arms and the four logs
  moved to side threads (76, `bot/src/paper_thread.rs`, `bot/src/writer.rs`); the isolated-core check and the complement
  masks are not built (`bot/BUILD_LOG.md` 3D, left open).**

**E. Decisions and guard** (the money levers, held-out, `docs/PLACEMENT_LEVERS.md` §1):
- Weight the list toward contested leads and drop the least-contested third, which never clears the bar at any speed. —
  **Not started: a `scorer/` change (`bot/facts/scorer_changes.md` §14, the contention tercile export the bot already reads).**
- A per-lead guard: count the lead's own side wallets in the reference price, and admit one other buyer ahead on the
  most-contested third, where that fill still pays +0.117 per SOL held out. — **Plumbed 2026-09-30 on the laptop, OFF
  (DECISIONS 81, `bot/src/guard_rule.rs`, engine block `landing.guard_rule` in all six files, config
  `landing.guard_rule = "tight" | "per_lead"`, `tight` in every shipped config = today's floor to the byte):** `per_lead`
  projects the lead's `side_sol_p50` (registry, capped 5 SOL) and, on the high contention tercile only, one stranger at
  the lead's `expected_g_sol_p50` (capped 5 SOL) before the quote and the floor; the tercile comes from the scorer's
  `bot_hints.contention_tercile` / `contention_share` (a required scorer export, `bot/facts/scorer_changes.md` §14; a
  lead without one is never widened). Not to be set live before the archive replay against the P2 rows of
  `research/docs/study_final/results/21_placement_levers/RESULT_arrival_by_tercile.md` (`bot/BUILD_LOG.md` 2026-09-30).

**F. Program parity with the target's:** compare instruction by instruction with his router
(`research/docs/verified/target_system.json`). His landing speed comes from the transaction and the send path, not
from program code; the landing-relevant parts are the compute limits per route and the account list. His breadth —
other quote mints, LaunchLab, PumpSwap buys — stays out until the narrow version clears the bar (CLAUDE.md §4 and §7).
Any program change needs the user's cold key for the upgrade. — **Written 2026-09-30, documentation only
(`program/PARITY_2026-09-30.md`): no program change is proposed, so nothing needs the cold key; the levers are all
transaction-side and already engine or template keys.**

### Step 4 — test without SOL

Unit and SVM tests; a shadow run on the new server with the full feed set; the probe numbers from step 2 re-measured
after steps 3A to 3D. Added 2026-09-30: the per-lane v1 probe (a stale-nonce copy through every lane, no SOL) that fills
`relays.<name>.accepts_v1` before any config selects v1; the nonce accounts created on the server (runbook §12 step 0);
the SVM harness on a recorded burst intents line; the isolated-core check.

### Step 5 — live, only on the user's approval

The most-contested third of leads, 0.01 to 0.05 SOL per position. Pass: position 1 or 2 on at least 24% of sends, with
the median landing position at 113 or fewer transactions behind the lead. Stop: under 13% after 50 sends.

## Expected effect, in milliseconds

Estimates for planning, to be replaced by step 2's measurements. Needed: about 15 ms to reach the bar on the
most-contested leads (landing position 175 → 113), about 30 ms to match the target (175 → 64), at about 4 transactions
per ms of block time.

| change | expected gain | basis |
|---|---|---|
| decision thread: book write, precomputed addresses, merge hold | up to about 1 ms | measured: the whole in-box path is 1.0 ms |
| warm relay connections | about 3 to 8 ms on sends that found a cold connection | inferred: one to two extra round trips of 3.6–3.9 ms |
| server in Frankfurt instead of Nuremberg | about 2.5 ms per loop | measured round trips vs a vendor figure |
| pre-confirmations acted on first | 7 to 9 ms on the triggers they deliver first; about 2 to 4 ms averaged | measured, decision 70 |
| four to six independent paths | about 5 to 15 ms | inferred: relay answers ranged 4–42 ms and no relay wins more than a quarter of his fills |
| relay region chosen by the slot's leader | 0 to tens of ms, on slots led from outside Europe | unknown until step 2 |
| priority per lamport, compute limits | wins more ties among queued transactions; not a time gain | Agave's scheduler |
| Jito bundles | not faster; they allow a higher bid that costs nothing when it misses | Jito docs |

The expected total of the rows with an estimate is about 13 to 30 ms, plus whatever regional routing adds.
