**Declared 2026-10-04, before any share was computed:** on his 728 placed copy-lane fills (the join of `target_copies.py` / `E_relays__E-01_bidsplit.py`), his landed bid = tip + ⌈cu_price × his requested CU limit / 10⁶⌉ lamports and the win's value = his fill's SOL × study 22's position-1 edge of the fill's rival band (0 / 1 / 2–3 / 4+ others → 0.029 / 0.054 / 0.111 / 0.222 per SOL); the share is their ratio, reported per relay class × band as n and p25 / p50 / p75 (p50 with a coin-clustered bootstrap SE), on the fills whose size is in SOL.
**Declared rule:** a class's share is "about constant across bands" when every band with n ≥ 10 has its p50 within a factor of 2 of the class's pooled p50; otherwise it is not, and the class is quoted per band.

# 21g — his bid as a share of what a position-1 win is worth (2026-10-04)

Script `bid_shares.py`, numbers `bid_shares.json`. His placed copy-lane fills: 728; used 524 (size in SOL); excluded: size not in SOL (direct_pump_buy_exact_quote_in_v2) 204. Priority fee = ⌈cu_price × cu_limit / 10⁶⌉ on his requested limit, equal to the chain's own fee less the base fee on 728 of 728 rows. Win = fill SOL × 0.029 / 0.054 / 0.111 / 0.222 by 0 / 1 / 2–3 / 4+ others (OUR hot leads' position-1 edge, study 22 §1, applied to his fills). Shares as fractions of the win (0.50 = half the win); SE = coin-clustered bootstrap of the p50.

## 1. Per relay class, all bands pooled — "his proportions"

| relay class (landed copy) | n (coins) | share p25 | share p50 ± SE | share p75 | bid p50 (lamports) | tip p50 | priority p50 | fill p50 (SOL) | about constant across bands? |
|---|---|---|---|---|---|---|---|---|---|
| Jito bundle | 92 (92) | 0.175 | 0.287 ± 0.020 | 0.535 | 92,414,066 | 92,414,066 | 0 | 3.00 | no |
| Helius Sender | 61 (60) | 0.027 | 0.157 ± 0.050 | 0.270 | 35,156,543 | 35,000,000 | 0 | 3.00 | yes |
| node1 | 108 (107) | 0.013 | 0.036 ± 0.004 | 0.078 | 8,103,011 | 1,100,000 | 7,003,011 | 3.00 | yes |
| no-tip plain | 128 (124) | 0.038 | 0.186 ± 0.035 | 0.399 | 70,597,807 | 0 | 70,597,807 | 3.00 | no |
| cheap 0.0011-tip relays | 135 (130) | 0.008 | 0.021 ± 0.005 | 0.087 | 4,900,000 | 1,100,000 | 1,000,000 | 3.00 | no |
| every class | 524 (475) | 0.019 | 0.086 ± 0.011 | 0.269 | 34,444,000 | 1,100,000 | 3,800,000 | 3.00 | |

## 2. Per relay class and rival band

| relay class | band (others) | n (coins) | share p25 | share p50 ± SE | share p75 | p50 ÷ pooled p50 | bid p50 (lamports) |
|---|---|---|---|---|---|---|---|
| Jito bundle | 0 | 12 (12) | 0.562 | 0.841 ± 0.234 | 1.314 | 2.93 | 79,203,561 |
| Jito bundle | 1 | 23 (23) | 0.260 | 0.287 ± 0.100 | 0.600 | 1.00 | 41,180,000 |
| Jito bundle | 2-3 | 22 (22) | 0.181 | 0.281 ± 0.058 | 0.465 | 0.98 | 82,720,602 |
| Jito bundle | 4+ | 35 (35) | 0.140 | 0.227 ± 0.044 | 0.321 | 0.79 | 126,007,000 |
| Helius Sender | 0 | 7 (7) | 0.015 | 0.021 ± 0.176 | 0.389 | n < 10 | 2,100,000 |
| Helius Sender | 1 | 12 (12) | 0.035 | 0.222 ± 0.092 | 0.306 | 1.41 | 31,000,000 |
| Helius Sender | 2-3 | 16 (16) | 0.028 | 0.176 ± 0.076 | 0.410 | 1.12 | 44,376,234 |
| Helius Sender | 4+ | 26 (26) | 0.032 | 0.117 ± 0.055 | 0.248 | 0.75 | 72,601,200 |
| node1 | 0 | 7 (7) | 0.024 | 0.100 ± 0.105 | 0.271 | n < 10 | 5,819,000 |
| node1 | 1 | 20 (20) | 0.030 | 0.042 ± 0.017 | 0.131 | 1.18 | 4,900,011 |
| node1 | 2-3 | 29 (29) | 0.015 | 0.024 ± 0.020 | 0.086 | 0.66 | 7,706,000 |
| node1 | 4+ | 52 (52) | 0.009 | 0.035 ± 0.009 | 0.060 | 0.99 | 23,600,006 |
| no-tip plain | 0 | 13 (13) | 0.375 | 0.828 ± 0.174 | 0.907 | 4.46 | 78,913,560 |
| no-tip plain | 1 | 20 (20) | 0.192 | 0.447 ± 0.132 | 0.879 | 2.41 | 71,112,500 |
| no-tip plain | 2-3 | 33 (33) | 0.030 | 0.140 ± 0.058 | 0.325 | 0.75 | 49,254,120 |
| no-tip plain | 4+ | 62 (60) | 0.035 | 0.094 ± 0.027 | 0.218 | 0.51 | 88,204,860 |
| cheap 0.0011-tip relays | 0 | 18 (18) | 0.021 | 0.030 ± 0.017 | 0.071 | 1.46 | 2,100,000 |
| cheap 0.0011-tip relays | 1 | 25 (25) | 0.013 | 0.039 ± 0.078 | 0.266 | 1.88 | 5,090,000 |
| cheap 0.0011-tip relays | 2-3 | 34 (33) | 0.008 | 0.021 ± 0.015 | 0.090 | 1.01 | 4,950,000 |
| cheap 0.0011-tip relays | 4+ | 58 (57) | 0.003 | 0.009 ± 0.007 | 0.055 | 0.43 | 6,566,000 |

## 3. Every class together, by band (does his bid follow the win?)

| band (others) | edge per SOL | n | share p50 ± SE | bid p50 (lamports) | fill p50 (SOL) |
|---|---|---|---|---|---|
| 0 | 0.029 | 57 | 0.207 ± 0.134 | 31,000,000 | 3.00 |
| 1 | 0.054 | 100 | 0.227 ± 0.038 | 31,000,001 | 3.00 |
| 2-3 | 0.111 | 134 | 0.100 ± 0.015 | 31,050,000 | 3.00 |
| 4+ | 0.222 | 233 | 0.054 ± 0.007 | 39,100,010 | 3.00 |

## 4. The study's in-scope rows only (pump curve, SOL quote, not a holder-reward coin), pooled per class

| relay class | n (coins) | share p25 | share p50 ± SE | share p75 |
|---|---|---|---|---|
| Jito bundle | 52 (52) | 0.182 | 0.281 ± 0.022 | 0.474 |
| Helius Sender | 29 (28) | 0.027 | 0.097 ± 0.057 | 0.270 |
| node1 | 66 (66) | 0.012 | 0.035 ± 0.007 | 0.098 |
| no-tip plain | 83 (79) | 0.035 | 0.194 ± 0.049 | 0.442 |
| cheap 0.0011-tip relays | 89 (87) | 0.008 | 0.029 ± 0.009 | 0.102 |
