# pump.fun bonding-curve wire format — facts

Source A: `/home/mdghlas/HFT_system/research/docs/idls/pumpfunbondingcurve_idl` (Anchor IDL, address `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`, metadata {"name": "pump", "version": "0.1.0", "spec": "0.1.0", "description": "Created with Anchor"}).

Written by fact-finder PUMP_WIRE on 2026-09-17. Every claim cites its source.


## 1. IDL: instructions (from Source A)


### `buy`

- IDL discriminator bytes: `[102, 6, 61, 18, 1, 218, 235, 234]` = hex `66063d1201daebea`
- args (in order): `amount: u64`, `max_sol_cost: u64`, `track_volume: OptionBool`
- accounts (index, name, writable, signer, fixed address):

| # | name | writable | signer | fixed address |
|---|---|---|---|---|
| 0 | global | False | False |  |
| 1 | fee_recipient | True | False |  |
| 2 | mint | False | False |  |
| 3 | bonding_curve | True | False |  |
| 4 | associated_bonding_curve | True | False |  |
| 5 | associated_user | True | False |  |
| 6 | user | True | True |  |
| 7 | system_program | False | False | 11111111111111111111111111111111 |
| 8 | token_program | False | False |  |
| 9 | creator_vault | True | False |  |
| 10 | event_authority | False | False |  |
| 11 | program | False | False | 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P |
| 12 | global_volume_accumulator | False | False |  |
| 13 | user_volume_accumulator | True | False |  |
| 14 | fee_config | False | False |  |
| 15 | fee_program | False | False | pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ |

- IDL docs: Buys tokens from a bonding curve.

### `buy_exact_sol_in`

- IDL discriminator bytes: `[56, 252, 116, 8, 158, 223, 205, 95]` = hex `38fc74089edfcd5f`
- args (in order): `spendable_sol_in: u64`, `min_tokens_out: u64`, `track_volume: OptionBool`
- accounts (index, name, writable, signer, fixed address):

| # | name | writable | signer | fixed address |
|---|---|---|---|---|
| 0 | global | False | False |  |
| 1 | fee_recipient | True | False |  |
| 2 | mint | False | False |  |
| 3 | bonding_curve | True | False |  |
| 4 | associated_bonding_curve | True | False |  |
| 5 | associated_user | True | False |  |
| 6 | user | True | True |  |
| 7 | system_program | False | False | 11111111111111111111111111111111 |
| 8 | token_program | False | False |  |
| 9 | creator_vault | True | False |  |
| 10 | event_authority | False | False |  |
| 11 | program | False | False | 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P |
| 12 | global_volume_accumulator | False | False |  |
| 13 | user_volume_accumulator | True | False |  |
| 14 | fee_config | False | False |  |
| 15 | fee_program | False | False | pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ |

- IDL docs: Given a budget of spendable SOL, buy at least min_tokens_out tokens. / Fees are deducted from spendable_sol_in. /  / # Quote formulas / Where: / - total_fee_bps = protocol_fee_bps + creator_fee_bps (creator_fee_bps is 0 if no creator) / - floor(a/b) = a / b (integer division) / - ceil(a/b) = (a + b - 1) / b /  / SOL → tokens quote / To calculate tokens_out for a given spendable_sol_in: / 1. net_sol = floor(spendable_sol_in * 10_000 / (10_000 + total_fee_bps)) / 2. fees = ceil(net_sol * protocol_fee_bps / 10_000) + ceil(net_sol * creator_fee_bps / 10_000) (creator_fee_bps is 0 if no creator) / 3. if net_sol + fees > spendable_sol_in: net_sol = net_sol - (net_sol + fees - spendable_sol_in) / 4. tokens_out = floor((net_sol - 1) * virtual_token_reserves / (virtual_sol_reserves + net_sol - 1)) /  / Reverse quote (tokens → SOL) / To calculate spendable_sol_in for a desired number of tokens: / 1. net_sol = ceil(tokens * virtual_sol_reserves / (virtual_token_reserves - tokens)) + 1 / 2. spendable_sol_in = ceil(net_sol * (10_000 + total_fee_bps) / 10_000) /  / Rent / Separately make sure the instruction's payer has enough SOL to cover rent for: / - creator_vault: rent.minimum_balance(0) / - user_volume_accumulator: rent.minimum_balance(UserVolumeAccumulator::LEN)

### `sell`

- IDL discriminator bytes: `[51, 230, 133, 164, 1, 127, 131, 173]` = hex `33e685a4017f83ad`
- args (in order): `amount: u64`, `min_sol_output: u64`
- accounts (index, name, writable, signer, fixed address):

| # | name | writable | signer | fixed address |
|---|---|---|---|---|
| 0 | global | False | False |  |
| 1 | fee_recipient | True | False |  |
| 2 | mint | False | False |  |
| 3 | bonding_curve | True | False |  |
| 4 | associated_bonding_curve | True | False |  |
| 5 | associated_user | True | False |  |
| 6 | user | True | True |  |
| 7 | system_program | False | False | 11111111111111111111111111111111 |
| 8 | creator_vault | True | False |  |
| 9 | token_program | False | False |  |
| 10 | event_authority | False | False |  |
| 11 | program | False | False | 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P |
| 12 | fee_config | False | False |  |
| 13 | fee_program | False | False | pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ |

- IDL docs: Sells tokens into a bonding curve. / For cashback coins, pass as remaining_accounts: [0] user_volume_accumulator, / [1] bonding_curve_v2. If provided and valid, creator_fee goes to user_volume_accumulator. / Otherwise, falls back to transferring creator_fee to creator_vault.

NOTE: in `sell`, index 8 is `creator_vault` and index 9 is `token_program`; in `buy`/`buy_exact_sol_in` it is the reverse (8 `token_program`, 9 `creator_vault`). Source A.


## 2. Anchor discriminators recomputed (python `hashlib.sha256('global:<name>')[:8]`)

- `global:sell` -> `33e685a4017f83ad` ; IDL says `33e685a4017f83ad` ; match = True
- `global:buy` -> `66063d1201daebea` ; IDL says `66063d1201daebea` ; match = True
- `global:buy_exact_sol_in` -> `38fc74089edfcd5f` ; IDL says `38fc74089edfcd5f` ; match = True

## 3. IDL errors requested (Source A)

- 6002 `TooMuchSolRequired`: slippage: Too much SOL required to buy the given amount of tokens.
- 6003 `TooLittleSolReceived`: slippage: Too little SOL received to sell the given amount of tokens.
- 6005 `BondingCurveComplete`: The bonding curve has completed and liquidity migrated to raydium.
- 6042 `BuySlippageBelowMinTokensOut`: Slippage: Would buy less tokens than expected min_tokens_out

## 4. TradeEvent (Source A)

- event discriminator: `bddb7fd34ee661ee` (bytes [189, 219, 127, 211, 78, 230, 97, 238])
- fields, in order: `mint:pubkey`, `sol_amount:u64`, `token_amount:u64`, `is_buy:bool`, `user:pubkey`, `timestamp:i64`, `virtual_sol_reserves:u64`, `virtual_token_reserves:u64`, `real_sol_reserves:u64`, `real_token_reserves:u64`, `fee_recipient:pubkey`, `fee_basis_points:u64`, `fee:u64`, `creator:pubkey`, `creator_fee_basis_points:u64`, `creator_fee:u64`, `track_volume:bool`, `total_unclaimed_tokens:u64`, `total_claimed_tokens:u64`, `current_sol_volume:u64`, `last_update_timestamp:i64`, `ix_name:string`, `mayhem_mode:bool`, `cashback_fee_basis_points:u64`, `cashback:u64`, `buyback_fee_basis_points:u64`, `buyback_fee:u64`, `shareholders:{"vec": {"defined": {"name": "Shareholder"}}}`, `quote_mint:pubkey`, `quote_amount:u64`, `virtual_quote_reserves:u64`, `real_quote_reserves:u64`
- `OptionBool` IDL type: `{"kind": "struct", "fields": ["bool"]}` (a struct with one unnamed bool field; wire encoding verified in section 6 below)

## 5. Real landed router-0x07 sell — verification (Source B: `/home/mdghlas/HFT_system/target_wallet/target_bodies/bodies.jsonl`, raw `getTransaction` bodies)

Transaction `HpmYdFGduDnzvWbZiQ1iQf7Roy6e59ESxrYfAkzkEXzfdW9JuyniZemd4qqgQLChmr6VJd45GaJoY5j7imWaboV`, slot 447010735, blockTime 1789399680, version 0, `meta.err = null` (landed). Top-level programs in order: ['ComputeBudget111111111111111111111111111111', '3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA', 'TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb', '11111111111111111111111111111111'].
Top-level instruction #1 is his router `3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA` opcode 0x07, data hex `0700000000000000000000000000000000` (17 bytes: opcode, then tokens_to_keep u64 LE = 0, then 8 zero bytes). The router CPIs pump `sell` (stackHeight 2).

### 5.1 Inner pump `sell` instruction (program `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`)

- data hex (24 bytes): `33e685a4017f83ad618e84b3d40100000000000000000000`
  - bytes 0..8 discriminator `33e685a4017f83ad` = sha256("global:sell")[:8]
  - bytes 8..16 `amount` u64 LE = `618e84b3d4010000` = 2,013,056,503,393 (= his whole pre-balance 2,013,056,503,393 from `meta.preTokenBalances[accountIndex 6]`; tokens_to_keep 0 in the router data)
  - bytes 16..24 `min_sol_output` u64 LE = 0
- account list IN ORDER (16 accounts: 14 IDL accounts + 2 remaining), pubkeys resolved from `accountKeys` + `meta.loadedAddresses`:

| # | pubkey | IDL name / role |
|---|---|---|
| 0 | `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | global |
| 1 | `G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP` | fee_recipient |
| 2 | `5MCEr4udwCrSnwyw1Bo5ij7kwukpn3PuJiNmqrJFKiE4` | mint |
| 3 | `93igWinREDsgNWx71VnFHejvvH9UNkuiFDL4B58iTbTk` | bonding_curve |
| 4 | `nvUZHG8vbfzMCyS7zeLK6ycCUAdiebAXuzZZoE9CYGb` | associated_bonding_curve |
| 5 | `AozkjxfyAg8zSkEuSvGo27Wyy8Gqea252EY5vhJtqHUa` | associated_user |
| 6 | `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG` | user |
| 7 | `11111111111111111111111111111111` | system_program |
| 8 | `HgV82FLpZ89dAycvnZkPnFLU6dqfEXfa5e8sKZLZzftr` | creator_vault |
| 9 | `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | token_program |
| 10 | `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | event_authority |
| 11 | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | program |
| 12 | `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | fee_config |
| 13 | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | fee_program |
| 14 | `51NMHozMvvSK4C9n67gwWKoLZtFYpyNsQvbYL1ibmxcp` | (remaining 0) bonding_curve_v2 = PDA(pump, ["bonding-curve-v2", mint]) |
| 15 | `5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6` | (remaining 1) buyback_fee_recipient (writable) |

- Every inner instruction of that top-level instruction (stackHeight, program, data prefix, accounts):
  - [2] `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` data `33e685a4017f83ad618e84b3d40100000000000000000000` accounts ['4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf', 'G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP', '5MCEr4udwCrSnwyw1Bo5ij7kwukpn3PuJiNmqrJFKiE4', '93igWinREDsgNWx71VnFHejvvH9UNkuiFDL4B58iTbTk', 'nvUZHG8vbfzMCyS7zeLK6ycCUAdiebAXuzZZoE9CYGb', 'AozkjxfyAg8zSkEuSvGo27Wyy8Gqea252EY5vhJtqHUa', '2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG', '11111111111111111111111111111111', 'HgV82FLpZ89dAycvnZkPnFLU6dqfEXfa5e8sKZLZzftr', 'TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb', 'Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1', '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P', '8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt', 'pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ', '51NMHozMvvSK4C9n67gwWKoLZtFYpyNsQvbYL1ibmxcp', '5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6']
  - [3] `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` data `9aed8a5ca202a2bb010db2acee19000000000000000000000000000000000000…` accounts ['8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt', '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P']
  - [3] `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` data `0c618e84b3d401000006` accounts ['AozkjxfyAg8zSkEuSvGo27Wyy8Gqea252EY5vhJtqHUa', '5MCEr4udwCrSnwyw1Bo5ij7kwukpn3PuJiNmqrJFKiE4', 'nvUZHG8vbfzMCyS7zeLK6ycCUAdiebAXuzZZoE9CYGb', '2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG']
  - [3] `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` data `e445a52e51cb9a1dbddb7fd34ee661ee409b1251455511044a45b799e46ff39f…` accounts ['Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1']
  - Reading: pump `sell` CPIs (1) the fee program `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` with discriminator `9aed8a5ca202a2bb` = sha256("global:get_fees_with_quote_mint")[:8] (matches `research/docs/idls/pumfunfees_idl`), accounts [fee_config `8Wf5Ti…`, pump program id]; log `Program return: pfee… AAAAAAAAAABfAAAAAAAAAB4AAAAAAAAA` = three u64 (0, 95, 30) = (lp_fee_bps, protocol_fee_bps, creator_fee_bps) per the fees IDL `Fees` struct; (2) Token-2022 `TransferChecked` (opcode 0x0c, amount 2,013,056,503,393, decimals 6) accounts [user token account `Aozkjx…`, mint, associated_bonding_curve `nvUZHG…`, authority = user]; (3) the Anchor self-CPI event (`e445a52e51cb9a1d` + TradeEvent `bddb7fd34ee661ee`) to the event authority. **No system-program CPI**: the SOL payout is done by direct lamport moves from the program-owned bonding curve.
- Lamport deltas in `meta.pre/postBalances` (sell): bonding_curve `93igWin…` −223,374,737; user +221,735,151; fee_recipient `G5UZAV…` +1,061,031; buyback recipient `5cjcW9w…` +1,061,030; creator_vault `HgV82F…` +670,125; token account `Aozkjx…` −2,157,600 (closed by a later top-level CloseAccount); relay tip `node1VwH…` +1,000,000; tx fee 5,000. Check: 223,374,737 − 2,122,061 (protocol fee) − 670,125 (creator fee) + 2,157,600 (rent back) − 5,000 − 1,000,000 = 221,735,151 ✓.
- TradeEvent decoded from the self-CPI data (sell): ix_name `sell`, is_buy False, sol_amount 223374737, token_amount 2013056503393 (= the `amount` arg exactly), fee_bps 95, fee 2122061, creator_fee_bps 30, creator_fee 670125, buyback_bps 5000 (of the protocol fee; buyback_fee 1061030 = floor(fee/2)), track_volume False, cashback_bps 0, mayhem False. The local IDL's 32 TradeEvent fields consume 351 of 367 bytes; the 16 trailing bytes are `holder_rewards_bps: u64, holder_rewards: u64`, present in the SDK 2.0.0 IDL (`program/facts/pump_idl_sdk_2.0.0.json`) and missing from the local IDL.

### 5.2 Task 4 — user token account index and token program

- The user token account is **index 5 (`associated_user`)** = `AozkjxfyAg8zSkEuSvGo27Wyy8Gqea252EY5vhJtqHUa`: it is the account with `owner = 2CQg…` in `meta.preTokenBalances` (accountIndex 6 in the tx's key list, amount 2,013,056,503,393, programId Token-2022) and the source of the inner `TransferChecked`. It is **not** the ATA (computed ATA for (user, Token-2022, mint) is `24ce3fz8bzT5vNY4j98aQJBd1Ze66ymhm8tcE576fCUt`): he creates a fresh token account with system `createAccount` + `InitializeAccount3` on the buy and closes it after the sell, and the program accepts it (the IDL puts no PDA constraint on `associated_user`).
- Token program at sell index 9 = `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` (Token-2022); the mint `5MCEr4…` is owned by `TokenzQd…` (RPC `getMultipleAccounts` 2026-09-17: owner TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb, 392 bytes) and `preTokenBalances[].programId` says the same. Over the whole file: **6,629 of 6,629 landed pump `sell`s and 1,489 of 1,489 landed top-level `buy_exact_sol_in`s pass a `token_program` equal to the mint's owner program** (6,574 sells / 1,475 buys Token-2022; 55 sells / 13 buys legacy `Tokenkeg…`). Rule: token_program = the mint account's owner; never hard-code.

### 5.3 PDA re-derivation (pure-python `find_program_address` with ed25519 on-curve check, `scratchpad/pda.py`) — all match the real accounts

| account | seeds | program | derived | bump |
|---|---|---|---|---|
| global | ["global"] | pump | `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | 255 |
| event_authority | ["__event_authority"] | pump | `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | 255 |
| global_volume_accumulator | ["global_volume_accumulator"] | pump | `Hq2wp8uJ9jCPsYgNHex8RtqdvMPfVGoYwjvF1ATiwn2Y` | 255 |
| user_volume_accumulator (target) | ["user_volume_accumulator", user] | pump | `B17Y67n9scCKUGGRcjqy1G2mTJHiBUtKsdN6mfDweFJ1` | 255 |
| fee_config | ["fee_config", pump_program_id (32 bytes = `6EF8rr…`)] | fee program `pfeeUx…` | `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | 253 |
| bonding_curve (mint 5MCEr4…) | ["bonding-curve", mint] | pump | `93igWinREDsgNWx71VnFHejvvH9UNkuiFDL4B58iTbTk` | — |
| associated_bonding_curve | [bonding_curve, token_program, mint] | ATA program `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` | `nvUZHG8vbfzMCyS7zeLK6ycCUAdiebAXuzZZoE9CYGb` | — |
| creator_vault | ["creator-vault", bonding_curve.creator] where creator = `9rtDMt7kt9v3V7mhqUdznmoM6KCJnj2MMp4RFGoZoj7t` read from the on-chain BondingCurve at byte 49..81 (disc `17b7f83760d8ac60`, 151 bytes) | pump | `HgV82FLpZ89dAycvnZkPnFLU6dqfEXfa5e8sKZLZzftr` | 254 |
| bonding_curve_v2 (remaining 0) | ["bonding-curve-v2", mint] | pump | `51NMHozMvvSK4C9n67gwWKoLZtFYpyNsQvbYL1ibmxcp` for 5MCEr4…, `GgzkizUEzsJTKWYtxeKVAt12zjf7Brw8oNhgH2wXQPBr` for 9ZSXQ5…, `6WA2PxAhSiocZ5e8cLSD8asadXYZ7wsujaZpRyE133oG` for 4dcSY1… — all three equal the real remaining account | — |

The `bonding_curve_v2` PDA for 5MCEr4… **did not exist on chain** at query time (RPC returned null) and the instruction still landed: the program tolerates a non-existent bonding_curve_v2 ("If provided and valid", IDL sell docs). The 5cjcW9w… remaining account is owned by the fee program (208 bytes, discriminator `99a64790b3bd89fb` = fees IDL `BuybackVault`) and is **buyback fee recipient #4** in pump.fun's official list (`program/facts/pump_docs_FEE_RECIPIENTS.md`; the other user's tx in the file used #0 `5YxQFdt3…`). The BondingCurve state read on chain: virtual_token 1,072,288,057,835,436, virtual_sol 30,019,918,767, real_token 792,388,057,835,436, real_sol 19,918,767, supply 1e15, complete false, is_mayhem_mode 0, is_cashback_coin 0, quote_mint = default (SOL).

## 6. Real landed direct `buy_exact_sol_in` — verification (Source B)

Transaction `3oQb8b6UnhLdoFK2Siip9sexAURLpe4RvkM13d2j45yWg712ywsQnbnmyGBgpbgiws4Kjv37M8w2PysTDiBurmwn`, slot 447010696, blockTime 1789399668, version 0, landed. Top-level programs in order: ['11111111111111111111111111111111', 'ComputeBudget111111111111111111111111111111', 'ComputeBudget111111111111111111111111111111', '11111111111111111111111111111111', 'TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb', '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P', '11111111111111111111111111111111'] (system createAccount → 2× ComputeBudget → system transfer → Token-2022 `InitializeAccount3` on the fresh token account → pump `buy_exact_sol_in` at top-level index 5 → system transfer = relay tip 1,100,000 lamports to `J4cL8c22…`).
- data hex (**24 bytes**): `38fc74089edfcd5f008d380c01000000fdda4f8c02200000`
  - bytes 0..8 `38fc74089edfcd5f` = sha256("global:buy_exact_sol_in")[:8]
  - bytes 8..16 `spendable_sol_in` u64 LE `008d380c01000000` = 4,500,000,000 lamports (4.5 SOL)
  - bytes 16..24 `min_tokens_out` u64 LE `fdda4f8c02200000` = 35,195,316,067,069
  - **no `track_volume` byte** (see §7)
- 18 accounts in order (16 IDL accounts + 2 remaining):

| # | pubkey | IDL name / role |
|---|---|---|
| 0 | `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | global |
| 1 | `G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP` | fee_recipient |
| 2 | `5MCEr4udwCrSnwyw1Bo5ij7kwukpn3PuJiNmqrJFKiE4` | mint |
| 3 | `93igWinREDsgNWx71VnFHejvvH9UNkuiFDL4B58iTbTk` | bonding_curve |
| 4 | `nvUZHG8vbfzMCyS7zeLK6ycCUAdiebAXuzZZoE9CYGb` | associated_bonding_curve |
| 5 | `AozkjxfyAg8zSkEuSvGo27Wyy8Gqea252EY5vhJtqHUa` | associated_user |
| 6 | `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG` | user |
| 7 | `11111111111111111111111111111111` | system_program |
| 8 | `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | token_program |
| 9 | `HgV82FLpZ89dAycvnZkPnFLU6dqfEXfa5e8sKZLZzftr` | creator_vault |
| 10 | `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | event_authority |
| 11 | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | program |
| 12 | `Hq2wp8uJ9jCPsYgNHex8RtqdvMPfVGoYwjvF1ATiwn2Y` | global_volume_accumulator |
| 13 | `B17Y67n9scCKUGGRcjqy1G2mTJHiBUtKsdN6mfDweFJ1` | user_volume_accumulator |
| 14 | `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | fee_config |
| 15 | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | fee_program |
| 16 | `51NMHozMvvSK4C9n67gwWKoLZtFYpyNsQvbYL1ibmxcp` | (remaining 0) bonding_curve_v2 = PDA(pump, ["bonding-curve-v2", mint]) |
| 17 | `5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6` | (remaining 1) buyback_fee_recipient (writable) |

- Inner instructions of the buy: fee program `get_fees_with_quote_mint` [fee_config, pump id]; Token-2022 `TransferChecked` (bonding-curve ATA → user token account, authority bonding_curve); four system transfers from the user: creator_vault +13,333,334, bonding_curve +4,444,444,443, buyback recipient `5cjcW9w…` +21,111,111, fee_recipient `G5UZAV…` +21,111,112 (sum = 4,500,000,000 = spendable_sol_in exactly); self-CPI TradeEvent.
- TradeEvent (buy): sol_amount 4444444443, token_amount 40261130067043, fee 42222223 (95 bps), creator_fee 13333334 (30 bps), buyback_fee 21111111 (5000 bps of the protocol fee), track_volume False.
- **IDL quote formula reproduced exactly** (python, `scratchpad` check): total_fee_bps 125 → net_sol = floor(4.5e9·10000/10125) = 4,444,444,444; fees = ceil(net·95/10000) + ceil(net·30/10000) = 42,222,223 + 13,333,334 = 55,555,557; net+fees = 4,500,000,001 > spendable → net_sol = 4,444,444,443 (= TradeEvent sol_amount); tokens_out = floor((net_sol−1)·vtr_pre/(vsr_pre+net_sol−1)) = 40,261,130,067,043 = TradeEvent token_amount = his `postTokenBalances` amount. His min_tokens_out (35,195,316,067,069) was 12.6% below the fill.
- Two more landed direct buys from the same scan, same shape (24-byte data, 18 accounts): `27Qc3szq5mit39nbXyCKMw9hEEH1vEBNJvtHFR4QfCnL3dFhmBTm4yGbmV4k6UwN3ogLBu47dr23Zid24Ch2ENpQ` (1.2 SOL, mint 9ZSXQ5…, min_out 33,253,924,736,110) and `keWqacuUg6MSSpHU8aDk6fwBUYEA6Mj972MBYZZ4JZ8FvXV3zc8Jy7qbbFdFQ27SnG3ftc4ebkMP6ZsHTnBEk8X` (20 SOL, mint 4dcSY1…, min_out 99,273,771,611,176).

## 7. Task 5 — how `track_volume: OptionBool` is encoded on the wire

Observed in landed transactions (Source B, whole file, 49,985 parsed bodies, 22,942 landed):

| instruction | data length | trailing bytes after the two u64 | count (landed) | TradeEvent.track_volume |
|---|---|---|---|---|
| `buy_exact_sol_in` (top-level, his) | 24 | *(absent)* | 1,488 (+3,209 failed, same shape) | false (tx `3oQb8b6U…`) |
| `buy_exact_sol_in` (inner, another wallet `3ct4z3q2…` through router `F7hMV94q…`) | 26 | `01 00` | 1 | **true** (tx `43ypFF4U…`) |
| `buy` (`66063d1201daebea`, inner via his router 0x0e) | 25 | `00` | 694 | false (tx `NL8xRZMt…`) |

Reading: `OptionBool` is the IDL struct `{ 0: bool }` (one byte: `00` = false, `01` = true; the official TS SDK 2.0.0 builds legacy `buy` with `.buy(amount, solAmount, { 0: true })`, i.e. one trailing `01` byte, `package/src/sdk.ts`), and the argument is **trailing and optional**: with no byte present it decodes as None/false (pump docs: "The argument is trailing and optional: instruction data built before it existed still decodes", `HOLDER_REWARDS_README.md`; and 1,488 of his landed buys carry no byte). The 26-byte case shows `01` → true with an extra `00` byte ignored (Anchor's arg deserializer does not require all bytes to be consumed) — it is **not** a Borsh `Option<bool>` (`01 00` would be Some(false), but the event says true). **Wire rule for our program: 24 bytes for buy_exact_sol_in (disc + spendable_sol_in + min_tokens_out), which yields track_volume=false exactly as the target's 1,488 landed buys; append a single `01` byte only if volume tracking is ever wanted.** No 25-byte `buy_exact_sol_in` was observed; the 25-byte form is what `buy` uses (`00`).

## 8. Remaining accounts (not in the IDL account list) — required since pump.fun's "April 28th, 16:00 UTC" program upgrade (year not stated in the doc)

Official statement (`program/facts/pump_docs_BREAKING_FEE_RECIPIENT.md`, fetched 2026-09-17 from github.com/pump-fun/pump-public-docs): "Bonding curve: A new account is required to be added in buys and sells … Add any one of the 8 new fee recipients at the end of the buy and sell instructions. This new account should be added AFTER the bonding-curve-v2 account for both buys and sells. Account needs to be mutable. Buy instructions should have 18 accounts in total. Sell instruction should have 16 accounts for non cashback coins. Sell instruction should have 17 accounts for cashback coins." The SDK 2.0.0 (`sdk.ts` `getBuyInstructionInternal`/sell) appends `[bonding_curve_v2 PDA (readonly), buyback_fee_recipient (writable)]`, with `user_volume_accumulator (writable)` **prepended** for cashback coins.

Observed (Source B): all 1,488 landed `buy_exact_sol_in` = 18 accounts with `5cjcW9w…` at index 17 and bonding_curve_v2 at 16; 6,609 landed sells = 16 accounts [bcv2, buyback]; 20 landed sells = 17 accounts [user_volume_accumulator `B17Y67…`, bcv2, buyback] (e.g. `4t3YtHMjQ3f1fKtLZfLdY8rBkGQp5HSWjVGEmvBvP9R8GN6X9TN9E5s8ma5ULjYbEjDy2G1FuVwKzuUheUAfbY1Q`, mint `EUPWfjo…`, slot 446969767). Whether the instruction fails without the buyback account was not tested (no counter-example in the file); the program must pass it.

The 8 buyback fee recipients (official list, `pump_docs_FEE_RECIPIENTS.md`): `5YxQFdt3Tr9zJLvkFccqXVUwhdTWJQc1fFg2YPbxvxeD`, `9M4giFFMxmFGXtc3feFzRai56WbBqehoSeRE5GK7gf7`, `GXPFM2caqTtQYC2cJ5yJRi9VDkpsYZXzYdwYpGnLmtDL`, `3BpXnfJaUTiwXnJNe7Ej1rcbzqTTQUvLShZaWazebsVR`, `5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6`, `EHAAiTxcdDwQ3U4bU6YcMsQGaekdzLS3B5SmYo46kJtL`, `5eHhjP8JaYkz83CWwvGU2uMUXefd3AazWGx4gpcuEEYD`, `A7hAgCzFw14fejgCp387JUJRMNyz4j89JKnhtKU8piqW`. The 8 normal fee recipients (`fee_recipient`, index 1) include `G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP` (#7, the one he uses) and `62qc2CNXwrYqQScmEdiZFFAnJR262PxWEuNQtxfafNgV` (#0); mayhem-mode coins need one of the 8 reserved recipients instead (see the doc file).

## 9. Other wire facts from the scan (Source B)

- File: 49,985 parsed bodies (3,615 lines with no `result`), 22,942 landed / 27,043 failed; tx versions: 43,085 v0, 6,802 **v1**, 98 legacy. All v1 bodies still carry `message.accountKeys` in the JSON, so this parser handles them; the raw-wire v1 envelope (`0x81`) is a separate matter (`research/docs/study_final/TX_VERSION_1_BLINDNESS.md`).
- His router 0x07 top-level: 6,629 landed / 9,532 failed; every landed one CPIs pump `sell` with 24-byte data. Other pump discriminators seen landed: `5df6823ce7e940b2` sell_v2 (2,365, from router 0x1f), `b817ee6167c5d33d` buy_v2 (64), `c2ab1c46684d5b2f` buy_exact_quote_in_v2 (589), `623691610246ad2b` (2, unidentified), `e445a52e51cb9a1d` event self-CPI (11,832).
- Router 0x0e (his `router_0x0e_buy_curve_sol`) CPIs legacy `buy` (`66063d1201daebea`, args amount/max_sol_cost, 25 bytes, tail `00`), e.g. tx `NL8xRZMt…` slot 446900084: router data `0e 7527a31a00000000 00d2496b00000000 …` = deadline slot 446,900,085 at byte 1, size 1,800,000,000 at byte 9; pump buy `amount` 32,538,671,143,034 tokens, `max_sol_cost` 1,800,000,000; TradeEvent trailing u64s (30, 5,400,000) = holder_rewards_bps/holder_rewards (a holder-rewards coin).
- Sell-side CU: the router-0x07 sell consumed 54,496 CU total (pump `sell` 51,433 of which fee CPI 3,360, TransferChecked 2,532, event 2,143) per `logMessages`.
- Fee split observed on every decoded trade: protocol 95 bps + creator 30 bps of net SOL (fee program returns (0, 95, 30)); the protocol fee is split 50/50 (`buyback_fee_basis_points` 5000) between `fee_recipient` and the buyback recipient, remainder to `fee_recipient`.

## 10. Evidence files

- `program/facts/pump_wire_evidence.json` — the three sells and three buys with full account lists and inner instructions, the scan counters, exceptions, TradeEvent decodes.
- `program/facts/pump_idl_sdk_2.0.0.json` — IDL shipped in `@pump-fun/pump-sdk@2.0.0` (npm, fetched 2026-09-17); identical to the local IDL for `sell`/`buy`/`buy_exact_sol_in` (discriminators, accounts, args), TradeEvent has 2 extra trailing fields.
- `program/facts/pump_docs_BREAKING_FEE_RECIPIENT.md`, `program/facts/pump_docs_FEE_RECIPIENTS.md` — official pump.fun docs (github.com/pump-fun/pump-public-docs, main, fetched 2026-09-17).
- Scratch scripts used: `scan.py`, `stats.py`, `pda.py` in the session scratchpad (`/tmp/claude-1000/-home-mdghlas-HFT-system/d7c30540-f3d9-4a8a-9a45-347dfe7d1615/scratchpad`).
