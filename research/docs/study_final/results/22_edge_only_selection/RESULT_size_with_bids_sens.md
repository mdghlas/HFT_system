# 22 — addendum J, SENSITIVITY (after the fact): misses bounded by the design

Declared in DECLARATION.md (J) before running. Hot lane-W triggers the bot acts on, SECOND half, groups from the first half (run 4). A send fills when no stranger is ahead at our arrival X. A fill earns S × (the row's flip + the study's tips, extended to size S on the line through 1 and 2 SOL) minus the buy bid, 0.0015 of sale costs and base fees; the buy bid is the target's median landed bid for the slot's rival band, capped at half the win's value (0.5 × S × the lead third's edge) and never below today's 0.0029. A send that does not fill costs 0.0018; under STRESS it costs max(0.0018, half the capped bid) (an expensive priority copy landing late). SE clustered by coin.

| leads | X | size SOL | fill share | EV per send (misses 0.0018) | EV per send (DESIGN: miss ≤ 0.0046) | net per SOL filled (design) | mean bid on a fill | SD of one send (design) | 5th percentile after 50 / 100 sends (design) |
|---|---|---|---|---|---|---|---|---|---|
| leads the scorer keeps (score > 0) | 113 | 0.5 | 0.30 | +0.0056 ± 0.0010 | +0.0037 ± 0.0010 | +0.024 | 0.0160 | 0.0464 | -0.357 / -0.398 |
| leads the scorer keeps (score > 0) | 113 | 0.75 | 0.30 | +0.0112 ± 0.0015 | +0.0092 ± 0.0015 | +0.041 | 0.0169 | 0.0700 | -0.355 / -0.232 |
| leads the scorer keeps (score > 0) | 113 | 1.0 | 0.30 | +0.0168 ± 0.0020 | +0.0148 ± 0.0020 | +0.049 | 0.0172 | 0.0936 | -0.349 / -0.061 |
| leads the scorer keeps (score > 0) | 113 | 1.5 | 0.30 | +0.0276 ± 0.0030 | +0.0257 ± 0.0030 | +0.057 | 0.0172 | 0.1398 | -0.343 / +0.267 |
| leads the scorer keeps (score > 0) | 175 | 0.5 | 0.25 | +0.0035 ± 0.0009 | +0.0014 ± 0.0009 | +0.011 | 0.0142 | 0.0419 | -0.416 / -0.547 |
| leads the scorer keeps (score > 0) | 175 | 0.75 | 0.25 | +0.0075 ± 0.0014 | +0.0054 ± 0.0014 | +0.029 | 0.0149 | 0.0631 | -0.461 / -0.493 |
| leads the scorer keeps (score > 0) | 175 | 1.0 | 0.25 | +0.0116 ± 0.0018 | +0.0095 ± 0.0018 | +0.038 | 0.0151 | 0.0842 | -0.504 / -0.435 |
| leads the scorer keeps (score > 0) | 175 | 1.5 | 0.25 | +0.0194 ± 0.0027 | +0.0173 ± 0.0027 | +0.046 | 0.0151 | 0.1254 | -0.593 / -0.331 |
| top third by the arrival score | 113 | 0.5 | 0.36 | +0.0094 ± 0.0018 | +0.0076 ± 0.0018 | +0.042 | 0.0156 | 0.0551 | -0.260 / -0.143 |
| top third by the arrival score | 113 | 0.75 | 0.36 | +0.0170 ± 0.0027 | +0.0153 ± 0.0027 | +0.056 | 0.0168 | 0.0830 | -0.202 / +0.161 |
| top third by the arrival score | 113 | 1.0 | 0.36 | +0.0248 ± 0.0036 | +0.0230 ± 0.0036 | +0.063 | 0.0171 | 0.1108 | -0.139 / +0.477 |
| top third by the arrival score | 113 | 1.5 | 0.36 | +0.0398 ± 0.0053 | +0.0381 ± 0.0053 | +0.070 | 0.0171 | 0.1654 | -0.021 / +1.085 |
| top third by the arrival score | 175 | 0.5 | 0.31 | +0.0064 ± 0.0016 | +0.0045 ± 0.0016 | +0.029 | 0.0138 | 0.0507 | -0.365 / -0.384 |
| top third by the arrival score | 175 | 0.75 | 0.31 | +0.0121 ± 0.0024 | +0.0102 ± 0.0024 | +0.044 | 0.0147 | 0.0762 | -0.379 / -0.238 |
| top third by the arrival score | 175 | 1.0 | 0.31 | +0.0178 ± 0.0032 | +0.0159 ± 0.0032 | +0.051 | 0.0149 | 0.1017 | -0.389 / -0.086 |
| top third by the arrival score | 175 | 1.5 | 0.31 | +0.0288 ± 0.0048 | +0.0269 ± 0.0048 | +0.058 | 0.0149 | 0.1515 | -0.417 / +0.198 |
| every eligible hot lead | 113 | 0.5 | 0.28 | +0.0033 ± 0.0007 | +0.0012 ± 0.0008 | +0.009 | 0.0156 | 0.0413 | -0.418 / -0.555 |
| every eligible hot lead | 113 | 0.75 | 0.28 | +0.0075 ± 0.0011 | +0.0055 ± 0.0011 | +0.026 | 0.0164 | 0.0623 | -0.451 / -0.477 |
| every eligible hot lead | 113 | 1.0 | 0.28 | +0.0118 ± 0.0015 | +0.0098 ± 0.0015 | +0.035 | 0.0166 | 0.0833 | -0.480 / -0.393 |
| every eligible hot lead | 113 | 1.5 | 0.28 | +0.0201 ± 0.0023 | +0.0181 ± 0.0023 | +0.043 | 0.0166 | 0.1244 | -0.544 / -0.240 |
| every eligible hot lead | 175 | 0.5 | 0.23 | +0.0018 ± 0.0007 | -0.0004 ± 0.0007 | -0.003 | 0.0138 | 0.0374 | -0.454 / -0.654 |
| every eligible hot lead | 175 | 0.75 | 0.23 | +0.0048 ± 0.0010 | +0.0027 ± 0.0011 | +0.015 | 0.0145 | 0.0563 | -0.522 / -0.660 |
| every eligible hot lead | 175 | 1.0 | 0.23 | +0.0079 ± 0.0014 | +0.0057 ± 0.0014 | +0.025 | 0.0146 | 0.0751 | -0.587 / -0.663 |
| every eligible hot lead | 175 | 1.5 | 0.23 | +0.0138 ± 0.0021 | +0.0116 ± 0.0021 | +0.033 | 0.0146 | 0.1120 | -0.720 / -0.678 |

## The declared rule

| size SOL | (a) kept leads > 0 by 2 SE at both arrivals, DESIGN case | (b) cap reaches 0.039 SOL on the most-contested third (cap there) |
|---|---|---|
| 0.5 | no | yes (0.0485) |
| 0.75 | yes | yes (0.0728) |
| 1.0 | yes | yes (0.0970) |
| 1.5 | yes | yes (0.1455) |

**The rule picks: 0.75 SOL a position.**
