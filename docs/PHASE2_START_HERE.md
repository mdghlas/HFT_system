# Phase 2 — start here

## LIVE STATE — written 2026-09-20, read this first after any restart or compaction

**UPDATE 2026-09-22 — read `deploy/VPS_RUNBOOK.md` first: it is the operator sequence for the two-day Professional
trial (criterion §9, unsigned amendment), after the pre-flight audit (DECISIONS 68, BUILD_LOG 2026-09-21 23:12Z:
twenty fixes, 298/298 on the box). Hot key = the user's `SWATm6pT…` (2.5 SOL expected); the box waits for
`~/HFT_system/.env` (Pro key + node1 UUID). Configs: feeds (shadow, all regions) / probe (0.01 SOL) / live (1 SOL).**

**UPDATE 2026-09-21 16:15Z — the VPS is the live box; read this paragraph before the table.** netcup RS 2000
`hft@159.195.66.100` (`ssh hft-vps`, one multiplexed connection — the box rate-limits port 22). On it, under systemd:
`hft-scorer` + `hft-prices` (running since 15:29Z, the scorer moved from the laptop with its checkpoint; `--credit-budget
8.6M` lifetime = ~1.0M more at 36.8k/h — raise deliberately), and `hft-bot.service` (installed, NOT enabled; one bounded run
per `bot/.run.env`). **Keys on the box, never shown**: `~/.config/hft/keys/hot.json` → `3PQVgCLB4GPsCrSEFCWEVTJBK71t6xWgLf3Gr9x5E5ZW`
(hot, **0 SOL**), `program.json` → `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii` (the executor's id), `nonces/nonce0..3.json`
(pool pubkeys in `bot/config.live.json`). **Scripts** (dry by default, `--yes` to send): `deploy/scripts/create_nonces.sh`,
`deploy/scripts/deploy_program.sh` (hash-checks the ELF `06e7cd87…`, hands the authority to the cold key in the same run).
**Code**: the live position lifecycle is built and tested (`bot/src/runtime/live.rs`, DECISIONS 67, BUILD_LOG 16:05Z):
294/294 without `live`, clippy clean, release build on the box with `laserstream,live`. **Configs on the box**:
`bot/config.feeds.json` (shadow, preconf+laser+ws — needs the Professional key), `bot/config.live.json` (the landing
test; `check-config` OK), `bot/config.vps_smoke.json` (shadow, WS only, old key). **Nothing has been sent from the hot
key. The program is not deployed.** Waiting on the user: 3.5 SOL to the hot key, the Professional key, the deploy go.
The laptop now runs only the two target-wallet pollers. Session log: `bot/BUILD_LOG.md` (stamps are `date -u` now).

**Running right now (all detached; they survive this session dying):**
| what | how to check | notes |
|---|---|---|
| 24 h shadow run | `pgrep -f "hft-bot --config"`; `bot/out/shadow24h_20260920T084331Z/` | started 08:43:31Z, 86,400 s, pump-only WS, ~28.4k credits/h, own stop at 600k |
| scorer (v1-capable) — **ON THE VPS since 2026-09-21 15:29Z** | `ssh hft-vps systemctl status hft-scorer`; `~/HFT_system/scorer/logs_v1/scorer.stdout.log` on the box | systemd unit `deploy/systemd/hft-scorer.service`, `out_v1` moved from the laptop (checkpoint hash-verified), `--credit-budget 8,600,000` (lifetime meter; 7.59M spent at the move), **36.8k credits/h measured** (not 28.6k). The laptop no longer runs a scorer. |
| quote-price sidecar — **ON THE VPS** | `ssh hft-vps systemctl status hft-prices` | unit `deploy/systemd/hft-prices.service`; `~/HFT_system/scorer/prices/latest.json` on the box, 160 assets, ~5.4k credits/h |
| both memory guards | `pgrep -f memguard` | `memguard.sh 250` (rustc) and `memguard_procs.sh 900` (analysis scripts) |

**NEVER compile while those are recording** (`CLAUDE.md` §7). Combined burn ~62k credits/h against the user's ~2M Pro balance.

**Two traps when checking these, both hit on 2026-09-20.** (a) `pgrep -f "hft-bot --config"` **matches any shell whose own
command line contains that string** — including a watcher script or the very command asking the question, so it reports
"up" for a dead process. Confirm with `ps -o pid,etime,rss,args -p <pid>` and watch the real binary's PID, not a pattern.
(b) **File mtimes on this box are local (UTC+3); run start times are UTC.** Comparing the two directly is what produced
the "3.5 hours in" error when 39 minutes had passed. Take elapsed from `ps -o etime`, never from a mtime minus a UTC start.

**Background analyses — BOTH LANDED AND VERIFIED 2026-09-20 ~11:20–11:35Z. Written up as DECISIONS 57 and 58.**
- `bot/out/analysis/tail_landing.{md,json}` → **decision 57. ADOPTED: relax `deadline_slot` to `trigger_slot + 1`** — in practice `landing.deadline_offset_slots` **stays at 8**, which resolves decision 56(c): we do NOT tighten it to `trigger_slot`, and `min_tokens_out` adjudicates everything inside it.
  The quiet trigger slot is a **clock effect**, not disinterest: in the tail band, quiet triggers draw the same S+1 flow ordinary triggers draw inside their own slot (ratio 1.00; 88% see an S+1 buy against 48% early in the slot). Next-slot fill there is **+0.0568 ± 0.0069**, replicated +0.0523 ± 0.0074.
  **Why the pooled null (−0.0008 ± 0.0022) does not block it** — an interim reading of mine said it did, and the verification overturned that: the pooled arm measures a *random* trigger, but a relaxed deadline only fires when we **could not make slot S**, and with roughly constant latency that is decided by how much of the 350 ms remained — i.e. it **self-selects into the tail band**. `txi_frac` being unknowable at send time is therefore not an objection: missing slot S selects the band for us.
  Conditions carried: +0.057 is the ***first***-in-S+1 value (last in S+1 is **−0.0237**, so the tip buys the front of S+1, and which end we land on is a landing-test question); `min_tokens_out` stays the only executable selector; **this adds HIT RATE, not edge per SOL** — do not raise the expected edge anywhere on it.
- `bot/out/analysis/slippage_position.{md,json}` + `slippage_choice.json` → **decision 58**. One buyer ahead costs **525.6 ± 8.3 bps**; cross-checks to the study's own fill-position decay within 3–4%. Prior for `landing.buy_slippage_bps` = **25**, tie set {1, 25}, ceiling 300. **Still a prior, not the key** — SPEC §4.5 line 797 requires the shadow distribution; what 58 fixes is that the declared quantile must be a LOW one.

**Waiting on the USER:**
1. **Signature on `docs/LANDING_TEST_CRITERION.md`** — the approval line at the foot of the file, authorising rung **L0**: up to 600 round trips of 0.01 SOL, **at most 2.5 SOL consumed**, fund the hot key with ~3 SOL. It is a pre-registration: signing locks the thresholds before any SOL is spent so no number can be chosen after seeing the result. **Corrected 2026-09-20 before signature** — §7 still failed a rung at the *benchmark* (`LB < 0.081`) while §4 gates on *profitability* (`LB > 0`), and §5 repeated the "break-even" mislabel; both now match the decided rule. Read §5 (wall clock: 45 h/rung at the live act rate, 200 h hard abort), §6 (the SOL), §7 (what a failure retires) and the stated prior before signing.
2. Order the **Frankfurt box** (longest lead time, blocks all of Phase 3).
3. ~~The **cold key's PUBLIC key** for the deploy.~~ **SETTLED 2026-09-20.**

**THE PROGRAM UPGRADE AUTHORITY IS `tnt9zzuWTGSUKgEhUvWuh8GFTQLYHLsrfnE795m8YPt`** — confirmed by the user, who holds the private key. This is the value `solana program deploy --upgrade-authority` / `set-upgrade-authority` uses, and it never changes without the user saying so. Validated: 43 chars, valid base58, exactly 32 bytes, **on the ed25519 curve** so it can sign (hex `0d44800c6ae43d6608095c9332b53104d673baa09900cf8e95ebaab5945958e3`). `getAccountInfo` returns `null` — the account has never transacted, which is normal and expected for a cold wallet and is **not** a blocker. Full reasoning: `docs/DECISIONS.md` 60.
   *Optional one-liner at deploy time, no longer a gate:* `solana sign-offchain-message` from the cold key (costs nothing, no transaction, key stays cold) verified against this pubkey catches a **transcription** error in the 43 characters, which is a different risk from key possession and the only one still open. The user's call whether to run it.
4. Whether to **extend credits** past this run, and whether to ask Helius for a second API key on the same account so pre-confirmation is metered separately.

**Owed, in order (see `docs/PHASE_AUDIT.md` §4 for the full 17-step sequence):**
1. From THIS run when it ends: the **14 engine keys** (`keys_missing`, every intent is `provisional: true` until they exist), the **per-terminal drift baselines**, the **paired exit arms**, the **trigger-age distribution** (`recv_mono_ns` → decision) that sets decision 56's millisecond budget, and — added by decision 57 — the **joint distribution of arrival phase within the slot × realised fill position**, which is the only way to set `landing.next_slot_ok_after_ms`.
2. **`landing.max_trigger_age_ms` does not exist in the bot** — decision 56's off-chain send gate is NEW WORK; `recv_mono_ns` is stamped but nothing gates on it.
3. W-C: hostile whole-system review (the user wants this on a Fable reset), then Phase 3.

**Decisions made today that supersede older text**: 43–58 in `docs/DECISIONS.md` (note: the second "55" was renumbered **54b**, so references to "decision 55 = the target's fill position" still resolve). The load-bearing ones: **44** (pump-only WS), **47** (Padre + mandatory dedup), **50** (Axiom never changed format; its new hops are non-SOL-quoted), **52** (holder rewards are ordinary; the flag is a parse gap), **53** (tip constants are stale provider state), **55** (the target is the next buyer behind his trigger **86.5%** of the time — position 1 is reachable), **56** (three-layer entry guard; an on-chain millisecond deadline is impossible), **57** (relax to `trigger_slot + 1`; resolves 56(c)), **58** (`buy_slippage_bps` prior 25, declare a LOW quantile).

---

## The 2026-09-19 entry (kept)

Phase 1 is complete and unchanged: `program/` builds (`pump_copy_executor.so`, 11,736 B), 30 host + 60 SVM tests green
against the real pump.fun / fee / PumpSwap binaries; binding spec `program/SPEC_CORE.md`. **Not deployed** (needs the
user's approval, ~0.06–0.1 SOL reclaimable rent, the cold key's PUBLIC key as upgrade authority); the deploy is planned
for the start of Phase 3 and the shadow bot does not need it.

## Where Phase 2 actually is

**Done (W-A, specification):** eight evidence sheets in `bot/facts/`, the binding `bot/SPEC.md` (779 lines, 14 sections),
three adversarial reviews, 19 findings applied. `bot/PHASE2_PLAN.md` holds the plan.

**Done (W-B steps 1a–2, implementation):**
- **1a** — `program/svm-tests/results/template_vectors.json`: 16 golden transaction vectors (BUY legacy/v1 on both token
  programs, SELL keep-0/keep-K, cashback SELL, FALLBACK, migrated SELL with and without `extend_account`, RECLAIM, SWEEP),
  each executed in LiteSVM against the real binaries. This file is the acceptance oracle for the bot's builders.
- **1b** — the `hft-bot` crate: `config`, `clock`, `wire`, `templates`, `classify`, `landing`. Its builders reproduce all
  16 vectors **byte for byte**. 81/81 tests after the review fixes (1 blocking + 4 major).
- **2** — `frame`, `envelope` (legacy/v0/**v1**), `streams/{ws,recorder,replay,rpc}`, `detector` (two tiers), `list`,
  `ingest`, plus `hft-bot record` / `replay`. 135/135 tests; a 10-minute live recording done
  (`bot/out/rec10_20260919T084649Z`, 204,640 frames, replay-deterministic); review fixes applied (5 major, 12 minor).

- **3** — `engine_json` (the §5.7 complete-key check: 14 keys absent today, so every intent is `provisional` and a
  live BUY is refused), `decide` (the ten steps of SPEC §5), `book` (the curve cache fed by the feed's own pump events,
  the `SlotObs` accumulator, atomic `book.json` / `nonces.json`), `exit_loop` (the ONE evaluator of §8.2, the §7.4 sell
  loop, the §7.3 nonce close-out), `metrics` (bounded ring, Unix socket, status line, kill switch), `runtime` (the
  run-mode stage) and `hft-bot run`. 210/210 tests. **Decision 48**: the whole decision path is fed by the
  subscription — the only RPC a shadow run makes is four credits at start-up.

**In flight:** the 1-hour shadow run and its replay-clean diff, and the Padre `Route` decode workflow.

**Not started:** step 4 (paper arms, `hft-replay-join`, the sync test in `program/svm-tests`, `bot/EXIT_CRITERION.md`,
the LaserStream feature compile), W-C (whole-system hostile review + the 24-hour shadow run), W-D (the scorer changes).

## What the live data changed (read these before touching the detector)

| decision | what it says |
|---|---|
| **43** | Our codes 201–204/213/221/222 (and 224–226 on the AMM) landing at our sell instruction **pause the position** — no fallback resend: the fallback carries the same account list, so it only pays fees. The fallback is for non-inclusion and non-`Custom` errors at our index. |
| **44** | The Enhanced WebSocket subscribes to **pump.fun only** (`streams.ws.programs`). Measured: pump + PumpSwap = 341 frames/s and 47,875 credits per 10 minutes (~6.9M/day); pump-only makes the 24-hour run ≈ 1M credits. |
| **45** | **Terminal layouts go stale in weeks.** Axiom renumbered its hop ids (re-derived, verified against live trade events, trading again); Padre moved to a `Route` instruction — since decoded, see 47. |
| **47** | **Padre's `Route` is decoded and confirmed out of sample** (side 365/365, size 365/365 exact): side = the pump leg's op byte (`0x18` buy / `0x17` sell), buy size = fee-inclusive lamports at offset 14, sell size = exact tokens at offset 30; mint, curve and user are STATIC, so **no ALT cache is needed for Padre**. **Condition of shipping: dedup by (fee payer, u16 ValidateNonce nonce) before sizing** — Padre multicasts 2–3 copies per intent, so without it the position is ~2.5× the wallet's. Decision 45's damage estimate is corrected there too. |
| **48** | The decision path reads **no per-trigger RPC**: `CreateEvent` / `TradeEvent` / `CompleteEvent` on the pump feed build the curve-state cache, and a coin whose creation was not seen is `AgeUnknown` and never bought. Four credits at start-up (`Global`, rent sysvar, `FeeConfig`, the shadow key's balance), recorded as kind-5 so a replay is self-contained. |
| **46** | **Lookup tables**: append-only, so a cache can only be *incomplete*, never *wrong*. Only the pre-confirmation lane is blind (the WS and LaserStream carry `meta.loadedAddresses`). 78 of 82 discards are venue-blind; tier 1 is layout-free but **not resolution-free**. The fix is a cache below both tiers + an infrastructure-only refusal rule. Full sheet: `bot/facts/lookup_tables.md`. |

## Owed before the 24-hour shadow run

1. **Padre in `tier2.rs`** — the decoded rule of decision 47 (`bot/facts/padre_route.md` §8 gives it in full), **with
   intent dedup by `(fee payer, u16 nonce at ValidateNonce data[8..10])` applied BEFORE sizing**; every unmapped form,
   op and venue discarded and counted. Without the dedup the position is ~2.5× the wallet's — do not ship one without
   the other.
2. **The ALT cache** in `envelope.rs` below both tiers: `HashMap<Pubkey, Vec<Pubkey>>`, one hash lookup on the hot path,
   a miss is a **discard** (never a blocking fetch, never a guess), refreshed by `getMultipleAccounts` off the hot path.
   Counters `alt_unknown_table` and `alt_index_oob`. **Refusal rule**: never act on a real-SOL buy whose **mint** or
   **curve/pool** came out of a table (costs nothing today: the mint is never ALT-loaded). No longer blocks Padre
   (decision 47); it is for pump mobile and the general case.
3. **The drift alarm and its decode kit** (decision 49): discards per terminal per hour over baseline, plus `no_pump_ix`
   (18/hour today, no alarm); when it fires the bot writes the decode kit itself — signatures, raw bytes, resolved
   accounts and the one-slot-later `TradeEvent`s — instead of a human re-mining the recording. Terminal drift is the
   weather, not an incident: Axiom changed twice and Padre once in a single day (decisions 45, 47, and the 2026-09-19
   Axiom entry in `bot/BUILD_LOG.md`).
4. **The default-size late entry as a PAPER ARM only** (decision 49) — never a live fallback: the end-of-slot fill is
   already −0.37% before costs, and without the layout the missing field is the SIDE.
5. **`bot/EXIT_CRITERION.md`** written before the run starts (§11 of `bot/SPEC.md`).

## Machine and safety rules (unchanged, now enforced)

3.7 GB laptop, 8 GB swap. **Two guards must be running before any heavy work**, and both are started by hand after a
WSL restart:
```
nohup program/svm-tests/memguard.sh 250 >/dev/null 2>&1 &        # kills rustc/cargo before the kernel freezes
nohup program/svm-tests/memguard_procs.sh 900 >/dev/null 2>&1 &  # kills analysis scripts over 900 MB (added 2026-09-19)
```
One cargo at a time, `--jobs 1` for the bot, `--jobs 2` for the scorer, never `--release`, never while anything records.
Stream big files; never `json.load` anything over ~50 MB; never decompress a recording whole
(`bot/scripts/extract_terminal_frames.py` is the bounded way to mine one).

Shadow sends nothing: no funded key (config validation refuses one), no relay client compiled (`live` feature empty),
the sender trait is sealed to the recorder, and a test greps the binary for relay hostnames.

Restart the two target-wallet pollers after any WSL restart (they are not services):
`cd target_wallet/target_watch && nohup nice -n 10 python3 -u record_sigs.py >> runner.log 2>&1 &` and
`cd target_wallet/target_bodies && nohup nice -n 15 bash batch_fetch.sh >> batch_runner.log 2>&1 &`.

## Reproducibility rule (added 2026-09-19)

Every number cited by a decision must be re-runnable: the script that produced it lives in `bot/scripts/analysis/`
(with its results in `bot/out/analysis/`), never in a session scratchpad under `/tmp`. See that directory's README.

Log every step to `bot/BUILD_LOG.md` and `research/docs/study_final/results/SESSION_LOG.md`.
