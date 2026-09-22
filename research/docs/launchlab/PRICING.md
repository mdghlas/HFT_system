# Pricing the quote assets — can a SOL-denominated edge be computed at all?

Companion: `pricing.json` (every number below in machine-readable form, with its slot or signature).
Prior work this builds on and re-checks: `docs/custom_pairs/D3_ROUTER_LAUNCHLAB_INVENTORY.md`,
`docs/custom_pairs/CUSTOM_PAIRS.md`, `docs/custom_pairs/onchain.md`, `MATH_ENGINE_V3.md`,
`docs/study_v3/SPEC.md`.

**Everything measured here was measured on 2026-09-11 between 04:00 and 05:40 UTC — with the US
equity market closed** (Friday pre-open; Pyth's own calendar returns `is_open: false`). Depths and
spreads on the xStock pools are therefore the *closed-market* values, which is the conservative side
for a scorer that has to work at 04:00 as well as at 15:00.

## 0. The answer in six lines

1. **No feed can be bought, because for the assets that matter none exists.** There is no live
   on-chain oracle on Solana for *any* tokenized equity, nor for ZEC, TAO, DOGE, HYPE, PUMP or the
   PreStocks. Pyth's Solana pull receiver has **no account at all** for `Equity.US.SPY/USD`,
   `NVDA`, `QQQ`, `AAPL`, `MSTR`, `HOOD`, `Crypto.WBTC`, `ZEC`, `TAO`, `DOGE`. Chainlink's Solana
   store holds 59 accounts and not one equity. The *only* on-chain prices that exist for our set are
   SOL/USD (Pyth, 10 s) and SOL/USD, BTC/USD, WBTC/USD (Chainlink, 180 s).
2. **So the price is the pool, and we have to read the pool ourselves.** That is cheap: one
   `getMultipleAccounts` over 34 accounts, 1 credit, 56 kB, 229 ms from this box.
3. **It cannot be derived from the stream we already have.** In a 72 s window, 169 LaunchLab
   transactions touched a non-SOL quote asset and only **34%** carried an extractable SOL↔quote leg.
   Worse, of the target's own last 150 transactions, **78 touched a quote asset and exactly 1
   touched any AMM or aggregator** — it recycles inventory and never prints a rate.
4. **For the trades we actually score, the price cancels.** A round trip that pays SPYx and is paid
   back in SPYx has an edge `(out−in)/in` with no `p` in it. The price is needed for *sizing*,
   *cross-asset comparison* and *reporting* — all of which tolerate 30 bp.
5. **The measured error is 3–30 bp between the two deepest venues** (SPYx 7.7 bp, NVDAx 9.0,
   TSLAx 8.9, WBTC 12.7, ZEC 10.4; worst QQQx 28.8, SPCXx 58.0). Against the engine's smallest
   actionable edge (+0.020 SOL/SOL = 200 bp) that is 0% on a same-quote trip and ≤15% on a
   cross-asset one.
6. **The real quote-asset risk is not pricing, it is FX over time.** SPYx measured in SOL moves
   **35 bp per hour, 146 bp overnight, 226 bp (p90 797 bp) across a weekend** — and it moves just as
   much when the equity market is shut, because SOL/USD never stops. An overnight hold spends
   73% of the 200 bp marginal edge on currency risk that has nothing to do with the signal.

**Recommendation: design B — poll 34 accounts at 1 Hz. 2.59 M credits/month, ~$13/month at Helius'
$5/M overage, free inside a Business plan.** Overlay `accountSubscribe` on the four hot accounts if
sub-slot freshness is ever wanted. Keep design C as a free audit line in the recorder row.

---

## 0.1 What was re-verified from chain before anything else

| claim | check | result |
|---|---|---|
| `launchlab_buy_exact_in = faea0d7bd59c13ec` | `sha256("global:buy_exact_in")[..8]` | **`faea0d7bd59c13ec` — matches.** Args `u64 amount_in, u64 minimum_amount_out, u64 share_fee_rate` as recorded. |
| `sell_exact_in = 9527de9bd37c981a` | `sha256("global:sell_exact_in")[..8]` | **`9527de9bd37c981a` — matches.** |
| `PoolState = f7ede3f5d7c3de46` | `sha256("account:PoolState")[..8]` | **matches**, size 429 |

Using that discriminator, `getProgramAccounts` over `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`
with `dataSize: 429` returns **1,322,978 live pools**. Slicing `quote_mint` at offset 237:

| quote mint | pools |
|---|---|
| `So111…112` (SOL) | 1,044,011 |
| `USD1ttGY1N17NEEHLmELoaybftRBUSErhqYiQzvEmuB` (USD1) | 251,364 |
| `A7bdiY…` ZEC | 1,839 |
| `Xsc9qv…` NVDAx | 1,345 |
| `XsoCS1…` SPYx | 1,168 |
| `6p6xgH…` TRUMP | 1,102 |
| `Xs3oZw…` SPCXx | 918 |
| `6GmAFS…` STONK | 904 |
| `PreweJ…` OPENAI | 896 |
| `XsbEhL…` AAPLx | 693 |

The 79% SOL / 19% USD1 split says LaunchLab is mostly *not* StonkFun. StonkFun is the ~27,000-pool
tail, and it is the tail we care about.

---

## 1. Every on-chain source of a quote-asset price in SOL

### 1.1 The structural fact that decides the design

**For eleven of the sixteen assets the deepest venue is against USDC, not SOL.** SPYx's best market
is `6truu3rZuiB9rKQg4VYC3Dt3QwV7DgwGqXrYUcrvnDDE` (Raydium CLMM, SPYx/USDC, $2.21 M); its best
SOL market is `BS9uyGV6XmNnPkM4f3xgxCdQEaFv7RSKs6fwrpvYHxfL` at **one tenth** the depth. So a
SOL-denominated price for an xStock is a **two-hop quantity**, `asset→USDC→SOL`, and both hops must
come from the same slot or the cross itself injects error.

The good news is that the second hop is essentially free of error: Raydium CLMM
`3ucNos4NbumPLZNWztqGHNFFgkHeRMBQAVemeeomsUxv` and Orca whirlpool
`Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE` agree to **0.1 bp median, 2.5 bp max** over 74
same-slot reads, and the pool cross agrees with Pyth SOL/USD to **1.1 bp median**.

### 1.2 The assets, their depth and their spread

### Table 1 — the sixteen quote assets, ranked by cumulative quote raised on live LaunchLab bonding curves

Raised = Σ `PoolState.real_quote` (offset 61) over every live pool whose `quote_mint` (offset 237) is that mint, `dataSize` 429, discriminator `f7ede3f5d7c3de46`.

| # | asset | mint | dec | token prog | LaunchLab pools | cum. quote raised (UI) | ≈ USD | pump Custom-Pairs creates¹ |
|---|---|---|---|---|---|---|---|---|
| 1 | **STONK** | `6GmAFSYs4gk3FDao5FzzySQpPZaWsa4rUJHacpMpUNgx` | 9 | SPL | 921 | 2,151,266.4542 | $583,638 | — |
| 2 | **ZEC** | `A7bdiYdS5GjqGFtxf17ppRHtDKPkkRqbKtR27dxvQXaS` | 8 | SPL | 1,841 | 468.2714 | $502,548 | — |
| 3 | **OPENAI** | `PreweJYECqtQwBtpxHL171nL2K6umo692gTm7Q3rpgF` | 9 | Token-2022 | 897 | 192.2763 | $335,320 | — |
| 4 | **WBTC** | `3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh` | 8 | SPL | 444 | 3.9670 | $304,029 | 288 |
| 5 | **NVDAx** | `Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh` | 8 | Token-2022 | 1,347 | 981.4550 | $214,418 | 338 |
| 6 | **ANTHROPIC** | `Pren1FvFX6J3E4kXhJuCiAD5aDmGEb7qJRncwA8Lkhw` | 9 | Token-2022 | 435 | 210.0591 | $212,151 | — |
| 7 | **xSOL** | `4sWNB8zGWHkh6UnmwiEtzNxL4XrN7uK9tosbESbJFfVs` | 6 | SPL | 626 | 3,262,343.3885 | $204,483 | — |
| 8 | **DOGE** | `DoGEV7LASBkQbibMc5k5vKnTZoMg423GpJ5QtJEGfm7R` | 8 | SPL | 533 | 2,186,657.7465 | $183,963 | — |
| 9 | **SPYx** | `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` | 8 | Token-2022 | 1,173 | 178.0233 | $135,886 | 467 |
| 10 | **SPCXx** | `Xs3oZwbHvqis4NYcf4YKWmEia2eC84wSiVrcYcTqpH8` | 8 | Token-2022 | 921 | 774.5393 | $114,383 | 310 |
| 11 | **AAPLx** | `XsbEhLAtcf6HdfpFZ5xEMdqW8nfAvcsP5bdudRLJzJp` | 8 | Token-2022 | 694 | 291.2828 | $95,179 | 238 |
| 12 | **TAO** | `taoC6xyv2v8tDLcev4uaGUgV4vdQsWJrGft2kcBRrBY` | 9 | SPL | 206 | 391.7929 | $91,503 | — |
| 13 | **HYPE** | `98sMhvDwXj1RQi5c5Mndm3vPe9cBqPrbLaufMXFNMh5g` | 9 | SPL | 297 | 927.4991 | $73,334 | — |
| 14 | **PUMP** | `pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn` | 6 | Token-2022 | 318 | 11,912,272.1173 | $43,849 | 1,332 |
| 15 | **TSLAx** | `XsDoVfqeBukxuZHWhdvWHBhgEHjGNst4MLodqsJHzoB` | 8 | Token-2022 | 356 | 112.9800 | $40,923 | 209 |
| 16 | **QQQx** | `Xs8S1uUs1zvS2p7iwtsG3b6fkhpvmwz4GYU3gWAmWHZ` | 8 | Token-2022 | 386 | 57.5982 | $40,855 | 231 |

¹ from `docs/custom_pairs/onchain.md` §5 (creates walked on 2026-09-10); a floor, not a total.


### Table 2 — the deepest on-chain price source per asset, all at slot 446062833

| asset | deepest venue | pool account | vs | fee | TVL | 24 h vol | impact 1 SOL | impact 10 SOL | px, SOL/unit | best **SOL**-quoted pool | its TVL | its impact 1 SOL |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **STONK** | meteora dlmm | `zxTpi4BtaWX3mgdAPoezkMD1hxx8CdeCfrqXMWvSCLX` | SOL | bin 20 bp | $4,420,576 | $52,870,824 | n/a | n/a | 0.0026903503 | `zxTpi4BtaWX3mgdAPoezkMD1hxx8CdeCfrqXMWvSCLX` | $4,420,576 | n/a |
| **ZEC** | orca whirlpool | `GTHKH8s82ZR8GTSFZ1dUu6wfdxhy59wpMShxzG5zjiPm` | USDC | 16 bp | $1,954,547 | $9,833,045 | n/a | n/a | 10.780606 | `8eybKAvjKJryVweQLg8SRgwUfdP7wHYJ5yyqgfE82DQA` | $994,052 | n/a |
| **OPENAI** | meteora dlmm | `4HTy7aTjPm5PTSEws2yWRDPX6gjWM6sC2dV5mv9u8JsH` | USDC | bin 50 bp | $238,549 | $1,660,141 | n/a | n/a | 17.423636 | `CoqYNCGKpiGgLJJ6DntdbcvKmqTZBrxdvQDrxDCfb9GH` | $42,800 | n/a |
| **WBTC** | orca whirlpool | `B5EwJVDuAauzUEEdwvbuXzbFFgEYnUqqS37TUM1c4PQA` | SOL | 5 bp | $1,151,990 | $7,539,351 | n/a | n/a | 773.58417 | `B5EwJVDuAauzUEEdwvbuXzbFFgEYnUqqS37TUM1c4PQA` | $1,151,990 | n/a |
| **NVDAx** | raydium clmm | `49iMatQtoyabsYAQc8GafVq6aeBFVDxSRH44oiatyyw6` | USDC | 10 bp | $2,093,285 | $4,031,436 | n/a | n/a | 2.1992941 | `38rXq2BuwdNcfnwydw6S2srpNK9N4gVzf39f69suPMsF` | $43,311 | n/a |
| **ANTHROPIC** | meteora dlmm | `EZyszDEx1LZDt7TsSFV8xdPi49sDKC3mdfv2MVMEQLtU` | SOL | bin 80 bp | $297,335 | $2,093,153 | n/a | n/a | 10.244137 | `EZyszDEx1LZDt7TsSFV8xdPi49sDKC3mdfv2MVMEQLtU` | $297,335 | n/a |
| **xSOL** | orca whirlpool | `coj59LYbLc6DhMwnxxfPc9mUiknjFSsW4XcuYw4DMPk` | SOL | 30 bp | $165,836 | $2,459,486 | n/a | n/a | 0.00060347004 | `coj59LYbLc6DhMwnxxfPc9mUiknjFSsW4XcuYw4DMPk` | $165,836 | n/a |
| **DOGE** | raydium clmm | `7s9GwyhHTmszPpzYtLaUDFW3LYfuS6XCnFWrGqUk5X4n` | USDC | 25 bp | $235,642 | $3,568,629 | n/a | n/a | 0.00084695924 | `E8ycXSt1iiMUcAivzccADGAXP1SSZVM5CMjEPJNcB46c` | $25,494 | n/a |
| **SPYx** | raydium clmm | `6truu3rZuiB9rKQg4VYC3Dt3QwV7DgwGqXrYUcrvnDDE` | USDC | 10 bp | $2,212,269 | $6,808,857 | n/a | n/a | 7.6838225 | `BS9uyGV6XmNnPkM4f3xgxCdQEaFv7RSKs6fwrpvYHxfL` | $227,128 | n/a |
| **SPCXx** | raydium clmm | `AHNN6JmvaGG6XUoSg7sEr38gRYDB2jTbUvqXVuqaRHpq` | USDC | 80 bp | $662,415 | $1,126,369 | n/a | n/a | 1.4866551 | `CN32jwmQBFHM4NYrgkxefihRK8boR8M9n4RUBvgLe816` | $25,624 | n/a |
| **AAPLx** | raydium clmm | `CKwJZwm7oj3nu4653N1EpDrqXbXAYXoPFiPeEnLouF8y` | USDC | 25 bp | $326,768 | $2,226,974 | n/a | n/a | 3.2891555 | `5VgwxAPD37EHPqtW6v6gWq2bznPDqvpaGDuJoyGm6aJG` | $56,960 | n/a |
| **TAO** | orca whirlpool | `BM1KpngQa9efH9k6cDvRGatGqE95xbZdLKJHdFKcmBMC` | SOL | 100 bp | $177,422 | $748,433 | n/a | n/a | 2.3726986 | `BM1KpngQa9efH9k6cDvRGatGqE95xbZdLKJHdFKcmBMC` | $177,422 | n/a |
| **HYPE** | meteora dlmm | `ANCx141SujgVdbKz9NTEH8F38qWsnyyXsVju64aU3qLB` | USDC | bin 20 bp | $4,452,659 | $1,544,584 | n/a | n/a | 0.79432443 | `31KrYUDzgEQhEgr1JSNVfHAknWACcF97CtUaU8enKQsy` | $2,387,382 | n/a |
| **PUMP** | pumpswap | `2uF4Xh61rDwxnG9woyxsVQP7zuA6kLFpb3NvnRQeoiSd` | USDC | — | $20,654,900 | $11,776,879 | n/a | n/a | 3.72107e-05 | `BofA2ViUSudPBTUms2KRuG6AHNeMawjNfwqTJDgx5BKW` | $1,958,315 | n/a |
| **TSLAx** | raydium clmm | `8aDaBQkTrS6HVMjyc6EZebgdiaXhLYGriDWKWWp1NpFF` | USDC | 10 bp | $2,102,791 | $1,107,251 | n/a | n/a | 3.6464406 | `CKmjDiqBCRqR8xk5FjnFiQXuCFsGchiLv9YwYVnE5RJ8` | $81,948 | n/a |
| **QQQx** | raydium clmm | `GMjGLWzvK75LPetrgAmdeXnvxc4fUuQPwJxeQqTDU1aG` | USDC | 10 bp | $2,169,219 | $1,030,145 | n/a | n/a | 7.1403321 | `B6FEtQdwsq8Wuw4G52pW9WEWEA7ALGfyUgXDRKigDSHH` | $129,825 | n/a |

Impact is computed from the pool's own integer state: for concentrated liquidity `ΔP/P = 2·Δy·2⁶⁴/(L·sqrt_price_x64)`. `n/a` = Meteora DLMM or PumpSwap, where local depth needs the bin array / vault balances rather than a single `L`; the bin step is the quoted tick there.


### 1.3 Oracles — enumerated from chain, and the answer is "there aren't any"

**Pyth.** The Solana pull receiver is `rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ`. Its
`PriceUpdateV2` accounts carry `sha256("account:PriceUpdateV2")[..8] = 22f123639d7ef4cd`, size 134,
layout `write_authority @8 · verification_level @40 · feed_id @42 · price i64 @74 · conf u64 @82 ·
exponent i32 @90 · publish_time i64 @94 · prev_publish_time @102 · posted_slot @126`.

`getProgramAccounts` returns **11,387** of them. 2,223 have a `publish_time` under two minutes old —
but 2,222 of those carry feed ids absent from Pyth's own 1,892-feed catalogue: they are the
*ephemeral* posts of the pull model, created and closed inside the posting transaction. Exactly one
persistent catalogue feed is being maintained:

| feed | account | cadence | staleness median / p90 | conf |
|---|---|---|---|---|
| `Crypto.SOL/USD` | `S7KsGYrKGZTHM68YWGR5jFVssqhAvZZvYXTM7iTTrAQ` | **10 s** | 8 s / 10 s | 0.8 bp |

And for everything we need:

| feed | on-chain account |
|---|---|
| `Equity.US.SPY/USD`, `NVDA`, `QQQ`, `AAPL`, `MSTR`, `HOOD` | **none at all** |
| `Crypto.WBTC/USD`, `ZEC`, `TAO`, `DOGE`, `NEAR`, `XMR` | **none at all** |
| `Equity.US.TSLA/USD` | `9TTKngB8G2xzFJtQPi3uciPPKkENzapBi1WWweFf1WDH` — **4,349,707 s stale (50 days)** |
| `Crypto.BTC/USD` | `HycLDWsRPiCRz8ihdD8oUr7z5xdgEauAZu9zHdeup2CP` — 52 days stale |
| `Crypto.HYPE/USD` | `EtTcD1gLtGWaNtXjqCynjf7E7bq8dHgKbmQ631vgN5yt` — 140 days stale |
| `Crypto.PUMP/USD` | `C8UfXARf4aUnSxefujG9PvuyEj9qB8HVP5TN7f5t5XSB` — 250 days stale |

Reading Pyth for an xStock therefore is not an on-chain read at all: it is an HTTPS fetch of a signed
update from Hermes plus a transaction of our own to post it. That is strictly worse, in latency, cost
and failure modes, than reading the pool the price came from.

**Chainlink.** Store program `HEvSKofvBgfaexv23kMabbYqxasxU3mQ4ibBMEmJWHny`, 59 accounts. Layout
derived here: `description [u8;32] @106 · decimals @138 · latest_round_id u32 @143 ·
live_length @148 · live_cursor @152`, ring at **offset 200**, entry `{slot u64, timestamp u32 @8,
answer i128 @16}` stride 48. Live:

| feed | account | dec | read at slot 446064235 |
|---|---|---|---|
| `SOL / USD` | `CH31Xns5z3M1cTAbKW34jcxPPciazARpijcHj9rxtemt` | 8 | 99.410687 |
| `BTC / USD` | `Cv4T27XbjVoKUYwP72NQQanvZeA7W4YF9L4EnYT9kx5o` | 8 | 76,932.672367 |
| `WBTC / USD` | `6ZQGhGCYPySaET2ktqJ893KA8J5SmgYVUYCvR9aCdoMg` | 8 | 76,885.838695 |

Cadence, measured over 48 samples 10 s apart: **exactly 180 s** between updates (max gap 181 s),
median staleness 103 s, p90 168 s. The rest of the 59 are JUP, EURC, SRM, JLP, TRUMP, MEW, exchange
rates, proof-of-reserve and test feeds. **No equity. No ZEC, TAO, DOGE, HYPE, PUMP.**

WBTC is the single asset in our set with a real on-chain oracle, and the pool beats it: the Orca
WBTC/SOL pool against `Chainlink WBTC/USD ÷ Chainlink SOL/USD` differs by **−1.2 bp median,
IQR −4.8…+9.2 bp** — and the oracle is 103 s old while the pool is current.

**Switchboard.** `SBondMDrcV3K4kxZR1HNVT7osZxAHVHgYXL5Ze1oMUv` (On-Demand) and
`SW1TCH7qEPTdLsDHRgPuMQjbQxKdH2aBStViMFnt64f` (v2) both exist and are executable. *Not established*
that any sponsored feed for these assets exists; On-Demand is a pull oracle regardless, so it has the
same shape as Pyth pull.

**Aggregator routes.** FLASHX (`FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9`), Jupiter, DFlow
(`DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH`) and OKX (`proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u`)
appear inside 53% of quote-asset LaunchLab transactions. They are not a price *source* — they are
routers over the same pools in Table 2 — but they are the vector for design C (§2.3).

---

## 2. Can we derive it from our own stream? What each design costs

Helius price book (fetched 2026-09-11 from `helius.dev/docs/billing/credits` and `/pricing`):
standard RPC **1 credit/call**, `getProgramAccounts` 10, `getProgramAccountsV2` 1, WebSocket
`accountSubscribe`/`transactionSubscribe`/`logsSubscribe` **2 credits per 0.1 MB of uncompressed
streamed data**. Overage $5 per 1 M credits. Business = 100 M/month at $499.


### 2.1 Design A — `accountSubscribe` the quote pools

Subscribe to the deepest SOL-route and USDC-route pool of every asset plus two SOL/USDC references:
**34 accounts** (Table 5). Write rates were measured with `getSignaturesForAddress(pool, limit=1000)`
and the block-time span of the result, so they are this hour's real rates, not a 24 h average.

Total **66,893 raw bytes/s**. `accountSubscribe` has **no `dataSlice`**, so every push is the whole
account — 1,544 B of Raydium CLMM `PoolState` to learn 16 bytes of `sqrt_price_x64`.

| | streamed/day | credits/day | credits/month | $/month at overage |
|---|---|---|---|---|
| per-write (`processed`, no coalescing) | 8.09 GB | 161,828 | **4.85 M** | $24.27 |
| per-slot coalesced (`confirmed`) | 3.62 GB | 72,396 | **2.17 M** | $10.86 |

Latency: push, same slot the pool changed, staleness 0–1 slot. Problems: a second socket with its own
reconnect and gap-fill beside the scorer's existing `transactionSubscribe`; four accounts
(STONK/SOL at 18.5 tx/s, SPYx/USDC at 10.5, SPYx/SOL at 5.07, SPCXx/SOL at 4.97) are ~80% of the
bytes; and the subscription list has to be re-chosen whenever liquidity migrates or a new quote mint
is allowlisted — there are already 93 on pump alone.

### 2.2 Design B — poll over RPC

One `getMultipleAccounts` over the same 34 accounts. **1 credit per call regardless of response size**
(measured 56 kB). Round trip from this uncolocated WSL box: **median 229 ms, min 215, p90 244**; a box
next to the Helius edge is typically 15–40 ms.

| interval | calls/day | credits/month | $/month |
|---|---|---|---|
| every slot (~400 ms) | 216,000 | 6.48 M | $32.40 |
| **1 s** | **86,400** | **2.59 M** | **$12.96** |
| 5 s | 17,280 | 0.52 M | $2.59 |
| 60 s | 1,440 | 0.04 M | $0.22 |

Staleness = interval/2 + RTT ≈ 730 ms at 1 Hz from here, ~540 ms colocated. The decisive advantage is
**one call = one context slot**: the asset pool and the SOL/USDC cross can never come from different
slots, which is exactly the error a two-hop price is most exposed to.

### 2.3 Design C — infer the price from the aggregator swaps already inside our stream

Some traders put a FLASHX/Jupiter/DFlow/OKX `SOL→quote` hop in the same transaction as their curve
trade. The rate is then free and has zero staleness. Measured on **400 consecutive successful
LaunchLab transactions, slots 446065569–446065792, 72 s**:

| | n | % of quote-asset txs |
|---|---|---|
| transactions touching a non-SOL quote asset | 169 | 100% |
| …with another AMM venue besides LaunchLab in the same transaction | 118 | 70% |
| …with an aggregator program invoked | 90 | 53% |
| …with a naively extractable SOL↔quote leg | **58** | **34%** |

Per asset it is wildly uneven: WBTC 32/44, PUMP 7/57, STONK 6/23, **SPYx 2/6, QQQx 0/1, GOOGLx 0/4**.
A second window (500 txs, 54 s, strict wSOL-token-delta rule) gave 50/358 = **14%**, and **SPYx 0 of
51**.

Two further problems.

* **The naive estimator is wrong by a factor of two.** Summing a transaction's wSOL transfers against
  its quote transfers double-counts the wrap/unwrap and the vault legs: it returned a WBTC median of
  **383.93 SOL against the true 773.6**, with a low-to-high spread of 9,921 bp. Doing it properly means
  decoding the specific venue instruction (Raydium CLMM/CPMM/V4, Orca, Meteora DLMM) *plus* an
  aggregator-layout decoder — i.e. all of design A's work and more.
* **Even correct, it is an executed price**, net of the router's platform fee (Jupiter took 10 bps on
  the reconciled RBLX example in `onchain.md` §5) and of that trade's own slippage. It is a print, not
  a mid.

**And the transactions we care about carry no price at all.** Target
`2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`, last **150** successful transactions, slots
446057031–446066957 (52 minutes): **78 touched one of the 93 quote mints** (WBTC 46, PUMP 17, DOGE 13,
QQQx 2) — and **exactly 1 touched an aggregator and 1 touched any AMM venue**; wSOL appeared in 6.
That is the direct consequence of `D3 §3`: the target bought its inventory once, on 2026-09-09 between
19:55 and 20:49 UTC, and has recycled the same units since. **It never converts, so it never prints a
rate.** Design C would give us prices from everybody except the wallet we are following.

### 2.4 Recommendation

**Primary: design B at 1 Hz.** 2.59 M credits/month, ~$13 at overage, free inside a Business plan;
one socket-free code path; one consistent slot per tick.

Design A is 1.7×–2.4× the credits, adds a socket, and buys freshness the error budget does not need:
the deepest-two-pool disagreement is 7.7–30 bp, while 700 ms of staleness on SPYx is
**0.006 bp** (35 bp/hour ÷ √(3600/0.7)). Keep A as an *overlay on the four hot accounts only* —
`zxTpi4BtaWX3mgdAPoezkMD1hxx8CdeCfrqXMWvSCLX`, `6truu3rZuiB9rKQg4VYC3Dt3QwV7DgwGqXrYUcrvnDDE`,
`Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE`, `3ucNos4NbumPLZNWztqGHNFFgkHeRMBQAVemeeomsUxv` —
if sub-slot freshness is ever needed there (~2.3 GB/day ≈ 1.4 M credits/month).

Keep design C as a **free audit line written into the recorder row**: when a transaction we are
already decoding happens to contain an aggregator leg, record the implied rate next to the polled
one. Divergence between them is a live alarm that our pool choice has gone stale. Never make it the
feed.

---

## 3. Precision — how far apart are the sources, and does it matter?


### 3.1 Pool versus oracle

| comparison | n | median | median abs | p90 abs | range |
|---|---|---|---|---|---|
| SOL/USDC pool cross vs **Pyth** SOL/USD | 59 | −0.2 bp | **1.1 bp** | 3.9 bp | −3.2…+5.1 |
| SOL/USDC pool cross vs **Chainlink** SOL/USD | 59 | +2.7 bp | 2.8 bp | 17.3 bp | −6.4…+32.1 |
| Orca WBTC/SOL vs Chainlink (WBTC/USD ÷ SOL/USD) | 33 | −1.2 bp | **5.2 bp** | — | IQR −4.8…+9.2 |

Chainlink's wider tail is its 180 s heartbeat, not a disagreement about price. The conclusion is that
**where an oracle exists it agrees with the pool to within a few bp and is two orders of magnitude
staler.** There is no accuracy argument for the oracle, only an availability argument, and
availability is what it lacks.

### 3.2 What the error does to a SOL-denominated edge

For a round trip that pays quote asset `q` and is paid back in the same `q`:

```
position size in SOL   S  = in_q · p
profit in SOL          π  = (out_q − in_q) · p
edge                   π/S = (out_q − in_q) / in_q          ← p cancels
```

**The quote price does not appear in the edge.** It survives in exactly four places:

1. the SOL notional we report, and the per-asset capital cap;
2. the tip and priority fee, which are paid in *real* SOL (0.0011 SOL buy, 0.001005 SOL sell to
   `node1CVxtFas2Pw5Vcf86Pq89Hqx4jveo1ntY7ARFMK`) and must be converted into `q` to be netted out of
   a `q`-denominated P&L — this is the one term where `p` enters a same-quote round trip at all;
3. any comparison between an opportunity in asset X and one in asset Y or in SOL;
4. mark-to-market of inventory held between trades (§5).

Numerically, against `MATH_ENGINE_V3`'s own edges:

| edge | bp | 30 bp price error is… |
|---|---|---|
| lane W, 1–2 SOL, active: **+0.020** (n = 12,758) | 200 | 0% same-quote · **15%** cross-asset |
| lane W, 3–5 SOL, active: **+0.129** (n = 1,034) | 1,290 | 0% · 2.3% |
| good class at position 1: **+0.1117** | 1,117 | 0% · 2.7% |
| lane C position 0 with a run: **+0.416…+0.576** | 4,160–5,760 | 0% · ≤0.7% |

And on sizing: with SPYx's deepest-two disagreement of 7.7 bp, a 3 SOL cap is 3.000 ± 0.002 SOL,
while the `1–2 / 2–3 / 3–5 SOL` buckets of `MATH_ENGINE_V3` §3.2 are a full SOL — 3,300 bp — apart.
Only a trade sitting within 0.1% of a bucket boundary is misclassified.

**So the pricing error is not on the critical path for scoring.** It is on the critical path for
route selection: picking SPCXx's only SOL pool (`CN32jwmQ…`, $25.6 k TVL) over its $662 k USDC pool
costs **58 bp** at the median; picking QQQx's SOL pool over its USDC pool costs **28.8 bp**. Read the
deepest pool, take the two-hop cross, and take both legs at the same slot.

---

## 4. The units problem — what the scorer should actually store

The invariant to protect is `MATH_ENGINE_V3` §4: *"All flow tests read integer lamports, never
floats: that is what makes a recorded row re-simulate bit-for-bit."* It survives the move to quote
assets **if and only if** the unit of account becomes the quote mint's own raw integer units and the
SOL conversion is carried as an exact rational that is itself part of the row.

### 4.1 Per-quote-asset record

| field | type | why it cannot be a constant |
|---|---|---|
| `mint` | pubkey | — |
| `decimals` | u8, read from mint byte 44 | measured spread in this set: **6** (PUMP, xSOL), **8** (every xStock, WBTC, ZEC, DOGE), **9** (STONK, HYPE, TAO, OPENAI, ANTHROPIC). Never assume 9. |
| `token_program` | pubkey | Token-2022 for every xStock and for PUMP; classic SPL for WBTC, ZEC, HYPE, TAO, DOGE, STONK. LaunchLab passes base and quote token programs as separate accounts (indices 11 and 12). |
| `scaled_ui_multiplier` + `effective_ts` | f64, i64 | from `ScaledUiAmountConfig` (Token-2022 extension **type 25**). Live values: **SPYx 1.005714560286254**, NVDAx 1.001701196801074, QQQx 1.0027250296551051, AAPLx 1.0032690125398187; TSLAx, MSTRx, HOODx, SPCXx exactly 1.0. It **ratchets on a schedule** — SPYx's current value became effective at unix 1781755200 and a new one is already staged. Any hard-coded raw↔share conversion decays. |
| `sol_per_quote_unit` | rational `(num u128 lamports, den u128 raw units)` | derived from the pool's own integer state — `sqrt_price_x64` + the two decimals for Raydium CLMM / Orca, `(active_id, bin_step)` for Meteora DLMM. **Store the raw fields and the pool id, never a float.** |
| `price_pool`, `price_slot` | pubkey, u64 | so a row re-prices itself |
| `price_conf_bp` | u16 | the max−min across the routes read at that slot — a measured quantity (Table 3), not a guess |

**The multiplier is a display transform only.** Every pool, every bonding curve and every token
transfer is in raw units; the scorer must never apply it. It belongs in the record so that a human
can reconcile a row against an equity quote, and nowhere else.

### 4.2 Row schema (`docs/study_v3/SPEC.md`, `rows_v3`)

Add `quote_mint`, `quote_decimals`, `quote_is_sol`, `quote_price_num`, `quote_price_den`,
`quote_price_pool`, `quote_price_slot`, `quote_price_conf_bp`, and a `venue` enum
`{pump_curve, pump_curve_custom_quote, pumpswap, launchlab, raydium_cpmm}`.

Rename every `*_lam_*` flow field to `*_q_*`, denominated in that row's quote raw units. **For a
SOL-quoted row, `quote_is_sol = true`, `quote_decimals = 9`, and the field is byte-identical to
today's lamports** — so every existing row and the whole historical study re-simulate unchanged. The
invariant `net_q_k == buys_q_k − sells_q_k`, integer, is preserved verbatim.

### 4.3 Which thresholds convert, and which must be re-derived

**Convert** (a genuine SOL quantity, or dimensionless):

* `IMPACT_CAP_SOL` and the `sizes = [1, 2, 3]` SOL sweep — our own capital. Convert the *cap*; but the
  resulting per-size *edges* must be re-measured, because depth, fees and the trader population all
  differ.
* the 0.0011 SOL tip and 0.001005 SOL sell cost — real SOL, convert into `q` to net out.
* the 0.85 × peak stop, the hold horizons, the age buckets, the win-rate definitions — dimensionless
  or time-based, untouched.

**Re-derive** (not convertible at any price):

* **The fee constants.** pump's SOL curve is the 95 bps exotic tier; a pump *custom-pair* curve is
  95 bps protocol + 30 bps creator + a buyback split (verified on RBLX in `onchain.md` §5); LaunchLab
  is **25 bps protocol** (`GlobalConfig B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg`,
  `trade_fee_rate = 2500` at offset 27) **+ 100 bps platform + a creator fee**, all paid by the buyer
  in the quote asset. `MATH_ENGINE_V3`'s "net of the 1.25% pump fee per side" is simply wrong on
  LaunchLab.
* **`trigger size ≥ 2 SOL` / `≥ 3 SOL to size up` (§3.2).** This is a *curve-fraction* test wearing a
  SOL costume. Re-express it as a fraction of the pool's own `virtual_quote` and it needs **no price
  at all**. Happily, converting is a decent approximation: StonkFun sizes `virtual_quote` at a
  near-constant notional whatever the quote asset — measured median across every live pool of each
  asset: SPYx **30.93 SOL**, NVDAx 30.07, QQQx 30.81, TSLAx 31.64, AAPLx 32.15, SPCXx 30.85,
  WBTC 30.49, ZEC 28.62, PUMP 27.40, HYPE 29.07, OPENAI 33.17, ANTHROPIC 33.32, DOGE 29.11,
  xSOL 28.04, TAO 28.62, STONK 42.45. **Fifteen of sixteen inside 27.4–33.3 SOL**, ±10% of ~30 SOL.
  So a converted threshold lands within ~10% of the curve-fraction-equivalent — usable, but the exact
  test is the fraction itself, and the fraction is free.
* **`lead_sell_lam_k ≥ 500,000,000` (0.5 SOL).** Same thing: it means "the lead dumped about a
  sixtieth of the curve". Re-derive as a fraction of `real_quote + virtual_quote`, both of which are
  in the `PoolState` we already decode.
* **The good/bad creator class gates (+0.1117 / −0.0161 at position 1) and the hot-wallet flag.**
  Dimensionless, but fitted on pump SOL curves. LaunchLab/StonkFun is a different launchpad with a
  different deployment cost (0.03 SOL since 2026-09-05/06, down from 0.29) and a different creator
  population. **Re-fit, do not port.**
* **Anything cross-asset.** This is the only place the price enters linearly and its error *is* the
  edge's error. Budget it explicitly against §3.2.

---

## 5. Market hours and gaps


Pyth's own calendar for `Equity.US.*` is
`America/New_York; 0930-1600 ×5; C,C` with holiday overrides `0907/C` (Labor Day 2026-09-07),
`1126/C`, `1127/0930-1300`, `1224/0930-1300`, `1225/C`, `0101/C`, `0118/C`, `0215/C`, `0326/C`,
`0531/C`, `0618/C`, `0705/C`. The underlying is open **32.5 of 168 hours a week — 19%**.

Measured on 1,000 hourly bars per pool (2026-07-29 → 2026-09-11), RTH = Mon–Fri 13:30–20:00 UTC.

### 5.1 The chain price does not stop

**There is not one zero-volume hour in 1,000** on SPYx/USDC, NVDAx/USDC, TSLAx/USDC or QQQx/USDC.
Volume collapses but never dies:

| pair | median hourly volume, RTH | closed | weekend | ratio |
|---|---|---|---|---|
| SPYx/USDC | $13,291 | $5,457 | $2,434 | 5.5× |
| NVDAx/USDC | $53,187 | $11,994 | $2,373 | **22×** |
| TSLAx/USDC | $50,986 | $9,471 | $2,459 | **21×** |
| QQQx/USDC | $23,644 | $10,711 | $2,830 | 8.4× |

Nor does the price freeze. In **USD** terms the single names do quiet down (TSLAx 39.7 → 16.2 bp
median hourly move) but the index proxies barely do (SPYx 22.5 → 21.1). Most of the residual is pool
noise on thin depth rather than information.

### 5.2 The number that actually matters

A position denominated in a quote asset is *short SOL and long the asset*. In **SOL** terms the
xStock price moves essentially as much when the equity market is shut as when it is open — because
SOL/USD never closes.

### Table 4 — SOL-denominated hourly volatility by session

Median \|hourly return\| of `asset_usd / sol_usd`, bp. 1000 hourly bars per pool, 2026-07-29 → 2026-09-11. RTH = Mon–Fri 13:30–20:00 UTC.

| pair | RTH | closed (weekday) | weekend |
|---|---|---|---|
| SPYx/USDC | 44.7  (n=180) | 35.8  (n=523) | 29.5  (n=259) |
| NVDAx/USDC | 53.1  (n=180) | 38.3  (n=529) | 29.4  (n=278) |
| TSLAx/USDC | 48.4  (n=180) | 37.3  (n=529) | 29.8  (n=282) |
| QQQx/USDC | 36.3  (n=180) | 35.8  (n=527) | 30.4  (n=284) |
| ZEC/SOL | 58.7  (n=178) | 47.4  (n=503) | 49.7  (n=250) |
| WBTC/SOL | 30.1  (n=180) | 23.3  (n=531) | 23.0  (n=288) |
| HYPE/SOL | 61.5  (n=175) | 45.5  (n=499) | 52.0  (n=239) |
| STONK/SOL | 471.6  (n=36) | 530.2  (n=93) | 630.5  (n=26) |
| SOL/USDC | 36.9  (n=180) | 33.6  (n=531) | 24.9  (n=288) |


SPYx: **44.7 bp/h RTH → 35.8 bp/h closed → 29.5 bp/h weekend.** SOL/USDC itself is 36.9 → 33.6 →
24.9. The equity leg contributes only the RTH excess; the FX leg is always on.

### 5.3 Holding horizons, SPYx measured in SOL

| horizon | median move | p90 | n |
|---|---|---|---|
| 1 h | **35.0 bp** | 106.0 bp | 962 |
| 6 h | 69.0 bp | 226.2 bp | 955 |
| 12 h | 92.6 bp | 311.8 bp | 949 |
| 24 h (overnight) | **146.2 bp** | 473.8 bp | 942 |
| 63 h (a weekend) | **226.1 bp** | **797.1 bp** | 908 |

Against `MATH_ENGINE_V3`'s edges:

* **A 6-slot round trip** — the target's measured shape,
  `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`
  (buy, slot 445985156) → `468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD`
  (sell, slot 445985162), 2.4 s — carries **≈0.9 bp** of FX drift. Irrelevant.
* **One hour**: 35 bp median / 106 bp p90 = **18% / 53%** of the +0.020 (200 bp) marginal edge.
* **Overnight**: 146 bp / 474 bp = **73% / 237%** of that edge, and 11% / 37% of the +0.129 (1,290 bp)
  3–5 SOL bucket.
* **A weekend**: 226 bp / 797 bp. The FX leg is then larger than the alpha.

### 5.4 The weekend gap is already arbitraged away before the open

For each of the six Fridays in the window: the pool close at 20:00 UTC (16:00 ET), the last pre-open
print on Monday 13:00 UTC, and the 14:00 UTC bar after the equity open.

| pair | median \|drift, Fri close → Mon pre-open\| | median \|snap at the open\| | ratio |
|---|---|---|---|
| SPYx/USDC | **62.8 bp** | 15.7 bp | 4.0× |
| QQQx/USDC | 84.6 bp | 50.6 bp | 1.7× |
| NVDAx/USDC | **135.9 bp** | 16.0 bp | 8.5× |
| TSLAx/USDC | **266.1 bp** | 83.3 bp | 3.2× |

**There is no overnight gap to be surprised by — the surprise has already happened, continuously, in
a pool 5×–22× thinner than it is at midday.** The tail is ugly: SPYx printed intra-weekend excursions
of **−1,124.9 bp (2026-08-07)** and **−1,207.3 bp (2026-08-21)** against the Friday close, and TSLAx
+570.4 bp (2026-08-28). Those are single thin-book prints, and they are exactly what a stop or a
mark-to-market read at the wrong minute will see.

### 5.5 What that means for holding

1. **Do not hold quote-asset inventory you are not trading.** The hedge is free: convert back to SOL.
2. Any position that survives into a Friday evening must be flattened or FX-hedged, because from
   Friday 20:00 UTC to Monday 13:30 UTC the expected FX move (226 bp) exceeds the expected alpha on
   every bucket except the 3–5 SOL one.
3. The target does the opposite — it *holds* the inventory and takes the FX. Its P&L therefore has a
   component with nothing to do with its trading edge (per `D3 §3`, SPYx 2.98 → 6.48 UI, NVDAx
   4.57 → 11.64 UI, QQQx 1.42 → 2.11 UI since 2026-09-09). **Any census that attributes all of that
   to skill is wrong**, and the 83%-of-profit-from-LaunchLab figure needs re-deriving with the FX leg
   stripped out.
4. Mark-to-market of inventory must use the *same* price source and the *same* slot discipline as the
   trade pricing, or the reported P&L will oscillate with which pool happened to be read.

---

## 6. Not established

* Whether any Switchboard On-Demand feed exists for these assets. The programs exist and are
  executable; no sponsored feed account was enumerated.
* The exact per-push behaviour of Helius `accountSubscribe` at `processed` commitment (whether it
  coalesces writes inside a slot). Both bounds are costed in §2.1.
* Whether the 2,222 fresh Pyth `PriceUpdateV2` feed ids absent from Pyth's public catalogue include
  an equity feed. They are ephemeral pull-model posts and are not third-party-readable regardless.
* Per-asset LaunchLab volume in the sense of *traded notional*. What Table 1 measures is cumulative
  `real_quote` raised across live pools — the bonding-curve leg only, not post-graduation CPMM volume.
* Whether StonkFun's `virtual_quote` sizing is computed from a live USD price at creation or from a
  periodically refreshed table. Only the resulting distribution was measured.
* Local depth on Meteora DLMM and PumpSwap pools (`n/a` cells in Table 2): that needs the bin arrays /
  vault balances, not a single `L`. Bin step is quoted instead.

---

## Appendix — the tables

### Table 3 — same-slot disagreement between sources

70 snapshots 15 s apart, slots 446063937–446066784. Each snapshot is ONE `getMultipleAccounts`, so every pool in it is at the same context slot. US equity market closed.

| asset | pools read | all-route max−min (med / p90 / max, bp) | deepest-two (med / p90 / max, bp) | the deepest two |
|---|---|---|---|---|
| **STONK** | 7 | 73.2 / 128.0 / 257.0 | **29.8** / 52.6 / 80.3 | `zxTpi4BtaW…` vs `AfrddTGYwC…` |
| **ZEC** | 7 | 103.0 / 109.5 / 126.3 | **10.4** / 17.7 / 25.9 | `GTHKH8s82Z…` vs `8eybKAvjKJ…` |
| **WBTC** | 3 | 12.8 / 30.8 / 33.5 | **12.7** / 29.2 / 33.5 | `B5EwJVDuAa…` vs `3sehQcVywW…` |
| **NVDAx** | 4 | 26.4 / 31.7 / 35.3 | **9.0** / 11.9 / 12.8 | `49iMatQtoy…` vs `4KqQN6u1pF…` |
| **SPYx** | 5 | 24.0 / 31.5 / 32.6 | **7.7** / 9.3 / 9.8 | `6truu3rZui…` vs `4pCZCVEiYy…` |
| **SPCXx** | 2 | 58.0 / 64.6 / 66.9 | **58.0** / 64.6 / 66.9 | `AHNN6JmvaG…` vs `CN32jwmQBF…` |
| **AAPLx** | 4 | 71.9 / 103.8 / 109.1 | **2.7** / 8.1 / 8.6 | `CKwJZwm7oj…` vs `CNsYTuhHBk…` |
| **HYPE** | 8 | 39.7 / 87.1 / 103.9 | **16.5** / 21.0 / 26.1 | `ANCx141Suj…` vs `31KrYUDzgE…` |
| **PUMP** | 8 | 23.1 / 29.1 / 39.5 | **7.2** / 15.2 / 36.4 | `2uF4Xh61rD…` vs `9SMp4yLKGt…` |
| **TSLAx** | 4 | 18.9 / 28.6 / 30.6 | **8.9** / 16.8 / 16.8 | `8aDaBQkTrS…` vs `HHQUnUbmWL…` |
| **QQQx** | 4 | 30.7 / 33.0 / 34.5 | **28.8** / 31.9 / 32.9 | `GMjGLWzvK7…` vs `B6FEtQdwsq…` |
| **SOL** | 4 | 15.8 / 24.7 / 28.0 | **15.4** / 23.9 / 27.3 | `3ucNos4Nbu…` vs `58oQChx4yW…` |

### Table 5 — the accounts to subscribe / poll, with their measured write rate

| asset | vs | pool | venue | account bytes | writes/s (measured) |
|---|---|---|---|---|---|
| SPYx | SOL | `BS9uyGV6XmNnPkM4f3xgxCdQEaFv7RSKs6fwrpvYHxfL` | raydium clmm | 1544 | 5.071 |
| SPYx | USDC | `6truu3rZuiB9rKQg4VYC3Dt3QwV7DgwGqXrYUcrvnDDE` | raydium clmm | 1544 | 10.516 |
| NVDAx | SOL | `38rXq2BuwdNcfnwydw6S2srpNK9N4gVzf39f69suPMsF` | raydium clmm | 1544 | 0.097 |
| NVDAx | USDC | `49iMatQtoyabsYAQc8GafVq6aeBFVDxSRH44oiatyyw6` | raydium clmm | 1544 | 0.099 |
| QQQx | SOL | `B6FEtQdwsq8Wuw4G52pW9WEWEA7ALGfyUgXDRKigDSHH` | raydium clmm | 1544 | 0.127 |
| QQQx | USDC | `GMjGLWzvK75LPetrgAmdeXnvxc4fUuQPwJxeQqTDU1aG` | raydium clmm | 1544 | 0.171 |
| TSLAx | SOL | `CKmjDiqBCRqR8xk5FjnFiQXuCFsGchiLv9YwYVnE5RJ8` | raydium clmm | 1544 | 0.141 |
| TSLAx | USDC | `8aDaBQkTrS6HVMjyc6EZebgdiaXhLYGriDWKWWp1NpFF` | raydium clmm | 1544 | 0.091 |
| AAPLx | SOL | `5VgwxAPD37EHPqtW6v6gWq2bznPDqvpaGDuJoyGm6aJG` | orca whirlpool | 653 | 0.286 |
| AAPLx | USDC | `CKwJZwm7oj3nu4653N1EpDrqXbXAYXoPFiPeEnLouF8y` | raydium clmm | 1544 | 0.108 |
| SPCXx | SOL | `CN32jwmQBFHM4NYrgkxefihRK8boR8M9n4RUBvgLe816` | orca whirlpool | 653 | 4.970 |
| SPCXx | USDC | `AHNN6JmvaGG6XUoSg7sEr38gRYDB2jTbUvqXVuqaRHpq` | raydium clmm | 1544 | 0.109 |
| WBTC | SOL | `B5EwJVDuAauzUEEdwvbuXzbFFgEYnUqqS37TUM1c4PQA` | orca whirlpool | 653 | 3.308 |
| WBTC | USDC | `3sehQcVywWcFJZ1ri3NmJ7MRkrXbViJMRNN5b6kz8Mqn` | meteora dlmm | 904 | 0.403 |
| ZEC | SOL | `8eybKAvjKJryVweQLg8SRgwUfdP7wHYJ5yyqgfE82DQA` | meteora dlmm | 904 | 0.550 |
| ZEC | USDC | `GTHKH8s82ZR8GTSFZ1dUu6wfdxhy59wpMShxzG5zjiPm` | orca whirlpool | 653 | 1.354 |
| STONK | SOL | `zxTpi4BtaWX3mgdAPoezkMD1hxx8CdeCfrqXMWvSCLX` | meteora dlmm | 904 | 18.500 |
| STONK | USDC | `G4G5SzkbLFMhoSgHiQNeyJFt75sSDsL1rD8LVyT5xZbU` | raydium clmm | 1544 | 4.306 |
| PUMP | SOL | `BofA2ViUSudPBTUms2KRuG6AHNeMawjNfwqTJDgx5BKW` | orca whirlpool | 653 | 2.064 |
| PUMP | USDC | `2uF4Xh61rDwxnG9woyxsVQP7zuA6kLFpb3NvnRQeoiSd` | pumpswap | 300 | 1.401 |
| HYPE | SOL | `31KrYUDzgEQhEgr1JSNVfHAknWACcF97CtUaU8enKQsy` | orca whirlpool | 653 | 0.150 |
| HYPE | USDC | `ANCx141SujgVdbKz9NTEH8F38qWsnyyXsVju64aU3qLB` | meteora dlmm | 904 | 0.143 |
| OPENAI | SOL | `CoqYNCGKpiGgLJJ6DntdbcvKmqTZBrxdvQDrxDCfb9GH` | meteora dlmm | 904 | 0.428 |
| OPENAI | USDC | `4HTy7aTjPm5PTSEws2yWRDPX6gjWM6sC2dV5mv9u8JsH` | meteora dlmm | 904 | 0.360 |
| ANTHROPIC | SOL | `EZyszDEx1LZDt7TsSFV8xdPi49sDKC3mdfv2MVMEQLtU` | meteora dlmm | 904 | 0.126 |
| ANTHROPIC | USDC | `9thgWVMJUKiiotrVmzhEy1MWPyvkNsUSwKbp8ZFsuhA2` | meteora dlmm | 904 | 0.210 |
| DOGE | SOL | `E8ycXSt1iiMUcAivzccADGAXP1SSZVM5CMjEPJNcB46c` | raydium clmm | 1544 | 0.092 |
| DOGE | USDC | `7s9GwyhHTmszPpzYtLaUDFW3LYfuS6XCnFWrGqUk5X4n` | raydium clmm | 1544 | 0.302 |
| xSOL | SOL | `coj59LYbLc6DhMwnxxfPc9mUiknjFSsW4XcuYw4DMPk` | orca whirlpool | 653 | 0.195 |
| xSOL | USDC | `6t5fJwGxmTy2gWiq6CiLw2roZc93UanvANypMYQYHKGh` | meteora dlmm | 904 | 0.146 |
| TAO | SOL | `BM1KpngQa9efH9k6cDvRGatGqE95xbZdLKJHdFKcmBMC` | orca whirlpool | 653 | 0.089 |
| TAO | USDC | `6eCdgpBCAf5bruspnGMFzCXQ1LcKMwb7BiB3Qy5hLpMi` | raydium clmm | 1544 | 0.107 |
| SOL | USDC | `3ucNos4NbumPLZNWztqGHNFFgkHeRMBQAVemeeomsUxv` | raydium clmm | 1544 | 2.396 |
| SOL | USDC | `Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE` | orca whirlpool | 653 | 4.382 |
