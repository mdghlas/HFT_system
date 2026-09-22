# Target wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG` — census of non-SOL-quoted activity since the Custom Pairs upgrade

Machine-readable companion: `/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/target_cp/census.json`  
Generated 2026-09-10T21:49:48.596663Z.

**Window.** From slot 445691021 / 2026-09-09T19:30:47Z (the pump bonding-curve redeploy) to slot 445989418 / 2026-09-10T21:44:39Z — 26.231 hours.

**Method.** `getSignaturesForAddress` paginated (`limit` 1000 + `before` cursor) over the wallet *and* over all 93 quote-asset associated-token accounts derived for it (`find_program_address([owner, token_program, mint], ATokenGP…)`), so that inbound quote transfers whose only wallet-side account is an ATA are not missed — 117 of the 9,314 signatures were found only that way. Every signature fetched with `getTransaction(jsonParsed, maxSupportedTransactionVersion=0)`. Classification is from top-level `programId`s, raw instruction bytes decoded here, and `pre/postTokenBalances`. No enhanced label was used anywhere.

---

## 1. Verdict on the claim

> *the wallet buys these non-SOL, non-USDC quoted coins WITH SOL through a top-level pump.fun `buy_exact_sol_in`, and sells the USDC-quoted ones through the same program*

| half of the claim | verdict |
|---|---|
| buys with SOL through top-level `buy_exact_sol_in` | **refuted** |
| sells the USDC-quoted ones through the pump program | **confirmed**, but as a CPI from the router, and the matching *buy* is `buy_exact_quote_in_v2`, not `buy_exact_sol_in` |

**The refutation, from bytes.** The discriminator `38fc74089edfcd5f` (`pump_buy_exact_sol_in`, bytes 0..8) appears at top level in **1338** transactions in the window. **0** of them reference any of the 93 `QuoteControl` mints. Across all 9,314 transactions, exactly **1** transaction has both WSOL and a quote-control mint in its account keys, and it is a **failed** Jupiter v6 swap:

* `4zRc9HQegYG4MKj38pZQqUKkK8enCDD5jLHwqMnnx3yULPneUi358Q5anZ4CcDGsyGwsvgBnied8iGa5n6XGo5ps` — slot 445865432, 2026-09-10T10:49:56Z, FAILED, InstructionError[5] Custom(6001) = Jupiter slippage. Top-level program `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4`, data bytes 0..8 = `d19853937cfed8e9` (`shared_accounts_route_v2`), byte 8 = `0x09`, bytes 9..17 = `00e40b5402000000` = 10,000,000,000 lamports = 10.0 SOL in; the quote asset referenced is PUMP.

Every landed custom-pair buy debits the wallet's **quote-asset ATA**. Not one debits lamports and not one wraps SOL:

| route | successful buys | instruction |
|---|---|---|
| pump.fun `buy_exact_quote_in_v2` (top level) | 44 | `c2ab1c46684d5b2f` + `spendable_quote_in:u64` @8 + `min_tokens_out:u64` @16, 27 accounts |
| Raydium LaunchLab `buy_exact_in` (top level) | 52 | `faea0d7bd59c13ec` + `amount_in:u64` @8 + `min_out:u64` @16 + `share_fee_rate:u64` @24, 18 accounts |
| Raydium CPMM `swap_base_input` (top level) | 2 | `8fbe5adac41e33de` + `amount_in:u64` @8 + `min_out:u64` @16, 13 accounts |
| router `3hGfV…` opcode `0x1e` → pump `BuyV2` | 2 | `1e` + `deadline_slot:u64` @1 + `quote_in:u64` @9 + `min_tokens_out:u64` @17, 28 accounts |

**Where the SOL→quote hop actually is.** One wallet upstream. The main treasury `9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns` wraps 10–20 SOL into its WSOL ATA `BwVoC3boVHokUghcyW6YAu2BuzEg9Ts8EFSb4QN9Hd2G`, swaps WSOL→quote through an **aggregator**, closes the WSOL account, and then sends the quote asset to the target wallet with a plain `transferChecked`. That is exactly the Jupiter→Raydium-CLMM shape found for the third-party buy — it just happens in the funding wallet, hours before the pump instruction.

| utc | slot | signature | router | result |
|---|---|---|---|---|
| 2026-09-09T19:55:14Z | 445695571 | `3KDtRVb4CycaDyzneseFdt81wVzye7yGFJYTcDU1uEMih99ByfAwMcXSLDf1WngmRutRMAR3kHtYa4sF9hSCD8kZ` | proVF4pM (OKX) | 1.32991228 SPYx |
| 2026-09-09T20:00:03Z | 445696484 | `3Nv9ShpbjUtrCg3NwJrAifpcjUvYa4dtbqn9KcTgr17whWAVwdVRS69E94oDMtseT94cCycKmqk3BCvuqfNJdn7` | JUP6 route_v2 | 2.66743575 SPYx |
| 2026-09-09T20:38:16Z | 445703644 | `5MMY63cLHfi4fNvXfkHTQ2VQhbLpXq4J2Dmm4Qizi5Q3UVShpzie6p9yDQunLz2J1xg7ZUrZD4SmTya6NtVrjp5j` | JUP6 route_v2 | 4.5733691 NVDAx |
| 2026-09-09T20:47:21Z | 445705345 | `FczW4fJaGXjSfQMjjwk7wzyAhYEsHEzQ8Fvo4WGpLzSCjgR3HGtcr4PbzS2t2DPxy6tmhM1ED6EqgPp6ZUPdqNk` | JUP6 shared_accounts_route_v2 | WBTC |
| 2026-09-09T20:47:54Z | 445705452 | `3ZNKJGU6d9tMFP2y3tEcHekwPfjXareguq756ksDegetMTU2B5Gsa9mTYynrA6S9J3JUcqpwwxNPsoQ69NMeUj4c` | JUP6 | QQQx |
| 2026-09-09T20:48:08Z | 445705497 | `4BopjUaoNxq7uV57KqPN4utv8fcqohk9hkq4m8kGfXDFHtfGr1ZJrbpUtKg4oAkdGtXUECYNoWPqSaj9oCiACb3V` | JUP6 | TSLAx |
| 2026-09-09T20:48:22Z | 445705541 | `4dEQXv7N2RWJJSMaxuv3WvcVsMmJrviur7ZxgPHge5wGo9oxa4FNydKeL8AxyVJWWQQXyvmsudTpY5VzYs7vbBQJ` | JUP6 shared_accounts_route_v2 | 11677.20965871 DOGE |
| 2026-09-09T20:48:36Z | 445705584 | `2yY9Mnjzj6T5DSWXkxPxP4B9fjukpXkNwv71DaVx3iux5Vc4xT3KxRZLGDJsyrgYNB3Z7qxufxzhDLw6fh3HwnTY` | 61DFfeTK Fill | HOODx |
| 2026-09-09T20:48:51Z | 445705633 | `3XrJfDvx7QBjomxvkGfcqmcn79EXKAeC2oWdsKggh54xS4Y4zoHVFxW61JsdzoefYuqdbeVW72WETjWTSAHkVBWw` | 61DFfeTK Fill | 7.66513978 MSTRx |

Aggregator programs seen: `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` (OKX DEX router, disc `aa2955b184501f35`, log `Instruction: SwapTob`), `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` (`route_v2` `bb64facc31c4af14`, `shared_accounts_route_v2` `d19853937cfed8e9`), and `61DFfeTKM7trxYcPQCM78bJ794ddZprZpAwAnLiwTpYH` (RFQ filler, disc `a860b7a35c0a28a0`, log `Instruction: Fill`). Pools inside those routes: Raydium CLMM `CAMMCzo5…`, Orca `whirLbMi…`, Meteora DLMM `LBUZKhRx…`, ZeroFi `ZERor4xh…`, plus `goonuddt…`, `BiSoNHVp…`, `ALPHAQme…`, `MNFSTqtC…`.

**The USDC half.** One USDC-quoted position, coin `7U5vgQafT3mxnx3osr5FQn51MpeNLZxyUnn4GRh2pump`. Buy `3ifoAvD9sUkZUxmLrAAdmbZhPnDRsPCPP9pP97tjYP1LqUpozbWMChuvrSaCwQoumS48m4gwnCPpamUb539gQauL` (slot 445693875, 2026-09-09T19:46:02Z) is a **top-level pump.fun `buy_exact_quote_in_v2`**, data `c2ab1c46684d5b2f` + `00cb280c00000000` = 204,000,000 = 204.000000 USDC (wallet USDC delta −204,000,000). Three sells follow, each a top-level router `GsaJ3…` `0x1f` whose CPI logs `Program log: Instruction: SellV2` under `6EF8rrec…`. So the sells *are* pump.fun; the buy is not `buy_exact_sol_in`.

---

## 2. Counts

| | |
|---|---:|
| transactions referencing the wallet in the window | 9,314 |
| successful | 2,645 |
| failed | 6,669 |
| touching a non-SOL, non-USDC quote asset (any of the 93 `QuoteControl` mints) | **1,625** |
| …of which successful | 488 |
| …of which failed | 1,137 |
| touching USDC | 7 |
| successful custom-pair trades | 461 (100 buys, 361 sells) |
| inbound quote transfers from the treasury | 12 |
| distinct coins traded on non-SOL quotes | **84** |

Note the failure rate: 1,137 of 1,625 custom-pair transactions failed (70%), against 6,669 of 9,314 (72%) overall — the same multicast-copy spray it uses on SOL markets.

## 3. Venue breakdown

| venue | all successful tx | successful custom-pair | failed custom-pair |
|---|---:|---:|---:|
| jupiter_v6 | 0 | 0 | 1 |
| none_of_the_above | 172 | 27 | 781 |
| okx_dex_router | 1 | 0 | 0 |
| pumpfun_bonding_curve | 1876 | 168 | 136 |
| pumpswap_amm | 154 | 0 | 1 |
| raydium_cpmm | 19 | 13 | 179 |
| raydium_launchlab | 423 | 280 | 39 |

`none_of_the_above` on the failed side is overwhelmingly router calls that aborted before the CPI (duplicate/stale copies). No Raydium CLMM and no Jupiter route ever landed for this wallet; the one Jupiter attempt failed.

Top-level instructions on custom-pair transactions:

| instruction | landed | failed |
|---|---:|---:|
| `router_GsaJ3:0x0c` | 228 | 444 |
| `router_GsaJ3:0x1f` | 122 | 261 |
| `raydium_launchlab:launchlab_buy_exact_in` | 52 | 39 |
| `pumpfun_bonding_curve:pump_buy_exact_quote_in_v2` | 44 | 133 |
| `router_GsaJ3:0x12` | 11 | 196 |
| `raydium_cpmm:cpmm_swap_base_input` | 2 | 1 |
| `router_3hGfV:0x1e` | 2 | 0 |
| `router_GsaJ3:0x0b` | 0 | 61 |
| `jupiter_v6:jup_shared_accounts_route_v2` | 0 | 1 |
| `pumpswap_amm:pump_amm_buy_exact_quote_in` | 0 | 1 |
| `L2TExMFKdjpN9kozasaurPirfHy9P8sbXoAN1qA3S95:0f0000cd0d951a00` | 0 | 20 |

## 4. Quote assets

| quote | tx (all) | tx (landed) | positions | PnL in quote units |
|---|---:|---:|---:|---:|
| SPYx | 402 | 114 | 20 | 1.76871776 |
| NVDAx | 365 | 133 | 21 | 4.29957416 |
| DOGE | 290 | 92 | 13 | 755.94095158 |
| WBTC | 273 | 78 | 17 | 0.01445462 |
| QQQx | 126 | 41 | 7 | 0.50246276 |
| PUMP | 105 | 2 | 0 | — |
| HOODx | 31 | 14 | 4 | -0.09692732 |
| TSLAx | 21 | 9 | 2 | 0.06477249 |
| SPCX | 9 | 2 | 0 | — |
| MSTRx | 3 | 3 | 0 | — |

PUMP, MSTRx, SPCX, TTWO, HYPE and AAPLx were funded and/or attempted but never produced a landed round trip in the window.

## 5. First transaction and the delay after the deploy

**First transaction of any kind touching a non-SOL/non-USDC quote asset** — `aZJdnaBr4LJ2PwdDvoE1DBDjntJS5Xt5Nvr5f1qvHZ4vGcwGqbvyNgzryxdVe3ZetbushWftf5r5qHpbhipJShx`, slot 445697994, 2026-09-09T20:08:04Z.  
inbound SPYx transfer from treasury 9BhkaAyb... to the wallet's SPYx ATA HQEXr7qWJmw8YwxxJBP6m4zbpfhuFcFcZbQM9BGWgMYq (2.98295373 SPYx); signer is the treasury, not the wallet  
Delay after the 19:30:47Z bonding-curve deploy: **0:37:17** (6,973 slots).

**First landed custom-pair *trade*** — `4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd`, slot 445778235, 2026-09-10T03:11:59Z.  
top-level pump.fun buy_exact_quote_in_v2 (c2ab1c46684d5b2f) spending 0.55603341 SPYx on curve CWMy6qBC8P5kAKES7wMD8ttMuvHJxVJgnRasBpvxpump  
Delay after the 19:30:47Z bonding-curve deploy: **7:41:12** (87,214 slots).

**First SOL→quote conversion anywhere in the cluster (treasury)** — `3KDtRVb4CycaDyzneseFdt81wVzye7yGFJYTcDU1uEMih99ByfAwMcXSLDf1WngmRutRMAR3kHtYa4sF9hSCD8kZ`, slot 445695571, 2026-09-09T19:55:14Z.  
wrap 10 SOL -> WSOL, then OKX DEX router proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u 'SwapTob' (aa2955b184501f35) routing WSOL->SPYx through Raydium CLMM CAMMCzo5.. / Orca whirlpool / ZeroFi; +1.32991228 SPYx  
Delay after the 19:30:47Z bonding-curve deploy: **0:24:27**.

So the operator started buying the quote inventory 24 min 27 s after the redeploy, had it in the trading wallet 37 min 17 s after, and put the first custom-pair trade on chain 7 h 41 min 12 s after.

## 6. Router verdict

| | `3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA` | `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` |
|---|---|---|
| appears in custom-pair tx | yes | yes |
| landed custom-pair calls | 2 | 361 |
| failed custom-pair calls | 0 | 962 |
| opcodes on custom pairs | 0x1e | 0x0b, 0x0c, 0x12, 0x1f |
| ProgramData | `7vCCtuX6XDXPFpn8CqYWZNDJJBPfdPq8TKEKHJ3DXaXZ` | `6DYCoSo7dsrbdGMBYoNxgAErzrzainzLzPmmAzpVJP4a` |
| last deployed | slot 445597163, 2026-09-09T11:15:26Z | slot 445597392, 2026-09-09T11:16:38Z |
| deploy signature | `5SUftYkV5iew43b2hA3durbF1xUfUGL2m5c7vji3RnbXicEBFcZCenjixEcvHuae6iHKnXeSEKe4ngCv5KJTZs23` | `L2ELyErPr85KenCpVsXXAiMjd5ezfyAF2cuchWtFZN1DZpUHZwJxdx3SqtEJHAaLrbXPHoBfga2B6HyLZrJGJmh` |
| previous deploy | 2026-09-07T04:02:36Z | 2026-08-12T13:57:42Z |
| redeployed since 2026-09-06 | **yes** | **yes** |
| upgrade authority | `FiRQmgoTPT4Zct1WRNjKfBW2xW4DCzswT1XnLcsPXC2W` | `3v9wF6tfdJLnuu5mnQr4LPb3rvyv676f8z4q2ftS6BJ8` |
| ProgramData size | 303,261 | 332,445 |

Both routers were rebuilt on **2026-09-09**, 8 h 14 min *before* pump redeployed the bonding curve at 19:30:47Z; `3hGfV…` had also been rebuilt on 2026-09-07T04:02:36Z, i.e. after the 2026-09-06 baseline in `docs/verified/target_system.json`. That baseline is therefore stale for both binaries. Note also that `GsaJ3…`'s upgrade authority is `3v9wF6tfdJLnuu5mnQr4LPb3rvyv676f8z4q2ftS6BJ8`, not the `FiRQmgo…` recorded for `3hGfV…`.

### New router opcodes decoded here

| opcode | CPI target (from the inner program log) | data | layout |
|---|---|---|---|
| `GsaJ3:0x0c` | SellExactIn (Raydium LaunchLab CPI) | 9 B | `opcode` @0; `tokens_to_keep` @1 |
| `GsaJ3:0x12` | SwapBaseInput (Raydium CPMM CPI) | 9 B | `opcode` @0; `tokens_to_keep` @1 |
| `GsaJ3:0x1f` | SellV2 (pump.fun CPI) | 17 B | `opcode` @0; `tokens_to_keep` @1; `min_quote_out` @9 |
| `3hGfV:0x1e` | BuyV2 (pump.fun CPI) | 25 B | `opcode` @0; `deadline_slot` @1; `quote_in` @9; `min_tokens_out` @17 |
| `GsaJ3:0x0b` | not established | see raw B | not established |

`0x0c` and `0x12` are **new** relative to the documented set (0x07, 0x09, 0x0e, 0x1c, 0x1e, 0x1f, 0x22); `0x0b` appears only on failed transactions (61) and is **not established**. The keep semantics of `0x0c` and `0x12` are proven the same way the SOL ladders were: the token balance left after each chunk equals the field exactly — e.g. coin `2UVDQZ4CB66CmJ3kXZx3ba6nzJbBhbpJsxRFT6J29c9z`: 13,673,108,418,561 − 4,143,366,187,440 = 9,529,742,231,121 = the `keep` in `4LQQtb4YhQ6hXTvFK79AA6kaHYuSnx3Qb3VEnpMZga9W5hreLTQXcRciSevbUmEnqkQbaaC1JAa8du8onZeUxs1V`.

`0x1f`, documented as "sell curve USDC", is now the sell path for **every** non-SOL quote, not only USDC.

## 7. Positions

84 positions, all opened and closed inside the window (0 positions without a buy, 0 without a sell). Hold life p10/p50/p90 = 5 / 32 / 141 slots — the same slot-schedule exit engine as the SOL book, with one 6,489-slot re-entry outlier.

| # | quote | coin mint | venue | buys | sells | quote in | quote out | PnL (quote) | life (slots) | first buy | first buy sig | last sell sig |
|--:|---|---|---|--:|--:|--:|--:|--:|--:|---|---|---|
| 1 | SPYx | `CWMy6qBC8P5kAKES7wMD8ttMuvHJxVJgnRasBpvxpump` | pumpfun_bonding_curve | 1 | 1 | 0.55603341 | 0.59336191 | 0.0373285 | 5 | 2026-09-10T03:11:59Z | `4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd` | `2cnecLrpJGf1XE9SVinWHC9d5NqpxMDcMF3zzJmSeveKFx4nSfKaaYjDicuv1m2zkK16XHbqGuSZxZLWvdGvdv4J` |
| 2 | HOODx | `85BugzpKBCxfZNPAarmnS91mXktWbdU8QjtjMwZvpump` | pumpfun_bonding_curve | 1 | 1 | 1.5745233 | 1.5695869 | -0.00493643 | 5 | 2026-09-10T03:15:33Z | `2io3pAXngeridmYF7KHDeziPzLvfbFXoXJjbpayd2fdC98SMVUiR4AXzcgx8pRBJJoS7JGJuoGS4mNbWLPaPxwg3` | `5YMjFcT3GhBG7LPGZXf3RbFnruuM1Kjg9YuW7Pa6hCg7oWphgfznrGR9cDPdiUYJPsahun9EtkBuEniD7PdgSRdo` |
| 3 | NVDAx | `BqeAxzZqwpobmMGtAAXFYWScHD5Ypo5s8yMWEB7dW1mE` | pumpfun_bonding_curve | 1 | 1 | 0.81992667 | 0.79968154 | -0.02024513 | 6 | 2026-09-10T03:16:44Z | `4Fa9Kbpqco27A6Ahom3Z7ERGQRpH4Y8VxGvfc8iDhQxFaNeHWp5dbX6mGBMjwWPybrbrCSpdtxUpPCpZSMDf5G56` | `2f82aUj7zCAcLAY8q6fkDtRWaqRTVg5JzW3HXEb77zh3ZAzbkXoTKdXX5u5qpXDc6LLhn2NMijE6qzK4QkyJoxpn` |
| 4 | WBTC | `EUDTDjoNNeKZGq6PptrWSz2DQsTEYXji3gqsSjEHpump` | pumpfun_bonding_curve | 1 | 1 | 0.00195139 | 0.00190318 | -4.821e-05 | 7 | 2026-09-10T03:45:38Z | `4gmj2mJ9Gpw52Kf9ckZtP3QfbUKC6TGWoZ8MX6WV1BcRvZfGw9en2xsFeKDyLNMFsrgboNaPPbZmACXP5zFVB2W1` | `4PHyHUQGQseV4mnYnFcHqzby5w3QYGUV6zJDgpvsrV2tJMc4joWwcC73azQ1bWqhQx4SLNy3VuZW383JCfzoWkgS` |
| 5 | HOODx | `7YZFReqGAqS2z8W9PxaaYmmkQ9dwYBgPibqKgrNbpump` | pumpfun_bonding_curve | 1 | 1 | 1.0496822 | 1.0095276 | -0.04015461 | 6 | 2026-09-10T04:48:16Z | `2BJ5y5eyT7UPbyactdDhbSAZHjmogJvPF487ebRaEanxDmWP2vAz8pygwDmkPaQeE2TucqxeRda3bzpyR7wHvGiR` | `2FZXBVVCSLtL95SrZpRFgnvbRPR6K1At8JDKiaVuBCiXWkddugxbaw7D2Vadf7YyjpMFkGFRyRYU2HBUBREBUeXL` |
| 6 | SPYx | `371o18xDFSKrboxwrYfbAq7ZpEf3nyMBLW18888Zpump` | pumpfun_bonding_curve | 1 | 3 | 0.39617628 | 0.37176353 | -0.02441275 | 19 | 2026-09-10T07:22:16Z | `2CA89bcw9gwd2D1ng8CpNZWc6tJeCjSdNJyBQDQZquFP5CaLwrPv74Nt7i5Wo2GrghceSd9KSPQ2ZVgJuwYQeRaS` | `4ySQqHmUSxKMvgKPeR8ZXaEZMhT38AFHkh8Cc2aMwSBU2SA8mdqBPowrLb3ExbBnqENGQTPWzyUJd7MJ5Zagbhgs` |
| 7 | DOGE | `3NiEwsGVkTWyqETLny2YgiWoSffStnQL6ZGyPtBLpump` | pumpfun_bonding_curve | 1 | 1 | 3525.3735 | 3390.5137 | -134.8598 | 6 | 2026-09-10T07:34:02Z | `3o8oN6UZ73EvLPAMBSyqWxgdpXbqA6MeBiMQuz9baWUGkLZF1bAGvNoppMQkdCNGpf9RKFLxaHkLevqK52Y7ZcTw` | `RBDke9u1kPLXyqt3iPa9mXsFTBxnQJbkMdcydU9r2Lv4iCQRZPbGJtVpGwoW2dCqxjGAbruDBqNq2zNK3mfza1Q` |
| 8 | NVDAx | `8s374dSfcZuAxr2jyHNVUYzzgBHsr3E2pxy2CeEKpump` | pumpfun_bonding_curve | 1 | 1 | 0.54335115 | 0.52993506 | -0.01341609 | 6 | 2026-09-10T07:42:09Z | `4LTZCFa7KAoy2Fn4p7Pu3TCJZWF8K9snZ8fTy2RdT3Jkwq2tXwBbo9SC2ruW9S2sdYWyVarA9MXhwFMaQGuhCf48` | `5mNSU4PAVxvpAcRkaa9rvMNgGr5zCMgqjNWkJwXnp35AvmYGGfV2iUJKBdntvxc7TAVqhtbvkdNpuCG7e6EWikXP` |
| 9 | NVDAx | `FeorRddsevpmESPFJynZ5rTTjJNxMTNq87pFUFNspump` | pumpfun_bonding_curve | 1 | 1 | 0.54335115 | 0.52993506 | -0.01341609 | 5 | 2026-09-10T07:46:38Z | `2SXCXVbAg3U1jyrzCPZT9oUoy9dBEgYNC7NscLaBc4aoV7msbec7G5bQNQdLhPwxnKQ8PbWkpmSawHLss9LqmRNh` | `5dhaoWpB4WWBkHWkWk5p4dEVFaox63trieaW9WiAuvqA7fdDmMquZk4FnJbscS7sfU79M2EH4m2oiZyPGWn9wyZU` |
| 10 | HOODx | `4QkCnnZmAXxizBVSZvVMnQF3hgCDGntToqdzv89M9fnS` | pumpfun_bonding_curve | 1 | 3 | 1.0496822 | 1.0237641 | -0.02591814 | 19 | 2026-09-10T07:47:11Z | `617UCLepCUarqhsPoGLyMr4v7h6KNJuFASrLwgJs52BqpJqNUTcRsqsUJxn1gCkPV15tz6YsZC6cjsLNL8Tb5CAs` | `2HmXxVxJygy6KKT5d54EDkUotjGjAi3Gn7vJRW3TKZbhbayY8VnfcbBRfKApDd81UBqyCT43bWDSihGGhyrgWMGv` |
| 11 | HOODx | `8KBMv9j3HCj5DiG2QokXDt7R1pNcbZUdZV4E8JK3bN2z` | pumpfun_bonding_curve | 1 | 3 | 1.0496822 | 1.0237641 | -0.02591814 | 20 | 2026-09-10T07:47:41Z | `5vHdBPDbqtY9H8wWUNoJyXNB5j797fUHfd9iuE1dy9PADDsEKxvno54EjAqCVKpGpUwCES6hfhd4eiJX8YtZhZzx` | `3kgvWBz5hipp6YWCDwguTvuS1B13xoBThWM2XuiYNSjAkZC29MHuZzQCWvktxvv3oeb3q12W8uXU4pEr5YD3HkEb` |
| 12 | TSLAx | `FBwM2NCbiveQE7Z7k2ZQShPRgBvNKabJc6KG7NRpump` | pumpfun_bonding_curve | 1 | 1 | 1.1586538 | 1.2361127 | 0.07745884 | 5 | 2026-09-10T09:13:43Z | `5H26LfYj74JsEtJeLUofLSX6AbdPeREEsDFZpMtetBpEEaPMh7YfQ7bCFnGDFcSYZZq2Kd7S4Pnj1d41gLmcxAKc` | `5FckiHH7VrCiixoS57sGn8xVZeXJxcpKfqpKjMxA5CEN5h5cW3WSJDGqQTqG2uwuaXcFqeHhH3Ue9QeMqJJs2pFV` |
| 13 | DOGE | `4hqC8cACsHFPi7rTL4c4RqTXHN9mbpNYaEj4TZfipump` | pumpfun_bonding_curve | 1 | 1 | 3534.187 | 3503.1158 | -31.071214 | 5 | 2026-09-10T09:18:05Z | `3mBaTq7CEk8GtPDzCjd1yTbWuW8WVdviF2tf4imqCjqRKiTxBaTuu1YoRwzNx46ukmrozP2cBnGBS2WwRT9w3UY3` | `2DBz4RbnvMMaDF1hRvSjGXg4fLUAUeYwZCAo2w3ccwBs9k1w7QaSR3ZkadbHyMXCFM6oyDLrSnnXh7iuMuc6EttH` |
| 14 | NVDAx | `GvymJAn4zwpmqiE3AY3RiBkM2XRbkpQi6TSQiLBV73mL` | pumpfun_bonding_curve | 1 | 1 | 0.54226662 | 0.52887729 | -0.01338933 | 6 | 2026-09-10T10:40:59Z | `5sqkD6gSnYsZRtThUxJ6Cs8u5kFofTLUS22uvwFiUbgbquPFhncp8UQnCPZw9phM3iYCXVf8AFh5UThyFqpUPBmn` | `3uZASRn5LsL48LN1PSndAZj7wk6zBebtanEBfbrFB4f7UrCEDkQ2NsEqddxoVcMR1VHtqSaSMP4CkV7XhfZDLkD9` |
| 15 | NVDAx | `8GJT5Cg2zs45LNdTenSw4QcsDy6uGSKhYkS44H7dpump` | pumpfun_bonding_curve | 1 | 2 | 0.54335115 | 0.64387222 | 0.10052107 | 16 | 2026-09-10T11:44:31Z | `4uFhQiwmjnC2JXE9mk6FjFcNbbyovkeghJdAo7wQBM79DCb4DystZK7dhHV3277p5hwQLW6UyiuKTbNJd1H2zHNK` | `46RNpfkJULc5A13tqJcKJjZsyZb1mi3VeuHHu8c3SrTtZqredvPZUKzXkbmQneREQWrSSsE4TE5wSv1HQ5Q4FdSM` |
| 16 | WBTC | `AqATovG1P3KwMnDveZJvKb4HEH9VNe1cd9K3Gqgapump` | pumpfun_bonding_curve | 1 | 1 | 0.00233932 | 0.00245482 | 0.0001155 | 6 | 2026-09-10T11:49:47Z | `5SJTEuuqv4zGHQA5f8pLL2WfRkgcbuuZa1eGBuCUFYCtkQihnp6F3mxhqNYKv5wgDuNrHgxYyzHJUeGkVgWqyWFj` | `3rXBNcZHYC7abV3FqLwjZUnXgBa26nxRAMbEuB2M2YBZ1ieCx7uffKuUbyyhh2BbUdK2ZCZkSnAVpfugkyTjULfp` |
| 17 | NVDAx | `FwzBJhui3kBuUZT8tTLjbSfGh8Ks2XGrsmEnK5MYpump` | pumpfun_bonding_curve | 1 | 1 | 1.9055325 | 1.8510618 | -0.05447065 | 5 | 2026-09-10T11:54:57Z | `5sKCoAbp7iuwChgh6dmHnGKjVeTdujovqegrm7FYDf6mSgixV8LxyfqGcuXppnuxj4EB3maGswCsNFuCq1WpFL1M` | `4FpRrTVMbRihGdwSomCGKDQajEQdHMeBTbzZCSyqbJQuotvjy9BnKrRf2tuQsB25RiqTe5B1cfYZCLG9Fctj56Zn` |
| 18 | DOGE | `7yJbJQRkirAmaDxe1GB5LYnTUTUt8oh42PWdyyLRxc4L` | raydium_launchlab | 2 | 10 | 8246.4363 | 9104.9597 | 858.52342 | 110 | 2026-09-10T12:06:44Z | `4yuzTpkebU6gyzR4ZrJRZWCiNEMrN9WGwKhmxeJ7pKVysHgMqTp7ZrZWK6ybmPRGJHr45H4WhxTxhoq6uq4W7Kpu` | `4MUgjA86biZPkaFB9W1rAKAz1jejBMr2ZFwzWAca9gPu2jTNLAQhrM5pJ3FbcRh1yyjxYJVMqzMSjbsgPpkL6NGK` |
| 19 | WBTC | `J4bsUxPpsdWpZiQuq2eiuXNPuvEkW5Eoz4mLt44RbQ5v` | raydium_launchlab | 1 | 2 | 0.00234049 | 0.00263247 | 0.00029198 | 16 | 2026-09-10T12:09:14Z | `2ZBtGsNFtenFNcWnUu6MWDUj7GVsfYW3uY6ybzz2wdqyKcCbtCbvH3YfuoHfqGdmd98fomgX1ivBxiShpsz6wP3P` | `2pNYgUJty5KNT4Rw8gzYiKPSnVPVpVENSFhvxsaQDNXbvHwK5nP4WZ2TFvSkBReLDzzSLJMMJnewZP27Ud7mBe26` |
| 20 | NVDAx | `H7VBPuAzcjnDERvjbsfNgR4j2EuZ6reZps754zfL4LH2` | raydium_launchlab | 1 | 6 | 1.8111705 | 1.7374962 | -0.07367428 | 58 | 2026-09-10T12:11:13Z | `3xxBNoCoebqD1r2PQBDrUdAbkwvGofVScLwEEsX1Xx3oR6871pnNRyf7SjVY7P544mdWg3djzP2MwR8fLcwNDueg` | `h3kMexdxQrDYKXZgK7Y2Axiu2mKEcKWp44WUSaYcYxNi9MmJGpm4PLGzUChWoiBQAG7cYt5HQbSqJnWQpXHd8Bf` |
| 21 | QQQx | `CxNFsqNjJoGnTyzTpp8EizW1RAjyH76PTdzgjrfDTHeN` | raydium_launchlab | 1 | 5 | 0.57071106 | 0.62654852 | 0.05583746 | 48 | 2026-09-10T12:18:57Z | `2UQ8mrZx9vXjrA98fHxooJAkp6FnyihABjU9MZ4WWeJ8K4sYPvSTncYVjtePdurdx87uhbZNoKvPDX5bbwUwuLis` | `3FGrHHmSkvV2vTM8BAo23ekSDctTsFyvJbGwBikZH3MjwhGFRCeCPXXputiHH2uhirWaeLws8C9h3zB1bVJBPh8h` |
| 22 | NVDAx | `6EZ8jDYyZzKpgAybS7x2dYX1a4ApjC2gqG6TXPhPpump` | pumpfun_bonding_curve | 1 | 4 | 1.3556666 | 1.1258205 | -0.22984607 | 24 | 2026-09-10T12:38:21Z | `8UDfjfenPxy3EyAtC7YKVozi6BAHmJwFBKW2iKaurYpF79wJeGEU1b7F4UiC1xSMVbsGz2Qfqc7V4ZWd1fHyfPm` | `2KpuULaKXswSyKJz18Nv3pNUvHLkcKQGmZdU7uZWQTVQJQFR8n3iRbrMaBgr9J1znD6yhZdkePaSokacKsUC7eSq` |
| 23 | NVDAx | `GBbH8GRDU1n6F5Kcdvtsgdvnxo2omfjyHDnwQQi7ZVPE` | raydium_launchlab | 1 | 4 | 1.1274672 | 1.2453331 | 0.11786589 | 32 | 2026-09-10T12:43:12Z | `AVWUNoGWbvoDM1TyAxXTj1PW5xniGZMsmsVndMRtgtvWcatL59DZQbTLTFi5yzAkerVU2eJw9hYdwrq75otA846` | `4C7iRGr8ND85qbXMWs1S8WPyeF6WK3AjqUJ9PRDrhxjskjcUMtY7bx9kG9xfPq3Zu4e6QFd6Rd4yroMHw9cRh7aV` |
| 24 | SPYx | `9y5g1SiYBrSPqLnCYPtzew7NgGn1sNY8s6Wq2PaBZzX4` | raydium_launchlab | 1 | 6 | 0.39028529 | 0.4589388 | 0.06865351 | 56 | 2026-09-10T12:53:08Z | `2fAc9DejeMSytaPZwKfjBJC8cRKRuMctemfrtGf1bc8sZEPVzZeisrpqSMLzaNiabnGJkBYBHZ7UAkey8bSP2HMT` | `5Bi4RKEWi9bmxFEjRdgEX8HWvTku8cEmrwduEg2UfanprVUBGf5dsEvFg9jtszxGgUHCuCH3kEH9eDA3o15pLFfD` |
| 25 | WBTC | `A4e7YMg3LXbzpj1CTvPD5oPsx9EStS1a3ku4CxLKpMk9` | raydium_launchlab | 1 | 4 | 0.00232766 | 0.00474051 | 0.00241285 | 61 | 2026-09-10T13:21:06Z | `SyB3eLuGTS6LadTTMxgWNXpKPV5QedgYxBSHdmPetc4Y4uaWpY1R87W3gtA3LEi8sseQi3DnPSbCPVydNqccgxk` | `h6Rez2yxyeMmmr6QSza2hZWPnrXWnWw2f2CYkRQa7LuByuUBobEqEggHJLnvcNXS3hPM5ZZrfU3RaPqAUBG7pzV` |
| 26 | WBTC | `2jfs14RSphRVwEtzHr9tbaiAVas2DHvFgyHEtGfYpump` | pumpfun_bonding_curve | 1 | 6 | 0.00388526 | 0.00553297 | 0.00164771 | 70 | 2026-09-10T13:44:41Z | `EZCKpWdCwo3frTGyhb7RkNW331Ls4BqhWT7YmcnZvZ7Je5zAQnB38iiMLzNf9MxvXVuQa4J3ngwr6xSyuV2qyPQ` | `3XsM8m6Q2zS9HczbFDH3Sdmo8BbPcc3dXHs5ggiEVECVPcF6fGfiH64ixFJxg9f8hq2yP37DqfvJ7vkGJ84H4RmV` |
| 27 | WBTC | `Gfn4tx4bBa9yqM82qz81PPZN1AxdUDT2dFg2EQHLpump` | pumpfun_bonding_curve | 1 | 1 | 0.00388137 | 0.00415867 | 0.0002773 | 5 | 2026-09-10T13:51:53Z | `38zTP1Um13BHYShUxSQgtgKu3ZwvaEw8WYbWsFu4oSdWaG2iH44xhLkNq9Q3MzjsyP2WZdypPrnhVBhj87Y3xgie` | `e1DcyDKA3pqoWQNkxSPKvfB8gLerE9jqaRrQqFRFN1CUxvmKCpja2e4JW1y9Eu2VY3EkqXgBgczQc1UKPEzoYdV` |
| 28 | NVDAx | `FWgko75YFxPg2NVKAcxujFthmnPYnFswpGpFWbMSCAFL` | raydium_launchlab | 3 | 13 | 3.1036958 | 3.7683026 | 0.66460683 | 546 | 2026-09-10T13:59:31Z | `vacfZEmU796R6jZTnQxk3Xx1eEd9P7HemaWFBGfrG1XErVyZW8bAQ2GnRHpNA2qPyPA2VF1FZHgGaBGYA2fEZD5` | `2DFzDeAoMCnXmd9TqxxtaaQJtNU6W4LGGngXvDUwbx7dy8K9AggXSYRTwEYnPzrUUTxJHKYqsYyfNawDFMDv4A7U` |
| 29 | SPYx | `EPbDEKALwZuRFPgTsRKpQS6hhaYbHvLbDXUF883A42Y5` | raydium_launchlab | 2 | 6 | 0.56502401 | 0.6403994 | 0.07537539 | 52 | 2026-09-10T14:36:57Z | `42QGcCseexatUKVk4rKVjhsxZvwZYoKtxWnzaWN7EfHwrph3gr4NXyFkqcdRcETfF3easoj1XMHfPpqLFg26zjVp` | `4M9NUbuRPaWTTFZyfoRpnLZpznKpNrpWbTjkdKp2R6h8Y3teqpoFy8SUhPHKkWSm3qfGwjCALKvn9qubQWQGbo1s` |
| 30 | DOGE | `3Xejo4PD9QX4u2BjmWUESK5L8iBH8BHu8H6yQH33pump` | pumpfun_bonding_curve | 1 | 3 | 2147.1515 | 2520.7891 | 373.63766 | 33 | 2026-09-10T14:43:44Z | `2e9fX9YTe95M68Y6xizESLSNXj28Rcraq8TmHkxuraaDFDuKaxcJhiCXrMBa2BDG1hCDdEE6eiLjDtWFuNt3Vxxo` | `4UrWXpPMagguEjycQb5XekSoEJJWtPLWDXANmfd4aq9152wrFJAwshdveJf1eC23PmPkiiGsXzsJPHgXuzSw349v` |
| 31 | SPYx | `A3Sdj2V46FG1zrBgWEerCvcjShohu7X4WtpFfn9Qpump` | pumpfun_bonding_curve | 1 | 3 | 0.23888101 | 0.25099774 | 0.01211673 | 20 | 2026-09-10T14:44:48Z | `Rmnygv7AU5zWH62rybhNNJAUt6rv8cdxB2doaWLDhPmqzL5UU8H9PghvNmsDr4jUWbTBgLBh4gVizSeNqYPhSmC` | `vNndgmEorwApUpBcMG8wc2PwaWpDw4dbiAWpgyeyWNpaYF4tz9ysJb37Q7ufcgzjdA81bXSWhz7XdWJ4wjajmqX` |
| 32 | DOGE | `57bkKwBKSNXfBKgziCkF4rQKCWwpHfPQzs6VxyNp1x2W` | raydium_launchlab | 2 | 11 | 8946.4644 | 11835.238 | 2888.7738 | 194 | 2026-09-10T15:16:32Z | `5yZi39sqWBZfkPU1iewYh1m1Vg5D4viBs8kYiR9tsjuE3jdciXCGA8yJXYgUxf3EDHu13JAAYHpotTf9UMq1tTbo` | `36ipreAqVjYPgsdeEtbPnjA82AeghosRBuqKgeYbQPFjwgSENjMBoF2thmHzGKQxQLVveDFVtqVSrTEW5HV3mhz1` |
| 33 | DOGE | `Fx5fT6FEFNubkzAUeX4ufYYXykYEa8uRS9bXfVnvgbwb` | raydium_launchlab | 1 | 6 | 9542.8954 | 8948.5969 | -594.29841 | 56 | 2026-09-10T15:16:42Z | `EHUQ64fypR3wbNPw2VznyF1hXTaz8RioMUtaduVX7B5oJ8rtD8yNLjSkFbRFTU4iD9Xm4K6S7YZQYXqfGRLyZNL` | `9Qko6k3YLx1m3yTAXqhzGPBHCNB2vnHPWz7FFF8Fc37Ti4ACumrWMmKad9QqTDwS7mk611KAZ1G1Vcb6zJsyNNS` |
| 34 | NVDAx | `jjGdUJkeeuiod4fHgnxemUJSne8sFBH7awfjyLDSTNK` | raydium_launchlab | 2 | 9 | 2.2866935 | 2.1576536 | -0.1290399 | 299 | 2026-09-10T15:17:59Z | `63SrygCNoMbQH3wirjauzswnC4Wgn3PnfCWdey54UPBWLjaD3Uxo7v6dVUcDRPsqR2sJXH7wK7dhdjLH6cr2VvKw` | `5yHxR6hxhrmDADQWjUqBNyuNtxvGjGRbFtKAVNWBpiuL9Wg2Va2BfjDpc2tc6vKj5UX63TLgUqojXCo47CbjJtof` |
| 35 | NVDAx | `FYRf7hVbW3GnFz3LvLU9PiN9UQ5PJWZDBgWaZxn3pump` | pumpfun_bonding_curve | 1 | 2 | 1.3720161 | 1.3688911 | -0.00312496 | 10 | 2026-09-10T15:19:04Z | `29EMzsGeWBNUtXKDoqBHGf9AcBTJVYz82RP6zffr6feJRKsJ91qxpT1ueZLrxGJq1n8HFFs8iUiX3djTUSoxeqjB` | `5fQRGYq66eRBkxVxkyLzfNyzwC6GkCK1G4HhCrUTSA5188Rn2RrVLJZigXHREYnhVLeEZySC5iG9Et7T7MWio9Tf` |
| 36 | SPYx | `8JdwFTjGx9BcSwpnKS7rHeZYWu1MGRqR12FnQNpHLBTw` | raydium_launchlab | 1 | 5 | 0.32686596 | 0.30255702 | -0.02430894 | 34 | 2026-09-10T15:21:58Z | `3jAHLMhnRffxqSMFtsEcByxti24hHuySqNoC53swZ96xyVxUFaL8DbVm6xxHmnZYWDEoxUamjhujtjfyzihUdH4J` | `5g44J11QCYeR7TjbEpuseQvBmxUSRSVrJk1LeHgExLuzkgBudNc6NrEbcXXCPvpLM5EGcfUM2Mw2C8iu4edN23Y1` |
| 37 | NVDAx | `3qdfuoagEeKUyJsb8ocHgvaP6du32vrwQNzgxNijpump` | pumpfun_bonding_curve | 1 | 6 | 1.1410646 | 1.1921976 | 0.05113298 | 60 | 2026-09-10T15:30:06Z | `mFj4yuukPBPY9BsD4kDH2D5c1Av7aefof3jDE2BSBnbDmoXBqSpZV2Q3XhaK3dEDNinHqTZtdqG8qrju7x6McX4` | `3JTofA9BECpycshm1v5y2T3nJ8yqDVML3G4sTNzWBrjiSYXabDiT58hUrw3ZTo3wK7r9Xs8rv7JgSPrU1XSqWL8a` |
| 38 | NVDAx | `GQfXFJrWFkDGcSSs5ARCfEkg7F2A3714TYPyJnBfpump` | pumpfun_bonding_curve | 2 | 7 | 3.2731604 | 3.2533683 | -0.01979208 | 135 | 2026-09-10T15:45:07Z | `TAi7dR5eMJ4yFtvmSqMJyaLy6Z8XbYRvp29AsEm5oCAXRT35Fc4u4gqJHzimKq256rS5JvPCzU7aWn5KRGb7GeL` | `54p1JbjsJ53BbZzvhbtck3x7WG1oSgKCcVv7m35DNZyPf7UiNtgZgF1cCmGLEwULECfUFS3iaxpyeL84WeeRuK9t` |
| 39 | WBTC | `BqnLPe4rRJc5qAfKzS6jGSV6KH22sVHns9mEUvBwX3Nc` | raydium_launchlab | 1 | 6 | 0.00555497 | 0.00585862 | 0.00030365 | 59 | 2026-09-10T15:50:28Z | `3CE8bYuyYk3y4QkGCrwzTaicYrqrjNJoA6aTuHb1WBZr3P4YZ8BMYJvLV4nkgFTQYJAiafoxcgF9RvLAxecYqfRm` | `4PPUBCLsbwm1VanbHJsNM5nYkP4T3DP64xyGWa2ZihELfAVJ9Pr8vNtPpmEc5CyMzGGnJpncR6GwJvDfdESLLFJj` |
| 40 | DOGE | `6SjTfCMqGgupFkCPUcEVjm28DfVWFxgxaQBpb1jZd2SM` | raydium_launchlab | 2 | 12 | 7121.5194 | 5501.9974 | -1619.522 | 68 | 2026-09-10T15:57:21Z | `3eC1Vo3VnkGRk6FvgWCtKVGArxUmks3eF2iGtR3RnrRHy8A8tVMgU13cNAVMMxB97cH7jujBDhETSs4FacQiZVgM` | `3pd35NpEbxCNtd75RAbq8iRCi6P7QoaSjV54EWCQhB659o7tjBfFhm3qtd9E4V7pVbUydAaPZSB6nao7HuLQJtbv` |
| 41 | WBTC | `BTHAqqsPAZuZGYZXuydP1jm8GMXRisodsjhNg9ZHpump` | pumpfun_bonding_curve | 1 | 1 | 0.00154945 | 0.00151116 | -3.829e-05 | 6 | 2026-09-10T15:58:29Z | `MoRV8BVZFHNRsizdcJaZWEZZpEm6kc26gnv1RCKBtzTQV1oxeTbX3mxcsGG8sx9hRrKQXUv8RWgBxaHgfzBi5pm` | `3LiQ49khiqZYmd9YXM4EZDvkpAZQh6ffcXuHqS2a6ZocEe65us6XjqvpwUSXkhPJpmjgLHjW7a4AGPwYfhy4tDYg` |
| 42 | NVDAx | `5NXmbuxZbC3m7zWaR8Q9BrYbEd2NyktifqjU2MFicctT` | pumpfun_bonding_curve | 1 | 6 | 1.8147928 | 1.8989102 | 0.08411739 | 59 | 2026-09-10T16:10:40Z | `ALS5vtRGVf7MZx8TE3xPSNEXiWbsJMXDdCYPPbbsEfskt5WJBxKr9kWmiGGKT45EVg9XxqogFiEFdxAeNTENXWa` | `k4ZMRbEY5pDmd227FgVr8Q7tmohqxk3mSnCKDCYPx9tztmHysHmQXMuJcXTtjdY3Pq3UADEKgJW32RzB9GvE6CT` |
| 43 | DOGE | `HeiWAKxiJycUz4u3dHn8una5JGTCDWjrHy1anDnjpump` | pumpfun_bonding_curve | 1 | 1 | 1417.209 | 1362.995 | -54.213978 | 6 | 2026-09-10T16:18:14Z | `3XRdNvC5nUG1dCvrNJPBem6Fe693VU9FFawSmTnXjmBc6WcukJS8N4WgmNJcwnem4WEngU5XJcMShrvTkV6vcWaR` | `4jrVTMSoNHceDWRTFkQdS6MvF4K5aQymYQbLzdTZSBdXmdMSP4WuBYU4MV7Fn2tbE7CjbedM8Kk1XtT2Uiun7kJb` |
| 44 | DOGE | `8UQKdoUCcEzC4HnE8aLHAhoCmzmeUTy6yrhEFZ9jpump` | pumpfun_bonding_curve | 2 | 10 | 7094.9025 | 8145.4159 | 1050.5134 | 115 | 2026-09-10T16:30:20Z | `5TMcvYEgoH8qZHUzq4xCDhcgwByeb9Mk17p14w7M3JfY1aVmw1pYabmL8sFpbpLBSndA1N718zZ1QZkyLUP7aECm` | `3TuGi9tZdviwzAxvR92ebheD6ySaKp14pJaELf7piWvTFKNsJHJffuk2xqf37WrkwEcfsbqzy7noMDGWRXZQpeRX` |
| 45 | SPYx | `HKUcFJbgYt7HLe7GeobY2nP4KYVruXkXrRzD1facpump` | pumpfun_bonding_curve | 1 | 1 | 0.54776541 | 0.53424032 | -0.01352509 | 6 | 2026-09-10T16:52:53Z | `5qPNVPqbbjnpNp8EDjjCozqm1UBvk6h6PTiSmbHdYVvLS3Ug2Lu3JWsagBuvcznpjPPBr4CKVVSDMsA3J2VS8EQR` | `3CXriBw8jhWjWjsPrK96wVZEggSeZ6epszeSxEHChP6En6ucZennMkJxFUcRTgV55BedsTj4cve7Wugh6sfSaVCY` |
| 46 | SPYx | `6EkTUHNrQy9XQfaiafgFxn8CYXCbwU2Dd9QHiAVq9tXZ` | raydium_launchlab | 1 | 1 | 0.39223915 | 0.38452958 | -0.00770957 | 6 | 2026-09-10T17:31:55Z | `Jex93Xo3i9YtqqXng3M8AJuNCXaCcZFbW7SdzrXbwQGGM2mBiS3c9kEZEwdVwvDi6PqKL5bdQUnc1NfcMVq843N` | `4p89UcHB3KsPEXY6yQUPhMJ71JVAQsfWqforVBqT4bBQ837ZxoEpbVgm8vAHwne94YX1igj3e9fuaXek39nRjW4J` |
| 47 | NVDAx | `9vn1pqfyeLieVF7NVaTgdhkRjuBg5pZboPQWnWa4hzXC` | raydium_launchlab | 2 | 7 | 2.1952258 | 2.7609852 | 0.56575948 | 584 | 2026-09-10T17:34:27Z | `5YvBw9voss8EWuCKuChF9KwSQEMCMpNGUBWdSqx2EK2inTj5QZ1sorkrhAEcroqeYs3gaQgapqZ4dPBjJMxm6H7B` | `2UYDhq17PrFiLWb115Gj1ijTWSQ5uWJtFcQ5CR2ToFGd7Co2WyHsHMWnNLJLU7uipwnsLeuvYnyj9fNSdhGsi9gb` |
| 48 | NVDAx | `HNwFLWMyPYvuTCmFx7hajoquTqMcNyn2LPerCAzuABdm` | raydium_launchlab | 1 | 6 | 1.3692776 | 1.6798241 | 0.31054659 | 64 | 2026-09-10T17:52:08Z | `HrrAfAcW2AioUfLdLXLEQENq6hsKnM8fq5wAQPJmFREy7wmV1HjEvi1mbcV2778yM96fmXf5Jjt4NQiDcNF5Ebc` | `As2XLxaFeEbaqNiuN599meMAQS4Hk3sVesr6sWwTehbC1RFPXbywEXgf6JE2C6Rys9U9mbCiMx7DatJyzzpC3US` |
| 49 | WBTC | `GfeqmzidJVKMHu2VibLUdRdP1onbUGjHMBhBiGdc9Cfi` | raydium_launchlab | 1 | 8 | 0.00388137 | 0.00782263 | 0.00394126 | 67 | 2026-09-10T17:58:44Z | `2sF2goJ2qqRTL49inZU66KU5F2pT7Um1g7z1xgMfnjR3jGW2gRL8f3Fe8G83EC4QViH3ZujdvfNH7FYZ4Aq3BqXL` | `rtVwgZaqBcJnKbdVhy5QWaG1xMbstbjchGGZ4JrN5LbGCbV7ERuXiYnoGo2jpTtmXe5mvGJaV4mFS6fE3z7aKL7` |
| 50 | DOGE | `E7nxXMeEHYHzEMedmHqkkjNd5uiP5KRhRRTnzVQBvRaM` | raydium_launchlab | 1 | 2 | 2141.797 | 2112.5316 | -29.265351 | 6 | 2026-09-10T18:19:00Z | `griHWU5vCRvcsMf2RKY77atPrnLdZAXV3Gc123ZXvSSHFNtZ6HVjG9LN9KrS8dnaziG8DQmwQCLJ1vvFVYusd7k` | `52PZ2ayvma7qMChJPVcbtAsquoGEztiUN5FQJZDjsCNfE85h52VmzJtBteJ68oQmaX8psmTJpqrAuoNq9bCEp2sF` |
| 51 | QQQx | `D1DWrg8xcyrBsSv7nhXFCD5JWHDTziSVojrLw4ehgXMk` | raydium_launchlab | 1 | 4 | 0.99874436 | 1.066228 | 0.06748363 | 38 | 2026-09-10T18:36:52Z | `3ZaNhE2sLGiLcCiLn7tSinNWJFaHFRxnXsj2feaYXhPc3NeXHRJCi8vSVpG16K9GxAdPLhjktQ7ixF72x8SR3WAs` | `4xAsJdTkvLaqh7WJUMUSkWJhTA8bYawqWN1wKY6uL2VouRY53wKgX9fAdiLQqiD2bQwfrWpVbHPYKFTuSaN6wLpL` |
| 52 | WBTC | `HzJQbqpQcgMGocE1K3yWQ4ZfN6eXruy4TqJg2tSoitt` | raydium_launchlab | 2 | 9 | 0.00904945 | 0.00873486 | -0.00031459 | 6489 | 2026-09-10T18:43:53Z | `5vruVK6PuUNhMogtMcqQ5D6fGfCG5haTNN6dwn1zn4XpsvRfkjjZHg6ZLZqdYLFn5BiMyvUMtxYxg8Xbf1ipseeR` | `4Jq7kLkZ6uMMpFpLvvmuyz28H7knmrTW2fTToT1BtsT4dCQjXcgetMgfHFV1fGzddEwd84TX9mis28XK3EkQwF5p` |
| 53 | WBTC | `83Qwo6HFhbpTA5E9qEpHrfbVZckXfpnbZfRDjJEupump` | pumpfun_bonding_curve | 1 | 1 | 0.00387169 | 0.00430605 | 0.00043436 | 6 | 2026-09-10T18:44:02Z | `2ixq5g4HF1QaLfc3pb6tif5TdQ8mGnXRiSp2BnNkfLQhYpqDGZ16xKmUrXETm9Svymioe2kCgzCNoYCyjXpYcBQb` | `67GJkfPvAi5mg6rmHHSWCMp1Km3QK3yeDjQ5gZXiLKeMGkn3WC2jFNCe76ekNasViy6wh3Wk2W9phYRm7bfui7hq` |
| 54 | NVDAx | `A7dJiwmmAkjtiF4K3suvFQeHtiqxSTHYgryCgjFupump` | pumpfun_bonding_curve | 2 | 11 | 2.7330889 | 2.6950044 | -0.03808455 | 141 | 2026-09-10T19:05:40Z | `2n22YRFNshzkknT8Esa7D5BZVjLWgc9XwYJdRrW3kz226P1z8QY4ZqxMc9JrU9cX8XxGGjhF4EzNbX3HX6hZQ4yU` | `3kGq6Vg42ZMTbg7V6ieEwmnPSHvB6Q9LgvBWUNQeZjk12KT5TYG4ddZefgCBXFxooHNYLrkbULtTnYgHNqSJBH5b` |
| 55 | QQQx | `Cq8TZGJpQPeW41jdbhUPo1fMy11Ut4BT72HoELrUp2xz` | raydium_launchlab | 2 | 10 | 0.68485328 | 0.99725737 | 0.31240409 | 1321 | 2026-09-10T19:13:07Z | `3u9ibvrnFzXRzvpdn95mKU2LaCGXj5pF4ExRxvCYu39M7NpZ39eSp7hxWfA7J5Aqs4fkigr2txC6BRybLf61h6Dz` | `5vGgpNPLCRSFNRFkbnEjGR939qNmob9H7mPBWMc3PQTkxvtEpB4VB8hVChuvLCStTe34xCPMn9Hustun7JW8LMLb` |
| 56 | QQQx | `3WtHcSGkti2vnk9iNnfhzeETcz4G1rguw5Gzs7vKfPFp` | raydium_launchlab | 1 | 2 | 0.25681998 | 0.31701118 | 0.0601912 | 6 | 2026-09-10T19:23:22Z | `5JKNEc4txGUNttZ5VjKTK3JegAsGKudWWd2LiRTWo5GUWiGEmpRhaYqvkmT5rBWP9gssHYcpBtUjzpa2ADEBdWA9` | `38NcGTMTeBCSXVQheNqpiSQ7vfbHzLsHJYa5h3jSWWXq9TUTcNbJjWJjU1vD6Y59BkMryjNCaqNvyVFWEX8TrXPs` |
| 57 | WBTC | `2AJ4T3DMYfAvJsNCaCHNAjHdvNfpAvD7ESfCqbQtpump` | pumpfun_bonding_curve | 1 | 1 | 0.0038872 | 0.00379119 | -9.601e-05 | 6 | 2026-09-10T19:28:52Z | `3Lv44acaex6ZLKsnh58BeEJgm89vJ4ynqXmgK7SWpXpqi27x7WxmuJqUgLqL5S5VB35fHv9ubY4xaD5qQmroP4YX` | `3UxLhX1Xfyu3gfPSSsFES2AAd1uLVhUM6PC9epLp6mWfBdJkw4saaekHoodq5nBV9cxQCA1zmNHZkwXajftnMonC` |
| 58 | WBTC | `EvHUJX4S7fjvLynuxny8Z9TuSHgLUJroDQqjEvUapump` | pumpfun_bonding_curve | 1 | 1 | 0.00388526 | 0.00384863 | -3.663e-05 | 6 | 2026-09-10T19:40:20Z | `4LQ77zJdehSztnD2cmC5WTSDjzCHg1xMhNb1rMdows6K7ebQEAj8QJauzE9i7g8uwk9GQjNHQ6qdrcZLu7N9JHm8` | `5Q6bBpG17Z3y6SkMoyvrpCBWHreqRKtpKPL2r9M81zAbiH3CxB5nH77YcM16EgGmAb5NHoPypJFdaqyEmmFWkbXp` |
| 59 | QQQx | `DgFh5AAQZ4ZNtNpWviQf77Hgm2HZw9WKTgsqUBpypump` | pumpfun_bonding_curve | 1 | 6 | 0.4280333 | 0.42169785 | -0.00633545 | 61 | 2026-09-10T20:01:50Z | `4ioxXdLpZtcCBKtYqF1Gd3V59cum66PMYRuNKqiRKwkkFkxtygxY2GWwJxLaUPg72B8FYLVT1YDP4d8hRfqSBU3b` | `5yspzD7UG1rmzqw1iurDCoingcSRDCxjW5UixsGAd4t6doEUKFLbVH8rzKJyWJXrUfTVR6FfeRfqomYdk2wxVR73` |
| 60 | QQQx | `53cRfjnsJnwpCQtmJCUQ9LNfutSsPqBpGDrNHEP3xHbE` | raydium_launchlab | 1 | 2 | 0.25681998 | 0.27982873 | 0.02300875 | 4 | 2026-09-10T20:03:46Z | `nx3oCS2jPxY3JDW246L97oDHGK7C6KcT3iNwdWQEuyysPiud4EbSV3sWcqerccu3mMrzJiw3tpnvMnw12xDu8Vt` | `5kj8XzSemMu9eXusezyR6NzvaFK3n1D7KUvo5RuQzYT7rctXWtuUzvk5ADLUKoB25ZdgqWdo4Z2tjxBPeqNNFczR` |
| 61 | DOGE | `BvygBW3hgtcMpTRJXe6GYyndySoXSc3oYmQXncehQyUn` | raydium_launchlab | 1 | 4 | 2967.2998 | 2978.1493 | 10.849547 | 29 | 2026-09-10T20:06:28Z | `32LcG1fJeLiHA2JeNdq5DSunr961VZjbwnHTXPmc4b6kQmHfTpr94hsEiXoNjPXceMJ9HM19Rork2xgzVzBGSjpV` | `3Y9az7miKnVeyc42Y8s1k5gc9unGt687zR3XX6vSKUJZftjv8HD4GLutqiPk8gF2rT4pwDZTbnSmrFC1EeawZE7J` |
| 62 | WBTC | `5Q381As3jnGG3rJhF1ay9QFx9yc9XWUabYjQSW1nye5W` | raydium_launchlab | 1 | 4 | 0.00543936 | 0.00770155 | 0.00226219 | 38 | 2026-09-10T20:19:26Z | `G5qaqxTX4FhhHZM5AfT7pwbXMdd2qkDLeoMSD6dWK9ED2D5ZX2nFCyv6fwFNiiT5ro2qziUVPaBJMzF2iX5cXW6` | `uR4Z6DqT9p8xw2VZkaqXFLspXVuyRAxZxDp1oswGAP2X5An65ov6ssye74nAbJgifojezUHyrpdWThf24idRL3D` |
| 63 | SPYx | `D3gT1WASfzgtvFV5aHwdCfuhKXubMCUpDeTz8VcD3y7K` | raydium_launchlab | 1 | 8 | 0.45875638 | 0.75628429 | 0.29752791 | 76 | 2026-09-10T20:21:40Z | `45cXNNDUNcKX4KZW4mcHVgzaezaB1zcMR52hUiKTuwfN7E8amJDY7mkgcB9ghC3d4EkVMEYqsdCcXZmeVfBEY2sd` | `2bJrTk2PHsZm96pBuPJbgNFLD1iUYPFWm17SM3eTtcJhEYZc9QefRTgTkoBQdCZNksEhaipaHCXnHLpgTikmHsfC` |
| 64 | DOGE | `FrRnnqEXDWCfPe9HMx4KHmELeYqXsgMTeVZDKJ3hwZNj` | raydium_launchlab | 2 | 9 | 7121.5194 | 5062.7826 | -2058.7368 | 40 | 2026-09-10T20:22:53Z | `3gHUEkvyCmgcg48efSBJeXT4z8ML4pFj1HAM4AXSAvDXkQJh1YW7Jif7GHgBeXUiZTgrh59FDf6g7aZN42ArN7GN` | `Mtggz73T5XpSSy8TRD6jxLADgchzAV827n8jpoHS5hy2tfKjqVu4NVeVZzrSmSE1UDKRrZeUMiHJ2vRJbJkmphn` |
| 65 | NVDAx | `CW6vSda1s5GdXWGjiCLLFPWQpzbRsiUooQK8HDScTFt6` | raydium_launchlab | 2 | 9 | 4.5642585 | 7.5192053 | 2.9549468 | 526 | 2026-09-10T20:44:16Z | `2KNgLqbmTdTuKi9yc9yEnQPspNZv56gDMJEc3mhLFNZK8aHNGXizekkgv4FQBPoPsXJf1EZrNrwNquQe6uFQyDDn` | `2PVUyQsrVKGBvQVrQA6Dmcd1dTcHS88G2LaTk4Qqz7GbjV2TsvYiHEbM8BTw3AktXszZT72p6kkc51Bd9rohXSZG` |
| 66 | SPYx | `AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi` | raydium_launchlab | 2 | 11 | 0.7844783 | 1.2613351 | 0.47685683 | 796 | 2026-09-10T20:58:53Z | `5UcytnfM5xskupLQ2v4FzbqJCqhMx1HLhKEfox7B2rnGEqW71wbjLgb1CEiuGqMgssDDGtabzsQJZviRTLkSo5KC` | `5fPNVxxiFAGhjv6Sb9uNMHBMxxhjZToGobTLLHUjSMufdGAXa6us9d5FERyJby61q2LZVfApGKL57daLdzdoUo8e` |
| 67 | DOGE | `hcEvE2aJ7GWUq1Vmea8QqRDibcSsLY8qZRJsTCfSTNK` | raydium_launchlab | 1 | 2 | 3560.7597 | 3656.3703 | 95.610632 | 6 | 2026-09-10T20:59:52Z | `3isr9j7rWECHMdW15cdhMsZNKGK86Cz4EboC36aA6rPrVRUFxrUTLiRSXhr98Gmzo8ivU9XnegA1i3zTNLooFXDD` | `7eVao1dfeDrNA9skibE27XrsNfWzDVQ1tNTwbWKFEevtqdQqpo58MHMNX5cAmRTRU3TVNLUtZ5Ec6RqCpsjdSbE` |
| 68 | WBTC | `JBncvYeaCQME9ikCpHU9QnxHjx5CbQWH5enBCnks5AMf` | raydium_launchlab | 1 | 3 | 0.00544208 | 0.00791943 | 0.00247735 | 35 | 2026-09-10T21:08:02Z | `3r8swwQJ39zafD68d934RmgXuNbHsFci1hMkSkyG5GfyLycBYgp7LTWssSJbEovgNy3Eqs2o3ucMEv88unZbT4Ag` | `2EAZKSVZSgvHTAYMExr1Hp2KMHcVoVdV5gT9qxP1eKuXe3DxihKaDCe9BNwA4Rr68ekhZHe1mcUXWDevUNSYpcBm` |
| 69 | NVDAx | `EkpiYcEbHAPLLUvwYQUccZ2zaoP95XApRpZ81mqSpump` | pumpfun_bonding_curve | 1 | 1 | 0.82851873 | 0.80806144 | -0.02045729 | 6 | 2026-09-10T21:10:30Z | `2PRKuJuyxmoZ24XGJsEPvJJn6QrQS9XaSPejdFdZkWiiXnJiL9Q2ViG2CnFTdxVr83ssgNdnLr51qdExvULZrnbz` | `3GGTP3BmrUAPnhDvFaU3uDexZy5ERcFAKWysZFQumXcxh3vAv8Sq96fPFjWqcX9sFjBKL62KmFjfDU9PJZ1edKmS` |
| 70 | SPYx | `sA4Fx845FfFrK7Gb9wp4gMnMpKPCKHuqud4jfWHnJt3` | raydium_launchlab | 1 | 6 | 0.45761235 | 0.52911737 | 0.07150502 | 74 | 2026-09-10T21:14:02Z | `4hRmKxYiWuFvZHjH13Pj7GLUVpEBHb58eFJzCgSrqcy9YgC6omyFHGEDBftPM7LMwVWD5HxTRCXGT7v9RaErZ9Bq` | `2ZPKMZLsWSs4GezuyK87k5pUNuHGEvgAYN7X89oGGoaXThLWfXLTrf7prmzfCM8N1qp114dTaEPgtbdD1hBwpSW1` |
| 71 | SPYx | `D24GZ6t8fsmkzhk9NLkEi4GA3ZVjFwYRPZ15BUY4pump` | pumpfun_bonding_curve | 1 | 6 | 0.32686596 | 0.29647735 | -0.03038861 | 51 | 2026-09-10T21:14:20Z | `27qyW3WjSZskwRJKFUugeRDUUWEDkoGDHBt9vUtP4RJfLGQNvm27NS6XX1ZJ9o5xSd3qZEVm9mPb9rCdjKiPeBFh` | `5jgmEiDhS2zYAtitkLysDknzY2LeHrBJCqSLadwgLSC3Rcug3kAw8PRQ2JmhBLRm46xdegwmdvZkd8pSPNcsr2P3` |
| 72 | WBTC | `2UVDQZ4CB66CmJ3kXZx3ba6nzJbBhbpJsxRFT6J29c9z` | raydium_cpmm | 1 | 5 | 0.00388526 | 0.00439997 | 0.00051471 | 64 | 2026-09-10T21:21:08Z | `3YqXYTSJrECSteq6PXdsY5DR22KmSC3hKUWbcPfLeU3HtFUotA3F5yUsYe79Ah5W935RHSSdtkzrg5CNtdzSj61R` | `5yQ2Gr67od3dKMeFETwdfUwfKiCR9gMqWHM378waQoQLU9DGtH1CcR62UpLAnFLD6Mn9cKxYeWKT7Lw19Grj639Z` |
| 73 | SPYx | `9P8516DYsmRdpxrWDthcFHCmdktoUS7ou9BHBDwTpump` | pumpfun_bonding_curve | 1 | 8 | 1.0459711 | 1.4246851 | 0.37871403 | 44 | 2026-09-10T21:21:48Z | `4HxF2Wzs1h4b78eHPfnYu7oUe33uNgQRB7PCqZ888JPsyAVpozayqg5tFRpMXz9TqyT731FCrg4xXRra167SfJKQ` | `58uGVKQFAHPezv3fLA9GvGdsg57SoVXSVRRRzYx8CuwtnQaEbhtHq3NQbXQ8q1mUY45kaWXn8EiBQfuj97iaiLWz` |
| 74 | SPYx | `33YWY5A6cHd6tyS6NrjhAAZfVKYNtS9qgYXg4Gmxeptx` | raydium_launchlab | 1 | 1 | 1.2028668 | 1.2861312 | 0.08326446 | 6 | 2026-09-10T21:22:05Z | `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo` | `468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD` |
| 75 | SPYx | `HTCEfrNy5aXkgxtKhQNu15rQ5dbvb6s55SuB6MCWSTNK` | raydium_launchlab | 1 | 2 | 0.23534349 | 0.23953319 | 0.0041897 | 5 | 2026-09-10T21:22:24Z | `2UjsCPnYsFWKfnayHJzsp7fSLUYfToBWdB83LtyFoTNufqRSBVG7vCBQSvL85He6L11vx4QhCbXB74vc9T62YVVv` | `67BuTFXKJ7531sEoqY5DJRaZtLfurF6Qs98Un3sM9wr4bGkGHhVXJ3tqhDtMsgSsk4ymaH5JDVULwVsq7N5DretR` |
| 76 | SPYx | `8N1JqzCd3jv6nQww8TyxdXv4dgApMSWgiPc9iuhJ9ti4` | raydium_cpmm | 1 | 6 | 0.39223915 | 0.61610073 | 0.22386158 | 91 | 2026-09-10T21:26:17Z | `3bhArJeD6nhccCaVWQgMVQaxfv1i8ta8qvudbprrtHu1bb2z5i4KQidnbt1obifRewotT8ss5niGKkR1X9LEjnic` | `5wVqVAawZ88Q436gL9mesDM2optnBpuDnyNxxC2v5h2jAZu6gLSswCNvNcQLWyJGZpCMsJCKEDAcxN8iis34oE7t` |
| 77 | SPYx | `7WdhYQ9hDCuXPu87CcHcfB7qxZAn8QhkRZpLUmnAjXpd` | raydium_launchlab | 1 | 6 | 0.45761235 | 0.7034874 | 0.24587505 | 67 | 2026-09-10T21:28:28Z | `5b75uzZb6oVSPGaUU5UJyYEY3qxw5KeYUrnCFuitN8TzpyDaiePQBPrTx4CZd5LeG151Aqtafss2nGi5vNL8JW6L` | `2vffUA7sw66ybmtcpQSKE4J9F5XJLbJFBsv1Bsun3uGmoGBeafcvBKTj4AUJeQaBwPpBeeXZpRMQxLW3XBpheZnp` |
| 78 | WBTC | `4kcxEUra29Prw6vFBuTttNuSi3hEwpCJ74EhRBVxSTNK` | raydium_launchlab | 1 | 2 | 0.00233115 | 0.00264064 | 0.00030949 | 15 | 2026-09-10T21:33:31Z | `3CtsFh2tyrghWsrGzBkkoBXqNX79d3gVNiEZBc1BWUEbbc384L9daZrAqetmFfXR7sbZLjw8pgvHRmnZoJ1jiCYr` | `3deGnmB7Lu8TjcQ1sw1ck2MnajY8X9nUGiCPdRjrc3PKVKB34wnW5bVDqTMKb47F34aNrm89P7NdFHGe1eVszoSW` |
| 79 | SPYx | `9hE9QcfVX5ZX3eoWU6j1Tr9ogtmwh6eJgNqNBAUxpump` | pumpfun_bonding_curve | 1 | 1 | 0.39223915 | 0.3825542 | -0.00968495 | 6 | 2026-09-10T21:35:39Z | `2C14Qs78ZwLbEKG7JVzewKNj1AGvaLcgenMxp6ovCcxpXUrn6TromtQZCrnz1RiAXPPZsFDmrUH8oFxobkLXVDVb` | `3t2dmrYMELhWWjc3fFCGAwKt2naknoTWrePP4kYXTanNZTTybvbYJrTGnrZuzpfMnVp3VxzpknN3spKL3yDaLvA9` |
| 80 | NVDAx | `F6rNZyzLRRonUEBB88GXVZ2bPLewNxzE2t2byWjXSTNK` | raydium_launchlab | 1 | 5 | 1.9548041 | 2.0338377 | 0.07903357 | 50 | 2026-09-10T21:37:47Z | `2z5GqbkVYvKKDb87ZsgY6P8pvxRYfsLBH9ZvoAGjn4Ec1LwxxAR3djLqvc1JNGp8iBjw9b7aSxyJmatJ9sr9LceV` | `5TwxacC9TNNUjRGuasSLW7nZUG37GGN9xpNyz9JUXV6S4mX1sqQtGbtNU4VVEXkKWDSP7qwGuoGDqWS4wukppnj5` |
| 81 | QQQx | `ES7R5R35ayXVRJ3xtFtRfvWnox6LNMnBAzNpgfhKpump` | pumpfun_bonding_curve | 1 | 1 | 0.4280333 | 0.41790638 | -0.01012692 | 5 | 2026-09-10T21:39:11Z | `2eeLXLmJtDTHXH38kZE53WsTxkh1xWr9jkS5XPnLGkRzUg76LChmmZuAo4u7QGzoDfJUk8gtMSZm3ednirdJubuG` | `uoCdwVAVEkDUGwATWMC2R9BhhYrsyr2hKJaDUmnXm8KUbuUS2UqDyJYwVeB5sEoGbSD78niJ3sRip2FcPKPcVcN` |
| 82 | SPYx | `GmrUmphgjR61rAN1JHpM7KuVVuddTFdfseYiNqPnpump` | pumpfun_bonding_curve | 1 | 1 | 0.39223915 | 0.38346918 | -0.00876997 | 6 | 2026-09-10T21:41:41Z | `64L3NokQ4srwQPXRRFu4SxV27U79ortcjfXxTiiYtqjNmAeU1VXZJuz1V6jt8Qeqx8v6okyzHLCNxSvQtuSAq5QR` | `YtZegXQgf1cvSQTGkH8hcpD5nDE8bvr5uAy3N9uBt9mRURbco82Ucj2nrKY2fyhGvixs7YT4v5jdm5x4tzE9fSW` |
| 83 | SPYx | `E2eMag2YYTirSrLbh2kdsXaTUchUeAbXHGFZV1jLpump` | pumpfun_bonding_curve | 1 | 6 | 0.39223915 | 0.30448808 | -0.08775107 | 59 | 2026-09-10T21:43:31Z | `G4ihdNBQhomB6z6c6jinS4Xhzc3NQWVYDx4zJ2vyQZk68gZd686fvwDCkMoCtUCKeKn4ezqntr32rpNLFrJfmUQ` | `124Sxvb1QQrqQdEzdt87JZWM1FYz8UhShRRtqCYwnnq31RERLYfAwFb2EJiqTbFdQnToTAXLQyV9KEpsaWRjbVia` |
| 84 | TSLAx | `H2F1CJDHoPrdq3Ys4vZFYPGct82Y5bLPYhWaSajchUTH` | pumpfun_bonding_curve | 1 | 3 | 0.4945856 | 0.48189925 | -0.01268635 | 20 | 2026-09-10T21:43:56Z | `2sJcvZRJ6W2p1H7jS5mefGxSBoDGiR9BYoet9TMsNzsFpGQGu76gY7WG6wh7pue9Nym2JgZ34UcCbHt1QaoKqMAA` | `26zEtrjjxrNGHRT6ZQbGtbGFXBzqw5CiiNH3FX94Z99Y3NmxAAHBGPyZkwaKroBYDnvPxu6TnWGndPvcHXeVT1og` |

Every buy and sell signature of every position is in `census.json` under `positions[].buy_signatures` / `positions[].sell_signatures`.

## 8. Inventory (live, end of window)

Target wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG` — 91.5104 SOL, 63.871468 WSOL, 9945.039699 USDC, 2,247 token accounts.

| quote asset | raw | decimals | ui |
|---|--:|--:|--:|
| DOGE (`DoGEV7LASBkQbibMc5k5vKnTZoMg423GpJ5QtJEGfm7R`) | 1,243,315,061,029 | 8 | 12433.151 |
| HOODx (`XsvNBAYkrDRNhA7wPHQfX3ZUXZyZLdnCQDfHZ56bzpg`) | 881,102,873 | 8 | 8.8110287 |
| HYPE (`98sMhvDwXj1RQi5c5Mndm3vPe9cBqPrbLaufMXFNMh5g`) | 2,578,010 | 9 | 0.00257801 |
| MSTRx (`XsP7xzNPvEHS1m6qfanPUGjNmdnmsLKEoNAnHjdxxyZ`) | 766,513,978 | 8 | 7.6651398 |
| NVDAx (`Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh`) | 887,498,198 | 8 | 8.874982 |
| QQQx (`Xs8S1uUs1zvS2p7iwtsG3b6fkhpvmwz4GYU3gWAmWHZ`) | 192,454,950 | 8 | 1.9245495 |
| SPYx (`XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W`) | 644,565,820 | 8 | 6.4456582 |
| TSLAx (`XsDoVfqeBukxuZHWhdvWHBhgEHjGNst4MLodqsJHzoB`) | 285,795,900 | 8 | 2.857959 |
| TTWO (`TTWofwAge91oFhZs7kpQdyrVRkmevgM88xijGvQFbKo`) | 2,656 | 6 | 0.002656 |
| WBTC (`3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh`) | 2,755,888 | 8 | 0.02755888 |

**The wallet holds inventory in ten of the 93 quote assets.** It is not flat: it keeps a working balance in each asset it trades and never converts back to SOL inside the window (no WSOL leg touches a quote asset at all).

Treasury `9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns` — 290.0104 SOL, no quote-asset balance left (everything it bought was forwarded).

## 9. Treasury and copy-trader wallets

| wallet | role | tx in window | custom-pair activity |
|---|---|--:|---|
| `9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns` | main treasury (ANALYSIS_REPORT 3.1: 463 SOL / 35 sweeps) | 48 | **yes** |
| `GBXnrHXZENJZrpCHjSX177XR78e9Pmjmawp2ZukiJcv6` | secondary treasury sweep destination | 5 | none |
| `3UEJbmddD8zWDKUKZQieGQwTEXrHhyy3MXbsNk6pZFnq` | secondary treasury sweep destination | 2 | none |
| `3ct4z3q2XHEGTb4Noe3Wh5iySA8e5UZawUXkWAnkfh5J` | copy-trader running program F7hMV94qDyUXuv5HirXYJhU59AjuPfJMFaZFbwzLD62r | 747,945 | none |
| `FtHGnZUudsah5N4DwNztuwBSTgTN9RXeFXFTe7LB1xYk` | CopyX copy-trader | 2 | none |
| `DEV1sHFpZuSiXwGSkqSsUGqjqd9jhz6zoqdsqp15UpcA` | CopyX copy-trader | 0 | none |

* `9Bhka…` is the whole custom-pair funding path (section 1). It never signs a pump.fun, PumpSwap or LaunchLab instruction.
* `GBXn…` and `3UEJ…` did 5 and 2 transactions, hold no token accounts at all, and have no quote-asset ATA history.
* `3ct4z3q2…` is the busiest wallet on chain of the three copy-traders (747,945 signatures in the window, 675,652 successful) but **all 93 of its derived quote-asset ATAs have empty signature history** and it holds no quote asset. Its copies stay SOL-quoted: `3bop5PRST7xsQEP9U8foeQJPvNHmKy6c1CUnP6Jaf6y5AsVkJRQWLdR1KFjmszotWmZ8TnW94nXu3EHhsEFd8RQS` (slot 445946641) logs `Instruction: BuyExactSolIn` with the pump coin as the only token leg.
* `FtHGnZ…` (2 tx) and `DEV1sH…` (0 tx) are effectively dormant.

> **Caveat for `onchain.md`.** `GetFeesWithQuoteMint` is *not* a custom-pair marker. It is called on plain SOL trades too — the tx above returns `AAAAAAAAAABfAAAAAAAAAB4AAAAAAAAA` = lp 0, protocol 95 bps, creator 30 bps, the standard SOL table. Only the account list (quote mint at index 2 of the pump ix) and the token legs identify a custom pair.

## 10. Ten signatures for the decode phase

| # | role | signature | slot | utc | top-level program | data |
|--:|---|---|--:|---|---|---|
| 1 | BUY - pump.fun bonding curve, SPYx quote, first custom-pair trade of the wallet | `4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd` | 445778235 | 2026-09-10T03:11:59Z | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `c2ab1c46684d5b2f8d70500300000000fdebad5f4b370000` |
| 2 | BUY - router 3hGfV opcode 0x1e -> pump BuyV2, SPYx quote (only 2 in window) | `Rmnygv7AU5zWH62rybhNNJAUt6rv8cdxB2doaWLDhPmqzL5UU8H9PghvNmsDr4jUWbTBgLBh4gVizSeNqYPhSmC` | 445909920 | 2026-09-10T14:44:48Z | `3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA` | `1ea00b941a00000000e10068010000000059178255be190000` |
| 3 | BUY - Raydium LaunchLab buy_exact_in, DOGE quote | `4yuzTpkebU6gyzR4ZrJRZWCiNEMrN9WGwKhmxeJ7pKVysHgMqTp7ZrZWK6ybmPRGJHr45H4WhxTxhoq6uq4W7Kpu` | 445880029 | 2026-09-10T12:06:44Z | `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` | `faea0d7bd59c13ec84d231b76d000000c55de8b7f43300000000000000000000` |
| 4 | BUY - Raydium CPMM swap_base_input, WBTC quote | `3YqXYTSJrECSteq6PXdsY5DR22KmSC3hKUWbcPfLeU3HtFUotA3F5yUsYe79Ah5W935RHSSdtkzrg5CNtdzSj61R` | 445984973 | 2026-09-10T21:21:08Z | `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C` | `8fbe5adac41e33deaeed050000000000451a6b6e400b0000` |
| 5 | SELL - router GsaJ3 opcode 0x1f -> pump SellV2, SPYx quote, full exit + CloseAccount | `2cnecLrpJGf1XE9SVinWHC9d5NqpxMDcMF3zzJmSeveKFx4nSfKaaYjDicuv1m2zkK16XHbqGuSZxZLWvdGvdv4J` | 445778240 | 2026-09-10T03:12:01Z | `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` | `1f00000000000000000000000000000000` |
| 6 | SELL - router GsaJ3 opcode 0x0c -> Raydium LaunchLab SellExactIn, DOGE quote, partial chunk | `4hgwpAuSYzW86t6mTBmJiXrye9E6qsE11DmNFHCpydrxdK3BUBEyQBYZg8zcjVrVVEQ47pjFp99UGMQdLDmyA3yg` | 445880037 | 2026-09-10T12:06:47Z | `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` | `0c0079f75dfe210000` |
| 7 | SELL - router GsaJ3 opcode 0x12 -> Raydium CPMM SwapBaseInput, WBTC quote | `4LQQtb4YhQ6hXTvFK79AA6kaHYuSnx3Qb3VEnpMZga9W5hreLTQXcRciSevbUmEnqkQbaaC1JAa8du8onZeUxs1V` | 445984984 | 2026-09-10T21:21:11Z | `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` | `125186e6d0aa080000` |
| 8 | BUY - the ONLY USDC-quoted position, pump buy_exact_quote_in_v2 (refutes 'buy_exact_sol_in' for USDC too) | `3ifoAvD9sUkZUxmLrAAdmbZhPnDRsPCPP9pP97tjYP1LqUpozbWMChuvrSaCwQoumS48m4gwnCPpamUb539gQauL` | 445693875 | 2026-09-09T19:46:02Z | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `c2ab1c46684d5b2f00cb280c000000003b095b31a6160000` |
| 9 | SELL - USDC-quoted, router GsaJ3 0x1f -> pump SellV2 (confirms the USDC half of the claim) | `DDKkC4MfBKTVRhfKf5eAwfDy8b4D5B2t8uRVVEZF26zbDbzrniTvs2Dot3A5Nv7rYFk1hQkoS41gX5EBshREK34` | 445693907 | 2026-09-09T19:46:13Z | `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` | `1f00000000000000000000000000000000` |
| 10 | CONTROL - the wallet's only SOL-vs-quote transaction in the whole window: a FAILED Jupiter v6 WSOL->PUMP swap | `4zRc9HQegYG4MKj38pZQqUKkK8enCDD5jLHwqMnnx3yULPneUi358Q5anZ4CcDGsyGwsvgBnied8iGa5n6XGo5ps` | 445865432 | 2026-09-10T10:49:56Z | `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` | `d19853937cfed8e90900e40b5402000000...` |

Byte offsets for each are in `census.json` under `representative_signatures_for_decode_phase[].offsets`.

## 11. What is not established

* Router opcode `0x0b` — 61 failed transactions, zero landed; no CPI ever executed, so the target program is unknown.
* Whether the quote inventory is ever converted back to SOL: it is not, inside this window. The wallet's only SOL↔quote attempt failed. Any later unwind is outside 2026-09-10T21:44:39Z.
* The two `61DFfeTKM7trxYcPQCM78bJ794ddZprZpAwAnLiwTpYH` treasury fills (`a860b7a35c0a28a0`, log `Fill`) were not decoded past the discriminator; the program was not identified from chain data.
* Sizing rule for custom-pair buys (the SOL book's size-vs-curve-state rule was already "do not rely on").
