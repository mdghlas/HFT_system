# Round-2 security / failure-mode review of program/SPEC.md — working notes (reviewer, 2026-09-17)

Written incrementally as findings are verified. The final structured output is derived from this file.

## Read so far
- SPEC.md (1,090 lines, whole), review_security_notes.md (round 1), README.md, BUILD_LOG.md.

## Candidates to verify (each must cite a file)
(filled in below as they are checked)

## Verified so far (2026-09-17)
- SPEC §2.0 constants: PUMP / TOKEN / TOKEN22 byte arrays and SELL_DISCRIMINATOR (33e685a4017f83ad) and
  buy_exact_sol_in (38fc74089edfcd5f) recomputed locally from base58 / sha256 — all correct.
- facts/pump_idl_sdk_2.0.0.json: sell accounts (14, order and flags) and args (amount, min_sol_output), buy_exact_sol_in
  (16 accounts, args spendable_sol_in / min_tokens_out / OptionBool track_volume), error codes 6003/6005/6022/6023/6027/
  6040/6041/6042/6057/6062/6072/6073/6074 all as the spec names them; errors span 6000–6093.
- facts/token_layout.md §2–§6: classifier table in SPEC §2.0 mirrors Account::unpack (exact 165 legacy), Token-2022
  check_min_len_and_not_multisig (355), AccountType byte 165 == 2, state byte 108, amount 64..72; CloseAccount rules.
- facts/pinocchio.md §2–§5: program_entrypoint! extras ignored; invoke_with_bounds runtime check MAX < len → InvalidArgument
  (pre-empted by S3); checked path requires address match pairwise + check_borrow_mut on writable; Clock::get via syscall.
- facts/runtime_rules.md §1, §5, §7, §8, §9b: privilege forwarding, fee on the limit, revert incl. tip, nonce consumed on
  first landing incl. failed execution, CreateAccountWithSeed AccountAlreadyInUse when to.lamports > 0.
- docs.rs pinocchio 0.11.2 entrypoint/mod.rs re-read: extras beyond MAX_ACCOUNTS skipped with the pointer advanced
  (dup-aware), returned len = min(processed, MAX_ACCOUNTS) → S3 sound.
- FINAL_MATH_ENGINE.json/.md: `protect.timeout_slots` 90 lives under classes[].exit.protect and is the protect
  INTERRUPT ("the protect rule is the only interrupt"), i.e. an exit trigger at entry+90, not a retry budget.
- Third-party abuse: no PDA, no signer seeds, every CPI `invoke` with signers empty (SPEC §1); sell_keep S5 + classify
  owner == accounts[6] + pump's own user/authority checks → nobody can move our tokens without hot's signature. OK.
- Token-2022 / frozen / delegated / native / mint-as-token / lamports>0-data0: classifier §2.0 covers each (Bad/Frozen/
  Absent); delegate irrelevant (pump sells with owner authority); native WSOL mint ≠ curve mint → pump fails. OK.
- Panics: every read length-checked; checked_sub after S7; saturating_add in G2b; no unwrap. OK.

## Findings settled on
BLOCKING
B1. §5.2 loop-breaker: fallback retries stop when `protect.timeout_slots` (90) has elapsed since entry — but 90 is the
    engine's protect EXIT trigger; a protect-timeout exit (fires at entry+90) therefore has zero retry budget, and any
    6003 loop (price falling faster than sell_slippage_bps) ends with "alarm and stop sending" = stranded position.
B2. Blockhash-lane BUY (§4.0 row 3, §4.1 "seeded-account collision is the second line off the nonce lane"): after the
    flip sell (s+1) + CloseAccount, the seeded address is default again (token_layout §5) and CreateAccountWithSeed
    succeeds (runtime_rules §9b) → a delayed copy landing at s+2..s+8 (deadline = trigger+8) passes the guard and opens a
    second, unbooked position. Same for the "two copies with different nonces" bug row in §5.1.
B3. Nonce reclaim (§4.1 ix0, §5.1 last para) keyed on "LaserStream shows no copy landed"; a stream gap in the window
    hides an included copy; the bot advances/reuses the nonce and marks the intent dead → tokens orphaned in `seeded`.
    Nonce account state is ground truth (R §8: advanced on any included landing) and is not consulted.
NON-BLOCKING: 213-at-guard lane stop vs stray-SOL closed ATA / wrong-derivation silent 212; fallback dedup code 3012;
    host T-G3 needs deadline ≤ 64; seeds never reused even after close; nonce-lane Custom(0) = griefed/bug; 213 at
    sell_keep → fallback shares the permutation bug; 214(c) reconciliation must read the address from the landed buy.
