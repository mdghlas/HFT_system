# Surface C — the decision and the money rules — notes (append-only)

## Declared hypotheses (written after a first skim of decide.rs, configs, engines)
H1. The live run as configured (config.burst.json + L1 engine) buys the engine's full 1 SOL, not 0.01-0.05; the other caps (per hour 1000, credits 1e8) are effectively off.
H2. The burst's worst-case cost (N copies x tip/fee) is not what the caps and the balance floor count: fixed_cost_lamports counts one copy, the failed-fee meter counts after the fact.
H3. The token-balance guard passes a lane-W copy when the lead already holds the coin and its new buy failed; lane C with no dev buy has a guard that cannot tell a launch happened.
H4. The exit timing (flip = end of next slot; hold5 = five slots) is off by one against the engine/study definition, or a failed sell's re-send changes it.
H5. An exit overlay the study rejected (protect lead_sell/creator_sell, timeout) is live in code.
H6. Holder-reward / cashback / mayhem coins: decision or templates diverge from DECISIONS 52 (wrong accounts = failed buy that pays fees).
H7. v2 (shadow) and L1 (live) differ in a money rule beyond landing.

## H7 (v2 vs L1) — checked
Flattened diff of all six engine files against v2 (python): L1 differs from v2 in 14 leaves, all under /landing (failed_copy_budget 0.05->0.15, max_trigger_age_ms, priority_fee buy 0->1.8M / sell 0->0.5M, rung) and /risk (4/0.01/0.40/1.5M -> 1/1.0/1000/1e8, + failed_copy_fees 0.15). classes[] and exit_engine identical. HELD in part: no class/exit rule differs; but the RISK block (a money rule) differs — shadow caps 0.01 SOL/position, live 1.0.
## Side finding: protect.creator_sell_lamports = 1 SOL in all six engines; the study's protect is 0.5 SOL (interim_exit_replay/RESULT.md:1835, tails_replay.py:10, RECOMMENDATIONS.md:90, FINAL_MATH_ENGINE.md:72 "lead/creator >= 0.5 SOL"). DECISIONS 65(c) states 1 SOL without a source.

## H3 (guard) — checked
program/src/guard.rs:51-95: deadline + (tracked_min>0) token amount >= tracked_min. Engine tracked_min W=1 raw unit, C=0 (no hold check at all on lane C).
Target's 0x1c (PARITY 2.2): proceeds only if W.lamports < pre-buy snapshot = "did the lead's buy land". Ours = "does the lead hold any of the coin". PARITY's "same question" is wrong for a lead that already held: ours passes when the new buy has not landed / failed / landed after ours.
Study population (scorer engine.rs:7-9) = ANY buy >= 0.5 SOL by a non-creator, so repeat buys are in the study population — acting on them is right; only the guard's protection is weaker.
Smoke runs (bot/out_tiers_smoke run_1,2,4-8): 30 of 111 lane-W listed buys were repeat buys of a mint the lead had already bought earlier in the run with no sell seen (lower bound: pre-run holdings unseen). 0 of 33 acts were repeat (small n). Exposure is limited because act_without_outcome=false decides on a copy whose outcome is known (processed, err known); the false-pass needs a fork/skip or our copy landing ahead of the lead.
Lane C: tracked_min 0 -> guard = deadline only; a launch that never lands makes pump's buy fail on the uninitialised curve (fee paid). Outcome-known decision filters failed launches.

## H1 (live size) — HELD
decide.rs:487-495 + RiskSnapshot::clamp_size (decide.rs:244-258): live size = min(engine size_sol 1.0, min(engine risk 1.0, config.burst 1.0), hot balance - fixed cost). config.burst.json risk.max_sol_per_position = 1.0; L1 risk = 1 / 1.0 / 1000 / 0.15 / 1e8. So a live copy is 1 SOL with a >=1.018 SOL key, and ~the whole key below that (0.5 SOL key -> 0.482 SOL). Approved: 0.01-0.05 (NEXT_SESSION.md:70, :273). Queued as NEXT_SESSION item 3, not done. Test: tests/decide_tests_live_size.rs; patch 02.

## H2 (burst worst case vs caps) — DID NOT HOLD
fixed_cost_lamports (runtime/mod.rs:798-813) = max over burst paths (one nonce, one landing) + base + seeded rent + 1.4M + reserve; sol_hour is pushed at SEND (build.rs:392); in-flight buys count as open (decide.rs:262) and their principal is added back in the loss calc. A failed durable-nonce tx still advances the nonce, so 35 copies cost at most one copy's fee.

## NEW (found while checking H2/H6 stops): a failed getBalance reply becomes balance 0 and, if first, the run's starting point
runtime/mod.rs:614-634: lamports = result.value .unwrap_or(0). streams/rpc.rs:430-461 records transport errors / JSON-RPC errors / bad JSON as pairs with no result -> on_rpc_record -> hot_lamports = Some(0); hot_lamports_start = Some(0) if first. Then realised_loss = (0 - (now+open+inflight))/1e9 < 0 -> .max(0.0) = 0 forever -> max_loss_sol never fires for the run. The start-up read is startup_reads()[3] (runtime/mod.rs:1366-1373); the next read is the orphan sweep 60 s later (ingest/status.rs:34-48); there is no re-ask. Also: before ANY reply, hot_lamports None -> clamp/veto skip the balance floor and the loss stop (decide.rs:253-256, 268-272). Test tests/runtime_tests_balance_read.rs; patches 01a, 01b.

## Q5 exits — DID NOT HOLD as a defect
evaluate (exit_loop.rs:144-216) at boundary opening slot entry+k (boundary.rs:151-163): Tick(1) sends at the start of s+1, paper prices the end of s+1 (settle_pending) = study definition (FINAL_MATH_ENGINE.md:85). Overlays hard-None (engine_json.rs:682-683). Protect only at boundaries: with flip it cannot change the sell slot; on lane C lead == creator so lead_sell 0.5 SOL covers creator_sell. Re-send: a landed-failed sell returns to Open at once; a DROPPED sell waits sell_verdict_slots (12) + grace before re-arming (live.rs:1176-1190) -> surface F.

## Smaller
- credits_24h hard-coded 0.0 (runtime/mod.rs:1001): risk.credits_per_day (engine 1e8 / config 1e8) is a dead cap; the only credit stop is streams.credit_budget (lifetime, drains the run, main.rs:1174).
- shadow risk_veto: 44/44 act rows in bot/out_tiers_smoke carry max_sol_per_position (paper size 1 SOL vs cap 0.01): the would-be-veto count is saturated. Patch 03.
- protect.creator_sell_lamports 1 SOL in all six engines vs the study's 0.5 SOL (no money effect today, shown above).
- boundary.rs:265 paper P&L subtracts study tips (0.0011 + 0.000005 + 0.001005) with no priority fee; L1 pays 1.8M + 0.5M priority -> paper overstates the live-config net by 0.0023 SOL per round trip (0.23% per SOL at the 1 SOL paper size).
- PARITY_2026-09-30.md 2.2 "same question" is wrong for a lead already holding the coin (token balance >= 1 vs his lamport delta).
