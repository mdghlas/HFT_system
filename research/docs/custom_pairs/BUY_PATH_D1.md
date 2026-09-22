# D1 — the BUY path of 2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG on custom-pair coins

Settled from bytes over 10 buys spanning 6 quote assets (SPYx, NVDAx, WBTC, HOODx, QQQx, DOGE) plus the USDC case,
and 4 route shapes (top-level pump.fun, router 3hGfV opcode 0x1e -> pump CPI, Raydium LaunchLab, Raydium CPMM).

## Verdict

**REFUTED.** No buy uses `buy_exact_sol_in` (disc `38fc74089edfcd5f`). Every pump-routed buy carries either
`c2ab1c46684d5b2f` = `buy_exact_quote_in_v2` at TOP LEVEL, or `b817ee6167c5d33d` = `BuyV2` as a CPI under router 0x1e.
The wallet never spends SOL on the coin: it spends a quote token it already holds. No WSOL account appears in any of the 10 buys.

**Program-level impossibility proof:** two third-party transactions in the same blocks tried `buy_exact_sol_in` on these
very curves and failed with `AnchorError caused by account: bonding_curve. Error Code: UnsupportedQuoteMint. Error Number: 6063`:
* `5h2p4zrpHm2tdPiDztx3nR4ZzamURbZ3tW1rTFwvJH8KA9qFqukQ3XVwW4fJVnQKWMDfrgmJt1wXtP9QFG7zQtvq` slot 445778235 idx 1217 (SPYx curve CWMy6qBC…)
* `2UCc1K7kgnMR8k5shyVMgh99HHe1RqLcERdgEwSdvGuLm4YEYUb7AQKnhh7AhDfMUtf6hnUgGrQGUDqG59eKfZBM` slot 445779134 idx 1211 (NVDAx curve BqeAxzZq…)

**USDC:** the USDC-quoted buy is also `buy_exact_quote_in_v2`, not `buy_exact_sol_in` — sig `3ifoAvD9…`, data
`c2ab1c46684d5b2f00cb280c000000003b095b31a6160000`, bytes 8..16 = 204,000,000 = 204.000000 USDC.

## Per-signature summary

| key | signature | quote | top-level venue ix | spend (quote) | size (SOL, ref rate) | entry cost (SOL) | bps |
|---|---|---|---|---|---|---|---|
| SPYx_pump | `4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd` | SPYx | pump.buy_exact_quote_in_v2 | 55603341 | 4.1734 | 0.055572 | 133.16 |
| NVDAx_pump | `4Fa9Kbpqco27A6Ahom3Z7ERGQRpH4Y8VxGvfc8iDhQxFaNeHWp5dbX6mGBMjwWPybrbrCSpdtxUpPCpZSMDf5G56` | NVDAx | pump.buy_exact_quote_in_v2 | 81992667 | 1.7938 | 0.026194 | 146.03 |
| WBTC_pump | `4gmj2mJ9Gpw52Kf9ckZtP3QfbUKC6TGWoZ8MX6WV1BcRvZfGw9en2xsFeKDyLNMFsrgboNaPPbZmACXP5zFVB2W1` | WBTC | pump.buy_exact_quote_in_v2 | 195139 | 1.4941 | 0.022413 | 150.01 |
| HOODx_pump | `2io3pAXngeridmYF7KHDeziPzLvfbFXoXJjbpayd2fdC98SMVUiR4AXzcgx8pRBJJoS7JGJuoGS4mNbWLPaPxwg3` | HOODx | pump.buy_exact_quote_in_v2 | 157452330 | 1.7797 | 0.026021 | 146.21 |
| SPYx_router1e | `Rmnygv7AU5zWH62rybhNNJAUt6rv8cdxB2doaWLDhPmqzL5UU8H9PghvNmsDr4jUWbTBgLBh4gVizSeNqYPhSmC` | SPYx | router opcode 0x1e | 23888101 | 1.7929 | 0.023240 | 129.62 |
| NVDAx_router1e | `2PRKuJuyxmoZ24XGJsEPvJJn6QrQS9XaSPejdFdZkWiiXnJiL9Q2ViG2CnFTdxVr83ssgNdnLr51qdExvULZrnbz` | NVDAx | router opcode 0x1e | 82851873 | 1.8126 | 0.023382 | 129.0 |
| DOGE_launchlab | `4yuzTpkebU6gyzR4ZrJRZWCiNEMrN9WGwKhmxeJ7pKVysHgMqTp7ZrZWK6ybmPRGJHr45H4WhxTxhoq6uq4W7Kpu` | DOGE | launchlab.buy_exact_in | 471224930948 | 4.0362 | 0.083237 | 206.23 |
| QQQx_launchlab | `2UQ8mrZx9vXjrA98fHxooJAkp6FnyihABjU9MZ4WWeJ8K4sYPvSTncYVjtePdurdx87uhbZNoKvPDX5bbwUwuLis` | QQQx | launchlab.buy_exact_in | 57071106 | 4.0145 | 0.166411 | 414.52 |
| WBTC_cpmm | `3YqXYTSJrECSteq6PXdsY5DR22KmSC3hKUWbcPfLeU3HtFUotA3F5yUsYe79Ah5W935RHSSdtkzrg5CNtdzSj61R` | WBTC | cpmm.swap_base_input | 388526 | 2.9748 | 0.032153 | 108.09 |
| USDC_pump | `3ifoAvD9sUkZUxmLrAAdmbZhPnDRsPCPP9pP97tjYP1LqUpozbWMChuvrSaCwQoumS48m4gwnCPpamUb539gQauL` | USDC | pump.buy_exact_quote_in_v2 | 204000000 | 1.9969 | 0.040758 | 204.11 |

Full machine-readable decode: `target_buy_path_D1.json` (this directory).

Reference SOL/quote rates are NOT implied by the buy transactions (they contain no SOL leg for the quote);
they come from the treasury 9BhkaAyb… aggregator conversions in the same cluster — each row names its source signature.

