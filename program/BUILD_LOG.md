# program — build log (Phase 1)

Resume file for the program build. Append after every step. UTC times.

- 2026-09-17 — Phase 1 GO from the user ("make no mistakes; this program works with a bot trading real SOL 24/7").
  Scope (docs/PROGRAM_AND_BOT_DESIGN.md §13–14, DECISIONS 36–37): pinocchio program with two instructions,
  `guard { deadline_slot, tracked_min }` (no CPI; before a top-level pump `buy_exact_sol_in` built by the bot) and
  `sell_keep { tokens_to_keep, min_sol_out }` (reads our balance, CPI `pump.sell(balance − keep, min_sol_out)`,
  accounts forwarded verbatim). Deliverables: `program/SPEC.md`, the crate, unit tests, local-SVM tests against the
  real pump.fun binary and real curve accounts (read-only RPC dumps), CU measurements, no deploy (the user approves
  any deploy separately), no keys, no git. Rules: one compile at a time, `--jobs 2`, nothing else heavy running.
- 12:28 UTC — build workflow wf_756eb6b0-7fd running (see SESSION_LOG for the stage list).
- 12:41 UTC — fact-finder PINOCCHIO done: `program/facts/pinocchio.md` (529 lines). Key: pinocchio 0.11.2 renamed AccountInfo→AccountView, Pubkey→Address, Instruction→InstructionView, AccountMeta→InstructionAccount; handler takes `&mut [AccountView]`; `entrypoint!` needs feature `alloc`; `address!`/`declare_id!` need solana-address feature `decode`; 0.11.2 needs platform-tools v1.52 (rustc 1.89) — cargo-build-sbf 3.0.15 defaults to v1.51 (rustc 1.84.1), select with `[package.metadata.solana] tools-version = "v1.52"`; p-token still ships pinocchio 0.9.3 (old names). No compile run.
- 12:44 UTC — SVM_HARNESS fact-finder done: `program/facts/svm_harness.md` (LiteSVM 0.16.0 for e2e tx tests incl. v1 envelope + nonce; Mollusk 0.15.1 for instruction CU tests; live sell = 16 accounts vs IDL 14, pump CPIs pfee; fixture dump commands verified; no compile run).
- 12:52 UTC — fact-finder RUNTIME_RULES done: `program/facts/runtime_rules.md` (865 lines). All ten runtime rules quoted from solana.com/docs/core/* (served as `.md`) and agave v3.1.8 / solana-sdk source. Key: CPI callee program must be in the *calling instruction*'s accounts (`MissingAccount`), no `is_executable` check in v3.1.8 (owner-is-loader + program cache instead); `sol_get_clock_sysvar` = 100 + 40 = 140 CU, no account; fee charged on failure, tip reverted with everything else; durable nonce advanced + fee charged when execution fails, may be deprecated; `CreateAccountWithSeed` = sha256(base‖seed‖owner), base signs; v1 tx = 4,096 B, 64 inline addresses, no ALTs, ComputeBudget ixs are no-ops, unset limits = 0. No compile run.
- 2026-09-17 (SPEC author, round 1) — `program/SPEC.md` written (interface, CU, transaction contracts, failure semantics, test plan, build/deploy, 40 open questions resolved) and `program/facts/spec_evidence.md` (byte-exact decodes of his landed buy `3oQb8b6U…` and sell `HpmYdFGd…` from bodies.jsonl via grep of one line each; live rent read from the public RPC at slot 447,801,351 = 5,080 lamports/byte-year, threshold 1.0; curve formulas checked to the unit on six TradeEvents; seeded-account sha256 derivation reproduced; feature gates from LiteSVM's mainnet snapshot; Mollusk `data_slice` verified in the registry; CLI deploy flags). Findings that change earlier assumptions: (1) buy list must substitute index 13 (`user_volume_accumulator`, our PDA), not only 5 and 6; (2) `studylib.buy_tokens` is thousands of raw units above pump's exact fill — the IDL quote formula is the test reference (sell: studylib +1 lamport); (3) live rent is 5,080/byte, not 6,960; (4) `solana program deploy --max-len` defaults to the ELF length, not 2×; (5) his 0x07 does not forward its index 14 (outer 17 → inner 16); (6) `623691610246ad2b` = `distribute_fee_to_holders`. No compile run, no key printed, no deploy.
- 2026-09-17 (SPEC author, round 2) — `program/SPEC.md` rewritten (1,090 lines) against the round-1 review's nine blocking
  findings, each fixed in place and tagged [B1]–[B9]: min_sol_out floors on the NET payout (official `sell_v2` doc + pump-sdk 2.0.0
  source; T-S8c pins it on chain); a program-free fallback sell (§4.2b) and a two-attempt loop-breaker (§5.2); codes split into
  212 TrackedNotHolding / 213 BadTokenAccount / 214 TokenAccountAbsent / 215 TokenAccountFrozen / 216 DeadlineTooFar; no
  `u64::MAX` deadline (on-chain horizon 64 slots + builder assert); `min_tokens_out` priced on reserves projected through the
  trigger's buy with a named allowance key; blind-sell floor from `t = min_tokens_out` on the post-fill projection; JSON keys
  named (`landing.deadline_offset_slots = 8`, `classes[].tracked_min`, `landing.{buy,sell}_slippage_bps`, `landing.cu_limit_*`),
  fail-closed until the engine owner adds them; a per-(template, envelope, lane) instruction-index map (§4.0); the PumpSwap
  migration template specified from `@pump-fun/pump-swap-sdk@1.20.0` (24/26 accounts, matches his 0x09) with LiteSVM T-M1.
  New evidence in `program/facts/`: `spec_evidence.md` §E11–E13 (+ live AMM GlobalConfig read at slot 447,811,077: the AMM's
  protocol fee recipients differ from the curve doc by one key), `pump_docs_SELL_V2.md`, `pump_docs_BUY_V2.md`,
  `pump_amm_idl_sdk_1.20.0.json`, `pumpswap_sdk_1.20.0_{pda,sell,offlinePumpAmm_excerpt}.ts`, `ata_interface_instruction.rs`.
  Corrections to the task statement recorded in the spec: live rent is 5,080 lamports/byte (not 6,960) and the buy-side test
  reference is the IDL quote (studylib.buy_tokens is thousands of units off). No compile run, no key printed, no deploy, no git.
- 2026-09-17 (SPEC author, round 3) — `program/SPEC.md` rewritten (1,346 lines) against the round-2 review's five blocking
  findings, fixed in place and tagged [C1]–[C4] (findings 1 and 5 are one defect): [C1] `exit.protect.timeout_slots` (90) is a
  SELL trigger, never a retry cutoff; the exit loop (§5.2) has its own engine keys (`landing.sell_slippage_widen_bps`,
  `sell_slippage_cap_bps`, `sell_retry_max_attempts`, `sell_retry_slow_interval_slots`, fail-closed at BUY time), widens the
  floor per landed 6003 up to the cap, degrades to a slow cadence and never ends while tokens remain except by the operator;
  [C2] the blockhash lane is forbidden for BUYs (a closed seeded address is free again, so the collision is no dedup after the
  flip), one nonce per intent is a builder invariant, buying stops if nonces are deprecated; [C3] intents are closed out from the
  nonce account (§5.1b: a durable-nonce RECLAIM on the intent's own nonce is the proof; a rejected reclaim means a copy was
  included → `getSignatureStatuses` on the copy signatures), stream gaps force the read, and a periodic
  `getTokenAccountsByOwner(hot)` orphan sweep (§5.1c) alarms on unknown accounts; [C4] the lane C create-trigger BUY (§4.1b)
  is specified from `create`/`create_v2`, `Global`'s initial reserves and the live `FeeConfig` tier rule, shadow-only until
  T-B9/T-C1 pass. New tests: T-B2d/e, T-N1..N3, T-X1, T-B9/h/m, T-C1, T-W1. New evidence: `facts/spec_evidence.md` §E14–E17
  (live Global/FeeConfig decode at slot 447,817,355 via the public RPC — one flat fee tier 95+30; pump-sdk 2.0.0 fees.ts /
  bondingCurve.ts; create/create_v2 wire facts and PDA seeds; solana-nonce 3.2.1 state layout; RPC docs). No compile run, no key
  printed, no deploy, no git.
- 14:51 UTC — checkpointed build: SPEC_CORE.md (3 instructions incl. 0x03 sell_keep_amm) being written by one agent; then review → implement → test → verify, one agent each.
- 2026-09-17 (spec consolidator) — **`program/SPEC_CORE.md` written: 351 lines, 54 KB, the binding Phase-1 build spec.**
  Derived from `SPEC.md` (1,346 lines), the fact files, and `research/docs/verified/{target_system.json,
  pump_invoker_census.json}`. Contents in order: (1) scope — **three** instructions, no state/PDAs, never panics, and the
  explicit not-in-the-program list pointing at SPEC.md sections; (2) common rules — pinocchio 0.11.2 API names, the 17-byte
  dispatch, the embedded constants (every byte array re-decoded from base58 in this session and matched), the token-account
  classifier, the error table; (3) `0x01 guard` (G1–G10); (4) `0x02 sell_keep` (S1–S9) with the **live 16-account** curve sell
  list; (5) **`0x03 sell_keep_amm`, NEW** — byte-exact, with the **live 24/26-account** PumpSwap sell list (A1–A10);
  (6) compute budget incl. his 0x09 p50 84,907; (7) BUY / SELL / MIGRATED-SELL transaction contracts with byte layouts and
  each discriminator's source; (8) an 18-row failure table; (9) the test plan (host, Mollusk, LiteSVM incl. the fixture dump
  list for a real migrated pool, new T-M1/T-M1b/T-M2); (10) build/deploy (live rent 5,080 lamports/byte, deploy user-approved,
  cold key by pubkey); (11) what stays in SPEC.md as Phase-2 bot work, by section number.
  **Decisions this cut makes, for the review round to confirm**: (a) `MAX_FWD` **24 → 28** — SPEC.md §2.0/§2.2 set 24 because
  the AMM was out of scope; a cashback PumpSwap sell needs 26, so 24 would have returned `TooManyAccounts`. Stack ≈ 2.3 KB,
  inside 4 KiB. (b) two new error codes, **224 `WrongAmmProgram`** (accounts[16] != PAMM) and **225 `BaseMintIsWsol`**;
  201–223 keep SPEC.md §2.4's numbers exactly. (c) 225 is a new guard against the **inverted-pool** hazard measured in
  `pump_invoker_census.json` (base_mint = WSOL on 8,604 of 15,693 successful AMM trades, 1,501 pools): without it a swapped
  index 5/6 on such a pool would pass the classifier and sell `hot`'s whole WSOL balance. (d) `0x03` carries a **priced**
  `min_quote_out` (17 bytes), unlike his 0x09 which is 9 bytes and hard-codes 0. (e) in the migrated-sell template the seeded
  `CloseAccount` is now conditioned on `keep == 0` rather than on a confirmed amount, which is the point of having `0x03`.
  (f) `SELL_DISCRIMINATOR` is one constant for both CPI targets: `sha256("global:sell")[..8] = 33e685a4017f83ad` equals both
  the pump IDL's and the AMM IDL's `sell` discriminator (recomputed and compared this session).
  **Could not verify — each has a named test that must settle it**: our own CU for all three instructions (T-M2 / T-M1 and the
  Mollusk CU pins); that 28 forwarded accounts run without a stack fault on the real runtime (the "29 → 204, 28 → CPI runs"
  cases + the absence of a `cargo build-sbf` stack warning); the **24-account non-cashback** AMM sell on chain (no landed
  byte-for-byte example exists in this tree — his 0x09 landings are all the 26-account cashback form; SDK + D-BREAK agree on
  24) → T-M1/T-M2 on a real graduated pool; whether the AMM compares `min_quote_amount_out` against the **net** payout, as its
  SDK does (T-M1's "net + 1 → 6004"); the exact byte size of the migrated-sell transaction (computed ≈ 1,078 / 1,142, T-M1
  records it); `extend_account`'s 5-account list (from AMM-IDL only, never seen landed); that a canonical pump pool is never
  inverted (derivation says so; the T-M1 fixture dump confirms it). No compile, no cargo, no deploy, no key printed, no git.
- 15:35 UTC — SPEC_CORE.md reviewed (review_core_bytes.md): 3 blocking fixed (codes now 201–226; A6b; §7.3 ix3 unconditional; §8 rows split). Implementation starts.
- 2026-09-17 15:55 UTC — **the crate is written, it builds for SBF, and its host unit tests are green.**

  **Files written** (nothing outside `program/`; 1,285 lines with the tests):
  `Cargo.toml` (36) · `src/lib.rs` (355: constants, entrypoint, dispatch, `u64_at`, `sell_amount`,
  `sell_ix_data`, `invoke_sell`) · `src/error.rs` (111) · `src/token.rs` (304: the classifier) ·
  `src/guard.rs` (124: `0x01`) · `src/sell_keep.rs` (159: `0x02`) · `src/sell_keep_amm.rs` (196: `0x03`).

  **Build (a)** `cargo build-sbf --jobs 2` in `program/` — **ok, no warnings of any kind**, in particular
  **no `Stack offset … exceeded max offset of 4096`**, which is the evidence SPEC_CORE §2 asked for on
  `MAX_FWD = 28`. ELF `program/target/deploy/pump_copy_executor.so`, **11,640 bytes**
  (sha256 `2782e963a16948d6dd062c2c3d39d701a9ef848d0e542bc1bcac6b3a35706e7a`), inside §10's "≤ 32 KB,
  expected 10–20 KB". Toolchain: platform-tools **v1.52** selected by `[package.metadata.solana]
  tools-version` (the build would have been refused by v1.51's rustc 1.84.1, which is below the crate's
  `rust-version = 1.89.0`); deps resolved to pinocchio 0.11.2, solana-account-view 2.1.0,
  solana-address 2.7.0, solana-instruction-view 2.1.0, solana-program-error 3.0.1, solana-define-syscall 5.2.0.

  **Build (b)** `cargo test --jobs 2 --lib` — **30 tests, 30 passed, 0 failed, no warnings.** Coverage:
  the classifier on synthetic 0/82/164/165/166/182/200/355-byte buffers against every owner-program /
  length / AccountType / mint / owner-key / state variant (10 tests); dispatch (empty, opcodes
  0x00/0x04/0x07/0x1c/0xff, lengths 1/9/16/18/24, and each opcode reaching its handler); field parsing at
  offsets 1 and 9 for all three instructions; `sell_amount` (keep 0, keep = amount, keep > amount,
  `u64::MAX` both sides); the 24-byte CPI payload including the byte-exact bytes of his landed sell
  `HpmYdFGd…` (`33e685a4017f83ad618e84b3d40100000000000000000000`); all 16 error codes against §2's table,
  distinct and non-zero; and `PUMP`/`PAMM`/`TOKEN`/`TOKEN22`/`WSOL` decoded from base58 by a test-only
  decoder and compared with the embedded arrays (all five also re-decoded in python this session: match).

  **Warnings fixed** — four on the host build (`unexpected cfg value "solana"` from pinocchio's entrypoint
  macros) by adding `[lints.rust] unexpected_cfgs = { level = "warn", check-cfg = ['cfg(target_os,
  values("solana"))'] }`; then `cargo clippy --jobs 2 --all-targets` raised seven more, all in test code
  (two uneven hex-digit groupings, five `assert!` on constants) — the five constant assertions were
  **promoted to compile-time `const _: () = assert!(…)`** in the non-test code, where they belong
  (`MAX_FWD < ENTRYPOINT_MAX_ACCOUNTS`, `MAX_FWD <= 64`, `MIN_ACCOUNTS <= MAX_FWD` and
  `I_PROGRAM < MIN_ACCOUNTS` in both sells, `26 <= MAX_FWD` for the cashback AMM list). Final state:
  **`build-sbf`, `test` and `clippy --all-targets` all silent.**

  **Audit of the invariants in SPEC_CORE §2**, done on the finished source and the finished ELF:
  * Non-test code contains **no `unsafe`, no `unwrap`, no `expect`, no `panic!`/`unreachable!`, no `[]`
    indexing and no arithmetic operator at all** — every field read goes through `.get()` + `try_into()`,
    and the only arithmetic is `checked_add` (offset), `checked_sub` (the sell amount) and
    `saturating_add` (the deadline horizon). Verified by grep over each file up to its `#[cfg(test)]`.
  * The ELF references exactly three syscalls — `sol_get_sysvar`, `sol_invoke_signed_c`, `sol_panic_` —
    so there is no logging and no memory syscall on any path, as §2 requires.
  * **Two panic paths do survive in the binary, and both are in dependencies, none in our code.** Proved
    by building once with `--debug` (which skips `-Zremap-cwd-prefix`) and reading the un-remapped panic
    locations: `pinocchio-0.11.2/src/entrypoint/mod.rs` (the `align_pointer!` `+` on a pointer address
    inside `deserialize`) and `solana-account-view-2.1.0/src/lib.rs` (the borrow-state counter arithmetic
    behind `try_borrow`). Both are overflow checks that only exist because §10 makes
    `overflow-checks = true` mandatory, and both need a `usize` overflow of a runtime-supplied pointer or
    borrow counter to fire. §2's invariant is therefore exact as "no path **in our code** can panic".

  **Deviations, each with its reason** (none changes on-chain behaviour except the first, which is
  SPEC_CORE's own text):
  1. **`crate-type = ["cdylib"]`, not `["cdylib", "lib"]`** — SPEC_CORE §10 says `["cdylib"]`, and the
     task statement said `["cdylib", "lib"]` "so the unit tests can run". Measured here: `cargo test
     --jobs 2 --lib` runs all 30 `#[cfg(test)]` tests with `["cdylib"]` alone, so `"lib"` buys nothing —
     and it **silently defeats the `lto = "fat"` the same instruction asks for**: with `"lib"` the ELF is
     **12,952** bytes, without it **11,640** (−1,312, −11%). `cargo-build-sbf` 3.0.15 printed no warning
     for either form, so the cost is invisible unless measured. Kept SPEC_CORE's form.
  2. **Dispatch order: empty → 201, then unknown opcode → 202, then length ≠ 17 → 201.** This is §2's
     prose read literally and is what §9's host tests demand (`[0x04]` → **202**, not 201). A
     "length check first" order would return 201 for a one-byte `0x04`. Pinned by two tests.
  3. **`classify` is split** into `classify(&AccountView, &Address, &Address) -> Result<u64, Class>` (the
     signature the spec uses, 3 lines) and `classify_parts(lamports, owner_program, data, mint, owner)`,
     the same rule on plain bytes. Reason: a synthetic `AccountView` can only be built by writing a
     `RuntimeAccount` header through a raw pointer, i.e. by putting `unsafe` into the test suite for the
     one function that must never be wrong. The split makes the whole classifier host-testable in safe
     Rust; the on-chain path is unchanged. `Class` carries `Absent | Bad | Frozen`, with `Ok(amount)` as
     the `Ok` arm — §2's four outcomes exactly.
  4. **`invoke_sell` uses no `unsafe`.** facts/pinocchio.md §4.1 suggests `[MaybeUninit<InstructionAccount>;
     N]` + `slice::from_raw_parts`; instead the array is pre-filled with a readonly meta and the first `n`
     entries are overwritten, then `metas.get(..n)`. Cost: ≤ 28 extra 16-byte stores (noise beside pump's
     51,433-CU `sell`); gain: zero `unsafe` in a program that moves real SOL. The exact CU is a Mollusk pin.
  5. **`invoke_sell` re-checks `len > MAX_FWD`** although both callers already returned 204 — one compare
     that makes a silent truncation of the forwarded list impossible.
  6. The classifier keeps SPEC_CORE §2's **legacy-exactly-165** rule (the task's short form omitted it);
     it is what closes `facts/token_layout.md` §8 open question 5, and `legacy_must_be_exactly_165` pins it.

  **Correction owed to `facts/pinocchio.md` §5 and `SPEC_CORE.md` §9** [measured here]: both say
  "`Clock::get()` returns slot 0 on the host". It does **not**. In 0.11.2 the non-solana branch of
  `impl_sysvar_get!` zero-fills the buffer and then sets `result = core::hint::black_box(var_addr as u64)`
  — a stack address, never `SUCCESS` (0) — so off chain `Clock::get()` returns
  `Err(ProgramError::UnsupportedSysvar)`. Consequence: **no host test can exercise G2/G3/G4**, not even
  the `tracked_min == 0` success path; every slot-dependent branch of `guard` is Mollusk-only, as §9
  already assumes for the deadline. The host behaviour is pinned by `guard::tests::slot_branches_are_svm_only`
  so nobody mistakes it for a program bug. On-chain behaviour is unaffected.

  **Note on `target/deploy/pump_copy_executor-keypair.json`**: `cargo build-sbf` generates this program-id
  keypair by itself, mode 0600, inside the build directory. It is a **build artifact, not a deploy
  decision** — nothing here used it, no deploy happened, and the user-approved deploy step must choose the
  program keypair deliberately (and hand the upgrade authority to the cold key immediately afterwards,
  §10 / S12). Deleting it only makes the next build write a different one.

  **Deferred to Phase 2 / the test stage** (nothing below was attempted here): the entire **Mollusk** set
  of SPEC_CORE §9 — every on-chain code (211, 212, 214, 215, 221, 222, 223, 224, 225, 226 and the callee's
  6003 / 6004 / 6005 / 6042 / 6072), the CU pins for all three instructions, and the "29 accounts → 204,
  **28 runs the CPI with no stack fault**" pair that proves `MAX_FWD` against the real runtime; the entire
  **LiteSVM** set (T-B1, T-S1, T-M1, T-M1b, T-M2, the v1 envelope, the nonce lane) and its fixture dumps;
  no tests crate, no Mollusk/LiteSVM dependency and no `tests/results/cu.md` was created; no CU, size or
  rent measurement of any kind (a host build cannot make one); T-S8c's `min_sol_output` question stays
  open; and no deploy, no keys, no git, exactly as instructed.
- 2026-09-17 (after the WSL crash) — CAUSE: the svm-tests crate's dependency compile (LiteSVM 0.16 + Mollusk 0.15 pull the
  Agave runtime crates; single rustc processes exceed 1–2 GB at codegen/link) exhausted the 3.7 GB VM plus its 1 GB swap;
  the kernel's out-of-memory path froze the VM and VS Code kept disconnecting, until the user shut WSL down.
  STATE: the program itself is DONE and built (target/deploy/pump_copy_executor.so 11,640 B, 30/30 host tests). The test
  stage got as far as: fixtures dumped (fixtures/: curve coin DVL2mEFg…, second curve 26qm8f8z…, a completed curve, the AMM
  pool for hb7QGttC…pump, misc; ELFs pump.so/pfee.so/pamm.so/token.so/token2022.so/ata.so; MANIFEST.json; dump_fixtures.py),
  svm-tests/ crate skeleton with Cargo.toml + tests/smoke.rs, dependency build interrupted (target/ 560 MB, incomplete).
  FIX: /mnt/c/Users/user/.wslconfig written (swap=8GB, autoMemoryReclaim=gradual; takes effect after `wsl --shutdown` from
  Windows); svm-tests/memguard.sh kills rustc/cargo when MemAvailable+SwapFree < 250 MB instead of letting the VM freeze;
  every further compile runs with `--jobs 1`, CARGO_PROFILE_DEV_DEBUG=0 / CARGO_PROFILE_TEST_DEBUG=0, nice, under the
  guard, one at a time; LiteSVM is moved behind a cargo feature so the Mollusk tests build first and alone.
  NEXT: after the WSL restart, build svm-tests without LiteSVM, run the Mollusk cases, then LiteSVM (or on the VPS).
- 16:50 UTC — after the WSL restart (swap 8 GB active): svm-tests Mollusk-only build succeeded in 6m35s with --jobs 1 (swap peak ~0.8 GB, no guard trip); smoke tests 3/3 pass — sell_keep executed against the REAL pump.fun ELF in Mollusk: our instruction 60,866 CU total, pump.sell 57,879 inside. Pollers restarted. Next: write the full Mollusk case set (one agent, --jobs 1).
- 2026-09-17 17:10 UTC — **Mollusk case set of SPEC_CORE §9 written and run: 50/50 green** (guard 14,
  sell_keep 16, sell_keep_amm 17, smoke 3). New files `svm-tests/tests/{guard,sell_keep,sell_keep_amm}.rs`
  plus `AmmEnv` / `CompletedCurve` / the assertion helpers in `svm-tests/src/mollusk_env.rs`; full write-up in
  `program/TEST_REPORT.md`, every measurement in `svm-tests/results/cu.md`. Build: `cargo test --jobs 1`,
  4.25 s (deps already compiled), no memguard trip, swap peak unchanged. **No program bug found; `program/src/`
  was not touched.** Every case asserts the exact code AND that the result is not `ProgramFailedToComplete`.
  **CU (pinned)**: guard 175 with no accounts / 311 with a real Token-2022 account / 306 legacy;
  sell_keep 58,921 (Token-2022) and 54,803 (legacy) — §6 predicted 53,500–54,600, which holds for legacy and is
  4.3 k low for Token-2022; sell_keep_amm 79,788, i.e. 5.1 k BELOW his 0x09's p50 84,907 (his is the 26-account
  cashback shape); 28 forwarded accounts cost +1,920 (sell) / +641 (AMM) and run the CPI with no stack fault,
  29 and 32 are 204. **Settled: T-S8c** — pump compares `min_sol_output` against the **net** payout
  (min=net ok, min=net+1 → 6003, min=gross → 6003), on both coins. **Correction owed to the exit pricing**:
  pump's gross is `floor(vs·t/(vt+t))`, which is studylib's `sell_sol` **minus 1** whenever the division is not
  exact (1,070,987,595 vs 1,070,987,596; same −1 on the legacy coin) — the bot must use pump's form, not
  studylib's. **Harness-fidelity fault found and fixed**: Mollusk ships the default rent (6,960/byte), mainnet
  charges 5,080/byte; pump's sell tops the curve up to `Rent::minimum_balance(151)` out of the SELLER, so at the
  default rate every sale of a curve funded at today's rate silently charged `hot` a constant 524,520 lamports
  (+1,945 CU). `mollusk_env::set_live_rent` now sets 5,080 and `hot` receives exactly the TradeEvent's net at
  every size; any later harness (LiteSVM, the VPS) must do the same. **Callee codes recorded**: curve list 14
  accounts → 6074 InvalidBondingCurveV2, 15 → 6062 BuybackFeeRecipientMissing, 16 → success (the live list is
  confirmed from the other side); completed curve → 6005; AMM 21 accounts → 6062 InvalidPoolV2;
  **AMM 6053 "BuybackFeeRecipientNotAuthorized" is really "sale too small"** — all 8 config recipients are
  rejected at 1 and 1,000 base units and all 8 accepted from 1,000,000 up, so the bot's classifier must read it
  as dust, not as a stop. Also measured: the protocol fee is split evenly between the curve's fee recipient and
  the buyback recipient and the TradeEvent reports only the sum; the AMM's quote-out gross (3,269,201,299 on
  5e12 base) is 15% above the constant-product form with zero virtual quote reserves, implying ~17.35 SOL of
  virtual quote the fixture dump does not decode — **`min_quote_out` cannot yet be priced from the dumped pool
  fields** (Phase 2 / a fixture-dump gap, no effect on the program). **Untested and stated as such**: any
  cashback coin on either venue (no fixture; only the 26-account shape's forwarding is proven), a real inverted
  or USDC-quoted pool (225/226 proven by substituting the real WSOL/USDC mint accounts into the real list), a
  legacy-Token AMM pool, and everything at transaction level (signatures, nonce, compute budget, the fee
  identity, the v1 envelope, the top-level CloseAccount, T-B1/T-S1/T-M1/T-M1b) — LiteSVM stays behind the
  unused `e2e` feature, not enabled. NEXT: dump a cashback fixture and an inverted pool, then the LiteSVM stage.
- 17:16 UTC — Mollusk suite DONE: 50/50 pass, no program bug; CU: guard 175 (no accounts) / ~310, sell_keep 54,803 legacy / 58,921 Token-2022 (28 accounts 60,841), sell_keep_amm 79,788 (28 accounts 80,429); 28 accounts forward with no stack fault, 29/32 → 204. Settled: pump compares min_sol_output to the NET payout; pump's gross is floor(vs·t/(vt+t)) while studylib.sell_sol adds +1 on inexact division (bot pricing must use pump's form; study impact ≤ 1 lamport); AMM 6053 = sale too small (dust), not a stop; Mollusk default rent (6,960/byte) must be set to live 5,080/byte or payouts are wrong by 524,520 lamports. Untestable here: cashback coins (no fixture), real inverted/USDC pools (proved by substitution), transaction-level (LiteSVM). Next: LiteSVM e2e build (feature e2e), --jobs 1 under the guard.
- 17:20 UTC — LiteSVM (feature e2e) built in 3m43s, --jobs 1, swap peak ~1.1 GB, no guard trip. Next: transaction-level tests T-B1/T-S1/T-M1/T-M1b/T-M2 (one agent).
- 2026-09-17 20:45 UTC — **LiteSVM transaction stage done: 9 new tests, 9 green; whole suite 59/59**
  (`cargo test --jobs 1 --features e2e -- --test-threads=1`, 4.7 s, no memguard trip, `program/src/`
  untouched). New file `svm-tests/tests/e2e.rs` (cfg `e2e`), run log `svm-tests/results/e2e.log`,
  30 measured rows in `svm-tests/results/cu.md` prefixed `e2e/`, full write-up in
  `program/TEST_REPORT.md` §10. Cases: **T-B1** BUY on the nonce lane (§7.1 verbatim, Token-2022
  coin), **T-S1** SELL of the position it opened (§7.2 + top-level `CloseAccount`), the guard's
  211/216/212/213 at transaction level, 6042, the v1 envelope, the sell twins (6003, `NonNativeHas
  Balance` with keep K, 214 after the winner), **T-M1** migrated sell through `0x03` with the WSOL
  ATA absent *and* present, keep K, 6004 and 214, **T-M1b** the program-free top-level `PAMM.sell`,
  and **T-M2** 224/222/225/226 at transaction level. **No program bug.**
  **The one defect found is in the SPEC**: `buy_exact_sol_in` with `min_tokens_out = 0` fails with
  pump's **6020 BuyZeroAmount** (buy.rs:57, "Left: 0, Right: 0") before the fee CPI — §7.1 needs the
  builder assert `min_tokens_out ≥ 1` that §7.2 already has for `min_sol_out` (pump is asymmetric: a
  sell with `min_sol_out = 0` is accepted).
  **Sizes, all ≤ 1,232**: BUY legacy 1,097 B / 23 keys (1,164 with the three guard accounts — §7.1's
  estimate to the byte), BUY v1 1,072 B, SELL curve 790 B / 19 keys (§7.2's estimate exactly),
  MIGRATED SELL 1,071 B / 27 keys (§7.3 guessed ≈1,090), program-free twin 1,046 B.
  **CU per whole transaction**: BUY 78,206 (v1 77,906 — the 300 CU of the two ComputeBudget
  instructions), a BUY failing at the guard 624, SELL 60,774 (keep K without the close 59,371),
  MIGRATED SELL 95,173 with the WSOL ATA absent / 86,099 with it present (so `CreateIdempotent` costs
  9,074, not §6's guessed 20–27k) / 84,697 at keep K, program-free twin 91,165. All inside the §6
  limits; 1.33 × measured → **105,000 buy / 81,000 curve sell / 127,000 migrated sell**, the last
  taken from the ATA-absent figure.
  **Fee identity `5,000 × signers + ceil(cu_price × cu_limit / 1e6)` held on every transaction,
  landed and failed** — the 211 case consumed 624 CU and still paid 8,334, confirming the priority
  fee is charged on the LIMIT (DECISIONS #34). In v1 the priority fee is an absolute total:
  `fee = 5,000 + priority_fee`.
  **Economics to the unit**: pump's published quote formula reproduces its own fill exactly
  (0.5 SOL → 2,262,561,876,534 tokens at 95/30 bps); `hot`'s buy delta = fee + sol_in + tip +
  rent(182) + **rent(user_volume_accumulator) = 1,346,200** — a one-off per hot key that §7.1 does
  not price and the funding script must carry; the sell pays `net + rent(182) − fee − tip` exactly;
  the migrated sell pays 3,236,443,770 and **the program-free twin pays the identical number**.
  **Nonce lane supported**, with two facts: a freshly initialised nonce cannot be spent in the same
  block (its stored value equals the next durable nonce — the builder must not create and spend a
  nonce in one slot), and a replayed landed copy returns `BlockhashNotFound` **with no fee**, which is
  the multicast property §7.1 relies on. **Harness divergence to carry**: LiteSVM does NOT advance the
  nonce when execution fails, mainnet does — so §8's "the nonce advanced ⇒ every other copy is dead"
  is still documentation, not a tested fact.
  **v1 envelope executed** (feature `enable_tx_v1` activated at 447,054,464): the guard moves from
  index 3 to 1, and a v1 message with no `loaded_accounts_data_size_limit` fails with
  `MaxLoadedAccountsDataSizeExceeded` — §7's "an unset v1 limit defaults to zero" confirmed.
  **Harness fidelity**: the LIVE RENT fix (5,080/byte) is reapplied in LiteSVM exactly as in Mollusk,
  with `minimum_balance(0/165/182)` asserted before any case; the hot key is a fixed throw-away
  (`[0xA0;32]`) because with `Keypair::new()` the ATA program's bump search moved the migrated sell by
  ~1,500 CU between runs — the suite was run twice and all 30 measured rows were identical.
  **Still untestable here**: `PAMM.extend_account` (the only pool fixture is already 301 bytes — a
  pool under 300 must be dumped), a legacy-Token coin at transaction level, a cashback coin, a real
  inverted / USDC-quoted / legacy-Token pool, mainnet's nonce-advance-on-failure, and the same-slot
  landing test (real SOL, user approval). NEXT: the user's go on the deploy decision; the four fixture
  gaps are cheap to close first.
- 17:49 UTC — LiteSVM e2e DONE: 9/9, whole suite 59/59, no program bug. Spec defect found and fixed in SPEC_CORE §6: min_tokens_out must be ≥ 1 (pump 6020 BuyZeroAmount). Measured CU/sizes and limits (105k/81k/127k) written into SPEC_CORE §6; one-off user_volume_accumulator rent 1,346,200 lamports; nonce not spendable in its creation slot; v1 needs loaded_accounts_data_size_limit; extend_account untested (no <300-byte pool fixture). Fee-on-limit identity held on every landed and failed transaction.
- 2026-09-17 (final) — Final hostile code review: PASS, zero blocking (program/review_final_code.md). Its one recommendation
  applied before any deploy: A7d in `sell_keep_amm` — index 6 (the WSOL payout account) must classify as an initialised WSOL
  token account owned by the signer, else 213; +75 CU. Program rebuilt: pump_copy_executor.so 11,736 bytes (sha256 06e7cd87…);
  host tests 30/30; SVM suite 60/60 (Mollusk 51 incl. the new a7d test + LiteSVM 9), run twice, byte-identical CU pins:
  guard 175 / 312 (T22) / 307 (legacy); sell_keep 58,920 (T22) / 54,802 (legacy); sell_keep_amm 79,863.
  PHASE 1 CODE COMPLETE. Not done, by design: the deploy (user's approval, ~0.06–0.1 SOL reclaimable rent at 5,080/byte,
  upgrade authority = the user's cold key's public key) and the fixtures no local test can supply (cashback coin, real
  inverted/USDC pool, a <300-byte pool for extend_account, the same-slot landing test).
- 2026-09-19 — Phase-2 start, DECISIONS 39 item 4 closed: the four missing fixtures dumped by
  `program/fixtures/dump_fixtures_extra.py` (getProgramAccountsV2 pages + getMultipleAccounts, ~12 routine calls):
  `curve_cashback_EuorDTUi…pump.json` (open Token-2022 curve, is_cashback_coin 1, real reserves 0.127 SOL — small:
  seed a small balance in the 17-account sell test), `amm_inverted_14HfsZP9….json` (base WSOL / quote 2CJG5GF9…,
  301 B — the 225 case), `amm_usdc_ComiecDM….json` (quote USDC, 300 B — the 226 case),
  `amm_short_1sWPLSZ3….json` (245 B, WSOL-quoted, quote depth only 49,520 lamports — enough for the extend_account
  form; sell a tiny amount). MANIFEST.json updated (keys curve_cashback_fixture, amm_inverted_fixture,
  amm_usdc_fixture, amm_short_fixture). Tests for them: Phase-2 sync-test step (svm-tests, T-M2 twins).
- 2026-09-19 09:40 UTC — W-B 1a: `tests/e2e.rs` gains the ignored `dump_template_vectors` (bot/SPEC.md §10.5) and writes
  `svm-tests/results/template_vectors.json` — 16 vectors, every one executed in LiteSVM and landed (hot [0xA0;32], nonce
  `create_with_seed(hot,"nonce0")` with value [0x11;32] at bytes 40..72, seed 000000000001, deadline slot+8, tips 1.1M/1.0M,
  CU 105k/81k/127k/50k, cu_price 0, tip [0x7A;32]): BUY legacy guard-with/without accounts + v1 on curve_DVL2 (T22) and
  curve_26qm (legacy Token) — 1,164 / 1,097 / 1,072 B; SELL keep0+close 790 B and keepK 783 B on both; SELL keep0 on the
  cashback coin (17 accounts, 823 B); FALLBACK pump.sell 765 B; MIGRATED SELL on amm_hb7Q 1,071 B and on amm_short (245 B →
  extend_account form, 1,054 B, pool grows to 301 B, hot pays 284,480 rent); RECLAIM 240 B; SWEEP 326 B. JSON sha256
  ff79846e…, byte-identical on a second run. Two MEASURED findings for the bot (not in SPEC §6): (1) PumpSwap consumes the
  `pool_v2` remaining account only when `Pool.coin_creator` is set — with a default creator the tail must be
  `[buyback, buyback_ata]` (23 accounts) or every recipient is 6053 (explains the a9 dust 6053 too: creator fee rounding to
  0). Pump-graduated pools always carry the creator, so §5's 24-list stands for canonical pools. (2) On a cashback coin pump
  compares `min_sol_output` against gross − fee − creator_fee − ceil_bps(gross, cashback_bps=30) (27,817,306 lands, +1 is
  6003); hot receives that minus the UVA rent 1,346,200 on its first trade (pump creates our UVA and accrues the cashback in it).
  Runs: (1) dump 1.97 s wall (first compile of the test crate 5.9 s), max RSS 284 MB; (2) full e2e 9/9 passed (2 ignored),
  1.01 s wall, max RSS 168 MB. Logs `results/template_vectors.log`, `results/e2e_after_vectors.log`. Next: bot 1b.
