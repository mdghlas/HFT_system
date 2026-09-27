# Road to live

Everything between today (2026-09-19) and a system that trades real SOL. Every item carries what it is, where it is
specified, what it blocks, whether it needs the user, and a rough size. `[open]` = no basis in the tree; not a guess.

## 1. Where we are today

- **Program**: built and tested (11,736 B ELF, 30 host + 60 SVM tests, `program/SPEC_CORE.md`), **not deployed**.
- **Bot**: steps 1–3 done, 211/211 tests, one 1-hour shadow run clean and replay-identical (`bot/BUILD_LOG.md`);
  step 4 not started, `bot/EXIT_CRITERION.md` does not exist, the `live` cargo feature is literally empty (`bot/Cargo.toml:34`).
- **Scorer**: stopped since 2026-09-16 17:52, still version-0 blind; the bot reads a frozen archive list.
- **Engine**: 14 fail-closed keys absent and the whole `risk` block is 0, so a live BUY is refused by construction.
- **The one unanswered measurement in the study**: `landing.same_slot_share` and `index_gap_p50` are `null` in
  `FINAL_MATH_ENGINE.json`; **every measured edge assumes a fill inside the trigger's slot, and that has never been tested.**

## 2. The critical path

Ordered. The landing test (stage G) is the true gate: until it passes, every number downstream of it — sizing, the +8.1%
comparison, the GO verdict — is conditional, because every measured edge assumes a fill that has never been tested.

### Stage A — detector work owed before the 24 h run (work only, no user)
Without these the run measures a crippled detector and its gated rows are meaningless.

| item | what | source | blocks | size |
|---|---|---|---|---|
| PADRE-ROUTE-TIER2 | decision 47's `Route` grammar in `tier2.rs`, **with intent dedup by (fee payer, u16 nonce at ValidateNonce data[8..10]) applied before sizing** — without the dedup the position is ~2.5× the wallet's | `docs/DECISIONS.md:286-324`; `bot/src/detector/tier2.rs:609-614` | 11.9% of hot-buy edge (+16.2%) stays dark | a day |
| ALT-CACHE | address-lookup-table map below both tiers, miss = DISCARD, never a fetch, refreshed off-path by `getMultipleAccounts` (~2,880 credits/day); zero occurrences in `bot/src/` today | `docs/PHASE2_START_HERE.md:52-56`; `docs/DECISIONS.md:251-285` | pump mobile + the venue-blind case; the §11 cache-hit measurement | a day |
| AXIOM-SAFE-SUBSET | decision 50(d): anchor on the **lowest** pump-program index (`tier2.rs:538` still takes fixed `ta[5]`, measured FALSE); verify by `PDA(["bonding-curve", mint])`; publish a size only when the pump hop is `route[0]`; classify `0x2d/0x2e` as `non_sol_quote` | `docs/DECISIONS.md:363-390` | protect correctness — a lead sell read 33–300% too large fires a spurious exit on a live position; Axiom is 59.7% of hot buys | hours–a day |
| DRIFT-ALARM + DECODE-KIT + CALIBRATION | discards per terminal per hour over baseline, the bot writes the decode kit itself; calibrate on the **named** `non_sol_quote`/`unknown` counters, never the raw discard rate (one terminal moved 22% → 70% in an hour) | `docs/DECISIONS.md:343-362`, `:386-389` | the §11 discard row; an unattended run noticing a terminal going dark | a day |
| HOLDER-REWARD-FLAG-PARSE | read `is_holder_reward` from the `create_v2` arguments; `tier2.rs:471` parses `is_mayhem` from the same list and hard-codes this one to `None` | `docs/DECISIONS.md:436-444`; `program/SPEC.md:1033` | lane C entirely — 24 of 216 triggers in the 1-hour run | hours |
| NON-SOL-QUOTE-CHECK | count accounts in the 53 recorded `create_v2` frames; today's heuristic `ix.accounts.len() > idl_accounts` (`tier2.rs:473`) fires on 37 of 53 launches (70%), not credible | `bot/facts/trigger_funnel.md:135-137` `[open]` | up to 20 lane-C triggers/hour refused for nothing | hours |
| HOLDER-REWARD-FEE-TERM | is the 30 bps holder-rewards fee additive to the creator fee? `bot/src/wire/quote.rs` has no term, so `min_tokens_out` may be 30 bps optimistic on lane-W buys **already being made** | `docs/DECISIONS.md:445-447` | correctness of buys already in the paper book | hours |

### Stage B — step 4 of the build (work only)

| item | what | source | blocks | size |
|---|---|---|---|---|
| EXIT-CRITERION-FILE | `bot/EXIT_CRITERION.md` transcribed verbatim from SPEC §11 with the run's start stamp, **before** the run | `bot/SPEC.md:656-657`, `:690-705` | the run may not start without it (pre-registration) | hours |
| PAPER-ARMS | flip, hold5, flow cap-10, one-green-deferral, hold6 as `ExitSpecPinned` into the ONE §8.2 evaluator, same fills; plus §10.8's six tests and the default-size late-entry arm (paper only, never a live fallback — `DECISIONS.md:355-362`) | `bot/SPEC.md:526-582`, `:644-651` | the paired-exit-arms row — the reason the 24 h run exists | a day |
| REPLAY-JOIN | `hft-replay-join`: joins decisions + paper positions to the scorer's rows/tails; `--paired`, `--diff a b` | `bot/SPEC.md:652-655` | three of the eight gated rows cannot be computed at all | a day |
| SYNC-TEST | `program/svm-tests/tests/sync.rs` (feature `e2e`): every shadow BUY/SELL replayed into LiteSVM at its own slot; also pins `BondingCurve@82` (cashback) | `bot/SPEC.md:639-643` | the only proof a shadow-built transaction would land; may follow the run | a day |
| LASERSTREAM-COMPILE | `streams/laser` behind the feature, compile-only in Phase 2 | `bot/SPEC.md:743`, `bot/Cargo.toml:31` | the Phase-3 backbone; may follow the run | hours–a day |

### Stage C — the scorer (needs the USER's go to restart)
`bot/SPEC.md:691` makes a running, v1-capable scorer with `--record-triggers` an explicit **precondition** of the Phase-2
exit criterion; a frozen list with no tiers makes the class-mismatch and act-now rows meaningless.

| item | what | source | size |
|---|---|---|---|
| SCORER-1/2/3/4 (v1) | subscribe with `maxSupportedTransactionVersion: 1`; parse the `0x81` prefix and the v1 message; count empty bodies so the blindness can never recur | `bot/facts/scorer_changes.md` §1–4; `scorer/src/ws.rs:228-250`, `decode.rs:1029-1190` | hours each |
| SCORER-5/6 (GMGN) | split `GMgnVFR8` (thin pump proxy, 93.8% of gmgn curve trades) from `GMGNreQc`; add its `preconf.rs` row; widens `RouteHist` 12 → 13, so build the width-tolerant checkpoint reader **first** | `docs/DECISIONS.md:209-219`; `scorer_changes.md` §5–6, `:348-355` | hours–a day |
| SCORER-7 (consistency gate) | the gate in `wallet_gate`, thresholds exactly as RECOMMENDATIONS C.1 declares them (+0.067 vs −0.010 held-out) | `scorer_changes.md` §7; `scorer/src/score.rs:3686-3757` | a day `[open: the 50-trigger ring cap's effect]` |
| SCORER-8/9 (tiers) | the four tiers seen/probation/listed/act-now and the lower-bound key; **declare the demotion/hysteresis numbers in `DECISIONS.md` first**, then implement verbatim (C.6 calls its own row a design proposal) | `scorer_changes.md` §8–9 | a day |
| SCORER-10 (restart) | new `out_v1` dir, copy + sha256-verify the 468 MB `state.json` + registry from `study_archive/state`, rehearse the reader on the copy, start with an explicit `--credit-budget` above the carried 6,111,338 | `scorer_changes.md` §10 | a day — **USER: the go + a credit budget** |
| LIVE-LIST-HANDOFF | `paths.follow_list` still points at the frozen archive snapshot; nothing wires the bot to `out/follow_list.json`, and nobody owns the cross-process atomicity | `bot/config.example.json` | hours |

### Stage D — hostile review, then the run

| item | what | source | size |
|---|---|---|---|
| HOSTILE-REVIEW (W-C) | whole-system adversarial review before an unattended run; every prior review found blocking items (19 in W-A, 5+12 in step 2) | `bot/PHASE2_PLAN.md:41` | a day |
| SHADOW-24H | one process, one `out_dir`, both memguards, drops 0 outside recorded silences, RSS ≤ 512 MB, **extended never shortened until lane-W-hot paper positions ≥ 2,000** | `bot/SPEC.md:702-703` | **multi-day** — at the 1-hour rate (14 acted/h) 2,000 positions is several days, not 24 hours |
| PHASE2-REPORT | every gated row passed, every reported row in `BUILD_LOG.md` with n and SE | `bot/SPEC.md:698-704` | hours |

### Stage E — the machine (USER money, long lead time — order early)
**HELIUS-PRO**: `preconfSubscribe` (500 addresses, 10 credits/msg) and mainnet LaserStream are Professional-only
(`DECISIONS.md:183-185`). It gates only a *reported* row, so Phase 2 can pass without it — but then the pre-confirmation
hit rate, the number the whole entry design rests on, arrives untested in Phase 3.
**FRANKFURT-BOX**: 8 cores (2 isolated), 32 GB, NVMe, static IPv4, Ubuntu 24.04 (`BUILD_PLAN.md:44-54`), then ~a day of
setup (isolcpus/nohz_full, chrony, the scorer's cgroup) and a day measuring the §4 latency budget on the box, including
re-measuring Frankfurt's ~35% leader share ourselves (`STREAMS_AND_LATENCY.md:98`).

### Stage F — deploy (USER: SOL, approval, the cold pubkey) — hours
Generate the program keypair at deploy time; `solana program deploy --max-len 2× ELF -u m`, never `--skip-feature-verify`;
`set-upgrade-authority` to the cold pubkey with `--skip-new-upgrade-authority-signer-check`; verify with `solana program show`;
wire the real id over the config placeholder (`program/SPEC_CORE.md:352`, `program/SPEC.md:1225-1243`). Rent: the docs'
0.209 SOL is a 20 KB worked example; at 11,736 B and 5,080 lamports/byte it is ~0.13 SOL.

### Stage G — the landing test (THE gate; USER: SOL + approval) — hours to run, a day with the write-up
At ~0.01 SOL: the share of our entries landing in the trigger's own slot, and the index gap, written into the engine JSON's
`landing` block (`BUILD_PLAN.md:27-31`, `STREAMS_AND_LATENCY.md:85-87`). Failure fires C2 stop criterion 3 and the whole
position-1 arithmetic collapses. **Its pass criterion does not exist anywhere** (§5 q1). Needs E, F and H first.

### Stage H — the `live` feature (multi-day, the largest single block of work)
The feature is empty. It must gain: a real `Sender` with sockets to Helius Sender fra-sender and Jito Frankfurt, one copy
per relay per intent; the per-relay tip-account lists (absent from the tree — `validate_relays` refuses a live config
without them); the tip-tier reconciliation (his node1-era 1,100,000/1,000,000/110,000 lamports vs Sender's ~0.001 SOL
full-routing and ~0.000005 SOL stake-weighted tiers, never reconciled); the priority-fee model
(`fee = 5,000 × signers + ceil(cu_price × cu_limit / 1e6)`, with CU limits at 1.33× the measured 105k/81k/127k);
and the **sending half** of the sell retry ladder (`program/SPEC.md:902-962`, `bot/SPEC.md:489-513`).
Then hot-path pinning (`core_affinity`, `require_pinning=true`, the hand frame parser) — `bot/SPEC.md:718`, `:433-435`.

### Stage I — the numbers that make a live BUY legal (work, after shadow; risk caps are the USER's)
14 engine keys are absent, so every intent is `provisional` and a live BUY is refused by construction
(`bot/SPEC.md:356-367`). Four are **pure transcription of values already known** — `cu_limit_buy/sell/amm_sell`
(105k/81k/127k, `DECISIONS.md:167-171`), `deadline_offset_slots` (8), `classes[].tracked_min` (1 on W, 0 on C),
`min_trigger_lamports` (`scorer/src/engine.rs:7-9`) — **the cheapest high-value work in this document.** Four slippage keys
and two sell-retry keys need the shadow distributions **with the quantile declared before looking**. Two
(`lead_sell_lamports`, `creator_sell_lamports`) are money-moving numbers the bot hand-types as a provisional 500,000,000.
`priority_fee_lamports` is present but 0/0 — it passes the fail-closed check while silently under-tipping;
`failed_copy_budget_sol_per_hour: 0.0` breaches on the **first** failed send and drops every exit loop to slow cadence; and
the five `risk` caps are 0 in both files under `min(engine, config)`, a silent no-op rather than a loud refusal. Two blockers
behind all of it: the filled file **has nowhere legal to live** (`paths.engine_json` points into frozen `research/`), and
**"the engine owner" is not a person, a phase or a checklist** anywhere (`program/SPEC.md:1301`, `bot/SPEC.md:764`).

### Stage J — keys, money and the spend ladder (USER)
Hot key on the VPS only (mode 0600, learning-size funds — no ceremony, backup or rotation procedure exists); cold treasury
(no address, no sweep, no implementation — `bot/SPEC.md` names it zero times); **2–8 durable-nonce accounts created and
funded on chain** — buys have no blockhash lane at all and nothing in the tree creates them (`bot/SPEC.md:448`); the 100 SOL
bankroll (`BUILD_PLAN.md:61`); then the ladder, one go per rung: shadow → 0.01 → 0.05–0.10 → ≤ 0.75 → the study's size.

### Stage K — operations before anything runs unattended (work; the user picks the alarm channel)
`PROCESS-SUPERVISION` (no systemd unit, no auto-restart, no boot ordering) · `OUT-DIR-LOCK` (two runs already shared an
intent-id counter by accident) · `STATE-BACKUP` (`book.json`/`nonces.json`/`meter.json` are the only record of open
positions and in-flight nonces, and nothing copies them off the box) · `DISK-BUDGET` (~1.6 GB/h of WS frames + 5–14 GB/day
of LaserStream, 48 h retained, against a spec that says only "NVMe") · `CLOCK` (chrony named once, owned by nobody) ·
`ALARM-DELIVERY` (levels 1–4 reach the status line, the log and a Unix socket whose only client does not exist) ·
`KILL-SWITCH-DRILL` (specified, implemented, never proved to stop sending inside one slot) · `ORPHAN-SWEEP-FUNDED` and
`RESTART-RECONCILIATION` (the safety nets behind every lost intent; both only ever ran against a paper book on an empty key,
and their funded semantics are the **inverse** of what was tested) · `CREDIT-STOP-REARM`, `SCORER-DEATH-MIDRUN` and
`PAUSED-POSITION-BLEED` (all three end in "the operator…"; a paused position holds tokens with no timeout).
Sources: `bot/SPEC.md:485-518`, `:596-609`, `bot/facts/runtime_and_safety.md`, `docs/PHASE2_START_HERE.md:81-83`.

## 3. Not on the critical path

| item | what | source | when |
|---|---|---|---|
| HOLDER-REWARD-EXPLORATORY-ARM | the ~197,977 v5 rows the study dropped for a **recorder bug**, not for economics; position 1, coin-clustered SE, net of 0.1225 SOL | `DECISIONS.md:430-435` | must run **before** TB9H or that work may be wasted — a day |
| TB9H-CREATOR-VAULT | `creator_vault = PDA(["creator-vault", PDA(["holder-rewards", mint])])`; the ELF is untouched | `DECISIONS.md:445-447` | after the arm — a day |
| LANE-C-ACTIVATION-RERUN | re-run class C's step on the archive restricted to SOL-quoted, non-mayhem, non-holder-reward, **top-level** creates; if not separated from zero, lane C stays shadow | `program/SPEC.md:1301` item 8 | before lane-C live buys — a day |
| CASHBACK-CURVE-SEED + FOUR-MISSING-FIXTURES | pin `BondingCurve@82` at create (until then lane-C sells use the real curve at s+5); dump the cashback coin, a real inverted pool, a USDC pool, a <300-byte pool | `bot/SPEC.md:751-755`; `DECISIONS.md:186-188` | rides with the sync test — hours |
| T-M1-AMM-GATE | until it passes, a `6005` (graduated) position is exited **by hand** — graduation is normal and frequent | `program/SPEC.md:1301` item 7e | before unattended live — a day |
| PRECONF-RESUBSCRIBE | in-session re-subscribe on a list change (today: end the session, one honest gap every 900 s) + the `-32602` fallback | `bot/SPEC.md:761-764` | before the preconf feed carries a live entry — hours |
| TUI | `tui/` is a 4-line README; it is the only thing that would render an alarm to a human | `docs/ARCHITECTURE.md:119-127` | Phase 4 — multi-day |
| AMSTERDAM-FAILOVER | named in two documents, exists in no phase, no config, no cost line | `STREAMS_AND_LATENCY.md:95` | `[open]` |
| PROFIT-ACCOUNTING | nothing reconciles realised P&L against the on-chain balance, and "profit" is undefined for a sweep | `runtime_and_safety.md` §8 | before the treasury sweep — a day |
| PADRE-OPEN-FORMS | the four `Route` forms decision 47 leaves open — counted discards, recall lost, never a wrong size | `DECISIONS.md:318-324` | optional — hours |
| STALE DOCS | `ARCHITECTURE.md:72-79` and `program/README.md` still publish the superseded `buy_guarded` token-balance interface; `PROGRAM_AND_BOT_DESIGN.md` §5/§11/§13 superseded and still cited | `program/SPEC.md:1301` items 1–3 | hours — cheap, and agents read these as authoritative |
| LAUNCHLAB STUDY | re-decode his LaunchLab rows: does that lane earn or subsidise his +8.1%? 22.9% of our list's wallet triggers are there | `DECISIONS.md` 51(g) | assigned to **no phase at all** |

## 4. What the user must supply, and when

| what | when | why it cannot wait | cost |
|---|---|---|---|
| **Go to restart the scorer + an explicit credit budget** | before the 24 h run | SPEC §11 makes a running v1 scorer a precondition of the exit criterion | credits |
| **Helius Professional** | decision owed before the run; purchase before Phase 3 | preconf + LaserStream; without it the hit rate is never measured before the landing test | recurring money |
| **Frankfurt box** | order **now** — lead time is the risk, not the work | Phase 3 cannot start; the laptop never trades | money |
| **Deploy approval + cold pubkey + ~0.13 SOL** | start of Phase 3 | every live sell; the landing test | SOL |
| **Hot key, nonce-account rent, bankroll** | before the first live send | buys have no blockhash lane; nonce accounts must exist on chain | SOL |
| **The five risk caps** | before the first live send | all 0 today, and `min(engine, config)` makes that a silent no-op | a decision |
| **Relay tip accounts / endpoints** | Phase 3 | `validate_relays` refuses a live config without them | fetch + maybe a whitelist |
| **The alarm channel** (phone, email, webhook) | before any unattended live run | today alarms reach nothing but a log file | a choice |
| **Each spend-gate rung** | one go per rung | 0.01 → 0.05–0.10 → ≤0.75 → study size | SOL |

## 5. Open questions, ranked by how much they would change the plan

1. **The landing test has no pass criterion.** Every source says "a usable rate" or "the share… and the index gap" —
   no threshold, no sample size, no procedure (`STREAMS_AND_LATENCY.md:85-87`, `DAY5_EXECUTION_PLAN.md:165-167`).
   Declaring it after seeing the result is exactly the best-of-N failure this project's own rules forbid.
   **Write the criterion before the test runs.** If the test fails, C2 criterion 3 fires and the build stops.
2. **The spend ladder is guaranteed to lose money before it can prove the thesis.** Session 3 measured that only
   gated-hot entries of ≥ 3 SOL clear +8.1% after his 4.5%-of-entry landing cost, and the ladder caps at 0.75 SOL.
   Decision 39 item 6 acknowledges this; nothing says how long each rung runs or what result would end it.
3. **Nobody is awake when the bot trades.** Six or more specified states end with "the operator repairs / exits / re-arms".
   No operator, runbook, rota or escalation ladder exists, and the system is specified to run 24/7 in Frankfurt.
4. **BUILD_PLAN vs SPEC §11 contradict each other on the scorer**: `BUILD_PLAN.md:39-42` puts scorer changes in Phase 5;
   `bot/SPEC.md:696` makes a running v1 scorer a precondition of Phase 2. Neither document owns the conflict.
5. **Which list the 24 h run reads** — the frozen archive snapshot, or a freshly restarted scorer whose rings have decayed
   ~8× over the gap — and what a mid-run list change does to the join's denominators. Unstated anywhere.
6. **Two processes, 3.7 GB.** SPEC §11 wants the scorer (468 MB checkpoint, "nothing heavy beside it") running during the
   24 h shadow while the bot is capped at 512 MB RSS. Nobody has reconciled the pair, and the run assumes days of
   uninterrupted uptime on the box whose crashes are why the progress-log rule exists.
7. **Mid-run terminal drift.** Axiom changed twice and Padre once in one day. The decode kit is written automatically; no
   document says what the operator does mid-run, or whether a re-decode voids the window. Related: §11 gates discards
   against September baselines (`terminals.md:153-159`) while composition moved 22% → 70% in an hour — re-baselining is
   assigned to no step, and decision 45's "re-verify every layout before a shadow run" is a rule with no owner.
8. **Frozen slot clock under measurement.** The clock freezes with the streams, so every paper exit figure from the 24 h
   run inherits an assumption the wall-clock fallback will change before it is used (`bot/SPEC.md:756`).
9. **Axiom's 1.018× multicast inflation is a floor** only the preconf feed can measure (decision 50f), yet Padre's
   equivalent was treated as a condition of shipping — if Pro is deferred, 59.7% of hot buys go live unmeasured.
10. **The combined credit plan** (≈1M for the run + the scorer's budget above 6,111,338, on one key) is added up nowhere ·
    **nonce pool size and `reclaim_wait_slots`** are unsized and shadow is not required to output the `NoNonce` count.

## 6. Size, per stage

| stage | range | basis |
|---|---|---|
| A — detector owed | 3–5 days | 7 items: 4 at a day, 3 at hours; all specified, none exploratory |
| B — step 4 | 3–5 days | 5 items at a day or less; the sync test's LiteSVM compile is ~4 min at `--jobs 1`, ~1.1 GB swap |
| C — scorer | 4–7 days | 10 numbered items in `scorer_changes.md` §0, 2 of them a day each; the archive restart is a day of careful copying |
| D — review + run | 5–10 days | review a day; the run is **extended until 2,000 lane-W-hot paper positions** and the 1-hour run acted on 14 triggers |
| E — machine | 1–2 days of work, **vendor lead time unknown** | setup a day, latency measurement a day; ordering is not work |
| F — deploy | hours | one ceremony, documented step by step |
| G — landing test | hours to run, a day to write up; **plus the criterion, unsized** `[open]` | no procedure exists to size against |
| H — `live` feature | 5–10 days | the largest block: relay client, tips, fees, the sell ladder's send half, pinning — all from zero |
| I — engine keys | 1–2 days | 3 keys are transcription; 6 need declared quantiles off the shadow distributions |
| J — keys and money | hours of work; the ladder is weeks of **calendar**, not of work | each rung is a separate user go |
| K — operations | 3–5 days | 12 items, mostly hours, but the funded orphan-sweep and restart-reconciliation paths are a day each |

Serial total: roughly **five to eight weeks of work**, plus the box's lead time and however long the spend ladder runs. A and B can overlap; C is independent of both; H can start the moment the box is ordered.
