# review_core_bytes.md — hostile byte-level review of `program/SPEC_CORE.md`

Reviewer: single adversarial byte-level reviewer, 2026-09-17. Goal: **refute**. Default = fail if uncertain.
No cargo/solana builds run. Big files read in slices. No key printed.

Sources used: `program/facts/{pump_wire.md, pump_wire_evidence.json, spec_evidence.md, token_layout.md,
pinocchio.md, runtime_rules.md, his_semantics.md, pump_amm_idl_sdk_1.20.0.json, pump_idl_sdk_2.0.0.json,
pumpswap_sdk_1.20.0_offlinePumpAmm_excerpt.ts, pumpswap_sdk_1.20.0_sell.ts, pumpswap_sdk_1.20.0_pda.ts,
pump_docs_BREAKING_FEE_RECIPIENT.md, ata_interface_instruction.rs}`,
`research/docs/idls/pumpfunbondingcurve_idl`, `research/docs/verified/target_system.json`.

---

## PART 1 — recomputations (all done here, in python, this session)

### 1.1 Anchor discriminators `sha256("global:<name>")[..8]`

| name | recomputed | SPEC_CORE says | verdict |
|---|---|---|---|
| `sell` | `33e685a4017f83ad` = `[51,230,133,164,1,127,131,173]` | §2 `SELL_DISCRIMINATOR = [51,230,133,164,1,127,131,173]` | **MATCH** |
| `buy_exact_sol_in` | `38fc74089edfcd5f` | §7 `38fc74089edfcd5f` | **MATCH** |
| AMM `sell` | same bytes; AMM-IDL `instructions[sell].discriminator = [51,230,133,164,1,127,131,173]` | §5 "match" | **MATCH** — one constant legitimately serves both |
| `extend_account` | `ea66c2cb96483ee5`; AMM-IDL `[234,102,194,203,150,72,62,229]` | §7 `ea66c2cb96483ee5` | **MATCH** |
| `buy` (not used) | `66063d1201daebea` | — | n/a |

Also confirmed: AMM `sell` args are `base_amount_in: u64`, `min_quote_amount_out: u64` (AMM-IDL) and curve
`sell` args are `amount: u64`, `min_sol_output: u64` (pumpfunbondingcurve_idl) — both `u64 LE` in the same
positions, so §2's claim that the 24-byte payload is identical in shape is **correct**.

### 1.2 Embedded address constants (base58 → bytes, recomputed)

PUMP, PAMM, TOKEN, TOKEN22, WSOL all **match** SPEC_CORE §2 byte-for-byte. (PFEE and ATA are named in §0 but
correctly *not* embedded; §2 says "No other program id, PDA or fee address is embedded" — consistent.)

### 1.3 SPL Token / System / ComputeBudget instruction bytes

| item | SPEC_CORE | evidence | verdict |
|---|---|---|---|
| `InitializeAccount3` | `12 ‖ owner[32]` (33 B) | byte 18 = 0x12, `token_layout.md` §4; byte-exact on his buy, `spec_evidence.md` E1 ix4 | **MATCH** |
| `CloseAccount` | `09` | `token_layout.md` §4/§6; E2 ix2 | **MATCH** |
| `CreateAccountWithSeed` | `03000000 ‖ base[32] ‖ u64 seed_len ‖ seed ‖ u64 lamports ‖ u64 space ‖ owner[32]` = 104 B for a 12-char seed | E1 ix3 decodes exactly that, 4+32+8+12+8+8+32 = 104 | **MATCH** |
| `AdvanceNonceAccount` | `04000000` | E1 ix0 | **MATCH** |
| `System.Transfer` | `02000000 ‖ u64 LE` | E1 ix6, E2 ix3 | **MATCH** |
| `SetComputeUnitLimit` | `02 ‖ u32 LE` | E1 ix2 `02 e61f0100` = 73,702 | **MATCH** |
| `SetComputeUnitPrice` | `03 ‖ u64 LE` | E1 ix1 `03 d241873000000000` | **MATCH** |
| `ATA.CreateIdempotent` | `01`, six accounts `[payer(s,w), ata(w), owner, mint, system, token_program]` | `ata_interface_instruction.rs` L20-41, L108-120 (`1, // CreateIdempotent`) | **MATCH** |

### 1.4 PDAs asserted in SPEC_CORE §5 (re-derived here with find_program_address)

| PDA | recomputed | SPEC_CORE | verdict |
|---|---|---|---|
| `PDA(PAMM,["global_config"])` | `ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw` | same | **MATCH** |
| `PDA(PAMM,["__event_authority"])` | `GS4CU59F31iL7aR2Q8zVS8DRrcRnXX1yjQ66TqNVQnaR` | same | **MATCH** |
| `PDA(PFEE,["fee_config", PAMM])` | `5PHirr8joyTMp9JMm6nW7hNDVyEYdkzDqazxPD7RaTjx` | same | **MATCH** |
| `PDA(PAMM,["user_volume_accumulator", target])` | `31Ac5z1my5cqffTia9vvWxamkCuKuWNsT2HxycrHKaxC` | = his 0x09 account **22** (`amm_extra(31Ac5z)`) | **CONFIRMS** the spec's reading |
| `ATA(WSOL, that uva, TOKEN)` | `5oqxPJzxE36kA8rgL2MscwtasTEbecpKp6MkLfEBNtAv` | = his 0x09 account **21** (`extra_token_acct(5oqxPJ)`) | **CONFIRMS** |
| `ATA(WSOL, 3BpXnf…, TOKEN)` | `6rVkF4HSgy1jrnC3HogfRgPHrq4CtLg5f11URpsC4i9D` | = his 0x09 account **25** | **CONFIRMS** |

So SPEC_CORE §5's claim that his 26-account 0x09 tail is `[uva_ata, uva, pool_v2, buyback(#3), buyback_ata]`
is **independently verified here by derivation**, not merely asserted. Seed strings checked against
`pumpswap_sdk_1.20.0_pda.ts` (`user_volume_accumulator`, `pool-v2`, `creator_vault`, `global_config`,
`__event_authority`, `pool` + u16 LE index + `pool-authority`).

### 1.5 Account lists

- **Curve `sell` (16/17)**: IDL 14 accounts, `sell` swaps 8/9 vs `buy` (8 `creator_vault`, 9 `token_program`)
  — SPEC_CORE §4 states this correctly. Live 16 = `[…13, bcv2, buyback]` (W §5.1 full pubkey table,
  6,609 landed); 17 = `[…13, uva, bcv2, buyback]` (20 landed) — **matches** §4 and §7.2's build rule.
  Indices the program reads: 2 mint, 5 associated_user, 6 user (signer), 9 token_program, 11 program — **all correct**.
- **AMM `sell` (21 IDL + remaining)**: AMM-IDL dumped here: 0 pool(w), 1 user(w,s), 2 global_config, 3 base_mint,
  4 quote_mint, 5 user_base_token_account(w), 6 user_quote_token_account(w), 7 pool_base(w), 8 pool_quote(w),
  9 protocol_fee_recipient, 10 protocol_fee_recipient_ta(w), 11 base_token_program, 12 quote_token_program,
  13 system_program, 14 associated_token_program, 15 event_authority, 16 program=PAMM, 17 coin_creator_vault_ata(w),
  18 coin_creator_vault_authority, 19 fee_config, 20 fee_program=PFEE. **SPEC_CORE §5's table is exact.**
  Indices read: 1 signer, 3 base_mint, 5 user_base_ta, 11 base_token_program, 16 program — **all correct**.
  Remaining-account order in `sellInstructionsNoPool` (L189-228): `[uva_ata(w), uva(w)]` if `isCashbackCoin`,
  then `pool_v2(r)` if `coinCreator != default`, then `buyback(r)`, `buyback_ata(w)` → 24 / 26. **Matches** §5.
- **`buy_exact_sol_in` (18)**: W §6 table; 16 IDL + `[bcv2 (r), buyback (w)]`. SPEC_CORE §7.1 substitutes ours at
  5, 6 and 13 — correct (13 = `user_volume_accumulator`, which is per-*user* and must be `hot`'s).
- **`extend_account`**: AMM-IDL accounts `[account(w), user(w,s), system_program, event_authority, program]`
  — §7.3 ix2 matches.

### 1.6 Token-account classifier vs `token_layout.md`

`token_layout.md` §3 "sufficient rule": owner ∈ {TOKEN, TOKEN22}; `data_len >= 165`; `data_len != 355`;
`data[108] == 1`; if `data_len > 165` then `data[165] == 2`; `amount = data[64..72]`, `mint = data[0..32]`,
`owner = data[32..64]`. SPEC_CORE §2's table reproduces this **and** adds the legacy-exactly-165 rule that
`token_layout.md` §8 open question 5 explicitly asks for. Offsets 0..32 / 32..64 / 64..72 / 108 / 165 all
**match** §2 of token_layout. `Absent` (lamports 0 + data_len 0 + owner System) matches §5. **No defect found
in the classifier's on-chain semantics.** (One host-test contradiction — see finding 5.)

### 1.7 pinocchio 0.11.2 API names and invoke bounds

All names used by SPEC_CORE §2 exist in `pinocchio.md`: `AccountView` (`address`, `owner`, `owned_by`,
`is_signer`, `is_writable`, `lamports`, `data_len`, `try_borrow`), `Address` + `address_eq`, `InstructionView`,
`InstructionAccount` + `From<&AccountView>`, `cpi::invoke_with_bounds`, `sysvars::clock::Clock` + `Sysvar::get`,
`ProgramError::Custom`, `program_entrypoint!`, `no_allocator!`, `nostd_panic_handler!`. §2's statement that
there is no `key()`, `try_borrow_data()`, `msg!` or `Pubkey` matches `pinocchio.md` §0/§3/§7/§8.
`MAX_FWD = 28` ≤ `MAX_STATIC_CPI_ACCOUNTS = 64` (const assert) ✔; `invoke_with_bounds` also runtime-checks
`MAX_ACCOUNTS < instruction.accounts.len() → InvalidArgument`, which our own 204 check pre-empts ✔.
Entrypoint bound 32 ≥ 28 ✔ (extras above 32 are silently ignored by pinocchio, but 29..32 still trip 204).
Stack estimate recomputed from the struct shapes in `pinocchio.md` §4: CpiAccount 56 B × 28 = 1,568;
InstructionAccount 16 B × 28 = 448; `[MaybeUninit<AccountView>;32]` = 256 → ≈ 2.3 KB. **Consistent.**

### 1.8 Transaction sizes (recomputed from the message encoding)

- §7.1 BUY, 25 keys, 8 instructions → 65 + 3 + 1 + 800 + 32 + 263 = **1,164 B** — SPEC_CORE says 1,164. **MATCH.**
  (`tracked_min = 0`, guard with no accounts → ≈1,097; SPEC_CORE says "1,100". OK.)
- §7.2 SELL, 19 keys, 5 instructions → 65 + 3 + 1 + 608 + 32 + 81 = **790 B** — SPEC_CORE says 790. **MATCH.**
- §7.3 MIGRATED SELL, 27 keys, 8 instructions → **≈1,087 B** vs SPEC_CORE's "≈1,078"; cashback 29 keys →
  **≈1,153** vs "≈1,142". 9-11 bytes optimistic, both still far inside 1,232. Non-blocking (see S6).

### 1.9 Error-code table

201,202,203,204,211,212,213,214,215,216,221,222,223,224,225 — **no duplicates**; each has at least one
reachable path in §3/§4/§5 and at least one Mollusk case in §9; none collides with pump 6000-6093,
PumpSwap 6000-6065, Anchor 2xxx/3xxx, System or SPL Token codes; code 0 avoided (`CUSTOM_ZERO = 1<<32`,
`pinocchio.md` §6). **No defect found.**

---

## PART 2 — findings (see the returned report for the numbered list)

## BLOCKING findings

### B1. `0x03` never checks `quote_mint`, and §5's completeness claim is false against the file it cites
**Where:** SPEC_CORE §5 check table (A1–A9) and §5 "the inverted-pool caveat" bullet (b), line 195:
"A6 rejects `base_mint == WSOL` outright — **the only remaining way `0x03` could move the wrong asset**".

**Why wrong:** the census the same paragraph cites enumerates the pool population as
`pair = SOL (normal), SOL-inv (inverted), USDC, USDC-inv, TOKEN-TOKEN`
(`research/docs/verified/pump_invoker_census.json` → `method.pair_orientation`). On a **USDC- or
TOKEN-quoted pool whose base is our coin**, A6 does not fire (base ≠ WSOL), the classifier passes
(index 5 really is our coin account of the mint at index 3), and `0x03` sells the **entire** position
into a non-SOL asset at index 6. §7.3's ix5 (`TOKEN.CloseAccount(wsol_ata → hot)`) does not catch it:
a wrapped-SOL account is `is_native` and closes with any balance including zero (`token_layout.md` §6
rule 3), so the transaction succeeds, the seeded account is closed by ix6, and the book records a
closed position with no SOL received. `min_quote_out` is no protection: it is a lamport-scale number
compared by the AMM against the quote token's own base units, so on a quote token with many units per
SOL the floor is satisfied by essentially any fill (on USDC it happens to over-shoot and fail — by
accident, not by design). §1 already declares "no USDC or other quote mints" out of scope; §5 enforces
that on the base side only.

**Evidence:** `research/docs/verified/pump_invoker_census.json` `method.pair_orientation`;
`program/facts/pump_amm_idl_sdk_1.20.0.json` `instructions[sell]` — `quote_mint` carries
`"relations": ["pool"]` (verified here), i.e. the AMM itself proves index 4 is the pool's real quote
mint, so the check is sound and unspoofable; `program/facts/token_layout.md` §6.

**Fix:** after A6 add **A6b**: `accounts[4].address() != WSOL` → reject. Reuse 225 (rename
`WrongPoolAsset`) or add 226 `QuoteMintNotWsol`. One 32-byte compare, no new constant (WSOL is already
embedded). Add the Mollusk case "index 4 = a non-WSOL mint → 226" to §9's T-M2 list, and delete the
"only remaining way" sentence.

### B2. §8 tells the bot to answer code 225 by re-sending **without** the guard that just fired
**Where:** SPEC_CORE §8, last-but-one row: "`213` / `215` / `204` / `221` / `222` / `224` / `225` at
either sell … still open — **persistent**: every further send uses the **program-free fallback**, alarm".

**Why wrong:** the program-free fallback for a migrated sell is defined in §7.3 as "the same transaction
with a top-level `PAMM.sell(base_amount_in, min_quote_amount_out)` at ix4 … needs no program at all".
Code 225 fires exactly when the bot has handed `0x03` an **inverted** pool; the prescribed response is
to re-send the same account list through a path that contains **no** inverted-pool check at all —
`PAMM.sell(base_in)` on an inverted pool spends our WSOL to buy the token
(`pump_invoker_census.json` `pair_orientation`: "On those pools AMM.sell (base_in = SOL) is a token
BUY"). The row also contradicts §5 itself, which classes 225 as "template bug — **refuse, alarm**", and
contradicts §2's class for 213 ("**stop the template**, alarm"). §11 defers the bot-side inverted-pool
refusal to Phase 2, so on-chain 225 is the *only* thing standing between the bug and the trade.

**Evidence:** SPEC_CORE §2 error table (225 class = "refuse, alarm"), §5 bullet (b), §7.3 "Program-free
twin"; `research/docs/verified/pump_invoker_census.json` `method.pair_orientation`.

**Fix:** split the row. `204 / 221 / 224 / 225` (and 213) → **stop the lane, alarm, no further send of
any kind** until a human clears it; only `215 TokenAccountFrozen` and `222` may route to a fallback, and
215 cannot be sold by any template either, so it is "alarm, stop", not "fallback". Never allow a
program-free send after 225.

### B3. §7.3's ix2/ix3 are conditional on a fresh chain read, which breaks the "send blind, re-send" property the instruction exists for
**Where:** SPEC_CORE §7.3 template lines: `ix2 [PAMM.extend_account] … ONLY if pool.data_len < 300`,
`ix3 [ATA.CreateIdempotent] … ONLY if hot's WSOL ATA does not exist`, versus §7.3's own justification
line 267: "the amount never has to be confirmed first, so the migrated exit can be **sent blind and
re-sent without re-reading the account**".

**Why wrong:** ix5 closes `hot`'s WSOL ATA on **every** migrated sell, so the ATA's existence flips
constantly. Two migrated sells overlapping in flight (routine: §7.2/§7.3 multicast one copy per relay
and the exit loop re-sends) race — the second was built with ix3 omitted because the ATA existed at
build time; by landing time the first's ix5 has closed it, the AMM does **not** create
`user_quote_token_account` (the SDK creates it beforehand precisely because the program will not:
`pumpswap_sdk_1.20.0_offlinePumpAmm_excerpt.ts` L178-188), and the whole transaction fails. The position
stays open, fees are burned, and the two forms also shift every instruction index in the bot's error
map — a shift §9's T-M1 twin already has to test ("an existing WSOL ATA → ix3 omitted and every later
index shifts").

**Evidence:** `program/facts/pumpswap_sdk_1.20.0_offlinePumpAmm_excerpt.ts` L168-252 (the SDK rebuilds
from a freshly read `userQuoteAccountInfo` every time — it never re-sends a stale build);
`program/facts/ata_interface_instruction.rs` L31-41 (`CreateIdempotent` = "Creates … **if it doesn't
already exist**"); SPEC_CORE §7.3 line 267.

**Fix:** emit `ATA.CreateIdempotent` **unconditionally**. It adds no account key (hot, wsol_ata, WSOL,
system_program, TOKEN and ATA are all already among the 24), costs 10 transaction bytes, is idempotent
by construction, deletes the race and deletes one index-shift variant. Keep ix2 conditional but state
that `pool.data_len` is re-read per template build and that an unnecessary `extend_account` is the
failure mode to test (T-M1 twin), not a silent no-op.

## Non-blocking (see the returned report for the full list)

S1. **Mis-citations.** §4 line 112 attributes the SDK-2.0.0 sell account-list claim to "E §E11" — E11 is
about `min_sol_output`; the source is `pump_wire.md` §8. §9 line 320 attributes "the identity holds
11,277 of 11,277 on his transactions" to "E §E1" — E1 shows one transaction; the 11,277 count is
`his_semantics.md` §1.4 (census lines 271-273). §7.1 cites "W §5.2, 1,489 of 1,489 landed buys" for the
**182/165 space**; W §5.2 supports only "token_program = the mint's owner"; the allocation is
`token_layout.md` §4 / `target_system.json` `seeded_token_account`.

S2. **§2 error-range facts.** "PumpSwap's 6000–6065" — the shipped AMM IDL carries **74** errors,
**6000–6073** (counted here from `pump_amm_idl_sdk_1.20.0.json`). "Anchor's 2xxx/3xxx" omits Anchor's
**100–103** band (his 0x22 route actually returns `Custom(102)`). Neither changes the conclusion
(201–225 still collide with nothing), but a binding spec should not carry a wrong range.

S3. **§7 "all six byte-exact"** — seven byte layouts are listed before that clause, and E1 has seven
top-level instructions, all byte-exact. Off-by-one.

S4. **§9 host test "lamports 0 + data_len 165 → `Bad`"** is not derivable from §2's classifier: with
`owner = TOKEN` and a well-formed 165-byte body the table returns `Ok` (there is no lamports term
outside `Absent`). Say the fixture's owner is System, or the builder will add a `lamports() == 0 → Bad`
rule §2 does not have. On-chain impact nil (`token_layout.md` §5: a 0-lamport account loads as the
default, data_len 0).

S5. **§6 SELL floor bases differ.** "never below 58,345" is a **route-level** p50
(`target_system.json` `[SellCurveSol].observed.cu_consumed_p50`), the row's ≈56,000 is a
**whole-transaction** figure (E2), and the BUY row's floor is "the measured p99 of the buy alone".
Name the quantity each floor is on.

S6. **§6 MIGRATED SELL build-up omits `extend_account`** (ix2) from 90,000–115,000. The 150,000 start
covers it; the "1.33 × measured" rule must say which variant (with/without ix2, with/without ix3) the
measurement came from.

S7. **§7.3 size figures.** Recomputed here from the message encoding: **≈1,087 B** (27 keys) and
**≈1,153 B** (29 keys) for the full 8-instruction form, vs the spec's ≈1,078 / ≈1,142. Tagged
"computed, not measured" and T-M1 records the truth — harmless, but 9-11 B optimistic.

S8. **Mayhem-mode fee recipients.** §5 row 9 takes `protocol_fee_recipient` from
`GlobalConfig.protocol_fee_recipients` (byte 57); the SDK uses
`getFeeRecipient(globalConfig, pool.isMayhemMode)` and E13 records a separate `reserved_fee_recipients`
list at byte 418. A migrated mayhem coin built from byte 57 is rejected by the AMM. Same gap on the
curve side for index 1 (`pump_wire.md` §8: "mayhem-mode coins need one of the 8 reserved recipients").

S9. **§8 coverage gaps.** No row for pump `6072` / `6073` / `6074` at a sell (all three are reachable
and 6072 is already a §9 test case), none for `201`/`202`/`203` at a sell, none for a failing
`extend_account` at ix2.

S10. **§3 "never a silent `212`"** holds only for a funded tracked wallet; an unfunded address at index 2
loads as the default account and classifies `Absent` → 212. Qualify it.

S11. **§1 "All three read the amount at execution, so the next sale can be built and sent blind"** — the
guard reads the *tracked wallet's* balance, which does not size any sale of ours. Only 0x02/0x03 have
that property.

S12. **§10 deploy window.** `solana program deploy` leaves the upgrade authority on the laptop's default
keypair until `set-upgrade-authority` runs. That window should be named in the runbook and the two
commands run back to back.

S13. **Consider checking index 6 on `0x03`.** The AMM IDL puts **no** `pda`/`relations` constraint on
`user_quote_token_account` (verified here), so the payout account is entirely caller-chosen. A
`classify(accounts[6], accounts[4].address(), accounts[1].address()) != Bad` check would close it.
Lower priority than B1's quote-mint compare.

S14. **T-B2e** is cited in §7.1 as the evidence for the seeded-address re-fill hazard but is defined only
in `SPEC.md` (4 mentions), not in §9. Add a line saying test IDs absent from §9 live in SPEC.md.

S15. **§7 v1 sentence merges two defaults.** Per R §10b an unset **compute unit limit** = 0 CU fails
immediately out of budget; an unset **`loaded_accounts_data_size_limit`** = 0 bytes fails with
`MaxLoadedAccountsDataSizeExceeded` on the first account loaded. §9's T-B1 twin tests the second
correctly; §7's prose attributes the second failure to the first field.

S16. **Keep the entrypoint bound strictly above `MAX_FWD` and assert it.** 32 > 28 is what makes
pinocchio's "extra accounts are ignored" rule safe; if they were ever set equal a 33-account instruction
would be silently forwarded as 28. Add `const { assert!(MAX_FWD < ENTRYPOINT_MAX) }`.

## Verdict

**FAIL** — 3 blocking findings (B1, B2, B3). Everything byte-level that was recomputable
(discriminators, address constants, SPL/System/ComputeBudget instruction bytes, the four account lists,
the classifier offsets, the PDAs, the transaction sizes, the fee identity, the rent formula, the
pinocchio API names and bounds) **checks out**. The failures are all in the AMM instruction's safety
envelope and in what the bot is told to do after a code fires.
