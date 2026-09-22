# The target's exits — what he does, measured from the market around each position

Positions: 2812 total; in scope 1778 ({'all': 2812, 'in_scope': 1778, 'reentry': 47, 'quoted_entry': 501, 'not_covered': 248, 'unclosed': 31, 'not_pump_curve': 124, 'degraded_window': 83}). Split at entry slot 447304067: derive 889, confirm 889. Establishes what HE does; not that it pays for us (that is 10_his_rule_on_our_tails).

## Q1 — catalogue (all in-scope positions)

| type | n | share | chunks p50 | tick gap mode / p50 (n gaps) | hold p50 / p90 | fees+tips per position | size p50 | top sequences |
|---|---|---|---|---|---|---|---|---|
| D | 500 | 0.28 | 1.0 | None / None (0) | 6 / 6 | 0.0509 SOL | 1.8 | [([100], 500)] |
| L35 | 472 | 0.27 | 3.0 | 9 / 9.0 (1202) | 26 / 52 | 0.1678 SOL | 3.0 | [([35, 100], 123), ([35, 92, 100], 94), ([35, 46, 86, 100], 75)] |
| L40 | 412 | 0.23 | 2.0 | 6 / 8 (715) | 16 / 34 | 0.0907 SOL | 3.0 | [([40, 100], 228), ([40, 50, 100], 58), ([40, 33, 50, 100], 52)] |
| L30 | 250 | 0.14 | 6.0 | 8 / 8 (1195) | 54 / 68 | 0.0731 SOL | 3.0 | [([30, 24, 32, 47, 89, 100], 212), ([30, 43, 75, 100], 5), ([30, 24, 32, 47, 100], 3)] |
| other | 144 | 0.08 | 2.0 | 8 / 8.0 (368) | 24 / 68 | 0.0920 SOL | 3.0 | [([60, 100], 63), ([17, 20, 26, 35, 53, 100], 22), ([50, 100], 10)] |

## Q2 — is the exit type chosen at entry?

Overall most common type (derive): D; signals with ≥5 derive positions: 51. On the confirm half: always-D accuracy 0.250 ± 0.015; signal rule 0.335 ± 0.016; signal + size rule 0.330 ± 0.016 (n 889).

## Q3 — what triggers the single dump

| candidate | derive: dump rate when true / false (n) | confirm: rate true / false (n) | confirm diff ± SE | verdict |
|---|---|---|---|---|
| C1_lead_sells_last3 | 0.43 / 0.44 (170/459) | 0.47 / 0.39 (85/456) | +0.076 ± 0.059 | not established at this sample size |
| C2_creator_sells_last3 | 0.71 / 0.40 (65/564) | 0.66 / 0.39 (38/503) | +0.270 ± 0.080 | CONFIRMED |
| C3_price_le_090_entry | 0.48 / 0.43 (62/567) | 0.62 / 0.39 (37/504) | +0.231 ± 0.083 | CONFIRMED |
| C4_flow_negative_before | 0.29 / 0.46 (96/533) | 0.31 / 0.42 (62/479) | -0.113 ± 0.063 | not established at this sample size |

Events: {'derive': 629, 'confirm': 541, 'dump_share_derive': 0.43402225755166934}

## Q4 — what makes a ladder skip a tick

Tick spacing modes (derive): {'L40': 6, 'L35': 8, 'L30': 8}. Ticks: {'derive': 1532, 'confirm': 1579}, censored past slot 90: {'derive': 1, 'confirm': 0}, skip share: {'derive': 0.3087467362924282, 'confirm': 0.39708676377454083}.

| predicate | derive: skip rate true / false (n) | confirm: true / false (n) | confirm diff ± SE | verdict |
|---|---|---|---|---|
| P1_price_ge_110_prev_chunk | 0.73 / 0.24 (212/1320) | 0.69 / 0.33 (300/1279) | +0.362 ± 0.031 | CONFIRMED |
| P2_flow_slot_positive | 0.40 / 0.28 (415/1117) | 0.49 / 0.36 (441/1138) | +0.129 ± 0.028 | CONFIRMED |
| P3_P1_or_P2 | 0.47 / 0.22 (526/1006) | 0.54 / 0.31 (590/989) | +0.229 ± 0.027 | CONFIRMED |

## B.5 — the late-sell condition: when he holds past a scheduled tick, what was true at that moment?

| candidate | confirm: held rate when true / false (n) | diff ± SE | precision | recall | fires | verdict |
|---|---|---|---|---|---|---|
| P1_price_ge_110_prev_chunk | 0.69 / 0.33 (300/1279) | +0.362 ± 0.031 | 0.69 | 0.33 | 0.19 | CONFIRMED |
| P2_flow_slot_positive | 0.49 / 0.36 (441/1138) | +0.129 ± 0.028 | 0.49 | 0.34 | 0.28 | CONFIRMED |
| c_all_flow_positive | 0.49 / 0.36 (426/1153) | +0.131 ± 0.028 | 0.49 | 0.33 | 0.27 | CONFIRMED |
| c_large_buy_last3 | 0.58 / 0.32 (476/1103) | +0.256 ± 0.028 | 0.58 | 0.44 | 0.3 | CONFIRMED |
| c_volume_last3_above_median | 0.43 / 0.38 (665/914) | +0.052 ± 0.026 | 0.43 | 0.45 | 0.42 | not established at this sample size |
| c_lead_sold_last3 | 0.32 / 0.41 (147/1432) | -0.085 ± 0.046 | 0.32 | 0.07 | 0.09 | not established at this sample size |
| c_creator_sold_last3 | 0.56 / 0.39 (95/1484) | +0.171 ± 0.050 | 0.56 | 0.08 | 0.06 | CONFIRMED |
| c_time_since_entry_ge30 | 0.20 / 0.51 (581/998) | -0.307 ± 0.024 | 0.2 | 0.19 | 0.37 | CONFIRMED |
| P3_P1_or_P2 | 0.54 / 0.31 (590/989) | +0.229 ± 0.027 | 0.54 | 0.51 | 0.37 | CONFIRMED |

Held ticks with no candidate true (confirm): {'n': 147, 'of_held': 627}. Tie set on the confirm half: {'leader': 'P1_price_ge_110_prev_chunk', 'members': ['P1_price_ge_110_prev_chunk']}

## B.5 — dynamic chunking (descriptive)

**derive by px_band** (price ratio / flow since entry at the first sell):

| band | n | first-chunk share mean | dump share | chunks mean | hold p50 | gap to 2nd chunk p50 |
|---|---|---|---|---|---|---|
| 0.9-1.1 | 432 | 0.6 | 0.39 | 2.93 | 11.0 | 9 |
| <0.9 | 197 | 0.687 | 0.51 | 2.60 | 6 | 8 |
| 1.1-1.5 | 53 | 0.435 | 0.11 | 3.57 | 27 | 8 |
| >=1.5 | 6 | 0.287 | 0.00 | 4.17 | 48.0 | 8.0 |

**derive by flow_sign** (price ratio / flow since entry at the first sell):

| band | n | first-chunk share mean | dump share | chunks mean | hold p50 | gap to 2nd chunk p50 |
|---|---|---|---|---|---|---|
| pos | 141 | 0.462 | 0.16 | 3.52 | 25 | 9.0 |
| neg | 547 | 0.648 | 0.46 | 2.74 | 11 | 8 |

**confirm by px_band** (price ratio / flow since entry at the first sell):

| band | n | first-chunk share mean | dump share | chunks mean | hold p50 | gap to 2nd chunk p50 |
|---|---|---|---|---|---|---|
| 0.9-1.1 | 391 | 0.576 | 0.34 | 3.00 | 17 | 10.0 |
| <0.9 | 140 | 0.745 | 0.59 | 2.14 | 6.0 | 8.0 |
| 1.1-1.5 | 75 | 0.44 | 0.09 | 3.27 | 24 | 9.5 |
| >=1.5 | 11 | 0.414 | 0.00 | 3.18 | 34 | 10 |

**confirm by flow_sign** (price ratio / flow since entry at the first sell):

| band | n | first-chunk share mean | dump share | chunks mean | hold p50 | gap to 2nd chunk p50 |
|---|---|---|---|---|---|---|
| neg | 394 | 0.648 | 0.45 | 2.67 | 11.0 | 9.0 |
| pos | 217 | 0.493 | 0.18 | 3.18 | 24 | 10 |
| zero | 6 | 0.8 | 0.67 | 1.50 | 6.0 | 7.5 |

