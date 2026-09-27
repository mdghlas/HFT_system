# 21b — the target's own triggers: how contested, and did he beat the crowd

Source: decision 55's per-row output (`bot/out/analysis/target_fill_position_rows.json`). "others" = buys of the coin behind the lead inside the lead's slot, excluding him. "he first" = zero buyers between the lead and him.

## all 728 placed copy-lane fills (n = 728)

| others in the slot | n | share of his fills | he was first | he at k ≤ 1 | his txi gap p50 | buyers he beat p50 |
|---|---|---|---|---|---|---|
| 0 | 137 | 0.19 | 1.00 | 1.00 | 64 | 0 |
| 1 | 148 | 0.20 | 0.82 | 0.82 | 97 | 1 |
| 2-3 | 192 | 0.26 | 0.79 | 0.81 | 49 | 2 |
| 4-7 | 187 | 0.26 | 0.85 | 0.86 | 72 | 5 |
| 8+ | 64 | 0.09 | 0.83 | 0.86 | 44 | 9 |

contested (≥ 1 other): 0.81 of fills, he first 0.82; contested (≥ 2 others): 0.61, he first 0.82; txi gap p10/p50/p90 [3, 64, 363]; buyers he beat in total: 2150

## unambiguous: exactly one tracked trigger ahead of him in the slot (n = 355)

| others in the slot | n | share of his fills | he was first | he at k ≤ 1 | his txi gap p50 | buyers he beat p50 |
|---|---|---|---|---|---|---|
| 0 | 72 | 0.20 | 1.00 | 1.00 | 64 | 0 |
| 1 | 82 | 0.23 | 0.88 | 0.88 | 104 | 1 |
| 2-3 | 98 | 0.28 | 0.81 | 0.82 | 65 | 2 |
| 4-7 | 68 | 0.19 | 0.75 | 0.76 | 88 | 5 |
| 8+ | 35 | 0.10 | 0.83 | 0.86 | 38 | 10 |

contested (≥ 1 other): 0.80 of fills, he first 0.82; contested (≥ 2 others): 0.57, he first 0.79; txi gap p10/p50/p90 [5, 75, 364]; buyers he beat in total: 1001

## trigger row flagged hot (n = 562)

| others in the slot | n | share of his fills | he was first | he at k ≤ 1 | his txi gap p50 | buyers he beat p50 |
|---|---|---|---|---|---|---|
| 0 | 98 | 0.17 | 1.00 | 1.00 | 75 | 0 |
| 1 | 108 | 0.19 | 0.82 | 0.83 | 107 | 1 |
| 2-3 | 153 | 0.27 | 0.79 | 0.82 | 59 | 2 |
| 4-7 | 150 | 0.27 | 0.86 | 0.87 | 77 | 5 |
| 8+ | 53 | 0.09 | 0.85 | 0.87 | 49 | 10 |

contested (≥ 1 other): 0.83 of fills, he first 0.83; contested (≥ 2 others): 0.63, he first 0.83; txi gap p10/p50/p90 [5, 73, 364]; buyers he beat in total: 1754

## trigger row not hot (n = 166)

| others in the slot | n | share of his fills | he was first | he at k ≤ 1 | his txi gap p50 | buyers he beat p50 |
|---|---|---|---|---|---|---|
| 0 | 39 | 0.23 | 1.00 | 1.00 | 49 | 0 |
| 1 | 40 | 0.24 | 0.80 | 0.80 | 87 | 1 |
| 2-3 | 39 | 0.23 | 0.79 | 0.79 | 14 | 2 |
| 4-7 | 37 | 0.22 | 0.81 | 0.84 | 25 | 5 |
| 8+ | 11 | 0.07 | 0.73 | 0.82 | 13 | 9 |

contested (≥ 1 other): 0.77 of fills, he first 0.80; contested (≥ 2 others): 0.52, he first 0.79; txi gap p10/p50/p90 [2, 29, 354]; buyers he beat in total: 396

## in-scope rows (pump curve, SOL) (n = 319)

| others in the slot | n | share of his fills | he was first | he at k ≤ 1 | his txi gap p50 | buyers he beat p50 |
|---|---|---|---|---|---|---|
| 0 | 35 | 0.11 | 1.00 | 1.00 | 55 | 0 |
| 1 | 63 | 0.20 | 0.83 | 0.84 | 94 | 1 |
| 2-3 | 73 | 0.23 | 0.81 | 0.84 | 36 | 2 |
| 4-7 | 106 | 0.33 | 0.86 | 0.87 | 71 | 5 |
| 8+ | 42 | 0.13 | 0.86 | 0.90 | 38 | 9 |

contested (≥ 1 other): 0.89 of fills, he first 0.84; contested (≥ 2 others): 0.69, he first 0.84; txi gap p10/p50/p90 [2, 54, 346]; buyers he beat in total: 1170

## Against the trial (docs/TRIAL_REPORT_2026-09-22.md §3)

- our 60 unguarded fills: 10% directly behind the lead, the rest behind 2–7 buyers of the coin; block-index gap p50 175.
- his 728 placed fills above: first on 82% of contested slots; block-index gap p50 64.

