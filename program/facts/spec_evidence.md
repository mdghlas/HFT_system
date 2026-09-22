# Evidence gathered by the SPEC author (2026-09-17) — byte-exact decodes and live readings

Everything here was produced during the writing of `program/SPEC.md`; each item names its input.
No API key was used: RPC reads went to the public `https://api.mainnet-beta.solana.com`.
Scratch copies of the two transaction bodies are in the session scratchpad (`buy_tx_3oQb.json`,
`sell_tx_Hpm.json`), extracted with `grep -m1 -F <signature>` from
`/home/mdghlas/target_wallet_live/target_bodies/bodies.jsonl` (326 MB, streamed, never loaded whole).

## E1. His landed direct buy, every top-level instruction, byte-exact
Transaction `3oQb8b6UnhLdoFK2Siip9sexAURLpe4RvkM13d2j45yWg712ywsQnbnmyGBgpbgiws4Kjv37M8w2PysTDiBurmwn`,
slot 447,010,696, version 0, 22 static keys, header {signatures 1, readonly signed 0, readonly unsigned 12},
no lookup tables, `meta.err = null`, fee 60,011,000 lamports.

| # | program | accounts (flags: s = signer, w = writable) | data (hex) | decoded |
|---|---|---|---|---|
| 0 | System | [nonce `B6hb9TFcRkM873EueXBVmKRu5nDuBvaMkLY5q5PQfMoi` (w), `SysvarRecentB1ockHashes11111111111111111111` (r), authority `2CQg…` (s,w)] | `04000000` | `AdvanceNonceAccount` = enum index 4 (u32 LE) |
| 1 | ComputeBudget | [] | `03 d241873000000000` | `SetComputeUnitPrice(814,170,578 µlamports/CU)` |
| 2 | ComputeBudget | [] | `02 e61f0100` + `a91b0000100c09` | `SetComputeUnitLimit(73,702)` + his 7-byte tag (trigger id 7081, lane 16, attempt 12, class 9) |
| 3 | System | [from `2CQg…` (s,w), to `Aozkjxfy…` (w), base `2CQg…` (s)] | `03000000` ‖ base[32] `11c7db4c…72cf` ‖ `0c00000000000000` ‖ `663666356333396261316131` ‖ `20ec200000000000` ‖ `b600000000000000` ‖ owner[32] `06ddf6e1…8bfc` | `CreateAccountWithSeed { base = 2CQg…, seed = "f6f5c39ba1a1" (12 ASCII hex chars, u64 LE length prefix), lamports = 2,157,600, space = 182, owner = TokenzQd… }`; 104 bytes = 4 + 32 + 8 + 12 + 8 + 8 + 32 |
| 4 | Token-2022 | [`Aozkjxfy…` (w), mint `5MCEr4…` (r)] | `12` ‖ owner[32] `11c7db4c…72cf` | `InitializeAccount3 { owner = 2CQg… }` = byte 18 + 32 bytes |
| 5 | pump | 18 accounts (see `pump_wire.md` §6) | `38fc74089edfcd5f 008d380c01000000 fdda4f8c02200000` | `buy_exact_sol_in(4,500,000,000, 35,195,316,067,069)`, 24 bytes, no track_volume byte |
| 6 | System | [from `2CQg…` (s,w), to `J4cL8c22KNLHwheuWxK1SCYBWASWPGhEi6xvcGyf6o3S` (w)] | `02000000 e0c8100000000000` | `Transfer(1,100,000)` = enum index 2 + u64 LE |

Flags of the 18 buy accounts as sent (index: flag): 0 r, 1 w, 2 r, 3 w, 4 w, 5 w, 6 s+w, 7 r, 8 r, 9 w, 10 r, 11 r,
12 r, 13 w, 14 r, 15 r, 16 r (bonding_curve_v2), 17 w (buyback fee recipient). This matches the IDL flags for 0–15
(`pump_wire.md` §1) and the official doc for 17 ("Account needs to be mutable", `pump_docs_BREAKING_FEE_RECIPIENT.md`).

Fee identity: `5,000 + ceil(814,170,578 × 73,702 / 1e6)` = 5,000 + 60,006,000 = **60,011,000** = `meta.fee` ✓.
CU: log `Program 6EF8… consumed 67682 of 70953` → preamble consumed 73,702 − 70,953 = **2,749** = 150 (nonce) + 150 + 150
(two ComputeBudget) + 150 (CreateAccountWithSeed) + **2,149** (`InitializeAccount3`, logged) ✓; pump `buy_exact_sol_in`
**67,682**; tip transfer 150; total 70,581 of 73,702.
Pre/post lamports of the seeded account: 0 → 2,157,600.

## E2. His landed router sell (0x07), every top-level instruction, byte-exact
Transaction `HpmYdFGduDnzvWbZiQ1iQf7Roy6e59ESxrYfAkzkEXzfdW9JuyniZemd4qqgQLChmr6VJd45GaJoY5j7imWaboV`,
slot 447,010,735, version 0, 20 static keys, header {1, 0, 9}, `meta.err = null`, fee 5,000 (no priority fee).

| # | program | accounts | data (hex) | decoded |
|---|---|---|---|---|
| 0 | ComputeBudget | [] | `02 00710200` + `a91b000002` | `SetComputeUnitLimit(160,000)` + 5-byte tag |
| 1 | `3hGfVcg8…` (his router) | 17 accounts, flags: 0 r, 1 w, 2 w, 3 w, 4 w, 5 w, 6 s+w, 7 r, 8 w, 9 r, 10 w, 11 r, 12 r, 13 r, 14 w (`B17Y67…` user_volume_accumulator), 15 r (`51NMHoz…` bonding_curve_v2), 16 w (`5cjcW9w…` buyback) | `07` ‖ `0000000000000000` ‖ `0000000000000000` | opcode 0x07, tokens_to_keep 0, min_sol_out 0 (17 bytes) |
| 2 | Token-2022 | [`Aozkjxfy…` (w), dest `2CQg…` (s,w), owner `2CQg…` (s,w)] | `09` | `CloseAccount` = byte 9 |
| 3 | System | [from `2CQg…`, to `node1VwH169UqyJHr5MYCH3EBuwrdvn5KHXAkhEEfav`] | `02000000 40420f0000000000` | `Transfer(1,000,000)` |

The inner pump `sell` his router emitted has **16** accounts: his indices 0–13 and 15–16; his index 14 (the
user_volume_accumulator) was **not** forwarded (`pump_wire_evidence.json` sells[0].inner_all[0]: 16 accounts). So
"forwards all accounts verbatim" in `target_system.json` is not literally what his 0x07 does on this coin; what pump
received was `[14 IDL accounts, bonding_curve_v2, buyback_fee_recipient]`. Two more 0x07 sells in the same evidence
file (`26KZkzwq…` keep 2,013,056,503,393 → post balance 2,013,056,503,393; `3tDGawE4…` keep 14,091,395,523,493 →
post balance 14,091,395,523,493) re-confirm the 17-byte layout and the keep semantics on **09-14** transactions
(slots 447,010,725 / 447,010,716), i.e. after the 09-06 disassembly.
He marks the mint (2) and the event authority (10) writable on sells; the IDL needs neither writable.

CU from `logMessages`: ComputeBudget 150; router 0x07 **54,496** total, of which pump `sell` **51,433** (fee CPI 3,360,
`TransferChecked` 2,532, event self-CPI 2,143) → his wrapper + CPI overhead = **3,063**; Token-2022 `CloseAccount`
**1,404**; tip transfer 150. Whole transaction **56,200** of 160,000.

## E3. Curve arithmetic checked to the unit against the six TradeEvents in `pump_wire_evidence.json`
Pre-trade reserves backed out of each event (`vs_pre = vs_post − sol_amount`, `vt_pre = vt_post + token_amount` for
buys; the reverse for sells).

Buys (`3oQb8b6U…`, `27Qc3szq…`, `keWqacuU…`):
- IDL quote `tokens_out = floor((net_sol − 1) · vt_pre / (vs_pre + net_sol − 1))` = TradeEvent `token_amount`
  **exactly, 3 of 3** (40,261,130,067,043 / 33,678,628,301,633 / 120,276,879,274,416).
- `studylib.buy_tokens(vs, vt, s_net) = vt − (vs·vt)//(vs + s_net) − 1` is **above** the fill by 8,408 / 27,433 /
  4,644 raw units (6-decimal tokens: 0.008 / 0.027 / 0.005 tokens; relative 2e-7). It is a study approximation, not
  the program's rounding. A test that demands "== studylib within 1 unit" on a buy would fail; the IDL formula is the
  reference.
- Fees: protocol `ceil(net_sol · 95 / 10,000)` and creator `ceil(net_sol · 30 / 10,000)` match `fee` / `creator_fee`
  exactly, 3 of 3.

Sells (`HpmYdFGd…`, `26KZkzwq…`, `3tDGawE4…`):
- `sol_amount = floor(t · vs_pre / (vt_pre + t))` = TradeEvent `sol_amount` **exactly, 3 of 3**
  (223,374,737 / 1,044,663,431 / 1,229,804,972).
- `studylib.sell_sol(vs, vt, t) = vs − (vs·vt)//(vt + t)` is exactly **+1 lamport** on all three (it is the ceiling form).
- Fees `ceil(sol · 95 / 10,000)` and `ceil(sol · 30 / 10,000)` exact, 3 of 3; user receives
  `sol_amount − fee − creator_fee` (`pump_wire.md` §5.1 lamport check).

## E4. Seeded-account derivation reproduced on his account
`sha256(base ‖ seed ‖ owner)` with base = `2CQg…` (32 bytes), seed = the 12 ASCII bytes `f6f5c39ba1a1`, owner =
`TokenzQd…` gives `AozkjxfyAg8zSkEuSvGo27Wyy8Gqea252EY5vhJtqHUa` = the account his instruction #3 created ✓
(formula: `runtime_rules.md` §9a).

## E5. Live rent, read 2026-09-17 at slot 447,801,351 (public RPC, no key)
`getMinimumBalanceForRentExemption`: 0 → 650,240; 165 → 1,488,440; 166 → 1,493,520; 182 → 1,574,800.
`SysvarRent111…` decodes to `lamports_per_byte_year = 5,080`, `exemption_threshold = 1.0`, `burn_percent = 50`.
Formula check: (128 + 165) × 5,080 × 1.0 = 1,488,440 ✓. The 2,157,600 he paid for 182 bytes on 09-14 is the
classic (128 + 182) × 3,480 × 2 = 6,960-per-byte figure; Token-2022 accepts over-funding (`token_layout.md` §4).

## E6. Feature gates, from LiteSVM 0.16.0's mainnet snapshot (`~/.cargo/registry/src/…/litesvm-0.16.0/src/features.rs`,
"sourced from the cluster on 2026-08-24") and `agave-feature-set-4.2.2/src/lib.rs`
- `get_sysvar_syscall_enabled` (`CLCoTADvV64PSrnR6QXty6Fwrt9Xc6EdxSJE4wLRePjq`, SIMD-0127 `sol_get_sysvar`) —
  **active, slot 321,840,000** (features.rs line 531). pinocchio 0.11.2's `Clock::get()` is
  `impl_sysvar_get!(CLOCK_ID, 0)`, the variant that calls the generic `sol_get_sysvar`
  (`pinocchio-0.11.2/src/sysvars/{mod.rs, clock.rs:81-82}`), so the deadline guard's syscall is live on mainnet.
- `increase_cpi_account_info_limit` active (line 667); `replace_spl_token_with_p_token` active (line 680);
  `mask_out_rent_epoch_in_vm_serialization` active (line 632).
- **Not in the active list** (as of 2026-08-24): `raise_cpi_nesting_limit_to_8` (SIMD-0268), `increase_tx_account_lock_limit`,
  `stricter_abi_and_runtime_constraints`, `account_data_direct_mapping`. `enable_tx_v1` post-dates the snapshot
  (feature account `txv1aq…` activated at slot 447,054,464, `svm_harness.md` §3).

## E7. Mollusk check builder (`~/.cargo/registry/src/…/mollusk-svm-result-0.15.1/src/check.rs`)
`AccountCheckBuilder`: `closed()` (line 137), `data(&[u8])` (142), `executable(bool)` (147), `lamports(u64)` (152),
`owner(&Pubkey)` (157), `rent_exempt()` (162), `space(usize)` (167), **`data_slice(offset: usize, data: &[u8])` (172)**,
`build()` (177). `Check::{compute_units, time, success, err, instruction_err, program_result, return_data, account,
all_rent_exempt, inner_instruction_count}` (lines 44–90).

## E8. The unidentified discriminator
`623691610246ad2b` = `sha256("global:distribute_fee_to_holders")[:8]`, an instruction of the SDK 2.0.0 IDL
(`pump_idl_sdk_2.0.0.json`): holder-rewards fee distribution, unrelated to buys and sells.

## E9. pump IDL facts used by the SPEC (`pump_idl_sdk_2.0.0.json`, 94 errors)
Errors a sell or buy can propagate that bear on our contract: 6003 `TooLittleSolReceived`, 6005 `BondingCurveComplete`,
6022 `SellZeroAmount`, 6023 `NotEnoughTokensToSell`, 6027 `NotEnoughRemainingAccounts`, 6040
`BuyNotEnoughSolToCoverRent`, 6041 `BuyNotEnoughSolToCoverFees`, 6042 `BuySlippageBelowMinTokensOut`, 6057
`BuybackFeeRecipientNotAuthorized`, **6062 `BuybackFeeRecipientMissing`**, 6072 `MissingCashbackAccounts`, 6073
`InvalidCashbackAccumulator`, **6074 `InvalidBondingCurveV2`** ("bonding_curve_v2 remaining account is missing or
invalid"). `BondingCurve` account layout (after the 8-byte discriminator `17b7f83760d8ac60`): virtual_token_reserves
u64 @8, virtual_quote_reserves u64 @16, real_token_reserves u64 @24, real_quote_reserves u64 @32, token_total_supply
u64 @40, complete bool @48, creator [32] @49, is_mayhem_mode bool @81, **is_cashback_coin bool @82**, quote_mint [32]
@83, creator_fee_bps u64 @115, can_edit_creator_fee bool @123, is_holder_reward bool @124 (on-chain size 151).
`UserVolumeAccumulator` (disc `56ff700e66359afa`): user [32], needs_claim bool, 4 × u64/i64, bool, 4 × u64 = 98 bytes
+ 8 = 106 bytes minimum. `OptionBool` = struct with one bool field (one byte on the wire, trailing, optional).

## E10. Installed CLI flags (solana-cli 3.0.15, `--help` text)
`solana program deploy`: `--max-len <max_len>` "Maximum length of the upgradeable program [default: the length of the
original deployed program]" (so there is **no** 2× headroom by default); `--upgrade-authority <UPGRADE_AUTHORITY_SIGNER>`
"[default: the default configured keypair]"; `--program-id <PROGRAM_ID>` "must be a signer for initial deploys";
`--skip-feature-verify` "Don't verify program against the activated feature set … a program containing a syscall not
yet active on mainnet will succeed local verification, but fail during the last step of deployment" (i.e. the default
deploy verifies our syscalls against mainnet's feature set); `--final` makes it non-upgradeable.
`solana program set-upgrade-authority <PROGRAM_ADDRESS> --new-upgrade-authority <NEW_UPGRADE_AUTHORITY>` accepts a
pubkey with `--skip-new-upgrade-authority-signer-check`.

## E11. (round 2) pump `sell.min_sol_output` is compared against the NET payout — client-side evidence, pinned by test T-S8c
Read 2026-09-17 by the SPEC author, round 2.
- Official pump doc for `sell_v2` (`program/facts/pump_docs_SELL_V2.md`, copied from github.com/pump-fun/pump-public-docs
  `docs/SELL.md`), instruction-data table row 2: `min_sol_output` — "Minimum quote amount the seller is willing to receive
  **after protocol and creator fees**."
- `@pump-fun/pump-sdk@2.0.0`, `https://unpkg.com/@pump-fun/pump-sdk@2.0.0/src/bondingCurve.ts`:
  `getSellSolAmountFromTokenAmount` returns `solCost.sub(getFee({ …, amount: solCost, isNewBondingCurve: false }))`, where
  `solCost = getSellSolAmountFromTokenAmountQuote({ inputAmount: amount, virtualTokenReserves, virtualQuoteReserves })`
  — i.e. the gross curve output minus the fees.
- `https://unpkg.com/@pump-fun/pump-sdk@2.0.0/src/fees.ts`: `getFee` = `fee(amount, protocolFeeBps).add(fee(amount, creatorFeeBps))`
  (creator part only when the curve has a creator), `fee(amount, bps) = ceilDiv(amount.mul(bps), 10_000)`,
  `ceilDiv(a, b) = a.add(b.subn(1)).div(b)` — the same `ceil(sol · 95 / 10,000) + ceil(sol · 30 / 10,000)` that E §E3
  reproduces to the lamport on his three sells.
- `https://unpkg.com/@pump-fun/pump-sdk@2.0.0/src/sdk.ts`: the public `sellInstructions({ …, amount, solAmount, slippage, … })`
  takes the caller's `solAmount` (the value the SDK's own quote helper above returns), applies
  `solAmount.sub(solAmount.mul(new BN(Math.floor(slippage * 10))).div(new BN(1000)))` (slippage as a fraction, e.g. 0.01),
  and passes the result as the second argument of `.sell(amount, solAmount)`, i.e. as `min_sol_output`.
- Conclusion used by SPEC §4.2: the client floors on the NET payout. Flooring on net is also the safe choice under either
  on-chain reading (if pump compared the gross output, a net-based floor would merely be looser). T-S8c pins the on-chain
  comparison with three cases (net → success, net + 1 → `6003`, gross → recorded, expected `6003`).

## E12. (round 2) PumpSwap `sell` — the live account list, from the SDK that pump.fun ships
Sources, all fetched 2026-09-17 and copied into `program/facts/`: `pump_amm_idl_sdk_1.20.0.json` (the IDL inside
`@pump-fun/pump-swap-sdk@1.20.0`, `src/idl/pump_amm.json`), `pumpswap_sdk_1.20.0_pda.ts`, `pumpswap_sdk_1.20.0_sell.ts`,
`pumpswap_sdk_1.20.0_offlinePumpAmm_excerpt.ts` (the `sellInstructionsNoPool`, `swapAccounts`, `withWsolAccount` and
`accountExists` functions, lines 425–510, 895–1082, 1375–1440 of the 1,577-line file).
- IDL `sell`: discriminator `33e685a4017f83ad` (the same bytes as the curve's `sell`), args `base_amount_in: u64`,
  `min_quote_amount_out: u64`, **21 accounts** in this order: 0 pool (w), 1 user (w, s), 2 global_config, 3 base_mint,
  4 quote_mint, 5 user_base_token_account (w), 6 user_quote_token_account (w), 7 pool_base_token_account (w),
  8 pool_quote_token_account (w), 9 protocol_fee_recipient, 10 protocol_fee_recipient_token_account (w),
  11 base_token_program, 12 quote_token_program, 13 system_program, 14 associated_token_program, 15 event_authority,
  16 program (`pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`), 17 coin_creator_vault_ata (w), 18 coin_creator_vault_authority,
  19 fee_config, 20 fee_program (`pfeeUx…`). Identical to the local `research/docs/idls/pumpfunammprogram_idl` (2026-09-05).
- `sellInstructionsNoPool` remaining accounts, in order: `[uva_quote_ata (w), user_volume_accumulator (w)]` **only if
  `pool.isCashbackCoin`**; then `pool_v2` (r) **if `pool.coinCreator != default`** (always true for a pump-graduated pool);
  then `buyback_fee_recipient` (r) and `buyback_fee_recipient_token_account` (w). Totals: 21 + 1 + 2 = **24** (non-cashback),
  21 + 2 + 1 + 2 = **26** (cashback) — exactly the official doc's counts (`pump_docs_BREAKING_FEE_RECIPIENT.md`: "Sell
  instructions should have 24 accounts for non cashback coins, 26 for cashback coins", "One of the 8 fee recipients (second
  last, readonly), Quote mint ATA for fee recipient (last, mutable)").
- His `0x09` route (`research/docs/verified/target_system.json` `custom_program_routes[0x09].account_mappings`, 26 accounts):
  0–20 are the IDL names in the IDL order; 21 `extra_token_acct`, 22 `amm_extra`, 23 `per_token_extra`,
  24 `fee_program_acct(3BpXnf)` (= buyback recipient #3 of the official list), 25 `extra_token_acct(6rVkF4)` — the cashback
  form `[uva_ata, uva, pool_v2, buyback, buyback_ata]`, consistent with the SDK.
- Around the sell the SDK emits: `createAssociatedTokenAccountIdempotent(user WSOL ATA)` when it does not exist (before), and
  `CloseAccount(user WSOL ATA → user)` under `TOKEN_PROGRAM_ID` when `quoteMint == NATIVE_MINT` (after, to unwrap);
  `sellInstructions` wraps that in `withFixPoolInstructions`, which prepends `extend_account { account: pool, user }`
  when the pool account is shorter than `POOL_ACCOUNT_NEW_SIZE = 300` bytes.
- Quote arithmetic (`sell.ts` `sellBaseInput`): `quote_out = floor((quote_reserve + virtual_quote_reserves) · base /
  (base_reserve + base))`; `lp_fee`, `protocol_fee`, `coin_creator_fee` each `ceil(quote_out · bps / 10,000)` from
  `computeFeesBps` (market-cap tiers); `final = quote_out − lp − protocol − creator`; `minQuote = final × (1 − slippage/100)`
  — the AMM floor is also NET of fees (IDL error 6004 `ExceededSlippage`).
- PDAs (`pda.ts`), derived with the same script `pump_wire.md` §5.3 used and checked on chain at slot 447,809,675
  (public RPC, no key): `GLOBAL_CONFIG = PDA(pAMM, ["global_config"]) = ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw`
  (owner pAMM, 949 bytes, disc `95089ccaa0fcb0d9`); `EVENT_AUTHORITY = PDA(pAMM, ["__event_authority"]) =
  GS4CU59F31iL7aR2Q8zVS8DRrcRnXX1yjQ66TqNVQnaR` (system-owned, funded); `FEE_CONFIG = PDA(pfee, ["fee_config", pAMM]) =
  5PHirr8joyTMp9JMm6nW7hNDVyEYdkzDqazxPD7RaTjx` (owner pfee, 4,097 bytes, disc `8f3492bbdb7b4c9b`); canonical pool =
  `PDA(pAMM, ["pool", u16 LE 0, PDA(pump, ["pool-authority", mint]), mint, WSOL])`; `pool_v2 = PDA(pAMM, ["pool-v2", mint])`;
  `user_volume_accumulator = PDA(pAMM, ["user_volume_accumulator", user])`; `coin_creator_vault_authority =
  PDA(pAMM, ["creator_vault", pool.coin_creator])`; the three quote-side ATAs are `ATA(quote_mint, owner, quote_token_program)`
  under `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` (IDL `pda.program` bytes = that program id). The IDL's `fee_config`
  seed constant `0c14defc…a863` is the byte form of `pAMMBay…` (checked).
- `Pool` account (IDL `types[Pool]`, disc `f19a6d0411b16dbc`): pool_bump u8 @8, index u16 @9, creator [32] @11,
  base_mint @43, quote_mint @75, lp_mint @107, pool_base_token_account @139, pool_quote_token_account @171,
  lp_supply u64 @203, coin_creator @211, is_mayhem_mode bool @243, is_cashback_coin bool @244,
  virtual_quote_reserves i128 @245, creator_fee_bps u64 @261, can_edit_creator_fee bool @269.
- Byte arrays for the constants a test may need: `pAMM = [12,20,222,252,130,94,198,118,148,37,8,24,187,101,64,101,244,41,141,49,86,213,113,180,212,248,9,12,24,233,168,99]`,
  `WSOL = [6,155,136,87,254,171,129,132,251,104,127,99,70,24,192,53,218,196,57,220,26,235,59,85,152,160,240,0,0,0,0,1]`,
  `ATA = [140,151,37,143,78,36,137,241,187,61,16,41,20,142,13,131,11,90,19,153,218,255,16,132,4,142,123,216,219,233,248,89]`,
  `PFEE = [12,53,255,169,5,90,142,86,141,168,247,188,7,86,21,39,76,241,201,44,164,31,64,0,156,81,106,164,20,194,124,112]`.

## E13. (round 2) What `FINAL_MATH_ENGINE.json` does and does not carry (read 2026-09-17, file dated 15:00)
`grep -o -i -E '"[a-z_]*(slipp|allow|tracked|deadline|nonce|keep|min_tokens|min_sol|bps)[a-z_]*"'` returns nothing.
`classes[]` carry `lane, class, group, act, size_sol (1.0), max_fill_position (1), coin_age_slots, busy_max_other_wallets,
edge_per_sol, exit { base (flip for W, hold5 for C), overlay_enabled false, overlay, protect { lead_sell, creator_sell,
timeout_slots 90 } }`; `landing` carries `relays [helius_sender_fra, jito_fra], tips_lamports { buy 1100000, sell 1000000,
jito_sell 110000 }, priority_fee_lamports { buy 0, sell 0 }, failed_copy_budget_sol_per_hour 0.0, same_slot_share null,
index_gap_p50 null, status "PENDING landing test (Phase 3)"`; `risk` is "filled by the user, never by the study".
No key for a buy or sell slippage allowance, `tracked_min`, or the deadline offset exists: SPEC §4.5 names the keys the
engine owner must add before Phase 2 reads the file.
- (E12 addendum) AMM `GlobalConfig` (`ADyA8hde…`, read live at slot 447,811,077, public RPC, no key; layout from
  AMM-IDL `types[GlobalConfig]`: admin @8, lp_fee_basis_points u64 @40, protocol_fee_basis_points u64 @48, disable_flags u8 @56,
  protocol_fee_recipients [pubkey; 8] @57, coin_creator_fee_basis_points u64 @313, admin_set_coin_creator_authority @321,
  whitelist_pda @353, reserved_fee_recipient @385, mayhem_mode_enabled bool @417, reserved_fee_recipients [pubkey; 7] @418,
  is_cashback_enabled bool @642, buyback_fee_recipients [pubkey; 8] @643, buyback_basis_points u64 @899, boost_authority @907,
  boost_enabled bool @939, creator_fee_configurable bool @940, max_configurable_creator_fee_bps u64 @941; 949 bytes):
  lp 20 bps, protocol 5 bps, coin creator 5 bps, buyback 5,000 bps of the protocol fee; `protocol_fee_recipients` =
  `62qc2CNX…, 7VtfL8fv…, 7hTckgnG…, 9rPYyANs…, AVmoTthd…, FWsW1xNt…, G5UZAVbA…, JCRGumoE9Qi5BBgULTgdgTLjSgkCMSbF62ZZfGs84JeU`
  — **seven of the curve doc's eight normal recipients plus `JCRGumoE…` in place of `CebN5WGQ…`**, so the AMM template
  must take its `protocol_fee_recipient` from this account, not from `pump_docs_FEE_RECIPIENTS.md`; the
  `buyback_fee_recipients` are the same eight as the doc; the reserved (mayhem) list is `GesfTA3X…` + the doc's 1–7.

## E14. (round 3) Live pump `Global` and `FeeConfig`, read 2026-09-17 at slot 447,817,355 (public RPC, no key)
`getMultipleAccounts([4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf, 8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt], base64, confirmed)`;
raw base64 kept in the session scratchpad (`global_feeconfig_snapshot.json`). Byte offsets computed from the IDL field order
(`pump_idl_sdk_2.0.0.json` `types[Global]`, 8-byte discriminator first; the total lands exactly on the account's 1,087 bytes).
- **Global** (owner PUMP, 1,087 bytes, disc `a7e8e8b1c86c727f`): `initialized` @8 = 1; `authority` @9 = `FFWtrEQ4B4PKQoVuHYzZq8FabGkVatYzDpEVHsK5rrhF`;
  `fee_recipient` @41 = `62qc2CNXwrYqQScmEdiZFFAnJR262PxWEuNQtxfafNgV`; **`initial_virtual_token_reserves` @73 = 1,073,000,000,000,000**;
  **`initial_virtual_sol_reserves` @81 = 30,000,000,000**; **`initial_real_token_reserves` @89 = 793,100,000,000,000**;
  **`token_total_supply` @97 = 1,000,000,000,000,000**; `fee_basis_points` @105 = 95; `withdraw_authority` @113; `enable_migrate` @145 = 1;
  `pool_migration_fee` @146 = 15,000,001; **`creator_fee_basis_points` @154 = 5** (not the 30 bps every trade pays — the fee
  program's config wins, E15); `fee_recipients[7]` @162 = the official doc's normal recipients 1–7 (`7VtfL8fv…`, `7hTckgnG…`,
  `9rPYyANs…`, `AVmoTthd…`, `CebN5WGQ…`, `FWsW1xNt…`, `G5UZAVbA…`; #0 `62qc2CNX…` is the `fee_recipient` field);
  `set_creator_authority` @386; `admin_set_creator_authority` @418; **`create_v2_enabled` @450 = 1**; `whitelist_pda` @451;
  `reserved_fee_recipient` @483 = `GesfTA3X…`; **`mayhem_mode_enabled` @515 = 1**; `reserved_fee_recipients[7]` @516 = the doc's
  reserved 1–7; **`is_cashback_enabled` @740 = 1**; `buyback_fee_recipients[8]` @741 = the doc's eight; `buyback_basis_points` @997 = 5,000;
  `initial_virtual_quote_reserves` @1005 = 4,292,000,000 (non-SOL quotes); `whitelisted_quote_mints[1]` @1013 = USDC `EPjFWdd5…`;
  `creator_fee_configurable` @1045 = 1; `max_configurable_creator_fee_bps` @1046 = 300; `holder_reward_claim_authority` @1054;
  `is_holder_reward_enabled` @1086 = 1.
  Initial market cap in the SDK's definition (E15) = `initial_virtual_sol_reserves × token_total_supply / initial_virtual_token_reserves`
  = 27,958,993,476 lamports (≈ 27.96 SOL).
- **FeeConfig** (owner PFEE, 4,097 bytes, disc `8f3492bbdb7b4c9b`; layout `types[FeeConfig]` of the same IDL: bump u8 @8, admin @9,
  `flat_fees: Fees` @41 (3 × u64: lp, protocol, creator), then `fee_tiers: Vec<FeeTier>` (u32 count, each tier = u128
  `market_cap_lamports_threshold` + `Fees`), then `stable_fee_tiers`, then `exotic_flat_fees`): `flat_fees` = (0, 95, 30);
  **`fee_tiers` has exactly ONE tier: threshold 0 → (lp 0, protocol 95, creator 30)**; `stable_fee_tiers` one tier (0 → 0/95/30);
  `exotic_flat_fees` = (0, 95, 30). So on 2026-09-17 the schedule is flat 95 + 30 bps at every market cap, including a brand-new
  curve, which is what every decoded TradeEvent shows (W §9) and what the SDK's tier selection (E15) returns for the initial market cap.

## E15. (round 3) `@pump-fun/pump-sdk@2.0.0` fee and new-curve logic (unpkg.com, read 2026-09-17)
`src/fees.ts`:
- `calculateFeeTier({feeTiers, marketCap})`: `if (marketCap.lt(firstTier.marketCapLamportsThreshold)) return firstTier.fees; for (const
  tier of feeTiers.slice().reverse()) { if (marketCap.gte(tier.marketCapLamportsThreshold)) return tier.fees; } return firstTier.fees;`
  — the tier is the last one whose threshold ≤ market cap.
- `selectCurveFeeSchedule`: SOL-like quote → `calculateFeeTier(feeConfig.feeTiers, marketCap)`; stable quote → `stableFeeTiers`
  (else `feeTiers`); otherwise `exoticFlatFees` unless all zero, then `flatFees`.
- `scheduleFeesBps`: when `feeConfig != null` → `marketCap = bondingCurveMarketCap({mintSupply, virtualQuoteReserves,
  virtualTokenReserves})` then `selectCurveFeeSchedule`; when `feeConfig == null` → `{ protocolFeeBps: global.feeBasisPoints,
  creatorFeeBps: global.creatorFeeBasisPoints }` (the only place `Global.creator_fee_basis_points` = 5 would be used).
- `computeFeesBps`: returns the schedule unless `global.creatorFeeConfigurable && creatorFeeBps != null && !creatorFeeBps.isZero()`,
  in which case the coin's own `bondingCurve.creatorFeeBps` replaces the schedule's creator bps (SOL coins store 0 → schedule).
- `getFee({…, isNewBondingCurve})`: `fee(amount, protocolFeeBps).add(isNewBondingCurve || !PublicKey.default.equals(bondingCurve.creator)
  ? fee(amount, creatorFeeBps) : new BN(0))` — **a brand-new curve is charged the creator fee**; `fee(a, bps) = ceilDiv(a·bps, 10_000)`.
`src/bondingCurve.ts`:
- `bondingCurveMarketCap = virtualQuoteReserves.mul(mintSupply).div(virtualTokenReserves)`.
- `newBondingCurve(global, quote, …)` seeds a not-yet-created curve as `virtualTokenReserves = global.initialVirtualTokenReserves,
  virtualQuoteReserves = initialVirtualQuoteReservesFor(global, quote) (= global.initialVirtualSolReserves for a legacy/SOL quote),
  realTokenReserves = global.initialRealTokenReserves, realQuoteReserves = 0, tokenTotalSupply = global.tokenTotalSupply,
  complete = false, creator = PublicKey.default, quoteMint = default for SOL, creatorFeeBps = creatorFeeBps ?? 0`.
- `getBuyTokenAmountFromSolAmount`: `isNewBondingCurve = true` when no curve account exists yet; total fee bps = protocol + creator
  (new curve or creator set); result `BN.min(tokensReceived, bondingCurve.realTokenReserves)` — the fill is capped at
  `real_token_reserves`. (The client's `inputAmount` rounding differs from the IDL's on-chain quote of W §1; the IDL formula remains the
  exact reference, E §E3.)

## E16. (round 3) `create` / `create_v2` and the PDAs a create-trigger buy needs (`pump_idl_sdk_2.0.0.json`; discriminators recomputed)
- `create` = `181ec828051c0777` = sha256("global:create")[..8]; accounts: 0 `mint` (w, s), 1 `mint_authority` (PDA ["mint-authority"]),
  2 `bonding_curve` (w), 3 `associated_bonding_curve` (w; ATA of the curve under **Tokenkeg**), 4 `global`, 5 `mpl_token_metadata`
  (`metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s`), 6 `metadata` (w), 7 `user` (w, s), 8 `system_program`, 9 `token_program` =
  **`TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` (fixed)**, 10 `associated_token_program`, 11 `rent`, 12 `event_authority`, 13 `program`;
  args `name: string, symbol: string, uri: string, creator: pubkey`.
- `create_v2` = `d6904cec5f8b31b4` = sha256("global:create_v2")[..8]; accounts: 0 `mint` (w, s), 1 `mint_authority`, 2 `bonding_curve` (w),
  3 `associated_bonding_curve` (w), 4 `global`, 5 `user` (w, s), 6 `system_program`, 7 `token_program` = **`TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb`
  (fixed)**, 8 `associated_token_program`, 9 `mayhem_program_id` (w, `MAyhSmzXzV1pTf7LsNkrNwkWKTo4ougAJ1PPg47MD4e`), 10 `global_params`
  (PDA ["global-params"] of the mayhem program), 11 `sol_vault` (w, ["sol-vault"]), 12 `mayhem_state` (w, ["mayhem-state", mint]),
  13 `mayhem_token_vault` (w), 14 `event_authority`, 15 `program`; args `name, symbol, uri, creator: pubkey, is_mayhem_mode: bool,
  is_cashback_enabled: OptionBool, creator_fee_bps: OptionU64, is_holder_reward: OptionBool` (`OptionBool` = struct of one bool,
  `OptionU64` = struct of one u64; the doc says the trailing ones are "EOF-tolerant"). IDL doc excerpts: "Remaining accounts select the
  quote mint (none = SOL)"; "`is_cashback_enabled` is deprecated and must be false"; "`is_holder_reward` … sets the creator to the
  `holder-rewards` PDA of the mint"; `creator_fee_bps` "on a SOL or `Global`-whitelisted quote … is ignored, and omitted or zero stores 0
  so the pump-fees schedule rate applies".
- PDA seeds declared in the IDL: `creator_vault` = ["creator-vault", bonding_curve.creator] (PUMP); `holder_rewards` = ["holder-rewards",
  mint] (PUMP, from `distribute_fee_to_holders`); `user_volume_accumulator` = ["user_volume_accumulator", user]; `bonding_curve` =
  ["bonding-curve", mint]; `mint_authority` = ["mint-authority"]; `fee_config` = ["fee_config", PUMP bytes] (PFEE).
- Events: `CreateEvent` = `1b72a94ddeeb6376` (fields `name, symbol, uri, mint, bonding_curve, user, creator, timestamp,
  virtual_token_reserves, virtual_sol_reserves, real_token_reserves, token_total_supply, token_program, is_mayhem_mode,
  is_cashback_enabled, quote_mint, virtual_quote_reserves, creator_fee_bps, is_holder_reward`), `TradeEvent` = `bddb7fd34ee661ee`
  — both recomputed as sha256("event:<Name>")[..8].
- Errors that a fresh-curve buy can raise besides the §2.4 list: 6019 `InvalidCreator`, 6030 `CreatorShouldNotBeZero`, 6046
  `CreateV2Disabled`, 6047 `CpitializeMayhemFailed`, 6048 `MayhemModeDisabled`, 6020 `BuyZeroAmount`, 6021 `NotEnoughTokensToBuy`.

## E17. (round 3) Durable-nonce account state and the RPC calls the close-out rules use
- `solana-nonce 3.2.1` (`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/solana-nonce-3.2.1/src/{state.rs,versions.rs}`):
  `pub enum Versions { Legacy(Box<State>), Current(Box<State>) }`; `pub enum State { Uninitialized, Initialized(Data) }`;
  `pub struct Data { pub authority: Pubkey, pub durable_nonce: DurableNonce, pub fee_calculator: FeeCalculator }`;
  `DurableNonce::from_blockhash(blockhash) = hashv(["DURABLE_NONCE", blockhash])`; `State::size() = 80`. Serialised (bincode: u32 enum
  tags) the account data is `01000000` (Current) ‖ `01000000` (Initialized) ‖ authority[32] ‖ **durable_nonce[32] at bytes 40..72** ‖
  lamports_per_signature u64 — 80 bytes. `Versions::verify_recent_blockhash(recent_blockhash)` returns the data only for `Current` +
  `Initialized` and `recent_blockhash == data.blockhash()`; `solana-nonce-account 4.1.1` `verify_nonce_account` adds `owner == System`.
  So a nonce transaction is valid exactly while the account's bytes 40..72 equal the transaction's `recent_blockhash`, and any included
  transaction on that nonce (success or failed execution, R §8) rewrites those bytes.
- `getSignatureStatuses` (https://solana.com/docs/rpc/http/getsignaturestatuses): up to 256 base-58 signatures per call;
  `searchTransactionHistory: true` makes the node "search its ledger cache for any signatures not found in the recent status cache";
  result per signature: `slot`, `confirmations`, `err` (`null` if the transaction succeeded), `confirmationStatus`.
- `getTokenAccountsByOwner` (https://solana.com/docs/rpc/http/gettokenaccountsbyowner): owner pubkey + a filter `{mint}` or
  `{programId}`; with `encoding: jsonParsed` each entry returns `pubkey` and `account.data.parsed.info` with `mint`, `owner`,
  `tokenAmount.amount`, `state`, `isNative`.
- `getSignaturesForAddress`: lists signatures without inspecting bodies, so v1 transactions list normally (R §10b quote).
