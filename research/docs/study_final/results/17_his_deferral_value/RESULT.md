# 17 — what the target's own deferrals returned, on his own positions

Plan: `PLAN.md`. Return = SOL the due chunk fetches later ÷ SOL it would have fetched at the comparison point − 1 (pool values, his own sales put back where needed; fees and the tip are identical on both sides). SE clustered by coin.

Ticks 3,111; held share 0.35; counts {'censored': 1}; when he holds, his sale comes {'p50': 7.0, 'p90': 16, 'mean': 7.016363636363637} slots after the scheduled tick.


## all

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

## derive

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0042 ± 0.0068 (median -0.0025, positive 0.42, n 473, coins 327) |
| held & price>=1.10x prev chunk: real deferral | -0.0064 ± 0.0127 (median -0.0227, positive 0.37, n 155, coins 133) |
| held & price<1.10x: real deferral | +0.0094 ± 0.0080 (median +0.0000, positive 0.45, n 318, coins 243) |
| held: one-spacing deferral (like for like) | +0.0115 ± 0.0065 (median -0.0021, positive 0.46, n 472, coins 327) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0215 ± 0.0041 (median +0.0000, positive 0.46, n 1,058, coins 371) |
| green (price>=1.10x) ticks, held: one-spacing | +0.0065 ± 0.0122 (median -0.0207, positive 0.41, n 154, coins 133) |
| green ticks, fired: one-spacing counterfactual | +0.1091 ± 0.0411 (median +0.0001, positive 0.53, n 57, coins 54) |
| not-green ticks, held: one-spacing | +0.0140 ± 0.0073 (median +0.0000, positive 0.48, n 318, coins 243) |
| not-green ticks, fired: one-spacing counterfactual | +0.0165 ± 0.0035 (median +0.0000, positive 0.46, n 1,001, coins 351) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0342 ± 0.0146 (median -0.0084, positive 0.44, n 211, coins 172) |
| ALL ticks (rule: always defer): one-spacing | +0.0184 ± 0.0035 (median +0.0000, positive 0.46, n 1,530, coins 485) |

## confirm

| what | return of deferring |
|---|---|
| held: what his real deferral returned (actual sale vs scheduled tick) | +0.0182 ± 0.0068 (median -0.0015, positive 0.43, n 627, coins 409) |
| held & price>=1.10x prev chunk: real deferral | +0.0093 ± 0.0149 (median -0.0258, positive 0.38, n 207, coins 167) |
| held & price<1.10x: real deferral | +0.0226 ± 0.0073 (median +0.0000, positive 0.46, n 420, coins 319) |
| held: one-spacing deferral (like for like) | +0.0283 ± 0.0072 (median +0.0000, positive 0.49, n 627, coins 409) |
| fired: one-spacing deferral he did NOT take (counterfactual) | +0.0185 ± 0.0051 (median +0.0000, positive 0.44, n 950, coins 397) |
| green (price>=1.10x) ticks, held: one-spacing | +0.0373 ± 0.0137 (median +0.0060, positive 0.54, n 207, coins 167) |
| green ticks, fired: one-spacing counterfactual | +0.1173 ± 0.0299 (median +0.0465, positive 0.61, n 93, coins 83) |
| not-green ticks, held: one-spacing | +0.0239 ± 0.0083 (median +0.0000, positive 0.47, n 420, coins 319) |
| not-green ticks, fired: one-spacing counterfactual | +0.0078 ± 0.0043 (median +0.0000, positive 0.42, n 857, coins 372) |
| ALL green ticks (rule: always defer when green): one-spacing | +0.0621 ± 0.0132 (median +0.0111, positive 0.56, n 300, coins 217) |
| ALL ticks (rule: always defer): one-spacing | +0.0224 ± 0.0043 (median +0.0000, positive 0.46, n 1,577, coins 542) |
