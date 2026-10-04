# Review D — the on-chain program (2026-10-03)

## Declared hypotheses (before deep reading)
- H1 The bot's reaction to our program's codes is out of sync with the spec: classify.rs (the full map) is not
  what the live path uses; runtime/live.rs reacts only to 214/6003/6004/6005/2006 on sells and treats every buy
  failure alike, so template-bug codes (213/215/221/222/201-204/216) re-send or keep buying, paying fees.
- H2 The guard's hold check (tracked wallet holds >= tracked_min of the mint) makes it impossible to land ahead of
  the lead's buy (his token account does not exist yet -> 212), while the target lands ~5% before the lead.
- H3 The guard passes when it should fail: tracked_min = 1 (provisional) only proves the lead holds >= 1 base unit,
  so a lead who already held the coin (re-buy) passes even if the trigger buy failed or was reversed.
- H4 Token-2022 / account-shape edge cases in the classifier or the sells (owner check, extensions, transfer fees,
  cashback 17/26 accounts) reject valid accounts or accept invalid ones.
- H5 Deadline off-by-one between bot (check_deadline) and program (G2/G3) or the configured offset.
- H6 The deployed program id in the configs differs from SPEC_CORE / the built program.
- H7 A third party can make the program move our tokens or SOL.
- H8 A program change is worth a redeploy (CU, bytes, edge).

## H1 — HELD (bot reaction to program codes out of sync)
- classify.rs is complete (SPEC_CORE §8 table) but never called outside tests: `grep classify(` → only
  exit_loop_tests.rs / exit_loop.rs:412 (resolve_amm_buyback_rejected inside on_outcome, itself only called from tests).
- Live sells: runtime/live.rs:401-428 sell_failed_verdict: "6003"|"6004" widen, "6005" pause, "2006" re-read, all-214 close,
  `_ => Open`. So 213/215/221/222/201-204/223 → Open → boundary.rs:166-216 sends again: 2 fast + 100 slow sends
  (boundary.rs:104 SLOW_PHASE_MAX_SENDS=100; engine sell_retry_max_attempts 2, slow every 10 slots) ≈ 1,002 slots ≈ 7 min
  of failing sells, each included copy paying 5,000 + 500,000 lamports (engine priority_fee sell) — up to 3 relays.
  Bound ≈ 102 × (1..3) × 0.000505 SOL ≈ 0.05–0.15 SOL per stuck position. boundary.rs:177-179 comment claims 215 and
  6053 pause at once in live.rs: false.
- Curve "6004" = MintDoesNotMatchBondingCurve (pump IDL 2.0.0) — live.rs widens it as slippage. AMM sells not built live.
- Live buys: on_own_failed (live.rs:609-627): any code → intent dead; only "0" KILLs. 213/215/216/201-204 at the guard
  (SPEC_CORE §8: stop the lane, alarm) neither stop nor alarm; only bound = failed-fee meter 0.15 SOL/h (decide.rs:282),
  a rolling window, so a persistent bug burns up to 0.15 SOL every hour with no alarm.
- "0" conflation: Token InitializeAccount3 NotRentExempt is also Custom(0) → misread as AccountAlreadyInUse → KILL with a
  misleading reason (safe side). Low.
- Tests: tests/live_persistent_sell_codes.rs (append to bot/src/runtime/tests.rs). Patches: patches/*.diff.

## H2 — DID NOT HOLD as a difference
- Ours fails 212 when landing before the lead (his token account absent / balance 0). His 0x1c fails 2801 the same way:
  his 31 pre-execution copies of 639 guarded (DECISIONS 72(c)) FAILED. Neither guard lands ahead of the lead.

## H3 — HELD (small): the hold check is vacuous on re-buys
- tracked_min = 1 for lane W (engine_json.rs:719-723 PROV, engine has no key). Measured on
  bot/out/shadow24h_20260920T084331Z (triggers + decisions joined by sig): of 377 acted lane-W curve buys, 29 (7.7%) were by a
  lead who had already bought the same mint in-window with no sell seen since, 3 after a sell, 345 first buys. On the 29 the
  guard passes whatever the trigger's outcome. Under act_without_outcome=false the outcome is already known, so the cost is
  only a lead that sold most-but-not-all between trigger and our landing. [pending: frequency].
- His guard (W.lamports < X) false-passes when W's buy FAILED (the fee alone drops lamports) and on any outflow; ours does not.

## H4 — DID NOT HOLD
- Classifier: legacy exactly 165; T22 ≥165, 355 refused (spl-token-2022 pads 355 away), data[165]==2 when longer. OK.
- Lead token account: trigger supplies it. Measured on the same triggers file (pure-python PDA): axiom 1,101 T22 ATA + 2 legacy,
  padre 1,445 T22, gmgn 274+1, direct 31+1 ATA and 39 non-ATA (seeded accounts) — none lacking on lane W; 440 direct
  'none' are launches (tracked_min 0). Owner field = pump `user` = check_user'd lead by construction.
- sell_keep indices 2/5/6/9/11 match bot templates/sell.rs:142-160 incl. cashback (uva at 14). AMM 1/3/4/5/6/11/16 match amm.rs:234-250.

## H5 — DID NOT HOLD (consistent, bot one slot stricter by design)
- Program: fail iff slot > deadline or deadline > slot+64. Bot: check_deadline requires bot_slot < deadline ≤ bot_slot+64
  (templates/mod.rs:404). deadline = trigger slot + 1 (engine deadline_offset_slots 1). A trigger decided when the bot's clock
  already reads S+1 is refused though the program would accept landing in S+1 — cross-surface (B/C), measurement owed.
- SPEC_CORE §8's 212 "re-issue once while slot ≤ deadline−2" can never fire with offset 1 (deadline−2 < trigger slot).

## H6 — HELD (low) for the shadow configs only
- config.burst.json / live / probe*: 3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii = CLAUDE.md / PARITY. Deployed ELF
  = tested ELF sha256 06e7cd87… (bot/BUILD_LOG.md:1954, 2257); program/src unchanged since (git log: one commit).
- config.tiers.json (the three-feed shadow config) and config.json/feeds/replay/preconf_ab/example carry GCkWCknJ46… — the
  SVM-harness test id (program/svm-tests/results/cu.md), not the deployed program. Shadow transactions name a program that
  does not exist on mainnet; a shadow→live switch by editing `mode.shadow` alone would send to it. The program does not check
  its own id (lib.rs:88 `_program_id`).

## H7 — DID NOT HOLD
- sell_keep / sell_keep_amm require `user.is_signer()` and that the sold token account is owned (data[32..64]) by that signer;
  CPI forwards the caller's own flags (no signer seeds), so nobody without the hot key can move our tokens or SOL. A third
  party can only TRANSFER tokens INTO our seeded account; keep=0 then sells them too (floor still met). Harmless.

## H8 — DID NOT HOLD: no redeploy is worth it
- guard 175 CU (no accounts) / 306–311 (with hold check) of a 78,342-CU buy; priority fee is charged on the requested limit
  (SPEC_CORE §8), so failing earlier saves no lamports; PARITY §3: the scheduler's levers are the CU limit, write locks, bytes,
  lane — template-side. Every guard improvement found (tracked_min) is a bot parameter the deployed program already takes.
