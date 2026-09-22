# 17 — what the target's own deferrals returned, on his own positions

Plan: `PLAN.md`. Return = SOL the due chunk fetches later ÷ SOL it would have fetched at the comparison point − 1 (pool values, his own sales put back where needed; fees and the tip are identical on both sides). SE clustered by coin.

Ticks 3,403; held share 0.36; counts {'censored': 45, 'fetched_ladder_positions': 106}; when he holds, his sale comes {'p50': 7, 'p90': 16, 'mean': 7.3941128372853635} slots after the scheduled tick.


## all

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0184 ± 0.0059 (median -0.0025, positive 0.42, n 1,223, coins 798) |
| held & price>=1.10x prev chunk: real deferral | +0.0243 ± 0.0143 (median -0.0227, positive 0.39, n 421, coins 336) |
| held & price<1.10x: real deferral | +0.0153 ± 0.0053 (median +0.0000, positive 0.44, n 802, coins 606) |
| held: one-spacing deferral (like for like) | +0.0206 ± 0.0048 (median +0.0000, positive 0.48, n 1,214, coins 794) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0203 ± 0.0031 (median +0.0000, positive 0.45, n 2,127, coins 808) |
| green (price>=1.10x) ticks, held: one-spacing | +0.0260 ± 0.0087 (median -0.0031, positive 0.49, n 419, coins 336) |
| green ticks, fired: one-spacing counterfactual | +0.1081 ± 0.0225 (median +0.0267, positive 0.57, n 163, coins 147) |
| not-green ticks, held: one-spacing | +0.0178 ± 0.0055 (median +0.0000, positive 0.47, n 795, coins 600) |
| not-green ticks, fired: one-spacing counterfactual | +0.0130 ± 0.0027 (median +0.0000, positive 0.44, n 1,964, coins 756) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0490 ± 0.0090 (median +0.0015, positive 0.51, n 582, coins 430) |
| ALL ticks (rule: always defer): one-spacing | +0.0204 ± 0.0027 (median +0.0000, positive 0.46, n 3,341, coins 1,096) |

## derive

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0133 ± 0.0098 (median -0.0035, positive 0.42, n 525, coins 351) |
| held & price>=1.10x prev chunk: real deferral | +0.0229 ± 0.0256 (median -0.0220, positive 0.38, n 180, coins 149) |
| held & price<1.10x: real deferral | +0.0083 ± 0.0081 (median +0.0000, positive 0.44, n 345, coins 259) |
| held: one-spacing deferral (like for like) | +0.0116 ± 0.0064 (median -0.0025, positive 0.45, n 521, coins 350) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0218 ± 0.0040 (median +0.0000, positive 0.47, n 1,121, coins 389) |
| green (price>=1.10x) ticks, held: one-spacing | +0.0092 ± 0.0110 (median -0.0200, positive 0.41, n 179, coins 149) |
| green ticks, fired: one-spacing counterfactual | +0.1020 ± 0.0374 (median +0.0001, positive 0.52, n 63, coins 57) |
| not-green ticks, held: one-spacing | +0.0129 ± 0.0076 (median +0.0000, positive 0.47, n 342, coins 257) |
| not-green ticks, fired: one-spacing counterfactual | +0.0170 ± 0.0035 (median +0.0000, positive 0.46, n 1,058, coins 367) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0334 ± 0.0130 (median -0.0078, positive 0.44, n 242, coins 189) |
| ALL ticks (rule: always defer): one-spacing | +0.0186 ± 0.0034 (median +0.0000, positive 0.46, n 1,642, coins 514) |

## confirm

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0222 ± 0.0073 (median -0.0015, positive 0.43, n 698, coins 449) |
| held & price>=1.10x prev chunk: real deferral | +0.0254 ± 0.0163 (median -0.0231, positive 0.39, n 241, coins 187) |
| held & price<1.10x: real deferral | +0.0205 ± 0.0069 (median +0.0000, positive 0.45, n 457, coins 348) |
| held: one-spacing deferral (like for like) | +0.0274 ± 0.0069 (median +0.0000, positive 0.49, n 693, coins 446) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0187 ± 0.0049 (median +0.0000, positive 0.44, n 1,006, coins 421) |
| green (price>=1.10x) ticks, held: one-spacing | +0.0386 ± 0.0128 (median +0.0070, positive 0.54, n 240, coins 187) |
| green ticks, fired: one-spacing counterfactual | +0.1120 ± 0.0282 (median +0.0461, positive 0.60, n 100, coins 90) |
| not-green ticks, held: one-spacing | +0.0215 ± 0.0078 (median +0.0000, positive 0.47, n 453, coins 344) |
| not-green ticks, fired: one-spacing counterfactual | +0.0084 ± 0.0042 (median +0.0000, positive 0.42, n 906, coins 391) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0601 ± 0.0123 (median +0.0112, positive 0.56, n 340, coins 241) |
| ALL ticks (rule: always defer): one-spacing | +0.0223 ± 0.0041 (median +0.0000, positive 0.46, n 1,699, coins 584) |

## recorded positions only

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0122 ± 0.0049 (median -0.0023, positive 0.43, n 1,100, coins 735) |
| held & price>=1.10x prev chunk: real deferral | +0.0026 ± 0.0101 (median -0.0258, positive 0.38, n 362, coins 300) |
| held & price<1.10x: real deferral | +0.0169 ± 0.0054 (median +0.0000, positive 0.45, n 738, coins 562) |
| held: one-spacing deferral (like for like) | +0.0211 ± 0.0050 (median +0.0000, positive 0.48, n 1,099, coins 735) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0201 ± 0.0032 (median +0.0000, positive 0.45, n 2,008, coins 766) |
| green (price>=1.10x) ticks, held: one-spacing | +0.0241 ± 0.0095 (median -0.0041, positive 0.48, n 361, coins 300) |
| green ticks, fired: one-spacing counterfactual | +0.1142 ± 0.0242 (median +0.0276, positive 0.58, n 150, coins 137) |
| not-green ticks, held: one-spacing | +0.0196 ± 0.0057 (median +0.0000, positive 0.48, n 738, coins 562) |
| not-green ticks, fired: one-spacing counterfactual | +0.0125 ± 0.0027 (median +0.0000, positive 0.44, n 1,858, coins 721) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0506 ± 0.0099 (median +0.0002, positive 0.51, n 511, coins 389) |
| ALL ticks (rule: always defer): one-spacing | +0.0204 ± 0.0028 (median +0.0000, positive 0.46, n 3,107, coins 1,025) |

## fetched (long / uncovered) positions only

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0739 ± 0.0379 (median -0.0067, positive 0.39, n 123, coins 70) |
| held & price>=1.10x prev chunk: real deferral | +0.1578 ± 0.0770 (median -0.0048, positive 0.46, n 59, coins 39) |
| held & price<1.10x: real deferral | -0.0035 ± 0.0223 (median -0.0114, positive 0.33, n 64, coins 49) |
| held: one-spacing deferral (like for like) | +0.0162 ± 0.0155 (median -0.0000, positive 0.45, n 115, coins 66) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0249 ± 0.0127 (median +0.0010, positive 0.51, n 119, coins 48) |
| green (price>=1.10x) ticks, held: one-spacing | +0.0380 ± 0.0224 (median +0.0078, positive 0.52, n 58, coins 39) |
| green ticks, fired: one-spacing counterfactual | +0.0379 ± 0.0338 (median -0.0075, positive 0.46, n 13, coins 10) |
| not-green ticks, held: one-spacing | -0.0059 ± 0.0212 (median -0.0026, positive 0.39, n 57, coins 43) |
| not-green ticks, fired: one-spacing counterfactual | +0.0233 ± 0.0138 (median +0.0015, positive 0.52, n 106, coins 41) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0379 ± 0.0203 (median +0.0044, positive 0.51, n 71, coins 44) |
| ALL ticks (rule: always defer): one-spacing | +0.0206 ± 0.0099 (median +0.0000, positive 0.48, n 234, coins 80) |

## ticks 30+ slots after entry

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0031 ± 0.0103 (median -0.0071, positive 0.39, n 263, coins 198) |
| held & price>=1.10x prev chunk: real deferral | +0.0032 ± 0.0190 (median -0.0200, positive 0.36, n 112, coins 97) |
| held & price<1.10x: real deferral | +0.0030 ± 0.0101 (median +0.0000, positive 0.42, n 151, coins 122) |
| held: one-spacing deferral (like for like) | +0.0020 ± 0.0078 (median -0.0042, positive 0.44, n 259, coins 198) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0102 ± 0.0040 (median +0.0000, positive 0.44, n 1,056, coins 416) |
| green (price>=1.10x) ticks, held: one-spacing | -0.0061 ± 0.0125 (median -0.0168, positive 0.41, n 110, coins 96) |
| green ticks, fired: one-spacing counterfactual | +0.0722 ± 0.0324 (median +0.0198, positive 0.55, n 62, coins 56) |
| not-green ticks, held: one-spacing | +0.0079 ± 0.0099 (median +0.0000, positive 0.46, n 149, coins 121) |
| not-green ticks, fired: one-spacing counterfactual | +0.0063 ± 0.0037 (median +0.0000, positive 0.43, n 994, coins 399) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0221 ± 0.0134 (median -0.0052, positive 0.46, n 172, coins 140) |
| ALL ticks (rule: always defer): one-spacing | +0.0086 ± 0.0034 (median +0.0000, positive 0.44, n 1,315, coins 474) |
