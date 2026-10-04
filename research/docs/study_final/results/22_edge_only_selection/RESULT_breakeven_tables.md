# 22 — addendum H: the least position size that does not lose to fixed fees

Arithmetic (DECLARATION.md, H). Fixed costs: 0.0044 SOL per round trip that lands, 0.0018 SOL per copy that lands and reverts (the trial's measured figures at today's bids). The edge is the study's, per SOL, with pump's 1.25% a side inside and the study's own tips taken back out; it is extended below 1 SOL on the line through the 1 and 2 SOL figures (our own price impact shrinks with size). Wallet groups: hot leads, coin age 1–300, second half, thirds and the score from the first half (run 4). SE (clustered by coin) is given for the 1 SOL edge.

## 1. If every send filled at position 1 ("landed as we should")

| group | fills | edge per SOL at 1 SOL (study tips inside) | edge before any fixed cost, at small size | **break-even size, SOL** | net per SOL at 0.05 / 0.10 / 0.15 / 0.25 / 0.5 / 1 SOL | size that reaches the bar (+0.081 net) |
|---|---|---|---|---|---|---|
| every hot wallet (all triggers, both halves) | 23,541 | +0.1077 ± 0.0023 | +0.1149 | **0.038** | +0.027 / +0.070 / +0.085 / +0.096 / +0.104 / +0.105 | 0.13 |
| most contested third | 1,279 | +0.1965 ± 0.0086 | +0.2066 | **0.021** | +0.118 / +0.162 / +0.176 / +0.187 / +0.194 / +0.194 | 0.04 |
| middle third | 1,331 | +0.1445 ± 0.0059 | +0.1531 | **0.029** | +0.065 / +0.108 / +0.123 / +0.134 / +0.141 / +0.142 | 0.06 |
| least contested third | 1,026 | +0.0912 ± 0.0056 | +0.0979 | **0.045** | +0.010 / +0.053 / +0.068 / +0.079 / +0.087 / +0.089 | 0.28 |
| top third of leads by the arrival score | 1,029 | +0.1770 ± 0.0077 | +0.1868 | **0.024** | +0.098 / +0.142 / +0.156 / +0.167 / +0.174 / +0.175 | 0.04 |
| leads with a score above zero (what the gate keeps) | 2,441 | +0.1606 ± 0.0052 | +0.1697 | **0.026** | +0.081 / +0.125 / +0.139 / +0.150 / +0.157 / +0.158 | 0.05 |
| creators, class good, hold 5 slots (lane C, both halves) | 9,006 | +0.0691 ± 0.0027 | +0.0757 | **0.058** | -0.012 / +0.031 / +0.046 / +0.057 / +0.065 / +0.067 | none |
| exploratory: hot wallet buys in the creation slot, flip | 14,059 | +0.0610 ± 0.0022 | +0.0664 | **0.066** | -0.022 / +0.022 / +0.037 / +0.048 / +0.056 / +0.059 | none |
| exploratory: hot wallet buys in the creation slot, hold 5 | 14,059 | +0.0900 ± 0.0036 | +0.0970 | **0.045** | +0.009 / +0.053 / +0.067 / +0.078 / +0.086 / +0.088 | 0.30 |

## 2. With the misses: a copy that finds a stranger ahead reverts and still pays

A send fills only when no stranger is ahead at our arrival (X transactions behind the lead: 113 = the bar's, 175 = the trial's). Each fill carries its own round trip and the reverted copies sent for it.

| group | X | fill share | fixed cost carried by one fill, SOL | the fills' edge before fixed cost | **break-even size, SOL** | net per SOL filled at 0.05 / 0.10 / 0.15 / 0.25 / 0.5 / 1 SOL | SOL per 100 sends at 0.05 | size that reaches the bar |
|---|---|---|---|---|---|---|---|---|
| top third of leads by the arrival score | 113 | 0.36 | 0.0075 | +0.0941 | **0.080** | -0.057 / +0.018 / +0.043 / +0.063 / +0.077 / +0.082 | -0.104 | 0.78 |
| leads with a score above zero (what the gate keeps) | 113 | 0.30 | 0.0086 | +0.0824 | **0.105** | -0.089 / -0.004 / +0.025 / +0.047 / +0.063 / +0.070 | -0.135 | none |
| every eligible hot lead | 113 | 0.28 | 0.0091 | +0.0685 | **0.133** | -0.113 / -0.023 / +0.008 / +0.031 / +0.049 / +0.056 | -0.157 | none |
| most contested third | 113 | 0.21 | 0.0112 | +0.1094 | **0.103** | -0.115 / -0.003 / +0.034 / +0.064 / +0.085 / +0.094 | -0.120 | 0.42 |
| middle third | 113 | 0.25 | 0.0099 | +0.0808 | **0.123** | -0.117 / -0.018 / +0.014 / +0.040 / +0.059 / +0.067 | -0.145 | none |
| least contested third | 113 | 0.40 | 0.0071 | +0.0321 | **0.223** | -0.109 / -0.039 / -0.015 / +0.003 / +0.017 / +0.023 | -0.220 | none |
| exploratory: hot wallet buys in the creation slot, hold 5 | 113 | 0.68 | 0.0052 | +0.0736 | **0.072** | -0.031 / +0.021 / +0.038 / +0.052 / +0.061 / +0.064 | -0.107 | none |
| top third of leads by the arrival score | 175 | 0.31 | 0.0084 | +0.0822 | **0.103** | -0.087 / -0.003 / +0.025 / +0.047 / +0.063 / +0.070 | -0.134 | none |
| leads with a score above zero (what the gate keeps) | 175 | 0.25 | 0.0098 | +0.0718 | **0.137** | -0.124 / -0.026 / +0.006 / +0.032 / +0.050 / +0.059 | -0.155 | none |
| every eligible hot lead | 175 | 0.23 | 0.0104 | +0.0590 | **0.177** | -0.148 / -0.045 / -0.010 / +0.017 / +0.037 / +0.046 | -0.172 | none |
| most contested third | 175 | 0.16 | 0.0137 | +0.1071 | **0.129** | -0.168 / -0.031 / +0.015 / +0.051 / +0.077 / +0.089 | -0.136 | 0.59 |
| middle third | 175 | 0.20 | 0.0116 | +0.0748 | **0.156** | -0.157 / -0.041 / -0.003 / +0.028 / +0.050 / +0.060 | -0.157 | none |
| least contested third | 175 | 0.36 | 0.0076 | +0.0208 | **0.377** | -0.131 / -0.055 / -0.030 / -0.010 / +0.005 / +0.011 | -0.236 | none |
| exploratory: hot wallet buys in the creation slot, hold 5 | 175 | 0.59 | 0.0057 | +0.0690 | **0.082** | -0.044 / +0.012 / +0.031 / +0.045 / +0.056 / +0.060 | -0.131 | none |

## 3. The same at other fill shares (for when the box has measured ours)

Fills valued as the top third's fills at arrival 113; only the fill share changes.

| fill share | fixed cost carried by one fill | break-even size, SOL | net per SOL filled at 0.05 / 0.10 / 0.25 / 0.5 / 1 SOL |
|---|---|---|---|
| 1.00 | 0.0044 | 0.047 | +0.006 / +0.050 / +0.075 / +0.083 / +0.085 |
| 0.75 | 0.0050 | 0.053 | -0.006 / +0.044 / +0.073 / +0.082 / +0.085 |
| 0.50 | 0.0062 | 0.066 | -0.030 / +0.032 / +0.068 / +0.080 / +0.084 |
| 0.36 | 0.0076 | 0.081 | -0.058 / +0.018 / +0.063 / +0.077 / +0.082 |
| 0.24 | 0.0101 | 0.108 | -0.108 / -0.007 / +0.053 / +0.072 / +0.080 |
| 0.13 | 0.0164 | 0.176 | -0.235 / -0.071 / +0.027 / +0.059 / +0.073 |
| 0.10 | 0.0206 | 0.221 | -0.318 / -0.112 / +0.011 / +0.051 / +0.069 |
| 0.07 | 0.0283 | 0.305 | -0.472 / -0.189 / -0.020 / +0.035 / +0.061 |
