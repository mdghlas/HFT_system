# H1 — does positive buying, or a rally, predict the next four slots?

Confirmatory, exactly as pre-registered (section 2). Rows in scope: pump.fun SOL curves, holder-reward coins out, five-day window; split at slot 447073190. Forward return = log price four slots ahead over the price now, at every slot 1–16 after the trigger. Figures are the mean forward log-return when the condition held minus when it did not, with the SE clustered on the creator (lane C) or the coin (lane W). Rows here were read from 525,642 vector rows.

**Caveat logged before this run (section 8.1, 2026-09-14):** both conditions select slots right after an up-move or net buying, so the forward return is measured from a locally elevated price. A negative reading is what plain post-impact reversion produces; the design has no reversion control, so the sign says whether the rule's premise holds on these rows, not that the rule is backwards.

## primary: lane C x class good

| slice | arm | rows | clusters | slots when true / false | share true | diff (mean fwd log-ret) | ± SE | t | k-stratified | discordant rows |
|---|---|---|---|---|---|---|---|---|---|---|
| derive (s < median) | H1a_flow | 4469 | 985 | 62,881 / 8,623 | 0.88 | -0.0129 | 0.0019 | -6.8 | -0.0139 (16 k) | 1017 |
| derive (s < median) | H1b_price | 4469 | 985 | 2,742 / 68,762 | 0.04 | -0.0092 | 0.0052 | -1.8 | -0.0097 (16 k) | 1713 |
| confirm (s > median) | H1a_flow | 4537 | 990 | 65,210 / 7,382 | 0.90 | -0.0141 | 0.0028 | -5.1 | -0.0159 (16 k) | 910 |
| confirm (s > median) | H1b_price | 4537 | 990 | 3,378 / 69,214 | 0.05 | +0.0034 | 0.0032 | +1.1 | +0.0014 (16 k) | 1924 |
| whole window | H1a_flow | 9006 | 1678 | 128,091 / 16,005 | 0.89 | -0.0133 | 0.0017 | -7.9 | -0.0147 (16 k) | 1927 |
| whole window | H1b_price | 9006 | 1678 | 6,120 / 137,976 | 0.04 | -0.0021 | 0.0031 | -0.7 | -0.0034 (16 k) | 3637 |
| clean period (< 09-14 16:00) | H1a_flow | 4131 | 931 | 58,013 / 8,083 | 0.88 | -0.0132 | 0.0020 | -6.6 | -0.0137 (16 k) | 942 |
| clean period (< 09-14 16:00) | H1b_price | 4131 | 931 | 2,441 / 63,655 | 0.04 | -0.0117 | 0.0048 | -2.5 | -0.0116 (16 k) | 1571 |
| pre-v1 (< 09-15 06:00) | H1a_flow | 5081 | 1108 | 71,460 / 9,836 | 0.88 | -0.0131 | 0.0018 | -7.3 | -0.0144 (16 k) | 1157 |
| pre-v1 (< 09-15 06:00) | H1b_price | 5081 | 1108 | 3,042 / 78,254 | 0.04 | -0.0083 | 0.0048 | -1.8 | -0.0092 (16 k) | 1912 |
| confirm, complete_20 rows excluded | H1a_flow | 4528 | 985 | 65,066 / 7,382 | 0.90 | -0.0143 | 0.0028 | -5.1 | -0.0161 (16 k) | 910 |
| confirm, complete_20 rows excluded | H1b_price | 4528 | 985 | 3,365 / 69,083 | 0.05 | +0.0025 | 0.0032 | +0.8 | +0.0007 (16 k) | 1920 |

**Verdict (section 6 bar, confirm half):**

- H1a_flow: derive positive = False; confirm diff -0.0141 ± 0.0028; family-wise sign-flip p = 0.722; discordant rows 910; **adopt = False**
- H1b_price: derive positive = False; confirm diff +0.0034 ± 0.0032; family-wise sign-flip p = 0.722; discordant rows 1924; **adopt = False**

## secondary: lane C x class unknown

| slice | arm | rows | clusters | slots when true / false | share true | diff (mean fwd log-ret) | ± SE | t | k-stratified | discordant rows |
|---|---|---|---|---|---|---|---|---|---|---|
| derive (s < median) | H1a_flow | 8385 | 8340 | 115,024 / 19,136 | 0.86 | -0.0097 | 0.0009 | -11.2 | -0.0079 (16 k) | 3203 |
| derive (s < median) | H1b_price | 8385 | 8340 | 2,352 / 131,808 | 0.02 | +0.0039 | 0.0044 | +0.9 | +0.0069 (16 k) | 1557 |
| confirm (s > median) | H1a_flow | 6858 | 6801 | 89,485 / 20,243 | 0.82 | -0.0072 | 0.0008 | -8.5 | -0.0061 (16 k) | 2425 |
| confirm (s > median) | H1b_price | 6858 | 6801 | 2,260 / 107,468 | 0.02 | +0.0112 | 0.0050 | +2.2 | +0.0108 (16 k) | 1475 |
| whole window | H1a_flow | 15243 | 15140 | 204,509 / 39,379 | 0.84 | -0.0084 | 0.0006 | -14.1 | -0.0070 (16 k) | 5628 |
| whole window | H1b_price | 15243 | 15140 | 4,612 / 239,276 | 0.02 | +0.0075 | 0.0033 | +2.2 | +0.0085 (16 k) | 3032 |
| clean period (< 09-14 16:00) | H1a_flow | 7578 | 7536 | 103,559 / 17,689 | 0.85 | -0.0092 | 0.0009 | -10.5 | -0.0072 (16 k) | 2933 |
| clean period (< 09-14 16:00) | H1b_price | 7578 | 7536 | 2,042 / 119,206 | 0.02 | +0.0035 | 0.0046 | +0.8 | +0.0060 (16 k) | 1371 |
| pre-v1 (< 09-15 06:00) | H1a_flow | 9709 | 9654 | 130,449 / 24,895 | 0.84 | -0.0083 | 0.0008 | -11.0 | -0.0068 (16 k) | 3650 |
| pre-v1 (< 09-15 06:00) | H1b_price | 9709 | 9654 | 2,749 / 152,595 | 0.02 | +0.0070 | 0.0041 | +1.7 | +0.0096 (16 k) | 1833 |
| confirm, complete_20 rows excluded | H1a_flow | 6529 | 6472 | 84,223 / 20,241 | 0.81 | -0.0073 | 0.0009 | -8.5 | -0.0062 (16 k) | 2423 |
| confirm, complete_20 rows excluded | H1b_price | 6529 | 6472 | 2,218 / 102,246 | 0.02 | +0.0098 | 0.0049 | +2.0 | +0.0094 (16 k) | 1444 |

**Verdict (section 6 bar, confirm half):**

- H1a_flow: derive positive = False; confirm diff -0.0072 ± 0.0008; family-wise sign-flip p = 0.705; discordant rows 2425; **adopt = False**
- H1b_price: derive positive = True; confirm diff +0.0112 ± 0.0050; family-wise sign-flip p = 0.705; discordant rows 1475; **adopt = False**

## secondary: lane W x hot x active x >= 2 SOL

| slice | arm | rows | clusters | slots when true / false | share true | diff (mean fwd log-ret) | ± SE | t | k-stratified | discordant rows |
|---|---|---|---|---|---|---|---|---|---|---|
| derive (s < median) | H1a_flow | 1078 | 581 | 12,582 / 4,666 | 0.73 | +0.0041 | 0.0058 | +0.7 | +0.0035 (16 k) | 467 |
| derive (s < median) | H1b_price | 1078 | 581 | 835 / 16,413 | 0.05 | +0.0171 | 0.0112 | +1.5 | +0.0146 (16 k) | 482 |
| confirm (s > median) | H1a_flow | 1725 | 787 | 20,625 / 6,975 | 0.75 | +0.0084 | 0.0049 | +1.7 | +0.0084 (16 k) | 684 |
| confirm (s > median) | H1b_price | 1725 | 787 | 1,418 / 26,182 | 0.05 | +0.0027 | 0.0073 | +0.4 | +0.0019 (16 k) | 853 |
| whole window | H1a_flow | 2803 | 1368 | 33,207 / 11,641 | 0.74 | +0.0067 | 0.0037 | +1.8 | +0.0065 (16 k) | 1151 |
| whole window | H1b_price | 2803 | 1368 | 2,253 / 42,595 | 0.05 | +0.0081 | 0.0062 | +1.3 | +0.0071 (16 k) | 1335 |
| clean period (< 09-14 16:00) | H1a_flow | 938 | 522 | 11,158 / 3,850 | 0.74 | +0.0023 | 0.0063 | +0.4 | +0.0017 (16 k) | 400 |
| clean period (< 09-14 16:00) | H1b_price | 938 | 522 | 672 / 14,336 | 0.04 | +0.0129 | 0.0128 | +1.0 | +0.0084 (16 k) | 408 |
| pre-v1 (< 09-15 06:00) | H1a_flow | 1263 | 677 | 14,839 / 5,369 | 0.73 | +0.0063 | 0.0052 | +1.2 | +0.0059 (16 k) | 530 |
| pre-v1 (< 09-15 06:00) | H1b_price | 1263 | 677 | 951 / 19,257 | 0.05 | +0.0160 | 0.0100 | +1.6 | +0.0143 (16 k) | 554 |
| confirm, complete_20 rows excluded | H1a_flow | 1701 | 781 | 20,249 / 6,967 | 0.74 | +0.0073 | 0.0048 | +1.5 | +0.0075 (16 k) | 682 |
| confirm, complete_20 rows excluded | H1b_price | 1701 | 781 | 1,372 / 25,844 | 0.05 | +0.0002 | 0.0074 | +0.0 | +0.0001 (16 k) | 832 |

**Verdict (section 6 bar, confirm half):**

- H1a_flow: derive positive = True; confirm diff +0.0084 ± 0.0049; family-wise sign-flip p = 0.771; discordant rows 684; **adopt = False**
- H1b_price: derive positive = True; confirm diff +0.0027 ± 0.0073; family-wise sign-flip p = 0.771; discordant rows 853; **adopt = False**

