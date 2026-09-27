# Phase 2 plan — the shadow bot and the scorer changes (written 2026-09-19, before any code)

Resume file for this phase: this file + `bot/BUILD_LOG.md` (dated lines, newest last). The conversation is not the
source of truth; these files are. Machine: 3.7 GB WSL2 laptop, 8 GB swap, `program/svm-tests/memguard.sh 250`
running; one cargo at a time, `--jobs 1` on the bot (Solana split crates), `--jobs 2` on the scorer; debuginfo off.

## What Phase 2 delivers (CLAUDE.md §6 step 3, `docs/archive/PHASE2_START_HERE.md`, DECISIONS 39–42)

1. `bot/` — one Rust crate (lib + bin), **shadow mode only**: it decides and builds, it sends nothing.
   - streams: Enhanced WebSocket `transactionSubscribe` (the plan the user has now), the pre-confirmation client and
     the LaserStream gRPC client behind config (Professional plan, decision 39.1), a **frame recorder** (every raw frame
     to gz files) and a **replay source** (the same frames back through the bot) — the 24 h replay-clean test needs it;
   - decoder: legacy / v0 / **v1 (`0x81`)** envelopes; two-tier detector (tier 1 layout-free; tier 2 = Axiom, Padre,
     pump mobile, GMgnVFR8, direct pump; everything else DISCARDED and counted per terminal — decision 41);
   - decision engine: follow list (≤ 500, from `scorer/out/follow_list.json`) × `FINAL_MATH_ENGINE.json` classes,
     coin age, fill position ≤ 1, size, the fail-closed key check (SPEC.md §4.5); no scoring in the bot;
   - landing engine with sending disabled: builds the exact SPEC_CORE §7 transactions (BUY nonce lane, SELL, MIGRATED
     SELL, FALLBACK, RECLAIM, SWEEP), records the instruction-index map per intent, signs with a throw-away key;
   - position book (SPEC.md §5.3 rule), nonce close-out (§5.1b), orphan sweep (§5.1c), the exit loop (§5.2) — all
     driven on paper in shadow;
   - the layered exit engine (design §14): base tick + overlays that only extend + interrupts; paper arms run in
     parallel on every paper position: flip, hold5, flow(cap 10), one-green-deferral, his ladder — paired, same fills;
   - metrics on a bounded lossy channel, a credit meter with a budget stop, counters the TUI will read later.
2. `program/svm-tests` sync test: every shadow BUY/SELL replayed through the LiteSVM harness with the real binaries
   and the accounts of that slot must land with the expected fill (Phase 2 step 3).
3. **Exit criterion, written before shadow runs** (`bot/EXIT_CRITERION.md`): 24 h replay-clean; decisions match a
   study-code replay of the same hours; curve state matches the scorer's rows; pre-confirmation hit rate measured;
   paired exit arms reported with coin-clustered SE and decision 32/37 adoption margins.
4. Scorer v1 + gates: `maxSupportedTransactionVersion: 1` and the v1 envelope; the consistency gate, lower-bound
   listing and tiers of RECOMMENDATIONS C.6 (thresholds as declared there); `route.rs` GMGN split; `preconf.rs` row
   for GMgnVFR8 (decision 42). Restart from the read-only checkpoint copy; never write into `study_archive/`.

## How it is built (orchestrated, checkpointed; every step logs to `bot/BUILD_LOG.md`)

- **W-A facts + spec** (read-only, parallel): fact sheets in `bot/facts/` from the named sources → `bot/SPEC.md`
  (binding, module by module, with every invariant and its test) → three adversarial reviews (correctness against the
  program's spec and templates; live-money safety and fail-closed; simplicity against the user's "do not
  overcomplicate") → blocking findings fixed in the spec.
- **W-B implementation** (strictly sequential — one compile at a time): crate + wire/templates/classifier →
  streams + decoder + detector → engine + book + exits + metrics + main → sync test + replay tool + exit criterion.
- **W-C review** (parallel refuters, one fixer with the compile lock), then the shadow run on the archive replay.
- **W-D scorer** (sequential, `--jobs 2`, never while the bot compiles).

## Not in Phase 2 (by decision)
Deploy (user + cold key; Phase 3 start), the landing test (real SOL), the TUI, Meteora/Raydium/USDC breadth,
Jupiter/GMGNreQc/unlabelled router decoding, any chunked exit as an acting rule, node1.
