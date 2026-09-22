# 14 — congestion entry from a post-execution stream: result

Plan: `PLAN.md` (written before this ran). Exploratory. Unit = one (coin, slot) with a crowd buy; fill = END of slot s+k_in; exit = END of slot s+k_in+h; 1 SOL; P&L per SOL net of 1.25% fees each side and the study's tips; SE clustered by coin.

Units 365,083 on 27,267 coins (first half 189,009, second 176,073); counts {'rows_used': 554086, 'graduated_within_20': 3636, 'units': 365083}

## Every unit, no signal (what buying any traded coin late earns)

| arm | first half | second half |
|---|---|---|
| in0_hold1 | -0.0210 ± 0.0001 (n 189,009, coins 14,170, win 0.13) | -0.0189 ± 0.0001 (n 176,073, coins 13,350, win 0.15) |
| in0_hold5 | -0.0176 ± 0.0004 (n 189,009, coins 14,170, win 0.27) | -0.0125 ± 0.0004 (n 176,073, coins 13,350, win 0.28) |
| in0_hold10 | -0.0193 ± 0.0006 (n 189,009, coins 14,170, win 0.32) | -0.0131 ± 0.0007 (n 176,073, coins 13,350, win 0.34) |
| in1_hold1 | -0.0245 ± 0.0001 (n 189,009, coins 14,170, win 0.10) | -0.0232 ± 0.0001 (n 176,073, coins 13,350, win 0.10) |
| in1_hold5 | -0.0236 ± 0.0003 (n 189,009, coins 14,170, win 0.23) | -0.0204 ± 0.0004 (n 176,073, coins 13,350, win 0.24) |
| in1_hold10 | -0.0253 ± 0.0006 (n 189,009, coins 14,170, win 0.29) | -0.0212 ± 0.0007 (n 176,073, coins 13,350, win 0.30) |
| in2_hold1 | -0.0262 ± 0.0001 (n 189,009, coins 14,170, win 0.09) | -0.0255 ± 0.0001 (n 176,073, coins 13,350, win 0.09) |
| in2_hold5 | -0.0265 ± 0.0003 (n 189,009, coins 14,170, win 0.22) | -0.0243 ± 0.0004 (n 176,073, coins 13,350, win 0.22) |
| in2_hold10 | -0.0278 ± 0.0006 (n 189,009, coins 14,170, win 0.28) | -0.0250 ± 0.0006 (n 176,073, coins 13,350, win 0.29) |

## By unique wallets in the last 5 slots — PRIMARY: land one slot after the signal, hold 5

| unique wallets | first half | second half |
|---|---|---|
| 0 | -0.0231 ± 0.0003 (n 31,414, coins 7,958, win 0.11) | -0.0197 ± 0.0004 (n 29,236, coins 7,451, win 0.13) |
| 1-2 | -0.0215 ± 0.0004 (n 44,375, coins 9,069, win 0.17) | -0.0163 ± 0.0005 (n 40,729, coins 8,546, win 0.19) |
| 3-5 | -0.0215 ± 0.0005 (n 44,199, coins 7,084, win 0.25) | -0.0174 ± 0.0006 (n 39,375, coins 7,164, win 0.25) |
| 6-10 | -0.0250 ± 0.0007 (n 37,247, coins 5,178, win 0.30) | -0.0227 ± 0.0009 (n 32,882, coins 5,362, win 0.29) |
| 11-20 | -0.0286 ± 0.0013 (n 23,015, coins 3,577, win 0.32) | -0.0270 ± 0.0013 (n 24,058, coins 3,579, win 0.33) |
| 21+ | -0.0284 ± 0.0027 (n 8,759, coins 1,338, win 0.37) | -0.0282 ± 0.0023 (n 9,793, coins 1,400, win 0.36) |

## By net SOL of those wallets — PRIMARY: land one slot after the signal, hold 5

| net SOL | first half | second half |
|---|---|---|
| <0 | -0.0197 ± 0.0005 (n 50,755, coins 5,440, win 0.27) | -0.0194 ± 0.0006 (n 42,296, coins 5,045, win 0.26) |
| 0-1 | -0.0218 ± 0.0003 (n 71,151, coins 10,797, win 0.17) | -0.0197 ± 0.0003 (n 61,799, coins 9,872, win 0.18) |
| 1-3 | -0.0253 ± 0.0006 (n 34,661, coins 6,788, win 0.26) | -0.0201 ± 0.0007 (n 34,512, coins 7,145, win 0.25) |
| 3-10 | -0.0314 ± 0.0012 (n 27,420, coins 6,234, win 0.29) | -0.0221 ± 0.0012 (n 30,764, coins 6,734, win 0.30) |
| 10+ | -0.0367 ± 0.0041 (n 5,022, coins 2,290, win 0.28) | -0.0278 ± 0.0035 (n 6,702, coins 2,462, win 0.32) |

## By unique wallets in the last 5 slots — zero latency (end of the signal slot), hold 5

| unique wallets | first half | second half |
|---|---|---|
| 0 | -0.0170 ± 0.0004 (n 31,414, coins 7,958, win 0.16) | -0.0110 ± 0.0005 (n 29,236, coins 7,451, win 0.20) |
| 1-2 | -0.0162 ± 0.0004 (n 44,375, coins 9,069, win 0.21) | -0.0098 ± 0.0005 (n 40,729, coins 8,546, win 0.24) |
| 3-5 | -0.0164 ± 0.0005 (n 44,199, coins 7,084, win 0.27) | -0.0103 ± 0.0006 (n 39,375, coins 7,164, win 0.29) |
| 6-10 | -0.0187 ± 0.0007 (n 37,247, coins 5,178, win 0.33) | -0.0134 ± 0.0009 (n 32,882, coins 5,362, win 0.33) |
| 11-20 | -0.0203 ± 0.0013 (n 23,015, coins 3,577, win 0.36) | -0.0181 ± 0.0013 (n 24,058, coins 3,579, win 0.36) |
| 21+ | -0.0216 ± 0.0027 (n 8,759, coins 1,338, win 0.39) | -0.0196 ± 0.0023 (n 9,793, coins 1,400, win 0.39) |

## By net SOL of those wallets — zero latency (end of the signal slot), hold 5

| net SOL | first half | second half |
|---|---|---|
| <0 | -0.0154 ± 0.0006 (n 50,755, coins 5,440, win 0.29) | -0.0139 ± 0.0007 (n 42,296, coins 5,045, win 0.30) |
| 0-1 | -0.0168 ± 0.0003 (n 71,151, coins 10,797, win 0.20) | -0.0126 ± 0.0004 (n 61,799, coins 9,872, win 0.23) |
| 1-3 | -0.0170 ± 0.0006 (n 34,661, coins 6,788, win 0.30) | -0.0111 ± 0.0007 (n 34,512, coins 7,145, win 0.30) |
| 3-10 | -0.0234 ± 0.0012 (n 27,420, coins 6,234, win 0.33) | -0.0114 ± 0.0012 (n 30,764, coins 6,734, win 0.34) |
| 10+ | -0.0242 ± 0.0043 (n 5,022, coins 2,290, win 0.32) | -0.0144 ± 0.0037 (n 6,702, coins 2,462, win 0.36) |

## By unique wallets in the last 5 slots — zero latency, hold 1

| unique wallets | first half | second half |
|---|---|---|
| 0 | -0.0204 ± 0.0002 (n 31,414, coins 7,958, win 0.08) | -0.0178 ± 0.0003 (n 29,236, coins 7,451, win 0.11) |
| 1-2 | -0.0212 ± 0.0002 (n 44,375, coins 9,069, win 0.09) | -0.0195 ± 0.0002 (n 40,729, coins 8,546, win 0.11) |
| 3-5 | -0.0217 ± 0.0002 (n 44,199, coins 7,084, win 0.11) | -0.0194 ± 0.0003 (n 39,375, coins 7,164, win 0.12) |
| 6-10 | -0.0212 ± 0.0003 (n 37,247, coins 5,178, win 0.16) | -0.0182 ± 0.0003 (n 32,882, coins 5,362, win 0.17) |
| 11-20 | -0.0199 ± 0.0004 (n 23,015, coins 3,577, win 0.21) | -0.0191 ± 0.0005 (n 24,058, coins 3,579, win 0.22) |
| 21+ | -0.0209 ± 0.0008 (n 8,759, coins 1,338, win 0.28) | -0.0192 ± 0.0007 (n 9,793, coins 1,400, win 0.28) |

## By net SOL of those wallets — zero latency, hold 1

| net SOL | first half | second half |
|---|---|---|
| <0 | -0.0222 ± 0.0002 (n 50,755, coins 5,440, win 0.12) | -0.0210 ± 0.0003 (n 42,296, coins 5,045, win 0.14) |
| 0-1 | -0.0215 ± 0.0001 (n 71,151, coins 10,797, win 0.09) | -0.0195 ± 0.0002 (n 61,799, coins 9,872, win 0.10) |
| 1-3 | -0.0197 ± 0.0003 (n 34,661, coins 6,788, win 0.15) | -0.0180 ± 0.0003 (n 34,512, coins 7,145, win 0.16) |
| 3-10 | -0.0204 ± 0.0004 (n 27,420, coins 6,234, win 0.21) | -0.0168 ± 0.0004 (n 30,764, coins 6,734, win 0.20) |
| 10+ | -0.0159 ± 0.0014 (n 5,022, coins 2,290, win 0.25) | -0.0137 ± 0.0012 (n 6,702, coins 2,462, win 0.27) |

## By unique wallets in the last 5 slots — one slot after, hold 10

| unique wallets | first half | second half |
|---|---|---|
| 0 | -0.0219 ± 0.0005 (n 31,414, coins 7,958, win 0.17) | -0.0166 ± 0.0006 (n 29,236, coins 7,451, win 0.20) |
| 1-2 | -0.0208 ± 0.0006 (n 44,375, coins 9,069, win 0.25) | -0.0134 ± 0.0007 (n 40,729, coins 8,546, win 0.27) |
| 3-5 | -0.0229 ± 0.0008 (n 44,199, coins 7,084, win 0.32) | -0.0186 ± 0.0009 (n 39,375, coins 7,164, win 0.31) |
| 6-10 | -0.0299 ± 0.0011 (n 37,247, coins 5,178, win 0.35) | -0.0263 ± 0.0014 (n 32,882, coins 5,362, win 0.34) |
| 11-20 | -0.0343 ± 0.0020 (n 23,015, coins 3,577, win 0.36) | -0.0314 ± 0.0020 (n 24,058, coins 3,579, win 0.36) |
| 21+ | -0.0296 ± 0.0047 (n 8,759, coins 1,338, win 0.40) | -0.0349 ± 0.0039 (n 9,793, coins 1,400, win 0.38) |

## By net SOL of those wallets — one slot after, hold 10

| net SOL | first half | second half |
|---|---|---|
| <0 | -0.0203 ± 0.0008 (n 50,755, coins 5,440, win 0.34) | -0.0199 ± 0.0010 (n 42,296, coins 5,045, win 0.33) |
| 0-1 | -0.0209 ± 0.0004 (n 71,151, coins 10,797, win 0.24) | -0.0179 ± 0.0005 (n 61,799, coins 9,872, win 0.25) |
| 1-3 | -0.0289 ± 0.0009 (n 34,661, coins 6,788, win 0.31) | -0.0206 ± 0.0011 (n 34,512, coins 7,145, win 0.32) |
| 3-10 | -0.0383 ± 0.0018 (n 27,420, coins 6,234, win 0.32) | -0.0267 ± 0.0018 (n 30,764, coins 6,734, win 0.34) |
| 10+ | -0.0417 ± 0.0062 (n 5,022, coins 2,290, win 0.30) | -0.0373 ± 0.0053 (n 6,702, coins 2,462, win 0.34) |

## The 30 cells at the primary metric (first half | second half)

| cell | first half | second half |
|---|---|---|
| U0|V<0 | — | — |
| U0|V0-1 | -0.0231 ± 0.0003 (n 31,414, coins 7,958, win 0.11) | -0.0197 ± 0.0004 (n 29,236, coins 7,451, win 0.13) |
| U0|V1-3 | — | — |
| U0|V3-10 | — | — |
| U0|V10+ | — | — |
| U1-2|V<0 | -0.0208 ± 0.0006 (n 12,117, coins 3,368, win 0.17) | -0.0192 ± 0.0007 (n 9,481, coins 2,956, win 0.17) |
| U1-2|V0-1 | -0.0204 ± 0.0004 (n 20,382, coins 5,473, win 0.16) | -0.0182 ± 0.0005 (n 17,381, coins 4,720, win 0.18) |
| U1-2|V1-3 | -0.0238 ± 0.0009 (n 9,252, coins 4,271, win 0.18) | -0.0142 ± 0.0013 (n 10,985, coins 4,777, win 0.20) |
| U1-2|V3-10 | -0.0253 ± 0.0037 (n 2,196, coins 1,898, win 0.28) | -0.0033 ± 0.0037 (n 2,575, coins 2,045, win 0.27) |
| U1-2|V10+ | -0.0220 ± 0.0070 (n 428, coins 427, win 0.11) | +0.0014 ± 0.0077 (n 307, coins 303, win 0.16) |
| U3-5|V<0 | -0.0185 ± 0.0007 (n 14,379, coins 3,115, win 0.25) | -0.0171 ± 0.0009 (n 10,934, coins 2,897, win 0.23) |
| U3-5|V0-1 | -0.0191 ± 0.0008 (n 11,031, coins 3,111, win 0.24) | -0.0192 ± 0.0009 (n 8,292, coins 2,751, win 0.23) |
| U3-5|V1-3 | -0.0249 ± 0.0009 (n 11,720, coins 3,604, win 0.25) | -0.0190 ± 0.0010 (n 11,438, coins 3,671, win 0.25) |
| U3-5|V3-10 | -0.0257 ± 0.0020 (n 6,480, coins 3,854, win 0.26) | -0.0146 ± 0.0018 (n 8,134, coins 4,391, win 0.27) |
| U3-5|V10+ | -0.0268 ± 0.0062 (n 589, coins 569, win 0.15) | -0.0076 ± 0.0095 (n 577, coins 546, win 0.23) |
| U6-10|V<0 | -0.0188 ± 0.0010 (n 13,167, coins 2,827, win 0.30) | -0.0186 ± 0.0011 (n 10,529, coins 2,698, win 0.29) |
| U6-10|V0-1 | -0.0213 ± 0.0013 (n 5,652, coins 2,074, win 0.31) | -0.0224 ± 0.0016 (n 4,347, coins 1,941, win 0.29) |
| U6-10|V1-3 | -0.0266 ± 0.0012 (n 8,779, coins 2,838, win 0.30) | -0.0242 ± 0.0015 (n 7,308, coins 2,666, win 0.29) |
| U6-10|V3-10 | -0.0343 ± 0.0017 (n 8,860, coins 3,404, win 0.29) | -0.0254 ± 0.0019 (n 9,478, coins 3,616, win 0.29) |
| U6-10|V10+ | -0.0346 ± 0.0081 (n 789, coins 668, win 0.30) | -0.0309 ± 0.0068 (n 1,220, coins 914, win 0.33) |
| U11-20|V<0 | -0.0201 ± 0.0016 (n 7,772, coins 1,964, win 0.35) | -0.0210 ± 0.0018 (n 7,853, coins 1,882, win 0.33) |
| U11-20|V0-1 | -0.0284 ± 0.0030 (n 2,161, coins 1,148, win 0.32) | -0.0250 ± 0.0030 (n 2,027, coins 1,115, win 0.32) |
| U11-20|V1-3 | -0.0272 ± 0.0022 (n 3,894, coins 1,626, win 0.33) | -0.0297 ± 0.0024 (n 3,685, coins 1,542, win 0.33) |
| U11-20|V3-10 | -0.0343 ± 0.0024 (n 7,385, coins 2,508, win 0.30) | -0.0306 ± 0.0021 (n 7,897, coins 2,535, win 0.32) |
| U11-20|V10+ | -0.0447 ± 0.0066 (n 1,803, coins 1,059, win 0.31) | -0.0323 ± 0.0048 (n 2,596, coins 1,325, win 0.33) |
| U21+|V<0 | -0.0233 ± 0.0038 (n 3,320, coins 851, win 0.38) | -0.0265 ± 0.0034 (n 3,499, coins 819, win 0.37) |
| U21+|V0-1 | -0.0256 ± 0.0068 (n 511, coins 317, win 0.38) | -0.0342 ± 0.0062 (n 516, coins 335, win 0.33) |
| U21+|V1-3 | -0.0247 ± 0.0048 (n 1,016, coins 475, win 0.39) | -0.0325 ± 0.0047 (n 1,096, coins 511, win 0.35) |
| U21+|V3-10 | -0.0328 ± 0.0040 (n 2,499, coins 801, win 0.36) | -0.0259 ± 0.0039 (n 2,680, coins 881, win 0.36) |
| U21+|V10+ | -0.0363 ± 0.0078 (n 1,413, coins 519, win 0.34) | -0.0303 ± 0.0060 (n 2,002, coins 675, win 0.36) |

## Decision rule

Derived rule (first-half cells with n ≥ 300 and mean − 2·SE > 0): **none — rejected on the derive half**


Information only — best first-half cell at zero latency, hold 5: U3-5|V10+: first -0.0098 ± 0.0067 (n 589, coins 569, win 0.25), second -0.0003 ± 0.0099 (n 577, coins 546, win 0.29)

