# SPL Token / Token-2022 account layouts as they matter to the executor program

Fact-finder TOKEN_LAYOUT, 2026-09-17. Every claim cites the file or URL it was read from.
Tags: **[verified]** = read in source code or measured live; **[documented]** = stated in docs or a
research file; **[inferred]** = follows from verified facts, stated as such.

Raw source copies used for this note (scratchpad, not project):
`interface/src/extension/mod.rs`, `program/src/processor.rs` of `solana-program/token-2022` (main),
`program/src/processor.rs` + `interface/src/instruction.rs` + `interface/src/lib.rs` of `solana-program/token` (main),
`svm/src/account_loader.rs` of `anza-xyz/agave` (master), `rent/src/lib.rs` + `account/src/lib.rs` of
`anza-xyz/solana-sdk` (master), all fetched from raw.githubusercontent.com on 2026-09-17.

## 1. Program ids [verified]

| program | id | source |
|---|---|---|
| SPL Token (legacy) | `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` | `solana-program/token` `interface/src/lib.rs` line 17 `declare_id!` |
| Token-2022 (Token Extensions) | `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | `solana-program/token-2022` `interface/src/lib.rs` line 29 `declare_id!`; line 41 re-declares the legacy id as `inline_spl_token::id()` |

Both are live executable accounts on mainnet, owner `BPFLoaderUpgradeab1e11111111111111111111111`, program-account
space 36 (measured 2026-09-17 via `getAccountInfo` on `api.mainnet-beta.solana.com`, slot ~447,796,013).

Token-2022 `check_program_account(id)` returns `ProgramError::IncorrectProgramId` when the owner passed is not
`Tokenz…` (`token-2022/interface/src/lib.rs` lines 32-35); `check_spl_token_program_account` accepts either id
(lines 46-49). A pump.fun mint may be either program, so the executor must accept **both** owners on the token account
and forward the matching program id to the CPI [verified + inferred].

## 2. Token `Account` layout — 165 bytes, identical base for both programs [verified]

Source: `https://docs.rs/spl-token-interface/latest/src/spl_token_interface/state.rs.html` (the `spl-token` crate's
`state.rs` is a deprecated re-export of `spl_token_interface::state::*`, `https://docs.rs/spl-token/latest/src/spl_token/state.rs.html`).
`impl Pack for Account { const LEN: usize = 165; ... array_refs![src, 32, 32, 8, 36, 1, 12, 8, 36] }`.

| offset | len | field | encoding |
|---|---|---|---|
| 0..32 | 32 | `mint` | Pubkey |
| 32..64 | 32 | `owner` | Pubkey |
| **64..72** | 8 | **`amount`** | u64 little-endian (`u64::from_le_bytes`) |
| 72..108 | 36 | `delegate` | COption<Pubkey>: 4-byte tag at 72..76 (`[0,0,0,0]` = None, `[1,0,0,0]` = Some, anything else = `InvalidAccountData`), key at 76..108 |
| **108** | 1 | **`state`** | `AccountState` `#[repr(u8)]`: 0 `Uninitialized`, 1 `Initialized`, 2 `Frozen` (any other value → `InvalidAccountData`) |
| 109..121 | 12 | `is_native` | COption<u64>: tag at 109..113, u64 LE at 113..121 (Some = wrapped-SOL account, value = rent-exempt reserve) |
| 121..129 | 8 | `delegated_amount` | u64 LE |
| 129..165 | 36 | `close_authority` | COption<Pubkey>: tag 129..133, key 133..165 |

Helpers on the struct: `is_frozen()` = `state == Frozen`; `is_native()` = `is_native.is_some()`;
`is_initialized()` = `state != Uninitialized` (same page).

`Mint::LEN = 82`, `Multisig::LEN = 355` (same page).

Token-2022's own fast check uses the same byte: `is_initialized_account` reads
`const ACCOUNT_INITIALIZED_INDEX: usize = 108; // See state.rs#L99` and requires `input.len() == 165`
(`token-2022/interface/src/extension/mod.rs` lines 336-344).

`Pack::unpack` (legacy program path): `unpack_unchecked` returns `InvalidAccountData` when `input.len() != Self::LEN`
(**exactly** 165 for a legacy token account), then `unpack` returns `UninitializedAccount` when `state == 0`
(`anza-xyz/solana-sdk` `program-pack/src/lib.rs` lines 37-52). So a legacy token account is always exactly 165 bytes.

Corroboration from the target's program [documented, `research/docs/verified/target_system.json`]:
line 132 `"token_account_amount_offset": 64`; reimplementation note (line 134) "read amount at token_acct.data[64..72]";
line 920 "accounts[14].data_len >= 165 else Custom(3102) (closed account)"; line 1175 his program **panics**
(`ProgramFailedToComplete`) when it reads a token account with `data_len < 72` — the closed-by-the-winning-copy case
(5,089 × 0x07, 273 × 0x09). Our program must length-check before reading `[64..72]`.

## 3. Token-2022 extensions: how a token account can be longer than 165 [verified]

Source: `solana-program/token-2022` `interface/src/extension/mod.rs` (main):

- `const BASE_ACCOUNT_LENGTH: usize = Account::LEN;` (line 311) and
  `const BASE_ACCOUNT_AND_TYPE_LENGTH = BASE_ACCOUNT_LENGTH + size_of::<AccountType>()` = 166 (line 314).
- TLV data for **both** mints and accounts starts only after byte 165, never earlier: "we only start writing the TLV
  data after `Account::LEN`, which means we always know that the account type is going to be right after that. We do a
  special case checking for a Multisig length, because those aren't extensible under any circumstances." (lines 296-310).
- `type_and_tlv_indices::<S>(rest)` (lines 316-334): if `rest` (bytes after the base state) is empty → no extensions;
  else `account_type_index = 165 - S::SIZE_OF` relative to `rest` (i.e. **absolute byte 165** for both an 82-byte Mint base
  and a 165-byte Account base), `tlv_start_index = account_type_index + 1` (**absolute 166**), the padding
  `rest[..account_type_index]` (bytes 82..165 of an extended mint) must be all zero, else `InvalidAccountData`.
- `AccountType` `#[repr(u8)]`: **0 `Uninitialized`, 1 `Mint`, 2 `Account`** (lines 1054-1066). Doc: "`Mint`, `Account`,
  and `Multisig` types are determined exclusively by the size of the account, and are not included in the account data.
  `AccountType` is only included if extensions have been initialized."
- `check_min_len_and_not_multisig(input, minimum_len)` (lines 275-281): `input.len() == Multisig::LEN (355) || input.len() < minimum_len` → `InvalidAccountData`.
- `StateWithExtensions::<S>::unpack` (lines 535-541): `check_min_len_and_not_multisig(input, S::SIZE_OF)`, split at
  `S::SIZE_OF`, unpack base (requires initialized), then `unpack_tlv_data` (lines 974-984) which reads the `AccountType`
  byte at absolute 165 and requires it to equal `S::ACCOUNT_TYPE` (`check_account_type`, lines 283-289), else `InvalidAccountData`.
- TLV entry = `type: u16 LE` (2 bytes, `size_of::<ExtensionType>()`), `length: u16 LE` (2 bytes, `Length(U16)`), value;
  `add_type_and_length_to_len(value_len) = value_len + 4` (lines 137-141). A type of 0 (`ExtensionType::Uninitialized`)
  ends the list / is padding (line 1075 doc: "Used as padding if the account size would otherwise be 355").
- `ExtensionType` `#[repr(u16)]` discriminants, counted from the enum order at lines 1073-1140: `Uninitialized` 0,
  `TransferFeeConfig` 1, **`TransferFeeAmount` 2**, `MintCloseAuthority` 3, `ConfidentialTransferMint` 4,
  `ConfidentialTransferAccount` 5, `DefaultAccountState` 6, **`ImmutableOwner` 7**, `MemoTransfer` 8, `NonTransferable` 9,
  `InterestBearingConfig` 10, `CpiGuard` 11, `PermanentDelegate` 12, `NonTransferableAccount` 13, `TransferHook` 14,
  `TransferHookAccount` 15, `ConfidentialTransferFeeConfig` 16, `ConfidentialTransferFeeAmount` 17,
  **`MetadataPointer` 18, `TokenMetadata` 19**, `GroupPointer` 20, `TokenGroup` 21, `GroupMemberPointer` 22, …
- Sizes: `ImmutableOwner` is a zero-sized marker (`pub struct ImmutableOwner;`, `extension/immutable_owner.rs` line 13);
  `TransferFeeAmount { withheld_amount: U64 }` is 8 bytes (`extension/transfer_fee/mod.rs` lines 178-181).
- Account-side extensions that a mint's extension **forces** onto every token account at `InitializeAccount`
  (`required_init_account_extensions`, lines 1296-1308): `TransferFeeConfig` → `TransferFeeAmount`;
  `NonTransferable` → `NonTransferableAccount` + `ImmutableOwner`; `TransferHook` → `TransferHookAccount`;
  `Pausable` → `PausableAccount`; everything else (incl. `MetadataPointer`, `TokenMetadata`) → none.

### How to tell an Account from a Mint or Multisig, given `data_len` and bytes [verified → rule]

| `data_len` | what it is |
|---|---|
| 0 | no account / closed (§5) |
| 82 | Mint without extensions (`Mint::LEN`) |
| 165 | token Account without extensions (both programs) |
| 355 | Multisig, never extensible (`check_min_len_and_not_multisig`) |
| > 82 and ≠ 165, ≠ 355 (Token-2022 only) | extended Mint **or** extended Account: read byte **165** — 1 = Mint, 2 = Account, 0 = uninitialized/no extensions yet, other → invalid. (A legacy-Token account can never have such a length.) |

For the executor's `sell_keep` / `buy_guarded` reads, the sufficient rule is: `owner ∈ {Tokenkeg…, Tokenz…}`,
`data_len >= 165`, `data_len != 355`, `data[108] == 1` (initialized, not frozen), and — if `data_len > 165` — `data[165] == 2`;
then `amount = u64::from_le_bytes(data[64..72])`, `mint = data[0..32]`, `owner = data[32..64]`. [inferred from the above]

## 4. The target's seeded token-account scheme (165 / 182 bytes) [documented + verified arithmetic]

`research/docs/verified/target_system.json`:
- line 66 / 625 / 1037 (tx templates): `CreateAccountWithSeed(base=target, seed 12 hex, 182/2157600 T22 | 165/2039290 legacy)`
  followed by `Token.InitializeAccount3(acct, mint, owner=target)`; line 456 for opcode 0x0e:
  `CreateAccountWithSeed(from=target, base=target, seed=12 hex, lamports=2157600, space=182, owner=Token-2022)`.
- lines 1195-1210 `seeded_token_account`: seed = 12 hex chars, random per intent, same across all multicast copies
  (a re-entry normally draws a new seed: 645 mints with 2 seeds, 15 accounts re-created after close); base = target wallet;
  `space_lamports`: Token-2022 mint → `[182, 2157600]`, legacy Token mint → `[165, 2039290]`;
  `why_182`: "165 base + 1 AccountType + 4 ImmutableOwner TLV + 12 TransferFeeAmount TLV: a one-size-fits-all Token-2022
  allocation (pump mints only carry MetadataPointer+TokenMetadata, so 166 would suffice; extra rent 118,320 lamports is
  refunded on CloseAccount)"; `vs_ATA`: CreateAccountWithSeed (150 CU) + InitializeAccount3 (~4-6k CU) instead of the ATA
  program (~20-27k CU); the ATA program is never used by the target (0 txs); the deterministic-per-intent address lets every
  multicast copy reference the same account and makes duplicate copies fail cheaply at CreateAccountWithSeed
  (`0@CreateAccountWithSeed` = System `AccountAlreadyInUse`, 2,820 × 0x1c, line 1183).
- Arithmetic check of 182 against §3: 165 + 1 (`AccountType`) + (4 + 0) (`ImmutableOwner` TLV) + (4 + 8) (`TransferFeeAmount` TLV)
  = 182 [verified]. Token-2022 `_process_initialize_account` (`program/src/processor.rs` lines 219-222) only requires
  `required_account_len <= new_account_info_data_len` (a lower bound), so over-allocating is accepted; it then writes
  `AccountType::Account` (2) at byte 165 whenever `data_len > 165` (`init_account_type`, `extension/mod.rs` lines 806-819),
  leaving 166..182 zero (TLV type 0 = end). For a pump mint (no required account extensions) a 166-byte allocation is the
  true minimum, as `why_182` says [verified].
- Instruction discriminators: `InitializeAccount3 { owner }` = byte **18** + 32-byte owner (`token/interface/src/instruction.rs`
  lines 740-743; Token-2022 keeps the same numbering); `CloseAccount` = byte **9** (line 710).
- Rent: `Rent::minimum_balance(data_len)` = `(128 + data_len) × lamports_per_byte × exemption_threshold` with
  `ACCOUNT_STORAGE_OVERHEAD = 128` (`solana-sdk/rent/src/lib.rs` lines 86, 143-165). With the classic 3,480 × 2 = 6,960
  per byte: 165 → **2,039,280**, 182 → **2,157,600** (matches the target's 182 figure exactly). **Live mainnet on
  2026-09-17 is different** [verified, measured twice: `api.mainnet-beta.solana.com` and Helius RPC, key redacted]:
  `getMinimumBalanceForRentExemption(165) = 1,488,440`, `(182) = 1,574,800`, and the `SysvarRent111…` account decodes to
  `lamports_per_byte_year = 5080, exemption_threshold = 1.0, burn_percent = 50`. Token-2022 `InitializeAccount` checks
  `rent.is_exempt(lamports, data_len)` against the **live** sysvar (`processor.rs` line 198, `TokenError::NotRentExempt`),
  so an over-funded account passes and the surplus comes back at close. **The program/bot must read the Rent sysvar
  (`Rent::get()`) or the RPC and never hard-code 2,039,280 / 2,157,600.**

## 5. A non-existent (or closed) account, as a program sees it [verified]

- Agave `svm/src/account_loader.rs` (master) lines 626-651: an address that is not in accounts-db is loaded as
  `AccountSharedData::default()` with `rent_epoch = RENT_EXEMPT_RENT_EPOCH`; lines 255-274 (`load_account`): "Does not exist
  and has never been seen" → `AccountSharedData::default()`. `Account` derives `Default` (`solana-sdk/account/src/lib.rs`
  lines 67-82): **lamports 0, data empty (`data_len` 0), owner `Pubkey::default()` = all-zero = the System program
  `11111111111111111111111111111111`, executable false.** RPC `getAccountInfo` on such an address returns `value: null`
  (measured 2026-09-17).
- After `CloseAccount` both token programs make the account look the same: legacy `delete_account` (`token/program/src/processor.rs`
  lines 1042-1045) does `assign(system_program::id())` + `resize(0)` (the older variant, lines 1030-1038, zeroed the data
  instead); Token-2022 `process_close_account` sets lamports to 0 and calls the same `delete_account` (`token-2022/program/src/processor.rs`
  lines 1386-1395). Within the same transaction/slot, later instructions see owner = System, `data_len` 0, lamports 0.
- Target corroboration [documented, `target_system.json` line 1185]: `IncorrectProgramId@CloseAccount` — "losing copies of the
  4-5-copy standalone CloseAccount sweep executing after the winner already closed the account (owner = System) [365]";
  and line 1177 `Ok_without_trade`: his program returns **Ok** with log "token not initialized" when the **mint** has
  0 lamports (16 × 0x0e) — a mint that does not exist yet (creation not landed) is exactly the §5 default account.

## 6. What `CloseAccount` requires [verified]

Legacy Token `process_close_account` (`token/program/src/processor.rs` lines 671-709), accounts
`[0 source (writable), 1 destination (writable), 2 owner/close-authority (signer)]` (`instruction.rs` lines 198-212):
1. `source != destination` else `InvalidAccountData`;
2. `Account::unpack` (exact 165 bytes, initialized) — a closed or never-created account fails here;
3. `!is_native && amount != 0` → `TokenError::NonNativeHasBalance` (**amount must be 0**; a wrapped-SOL account may close with balance);
4. authority = `close_authority.unwrap_or(owner)` must sign (or the account is owned by System/incinerator and destination is the incinerator);
5. all lamports move to destination, source is assigned to System and resized to 0.

Token-2022 `process_close_account` (`token-2022/program/src/processor.rs` lines 1298-1397) adds:
- `check_program_account(source_account_info.owner)` first → `IncorrectProgramId` if the source is not owned by Token-2022 (line 1305);
- base unpacked with `PodStateWithExtensions::<PodAccount>::unpack` (accepts ≥165, ≠355, byte 165 == 2 when longer);
- same `NonNativeHasBalance` rule (line 1315-1317);
- `CpiGuard` with `lock_cpi` set, executing under CPI, and destination ≠ owner → `CpiGuardCloseAccountBlocked` (lines 1328-1335);
- `ConfidentialTransferAccount.closable()`, `ConfidentialTransferFeeAmount.closable()` and
  `TransferFeeAmount.closable()` — the last requires `withheld_amount == 0` else `TokenError::AccountHasWithheldTransferFees`
  (`extension/transfer_fee/mod.rs` lines 183-190);
- if the source is a Mint instead: needs `MintCloseAuthority` and `supply == 0` (`MintHasSupply`); anything else → `UninitializedAccount`.

Consequence for our flow [inferred]: a `sell_keep` with `tokens_to_keep = 0` leaves `amount == 0`, so a `CloseAccount`
may follow in the same transaction (the target does a separate "standalone_cleanup" tx: `SetComputeUnitLimit(50000)`,
`Token.CloseAccount`, tip — `target_system.json` lines 99-104). Pump mints carry only `MetadataPointer` + `TokenMetadata`
(`why_182`), so none of the extra Token-2022 close rules bite unless a mint with `TransferFeeConfig` / `TransferHook` /
`CpiGuard` is ever traded — the detector should refuse mints carrying those extensions rather than rely on it.

## 7. pump.fun `TradeEvent` layout the tests decode [verified]

Emitted as a self-CPI inner instruction whose data is: 8-byte event-CPI tag `e445a52e51cb9a1d` + 8-byte `TradeEvent`
discriminator `bddb7fd34ee661ee` (IDL bytes `[189,219,127,211,78,230,97,238]`,
`research/docs/idls/pumpfunbondingcurve_idl` `events[]`; also `CreateEvent` `1b72a94ddeeb6376`, `CompleteEvent` `5f72619cd42e9808`),
then the Borsh struct in IDL field order (`types[] TradeEvent`, same file). Absolute offsets in the instruction data:

| abs offset | body offset | field | type |
|---|---|---|---|
| 0..16 | — | prefix (event tag + discriminator) | |
| 16..48 | 0..32 | `mint` | pubkey |
| 48..56 | 32..40 | `sol_amount` (fee-exclusive) | u64 LE |
| 56..64 | 40..48 | `token_amount` | u64 LE |
| 64 | 48 | `is_buy` | bool (1 byte, `== 1`) |
| 65..97 | 49..81 | `user` | pubkey |
| 97..105 | 81..89 | `timestamp` | i64 LE |
| 105..113 | 89..97 | `virtual_sol_reserves` (post-trade) | u64 LE |
| 113..121 | 97..105 | `virtual_token_reserves` | u64 LE |
| 121..129 | 105..113 | `real_sol_reserves` | u64 LE |
| 129..137 | 113..121 | `real_token_reserves` | u64 LE |
| 137..169 | | `fee_recipient` | pubkey |
| 169..185 | | `fee_basis_points`, `fee` | u64, u64 |
| 185..217 | | `creator` | pubkey |
| 217..233 | | `creator_fee_basis_points`, `creator_fee` | u64, u64 |
| 233 | | `track_volume` | bool |
| 234..258 | | `total_unclaimed_tokens`, `total_claimed_tokens`, `current_sol_volume` | u64 ×3 |
| 258..266 | | `last_update_timestamp` | i64 |
| 266.. | | `ix_name` (Borsh string: u32 len + bytes), `mayhem_mode`, `cashback_fee_basis_points`, `cashback`, `buyback_fee_basis_points`, `buyback_fee`, … (variable tail) | |

Cross-checks:
- `research/docs/study_final/results/16_b4_fetch/fetch_uncovered.py` lines 11, 106-121: `EVENT_CPI = e445a52e51cb9a1d`,
  `TRADE = bddb7fd34ee661ee`; requires `len(b) >= 16 + 121`; `b[16:48]` = mint, `struct.unpack_from("<QQ", b, 48)` = sol, tok;
  `is_buy = b[64] == 1`; `struct.unpack_from("<QQQQ", b, 105)` = vs, vt, rs, rt. Matches the table exactly.
- `scorer/src/decode.rs` line 94 `TRADE_PREFIX_LEN = 250` (body through `last_update_timestamp`: 32+8+8+1+32+8+8+8+8+8+32+8+8+32+8+8+1+8+8+8+8 = 250 ✔)
  and `decode_trade` lines 1754-1787 reading the fields in exactly the IDL order on the body (after the 16-byte prefix).
- `target_system.json` line 411: `TradeEvent.sol_amount == sol_input` in 717/717 direct buys (fee-exclusive), and the
  bonding-curve account parse at offset 8, 75 bytes: `virtual_token_reserves, virtual_sol_reserves, real_token_reserves,
  real_sol_reserves, token_total_supply u64 ×5; complete bool; creator [32]; is_mayhem_mode u8; is_cashback_enabled u8`
  (lines 115-131). Note the **curve account orders token-before-sol** while the **event orders sol-before-token**.

## 8. Open questions

1. The legacy-mint rent figure in `target_system.json` (`165 / 2039290`) is 10 lamports above the formula value 2,039,280
   (and 2,157,600 for 182 matches exactly). Typo in the research file, or did he really pay 2,039,290? Irrelevant to the
   build (rent is read live), but the file should be corrected if it is a typo.
2. Live mainnet rent (5,080 per byte-year, threshold 1.0 → 1,488,440 for 165 bytes) is lower than the classic 6,960 rate
   the target paid in the 09-13/14 window. Whether that changed between the recording and today or the target simply
   over-funds is not established; either way the executor must take the number from the Rent sysvar.
3. Whether the bot should allocate 166 (true minimum for pump mints) or copy the target's 182 one-size-fits-all: 182 costs
   86,360 lamports more per account than 165 at today's rent (1,574,800 − 1,488,440; refunded on close; the research
   file's 118,320 = 2,157,600 − 2,039,280 is the same gap at the old 6,960 rate) and survives a future pump mint with
   `TransferFeeConfig`; 166 fails `InitializeAccount` (`InvalidAccountData`) on such a mint. Decision for the design doc.
4. Whether any pump.fun mint observed in the archive carries `TransferFeeConfig`, `TransferHook`, `NonTransferable`,
   `DefaultAccountState(Frozen)` or `PermanentDelegate` — not checked here; the detector's mint-extension filter
   depends on it.
5. Legacy `Account::unpack` requires exactly 165 bytes; if the executor ever reads a **legacy** account it must also
   reject `data_len > 165` (impossible for legacy, but the generic ≥165 rule in §3 is Token-2022-shaped).
