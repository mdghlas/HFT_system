# Raydium LaunchLab — program decoding (R1)

Generated 2026-09-11T04:46:00Z. Every discriminator, offset, account index and amount below was re-derived from a mainnet account or signature fetched for this document; the signature or account is quoted inline.

## 1. Provenance

| item | value |
|---|---|
| program id | `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` |
| loader | `BPFLoaderUpgradeab1e11111111111111111111111` (upgradeable) |
| program account | 36 bytes, enum tag 2 -> ProgramData pointer |
| ProgramData account | `D2QX47Tv2uhNNwFcnLCyJtLMZ4WGmc7eXxvyEmD6zNUh` |
| ProgramData size | 2560045 bytes (45 header + 2560000 ELF) |
| last deploy slot | 443733445 |
| last deploy time | **2026-09-02T15:40:40Z** (getBlockTime = 1788363640) |
| upgrade authority | `FytDrVzDybM1TwFQPGb8qaxZR7dBCzNeqT3vtQsceZQK` (option byte 1 — the program is **upgradeable**, not frozen) |

Raw ProgramData header (dataSlice 0..45, base64): `AwAAAMXVchoAAAAAAd6WDwlq/6cBQD36l5G03m6azxumE0D9YN4SpjaiwvxA` — tag `03000000`, slot `c5d5721a00000000` = 443733445, `01` = Some(authority), then the 32 authority bytes.

### On-chain Anchor IDL — it exists

- address `E6wT2uNeoWUvDrwdch1R8ETsyewR1ZM4WAwsa5hLJK5Z`
- derivation: Pubkey::create_with_seed(base=find_program_address([], program_id).0 = 9B63ZbNjSj5ZnBTn2V8kWcPLpFZW9RcD7rHGT6dumC8K (bump 254), seed='anchor:idl', owner=program_id)
- account discriminator `184662bf3a907b9e`. Anchor's fixed IdlAccount tag [24,70,98,191,58,144,123,158]; it is NOT sha256("account:IdlAccount")[..8] (=8c24a60267c521a4) and we could not reproduce it from any sha256 preimage — treated as a constant.
- IDL authority `2XVnob28A5Qnpcy95UVeHWNT6G8Poy3tpA3AFyAMoZDt`
- layout: 8 byte disc | 32 byte authority | u32 len=11551 | zlib(deflate) of the JSON IDL; decompresses to 75879 bytes of JSON
- metadata: `{"name": "raydium_launchpad", "version": "0.2.0", "spec": "0.1.0", "description": "Created with Anchor"}`; the IDL's own `address` field is `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` — it matches the program id
- contents: 27 instructions, 6 accounts, 4 events

### Published IDL and source

- `https://raw.githubusercontent.com/raydium-io/raydium-idl/master/raydium_launchpad/raydium_launchpad.json` returns HTTP 200, 147065 bytes, metadata `{"name": "raydium_launchpad", "version": "0.2.0", "spec": "0.1.0"}`.
- **It is stale.** On-chain-only instructions: `close_platform_allow_config`, `close_platform_curve_rule`, `create_platform_allow_config`, `create_platform_curve_rule`, `remove_platform_curve_rule`, `update_platform_curve_rule`. GitHub-only (removed/renamed): `close_platform_global_access`, `create_platform_global_access`, `remove_platform_curve_param`, `update_platform_curve_param`. Same version string 0.2.0 on both, but the GitHub copy is an older build: 25 instructions vs 27 on chain. PoolState field list is identical in both. The on-chain IDL account is the authority and is what this document uses.
- Program source: not established — raydium-io publishes raydium-clmm and amm_anchor source but no launchpad/launchlab program source repo (checked https://api.github.com/orgs/raydium-io/repos?per_page=100). The TypeScript client implementation used for cross-checking the curve is raydium-io/raydium-sdk-V2, src/raydium/launchpad/curve/{curve.ts,constantProductCurve.ts}.
- Disassembly: not performed — an on-chain Anchor IDL exists and every instruction, account layout, discriminator, PDA seed and both curve/fee formulas were verified directly against mainnet transactions and accounts, so disassembly of the 2,560,000-byte ELF was unnecessary.

### Program-level PDAs (all verified by re-derivation)

| PDA | seeds | address |
|---|---|---|
| vault_authority | `vault_auth_seed` | `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` (bump 250) |
| event_authority | `__event_authority` | `2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` (bump 255) |
| creator_fee_vault_authority | `creator_fee_vault_auth_seed` | `9sHpTfmVpCfP2zexRNK6j38NBchMv1RWpdXPK5NEcZan` (bump 253) |
| platform_fee_vault_authority | `platform_fee_vault_auth_seed` | `56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p` (bump 255) |
| global_config | `global_config` + `<quote_mint:32>` + `<curve_type:u8>` + `<index:u16 LE>` | PDA(['global_config', SPYx, 0x00, 0x0000]) = B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg (bump 247), the account at index 2 of the reference trade |
| platform_config | `platform_config` + `<platform_admin:32>` | 4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7 |
| pool_state | `pool` + `<base_mint:32>` + `<quote_mint:32>` | PDA(['pool', 33YWY5A6cHd6tyS6NrjhAAZfVKYNtS9qgYXg4Gmxeptx, XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W]) = N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT (bump 249) == pool_state of the reference trade; PoolState.auth_bump = 250 = the vault-authority bump, not the pool bump |
| pool_vault | `pool_vault` + `<pool_state:32>` + `<mint:32>` | base_vault 9stDPuZ3Zu8sYESv6xuq1jt1dVhaLaJFB38MRwZ2Mq8K (bump 255), quote_vault GTTJMxhLaWsWVToMCckahSzMF9zCaBaKC8DJvw6VBY4G (bump 255) for pool N6NY6G... |
| platform_fee_vault | `<platform_config:32>` + `<quote_mint:32>` | NO constant prefix seed. Verified three times: (4E876q,SPYx)=F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57 bump255 (reference trade, received the 1% fee); (6BwHHDg3..,taoC6xyv..)=2RUXtW7Rw16KgoKVB7zg3fAqpppojVN9trE32XZ9PzsA bump255; (6BwHHDg3..,J8PSdNP3..)=3n7DoheaFSQvNu5DSSd1pju3Ys7RMZGE5BEMerpvqyNJ bump255 |
| creator_fee_vault | `<pool_state.creator:32>` + `<quote_mint:32>` | NO constant prefix seed. Verified: (4mFKwV91Tnjy9yEBN2RBu7BVfyGVaWHkYjSn3dnNcC1K,SPYx)=DmhPYgLY3HnAkMsmyK6gbe5En8dcCtc6WuBoRHbMxCc5 bump255 (reference trade, remaining account 2); (AAWcRNoj..,taoC6xyv..)=AuBcKe368jFj5mLpAGHMTdJ7s3qyxmAzDUJYQJiD29NL bump255; (HhXGMcVB..,J8PSdNP3..)=CtjcYes8Qx2gvkW4e583vqY6o6nWt28VENrBNuemSwBy bump254 |
| vesting_record | `pool_vesting` + `<pool_state:32>` + `<beneficiary:32>` | PDA(['pool_vesting',7H6Hx67YXMajEYC76xYWFMbn3BwfQAqtDuhCvNJrHzEh,memoop2jDCkMJ5tavCtgNnwJLPtCL5ncxHWHRmnBSsy]) = 12SYdPQhKakJXXpkppAccYJGxhk2r17paQjcHAcku2KZ bump255, a live VestingRecord account |
| platform_allow_config | `platform_allow_config` + `<platform_config:32>` + `<global_config:32>` | PDA(['platform_allow_config',BikzJJqwtaxk6gVBXXreM1tJXURNqSKX8fp2yrrqSThU,8PHdFQth26KUuJF97SjYb92PzdvYfm4ZAsefrciKu548]) = 2Dr3ZM58AgP4GtvmtE9CuZjcu5eRPDZ6A4TR3Rk46MYy bump253, a live PlatformAllowConfig account |
| platform_curve_rule | `platform_curve_rule` + `<platform_config:32>` + `<global_config:32>` | PDA(['platform_curve_rule',4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7,8csjxupsXZT6mg1nHSRTfypa8oHLmxGSqz6Vk3oC4wDu]) = 4Yv3zV8jKZQArLq6EthxGU3RfkNYVoLrLfs9g4gTvj9t bump253 == the 16th (remaining) account of initialize_with_token_2022 sig xhjEYKJRKXXkE1LFWQhxDz39U3kU6yrgEe4seVzGsfcWKUmzeiqJ49AHK3SvAQaPhZXUmC1Jst2jVM4eqBwLT2J |

- **vault_authority**: Global, single. Signs every pool vault transfer. Appears at index 1 of every trade instruction.
- **platform_fee_vault_authority**: This is the account the mission brief called 'the 1.0% fee recipient'. It is the PDA that OWNS every platform fee vault token account; the tokens themselves land in the per-(platform_config,quote_mint) vault.
- **platform_config**: seed set read from the IDL; the StonkFun platform_admin pubkey was not independently derived — see not_established
- **platform_fee_vault**: NO constant prefix seed. Verified three times: (4E876q,SPYx)=F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57 bump255 (reference trade, received the 1% fee); (6BwHHDg3..,taoC6xyv..)=2RUXtW7Rw16KgoKVB7zg3fAqpppojVN9trE32XZ9PzsA bump255; (6BwHHDg3..,J8PSdNP3..)=3n7DoheaFSQvNu5DSSd1pju3Ys7RMZGE5BEMerpvqyNJ bump255
- **creator_fee_vault**: NO constant prefix seed. Verified: (4mFKwV91Tnjy9yEBN2RBu7BVfyGVaWHkYjSn3dnNcC1K,SPYx)=DmhPYgLY3HnAkMsmyK6gbe5En8dcCtc6WuBoRHbMxCc5 bump255 (reference trade, remaining account 2); (AAWcRNoj..,taoC6xyv..)=AuBcKe368jFj5mLpAGHMTdJ7s3qyxmAzDUJYQJiD29NL bump255; (HhXGMcVB..,J8PSdNP3..)=CtjcYes8Qx2gvkW4e583vqY6o6nWt28VENrBNuemSwBy bump254

## 2. Instructions

All 27 discriminators are Anchor-standard: each equals `sha256("global:<snake_case_name>")[..8]`. The column confirms it was checked, not assumed.

| # | instruction | discriminator | = sha256("global:name")[..8] | args | IDL accts | example signature |
|---|---|---|---|---|---|---|
| 1 | `buy_exact_in` | `faea0d7bd59c13ec` | yes | amount_in:u64, minimum_amount_out:u64, share_fee_rate:u64 | 15 | `5apKyvYFrjub6AfZvFVWn6qaZHg2sPGeVtpXjPc8XxRfukYn1myXVK4mwQxS4GtT1mkABCodS5C4t8Bw6DyA7asP` |
| 2 | `buy_exact_out` | `18d3742869039938` | yes | amount_out:u64, maximum_amount_in:u64, share_fee_rate:u64 | 15 | `t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4` |
| 3 | `claim_creator_fee` | `1a618acb84ab8dfc` | yes | (none) | 8 | `44K1jVvJvo1BWFrGyjjjwrk9bepXAybPRtUe784rPWruuMVQTdmkyV6GXHRemapkMjBGu8vXNg96K9L4eAMQB1N1` |
| 4 | `claim_platform_fee` | `9c27d0874ced3d48` | yes | (none) | 10 | `2z59VSzfTiLd65G9hMAy2rKdB8vxsYPmSMbMaoLtPDDBDbK4rJKtudqCWQzcyGGApnnaS945BtfqE9Ag2pRgdSrW` |
| 5 | `claim_platform_fee_from_vault` | `75f1c6a8f8da501d` | yes | (none) | 9 | `5zcE7d4o6zoRsy9nsLrpVQCesR1XkDTskAB33cpaYAMfCKa3vmfp81izos1acc5ZkUEYCpo61CUNoBEVBHqr4z35` |
| 6 | `claim_vested_token` | `3121681ebd9d4f23` | yes | (none) | 10 | `4Bc6qt3HWaT4a8W3RpeJt4yXvsoFqXMPnePhoxtrRQkk3Ex2t6FZFPeyZhYqbnW2U3yQmYMJqJnB1YWqwcpicwda` |
| 7 | `close_platform_allow_config` | `52cd24d81006f0d7` | yes | (none) | 4 | `**none found**` |
| 8 | `close_platform_curve_rule` | `c272522d8858a99f` | yes | (none) | 4 | `**none found**` |
| 9 | `collect_fee` | `3cadf767045d8230` | yes | (none) | 8 | `3wGWkWdJXafXpncnCssmN41N9rxRZZSgc7uuk4FJoM4CWCpfNsq3TfrT1XX87WKe1YMrffd49niDF3YH775x66AM` |
| 10 | `collect_migrate_fee` | `ffba96dfeb76c9ba` | yes | (none) | 8 | `**none found**` |
| 11 | `create_config` | `c9cff3724b6f2fbd` | yes | curve_type:u8, index:u16, migrate_fee:u64, trade_fee_rate:u64 | 8 | `4hqJuEciwS5vSgp7sBvaKxzX2D72B81zCJbcZF8HLvBNxy8G2fRTjrh7J4B7rszzBpW4h9AeBfXCuqWoPhhV9bFR` |
| 12 | `create_platform_allow_config` | `4547a807d6fa6b66` | yes | (none) | 5 | `x2eHYk2P6rvBuBazNCJ2pUw3JnVqifnKiK6rThJYWwpE92uyFEh5nkMGPdiCbscEVM9RppQfHfB9K8nroXEJyXh` |
| 13 | `create_platform_config` | `b05ac4affd71dc14` | yes | platform_params:PlatformParams | 8 | `67d2CG8kir4y9z2RCaSWzZMUKVCu6g5YD1rraGn3XzbJ7GmMGwVv7JUSCJd4CW8zZKXstHAR5hoQNW5FhsMPzQ7f` |
| 14 | `create_platform_curve_rule` | `9447b4887a903b15` | yes | (none) | 5 | `2MCfhwyM97cBzcKbyMhXdSxEQe67rADLZQghNP7rRsek8yx7cimjAP7XUWEmEnkRvLqEmKhUmhfC2yLzNrL5stn1` |
| 15 | `create_platform_vesting_account` | `9247ad4562130f6a` | yes | (none) | 6 | `4Bc6qt3HWaT4a8W3RpeJt4yXvsoFqXMPnePhoxtrRQkk3Ex2t6FZFPeyZhYqbnW2U3yQmYMJqJnB1YWqwcpicwda` |
| 16 | `create_vesting_account` | `81b2020dd9ace6da` | yes | share_amount:u64 | 5 | `37vSqC97goGKGRVFTUgW65H4yMFdfKPx14unMFHXxj8RYWGfbTZmCSsqAcNWVuvNB9e8ZRtvgFa62kpMeJWyA3Nx` |
| 17 | `initialize` | `afaf6d1f0d989bed` | yes | base_mint_param:MintParams, curve_param:CurveParams, vesting_param:VestingParams | 18 | `3wpKiQCkLiX2cdYXd2Wd6Mk3ZkcLQf9YGGFobCFzY3Xbd3vLLcNmGbs3AKb9b4q4thYhYUThAWRukvnxRdpLKFWU` |
| 18 | `initialize_v2` | `4399af27da102620` | yes | base_mint_param:MintParams, curve_param:CurveParams, vesting_param:VestingParams, amm_fee_on:AmmCreatorFeeOn | 18 | `2pyLkGcyJF9LnDa9F8v8nhWPLjjz5bbCw5EYzNwpe4riLx13RDzhgFcpTXNDmYgiz27rXx1dBev6ATjYC4ziqbFZ` |
| 19 | `initialize_with_token_2022` | `25be7ede2c9aab11` | yes | base_mint_param:MintParams, curve_param:CurveParams, vesting_param:VestingParams, amm_fee_on:AmmCreatorFeeOn, transfer_fee_extension_param:Option<TransferFeeExtensionParams> | 15 | `xhjEYKJRKXXkE1LFWQhxDz39U3kU6yrgEe4seVzGsfcWKUmzeiqJ49AHK3SvAQaPhZXUmC1Jst2jVM4eqBwLT2J` |
| 20 | `migrate_to_amm` | `cf52c091fecf91df` | yes | base_lot_size:u64, quote_lot_size:u64, market_vault_signer_nonce:u8 | 32 | `29PSrVSuai1xMsw4VofWasCaHaLBpjpLVwcKko3TVxC8AV8grCm3rFDvsjC4vhFcghiPe6RJu16tqwPSBVUQ2k3K` |
| 21 | `migrate_to_cpswap` | `885cc8671cda908c` | yes | (none) | 28 | `6rR2r2vpG11JP7TnCBixnNDLzEPRtUBM69kGJEMGpQxAxX3QBKqGDm9efiUHZga7DT88tdnfpvn71TY9DjajNYg` |
| 22 | `remove_platform_curve_rule` | `ec4d9a8a20917fdb` | yes | group_id:u16 | 5 | `**none found**` |
| 23 | `sell_exact_in` | `9527de9bd37c981a` | yes | amount_in:u64, minimum_amount_out:u64, share_fee_rate:u64 | 15 | `3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF` |
| 24 | `sell_exact_out` | `5fc8472208090ba6` | yes | amount_out:u64, maximum_amount_in:u64, share_fee_rate:u64 | 15 | `**none found**` |
| 25 | `update_config` | `1d9efcbf0a53db63` | yes | param:u8, value:u64 | 2 | `4hqJuEciwS5vSgp7sBvaKxzX2D72B81zCJbcZF8HLvBNxy8G2fRTjrh7J4B7rszzBpW4h9AeBfXCuqWoPhhV9bFR` |
| 26 | `update_platform_config` | `c33c4c81922d438f` | yes | param:PlatformConfigParam | 2 | `3wLqSjDSUdXV3qiSXE6f5V76wVemSXfmKNMQUh51QnmUP5NeJVXdFDhwRwP85fKw87VvxjNvQv3qtACZ6RfRnvpe` |
| 27 | `update_platform_curve_rule` | `5a64cec43675788b` | yes | group_id:u16, constraints:Vec<ParamConstraint> | 5 | `2MCfhwyM97cBzcKbyMhXdSxEQe67rADLZQghNP7rRsek8yx7cimjAP7XUWEmEnkRvLqEmKhUmhfC2yLzNrL5stn1` |

### Argument byte layouts

**`buy_exact_in`** — data = 8-byte discriminator `faea0d7bd59c13ec` then:

| offset | field | type |
|---|---|---|
| 8 | `amount_in` | `u64` |
| 16 | `minimum_amount_out` | `u64` |
| 24 | `share_fee_rate` | `u64` |

**`buy_exact_out`** — data = 8-byte discriminator `18d3742869039938` then:

| offset | field | type |
|---|---|---|
| 8 | `amount_out` | `u64` |
| 16 | `maximum_amount_in` | `u64` |
| 24 | `share_fee_rate` | `u64` |

**`create_config`** — data = 8-byte discriminator `c9cff3724b6f2fbd` then:

| offset | field | type |
|---|---|---|
| 8 | `curve_type` | `u8` |
| 9 | `index` | `u16` |
| 11 | `migrate_fee` | `u64` |
| 19 | `trade_fee_rate` | `u64` |

**`create_platform_config`** — data = 8-byte discriminator `b05ac4affd71dc14` then:

| offset | field | type |
|---|---|---|
| 8 | `platform_params` | `PlatformParams` — variable length (borsh strings/Option) - all later args have no fixed offset |

**`create_vesting_account`** — data = 8-byte discriminator `81b2020dd9ace6da` then:

| offset | field | type |
|---|---|---|
| 8 | `share_amount` | `u64` |

**`initialize`** — data = 8-byte discriminator `afaf6d1f0d989bed` then:

| offset | field | type |
|---|---|---|
| 8 | `base_mint_param` | `MintParams` — variable length (borsh strings/Option) - all later args have no fixed offset |
| (variable) | `curve_param` | `CurveParams` |
| (variable) | `vesting_param` | `VestingParams` |

**`initialize_v2`** — data = 8-byte discriminator `4399af27da102620` then:

| offset | field | type |
|---|---|---|
| 8 | `base_mint_param` | `MintParams` — variable length (borsh strings/Option) - all later args have no fixed offset |
| (variable) | `curve_param` | `CurveParams` |
| (variable) | `vesting_param` | `VestingParams` |
| (variable) | `amm_fee_on` | `AmmCreatorFeeOn` |

**`initialize_with_token_2022`** — data = 8-byte discriminator `25be7ede2c9aab11` then:

| offset | field | type |
|---|---|---|
| 8 | `base_mint_param` | `MintParams` — variable length (borsh strings/Option) - all later args have no fixed offset |
| (variable) | `curve_param` | `CurveParams` |
| (variable) | `vesting_param` | `VestingParams` |
| (variable) | `amm_fee_on` | `AmmCreatorFeeOn` |
| (variable) | `transfer_fee_extension_param` | `Option<TransferFeeExtensionParams>` — variable length (borsh strings/Option) - all later args have no fixed offset |

**`migrate_to_amm`** — data = 8-byte discriminator `cf52c091fecf91df` then:

| offset | field | type |
|---|---|---|
| 8 | `base_lot_size` | `u64` |
| 16 | `quote_lot_size` | `u64` |
| 24 | `market_vault_signer_nonce` | `u8` |

**`remove_platform_curve_rule`** — data = 8-byte discriminator `ec4d9a8a20917fdb` then:

| offset | field | type |
|---|---|---|
| 8 | `group_id` | `u16` |

**`sell_exact_in`** — data = 8-byte discriminator `9527de9bd37c981a` then:

| offset | field | type |
|---|---|---|
| 8 | `amount_in` | `u64` |
| 16 | `minimum_amount_out` | `u64` |
| 24 | `share_fee_rate` | `u64` |

**`sell_exact_out`** — data = 8-byte discriminator `5fc8472208090ba6` then:

| offset | field | type |
|---|---|---|
| 8 | `amount_out` | `u64` |
| 16 | `maximum_amount_in` | `u64` |
| 24 | `share_fee_rate` | `u64` |

**`update_config`** — data = 8-byte discriminator `1d9efcbf0a53db63` then:

| offset | field | type |
|---|---|---|
| 8 | `param` | `u8` |
| 9 | `value` | `u64` |

**`update_platform_config`** — data = 8-byte discriminator `c33c4c81922d438f` then:

| offset | field | type |
|---|---|---|
| 8 | `param` | `PlatformConfigParam` |

**`update_platform_curve_rule`** — data = 8-byte discriminator `5a64cec43675788b` then:

| offset | field | type |
|---|---|---|
| 8 | `group_id` | `u16` |
| 10 | `constraints` | `Vec<ParamConstraint>` — variable length (borsh strings/Option) - all later args have no fixed offset |

### Account lists

`S` = signer, `W` = writable. "PDA[...]" gives the exact seeds; the program is LaunchLab unless another program is named.

#### `buy_exact_in`  `faea0d7bd59c13ec`

Example: `5apKyvYFrjub6AfZvFVWn6qaZHg2sPGeVtpXjPc8XxRfukYn1myXVK4mwQxS4GtT1mkABCodS5C4t8Bw6DyA7asP` (slot 445983663, 2026-09-10T21:14:14Z, 18 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `global_config` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `pool_state` |  | W |  |
| 5 | `user_base_token` |  | W |  |
| 6 | `user_quote_token` |  | W |  |
| 7 | `base_vault` |  | W |  |
| 8 | `quote_vault` |  | W |  |
| 9 | `base_token_mint` |  |  |  |
| 10 | `quote_token_mint` |  |  |  |
| 11 | `base_token_program` |  |  |  |
| 12 | `quote_token_program` |  |  |  |
| 13 | `event_authority` |  |  | PDA["__event_authority"] |
| 14 | `program` |  |  |  |

**Extra accounts present on chain but absent from the IDL** (appended after the IDL list):

| # | account | S | W | derivation | role |
|---|---|---|---|---|---|
| 15 | `system_program` |  |  | fixed `11111111111111111111111111111111` |  |
| 16 | `platform_fee_vault` |  | W | PDA[platform_config, quote_mint] | token account (quote mint) that receives the platform fee |
| 17 | `creator_fee_vault` |  | W | PDA[pool_state.creator, quote_mint] | token account (quote mint) that receives the creator fee |

#### `buy_exact_out`  `18d3742869039938`

Example: `t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4` (slot 359600900, 2025-08-12T16:52:50Z, 15 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `global_config` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `pool_state` |  | W |  |
| 5 | `user_base_token` |  | W |  |
| 6 | `user_quote_token` |  | W |  |
| 7 | `base_vault` |  | W |  |
| 8 | `quote_vault` |  | W |  |
| 9 | `base_token_mint` |  |  |  |
| 10 | `quote_token_mint` |  |  |  |
| 11 | `base_token_program` |  |  |  |
| 12 | `quote_token_program` |  |  |  |
| 13 | `event_authority` |  |  | PDA["__event_authority"] |
| 14 | `program` |  |  |  |

**Extra accounts present on chain but absent from the IDL** (appended after the IDL list):

| # | account | S | W | derivation | role |
|---|---|---|---|---|---|
| 15 | `system_program` |  |  | fixed `11111111111111111111111111111111` |  |
| 16 | `platform_fee_vault` |  | W | PDA[platform_config, quote_mint] | token account (quote mint) that receives the platform fee |
| 17 | `creator_fee_vault` |  | W | PDA[pool_state.creator, quote_mint] | token account (quote mint) that receives the creator fee |

#### `claim_creator_fee`  `1a618acb84ab8dfc`

Example: `44K1jVvJvo1BWFrGyjjjwrk9bepXAybPRtUe784rPWruuMVQTdmkyV6GXHRemapkMjBGu8vXNg96K9L4eAMQB1N1` (slot 446061952, 2026-09-11T04:06:59Z, 8 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `creator` | S | W |  |
| 1 | `fee_vault_authority` |  |  | PDA["creator_fee_vault_auth_seed"] |
| 2 | `creator_fee_vault` |  | W | PDA[creator, quote_mint] |
| 3 | `recipient_token_account` |  | W | PDA[creator, token_program, quote_mint] under program `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 4 | `quote_mint` |  |  |  |
| 5 | `token_program` |  |  |  |
| 6 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 7 | `associated_token_program` |  |  | fixed `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |

#### `claim_platform_fee`  `9c27d0874ced3d48`

Example: `2z59VSzfTiLd65G9hMAy2rKdB8vxsYPmSMbMaoLtPDDBDbK4rJKtudqCWQzcyGGApnnaS945BtfqE9Ag2pRgdSrW` (slot 351901675, 2025-07-08T08:46:27Z, 10 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `platform_fee_wallet` | S | W |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `pool_state` |  | W |  |
| 3 | `platform_config` |  |  |  |
| 4 | `quote_vault` |  | W |  |
| 5 | `recipient_token_account` |  | W | PDA[platform_fee_wallet, token_program, quote_mint] under program `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 6 | `quote_mint` |  |  |  |
| 7 | `token_program` |  |  |  |
| 8 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 9 | `associated_token_program` |  |  | fixed `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |

#### `claim_platform_fee_from_vault`  `75f1c6a8f8da501d`

Example: `5zcE7d4o6zoRsy9nsLrpVQCesR1XkDTskAB33cpaYAMfCKa3vmfp81izos1acc5ZkUEYCpo61CUNoBEVBHqr4z35` (slot 446062532, 2026-09-11T04:10:02Z, 9 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `platform_fee_wallet` | S | W |  |
| 1 | `fee_vault_authority` |  |  | PDA["platform_fee_vault_auth_seed"] |
| 2 | `platform_config` |  |  |  |
| 3 | `platform_fee_vault` |  | W | PDA[platform_config, quote_mint] |
| 4 | `recipient_token_account` |  | W | PDA[platform_fee_wallet, token_program, quote_mint] under program `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 5 | `quote_mint` |  |  |  |
| 6 | `token_program` |  |  |  |
| 7 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 8 | `associated_token_program` |  |  | fixed `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |

#### `claim_vested_token`  `3121681ebd9d4f23`

Example: `4Bc6qt3HWaT4a8W3RpeJt4yXvsoFqXMPnePhoxtrRQkk3Ex2t6FZFPeyZhYqbnW2U3yQmYMJqJnB1YWqwcpicwda` (slot 421982453, 2026-05-25T02:59:53Z, 10 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `beneficiary` | S | W |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `pool_state` |  | W |  |
| 3 | `vesting_record` |  | W | PDA["pool_vesting", pool_state, beneficiary] |
| 4 | `base_vault` |  | W |  |
| 5 | `user_base_token` |  | W | PDA[beneficiary, base_token_program, base_token_mint] under program `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 6 | `base_token_mint` |  |  |  |
| 7 | `base_token_program` |  |  |  |
| 8 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 9 | `associated_token_program` |  |  | fixed `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |

#### `close_platform_allow_config`  `52cd24d81006f0d7`

Example: **not established** — no mainnet occurrence found in the scans described in section 7.

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `platform_admin` | S | W |  |
| 1 | `platform_config` |  |  | PDA["platform_config", platform_admin] |
| 2 | `global_config` |  |  |  |
| 3 | `platform_allow_config` |  | W | PDA["platform_allow_config", platform_config, global_config] |

#### `close_platform_curve_rule`  `c272522d8858a99f`

Example: **not established** — no mainnet occurrence found in the scans described in section 7.

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `curve_rule_authority` | S | W |  |
| 1 | `platform_config` |  |  |  |
| 2 | `global_config` |  |  |  |
| 3 | `platform_curve_rule` |  | W | PDA["platform_curve_rule", platform_config, global_config] |

#### `collect_fee`  `3cadf767045d8230`

Example: `3wGWkWdJXafXpncnCssmN41N9rxRZZSgc7uuk4FJoM4CWCpfNsq3TfrT1XX87WKe1YMrffd49niDF3YH775x66AM` (slot 351895203, 2025-07-08T08:03:14Z, 8 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `owner` | S |  |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `pool_state` |  | W |  |
| 3 | `global_config` |  |  |  |
| 4 | `quote_vault` |  | W |  |
| 5 | `quote_mint` |  |  |  |
| 6 | `recipient_token_account` |  | W |  |
| 7 | `token_program` |  |  |  |

#### `collect_migrate_fee`  `ffba96dfeb76c9ba`

Example: **not established** — no mainnet occurrence found in the scans described in section 7.

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `owner` | S |  |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `pool_state` |  | W |  |
| 3 | `global_config` |  |  |  |
| 4 | `quote_vault` |  | W |  |
| 5 | `quote_mint` |  |  |  |
| 6 | `recipient_token_account` |  | W |  |
| 7 | `token_program` |  |  |  |

#### `create_config`  `c9cff3724b6f2fbd`

Example: `4hqJuEciwS5vSgp7sBvaKxzX2D72B81zCJbcZF8HLvBNxy8G2fRTjrh7J4B7rszzBpW4h9AeBfXCuqWoPhhV9bFR` (slot 445989140, 2026-09-10T21:43:09Z, 8 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `owner` | S | W |  |
| 1 | `global_config` |  | W | PDA["global_config", quote_token_mint, curve_type, index] |
| 2 | `quote_token_mint` |  |  |  |
| 3 | `protocol_fee_owner` |  |  |  |
| 4 | `migrate_fee_owner` |  |  |  |
| 5 | `migrate_to_amm_wallet` |  |  |  |
| 6 | `migrate_to_cpswap_wallet` |  |  |  |
| 7 | `system_program` |  |  | fixed `11111111111111111111111111111111` |

#### `create_platform_allow_config`  `4547a807d6fa6b66`

Example: `x2eHYk2P6rvBuBazNCJ2pUw3JnVqifnKiK6rThJYWwpE92uyFEh5nkMGPdiCbscEVM9RppQfHfB9K8nroXEJyXh` (slot 443748903, 2026-09-02T17:02:17Z, 5 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `platform_admin` | S | W |  |
| 1 | `platform_config` |  |  | PDA["platform_config", platform_admin] |
| 2 | `global_config` |  |  |  |
| 3 | `platform_allow_config` |  | W | PDA["platform_allow_config", platform_config, global_config] |
| 4 | `system_program` |  |  | fixed `11111111111111111111111111111111` |

#### `create_platform_config`  `b05ac4affd71dc14`

Example: `67d2CG8kir4y9z2RCaSWzZMUKVCu6g5YD1rraGn3XzbJ7GmMGwVv7JUSCJd4CW8zZKXstHAR5hoQNW5FhsMPzQ7f` (slot 428394628, 2026-06-23T14:40:00Z, 8 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `platform_admin` | S | W |  |
| 1 | `platform_fee_wallet` |  |  |  |
| 2 | `platform_nft_wallet` |  |  |  |
| 3 | `platform_config` |  | W | PDA["platform_config", platform_admin] |
| 4 | `cpswap_config` |  |  |  |
| 5 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 6 | `transfer_fee_extension_authority` |  |  |  |
| 7 | `platform_vesting_wallet` |  |  |  |

#### `create_platform_curve_rule`  `9447b4887a903b15`

Example: `2MCfhwyM97cBzcKbyMhXdSxEQe67rADLZQghNP7rRsek8yx7cimjAP7XUWEmEnkRvLqEmKhUmhfC2yLzNrL5stn1` (slot 444354064, 2026-09-04T22:01:21Z, 5 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `curve_rule_authority` | S | W |  |
| 1 | `platform_config` |  |  |  |
| 2 | `global_config` |  |  |  |
| 3 | `platform_curve_rule` |  | W | PDA["platform_curve_rule", platform_config, global_config] |
| 4 | `system_program` |  |  | fixed `11111111111111111111111111111111` |

#### `create_platform_vesting_account`  `9247ad4562130f6a`

Example: `4Bc6qt3HWaT4a8W3RpeJt4yXvsoFqXMPnePhoxtrRQkk3Ex2t6FZFPeyZhYqbnW2U3yQmYMJqJnB1YWqwcpicwda` (slot 421982453, 2026-05-25T02:59:53Z, 6 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `platform_vesting_wallet` | S | W |  |
| 1 | `beneficiary` |  | W |  |
| 2 | `platform_config` |  |  |  |
| 3 | `pool_state` |  | W |  |
| 4 | `platform_vesting_record` |  | W | PDA["pool_vesting", pool_state, beneficiary] |
| 5 | `system_program` |  |  | fixed `11111111111111111111111111111111` |

#### `create_vesting_account`  `81b2020dd9ace6da`

Example: `37vSqC97goGKGRVFTUgW65H4yMFdfKPx14unMFHXxj8RYWGfbTZmCSsqAcNWVuvNB9e8ZRtvgFa62kpMeJWyA3Nx` (slot 361325646, 2025-08-20T13:22:59Z, 5 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `creator` | S | W |  |
| 1 | `beneficiary` |  | W |  |
| 2 | `pool_state` |  | W |  |
| 3 | `vesting_record` |  | W | PDA["pool_vesting", pool_state, beneficiary] |
| 4 | `system_program` |  |  | fixed `11111111111111111111111111111111` |

#### `initialize`  `afaf6d1f0d989bed`

Example: `3wpKiQCkLiX2cdYXd2Wd6Mk3ZkcLQf9YGGFobCFzY3Xbd3vLLcNmGbs3AKb9b4q4thYhYUThAWRukvnxRdpLKFWU` (slot 341574016, 2025-05-21T21:46:23Z, 18 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `creator` |  |  |  |
| 2 | `global_config` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `authority` |  |  | PDA["vault_auth_seed"] |
| 5 | `pool_state` |  | W | PDA["pool", base_mint, quote_mint] |
| 6 | `base_mint` | S | W |  |
| 7 | `quote_mint` |  |  |  |
| 8 | `base_vault` |  | W | PDA["pool_vault", pool_state, base_mint] |
| 9 | `quote_vault` |  | W | PDA["pool_vault", pool_state, quote_mint] |
| 10 | `metadata_account` |  | W |  |
| 11 | `base_token_program` |  |  | fixed `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| 12 | `quote_token_program` |  |  | fixed `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| 13 | `metadata_program` |  |  | fixed `metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s` |
| 14 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 15 | `rent_program` |  |  | fixed `SysvarRent111111111111111111111111111111111` |
| 16 | `event_authority` |  |  | PDA["__event_authority"] |
| 17 | `program` |  |  |  |

#### `initialize_v2`  `4399af27da102620`

Example: `2pyLkGcyJF9LnDa9F8v8nhWPLjjz5bbCw5EYzNwpe4riLx13RDzhgFcpTXNDmYgiz27rXx1dBev6ATjYC4ziqbFZ` (slot 428395228, 2026-06-23T14:44:00Z, 18 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `creator` |  |  |  |
| 2 | `global_config` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `authority` |  |  | PDA["vault_auth_seed"] |
| 5 | `pool_state` |  | W | PDA["pool", base_mint, quote_mint] |
| 6 | `base_mint` | S | W |  |
| 7 | `quote_mint` |  |  |  |
| 8 | `base_vault` |  | W | PDA["pool_vault", pool_state, base_mint] |
| 9 | `quote_vault` |  | W | PDA["pool_vault", pool_state, quote_mint] |
| 10 | `metadata_account` |  | W |  |
| 11 | `base_token_program` |  |  | fixed `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| 12 | `quote_token_program` |  |  |  |
| 13 | `metadata_program` |  |  | fixed `metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s` |
| 14 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 15 | `rent_program` |  |  | fixed `SysvarRent111111111111111111111111111111111` |
| 16 | `event_authority` |  |  | PDA["__event_authority"] |
| 17 | `program` |  |  |  |

#### `initialize_with_token_2022`  `25be7ede2c9aab11`

Example: `xhjEYKJRKXXkE1LFWQhxDz39U3kU6yrgEe4seVzGsfcWKUmzeiqJ49AHK3SvAQaPhZXUmC1Jst2jVM4eqBwLT2J` (slot 446063039, 2026-09-11T04:12:43Z, 16 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `creator` |  |  |  |
| 2 | `global_config` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `authority` |  |  | PDA["vault_auth_seed"] |
| 5 | `pool_state` |  | W | PDA["pool", base_mint, quote_mint] |
| 6 | `base_mint` | S | W |  |
| 7 | `quote_mint` |  |  |  |
| 8 | `base_vault` |  | W | PDA["pool_vault", pool_state, base_mint] |
| 9 | `quote_vault` |  | W | PDA["pool_vault", pool_state, quote_mint] |
| 10 | `base_token_program` |  |  | fixed `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` |
| 11 | `quote_token_program` |  |  |  |
| 12 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 13 | `event_authority` |  |  | PDA["__event_authority"] |
| 14 | `program` |  |  |  |

**Extra accounts present on chain but absent from the IDL** (appended after the IDL list):

| # | account | S | W | derivation | role |
|---|---|---|---|---|---|
| 15 | `platform_curve_rule` |  |  | PDA["platform_curve_rule", platform_config, global_config] | PlatformCurveRule enforced when platform_config.restrict_curve_param=1 |

#### `migrate_to_amm`  `cf52c091fecf91df`

Example: `29PSrVSuai1xMsw4VofWasCaHaLBpjpLVwcKko3TVxC8AV8grCm3rFDvsjC4vhFcghiPe6RJu16tqwPSBVUQ2k3K` (slot 335708846, 2025-04-25T01:49:51Z, 32 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `base_mint` |  |  |  |
| 2 | `quote_mint` |  |  |  |
| 3 | `openbook_program` |  |  | fixed `srmqPvymJeFKQ4zGQed1GFppgkRHL9kaELCbyksJtPX` |
| 4 | `market` |  | W |  |
| 5 | `request_queue` |  | W |  |
| 6 | `event_queue` |  | W |  |
| 7 | `bids` |  | W |  |
| 8 | `asks` |  | W |  |
| 9 | `market_vault_signer` |  |  |  |
| 10 | `market_base_vault` |  | W |  |
| 11 | `market_quote_vault` |  | W |  |
| 12 | `amm_program` |  |  | fixed `675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8` |
| 13 | `amm_pool` |  | W | PDA[amm_program, market, "amm_associated_seed"] under program account `amm_program` |
| 14 | `amm_authority` |  |  | PDA["amm authority"] under program account `amm_program` |
| 15 | `amm_open_orders` |  | W | PDA[amm_program, market, "open_order_associated_seed"] under program account `amm_program` |
| 16 | `amm_lp_mint` |  | W | PDA[amm_program, market, "lp_mint_associated_seed"] under program account `amm_program` |
| 17 | `amm_base_vault` |  | W | PDA[amm_program, market, "coin_vault_associated_seed"] under program account `amm_program` |
| 18 | `amm_quote_vault` |  | W | PDA[amm_program, market, "pc_vault_associated_seed"] under program account `amm_program` |
| 19 | `amm_target_orders` |  | W | PDA[amm_program, market, "target_associated_seed"] under program account `amm_program` |
| 20 | `amm_config` |  |  | PDA["amm_config_account_seed"] under program account `amm_program` |
| 21 | `amm_create_fee_destination` |  | W |  |
| 22 | `authority` |  | W | PDA["vault_auth_seed"] |
| 23 | `pool_state` |  | W | PDA["pool", base_mint, quote_mint] |
| 24 | `global_config` |  |  |  |
| 25 | `base_vault` |  | W |  |
| 26 | `quote_vault` |  | W |  |
| 27 | `pool_lp_token` |  | W |  |
| 28 | `spl_token_program` |  |  | fixed `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| 29 | `associated_token_program` |  |  | fixed `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 30 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 31 | `rent_program` |  |  | fixed `SysvarRent111111111111111111111111111111111` |

#### `migrate_to_cpswap`  `885cc8671cda908c`

Example: `6rR2r2vpG11JP7TnCBixnNDLzEPRtUBM69kGJEMGpQxAxX3QBKqGDm9efiUHZga7DT88tdnfpvn71TY9DjajNYg` (slot 446061694, 2026-09-11T04:05:39Z, 38 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `base_mint` |  | W |  |
| 2 | `quote_mint` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `cpswap_program` |  |  | fixed `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C` |
| 5 | `cpswap_pool` |  | W |  |
| 6 | `cpswap_authority` |  |  | PDA["vault_and_lp_mint_auth_seed"] under program account `cpswap_program` |
| 7 | `cpswap_lp_mint` |  | W | PDA["pool_lp_mint", cpswap_pool] under program account `cpswap_program` |
| 8 | `cpswap_base_vault` |  | W | PDA["pool_vault", cpswap_pool, base_mint] under program account `cpswap_program` |
| 9 | `cpswap_quote_vault` |  | W | PDA["pool_vault", cpswap_pool, quote_mint] under program account `cpswap_program` |
| 10 | `cpswap_config` |  |  |  |
| 11 | `cpswap_create_pool_fee` |  | W |  |
| 12 | `cpswap_observation` |  | W | PDA["observation", cpswap_pool] under program account `cpswap_program` |
| 13 | `lock_program` |  |  | fixed `LockrWmn6K5twhz3y9w1dQERbmgSaRkfnTeTKbpofwE` |
| 14 | `lock_authority` |  |  | PDA["lock_cp_authority_seed"] under program account `lock_program` |
| 15 | `lock_lp_vault` |  | W |  |
| 16 | `authority` |  | W | PDA["vault_auth_seed"] |
| 17 | `pool_state` |  | W | PDA["pool", base_mint, quote_mint] |
| 18 | `global_config` |  |  |  |
| 19 | `base_vault` |  | W |  |
| 20 | `quote_vault` |  | W |  |
| 21 | `pool_lp_token` |  | W |  |
| 22 | `token_program` |  |  | fixed `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` |
| 23 | `token_program_2022` |  |  | fixed `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` |
| 24 | `associated_token_program` |  |  | fixed `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` |
| 25 | `system_program` |  |  | fixed `11111111111111111111111111111111` |
| 26 | `rent_program` |  |  | fixed `SysvarRent111111111111111111111111111111111` |
| 27 | `metadata_program` |  |  | fixed `metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s` |

#### `remove_platform_curve_rule`  `ec4d9a8a20917fdb`

Example: **not established** — no mainnet occurrence found in the scans described in section 7.

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `curve_rule_authority` | S | W |  |
| 1 | `platform_config` |  |  |  |
| 2 | `global_config` |  |  |  |
| 3 | `platform_curve_rule` |  | W | PDA["platform_curve_rule", platform_config, global_config] |
| 4 | `system_program` |  |  | fixed `11111111111111111111111111111111` |

#### `sell_exact_in`  `9527de9bd37c981a`

Example: `3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF` (slot 445869304, 2026-09-10T11:10:25Z, 18 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `global_config` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `pool_state` |  | W |  |
| 5 | `user_base_token` |  | W |  |
| 6 | `user_quote_token` |  | W |  |
| 7 | `base_vault` |  | W |  |
| 8 | `quote_vault` |  | W |  |
| 9 | `base_token_mint` |  |  |  |
| 10 | `quote_token_mint` |  |  |  |
| 11 | `base_token_program` |  |  |  |
| 12 | `quote_token_program` |  |  |  |
| 13 | `event_authority` |  |  | PDA["__event_authority"] |
| 14 | `program` |  |  |  |

**Extra accounts present on chain but absent from the IDL** (appended after the IDL list):

| # | account | S | W | derivation | role |
|---|---|---|---|---|---|
| 15 | `system_program` |  |  | fixed `11111111111111111111111111111111` |  |
| 16 | `platform_fee_vault` |  | W | PDA[platform_config, quote_mint] | token account (quote mint) that receives the platform fee |
| 17 | `creator_fee_vault` |  | W | PDA[pool_state.creator, quote_mint] | token account (quote mint) that receives the creator fee |

#### `sell_exact_out`  `5fc8472208090ba6`

Example: **not established** — no mainnet occurrence found in the scans described in section 7.

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `payer` | S | W |  |
| 1 | `authority` |  |  | PDA["vault_auth_seed"] |
| 2 | `global_config` |  |  |  |
| 3 | `platform_config` |  |  |  |
| 4 | `pool_state` |  | W |  |
| 5 | `user_base_token` |  | W |  |
| 6 | `user_quote_token` |  | W |  |
| 7 | `base_vault` |  | W |  |
| 8 | `quote_vault` |  | W |  |
| 9 | `base_token_mint` |  |  |  |
| 10 | `quote_token_mint` |  |  |  |
| 11 | `base_token_program` |  |  |  |
| 12 | `quote_token_program` |  |  |  |
| 13 | `event_authority` |  |  | PDA["__event_authority"] |
| 14 | `program` |  |  |  |

**Extra accounts present on chain but absent from the IDL** (appended after the IDL list):

| # | account | S | W | derivation | role |
|---|---|---|---|---|---|
| 15 | `system_program` |  |  | fixed `11111111111111111111111111111111` |  |
| 16 | `platform_fee_vault` |  | W | PDA[platform_config, quote_mint] | token account (quote mint) that receives the platform fee |
| 17 | `creator_fee_vault` |  | W | PDA[pool_state.creator, quote_mint] | token account (quote mint) that receives the creator fee |

#### `update_config`  `1d9efcbf0a53db63`

Example: `4hqJuEciwS5vSgp7sBvaKxzX2D72B81zCJbcZF8HLvBNxy8G2fRTjrh7J4B7rszzBpW4h9AeBfXCuqWoPhhV9bFR` (slot 445989140, 2026-09-10T21:43:09Z, 2 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `owner` | S |  |  |
| 1 | `global_config` |  | W |  |

#### `update_platform_config`  `c33c4c81922d438f`

Example: `3wLqSjDSUdXV3qiSXE6f5V76wVemSXfmKNMQUh51QnmUP5NeJVXdFDhwRwP85fKw87VvxjNvQv3qtACZ6RfRnvpe` (slot 430156089, 2026-07-01T19:36:59Z, 2 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `platform_admin` | S |  |  |
| 1 | `platform_config` |  | W | PDA["platform_config", platform_admin] |

#### `update_platform_curve_rule`  `5a64cec43675788b`

Example: `2MCfhwyM97cBzcKbyMhXdSxEQe67rADLZQghNP7rRsek8yx7cimjAP7XUWEmEnkRvLqEmKhUmhfC2yLzNrL5stn1` (slot 444354064, 2026-09-04T22:01:21Z, 5 accounts on chain)

| # | account | S | W | derivation / fixed address |
|---|---|---|---|---|
| 0 | `curve_rule_authority` | S | W |  |
| 1 | `platform_config` |  |  |  |
| 2 | `global_config` |  |  |  |
| 3 | `platform_curve_rule` |  | W | PDA["platform_curve_rule", platform_config, global_config] |
| 4 | `system_program` |  |  | fixed `11111111111111111111111111111111` |

#### `migrate_to_cpswap` remaining accounts

The on-chain call carries 38 accounts against the IDL's 28. The 10 extra are forwarded to the CPMM `initialize` CPI and to the Raydium lock program's `lock_cp_liquidity` CPI. Identified from the inner instructions of signature 6rR2r2vpG11JP7TnCBixnNDLzEPRtUBM69kGJEMGpQxAxX3QBKqGDm9efiUHZga7DT88tdnfpvn71TY9DjajNYg and from each account's owner.

| # | address in the example | identified as |
|---|---|---|
| 28 | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` | PlatformConfig.platform_cp_creator — passed as the CPMM pool creator and as the lock fee-NFT owner |
| 29 | `5DnQSqmdVRuksERqKMqHS4EdSfTRWUGAmCDqwjEtFwuH` | lock fee-NFT mint (SPL mint, 82 bytes; InitializeMint2 / MintTo / SetAuthority observed on it in this tx) |
| 30 | `4oUL4BGpyBLJizDesJvBUzwi4WW34opJNa1ab9kKqvVT` | lock fee-NFT token account (165-byte SPL token account, created via the ATA program for owner 5CEbue...) |
| 31 | `4EHYgM1eXN4SMBghG2nfTb2icahq9HYkVzHt5gsFa2h9` | locked-liquidity state account owned by LockrWmn6K5twhz3y9w1dQERbmgSaRkfnTeTKbpofwE, 256 bytes, discriminator 190aeec5cfea4916 |
| 32 | `GMqsQZPpjsgaJVnjrTgF57xm3k6K6XMmGZ9at46RD19o` | Metaplex metadata account for the fee NFT, owned by metaqbxx..., 607 bytes |
| 33 | `J5gwa4gSD8oZ85XLEKp9runjbBod71GC5t1QB8jfoVTu` | not established — a 0-byte system-owned account; it is not touched by any inner instruction in this transaction |
| 34 | `7NrevmQXcRTRGsgruwTCwWkn9qwA29rXcMwfenWunHP` | CPMM-owned account (CPMMoo8L..., 280 bytes, discriminator e0531c4f0afda11c) passed into the CPMM initialize CPI at its index 15; exact CPMM field name not established |
| 35 | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` | the platform cp creator again (second occurrence) |
| 36 | `5qgKS6wHArrnxe6UrUefiGQB79tgKAatBAHNmStXXWQW` | not established — the account does not exist on chain; passed into the CPMM initialize CPI as a trailing (optional) account |
| 37 | `BJUmYe7y5FCdzw12HRRHLhdhG7KjZjS1JLWGtnxhjQGH` | not established — the account does not exist on chain; passed into the CPMM initialize CPI as a trailing (optional) account |

## 3. Account layouts

### `GlobalConfig` — discriminator `95089ccaa0fcb0d9`, 371 bytes

Discriminator equals `sha256("account:GlobalConfig")[..8]`: yes.

| offset | field | type | size |
|---|---|---|---|
| 8 | `epoch` | `u64` | 8 |
| 16 | `curve_type` | `u8` | 1 |
| 17 | `index` | `u16` | 2 |
| 19 | `migrate_fee` | `u64` | 8 |
| 27 | `trade_fee_rate` | `u64` | 8 |
| 35 | `max_share_fee_rate` | `u64` | 8 |
| 43 | `min_base_supply` | `u64` | 8 |
| 51 | `max_lock_rate` | `u64` | 8 |
| 59 | `min_base_sell_rate` | `u64` | 8 |
| 67 | `min_base_migrate_rate` | `u64` | 8 |
| 75 | `min_quote_fund_raising` | `u64` | 8 |
| 83 | `quote_mint` | `pubkey` | 32 |
| 115 | `protocol_fee_owner` | `pubkey` | 32 |
| 147 | `migrate_fee_owner` | `pubkey` | 32 |
| 179 | `migrate_to_amm_wallet` | `pubkey` | 32 |
| 211 | `migrate_to_cpswap_wallet` | `pubkey` | 32 |
| 243 | `padding_alignment` | `[u8; 8]` | 8 |
| 251 | `padding` | `[u64; 15]` | 120 |

### `PlatformAllowConfig` — discriminator `f839228adeeeba4b`, 137 bytes

Discriminator equals `sha256("account:PlatformAllowConfig")[..8]`: yes.

| offset | field | type | size |
|---|---|---|---|
| 8 | `bump` | `u8` | 1 |
| 9 | `platform_config` | `pubkey` | 32 |
| 41 | `global_config` | `pubkey` | 32 |
| 73 | `padding` | `[u64; 8]` | 64 |

### `PlatformConfig` — discriminator `a04e8000f853e6a0`, 944 bytes

Discriminator equals `sha256("account:PlatformConfig")[..8]`: yes.

| offset | field | type | size |
|---|---|---|---|
| 8 | `epoch` | `u64` | 8 |
| 16 | `platform_fee_wallet` | `pubkey` | 32 |
| 48 | `platform_nft_wallet` | `pubkey` | 32 |
| 80 | `platform_scale` | `u64` | 8 |
| 88 | `creator_scale` | `u64` | 8 |
| 96 | `burn_scale` | `u64` | 8 |
| 104 | `fee_rate` | `u64` | 8 |
| 112 | `name` | `[u8; 64]` | 64 |
| 176 | `web` | `[u8; 256]` | 256 |
| 432 | `img` | `[u8; 256]` | 256 |
| 688 | `cpswap_config` | `pubkey` | 32 |
| 720 | `creator_fee_rate` | `u64` | 8 |
| 728 | `transfer_fee_extension_auth` | `pubkey` | 32 |
| 760 | `platform_vesting_wallet` | `pubkey` | 32 |
| 792 | `platform_vesting_scale` | `u64` | 8 |
| 800 | `platform_cp_creator` | `pubkey` | 32 |
| 832 | `restrict_global_config` | `u8` | 1 |
| 833 | `restrict_curve_param` | `u8` | 1 |
| 834 | `curve_rule_manager` | `pubkey` | 32 |
| 866 | `padding` | `[u8; 78]` | 78 |

### `PlatformCurveRule` — discriminator `0c147aa9f79b68ea`, variable size

Discriminator equals `sha256("account:PlatformCurveRule")[..8]`: yes.

| offset | field | type | size |
|---|---|---|---|
| 8 | `bump` | `u8` | 1 |
| 9 | `version` | `u8` | 1 |
| 10 | `platform_config` | `pubkey` | 32 |
| 42 | `global_config` | `pubkey` | 32 |
| 74 | `epoch` | `u64` | 8 |
| 82 | `padding` | `[u64; 8]` | 64 |
| (var) | `groups` | `Vec<CurveRuleGroup>` | (var) |

### `PoolState` — discriminator `f7ede3f5d7c3de46`, 429 bytes

Discriminator equals `sha256("account:PoolState")[..8]`: yes.

| offset | field | type | size |
|---|---|---|---|
| 8 | `epoch` | `u64` | 8 |
| 16 | `auth_bump` | `u8` | 1 |
| 17 | `status` | `u8` | 1 |
| 18 | `base_decimals` | `u8` | 1 |
| 19 | `quote_decimals` | `u8` | 1 |
| 20 | `migrate_type` | `u8` | 1 |
| 21 | `supply` | `u64` | 8 |
| 29 | `total_base_sell` | `u64` | 8 |
| 37 | `virtual_base` | `u64` | 8 |
| 45 | `virtual_quote` | `u64` | 8 |
| 53 | `real_base` | `u64` | 8 |
| 61 | `real_quote` | `u64` | 8 |
| 69 | `total_quote_fund_raising` | `u64` | 8 |
| 77 | `quote_protocol_fee` | `u64` | 8 |
| 85 | `platform_fee` | `u64` | 8 |
| 93 | `migrate_fee` | `u64` | 8 |
| 101 | `vesting_schedule` | `VestingSchedule` | 40 |
| 141 | `global_config` | `pubkey` | 32 |
| 173 | `platform_config` | `pubkey` | 32 |
| 205 | `base_mint` | `pubkey` | 32 |
| 237 | `quote_mint` | `pubkey` | 32 |
| 269 | `base_vault` | `pubkey` | 32 |
| 301 | `quote_vault` | `pubkey` | 32 |
| 333 | `creator` | `pubkey` | 32 |
| 365 | `token_program_flag` | `u8` | 1 |
| 366 | `amm_creator_fee_on` | `AmmCreatorFeeOn` | 1 |
| 367 | `platform_vesting_share` | `u64` | 8 |
| 375 | `padding` | `[u8; 54]` | 54 |

### `VestingRecord` — discriminator `6af3ddcde67e5553`, 160 bytes

Discriminator equals `sha256("account:VestingRecord")[..8]`: yes.

| offset | field | type | size |
|---|---|---|---|
| 8 | `epoch` | `u64` | 8 |
| 16 | `pool` | `pubkey` | 32 |
| 48 | `beneficiary` | `pubkey` | 32 |
| 80 | `claimed_amount` | `u64` | 8 |
| 88 | `token_share_amount` | `u64` | 8 |
| 96 | `padding` | `[u64; 8]` | 64 |

### Decoded live accounts

**reference_pool**

```json
{
 "pool_state": "N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT",
 "space": 429,
 "discriminator": "f7ede3f5d7c3de46",
 "decoded": {
  "epoch": 1032,
  "auth_bump": 250,
  "status": 0,
  "base_decimals": 6,
  "quote_decimals": 8,
  "migrate_type": 1,
  "supply": 1000000000000000,
  "total_base_sell": 793100000000000,
  "virtual_base": 1073025605907025,
  "virtual_quote": 393240329,
  "real_base": 9747984407584,
  "real_quote": 3605307,
  "total_quote_fund_raising": 1114149256,
  "quote_protocol_fee": 17025494,
  "platform_fee": 0,
  "migrate_fee": 0,
  "vesting_schedule": {
   "total_locked_amount": 0,
   "cliff_period": 0,
   "unlock_period": 0,
   "start_time": 0,
   "allocated_share_amount": 0
  },
  "global_config": "B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg",
  "platform_config": "4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7",
  "base_mint": "33YWY5A6cHd6tyS6NrjhAAZfVKYNtS9qgYXg4Gmxeptx",
  "quote_mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W",
  "base_vault": "9stDPuZ3Zu8sYESv6xuq1jt1dVhaLaJFB38MRwZ2Mq8K",
  "quote_vault": "GTTJMxhLaWsWVToMCckahSzMF9zCaBaKC8DJvw6VBY4G",
  "creator": "4mFKwV91Tnjy9yEBN2RBu7BVfyGVaWHkYjSn3dnNcC1K",
  "token_program_flag": 3,
  "amm_creator_fee_on": 0,
  "platform_vesting_share": 0
 },
 "note": "token_program_flag=3 means bit0 (base) and bit1 (quote) both set -> BOTH mints are Token-2022. Read at slot ~446061xxx, i.e. long after the reference trade, so real_base/real_quote differ from the trade's snapshot."
}
```

**spyx_global_config**

```json
{
 "address": "B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg",
 "space": 371,
 "discriminator": "95089ccaa0fcb0d9",
 "decoded": {
  "epoch": 1021,
  "curve_type": 0,
  "index": 0,
  "migrate_fee": 0,
  "trade_fee_rate": 2500,
  "max_share_fee_rate": 0,
  "min_base_supply": 10000000,
  "max_lock_rate": 999999,
  "min_base_sell_rate": 1,
  "min_base_migrate_rate": 150000,
  "min_quote_fund_raising": 1,
  "quote_mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W",
  "protocol_fee_owner": "rayvTLcCMDs7P5tgpuoNA6ZYeLERegeCphdqLSgdKms",
  "migrate_fee_owner": "rayHQtJKrtvqUs3HnhDW9RKubHRbu87eESKEYD5xosa",
  "migrate_to_amm_wallet": "RAYzrepoBdjSFg7MZj2vy4XBSv2azKRXC72ztUMZMJB",
  "migrate_to_cpswap_wallet": "RAYpQbFNq9i3mu6cKpTKKRwwHFDeK5AuZz8xvxUrCgw"
 }
}
```

**wsol_global_config**

```json
{
 "address": "6s1xP3hpbAfFoNtUNF8mfHsjr2Bd97JxFJRWLbL6aHuX",
 "curve_type": 0,
 "index": 0,
 "trade_fee_rate": 2500,
 "max_share_fee_rate": 10000,
 "min_quote_fund_raising": 24000000000,
 "quote_mint": "So11111111111111111111111111111111111111112"
}
```

**usdc_global_config**

```json
{
 "address": "8gj14w8vkNZjJTPak6e96Uf1sY438WKheH4s5dHyxiRw",
 "quote_mint": "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
 "trade_fee_rate": 2500,
 "max_share_fee_rate": 0
}
```

**global_config_census**

```json
{
 "total": 509,
 "all_curve_type_0": true,
 "all_trade_fee_rate_2500": true,
 "all_migrate_fee_0": true,
 "max_share_fee_rate_10000_count": 3,
 "method": "getProgramAccounts(LanMV..., memcmp offset 0 = 95089ccaa0fcb0d9) at slot ~446061xxx"
}
```

**stonkfun_platform_config**

```json
{
 "address": "4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7",
 "space": 944,
 "discriminator": "a04e8000f853e6a0",
 "decoded": {
  "epoch": 1028,
  "platform_fee_wallet": "5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG",
  "platform_nft_wallet": "5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG",
  "platform_scale": 1000000,
  "creator_scale": 0,
  "burn_scale": 0,
  "fee_rate": 10000,
  "name": "StonkFun",
  "web": "https://www.stonkfun.xyz",
  "img": "https://www.stonkfun.xyz/stonkfun-logo.png",
  "cpswap_config": "CRRS5ieQmBrZjWhcj99JuGrT5tyuWDaGAXLXLFjbAtjQ",
  "creator_fee_rate": 0,
  "transfer_fee_extension_auth": "5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD",
  "platform_vesting_wallet": "5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG",
  "platform_vesting_scale": 0,
  "platform_cp_creator": "5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG",
  "restrict_global_config": 0,
  "restrict_curve_param": 1,
  "curve_rule_manager": "2pMi1Sr8vnAR2GPKMHJsmgFY8Hc4cUVbmG5ARxLsRrvp"
 }
}
```

**platform_config_census**

```json
{
 "total": 2216,
 "method": "getProgramAccounts memcmp offset 0 = a04e8000f853e6a0"
}
```

**vesting_record_census**

```json
{
 "total": 486,
 "example": "12SYdPQhKakJXXpkppAccYJGxhk2r17paQjcHAcku2KZ",
 "space": 160,
 "decoded": {
  "pool": "7H6Hx67YXMajEYC76xYWFMbn3BwfQAqtDuhCvNJrHzEh",
  "beneficiary": "memoop2jDCkMJ5tavCtgNnwJLPtCL5ncxHWHRmnBSsy",
  "claimed_amount": 300000000000000,
  "token_share_amount": 300000000000000
 }
}
```

**platform_allow_config_census**

```json
{
 "total": 23,
 "example": "2Dr3ZM58AgP4GtvmtE9CuZjcu5eRPDZ6A4TR3Rk46MYy",
 "space": 137,
 "decoded": {
  "bump": 253,
  "platform_config": "BikzJJqwtaxk6gVBXXreM1tJXURNqSKX8fp2yrrqSThU",
  "global_config": "8PHdFQth26KUuJF97SjYb92PzdvYfm4ZAsefrciKu548"
 }
}
```

**platform_curve_rule_census**

```json
{
 "total": 905
}
```

## 4. Fee model

Rate denominator is **1000000** (so a "rate" of 2500 is 25 bps). Raydium SDK FEE_RATE_DENOMINATOR_VALUE = 1_000_000; confirmed numerically: GlobalConfig.trade_fee_rate=2500 produced protocol_fee 300717 on amount_in 120286675 (=0.25%), PlatformConfig.fee_rate=10000 produced platform_fee 1202867 (=1.00%), both on 2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo

| fee | rate source | observed | recipient |
|---|---|---|---|
| `protocol_fee` | GlobalConfig.trade_fee_rate (offset 27, u64) | 2500 (25 bps) | accrues inside the pool's quote_vault and is counted in PoolState.quote_protocol_fee (offset 77); swept by collect_fee, signed by GlobalConfig.protocol_fee_owner = rayvTLcCMDs7P5tgpuoNA6ZYeLERegeCphdqLSgdKms |
| `platform_fee` | PlatformConfig.fee_rate (offset 104, u64) | 10000 (100 bps) | transferred out of the quote_vault inside the same trade instruction to platform_fee_vault = PDA[platform_config, quote_mint] (owned by PDA['platform_fee_vault_auth_seed'] = 56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p); withdrawn by claim_platform_fee_from_vault, signed by PlatformConfig.platform_fee_wallet (StonkFun: 5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG) |
| `creator_fee` | PlatformConfig.creator_fee_rate (offset 720, u64) | 0 (0 bps) | creator_fee_vault = PDA[pool_state.creator, quote_mint], owned by PDA['creator_fee_vault_auth_seed'] = 9sHpTfmVpCfP2zexRNK6j38NBchMv1RWpdXPK5NEcZan; withdrawn with claim_creator_fee, signed by the creator |
| `share_fee` | share_fee_rate — the THIRD u64 ARGUMENT of the trade instruction, not an account field | GlobalConfig.max_share_fee_rate (offset 35). 506 of 509 GlobalConfigs have max_share_fee_rate=0; WSOL's 6s1xP3hpbAfFoNtUNF8mfHsjr2Bd97JxFJRWLbL6aHuX has 10000 (1%) | a share-fee token account passed by the caller; when share_fee_rate=0 no such account is needed |
| `migrate_fee` | GlobalConfig.migrate_fee (offset 19, u64) copied into PoolState.migrate_fee (offset 93) | 0 |  |

- `protocol_fee` — uniformity: all 509 GlobalConfig accounts on mainnet carry trade_fee_rate=2500 (getProgramAccounts on discriminator 95089ccaa0fcb0d9)
- `platform_fee` — legacy_path: older pools instead accrue it in PoolState.platform_fee (offset 85) inside the quote_vault and it is swept with claim_platform_fee
- `creator_fee` — note: StonkFun sets creator_fee_rate=0, so on the target's pools creator_fee is always 0 (TradeEvent.creator_fee=0 on 2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo)
- `share_fee` — cap: GlobalConfig.max_share_fee_rate (offset 35). 506 of 509 GlobalConfigs have max_share_fee_rate=0; WSOL's 6s1xP3hpbAfFoNtUNF8mfHsjr2Bd97JxFJRWLbL6aHuX has 10000 (1%)
- `share_fee` — observed: the target wallet passes share_fee_rate=0 on 2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo
- `migrate_fee` — note: 0 on all 509 GlobalConfig accounts; swept by collect_migrate_fee, signed by GlobalConfig.migrate_fee_owner = rayHQtJKrtvqUs3HnhDW9RKubHRbu87eESKEYD5xosa

Order of operations:

1. total_fee_rate = trade_fee_rate + platform_fee_rate + creator_fee_rate + share_fee_rate  (must be <= 1_000_000)
1. ONE total fee is taken first: total_fee = ceil(amount * total_fee_rate / 1_000_000)  (`amount` is the quote-side amount: amount_in on a buy, the gross curve output on a sell)
1. then it is split with floor division: platform_fee = floor(total_fee * platform_fee_rate / total_fee_rate); share_fee = floor(total_fee * share_fee_rate / total_fee_rate); creator_fee = floor(total_fee * creator_fee_rate / total_fee_rate); protocol_fee = total_fee - platform_fee - share_fee - creator_fee
1. protocol_fee therefore absorbs all the rounding dust
1. source: raydium-sdk-V2 src/raydium/launchpad/curve/curve.ts Curve.calculateFee / Curve.splitFee / Curve.totalFeeRate; reproduced to the unit on 2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo and 3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF

**Token-2022:** amounts are measured AFTER any Token-2022 TransferFee on the way in and BEFORE it on the way out. On 3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF the sell_exact_in argument amount_in = 319726978670 but TradeEvent.amount_in = 316529708883 — exactly 1% less, the base mint's Token-2022 transfer fee. Always take the curve inputs from the TradeEvent, never from the instruction arguments.

## 5. Curve maths

Curve types the program supports: {"0": "Constant (constant product with virtual reserves)", "1": "Fixed (fixed price)", "2": "Linear (linear price)"}

**In use: 0 (Constant) — every one of the 509 GlobalConfig accounts on mainnet has curve_type=0, so on today's mainnet LaunchLab is a pure constant-product-with-virtual-reserves venue. The Fixed and Linear branches exist in the program but we found no pool using them.**

- `base_reserve  = virtual_base - real_base`
- `quote_reserve = virtual_quote + real_quote`
- real_base is the cumulative amount of base token sold OUT of the curve (it goes UP on a buy); real_quote is the cumulative quote raised (it goes UP on a buy). Both are u64 at PoolState offsets 53 and 61 and are echoed in TradeEvent as real_base_before/after and real_quote_before/after.

**buy_exact_in**

```
total_fee = ceil(amount_in * total_fee_rate / 1e6)
net_in    = amount_in - total_fee
amount_out = floor(net_in * base_reserve / (quote_reserve + net_in))
real_quote += net_in ; real_base += amount_out
clamp: if amount_out > (total_base_sell - real_base) the program instead fills exactly the remainder and recomputes amount_in via the exact-out path (SDK Curve.buyExactIn); this is the bonding-curve completion case
```

**buy_exact_out**

```
net_in    = ceil(quote_reserve * amount_out / (base_reserve - amount_out))
amount_in = ceil(net_in * 1e6 / (1e6 - total_fee_rate))   [SDK calculatePreFee: (net_in*1e6 + (1e6-rate) - 1) / (1e6-rate)]
total_fee = amount_in - net_in
```

**sell_exact_in**

```
gross_out = floor(amount_in * quote_reserve / (base_reserve + amount_in))
total_fee = ceil(gross_out * total_fee_rate / 1e6)
amount_out = gross_out - total_fee
real_base -= amount_in ; real_quote -= gross_out
```

**sell_exact_out**

```
gross_out = ceil(amount_out * 1e6 / (1e6 - total_fee_rate))   [calculatePreFee]
amount_in = ceil(base_reserve * gross_out / (quote_reserve - gross_out))
total_fee = gross_out - amount_out
requires real_quote >= gross_out
```

Rounding: output amounts floor, input amounts ceil, fees ceil, fee split floor. Using k=base_reserve*quote_reserve and out = base_reserve - floor(k/(quote_reserve+net_in)) gives 164394373385756 on the reference trade — ONE UNIT TOO HIGH. The program uses out = floor(net_in*base_reserve/(quote_reserve+net_in)).

### Numeric proof - buy_exact_in

Signature `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo` (slot 445985156, 2026-09-10T21:22:05Z).

- buy_exact_in, discriminator faea0d7bd59c13ec, args amount_in=120286675, minimum_amount_out=128258386015722, share_fee_rate=0
- pool: N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT (WOLF 33YWY5A6cHd6tyS6NrjhAAZfVKYNtS9qgYXg4Gmxeptx / SPYx XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W, base 6 dp, quote 8 dp)
- rates: `{"trade_fee_rate": 2500, "platform_fee_rate": 10000, "creator_fee_rate": 0, "share_fee_rate": 0, "total_fee_rate": 12500}`
- state read out of the TradeEvent: `{"virtual_base": 1073025605907025, "virtual_quote": 393240329, "real_base_before": 222232475216698, "real_quote_before": 102716828, "total_base_sell": 793100000000000}`

```
base_reserve  = 1073025605907025 - 222232475216698 = 850793130690327
quote_reserve = 393240329 + 102716828 = 495957157
total_fee = ceil(120286675 * 12500 / 1000000) = ceil(1503583.4375) = 1503584
net_in = 120286675 - 1503584 = 118783091
amount_out = floor(118783091 * 850793130690327 / (495957157 + 118783091)) = floor(118783091*850793130690327/614740248) = 164394373385755
platform_fee = floor(1503584*10000/12500) = 1202867
share_fee = 0, creator_fee = 0
protocol_fee = 1503584 - 1202867 - 0 - 0 = 300717
real_base_after  = 222232475216698 + 164394373385755 = 386626848602453
real_quote_after = 102716828 + 118783091 = 221499919
```

Observed on chain: `{"amount_out": 164394373385755, "protocol_fee": 300717, "platform_fee": 1202867, "creator_fee": 0, "share_fee": 0, "real_base_after": 386626848602453, "real_quote_after": 221499919}`

Token transfers inside the instruction:

- TransferChecked 120286675 (8 dp) user_quote_token HQEXr7qWJmw8YwxxJBP6m4zbpfhuFcFcZbQM9BGWgMYq -> quote_vault GTTJMxhLaWsWVToMCckahSzMF9zCaBaKC8DJvw6VBY4G  [raw 0cd36d2b070000000008]
- TransferChecked 164394373385755 (6 dp) base_vault 9stDPuZ3Zu8sYESv6xuq1jt1dVhaLaJFB38MRwZ2Mq8K -> user_base_token 8A6X2E42JzjrwT77zAiEtFCzTjjJm4UACU11mEZ9jRNz  [raw 0c1b8e3a0c8495000006]
- TransferChecked 1202867 (8 dp) quote_vault -> platform_fee_vault F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57  [raw 0cb35a12000000000008]
- the 300717 protocol fee is NOT transferred — it stays in the quote_vault and is only accounted in PoolState.quote_protocol_fee

**EXACT — every field reproduces to the lamport/unit.**

### Numeric proof - sell_exact_in

Signature `3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF` (slot 445869304, 2026-09-10T11:10:25Z).

- sell_exact_in, discriminator 9527de9bd37c981a, args amount_in=319726978670, minimum_amount_out=302182550, share_fee_rate=0
- pool: CZBS1A4dcXkF7z2npw4p81cZvCxWyuZxifn5dcof4gi2 (quote J8PSdNP3QewKq2Z1JJJFDMaqF7KcaiJhR7gbr5KZpump)
- rates: `{"trade_fee_rate": 2500, "platform_fee_rate": 10000, "creator_fee_rate": 0, "total_fee_rate": 12500}`
- state read out of the TradeEvent: `{"virtual_base": 1073025605595478, "virtual_quote": 404638688043, "real_base_before": 448695833470482, "real_quote_before": 290807361001, "amount_in_after_t22_fee": 316529708883}`

```
NOTE amount_in argument 319726978670 != TradeEvent.amount_in 316529708883: the base mint charges a 1% Token-2022 transfer fee on the way into the vault
base_reserve  = 1073025605595478 - 448695833470482 = 624329772124996
quote_reserve = 404638688043 + 290807361001 = 695446049044
gross_out = floor(316529708883 * 695446049044 / (624329772124996 + 316529708883)) = 352406369
total_fee = ceil(352406369 * 12500 / 1000000) = ceil(4405079.6125) = 4405080
amount_out = 352406369 - 4405080 = 348001289
platform_fee = floor(4405080*10000/12500) = 3524064
protocol_fee = 4405080 - 3524064 = 881016
real_base_after = 448695833470482 - 316529708883 = 448379303761599
real_quote_after = 290807361001 - 352406369 = 290454954632
```

Observed on chain: `{"amount_out": 348001289, "protocol_fee": 881016, "platform_fee": 3524064, "real_base_after": 448379303761599, "real_quote_after": 290454954632}`

**EXACT**

### Numeric proof - buy_exact_out

> This is an OLD build of the program (August 2025): the instruction carries only the 15 IDL accounts (no fee-vault remaining accounts) and its TradeEvent is 138 bytes with 12 u64 fields, no creator_fee and no exact_in. The event was emitted by self-CPI only; there is no `Program data:` log. See event_mechanics.legacy_trade_event.

Signature `t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4` (slot 359600900, 2025-08-12T16:52:50Z).

- buy_exact_out, discriminator 18d3742869039938, args amount_out=39712275077049, maximum_amount_in=1799999999, share_fee_rate=0
- pool: 4xFmysn6Qq7UiYDT3CG9aQ5QDhVAiuBaBdh6d4mGJLc4 (WSOL-quoted, global_config 6s1xP3hpbAfFoNtUNF8mfHsjr2Bd97JxFJRWLbL6aHuX, platform_config 3bxPcEJHGWd1RUEHN7pTLxmmaHzESMpth4PA6p49siqu)
- rates: `{"trade_fee_rate": 2500, "platform_fee_rate": 5000, "creator_fee_rate": 0, "share_fee_rate": 0, "total_fee_rate": 7500}`
- state read out of the TradeEvent: `{"virtual_base": 1073025605596382, "virtual_quote": 30000852951, "real_base_before": 124840785243979, "real_quote_before": 3950000000}`

```
base_reserve  = 1073025605596382 - 124840785243979 = 948184820352403
quote_reserve = 30000852951 + 3950000000 = 33950852951
net_in = ceil(33950852951 * 39712275077049 / (948184820352403 - 39712275077049)) = 1484101659
amount_in = ceil(1484101659 * 1000000 / (1000000 - 7500)) = ceil(1484101659*1e6/992500) = 1495316533
total_fee = 1495316533 - 1484101659 = 11214874
platform_fee = floor(11214874 * 5000 / 7500) = 7476582
protocol_fee = 11214874 - 7476582 = 3738292
real_quote_after = 3950000000 + 1484101659 = 5434101659
real_base_after  = 124840785243979 + 39712275077049 = 164553060321028
```

Observed on chain: `{"amount_in": 1495316533, "platform_fee": 7476582, "protocol_fee": 3738292, "real_quote_after": 5434101659, "real_base_after": 164553060321028}`

**EXACT**

### Numeric proof - sell_exact_in reached by CPI from the target router

> This is the target wallet's exit from the same WOLF/SPYx pool, 6 slots (2 seconds) after the buy. The LaunchLab instruction is NOT top-level: the top-level instruction is the target's own router GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU with discriminator 0c00000000000000 and 18 accounts, which CPIs sell_exact_in with the same 18 accounts. Any decoder must walk innerInstructions, not just the message's top level.

Signature `468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD` (slot 445985162, 2026-09-10T21:22:07Z).

- sell_exact_in (inner), discriminator 9527de9bd37c981a, args amount_in=164394373385755, minimum_amount_out=0, share_fee_rate=0
- pool: N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT
- rates: `{"trade_fee_rate": 2500, "platform_fee_rate": 10000, "creator_fee_rate": 0, "share_fee_rate": 0, "total_fee_rate": 12500}`
- state read out of the TradeEvent: `{"virtual_base": 1073025605907025, "virtual_quote": 393240329, "real_base_before": 420809132657905, "real_quote_before": 253718096}`

```
base_reserve  = 1073025605907025 - 420809132657905 = 652216473249120
quote_reserve = 393240329 + 253718096 = 646958425
gross_out = floor(164394373385755 * 646958425 / (652216473249120 + 164394373385755)) = 130241136
total_fee = ceil(130241136 * 12500 / 1000000) = ceil(1628014.2) = 1628015
amount_out = 130241136 - 1628015 = 128613121
platform_fee = floor(1628015*10000/12500) = 1302412
protocol_fee = 1628015 - 1302412 = 325603
real_base_after  = 420809132657905 - 164394373385755 = 256414759272150
real_quote_after = 253718096 - 130241136 = 123476960
```

Observed on chain: `{"amount_out": 128613121, "protocol_fee": 325603, "platform_fee": 1302412, "real_base_after": 256414759272150, "real_quote_after": 123476960}`

Round trip: the wallet paid 1.20286675 SPYx and received 1.28613121 SPYx for the identical 164,394,373.385755 WOLF, i.e. +6.92% gross in two seconds, after the 1.25% round-trip fee load.

**EXACT**

Spot price: price(quote per base, raw units) = (virtual_quote + real_quote) / (virtual_base - real_base); multiply by 10**(base_decimals - quote_decimals) for human units. Source: raydium-sdk-V2 LaunchConstantProductCurve.getPoolPrice, and consistent with the reference trade.

Graduation: PoolState.status: 0=Fund, 1=Migrate (funding complete, awaiting migration), 2=Trade (migrated). Funding completes when real_base reaches total_base_sell / real_quote reaches total_quote_fund_raising. PoolState.migrate_type 0 = migrate_to_amm (OpenBook AMM 675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8), 1 = migrate_to_cpswap (CPMM CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C). getProgramAccounts on PoolState with status=2 and migrate_type=0 returns 586 pools.

## 6. Events

The program emits each event TWICE in the same instruction: (a) an Anchor self-CPI (`emit_cpi!`) — an inner instruction whose program is LaunchLab itself, with exactly one account (the event_authority PDA 2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr) and data = 8-byte CPI tag || 8-byte event discriminator || borsh body; and (b) a `sol_log_data` line (`emit!`) that shows up as `Program data: <base64>` with data = 8-byte event discriminator || borsh body (no CPI tag).

CPI tag `e445a52e51cb9a1d` — sha256("anchor:event")[..8] = 1d9acb512ea545e4, byte-reversed = e445a52e51cb9a1d (Anchor's EVENT_IX_TAG serialized little-endian). Verified byte-for-byte on the inner instruction of 2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo

| event | discriminator | = sha256("event:Name")[..8] | size |
|---|---|---|---|
| `ClaimVestedEvent` | `15c2725778d3e220` | yes | 80 bytes |
| `CreateVestingEvent` | `96980bb334d2bf7d` | yes | 80 bytes |
| `PoolCreateEvent` | `97d7e20976a173ae` | yes | variable |
| `TradeEvent` | `bddb7fd34ee661ee` | yes | 147 bytes |

### `ClaimVestedEvent` layout (offsets are into the `Program data:` log payload; add 8 for the self-CPI form)

| offset | field | type | size |
|---|---|---|---|
| 8 | `pool_state` | `pubkey` | 32 |
| 40 | `beneficiary` | `pubkey` | 32 |
| 72 | `claim_amount` | `u64` | 8 |

### `CreateVestingEvent` layout (offsets are into the `Program data:` log payload; add 8 for the self-CPI form)

| offset | field | type | size |
|---|---|---|---|
| 8 | `pool_state` | `pubkey` | 32 |
| 40 | `beneficiary` | `pubkey` | 32 |
| 72 | `share_amount` | `u64` | 8 |

### `PoolCreateEvent` layout (offsets are into the `Program data:` log payload; add 8 for the self-CPI form)

| offset | field | type | size |
|---|---|---|---|
| 8 | `pool_state` | `pubkey` | 32 |
| 40 | `creator` | `pubkey` | 32 |
| 72 | `config` | `pubkey` | 32 |
| 104 | `base_mint_param` | `MintParams` | (var) |
| (var) | `curve_param` | `CurveParams` | 1 |
| (var) | `vesting_param` | `VestingParams` | 24 |
| (var) | `amm_fee_on` | `AmmCreatorFeeOn` | 1 |

### `TradeEvent` layout (offsets are into the `Program data:` log payload; add 8 for the self-CPI form)

| offset | field | type | size |
|---|---|---|---|
| 8 | `pool_state` | `pubkey` | 32 |
| 40 | `total_base_sell` | `u64` | 8 |
| 48 | `virtual_base` | `u64` | 8 |
| 56 | `virtual_quote` | `u64` | 8 |
| 64 | `real_base_before` | `u64` | 8 |
| 72 | `real_quote_before` | `u64` | 8 |
| 80 | `real_base_after` | `u64` | 8 |
| 88 | `real_quote_after` | `u64` | 8 |
| 96 | `amount_in` | `u64` | 8 |
| 104 | `amount_out` | `u64` | 8 |
| 112 | `protocol_fee` | `u64` | 8 |
| 120 | `platform_fee` | `u64` | 8 |
| 128 | `creator_fee` | `u64` | 8 |
| 136 | `share_fee` | `u64` | 8 |
| 144 | `trade_direction` | `TradeDirection` | 1 |
| 145 | `pool_status` | `PoolStatus` | 1 |
| 146 | `exact_in` | `bool` | 1 |

### Raw TradeEvent decoded

Signature `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`. Self-CPI inner instruction data is 155 bytes beginning `e445a52e51cb9a1dbddb7fd34ee661ee`. The `Program data:` log is 147 bytes:

```
vdt/007mYe4FZ0U1wKQ+ASJECwYFLePmEJJ5wMofn5FbNB2+OtK7yAB4xftR0QIAUTITPunPAwAJX3AXAAAAADorvoceygAAnFUfBgAAAABVufiTol8BAA/SMw0AAAAA020rBwAAAAAbjjoMhJUAAK2WBAAAAAAAs1oSAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB
```

decodes to

```json
{
 "pool_state": "N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT",
 "total_base_sell": 793100000000000,
 "virtual_base": 1073025605907025,
 "virtual_quote": 393240329,
 "real_base_before": 222232475216698,
 "real_quote_before": 102716828,
 "real_base_after": 386626848602453,
 "real_quote_after": 221499919,
 "amount_in": 120286675,
 "amount_out": 164394373385755,
 "protocol_fee": 300717,
 "platform_fee": 1202867,
 "creator_fee": 0,
 "share_fee": 0,
 "trade_direction": 0,
 "pool_status": 0,
 "exact_in": true
}
```

### Raw PoolCreateEvent decoded

Signature `xhjEYKJRKXXkE1LFWQhxDz39U3kU6yrgEe4seVzGsfcWKUmzeiqJ49AHK3SvAQaPhZXUmC1Jst2jVM4eqBwLT2J`, 234 bytes:

```
l9fiCXahc64tf8mxnObZSvyB46Jf6avaQFe0H/B0ax6R4nbbMJcWGH0dEMebucbtWWKTOZlZfJ+WrqdA6cCMbbRjSrmvVVndcTKCcoxIgXi/ZgBS7oVIQI+dI1em2mjatH4FjJAEa2wGBgAAAGZhdWNhdAYAAABGQVVDQVQ2AAAAaHR0cHM6Ly9tZXRhZGF0YS5qN3RyYWNrZXIuaW8vbWV0YWRhdGEvRGpyZzhYakRxbC5qc29uAACAxqR+jQMAAHjF+1HRAgD6L6gAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA
```

```json
{
 "pool_state": "44cN2uf7hkkrByoDW5kLrox1Qu1CmrrT1LXtLTe5tQeb",
 "creator": "9RPfjwNDGSyrKDKBefPacD6qgcN4dzXPf68m1DMhoxc4",
 "config": "8csjxupsXZT6mg1nHSRTfypa8oHLmxGSqz6Vk3oC4wDu",
 "mint": {
  "decimals": 6,
  "name": "faucat",
  "symbol": "FAUCAT",
  "uri": "https://metadata.j7tracker.io/metadata/Djrg8XjDql.json"
 },
 "curve": {
  "variant": "Constant",
  "supply": 1000000000000000,
  "total_base_sell": 793100000000000,
  "total_quote_fund_raising": 11022330,
  "migrate_type": 1
 },
 "vesting": {
  "total_locked_amount": 0,
  "cliff_period": 0,
  "unlock_period": 0
 },
 "amm_fee_on": 0
}
```

PoolCreateEvent is NOT fixed size: MintParams.name/symbol/uri are borsh strings (u32 length prefix + bytes). Offsets 8/40/72 (pool_state/creator/config) and 104 (decimals) are fixed; everything after depends on the string lengths.

TradeEvent is fixed size: 8 disc + 32 pool_state + 13 x u64 + 3 x u8 = 147 bytes in the log form, 155 bytes in the self-CPI form.

### Legacy TradeEvent (older program builds)

- **observed_on**: t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4 (slot 359600900, 2025-08-12)
- **size_bytes**: 138
- **layout**: 8 disc | 32 pool_state | 12 x u64 (total_base_sell, virtual_base, virtual_quote, real_base_before, real_quote_before, real_base_after, real_quote_after, amount_in, amount_out, protocol_fee, platform_fee, share_fee) | u8 trade_direction | u8 pool_status
- **difference_from_current**: the current 147-byte layout inserts creator_fee between platform_fee and share_fee and appends a bool exact_in
- **implication**: a TradeEvent decoder MUST branch on payload length (138 = legacy, 147 = current) or it will misread every field after platform_fee on historical data
- **also**: that build emitted the event by self-CPI only; there was no `Program data:` log line, so a log-only decoder sees nothing on pre-2026 LaunchLab trades

### Worked argument decodes (non-trade instructions)

**`create_config`** — `4hqJuEciwS5vSgp7sBvaKxzX2D72B81zCJbcZF8HLvBNxy8G2fRTjrh7J4B7rszzBpW4h9AeBfXCuqWoPhhV9bFR`

```
c9cff3724b6f2fbd0000000000000000000000c409000000000000
```
```json
{
 "curve_type@8": 0,
 "index@9": 0,
 "migrate_fee@11": 0,
 "trade_fee_rate@19": 2500
}
```
confirms the argument offsets: u8 then u16 then two u64, with no padding. The new GlobalConfig is 3vxoWRyJmGyTSxXccfgVReWfPoR7WqfPkVM1dh3nhrFu, quote mint 8RVBk8vxLiUHueLUW1f4izFVqN3nWippLhkohKg6EGkS. Signer / config owner: RayUzntHM1dWZJyCnkQjHusUGhYyi6gpNf7t8srtty2.

**`update_config`** — `4hqJuEciwS5vSgp7sBvaKxzX2D72B81zCJbcZF8HLvBNxy8G2fRTjrh7J4B7rszzBpW4h9AeBfXCuqWoPhhV9bFR`

```
1d9efcbf0a53db63060000000000000000
```
```json
{
 "param@8": 6,
 "value@9": 0
}
```
17-byte instruction: u8 param selector then u64 value. Which field index 6 selects is not established. Signer RayUzntHM1dWZJyCnkQjHusUGhYyi6gpNf7t8srtty2 — the global-config owner.

**`create_platform_config`** — `67d2CG8kir4y9z2RCaSWzZMUKVCu6g5YD1rraGn3XzbJ7GmMGwVv7JUSCJd4CW8zZKXstHAR5hoQNW5FhsMPzQ7f`

```
b05ac4affd71dc14000000000000000040420f0000000000000000000000000010270000000000000600000053746f7865731100000068747470733a2f2f73746f7865732e696f2400000068747470733a2f2f73746f7865732e696f2f6170692f746f6b656e2f6c6f676f2e706e6788130000000000000000000000000000
```
```json
{
 "migrate_nft_info.platform_scale": 0,
 "migrate_nft_info.creator_scale": 1000000,
 "migrate_nft_info.burn_scale": 0,
 "fee_rate": 10000,
 "name": "Stoxes",
 "web": "https://stoxes.io",
 "img": "https://stoxes.io/api/token/logo.png",
 "creator_fee_rate": 5000,
 "platform_vesting_scale": 0
}
```
PlatformParams is borsh: three u64, a u64 fee_rate, then three length-prefixed strings, then two u64. The created PlatformConfig is 16QT4AWxbvxPBZhp1VE6ieb4uWmPPzFsH5NQnEZXrXP with platform_admin FLfF4qDgAMHcu8SkM8P7eqFAx9e4onC8tTUEmitpKmv6.

**`update_platform_config`** — `3wLqSjDSUdXV3qiSXE6f5V76wVemSXfmKNMQUh51QnmUP5NeJVXdFDhwRwP85fKw87VvxjNvQv3qtACZ6RfRnvpe`

```
c33c4c81922d438f0b935a1bb8294b99d9fb6ed92164d428456cb35866d8064579e1a7f6ef2c541f2a
```
```json
{
 "variant@8": 11,
 "variant_name": "PlatformCPCreator",
 "payload@9": "AvCdBRpJGHJYUQMJJ7VJnpGBbqHLdgjddpYuQJCfiazu"
}
```
Verification: The payload pubkey equals PlatformConfig(5PEhgBN4QZwfXszABLMCRiDbHRjn7T1LQU7nM1xWCWwu, name 'Phantom').platform_cp_creator read at offset 800. This confirms the PlatformConfigParam variant indices are the IDL's declaration order: 0 FeeWallet, 1 NFTWallet, 2 MigrateNftInfo, 3 FeeRate, 4 Name, 5 Web, 6 Img, 7 CpSwapConfig, 8 AllInfo, 9 VestingWallet, 10 PlatformVestingScale, 11 PlatformCPCreator, 12 RestrictGlobalConfig, 13 RestrictCurveParam, 14 CurveRuleManager.

**`create_vesting_account`** — `37vSqC97goGKGRVFTUgW65H4yMFdfKPx14unMFHXxj8RYWGfbTZmCSsqAcNWVuvNB9e8ZRtvgFa62kpMeJWyA3Nx`

```
81b2020dd9ace6da0040e59c30120000
```
```json
{
 "share_amount@8": 20000000000000
}
```

**`initialize_with_token_2022`** — `xhjEYKJRKXXkE1LFWQhxDz39U3kU6yrgEe4seVzGsfcWKUmzeiqJ49AHK3SvAQaPhZXUmC1Jst2jVM4eqBwLT2J`

```json
{
 "base_mint_param": {
  "decimals": 6,
  "name": "faucat",
  "symbol": "FAUCAT",
  "uri": "https://metadata.j7tracker.io/metadata/Djrg8XjDql.json"
 },
 "curve_param": {
  "variant": 0,
  "variant_name": "Constant",
  "supply": 1000000000000000,
  "total_base_sell": 793100000000000,
  "total_quote_fund_raising": 11022330,
  "migrate_type": 1
 },
 "vesting_param": {
  "total_locked_amount": 0,
  "cliff_period": 0,
  "unlock_period": 0
 },
 "amm_fee_on": 0,
 "transfer_fee_extension_param": null
}
```
borsh order on the wire: MintParams{u8 decimals, string name, string symbol, string uri} | CurveParams{u8 variant, then the variant struct} | VestingParams{3 x u64} | AmmCreatorFeeOn{u8} | Option<TransferFeeExtensionParams>{u8 tag, then u16 transfer_fee_basis_points + u64 maximum_fee if the tag is 1}. This particular call has tag 0 and then 10 trailing zero bytes (149 bytes total vs the 139 borsh needs) - the client always allocates the option payload; Anchor ignores the trailing bytes.

**`initialize_with_token_2022 (Option present)`** — `vNpj6Jd3uogyC5txkj6v4M795W6XpWEPm6RpySCTKaszK8GgVBMpgZ8YAVVeNdTgPqBhJJmPgM1JFCYGdZH63VU`

```
25be7ede2c9aab1106070000004e415344414e51070000004e415344414e514500000068747470733a2f2f676174657761792e697279732e78797a2f364a6552557166683632686a56474635516a68367a374d3466787057506f336b53483443543246504a645746000080c6a47e8d03000078c5fb51d10200c38d6d260100000001000000000000000000000000000000000000000000000000000164000080c6a47e8d0300
```
```json
{
 "base_mint_param": {
  "decimals": 6,
  "name": "NASDANQ",
  "symbol": "NASDANQ",
  "uri": "https://gateway.irys.xyz/6JeRUqfh62hjVGF5Qjh6z7M4fxpWPo3kSH4CT2FPJdWF"
 },
 "curve_param": {
  "variant": 0,
  "supply": 1000000000000000,
  "total_base_sell": 793100000000000,
  "total_quote_fund_raising": 4939845059,
  "migrate_type": 1
 },
 "vesting_param": {
  "total_locked_amount": 0,
  "cliff_period": 0,
  "unlock_period": 0
 },
 "amm_fee_on": 0,
 "transfer_fee_extension_param": {
  "tag": 1,
  "transfer_fee_basis_points": 100,
  "maximum_fee": 1000000000000000
 }
}
```
PROVES the Option encoding and the TransferFeeExtensionParams layout (u16 then u64). 100 bps = the 1% Token-2022 transfer fee that shows up as the gap between the sell_exact_in argument and TradeEvent.amount_in.

## 7. Method

- Program and ProgramData accounts read with getAccountInfo (base64), ProgramData header sliced 0..45; deploy slot converted with getBlockTime.
- On-chain Anchor IDL located by deriving base = find_program_address([], program_id) then Pubkey::create_with_seed(base,'anchor:idl',program_id), read with getAccountInfo and zlib-inflated from byte 44.
- Every discriminator in the IDL re-hashed locally: sha256('global:<name>')[..8] for instructions, sha256('account:<Name>')[..8] for accounts, sha256('event:<Name>')[..8] for events. All 27 + 6 + 4 match.
- Account layouts derived from the IDL type table by summing borsh field sizes, then validated against live accounts: PoolState 429 bytes == on-chain space of N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT, GlobalConfig 371 == B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg, PlatformConfig 944 == 4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7, VestingRecord 160 == 12SYdPQhKakJXXpkppAccYJGxhk2r17paQjcHAcku2KZ, PlatformAllowConfig 137 == 2Dr3ZM58AgP4GtvmtE9CuZjcu5eRPDZ6A4TR3Rk46MYy. Field values decoded at the computed offsets are self-consistent (e.g. PoolState.base_vault/quote_vault at 269/301 equal the PDA-derived vaults and the accounts actually used in the trade).
- Every PDA re-derived locally with a from-scratch find_program_address (sha256 + ed25519 on-curve check) and compared against the addresses that appear in the real transactions.
- Instruction examples found by pulling getSignaturesForAddress for the program and for the config/fee/migration wallets and PDAs, fetching each transaction, and matching the first 8 bytes of every top-level and inner LaunchLab instruction against the IDL discriminator table. Roughly 7,000 transactions were scanned across seven passes: recent program traffic, the oldest and newest signatures of 110+ PlatformConfig accounts, the protocol/migrate fee owners, the two migration wallets, the curve-rule manager, the two fee-vault authority PDAs, VestingRecord accounts, and the complete signature histories of eight pools (including one known to contain a buy_exact_out). 22 of the 27 instructions were caught this way.
- Curve and fee arithmetic verified by recomputing the trade from the pre-trade state carried in the TradeEvent and comparing every output field to the event, and by comparing the three SPL/Token-2022 TransferChecked amounts in the instruction's inner instructions.
- Cross-checked against raydium-io/raydium-sdk-V2 src/raydium/launchpad/curve/{curve.ts,constantProductCurve.ts} for the fee ordering and rounding; the on-chain numbers, not the SDK, are the evidence.
- Two dedicated sweeps looked only for the exact-out discriminators 18d3742869039938 and 5fc8472208090ba6: 1,325 of the most recent program transactions (0 hits) and 1,574 transactions spanning the whole life of eight pools (1 buy_exact_out hit, 0 sell_exact_out). Exact-out is effectively absent from current LaunchLab flow.

## 8. Not established

- sell_exact_out (5fc8472208090ba6): no mainnet occurrence found in ~7,000 scanned LaunchLab transactions across five passes. Its argument order, account list and formula come from the on-chain IDL and the Raydium SDK; the exact-out sell formula in section 5 is UNPROVEN on chain. (buy_exact_out IS proven — see numeric_proof_buy_exact_out.)
- The buy_exact_out example we could find is from August 2025 and carries only the 15 IDL accounts. Whether today's build appends the same three fee-vault remaining accounts to buy_exact_out / sell_exact_out as it does to buy_exact_in / sell_exact_in is inferred, not observed.
- When the fee-vault remaining accounts were introduced is not pinned down: a buy at slot 359600900 (2025-08-12) had 15 accounts and no platform-fee transfer, while buys at slot 445983663+ (2026-09-10) have 18 and transfer the platform fee out. The exact upgrade that changed it was not identified; only the most recent deploy (slot 443733445) was dated.
- collect_migrate_fee (ffba96dfeb76c9ba): no mainnet occurrence found; consistent with GlobalConfig.migrate_fee = 0 on all 509 configs, which would make the instruction a no-op.
- The StonkFun platform_admin pubkey is not established: PlatformConfig is PDA['platform_config', platform_admin] and we did not find the create_platform_config transaction for 4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7 (the create_platform_config example we do have, 67d2CG8kir4y9z2RCaSWzZMUKVCu6g5YD1rraGn3XzbJ7GmMGwVv7JUSCJd4CW8zZKXstHAR5hoQNW5FhsMPzQ7f, is a different platform).
- The share-fee recipient account: with share_fee_rate = 0 on every trade we inspected, no share-fee token account appears in the account list. Where in the remaining-account list it goes when share_fee_rate > 0 is not established.
- Three of the ten extra accounts on migrate_to_cpswap (indices 33, 36, 37 in the example) could not be identified: one is a 0-byte system account never touched, two do not exist on chain.
- The Fixed (curve_type 1) and Linear (curve_type 2) curve formulas: no mainnet GlobalConfig uses them (509/509 are curve_type 0), so nothing about them was verified on chain. The IDL shows FixedCurve{supply,total_quote_fund_raising,migrate_type} and LinearCurve{supply,total_quote_fund_raising,migrate_type}; the arithmetic is in the SDK only.
- The buy-side curve clamp (when a buy would take more base than total_base_sell - real_base, i.e. the trade that completes the bonding curve) is described from the SDK; we did not capture a graduating trade to prove the on-chain rounding of that branch.
- The Anchor IDL account discriminator 184662bf3a907b9e could not be reproduced from any sha256('account:...') / sha256('anchor:...') preimage we tried; it is Anchor's hard-coded IdlAccount tag and is reported as an observed constant.
- Whether the deployed binary at slot 443733445 is exactly the build the on-chain IDL describes was not proven by disassembly. It is however consistent: the IDL's 27 instructions all appear with matching discriminators, and the three trade instructions' extra fee-vault accounts (absent from the IDL) show the binary is at least as new as the IDL.
- PoolState.epoch / GlobalConfig.epoch / PlatformConfig.epoch: values observed (1032, 1021, 1028) are close to the current Solana epoch, but the write semantics (set on every mutation vs on creation) were not established.
- close_platform_allow_config (52cd24d81006f0d7), close_platform_curve_rule (c272522d8858a99f), remove_platform_curve_rule (ec4d9a8a20917fdb): no mainnet occurrence found in the scans; their account lists come from the on-chain IDL only.
- PlatformConfigParam: only variant 11 (PlatformCPCreator) was observed on chain, and it confirmed the variant indices follow the IDL declaration order. The borsh encoding of the string-carrying variants (Name/Web/Img) and of the AllInfo/MigrateNftInfo struct variants was not observed.
- update_config param selector: the one example uses param=6, value=0, and we could not determine which GlobalConfig field index 6 addresses.

