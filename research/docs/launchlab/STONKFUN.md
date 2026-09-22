# StonkFun on Raydium LaunchLab

Compiled **2026-09-11**, Task R2. Machine-readable companion: [`stonkfun.json`](stonkfun.json).

**Evidence rule.** Every discriminator, offset, account index and amount below was re-derived
from a mainnet signature or account fetched in this pass. Every Anchor discriminator was checked
against `sha256("global:<name>")[..8]` or `sha256("account:<Name>")[..8]`. Every PDA was
re-derived locally and matched byte for byte against the address the real transaction used.
Anything that could not be pinned to bytes is in §7 "Not established".

---

## 0. The four things to take away

1. **StonkFun is not a program.** It is two `PlatformConfig` PDAs inside Raydium LaunchLab
   (`LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`), plus 768 `PlatformCurveRule` PDAs, plus four
   wallets, plus a front end. Every launch and every trade is a direct instruction on LaunchLab.
2. **`56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p` is not StonkFun's wallet.** It is
   `find_program_address(["platform_fee_vault_auth_seed"], LanMV9s)`, the program-global
   fee-vault authority shared by all 2,216 LaunchLab platforms. StonkFun's fee wallet is
   `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG`.
3. **The platform fee is 100 bps**, `fee_rate = 10000` over a `1e-6` denominator, read from the
   account and confirmed arithmetically against a real `TradeEvent`. Creator fee is **0**.
   Total per trade: 25 bps Raydium + 100 bps StonkFun, plus a 100/300 bps Token-2022 **transfer
   fee on the base leg** on one of the two tiers.
4. **LaunchLab is now StonkFun's venue, near-exclusively.** In a 150-block census spread over
   48 h, **262 of 264** LaunchLab trade instructions (99.2%, 95% CI 97.3-99.8%) were StonkFun,
   and **7 of 7** LaunchLab launches in a separate 400-consecutive-block scan were StonkFun.
   letsbonk.fun, which holds 1,036,158 lifetime LaunchLab pools, contributed **zero**.

---

## 1. Identity on chain

### 1.1 Two platform configs, byte-identical

| field | value |
|---|---|
| account | `6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt` (23,104 pools) and `4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7` (6,232 pools) |
| discriminator | `a04e8000f853e6a0` = `sha256("account:PlatformConfig")[..8]` ✓ |
| length | 944 bytes, padding all zero |
| `epoch` | 1028 |
| `platform_fee_wallet` | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` |
| `platform_nft_wallet` | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` |
| `platform_scale` | 1,000,000 |
| `creator_scale` | 0 |
| `burn_scale` | 0 |
| **`fee_rate`** | **10,000** → 10000/1e6 = **1.0000% = 100 bps** |
| `name` | `StonkFun` |
| `web` | `https://www.stonkfun.xyz` |
| `img` | `https://www.stonkfun.xyz/stonkfun-logo.png` |
| `cpswap_config` | `CRRS5ieQmBrZjWhcj99JuGrT5tyuWDaGAXLXLFjbAtjQ` |
| **`creator_fee_rate`** | **0** |
| `transfer_fee_extension_auth` | `5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD` |
| `platform_vesting_wallet` | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` |
| `platform_vesting_scale` | 0 |
| `platform_cp_creator` | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` |
| `restrict_global_config` | 0 |
| **`restrict_curve_param`** | **1** |
| `curve_rule_manager` | `2pMi1Sr8vnAR2GPKMHJsmgFY8Hc4cUVbmG5ARxLsRrvp` |

Both accounts' first 120 bytes are identical:

```
a04e8000f853e6a0 0404000000000000
3e4f842a7d0b0c9ec8e24ea03a31c9f879a35dc30475891aaaee5d9eb0082ff9   platform_fee_wallet
3e4f842a7d0b0c9ec8e24ea03a31c9f879a35dc30475891aaaee5d9eb0082ff9   platform_nft_wallet
40420f0000000000 0000000000000000 0000000000000000 1027000000000000
53746f6e6b46756e ...                                               "StonkFun"
```

**The only difference between the two configs is the curve-rule set attached to them**
(§2.4): `4E876qZ` forbids a Token-2022 transfer fee, `6BwHHDg3` requires one of 100 or 300 bps.
Not one decoded field differs.

Field offsets (944-byte account): `epoch` 8, `platform_fee_wallet` 16, `platform_nft_wallet` 48,
`platform_scale` 80, `creator_scale` 88, `burn_scale` 96, `fee_rate` 104, `name[64]` 112,
`web[256]` 176, `img[256]` 432, `cpswap_config` 688, `creator_fee_rate` 720,
`transfer_fee_extension_auth` 728, `platform_vesting_wallet` 760, `platform_vesting_scale` 792,
`platform_cp_creator` 800, `restrict_global_config` 832, `restrict_curve_param` 833,
`curve_rule_manager` 834, `padding[78]` 866.

### 1.2 The fee, proven from a trade rather than from marketing

Reference: `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`,
slot 445,985,156, 2026-09-10T21:22:05Z, the target wallet buying WOLF with SPYx.

Instruction data (32 B): `faea0d7bd59c13ec` `d36d2b0700000000` `eab5897ba6740000` `0000000000000000`
→ `buy_exact_in(amount_in = 120,286,675, minimum_amount_out = 128,536,497,642, share_fee_rate = 0)`.
`faea0d7bd59c13ec` == `sha256("global:buy_exact_in")[..8]` ✓ — **the earlier decoding of the
discriminator and the argument list is correct**.

The self-CPI event (`e445a52e51cb9a1d` + `bddb7fd34ee661ee` = `sha256("event:TradeEvent")[..8]`),
147-byte body, **0 leftover**:

```
pool_state        N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT
total_base_sell   793,100,000,000,000
virtual_base      1,073,025,605,907,025      virtual_quote     393,240,329
real_base_before  222,232,475,216,698        real_quote_before 102,716,828
real_base_after   386,626,848,602,453        real_quote_after  221,499,919
amount_in         120,286,675                amount_out        164,394,373,385,755
protocol_fee      300,717                    platform_fee      1,202,867
creator_fee       0                          share_fee         0
trade_direction 0   pool_status 0   exact_in true
```

* `platform_fee / amount_in` = 1,202,867 / 120,286,675 = **0.01000000** → `fee_rate` 10,000 over 1e6.
* `protocol_fee / amount_in` = 300,717 / 120,286,675 = **0.00250000** → `GlobalConfig.trade_fee_rate`
  2,500 over the same denominator. The denominator is therefore settled.
* **`share_fee = 0` and `share_fee_rate = 0`**, and `GlobalConfig.max_share_fee_rate` for the SPYx
  config `B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg` is **0**, so a share fee is structurally
  impossible on this pair. The 1% is the platform fee, not a referral fee.

### 1.3 Where the 1% actually goes — and why `56XVR…` is not StonkFun

The 1,202,867 SPYx leaves the pool quote vault in inner instruction `5.3`
(`TransferChecked`, `0c b35a1200 00000000 08`) to
`F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57`, whose SPL owner field is
`56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p`. Both are program PDAs, re-derived here:

| PDA | seeds | derived | bump |
|---|---|---|---|
| vault authority | `["vault_auth_seed"]` | `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` ✓ | 250 |
| event authority | `["__event_authority"]` | `2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` ✓ | 255 |
| **platform-fee-vault authority** | `["platform_fee_vault_auth_seed"]` | **`56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p`** ✓ | 255 |
| creator-fee-vault authority | `["creator_fee_vault_auth_seed"]` | `9sHpTfmVpCfP2zexRNK6j38NBchMv1RWpdXPK5NEcZan` ✓ | 253 |
| StonkFun/SPYx fee vault | `[4E876qZ…, SPYx]` | `F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57` ✓ | 255 |
| creator fee vault | `[creator, SPYx]` | `DmhPYgLY3HnAkMsmyK6gbe5En8dcCtc6WuBoRHbMxCc5` ✓ | 255 |
| pool state | `["pool", WOLF, SPYx]` | `N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT` ✓ | 249 |

`56XVR…` therefore belongs to **every** LaunchLab platform, not to StonkFun. StonkFun's claim on
the money is `claim_platform_fee_from_vault` (`75f1c6a8f8da501d`, seeds
`[platform_config, quote_mint]`), signed by `platform_fee_wallet` `5CEbue…`.
`PoolState.platform_fee` is 0 on all 29,336 StonkFun pools because the fee is swept out per trade
rather than accrued in the pool.

Note the `buy_exact_in` account list is **15 named + 3 remaining**: `[system_program,
platform_fee_vault, creator_fee_vault]`. The IDL's 15-account list is the named part only.

### 1.4 Wallets

| role | address |
|---|---|
| platform fee wallet / NFT / vesting / cp-creator | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` |
| curve-rule manager (signs all 768 rule creations) | `2pMi1Sr8vnAR2GPKMHJsmgFY8Hc4cUVbmG5ARxLsRrvp` |
| Token-2022 `withdraw_withheld_authority` on every 6BwHHDg3-tier mint | `5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD` |
| platform admin (PDA seed) | **not established** |

`2pMi1Sr…` has exactly 771 signatures, all between 2026-09-03T11:33:52Z and 2026-09-04T22:01:21Z,
all `create_platform_curve_rule` / `update_platform_curve_rule`; it was funded by
`H6qoWz4hxRb9a65nMXv1ERZWHmbG3foFZoK6CEm7acRQ`
(`4eqhb8t3yhrbJ3MnwFz8TGpnj9F4oA3btumdaXxuupAheEU6pvASrNzDCYH1PGi73XidE1G15dzkPPmrs3UZet47`).

### 1.5 Name-field impostors

Of the 2,216 `PlatformConfig` accounts on LaunchLab, 2,183 have a non-empty name and **15 say
"StonkFun"**, plus `stonkbrokers.io` ×2, `stonksonchain.lol` and `MemeStonks.AI`. Only the two
above carry fee wallet `5CEbue…`, `restrict_curve_param = 1` and `creator_fee_rate = 0`; the
other 13 hold between 1 and 19 pools each, use different fee wallets, and several set
`creator_fee_rate = 5000`. **The name field is free text. Never identify StonkFun by name.**

---

## 2. How a StonkFun token is created

### 2.1 A real launch, instruction by instruction

`5vkD2AFfhZnjSJLiLxYKbZfRzJsVqsp9TeQfAdb2ZiwFTpBK2YdZMLjMXz15YBr6z6a1DAtYjNXhL6WUoPMm2EQR`
— slot 446,063,063, 2026-09-11T04:12:51Z, coin "Sock & Puppy 500" (SNP) against SPYx.

| ix | program | what |
|---|---|---|
| 0 | ComputeBudget | `02801a0600` SetComputeUnitLimit 400,000 |
| 1 | ComputeBudget | `03d012130000000000` SetComputeUnitPrice 1,250,000 µlamports |
| 2 | **LanMV9s** | **`initialize_with_token_2022`** `25be7ede2c9aab11`, 16 accounts, 182 B |
| 3 | ATA | CreateIdempotent → user base ATA |
| 4 | ATA | CreateIdempotent → user quote ATA |
| 5 | **LanMV9s** | `buy_exact_in` `faea0d7bd59c13ec`, dev buy of 19,529,859 SPYx units (0.19529859 SPYx), `min_out = 0`, `share_fee_rate = 0` |

Accounts of ix 2 — **index 3 is the StonkFun marker**:

```
 0 payer               4bYKUT1EFTgEaofEcKjXsQHWPbsQJt7qJ4sPbFb77NaM
 1 creator             (same as payer)
 2 global_config       B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg   (SPYx config)
 3 platform_config     6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt   <= StonkFun
 4 authority           WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh
 5 pool_state          7nvwLDssj5dxcGFhNCDCGiqJx9QpHUgYNfHii9rmeuEV
 6 base_mint           Ehx2marG9qLNv6PmtfPGSYjuMjRrV7ep82v5XsdkHUGH   (SIGNER, fresh keypair)
 7 quote_mint          XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W   (SPYx)
 8 base_vault          6AJ7tPJt6QCHsgCM5hDEYuZ58fSVVxsfxDcnGPk5oR77
 9 quote_vault         92X4ZkWNXNoaqTSWMSVYropH957qw3HScxUgXySd9xwV
10 base_token_program  TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb
11 quote_token_program TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb
12 system_program      11111111111111111111111111111111
13 event_authority     2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr
14 program             LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj
15 remaining[0]        7MNLMFMmFVhN9Z3sj51QZso28oD2Ta3zDPwNAmfrs2vk   PlatformCurveRule
```

Instruction data, 182 B, parsed to **182/182 with 0 leftover**:

```
25be7ede2c9aab11                     disc
06                                   decimals = 6
10000000 "Sock & Puppy 500"          name
03000000 "SNP"                       symbol
50000000 "https://ipfs.io/ipfs/..."  uri
00                                   CurveParams::Constant
000080c6a47e8d0300                   supply                    = 1,000,000,000,000,000
0078c5fb51d1020000                   total_base_sell           =   793,100,000,000,000
85a5124200000000                     total_quote_fund_raising  =     1,108,518,277  (11.085 SPYx)
01                                   migrate_type = 1 (CPSWAP)
0000000000000000 x3                  vesting: locked / cliff / unlock = 0
00                                   amm_fee_on = QuoteToken
01 2c01 0080c6a47e8d0300             Some(TransferFeeExtensionParams{300 bps, max 1e15})
```

The `PoolCreateEvent` (`97d7e20976a173ae` = `sha256("event:PoolCreateEvent")[..8]`) parses to
**267/267, 0 leftover**, and every field matches the instruction data.

Inside the CPI, Token-2022 is initialised with: `MetadataPointer::Initialize`,
`TransferFeeConfig::Initialize`, `InitializeMint2(6)`, `TokenMetadata::Initialize`, `MintTo 1e15`
to the base vault, `SetAuthority(mint → None)`. The vault init logs
`Warning: Mint has a permanent delegate`, so the mints also carry `PermanentDelegate`.

The `TransferFeeConfig::Initialize` payload is worth reading literally:

```
1a 00
01 0783a81526210f94a0e8e84d2087003b3a4260d29ce79dacfe21a4ea771fa628   transfer_fee_config_authority = WLHv2UAZ… (LaunchLab vault authority)
01 402d5caf7a97c53497658e561b2623d0e38f5340f208add50a4ef4540b0acb2e   withdraw_withheld_authority   = 5KXDF6Qn… (StonkFun)
2c01                                                                  300 bps
0080c6a47e8d0300                                                      max fee 1e15
```

**StonkFun holds the withheld-transfer-fee authority from mint initialisation**, not only after
migration. That is a second, base-denominated revenue line on top of the 100 bps quote fee.

### 2.2 What the creator pays

No SOL is paid to StonkFun or to Raydium at create time (`GlobalConfig.migrate_fee = 0` too).
Over 500 sampled 48 h launches:

| | n | p10 | median | p90 |
|---|---|---|---|---|
| non-SOL-quoted launch, total SOL debit | 441 | 0.011490 | **0.015366** | 0.054484 |
| SOL-quoted launch, total SOL debit | 59 | 0.026252 | 1.738481 | 4.016284 |

The non-SOL figure is essentially pure rent + fee: base mint 4,160,781, pool_state 3,527,481,
base_vault 1,937,898, quote_vault 1,918,899, and up to two user ATAs at ~1.92-1.96 M lamports
each, plus a transaction fee of 40,000 lamports median (1,010,000 at p90 with priority). The
SOL-quoted number is larger only because the **dev buy is in SOL** on a SOL-quoted pool; on a
stock-quoted pool the dev buy is paid in the quote asset and never touches the payer's lamports.
The "0.03 SOL deployment" figure in StonkFun's announcement is an all-in number; the on-chain
floor is ≈0.0115 SOL.

### 2.3 Initial curve parameters

Fixed on **every** StonkFun launch (verified on all 29,336 pools and all 500 sampled launch
instructions):

```
decimals                6
curve                   Constant (constant product)
supply                  1,000,000,000,000,000      (1e9 tokens at 6 dp)
total_base_sell           793,100,000,000,000      (79.31% of supply)
migrate_type            1  (CPSWAP)
vesting                 0 / 0 / 0
amm_fee_on              QuoteToken
```

The **only** varying parameter is `total_quote_fund_raising`:

* **SOL is pinned at exactly 85,000,000,000 lamports (85 SOL)** — 1,519/1,519 of the `4E876qZ`
  SOL pools and 1,362/1,364 of the `6BwHHDg3` SOL pools.
* Every other quote gets a price-scaled amount written fresh per launch: USDC ≈ 8,800e6;
  SPYx 1.11e9-1.16e9 (11.1-11.6 SPYx); cbBTC 1.096e7-1.125e7 (0.1096-0.1125 BTC);
  RAY 6.46e9-6.66e9. In USD those all land within a few percent of one another, so the target
  raise is a **fixed ≈ 8.8k USD equivalent** *(inferred from the ratios; no on-chain oracle
  reference was found)*.

`virtual_base` / `virtual_quote` are **not** arguments; the program solves them. On
`N6NY6G59y8P3…`: `virtual_quote / total_quote_fund_raising` = 30,000,852,951/85,000,000,000 =
393,240,329/1,114,149,256 = 0.3529513 for both the SOL template and the SPYx pool, and the
end-of-curve price `(virtual_quote+Q)/(virtual_base-B)` equals `Q/(supply-total_base_sell)` to six
significant figures — the curve terminates exactly at the migration price.

### 2.4 `PlatformCurveRule` — the on-chain launch contract

`restrict_curve_param = 1` on both configs, so LaunchLab requires the matching
`PlatformCurveRule` account (disc `0c147aa9f79b68ea` = `sha256("account:PlatformCurveRule")[..8]`)
as the first remaining account of every `initialize*`. There are **384 rules per config, 768 in
total** — one per allowed quote asset.

| | `4E876qZ…` | `6BwHHDg3…` |
|---|---|---|
| groups | 1 | 2 (satisfy either) |
| constraints per group | 10 | 12 |
| `field3` supply | `= 1e15` | `= 1e15` |
| `field4` total_base_sell | `= 793,100,000,000,000` | same |
| `field6/7/8` vesting | `= 0` | `= 0` |
| `field9` migrate_type | `= 1` | `= 1` |
| `field10` transfer-fee present | **`= 0`** | **`= 1`** |
| `field11` transfer fee bps | — | `= 100` (group 0) / `= 300` (group 1) |
| `field12` maximum_fee | — | `= 1e15` |
| `field0/1/2` | `= 0 / 1 / 0` — **ids not established** | same |

Field ids 3, 4, 6-12 are pinned by matching the constraint values byte-for-byte against the
corresponding launch arguments and `PoolState` fields on 29,336 pools. `field5`
(`total_quote_fund_raising`) is absent, which is exactly why it is the free parameter.

Observed choice in the 48 h cohort (n = 500): `6BwHHDg3` + 100 bps = 263, `6BwHHDg3` + 300 bps = 99,
`4E876qZ` + no transfer fee = 138.

Rules were written in epoch 1027 (375/384 each) and 1028 (9 each), first at 2026-09-03T11:28:46Z
(`7RzVdZnuygidyoiCqgaeiTYQaLH8qcet9nHe3FvMrXqPCyyP7QewqNWeikXshXuS9ptsueM7FLYvDTjKynZjptv`).

### 2.5 StonkFun vs a non-StonkFun LaunchLab launch — exactly which bytes differ

Control, five minutes later on the same chain:
`66EERCsDqhrKqGbCHd2fbPogKPsHrjeW2Ba7Ru7ucnNkcRv3TL7drNuAFDPctxatcBFPyfWmPmoos79V8ZhVQ9PP`,
2026-09-11T04:18:02Z, platform config `4Bu96XjU84XjPDSpveTVf6LYGCkfW5FK7SNkREWcEfV4`
(`name = "Raydium"`, `fee_rate = 7500` = 75 bps), SOL-quoted, coin "KOAS".

| | StonkFun | control |
|---|---|---|
| discriminator | `25be7ede2c9aab11` `initialize_with_token_2022` | `4399af27da102620` `initialize_v2` |
| data length | **182** | **160** |
| `supply` | `000080c6a47e8d0300` = 1e15 | `000080c6a47e8d0300` = 1e15 — *identical* |
| **`total_base_sell`** | **`0078c5fb51d10200` = 793,100,000,000,000** | **`0000d28398d70200` = 800,000,000,000,000** |
| `total_quote_fund_raising` | `85a5124200000000` = 1,108,518,277 SPYx units | `1265ca1300000000` = 85,000,000,000 lamports |
| trailing `Option<TransferFeeExtensionParams>` | `01 2c01 0080c6a47e8d0300` = Some(300 bps, max 1e15) | absent — `initialize_v2` has no such argument |
| accounts | 15 named + 1 remaining (the curve rule); no `metadata_account`, no Metaplex, no rent sysvar | 18 named incl. `metadata_account`, `metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s`, `SysvarRent` |
| base token program | `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| account index 3 | `6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt` | `4Bu96XjU84XjPDSpveTVf6LYGCkfW5FK7SNkREWcEfV4` |

Historical control (letsbonk.fun, `initialize` `afaf6d1f0d989bed`, 2025-07-24,
`3MvdFgeVk9wcWZnt3bfXUKLu3kisgUvQWdG327wMK692YFJEnAYVHx4RZECcAnZRom9StnbsXaXWungM3KxqAmjJ`)
also carries `total_base_sell = 793,100,000,000,000` — so 79.31% is the *letsbonk-era LaunchLab
default*, 80.00% is what the "Raydium" config writes today, and StonkFun kept the old number.
**`total_base_sell` alone does not identify StonkFun; account index 3 does.**

---

## 3. Quote assets, from chain

**Method.** (1) read the 384 `PlatformCurveRule` PDAs of each StonkFun config
(`getProgramAccounts` on LanMV9s with `memcmp` at offset 10 = `platform_config`) and take the
`global_config` at offset 42; (2) read all 509 `GlobalConfig` accounts (`dataSize` 371) and take
`quote_mint` at offset 83; (3) `getMultipleAccounts` every mint for its owner (= token program)
and `decimals` at byte 44, with symbols from the Token-2022 `TokenMetadata` extension or DAS
`getAssetBatch`; (4) launch counts from the rule-account walk of §4.1.

Both StonkFun platform configs allow **exactly the same 384 assets**. Of those, **182 were used
in the last 48 hours** and 202 were not. Allowlist composition: **229 Token-2022 / 155 SPL Token**;
decimals 6 (295), 9 (51), 8 (34), 5 (3), 11 (1). Launches split **4,765 Token-2022-quoted /
4,307 SPL-quoted**.

Every quote asset used in the window, ranked by launches (top 60 of 182; full 384-row table with
the zero rows in [`stonkfun.json`](stonkfun.json) → `q3_quote_assets.table`):

| launches 48h | symbol | name | mint | dec | token program |
|---|---|---|---|---|---|
| 1028 | `SOL` | Wrapped SOL | `So11111111111111111111111111111111111111112` | 9 | SPL Token |
| 589 | `STONK` | STONK | `6GmAFSYs4gk3FDao5FzzySQpPZaWsa4rUJHacpMpUNgx` | 9 | SPL Token |
| 577 | `NVDAx` | NVIDIA xStock | `Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh` | 8 | Token-2022 |
| 527 | `ZEC` | Zcash | `A7bdiYdS5GjqGFtxf17ppRHtDKPkkRqbKtR27dxvQXaS` | 8 | SPL Token |
| 459 | `AAPLx` | Apple xStock | `XsbEhLAtcf6HdfpFZ5xEMdqW8nfAvcsP5bdudRLJzJp` | 8 | Token-2022 |
| 347 | `SPCXx` | SpaceX xStock | `Xs3oZwbHvqis4NYcf4YKWmEia2eC84wSiVrcYcTqpH8` | 8 | Token-2022 |
| 343 | `SPYx` | SP500 xStock | `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` | 8 | Token-2022 |
| 267 | `HOODx` | Robinhood xStock | `XsvNBAYkrDRNhA7wPHQfX3ZUXZyZLdnCQDfHZ56bzpg` | 8 | Token-2022 |
| 254 | `OPENAI` | OpenAI PreStocks | `PreweJYECqtQwBtpxHL171nL2K6umo692gTm7Q3rpgF` | 9 | Token-2022 |
| 211 | `ANTHROPIC` | Anthropic PreStocks | `Pren1FvFX6J3E4kXhJuCiAD5aDmGEb7qJRncwA8Lkhw` | 9 | Token-2022 |
| 210 | `xSOL` | Hylo 3x Leveraged SOL | `4sWNB8zGWHkh6UnmwiEtzNxL4XrN7uK9tosbESbJFfVs` | 6 | SPL Token |
| 209 | `MSFTx` | Microsoft xStock | `XspzcW1PRtgf6Wj92HCiZdjzKCyFekVD8P5Ueh3dRMX` | 8 | Token-2022 |
| 189 | `WBTC` | Wrapped BTC (Wormhole) | `3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh` | 8 | SPL Token |
| 156 | `RAY` | Raydium | `4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R` | 6 | SPL Token |
| 146 | `GLDx` | Gold xStock | `Xsv9hRk1z5ystj9MhnA7Lq4vjSsLwzL2nxrwmwtD3re` | 8 | Token-2022 |
| 145 | `QQQx` | Nasdaq xStock | `Xs8S1uUs1zvS2p7iwtsG3b6fkhpvmwz4GYU3gWAmWHZ` | 8 | Token-2022 |
| 144 | `GOOGLx` | Alphabet xStock | `XsCPL9dNWBMvFtTmwcCA5v3xWPSMEBCszbQdiLLq6aN` | 8 | Token-2022 |
| 127 | `tOpenAI` | T-OpenAI | `oPAiAikWTaFj9RYoRFD35ccfwhnMcB3ThgBZRHSkjTZ` | 9 | Token-2022 |
| 121 | `MCDx` | McDonald's xStock | `XsqE9cRRpzxcGKDXj1BJ7Xmg4GRhZoyY1KpmGSxAWT2` | 8 | Token-2022 |
| 114 | `Fartcoin ` | Fartcoin  | `9BB6NFEcjBCtnNLFko2FqVQBq8HHM13kCyYcdQbgpump` | 6 | SPL Token |
| 107 | `GMEx` | Gamestop xStock | `Xsf9mBktVB9BSU5kf4nHxPq5hCBJ2j2ui3ecFGxPRGc` | 8 | Token-2022 |
| 101 | `TSLAx` | Tesla xStock | `XsDoVfqeBukxuZHWhdvWHBhgEHjGNst4MLodqsJHzoB` | 8 | Token-2022 |
| 95 | `COINx` | Coinbase xStock | `Xs7ZdzSHLU9ftNJsii5fCeJhoRWSC32SQGzGQtePxNu` | 8 | Token-2022 |
| 93 | `SPX` | SPX6900 (Wormhole) | `J3NKxxXZcnNiMjKw9hYb2K4LUxgwB6t1FtPtQVsv3KFr` | 8 | SPL Token |
| 90 | `HYPE` | HYPE | `98sMhvDwXj1RQi5c5Mndm3vPe9cBqPrbLaufMXFNMh5g` | 9 | SPL Token |
| 89 | `WETH` | Wrapped Ether (Wormhole) | `7vfCXTUXx5WJV5JADk17DUJ4ksgau7utNKj4b963voxs` | 8 | SPL Token |
| 85 | `TRUMP` | OFFICIAL TRUMP | `6p6xgHyF7AeE6TZkSmFsko444wqoP15icUSqi2jfGiPN` | 6 | SPL Token |
| 85 | `PLTRx` | Palantir xStock | `XsoBhf2ufR8fTyNSjqfU71DYGaE6Z3SUGAidpzriAA4` | 8 | Token-2022 |
| 74 | `SILV` | Dominion Silver | `SiLVFMgD3eD2rgK628NbTBq9MnuJF5FW2CRaVyTB35L` | 6 | Token-2022 |
| 72 | `Pepe` | Pepe | `B5WTLaRwaUQpKk7ir1wniNB6m5o8GgMrimhKMYan2R6B` | 6 | SPL Token |
| 70 | `PONS` | Pons | `poNSfquKq512ApeYjVghwViSun4x1MhCqHVH2Paq4jN` | 8 | SPL Token |
| 69 | `xBTC` | Hylo 3x Leveraged BTC | `2zCo6bUowJMvr89ajxuWsPadAqJ2F9akCkxumNsSdgsL` | 6 | SPL Token |
| 68 | `METAx` | Meta xStock | `Xsa62P5mvPszXL1krVUnU5ar38bBSVcWAB6fmPCo5Zu` | 8 | Token-2022 |
| 67 | `SKR` | Seeker | `SKRbvo6Gf7GondiT3BbTfuRDPqLWei4j2Qy2NPGZhW3` | 6 | SPL Token |
| 64 | `JUP` | Jupiter | `JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN` | 6 | SPL Token |
| 57 | `TEB` | The Earn Bull | `Dx68jydZnXJkp6Xngku8FbjFFovp9tZmXT66jrLXpump` | 6 | Token-2022 |
| 57 | `MSTRx` | MicroStrategy xStock | `XsP7xzNPvEHS1m6qfanPUGjNmdnmsLKEoNAnHjdxxyZ` | 8 | Token-2022 |
| 56 | `USDC` | USD Coin | `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` | 6 | SPL Token |
| 55 | `ANSEM` | The Black Bull | `9cRCn9rGT8V2imeM2BaKs13yhMEais3ruM3rPvTGpump` | 6 | Token-2022 |
| 53 | `CARDS` | Collector Crypt | `CARDSccUMFKoPRZxt5vt3ksUbxEFEcnZ3H2pd3dKxYjp` | 6 | SPL Token |
| 52 | `MET` | Meteora | `METvsvVRapdj9cFLzq4Tr43xK4tAjQfwX76z3n6mWQL` | 6 | SPL Token |
| 52 | `KOx` | Coca-Cola xStock | `XsaBXg8dU5cPM6ehmVctMkVqoiRG2ZjMo1cyBJ3AykQ` | 8 | Token-2022 |
| 49 | `TTWO` | Take-Two Interactive Software - Ba | `TTWofwAge91oFhZs7kpQdyrVRkmevgM88xijGvQFbKo` | 6 | Token-2022 |
| 46 | `GME` | GameStop | `8wXtPeU6557ETkp9WHFY1n1EcU6NxDvbAggHGsMYiHsB` | 9 | SPL Token |
| 46 | `USELESS` | USELESS COIN | `Dz9mQ9NzkBcCsuGPFJ3r1bS4wgqKMHBPiVuniW8Mbonk` | 6 | SPL Token |
| 43 | `UNI` | Uniswap | `uniHfuPhEQSrtpzXpJZDCSq53yaejKKpNhFUiKoHKHV` | 8 | SPL Token |
| 41 | `AMZNx` | Amazon.com xStock | `Xs3eBt7uRfJX8QUs4suhyU8p2M6DoUDrJyWBa8LLZsg` | 8 | Token-2022 |
| 38 | `WBNB` | Wrapped BNB (Wormhole) | `9gP2kCy3wA1ctvYWQk75guqXuHfrEomqydHLtcTCqiLa` | 8 | SPL Token |
| 36 | `USDT` | USDT | `Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB` | 6 | SPL Token |
| 34 | `MU` | Micron Technology - Backpack Secur | `MUxEsUKSMACyw5fZf68wxf5FLnZVhtU9CwH8uNNGay1` | 6 | Token-2022 |
| 32 | `TripleT` | Tung Tung Tung Sahur | `J8PSdNP3QewKq2Z1JJJFDMaqF7KcaiJhR7gbr5KZpump` | 6 | Token-2022 |
| 32 | `LLY` | Eli Lilly and Company - Backpack S | `LLYuwZ33keFihgwoxXsBawy31AiRFLFSva32TYq5TvD` | 6 | Token-2022 |
| 31 | `CATE` | Catecoin | `Ai66LHZG9MCzg1WKdawwqduVAXpNDUuV8M3uyq5ppump` | 6 | Token-2022 |
| 31 | `POLYMARKET` | Polymarket PreStocks | `Pre8AREmFPtoJFT8mQSXQLh56cwJmM7CFDRuoGBZiUP` | 9 | Token-2022 |
| 30 | `OFFICIAL` | Official Official Coin | `8rWNVQoFyhWgKfBQGo1o7va5imP9rYT9jNroDqN4pump` | 6 | Token-2022 |
| 29 | `NEAR` | NEAR | `3ZLekZYq2qkZiSpnSvabjit34tUkjSwD1JFuW9as9wBG` | 9 | SPL Token |
| 29 | `CASHAPP` | CashApp Coin | `HJvNXZ64yZeB2aZWyFEP7D35W8eRLfLDcbfUKRyHpump` | 6 | Token-2022 |
| 28 | `NEURALINK` | Neuralink PreStocks | `PrekqLJvJ3qVdXmBGDiexvwUTF4rLFDa6HWS4HJbw9S` | 9 | Token-2022 |
| 23 | `BOT` | RoboStrategy - Backpack Securities | `BoTx8y9ynfdxf5ZjWtCoBVkff52qKA82ysaLU8ZM6d8T` | 6 | Token-2022 |
| 23 | `Bonk` | Bonk | `DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263` | 5 | SPL Token |

Note `WXMRyRZhsa19ety5erZhHg4N3xj3EVN92u94422teJp` (12 dp) appears in the *pool* population but is
**not** on the allowlist, i.e. some older StonkFun pools use quotes that a launch today could not
choose.

---

## 4. Volume and liveness

Window: **2026-09-09T04:18:34Z → 2026-09-11T04:18:34Z**.

### 4.1 Launches — exact, not sampled

Because `restrict_curve_param = 1`, the program *forces* every StonkFun launch to touch its
quote asset's `PlatformCurveRule` PDA, and nothing else touches those PDAs except their own
create/update. Walking `getSignaturesForAddress` over all 768 rule accounts returns **23,017
signatures** back to 2026-09-03T12:07:15Z (591 failed, no rule needed more than one 1,000-row
page). No signature appears on two rules, and the only non-launch signatures are the 768
`create_platform_curve_rule` transactions, all dated 2026-09-03 to 2026-09-06 — outside the
window. Cross-check: 22,426 successful rule signatures vs 29,336 live pools, the 6,910 difference
being pools that predate the rules.

* **9,072 launches in 48 h — 189/hour mean.**
* `6BwHHDg3…` **6,866**, `4E876qZ…` **2,206**.
* **182 distinct quote assets**; 1,028 SOL-quoted, so **8,044 (88.7%) non-SOL**, ≈ **168/hour**.
* Hourly series (oldest → newest): `107 129 69 77 57 77 99 133 179 329 361 258 316 366 314 202 106 115 172 130 108 125 137 103 148 132 78 103 113 108 107 131 170 221 214 219 319 320 220 306 277 319 225 219 211 260 298 285` — min 57, max 366.

### 4.2 Trades — 150-block census across the same 48 h

150 blocks sampled uniformly (slot step `(tip-start)/150`), `getBlock transactionDetails=full`,
185,597 transactions, every top-level *and* inner instruction walked. That is 47.5 s of chain
time, 0.028% of the window, so rates below are extrapolations with real sampling error.

| | count | share | ≈ per hour |
|---|---|---|---|
| LaunchLab trade instructions, all platforms | 264 | | 20,021 |
| — **StonkFun** | **262** | **99.2%** (95% CI 97.3-99.8) | 19,869 |
| — every other platform | 2 | 0.8% | 152 |
| StonkFun trades that are non-SOL-quoted | 255 / 262 | 97.3% | 19,338 |
| StonkFun kinds | `buy_exact_in` 124, `sell_exact_in` 132, `buy_exact_out` 6 | | |

The only two non-StonkFun LaunchLab trades in the census were on
`2o9vVKNAkX813QhrqJjEX3v3gW7ppabNvfr4KK47kExo` and `FbqEaSHPF3kekscjqzEU5xdDAnWp5vf9w2d2oT5Bxng9`.
A separate scan of **400 consecutive blocks** found **7 LaunchLab launches, 7 of them StonkFun**
(5 on `6BwHHDg3`, 2 on `4E876qZ`).

For a unit-comparable volume number, restricting to SOL-quoted pools only: StonkFun
**3,255,124,220 lamports** vs all other platforms **292,634,569** → **91.8% share**, ≈ 247 SOL/h.
(Cross-asset quote volume cannot be summed; the per-asset sums are in the JSON.)

**LaunchLab, the venue, is now StonkFun.** letsbonk.fun's config
`FfYek5vEz23cMkWsdJwG2oa6EphsvXSHrGpdALN4g6W1` holds **1,036,158** lifetime pools — 35× StonkFun —
and contributed zero trades to the census; its last 40 signatures contain no launch at all.

### 4.3 Against pump.fun Custom Pairs, in the same blocks

| | pump bonding curve | StonkFun / LaunchLab |
|---|---|---|
| trade events in census | 1,630 | 264 |
| ≈ trades/hour, all quotes | 123,614 | 20,021 |
| non-SOL-quoted trades | 175 (10.7%, CI 9.3-12.3) | 255 of 262 (97.3%) |
| **≈ non-SOL trades/hour** | **13,271** | **19,338** |
| ≈ creates/hour | 1,668 `create_v2` | 189 (exact) |
| non-SOL creates/hour | 1 of 22 in sample → not usable | **168 (exact)** |

**The headline: pump's curve is 6.2× bigger overall, but on non-SOL-quoted flow StonkFun carries
≈1.5× what pump Custom Pairs does.** The scorer currently sees neither: it subscribes only to the
pump program *and* skips non-SOL quotes.

(Only 22 `create_v2` fell in the sample — 16 SOL / 5 USDC / 1 custom-pair by account count — far
too few for a custom-pair create rate. For that, use
[`../custom_pairs/CUSTOM_PAIRS.md`](../custom_pairs/CUSTOM_PAIRS.md) revision 2: 6,484 custom-pair
creates in ~26 h on 2026-09-09/10.)

### 4.4 Pool sizes, bonding, survival

All 29,336 live StonkFun pools. Progress = `(real_quote + quote_protocol_fee) / total_quote_fund_raising`.

| percentile | p10 | p25 | p50 | p75 | p90 | p95 | p97 |
|---|---|---|---|---|---|---|---|
| progress | 0.021% | 0.077% | **0.20%** | 0.44% | 1.28% | 3.90% | 100% |

| bucket | pools | share |
|---|---|---|
| [0, 0.1%) | 8,864 | 30.2% |
| [0.1%, 0.5%) | 14,106 | 48.1% |
| [0.5%, 1%) | 2,924 | 10.0% |
| [1%, 5%) | 2,151 | 7.3% |
| [5%, 10%) | 309 | 1.05% |
| [10%, 25%) | 153 | 0.52% |
| [25%, 50%) | 52 | 0.18% |
| [50%, 90%) | 13 | 0.04% |
| **[90%, 100%] (bonded)** | **764** | **2.60%** |

**Bonded: 763 pools with `status = 2`** (`6BwHHDg3` 727, `4E876qZ` 36). **No pool is in
`status = 1`** — completion and CPSWAP migration happen together, so there is no "finished,
awaiting migration" window to trade.

**48 h cohort (n = 500, mean age 20.5 h):** 500/500 used `initialize_with_token_2022` with 16
accounts; payer == creator in 500/500; **10 bonded (2.0%)**; median progress **0.17%**, p90 1.0%,
p95 2.6%. Only **1.4%** of the cohort sits anywhere between 5% and 90% of target. Zero pools had
*no* inflow — the dev buy guarantees a floor.

The shape to internalise: **bimodal, with almost nothing in the middle.** A StonkFun coin either
dies at a fraction of a percent of its target or completes.

---

## 5. Does StonkFun have its own program?

**No.** Its entire on-chain footprint is two `PlatformConfig` PDAs, 768 `PlatformCurveRule` PDAs,
four wallets, and a front end that writes `total_quote_fund_raising` per launch.

* In 500 sampled 48 h launches, `LanMV9s` is a **top-level** instruction in 500/500. The only
  other programs present are ComputeBudget (498), Associated Token (443), System (239), SPL
  Token (57), Memo (9), and three third-party wrappers: `J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd`
  (116), `7UkjsRbLRbEbSZpVZTYQxDnByNe9ycgv5QxNGPp3TgYP` (11),
  `cTosuSpWeQgGWCGYaqCVzLWF6oZ8c9CyERw5sBwCSZG` (5), plus Jupiter (1). Their BPFLoaderUpgradeable
  upgrade authorities are `EhcMCmLL8R1ry6Rzy3dikYf8A8LQ1GksYYG1FNiVt1Mj`,
  `4nBDFopVGYS8635umc39Z5GnMKviWCkSvFzcv4MwPkMS` and `chudc2GnxyW2V7nmLA9bkrzFmKkvPyTfN7V7Uu6XG6o`
  — three unrelated keys, and each appears in a minority of launches.
* Of the 400 most recent transactions touching `6BwHHDg3`, the 318 LaunchLab trade instructions
  are driven by: **FLASHX** `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` 204, **GMGN** 29,
  **Jupiter** 21, **direct** 19, **DFlow** `DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH` 17,
  `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` 17, `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` 4,
  **bloom** 4, **Maestro** 2, Jupiter `routeUGWgWzqBWFcrCfv8tritsqukccJPu3q5GPP3xS` 1. All
  third-party. There is no StonkFun router.
* The one program-like power StonkFun holds is the Token-2022 `withdraw_withheld_authority`
  `5KXDF6Qn…` stamped into every `6BwHHDg3`-tier mint at initialisation. That is a key, not a
  program.

**Older venue: not established.** Public reporting (The Block, 2026-09-06) says StonkFun
"integrated with Raydium's LaunchLab" that Saturday and that new deployments would go there.
On chain, the two StonkFun configs already held ~6,910 pools before the curve rules were written
on 2026-09-03, so LaunchLab use predates the announcement. Which program StonkFun used *before*,
and whether anything still deploys there, could not be settled: no non-LaunchLab StonkFun program
or platform account was found, and the STONK mint
`6GmAFSYs4gk3FDao5FzzySQpPZaWsa4rUJHacpMpUNgx` takes >13,000 signatures per hour, so paging to its
origin was not affordable in this pass. From the LaunchLab side, 100% of the last 48 h of
StonkFun launches are `initialize_with_token_2022` under a StonkFun platform config.

---

## 6. What this means for the scorer

1. **Subscribe to `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`.** One `accountInclude` is enough:
   99.2% of LaunchLab trade instructions are StonkFun, so filter to StonkFun *after* the fact by
   reading account index 3.
2. **Drop the non-SOL-quote skip for this venue.** 97.3% of StonkFun trades are quoted in one of
   182 non-SOL assets with 5, 6, 8, 9 or 11 decimals, 60% of them Token-2022. Any lamport-denominated
   threshold reads as zero or nonsense.
3. **Do not reuse the pump curve math.** LaunchLab is constant-product with explicit
   `virtual_base` / `virtual_quote` in `PoolState`, and its `TradeEvent` already reports
   `real_base`/`real_quote` before and after, `amount_in`, `amount_out` and all four fee legs.
   The event alone is enough for a fill row. Offsets are in
   [`stonkfun.json`](stonkfun.json) → `q5_onchain_footprint_verdict.identifiers_to_hard_code`.
4. **Fee model:** 25 bps protocol + 100 bps platform on the quote leg, creator 0, share 0. On the
   `6BwHHDg3` tier add **100 or 300 bps Token-2022 transfer fee on the base leg** — the tokens
   actually received are less than `amount_out`, and selling the whole balance is smaller than the
   buy. Ignoring it overstates a round trip by 2-6%.
5. **Graduation is single-step to CPSWAP.** `migrate_type = 1` on every pool; no `status = 1`
   window exists.
6. **Priors:** 2.60% of all StonkFun pools have bonded; 2.0% of a 48 h cohort by mean age 20.5 h;
   median coin reaches 0.17% of target.

---

## 7. Not established

* The `platform_admin` of either config. `PlatformConfig` is `PDA(["platform_config",
  platform_admin])` and the seed cannot be inverted; the `create_platform_config` transaction was
  not located, because both configs carry millions of trade signatures and paging to their first
  signature was not affordable here.
* `PlatformCurveRule` constraint field ids **0, 1 and 2** (values 0, 1, 0).
* Whether the ≈ 8,800 USD raise target is read from an oracle or written by StonkFun's own pricing
  service.
* StonkFun's pre-LaunchLab venue, and whether it still deploys there.
* The pump.fun custom-pair **create** rate in this same 48 h window (only 22 `create_v2` in the
  block sample).
* Whether `J7pour…`'s LaunchLab opcode `3e71a40cd95b16e7` is a buy wrapper. Its account list
  matches `buy_exact_in` exactly (authority, global_config, platform_config, pool, vaults, mints,
  both token programs, event authority) and it appears on 116 of 500 StonkFun launches, but the
  inner CPI was not byte-confirmed in this pass. Note that
  [`../custom_pairs/CUSTOM_PAIRS.md`](../custom_pairs/CUSTOM_PAIRS.md) describes `J7pour…` as
  pump's first-party wrapper; it is used on StonkFun/LaunchLab launches too, which that document
  does not cover.

---

## 8. Sources

On-chain evidence is cited inline. Public record consulted for §5 only:

* [The Block, 2026-09-06 — STONK surges 250% as StonkFun pulls volume to Raydium and Jupiter](https://www.theblock.co/news/defi/2026-09-06-stonk-surges-250-to-140-million-market-cap-as-stock-paired-solana-launchpad-stonkfun-pulls-volume-to-raydium-and-jupiter-413621)
* [Bitquery — StonkFun API docs](https://docs.bitquery.io/docs/blockchain/Solana/stonkfun-api/)

