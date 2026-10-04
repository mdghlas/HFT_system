# 22 — edge-only selection: results

Declared in `DECLARATION.md` before this ran. Lane W, 1 SOL, SE = CR1 by coin; first half = derive, second half = confirm; a refused send costs 0.0018, a fill pays 0.0023 beyond the study's tips. Thirds by the lead's FIRST-half share of triggers with ≥ 2 strangers behind it in its slot.

# Population: hot lane-W rows

Leads eligible 363 (121 a third; contention bounds 0.62 / 0.80); rows used: first half 9,059, second half 10,053.

## A. Position 1 behind an uncontested lead

### A1. Second half, flip, position-1 guard, by the lead's third

| third | X | fill share | EV per send | net per SOL filled | share of all position-1 fills |
|---|---|---|---|---|---|
| low | 0 | 1.00 | +0.0353 ± 0.0024 | +0.0353 | 0.32 |
| mid | 0 | 1.00 | +0.1151 ± 0.0038 | +0.1151 | 0.33 |
| high | 0 | 1.00 | +0.1635 ± 0.0050 | +0.1635 | 0.35 |
| low | 35 | 0.78 | +0.0085 ± 0.0018 | +0.0109 | 0.43 |
| mid | 35 | 0.53 | +0.0461 ± 0.0025 | +0.0868 | 0.30 |
| high | 35 | 0.45 | +0.0449 ± 0.0024 | +0.1002 | 0.27 |
| low | 64 | 0.72 | +0.0055 ± 0.0017 | +0.0077 | 0.45 |
| mid | 64 | 0.46 | +0.0358 ± 0.0023 | +0.0784 | 0.29 |
| high | 64 | 0.38 | +0.0337 ± 0.0022 | +0.0897 | 0.26 |
| low | 113 | 0.65 | +0.0031 ± 0.0015 | +0.0048 | 0.47 |
| mid | 113 | 0.38 | +0.0254 ± 0.0019 | +0.0666 | 0.28 |
| high | 113 | 0.30 | +0.0247 ± 0.0018 | +0.0810 | 0.24 |
| low | 175 | 0.59 | -0.0005 ± 0.0014 | -0.0008 | 0.50 |
| mid | 175 | 0.32 | +0.0189 ± 0.0018 | +0.0595 | 0.27 |
| high | 175 | 0.24 | +0.0178 ± 0.0017 | +0.0733 | 0.23 |

### A2. Position-1 edge by the number of strangers in the trigger's own slot (no arrival, no guard cost)

| half | strangers in the slot | flip | hold5 | hold10 | n |
|---|---|---|---|---|---|
| first | 0 | +0.0294 ± 0.0034 | +0.0561 ± 0.0062 | +0.0497 ± 0.0085 | 1,877 |
| first | 1 | +0.0400 ± 0.0040 | +0.0486 ± 0.0081 | +0.0362 ± 0.0093 | 1,261 |
| first | 2-3 | +0.0890 ± 0.0037 | +0.0959 ± 0.0057 | +0.0842 ± 0.0071 | 2,345 |
| first | 4+ | +0.1949 ± 0.0055 | +0.1880 ± 0.0074 | +0.1748 ± 0.0092 | 3,576 |
| second | 0 | +0.0143 ± 0.0030 | +0.0404 ± 0.0058 | +0.0424 ± 0.0079 | 2,055 |
| second | 1 | +0.0353 ± 0.0037 | +0.0513 ± 0.0069 | +0.0518 ± 0.0086 | 1,508 |
| second | 2-3 | +0.0901 ± 0.0030 | +0.0967 ± 0.0050 | +0.0965 ± 0.0068 | 2,690 |
| second | 4+ | +0.2017 ± 0.0049 | +0.1988 ± 0.0068 | +0.2070 ± 0.0098 | 3,800 |

## B. Exits by third

### B1. Raw position-1 mean per SOL (no arrival, no guard cost)

| third | arm | first half (derive) | second half (confirm) |
|---|---|---|---|
| low | flip | +0.0383 ± 0.0024 (n 3,546) | +0.0376 ± 0.0024 (n 3,246) |
| low | hold5 | +0.0610 ± 0.0052 (n 3,546) | +0.0606 ± 0.0053 (n 3,246) |
| low | hold10 | +0.0559 ± 0.0066 (n 3,546) | +0.0544 ± 0.0065 (n 3,246) |
| low | trail | +0.0515 ± 0.0064 (n 3,546) | +0.0544 ± 0.0061 (n 3,246) |
| low | ladder | +0.0516 ± 0.0050 (n 3,546) | +0.0526 ± 0.0048 (n 3,246) |
| low | flow | +0.0459 ± 0.0032 (n 3,546) | +0.0419 ± 0.0032 (n 3,246) |
| low | flowx | +0.0378 ± 0.0024 (n 3,546) | +0.0366 ± 0.0027 (n 3,246) |
| low | harvest_a50 | +0.0344 ± 0.0022 (n 3,546) | +0.0342 ± 0.0023 (n 3,246) |
| mid | flip | +0.1221 ± 0.0035 (n 2,926) | +0.1174 ± 0.0038 (n 3,283) |
| mid | hold5 | +0.1252 ± 0.0053 (n 2,926) | +0.1260 ± 0.0048 (n 3,283) |
| mid | hold10 | +0.1085 ± 0.0064 (n 2,926) | +0.1257 ± 0.0061 (n 3,283) |
| mid | trail | +0.1066 ± 0.0057 (n 2,926) | +0.1210 ± 0.0054 (n 3,283) |
| mid | ladder | +0.1142 ± 0.0046 (n 2,926) | +0.1150 ± 0.0043 (n 3,283) |
| mid | flow | +0.1260 ± 0.0041 (n 2,926) | +0.1196 ± 0.0043 (n 3,283) |
| mid | flowx | +0.1193 ± 0.0035 (n 2,926) | +0.1157 ± 0.0037 (n 3,283) |
| mid | harvest_a50 | +0.1140 ± 0.0032 (n 2,926) | +0.1118 ± 0.0034 (n 3,283) |
| high | flip | +0.2004 ± 0.0072 (n 2,587) | +0.1658 ± 0.0050 (n 3,524) |
| high | hold5 | +0.1859 ± 0.0090 (n 2,587) | +0.1605 ± 0.0075 (n 3,524) |
| high | hold10 | +0.1724 ± 0.0111 (n 2,587) | +0.1766 ± 0.0111 (n 3,524) |
| high | trail | +0.1692 ± 0.0104 (n 2,587) | +0.1743 ± 0.0103 (n 3,524) |
| high | ladder | +0.1764 ± 0.0082 (n 2,587) | +0.1643 ± 0.0074 (n 3,524) |
| high | flow | +0.1974 ± 0.0079 (n 2,587) | +0.1634 ± 0.0062 (n 3,524) |
| high | flowx | +0.1893 ± 0.0070 (n 2,587) | +0.1571 ± 0.0052 (n 3,524) |
| high | harvest_a50 | +0.1802 ± 0.0065 (n 2,587) | +0.1485 ± 0.0047 (n 3,524) |

Arm chosen on the FIRST half per third: low: `hold5`, mid: `flow`, high: `flip`.

### B2. Second half with the position-1 guard and costs, by arrival

| third | arm | X | fill share | EV per send | net per SOL filled | above 0 by 2 SE? |
|---|---|---|---|---|---|---|
| low | flip | 0 | 1.00 | +0.0353 ± 0.0024 | +0.0353 | yes |
| low | flip | 35 | 0.78 | +0.0085 ± 0.0018 | +0.0109 | yes |
| low | flip | 64 | 0.72 | +0.0055 ± 0.0017 | +0.0077 | yes |
| low | flip | 113 | 0.65 | +0.0031 ± 0.0015 | +0.0048 | yes |
| low | flip | 175 | 0.59 | -0.0005 ± 0.0014 | -0.0008 | no |
| low | hold5 (chosen) | 0 | 1.00 | +0.0583 ± 0.0053 | +0.0583 | yes |
| low | hold5 (chosen) | 35 | 0.78 | +0.0280 ± 0.0047 | +0.0360 | yes |
| low | hold5 (chosen) | 64 | 0.72 | +0.0243 ± 0.0044 | +0.0338 | yes |
| low | hold5 (chosen) | 113 | 0.65 | +0.0206 ± 0.0042 | +0.0318 | yes |
| low | hold5 (chosen) | 175 | 0.59 | +0.0165 ± 0.0040 | +0.0282 | yes |
| low | hold10 | 0 | 1.00 | +0.0521 ± 0.0065 | +0.0521 | yes |
| low | hold10 | 35 | 0.78 | +0.0210 ± 0.0057 | +0.0270 | yes |
| low | hold10 | 64 | 0.72 | +0.0172 ± 0.0054 | +0.0239 | yes |
| low | hold10 | 113 | 0.65 | +0.0146 ± 0.0051 | +0.0225 | yes |
| low | hold10 | 175 | 0.59 | +0.0110 ± 0.0049 | +0.0188 | yes |
| mid | flip | 0 | 1.00 | +0.1151 ± 0.0038 | +0.1151 | yes |
| mid | flip | 35 | 0.53 | +0.0461 ± 0.0025 | +0.0868 | yes |
| mid | flip | 64 | 0.46 | +0.0358 ± 0.0023 | +0.0784 | yes |
| mid | flip | 113 | 0.38 | +0.0254 ± 0.0019 | +0.0666 | yes |
| mid | flip | 175 | 0.32 | +0.0189 ± 0.0018 | +0.0595 | yes |
| mid | flow (chosen) | 0 | 1.00 | +0.1173 ± 0.0043 | +0.1173 | yes |
| mid | flow (chosen) | 35 | 0.53 | +0.0473 ± 0.0028 | +0.0891 | yes |
| mid | flow (chosen) | 64 | 0.46 | +0.0374 ± 0.0027 | +0.0818 | yes |
| mid | flow (chosen) | 113 | 0.38 | +0.0267 ± 0.0022 | +0.0698 | yes |
| mid | flow (chosen) | 175 | 0.32 | +0.0198 ± 0.0020 | +0.0624 | yes |
| mid | hold5 | 0 | 1.00 | +0.1237 ± 0.0048 | +0.1237 | yes |
| mid | hold5 | 35 | 0.53 | +0.0546 ± 0.0032 | +0.1029 | yes |
| mid | hold5 | 64 | 0.46 | +0.0437 ± 0.0030 | +0.0956 | yes |
| mid | hold5 | 113 | 0.38 | +0.0325 ± 0.0027 | +0.0852 | yes |
| mid | hold5 | 175 | 0.32 | +0.0247 ± 0.0024 | +0.0780 | yes |
| mid | hold10 | 0 | 1.00 | +0.1234 ± 0.0061 | +0.1234 | yes |
| mid | hold10 | 35 | 0.53 | +0.0553 ± 0.0041 | +0.1041 | yes |
| mid | hold10 | 64 | 0.46 | +0.0435 ± 0.0038 | +0.0952 | yes |
| mid | hold10 | 113 | 0.38 | +0.0327 ± 0.0034 | +0.0857 | yes |
| mid | hold10 | 175 | 0.32 | +0.0251 ± 0.0030 | +0.0791 | yes |
| high | flip (chosen) | 0 | 1.00 | +0.1635 ± 0.0050 | +0.1635 | yes |
| high | flip (chosen) | 35 | 0.45 | +0.0449 ± 0.0024 | +0.1002 | yes |
| high | flip (chosen) | 64 | 0.38 | +0.0337 ± 0.0022 | +0.0897 | yes |
| high | flip (chosen) | 113 | 0.30 | +0.0247 ± 0.0018 | +0.0810 | yes |
| high | flip (chosen) | 175 | 0.24 | +0.0178 ± 0.0017 | +0.0733 | yes |
| high | hold5 | 0 | 1.00 | +0.1582 ± 0.0075 | +0.1582 | yes |
| high | hold5 | 35 | 0.45 | +0.0475 ± 0.0037 | +0.1060 | yes |
| high | hold5 | 64 | 0.38 | +0.0354 ± 0.0033 | +0.0944 | yes |
| high | hold5 | 113 | 0.30 | +0.0250 ± 0.0028 | +0.0822 | yes |
| high | hold5 | 175 | 0.24 | +0.0177 ± 0.0025 | +0.0727 | yes |
| high | hold10 | 0 | 1.00 | +0.1743 ± 0.0111 | +0.1743 | yes |
| high | hold10 | 35 | 0.45 | +0.0499 ± 0.0046 | +0.1114 | yes |
| high | hold10 | 64 | 0.38 | +0.0373 ± 0.0042 | +0.0993 | yes |
| high | hold10 | 113 | 0.30 | +0.0271 ± 0.0037 | +0.0891 | yes |
| high | hold10 | 175 | 0.24 | +0.0191 ± 0.0032 | +0.0784 | yes |

Second-half tie set, low third, raw position 1: leader `hold5`, within 1 SE: `hold5`.

Second-half tie set, mid third, raw position 1: leader `hold5`, within 1 SE: `hold5`, `hold10`.

Second-half tie set, high third, raw position 1: leader `hold10`, within 1 SE: `flip`, `hold10`, `trail`.

## C. The lead's side wallets

### C1. How often a trigger carries side buys, and whether it persists

Triggers with at least one side buy: first half 39.9%, second half 31.8%. Per-lead share, first half against second: Spearman +0.6364 over 363 leads. Leads whose median side volume is above zero (side buys on most of their triggers): 108 of 363.

### C2. Position-1 flip edge (after the last side buy), with against without side buys

| half | third | with side buys | without | difference ± SE |
|---|---|---|---|---|
| first | low | +0.0135 ± 0.0020 (n 1,956) | +0.0688 ± 0.0039 (n 1,590) | -0.0553 ± 0.0044 |
| first | mid | +0.1008 ± 0.0050 (n 907) | +0.1316 ± 0.0040 (n 2,019) | -0.0308 ± 0.0064 |
| first | high | +0.1830 ± 0.0142 (n 751) | +0.2075 ± 0.0076 (n 1,836) | -0.0245 ± 0.0161 |
| second | low | +0.0114 ± 0.0025 (n 1,441) | +0.0584 ± 0.0035 (n 1,805) | -0.0470 ± 0.0043 |
| second | mid | +0.0865 ± 0.0060 (n 889) | +0.1288 ± 0.0043 (n 2,394) | -0.0423 ± 0.0074 |
| second | high | +0.1235 ± 0.0079 (n 862) | +0.1795 ± 0.0059 (n 2,662) | -0.0561 ± 0.0099 |

### C3. The guard on the second half: today's floor (TIGHT), the floor moved by the lead's own median side volume (SIDE), the study's ideal (P1)

| third | X | TIGHT fill / EV per send / net per SOL filled | SIDE fill / EV per send / net per SOL filled | P1 fill / EV per send / net per SOL filled | SIDE − TIGHT EV per send |
|---|---|---|---|---|---|
| low | 35 | 0.37 / +0.0061 ± 0.0013 / +0.0165 | 0.56 / +0.0075 ± 0.0015 / +0.0133 | 0.78 / +0.0085 ± 0.0018 / +0.0109 | +0.0014 ± 0.0020 (unpaired SE: an upper bound) |
| low | 64 | 0.34 / +0.0040 ± 0.0012 / +0.0119 | 0.53 / +0.0052 ± 0.0015 / +0.0098 | 0.72 / +0.0055 ± 0.0017 / +0.0077 | +0.0012 ± 0.0019 (unpaired SE: an upper bound) |
| low | 113 | 0.31 / +0.0020 ± 0.0011 / +0.0066 | 0.49 / +0.0032 ± 0.0013 / +0.0065 | 0.65 / +0.0031 ± 0.0015 / +0.0048 | +0.0012 ± 0.0017 (unpaired SE: an upper bound) |
| low | 175 | 0.28 / -0.0003 ± 0.0010 / -0.0011 | 0.45 / +0.0002 ± 0.0012 / +0.0004 | 0.59 / -0.0005 ± 0.0014 / -0.0008 | +0.0005 ± 0.0016 (unpaired SE: an upper bound) |
| mid | 35 | 0.34 / +0.0310 ± 0.0019 / +0.0906 | 0.43 / +0.0381 ± 0.0021 / +0.0890 | 0.53 / +0.0461 ± 0.0025 / +0.0868 | +0.0071 ± 0.0028 (unpaired SE: an upper bound) |
| mid | 64 | 0.29 / +0.0229 ± 0.0017 / +0.0786 | 0.37 / +0.0295 ± 0.0019 / +0.0787 | 0.46 / +0.0358 ± 0.0023 / +0.0784 | +0.0065 ± 0.0026 (unpaired SE: an upper bound) |
| mid | 113 | 0.24 / +0.0163 ± 0.0014 / +0.0674 | 0.32 / +0.0217 ± 0.0017 / +0.0687 | 0.38 / +0.0254 ± 0.0019 / +0.0666 | +0.0054 ± 0.0022 (unpaired SE: an upper bound) |
| mid | 175 | 0.20 / +0.0113 ± 0.0012 / +0.0558 | 0.27 / +0.0159 ± 0.0015 / +0.0595 | 0.32 / +0.0189 ± 0.0018 / +0.0595 | +0.0046 ± 0.0020 (unpaired SE: an upper bound) |
| high | 35 | 0.31 / +0.0316 ± 0.0019 / +0.1012 | 0.36 / +0.0360 ± 0.0021 / +0.1006 | 0.45 / +0.0449 ± 0.0024 / +0.1002 | +0.0044 ± 0.0028 (unpaired SE: an upper bound) |
| high | 64 | 0.26 / +0.0225 ± 0.0016 / +0.0870 | 0.30 / +0.0265 ± 0.0018 / +0.0875 | 0.38 / +0.0337 ± 0.0022 / +0.0897 | +0.0040 ± 0.0025 (unpaired SE: an upper bound) |
| high | 113 | 0.21 / +0.0160 ± 0.0014 / +0.0747 | 0.26 / +0.0194 ± 0.0016 / +0.0757 | 0.30 / +0.0247 ± 0.0018 / +0.0810 | +0.0033 ± 0.0022 (unpaired SE: an upper bound) |
| high | 175 | 0.18 / +0.0112 ± 0.0013 / +0.0640 | 0.21 / +0.0139 ± 0.0015 / +0.0654 | 0.24 / +0.0178 ± 0.0017 / +0.0733 | +0.0027 ± 0.0019 (unpaired SE: an upper bound) |
| all three | 35 | 0.34 / +0.0232 ± 0.0010 / +0.0681 | 0.45 / +0.0275 ± 0.0012 / +0.0614 | 0.58 / +0.0335 ± 0.0014 / +0.0577 | +0.0043 ± 0.0016 (unpaired SE: an upper bound) |
| all three | 64 | 0.30 / +0.0167 ± 0.0009 / +0.0565 | 0.40 / +0.0206 ± 0.0011 / +0.0515 | 0.51 / +0.0253 ± 0.0013 / +0.0493 | +0.0039 ± 0.0014 (unpaired SE: an upper bound) |
| all three | 113 | 0.25 / +0.0116 ± 0.0008 / +0.0457 | 0.35 / +0.0149 ± 0.0009 / +0.0424 | 0.44 / +0.0180 ± 0.0011 / +0.0408 | +0.0033 ± 0.0012 (unpaired SE: an upper bound) |
| all three | 175 | 0.22 / +0.0075 ± 0.0007 / +0.0343 | 0.31 / +0.0101 ± 0.0008 / +0.0328 | 0.38 / +0.0123 ± 0.0010 / +0.0324 | +0.0026 ± 0.0011 (unpaired SE: an upper bound) |

Fills SIDE admits and TIGHT refuses, second half (edge per SOL before the fill cost):

| third | X | behind side wallets only | with a stranger ahead |
|---|---|---|---|
| low | 113 | +0.0115 ± 0.0040 (n 491) | -0.0150 ± 0.0069 (n 103) |
| low | 175 | +0.0094 ± 0.0043 (n 438) | -0.0189 ± 0.0058 (n 116) |
| mid | 113 | +0.0775 ± 0.0108 (n 205) | +0.0531 ± 0.0233 (n 37) |
| mid | 175 | +0.0777 ± 0.0127 (n 171) | +0.0470 ± 0.0224 (n 41) |
| high | 113 | +0.1047 ± 0.0127 (n 103) | +0.0247 ± 0.0109 (n 42) |
| high | 175 | +0.0969 ± 0.0143 (n 80) | +0.0340 ± 0.0137 (n 51) |
| all three | 113 | +0.0405 ± 0.0046 (n 799) | +0.0080 ± 0.0073 (n 182) |
| all three | 175 | +0.0365 ± 0.0051 (n 689) | +0.0070 ± 0.0070 (n 208) |

## D. The ranking

| score (first half) | Spearman with the lead's second-half EV per send (X = 113) | top third: fill share / EV per send, X = 113 | top third, X = 175 | top half, X = 113 | top half, X = 175 |
|---|---|---|---|---|---|
| edge | +0.4088 | 0.28 / +0.0300 ± 0.0023 | 0.22 / +0.0212 ± 0.0021 | 0.34 / +0.0338 ± 0.0019 | 0.27 / +0.0239 ± 0.0017 |
| contention | +0.2414 | 0.30 / +0.0245 ± 0.0018 | 0.24 / +0.0177 ± 0.0017 | 0.33 / +0.0258 ± 0.0016 | 0.26 / +0.0187 ± 0.0015 |
| edge_x_contention | +0.3948 | 0.30 / +0.0296 ± 0.0022 | 0.24 / +0.0206 ± 0.0020 | 0.34 / +0.0326 ± 0.0019 | 0.27 / +0.0234 ± 0.0017 |
| ev113 | +0.5592 | 0.51 / +0.0552 ± 0.0029 | 0.41 / +0.0407 ± 0.0027 | 0.45 / +0.0432 ± 0.0022 | 0.37 / +0.0317 ± 0.0020 |
| (every eligible lead) | — | 0.44 / +0.0180 ± 0.0011 | 0.38 / +0.0123 ± 0.0010 | — | — |

## E. Addendum (declared after the first run; see DECLARATION.md)

### E1. SIDE − TIGHT, paired per send (second half)

| third | X | SIDE − TIGHT EV per send ± paired SE | z |
|---|---|---|---|
| low | 35 | +0.0014 ± 0.0007 | +1.9 |
| low | 64 | +0.0012 ± 0.0007 | +1.6 |
| low | 113 | +0.0012 ± 0.0007 | +1.8 |
| low | 175 | +0.0005 ± 0.0006 | +0.8 |
| mid | 35 | +0.0071 ± 0.0009 | +7.5 |
| mid | 64 | +0.0065 ± 0.0009 | +7.2 |
| mid | 113 | +0.0054 ± 0.0008 | +6.4 |
| mid | 175 | +0.0046 ± 0.0008 | +5.6 |
| high | 35 | +0.0044 ± 0.0006 | +7.8 |
| high | 64 | +0.0040 ± 0.0005 | +7.4 |
| high | 113 | +0.0033 ± 0.0005 | +6.6 |
| high | 175 | +0.0027 ± 0.0005 | +5.8 |
| all three | 35 | +0.0043 ± 0.0005 | +9.3 |
| all three | 64 | +0.0039 ± 0.0004 | +8.8 |
| all three | 113 | +0.0033 ± 0.0004 | +8.0 |
| all three | 175 | +0.0026 ± 0.0004 | +6.6 |

### E2. The lead-level gate and the ranking under the assigned exits (hold5 on the low third, flip elsewhere), second half

| group of leads (by the first-half score) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |
|---|---|---|---|
| ev113x > 0 (kept by the gate) | 276 | 0.47 / +0.0317 ± 0.0021 / +0.0679 | 0.40 / +0.0244 ± 0.0019 / +0.0616 |
| ev113x ≤ 0 (refused by the gate) | 87 | 0.37 / +0.0026 ± 0.0023 / +0.0070 | 0.33 / +0.0007 ± 0.0022 / +0.0020 |
| top third by ev113x | 121 | 0.60 / +0.0584 ± 0.0043 / +0.0974 | 0.50 / +0.0464 ± 0.0041 / +0.0921 |
| top half by ev113x | 181 | 0.54 / +0.0477 ± 0.0032 / +0.0876 | 0.46 / +0.0370 ± 0.0030 / +0.0808 |
| top third by ev113 (flip score), valued under the assigned exits | 121 | 0.51 / +0.0553 ± 0.0032 / +0.1090 | 0.41 / +0.0412 ± 0.0029 / +0.1011 |
| every eligible lead | 363 | 0.44 / +0.0236 ± 0.0017 / +0.0536 | 0.38 / +0.0178 ± 0.0016 / +0.0470 |

### E3. hold5 − flip on the position-1 fills (paired), by third — exploratory outside the low third

| half | third | X = 113 | X = 175 |
|---|---|---|---|
| first | low | +0.0266 ± 0.0059 (n 2,361) | +0.0275 ± 0.0062 (n 2,105) |
| first | mid | +0.0131 ± 0.0062 (n 1,098) | +0.0110 ± 0.0067 (n 874) |
| first | high | -0.0137 ± 0.0088 (n 553) | -0.0116 ± 0.0099 (n 428) |
| second | low | +0.0270 ± 0.0062 (n 2,102) | +0.0291 ± 0.0066 (n 1,903) |
| second | mid | +0.0186 ± 0.0049 (n 1,254) | +0.0184 ± 0.0052 (n 1,041) |
| second | high | +0.0012 ± 0.0075 (n 1,072) | -0.0005 ± 0.0082 (n 858) |

### E4. Which thirds the top third of each ranking holds

| ranking | low | mid | high |
|---|---|---|---|
| edge | 6 | 39 | 76 |
| contention | 0 | 1 | 120 |
| ev113 | 29 | 55 | 37 |
| ev113x | 46 | 43 | 32 |

# Population: nonhot lane-W rows — EXPLORATORY (not the study's acting class)

Leads eligible 1000 (333 a third; contention bounds 0.32 / 0.53); rows used: first half 39,062, second half 59,321.

## A. Position 1 behind an uncontested lead

### A1. Second half, flip, position-1 guard, by the lead's third

| third | X | fill share | EV per send | net per SOL filled | share of all position-1 fills |
|---|---|---|---|---|---|
| low | 0 | 1.00 | -0.0091 ± 0.0006 | -0.0091 | 0.44 |
| mid | 0 | 1.00 | +0.0134 ± 0.0011 | +0.0134 | 0.30 |
| high | 0 | 1.00 | +0.0304 ± 0.0013 | +0.0304 | 0.26 |
| low | 35 | 0.87 | -0.0130 ± 0.0004 | -0.0150 | 0.52 |
| mid | 35 | 0.68 | -0.0027 ± 0.0007 | -0.0039 | 0.28 |
| high | 35 | 0.58 | +0.0038 ± 0.0008 | +0.0065 | 0.21 |
| low | 64 | 0.83 | -0.0134 ± 0.0004 | -0.0161 | 0.53 |
| mid | 64 | 0.62 | -0.0046 ± 0.0006 | -0.0073 | 0.27 |
| high | 64 | 0.52 | +0.0014 ± 0.0007 | +0.0028 | 0.20 |
| low | 113 | 0.78 | -0.0138 ± 0.0004 | -0.0177 | 0.54 |
| mid | 113 | 0.57 | -0.0065 ± 0.0006 | -0.0115 | 0.27 |
| high | 113 | 0.45 | -0.0005 ± 0.0006 | -0.0012 | 0.18 |
| low | 175 | 0.74 | -0.0140 ± 0.0004 | -0.0190 | 0.56 |
| mid | 175 | 0.52 | -0.0078 ± 0.0005 | -0.0151 | 0.27 |
| high | 175 | 0.39 | -0.0025 ± 0.0006 | -0.0065 | 0.17 |

### A2. Position-1 edge by the number of strangers in the trigger's own slot (no arrival, no guard cost)

| half | strangers in the slot | flip | hold5 | hold10 | n |
|---|---|---|---|---|---|
| first | 0 | -0.0195 ± 0.0006 | -0.0191 ± 0.0013 | -0.0214 ± 0.0019 | 13,343 |
| first | 1 | +0.0026 ± 0.0009 | -0.0005 ± 0.0016 | -0.0026 ± 0.0024 | 9,117 |
| first | 2-3 | +0.0300 ± 0.0011 | +0.0261 ± 0.0022 | +0.0204 ± 0.0031 | 10,021 |
| first | 4+ | +0.0808 ± 0.0026 | +0.0761 ± 0.0037 | +0.0685 ± 0.0051 | 6,581 |
| second | 0 | -0.0216 ± 0.0004 | -0.0131 ± 0.0011 | -0.0116 ± 0.0016 | 23,551 |
| second | 1 | -0.0004 ± 0.0007 | +0.0071 ± 0.0015 | +0.0065 ± 0.0020 | 14,275 |
| second | 2-3 | +0.0286 ± 0.0010 | +0.0349 ± 0.0020 | +0.0334 ± 0.0027 | 13,538 |
| second | 4+ | +0.0920 ± 0.0030 | +0.0860 ± 0.0044 | +0.0787 ± 0.0050 | 7,957 |

## B. Exits by third

### B1. Raw position-1 mean per SOL (no arrival, no guard cost)

| third | arm | first half (derive) | second half (confirm) |
|---|---|---|---|
| low | flip | -0.0082 ± 0.0008 (n 12,640) | -0.0068 ± 0.0006 (n 26,071) |
| low | hold5 | -0.0057 ± 0.0014 (n 12,640) | +0.0014 ± 0.0010 (n 26,071) |
| low | hold10 | -0.0068 ± 0.0020 (n 12,640) | +0.0019 ± 0.0014 (n 26,071) |
| low | trail | -0.0107 ± 0.0018 (n 12,640) | -0.0015 ± 0.0013 (n 26,071) |
| low | ladder | -0.0088 ± 0.0015 (n 12,640) | -0.0029 ± 0.0010 (n 26,071) |
| low | flow | -0.0065 ± 0.0010 (n 12,640) | -0.0031 ± 0.0008 (n 26,071) |
| low | flowx | -0.0086 ± 0.0008 (n 12,640) | -0.0068 ± 0.0006 (n 26,071) |
| low | harvest_a50 | -0.0096 ± 0.0007 (n 12,640) | -0.0084 ± 0.0005 (n 26,071) |
| mid | flip | +0.0154 ± 0.0010 (n 13,156) | +0.0157 ± 0.0011 (n 17,921) |
| mid | hold5 | +0.0114 ± 0.0020 (n 13,156) | +0.0220 ± 0.0022 (n 17,921) |
| mid | hold10 | +0.0086 ± 0.0030 (n 13,156) | +0.0221 ± 0.0029 (n 17,921) |
| mid | trail | +0.0042 ± 0.0024 (n 13,156) | +0.0154 ± 0.0026 (n 17,921) |
| mid | ladder | +0.0075 ± 0.0018 (n 13,156) | +0.0163 ± 0.0020 (n 17,921) |
| mid | flow | +0.0168 ± 0.0015 (n 13,156) | +0.0201 ± 0.0016 (n 17,921) |
| mid | flowx | +0.0139 ± 0.0010 (n 13,156) | +0.0152 ± 0.0012 (n 17,921) |
| mid | harvest_a50 | +0.0114 ± 0.0009 (n 13,156) | +0.0111 ± 0.0009 (n 17,921) |
| high | flip | +0.0373 ± 0.0013 (n 13,266) | +0.0327 ± 0.0013 (n 15,329) |
| high | hold5 | +0.0321 ± 0.0023 (n 13,266) | +0.0339 ± 0.0024 (n 15,329) |
| high | hold10 | +0.0241 ± 0.0034 (n 13,266) | +0.0295 ± 0.0032 (n 15,329) |
| high | trail | +0.0211 ± 0.0030 (n 13,266) | +0.0234 ± 0.0026 (n 15,329) |
| high | ladder | +0.0275 ± 0.0021 (n 13,266) | +0.0274 ± 0.0020 (n 15,329) |
| high | flow | +0.0396 ± 0.0018 (n 13,266) | +0.0366 ± 0.0017 (n 15,329) |
| high | flowx | +0.0355 ± 0.0013 (n 13,266) | +0.0307 ± 0.0012 (n 15,329) |
| high | harvest_a50 | +0.0322 ± 0.0010 (n 13,266) | +0.0270 ± 0.0010 (n 15,329) |

Arm chosen on the FIRST half per third: low: `hold5`, mid: `flow`, high: `flow`.

### B2. Second half with the position-1 guard and costs, by arrival

| third | arm | X | fill share | EV per send | net per SOL filled | above 0 by 2 SE? |
|---|---|---|---|---|---|---|
| low | flip | 0 | 1.00 | -0.0091 ± 0.0006 | -0.0091 | no |
| low | flip | 35 | 0.87 | -0.0130 ± 0.0004 | -0.0150 | no |
| low | flip | 64 | 0.83 | -0.0134 ± 0.0004 | -0.0161 | no |
| low | flip | 113 | 0.78 | -0.0138 ± 0.0004 | -0.0177 | no |
| low | flip | 175 | 0.74 | -0.0140 ± 0.0004 | -0.0190 | no |
| low | hold5 (chosen) | 0 | 1.00 | -0.0009 ± 0.0010 | -0.0009 | no |
| low | hold5 (chosen) | 35 | 0.87 | -0.0058 ± 0.0009 | -0.0067 | no |
| low | hold5 (chosen) | 64 | 0.83 | -0.0065 ± 0.0008 | -0.0079 | no |
| low | hold5 (chosen) | 113 | 0.78 | -0.0071 ± 0.0007 | -0.0091 | no |
| low | hold5 (chosen) | 175 | 0.74 | -0.0075 ± 0.0007 | -0.0102 | no |
| low | hold10 | 0 | 1.00 | -0.0004 ± 0.0014 | -0.0004 | no |
| low | hold10 | 35 | 0.87 | -0.0052 ± 0.0012 | -0.0060 | no |
| low | hold10 | 64 | 0.83 | -0.0056 ± 0.0011 | -0.0068 | no |
| low | hold10 | 113 | 0.78 | -0.0061 ± 0.0010 | -0.0078 | no |
| low | hold10 | 175 | 0.74 | -0.0064 ± 0.0010 | -0.0087 | no |
| mid | flip | 0 | 1.00 | +0.0134 ± 0.0011 | +0.0134 | yes |
| mid | flip | 35 | 0.68 | -0.0027 ± 0.0007 | -0.0039 | no |
| mid | flip | 64 | 0.62 | -0.0046 ± 0.0006 | -0.0073 | no |
| mid | flip | 113 | 0.57 | -0.0065 ± 0.0006 | -0.0115 | no |
| mid | flip | 175 | 0.52 | -0.0078 ± 0.0005 | -0.0151 | no |
| mid | flow (chosen) | 0 | 1.00 | +0.0178 ± 0.0016 | +0.0178 | yes |
| mid | flow (chosen) | 35 | 0.68 | +0.0001 ± 0.0010 | +0.0001 | no |
| mid | flow (chosen) | 64 | 0.62 | -0.0021 ± 0.0009 | -0.0034 | no |
| mid | flow (chosen) | 113 | 0.57 | -0.0039 ± 0.0009 | -0.0069 | no |
| mid | flow (chosen) | 175 | 0.52 | -0.0054 ± 0.0008 | -0.0105 | no |
| mid | hold5 | 0 | 1.00 | +0.0197 ± 0.0022 | +0.0197 | yes |
| mid | hold5 | 35 | 0.68 | +0.0014 ± 0.0013 | +0.0020 | no |
| mid | hold5 | 64 | 0.62 | -0.0011 ± 0.0013 | -0.0018 | no |
| mid | hold5 | 113 | 0.57 | -0.0026 ± 0.0012 | -0.0045 | no |
| mid | hold5 | 175 | 0.52 | -0.0041 ± 0.0011 | -0.0080 | no |
| mid | hold10 | 0 | 1.00 | +0.0198 ± 0.0029 | +0.0198 | yes |
| mid | hold10 | 35 | 0.68 | +0.0021 ± 0.0018 | +0.0031 | no |
| mid | hold10 | 64 | 0.62 | -0.0006 ± 0.0017 | -0.0010 | no |
| mid | hold10 | 113 | 0.57 | -0.0019 ± 0.0016 | -0.0033 | no |
| mid | hold10 | 175 | 0.52 | -0.0037 ± 0.0015 | -0.0071 | no |
| high | flip | 0 | 1.00 | +0.0304 ± 0.0013 | +0.0304 | yes |
| high | flip | 35 | 0.58 | +0.0038 ± 0.0008 | +0.0065 | yes |
| high | flip | 64 | 0.52 | +0.0014 ± 0.0007 | +0.0028 | yes |
| high | flip | 113 | 0.45 | -0.0005 ± 0.0006 | -0.0012 | no |
| high | flip | 175 | 0.39 | -0.0025 ± 0.0006 | -0.0065 | no |
| high | flow (chosen) | 0 | 1.00 | +0.0343 ± 0.0017 | +0.0343 | yes |
| high | flow (chosen) | 35 | 0.58 | +0.0067 ± 0.0010 | +0.0115 | yes |
| high | flow (chosen) | 64 | 0.52 | +0.0045 ± 0.0010 | +0.0086 | yes |
| high | flow (chosen) | 113 | 0.45 | +0.0022 ± 0.0009 | +0.0049 | yes |
| high | flow (chosen) | 175 | 0.39 | -0.0001 ± 0.0008 | -0.0003 | no |
| high | hold5 | 0 | 1.00 | +0.0316 ± 0.0024 | +0.0316 | yes |
| high | hold5 | 35 | 0.58 | +0.0066 ± 0.0014 | +0.0113 | yes |
| high | hold5 | 64 | 0.52 | +0.0048 ± 0.0013 | +0.0092 | yes |
| high | hold5 | 113 | 0.45 | +0.0024 ± 0.0012 | +0.0054 | no |
| high | hold5 | 175 | 0.39 | -0.0002 ± 0.0011 | -0.0004 | no |
| high | hold10 | 0 | 1.00 | +0.0272 ± 0.0032 | +0.0272 | yes |
| high | hold10 | 35 | 0.58 | +0.0040 ± 0.0020 | +0.0068 | yes |
| high | hold10 | 64 | 0.52 | +0.0031 ± 0.0018 | +0.0059 | no |
| high | hold10 | 113 | 0.45 | +0.0009 ± 0.0017 | +0.0020 | no |
| high | hold10 | 175 | 0.39 | -0.0018 ± 0.0015 | -0.0046 | no |

Second-half tie set, low third, raw position 1: leader `hold10`, within 1 SE: `hold5`, `hold10`.

Second-half tie set, mid third, raw position 1: leader `hold10`, within 1 SE: `hold5`, `hold10`, `flow`.

Second-half tie set, high third, raw position 1: leader `flow`, within 1 SE: `flow`.

## C. The lead's side wallets

### C1. How often a trigger carries side buys, and whether it persists

Triggers with at least one side buy: first half 8.2%, second half 6.7%. Per-lead share, first half against second: Spearman +0.5452 over 1000 leads. Leads whose median side volume is above zero (side buys on most of their triggers): 11 of 1000.

### C2. Position-1 flip edge (after the last side buy), with against without side buys

| half | third | with side buys | without | difference ± SE |
|---|---|---|---|---|
| first | low | -0.0085 ± 0.0037 (n 570) | -0.0081 ± 0.0008 (n 12,070) | -0.0004 ± 0.0038 |
| first | mid | +0.0071 ± 0.0035 (n 1,200) | +0.0163 ± 0.0010 (n 11,956) | -0.0091 ± 0.0036 |
| first | high | +0.0170 ± 0.0034 (n 1,423) | +0.0398 ± 0.0013 (n 11,843) | -0.0228 ± 0.0036 |
| second | low | -0.0007 ± 0.0030 (n 866) | -0.0070 ± 0.0006 (n 25,205) | +0.0063 ± 0.0031 |
| second | mid | +0.0066 ± 0.0030 (n 1,450) | +0.0165 ± 0.0011 (n 16,471) | -0.0098 ± 0.0032 |
| second | high | +0.0203 ± 0.0036 (n 1,641) | +0.0341 ± 0.0013 (n 13,688) | -0.0138 ± 0.0038 |

### C3. The guard on the second half: today's floor (TIGHT), the floor moved by the lead's own median side volume (SIDE), the study's ideal (P1)

| third | X | TIGHT fill / EV per send / net per SOL filled | SIDE fill / EV per send / net per SOL filled | P1 fill / EV per send / net per SOL filled | SIDE − TIGHT EV per send |
|---|---|---|---|---|---|
| low | 35 | 0.86 / -0.0130 ± 0.0004 / -0.0151 | 0.86 / -0.0130 ± 0.0004 / -0.0151 | 0.87 / -0.0130 ± 0.0004 / -0.0150 | +0.0000 ± 0.0006 (unpaired SE: an upper bound) |
| low | 64 | 0.83 / -0.0135 ± 0.0004 / -0.0163 | 0.83 / -0.0135 ± 0.0004 / -0.0162 | 0.83 / -0.0134 ± 0.0004 / -0.0161 | +0.0000 ± 0.0006 (unpaired SE: an upper bound) |
| low | 113 | 0.79 / -0.0141 ± 0.0004 / -0.0178 | 0.80 / -0.0141 ± 0.0004 / -0.0177 | 0.78 / -0.0138 ± 0.0004 / -0.0177 | +0.0000 ± 0.0005 (unpaired SE: an upper bound) |
| low | 175 | 0.76 / -0.0146 ± 0.0004 / -0.0192 | 0.76 / -0.0146 ± 0.0004 / -0.0192 | 0.74 / -0.0140 ± 0.0004 / -0.0190 | +0.0000 ± 0.0005 (unpaired SE: an upper bound) |
| mid | 35 | 0.64 / -0.0025 ± 0.0006 / -0.0040 | 0.64 / -0.0026 ± 0.0006 / -0.0040 | 0.68 / -0.0027 ± 0.0007 / -0.0039 | -0.0000 ± 0.0009 (unpaired SE: an upper bound) |
| mid | 64 | 0.60 / -0.0044 ± 0.0006 / -0.0073 | 0.60 / -0.0044 ± 0.0006 / -0.0073 | 0.62 / -0.0046 ± 0.0006 / -0.0073 | -0.0000 ± 0.0008 (unpaired SE: an upper bound) |
| mid | 113 | 0.55 / -0.0064 ± 0.0005 / -0.0116 | 0.55 / -0.0064 ± 0.0005 / -0.0116 | 0.57 / -0.0065 ± 0.0006 / -0.0115 | -0.0000 ± 0.0008 (unpaired SE: an upper bound) |
| mid | 175 | 0.51 / -0.0077 ± 0.0005 / -0.0151 | 0.51 / -0.0078 ± 0.0005 / -0.0152 | 0.52 / -0.0078 ± 0.0005 / -0.0151 | -0.0000 ± 0.0007 (unpaired SE: an upper bound) |
| high | 35 | 0.54 / +0.0035 ± 0.0007 / +0.0064 | 0.54 / +0.0035 ± 0.0007 / +0.0065 | 0.58 / +0.0038 ± 0.0008 / +0.0065 | +0.0000 ± 0.0009 (unpaired SE: an upper bound) |
| high | 64 | 0.49 / +0.0014 ± 0.0006 / +0.0028 | 0.49 / +0.0014 ± 0.0006 / +0.0028 | 0.52 / +0.0014 ± 0.0007 / +0.0028 | +0.0000 ± 0.0008 (unpaired SE: an upper bound) |
| high | 113 | 0.43 / -0.0004 ± 0.0005 / -0.0010 | 0.43 / -0.0004 ± 0.0005 / -0.0010 | 0.45 / -0.0005 ± 0.0006 / -0.0012 | +0.0000 ± 0.0008 (unpaired SE: an upper bound) |
| high | 175 | 0.38 / -0.0024 ± 0.0005 / -0.0064 | 0.38 / -0.0024 ± 0.0005 / -0.0063 | 0.39 / -0.0025 ± 0.0006 / -0.0065 | +0.0000 ± 0.0007 (unpaired SE: an upper bound) |
| all three | 35 | 0.71 / -0.0056 ± 0.0004 / -0.0079 | 0.71 / -0.0056 ± 0.0004 / -0.0079 | 0.74 / -0.0055 ± 0.0004 / -0.0075 | -0.0000 ± 0.0005 (unpaired SE: an upper bound) |
| all three | 64 | 0.67 / -0.0069 ± 0.0004 / -0.0103 | 0.67 / -0.0069 ± 0.0004 / -0.0103 | 0.69 / -0.0069 ± 0.0004 / -0.0100 | +0.0000 ± 0.0005 (unpaired SE: an upper bound) |
| all three | 113 | 0.63 / -0.0082 ± 0.0003 / -0.0132 | 0.63 / -0.0082 ± 0.0003 / -0.0132 | 0.63 / -0.0082 ± 0.0003 / -0.0130 | -0.0000 ± 0.0004 (unpaired SE: an upper bound) |
| all three | 175 | 0.59 / -0.0094 ± 0.0003 / -0.0160 | 0.59 / -0.0094 ± 0.0003 / -0.0160 | 0.58 / -0.0091 ± 0.0003 / -0.0158 | -0.0000 ± 0.0004 (unpaired SE: an upper bound) |

Fills SIDE admits and TIGHT refuses, second half (edge per SOL before the fill cost):

| third | X | behind side wallets only | with a stranger ahead |
|---|---|---|---|
| low | 113 | -0.0108 ± 0.0095 (n 34) | +0.0360 ± 0.0322 (n 17) |
| low | 175 | -0.0165 ± 0.0095 (n 30) | +0.0316 ± 0.0292 (n 19) |
| mid | 113 | -0.0261 ± 0.0160 (n 21) | +0.0161 ± 0.0285 (n 9) |
| mid | 175 | -0.0294 ± 0.0165 (n 20) | -0.0094 ± 0.0290 (n 11) |
| high | 113 | +0.0133 ± 0.0215 (n 3) | +0.0148 ± 0.0339 (n 2) |
| high | 175 | +0.0215 ± 0.0344 (n 2) | -0.0191 (n 1) |
| all three | 113 | -0.0151 ± 0.0081 (n 58) | +0.0281 ± 0.0214 (n 28) |
| all three | 175 | -0.0200 ± 0.0085 (n 52) | +0.0154 ± 0.0206 (n 31) |

## D. The ranking

| score (first half) | Spearman with the lead's second-half EV per send (X = 113) | top third: fill share / EV per send, X = 113 | top third, X = 175 | top half, X = 113 | top half, X = 175 |
|---|---|---|---|---|---|
| edge | +0.4594 | 0.44 / +0.0034 ± 0.0008 | 0.38 / +0.0007 ± 0.0007 | 0.46 / +0.0009 ± 0.0006 | 0.41 / -0.0014 ± 0.0005 |
| contention | +0.3632 | 0.45 / -0.0005 ± 0.0006 | 0.39 / -0.0025 ± 0.0006 | 0.46 / -0.0022 ± 0.0005 | 0.41 / -0.0038 ± 0.0005 |
| edge_x_contention | +0.4088 | 0.43 / +0.0034 ± 0.0008 | 0.38 / +0.0006 ± 0.0007 | 0.46 / +0.0005 ± 0.0006 | 0.40 / -0.0017 ± 0.0005 |
| ev113 | +0.4694 | 0.52 / +0.0029 ± 0.0006 | 0.46 / +0.0003 ± 0.0005 | 0.53 / -0.0001 ± 0.0005 | 0.47 / -0.0021 ± 0.0004 |
| (every eligible lead) | — | 0.63 / -0.0082 ± 0.0003 | 0.58 / -0.0091 ± 0.0003 | — | — |

## E. Addendum (declared after the first run; see DECLARATION.md)

### E1. SIDE − TIGHT, paired per send (second half)

| third | X | SIDE − TIGHT EV per send ± paired SE | z |
|---|---|---|---|
| low | 35 | +0.0000 ± 0.0000 | +0.5 |
| low | 64 | +0.0000 ± 0.0000 | +0.5 |
| low | 113 | +0.0000 ± 0.0000 | +0.3 |
| low | 175 | +0.0000 ± 0.0000 | +0.1 |
| mid | 35 | -0.0000 ± 0.0000 | -0.9 |
| mid | 64 | -0.0000 ± 0.0000 | -0.9 |
| mid | 113 | -0.0000 ± 0.0000 | -1.0 |
| mid | 175 | -0.0000 ± 0.0000 | -1.5 |
| high | 35 | +0.0000 ± 0.0000 | +1.0 |
| high | 64 | +0.0000 ± 0.0000 | +1.4 |
| high | 113 | +0.0000 ± 0.0000 | +0.9 |
| high | 175 | +0.0000 ± 0.0000 | +0.4 |
| all three | 35 | -0.0000 ± 0.0000 | -0.0 |
| all three | 64 | +0.0000 ± 0.0000 | +0.0 |
| all three | 113 | -0.0000 ± 0.0000 | -0.2 |
| all three | 175 | -0.0000 ± 0.0000 | -0.8 |

### E2. The lead-level gate and the ranking under the assigned exits (hold5 on the low third, flip elsewhere), second half

| group of leads (by the first-half score) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |
|---|---|---|---|
| ev113x > 0 (kept by the gate) | 318 | 0.55 / +0.0039 ± 0.0008 / +0.0071 | 0.49 / +0.0015 ± 0.0008 / +0.0030 |
| ev113x ≤ 0 (refused by the gate) | 682 | 0.65 / -0.0077 ± 0.0005 / -0.0119 | 0.60 / -0.0084 ± 0.0004 / -0.0139 |
| top third by ev113x | 333 | 0.55 / +0.0036 ± 0.0008 / +0.0067 | 0.49 / +0.0012 ± 0.0007 / +0.0025 |
| top half by ev113x | 500 | 0.55 / +0.0000 ± 0.0006 / +0.0000 | 0.49 / -0.0017 ± 0.0005 / -0.0034 |
| top third by ev113 (flip score), valued under the assigned exits | 333 | 0.52 / +0.0042 ± 0.0007 / +0.0081 | 0.46 / +0.0016 ± 0.0006 / +0.0034 |
| every eligible lead | 1000 | 0.63 / -0.0053 ± 0.0004 / -0.0083 | 0.58 / -0.0063 ± 0.0004 / -0.0109 |

### E3. hold5 − flip on the position-1 fills (paired), by third — exploratory outside the low third

| half | third | X = 113 | X = 175 |
|---|---|---|---|
| first | low | +0.0027 ± 0.0011 (n 9,562) | +0.0028 ± 0.0011 (n 9,046) |
| first | mid | -0.0042 ± 0.0018 (n 7,003) | -0.0035 ± 0.0018 (n 6,324) |
| first | high | -0.0003 ± 0.0024 (n 5,057) | -0.0002 ± 0.0025 (n 4,380) |
| second | low | +0.0085 ± 0.0008 (n 20,343) | +0.0088 ± 0.0008 (n 19,193) |
| second | mid | +0.0070 ± 0.0018 (n 10,178) | +0.0070 ± 0.0018 (n 9,244) |
| second | high | +0.0066 ± 0.0024 (n 6,837) | +0.0061 ± 0.0024 (n 5,925) |

### E4. Which thirds the top third of each ranking holds

| ranking | low | mid | high |
|---|---|---|---|
| edge | 21 | 101 | 211 |
| contention | 0 | 2 | 331 |
| ev113 | 64 | 104 | 165 |
| ev113x | 85 | 98 | 150 |

