# H2 — does holding one more slot on the skip signal beat the fixed hold?

Confirmatory, as pre-registered (sections 2.1–2.2). 1 SOL at fill position 1, our own fill priced on the curve, 1.25% fee each side, study tips. Effect = P&L per SOL of the deferred exit minus the fixed hold, on the same rows. Split at slot 447073190.

## primary: lane C x class good (hold_6)

| slice | rows | clusters | base mean/SOL | fired (all-wallet / net_lam / price alone) | all-wallet arm: diff ± SE (discordant) | net_lam arm: diff ± SE (discordant) | family-wise p (all / net) |
|---|---|---|---|---|---|---|---|
| derive (s < median) | 4469 | 985 | +0.0529 | 880 / 1108 / 165 | -0.0010 ± 0.0007 (589) | -0.0009 ± 0.0008 (763) | 0.961 / 0.926 |
| confirm (s > median) | 4537 | 990 | +0.0807 | 815 / 982 / 231 | +0.0011 ± 0.0009 (543) | +0.0020 ± 0.0010 (685) | 0.152 / 0.032 |
| whole window | 9006 | 1678 | +0.0669 | 1695 / 2090 / 396 | +0.0000 ± 0.0006 (1132) | +0.0005 ± 0.0007 (1448) | 0.538 / 0.23 |
| clean period | 4131 | 931 | +0.0487 | 817 / 1027 / 140 | -0.0013 ± 0.0007 (547) | -0.0013 ± 0.0008 (708) | 0.987 / 0.974 |
| pre-v1 | 5081 | 1108 | +0.0514 | 997 / 1258 / 188 | -0.0009 ± 0.0006 (665) | -0.0006 ± 0.0007 (868) | 0.944 / 0.814 |

**Verdict (confirm half):**

- arm_all_wallet: derive -0.0010; confirm +0.0011 ± 0.0009; p = 0.152; discordant 543; **adopt = False**
- arm_net_lam: derive -0.0009; confirm +0.0020 ± 0.0010; p = 0.032; discordant 685; **adopt = False**

## secondary: lane C x class unknown (hold_6)

| slice | rows | clusters | base mean/SOL | fired (all-wallet / net_lam / price alone) | all-wallet arm: diff ± SE (discordant) | net_lam arm: diff ± SE (discordant) | family-wise p (all / net) |
|---|---|---|---|---|---|---|---|
| derive (s < median) | 8385 | 8340 | +0.0268 | 1267 / 1417 / 177 | +0.0017 ± 0.0004 (734) | +0.0018 ± 0.0004 (854) | 0.0 / 0.0 |
| confirm (s > median) | 6858 | 6801 | +0.0355 | 932 / 1021 / 154 | +0.0014 ± 0.0004 (518) | +0.0015 ± 0.0004 (581) | 0.001 / 0.001 |
| whole window | 15243 | 15140 | +0.0307 | 2199 / 2438 / 331 | +0.0016 ± 0.0003 (1252) | +0.0017 ± 0.0003 (1435) | 0.0 / 0.0 |
| clean period | 7578 | 7536 | +0.0262 | 1138 / 1252 / 157 | +0.0019 ± 0.0004 (650) | +0.0020 ± 0.0004 (738) | 0.0 / 0.0 |
| pre-v1 | 9709 | 9654 | +0.0258 | 1436 / 1601 / 205 | +0.0018 ± 0.0004 (838) | +0.0019 ± 0.0004 (967) | 0.0 / 0.0 |

**Verdict (confirm half):**

- arm_all_wallet: derive +0.0017; confirm +0.0014 ± 0.0004; p = 0.001; discordant 518; **adopt = True**
- arm_net_lam: derive +0.0018; confirm +0.0015 ± 0.0004; p = 0.001; discordant 581; **adopt = True**

## secondary: lane W x hot x active x >= 2 SOL (hold_7)

| slice | rows | clusters | base mean/SOL | fired (all-wallet / net_lam / price alone) | all-wallet arm: diff ± SE (discordant) | net_lam arm: diff ± SE (discordant) | family-wise p (all / net) |
|---|---|---|---|---|---|---|---|
| derive (s < median) | 1078 | 581 | +0.0949 | 390 / 415 / 49 | +0.0013 ± 0.0017 (316) | +0.0021 ± 0.0018 (336) | 0.282 / 0.167 |
| confirm (s > median) | 1725 | 787 | +0.1325 | 567 / 606 / 85 | +0.0026 ± 0.0017 (444) | +0.0027 ± 0.0017 (474) | 0.087 / 0.081 |
| whole window | 2803 | 1368 | +0.1181 | 957 / 1021 / 134 | +0.0021 ± 0.0012 (760) | +0.0025 ± 0.0013 (810) | 0.049 / 0.034 |
| clean period | 938 | 522 | +0.0978 | 336 / 356 / 41 | +0.0025 ± 0.0018 (271) | +0.0034 ± 0.0020 (287) | 0.133 / 0.073 |
| pre-v1 | 1263 | 677 | +0.0987 | 449 / 479 / 53 | +0.0017 ± 0.0015 (364) | +0.0022 ± 0.0016 (389) | 0.196 / 0.122 |

**Verdict (confirm half):**

- arm_all_wallet: derive +0.0013; confirm +0.0026 ± 0.0017; p = 0.087; discordant 444; **adopt = False**
- arm_net_lam: derive +0.0021; confirm +0.0027 ± 0.0017; p = 0.081; discordant 474; **adopt = False**

