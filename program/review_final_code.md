# review_final_code.md — final hostile review of `program/src/`

**2026-09-17.** Reviewer brief: refute the code against `SPEC_CORE.md` §2–§5 (binding), §6 (measured CU),
`facts/pinocchio.md`, `facts/token_layout.md`. Every line of `lib.rs`, `error.rs`, `token.rs`, `guard.rs`,
`sell_keep.rs`, `sell_keep_amm.rs` was read. No cargo was run (the suite was independently re-run: 59/59 SVM
+ 30/30 host). No file was edited.

**Verdict: PASS. Zero blocking findings.** Seven non-blocking notes below, none of which changes a byte.

---

## 1. What was checked against an independent source, not against the spec's own prose

| claim | how it was re-derived here | result |
|---|---|---|
| `PUMP`, `PAMM`, `TOKEN`, `TOKEN22`, `WSOL` byte arrays | base58-decoded from the canonical strings with a throwaway python decoder | all 5 match `lib.rs:41-50`, `token.rs:26-41` byte for byte |
| `SELL_DISCRIMINATOR` | `sha256("global:sell")[..8]` recomputed | `[51,230,133,164,1,127,131,173]` — matches `lib.rs:55`, the pump IDL (`pump_wire.md` §1) and AMM-IDL `instructions[sell].discriminator` |
| curve `sell` indices 2/5/6/9/11 | read from the IDL table in `facts/pump_wire.md` §1 | mint 2, associated_user 5, user 6, **creator_vault 8 / token_program 9 (the 8↔9 swap against `buy`)**, program 11 — `sell_keep.rs:41-45` is right |
| AMM `sell` indices 1/3/4/5/11/16 | parsed out of `facts/pump_amm_idl_sdk_1.20.0.json` directly | user 1 (w,s), base_mint 3, quote_mint 4, user_base_token_account 5, base_token_program 11, program 16 — `sell_keep_amm.rs:49-54` is right |
| A6b is unspoofable | the same IDL parse shows `base_mint` and `quote_mint` both carry `relations: ["pool"]`, i.e. Anchor `has_one` against the pool account | confirmed: a list that lies about index 4 to dodge 226 is rejected by the AMM's own constraint |
| classifier rule | `facts/token_layout.md` §3 line 111 states the rule verbatim; line 86 records that Token-2022 **pads rather than produce a 355-byte account** | the 355 rejection has no false-positive case; `token.rs:120-127` matches the fact file exactly |
| entrypoint truncation | read `pinocchio-0.11.2/src/entrypoint/mod.rs` `deserialize::<MAX_ACCOUNTS>` (lines 400-520) | excess accounts are skipped, `processed = min(actual, MAX)`, and the instruction-data pointer is still advanced correctly. So >32 accounts ⇒ handler sees 32 ⇒ `204`, never a truncated forward |
| `invoke_with_bounds` semantics | read `solana-instruction-view-2.1.0/src/cpi.rs` lines 430-593 | const-assert `MAX_ACCOUNTS ≤ 64`; runtime `MAX_ACCOUNTS < ix.accounts.len() → InvalidArgument`; inner path checks `account_views.len() ≥ ix.accounts.len()`, per-pair address equality, and `check_borrow_mut()` on every **writable** instruction account. All three are satisfied by `invoke_sell` |
| `address_eq` | read `solana-address-2.7.0/src/lib.rs:377` | four unaligned `u64` compares = full 32 bytes; no truncated compare |
| `Clock::get()` | `pinocchio/src/sysvars/clock.rs:82` is `impl_sysvar_get!(CLOCK_ID, 0)` | the generic `sol_get_sysvar` path, no Clock account passed; `Clock` is `#[repr(C)]` 40 bytes with no interior padding, so the bincode-shaped syscall copy is sound. `slot` is field 0 |
| `no_allocator!` on the host | read the macro body (`entrypoint/mod.rs:655-710`) | the `#[global_allocator] NoAllocator` is gated on `any(target_os="solana", target_arch="bpf")`; host tests that use `Vec` are safe, and the SBF build really has no heap |

## 2. Correctness — line by line, nothing wrong found

**Dispatch (`lib.rs:86-106`).** `data.first()` (no index), opcode range `0 || >0x03 → 202`, then `len != 17 → 201`,
then the match with an unreachable-but-returning arm. Opcode precedence over length is a *deliberate* choice:
`[0x04]` is 202, `[0x02]` (1 byte) is 201. Both conditions in SPEC_CORE §2's table can hold at once for a bare
unknown opcode and the table states no precedence; `lib.rs:250` pins the choice with a test, and both codes mean
"template bug" to the bot, which keys on (template, index, code). Not a defect.

**Integer reads.** `u64_at` (`lib.rs:109-114`) = `checked_add` + `get(range)` + `try_into` + `from_le_bytes`.
No indexing, no slicing, no arithmetic that can wrap. Offsets 1 and 9 are pinned by three tests.

**The only subtraction.** `sell_amount` (`lib.rs:119-124`) maps `Some(0) | None → NothingToSell`, which is exactly
`tokens_to_keep >= amount → 223` (S7 / A8). `amount = 0, keep = 0` → 223, as §8 wants ("an empty account is owed
a sweep"). `u64::MAX` extremes covered by the host test.

**CPI payload.** `sell_ix_data` fills a fixed `[u8;24]` by zipping against a chained 24-byte iterator — no index, no
panic, and trailing zeros are unreachable because the chain is exactly 24 long. Pinned against the real bytes of
his landed sell `HpmYdFGd…` (`33e685a4017f83ad618e84b3d40100000000000000000000`).

**Account forwarding.** `invoke_sell` (`lib.rs:149-175`): re-checks `count > MAX_FWD` (defence in depth), builds
`[InstructionAccount; 28]` with `array::from_fn` (fully initialised, no `MaybeUninit`, no `unsafe` — a
simplification over `facts/pinocchio.md` §4.1's pattern that removes the only unsafe block the spec's sketch had),
overwrites the first `count` from `InstructionAccount::from(&AccountView)` (verbatim writable/signer flags), and
slices with `.get(..count)`. Padding entries are never reachable by the callee. Signer seeds `&[]` — the program
signs for nothing, so it can never be used as an authority by a third party who calls it.

**Borrows.** The only `try_borrow()` is inside `classify`, and its `Ref` dies at that function's end. Nothing is
borrowed when `invoke_with_bounds` runs `check_borrow_mut()` on the writable accounts. Verified by reading both
call sites; there is no path where the `Ref` escapes.

**Error order.** Curve: 201 → 202 → 203 → 204 → 221 → 222 → 214 → 213 → 215 → 223 → pump's code.
AMM: 201 → 202 → 203 → 204 → 224 → 222 → 225 → 226 → 214 → 213 → 215 → 223 → the AMM's code.
Guard: 201 → 211 → 216 → (min 0 ⇒ Ok) → 203 → 212 → 213 → 215 → 212. All three match SPEC_CORE §3/§4/§5
exactly, including the two orderings the spec argues for by name (221 before 222 before any account read; A6/A6b
before the classifier so an inverted or foreign-quoted pool aborts "before anything else is read").

**Error codes.** `error.rs` discriminants are the 16 numbers of the §2 table, `#[repr(u32)]`, none is 0, all
distinct, `From<ExecError> for ProgramError` = `Custom(e as u32)`. On the wire pinocchio's
`program_error_to_u64` sends `Custom(n)` as `n` for n≠0, which the runtime re-wraps as `InstructionError::Custom(n)`
— no collision with the built-in `(k<<32)` encodings, and 201–226 collides with nothing in pump (6000–6093),
PumpSwap (6000–6073), Anchor or SPL.

**Classifier (`token.rs:94-149`).** Reproduces the §2 table in the stated order: `Absent` (lamports 0 **and** len 0)
→ owner ∉ {TOKEN, TOKEN22} → `len < 165` → legacy `len != 165` → T22 `len == 355` → T22 `len > 165 && data[165] != 2`
→ mint mismatch → owner mismatch → state 0 or >2 → `Frozen` at state 2 → `Ok(u64 LE at 64..72)`. Deliberately has
no `lamports == 0` rule beyond `Absent` (a rent-exempt-by-someone-else account is still classified on its bytes).
82 and 164 fall out of `len < 165`; 355 is explicit for both programs.

**Panic surface.** Exhaustive sweep: every slice access is `.get(..)`; every array conversion is `try_into` with a
mapped error; the only arithmetic is `checked_add`, `saturating_add`, `checked_sub`; there is no `unwrap`,
`expect`, `panic!`, `assert!` (outside `const _` compile-time asserts and `#[cfg(test)]`), no indexing operator, no
division, no cast that can trap. `overflow-checks = true` is set, so even a hypothetical wrap would be caught, and
`BUILD_LOG.md` records that the ELF references exactly three syscalls — `sol_get_sysvar`, `sol_invoke_signed_c`,
`sol_panic_` — the last one being the unreachable `nostd_panic_handler` stub.

**Adversarial account shapes** (all reasoned to a return code, none to a panic):
`data_len` 0 / 82 / 164 / 165 / 166 / 182 / 355 · lamports 0 with a full body · lamports > 0 with no body ·
owner = System · owner = an arbitrary program · state 0/2/3/255 · one-bit-off mint or owner · empty account slice ·
fewer accounts than the index the handler reads (every read is `.get(i).ok_or(NotEnoughAccounts)`, so even if the
length guard were ever removed the handler still returns 203) · duplicate accounts (pinocchio clones the view onto
the same `RuntimeAccount`; `check_borrow_mut` only reads the borrow byte, so a twice-listed writable account is
fine, and the runtime requires exactly this duplicated forwarding) · 29–32 accounts (204) · >32 accounts
(truncated to 32 by the entrypoint, still 204 — `MAX_FWD < ENTRYPOINT_MAX_ACCOUNTS` is compile-time asserted at
`lib.rs:69`, which is what makes a truncated forward impossible).

**Entrypoint setup.** `program_entrypoint!(process_instruction, {32})`, `no_allocator!()`, `nostd_panic_handler!()`,
`#[inline(never)]` on the handler (the docs' own remedy for entrypoint stack growth),
`#![cfg_attr(not(test), no_std)]`. Stack: the entrypoint frame holds `[MaybeUninit<AccountView>; 32]` = 256 B;
`invoke_sell`'s frame holds `[InstructionAccount; 28]` (448 B) plus the inlined `[MaybeUninit<CpiAccount>; 28]`
(1,568 B) ≈ 2.1 KB, inside the 4 KiB SBF frame — and `BUILD_LOG.md:85` records that `cargo build-sbf` printed no
"Stack offset … exceeded max offset of 4096".

**Cargo profile.** `crate-type = ["cdylib"]`, pinocchio 0.11.2 `default-features = false, features = ["cpi"]`,
`overflow-checks = true` (mandatory, cargo's release default is false), `lto = "fat"`, `codegen-units = 1`,
`opt-level = 3`, `panic = "abort"`, `tools-version = "v1.52"`. `program/` has no parent workspace
(`/home/mdghlas/HFT_system/Cargo.toml` does not exist) and `svm-tests/` declares its own empty `[workspace]`, so
`[profile.release]` here really governs the deployed ELF rather than being silently ignored.

## 3. Non-blocking notes

1. **Index 6 of `0x03` (`user_quote_token_account`) is unchecked, and the AMM does not constrain it either.**
   The IDL parse above shows indices 5 and 6 carry no `relations` and no PDA constraint — only 3, 4, 7, 8 do. So a
   bot bug that puts a foreign WSOL account at index 6 sends the whole payout there, and neither the program nor
   PumpSwap notices (`min_quote_out` does not help: the floor is satisfied, the SOL just lands elsewhere). The
   program *could* close this for ~200 CU with `classify(accounts[6], accounts[4], accounts[1])` mapped to 213,
   which would cost nothing on the hot path (it is the exit path) and is symmetric with the A7 check it already
   does on index 5. Not blocking: it is a bot-template hazard, SPEC_CORE §5 explicitly lists index 6 as "read by
   us: no", and changing it now would move a byte after the test suite was pinned. Worth raising with the user
   before deploy, since a redeploy needs the cold key.
2. **Never add a post-CPI account read without turning on pinocchio's `account-resize` feature.** With
   `default-features = false` the feature is off, so the `padding`-field data-length bookkeeping the entrypoint
   would need is absent and a `data_len` read after a CPI that reallocated an account can be stale. The program is
   correct today precisely because S9/A10 read nothing after `invoke_sell`. This is a maintenance trap, not a bug.
3. **>32 accounts is untested** (the suite covers 0, 5, 11, 12, 13, 14, 15, 28, 29, 32 for `0x02` and the analogous
   set for `0x03`). The outcome is provable rather than empirical: the entrypoint truncates to 32, 32 > 28, so 204.
   A single 33-account Mollusk case would turn the proof into a measurement if someone wants it.
4. **Opcode-before-length precedence** (`[0x04]` → 202, not 201) is a choice the §2 table does not settle. It is
   pinned by `lib.rs:250` and both codes are "template bug", so the bot's classifier is unaffected — but the §2
   table would read better with the precedence stated, since the table is what the bot's error map is built from.
5. **A Token-2022 coin with a transfer fee or transfer hook** will make the amount that actually leaves the account
   differ from the `sell_amount` the program computes. That is harmless for the program (pump/the AMM do the
   transfer), but it is why SPEC_CORE §11's mint-extension refusal list must ship in the bot before real SOL moves;
   the program cannot detect it and does not try.
6. **`Clock::get()` failing returns `UnsupportedSysvar`, a non-`Custom` error.** §8 already classifies "any
   non-`Custom` InstructionError at our index" as "program bug or CU limit too low — alarm", which is the right
   bucket; just make sure the bot does not read it as a benign guard rejection.
7. **`invoke_sell` simplifies `facts/pinocchio.md` §4.1's sketch** by using `core::array::from_fn` instead of
   `MaybeUninit` + `from_raw_parts`, removing the only `unsafe` block the fact file's pattern contained. The fact
   file still shows the old pattern; if it is ever used as a template again, prefer the source's version.

## 4. Things I tried to break and could not

- Making the program sign for something it should not: it passes `&[]` signer seeds and holds no PDA authority, so
  a third party invoking it can only sell their own token account (the classifier ties index 5 to the signer).
- Getting `0x03` to move an asset other than our coin against SOL: A6 (base ≠ WSOL), A6b (quote = WSOL, enforced
  again by the AMM's `has_one`), and the A7 classifier (index 5 is of mint index 3 and owned by signer index 1)
  jointly close it, exactly as §5's (a)–(c) argues.
- Getting a truncated account list forwarded to pump or the AMM: blocked by `MAX_FWD < ENTRYPOINT_MAX_ACCOUNTS`
  plus the re-check inside `invoke_sell`.
- Getting a `Ref` alive across the CPI (→ `AccountBorrowFailed` on a writable account): the only borrow is inside
  `classify` and cannot escape it.
- Finding an integer path that can wrap, an index that can panic, or a slice that can be out of range.
