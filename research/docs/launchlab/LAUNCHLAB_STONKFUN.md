# Raydium LaunchLab / StonkFun — decoding and trading specification

**Compiled 2026-09-11.** Companion machine-readable file: [`launchlab_stonkfun.json`](launchlab_stonkfun.json).
Change plan for the scorer: [`SCORER_V4_PLAN.md`](SCORER_V4_PLAN.md).

This document is the synthesis of six mainnet passes done today. The underlying evidence lives in
[`LAUNCHLAB_PROGRAM.md`](LAUNCHLAB_PROGRAM.md) (the program),
[`STONKFUN.md`](STONKFUN.md) (the platform),
[`ROUTING.md`](ROUTING.md) (how trades reach the chain),
[`PRICING.md`](PRICING.md) (the quote assets' prices),
[`LIFECYCLE.md`](LIFECYCLE.md) (bonding, migration, depth, survival) and
[`SCORER_IMPACT.md`](SCORER_IMPACT.md) (what the crate would have to become), each with its own
`.json` twin and its own method and "not established" sections.

**Evidence rule.** Every discriminator, offset, account index and amount below was re-derived from a
mainnet signature or account fetched in these passes and is quoted with it. Every Anchor
discriminator was checked against `sha256("global:<name>")[..8]`, `sha256("account:<Name>")[..8]` or
`sha256("event:<Name>")[..8]`. Every PDA was re-derived locally with a from-scratch
`find_program_address` and matched byte for byte against the address the real transaction used.
Anything that could not be pinned to bytes says **not established**.

> **Revision 2 — 2026-09-11, after an adversarial verification pass.** Seven corrections were applied
> and each was re-derived from mainnet independently of the pass that reported it. Two were
> money-losing defects in the pre-confirmation contract (§4.2: a Jupiter side rule that silently
> inverts on circular routes; an embedded-CPI size that is a `0` sentinel), one was a missing branch
> in the curve at the single highest-value event on the venue (§2.6: the bonding-completion clamp,
> now **proven exact** on `7EeVJHfCCggzWnHAAkJSvrPYWGfxchMLfCNVXVfuuqjpynMcSVAweAgyhdtYsyGKvbSd3MbE4bdu73sBfC3V2za`),
> and the rest were framing errors that made recovery rates look better than they are (§4.3 now
> reports **correct / unavailable / silently wrong**, not a single availability number). The
> re-derivation drew its own 1,000-signature census — **window R**, slots 446,093,827–446,094,616,
> 906 successful, **902 trade legs, 20 distinct top-level programs, 138 pools, 57 quote mints** — and
> its own 45-second live `transactionSubscribe`. Every number tagged "(R)" below comes from it.
> **Headline scalars that did not reproduce out of sample are now quoted as ranges** (§3).

**The mission's prior decoding, re-verified.** `launchlab_buy_exact_in` with discriminator
`faea0d7bd59c13ec` and arguments `amount_in / minimum_amount_out / share_fee_rate` is **correct**.
The discriminator equals `sha256("global:buy_exact_in")[..8]`, and the reference trade
`2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`
settles to the unit under that layout (§2.6). Two corrections to the mission brief:

* **`56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p` is not the fee recipient.** It is
  `find_program_address(["platform_fee_vault_auth_seed"], LanMV9s…)` bump 255 — the program-global
  fee-vault *authority* shared by all 2,216 LaunchLab platforms. The 1.202867 SPYx landed in
  `F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57` = `PDA([4E876qZ…, SPYx])`, StonkFun's per-quote fee
  vault, which `56XVR…` owns.
* **The 1.0% is the platform fee, not a share fee.** `share_fee_rate` was `0` on the reference trade
  and `GlobalConfig.max_share_fee_rate` is `0` for SPYx. The 1.0% is `PlatformConfig.fee_rate = 10000`
  over a `1e6` denominator; the protocol takes a further 0.25%.

---

## 1. What StonkFun is, how it uses LaunchLab, and why our wallets moved there

### 1.1 StonkFun is not a program

It is **two `PlatformConfig` PDAs inside Raydium LaunchLab**, plus 768 `PlatformCurveRule` PDAs, plus
four wallets, plus a front end. Every launch and every trade is a direct instruction on
`LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`. There is no StonkFun program id to subscribe to; the
only on-chain marker is **account index 3 of every trade and every `initialize*` instruction**, and
`PoolState.platform_config` at byte offset 173 of the 429-byte account.

| | value |
|---|---|
| platform configs | `6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt` (23,104 pools) and `4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7` (6,232 pools) — byte-identical in every decoded field |
| account discriminator | `a04e8000f853e6a0` = `sha256("account:PlatformConfig")[..8]` ✓, 944 bytes |
| `name` / `web` | `StonkFun` / `https://www.stonkfun.xyz` |
| `platform_fee_wallet` = `platform_nft_wallet` = `platform_vesting_wallet` = `platform_cp_creator` | `5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG` |
| `fee_rate` | `10000` → **100 bps** |
| `creator_fee_rate` | `0` |
| `cpswap_config` | `CRRS5ieQmBrZjWhcj99JuGrT5tyuWDaGAXLXLFjbAtjQ` |
| `transfer_fee_extension_auth` | `5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD` — the wallet that can withdraw the withheld Token-2022 transfer fees |
| `restrict_curve_param` | `1` — the program *forces* every StonkFun launch to touch its quote asset's `PlatformCurveRule` PDA |
| `curve_rule_manager` | `2pMi1Sr8vnAR2GPKMHJsmgFY8Hc4cUVbmG5ARxLsRrvp` |

The two configs differ only in what they *permit*: `6BwHHDg3…` requires a Token-2022 transfer fee of
100 or 300 bps on the base mint, `4E876qZ…` requires none.

### 1.2 LaunchLab, the venue, is now StonkFun

In a 150-block census spread over 48 h (2026-09-09T04:18:34Z → 2026-09-11T04:18:34Z, 185,597
transactions, every top-level *and* inner instruction walked):

* **262 of 264** LaunchLab trade instructions were StonkFun — **99.2%** (95% CI 97.3–99.8%).
* **7 of 7** LaunchLab launches in a separate 400-consecutive-block scan were StonkFun.
* letsbonk.fun's config `FfYek5vEz23cMkWsdJwG2oa6EphsvXSHrGpdALN4g6W1`, which holds **1,036,158**
  lifetime LaunchLab pools — 35× StonkFun — contributed **zero** trades and zero launches.
* SOL-quoted volume comparison, the only unit-comparable one: StonkFun **3,255,124,220 lamports**
  against all other platforms **292,634,569** → **91.8%** share, ≈ 247 SOL/h.

Launches are an exact count, not a sample: because `restrict_curve_param = 1`, walking
`getSignaturesForAddress` over all 768 `PlatformCurveRule` PDAs enumerates every launch. That gives
**23,017 signatures** back to 2026-09-03T12:07:15Z, of which **9,072 launches in the 48 h window** —
**189/hour**, `6BwHHDg3…` 6,866 and `4E876qZ…` 2,206, across **182 distinct quote assets**, of which
**8,044 (88.7%) are non-SOL** ≈ **168 non-SOL launches/hour**.

### 1.3 The volume comparison against pump.fun Custom Pairs

Measured in the **same blocks**, so the two columns are directly comparable:

| | pump.fun bonding curve | StonkFun on LaunchLab |
|---|---:|---:|
| trade instructions in the 150-block census | 1,630 | 264 |
| ≈ trades/hour, all quotes | 123,614 | 20,021 |
| non-SOL-quoted share | 175 / 1,630 = **10.7%** (CI 9.3–12.3) | 255 / 262 = **97.3%** |
| **≈ non-SOL trades/hour** | **13,271** | **19,338** |
| ≈ creates/hour | 1,668 `create_v2` | **189** (exact, not sampled) |
| non-SOL creates/hour | not usable (1 of 22 in sample) | **168** (exact) |

**pump's curve is 6.2× bigger overall, but on non-SOL-quoted flow StonkFun carries ≈1.5× what pump
Custom Pairs does.** The scorer currently sees **neither**: it subscribes only to the pump program
*and* skips non-SOL quotes.

### 1.4 Why our wallets moved there

Three reasons, all measured.

1. **A stock-quoted StonkFun launch bonds 3.7× more often than a SOL-quoted one on the same
   launchpad.** `getProgramAccounts` over every `PoolState` (a census, not a sample):

   | population | pools | bonded (`status == 2`) | bond rate |
   |---|---:|---:|---:|
   | StonkFun LaunchLab, stock-quoted (27 quote mints) | **10,590** | **228** | **2.15%** |
   | StonkFun LaunchLab, SOL-quoted (matched control) | **2,911** | **17** | **0.58%** |
   | pump.fun Custom Pairs, all quotes | 6,484 | 99 | 1.53% |

   Same launchpad, same platform configs, same curve template, same creator pool — only the quote
   differs. The USD targets are near-identical ($8,728 median against 85 SOL = $8,477), so this is
   not a "smaller target" artefact. The age profiles of the two LaunchLab rows match to within a
   few hours, so it is not a censoring artefact either.
2. **The creator playbook the engine already knows transfers intact.** 45.8% of stock-quoted
   StonkFun creators sell inside 30 slots against 37.6% on the SOL control of the same launchpad
   (median first sell 20 slots = 7 s against 38 slots); a non-creator wallet trades in the create
   slot on 63.3% of launches against 65.6% on the control. pump Custom Pairs is a *different*
   population — 17.4% sell inside 30 slots, median first sell 162 slots, co-slot wallet on 15.1%.
   **The affiliated-run detector and the creator-pending-sell exit port to LaunchLab and do not port
   to pump Custom Pairs.**
3. **Deployment got cheap.** StonkFun moved new deployments onto LaunchLab around 2026-09-05/06 and
   the creator's total SOL debit on a non-SOL launch is now a median **0.015366 SOL** (p10 0.01149,
   p90 0.054484) — pure rent and fee, with **zero** protocol charge. The SOL-quoted case is a median
   1.738 SOL only because it is dominated by the dev buy.

The cost of the move, stated up front and developed in §6–§7: **the exit is tiny** (median bonded
stock-quoted pool absorbs **1.13 SOL at 5% slippage**) and **82.7% of StonkFun base mints carry a
Token-2022 transfer fee of 100 or 300 bps on every transfer in both directions.**

---

## 2. The LaunchLab decoding reference

Everything an implementer needs to decode a LaunchLab transaction is in this section.

### 2.1 Provenance

| | |
|---|---|
| program | `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` |
| loader | `BPFLoaderUpgradeab1e11111111111111111111111` |
| programdata | `D2QX47Tv2uhNNwFcnLCyJtLMZ4WGmc7eXxvyEmD6zNUh`, space 2,560,045 (45 B header + 2,560,000 B ELF) |
| last deploy | slot **443,733,445**, 2026-09-02T15:40:40Z |
| upgrade authority | `FytDrVzDybM1TwFQPGb8qaxZR7dBCzNeqT3vtQsceZQK` — **not immutable** |
| on-chain Anchor IDL | `E6wT2uNeoWUvDrwdch1R8ETsyewR1ZM4WAwsa5hLJK5Z` = `create_with_seed(base = find_program_address([], pid).0 = 9B63ZbNjSj5ZnBTn2V8kWcPLpFZW9RcD7rHGT6dumC8K, "anchor:idl", pid)`; layout `8 disc | 32 authority | u32 len=11551 | zlib(JSON, 75,879 B)`; metadata `raydium_launchpad 0.2.0`; **27 instructions, 6 accounts, 4 events** |
| published IDL | `raydium-io/raydium-idl/master/raydium_launchpad/raydium_launchpad.json` is **stale** — 25 instructions against 27 on chain, same version string. The on-chain IDL account is the authority used here. |
| program source | **not established** (raydium-io publishes raydium-clmm and amm_anchor, no launchpad program source) |

Because the upgrade authority is live and the binary was last deployed on 2026-09-02, **every
constant in this document is a snapshot.** A decoder must branch on observed payload lengths rather
than assume them (§2.7).

### 2.2 Program-level PDAs (all re-derived)

| PDA | seeds | address | bump |
|---|---|---|---|
| vault authority | `["vault_auth_seed"]` | `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` | 250 |
| event authority | `["__event_authority"]` | `2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` | 255 |
| creator fee vault authority | `["creator_fee_vault_auth_seed"]` | `9sHpTfmVpCfP2zexRNK6j38NBchMv1RWpdXPK5NEcZan` | 253 |
| platform fee vault authority | `["platform_fee_vault_auth_seed"]` | `56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p` | 255 |
| `GlobalConfig` | `["global_config", quote_mint, curve_type:u8, index:u16LE]` | verified `B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg` for (SPYx, 0, 0) | 247 |
| `PlatformConfig` | `["platform_config", platform_admin]` | seeds from the IDL; StonkFun's `platform_admin` **not established** | |
| `PoolState` | `["pool", base_mint, quote_mint]` | verified `N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT` | 249 |
| pool vault | `["pool_vault", pool_state, mint]` | verified base `9stDPuZ3Zu8sYESv6xuq1jt1dVhaLaJFB38MRwZ2Mq8K`, quote `GTTJMxhLaWsWVToMCckahSzMF9zCaBaKC8DJvw6VBY4G` | 255 / 255 |
| platform fee vault | `[platform_config, quote_mint]` — **no constant prefix seed** | verified 3×, incl. `F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57` | 255 |
| creator fee vault | `[pool_state.creator, quote_mint]` — **no constant prefix seed** | verified 3×, incl. `DmhPYgLY3HnAkMsmyK6gbe5En8dcCtc6WuBoRHbMxCc5` | |
| `VestingRecord` | `["pool_vesting", pool_state, beneficiary]` | verified `12SYdPQhKakJXXpkppAccYJGxhk2r17paQjcHAcku2KZ` | 255 |
| `PlatformAllowConfig` | `["platform_allow_config", platform_config, global_config]` | verified `2Dr3ZM58AgP4GtvmtE9CuZjcu5eRPDZ6A4TR3Rk46MYy` | 253 |
| `PlatformCurveRule` | `["platform_curve_rule", platform_config, global_config]` | verified `4Yv3zV8jKZQArLq6EthxGU3RfkNYVoLrLfs9g4gTvj9t` | 253 |

Note `PoolState.auth_bump = 250` is the **vault-authority** bump, not the pool's own (249).

### 2.3 Instruction table — all 27, all Anchor-verified

The "= sha256" column confirms the discriminator was *checked*, not assumed. "obs" is the number of
accounts seen on chain, which exceeds the IDL count on the trade instructions.

| instruction | discriminator | = sha256("global:name")[..8] | args (offsets into `data`) | IDL / obs accts | example signature |
|---|---|---|---|---|---|
| `buy_exact_in` | `faea0d7bd59c13ec` | ✓ | `8 amount_in:u64`, `16 minimum_amount_out:u64`, `24 share_fee_rate:u64` (32 B) | 15 / **18** | `5apKyvYFrjub6AfZvFVWn6qaZHg2sPGeVtpXjPc8XxRfukYn1myXVK4mwQxS4GtT1mkABCodS5C4t8Bw6DyA7asP` |
| `sell_exact_in` | `9527de9bd37c981a` | ✓ | `8 amount_in:u64`, `16 minimum_amount_out:u64`, `24 share_fee_rate:u64` (32 B) | 15 / **18** | `3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF` |
| `buy_exact_out` | `18d3742869039938` | ✓ | `8 amount_out:u64` **(BASE tokens)**, `16 maximum_amount_in:u64`, `24 share_fee_rate:u64` (32 B) | 15 / **18** | `211SWR2LrCPgNB9rcGgzZCp4Y8qERxvwRjPYyeowWFZQ6qu77oVe5JGM4FajtCZanPSbfii4aWL4q96jFWNh4i9Y` |
| `sell_exact_out` | `5fc8472208090ba6` | ✓ | `8 amount_out:u64`, `16 maximum_amount_in:u64`, `24 share_fee_rate:u64` | 15 / — | **none found** in ~7,000 scanned txs |
| `initialize` | `afaf6d1f0d989bed` | ✓ | `8 MintParams`, then `CurveParams`, `VestingParams` — borsh strings, **no fixed offsets past 8** | 18 / 18 | `3wpKiQCkLiX2cdYXd2Wd6Mk3ZkcLQf9YGGFobCFzY3Xbd3vLLcNmGbs3AKb9b4q4thYhYUThAWRukvnxRdpLKFWU` |
| `initialize_v2` | `4399af27da102620` | ✓ | + `AmmCreatorFeeOn` | 18 / 18 | `2pyLkGcyJF9LnDa9F8v8nhWPLjjz5bbCw5EYzNwpe4riLx13RDzhgFcpTXNDmYgiz27rXx1dBev6ATjYC4ziqbFZ` |
| `initialize_with_token_2022` | `25be7ede2c9aab11` | ✓ | + `Option<TransferFeeExtensionParams>` | 15 / **16** | `xhjEYKJRKXXkE1LFWQhxDz39U3kU6yrgEe4seVzGsfcWKUmzeiqJ49AHK3SvAQaPhZXUmC1Jst2jVM4eqBwLT2J` |
| `migrate_to_cpswap` | `885cc8671cda908c` | ✓ | none | 28 / **38** | `6rR2r2vpG11JP7TnCBixnNDLzEPRtUBM69kGJEMGpQxAxX3QBKqGDm9efiUHZga7DT88tdnfpvn71TY9DjajNYg` |
| `migrate_to_amm` | `cf52c091fecf91df` | ✓ | `8 base_lot_size:u64`, `16 quote_lot_size:u64`, `24 market_vault_signer_nonce:u8` | 32 / 32 | `29PSrVSuai1xMsw4VofWasCaHaLBpjpLVwcKko3TVxC8AV8grCm3rFDvsjC4vhFcghiPe6RJu16tqwPSBVUQ2k3K` |
| `claim_creator_fee` | `1a618acb84ab8dfc` | ✓ | none | 8 / 8 | `44K1jVvJvo1BWFrGyjjjwrk9bepXAybPRtUe784rPWruuMVQTdmkyV6GXHRemapkMjBGu8vXNg96K9L4eAMQB1N1` |
| `claim_platform_fee` | `9c27d0874ced3d48` | ✓ | none | 10 / 10 | `2z59VSzfTiLd65G9hMAy2rKdB8vxsYPmSMbMaoLtPDDBDbK4rJKtudqCWQzcyGGApnnaS945BtfqE9Ag2pRgdSrW` |
| `claim_platform_fee_from_vault` | `75f1c6a8f8da501d` | ✓ | none | 9 / 9 | `5zcE7d4o6zoRsy9nsLrpVQCesR1XkDTskAB33cpaYAMfCKa3vmfp81izos1acc5ZkUEYCpo61CUNoBEVBHqr4z35` |
| `claim_vested_token` | `3121681ebd9d4f23` | ✓ | none | 10 / 10 | `4Bc6qt3HWaT4a8W3RpeJt4yXvsoFqXMPnePhoxtrRQkk3Ex2t6FZFPeyZhYqbnW2U3yQmYMJqJnB1YWqwcpicwda` |
| `collect_fee` | `3cadf767045d8230` | ✓ | none | 8 / 8 | `3wGWkWdJXafXpncnCssmN41N9rxRZZSgc7uuk4FJoM4CWCpfNsq3TfrT1XX87WKe1YMrffd49niDF3YH775x66AM` |
| `collect_migrate_fee` | `ffba96dfeb76c9ba` | ✓ | none | 8 / — | none found (consistent with `migrate_fee = 0` on all 509 configs) |
| `create_config` | `c9cff3724b6f2fbd` | ✓ | `8 curve_type:u8`, `9 index:u16`, `11 migrate_fee:u64`, `19 trade_fee_rate:u64` | 8 / 8 | `4hqJuEciwS5vSgp7sBvaKxzX2D72B81zCJbcZF8HLvBNxy8G2fRTjrh7J4B7rszzBpW4h9AeBfXCuqWoPhhV9bFR` |
| `update_config` | `1d9efcbf0a53db63` | ✓ | `8 param:u8`, `9 value:u64` | 2 / 2 | same signature |
| `create_platform_config` | `b05ac4affd71dc14` | ✓ | `8 PlatformParams` (variable) | 8 / 8 | `67d2CG8kir4y9z2RCaSWzZMUKVCu6g5YD1rraGn3XzbJ7GmMGwVv7JUSCJd4CW8zZKXstHAR5hoQNW5FhsMPzQ7f` |
| `update_platform_config` | `c33c4c81922d438f` | ✓ | `8 param:PlatformConfigParam` | 2 / 2 | `3wLqSjDSUdXV3qiSXE6f5V76wVemSXfmKNMQUh51QnmUP5NeJVXdFDhwRwP85fKw87VvxjNvQv3qtACZ6RfRnvpe` |
| `create_platform_allow_config` | `4547a807d6fa6b66` | ✓ | none | 5 / 5 | `x2eHYk2P6rvBuBazNCJ2pUw3JnVqifnKiK6rThJYWwpE92uyFEh5nkMGPdiCbscEVM9RppQfHfB9K8nroXEJyXh` |
| `close_platform_allow_config` | `52cd24d81006f0d7` | ✓ | none | 4 / — | none found |
| `create_platform_curve_rule` | `9447b4887a903b15` | ✓ | none | 5 / 5 | `2MCfhwyM97cBzcKbyMhXdSxEQe67rADLZQghNP7rRsek8yx7cimjAP7XUWEmEnkRvLqEmKhUmhfC2yLzNrL5stn1` |
| `update_platform_curve_rule` | `5a64cec43675788b` | ✓ | `8 group_id:u16`, `10 constraints:Vec<ParamConstraint>` | 5 / 5 | same signature |
| `remove_platform_curve_rule` | `ec4d9a8a20917fdb` | ✓ | `8 group_id:u16` | 5 / — | none found |
| `close_platform_curve_rule` | `c272522d8858a99f` | ✓ | none | 4 / — | none found |
| `create_vesting_account` | `81b2020dd9ace6da` | ✓ | `8 share_amount:u64` | 5 / 5 | `37vSqC97goGKGRVFTUgW65H4yMFdfKPx14unMFHXxj8RYWGfbTZmCSsqAcNWVuvNB9e8ZRtvgFa62kpMeJWyA3Nx` |
| `create_platform_vesting_account` | `9247ad4562130f6a` | ✓ | none | 6 / 6 | `4Bc6qt3HWaT4a8W3RpeJt4yXvsoFqXMPnePhoxtrRQkk3Ex2t6FZFPeyZhYqbnW2U3yQmYMJqJnB1YWqwcpicwda` |

**What is actually on the wire.** Over 3,792 successful LaunchLab trade transactions in two windows:
`buy_exact_in` 1,882, `sell_exact_in` 1,747, `buy_exact_out` 174, `sell_exact_out` **0**,
`initialize_with_token_2022` 30, `claim_platform_fee_from_vault` 5, `migrate_to_cpswap` 1. Two
dedicated exact-out sweeps (1,325 recent program txs and 1,574 txs spanning eight pools' lifetimes)
found one `buy_exact_out` and zero `sell_exact_out`.

**`buy_exact_out` is a trap.** Its `u64 @8` is **base tokens received**, not quote spent. Evidence
`211SWR2LrCPgNB9rcGgzZCp4Y8qERxvwRjPYyeowWFZQ6qu77oVe5JGM4FajtCZanPSbfii4aWL4q96jFWNh4i9Y`:
data `18d3742869039938 eb368e5800000000 780c000000000000 0000000000000000` →
`amount_out = 1,485,715,179`, and the user's base token account gains **exactly 1,485,715,179**
(6 of 6 samples). A decoder that assumes `amount_in @8` reads a base figure as a quote figure on
4.6% of trades.

### 2.4 Trade account list — the 18 accounts, index by index

Identical for `buy_exact_in`, `sell_exact_in` and `buy_exact_out` as they appear today. Re-verified
index by index on `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`.

| # | account | S | W | derivation / what it is |
|---|---|---|---|---|
| 0 | `payer` | S | W | **the trader** |
| 1 | `authority` | | | `PDA["vault_auth_seed"]` = `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` — global, signs all vault transfers |
| 2 | `global_config` | | | `PDA["global_config", quote_mint, curve_type, index]` — carries `trade_fee_rate` |
| 3 | `platform_config` | | | **the platform marker**; `6BwHHDg3…` or `4E876qZ…` ⇒ StonkFun |
| 4 | `pool_state` | | W | `PDA["pool", base_mint, quote_mint]` |
| 5 | `user_base_token` | | W | |
| 6 | `user_quote_token` | | W | |
| 7 | `base_vault` | | W | `PDA["pool_vault", pool_state, base_mint]` |
| 8 | `quote_vault` | | W | `PDA["pool_vault", pool_state, quote_mint]` |
| 9 | `base_token_mint` | | | **the coin** |
| 10 | `quote_token_mint` | | | **the quote asset** — SPYx, NVDAx, STONK, wSOL, … |
| 11 | `base_token_program` | | | Tokenkeg or Token-2022 — **separate from 12** |
| 12 | `quote_token_program` | | | |
| 13 | `event_authority` | | | `PDA["__event_authority"]` = `2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` |
| 14 | `program` | | | `LanMV9s…` itself |
| 15 | `system_program` | | | **not in the IDL** |
| 16 | `platform_fee_vault` | | W | **not in the IDL** — `PDA[platform_config, quote_mint]` |
| 17 | `creator_fee_vault` | | W | **not in the IDL** — `PDA[pool_state.creator, quote_mint]` |

A `buy_exact_out` example from 2025-08-12 carries only the 15 IDL accounts and performs no platform
fee transfer. **When the three extra accounts were introduced is not established**; whether today's
build appends them to `sell_exact_out` is inferred, not observed.

### 2.5 Account layouts

**`PoolState` — `f7ede3f5d7c3de46` = `sha256("account:PoolState")[..8]` ✓, 429 bytes**

```
  8  u64  epoch
 16  u8   auth_bump        17 u8 status     18 u8 base_decimals   19 u8 quote_decimals   20 u8 migrate_type
 21  u64  supply                     29 u64 total_base_sell
 37  u64  virtual_base               45 u64 virtual_quote
 53  u64  real_base                  61 u64 real_quote
 69  u64  total_quote_fund_raising   77 u64 quote_protocol_fee
 85  u64  platform_fee               93 u64 migrate_fee
101  40B  VestingSchedule
141  pk   global_config   173 pk platform_config  205 pk base_mint  237 pk quote_mint
269  pk   base_vault      301 pk quote_vault      333 pk creator
365  u8   token_program_flag   366 u8 amm_creator_fee_on   367 u64 platform_vesting_share   375 [u8;54] padding
```

`status`: **0 = Fund, 1 = Migrate, 2 = Trade (migrated)**. `migrate_type`: 0 = `migrate_to_amm`
(OpenBook AMM), **1 = `migrate_to_cpswap`** (Raydium CPMM `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C`)
— 1 on all 10,590 stock-quoted StonkFun pools.

**`GlobalConfig` — `95089ccaa0fcb0d9` ✓, 371 bytes**

```
  8 u64 epoch        16 u8 curve_type   17 u16 index
 19 u64 migrate_fee  27 u64 trade_fee_rate        35 u64 max_share_fee_rate
 43 u64 min_base_supply             51 u64 max_lock_rate          59 u64 min_base_sell_rate
 67 u64 min_base_migrate_rate       75 u64 min_quote_fund_raising
 83 pk quote_mint   115 pk protocol_fee_owner   147 pk migrate_fee_owner
179 pk migrate_to_amm_wallet        211 pk migrate_to_cpswap_wallet
243 [u8;8] padding_alignment        251 [u64;15] padding
```

All **509** `GlobalConfig` accounts on mainnet carry `curve_type = 0`, `trade_fee_rate = 2500`,
`migrate_fee = 0`; **506 of 509** carry `max_share_fee_rate = 0` (wSOL's
`6s1xP3hpbAfFoNtUNF8mfHsjr2Bd97JxFJRWLbL6aHuX` has 10000). `protocol_fee_owner` =
`rayvTLcCMDs7P5tgpuoNA6ZYeLERegeCphdqLSgdKms`; `migrate_to_cpswap_wallet` =
`RAYpQbFNq9i3mu6cKpTKKRwwHFDeK5AuZz8xvxUrCgw`.

**`PlatformConfig` — `a04e8000f853e6a0` ✓, 944 bytes**

```
  8 u64 epoch     16 pk platform_fee_wallet   48 pk platform_nft_wallet
 80 u64 platform_scale   88 u64 creator_scale   96 u64 burn_scale   104 u64 fee_rate
112 [u8;64] name   176 [u8;256] web   432 [u8;256] img
688 pk cpswap_config     720 u64 creator_fee_rate   728 pk transfer_fee_extension_auth
760 pk platform_vesting_wallet   792 u64 platform_vesting_scale   800 pk platform_cp_creator
832 u8 restrict_global_config    833 u8 restrict_curve_param      834 pk curve_rule_manager
866 [u8;78] padding
```

**`PlatformCurveRule` — `0c147aa9f79b68ea` ✓, variable**: `8 bump:u8`, `9 version:u8`,
`10 platform_config:pk`, `42 global_config:pk`, `74 epoch:u64`, `82 [u64;8] padding`, then
`Vec<CurveRuleGroup>`.
**`PlatformAllowConfig` — `f839228adeeeba4b` ✓, 137 B**: `8 bump`, `9 platform_config`,
`41 global_config`, `73 [u64;8]`.
**`VestingRecord` — `6af3ddcde67e5553` ✓, 160 B**: `8 epoch`, `16 pool`, `48 beneficiary`,
`80 claimed_amount`, `88 token_share_amount`.

### 2.6 Fee model and curve maths, with the numeric proof

**Rate denominator is `1_000_000`.** A "rate" of 2500 is 25 bps.

| fee | rate source | StonkFun value | where it goes |
|---|---|---|---|
| `protocol_fee` | `GlobalConfig.trade_fee_rate` @27 | **2500 (25 bps)** | **not transferred** — stays in `quote_vault`, accounted in `PoolState.quote_protocol_fee` @77; swept by `collect_fee` |
| `platform_fee` | `PlatformConfig.fee_rate` @104 | **10000 (100 bps)** | transferred out of `quote_vault` inside the same instruction to `platform_fee_vault` = `PDA[platform_config, quote_mint]` |
| `creator_fee` | `PlatformConfig.creator_fee_rate` @720 | **0** | `creator_fee_vault` = `PDA[pool_state.creator, quote_mint]` |
| `share_fee` | the **third `u64` argument** of the instruction, capped by `GlobalConfig.max_share_fee_rate` @35 | **0** on every trade inspected | a caller-supplied token account |
| `migrate_fee` | `GlobalConfig.migrate_fee` @19 | **0** | |

Order of operations, reproduced to the unit on two real trades and cross-checked against
`raydium-sdk-V2 src/raydium/launchpad/curve/curve.ts`:

```
total_fee_rate = trade_fee_rate + platform_fee_rate + creator_fee_rate + share_fee_rate   (<= 1e6)
total_fee      = ceil(amount * total_fee_rate / 1e6)        # amount is the QUOTE-side amount
platform_fee   = floor(total_fee * platform_fee_rate / total_fee_rate)
share_fee      = floor(total_fee * share_fee_rate   / total_fee_rate)
creator_fee    = floor(total_fee * creator_fee_rate / total_fee_rate)
protocol_fee   = total_fee - platform_fee - share_fee - creator_fee    # absorbs all rounding dust
```

**Curve: constant product with virtual reserves, `curve_type = 0` on all 509 configs.**

> 🔴 **Read the variable names literally.** Every `amount_in` / `amount_out` below is
> **`event.amount_in` / `event.amount_out`** — the value in the `TradeEvent`, **not** the value in
> the instruction argument. The two differ whenever the mint on the transferred side carries a
> Token-2022 transfer fee, which is most of the tape: **510 of 902 legs (56.5%) in the
> 2026-09-11 re-verification census (slots 446,093,827–446,094,616) have
> `arg ≠ event`**, the gap being exactly the mint's fee — 403 legs at 101 bps (a 100 bps mint),
> 99 at 309 bps (a 300 bps mint), 5 at 50 bps, 1 at 20 bps, 2 on the exact-out side at 300 bps.
> §2.8 step 4 tells you to read the args; §2.8 step 6 then tells you to *replace* them. The args
> are for identity and for the caller's own limit price, never for the curve.

```
base_reserve  = virtual_base  - real_base_before
quote_reserve = virtual_quote + real_quote_before

buy_exact_in:   total_fee  = ceil(event.amount_in * total_fee_rate / 1e6)
                net_in     = event.amount_in - total_fee
                amount_out = floor(net_in * base_reserve / (quote_reserve + net_in))

                # 🔴 TERMINAL CLAMP — the bonding-curve completion branch. PROVEN ON CHAIN.
                remainder  = total_base_sell - real_base_before
                if amount_out > remainder:
                    amount_out = remainder                                    # fill exactly the rest
                    net_in     = ceil(quote_reserve * remainder / (base_reserve - remainder))
                    amount_in  = ceil(net_in * 1e6 / (1e6 - total_fee_rate))  # RE-DERIVED, exact-out path
                    total_fee  = amount_in - net_in
                    # and the program sets PoolState.status := 1 (Migrate)

                real_quote += net_in ;  real_base += amount_out

sell_exact_in:  gross_out  = floor(event.amount_in * quote_reserve / (base_reserve + event.amount_in))
                total_fee  = ceil(gross_out * total_fee_rate / 1e6)
                amount_out = gross_out - total_fee
                real_base -= event.amount_in ;  real_quote -= gross_out

buy_exact_out:  net_in     = ceil(quote_reserve * event.amount_out / (base_reserve - event.amount_out))
                amount_in  = ceil(net_in * 1e6 / (1e6 - total_fee_rate))
                total_fee  = amount_in - net_in
                # event.amount_out is the VAULT-SIDE GROSS. For a transfer-fee base mint it exceeds
                # the instruction's `amount_out` argument (what the user asked to RECEIVE) by
                # exactly the mint's fee. Feeding the argument in is wrong by that fee — see below.

sell_exact_out: gross_out  = ceil(event.amount_out * 1e6 / (1e6 - total_fee_rate))   # UNPROVEN on chain
                amount_in  = ceil(base_reserve * gross_out / (quote_reserve - gross_out))

spot price (quote raw per base raw) = (virtual_quote + real_quote) / (virtual_base - real_base)
```

#### Numeric proof — the terminal clamp (the graduating trade)

`7EeVJHfCCggzWnHAAkJSvrPYWGfxchMLfCNVXVfuuqjpynMcSVAweAgyhdtYsyGKvbSd3MbE4bdu73sBfC3V2za`,
slot 446,088,161, top-level `buy_exact_in`, 18 accounts, args `amount_in = 101,781,170`,
`minimum_amount_out = 785,169,000,000,000`, `share_fee_rate = 0`. Pool
`DZ5U98trJiEVeKBqDr3GFYVr8JGBkxwZtiMQuWRihZd3`, quote `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`
(USDC, 6 dp), base `82D6jv4NeRbeNXt6joxFTCUSdHFvwZrTJB3bGGmgy7ZM` (6 dp), platform_config
`FpKUW9vDSRPTByNu4MerR2SU4YPkJU9pLWQTnChGAW3h` (`fee_rate` @104 = **10000**, `creator_fee_rate` @720
= **5000**), global_config `8gj14w8vkNZjJTPak6e96Uf1sY438WKheH4s5dHyxiRw` (disc `95089ccaa0fcb0d9`,
`trade_fee_rate` @27 = **2500**) → `total_fee_rate = 17500`. **Not the 12500 StonkFun stack — this
platform charges a creator fee, which is why the rate must be read per pool and never assumed.**

`TradeEvent` (self-CPI body 139 B): `total_base_sell 793,100,000,000,000`,
`virtual_base 1,073,025,609,049,470`, `virtual_quote 35,295,121`, `real_base_before 0`,
`real_quote_before 0`, `amount_in 101,781,170`, `amount_out 793,100,000,000,000`,
`protocol_fee 254,453`, `platform_fee 1,017,812`, `creator_fee 508,906`, `share_fee 0`,
`real_base_after 793,100,000,000,000`, `real_quote_after 99,999,999`, `trade_direction 0`,
**`pool_status 1` (Migrate)**, `exact_in true`.

```
unclamped:  total_fee = ceil(101,781,170*17500/1e6) = 1,781,171 ; net_in = 99,999,999
            amount_out = floor(99,999,999 * 1,073,025,609,049,470 / 135,295,120)
                       = 793,100,001,182,018        ← 1,182,018 units TOO HIGH
clamped:    remainder  = 793,100,000,000,000 - 0 = 793,100,000,000,000
            amount_out = 793,100,000,000,000                                  ✔ chain
            net_in     = ceil(35,295,121 * 793,100,000,000,000
                               / (1,073,025,609,049,470 - 793,100,000,000,000)) = 99,999,999  ✔
            amount_in  = ceil(99,999,999 * 1e6 / (1e6 - 17500)) = 101,781,170               ✔ chain
            total_fee  = 1,781,171 → platform 1,017,812 ✔  creator 508,906 ✔  protocol 254,453 ✔
            real_base_after  = 793,100,000,000,000 ✔     real_quote_after = 99,999,999 ✔
```

**EXACT to the unit on every field.** Cross-checked against the account: `PoolState`
`DZ5U98tr…` (429 B, disc `f7ede3f5d7c3de46`) has `real_base @53 = total_base_sell @29 =
793,100,000,000,000`, `quote_protocol_fee @77 = 254,453`, `total_quote_fund_raising @69 =
100,000,000` against `real_quote @61 = 99,999,999` — **the raise target is missed by one unit and the
curve still graduates, because completion is tested on the base side, not the quote side.**

**This branch is also the graduation detector.** `pool_status` in the event goes `0 → 1` on exactly
this trade and on no other. A scorer that wants to know "is this the trade that bonds the coin"
does not need the account: it is in the event body at offset 137 (self-CPI) / 145 (`Program data:`).

**How often does the branch fire?** Once in the 902-leg re-verification census: **0** (every leg had
`pool_status 0` after). The other 902 of 902 reproduce EXACTLY under the unclamped formulas —
428 `buy_exact_in`, 472 `sell_exact_in`, 2 `buy_exact_out`, every one of `amount_out`,
`protocol_fee`, `platform_fee`, `creator_fee`, `share_fee`, `real_base_after`, `real_quote_after`
matching to the unit, with the fee rate solved from the event itself
(`total_fee = protocol + platform + creator + share`) and never assumed. **The formula is right
everywhere except this one branch, and this one branch is the single highest-value event on the
venue.**

#### Numeric proof — the exact-out transfer-fee trap

`211SWR2LrCPgNB9rcGgzZCp4Y8qERxvwRjPYyeowWFZQ6qu77oVe5JGM4FajtCZanPSbfii4aWL4q96jFWNh4i9Y`,
slot 445,985,151, top-level `buy_exact_out`, 18 accounts, args `amount_out = 1,485,715,179`,
`maximum_amount_in = 3,192`, `share_fee_rate = 0`. Base `EwP9Eq6sbcBg366udgF1w6JoHw3yiBt38pKxdoQLJ2dQ`
(Token-2022, `TransferFeeConfig` ext type 1: older **300 bps**, newer **300 bps**, withdraw authority
`5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD`). `TradeEvent`: `amount_out 1,531,665,133`,
`amount_in 2,902`, `base_reserve 657,229,678,054,311`, `quote_reserve 1,228,930,141`.

```
1,531,665,133 - ceil(1,531,665,133 * 300 / 10000) = 1,485,715,179   ← the argument, exactly
fed event.amount_out 1,531,665,133 : net_in 2,865, amount_in 2,902 ✔, platform 29 ✔, protocol 8 ✔,
                                     real_base_after 415,797,459,342,997 ✔, real_quote_after 476,216,189 ✔
fed the ARGUMENT  1,485,715,179 : net_in 2,779, amount_in 2,815   ← 3.0% LOW, silently
```

**Rounding matters.** Using `out = base_reserve - floor(k / (quote_reserve + net_in))` with
`k = base_reserve * quote_reserve` gives **one unit too high** on the reference trade. The program
uses `out = floor(net_in * base_reserve / (quote_reserve + net_in))`. Outputs floor, inputs ceil,
fees ceil, fee split floor.

#### Numeric proof — the mission's reference trade

`2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`,
slot 445,985,156, 2026-09-10T21:22:05Z. `buy_exact_in`, args `amount_in = 120,286,675`,
`minimum_amount_out = 128,258,386,015,722`, `share_fee_rate = 0`. Pool
`N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT` — WOLF `33YWY5A6cHd6tyS6NrjhAAZfVKYNtS9qgYXg4Gmxeptx`
(6 dp) against SPYx `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` (8 dp).
Rates: trade 2500, platform 10000, creator 0, share 0 → total 12500.

```
base_reserve  = 1,073,025,605,907,025 - 222,232,475,216,698 = 850,793,130,690,327
quote_reserve =           393,240,329 +           102,716,828 =         495,957,157
total_fee   = ceil(120,286,675 * 12500 / 1e6) = ceil(1,503,583.4375) = 1,503,584
net_in      = 120,286,675 - 1,503,584 = 118,783,091
amount_out  = floor(118,783,091 * 850,793,130,690,327 / 614,740,248) = 164,394,373,385,755
platform_fee = floor(1,503,584 * 10000/12500) = 1,202,867      protocol_fee = 1,503,584 - 1,202,867 = 300,717
real_base_after = 386,626,848,602,453      real_quote_after = 221,499,919
```

Observed on chain: `amount_out 164,394,373,385,755`, `protocol_fee 300,717`,
`platform_fee 1,202,867`, `creator_fee 0`, `share_fee 0`, `real_base_after 386,626,848,602,453`,
`real_quote_after 221,499,919`. **EXACT — every field to the unit.**

Inner transfers: `TransferChecked 120,286,675` user quote → `quote_vault`;
`TransferChecked 164,394,373,385,755` `base_vault` → user base;
`TransferChecked 1,202,867` `quote_vault` → `F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57`.
The 300,717 protocol fee is **not** transferred.

The same wallet's exit six slots later
(`468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD`,
`sell_exact_in` **as an inner instruction under its own router `GsaJ3Cw…` opcode `0x0c`**)
reproduces exactly the same way: `amount_out 128,613,121`, `protocol_fee 325,603`,
`platform_fee 1,302,412`. Round trip: paid 1.20286675 SPYx, received 1.28613121 SPYx for the
identical 164,394,373.385755 WOLF — **+6.92% gross in two seconds**, after a 1.25% round-trip fee
load. Two further proofs (`buy_exact_out` on an August-2025 build, `sell_exact_in` with a 1%
Token-2022 tax) are in [`LAUNCHLAB_PROGRAM.md`](LAUNCHLAB_PROGRAM.md) §5, both EXACT.

**Token-2022.** Curve amounts are measured **after** any transfer fee on the way in and **before** it
on the way out. On
`3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF` the
instruction argument `amount_in = 319,726,978,670` but `TradeEvent.amount_in = 316,529,708,883` —
exactly 1% less. **Always take the curve inputs from the event, never from the instruction
arguments.**

### 2.7 Events

Every event is emitted **twice** in the same instruction:

* **Anchor self-CPI (`emit_cpi!`)** — an inner instruction whose program is LaunchLab itself, with
  exactly one account (the event authority `2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr`), data =
  `8-byte CPI tag || 8-byte event discriminator || borsh body`. The CPI tag is
  **`e445a52e51cb9a1d`** = `sha256("anchor:event")[..8]` serialized little-endian — **the same tag
  pump.fun uses.**
* **`sol_log_data` (`emit!`)** — a `Program data: <base64>` log line, data = `8-byte event
  discriminator || borsh body`, no CPI tag.

| event | discriminator | = sha256("event:Name")[..8] | log size |
|---|---|---|---|
| `TradeEvent` | **`bddb7fd34ee661ee`** | ✓ | **147 B** |
| `PoolCreateEvent` | `97d7e20976a173ae` | ✓ | variable |
| `ClaimVestedEvent` | `15c2725778d3e220` | ✓ | 80 B |
| `CreateVestingEvent` | `96980bb334d2bf7d` | ✓ | 80 B |

> **The collision, stated plainly.** `sha256("event:TradeEvent")[..8] = bddb7fd34ee661ee` for
> **both** LaunchLab and pump.fun, and both use the same Anchor CPI tag. **An event decoder must
> dispatch on `(emitting program, event discriminator)`, never on the discriminator alone.** This is
> the highest-severity item in the scorer plan (§D1 of [`SCORER_V4_PLAN.md`](SCORER_V4_PLAN.md)).

**`TradeEvent` layout** (offsets into the `Program data:` payload; **add 8 for the self-CPI form**):

| offset | field | type |
|---|---|---|
| 8 | `pool_state` | pubkey |
| 40 | `total_base_sell` | u64 |
| 48 | `virtual_base` | u64 |
| 56 | `virtual_quote` | u64 |
| 64 | `real_base_before` | u64 |
| 72 | `real_quote_before` | u64 |
| 80 | `real_base_after` | u64 |
| 88 | `real_quote_after` | u64 |
| 96 | `amount_in` | u64 |
| 104 | `amount_out` | u64 |
| 112 | `protocol_fee` | u64 |
| 120 | `platform_fee` | u64 |
| 128 | `creator_fee` | u64 |
| 136 | `share_fee` | u64 |
| 144 | `trade_direction` | u8 — **0 = quote in / base out = BUY** |
| 145 | `pool_status` | u8 — 0 Fund / 1 Migrate / 2 Trade |
| 146 | `exact_in` | bool |

Decoded from the reference trade: `[793100000000000, 1073025605907025, 393240329,
222232475216698, 102716828, 386626848602453, 221499919, 120286675, 164394373385755, 300717,
1202867, 0, 0]`, direction 0, status 0, `exact_in` true.

**Legacy branch — mandatory.** An older build (observed on
`t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4`,
slot 359,600,900, 2025-08-12) emitted a **138-byte** log payload with **12** `u64`s — no
`creator_fee`, no `exact_in` — and emitted the event by **self-CPI only, with no `Program data:`
log at all**. Branch on payload length (147 log / 155 self-CPI = current; 138 / 130 = legacy) and
**reject anything else with a counter**; never best-effort.

**`PoolCreateEvent`** is *not* fixed size: `pool_state @8`, `creator @40`, `config @72`, then
`MintParams{decimals, name, symbol, uri}` with borsh strings, then `CurveParams`, `VestingParams`,
`AmmCreatorFeeOn`. Only offsets 8 / 40 / 72 / 104 (decimals) are fixed. **It carries no base mint
and no virtual reserves** — the base mint is an `initialize*` account, and the derivation of
`virtual_base` / `virtual_quote` from the curve params is **not established**.

### 2.8 The ten-step recipe

Given one transaction:

1. Build the **full key list**: `message.accountKeys` ++ `meta.loadedAddresses.writable` ++
   `meta.loadedAddresses.readonly`. **82–92% of LaunchLab trade transactions use an ALT** (823 of 897
   = 91.8% in the 2026-09-11 census; 88.1% in the original two-window census) and on every router but
   the target's own, the LaunchLab program id itself is ALT-loaded, so nothing works without this.
   Measured directly: the program id is **absent from `message.accountKeys`** in 192 of a random 250
   census trade transactions (**76.8%**) and in 207 of 244 live `transactionSubscribe` frames
   (**84.8%**, §3.2). **An unresolved ALT must raise its own `alt_unresolved` failure counter and
   must never be folded into "not a LaunchLab transaction" (§4.4).**
2. Walk **every** instruction — top level *and* every inner group. **71%–92% of LaunchLab trade legs
   are inner instructions**, depending on the window (§3: 82.4% in window R, 84.4% pooled over the
   original census, 92.3% in the verifier's window). **Plan for 92%.**
3. Keep the instruction if its resolved program is `LanMV9s…` **and** its first 8 bytes are one of
   `faea0d7bd59c13ec` / `9527de9bd37c981a` / `18d3742869039938` / `5fc8472208090ba6`. Filtering on
   "the program id appears in the key list" admits a flood of arb spam (§3.3).
4. Read the args at offsets 8 / 16 / 24 — remembering that `buy_exact_out`'s `@8` is **base**.
   **These are identity and limit-price only.** They are the caller's pre-transfer-fee numbers and
   differ from the curve inputs on 56.5% of legs (§2.6). Do not feed them to the curve.
5. Read identity from the account list: `payer = [0]`, `platform_config = [3]`, `pool = [4]`,
   `base_mint = [9]`, `quote_mint = [10]`, `base_token_program = [11]`,
   `quote_token_program = [12]`.
6. Find the sibling self-CPI: an inner instruction of the same group whose program is `LanMV9s…`,
   one account (the event authority), data beginning `e445a52e51cb9a1d bddb7fd34ee661ee`. Branch on
   body length. **The event, not the arguments, carries the true curve inputs.**
7. Derive reserves: `base_reserve = virtual_base - real_base_before`,
   `quote_reserve = virtual_quote + real_quote_before` for *reproducing this trade*; use the
   `*_after` pair as the state the **next** trade will price against.
7b. **Check the terminal clamp before you believe the unclamped formula.** If
   `amount_out > total_base_sell - real_base_before`, the program filled exactly
   `total_base_sell - real_base_before` and re-derived `net_in` through the exact-out path
   (§2.6). The same trade sets `pool_status := 1` in the event body, so **the clamp branch and the
   graduation flag are the same event** — this is the trade a sniping strategy is sizing, and the
   unclamped formula overstates its fill (by 1,182,018 base units on
   `7EeVJHfCC…`).
8. Derive side from `trade_direction` @144, not from argument names — `amount_in` / `amount_out`
   swap roles with the direction.
9. Read `quote_decimals` and `base_decimals` from `PoolState` (@19, @18) — **never assume 9**;
   measured 5, 6, 8, 9 and 11 across the allowlist.
10. Read the base mint's Token-2022 `TransferFeeConfig` (extension type 1) before computing anything
    about what a trader actually received. 82.7% of StonkFun mints have one.

---

## 3. Does LaunchLab execute at the top level, as pump.fun mostly does?

**No — and the share is not a constant, so do not carry a single number out of this section.**
Across four independently drawn windows the top-level share of LaunchLab trade legs is
**7.7% – 29.3%**, and *within* one 316-second window it moves between **4.6% and 30.7%** from minute
to minute. The structural fact that survives every draw is the one that matters: **the large
majority of LaunchLab trades are inner instructions under a router, and therefore the decoder must
be instruction-level, not top-level-program-level.** Every percentage derived from a top-level share
downstream (§4.3's buy recoverability in particular) must be quoted as a range, not a point.

| window | slots | drawn by | trade legs | top-level |
|---|---|---|---:|---:|
| A (original census, quiet) | 446,060,801 – 446,061,726 | this document | 2,592 | **9.18%** |
| B (original census, burst, *selected because it contains the target's trade*) | 445,984,819 – 445,985,156 | this document | 1,200 | **29.33%** |
| V (verifier, independent) | 446,088,128 – 446,088,489 | verification pass | 866 | **7.74%** |
| R (re-verification, independent, 2026-09-11) | 446,093,827 – 446,094,616 | this pass | 902 | **17.63%** |

**The pooled 15.56% previously printed here was a weighted average of A and B.** B was selected
because it contains the target's own trade and is a burst; pooling 2,592 quiet legs with 1,200 burst
legs overweights the burst roughly 3× relative to its share of ordinary time. Window R was drawn
with no reference to the target and lands at 17.6%, above the pooled figure; window V, drawn the
same way, lands at 7.7%. **The regime story ("quiet ≈ 9%, burst ≈ 29%") is a hypothesis with four
observations, and it does not survive a density test:** legs per slot were A 2.80, V 2.40, R 1.14,
B 3.56, which is not monotone in the top-level share. Treat the share as a random variable.

**Its variance, measured.** Window R split into 100-slot buckets with ≥20 legs (8 buckets): top-level
share 4.6%, 12.7%, 15.5%, 19.1%, 19.3%, 23.1%, 23.6%, 30.7% — mean **18.6%**, population sd
**7.4 pp**. Binomial sd at the mean bucket size (113 legs) would be 3.6 pp, so the **design effect is
≈ 4.2**: the process is over-dispersed by a factor of four against independent sampling. **Any future
claim about this share needs ≈ 3,000 legs per cell for a ±3 pp answer at 95%** (§ "The week-long
study" in [`SCORER_V4_PLAN.md`](SCORER_V4_PLAN.md)). Every n < 1,000 census in this document is a
shape measurement, not a rate measurement.

### 3.1 The measurement

Two disjoint windows, every successful signature fetched:

| window | slots | UTC | sigs pulled | `err == null` | fetched | carried a trade |
|---|---|---|---:|---:|---:|---:|
| **A** (quiet) | 446,060,801 – 446,061,726 | 2026-09-11 04:00:54 → 04:05:49 | 4,000 | 3,578 (89.5%) | 2,600 | 2,592 |
| **B** (burst, contains the target's own trade) | 445,984,819 – 445,985,156 | 2026-09-10 21:20:20 → 21:22:05 | 7,000 | 1,218 (17.4%) | 1,200 | 1,200 |

**3,792 successful transactions carrying a LaunchLab trade instruction.** Attribution is to the
program of the *top-level* instruction under which the trade executes.

| rank | top-level program | n | share | window A | window B | buys | sells | uses an ALT |
|---|---|---:|---:|---:|---:|---:|---:|---|
| 1 | `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` — **Axiom** | 1,782 | **46.99%** | 46.64% | 47.75% | 924 | 858 | 1,782/1,782 |
| 2 | *(none)* — **top-level LaunchLab** | 590 | **15.56%** | 9.18% | 29.33% | 113 + 174 exact-out | 303 | 200/590 |
| 3 | `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` — **Jupiter v6** | 579 | **15.27%** | 18.21% | 8.92% | 298 | 281 | 525/579 |
| 4 | `DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH` — **DFlow** | 303 | 7.99% | 10.42% | 2.75% | 181 | 122 | 303/303 |
| 5 | `GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1` — **GMGN** | 195 | 5.14% | 5.79% | 3.75% | 103 | 92 | 195/195 |
| 6 | `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` — **Padre** | 113 | 2.98% | 2.62% | 3.75% | 113 | 0 | 113/113 |
| 7 | `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` — name not established (an OKX-side filler) | 101 | 2.66% | 3.67% | 0.50% | 59 | 42 | 101/101 |
| 8–15 | `G7MVcM9Y…` 17, `BhXyRawr…` 16, `J7pourVw…` 15, `MaestroAA…` 13, `DDDDUigG…` 12, `b1oomGGq…` 9, `DJtncJgd…` 9, `4KRSet9Y…` 9 | 100 | 2.64% | | | | | |
| 16 | `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` — **the target's own router** | 7 | 0.18% | 0.27% | 0% | 0 | 7 | 0/7 |
| 17–24 | tail, ≤ 6 each | 22 | 0.58% | | | | | |

Nesting depth: 2,359 of 2,360 inner trade instructions in window A are at `stackHeight = 2` (a
direct CPI from the top-level router); one is at 3.

**Window R, re-verified 2026-09-11, drawn without reference to the target.**
`getSignaturesForAddress(LanMV9s…, limit 1000)` → slots 446,093,827 – 446,094,616 (≈ 316 s),
**906 of 1,000 `err == null` (90.6%)**, 906 fetched, **897 carried a trade instruction**, **902 trade
legs**. Router shares, same attribution rule:

| top-level program | n | share (R) | share (A+B) |
|---|---:|---:|---:|
| `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` Axiom | 382 | 42.35% | 46.99% |
| *(none)* top-level LaunchLab | 159 | **17.63%** | 15.56% |
| `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` Jupiter | 128 | 14.19% | 15.27% |
| `DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH` DFlow | 68 | 7.54% | 7.99% |
| `GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1` GMGN | 67 | 7.43% | 5.14% |
| `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` | 18 | 2.00% | 2.66% |
| `J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd` | 17 | 1.88% | 0.40% |
| `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` Padre | 15 | 1.66% | 2.98% |
| tail (13 further programs, ≤ 7 each) | 48 | 5.32% | |

Nesting: **741 legs at `stackHeight = 2`, 2 at 3**, 159 top-level — the shape reproduces.
Instruction mix: `sell_exact_in` 472, `buy_exact_in` 428, **`buy_exact_out` 2 (0.22%)**,
`sell_exact_out` 0. (Window A+B reported 4.6% `buy_exact_out`; R says 0.22%. **`buy_exact_out` is
rare and its rate is not established** — the two measurements differ by 20×.) ALT use **823 of 897
trade transactions = 91.8%**, 336 distinct tables, 1,827 references. Quote-asset mix: **57 distinct
quote mints over 138 pools**, of which **wSOL is 21 of 902 legs = 2.3%** and xStocks (`Xs…`-prefixed
mints) are **493 of 902 = 54.7%**. Platform configs: `6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt`
889, `4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7` 12, `3om3BermKeuUVXEbtktzkiuPh4mY5fn1c8cNh1TR3DUj` 1.

**Routers that are on pump.fun and are absent from LaunchLab** — zero occurrences anywhere in the
key lists of all 3,800 census transactions: OKX (`6m2CDdhR…`, `okxDEXFc…`), pump mobile
(`6Vo3245e…`), **the target's pump router `3hGfVcg8…`**, Mayhem (`MAyhSmzX…`), Photon
(`BSfD6SHZ…`), Trojan (`AKbotMAG…`), BullX (`H9JwZmZq…`). All seven appear on pump in the same
period, so this is a real routing fact. **The target keeps two routers and uses only `GsaJ3Cw…` on
LaunchLab.**

### 3.2 What that means for a pre-confirmation strategy

1. **`accountInclude = [LanMV9s…]` is necessary and sufficient to *see* the flow, and this is now
   measured, not asserted.** Own subscription, 2026-09-11, `atlas-mainnet.helius-rpc.com`,
   `transactionSubscribe` with `accountInclude = [LanMV9s…]`, `commitment: processed`,
   `encoding: base64`, `transactionDetails: full`, `failed: false`, `vote: false`, 45 s:
   **244 transaction frames, of which 207 (84.8%) carry the LaunchLab program id *only* in
   `meta.loadedAddresses`** — absent from `message.accountKeys` entirely. **Helius matches
   ALT-resolved keys**, so the filter sees the routed flow, which is most of it. All **244 of 244**
   frames carried a real LaunchLab trade instruction (`failed:false` removes the arb spam of §3.3).
   Volume: 4.25 MB / 45 s = **340 MB/h ≈ 6,800 credits/h** at `CREDITS_PER_MB = 20`;
   **5.4 notifications/s**. But a **top-level-program filter would see between one trade in three and
   one in thirteen** (§3). The decoder must be instruction-level.
2. **An ALT cache is a hard prerequisite,** not an optimisation. 823 of 897 (91.8%) of window-R trade
   transactions and 3,341 of 3,792 (88.1%) of the original census use at least one ALT, and on every
   router but `GsaJ3Cw…` the LaunchLab program id that anchors the account block is itself
   ALT-loaded — absent from `message.accountKeys` in 76.8% of a random 250 census transactions and
   84.8% of live frames. An unresolved v0 message gives you the router's data bytes and nothing
   else, **and that outcome is indistinguishable from "not a LaunchLab transaction" unless it is
   counted separately** (§4.4).
3. **The top-level share is a random variable, not a regime constant.** 9.2% / 29.3% / 7.7% / 17.6%
   across four windows and 4.6%–30.7% between minutes inside one of them (§3). The burst hypothesis
   — that snipers firing raw `buy_exact_in` at a hot pool raise the share exactly when we care — is
   consistent with window B but **is not supported by the density ordering across all four windows**,
   and window R (the least dense) has the second-highest share. Plan for the *low* end: assume the
   routed path is the normal one and treat a decodable top-level trigger as a bonus.
4. **The target is the exception on buys.** Every landed LaunchLab entry of
   `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG` is a **top-level `buy_exact_in`** on a durable
   nonce, so its own buys are fully readable pre-execution; its sells go through `GsaJ3Cw… 0x0c`
   and are not.

### 3.3 The failed traffic

`transactionSubscribe` with `failed:false` hides this; a shred or `processed` feed does not.

* **Window A** (422 failures / 4,000, 10.6%): 129 top-level LaunchLab, 53 Axiom, 24 Jupiter, and 184
  that never reach a LaunchLab instruction.
* **Window B** (1,500 failures sampled of 5,782, ≥ 82% failure rate): **1,229 are
  `EZjW2mg3yjQ8Xv6SQp4U3jn7HRbM9Y3NBTzPgh32komh` aborting with `Custom(7)` before any CPI** and 208
  are `3pKoJtQNiAfmZdxQ2iVNDwcmwVPUa9uN5HM6HzpywDcQ` aborting with `Custom(3)`. Both are atomic-arb
  bots that list the LaunchLab program via an ALT and bail on no-profit. **They are not trades.**
  Genuine failed LaunchLab trades in window B: 219.

**Filter on "a LaunchLab trade discriminator is actually present in some instruction", not on "the
program id is in the account list".** In a burst, > 80% of signatures mentioning the program are
arb spam.

---

## 4. The pre-confirmation decoding contract

The question: **given only the raw transaction bytes before execution, can we determine pool, base
mint, quote mint, side and size?**

### 4.1 What is free and what is not

| field | source | cost |
|---|---|---|
| top-level program ids | `message.instructions[i].programIdIndex` → static key | free |
| per-instruction account **indices** | `message.instructions[i].accounts` | free |
| the **keys** those indices resolve to | static keys, *or* an ALT entry | **ALT resolution required** |
| instruction data | `message.instructions[i].data` | free |

Provenance of the three identity fields over the census:

| router | `pool_state` | `base_mint` | `quote_mint` |
|---|---|---|---|
| Axiom (n=1,782) | static 1,782 | static 1,782 | **ALT 1,782** |
| Jupiter (n=579) | static 578 / ALT 1 | static 578 / ALT 1 | ALT 505 / static 74 |
| top-level (n=420 sampled) | static 420 | static 420 | ALT 171 / static 249 |
| DFlow (n=303) | static 303 | static 303 | ALT 299 / static 4 |
| GMGN (n=195) | static 195 | static 195 | ALT 146 / static 49 |
| Padre (n=113) | static 113 | static 113 | ALT 112 / static 1 |
| proVF4p (n=99) | **ALT 96** / static 3 | **ALT 96** / static 3 | ALT 98 / static 1 |
| GsaJ3 (n=7) | static 7 | static 7 | static 7 |

Pool and base mint are static keys almost everywhere; **the quote mint is usually ALT-loaded**; the
program id that anchors the block is essentially always ALT-loaded.

### 4.2 The `q` rule and the per-route table

**`q` = the LOWEST index in the top-level instruction's resolved account array whose key is
`LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`.** The word "lowest" is load-bearing: **Axiom and
Jupiter put the program id in the array twice, always exactly 15 apart**, and every offset in the
table below is wrong by 15 if an implementer takes the last occurrence. Measured over window R:
Axiom **382 of 382** legs have exactly two occurrences, gap 15 — positions (5,20)×211, (36,51)×100,
(38,53)×18, (31,46)×13, (67,82)×11, …; Jupiter **128 of 128**, gap 15 — (11,26)×48, (9,24)×30,
(10,25)×9, (38,53)×9, (30,45)×5, …. Every other router shows exactly one occurrence. **The second
occurrence at `q+15` is a free sanity check** (it is LaunchLab account index 14, the program itself,
inside a verbatim 18-account block starting at `q+1`). **`n` LaunchLab hops in one route produce
`2n` occurrences** on those two routers; pair them with the inner legs in ascending index order.

`ta` = that resolved account array.

| route | pool | base mint | quote mint | side | size | verified n |
|---|---|---|---|---|---|---:|
| **top-level LaunchLab** | `accounts[4]` | `accounts[9]` | `accounts[10]` | **discriminator** `data[0..8]` | `u64 @8` — exact quote (`*_exact_in`) or **base-out** (`buy_exact_out`); **pre-transfer-fee, see §2.6** | 590 + 159 |
| **Axiom** opcode `0x00` | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | **`data[17]`**, 1 = sell — 1,782/1,782 and 382/382 | sell `u64 @1` = an **UPPER BOUND**, not the size — exact on 208/211 (R) and 839/851 (A+B), clamped to wallet balance on the rest; **buy: NOT AVAILABLE** — `@1` is the SOL budget (0/922) | 1,782 + 382 |
| **Jupiter `route_v2`** `bb64facc31c4af14` | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | **conditional, see the guard below** — `ta[3] != ta[4]` **and** `ta[4] == base_mint` ⇒ buy; `ta[3] != ta[4]` **and** `ta[3] == base_mint` ⇒ sell; otherwise **UNKNOWN** | sell `u64 @8` — 55/55 (R), 201/202 (A+B) — **only when the side guard passed**; **buy: NOT AVAILABLE** | 490 + 95 |
| **Jupiter `route`** `e517cb977ae3ad2a` | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | **not established** | `in_amount` after `Vec<RoutePlanStep>` — parse required (observed 24/28/30/33) | 89 + 33 |
| **DFlow** — **key on the program id, NOT the discriminator** | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | ATA slot swap at `q+6`/`q+7` (needs ATA identities) | **NOT AVAILABLE at a fixed offset** (plan payload, offset observed 90–136) | 303 + 68 |
| **GMGN `swap`** `f8c69e91e17587c8` | `ta[q+7]` | `ta[q+10]` | `ta[q+11]` | `ta[3]==base` ⇒ buy (77/77); `ta[1]==base` ⇒ sell (73/73); R: 67/67 | sell `u64 @8` (92/92; R 30/30); **buy: NOT AVAILABLE** (0/103) | 195 + 67 |
| **`G7MVcM9YzGxrmLtmobUgyt8A6WhQ2dgQX3aSJcPejdEp`** — **a GMGN clone** | `ta[q+7]` | `ta[q+10]` | `ta[q+11]` | as GMGN — **not re-verified for side** | as GMGN — **not re-verified for size** | 4/4 (R), 7/7 (verifier) |
| **Padre `route`** | `ta[q+1]` (abs 7) | `ta[q+8]` (abs 14) | `ta[q+9]` (abs 15) | buy-only observed (15/15 R); `data[17..20] = 06 0e 00` constant | **NOT in this instruction** — the SOL budget is in the sibling `RouteOpen` `49f2ace29e1c9a3f`; `u64 @20` is a base-out floor | 113 + 15 |
| **proVF4p** | `ta[q+7]` | `ta[q+10]` | `ta[q+11]` | `ta[4]==base` ⇒ buy; `ta[3]==base` ⇒ sell (88/88; R 18/18) | sell `u64 @16` (40/40; R 11/11); **buy: NOT AVAILABLE** | 99 + 18 |
| **`BBRouter1cVunVXvkcqeKkZQcBK7ruan37PPm3xzWaXD`** | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | **not established** | **not established** | 3/3 (R), 1/1 (verifier) |
| **GsaJ3 `0x0c`** (target) | `ta[4]` | `ta[9]` | `ta[10]` | always sell | **NOT AVAILABLE** — `u64 @1` is `tokens_to_keep`; size = `cached_balance − keep` | 7 |
| **J7pour** `3e71a40cd95b16e7` | `ta[4]` | `ta[9]` | `ta[10]` | buy-only observed (17/17 R) | **NOT AVAILABLE** — `u64 @8` is `min_out` | 15 + 17 |
| **embedded-CPI routers** (`DDDDUigG…`, `DJtncJgd…`, `b1oomGGq…`, `3CSRQSom…`) | from the embedded account map | idem | idem | discriminator inside the payload | **the payload carries a LaunchLab data block, but `amount_in` may be a `0` sentinel patched at runtime — verified 0 on a `DDDDUigG` buy. A decoded size of 0 is "unavailable", never "zero".** | 33 |

Five constants cover the bulk of flow: `(+5, +10, +11)` for Axiom, Jupiter, DFlow and BBRouter;
`(+7, +10, +11)` for GMGN, proVF4p and G7MVcM9Y; `(+1, +8, +9)` for Padre; `(4, 9, 10)` for
top-level, `GsaJ3` and J7pour. Axiom's LaunchLab hop id inside its route array is `0x07`; its layout
is `00 | u64 p1 @1 | u64 p2 @9 | u8 is_sell @17 | u8 n @18 | u8[n] route @19 | … | u8 cfg_a @len-2 |
u8 cfg_b @len-1`, and `ta[q+1..q+18]` is contiguous = LaunchLab accounts 0..17.

#### 🔴 The Jupiter `route_v2` side rule is a terminal-hop test, not a side test

The old form of this row — "`ta[4] == base_mint` ⇒ buy (288/288), else sell (202/202)" — reads as a
verified universal with no residual. **It is not a side test. It tests whether the LaunchLab hop is
the route's last hop**, because `ta[3]` / `ta[4]` are the route's *input* and *output* mints, not the
hop's. On a circular or multi-hop route the route's output mint is not the LaunchLab base mint, a
genuine `buy_exact_in` falls through to the `else sell` branch, and because the branch is taken
**silently** the contract then also applies the *sell* size rule (`u64 @8`), which reads the route's
`in_amount` in a different mint at a different decimal scale. **There is no error signal: the decoder
emits a confident, fully populated, inverted row.**

Proof, re-derived from mainnet:
`3VD4t3MTukAwM7vbioGja5BNiEonA5rKZ94tMSuCYLREmPEiFNbu1BLmPmeNBnXaFVYGovBD19rYWi5iHmZAAy6B`,
slot 446,088,287. Top-level `JUP6Lkb…` instruction, 68 accounts, data begins
`bb64facc31c4af14 ec5bce0700000000 ec5bce0700000000`; `ta[3] = ta[4] =
So11111111111111111111111111111111111111112` (a **SOL → … → SOL** arb); `LanMV9s` occurs at 30 and
45. The inner leg at `stackHeight 2` is `faea0d7bd59c13ec` = **`buy_exact_in`**, pool
`GwJ4CZ1R4CiMfBvFRhrjjebi1ev7bus8k5kCc3LtTq3t`, base
`14fTCYSkeg1sPXA7vkDw5i8V4X7H7aAoppsprk45JKFm`, quote
`SiLVFMgD3eD2rgK628NbTBq9MnuJF5FW2CRaVyTB35L`, **`amount_in = 796,571`**. The old rule returns
**`side = sell`, `size = 130,964,460`** — inverted side, **164.4×** the true size.

**The guard, and what it costs.** Require `ta[3] != ta[4]` before applying the rule at all, and emit
`side = UNKNOWN` — **with the size suppressed along with it** — when the guard fails. In window R,
**95 of 95** `route_v2` legs pass the guard (`ta[3] != ta[4]` on all of them; 0 circular routes) and
**0 of 40 buys and 0 of 55 sells** would have been inverted. **The guard is free in the normal case
and eliminates the only silent-inversion class we have a proof of.** The size rule must never fire
on an *inferred* side.

#### 🔴 A router-declared sell size is an UPPER BOUND, never an equality

Axiom (and any router that sizes from the wallet) writes the *requested* amount into its payload and
clamps it down to the signer's balance before the CPI. The old table disclosed the ratio
("839/851 exact, rest clamped") but never turned it into a rule, and §4.3 rolled the clamped ones
into the recovered count. **For a copy-trade sizer that distinction is the whole game: an absent size
is handled, a size wrong by 2–3× is a position.**

Measured on window R: Axiom sells **208 of 211 exact (98.6%), 3 of 211 wrong** — and the three wrong
ones carry **no marker at all**:

| signature | declared `u64 @1` | true `amount_in` | error |
|---|---:|---:|---|
| `3pFBoUp5gN7NeXbPnVQURDznSb4CW2xXv22vBEmxWofabcs8gjwFxAJWrMW1oWxY5hAGyi9PZvdqJQ3ni753cSGD` | 9,329,427,632,870 | 6,997,070,724,653 | **+33.3%** |
| `3Uzwc5P2vnZ3VK9QPZKr92bbx9vUF3vsVbC7g6HnoztSTUZMGv9GRmoKYT35uNpY7LGbR2uWaULwWuraGdXfByqU` | 17,289,278,075,880 | 12,966,958,556,910 | **+33.3%** |
| `2iPG93PVgk7Y1dSVNWNfgdnys5wPo4M9ABGysqtJWP1NQPwuzkmyAkis9CQNx4DLxKTwqPZicZZS6LSkqgUKyzxG` | 23,347,401,919,143 | 17,510,551,439,358 | **+33.3%** |
| `512j9F9PNqUHCmP5PYdxXFy8LraYsQHWR7ktE7Yd8d1C1Fgp5aUqgVTp7H9kPULD3sUQsU5fZsxdRwwAErcPV7pm` (slot 446,088,408, pool `2uZdUBtb2FB6kaFwiA1TSDqevzUQqHU5Y2kYg2mEKm6R`) | 21,549,636,686,049 | 7,183,212,228,684 | **+200.0%** |

**The one cheap validator collapses it exactly.** In **all four** cases the true `amount_in` equals
the signer's pre-trade base-token balance, so
`size = min(declared_u64, cached_base_balance(signer, base_mint))` is correct **4 / 4**, including
the +200% case. Cache the signer's base-token balance per `(owner, mint)` and take the minimum; where
no cached balance exists, publish the declared value **as a bracket `[?, declared]`, never as a
point.** The exceptions are `top-level LaunchLab` and `GsaJ3Cw…`, where the size is the instruction
argument itself (modulo the transfer-fee gap of §2.6) and is an equality.

#### 🔴 The embedded-CPI `amount_in` can be a zero sentinel

The old row asserted "size **AVAILABLE** — the inner `amount_in` is literally in the payload". On the
buy tested it is present, correctly discriminated, and **zero**:
`47iykd9i1DH8naomTgZuL72XoBF6tzTQAMHexJ5mmZtUzxitpijjkpdWohFcE9XiWfpWPNsEUN7TQ3Z6dPGdUQeL`,
slot 446,088,475, top-level `DDDDUigGhUBq9LGJFEsbNckwuQiYJY6y5kFXF5tbpL9Z`, 33 accounts, 300-byte
payload. The embedded LaunchLab block sits at payload offset 252:

```
faea0d7bd59c13ec 0000000000000000 0100000000000000 0000000000000000
   buy_exact_in   amount_in = 0    min_out = 1      share_fee_rate = 0
```

The executed inner leg's true `amount_in` is **90,248** (pool
`5Bb4axHqvpowW995Ah7K39nLRzczbkkoJvB3Be8Wp5rC`, base
`8TpGJjeShbeXetUozyoPNPTauynj34RDPqbtQbCceBVT`, quote
`3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh`). **An exhaustive `u64` and `u32` scan of all 300
payload bytes finds 90,248 at no offset.** The router patches the amount at runtime from the
caller's balance.

**The operational rule, which generalises past this router: a decoded size of `0` on any route is
`unavailable`, never "zero size".** A zero is worse than an absence — it is a valid-looking number
that propagates silently into size-keyed copy logic. Any embedded-CPI buy counted as "size
recoverable" must be re-confirmed **with a buy example, per router**; none currently are.

#### DFlow must be keyed on the program id, not the discriminator

The old row gated DFlow on two discriminators. Window R shows **five**:

| DFlow top-level discriminator | legs (R) | payload lengths |
|---|---:|---|
| `f8c69e91e17587c8` = `sha256("global:swap")[..8]` | 53 | 122–173 |
| `414b3f4ceb5b5b88` = `sha256("global:swap2")[..8]` | 6 | 121–… |
| `5f7bd5f67a0156e7` | 5 | 177 |
| `a8ac184dc59c8765` | 2 | — |
| `cd4d7f6cf120c4c3` | 2 | — |

A two-discriminator gate drops **15 of 68 = 22%** of DFlow legs. The account rule is unaffected:
`(q+5, q+10, q+11)` held on **68/68**. **And `f8c69e91e17587c8` is the generic
`sha256("global:swap")` — DFlow, GMGN and `G7MVcM9Y…` all use it with *different* offsets
(`+5` vs `+7`), so routing must be by program id first and by discriminator only within a router.**

#### The fallback for an unrecognised top-level program

Anchor on the LaunchLab **vault authority PDA** `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh`
(re-derived here: `PDA(["vault_auth_seed"], LanMV9s…)`, bump **250**; the event authority
`2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` re-derives as `PDA(["__event_authority"])`, bump 255) — it is LaunchLab account index **1**, it is present
in the top-level resolved account array on **902 of 902** window-R legs across **20** distinct
top-level programs, and it needs no router table. Let `a` = its lowest index.

```
pool = ta[a+3]                                                   879/902 = 97.45%
      (fails only Padre term9… (15, pool at a-9), Maestro (7), T1TAN (1))

if ta[a+8] and ta[a+9] are BOTH token programs (Tokenkeg… / TokenzQdB…):
        base, quote = ta[a+6], ta[a+7]          # "compact" family: GMGN, proVF4p, G7MVcM9Y
elif ta[a+10] and ta[a+11] are BOTH token programs:
        base, quote = ta[a+8], ta[a+9]          # "wide"    family: a verbatim 18-account block
else:   REFUSE  (emit unavailable; do not guess)
```

Measured **alone**, with no router table at all: **792 of 902 = 87.8% correct, 1 silently wrong
(0.11%), 109 refused**. Measured as a **fallback behind the table above**: **875 of 902 = 97.01%
correct** (702 from the table, 159 top-level, 14 from the fallback), **1 silently wrong**, **26
refused** (`DDDDUigG` 7, Maestro 7, Aveaiu 6, `b1oomGGq` 5, `B3111yJ` 1). The refusals are the point:
this rule is tuned to say "I don't know" rather than to maximise coverage.

> **A note on a fallback that does *not* work.** Scanning for a *contiguous 18-key block* whose
> index-1 is the vault authority **and** index-13 is the event authority
> `2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` recovers only **700 of 902 = 77.6%**, because
> GMGN, DFlow, proVF4p and Padre **dedupe** keys and do not pass a verbatim block: the event
> authority sits at `a+12` for Axiom and Jupiter (the verbatim block: LaunchLab index 13 − index 1)
> but at `a+10` for both DFlow and GMGN, `a+13` for proVF4p and `a+1` for Padre. **Anchor on the
> vault authority alone; do not require the event authority.**

### 4.3 What this means in aggregate

**Three buckets, not two.** The previous form of this section counted "a `u64` is present at a known
offset" as *recovered* and reported a single availability percentage. That hides the class that costs
money. Every field below is scored as **correct** / **unavailable (the decoder says so)** /
**silently wrong (the decoder emits a confident, populated, wrong value)** — and **only the third
bucket can lose money**, because the first is right and the second is handled.

Measured by implementing §4.2 **literally, as a bytes-only decoder** (raw base64 + an ALT cache, no
`meta`, no account reads, no execution) over the **902 window-R legs** I pulled myself:

| field | correct | unavailable | **silently wrong** |
|---|---:|---:|---:|
| **pool / base / quote** (table + vault-authority fallback) | **875 = 97.01%** | 26 = 2.88% | **1 = 0.11%** |
| **side** (§4.2 rules as literally written) | **753 = 83.5%** | 149 = 16.5% | **0 in this window** |
| **size** (§4.2 offsets as literally written) | **463 = 51.3%** | 436 = 48.3% | **3 = 0.33%** |

* **Side.** 753/902 correct; the 149 unavailable are DFlow (68), Jupiter `route` (33), and the tail
  routers with no rule (48). **Zero inversions in window R — but the inversion class is real**: the
  Jupiter terminal-hop bug is proven on
  `3VD4t3MTukAwM7vbioGja5BNiEonA5rKZ94tMSuCYLREmPEiFNbu1BLmPmeNBnXaFVYGovBD19rYWi5iHmZAAy6B`
  (§4.2) and it is unbounded in magnitude when it fires (164× there). Frequency in the two
  independent windows that looked for it: **1 in 866** (verifier) and **0 in 902** (here) — call it
  **~0.1% of legs, and 0% once the `ta[3] != ta[4]` guard is in**.
* **Size, sells.** 463 of the 472 window-R sells + 159 top-level legs resolve. Split it the way a
  sizer needs: **size is an equality** only on top-level LaunchLab (159/159) and `GsaJ3Cw…`; on every
  router it is an **upper bound** — Axiom 208/211 exact, 3/211 clamped (+33% ×3, +200% on the
  verifier's example); Jupiter `route_v2` 55/55; GMGN 30/30; proVF4p 11/11. **Take
  `min(declared, cached signer base balance)`: 4/4 on every clamped case found.**
* **Size, buys.** The quote-in amount is **not** recoverable for any multi-hop router — it is the
  *output* of the preceding SOL→quote hop. It is recoverable only for **top-level buys**, and the
  embedded-CPI class that was previously counted with them is **withdrawn**: the one `DDDDUigG` buy
  tested carries `amount_in = 0` (§4.2). So buy-size recovery is **the top-level share of the buy
  tape and nothing else** — which, given §3, is **8%–29% depending on the window**, measured
  **159 of 428 buy_exact_in legs + 2 buy_exact_out = 37.4% in window R** and as low as ~5–8% in the
  quiet windows. The previously printed **"307 of 2,045 = 15.0%" is withdrawn**: it added 20
  unproven embedded-CPI buys to 287 top-level buys and used the pooled top-level rate. **Quote buy
  recoverability as a range, 5%–37%, and plan on the low end.**
* **Identity.** 875/902 = 97.01% (§4.2), up from the 97.2% of the original census *and now with a
  refusal path*: the tail routers `DDDDUigG`, `MaestroAA`, `Aveaiu`, `b1oomGGq`, `B3111yJ` (26 legs,
  2.9%) return `unavailable` rather than a guess. Sells specifically are **not** 100% addressable —
  the previous "1,747 of 1,747" was a property of the census sample, not of the venue. **Restate:
  98–100%, limited by tail-router coverage rather than by the venue**, and the limit moves as new
  routers appear (window R contains 20 distinct top-level programs; the original census 24, with
  only partial overlap).

**The strategic consequence, unchanged in direction and sharper in degree.** Plan the signal around
(a) sell sizes as **brackets that collapse to a point with one cached balance**, (b) buy SOL budgets
plus `min_tokens_out` floors, and (c) the fact that a routed buy's quote amount only becomes known
when the transaction executes. The pump-lane copy logic that keys on a *trigger buy's size* degrades
to a bracket on the large majority of LaunchLab buys. **The target itself trades its buys top-level**,
so its own buys are fully readable — convenient and fragile: if it ever moves its buys behind
`GsaJ3Cw…` the way it moved its sells, the size becomes unreadable.

**What a decoder must expose so this stays measurable.** Three counters, never merged:
`decoded_ok`, `decoded_unavailable{field, route}`, and `decode_refused{reason}` — plus
`alt_unresolved` (§4.4). A field that is "available" but rulable-wrong is the only defect this
schema cannot see, which is why the two guards above (`ta[3] != ta[4]`; `size == 0 ⇒ unavailable`)
and the balance `min` are not optional.

### 4.4 What must be cached to price the trade

Even with pool / base / quote / side / size, a LaunchLab price needs account state, not transaction
bytes:

* `PoolState` (429 B, `f7ede3f5d7c3de46`): `virtual_base @37`, `virtual_quote @45`, `real_base @53`,
  `real_quote @61`, `base_decimals @18`, `quote_decimals @19`, `status @17`.
* the per-quote-mint `GlobalConfig` for `trade_fee_rate`, and the `PlatformConfig` for `fee_rate` and
  `creator_fee_rate`. **One cached `PlatformConfig` covers 92%** of trade legs
  (`6BwHHDg3…` on 3,338 of 3,630; `4E876qZ…` on 287).
* the base mint's Token-2022 `TransferFeeConfig`.

**And there is no single quote asset.** The original census touched 303 distinct pools against
**40+ distinct quote mints** with decimals 5, 6, 8 and 9 across both token programs; window R, drawn
independently 2026-09-11, touched **138 pools against 57 distinct quote mints in 316 seconds**.
**wSOL is 0.7% of the original census's quote legs and 21 of 902 = 2.3% of window R's** — call it
**1–2%, and never the majority case.** xStocks (`Xs…`-prefixed mints) are **493 of 902 = 54.7%** of
window R. Top window-R quote mints: `Xs7ZdzSHLU9ftNJsii5fCeJhoRWSC32SQGzGQtePxNu` 311,
`4TyZGqRLG3VcHTGMcLBoPUmqYitMVojXinAmkL8xpump` 53, `3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh` 47,
SPYx `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` 40. A scorer that only understands SOL-quoted
curves sees essentially nothing here, and one that assumes 9 decimals mis-scales most of it.

**Also not universal: the fee stack.** The graduating trade of §2.6 runs on platform config
`FpKUW9vDSRPTByNu4MerR2SU4YPkJU9pLWQTnChGAW3h` with `creator_fee_rate = 5000`, i.e.
`total_fee_rate = 17500`, not StonkFun's 12500. **`FEE` is per-pool state, read it.**

#### 🔴 The decode-failure buckets, and the cold-ALT-cache case

`alt_unresolved` **must be its own counter** and must never be folded into "not a LaunchLab
transaction". The two are indistinguishable from the wire — an unresolvable index yields no pool, no
mints and no side — and the failure silences the feed rather than erroring it.

Measured ALT freshness over window R's **1,827 ALT references** in 897 trade transactions (336
distinct tables; the busiest, `74kACmzivEKeAZMNKrWUvcHMy9Mh2h2fzp2ffEThWedo`, carries 382 of them —
it is Axiom's): tables are **append-only**, so a cached prefix stays valid and only an *extension*
can invalidate a cold cache. The concrete warm-up requirement:

* **Re-fetch any table seen for the first time before emitting the row** — not after. A first-sight
  table is the common cold-cache case, not a rare one: 336 distinct tables appeared in 316 seconds.
* **Re-fetch on index-out-of-range**, which is the signature of a table extended since it was cached,
  and count it as `alt_stale` separately from `alt_unknown_table`.
* Subscribe to `AddressLookupTab1e1111111111111111111111111111` if the miss rate justifies it; on
  window-R volumes it does not obviously.

**The required counters:** `alt_unknown_table`, `alt_stale`, `alt_index_out_of_range`,
`not_launchlab`, `decode_refused{reason}`. **A silent feed with a healthy `not_launchlab` counter is
the failure mode this guards against.**

### 4.5 Landing — what the lane costs and where the target sits in the block

Median over successful LaunchLab trades in window A; "tip" = a top-level `System::transfer` to a
non-route destination.

| router | n | median fee (lam) | median CU price (µlam) | median CU limit | median CU used | median ALT keys |
|---|---:|---:|---:|---:|---:|---:|
| Axiom | 1,209 | 56,173 | 87,212 | 700,000 | 193,376 | 46 |
| Jupiter | 472 | 11,874 | 6,343 | 254,872 | 144,075 | 16 |
| DFlow | 270 | 410,000 | 1,000,000 | 330,674 | 241,116 | 24 |
| GMGN | 150 | 197,500 | 428,455 | 500,047 | 189,682 | 22 |
| Padre | 68 | 2,005,000 | 4,166,666 | 480,000 | 194,869 | 25 |
| **top-level** | 238 | **1,005,000** | 2,083,333 | 250,000 | 73,966 | 5 |
| **GsaJ3 (target)** | 7 | **5,000** | — (none) | 150,000 | 55,086 | 0 |

The target's own templates, from 100 LaunchLab-touching transactions at slots 446,056,428–446,063,639
(**27 landed, 73 failed**):

```
BUY   (5hVNb5j3G9jibusVd2oDQx9qNmSp1hpduPrtDBY55PzzGgqRX7YfQNvivyJizUAJ51VyQXArWgdUjbLdHjeg5R5P)
  0 System AdvanceNonceAccount              nonce 59YRdATerESghxAzt1sj13mwkknrkC9X6UQUfWCZqyoC
  1 ComputeBudget SetComputeUnitPrice       03 7372ab0000000000  — 11,235,955 µlam, 9 B, no tail
  2 ComputeBudget SetComputeUnitLimit       02 a85b0100 | 29230000010009
                                            — limit 89,000, data is 12 B: 5 parsed + 7 IGNORED
  3 System CreateAccountWithSeed            Token-2022 rent, 6 hex seed bytes
  4 Token-2022 InitializeAccount3
  5 LanMV9s buy_exact_in                    faea0d7bd59c13ec | amount_in | min_out | 0   — 18 accounts
  6 System transfer 1,100,000 lamports      → node1CVxtFas2Pw5Vcf86Pq89Hqx4jveo1ntY7ARFMK

SELL  (322UNCbszbsUQe8UtMrVJgSiHbtA82ZhtYivLopkjEUimkExpKaxpCa3hEyPVVqT2mHvATAgRHahScJSd4C9zGuQ)
  0 ComputeBudget SetComputeUnitLimit       02 f0490200 | f32a000002
                                            — limit 150,000, data is 10 B: 5 parsed + 5 IGNORED
  1 GsaJ3 0x0c                              0c 0000000000000000 (tokens_to_keep = 0) — 18 accounts, no ALT
  2 Token-2022 CloseAccount                 (optional)
  3 System transfer 1,000,000 lamports      → node1VwH169UqyJHr5MYCH3EBuwrdvn5KHXAkhEEfav
```

**The `SetComputeUnitLimit` tail bytes, corrected.** The instruction is 5 bytes
(`02 || u32 limit`); the ComputeBudget program ignores anything after them. The target appends a
variable tail. Over its **last 118 successful transactions** (2026-09-11,
`getSignaturesForAddress(2CQgjcdN…, 300)` → 118 `err == null`): tail length **5 on 88, 7 on 25, 0 on
5**. The buys cited here carry the **7**-byte form (`…29230000010009` on `5hVNb5j3…`,
`…a0360000000109` on `2WoZdTwhy…`), the sells the **5**-byte form (`…a036000002` on `468vgBXj…`,
`…f32a000002` on `322UNCbsz…`). The previous "+5 tail bytes" annotation on the buy was wrong; the
tail varies and is a **fingerprint**, not part of the limit. The `SetComputeUnitPrice` figure
11,235,955 µlam on `5hVNb5j3…` is correct (`03 7372ab0000000000`); the same template on
`2WoZdTwhy…` carries 11,236,066 (`03 e272ab00…`) — **the price is perturbed per transaction, not
constant**.

**No `SetComputeUnitPrice` on the sells** — base fee 5,000 lamports, zero priority fee. **But the
sell tip is not a flat 0.001 SOL, and the previous blanket statement is withdrawn.** Two tip classes,
measured over the same 118 transactions (28 `GsaJ3Cw…` sells, 5 top-level LaunchLab buys):

| tip destination class | sells | amount |
|---|---:|---|
| `node1…` relay — `node1EoLojAvoUmyDytcvgdXs6GPtY3zpQXPCRVncEA` 9, `node1CVxtFas2Pw5Vcf86Pq89Hqx4jveo1ntY7ARFMK` 7, `node1VwH169UqyJHr5MYCH3EBuwrdvn5KHXAkhEEfav` 7, `node1L7Xat2tSkRNNi6TSuUScMYfj64ovhr2aceJm9g` 4 | 27 | **1,000,000 lamports** |
| Jito tip account — `Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY` | 1 | **110,000 lamports** |

and **the mission's own cited exit is in the second class**:
`468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD` pays
**110,000 lamports to `DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh`**, not 1,000,000 to a node1
relay. **The rule is destination-conditional: node1 → 1,000,000; Jito → 110,000 (9.1× smaller).**
Buys in the same sample: 1,100,000 ×3 and 1,000,000 ×2, to
`noz3jAjPiHuBPqiSPkkugaJDkJscPuRhYnSpbi8UvC4` (Temporal) ×2, `node1CVxt…`,
`4ACfpUFoaSD9bfPdeu6DBt89gB6ENTeHBXCAi87NhDEE` and
`DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL`. **Sells favour node1 27/28; buys rotate across four
relay families.**

**The failure mode is price, not routing:** `InstructionError[5, Custom(6004)]` — `buy_exact_in`
rejecting the client-side `minimum_amount_out` — on **73 of 100** attempts.

**Where it lands.** In three full blocks filtered to the trigger's pool, the target lands in the
**same slot** as its trigger, between ~190 and ~420 transaction positions later in the block's
execution order, at 2.8×–5× the trigger's size. It never lands ahead of the trigger and never waits
a slot. Example, slot 446,060,608 (1,441 transactions, pool
`2oN2aLbTJDEDv2ckEQWoQc2wZEK6c5wzSGDaZHakiT1v`): trigger wallet
`VJSDW6S74YXR4rRR9P4xwhMvLZJQMhrUb8XMFirUsy1` buys at position 412 through Axiom, the target's
top-level copy lands at position 830.

---

## 5. Pricing — must the user feed live prices?

### 5.1 The direct answer

**No — and no feed exists to buy.** There is **no live on-chain oracle on Solana for any tokenized
equity**, nor for ZEC, TAO, DOGE, HYPE, PUMP or the PreStocks. Pyth's Solana pull receiver has no
account at all for `Equity.US.SPY/USD`, `NVDA`, `QQQ`, `AAPL`, `MSTR`, `HOOD`, `Crypto.WBTC`, `ZEC`,
`TAO` or `DOGE`. Chainlink's Solana store holds 59 accounts and not one equity. The only on-chain
prices that exist for our set are SOL/USD (Pyth, 10 s) and SOL/USD, BTC/USD, WBTC/USD (Chainlink,
180 s) — **WBTC is the single quote asset in the whole set with an oracle.**

**So the price is the pool, and we read the pool ourselves.**

**And we cannot derive it from the stream we already have.** In a 72 s window, 169 LaunchLab
transactions touched a non-SOL quote asset and only **34%** carried an extractable SOL↔quote leg
(a second window with a strict wSOL-delta rule gave **14%**, and **SPYx 0 of 51**). Worse, the naive
estimator is wrong by a factor of two — it returned a WBTC median of 383.93 SOL against the true
773.6 — because summing wSOL transfers against quote transfers double-counts the wrap/unwrap and
vault legs. And **the transactions we care about carry no price at all**: of the target's last 150
successful transactions, **78 touched a quote mint and exactly 1 touched any aggregator and 1 any
AMM**. It recycles inventory and never prints a rate.

### 5.2 Why the error budget is generous

For a round trip that pays quote asset `q` and is paid back in the same `q`:

```
position size in SOL   S   = in_q · p
profit in SOL          π   = (out_q − in_q) · p
edge                   π/S = (out_q − in_q) / in_q        ← p cancels
```

**The quote price does not appear in the edge.** It survives in exactly four places: the SOL notional
we report and the per-asset capital cap; the relay tip and priority fee, which are paid in *real*
SOL and must be converted into `q` to net out of a `q`-denominated P&L; any comparison between an
opportunity in asset X and one in asset Y or in SOL; and mark-to-market of inventory held between
trades.

Measured disagreement between an asset's two deepest venues at the same slot: **SPYx 7.7 bp,
NVDAx 9.0, TSLAx 8.9, ZEC 10.4, WBTC 12.7; worst QQQx 28.8, SPCXx 58.0.** Against
`MATH_ENGINE_V3`'s smallest actionable edge (+0.020 SOL/SOL = 200 bp) that is **0% of the edge on a
same-quote round trip and ≤ 15% on a cross-asset one**. Where an oracle does exist it agrees with
the pool to within a few bp and is two orders of magnitude staler (SOL/USDC pool cross against Pyth:
median abs **1.1 bp**, p90 3.9).

**The error is not on the critical path for scoring. It is on the critical path for route
selection:** picking SPCXx's only SOL pool (`CN32jwmQ…`, $25.6k TVL) over its $662k USDC pool costs
**58 bp**; picking QQQx's SOL pool over its USDC pool costs **28.8 bp**. Read the deepest pool, take
the two-hop cross, and take both legs at the **same slot**.

### 5.3 The recommended design and its cost

**Design B — one `getMultipleAccounts` over 34 pool accounts at 1 Hz.**

| | calls/day | credits/month | $/month at the $5/M overage |
|---|---:|---:|---:|
| every slot (~400 ms) | 216,000 | 6.48 M | $32.40 |
| **1 s (recommended)** | **86,400** | **2.59 M** | **$12.96** |
| 5 s | 17,280 | 0.52 M | $2.59 |

`getMultipleAccounts` is **1 credit per call regardless of response size** (measured 56 kB).
Round-trip time from this box: median **229 ms** (min 215, p90 244); colocated, 15–40 ms. Staleness
= interval/2 + RTT ≈ **730 ms** at 1 Hz. **Free inside a Business plan (100 M/month).**

The decisive advantage over `accountSubscribe` is not cost: **one call = one context slot**, so the
asset pool and the SOL/USDC cross can never come from different slots — exactly the error a two-hop
price is most exposed to. `accountSubscribe` is 1.7×–2.4× the credits (4.85 M/month uncoalesced,
2.17 M coalesced), adds a second socket beside the scorer's existing `transactionSubscribe`, has no
`dataSlice` (1,544 B of CLMM `PoolState` pushed to learn 16 bytes of `sqrt_price_x64`), and buys
freshness the error budget does not need: 700 ms of staleness on SPYx is **0.006 bp**
(35 bp/hour ÷ √(3600/0.7)) against a 7.7 bp pool disagreement.

**Recommendation.**

1. **Primary: design B at 1 Hz over 34 accounts.** ~$13/month, one socket-free code path.
2. **Optional overlay:** `accountSubscribe` on the four hot accounts only —
   `zxTpi4BtaWX3mgdAPoezkMD1hxx8CdeCfrqXMWvSCLX` (STONK/SOL),
   `6truu3rZuiB9rKQg4VYC3Dt3QwV7DgwGqXrYUcrvnDDE` (SPYx/USDC),
   `Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE`, `3ucNos4NbumPLZNWztqGHNFFgkHeRMBQAVemeeomsUxv`
   — if sub-slot freshness is ever wanted (~2.3 GB/day ≈ 1.4 M credits/month).
3. **Design C stays a free audit line, never the feed.** When a transaction we are already decoding
   happens to contain an aggregator leg, record the implied rate next to the polled one; divergence
   is a live alarm that our pool choice has gone stale.

**Store it as an exact rational, never an `f64`.** Per quote asset the scorer needs `mint`,
`decimals` (measured 6 / 8 / 9 across the live set — never assume 9), `token_program`,
`sol_per_quote_unit` as `(num u128 lamports, den u128 raw units)` derived from the pool's own integer
state (`sqrt_price_x64` + two decimals for CLMM/Orca, `(active_id, bin_step)` for Meteora DLMM),
`price_pool`, `price_slot`, and `price_conf_bp` = the max−min across the routes read at that slot.

**One trap: `ScaledUiAmountConfig`.** Token-2022 extension type 25 is live on the xStocks — SPYx
**1.005714560286254**, NVDAx 1.001701196801074, QQQx 1.0027250296551051, AAPLx 1.0032690125398187,
and exactly 1.0 on TSLAx/MSTRx/HOODx/SPCXx — and it **ratchets on a schedule** (SPYx's current value
became effective at unix 1781755200 with a new one already staged). **It is a display transform the
scorer must never apply**; every pool, every curve and every token transfer is in raw units. Record
it on the row so a human can reconcile against an equity quote, and nowhere else.

### 5.4 The risk pricing does not cover

**The real quote-asset risk is not pricing, it is FX over time.** Measured on 1,000 hourly bars per
pool (2026-07-29 → 2026-09-11): **SPYx measured in SOL moves 35 bp per hour, 146 bp overnight, and
226 bp median (p90 797 bp) across a weekend** — and it moves just as much when the equity market is
shut, because SOL/USD never stops. The underlying is open 32.5 of 168 hours a week (19%). An
overnight hold spends **73% of the 200 bp marginal edge** on currency risk that has nothing to do
with the signal. §7 is where that decision gets made.

---

## 6. The life cycle, and what it implies for sizing and exits

### 6.1 What ends the curve

`PoolState.status` @17: **0 = Fund, 1 = Migrate, 2 = Trade.** Funding completes when `real_base` @53
reaches `total_base_sell` @29, equivalently `real_quote` @61 reaches `total_quote_fund_raising` @69.

The StonkFun launch template, fixed on every launch inspected: decimals 6, curve Constant,
`supply = 1,000,000,000,000,000`, `total_base_sell = 793,100,000,000,000`,
`virtual_base ≈ 1,073,025,605,669,476`, `migrate_type = 1`, vesting all zero,
`amm_fee_on = QuoteToken`. The unsold **206,900,000** tokens go to the AMM at migration.

**The bonding multiple is arithmetic, not a market fact:**
`(virtual_base / (virtual_base − total_base_sell))² = 14.693827×`. Verified to six significant
figures on three real migrations. **But it is not universal**: 10,573 of 10,590 stock-quoted pools
use that template and 5 distinct `(supply, total_base_sell)` templates exist — multiples 14.694×
(10,572 pools), 1.083× (10), 11.667× (4), 7.464× (2), 9.0× (1), 4.372× (1), and **7 of the 228
bonded pools are 1.083× curves**. **Compute the multiple per pool; never hard-code it.**

The raise target is a **fixed USD notional written per launch**: median **$8,728** (SOL pinned at
exactly 85,000,000,000 lamports; every other quote gets a price-scaled amount). Examples in quote
units: SPYx 11.4049, NVDAx 38.7302, AAPLx 27.6926, OPENAI 5.3942, GMEx 451.5422. **Whether it comes
from an oracle or from StonkFun's own pricing service is not established.**

### 6.2 Migration

`migrate_to_cpswap` `885cc8671cda908c`, 38 accounts on chain (28 in the IDL), no arguments, signed
and paid by `RAYpQbFNq9i3mu6cKpTKKRwwHFDeK5AuZz8xvxUrCgw` = `GlobalConfig.migrate_to_cpswap_wallet`.
148 stock-quoted migrations found between 2026-09-07T17:54:11Z and 2026-09-11T04:48:20Z;
`migrate_to_amm` used **0** times; `migrate_type = 1` on all 10,590 stock pools.

* Destination: Raydium **CPMM** `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C`, `amm_config`
  `CRRS5ieQmBrZjWhcj99JuGrT5tyuWDaGAXLXLFjbAtjQ` on 147/148.
* Seeded: 206,900,000 base tokens **minus the Token-2022 transfer fee** (so the pool gets 99% or
  97%), and `total_quote_fund_raising` of quote; the curve's quote vault retains
  `quote_protocol_fee` (**0.94%** of the raise on the worked example).
* **The LP is locked, not burned.** It is transferred into Raydium's lock program
  `LockrWmn6K5twhz3y9w1dQERbmgSaRkfnTeTKbpofwE` via `lock_cp_liquidity` `d89d1d4e26331f1a`
  (19 accounts), and the lock NFT goes to **`5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG`** —
  `PlatformConfig.platform_cp_creator`, i.e. StonkFun — on **147 of 148** stock migrations.
  `lp_mint` supply after is **non-zero** (475,529,381,559 on the SPYx example). **The creator gets
  nothing: no LP, no NFT, no SOL.** (pump Custom Pairs mints the LP and **burns** it in the same
  transaction — `lp_mint` supply 0 on 31/31.)
* Raydium's pool-creation fee: 150,000 lamports to `DNXgeM9EiiaAbaWvwjHj9fQQLAX5ZsfHyvmYUNRAdNC8`.
  `pool_migrate_fee` is 0.
* **The CPMM opens at exactly `1/(1 − transfer_fee)` × the curve's final price**: 1.0101010× on
  100 bps mints, 1.0309278× on 300 bps mints.
* **The frozen window is short but not always**: bonding trade → migration, p50 **1 slot**, p90 2,
  p99 1,897, **max 5,628 slots (~38 minutes) with no venue at all**; 95.1% land within 2 slots. There
  is **no `status = 1` population right now** — completion and migration happen together — so there
  is no "finished, awaiting migration" window to trade.
* The curve is dead the moment it migrates: median curve transactions after migration = **0**.

Worked example: `5cUGLGfTs5MeEG1iwhUB3PAMRb8T8HjADnDLuqGW7GqKmMiQge4LycnxRhY4AsyiLqhp52JjGygWXhpQu97ioTyw`
(slot 446,046,690, SPYx, base `DABZ5hADquGHLQRpAndwihJCCQsrku5eaxu7sJp8NMQ1`, CPMM pool
`3YJdjQ5FcAMxFPgdF3itWx5fjD9ZaK6i3CFyuMZcVWRy`): base vault 206,900,000,000,000 → CPMM
204,831,000,000,000 (1% withheld = 2,069,000,000,000); quote vault 1,114,360,604 → CPMM 1,103,974,461
(protocol fee retained 10,386,143).

### 6.3 Survival — the shape to internalise

Over all 29,336 live StonkFun pools, progress = `(real_quote + quote_protocol_fee) /
total_quote_fund_raising`:

| percentile | p10 | p25 | **p50** | p75 | p90 | p95 | p97 |
|---|---|---|---|---|---|---|---|
| progress | 0.021% | 0.077% | **0.20%** | 0.44% | 1.28% | 3.90% | 100% |

**Bimodal, with almost nothing in the middle.** 30.2% of pools are below 0.1% of target; 2.60% have
bonded; only **1.4%** of a 48 h cohort sits anywhere between 5% and 90%.

A bonded coin is a **fast** coin. Over all 224 bonded pools with a readable history: create → bonding
trade p10/p25/**p50**/p75/p90 = 84 / 243 / **1,142** / 5,918 / 67,987 slots; create → migration
p50 **6.6 minutes**. **21.4% bond within 60 s, 57.6% within 10 min, 79.9% within an hour.** A coin
still on the curve after an hour is, with near-certainty, one of the 97.85% that never bond.

And those end badly. Walking 252 stock-quoted LaunchLab coins transaction by transaction:

| | LaunchLab stock (unbonded) | pump Custom Pairs stock | LaunchLab SOL control |
|---|---|---|---|
| peak multiple p25 / **p50** / p75 / p90 | 1.21 / **1.38×** / 1.60 / 1.95 | 1.01 / **1.08×** / 1.33 / 1.74 | 1.13 / **1.23×** / 1.47 / 1.82 |
| reached ≥ 2× | 8.3% | 5.7% | 9.0% |
| drawdown from peak, p50 | **25.7%** | 2.2% | 16.7% |
| ended at ≤ 1.05× launch | **92.2%** | 78.0% | 84.6% |
| dead within an hour | 98.2% | 98.1% | 98.6% |
| life, first → last trade, p50 | 4.0 h | 2.2 min | 30.1 min |
| gross quote through the curve, p50 / p90 | **1.600 / 7.041** quote units | 1.049 / 19.391 | 3.567 / 11.745 SOL |

After bonding there *is* a persistent market: median **1,390** transactions on the resulting CPMM
pool since migration (12.7% with zero), roughly one a minute on a pool holding a few SOL of quote.

### 6.4 The token tax — the per-mint fork in the road

**82.7% of stock-quoted LaunchLab base mints carry a Token-2022 transfer fee**, withheld on **every**
transfer in both directions: of 300 sampled unbonded mints, 52 at 0 bps, **191 at 100 bps**, **57 at
300 bps**; of all 228 bonded, 25 clean, 124 at 100 bps, 79 at 300 bps (89.0% taxed). pump custom-pair
mints carry **none** (200/200 clean). Incidence proven: a buyer receives exactly 99.0000% of what
leaves the pool vault on a 100 bps mint (8,660,937,142,199 out → 8,574,327,770,777 in) and exactly
97.0000% on a 300 bps one. `withdraw_withheld_authority` is
`5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD` on 248/300 and 200/228.

**A 300 bps mint loses 6% of the token amount on a round trip before any price move.** The SOL-lane
`flip` policy earns +0.021 per SOL at position 1. No version of that trade survives a 6% tax.

> **Read `TransferFeeConfig` before sizing anything. At 300 bps the coin is untradeable for us; at
> 100 bps it is marginal; at 0 bps it is a normal coin. Only 17.3% of StonkFun mints take the good
> branch.** (The mission's reference trade is one of them — WOLF `33YWY5A6…` has no
> `TransferFeeConfig`, which is why the +6.92% two-second round trip was possible at all.)

### 6.5 The realistic exit size per quote asset

For a constant-product pool a sell that takes `dq` quote out executes at `mid × (1 − dq/Q)`, so the
slippage fraction is **exactly** `dq/Q`. "Exit at 5%" is 5% of the pool's quote reserve, with no
approximation. Balances read directly from the vaults named by the migration instruction; quote→SOL
conversion is a Jupiter `ExactIn` quote for the size in question, so the second leg's own impact is
measured.

Top of the table, LaunchLab → CPMM unless stated (full 41-row table in
[`LIFECYCLE.md`](LIFECYCLE.md) §3.2):

| quote asset | pools | median pool (SOL) | **5% exit (SOL)** | 10% exit (SOL) | p90 pool (SOL) |
|---|---:|---:|---:|---:|---:|
| `KOx` | 1 | 163.99 | **8.20** | 16.40 | 163.99 |
| `QQQx` (pump→PumpSwap) | 2 | 85.48 | **4.27** | 8.55 | 99.18 |
| `POLYMARKET` | 5 | 73.35 | **3.67** | 7.34 | 129.46 |
| `TSLAx` | 2 | 58.94 | **2.95** | 5.89 | 89.05 |
| `AAPLx` | 8 | 53.45 | **2.67** | 5.34 | 97.68 |
| `GLDx` | 9 | 49.63 | **2.48** | 4.96 | 203.30 |
| `GMEx` | 6 | 37.14 | **1.86** | 3.71 | 59.14 |
| `MSTRx` | 4 | 35.42 | **1.77** | 3.54 | 175.49 |
| `ANTHROPIC` | 18 | 29.45 | **1.47** | 2.95 | 90.87 |
| `GOOGLx` | 9 | 27.57 | **1.38** | 2.76 | 39.95 |
| `MSFTx` | 5 | 24.19 | **1.21** | 2.42 | 127.80 |
| `NVDAx` | 14 | 22.62 | **1.13** | 2.26 | 63.86 |
| `QQQx` | 2 | 22.05 | **1.10** | 2.21 | 23.62 |
| `OPENAI` | 23 | 21.88 | **1.09** | 2.19 | 58.58 |
| `SPYx` | 8 | 20.75 | **1.04** | 2.07 | 26.50 |
| `SPYx` (pump→PumpSwap) | 7 | 12.97 | **0.65** | 1.30 | 34.87 |
| `TSLAx` (pump→PumpSwap) | 3 | 3.60 | **0.18** | 0.36 | 4.54 |

Across all 41 (asset, venue) cells: **median pool 22.62 SOL, median 5% exit 1.13 SOL, median 10%
exit 2.26 SOL, best single cell 8.20 SOL at 5%.** LaunchLab CPMM pools are consistently deeper than
PumpSwap custom-pair pools, because pump withholds 20.690% of the raise as an unspendable boost
reserve.

**The second leg is not the constraint.** Jupiter ladders taken in the same pass: SPYx absorbs 500
units (3,834 SOL) within 2% impact, NVDAx 500 units (1,098 SOL), TSLAx 500 (1,821), AAPLx 500
(1,636). Even the thin ones — OPENAI 5 units (86 SOL), NEURALINK 5 (20 SOL), ANTHROPIC 25 (254 SOL) —
clear the exit sizes above comfortably. **The binding constraint is the coin pool, every time.**

### 6.6 Sizing and exits, stated

Three ceilings, in order.

1. **On the curve.** A curve can only pay you what others put in. The median unbonded stock-quoted
   coin takes **1.600 quote units** of gross inflow over its entire life (p90 7.041) — a few SOL at
   the mids in §6.5.
2. **At bonding.** A completed curve has taken in exactly its target: median **$8,728 = 87.5 SOL**
   on LaunchLab. That is the total pot for every participant combined, dev buy included.
3. **After bonding.** Median 5% exit **1.24 SOL** on LaunchLab CPMM; 10% is double.

> **Working number: 1–2 SOL is the honest size on this lane, 4–5 SOL is the edge of the tape on the
> deepest quote assets, and above that you are not exiting, you are donating.**

Exit rules that follow from the measurements:

* **`PoolState.status != 0` is a hard veto on new entries and a forced-exit trigger on open ones.**
  A bond is a liquidity event, not a price event, and the worst frozen window in the population is
  38 minutes with no venue.
* **A one-hour hold cap is the natural shape.** 79.9% of the coins that ever bond do it inside an
  hour; the rest end at ≤ 1.05× launch 92.2% of the time.
* **The creator-pending-sell veto ports unchanged.** 45.8% of LaunchLab stock creators sell inside
  30 slots (median first sell 20 slots = 7 s) — the window the engine was tuned for. On pump Custom
  Pairs it fires almost never (17.4%, median 162 slots).
* **Take the peak or take the fees.** Median peak 1.38×, median drawdown from peak 25.7%. Only a
  fast exit pays on that distribution.
* **Unwind into the bonded pool in slices of a few percent of the quote reserve**, and remember the
  pool pays you in the stock, not in SOL.

---

## 7. How to trade these efficiently

### 7.1 What the target actually does: inventory, not swapping

The target holds standing quote inventory and **never converts at trade time**. Live at slot
445,996,685: SOL 90.709, WSOL 63.871, USDC 9,945.04, SPYx 644,515,813 raw, NVDAx 1,161,724,603,
QQQx 210,820,637, TSLAx 283,658,019, MSTRx 766,513,978, HOODx 881,102,873, WBTC 2,811,241,
DOGE 1,261,748,075,452, ANTHROPIC (`Pren1F…`) 3,004,366,276, OPENAI (`PreweJ…`) 1,616,054,554,
HYPE 2,578,010, TTWO 2,656.

**All of it came from one wallet on one evening.** Treasury
`9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns` is normally a profit *sink* (the target pushes 10–14
SOL into it roughly hourly). On 2026-09-09 the flow reversed for exactly one hour:

* **19:50:59 → 19:54:29** — 150.6065 SOL staged into the treasury in 3 min 30 s.
* **19:55:14 → 20:48:51** — **140.0405 SOL converted in 11 swaps of 10–20 SOL over 53 min 37 s**, on
  public aggregators (one OKX `proVF4pM`, eight Jupiter `route_v2` / `shared_accounts_route_v2`, two
  through an RFQ filler), by the *treasury* wallet, not the trading wallet.
* **20:08:04 → 20:50:20** — eleven `transferChecked` pushes into the target's ATAs, each preceded by
  ~2 mSOL of rent and an ATA create. All inventory delivered by 20:50:20 — **1 h 19 m after pump
  shipped Custom Pairs.**
* **There has been no second conversion since.** Zero SOL→quote swaps after 20:48:51 on 09-09
  through the treasury's most recent transaction on 09-10T18:19:57Z. The inventory has drifted only
  through P&L (SPYx 2.98 → 6.48 UI, NVDAx 4.57 → 11.64, QQQx 1.42 → 2.11).

**The design, stated as a pattern:** one bulk purchase per asset, sized ~10 SOL, executed on public
aggregators by a *separate* wallet, handed to the trading wallet, which from then on recycles the
same units and never touches SOL on these pairs. The purpose is latency and atomicity: at trade time
there is no SOL→quote hop to fail, no extra 150k CU, no second signature, and the buy is a single
top-level `buy_exact_in` on a durable nonce with a pre-seeded token account.

### 7.2 Our version at a 15 SOL bankroll

The target runs ~140 SOL of inventory across 11 assets. At 15 SOL that split is impossible — 1.4 SOL
per asset would be below one honest position — so the shape has to change: **fewer assets, deeper
each.**

**Recommended allocation.** The selection criteria, in order, are (a) launch flow we can see, (b)
bond rate, (c) post-bond exit depth, (d) SOL-denominated FX volatility:

| asset | launches/48 h | pools | bond rate | median 5% exit | decimals | token program | allocation |
|---|---:|---:|---:|---:|---:|---|---:|
| **NVDAx** `Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh` | 577 | 1,350 | 1.78% | 1.13 SOL | 8 | Token-2022 | **4.0 SOL** |
| **SPYx** `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` | 343 | 1,176 | 1.79% | 1.04 SOL | 8 | Token-2022 | **4.0 SOL** |
| **ANTHROPIC** `Pren1FvFX6J3E4kXhJuCiAD5aDmGEb7qJRncwA8Lkhw` | 211 | 435 | **4.83%** | 1.47 SOL | 9 | Token-2022 | **2.0 SOL** |
| **OPENAI** `PreweJYECqtQwBtpxHL171nL2K6umo692gTm7Q3rpgF` | 254 | 900 | **3.56%** | 1.09 SOL | 9 | Token-2022 | **2.0 SOL** |
| SOL working balance — tips, priority fees, rent, ATA creates | | | | | 9 | — | **3.0 SOL** |

That is 12 SOL of inventory across four assets and 3 SOL of live SOL. Four assets at 2–4 SOL each
supports **two concurrent 1.5 SOL positions per asset** with headroom, which is the most a 1–2 SOL
honest size can use. STONK (589 launches/48 h) is deliberately excluded: it is the deepest quote
market in the set but it is itself a launchpad token with 73.2 bp of cross-route disagreement — the
worst in the table — and no equity hedge story. ZEC (527 launches) and WBTC (189) are excluded on
the same "one more currency to think about" ground, with the note that **WBTC is the only asset in
the set with an on-chain oracle** and would be the right first addition if we wanted a fifth.

**Conversion cadence.** Not the target's. Two reasons to differ:

* The target's one-shot approach carries **146 bp of overnight and 226 bp (p90 797 bp) of weekend
  FX** on the whole inventory. On 12 SOL that is **±0.18 SOL a night and ±0.27 SOL (p90 ±0.96 SOL) a
  weekend** of pure noise. At 1.5 SOL per position and a 2% net edge, one trade earns 0.03 SOL. **One
  night of FX noise is six trades' worth of edge; one bad weekend is thirty-two.**
* Flattening is nearly free. The Jupiter ladders in §6.5 put 4 SOL of any xStock deep inside the 2%
  impact band (SPYx clears 3,834 SOL, NVDAx 1,098), so the round-trip cost of going flat is the
  aggregator's platform fee and spread — **on the order of 20–30 bp** — against 146 bp of overnight
  risk.

> **Cadence recommendation: hold inventory while trading, flatten to SOL at the end of each session
> and always over the weekend.** Re-convert at session start, in one batch per asset, from a
> separate funding wallet so the trading wallet's nonce lane is never occupied. Intra-session,
> recycle like the target: never put a SOL→quote hop in the same transaction as a curve trade.

### 7.3 What it costs

Per round trip, from the measured templates:

| leg | cost | note |
|---|---|---|
| quote-leg fee, buy | **1.25%** | 25 bps protocol + 100 bps platform, on `amount_in` |
| quote-leg fee, sell | **1.25%** | on the gross curve output |
| **Token-2022 base transfer fee** | **0 / 200 / 600 bps round trip** | 0 bps on 17.3% of mints, 100 bps on 63.7%, 300 bps on 19.0% |
| buy priority fee | ~0.00100 SOL | 11,235,955 µlam/CU × 89,000 CU |
| buy relay tip | 0.0011 SOL | node1 |
| sell priority fee | **0** | the target sets no CU price on sells |
| sell relay tip | 0.0010 SOL | node1, pinned |
| base signature fees | 0.000005 SOL each | |
| **failed buys** | ~0.001005 SOL each | base fee + priority fee are charged; the tip transfer is rolled back |

At the target's own **73% buy-failure rate** (73 of 100 attempts, all `Custom(6004)` — the client's
own `minimum_amount_out`), a landed round trip costs
`3.7 attempts × 0.001005 + 0.0011 tip + 0.001005 sell ≈ 0.0058 SOL`. On a 1.5 SOL position that is
**39 bp of landing cost**.

**Total cost to beat, per round trip, on a 0-bps mint: ≈ 250 bp of quote fee + 39 bp of landing =
289 bp.** On a 100 bps mint it is **489 bp**; on a 300 bps mint **889 bp**. Against
`MATH_ENGINE_V3`'s lane-W edge of +0.020 SOL/SOL (200 bp) at 1–2 SOL, **only the 0-bps branch has
any headroom at all, and even it is thin.** The reference trade's +6.92% gross in two seconds is
what a *good* one looks like; the modal unbonded coin peaks at 1.38× and gives it all back.

Annualised-equivalent running cost of the lane itself: the price poller is ~$13/month (§5.3), the
added Helius stream is ~15,000 credits/hour central / 30,000 ceiling (§ [`SCORER_IMPACT.md`](SCORER_IMPACT.md) §1),
and the inventory conversion at a session cadence is ~20–30 bp on 12 SOL per round trip ≈ 0.03 SOL
a day if flattened daily.

### 7.4 Failure modes, ranked

1. **`Custom(6004)` — losing the race on price.** 73% of the target's buys. This is not a routing
   bug; it is `minimum_amount_out` doing its job while someone faster moves the curve. Mitigation is
   a wider floor (and a worse fill) or a faster lane, not a code fix.
2. **Buying a 300 bps mint by accident.** 6% of the token amount, round trip, before any price move.
   Mitigation: `TransferFeeConfig` is a **pre-trade hard gate**, and 82.7% of the tape fails it.
3. **Entering a pool that is about to bond.** Median frozen window 1 slot but the tail is 5,628
   slots (~38 min) with no venue. Mitigation: `PoolState.status != 0` veto, and a progress-based
   guard near 100%.
4. **Routed triggers whose buy size we cannot read.** 85% of buys (§4.3). Mitigation: treat routed
   buys as a bracket (SOL budget + `min_tokens_out`) and weight the signal accordingly; do not
   pretend to a number we do not have.
5. **Arb-spam pollution.** In a burst > 80% of signatures mentioning LaunchLab are `EZjW2mg3…` /
   `3pKoJt…` no-profit aborts. Mitigation: discriminator-present filter, not program-in-keylist.
6. **FX drift on inventory.** §7.2. Mitigation: flatten out of session.
7. **The price pool going stale.** Liquidity migrates and new quote mints get allowlisted. Mitigation:
   the design-C audit line (§5.3) — an aggregator leg inside a transaction we are already decoding
   that disagrees with the polled price is the alarm.
8. **Program upgrade.** The upgrade authority is live and the binary was redeployed on 2026-09-02.
   Mitigation: length-branching decoders that reject rather than best-effort, and a counter per
   `(program, discriminator)` that is unmatched.

### 7.5 The equity-exposure decision, explicitly

Holding 12 SOL of xStock and PreStock inventory is **taking a directional position in US equities
priced in SOL**, whether or not anyone decides to. There is no version of trading this lane that
avoids it: the pools are quoted in the stock, the fills are paid in the stock, and the only way to
hold no stock is to convert on every trade, which destroys the latency advantage that is the whole
point of the inventory (§7.1).

State the exposure precisely: holding SPYx measured in SOL is **long SPY/USD and short SOL/USD**. Its
measured volatility is 35 bp/hour, 146 bp overnight, 226 bp median (p90 797 bp) over a weekend — and
it does not stop when the equity market closes, because the SOL/USD leg never closes (the underlying
is open 19% of the week). It is **zero-drift noise, not a cost** — but it triples the denominator of
the strategy's Sharpe if it is carried around the clock.

The decision, and its three defensible answers:

* **(A) Carry it, like the target.** Maximum readiness, zero conversion latency, ±0.18 SOL a night of
  noise on 12 SOL. Defensible only if the trade count per session is high enough that the edge
  dominates: at 0.03 SOL of edge per trade you need **~6 profitable round trips a session** just to
  match one night's FX standard deviation.
* **(B) Flatten out of session — the recommendation.** Costs 20–30 bp per flatten on a market that
  absorbs 100× our size within 2% impact; removes the overnight and weekend terms, which are 4× and
  6× the hourly one. Keeps the intra-session latency advantage intact.
* **(C) Hedge the exposure rather than flatten it.** Requires a short leg in the same underlying
  (there is no SOL-settled equity future here; the only instruments are the same xStocks) — so in
  practice this reduces to (B) with extra steps. **Not recommended.**

**Whichever is chosen, the scorer must record it.** Every row needs `quote_mint`, the exact rational
price and the slot it was read at (§5.3), or a week of rows can never be re-priced and the FX term
can never be separated from the signal term. That is the subject of
[`SCORER_V4_PLAN.md`](SCORER_V4_PLAN.md).

---

## 8. Not established

**Re-verified 2026-09-11.** Everything below the line survived an adversarial verification pass plus
an independent 902-leg re-derivation (window R, slots 446,093,827–446,094,616). Items that the pass
**proved** have been moved into the body: the buy-side curve clamp (§2.6, on
`7EeVJHfCC…`). Items it **refuted or re-scoped** are listed as new entries.

Carried forward from the six underlying passes; each is a place this document says nothing rather
than guessing.

* **`sell_exact_out` (`5fc8472208090ba6`)**: no mainnet occurrence in ~7,000 scanned transactions.
  Its argument order, account list and formula come from the IDL and the SDK only.
* **Whether today's build appends the three fee-vault accounts to `buy_exact_out` / `sell_exact_out`**
  as it does to the `*_exact_in` pair. The one `buy_exact_out` example is from August 2025 with 15
  accounts. When the extra accounts were introduced is not pinned down.
* **StonkFun's `platform_admin`** — `PlatformConfig` is `PDA(["platform_config", platform_admin])`
  and the seed cannot be inverted; the `create_platform_config` transaction was not located.
* **Where the share-fee recipient account goes** in the remaining-account list when
  `share_fee_rate > 0`. It was 0 on every trade inspected.
* **The `Fixed` (curve_type 1) and `Linear` (curve_type 2) formulas.** 509/509 mainnet
  `GlobalConfig`s are type 0, so nothing about them was verified on chain.
* **The derivation of `virtual_base` / `virtual_quote` from `PoolCreateEvent`'s `CurveParams`.**
  Consequence: a LaunchLab launch has **no position-0 fill state** before its first real trade.
* **The CPMM trade fee on `cpswap_config CRRS5ieQmBrZjWhcj99JuGrT5tyuWDaGAXLXLFjbAtjQ`.** Every exit
  figure in §6.5 is pure constant-product slippage and is therefore an **upper bound** by that fee.
* **Whether the ≈ $8,800 raise target is read from an oracle or written by StonkFun's pricing
  service.**
* **Why 17.3% of StonkFun mints carry no transfer fee**, and whether the deployer exposes the
  0 / 100 / 300 bps choice to the launcher.
* **Who `5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD` is** beyond "the wallet that can withdraw the
  withheld transfer fees on essentially every taxed StonkFun mint".
* **Side rules for DFlow and Jupiter `route`** from raw bytes (392 of 3,792 trades, 10.3%; 101 of
  902 = 11.2% in window R).
* **The frequency of the Jupiter `route_v2` terminal-hop inversion.** Proven to exist on
  `3VD4t3MTu…`; observed 1 in 866 (verifier window) and 0 in 902 (window R). **The rate is not
  established**, only bounded below 0.2%. It is moot once the `ta[3] != ta[4]` guard is in, but the
  same class may exist on other route-shaped routers and has not been searched for.
* **Whether the embedded-CPI `amount_in = 0` sentinel is universal across `DDDDUigG…`,
  `DJtncJgd…`, `b1oomGGq…`, `3CSRQSom…`, or specific to `DDDDUigG…` buys.** One buy tested, one
  sell previously observed carrying a real amount. **No router in this class has a verified buy-size
  rule.**
* **Side and size rules for `G7MVcM9Y…` and `BBRouter1c…`.** Their *account* offsets are verified
  (7/7 and 4/4, 1/1 and 3/3); nothing else about them is.
* **Any rule at all for `MaestroAAe9ge5HTc64VbBQZ6fP77pwvrhM8i1XWSAx`, `AveaiuA1emN71q9mS2QQ9BEWNAAHmp8sHSvwLFHQjufM`,
  `b1oomGGqPKGD6errbyfbVMBuzSC8WtAAYo8MwNafWW1`, `7obtMdiXQaLCao2mCRzsanxRusUH8QAz8eT5PJyUTHFQ`,
  `T1TANpTeScyeqVzzgNViGDNrkQ6qHz9KrSBS4aNXvGT`, `B3111yJCeHBcA1bizdJjUFPALfhAfSRnAbJzGUtnt56A`** —
  26 of 902 window-R legs (2.9%) match none of the five constant sets and are not recovered by the
  vault-authority fallback. They must **refuse**, not guess.
* **The true top-level share of LaunchLab trades.** Four windows give 7.7% / 9.2% / 17.6% / 29.3%,
  and the within-window per-minute sd is 7.4 pp against a binomial 3.6 pp (design effect ≈ 4.2). **No
  window drawn so far is large enough to pin it**; ≈ 3,000 legs per cell are needed for ±3 pp.
* **The `buy_exact_out` rate.** 4.6% in the original census, **0.22% in window R** — a 20×
  disagreement that is not explained.
* **What the `SetComputeUnitLimit` tail bytes on the target's transactions encode.** They vary per
  transaction (5 B on 88, 7 B on 25, 0 B on 5 of its last 118), are ignored by the ComputeBudget
  program, and are a reliable fingerprint of this wallet's builder — but their meaning is not
  established.
* **Whether `DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh` / `Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY`
  are the Jito tip accounts** they are widely published as. What *is* established from chain is that
  the target tips them **110,000 lamports** where it tips a `node1…` relay **1,000,000** — a distinct
  destination class at 1/9.1 the size, whatever its operator.
* **The names behind `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u`, `G7MVcM9Y…`, `BhXyRawr…`,
  `DDDDUigG…`, `DJtncJgd…`, `4KRSet9Y…`** and whether `J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd`'s
  opcode `3e71a40cd95b16e7` is a `buy_exact_in` wrapper (its account list matches exactly; the inner
  CPI was not byte-confirmed).
* **Whether Helius bills a second `transactionSubscribe` on the same connection separately.** Every
  measurement used a single subscription per connection.
* **Whether a pump-program transaction and a LaunchLab transaction ever coincide.** Measured 0 of
  8,242 notifications, 0 of 3,599, and 0 of 318 block-census transactions — evidence of rarity, not
  of impossibility.
