# 22 — edge-only selection: results (run 3: coin age 1–300 slots, curve ≤ 60 SOL — the population the bot acts on)

Declared in `DECLARATION.md` before this ran. Lane W, 1 SOL, SE = CR1 by coin; first half = derive, second half = confirm; a refused send costs 0.0018, a fill pays 0.0023 beyond the study's tips. Thirds by the lead's FIRST-half share of triggers with ≥ 2 strangers behind it in its slot.

# Population: hot lane-W rows

Leads eligible 143 (47 a third; contention bounds 0.70 / 0.88); rows used: first half 2,979, second half 3,636.

## A. Position 1 behind an uncontested lead

### A1. Second half, flip, position-1 guard, by the lead's third

| third | X | fill share | EV per send | net per SOL filled | share of all position-1 fills |
|---|---|---|---|---|---|
| low | 0 | 1.00 | +0.0924 ± 0.0059 | +0.0924 | 0.29 |
| mid | 0 | 1.00 | +0.1400 ± 0.0059 | +0.1400 | 0.36 |
| high | 0 | 1.00 | +0.1942 ± 0.0086 | +0.1942 | 0.35 |
| low | 35 | 0.50 | +0.0212 ± 0.0034 | +0.0421 | 0.36 |
| mid | 35 | 0.40 | +0.0350 ± 0.0034 | +0.0883 | 0.36 |
| high | 35 | 0.33 | +0.0394 ± 0.0037 | +0.1206 | 0.29 |
| low | 64 | 0.44 | +0.0149 ± 0.0031 | +0.0335 | 0.38 |
| mid | 64 | 0.33 | +0.0238 ± 0.0030 | +0.0730 | 0.35 |
| high | 64 | 0.26 | +0.0249 ± 0.0031 | +0.0972 | 0.27 |
| low | 113 | 0.40 | +0.0096 ± 0.0026 | +0.0243 | 0.41 |
| mid | 113 | 0.25 | +0.0164 ± 0.0027 | +0.0653 | 0.33 |
| high | 113 | 0.21 | +0.0196 ± 0.0029 | +0.0937 | 0.27 |
| low | 175 | 0.36 | +0.0046 ± 0.0025 | +0.0130 | 0.44 |
| mid | 175 | 0.20 | +0.0117 ± 0.0023 | +0.0574 | 0.32 |
| high | 175 | 0.16 | +0.0144 ± 0.0028 | +0.0888 | 0.25 |

### A2. Position-1 edge by the number of strangers in the trigger's own slot (no arrival, no guard cost)

| half | strangers in the slot | flip | hold5 | hold10 | n |
|---|---|---|---|---|---|
| first | 0 | +0.0521 ± 0.0082 | +0.0666 ± 0.0121 | +0.0413 ± 0.0137 | 360 |
| first | 1 | +0.0549 ± 0.0074 | +0.0567 ± 0.0119 | +0.0362 ± 0.0133 | 368 |
| first | 2-3 | +0.1087 ± 0.0062 | +0.1033 ± 0.0085 | +0.0991 ± 0.0109 | 760 |
| first | 4+ | +0.2114 ± 0.0072 | +0.2067 ± 0.0106 | +0.1996 ± 0.0123 | 1,491 |
| second | 0 | +0.0292 ± 0.0080 | +0.0306 ± 0.0112 | +0.0397 ± 0.0155 | 425 |
| second | 1 | +0.0537 ± 0.0085 | +0.0551 ± 0.0113 | +0.0584 ± 0.0145 | 446 |
| second | 2-3 | +0.1107 ± 0.0052 | +0.1057 ± 0.0077 | +0.1053 ± 0.0105 | 1,015 |
| second | 4+ | +0.2220 ± 0.0067 | +0.2072 ± 0.0106 | +0.2243 ± 0.0169 | 1,750 |

## B. Exits by third

### B1. Raw position-1 mean per SOL (no arrival, no guard cost)

| third | arm | first half (derive) | second half (confirm) |
|---|---|---|---|
| low | flip | +0.0910 ± 0.0061 (n 957) | +0.0947 ± 0.0059 (n 1,042) |
| low | hold5 | +0.0912 ± 0.0085 (n 957) | +0.0974 ± 0.0082 (n 1,042) |
| low | hold10 | +0.0811 ± 0.0099 (n 957) | +0.0920 ± 0.0116 (n 1,042) |
| low | trail | +0.0738 ± 0.0091 (n 957) | +0.0960 ± 0.0096 (n 1,042) |
| low | ladder | +0.0752 ± 0.0077 (n 957) | +0.0900 ± 0.0073 (n 1,042) |
| low | flow | +0.0958 ± 0.0064 (n 957) | +0.1044 ± 0.0067 (n 1,042) |
| low | flowx | +0.0843 ± 0.0056 (n 957) | +0.0948 ± 0.0057 (n 1,042) |
| low | harvest_a50 | +0.0801 ± 0.0053 (n 957) | +0.0860 ± 0.0051 (n 1,042) |
| mid | flip | +0.1467 ± 0.0062 (n 1,061) | +0.1423 ± 0.0059 (n 1,315) |
| mid | hold5 | +0.1496 ± 0.0094 (n 1,061) | +0.1420 ± 0.0076 (n 1,315) |
| mid | hold10 | +0.1360 ± 0.0113 (n 1,061) | +0.1442 ± 0.0109 (n 1,315) |
| mid | trail | +0.1386 ± 0.0104 (n 1,061) | +0.1366 ± 0.0099 (n 1,315) |
| mid | ladder | +0.1350 ± 0.0080 (n 1,061) | +0.1382 ± 0.0075 (n 1,315) |
| mid | flow | +0.1445 ± 0.0074 (n 1,061) | +0.1363 ± 0.0068 (n 1,315) |
| mid | flowx | +0.1390 ± 0.0060 (n 1,061) | +0.1357 ± 0.0057 (n 1,315) |
| mid | harvest_a50 | +0.1320 ± 0.0052 (n 1,061) | +0.1351 ± 0.0054 (n 1,315) |
| high | flip | +0.2019 ± 0.0089 (n 961) | +0.1965 ± 0.0086 (n 1,279) |
| high | hold5 | +0.1932 ± 0.0119 (n 961) | +0.1714 ± 0.0142 (n 1,279) |
| high | hold10 | +0.1865 ± 0.0130 (n 961) | +0.2008 ± 0.0214 (n 1,279) |
| high | trail | +0.1774 ± 0.0125 (n 961) | +0.1906 ± 0.0197 (n 1,279) |
| high | ladder | +0.1854 ± 0.0097 (n 961) | +0.1869 ± 0.0137 (n 1,279) |
| high | flow | +0.2026 ± 0.0101 (n 961) | +0.1885 ± 0.0113 (n 1,279) |
| high | flowx | +0.1955 ± 0.0089 (n 961) | +0.1846 ± 0.0093 (n 1,279) |
| high | harvest_a50 | +0.1875 ± 0.0084 (n 961) | +0.1775 ± 0.0081 (n 1,279) |

Arm chosen on the FIRST half per third: low: `flow`, mid: `hold5`, high: `flow`.

### B2. Second half with the position-1 guard and costs, by arrival

| third | arm | X | fill share | EV per send | net per SOL filled | above 0 by 2 SE? |
|---|---|---|---|---|---|---|
| low | flip | 0 | 1.00 | +0.0924 ± 0.0059 | +0.0924 | yes |
| low | flip | 35 | 0.50 | +0.0212 ± 0.0034 | +0.0421 | yes |
| low | flip | 64 | 0.44 | +0.0149 ± 0.0031 | +0.0335 | yes |
| low | flip | 113 | 0.40 | +0.0096 ± 0.0026 | +0.0243 | yes |
| low | flip | 175 | 0.36 | +0.0046 ± 0.0025 | +0.0130 | no |
| low | flow (chosen) | 0 | 1.00 | +0.1021 ± 0.0067 | +0.1021 | yes |
| low | flow (chosen) | 35 | 0.50 | +0.0267 ± 0.0039 | +0.0531 | yes |
| low | flow (chosen) | 64 | 0.44 | +0.0195 ± 0.0036 | +0.0440 | yes |
| low | flow (chosen) | 113 | 0.40 | +0.0135 ± 0.0031 | +0.0340 | yes |
| low | flow (chosen) | 175 | 0.36 | +0.0076 ± 0.0028 | +0.0213 | yes |
| low | hold5 | 0 | 1.00 | +0.0951 ± 0.0082 | +0.0951 | yes |
| low | hold5 | 35 | 0.50 | +0.0250 ± 0.0046 | +0.0497 | yes |
| low | hold5 | 64 | 0.44 | +0.0192 ± 0.0042 | +0.0433 | yes |
| low | hold5 | 113 | 0.40 | +0.0131 ± 0.0037 | +0.0330 | yes |
| low | hold5 | 175 | 0.36 | +0.0065 ± 0.0034 | +0.0183 | no |
| low | hold10 | 0 | 1.00 | +0.0897 ± 0.0116 | +0.0897 | yes |
| low | hold10 | 35 | 0.50 | +0.0230 ± 0.0063 | +0.0458 | yes |
| low | hold10 | 64 | 0.44 | +0.0162 ± 0.0056 | +0.0366 | yes |
| low | hold10 | 113 | 0.40 | +0.0094 ± 0.0050 | +0.0236 | no |
| low | hold10 | 175 | 0.36 | +0.0030 ± 0.0046 | +0.0084 | no |
| mid | flip | 0 | 1.00 | +0.1400 ± 0.0059 | +0.1400 | yes |
| mid | flip | 35 | 0.40 | +0.0350 ± 0.0034 | +0.0883 | yes |
| mid | flip | 64 | 0.33 | +0.0238 ± 0.0030 | +0.0730 | yes |
| mid | flip | 113 | 0.25 | +0.0164 ± 0.0027 | +0.0653 | yes |
| mid | flip | 175 | 0.20 | +0.0117 ± 0.0023 | +0.0574 | yes |
| mid | hold5 (chosen) | 0 | 1.00 | +0.1397 ± 0.0076 | +0.1397 | yes |
| mid | hold5 (chosen) | 35 | 0.40 | +0.0382 ± 0.0042 | +0.0964 | yes |
| mid | hold5 (chosen) | 64 | 0.33 | +0.0256 ± 0.0037 | +0.0787 | yes |
| mid | hold5 (chosen) | 113 | 0.25 | +0.0191 ± 0.0033 | +0.0762 | yes |
| mid | hold5 (chosen) | 175 | 0.20 | +0.0128 ± 0.0028 | +0.0633 | yes |
| mid | hold10 | 0 | 1.00 | +0.1419 ± 0.0109 | +0.1419 | yes |
| mid | hold10 | 35 | 0.40 | +0.0374 ± 0.0057 | +0.0945 | yes |
| mid | hold10 | 64 | 0.33 | +0.0259 ± 0.0050 | +0.0796 | yes |
| mid | hold10 | 113 | 0.25 | +0.0200 ± 0.0046 | +0.0797 | yes |
| mid | hold10 | 175 | 0.20 | +0.0144 ± 0.0041 | +0.0709 | yes |
| high | flip | 0 | 1.00 | +0.1942 ± 0.0086 | +0.1942 | yes |
| high | flip | 35 | 0.33 | +0.0394 ± 0.0037 | +0.1206 | yes |
| high | flip | 64 | 0.26 | +0.0249 ± 0.0031 | +0.0972 | yes |
| high | flip | 113 | 0.21 | +0.0196 ± 0.0029 | +0.0937 | yes |
| high | flip | 175 | 0.16 | +0.0144 ± 0.0028 | +0.0888 | yes |
| high | flow (chosen) | 0 | 1.00 | +0.1862 ± 0.0113 | +0.1862 | yes |
| high | flow (chosen) | 35 | 0.33 | +0.0358 ± 0.0047 | +0.1097 | yes |
| high | flow (chosen) | 64 | 0.26 | +0.0216 ± 0.0038 | +0.0842 | yes |
| high | flow (chosen) | 113 | 0.21 | +0.0174 ± 0.0033 | +0.0828 | yes |
| high | flow (chosen) | 175 | 0.16 | +0.0137 ± 0.0030 | +0.0847 | yes |
| high | hold5 | 0 | 1.00 | +0.1691 ± 0.0142 | +0.1691 | yes |
| high | hold5 | 35 | 0.33 | +0.0331 ± 0.0055 | +0.1012 | yes |
| high | hold5 | 64 | 0.26 | +0.0187 ± 0.0046 | +0.0730 | yes |
| high | hold5 | 113 | 0.21 | +0.0127 ± 0.0039 | +0.0607 | yes |
| high | hold5 | 175 | 0.16 | +0.0093 ± 0.0035 | +0.0577 | yes |
| high | hold10 | 0 | 1.00 | +0.1985 ± 0.0214 | +0.1985 | yes |
| high | hold10 | 35 | 0.33 | +0.0408 ± 0.0075 | +0.1249 | yes |
| high | hold10 | 64 | 0.26 | +0.0232 ± 0.0066 | +0.0904 | yes |
| high | hold10 | 113 | 0.21 | +0.0180 ± 0.0060 | +0.0858 | yes |
| high | hold10 | 175 | 0.16 | +0.0142 ± 0.0049 | +0.0876 | yes |

Second-half tie set, low third, raw position 1: leader `flow`, within 1 SE: `flow`.

Second-half tie set, mid third, raw position 1: leader `hold10`, within 1 SE: `flip`, `hold5`, `hold10`, `trail`, `ladder`, `flow`, `flowx`, `harvest_a50`.

Second-half tie set, high third, raw position 1: leader `hold10`, within 1 SE: `flip`, `hold10`, `trail`, `ladder`, `flow`, `flowx`.

## C. The lead's side wallets

### C1. How often a trigger carries side buys, and whether it persists

Triggers with at least one side buy: first half 20.7%, second half 19.2%. Per-lead share, first half against second: Spearman +0.5496 over 143 leads. Leads whose median side volume is above zero (side buys on most of their triggers): 6 of 143.

### C2. Position-1 flip edge (after the last side buy), with against without side buys

| half | third | with side buys | without | difference ± SE |
|---|---|---|---|---|
| first | low | +0.0609 ± 0.0114 (n 155) | +0.0969 ± 0.0068 (n 802) | -0.0360 ± 0.0132 |
| first | mid | +0.1052 ± 0.0109 (n 249) | +0.1594 ± 0.0067 (n 812) | -0.0541 ± 0.0128 |
| first | high | +0.1204 ± 0.0120 (n 213) | +0.2251 ± 0.0100 (n 748) | -0.1047 ± 0.0156 |
| second | low | +0.0527 ± 0.0111 (n 181) | +0.1036 ± 0.0064 (n 861) | -0.0508 ± 0.0128 |
| second | mid | +0.0865 ± 0.0122 (n 231) | +0.1542 ± 0.0064 (n 1,084) | -0.0678 ± 0.0138 |
| second | high | +0.1463 ± 0.0152 (n 285) | +0.2109 ± 0.0103 (n 994) | -0.0645 ± 0.0183 |

### C3. The guard on the second half: today's floor (TIGHT), the floor moved by the lead's own median side volume (SIDE), the study's ideal (P1)

| third | X | TIGHT fill / EV per send / net per SOL filled | SIDE fill / EV per send / net per SOL filled | P1 fill / EV per send / net per SOL filled | SIDE − TIGHT EV per send |
|---|---|---|---|---|---|
| low | 35 | 0.41 / +0.0194 ± 0.0031 / +0.0474 | 0.42 / +0.0191 ± 0.0031 / +0.0456 | 0.50 / +0.0212 ± 0.0034 / +0.0421 | -0.0003 ± 0.0043 (unpaired SE: an upper bound) |
| low | 64 | 0.36 / +0.0138 ± 0.0028 / +0.0380 | 0.37 / +0.0135 ± 0.0029 / +0.0362 | 0.44 / +0.0149 ± 0.0031 / +0.0335 | -0.0003 ± 0.0040 (unpaired SE: an upper bound) |
| low | 113 | 0.32 / +0.0091 ± 0.0024 / +0.0280 | 0.33 / +0.0087 ± 0.0024 / +0.0262 | 0.40 / +0.0096 ± 0.0026 / +0.0243 | -0.0003 ± 0.0034 (unpaired SE: an upper bound) |
| low | 175 | 0.29 / +0.0053 ± 0.0023 / +0.0184 | 0.30 / +0.0050 ± 0.0023 / +0.0168 | 0.36 / +0.0046 ± 0.0025 / +0.0130 | -0.0003 ± 0.0032 (unpaired SE: an upper bound) |
| mid | 35 | 0.31 / +0.0298 ± 0.0029 / +0.0955 | 0.32 / +0.0301 ± 0.0030 / +0.0947 | 0.40 / +0.0350 ± 0.0034 / +0.0883 | +0.0003 ± 0.0042 (unpaired SE: an upper bound) |
| mid | 64 | 0.25 / +0.0194 ± 0.0026 / +0.0762 | 0.26 / +0.0198 ± 0.0026 / +0.0757 | 0.33 / +0.0238 ± 0.0030 / +0.0730 | +0.0003 ± 0.0037 (unpaired SE: an upper bound) |
| mid | 113 | 0.20 / +0.0135 ± 0.0022 / +0.0676 | 0.20 / +0.0137 ± 0.0022 / +0.0671 | 0.25 / +0.0164 ± 0.0027 / +0.0653 | +0.0002 ± 0.0031 (unpaired SE: an upper bound) |
| mid | 175 | 0.17 / +0.0092 ± 0.0018 / +0.0552 | 0.17 / +0.0095 ± 0.0019 / +0.0550 | 0.20 / +0.0117 ± 0.0023 / +0.0574 | +0.0003 ± 0.0026 (unpaired SE: an upper bound) |
| high | 35 | 0.24 / +0.0312 ± 0.0034 / +0.1325 | 0.24 / +0.0310 ± 0.0034 / +0.1310 | 0.33 / +0.0394 ± 0.0037 / +0.1206 | -0.0001 ± 0.0048 (unpaired SE: an upper bound) |
| high | 64 | 0.18 / +0.0185 ± 0.0026 / +0.1027 | 0.18 / +0.0183 ± 0.0026 / +0.1005 | 0.26 / +0.0249 ± 0.0031 / +0.0972 | -0.0002 ± 0.0036 (unpaired SE: an upper bound) |
| high | 113 | 0.15 / +0.0145 ± 0.0023 / +0.0964 | 0.15 / +0.0144 ± 0.0024 / +0.0938 | 0.21 / +0.0196 ± 0.0029 / +0.0937 | -0.0002 ± 0.0033 (unpaired SE: an upper bound) |
| high | 175 | 0.12 / +0.0101 ± 0.0021 / +0.0861 | 0.12 / +0.0103 ± 0.0020 / +0.0860 | 0.16 / +0.0144 ± 0.0028 / +0.0888 | +0.0002 ± 0.0029 (unpaired SE: an upper bound) |
| all three | 35 | 0.31 / +0.0273 ± 0.0018 / +0.0873 | 0.32 / +0.0273 ± 0.0019 / +0.0857 | 0.40 / +0.0326 ± 0.0021 / +0.0810 | -0.0000 ± 0.0026 (unpaired SE: an upper bound) |
| all three | 64 | 0.26 / +0.0175 ± 0.0016 / +0.0673 | 0.27 / +0.0175 ± 0.0016 / +0.0658 | 0.33 / +0.0216 ± 0.0018 / +0.0646 | -0.0000 ± 0.0022 (unpaired SE: an upper bound) |
| all three | 113 | 0.22 / +0.0126 ± 0.0013 / +0.0578 | 0.22 / +0.0125 ± 0.0013 / +0.0561 | 0.28 / +0.0156 ± 0.0016 / +0.0561 | -0.0001 ± 0.0019 (unpaired SE: an upper bound) |
| all three | 175 | 0.18 / +0.0084 ± 0.0012 / +0.0456 | 0.19 / +0.0085 ± 0.0012 / +0.0446 | 0.23 / +0.0106 ± 0.0015 / +0.0457 | +0.0001 ± 0.0017 (unpaired SE: an upper bound) |

Fills SIDE admits and TIGHT refuses, second half (edge per SOL before the fill cost):

| third | X | behind side wallets only | with a stranger ahead |
|---|---|---|---|
| low | 113 | -0.0428 ± 0.0075 (n 8) | +0.0109 ± 0.0350 (n 2) |
| low | 175 | -0.0428 ± 0.0075 (n 8) | +0.0150 ± 0.0206 (n 3) |
| mid | 113 | +0.0444 ± 0.0487 (n 2) | +0.0414 ± 0.0370 (n 4) |
| mid | 175 | +0.0444 ± 0.0487 (n 2) | +0.0525 ± 0.0245 (n 6) |
| high | 113 | +0.0530 (n 1) | -0.1300 ± 0.1048 (n 2) |
| high | 175 | n/a (n 0) | +0.0811 ± 0.0702 (n 3) |
| all three | 113 | -0.0182 ± 0.0167 (n 11) | -0.0091 ± 0.0381 (n 8) |
| all three | 175 | -0.0253 ± 0.0160 (n 10) | +0.0503 ± 0.0210 (n 12) |

## D. The ranking

| score (first half) | Spearman with the lead's second-half EV per send (X = 113) | top third: fill share / EV per send, X = 113 | top third, X = 175 | top half, X = 113 | top half, X = 175 |
|---|---|---|---|---|---|
| edge | +0.2387 | 0.20 / +0.0232 ± 0.0028 | 0.16 / +0.0166 ± 0.0027 | 0.23 / +0.0214 ± 0.0024 | 0.18 / +0.0148 ± 0.0023 |
| contention | +0.2054 | 0.21 / +0.0168 ± 0.0029 | 0.16 / +0.0123 ± 0.0029 | 0.22 / +0.0200 ± 0.0024 | 0.17 / +0.0147 ± 0.0023 |
| edge_x_contention | +0.2513 | 0.20 / +0.0237 ± 0.0030 | 0.15 / +0.0171 ± 0.0028 | 0.22 / +0.0226 ± 0.0025 | 0.17 / +0.0160 ± 0.0023 |
| ev113 | +0.3548 | 0.36 / +0.0300 ± 0.0037 | 0.31 / +0.0215 ± 0.0033 | 0.34 / +0.0268 ± 0.0028 | 0.29 / +0.0185 ± 0.0025 |
| (every eligible lead) | — | 0.28 / +0.0156 ± 0.0016 | 0.23 / +0.0106 ± 0.0015 | — | — |

## E. Addendum (declared after the first run; see DECLARATION.md)

### E1. SIDE − TIGHT, paired per send (second half)

| third | X | SIDE − TIGHT EV per send ± paired SE | z |
|---|---|---|---|
| low | 35 | -0.0003 ± 0.0002 | -1.7 |
| low | 64 | -0.0003 ± 0.0002 | -1.7 |
| low | 113 | -0.0003 ± 0.0002 | -1.7 |
| low | 175 | -0.0003 ± 0.0002 | -1.6 |
| mid | 35 | +0.0003 ± 0.0002 | +2.0 |
| mid | 64 | +0.0003 ± 0.0002 | +2.0 |
| mid | 113 | +0.0002 ± 0.0001 | +1.4 |
| mid | 175 | +0.0003 ± 0.0002 | +1.9 |
| high | 35 | -0.0001 ± 0.0001 | -1.0 |
| high | 64 | -0.0002 ± 0.0001 | -1.2 |
| high | 113 | -0.0002 ± 0.0001 | -1.2 |
| high | 175 | +0.0002 ± 0.0002 | +0.9 |
| all three | 35 | -0.0000 ± 0.0001 | -0.2 |
| all three | 64 | -0.0000 ± 0.0001 | -0.2 |
| all three | 113 | -0.0001 ± 0.0001 | -0.9 |
| all three | 175 | +0.0001 ± 0.0001 | +0.9 |

### E2. The lead-level gate and the ranking under the assigned exits (hold5 on the low third, flip elsewhere), second half

| group of leads (by the first-half score) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |
|---|---|---|---|
| ev113x > 0 (kept by the gate) | 101 | 0.30 / +0.0237 ± 0.0024 / +0.0793 | 0.25 / +0.0162 ± 0.0022 / +0.0659 |
| ev113x ≤ 0 (refused by the gate) | 42 | 0.24 / +0.0047 ± 0.0019 / +0.0193 | 0.21 / +0.0027 ± 0.0019 / +0.0130 |
| top third by ev113x | 47 | 0.40 / +0.0275 ± 0.0042 / +0.0684 | 0.35 / +0.0187 ± 0.0037 / +0.0540 |
| top half by ev113x | 71 | 0.35 / +0.0266 ± 0.0031 / +0.0766 | 0.29 / +0.0180 ± 0.0027 / +0.0621 |
| top third by ev113 (flip score), valued under the assigned exits | 47 | 0.36 / +0.0294 ± 0.0040 / +0.0806 | 0.31 / +0.0203 ± 0.0036 / +0.0660 |
| every eligible lead | 143 | 0.28 / +0.0166 ± 0.0018 / +0.0596 | 0.23 / +0.0111 ± 0.0016 / +0.0480 |

### E5. The gate and the ranking with the FLIP for every lead (run 4), second half

| group of leads (by the first-half flip score ev113) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |
|---|---|---|---|
| ev113 > 0 (kept by the gate) | 103 | 0.30 / +0.0210 ± 0.0021 / +0.0700 | 0.25 / +0.0146 ± 0.0019 / +0.0585 |
| ev113 ≤ 0 (refused by the gate) | 40 | 0.23 / +0.0045 ± 0.0019 / +0.0193 | 0.19 / +0.0023 ± 0.0018 / +0.0120 |
| top third by ev113 | 47 | 0.36 / +0.0300 ± 0.0037 / +0.0822 | 0.31 / +0.0215 ± 0.0033 / +0.0698 |
| top half by ev113 | 71 | 0.34 / +0.0268 ± 0.0028 / +0.0782 | 0.29 / +0.0185 ± 0.0025 / +0.0649 |

### E3. hold5 − flip on the position-1 fills (paired), by third — exploratory outside the low third

| half | third | X = 113 | X = 175 |
|---|---|---|---|
| first | low | +0.0254 ± 0.0111 (n 458) | +0.0243 ± 0.0113 (n 402) |
| first | mid | +0.0042 ± 0.0097 (n 247) | +0.0081 ± 0.0108 (n 198) |
| first | high | -0.0216 ± 0.0148 (n 151) | -0.0143 ± 0.0174 (n 113) |
| second | low | +0.0087 ± 0.0074 (n 413) | +0.0053 ± 0.0075 (n 370) |
| second | mid | +0.0108 ± 0.0095 (n 330) | +0.0058 ± 0.0101 (n 267) |
| second | high | -0.0330 ± 0.0166 (n 268) | -0.0311 ± 0.0188 (n 207) |

### E4. Which thirds the top third of each ranking holds

| ranking | low | mid | high |
|---|---|---|---|
| edge | 5 | 16 | 26 |
| contention | 0 | 0 | 47 |
| ev113 | 22 | 13 | 12 |
| ev113x | 24 | 12 | 11 |

# Population: nonhot lane-W rows — EXPLORATORY (not the study's acting class)

Leads eligible 539 (179 a third; contention bounds 0.42 / 0.60); rows used: first half 21,084, second half 26,959.

## A. Position 1 behind an uncontested lead

### A1. Second half, flip, position-1 guard, by the lead's third

| third | X | fill share | EV per send | net per SOL filled | share of all position-1 fills |
|---|---|---|---|---|---|
| low | 0 | 1.00 | +0.0020 ± 0.0015 | +0.0020 | 0.47 |
| mid | 0 | 1.00 | +0.0159 ± 0.0017 | +0.0159 | 0.30 |
| high | 0 | 1.00 | +0.0329 ± 0.0019 | +0.0329 | 0.23 |
| low | 35 | 0.81 | -0.0066 ± 0.0010 | -0.0082 | 0.54 |
| mid | 35 | 0.65 | -0.0031 ± 0.0010 | -0.0047 | 0.27 |
| high | 35 | 0.58 | +0.0055 ± 0.0012 | +0.0095 | 0.19 |
| low | 64 | 0.76 | -0.0080 ± 0.0009 | -0.0105 | 0.55 |
| mid | 64 | 0.59 | -0.0043 ± 0.0010 | -0.0073 | 0.27 |
| high | 64 | 0.50 | +0.0028 ± 0.0011 | +0.0055 | 0.18 |
| low | 113 | 0.70 | -0.0096 ± 0.0007 | -0.0137 | 0.56 |
| mid | 113 | 0.53 | -0.0057 ± 0.0009 | -0.0107 | 0.27 |
| high | 113 | 0.42 | +0.0004 ± 0.0010 | +0.0010 | 0.16 |
| low | 175 | 0.65 | -0.0106 ± 0.0006 | -0.0164 | 0.58 |
| mid | 175 | 0.47 | -0.0067 ± 0.0008 | -0.0142 | 0.27 |
| high | 175 | 0.35 | -0.0017 ± 0.0008 | -0.0050 | 0.15 |

### A2. Position-1 edge by the number of strangers in the trigger's own slot (no arrival, no guard cost)

| half | strangers in the slot | flip | hold5 | hold10 | n |
|---|---|---|---|---|---|
| first | 0 | -0.0194 ± 0.0011 | -0.0261 ± 0.0023 | -0.0328 ± 0.0034 | 6,041 |
| first | 1 | +0.0016 ± 0.0013 | -0.0074 ± 0.0026 | -0.0118 ± 0.0040 | 4,756 |
| first | 2-3 | +0.0260 ± 0.0015 | +0.0169 ± 0.0031 | +0.0080 ± 0.0046 | 5,958 |
| first | 4+ | +0.0795 ± 0.0033 | +0.0716 ± 0.0049 | +0.0615 ± 0.0070 | 4,329 |
| second | 0 | -0.0219 ± 0.0008 | -0.0157 ± 0.0020 | -0.0191 ± 0.0030 | 9,013 |
| second | 1 | -0.0011 ± 0.0011 | +0.0041 ± 0.0025 | -0.0025 ± 0.0033 | 6,426 |
| second | 2-3 | +0.0275 ± 0.0015 | +0.0312 ± 0.0032 | +0.0248 ± 0.0043 | 6,774 |
| second | 4+ | +0.0924 ± 0.0045 | +0.0813 ± 0.0065 | +0.0726 ± 0.0075 | 4,746 |

## B. Exits by third

### B1. Raw position-1 mean per SOL (no arrival, no guard cost)

| third | arm | first half (derive) | second half (confirm) |
|---|---|---|---|
| low | flip | +0.0013 ± 0.0013 (n 8,198) | +0.0043 ± 0.0015 (n 12,716) |
| low | hold5 | -0.0074 ± 0.0025 (n 8,198) | +0.0095 ± 0.0025 (n 12,716) |
| low | hold10 | -0.0133 ± 0.0036 (n 8,198) | +0.0034 ± 0.0032 (n 12,716) |
| low | trail | -0.0184 ± 0.0029 (n 8,198) | -0.0010 ± 0.0030 (n 12,716) |
| low | ladder | -0.0104 ± 0.0023 (n 8,198) | +0.0014 ± 0.0023 (n 12,716) |
| low | flow | +0.0016 ± 0.0016 (n 8,198) | +0.0104 ± 0.0021 (n 12,716) |
| low | flowx | -0.0005 ± 0.0012 (n 8,198) | +0.0039 ± 0.0015 (n 12,716) |
| low | harvest_a50 | -0.0021 ± 0.0010 (n 8,198) | -0.0001 ± 0.0010 (n 12,716) |
| mid | flip | +0.0180 ± 0.0016 (n 6,649) | +0.0182 ± 0.0017 (n 7,998) |
| mid | hold5 | +0.0132 ± 0.0034 (n 6,649) | +0.0214 ± 0.0033 (n 7,998) |
| mid | hold10 | +0.0110 ± 0.0051 (n 6,649) | +0.0205 ± 0.0049 (n 7,998) |
| mid | trail | +0.0034 ± 0.0043 (n 6,649) | +0.0108 ± 0.0041 (n 7,998) |
| mid | ladder | +0.0081 ± 0.0027 (n 6,649) | +0.0150 ± 0.0033 (n 7,998) |
| mid | flow | +0.0191 ± 0.0022 (n 6,649) | +0.0205 ± 0.0024 (n 7,998) |
| mid | flowx | +0.0171 ± 0.0016 (n 6,649) | +0.0165 ± 0.0018 (n 7,998) |
| mid | harvest_a50 | +0.0150 ± 0.0014 (n 6,649) | +0.0130 ± 0.0016 (n 7,998) |
| high | flip | +0.0415 ± 0.0021 (n 6,237) | +0.0352 ± 0.0019 (n 6,245) |
| high | hold5 | +0.0305 ± 0.0036 (n 6,237) | +0.0303 ± 0.0035 (n 6,245) |
| high | hold10 | +0.0152 ± 0.0051 (n 6,237) | +0.0189 ± 0.0049 (n 6,245) |
| high | trail | +0.0176 ± 0.0044 (n 6,237) | +0.0126 ± 0.0038 (n 6,245) |
| high | ladder | +0.0270 ± 0.0033 (n 6,237) | +0.0223 ± 0.0029 (n 6,245) |
| high | flow | +0.0437 ± 0.0028 (n 6,237) | +0.0384 ± 0.0024 (n 6,245) |
| high | flowx | +0.0395 ± 0.0021 (n 6,237) | +0.0325 ± 0.0018 (n 6,245) |
| high | harvest_a50 | +0.0349 ± 0.0015 (n 6,237) | +0.0288 ± 0.0015 (n 6,245) |

Arm chosen on the FIRST half per third: low: `flow`, mid: `flow`, high: `flow`.

### B2. Second half with the position-1 guard and costs, by arrival

| third | arm | X | fill share | EV per send | net per SOL filled | above 0 by 2 SE? |
|---|---|---|---|---|---|---|
| low | flip | 0 | 1.00 | +0.0020 ± 0.0015 | +0.0020 | no |
| low | flip | 35 | 0.81 | -0.0066 ± 0.0010 | -0.0082 | no |
| low | flip | 64 | 0.76 | -0.0080 ± 0.0009 | -0.0105 | no |
| low | flip | 113 | 0.70 | -0.0096 ± 0.0007 | -0.0137 | no |
| low | flip | 175 | 0.65 | -0.0106 ± 0.0006 | -0.0164 | no |
| low | flow (chosen) | 0 | 1.00 | +0.0081 ± 0.0021 | +0.0081 | yes |
| low | flow (chosen) | 35 | 0.81 | -0.0024 ± 0.0014 | -0.0030 | no |
| low | flow (chosen) | 64 | 0.76 | -0.0040 ± 0.0014 | -0.0053 | no |
| low | flow (chosen) | 113 | 0.70 | -0.0058 ± 0.0011 | -0.0084 | no |
| low | flow (chosen) | 175 | 0.65 | -0.0071 ± 0.0010 | -0.0110 | no |
| low | hold5 | 0 | 1.00 | +0.0072 ± 0.0025 | +0.0072 | yes |
| low | hold5 | 35 | 0.81 | -0.0028 ± 0.0018 | -0.0034 | no |
| low | hold5 | 64 | 0.76 | -0.0043 ± 0.0017 | -0.0056 | no |
| low | hold5 | 113 | 0.70 | -0.0053 ± 0.0015 | -0.0076 | no |
| low | hold5 | 175 | 0.65 | -0.0066 ± 0.0014 | -0.0102 | no |
| low | hold10 | 0 | 1.00 | +0.0011 ± 0.0032 | +0.0011 | no |
| low | hold10 | 35 | 0.81 | -0.0071 ± 0.0025 | -0.0088 | no |
| low | hold10 | 64 | 0.76 | -0.0084 ± 0.0024 | -0.0111 | no |
| low | hold10 | 113 | 0.70 | -0.0090 ± 0.0021 | -0.0129 | no |
| low | hold10 | 175 | 0.65 | -0.0099 ± 0.0019 | -0.0153 | no |
| mid | flip | 0 | 1.00 | +0.0159 ± 0.0017 | +0.0159 | yes |
| mid | flip | 35 | 0.65 | -0.0031 ± 0.0010 | -0.0047 | no |
| mid | flip | 64 | 0.59 | -0.0043 ± 0.0010 | -0.0073 | no |
| mid | flip | 113 | 0.53 | -0.0057 ± 0.0009 | -0.0107 | no |
| mid | flip | 175 | 0.47 | -0.0067 ± 0.0008 | -0.0142 | no |
| mid | flow (chosen) | 0 | 1.00 | +0.0182 ± 0.0024 | +0.0182 | yes |
| mid | flow (chosen) | 35 | 0.65 | -0.0016 ± 0.0015 | -0.0024 | no |
| mid | flow (chosen) | 64 | 0.59 | -0.0028 ± 0.0015 | -0.0047 | no |
| mid | flow (chosen) | 113 | 0.53 | -0.0041 ± 0.0014 | -0.0077 | no |
| mid | flow (chosen) | 175 | 0.47 | -0.0053 ± 0.0013 | -0.0112 | no |
| mid | hold5 | 0 | 1.00 | +0.0191 ± 0.0033 | +0.0191 | yes |
| mid | hold5 | 35 | 0.65 | -0.0007 ± 0.0021 | -0.0010 | no |
| mid | hold5 | 64 | 0.59 | -0.0019 ± 0.0020 | -0.0031 | no |
| mid | hold5 | 113 | 0.53 | -0.0029 ± 0.0019 | -0.0054 | no |
| mid | hold5 | 175 | 0.47 | -0.0044 ± 0.0017 | -0.0093 | no |
| mid | hold10 | 0 | 1.00 | +0.0182 ± 0.0049 | +0.0182 | yes |
| mid | hold10 | 35 | 0.65 | -0.0005 ± 0.0030 | -0.0008 | no |
| mid | hold10 | 64 | 0.59 | -0.0021 ± 0.0028 | -0.0035 | no |
| mid | hold10 | 113 | 0.53 | -0.0029 ± 0.0027 | -0.0054 | no |
| mid | hold10 | 175 | 0.47 | -0.0052 ± 0.0024 | -0.0110 | no |
| high | flip | 0 | 1.00 | +0.0329 ± 0.0019 | +0.0329 | yes |
| high | flip | 35 | 0.58 | +0.0055 ± 0.0012 | +0.0095 | yes |
| high | flip | 64 | 0.50 | +0.0028 ± 0.0011 | +0.0055 | yes |
| high | flip | 113 | 0.42 | +0.0004 ± 0.0010 | +0.0010 | no |
| high | flip | 175 | 0.35 | -0.0017 ± 0.0008 | -0.0050 | no |
| high | flow (chosen) | 0 | 1.00 | +0.0361 ± 0.0024 | +0.0361 | yes |
| high | flow (chosen) | 35 | 0.58 | +0.0077 ± 0.0015 | +0.0134 | yes |
| high | flow (chosen) | 64 | 0.50 | +0.0049 ± 0.0014 | +0.0098 | yes |
| high | flow (chosen) | 113 | 0.42 | +0.0028 ± 0.0013 | +0.0067 | yes |
| high | flow (chosen) | 175 | 0.35 | +0.0001 ± 0.0011 | +0.0004 | no |
| high | hold5 | 0 | 1.00 | +0.0280 ± 0.0035 | +0.0280 | yes |
| high | hold5 | 35 | 0.58 | +0.0046 ± 0.0020 | +0.0080 | yes |
| high | hold5 | 64 | 0.50 | +0.0026 ± 0.0019 | +0.0052 | no |
| high | hold5 | 113 | 0.42 | +0.0007 ± 0.0017 | +0.0017 | no |
| high | hold5 | 175 | 0.35 | -0.0017 ± 0.0015 | -0.0049 | no |
| high | hold10 | 0 | 1.00 | +0.0166 ± 0.0049 | +0.0166 | yes |
| high | hold10 | 35 | 0.58 | -0.0038 ± 0.0028 | -0.0066 | no |
| high | hold10 | 64 | 0.50 | -0.0043 ± 0.0026 | -0.0086 | no |
| high | hold10 | 113 | 0.42 | -0.0049 ± 0.0023 | -0.0118 | no |
| high | hold10 | 175 | 0.35 | -0.0068 ± 0.0020 | -0.0196 | no |

Second-half tie set, low third, raw position 1: leader `flow`, within 1 SE: `hold5`, `flow`.

Second-half tie set, mid third, raw position 1: leader `hold5`, within 1 SE: `flip`, `hold5`, `hold10`, `flow`.

Second-half tie set, high third, raw position 1: leader `flow`, within 1 SE: `flow`.

## C. The lead's side wallets

### C1. How often a trigger carries side buys, and whether it persists

Triggers with at least one side buy: first half 8.4%, second half 7.3%. Per-lead share, first half against second: Spearman +0.4433 over 539 leads. Leads whose median side volume is above zero (side buys on most of their triggers): 1 of 539.

### C2. Position-1 flip edge (after the last side buy), with against without side buys

| half | third | with side buys | without | difference ± SE |
|---|---|---|---|---|
| first | low | +0.0071 ± 0.0060 (n 441) | +0.0009 ± 0.0013 (n 7,757) | +0.0062 ± 0.0061 |
| first | mid | +0.0065 ± 0.0043 (n 647) | +0.0193 ± 0.0016 (n 6,002) | -0.0128 ± 0.0046 |
| first | high | +0.0287 ± 0.0055 (n 681) | +0.0431 ± 0.0021 (n 5,556) | -0.0144 ± 0.0059 |
| second | low | +0.0083 ± 0.0047 (n 543) | +0.0041 ± 0.0015 (n 12,173) | +0.0041 ± 0.0049 |
| second | mid | +0.0082 ± 0.0045 (n 789) | +0.0193 ± 0.0017 (n 7,209) | -0.0111 ± 0.0049 |
| second | high | +0.0226 ± 0.0053 (n 646) | +0.0367 ± 0.0019 (n 5,599) | -0.0140 ± 0.0056 |

### C3. The guard on the second half: today's floor (TIGHT), the floor moved by the lead's own median side volume (SIDE), the study's ideal (P1)

| third | X | TIGHT fill / EV per send / net per SOL filled | SIDE fill / EV per send / net per SOL filled | P1 fill / EV per send / net per SOL filled | SIDE − TIGHT EV per send |
|---|---|---|---|---|---|
| low | 35 | 0.80 / -0.0068 ± 0.0010 / -0.0085 | 0.80 / -0.0068 ± 0.0010 / -0.0085 | 0.81 / -0.0066 ± 0.0010 / -0.0082 | -0.0000 ± 0.0013 (unpaired SE: an upper bound) |
| low | 64 | 0.76 / -0.0082 ± 0.0009 / -0.0107 | 0.76 / -0.0082 ± 0.0009 / -0.0107 | 0.76 / -0.0080 ± 0.0009 / -0.0105 | -0.0000 ± 0.0013 (unpaired SE: an upper bound) |
| low | 113 | 0.71 / -0.0098 ± 0.0007 / -0.0137 | 0.72 / -0.0098 ± 0.0007 / -0.0137 | 0.70 / -0.0096 ± 0.0007 / -0.0137 | -0.0000 ± 0.0010 (unpaired SE: an upper bound) |
| low | 175 | 0.67 / -0.0111 ± 0.0006 / -0.0165 | 0.67 / -0.0111 ± 0.0006 / -0.0165 | 0.65 / -0.0106 ± 0.0006 / -0.0164 | -0.0000 ± 0.0009 (unpaired SE: an upper bound) |
| mid | 35 | 0.61 / -0.0031 ± 0.0010 / -0.0051 | 0.61 / -0.0031 ± 0.0010 / -0.0051 | 0.65 / -0.0031 ± 0.0010 / -0.0047 | +0.0000 ± 0.0014 (unpaired SE: an upper bound) |
| mid | 64 | 0.57 / -0.0044 ± 0.0009 / -0.0078 | 0.57 / -0.0044 ± 0.0009 / -0.0078 | 0.59 / -0.0043 ± 0.0010 / -0.0073 | +0.0000 ± 0.0013 (unpaired SE: an upper bound) |
| mid | 113 | 0.52 / -0.0059 ± 0.0008 / -0.0113 | 0.52 / -0.0059 ± 0.0008 / -0.0113 | 0.53 / -0.0057 ± 0.0009 / -0.0107 | +0.0000 ± 0.0012 (unpaired SE: an upper bound) |
| mid | 175 | 0.47 / -0.0071 ± 0.0008 / -0.0150 | 0.47 / -0.0071 ± 0.0008 / -0.0150 | 0.47 / -0.0067 ± 0.0008 / -0.0142 | +0.0000 ± 0.0011 (unpaired SE: an upper bound) |
| high | 35 | 0.54 / +0.0051 ± 0.0011 / +0.0094 | 0.54 / +0.0051 ± 0.0011 / +0.0094 | 0.58 / +0.0055 ± 0.0012 / +0.0095 | +0.0000 ± 0.0015 (unpaired SE: an upper bound) |
| high | 64 | 0.48 / +0.0025 ± 0.0010 / +0.0053 | 0.48 / +0.0025 ± 0.0010 / +0.0053 | 0.50 / +0.0028 ± 0.0011 / +0.0055 | +0.0000 ± 0.0014 (unpaired SE: an upper bound) |
| high | 113 | 0.40 / +0.0006 ± 0.0009 / +0.0014 | 0.40 / +0.0006 ± 0.0009 / +0.0014 | 0.42 / +0.0004 ± 0.0010 / +0.0010 | +0.0000 ± 0.0013 (unpaired SE: an upper bound) |
| high | 175 | 0.35 / -0.0017 ± 0.0008 / -0.0048 | 0.35 / -0.0017 ± 0.0008 / -0.0048 | 0.35 / -0.0017 ± 0.0008 / -0.0050 | +0.0000 ± 0.0011 (unpaired SE: an upper bound) |
| all three | 35 | 0.68 / -0.0030 ± 0.0006 / -0.0043 | 0.68 / -0.0030 ± 0.0006 / -0.0043 | 0.71 / -0.0028 ± 0.0007 / -0.0039 | -0.0000 ± 0.0009 (unpaired SE: an upper bound) |
| all three | 64 | 0.64 / -0.0046 ± 0.0006 / -0.0072 | 0.64 / -0.0046 ± 0.0006 / -0.0072 | 0.65 / -0.0044 ± 0.0006 / -0.0068 | -0.0000 ± 0.0008 (unpaired SE: an upper bound) |
| all three | 113 | 0.58 / -0.0062 ± 0.0005 / -0.0107 | 0.59 / -0.0062 ± 0.0005 / -0.0107 | 0.58 / -0.0061 ± 0.0005 / -0.0105 | -0.0000 ± 0.0007 (unpaired SE: an upper bound) |
| all three | 175 | 0.54 / -0.0078 ± 0.0004 / -0.0144 | 0.54 / -0.0078 ± 0.0004 / -0.0144 | 0.53 / -0.0074 ± 0.0004 / -0.0140 | -0.0000 ± 0.0006 (unpaired SE: an upper bound) |

Fills SIDE admits and TIGHT refuses, second half (edge per SOL before the fill cost):

| third | X | behind side wallets only | with a stranger ahead |
|---|---|---|---|
| low | 113 | -0.0253 ± 0.0168 (n 20) | +0.0477 ± 0.0432 (n 5) |
| low | 175 | -0.0287 ± 0.0173 (n 19) | +0.0266 ± 0.0402 (n 6) |
| mid | 113 | n/a (n 0) | n/a (n 0) |
| mid | 175 | n/a (n 0) | n/a (n 0) |
| high | 113 | n/a (n 0) | n/a (n 0) |
| high | 175 | n/a (n 0) | n/a (n 0) |
| all three | 113 | -0.0253 ± 0.0168 (n 20) | +0.0477 ± 0.0432 (n 5) |
| all three | 175 | -0.0287 ± 0.0173 (n 19) | +0.0266 ± 0.0402 (n 6) |

## D. The ranking

| score (first half) | Spearman with the lead's second-half EV per send (X = 113) | top third: fill share / EV per send, X = 113 | top third, X = 175 | top half, X = 113 | top half, X = 175 |
|---|---|---|---|---|---|
| edge | +0.3608 | 0.42 / +0.0047 ± 0.0016 | 0.36 / +0.0014 ± 0.0013 | 0.44 / +0.0007 ± 0.0011 | 0.39 / -0.0019 ± 0.0009 |
| contention | +0.2475 | 0.42 / -0.0001 ± 0.0010 | 0.35 / -0.0022 ± 0.0008 | 0.45 / -0.0010 ± 0.0008 | 0.39 / -0.0026 ± 0.0007 |
| edge_x_contention | +0.3393 | 0.39 / +0.0039 ± 0.0015 | 0.34 / +0.0006 ± 0.0012 | 0.44 / +0.0010 ± 0.0011 | 0.38 / -0.0016 ± 0.0009 |
| ev113 | +0.3604 | 0.52 / +0.0012 ± 0.0011 | 0.46 / -0.0015 ± 0.0010 | 0.53 / -0.0008 ± 0.0008 | 0.47 / -0.0028 ± 0.0007 |
| (every eligible lead) | — | 0.58 / -0.0061 ± 0.0005 | 0.53 / -0.0074 ± 0.0004 | — | — |

## E. Addendum (declared after the first run; see DECLARATION.md)

### E1. SIDE − TIGHT, paired per send (second half)

| third | X | SIDE − TIGHT EV per send ± paired SE | z |
|---|---|---|---|
| low | 35 | -0.0000 ± 0.0000 | -0.6 |
| low | 64 | -0.0000 ± 0.0000 | -0.6 |
| low | 113 | -0.0000 ± 0.0000 | -0.7 |
| low | 175 | -0.0000 ± 0.0000 | -1.0 |
| mid | 35 | +0.0000 ± 0.0000 | n/a |
| mid | 64 | +0.0000 ± 0.0000 | n/a |
| mid | 113 | +0.0000 ± 0.0000 | n/a |
| mid | 175 | +0.0000 ± 0.0000 | n/a |
| high | 35 | +0.0000 ± 0.0000 | n/a |
| high | 64 | +0.0000 ± 0.0000 | n/a |
| high | 113 | +0.0000 ± 0.0000 | n/a |
| high | 175 | +0.0000 ± 0.0000 | n/a |
| all three | 35 | -0.0000 ± 0.0000 | -0.6 |
| all three | 64 | -0.0000 ± 0.0000 | -0.6 |
| all three | 113 | -0.0000 ± 0.0000 | -0.7 |
| all three | 175 | -0.0000 ± 0.0000 | -1.0 |

### E2. The lead-level gate and the ranking under the assigned exits (hold5 on the low third, flip elsewhere), second half

| group of leads (by the first-half score) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |
|---|---|---|---|
| ev113x > 0 (kept by the gate) | 190 | 0.54 / +0.0018 ± 0.0014 / +0.0033 | 0.47 / -0.0003 ± 0.0013 / -0.0006 |
| ev113x ≤ 0 (refused by the gate) | 349 | 0.60 / -0.0057 ± 0.0009 / -0.0095 | 0.54 / -0.0069 ± 0.0008 / -0.0128 |
| top third by ev113x | 179 | 0.54 / +0.0017 ± 0.0014 / +0.0031 | 0.48 / -0.0004 ± 0.0013 / -0.0009 |
| top half by ev113x | 269 | 0.54 / +0.0000 ± 0.0009 / +0.0000 | 0.47 / -0.0018 ± 0.0009 / -0.0039 |
| top third by ev113 (flip score), valued under the assigned exits | 179 | 0.52 / +0.0026 ± 0.0014 / +0.0050 | 0.46 / +0.0003 ± 0.0013 / +0.0006 |
| every eligible lead | 539 | 0.58 / -0.0041 ± 0.0008 / -0.0070 | 0.53 / -0.0055 ± 0.0007 / -0.0105 |

### E5. The gate and the ranking with the FLIP for every lead (run 4), second half

| group of leads (by the first-half flip score ev113) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |
|---|---|---|---|
| ev113 > 0 (kept by the gate) | 180 | 0.52 / +0.0012 ± 0.0011 / +0.0023 | 0.46 / -0.0015 ± 0.0010 / -0.0032 |
| ev113 ≤ 0 (refused by the gate) | 359 | 0.60 / -0.0079 ± 0.0005 / -0.0132 | 0.54 / -0.0088 ± 0.0005 / -0.0162 |
| top third by ev113 | 179 | 0.52 / +0.0012 ± 0.0011 / +0.0023 | 0.46 / -0.0015 ± 0.0010 / -0.0032 |
| top half by ev113 | 269 | 0.53 / -0.0008 ± 0.0008 / -0.0016 | 0.47 / -0.0028 ± 0.0007 / -0.0060 |

### E3. hold5 − flip on the position-1 fills (paired), by third — exploratory outside the low third

| half | third | X = 113 | X = 175 |
|---|---|---|---|
| first | low | -0.0067 ± 0.0022 (n 5,417) | -0.0062 ± 0.0022 (n 5,031) |
| first | mid | -0.0045 ± 0.0034 (n 3,169) | -0.0036 ± 0.0036 (n 2,806) |
| first | high | -0.0056 ± 0.0039 (n 2,134) | -0.0067 ± 0.0042 (n 1,802) |
| second | low | +0.0061 ± 0.0018 (n 8,887) | +0.0062 ± 0.0018 (n 8,217) |
| second | mid | +0.0053 ± 0.0031 (n 4,257) | +0.0049 ± 0.0032 (n 3,799) |
| second | high | +0.0007 ± 0.0037 (n 2,593) | +0.0001 ± 0.0038 (n 2,179) |

### E4. Which thirds the top third of each ranking holds

| ranking | low | mid | high |
|---|---|---|---|
| edge | 22 | 44 | 113 |
| contention | 0 | 5 | 174 |
| ev113 | 40 | 52 | 87 |
| ev113x | 48 | 49 | 82 |

