# Next session — the box

> **2026-10-04 — FROZEN here. The queue continues in `~/SYSTEM_LIVE/docs/NEXT_SESSION.md`** (decision 99 there).

Read this page, then `docs/REVIEW_2026-10-03.md` (the whole-system review: what was found and fixed, the box's
measurements in order, the decisions that wait for the user) and `docs/DECISIONS.md` 94. Older context: `docs/PLACEMENT_LEVERS.md`,
DECISIONS 72, 73, 73a, 91, 92. Progress is logged in `research/docs/study_final/results/SESSION_LOG.md`.

## After the whole-system review (2026-10-04) — read this first

**State.** The review's fixes are on the laptop, uncommitted, never run on a box (bot tests 613 / 567 / 557 after decision
97, clippy clean on the three builds; the scorer 384). The box (TeraSwitch Frankfurt) is not set up: `hft-fra` does not resolve. The scorer is
stopped; the follow list on disk is from 2026-09-21, and a bot started on it now buys nothing (the list's age is counted
from the scorer's own write time).

**What is new and ready for the box:**
- `bot/config.live_tiers.json` — the live config (the 35-path send + the three feeds, 0.05 SOL a position, the spend
  gates proposed in the review §5.7) — and `bot/config.shadow_live_tiers.json`, its shadow twin (same decisions, same 35
  copies built, nothing sent). The twin carries the live config's `ops.hot_core`: it runs BEFORE the live bot, never
  beside it (a per-core lock refuses a second bot on the core).
- `hft-bot probe-lanes` — the stale-nonce probe. **No live run before every lane has passed it.**
- `deploy/VPS_RUNBOOK.md` rewritten for the new box (A: set-up; B: before every run; C: the probe);
  `deploy/scripts/guard.sh` rewritten; `deploy/scripts/close_out.sh` for the end of the trial.
- The bot decodes Padre again (it had decoded none since about 2026-09-21: Padre's 1% fee form).

**On the box, in this order** (`docs/REVIEW_2026-10-03.md` §4; nothing before step 9 spends SOL except the nonce
accounts' rent in step 3, the user's go):
1. Set-up (runbook A): the tree, the directories, the isolated cores (`cat /sys/devices/system/cpu/isolated` must show
   the hot core and its SMT sibling — a live run refuses otherwise), chrony, the units, the builds and the three test
   suites, the scorer started (the user's go) so the list refills while the rest runs.
2. Round trips to every endpoint: `python3 docs/review_2026-10-03/HI_ops/rtt_probe.py --n 20 --config bot/config.live_tiers.json`.
3. The hot key and the nonce accounts (the user's go), then **the stale-nonce probe on every lane, legacy and v1**: fills
   `accepts_v1`, settles bloXroute's global edge, each lane's cold-connection cost (Jito's after idle), Nozomi's answers.
4. node1: settled by the user on 2026-10-04 — the minimum tip is 0.001 SOL (DECISIONS 95; our tips clear it) and the
   5 TPS is per region (DECISIONS 89). The probe cannot see a silent drop: node1's landing share in the first live
   window is the check.
5. The feeds (the Professional key): `feed-lead --feeds preproc,laser --with-list` twice at once with `--dump`; BAM's
   status from `preconf_status_*` in the first minutes of a shadow run.
6. A shadow window on `bot/config.shadow_live_tiers.json`: the in-box times (`in_box_first_us_hist`,
   `in_box_last_us_hist`), credits per feed per hour, the per-cell sightings (`sightings_first_by_cell`,
   `sighting_lead_ms_by_cell`, `sightings_false_by_cell`), mute rates per lead, Padre's decode share, LaserStream
   reconnects and channel drops, the list's size and age.
7. The hot-path harness on a box LaserStream recording (`bot/tests/hotpath_replay_timing.rs`, `--ignored`) and
   `perf trace` on the pinned thread; then decide whether signing moves off the pinned core.
8. The program's bytes: the first 11,736 bytes of `solana program dump 3yNH6T…` against the ELF's sha256.
9. Live, only on the user's go, after the review's decisions 1–7 are answered.

**Answered by the user on 2026-10-04 (DECISIONS 95, 96):** 0.05 SOL a position; node1's floor is 0.001 SOL; no class
is switched off — the scorer selects per lead (its own net per send at our arrival: the list's order, and a gate on
break-even leads); up to 3 positions at once, 8 SOL an hour of turnover, 0.15 SOL an hour of failed-copy fees, the 0.25
SOL loss stop; the landing pass line (step 5 below) is read on the middle and most-contested thirds of leads (the
landing report prints them first); the target's exit arms run as shadow arms in the live test.
**What the selection needs on the box:** the scorer's new build (copy `scorer/out_v1/state.json` aside before its first
start: the new checkpoint is not readable by the old build); a wallet is ordered and gated by its arrival score only
after 10 measured triggers, so the selection takes hold over the first day; `--arrival-gap` (113) is to be replaced by
the bot's own measured landing gap; side-wallet identities fill in as the scorer runs.
**Added 2026-10-04 (DECISIONS 97; `…/22_edge_only_selection/RESULT_addenda_F_to_I.md`):** the least size that does not
lose to fees is 0.08–0.105 SOL at the bar's arrival (0.02–0.045 if every send filled) — the 0.05 SOL test measures
landing and costs about 0.10–0.16 SOL per 100 sends; the shadow window and the live test also record lane-W triggers
skipped for age only as paper positions (`paper.age_out`): read them with `arms_report.py` against the archive's +0.09
at position 1 before any widening of the engine's 1–300 window.
**Still waiting for the user** (the review §5): the bids; the Helius plan and credit caps; the scorer's restart; commit
and push; **the first size meant to earn** once the landing test has a fill share (decision 97(c)).

**Corrections to the text below** (kept as written, superseded where they disagree):
- "Found 2026-10-02" item 1 (no probe tool): built. Item 3 (1 SOL per position): fixed in the configs. Item 4 (the
  guard): rewritten — and the old one could not KILL `bot/out_burst` at all, it did not "KILL the bot within a minute".
  Item 9: `deploy/scripts/close_out.sh`. Item 10's unwired error map: wired.
- "The shred tier" item 4: the scorer's listing requirements were committed on 2026-10-03 (`ed2a103`); the review's
  creator consistency gate is uncommitted; nothing is restarted.
- The trial budget (2.1M) has no decoded-shred line: +0.4–0.9M over 48 hours (review §3.10).
- Step 2 item 1 ("stamp every copy when it leaves the socket"): the wire and reply stamps are in the live `relay_log`; a
  shadow run has no relay, so its in-box figure is the two histograms above.
- Step 4 (6) "relay workers pinned off the hot path's isolated core": no config key pins them; set `CPUAffinity=` on
  `hft-bot.service` (the hot thread's own pin is not limited by it).
- "Expected effect": the "1.0 ms in-box path" was measured on 2026-09-22 with a 1 ms idle sleep and a 0.5 ms merge hold,
  both since removed, and before the 35-copy burst; today's figure is the review §3.6 (laptop) until the box measures it.
- Step 5's "most-contested third": see the user's decision above.

## The goal, in the user's words

Optimize the sending lane like the target wallet's "with your full capability", so that no gap remains that comes from
the send path, and bring our on-chain program to parity with his.

## Rules the user set on 2026-09-27

- **Streams:** Helius only — LaserStream and pre-confirmations; since 2026-10-03 also Helius shreds for the leaders the
  pre-confirmation feed does not cover (the user's instruction; decision 91, `docs/SHRED_FEED.md`).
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

## Added 2026-10-03: the shred tier — built on the laptop, to be measured on the box (`docs/SHRED_FEED.md`)

Pre-confirmations cover leaders with 49.55% of stake (Helius's own number, 2026-10-03). The shred tier sees every
leader. Both variants are built and off by default: Helius-decoded shreds over a WebSocket (`streams.preprocessed`,
0.1 credit a message, no purchase) and raw Shred Delivery over UDP with our own deshredder (`streams.shreds`, a
$1,000-a-month seat — **the user's spend**).

Two findings from running it on the laptop (`bot/facts/feed_lead_2026-10-03/RESULTS.md`):
- **No latency gain is established.** The decoded feed missed none of the processed WebSocket's transactions, but its
  median lead ranged from 1.4 ms behind to 9.7 ms ahead over eleven connection pairs; two connections to the same feed
  differed by a steady 4.5 ms.
- **A shred carries no outcome.** One listed wallet sent 3,209 buys in 110 s that never landed. So a shred copy is
  measured (`sighting` rows) and the decision waits for the first copy with a known outcome
  (`streams.act_without_outcome = false`); `true` is shadow-only. **[Superseded 2026-10-04, DECISIONS 98: the live
  config and its twin act on the first sight of every trigger, all four cells on.]**

On the box, in this order (`deploy/VPS_RUNBOOK.md` §13):
1. `feed-lead --feeds preproc,laser --with-list`, two processes at once with `--dump` — the decoded feed's lead
   against LaserStream, and whether connections differ at the box as they do from the laptop.
2. The shadow window on `bot/config.tiers.json`: `sightings_first_*` and `sightings_decided_later` (how often the tier
   showed a real trigger first), `feed_lead` (by how much), `sightings_unconfirmed` (false ones), and the
   pre-confirmation message rate with the new signer filter (`match_signer`) against the trial's 13–19 messages a second.
3. Decide from 1 and 2 (the user): the raw seat, and whether a shred copy may decide in a run that sends. If the seat
   is bought: the probe with `--check-blocks`, then `feed-lead --feeds shred,preproc,laser`. Ask Helius: how the
   seat's token is used, the source IPs, whether repair shreds are sent.
4. The scorer (DECISIONS 92, built 2026-10-03, uncommitted): wallets the gates would list are now also refused as
   `undecodable`, `no_motion` or `not_leader`; the two bots found on the list are out by those rules. It takes effect
   when the scorer is rebuilt and restarted on the box (`deploy/systemd/hft-scorer.service`, which already carries
   `--dev-trigger-no-buy`); restart only on your go. High-failure wallets are deliberately kept (they lead the most
   inflow); a failure audit by RPC is offered, not built.
5. Unchanged by all this: about 40 ms of the ≈ 50 ms gap to the crowd is after our send. The feed tier is the smaller
   part; the send-path probes below stay first.

## Found 2026-10-02 by the project map — settle before the box (read this first; `docs/PROJECT_MAP.md` §5, §6)

1. **Build the stale-nonce probe tool on the laptop.** No subcommand, binary or script sends a stale-nonce copy, and a
   shadow run opens no relay. Every "stale-nonce probe" below (the per-lane v1 check, the warm pools, Jito's idle cost,
   bloXroute's spellings, Nozomi's 429s) depends on it; without it the first real test of Nozomi, bloXroute, the Jito
   regions and the node1 regional hosts is the first live buy.
2. **The scorer runs through every bot run** (your go): the bot counts the list's age from its own load and stops new
   buys after `list.max_age_s` = 7,200 s; the laptop's list is from 2026-09-21.
3. **Lower `risk.max_sol_per_position`** in `bot/config.burst.json` (1.0 today) to the approved 0.01–0.05 SOL.
4. **Re-arm the cron guard:** `deploy/scripts/guard.sh` watches the swept key and the old folders; `bot/.guard.env`
   needs `SCORER_BASE`, or the guard KILLs the bot within a minute against a 3M cap; cron needs a sudoers rule.
5. **A real `keys.shadow_seed`** in every config used (`python3 -c "import secrets; print(secrets.token_hex(32))"`).
6. **The box's `.env` carries four keys**, `NOZOMI_API_KEY` and `BLOXROUTE_AUTH_HEADER` included; `check-config` does not
   check them.
7. **node1's tip floor:** 0.001 SOL (your 2026-09-20 word) vs 0.002 (its public page) — re-confirm.
8. **Copy `program/target/deploy/pump_copy_executor.so`** to the box for the SVM tests (sha256 `06e7cd8712c64cfcf8c7aef0…`).
9. **End of trial, before releasing the box:** drain, no open position, close the nonce accounts, sweep the hot key to
   your address, copy the run folders off. Frames run ≈ 1.85 GB/h; decide where they go.
10. **Design questions** (PROJECT_MAP §5): the side-wallet allowance `tight` turned off; the unwired error map
    (`classify.rs`); measurement work before the decision on the trading thread; paper arms running live; crash safety of
    in-flight intents.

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

**Relays and endpoints — BUILT 2026-10-01 (DECISIONS 83) in `bot/config.burst.json` and the engine's `landing.burst` (15 paths); the box measures it:**

| relay | today | the idea | quota and constraint |
|---|---|---|---|
| Helius Sender | built: Max to all 7 regions (fixed copies, rotated tip lists) + SWQoS-only fra + the leader-region copy as a SECOND copy into the leader's region (`on_shared_lane: second_copy`, DECISIONS 84) | **one copy to each of the 7 regions** (slc, ewr, lon, fra, ams, sg, tyo) during the probes and the first live round; read which region's copy wins per leader; prune to the winners | 50 TPS; the nonce makes extra copies free (only the winner pays); each copy needs a distinct tip account so signatures differ (10 accounts configured, the burst rotates them) |
| node1 | built: all five hosts (fra, ams, lon, ny, fra2), pins re-probed 2026-10-01 (**node1 rotated its Frankfurt certificate since 09-22**); since 2026-10-02 each region its own bucket of 5 TPS (fra and fra2 share Frankfurt's, DECISIONS 89) | **5 copies per intent, one per host**; up to five intents a second per region go out whole | **5 TPS PER REGION** (the user confirmed with node1 on 2026-10-02; `config.burst.json` updated) — the per-account question is closed |
| Jito | built: bundles only, in all eight regions (`jito_<region>` relays, each its own 1/s bucket; Dublin added 2026-10-02, DECISIONS 88); the plain Jito send stays for sells | **one bundle per region** (ams, fra, lon, ny, slc, sg, tyo, dub) | 1 request/s **per IP per region**, no auth at that rate; each region needs its own config relay (`jito_<region>`) so it gets its own bucket — the code buckets per config relay. A third intent within 2 s loses its Jito copies unless the user gets a higher limit (Jito's form) |
| Helius RPC, tipless | built as a burst path | keep | staked path when the fee ≥ the Priority Fee API's recommendation (VENDOR_FACTS 4.15) |
| Nozomi | built 2026-10-02 (DECISIONS 85, `docs/RELAY_FACTS.md`): nine direct regional hosts, API v2, `NOZOMI_API_KEY` as `?c=`, 17 tip accounts rotated, 5 TPS per region, `/ping` after 30 s idle | one copy per region per intent (Frankfurt sixth in the table) | the key must also be put on the box's env file; Nozomi warns that durable-nonce copies "may reduce landing on some paths" — measure |
| bloXroute | built 2026-10-02 (DECISIONS 86, 87, `docs/RELAY_FACTS.md`): plain-text submit with the fastest documented options, `BLOXROUTE_AUTH_HEADER` as the Authorization header (in `scorer/.env` on the laptop; the box's env file still needs it), 17 tip wallets rotated, six relays on ONE shared bucket of 60 copies per calendar minute (the account's measured free tier), **three paths in the table** (germany, global, amsterdam) | 20 intents a minute inside the budget; a higher tier raises `rate_limit_per_minute` and the path count | the header on the box; watch `rate_limited` on the bloXroute lanes in the shadow run |
| missing vs the target | — | the smaller ones (LandXXx, J4cL8c22, Sp1x, ste11), together under 4% of his wins each | not worth their access terms yet |

Rules for the burst: paths are sent in priority order (leader-region copy first, extras last) so a quota drop always hits the
least valuable copy; three intents inside two seconds go out whole on Sender and node1 and lose only Jito on the third.

**The send path's warmth and hand-off — BUILT 2026-10-02 (DECISIONS 88), unmeasured:** every HTTP lane keeps
`relays.<name>.warm_connections` connections warm (default 2; fra Sender 3; bloXroute 1) — that many pings at once per tick,
one per HTTP/1.1 connection — so a second copy on a lane (the leader second copy, or two intents inside one round trip) never
pays a handshake inside the send; the relay runtime has `landing.relay_threads` workers (`config.burst.json` 2; on 48 cores
try 4); the copies are signed and handed off in two batches (`landing.burst_first_batch` 7: node1 fra, the Sender leader
copy, Sender fra, SWQoS, Jito fra, Nozomi fra, bloXroute germany leave ≈ 0.8 ms before the other 28 are signed); the HTTP
request timeout is 2 s; the bloXroute URL carries both spellings of `skipPreFlight` / `useStakedRPCs`.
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
the SVM harness on a recorded burst intents line; the isolated-core check. Added 2026-10-02 (DECISIONS 88), all from the
same stale-nonce probes and the relay log, no SOL: (1) **the warm pools** — per lane, the `kind: "ping"` lines' `rtt_us`
must settle at the path's round trip after the first tick (the first tick carries the handshakes), and no copy's `rtt_us`
may carry a handshake while the lane is warm; two copies inside one round trip on `helius_sender_fra` both warm; (2) **Jito's
cold cost** — a stale-nonce bundle after idle gaps of 5, 30, 60, 120 and 300 s per region: the gap after which `rtt_us`
jumps is Jito's idle close, and decides whether a `ping_path` / `ping_method: HEAD` on the bundle host is worth probing
against the 1 req/s; (3) **bloXroute** — a 400 on the first plain-text send means the server refuses one of the two
parameter spellings (drop the curl sample's); the rate-limit reply's `count` after the warm ticks says whether `HEAD /`
costs a credit (then `warm_connections` stays 1 or the ping goes); (4) **node1's tip floor** — the user re-confirms 0.001 SOL
with node1 (its public page shows 0.002 on the entry tier); under a 0.002 floor the node1 paths need a 2.0M-lamport tip or
are wasted; (5) **Nozomi** — nine regional copies of one intent that differ by tip account: watch for 429s whose body names
spam on any `nozomi_*` lane in the shadow run; if seen, fall back to the same bytes to every region (one signature, one lane
name in the report) or fewer regions; (6) **threads** — `relay_threads` 2 vs 4 on the box: the spread of `wire_mono_ns`
across the 35 copies of one intent (first to last) is the number to compare, with the relay workers pinned off the hot
path's isolated core.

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
| pre-confirmations acted on first | 7 to 9 ms on the triggers they deliver first; about 2 to 4 ms averaged | measured, decision 70 (every frame in the trial reported success). If BAM frames now carry status "unknown", as Helius's page says, they decide only with `streams.act_without_outcome`, and the default would lose this lead on BAM leaders (decision 91(t)) |
| shred tier on the leaders pre-confirmations miss | from the laptop −1.4 to +9.7 ms against the processed WebSocket, by connection; decides only with `act_without_outcome` | measured, decision 91(j) |
| four to six independent paths | about 5 to 15 ms | inferred: relay answers ranged 4–42 ms and no relay wins more than a quarter of his fills |
| relay region chosen by the slot's leader | 0 to tens of ms, on slots led from outside Europe | unknown until step 2 |
| priority per lamport, compute limits | wins more ties among queued transactions; not a time gain | Agave's scheduler |
| Jito bundles | not faster; they allow a higher bid that costs nothing when it misses | Jito docs |

The expected total of the rows with an estimate is about 13 to 30 ms, plus whatever regional routing adds.
