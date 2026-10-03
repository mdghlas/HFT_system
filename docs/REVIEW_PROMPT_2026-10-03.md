# Whole-system review — the prompt for a fresh session

Paste everything below the line into a new session started in `/home/mdghlas/HFT_system`.

---

You are starting a whole-system review of HFT_system, the pump.fun copy-trading system in this directory. The goal is
the most edge we can get: be at least as good as the reversed target wallet (about +8.1% per SOL net, CLAUDE.md §1).
Your job is to attack the system, not to admire it — find what is wrong, out of sync, unmeasured or slower than it
must be, prove each finding, fix what is routine, and hand me the decisions that are mine.

Use a workflow (multi-agent orchestration) for the independent reviews below: one reviewer per attack surface, each
given the code paths and the measurements — never the author's conclusions — plus a second agent that tries to refute
every finding rated high before it counts. Keep the agent count sensible for the token budget; depth over breadth.

## Read first

1. `CLAUDE.md` (the rules; §8 is how the system runs from A to Z), `docs/HOW_IT_WORKS.md` (the plain version),
   `docs/PROJECT_MAP.md` (every component), `docs/TUI_SPEC.md` (the operator console, designed, not built).
2. `docs/NEXT_SESSION.md`, `docs/SHRED_FEED.md`, `docs/DECISIONS.md` 67–92 (the newest wins; 91 and 92 are
   2026-10-03), `docs/TRIAL_REPORT_2026-09-22.md`, `docs/PLACEMENT_LEVERS.md`, `docs/TARGET_WALLET.md`.
3. `program/SPEC_CORE.md`, `bot/SPEC.md`, the scorer's `README.md` ("Wallet gates") at `scorer/` (= `~/pump_scorer`,
   its own repository).
4. The 2026-10-03 evidence: `bot/facts/feed_lead_2026-10-03/RESULTS.md`, `bot/facts/list_audit_2026-10-03/`.
Then map the system **from the code**, not from these documents; where they disagree, the code and the measured data
win and the document gets corrected.

## Rules that do not bend

- No SOL spent, no transaction sent to mainnet, no program deploy, no key printed or committed (`.env`,
  `scorer/.env`, hot keys). No commit or push unless I ask. Nothing under `research/` deleted; `study_archive/` is
  read-only.
- Work on the box when one is reachable (`ssh hft-fra`, TeraSwitch Frankfurt — it may not be set up yet); otherwise
  the laptop limits of CLAUDE.md §7 hold: 3.7 GB, one heavy job at a time, `cargo … --jobs 2`.
- Every claim tagged [measured] with its file, [doc], [design] or [pending]. A finding counts only when it is
  reproduced: a failing test, a replay of recorded frames, a measurement, or a line of code with the input that breaks
  it. Do not search wide for confident noise — few declared hypotheses, derive and confirm on separate data.
- Correct me when a request of mine departs from what was measured. Ask me only about SOL, deploys, keys,
  repositories, deleting research, and the go at each phase boundary; decide the rest and log it in
  `docs/DECISIONS.md`.

## Attack surfaces

**A. The streams and how they stay in sync** (`bot/src/streams/`, `bot/src/ingest/`, `bot/src/clock.rs`,
`bot/src/main.rs`). One decision per signature across pre-confirmations, decoded shreds, raw shreds and LaserStream;
only the backbone moves the slot boundary, voids windows on a gap, feeds the stall watchdog; no feed can block
another (bounded queues, own threads); list reloads reach every feed and mutes survive them; the decoded feed's
4,000-message backpressure close; reconnects mid-trigger; the pre-confirmation filter (signer list, buy/launch marker
accounts, excluded programs, every region, `failed: false`) — does it drop anything the bot acts on? What status do
BAM frames carry today, and what does the outcome rule then cost us? Is the rate-based mute right? Credits per feed
per day at today's list.

**B. The hot path** — trigger seen to copies handed off (`detector/`, `decide.rs`, `runtime/build.rs`,
`templates/`, `burst.rs`, `landing.rs`, `relay/`). What runs on the pinned core; every allocation, lock, syscall,
log write or blocking call on it; the first-batch signing; the nonce lane. Measure it with a replay of recorded
frames, per stage, at p50 / p99. The trial measured 1.0 ms; find what is left.

**C. The decision and the money rules** (`decide.rs`, `engine_json.rs`, the six `bot/engine/*.json`, `risk`, exits).
Every rule that moves money must come from the engine file, never a hand-typed constant. The guard rule; lane W's
guard gap (a lead that already holds the coin passes our token-balance guard even when its new buy failed — compare
the target's lamport-balance guard); lane C launches with and without a dev buy; holder-reward, Mayhem and cashback
coins; flip / hold5 exits; caps, loss stop, failed-fee meter, KILL / HALT, the credit stop; what happens to an open
position on a crash or restart.

**D. The program** (`program/`). The guard's semantics and cost against the target's program
(`program/PARITY_2026-09-30.md`); the sell paths; error codes the bot maps; whether any change is worth a redeploy
(that is my decision; bring the evidence).

**E. The relays and the send path** (`bot/src/relay/`, `config.burst.json`, `FINAL_MATH_ENGINE_L1.json`). 35 paths
per buy, only one can land (one nonce): warm connections, per-relay and per-group rate buckets, tips and minimums
(re-read every vendor page — they change), the v1 envelope gate (`accepts_v1`), duplicate signatures, the
leader-region choice, timeouts and errors, cost per intent. **Build the stale-nonce probe tool** (a copy every relay
accepts or rejects without it ever landing) — no live run before every lane has been probed with it.

**F. Position book, exits and recovery** (`book.rs`, `runtime/live.rs`, `writer.rs`). Booked from the chain, never
from the send; the own-transaction feed; nonce advance and reclaim; the journal; a restart with positions open.

**G. The scorer and the list contract** (`scorer/src/score.rs`, `registry.rs`, `report.rs`; the bot's `list.rs`).
The new listing requirements (`undecodable`, `no_motion`, `not_leader`, DECISIONS 92) — re-run the dry run on the
latest saved state and check the refill; dormancy; the bot's 2-hour list age stop (the scorer must run); the 500-entry
cap against the pre-confirmation signer cap (500) and the decoded feed's (5,000); roles and classes mapped to the
engine's classes; `bot_hints`; the scorer sees successful transactions only; `--dev-trigger-no-buy`; holder-reward
launches credited to the launcher. Is the list selecting what the study says pays?

**H. The server and its location** (`deploy/`). TeraSwitch Frankfurt (AS20326) against every endpoint we use
(Helius Sender, LaserStream, `beta.helius-rpc.com`, Jito, node1, Nozomi, bloXroute): measure round trips from the box.
Isolated cores (`isolcpus`, `nohz_full`, IRQ affinity), CPU governor, chrony, sysctl (`net.core.rmem_max` for
shreds), the systemd units' limits and paths (they assume user `hft` at `/home/hft/HFT_system`), disk for frames
(~1.85 GB/h), what a reboot does.

**I. Configs and operations.** Make the missing live config (the 35-path send and the three feeds) and pass it
through `check-config`; list the trial-era configs to retire (propose, do not delete); credit budgets for a day;
walk `deploy/VPS_RUNBOOK.md` §13 and `docs/NEXT_SESSION.md` step by step; fix `deploy/scripts/guard.sh` (still wired to
the swept trial key and the trial's folders).

**J. The operator console's specification** (`docs/TUI_SPEC.md`, not built). Check it against the system: every
pre-live check maps to a real command that works on the box, every monitor panel to an event the bot really emits,
every closing option to a real procedure; list the bot-side work it needs (a landing event on the metrics socket,
switches for the paper arms, the stale-nonce probe, acting before a result per lane) and anything in it that is wrong,
missing or not related to running the live system. Do not build it in this session; it is built in the code repository
after this review.

## Open items from 2026-10-03 to start from

- BAM pre-confirmation status today (`preconf_status_*` counters on the box) and, with it, whether the default outcome
  rule loses the pre-confirmation lead on BAM leaders (DECISIONS 91(q), (t)).
- `act_without_outcome` per source and per lane (BAM vs shreds, lane C vs lane W) — design it, measure it in shadow,
  bring me the numbers.
- The decoded feed's lead against LaserStream at the box, with two connections at once (`feed-lead --with-list
  --dump`); from the laptop it ranged from −1.4 to +9.7 ms by connection.
- No live config combines the 35-path send with the new feeds; no stale-nonce probe tool exists.
- The scorer changes are uncommitted and not running; the follow list on disk is from 2026-09-21.

## What to hand me

1. `docs/REVIEW_2026-10-03.md` (or today's date): findings ranked by what they cost in edge or money, each with its
   evidence, its fix and its status; then the measurements still owed on the box, in order.
2. Code fixes with tests, all three builds green (`cargo test` default, `--features laserstream`,
   `--features laserstream,live`) and `clippy --all-targets -D warnings` clean; the scorer's tests and clippy too.
3. `docs/DECISIONS.md` entries for what you decided, a line in `docs/STATUS_LOG.md`, `docs/NEXT_SESSION.md` updated.
4. A short list of the decisions that are mine, each with the consequence of each answer.

**You may modify `CLAUDE.md`** wherever it is stale or wrong, keeping its own rules: current state, the map and the
rules only; every claim tagged; the source file wins; history goes to `docs/STATUS_LOG.md`. Do not loosen any rule
about SOL, keys, deploys, repositories or deleting research unless I say so.
