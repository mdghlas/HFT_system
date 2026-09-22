# B.8 — what his fees, tips and failed copies cost per landed position

Per SOL of entry size, over his complete SOL-quoted positions; failed transactions are those of the same coin inside the position's window. SE clustered by coin.

| group | positions | size p50 | landed fees/SOL | landed tips/SOL | failed-buy fees/SOL | failed-sell fees/SOL | total cost/SOL ± SE | failed buys / sells per position | chunks |
|---|---|---|---|---|---|---|---|---|---|
| all: all | 2147 | 2.5 | 0.0325 | 0.0291 | 0.0002 | 0.0001 | +0.0619 ± 0.0191 | 0.68 / 2.94 | 3.31 |
| by_lane: snipe (lane 1) | 1095 | 1.8 | 0.0154 | 0.0136 | 0.0002 | 0.0000 | +0.0293 ± 0.0008 | 0.40 / 0.77 | 1.83 |
| by_lane: copy (lane 16) | 905 | 3.0 | 0.0548 | 0.0497 | 0.0003 | 0.0002 | +0.1050 ± 0.0452 | 1.05 / 5.90 | 5.32 |
| by_lane: snipe (lane 0) | 147 | 1.7 | 0.0227 | 0.0176 | 0.0000 | 0.0000 | +0.0404 ± 0.0063 | 0.46 / 0.85 | 1.97 |
| by_route: router_0x0e_buy_curve_sol | 661 | 1.8 | 0.0129 | 0.0251 | 0.0002 | 0.0000 | +0.0383 ± 0.0016 | 0.03 / 0.86 | 1.86 |
| by_route: direct_pump_buy_exact_sol_in | 1350 | 3.0 | 0.0149 | 0.0080 | 0.0003 | 0.0000 | +0.0231 ± 0.0008 | 0.85 / 3.54 | 3.69 |
| by_route: direct_amm_buy_exact_quote_in | 124 | 4.0 | 0.3320 | 0.2829 | 0.0002 | 0.0012 | +0.6163 ± 0.3287 | 0.27 / 7.30 | 6.69 |
| by_route: router_0x1c_buy_after_trigger | 12 | 4.25 | 0.0001 | 0.0012 | 0.0016 | 0.0000 | +0.0028 ± 0.0009 | 22.08 / 5.00 | 5.00 |
| by_venue: pump_curve | 2023 | 2.5 | 0.0141 | 0.0136 | 0.0003 | 0.0000 | +0.0280 ± 0.0008 | 0.71 / 2.67 | 3.10 |
| by_venue: pump_amm | 124 | 4.0 | 0.3320 | 0.2829 | 0.0002 | 0.0012 | +0.6163 ± 0.3287 | 0.27 / 7.30 | 6.69 |

## Intents (signal id × coin × route × 4-slot bucket), buys

| route | intents | copies per intent | landed share | failed fees per landed intent (SOL) |
|---|---|---|---|---|
| direct_pump_buy_exact_sol_in | 3898 | 1.1 | 0.35 | 0.0423 |
| direct_pump_buy_exact_quote_in_v2 | 1240 | 1.1 | 0.47 | 0.0058 |
| router_0x0e_buy_curve_sol | 701 | 1.0 | 1.00 | 0.0000 |
| direct_amm_buy_exact_quote_in | 231 | 1.0 | 0.54 | 0.1198 |
| router_0x1c_buy_after_trigger | 146 | 13.8 | 0.08 | 0.0208 |
| router_0x1e_buy_curve_quoted | 67 | 1.0 | 0.97 | 0.0000 |
| router_0x22_buy_amm_after_trigger | 3 | 17.7 | 0.00 | 0.0075 |

Per 24 h over the 75.2 h decode: landed fees 53.3 SOL, landed tips 46.5 SOL, fees on failed transactions 25.9 SOL.
