# 22 — addendum J2 (after the fact): the size check against the ladder as built

Declared in DECLARATION.md (J) before running. Hot lane-W triggers the bot acts on, SECOND half, groups from the first half (run 4). A send fills when no stranger is ahead at our arrival X. A fill earns S × (the row's flip + the study's tips, extended to size S on the line through 1 and 2 SOL) minus the buy bid, 0.0015 of sale costs and base fees; the buy bid is the target's median landed bid for the slot's rival band, capped at half the win's value (0.5 × S × the lead third's edge) and never below today's 0.0029. A send that does not fill costs 0.0018; under STRESS it costs max(0.0018, half the capped bid) (an expensive priority copy landing late). SE clustered by coin.

| leads | X | size SOL | fill share | EV per send (base) | EV per send (misses 0.0046) | net per SOL filled (misses 0.0046) | mean bid on a fill | fills where the cap binds | SOL per 100 sends (misses 0.0046) |
|---|---|---|---|---|---|---|---|---|---|
| leads the scorer keeps (score > 0) | 113 | 0.5 | 0.30 | +0.0065 ± 0.0010 | +0.0045 ± 0.0010 | +0.030 | 0.0131 | 0.00 | +0.45 |
| leads the scorer keeps (score > 0) | 113 | 0.75 | 0.30 | +0.0105 ± 0.0015 | +0.0085 ± 0.0015 | +0.038 | 0.0191 | 0.00 | +0.85 |
| leads the scorer keeps (score > 0) | 113 | 1.0 | 0.30 | +0.0144 ± 0.0020 | +0.0124 ± 0.0020 | +0.041 | 0.0251 | 0.00 | +1.24 |
| leads the scorer keeps (score > 0) | 175 | 0.5 | 0.25 | +0.0042 ± 0.0009 | +0.0021 ± 0.0009 | +0.017 | 0.0116 | 0.00 | +0.21 |
| leads the scorer keeps (score > 0) | 175 | 0.75 | 0.25 | +0.0071 ± 0.0014 | +0.0050 ± 0.0014 | +0.027 | 0.0166 | 0.00 | +0.50 |
| leads the scorer keeps (score > 0) | 175 | 1.0 | 0.25 | +0.0099 ± 0.0018 | +0.0078 ± 0.0018 | +0.031 | 0.0217 | 0.00 | +0.78 |
| top third by the arrival score | 113 | 0.5 | 0.36 | +0.0107 ± 0.0018 | +0.0089 ± 0.0018 | +0.049 | 0.0121 | 0.00 | +0.89 |
| top third by the arrival score | 113 | 0.75 | 0.36 | +0.0168 ± 0.0027 | +0.0150 ± 0.0027 | +0.055 | 0.0175 | 0.00 | +1.50 |
| top third by the arrival score | 113 | 1.0 | 0.36 | +0.0227 ± 0.0036 | +0.0209 ± 0.0036 | +0.057 | 0.0229 | 0.00 | +2.09 |
| top third by the arrival score | 175 | 0.5 | 0.31 | +0.0074 ± 0.0016 | +0.0054 ± 0.0016 | +0.035 | 0.0107 | 0.00 | +0.54 |
| top third by the arrival score | 175 | 0.75 | 0.31 | +0.0119 ± 0.0024 | +0.0100 ± 0.0024 | +0.043 | 0.0154 | 0.00 | +1.00 |
| top third by the arrival score | 175 | 1.0 | 0.31 | +0.0162 ± 0.0032 | +0.0143 ± 0.0032 | +0.046 | 0.0200 | 0.00 | +1.43 |
| every eligible hot lead | 113 | 0.5 | 0.28 | +0.0040 ± 0.0008 | +0.0020 ± 0.0008 | +0.014 | 0.0130 | 0.00 | +0.20 |
| every eligible hot lead | 113 | 0.75 | 0.28 | +0.0068 ± 0.0011 | +0.0048 ± 0.0012 | +0.023 | 0.0189 | 0.00 | +0.48 |
| every eligible hot lead | 113 | 1.0 | 0.28 | +0.0095 ± 0.0015 | +0.0075 ± 0.0015 | +0.027 | 0.0248 | 0.00 | +0.75 |
| every eligible hot lead | 175 | 0.5 | 0.23 | +0.0023 ± 0.0007 | +0.0002 ± 0.0007 | +0.001 | 0.0114 | 0.00 | +0.02 |
| every eligible hot lead | 175 | 0.75 | 0.23 | +0.0044 ± 0.0011 | +0.0022 ± 0.0011 | +0.013 | 0.0164 | 0.00 | +0.22 |
| every eligible hot lead | 175 | 1.0 | 0.23 | +0.0063 ± 0.0014 | +0.0042 ± 0.0014 | +0.018 | 0.0213 | 0.00 | +0.42 |

## The declared rule

| size SOL | (a) kept leads > 0 by 2 SE at both arrivals, misses 0.0046 | (b) cap reaches 0.039 SOL on the most-contested third (cap there) |
|---|---|---|
| 0.5 | yes | yes (0.0485) |
| 0.75 | yes | yes (0.0728) |
| 1.0 | yes | yes (0.0970) |

**The rule picks: 0.5 SOL a position.**
