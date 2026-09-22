# Quote-asset volume ranking, the day before the scorer run (24 h to 2026-09-11)

Data: [`volume_ranking.json`](volume_ranking.json). It holds the full per-asset tables, the coverage curves, per-window shares and ranks, and the verification counters.

**Terms used here:**
- A **leg** is one bonding-curve trade instruction that executed.
- The **quote asset** is the token the coin is priced in: SOL, USDC, SPYx, and so on.
- **Covered** means the sidecar (`pump_scorer/sidecar/quote_prices.py`) publishes a price for that asset. It prices 16 assets plus USDC; SOL needs no price.

## Why this exists

The five-minute census (902 legs, window R) found COINx `Xs7ZdzSHLU9ftNJsii5fCeJhoRWSC32SQGzGQtePxNu` on **34.5%** of LaunchLab legs. Across the day it is **rank 40, at 0.54%**. `4TyZGqRLG3VcHTGMcLBoPUmqYitMVojXinAmkL8xpump` (5.9% in the census) **does not appear at all** in 12,267 day legs.

A single short sample is dominated by whichever coin is hot at that moment. This file replaces it as the yardstick.

## Sampling

**Grid:** 8 windows, 3 h apart. Each window has 9 bursts, 20 min apart, giving 71 grid points (the last one fell after the end time and was dropped). Slots 445,877,317 to 446,142,835.

**How transactions were pulled:**
- Helius `getTransactionsForAddress`, full base64, successful transactions only, oldest first from each burst's start time.
- Queried on `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` and on the pump Global PDA `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf`.
- On a 207-slot LaunchLab range it returned **389 of 389** of the `getSignaturesForAddress` signatures. That range includes transactions where the program id is loaded through an address lookup table (ALT, a key list stored on chain).

**Primary estimator:** every grid point carries equal weight. It uses the first 100 LaunchLab legs, and the first 300 pump trade legs of any quote kind, from each burst.
- LaunchLab: 7,100 legs (12,267 decoded in total).
- pump: 21,300 trade legs (60,355 decoded), of which **1,867 are custom-pair legs** (5,057 in total).

**Decoding:**
- **LaunchLab**, per `LAUNCHLAB_STONKFUN.md` §2.8:
  - Every top-level and inner trade instruction is a leg.
  - The quote mint is `accounts[10]`.
  - The amount comes from the sibling self-CPI `TradeEvent`: `amount_in` on buys, `amount_out` on sells, with the side from `trade_direction`.
- **pump:**
  - The v2 trades (`buy_v2`, `sell_v2`, `buy_exact_quote_in_v2`) take the quote mint from `accounts[2]`. A wSOL mint there means SOL. The amount is `TradeEvent.quote_amount`.
  - v1 trades are SOL.

**Result:** 0 decode errors on both venues. Every pump event parses with 0 bytes left over. The event quote mint equals the account quote mint on every non-SOL leg.

**Verified from raw account bytes (`getMultipleAccounts`):**

| check | result |
|---|---|
| LaunchLab `PoolState` accounts (owner `LanMV9s…`, discriminator `f7ede3f5d7c3de46`) | all 1,442 correct |
| LaunchLab legs whose base and quote match `PoolState` @205 / @237 | **12,267 of 12,267** |
| Pools whose `quote_decimals` @19 differs from the mint's decimals | 0 |
| pump `BondingCurve` accounts (owner `6EF8…`, discriminator `17b7f83760d8ac60`) | all 561 correct (442 at 151 B, 119 at 124 B) |
| pump non-SOL legs whose quote matches `BondingCurve` @83 | **6,934 of 6,934** |
| Quote mints read for owner and decimals @44 | 160 (65 SPL, 95 Token-2022) |

## LaunchLab: 141 quote assets, a very long tail

| rank | asset | share | cumulative | priced? |
|---:|---|---:|---:|:--:|
| 1 | STONK `6GmAFSYs…` | 8.9% | 8.9% | yes |
| 2 | GRND `GRNDYDpq…` | 7.6% | 16.5% | **no** |
| 3 | WBTC `3NZ9JMVB…` | 6.7% | 23.2% | yes |
| 4 | GLDx `Xsv9hRk1…` | 3.6% | 26.8% | **no** |
| 5 | SPYx | 3.4% | 30.2% | yes |
| 6–10 | ANTHROPIC, SPCXx, xSOL, NVDAx, OPENAI | 2.9–3.3% each | 45.3% | yes |
| 11–15 | SOL, tOpenAI, SILV, DOGE, hSOL | 2.2–2.6% each | 57.2% | mixed |

**Assets needed to cover 90 / 95 / 98 / 99% of legs: 54 / 71 / 89 / 103.**
- The top 10 together carry only 45%.
- The eight 600-leg bursts alone would have said 26 / 36 / 49 / 62. Short samples understate the tail by about 2×.
- These counts rise with sample size: 141 assets in 7,100 legs is not saturated, so read the 99% figure as a floor.

**Sidecar coverage today: 46.7% of legs** (census: 27.9%). The unpriced assets needed on top, in rank order:

| to reach | unpriced assets to add |
|---|---:|
| 90% | 36 |
| 95% | 53 |
| 98% | 71 |
| 99% | 85 |

The first additions, in order: GRND `GRNDYDpqwpCm6jVxpbh4xT5AM4r3p391qYsKTHqgaET2`, GLDx, tOpenAI `oPAiAikW…`, SILV, hSOL, JUP, GMEx, DJT, GOOGLx, DNUT, POLYMARKET, AMZNx.

## pump.fun custom pairs: 51 assets, one anchor

About 88% of pump trade legs are SOL. Among custom pairs (non-SOL, non-USDC):

| rank | asset | share | cumulative | priced? |
|---:|---|---:|---:|:--:|
| 1 | PUMP `pumpCmXq…` | **34.3%** | 34.3% | yes |
| 2 | SPYx | 11.9% | 46.2% | yes |
| 3 | DJT `DJTu7vi8…` | 7.1% | 53.3% | **no** |
| 4 | SPCX `SPCXxcqX…` (not SPCXx) | 5.8% | 59.1% | **no** |
| 5 | MGM `MGMuubtU…` | 4.9% | 64.0% | **no** |
| 6–9 | NVDAx, AAPLx, GMEx, PLTRx | 3.4–4.0% each | 78.5% | mixed |

**Assets needed to cover 90 / 95 / 98 / 99% of legs: 18 / 26 / 33 / 39.**
- With USDC counted as a quote: 15 / 23 / 32 / 38 (USDC is 25% of non-SOL legs).
- **PUMP is 34%, not ~92%**, of custom-pair legs over the day.

**Sidecar coverage today: 58.1%** of custom-pair legs, or 68.6% counting USDC. The unpriced assets needed on top:

| to reach | unpriced assets to add |
|---|---:|
| 90% | 10 |
| 95% | 17 |
| 98% | 24 |
| 99% | 29 |

The first additions: DJT, SPCX, MGM, GMEx, PLTRx, AMZNx, MSFTx, PONS, WETH, GLDx.

## Stability across the eight windows

**Verdict:**
- **Which asset is on top is unstable.** The top asset changes in 6 of 8 LaunchLab windows and in 4 of 8 pump windows.
- **The number of assets needed is stable.**
- **Leaving any one window out**, LaunchLab still needs 50–55 / 66–71 / 83–89 / 96–103 assets. pump custom pairs need 16–18 / 24–26 / 31–35 / 36–40.

Assets that dominate only one window. Here "dominate" means at least 10% of that window, with a median share in the other windows below a third of that.

| venue | asset | its window | its share there | median share in the other windows |
|---|---|---|---:|---:|
| LaunchLab | GRND | w1 | 35.8% | 1.2% |
| LaunchLab | GLDx | w3 | 11.4% | 0.5% |
| LaunchLab | SILV | w5 | 11.0% | 0.2% |
| LaunchLab | hSOL | w2 | 10.6% | 0.5% |
| LaunchLab | JUP | w0 | 10.1% | 0.3% |
| LaunchLab | DJT | w0 | 10.3% | 0.0% |
| LaunchLab | ANTHROPIC | w4 | 12.0% | 1.1% |
| pump | MGM | w2 | 37.5% | 0.0% |
| pump | GMEx | w4 | 35.3% | 0.0% |
| pump | SPYx | w3 | 30.3% | 2.4% |
| pump | PLTRx | w6 | 26.5% | 0.0% |
| pump | DJT | w3 | 24.0% | 0.0% |
| pump | MSFTx | w4 | 19.0% | 0.2% |

**Persistent assets:**
- LaunchLab: STONK, WBTC and SPYx are in all 8 windows. STONK spikes in w4 and w7 but is 6.3% at the median, so it is a persistent leader, not a one-window artifact.
- pump: PUMP is the one anchor. It is in the top 10 of all 8 windows and is the top asset in 23 of 71 bursts.
- Many of the one-window assets owe their volume to a single coin. The "top base coin" share of their legs: DJT on pump 98%, XMR 100%, PLTRx 88%.

## What this means for the price feed

- **Covering 95% of rows needs about 70 quote assets on LaunchLab and about 26 on pump, not 17.**
- **The list must be chosen from the day ranking, not from a census.** COINx and `4TyZGq…` would have been added first on census evidence; the day data puts them at rank 40 and nowhere.
- **The tail cannot be pre-listed by hand.** One-window assets reach 11–37% of a window and near-zero elsewhere.
  - Price any quote mint seen in a trade on demand, from its deepest pool.
  - Log the unpriced-mint counter per row, so that coverage is measured during the run rather than assumed.

## Credits and reproduction

**Credits:** at most **8,598**, counted at Helius's published rates:

| item | credits |
|---|---:|
| `getTransactionsForAddress`, 456 successful calls, 78,900 transactions | 7,890 |
| 62 failed calls on the out-of-range grid point, charged 10 each as a worst case | 620 |
| Probes and smoke tests | 55 |
| `getMultipleAccounts` | 23 |
| DAS (symbol lookup) | 10 |

The account balance could not be read (no session), so this is a counted upper bound, not a metered figure.

USD figures in the JSON use Jupiter's *current* price, not the price at trade time. They are context only.

**Raw data and scripts:** `/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/pricecov/`.
- Legs: `ll_legs.jsonl`, `pump_legs.jsonl`, `pumpd_legs.jsonl`
- Burst logs: `*_windows.jsonl`
- Raw account reads: `acc_*.json`
- Scripts: `coll.py` (collector, resumable), `dec.py` (decoder), `agg.py` (verification and aggregation)
- The scratch area is temporary. To regenerate, run `coll.py` with the end time `1789125751`, at about 7,900 credits.
