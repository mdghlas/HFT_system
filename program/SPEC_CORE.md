# SPEC_CORE — the binding Phase-1 build spec

**2026-09-17.** Derived from `program/SPEC.md` (1,346 lines, three review rounds), the fact files in `program/facts/`, and `research/docs/verified/{target_system.json, pump_invoker_census.json}`. **This is what gets built**; `SPEC.md` stays the long reference and holds the Phase-2 (bot) material. Where the two disagree about the program, this file wins and §11 says what moved out; where `SPEC.md` and a fact file disagree, the fact file and the real-transaction evidence win, marked inline.

Tags: **[measured]** data/chain · **[source]** program source or official doc · **[design]** a choice with its reason · **[test]** settled by a named test. Fact short names: `pump_wire.md` (W), `his_semantics.md` (H), `token_layout.md` (T), `pinocchio.md` (P), `svm_harness.md` (S), `runtime_rules.md` (R), `spec_evidence.md` (E), `pump_docs_BREAKING_FEE_RECIPIENT.md` (D-BREAK), `pump_docs_SELL_V2.md` (D-SELL), `pump_amm_idl_sdk_1.20.0.json` (AMM-IDL), `pumpswap_sdk_1.20.0_*.ts` (SWAP-SDK).

Names: `hot` = the bot's hot key (fee payer, signer, owner of every token account we create); `seeded` = the per-intent token account from `CreateAccountWithSeed`; `PUMP` = `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`; `PAMM` = `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`; `TOKEN` = `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`; `TOKEN22` = `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb`; `PFEE` = `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ`; `ATA` = `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL`; `WSOL` = `So11111111111111111111111111111111111111112`.

## 1. Scope

**Three instructions. No state, no PDAs, no signer seeds, no config accounts. Never panics.**

| opcode | name | the question only on-chain code can answer at execution time |
|---|---|---|
| `0x01` | `guard` | "is it still slot ≤ deadline, and does the tracked wallet still hold ≥ N?" — before a top-level `pump.buy_exact_sol_in` the bot builds. **No CPI.** |
| `0x02` | `sell_keep` | "sell all but `tokens_to_keep` on the **bonding curve**, whatever the balance is right now" — one CPI to `pump.sell`. |
| `0x03` | `sell_keep_amm` | the same keep semantics on **PumpSwap**, for a position whose curve migrated — one CPI to `PAMM.sell`. **New in this cut, by the user's order.** |

All three read the amount at execution, so the next sale can be built and sent **blind**, before our own fill is confirmed by the processed stream (100–400 ms on ~350 ms slots) [design, SPEC.md §1].

**Explicitly NOT in the program** — each stays specified in `SPEC.md` at the section named, as Phase-2 bot work: no buy CPI (§4.1) · no follow-list logic, no scoring (§1) · no plaintext signal tags (§1) · no `CloseAccount` inside (§2.3) · no post-CPI check, no fee arithmetic (§2.2) · no silent-success path (§1) · no retry loop, orphan sweep or intent close-out (§5.1b, §5.1c, §5.2) · no lane-C create-trigger logic (§4.1b) · no engine-JSON reading (§4.5) · no `buy_v2`/`sell_v2`, no USDC or other quote mints, no Meteora/Raydium (§1). The program-free fallback sells (curve §4.2b; AMM §7.3 below) exist so a redeploy through the user's cold key can never strand a position.

## 2. Common rules

**Crate** [P §2.1, §10]: `#![no_std]`, pinocchio **0.11.2** (`default-features = false, features = ["cpi"]`), `program_entrypoint!(process_instruction, 32)`, `no_allocator!()`, `nostd_panic_handler!()`, handler `#[inline(never)] pub fn process_instruction(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult`. The only 0.11.2 API names used: `AccountView` (`address()`, `owner()`, `owned_by()`, `is_signer()`, `is_writable()`, `lamports()`, `data_len()`, `try_borrow()`), `Address` + `address_eq`, `InstructionView`, `InstructionAccount` (+ `From<&AccountView>`), `cpi::invoke_with_bounds`, `sysvars::clock::Clock` + `Sysvar::get`, `ProgramError::Custom`. There is **no** `key()`, `try_borrow_data()`, `msg!` or `Pubkey` in this version (P §0, §3, §7, §8).

**Dispatch**: `data[0]` is the opcode; empty data → `BadDataLength`, opcode ∉ {0x01, 0x02, 0x03} → `UnknownOpcode`. **All three take exactly 17 bytes**; shorter or longer → `BadDataLength` (his exact-length rule, H §1; no trailers, no flags). Integers are little-endian, read with `u64::from_le_bytes` on an 8-byte array copied from a length-checked slice — never an unchecked index. **Borrows**: every `Ref` from `try_borrow()` is dropped before a CPI (checked `invoke_with_bounds` calls `check_borrow_mut()` on each writable account, P §3–§4).

**Constants embedded in the binary** (`Address::new_from_array`, P §7 option (b)); every array was re-decoded from base58 while writing this file and matches SPEC.md §2.0 and E §E12; a host unit test pins them.

```
PUMP    = [1,86,224,246,147,102,90,207,68,219,21,104,191,23,91,170,81,137,203,151,245,210,255,59,101,93,43,182,253,109,24,176]
PAMM    = [12,20,222,252,130,94,198,118,148,37,8,24,187,101,64,101,244,41,141,49,86,213,113,180,212,248,9,12,24,233,168,99]
TOKEN   = [6,221,246,225,215,101,161,147,217,203,225,70,206,235,121,172,28,180,133,237,95,91,55,145,58,140,245,133,126,255,0,169]
TOKEN22 = [6,221,246,225,238,117,143,222,24,66,93,188,228,108,205,218,182,26,252,77,131,185,13,39,254,189,249,40,216,161,139,252]
WSOL    = [6,155,136,87,254,171,129,132,251,104,127,99,70,24,192,53,218,196,57,220,26,235,59,85,152,160,240,0,0,0,0,1]
SELL_DISCRIMINATOR = [51,230,133,164,1,127,131,173]   // 33e685a4017f83ad
MAX_DEADLINE_HORIZON: u64 = 64                        // slots
MAX_FWD: usize = 28                                   // forwarded-account bound
```

`SELL_DISCRIMINATOR` serves **both** CPI targets: `sha256("global:sell")[..8] = 33e685a4017f83ad` is the curve's `sell` discriminator (W §2) **and** the AMM's (AMM-IDL `instructions[sell].discriminator`); both recomputed here, both match. The argument *names* differ (`amount`/`min_sol_output` vs `base_amount_in`/`min_quote_amount_out`) but both are `u64 LE` in the same positions, so the 24-byte payload is identical in shape. No other program id, PDA or fee address is embedded.

**`MAX_FWD = 28` corrects SPEC.md §2.0/§2.2, which set 24** because "his largest sell route sends 26 for the AMM, which is out of scope". The AMM is now in scope and a cashback PumpSwap sell carries **26** accounts (D-BREAK; E §E12; his 0x09 sends 26 — `target_system.json`), so 24 would reject it as `TooManyAccounts`. 28 = 26 + 2 headroom, ≤ `MAX_STATIC_CPI_ACCOUNTS` (64) and ≤ the entrypoint's 32 [design]. Stack estimate from the `#[repr(C)]` layouts (P §3–§4.1): `[CpiAccount; 28]` 1,568 B + `[InstructionAccount; 28]` 448 B + the entrypoint's `[MaybeUninit<AccountView>; 32]` 256 B + 41 B of data ≈ **2.3 KB**, inside the 4 KiB SBF frame; the build records that `cargo build-sbf` printed no "Stack offset … exceeded max offset of 4096" warning.

**Token-account classifier**, shared by all three. For a view `a` and expected `(M = mint, O = owner)`, `classify(a, M, O)` returns exactly one of — first match wins [T §2, §3, §5]:

| result | condition |
|---|---|
| `Absent` | `a.lamports() == 0 && a.data_len() == 0` — never created, or closed (both token programs leave lamports 0 / data_len 0 / owner System; a never-created address loads the same way) |
| `Bad` | `!(a.owned_by(&TOKEN) \|\| a.owned_by(&TOKEN22))`; or `data_len < 165`; or `owned_by(TOKEN) && data_len != 165` (legacy `Pack::unpack` demands **exactly** 165); or `owned_by(TOKEN22) && (data_len == 355 \|\| (data_len > 165 && data[165] != 2))` (Multisig / `AccountType::Account`). 82 (Mint) and 355 (Multisig) are rejected by these rules |
| `Bad` | `data[0..32] != M` or `data[32..64] != O`; or `data[108] == 0` (uninitialized) or `data[108] > 2` |
| `Frozen` | `data[108] == 2` (`AccountState::Frozen` — persistent, never a race) |
| `Ok(amount)` | `data[108] == 1`; `amount = u64::from_le_bytes(data[64..72])` |

`Absent` is the only benign non-`Ok` outcome; `Bad` always means a bot-side template or index bug; `Frozen` means the mint authority froze it. Each instruction maps these to its own code so the bot never guesses "race" from "bug". His program instead **panics** (`ProgramFailedToComplete`) on a closed account — 5,089 × on 0x07, 273 × on 0x09 (H §1.3, T §2); ours returns a code.

**Error codes** (`u32`, non-zero; `Custom(0)` has the special wire value `1 << 32`, P §6). 201–226 collides with nothing that can reach the bot: pump's are 6000–6093, PumpSwap's 6000–6073 (74 errors in the shipped AMM IDL), Anchor's 100–103 and 2xxx/3xxx, System's single digits, SPL Token's small `TokenError` indices. **201–223 are SPEC.md §2.4's numbers unchanged**; 224–226 are new and belong to `0x03` only (226 added by the byte-level review, finding B1).

| code | name | ix | condition | class for the bot |
|---|---|---|---|---|
| 201 | `BadDataLength` | all | data empty, or length ≠ 17 | template bug |
| 202 | `UnknownOpcode` | dispatch | `data[0]` ∉ {0x01, 0x02, 0x03} | template bug |
| 203 | `NotEnoughAccounts` | all | guard `tracked_min > 0` and < 3; `sell_keep` < 14; `sell_keep_amm` < 21 | template bug |
| 204 | `TooManyAccounts` | 0x02, 0x03 | more than `MAX_FWD` = 28 | template bug (or the venue grew past 28) |
| 211 | `DeadlinePassed` | 0x01 | `clock.slot > deadline_slot` | benign, terminal for this copy |
| 212 | `TrackedNotHolding` | 0x01 | tracked account `Absent`, or `amount < tracked_min` | benign, terminal for this copy |
| 213 | `BadTokenAccount` | all | classifier `Bad`, or (sells) the account's owner ≠ the forwarded token program | **persistent bug** — stop the template, alarm |
| 214 | `TokenAccountAbsent` | 0x02, 0x03 | our token account has lamports 0 and data_len 0 | benign: reconcile |
| 215 | `TokenAccountFrozen` | all | `data[108] == 2` | persistent: alarm, fallback template |
| 216 | `DeadlineTooFar` | 0x01 | `deadline_slot > clock.slot + 64` | template bug |
| 221 | `WrongPumpProgram` | 0x02 | `accounts[11] != PUMP` | template bug |
| 222 | `MissingSignature` | 0x02, 0x03 | the user account is not a transaction signer | template bug |
| 223 | `NothingToSell` | 0x02, 0x03 | `tokens_to_keep >= amount` | benign: reconcile |
| 224 | `WrongAmmProgram` | 0x03 | `accounts[16] != PAMM` | template bug |
| 225 | `BaseMintIsWsol` | 0x03 | `accounts[3] == WSOL` — an **inverted** pool (§5) | template bug — stop the lane, alarm, **no further send of any kind** |
| 226 | `QuoteMintNotWsol` | 0x03 | `accounts[4] != WSOL` — a USDC- or token-quoted pool (§5) | template bug — stop the lane, alarm, **no further send of any kind** |

`#[repr(u32)] enum ExecError { BadDataLength = 201, … }` with `impl From<ExecError> for ProgramError { fn from(e: ExecError) -> Self { ProgramError::Custom(e as u32) } }` (P §6). On the wire: `meta.err = {"InstructionError": [top_level_index, {"Custom": n}]}`. **The bot's classifier keys on (template, instruction index, code), never on the code alone** — the index shifts with the envelope and the optional instructions (SPEC.md §4.0). A CPI failure surfaces at our index carrying the *callee's* code (pump 6003 / 6005 / 6062 / 2006; AMM 6004); we cannot catch it and do not try (P §4).

**Invariants** [SPEC.md §2.5]: no path can panic (no `unwrap`, no unchecked index, `overflow-checks = true` in release **and** `checked_sub` on the only subtraction); our own code writes no account and moves no lamports; no heap; the success path issues no syscall besides `sol_get_sysvar` (0x01) and `sol_invoke_signed_c` (0x02/0x03); every `Err` is a `Custom` from the table.

## 3. Instruction `0x01` — `guard`

**Data — exactly 17 bytes**: `[0]` = `0x01`; `[1..9]` `deadline_slot` u64 LE; `[9..17]` `tracked_min` u64 LE (0 skips the hold check). **There is no "0 disables" for the deadline** (his 0x0e/0x1c have one, H §1.3): a zero makes every landing fail — the fail-safe reading of a bot bug.

**Accounts**, required **only when `tracked_min > 0`** (with 0 the bot passes none and any passed are ignored): `0 mint` (r), `1 tracked_wallet` (r), `2 tracked_token_account` (r, may not exist). This order is the contract; H §3.1's `[token account, mint, wallet]` is **superseded** — a bot following it passes the wallet (a system account with lamports) at index 2 and gets a loud `213`, never a silent `212`. The **Clock sysvar account is not passed**: the slot comes from `Clock::get()` (`sol_get_sysvar`, "does not require the sysvar account to be passed", P §5; gate active on mainnet since slot 321,840,000, E §E6) — this supersedes the design doc's "accounts: Clock sysvar" and saves 33 transaction bytes plus one account lock.

| # | check (first failure returns; nothing written, no CPI) | error |
|---|---|---|
| G1 | `data.len() == 17` | 201 |
| G2 | `slot = Clock::get()?.slot`; `slot > deadline_slot` | 211 |
| G3 | `deadline_slot > slot.saturating_add(64)` | 216 |
| G4 | `tracked_min == 0` → **return `Ok(())`**, nothing else read | — |
| G5 | `accounts.len() < 3` | 203 |
| G6 | `classify(accounts[2], accounts[0].address(), accounts[1].address())` = `Absent` | 212 |
| G7 | … = `Bad` | 213 |
| G8 | … = `Frozen` | 215 |
| G9 | … = `Ok(amount)` and `amount < tracked_min` | 212 |
| G10 | otherwise `Ok(())` | — |

`Clock::get()` can only fail with `UnsupportedSysvar`, unreachable with the gate active. The guard does **not** read the bonding curve: pump's own `6005 BondingCurveComplete` already rejects a trade on a completed curve. With `tracked_min = 1` the guard means "their buy landed and they have not dumped or closed in the same slot"; its measured value on hot triggers is ≈ 0 (same-slot lead sells on 0.5% of triggers), so **the deadline is the guard's main job**.

## 4. Instruction `0x02` — `sell_keep` (bonding curve)

**Data — exactly 17 bytes**, identical to his 0x07 (H §1.1; re-confirmed on 09-14 transactions, E §E2): `[0]` = `0x02`; `[1..9]` `tokens_to_keep` u64 LE (0 = sell everything); `[9..17]` `min_sol_out` u64 LE, forwarded **verbatim** as pump's `min_sol_output` (his 6,974 of 6,974). Pump compares it against the **net** payout, after protocol and creator fees (D-SELL instruction-data table; SDK 2.0.0 floors on `solCost − getFee(...)`, E §E11) — pinned by T-S8c. The program does not enforce a non-zero value; that is a bot builder assert.

**Accounts — the LIVE 16-account `sell` list, in pump's order, with pump's flags, nothing of ours in front.** The IDL names **14** (W §1); the live instruction carries **two more** as Anchor remaining accounts, in this order:

- **index 14 `bonding_curve_v2` (read-only)** = PDA(PUMP, `["bonding-curve-v2", mint]`) — passed even when it does not exist on chain (W §5.3: the PDA was absent and the sell landed);
- **index 15 `buyback_fee_recipient` (writable)** = one of the 8 buyback recipients — the account the April-28 upgrade added: "Add any one of the 8 new fee recipients at the end … **AFTER the bonding-curve-v2 account** … Account needs to be mutable … Sell instruction should have 16 accounts for non cashback coins / 17 for cashback coins" (D-BREAK).

**Order source, in force of evidence**: his landed sell `HpmYdFGd…` at slot 447,010,735, whose inner pump `sell` carries exactly these 16 in this order (W §5.1, full pubkey table); corroborated by the scan (6,609 landed sells with 16 accounts `[…, bcv2, buyback]`, 20 with 17 `[uva, bcv2, buyback]`, W §8), by D-BREAK's counts, and by SDK 2.0.0, which appends `[bonding_curve_v2 (r), buyback_fee_recipient (w)]` and **prepends** `user_volume_accumulator (w)` for cashback coins (E §E11). **Cashback coin → 17 accounts**: `user_volume_accumulator` at 14 — it must be **our** PDA(PUMP, `["user_volume_accumulator", hot]`), never the tracked wallet's — with bcv2/buyback shifted to 15/16.

The indices the program reads: **index 5 `associated_user` = our `seeded` account** (W §5.2 identifies index 5 as the user's token account on the real transaction, and it is *not* an ATA — the IDL puts no PDA constraint on it) and **index 6 `user` = `hot`, the signer**. Index 9 `token_program` must equal index 5's owner (6,629 of 6,629 landed sells pass the mint's owner, W §5.2); index 11 `program` = `PUMP` is our CPI target. Note `sell` reverses `buy`'s 8/9: **8 `creator_vault`, 9 `token_program`** (W §1). Flags are whatever the transaction gave (`InstructionAccount::from(&AccountView)` copies address/writable/signer; the runtime forbids only escalation): writable = {1, 3, 4, 5, 6, 8, uva, buyback}, signer = {6}.

| # | check | error |
|---|---|---|
| S1 | `data.len() == 17` | 201 |
| S2 | `accounts.len() < 14` (IDL minimum; we read up to index 11) | 203 |
| S3 | `accounts.len() > MAX_FWD` (28) | 204 |
| S4 | `accounts[11].address() != PUMP` (`address_eq`) | 221 |
| S5 | `!accounts[6].is_signer()` | 222 |
| S6 | `classify(accounts[5], accounts[2].address(), accounts[6].address())` = `Absent` | 214 |
| S6b | … = `Bad`, **or** `accounts[5].owner() != accounts[9].address()` | 213 |
| S6c | … = `Frozen` | 215 |
| S7 | `Ok(amount)` and `tokens_to_keep >= amount` (his `170`, 8,903 ×: a duplicate copy with nothing to sell) | 223 |
| S8 | `sell_amount = amount.checked_sub(tokens_to_keep)`; `data24 = SELL_DISCRIMINATOR ‖ sell_amount LE ‖ min_sol_out LE` — 24 bytes, exactly the layout on his landed sell (W §5.1: `33e685a4017f83ad618e84b3d40100000000000000000000`); `metas[i] = InstructionAccount::from(&accounts[i])` for **every** `i < accounts.len()` into `[MaybeUninit<InstructionAccount>; MAX_FWD]`; `InstructionView { program_id: &PUMP, accounts: metas, data: &data24 }`; drop every `Ref`; `invoke_with_bounds::<MAX_FWD, AccountView>(&ix, accounts)?` — **all** accounts forwarded, signers empty | pump's error |
| S9 | `Ok(())` — **no post-check, no `CloseAccount`, no return data** | — |

**Why no post-check** [H §4]: pump enforces `min_sol_output` itself (`6003`) and a CPI error aborts the whole transaction, so any check of ours could only run in a state pump already accepted — redundant, and a second place where our arithmetic could disagree with pump's fee schedule (the fee program returns the bps at execution: (0, 95, 30) on every decoded trade, W §9; the config holds market-cap tiers, so a hard-coded 125 bps would be wrong the day a tier is added). His program does the same. `CloseAccount` is a **top-level** instruction the bot appends only when `tokens_to_keep == 0` (his rule: 2,300 of 2,309 nonce-lane closes, 0 of 4,680 with keep > 0; H §1.1, §3.3). Duplicate sprayed copies deduplicate **on chain and cheaply**: after a keep-0 winner a later copy fails S6 (214); after a keep-N winner, S7 (223). A sell copy creates nothing, so a closed seeded address is never re-created by one.

## 5. Instruction `0x03` — `sell_keep_amm` (PumpSwap, migrated position) — NEW

For a position whose curve completed: a curve sell can never succeed again (`6005`; 30 × on his 0x07, H §1.3) and the liquidity sits in the canonical PumpSwap pool. Same keep semantics as `0x02`. **This supersedes SPEC.md §1's non-goal "No AMM (PumpSwap) instruction … a migrated position is sold by a top-level `PumpSwap.sell` built by the bot" and §4.3's "out of this program's scope"** — the user ordered the third instruction; the top-level form survives as the program-free twin (§7.3).

**Data — exactly 17 bytes**: `[0]` = `0x03`; `[1..9]` `tokens_to_keep` u64 LE; `[9..17]` `min_quote_out` u64 LE, forwarded verbatim as `min_quote_amount_out` (the AMM rejects a miss with `6004 ExceededSlippage`, AMM-IDL). **We deliberately differ from him**: his 0x09 is 9 bytes (opcode + keep) and hard-codes `min_quote_out = 0` — an unpriced sell (`target_system.json` `[SellAmm].layout`, `onchain_logic`: "CPI AMM.sell(amount − keep, 0)"). We carry a priced floor, exactly as `0x02` does [design; SPEC.md §4.2's "never 0"].

**CPI target** `PAMM`. **CPI discriminator** `sha256("global:sell")[..8]` = **`33e685a4017f83ad`** — recomputed with python while writing this file and compared against AMM-IDL `instructions[sell].discriminator = [51,230,133,164,1,127,131,173]`: **match**. Same bytes as the curve's `sell`; one constant serves both. **CPI data** `SELL_DISCRIMINATOR ‖ base_amount_in u64 LE ‖ min_quote_amount_out u64 LE` (24 bytes; AMM-IDL arg order).

**Accounts — the LIVE PumpSwap `sell` list, verbatim, nothing of ours in front.** AMM-IDL names **21**; the live instruction carries **3 more** for a graduated pump pool, **5** for a cashback pool.

| # | AMM-IDL name (flags) | what the bot passes | read by us |
|---|---|---|---|
| 0 | `pool` (w) | the canonical pool `PDA(PAMM, ["pool", u16 LE 0, PDA(PUMP,["pool-authority", mint]), mint, WSOL])` (SWAP-SDK `canonicalPumpPoolPda`) | no |
| 1 | `user` (**w, s**) | **`hot`** | **yes**: expected owner of index 5; must be a signer |
| 2 | `global_config` (r) | `PDA(PAMM,["global_config"])` = `ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw` | no |
| 3 | `base_mint` (r) | **our coin** | **yes**: expected mint of index 5; must not be `WSOL` |
| 4 | `quote_mint` (r) | `WSOL` | no |
| 5 | `user_base_token_account` (w) | **our `seeded` account — the coin** | **yes**: balance at `data[64..72]` |
| 6 | `user_quote_token_account` (w) | `ATA(WSOL, hot, TOKEN)` — created before, closed after | no |
| 7 | `pool_base_token_account` (w) | `Pool` byte 139 | no |
| 8 | `pool_quote_token_account` (w) | `Pool` byte 171 | no |
| 9 | `protocol_fee_recipient` (r) | one of AMM `GlobalConfig.protocol_fee_recipients` (byte 57) — **from the AMM config, not the curve doc's list: the live lists differ by one key** (E §E13 addendum) | no |
| 10 | `protocol_fee_recipient_token_account` (w) | `ATA(WSOL, that recipient, TOKEN)` | no |
| 11 | `base_token_program` (r) | the coin's owner program (`TOKEN22`/`TOKEN`) | **yes**: must equal index 5's owner |
| 12 | `quote_token_program` (r) | `TOKEN` | no |
| 13 | `system_program` (r) | `1111…` | no |
| 14 | `associated_token_program` (r) | `ATA` | no |
| 15 | `event_authority` (r) | `PDA(PAMM,["__event_authority"])` = `GS4CU59F31iL7aR2Q8zVS8DRrcRnXX1yjQ66TqNVQnaR` | no |
| 16 | `program` (r) | **`PAMM`** | **yes**: must equal the constant |
| 17 | `coin_creator_vault_ata` (w) | `ATA(WSOL, coin_creator_vault_authority, TOKEN)` | no |
| 18 | `coin_creator_vault_authority` (r) | `PDA(PAMM,["creator_vault", Pool.coin_creator])` (`coin_creator` at byte 211) | no |
| 19 | `fee_config` (r) | `PDA(PFEE,["fee_config", PAMM])` = `5PHirr8joyTMp9JMm6nW7hNDVyEYdkzDqazxPD7RaTjx` | no |
| 20 | `fee_program` (r) | `PFEE` | no |

then the remaining accounts, in exactly this order (SWAP-SDK `sellInstructionsNoPool`, read line by line; E §E12):

| # non-cashback / cashback | account (flags) | condition |
|---|---|---|
| — / 21, 22 | `ATA(WSOL, PDA(PAMM,["user_volume_accumulator", hot]), TOKEN)` (w), then `PDA(PAMM,["user_volume_accumulator", hot])` (w) — **ours** | only if `Pool.is_cashback_coin` (byte 244) |
| 21 / 23 | `pool_v2` = `PDA(PAMM,["pool-v2", base_mint])` (r) | only if `Pool.coin_creator != default` — always true for a pump-graduated pool |
| 22 / 24 | `buyback_fee_recipient` (r) | **the first of the two accounts D-BREAK adds**: "One of the 8 fee recipients. (Second last account, readonly)" |
| 23 / 25 | `buyback_fee_recipient_token_account` = `ATA(WSOL, buyback_fee_recipient, TOKEN)` (**w**) | **the second**: "Quote mint ATA for fee recipient. (Last account, mutable)" — both "added AFTER the pool-v2 account" |

**Totals: 24 accounts (non-cashback), 26 (cashback)**, agreed by three independent sources: D-BREAK ("Sell instructions should have 24 accounts for non cashback coins. Sell instructions should have 26 accounts for cashback coins"); SWAP-SDK `sellInstructionsNoPool` (21 + 1 + 2 = 24, or 21 + 2 + 1 + 2 = 26, E §E12); and **his own 0x09**, `target_system.json` `custom_program_routes[SellAmm].account_mappings` — `n_accounts = 26`, indices 0–20 the IDL names in the IDL order, then 21 `extra_token_acct(5oqxPJ)`, 22 `amm_extra(31Ac5z)`, 23 `per_token_extra`, 24 `fee_program_acct(3BpXnf)` (buyback recipient #3 of the official list), 25 `extra_token_acct(6rVkF4)` — the cashback form `[uva_ata, uva, pool_v2, buyback, buyback_ata]`; `observed.ok = 718`, `fail = 1499`, `cu_consumed_p50 = 84,907`.

| # | check (identical in spirit to `0x02`) | error |
|---|---|---|
| A1 | `data.len() == 17` | 201 |
| A2 | `accounts.len() < 21` (IDL minimum; we read up to index 16) | 203 |
| A3 | `accounts.len() > MAX_FWD` (28) | 204 |
| A4 | `accounts[16].address() != PAMM` (`address_eq`) — the CPI target must be in our instruction's account list (R §2a) | 224 |
| A5 | `!accounts[1].is_signer()` | 222 |
| A6 | `accounts[3].address() == WSOL` → abort **before anything else is read** (inverted pool, below) | 225 |
| A6b | `accounts[4].address() != WSOL` → abort (a USDC- or token-quoted pool: the payout at index 6 would not be SOL, and `min_quote_out` is a lamport-scale number that means nothing in another asset's units). Index 4 is the pool's real `quote_mint` — the AMM IDL ties it to the pool (`relations: ["pool"]`), so it cannot be spoofed | 226 |
| A7 | `classify(accounts[5], accounts[3].address(), accounts[1].address())` = `Absent` | 214 |
| A7b | … = `Bad`, **or** `accounts[5].owner() != accounts[11].address()` | 213 |
| A7c | … = `Frozen` | 215 |
| A7d | `classify(accounts[6], WSOL, accounts[1].address())` is not `Ok` — the payout account must be an initialised WSOL token account owned by the signer (index 6 is constrained by neither the AMM nor the pool; a template bug there would pay a foreign account with `min_quote_out` still satisfied; the template creates it in the same transaction, so `Absent` is a bug too) [final review item 1] | 213 |
| A8 | `Ok(amount)` and `tokens_to_keep >= amount` | 223 |
| A9 | `base_amount_in = amount.checked_sub(tokens_to_keep)`; `data24 = SELL_DISCRIMINATOR ‖ base_amount_in LE ‖ min_quote_out LE`; `metas[i] = InstructionAccount::from(&accounts[i])` for every `i < accounts.len()`; `InstructionView { program_id: &PAMM, accounts: metas, data: &data24 }`; drop every `Ref`; `invoke_with_bounds::<MAX_FWD, AccountView>(&ix, accounts)?` — **all** accounts forwarded verbatim, signers empty | the AMM's error |
| A10 | `Ok(())` — **no post-check**, no `CloseAccount`, no return data. Same reasoning as S9: the AMM enforces the floor itself (`6004`) and its fee bps come from market-cap tiers in the fee program (SWAP-SDK `computeFeesBps`), which we must never re-derive | — |

**The inverted-pool caveat** [measured, `research/docs/verified/pump_invoker_census.json` `pair_orientation`]: "PumpSwap pools are NOT always token/WSOL. **8,604 of 15,693 successful AMM trades (55%) were on INVERTED pools (base_mint = WSOL, quote_mint = the token; 1,501 pools**, tokenized-stock style tokens e.g. NVDA, AMZN, GOOGL, OPENAI 'PreStocks'). On those pools AMM.sell (base_in = SOL) is a token BUY." So on an inverted pool `0x03` would **sell our SOL**, not the coin.

- **What the bot must do**: derive the canonical pool from our mint (`canonicalPumpPoolPda` above — by construction the coin is the base and WSOL the quote), compare it against the `pool` it is about to pass at index 0, and **assert `Pool.base_mint == our coin` and `Pool.quote_mint == WSOL` from the decoded pool account (bytes 43 and 75, E §E12) before building a `0x03` transaction**. A non-canonical or inverted pool is refused in the bot.
- **What the program itself checks**: (a) index 5 must be an initialized token account of the mint at index 3 owned by the signer at index 1, so passing the coin's account against an inverted pool's `base_mint` yields `213` and nothing is sold; (b) A6 rejects `base_mint == WSOL` outright — the migrated-sell template itself creates a WSOL account owned by `hot` at index 6, and without A6 a swapped 5/6 on an inverted pool would pass the classifier and sell our whole WSOL balance; (c) A6b rejects `quote_mint != WSOL` — on a USDC- or token-quoted pool (the census lists `USDC`, `USDC-inv`, `TOKEN-TOKEN` pairs) the classifier passes, the sale succeeds, and the payout lands in a non-SOL asset the bot never priced [design; review finding B1]. Together (a)–(c) leave no way for `0x03` to move an asset other than our coin against SOL. The program has no notion of "our coin" and cannot check more than this.

The **WSOL unwrap is a top-level instruction after ours**, not part of the program: `TOKEN.CloseAccount(wsol_ata → hot)` — the SDK closes the WSOL ATA whenever `quoteMint == NATIVE_MINT` (E §E12), turning the wrapped payout back into lamports on `hot` in the same transaction. The pool-address derivation and the `min_quote_out` formula for the bot are **`SPEC.md` §4.3** (`quote_out = floor((quote_reserve + Pool.virtual_quote_reserves) · base / (base_reserve + base))` minus lp / protocol / creator fees, each `ceil`, bps from the pool's last trade event, never from constants).

## 6. Compute budget

**Measured (LiteSVM/Mollusk, program/TEST_REPORT.md, svm-tests/results/cu.md; supersedes the estimates below):** guard 175 CU
(no accounts) / ~310 (with a tracked account); sell_keep 54,803 (legacy coin) / 58,921 (Token-2022); sell_keep_amm 79,788.
Whole transactions: BUY 78,206 (v1 77,906; failing at the guard 624), SELL keep 0 + close 60,774, MIGRATED SELL 95,173 with
the WSOL ATA absent (86,099 present; `ATA.CreateIdempotent` costs 9,074, not 20–27k). **Limits = 1.33 × measured: BUY
105,000 · curve SELL 81,000 · MIGRATED SELL 127,000** (from the ATA-absent figure). Byte sizes: BUY 1,097 (1,164 with the
three guard accounts; v1 1,072), SELL 790, MIGRATED SELL 1,071 — all under 1,232.

**Builder asserts added by the transaction tests (T-B1 found this):** `min_tokens_out ≥ 1` on every buy — pump rejects
`min_tokens_out = 0` with `6020 BuyZeroAmount` (sells accept `min_sol_out = 0`; buys do not). A first buy from a fresh hot
key also creates `PDA(pump, ["user_volume_accumulator", hot])` (137 bytes, 1,346,200 lamports at the live rate) inside
pump's instruction, paid by `hot`: a one-off the funding script must carry. A freshly created nonce account cannot be spent
in the same slot (its value equals the current durable nonce): create nonces ahead of time. A v1 message must always set
`loaded_accounts_data_size_limit` (unset = 0 → `MaxLoadedAccountsDataSizeExceeded`). `PAMM.extend_account` (§7.3 ix2)
is untested: no pool fixture under 300 bytes exists — dump one before the bot builds that form.


| item | CU | source |
|---|---|---|
| `guard` | **not measured**: ≤ 3 accounts deserialised, one `sol_get_sysvar` (base 100 + size term; the dedicated clock syscall is 140), ≤ 5 32-byte compares, 3 u64 compares → expected **< 1,000**, pinned by Mollusk | R §6, P §8 [test] |
| `sell_keep` | pump `sell` **51,433** (fee CPI 3,360 + `TransferChecked` 2,532 + event self-CPI 2,143) + our wrapper; his 0x07 wrapper measured **3,063** over the CPI, his 0x07 `cu_consumed_p50` **58,345** over 6,974 landings → expect **53,500–54,600** | E §E2, W §9, H §1.1 [test] |
| `sell_keep_amm` | his 0x09 — the same shape (balance read + `PAMM.sell` CPI) — `cu_consumed_p50` **84,907** over 718 landings; expect ours in that band ± our wrapper | `target_system.json` `[SellAmm].observed`; H §1.1 [test] |
| top-level `pump.buy_exact_sol_in` | **67,682** measured; his p50 **72,624**. Token-2022 `InitializeAccount3` 2,149 · `CloseAccount` 1,404 · each System / ComputeBudget instruction 150 | E §E1, E §E2, H §3.4 |

**Limits to request** — the priority fee is charged on the **limit**, not on consumption (DECISIONS #34, R §5), so the limit is a fee lever and a losing copy costs the same priority fee as a winner:

| transaction | expected | start with | rule after measurement |
|---|---|---|---|
| BUY (§7.1) | ≈ 71,000–76,500 | **100,000** (his direct-lane limits are 97,290 / 89,790) | 1.33 × measured, rounded up to the next 1,000, never below the measured p99 of the buy alone → `landing.cu_limit_buy` |
| SELL (§7.2) | ≈ 56,000 (his whole 0x07 sell transaction consumed 56,200) | **100,000** | same; never below 58,345 → `landing.cu_limit_sell` |
| MIGRATED SELL (§7.3) | ≈ 90,000–115,000 (0x09 p50 84,907 + an ATA create ≈ 20–27k + two closes) | **150,000** | 1.33 × measured → `landing.cu_limit_amm_sell` |

## 7. Transaction contracts

Legacy/v0 form. In a **v1** message the two ComputeBudget instructions are dropped and `compute_unit_limit`, the priority fee as an absolute lamport total **and `loaded_accounts_data_size_limit`** move into the message's `TransactionConfig` — an unset v1 limit defaults to **zero** and fails on the first account loaded (R §10b). Byte layouts, each with its source: `AdvanceNonceAccount` `04000000` · `SetComputeUnitLimit` `02 ‖ u32 LE` · `SetComputeUnitPrice` `03 ‖ u64 LE` · `CreateAccountWithSeed` `03000000 ‖ base[32] ‖ u64 LE seed_len ‖ seed ‖ u64 LE lamports ‖ u64 LE space ‖ owner[32]` (104 bytes for a 12-char seed) · `InitializeAccount3` `12 ‖ owner[32]` · `buy_exact_sol_in` `38fc74089edfcd5f ‖ u64 LE spendable_sol_in ‖ u64 LE min_tokens_out` · `Transfer` `02000000 ‖ u64 LE` — **all six byte-exact on his landed buy `3oQb8b6U…`, E §E1**; `CloseAccount` `09` — byte-exact on his landed sell `HpmYdFGd…`, E §E2, and T §6; `ATA.CreateIdempotent` `01` — `facts/ata_interface_instruction.rs` (`AssociatedTokenAccountInstruction::CreateIdempotent` = enum index 1, six accounts); `PAMM.extend_account` `ea66c2cb96483ee5` = `sha256("global:extend_account")[..8]`, recomputed and matching AMM-IDL.

### 7.1 BUY — one per intent, one nonce per intent, one copy per relay

```
ix0  System.AdvanceNonceAccount  [nonce (w), SysvarRecentB1ockHashes111… (r), hot (s)]   04000000
ix1  ComputeBudget.SetComputeUnitLimit                                                   02 ‖ u32 LE
ix2  ComputeBudget.SetComputeUnitPrice                                                   03 ‖ u64 LE
ix3  OUR.guard  [mint (r), tracked_wallet (r), tracked_token_account (r)] or []          01 ‖ deadline ‖ tracked_min  (17 B)
ix4  System.CreateAccountWithSeed [hot (s,w), seeded (w)]                                03000000 ‖ …                 (104 B)
ix5  <token_program>.InitializeAccount3 [seeded (w), mint (r)]                           12 ‖ hot[32]                 (33 B)
ix6  PUMP.buy_exact_sol_in  18 accounts                                                  38fc74089edfcd5f ‖ … ‖ …     (24 B)
ix7  System.Transfer (relay tip) [hot (s,w), tip_account (w)]                            02000000 ‖ u64 LE
```

- **The nonce lane is mandatory; there is no blockhash lane for buys** [SPEC.md §1, §4.0, C2]: the nonce is consumed by the first landing, success or failed execution, so every other copy is dropped at validation for free. The seeded-account collision is **not** a dedup — after the flip's keep-0 sell and `CloseAccount` the address is free again and a queued copy would fill a second time (measured as a real hazard by T-B2e). Builder invariants: one nonce value and one seed per intent, a seed never reused even after its account was closed, `deadline_slot = trigger_slot + 8` (his 0x1c deadline is landing slot + 7/8 in 5,278 of 5,505) with asserts `deadline_slot > bot_slot` and `− bot_slot ≤ 64` (G3 is the on-chain twin). **[2026-09-30: the engine's `landing.deadline_offset_slots` is 1 in all six files (`bot/engine/*.json:3122`, DECISIONS 65(c) ← 62(b)); the `+ 8` above is the `SPEC.md:795` placeholder, kept as written — see `program/PARITY_2026-09-30.md` §3.3.]**
- **ix4 seeded account**: address = `sha256(hot ‖ seed ‖ token_program)`; `space`/`owner` = **182 / `TOKEN22`** for a Token-2022 mint, **165 / `TOKEN`** for a legacy mint (the mint's owner decides both — 1,489 of 1,489 landed buys, W §5.2); `lamports` = the **live** rent-exempt minimum from the `Rent` sysvar or `getMinimumBalanceForRentExemption`, **never a constant** (2026-09-17: 1,574,800 / 1,488,440).
- **ix6**: 18 accounts, **ours substituted at 5 (`associated_user` = `seeded`), 6 (`user` = `hot`) and 13 (`user_volume_accumulator` = PDA(PUMP, `["user_volume_accumulator", hot]`))** — index 13 corrects the design doc, which named only 5 and 6. No `track_volume` byte (1,488 of 1,488). `min_tokens_out` is priced by the bot from projected reserves with an engine allowance (SPEC.md §4.1 steps 1–3, §4.5). Size ≈ **1,164 bytes** with the three guard accounts, 1,100 without; ≤ 1,232.

### 7.2 SELL (curve) — one per exit decision, sent blind at the start of the tick slot

```
ix0  ComputeBudget.SetComputeUnitLimit                                     02 ‖ u32 LE
ix1  ComputeBudget.SetComputeUnitPrice                                     03 ‖ u64 LE
ix2  OUR.sell_keep  16 or 17 accounts = pump's sell list (§4)              02 ‖ keep ‖ min_sol_out  (17 B)
ix3  <token_program>.CloseAccount [seeded (w), hot (w), hot (s)]           09   — ONLY when keep == 0
ix4  System.Transfer (relay tip)                                           02000000 ‖ u64 LE
```

- Built from the buy's list: sell[0..8] = buy[0..8] (ours at 5, 6); **sell[8] = buy[9] (creator_vault), sell[9] = buy[8] (token_program)** — the 8/9 swap; sell[10..12] = buy[10..12]; sell[12] = buy[14] (fee_config); sell[13] = buy[15] (fee_program); then the cashback `user_volume_accumulator` (= buy[13]) if any; then `bonding_curve_v2` (= buy[16], r) and `buyback_fee_recipient` (= buy[17], **w**).
- `keep = 0` for the study's exits (flip / hold5 are "sell all"). `min_sol_out` floors on the **net** payout with the engine allowance and is **never 0** (a builder assert; the program forwards whatever it receives). **Net on a cashback coin (`BondingCurve` byte 82 == 1) also subtracts the cashback bps** [measured 2026-09-19, `svm-tests/results/template_vectors.json` `sell_keep0_close_cashback`: pump compares against gross − fee − creator − cashback; 27,817,306 lands, +1 fails 6003 — bot/SPEC.md §6.2]. **Blockhash lane, no nonce** [design]: a sell must expire (150 slots) so a late copy cannot sell at an unintended price; duplicates are already caught on chain for base + priority fee each; and unlike a buy, a sell copy can never create a position. **Timing**: sent no earlier than the first stream message of the tick slot — a transaction handed to the leader during slot s+1 cannot be included in slot s, so the sell can never execute in the buy's own slot. Size ≈ **790 bytes** (19 keys, 5 instructions).

### 7.3 MIGRATED SELL — the same shape through `0x03`

Trigger: `Custom(6005)` at `sell_keep`/`pump.sell`, or the position book seeing `BondingCurve.complete` (byte 48) flip. This **replaces SPEC.md §4.3's top-level `PumpSwap.sell`** with our instruction; the ATA/WSOL steps around it are kept.

```
ix0  ComputeBudget.SetComputeUnitLimit                                                        02 ‖ u32 LE
ix1  ComputeBudget.SetComputeUnitPrice                                                        03 ‖ u64 LE
ix2  [PAMM.extend_account] [pool (w), hot (s,w), system_program (r), amm_event_authority (r), PAMM (r)]
                                                       ea66c2cb96483ee5  — ONLY if pool.data_len < 300 (SWAP-SDK POOL_ACCOUNT_NEW_SIZE)
ix3  ATA.CreateIdempotent   [hot (s,w), wsol_ata (w), hot (r), WSOL (r), system_program (r), TOKEN (r)]
                                                       01                — ALWAYS (unconditional; see below)
ix4  OUR.sell_keep_amm  24 or 26 accounts = PumpSwap's sell list (§5)     03 ‖ keep ‖ min_quote_out  (17 B)
ix5  TOKEN.CloseAccount [wsol_ata (w), hot (w), hot (s)]                  09   — unwrap, always (WSOL quote)
ix6  [<base_token_program>.CloseAccount] [seeded (w), hot (w), hot (s)]   09   — ONLY when keep == 0
ix7  System.Transfer (relay tip)                                          02000000 ‖ u64 LE
```

- **ix6's condition is now `keep == 0`, not "base_amount_in == the whole confirmed balance"** — because `0x03` reads the balance on chain, `keep == 0` provably leaves 0 and `CloseAccount`'s `NonNativeHasBalance` rule (T §6) cannot bite. That is the whole point of `0x03` over a top-level `PumpSwap.sell`: the amount never has to be confirmed first, so the migrated exit can be sent blind and re-sent without re-reading the account.
- **ix3 is unconditional** [review finding B3]: ix5 closes `hot`'s WSOL ATA on every migrated sell, so its existence flips with every send; a copy built while it existed (ix3 omitted) that lands after another copy's ix5 closed it fails at the AMM, which does not create `user_quote_token_account` (the SDK creates it beforehand for exactly that reason). `CreateIdempotent` is a no-op when the account exists, adds no account key (all six are already among the 24) and ~10 bytes, and removes both the race and one instruction-index variant. ix2 stays conditional on `pool.data_len < 300`, re-read per build; a redundant `extend_account` is the failure mode T-M1 must record.
- Size: one more account key than SPEC.md §4.3's count (our program id) → **27 keys (29 cashback), ≈ 1,090 (≈ 1,155) bytes** with ix3 always present, inside 1,232 — computed, not measured; T-M1 records the exact figure. **Program-free twin**: the same transaction with a top-level `PAMM.sell(base_amount_in, min_quote_amount_out)` at ix4 and an explicit confirmed amount needs no program at all — the AMM analogue of SPEC.md §4.2b and the exit of last resort while a redeploy waits for the cold key (T-M1b proves it).

## 8. Failure semantics

The base fee (5,000 per signature) and the priority fee **on the CU limit** are charged whenever a transaction is **included**, success or failure; everything else reverts, including the tip transfer and the `CreateAccountWithSeed`; a nonce is advanced on any included landing; a transaction that never lands costs nothing [R §5, §7, §8].

| failure | returned by | fee cost | position state / bot action |
|---|---|---|---|
| BUY lands, `err == null` | — | base + priority | **opened**: tokens in `seeded`, size = the TradeEvent's `token_amount` |
| BUY dropped at nonce validation (a copy already won) | runtime, pre-execution | **none** | not opened by this copy; the verdict belongs to the nonce account (SPEC.md §5.1b) |
| `211 DeadlinePassed` at `guard` | us | base + priority, tip reverted | not opened; the nonce advanced ⇒ **every other copy of the intent is dead**. No re-issue |
| `212 TrackedNotHolding` at `guard` | us | base + priority | not opened — their buy has not landed, or they sold. Re-issue at most once as a **new intent** while `slot ≤ deadline − 2` (**unreachable with the engine's `deadline_offset_slots` = 1**: deadline − 2 is before the trigger's slot, so a 212 is terminal; review 2026-10-03, D6) |
| `213` / `215` / `216` / `203` / `201` / `202` at `guard` | us | base + priority | not opened — **template bug: stop the lane, alarm** |
| `Custom(0)` at `CreateAccountWithSeed` | System (`AccountAlreadyInUse`) | base + priority | not opened; on the nonce lane **never routine** — two copies on different nonces, or a reused seed. Stop the buy lane, audit the intent's signatures |
| `6042` at the buy | pump | base + priority | not opened — someone filled ahead of the projected position. **No re-quote, no chase**: the edge is at fill position ≤ 1 |
| `6040` / `6041` / `6005` / `2006` / `6062` at the buy | pump / Anchor | base + priority | not opened — budget, venue or template bug: alarm |
| SELL lands, `err == null` | — | base + priority | **closed** (keep 0, account closed by the top-level `CloseAccount`) or reduced to `keep` |
| `6003` at `sell_keep` | pump | base + priority | still open, tokens intact — re-price from the freshest reserves with a wider allowance and keep sending. **Never a stop** |
| `214 TokenAccountAbsent` at either sell | us | base + priority | closed by an earlier landed copy of ours, **or** the buy has not landed yet — reconcile from the book, never from the code |
| `223 NothingToSell` at either sell | us | base + priority | balance ≤ keep: a keep-N copy landed earlier, or an empty account is owed a sweep |
| `204` / `213` / `221` / `222` / `224` / `225` / `226` at either sell | us | base + priority | still open — **template bug: stop the lane, alarm, no further send of any kind** (in particular never a program-free re-send after 225/226: the same account list down a path with no pool check would buy the token with our WSOL on an inverted pool) [review finding B2] |
| `215 TokenAccountFrozen` at either sell | us | base + priority | still open — nothing can sell a frozen account: **alarm, stop** |
| `6005` at `sell_keep` | pump | base + priority | still open **on the AMM** — switch to the §7.3 template |
| `6004 ExceededSlippage` at `sell_keep_amm` | PumpSwap | base + priority | still open — the AMM's `6003`: re-price and keep sending |
| `6004 MintDoesNotMatchBondingCurve` at `sell_keep` (the **curve**; added 2026-10-03, review D1) | pump | base + priority | still open — the same code number as the AMM's slippage, but on the curve it is persistent (`program/facts/pump_idl_sdk_2.0.0.json`): **template bug: stop, alarm** — never widened and re-sent |
| any non-`Custom` `InstructionError` at our index (`ComputationalBudgetExceeded`, `ProgramFailedToComplete`, …) | runtime | base + priority | **program bug or CU limit too low** — alarm; the program-free twin (§7.3, T-M1b / SPEC.md §4.2b) may be used **only** after the bot's own canonical-pool assertion (§5) has passed on a fresh pool read. None is reachable by design |
| `CloseAccount` error after a successful sell (`IncorrectProgramId`, `NonNativeHasBalance`) | token program | base + priority | **the sell reverted with it** — tokens still held; next send without the close |

## 9. Test plan (nothing here moves real SOL)

Harness [S §0, §5]: **Mollusk 0.15.1** for instruction tests with pinned CU (`Check::compute_units`, `Check::account(..).data_slice(..)`, `.closed()`); **LiteSVM 0.16.0** for end-to-end transactions (signatures, durable nonce, compute budget, the v1 envelope, inner instructions). Compile the tests crate alone, `cargo test --jobs 2 -p <tests-crate>`, one compile at a time, peak RSS in `BUILD_LOG.md`. If the 3.7 GB box cannot compile LiteSVM's tree, keep Mollusk-only here and run the transaction tests on the Frankfurt box.

**Host unit tests** (no SVM): constants decoded from base58 equal the embedded arrays; `SELL_DISCRIMINATOR == sha256("global:sell")[..8]`; dispatch (empty → 201, `[0x04]` → 202, 16 and 18 bytes → 201 for each opcode); field parsing at each offset for all three; the classifier on synthetic bytes (165 legacy → `Ok`; 166 and 182 Token-2022 with `data[165] == 2` → `Ok`; 182 with `data[165] == 1` → `Bad`; 355 → `Bad`; 164 → `Bad`; legacy with 182 → `Bad`; wrong mint / owner → `Bad`; state 0 → `Bad`, 2 → `Frozen`, 3 → `Bad`; lamports 0 + data_len 0 → `Absent`; lamports 0 + data_len 165 → `Bad`; lamports > 0 + data_len 0 → `Bad`; amount read at 64..72); `keep == amount` and `keep > amount` → 223, `keep == amount − 1` → sell_amount 1; the 24-byte CPI payload for a known pair. **`Clock::get()` returns slot 0 on the host and `invoke_*` is a no-op off-chain** (P §4, §5), so the deadline and every CPI are SVM-only.

**Mollusk instruction tests — every check, every code**, with `mollusk.warp_to_slot(S)`:

- **`guard`**: 16/18 bytes → 201 · slot = D+1 → 211 · slot = D → success · deadline 0 → 211 (no "0 disables") · deadline `u64::MAX` and S+65 → 216, S+64 → success · `tracked_min = 0` with **no accounts** → success, **CU pinned** (the hot path) · 2 accounts with min 1 → 203 · index 2 `Account::default()` and a closed account → 212 · index 2 a System account with 165 token-shaped bytes → 213 · index 2 = the tracked **wallet** (the superseded H §3.1 order) → 213, never 212 · wrong mint at 0 / wrong wallet at 1 → 213 · `data[108]` patched 0 → 213, 2 → 215 · amount A with min A+1 → 212, min A → success (**CU pinned**) · a 182-byte and a 166-byte Token-2022 account → success.
- **`sell_keep`** (the real 16-account list; our seeded account 182 bytes owned by `user`): 16/18 bytes → 201 · 13 accounts → 203 · 29 → 204 and **28 runs the CPI with no stack fault** (pins the bound against the real runtime) · index 11 = `PFEE` → 221 · index 6 not signer → 222 · index 5 absent → 214 (not a panic) · index 5 a system account with lamports → 213 · index 5 owned by the other token program than index 9 → 213 · wrong mint / owner / state 0 → 213 · `data[108] == 2` → 215 · keep = A and A+1 → 223 · keep 0 with `min = net(A)` → success, `data_slice(64, 0u64)`, the three inner CPIs present (pfee `9aed8a5ca202a2bb`, `TransferChecked` `0c`, the event self-CPI `e445a52e51cb9a1dbddb7fd34ee661ee`), TradeEvent `token_amount == A` and `sol_amount == gross` **to the unit**, `user` lamports up by exactly `net(A)`, **CU pinned** · keep K → post balance exactly K · `min = net(A)+1` → 6003 and `min = gross` recorded (**T-S8c settles which quantity pump compares**) · completed curve → 6005 · 15 accounts (buyback dropped) → records pump's error · cashback fixture with / without our UVA → success / 6072 · keep 0 with `min = 0` → success (documents that the program enforces no floor) · the whole set repeated on a **legacy Token** coin, **CU pinned separately**.
- **`sell_keep_amm` — T-M2, new** (the real 24-account list on a graduated pool): 16/18 bytes → 201 · 20 accounts → 203 · 29 → 204, 28 → CPI runs · index 16 = `PUMP` → **224** · index 1 not signer → 222 · **index 3 = `WSOL` → 225** · **index 4 = a non-WSOL mint (USDC fixture) with our coin at 3 and our coin account at 5 → 226** (the refutation of review finding B1: without A6b this case sells the whole position for USDC) · index 5 absent → 214 · index 5 a system account → 213 · index 5 owned by the other token program than index 11 → 213 · wrong mint (index 3) / owner (index 1) / state 0 → 213 · `data[108] == 2` → 215 · keep = B and B+1 → 223 · keep 0 with `min_quote_out` = the SDK `sellBaseInput` net quote → success, post balance 0, the AMM's inner instructions present, **CU pinned** · keep K → post balance exactly K · `min_quote_out` = net + 1 → **6004** · the 26-account cashback list → success or the recorded AMM error.

**LiteSVM end-to-end — exactly the §7 templates**, against the **real mainnet binaries** (`pump.so` 10,485,715 bytes padded, `pfee.so` 948,944, **`pamm.so`**, `token2022.so`, `token.so` = p-token, the ATA ELF) with **real dumped accounts**, one `getMultipleAccounts` per coin at one slot (Helius key read from `scorer/.env`, **never printed or written**):

| fixture | accounts to dump |
|---|---|
| a **Token-2022 curve coin** (open curve) | mint, `bonding_curve`, `associated_bonding_curve`, `creator_vault`, `bonding_curve_v2` (expect null), plus the coin-independent `global` (`4wTV1Ymi…`), `fee_config` (`8Wf5TiAh…`), `event_authority` (`Ce6TQqeH…`), `global_volume_accumulator` (`Hq2wp8uJ…`), one normal fee recipient, one buyback recipient, a holder's token account (guard tests), and the snapshot slot for `warp_to_slot` |
| a **legacy Token curve coin** | the same per-coin set |
| a **completed curve** | mint + `bonding_curve` (+ ATA) for the 6005 tests |
| **one real migrated pool** (the same coin if it graduated, else any graduated pump coin) — named from AMM-IDL `sell` | `pool` (disc `f19a6d0411b16dbc`), `base_mint` (the coin), `quote_mint` = the `WSOL` mint, `pool_base_token_account`, `pool_quote_token_account`, AMM `global_config` (`ADyA8hde…`), one `protocol_fee_recipient` **taken from that config** and its `protocol_fee_recipient_token_account` = ATA(WSOL, it, TOKEN), `coin_creator_vault_authority` and `coin_creator_vault_ata`, AMM `fee_config` (`5PHirr8j…`), AMM `event_authority` (`GS4CU59F…`), `pool_v2`, one `buyback_fee_recipient` and its `buyback_fee_recipient_token_account`. (`user_base_token_account` and `user_quote_token_account` are created in-test.) |

- **T-B1 BUY** (legacy message, nonce lane, `tracked_min = 0`, Token-2022 coin, `min_tokens_out` = the exact IDL quote): success; seeded account exists with `data[165] == 2`, amount == TradeEvent `token_amount` == the IDL quote **exactly**; `hot` down by exactly `fee + sol_in + tip + rent`; nonce advanced; whole-tx CU recorded. Twins: the 3-account `CreateAccountWithSeed` form · `tracked_min = 1` variants (A+1 → 212, the wallet at index 2 → 213, past the deadline → 211 with the seeded account **absent** afterwards, `u64::MAX` → 216) · a fresh hot key (the `user_volume_accumulator` creation cost) · the legacy-Token coin · the **v1** envelope (guard at ix1, `meta.fee == 5000 + priority_fee`, and a v1 message without `loaded_accounts_data_size_limit` fails) · `min_tokens_out` = quote + 1 → 6042.
- **T-S1 SELL** after T-B1 (keep 0, `min = net(A)`): success; seeded account **closed**; `hot` receives `net(A) + rent` − fee − tip; TradeEvent to the unit; CU recorded. Twins: `min = net(A)+1` → 6003 · keep K > 0 without the close → balance K · a second copy after T-S1 → 214 · a sell before any buy → 214 · the nonce lane · the v1 envelope · the close present with keep K → `NonNativeHasBalance` and **the sell reverts with it** · the completed-curve fixture → 6005 · the **program-free fallback** (top-level `pump.sell`, our program absent) → success.
- **T-M1 MIGRATED SELL through `0x03` — new**: our seeded account holding B tokens of the graduated coin, `hot`'s WSOL ATA absent, `keep = 0`, `min_quote_out` = the SDK `sellBaseInput` net quote on the fixture reserves. Expect success; `hot`'s lamports rise by that net quote minus fee and tip; **both** the WSOL ATA (ix5) and the seeded account (ix6) closed afterwards; PumpSwap's inner instructions present; exact size and CU recorded. Twins: `min_quote_out` = net + 1 → **6004** at ix4 · a pool shorter than 300 bytes → the `extend_account` form · an existing WSOL ATA → ix3 omitted and every later index shifts (exercises the classifier's build-time record) · keep K > 0 → balance K, ix6 omitted · a second copy after the winner → 214.
- **T-M1b**: the same trade as a **top-level `PAMM.sell`** with an explicit amount, our program absent — success, same payout: the program-free twin of §7.3.

Every failing case also asserts **no `ProgramFailedToComplete`**, the tip account's balance unchanged, the seeded account untouched, and `meta.fee == 5,000 × signers + ceil(cu_price × cu_limit / 1e6)` (the identity holds 11,277 of 11,277 on his transactions, E §E1).

**Measurements recorded** in `BUILD_LOG.md` and `tests/results/cu.md`: CU for `guard` (with and without accounts), `sell_keep` (Token-2022 and legacy), **`sell_keep_amm`**, and the whole BUY / SELL / MIGRATED SELL transactions in both message forms; the `.so` size; the programdata rent at the live rate; the seeded-account rent for 165 / 182; the exact byte size of every template; the absence of a stack-size warning from `cargo build-sbf`.

**Pass criteria for Phase 1**: all host tests green; every Mollusk and LiteSVM case returns exactly the listed code at the listed index (and at the shifted index in its envelope twin); TradeEvent and AMM-event amounts match the formulas to the unit on every success; T-S8c has settled the `min_sol_output` base; **T-M1 + T-M2 have proven `0x03` against the real PumpSwap binary and a real migrated pool**; no test observes a panic; CU pinned; sizes and rent recorded. Only then does the user decide on the deploy and the 0.01 SOL landing test.

## 10. Build and deploy notes

- **Toolchain** [P §10]: `cargo build-sbf --jobs 2`. pinocchio 0.11.2 needs rustc 1.89 = platform-tools **v1.52** (`~/.cache/solana/v1.52/platform-tools`); cargo-build-sbf 3.0.15 defaults to v1.51, so the crate selects it with `[package.metadata.solana] tools-version = "v1.52"`. Default `--arch v0`.
- **Cargo.toml**: `crate-type = ["cdylib"]`; `pinocchio = { version = "0.11.2", default-features = false, features = ["cpi"] }`; no `solana-program`, no `std`; `[profile.release] overflow-checks = true` is **mandatory** (cargo's release default is `false`); `lto` / `codegen-units` / `opt-level` are optional tweaks the build A/Bs in the harness. Dev-dependencies only (a base58 decoder for the constants test). **ELF target ≤ 32 KB**, expected 10–20 KB.
- **Rent** [T §4; E §E5]: `minimum_balance(n) = (128 + n) × lamports_per_byte_year × exemption_threshold`; live mainnet on 2026-09-17 is **5,080 lamports per byte-year, threshold 1.0** = 5,080/byte (165 → 1,488,440; 182 → 1,574,800; 0 → 650,240). **6,960 is the historical rate** his 09-13/14 transactions paid and is wrong today. The program never computes rent; the bot and the deploy script always read the live value.
- **Deploy is user-approved only; nothing in Phase 1 deploys.** The path when approved: generate the program keypair; `solana program deploy … --max-len <2 × ELF> -u m` (the CLI's `--max-len` default is **exactly** the ELF length, not 2×; never pass `--skip-feature-verify`); then `solana program set-upgrade-authority <program id> --new-upgrade-authority <COLD_PUBKEY> --skip-new-upgrade-authority-signer-check`, so the **user's cold key, by pubkey, holds the upgrade authority and never touches the laptop**. No devnet step: the program is proven against the real binaries in the local SVM. A redeploy needs that cold key — which is why every exit has a program-free twin.
- **Never** compile while anything is recording; never two compiles at once; `--jobs 2` on every cargo invocation. **Secrets**: the Helius key in `scorer/.env` is read only by the fixture-dump script and redacted from every output. Hot keys never exist on the laptop; the harness uses throw-away keypairs.

## 11. Deferred to Phase 2 (bot side) — specified in SPEC.md, not implemented now

| item | SPEC.md § |
|---|---|
| The instruction-index map and the build-time record the error classifier reads | §4.0 |
| `min_tokens_out` pricing (reserve projection, IDL quote, allowance floor) | §4.1 steps 1–3 |
| The lane-C create-trigger BUY (`create` / `create_v2` decode, `Global` initial reserves, the `FeeConfig` tier rule) — **shadow-only** until T-B9 / T-C1 pass | §4.1b |
| `min_sol_out` pricing (gross → net → allowance) and the blind-sell projection | §4.2 |
| The program-free FALLBACK SELL (curve) | §4.2b |
| The bot-side pool derivation, `min_quote_out` pricing and the inverted / non-canonical pool refusal for `0x03` | §4.3 + §5 here |
| Tip constants, relay list, the fee identity | §4.4 |
| The engine-JSON keys and the **fail-closed** rule (no hand-typed allowance ever moves SOL) | §4.5 |
| Intent close-out from the **nonce account** (the RECLAIM transaction, signature-status backfill, stream-gap rule) | §5.1b |
| The orphan sweep and the SWEEP transaction | §5.1c |
| The exit loop: retry cadence, allowance ladder, template switching, alarm levels, "never ends while tokens remain" | §5.2 |
| The position-book rule ("opened iff a BUY copy is in a block with `err == null`") | §5.3 |
| The detector's mint-extension refusal list (`TransferFeeConfig`, `TransferHook`, `CpiGuard`, `NonTransferable`, `DefaultAccountState(Frozen)`, `PermanentDelegate`) | §4.1, §2.3 |
| Corrections owed to `CLAUDE.md`, `ARCHITECTURE.md`, `PROGRAM_AND_BOT_DESIGN.md`, `DECISIONS.md`, the engine JSON | §9 |
