# Tails exit replay (section 1a/1b) — summary

Rows: 44,505 follow-list or registered-before-median triggers with a 90-slot tail (age-0 lane-W rows excluded: 53,707). Entry = our fill at position 1 right behind the trigger, priced through the curve, 1.25% fee each side, study tips. P&L per SOL. 'deployed' = the stop's follow list (chosen on these same days — flattered by circularity); 'split' = wallets/creators registered before the median slot, judged only after it (honest). SE two-way clustered (coin × wallet/creator). Tie set = families within 2 SE of the leader on the same rows. Every table in RESULT_TABLES.md.

## deployed · lane C · 1.0 SOL

Base tie set: **hold5, hold6, hold7** (leader hold6). 
flip +0.1091; leader +0.1603; flip − leader -0.0512 ± 0.0066 (discordant 1664).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| hold6 | +0.1603 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.1578 | -0.0025 ± 0.0027 | yes |
| hold7 | +0.1554 | -0.0049 ± 0.0027 | yes |
| late60 | +0.1382 | -0.0222 ± 0.0052 |  |
| 40late | +0.1377 | -0.0227 ± 0.0044 |  |
| quick35_t1 | +0.1353 | -0.0250 ± 0.0041 |  |
| quick40_t1 | +0.1294 | -0.0309 ± 0.0043 |  |
| dump_twap | +0.1241 | -0.0362 ± 0.0058 |  |
| quick35_t0 | +0.1215 | -0.0389 ± 0.0042 |  |
| twap | +0.1211 | -0.0392 ± 0.0067 |  |
| 20x5 | +0.1202 | -0.0401 ± 0.0075 |  |
| dump_h30 | +0.1196 | -0.0407 ± 0.0069 |  |
| 35_60 | +0.1158 | -0.0445 ± 0.0044 |  |
| quick40_t0 | +0.1136 | -0.0467 ± 0.0044 |  |
| flip | +0.1091 | -0.0512 ± 0.0066 |  |
| 17x5_15 | +0.1069 | -0.0535 ± 0.0088 |  |
| 40_30 | +0.1064 | -0.0540 ± 0.0053 |  |
| 35_30_30 | +0.1044 | -0.0560 ± 0.0060 |  |

- hold6, all: n 1799, coins 1799, base +0.1603 ± 0.0165 win 0.69; overlays: base_protect: -0.0002 ± 0.0017 disc 229; skip_price_only: -0.0088 ± 0.0033 disc 148; skip_all_slot: -0.0132 ± 0.0038 disc 389; skip_all_slot_cap1: +0.0009 ± 0.0016 disc 361; skip_net_slot: -0.0145 ± 0.0042 disc 473
- hold6, second_half: n 900, coins 900, base +0.1731 ± 0.0161 win 0.72; overlays: base_protect: +0.0031 ± 0.0025 disc 113; skip_price_only: -0.0117 ± 0.0055 disc 78; skip_all_slot: -0.0181 ± 0.0057 disc 194; skip_all_slot_cap1: +0.0008 ± 0.0023 disc 179; skip_net_slot: -0.0197 ± 0.0060 disc 219
- hold6, pre_v1: n 577, coins 577, base +0.1284 ± 0.0217 win 0.63; overlays: base_protect: -0.0056 ± 0.0032 disc 89; skip_price_only: -0.0009 ± 0.0052 disc 41; skip_all_slot: -0.0048 ± 0.0057 disc 121; skip_all_slot_cap1: +0.0007 ± 0.0026 disc 112; skip_net_slot: -0.0044 ± 0.0061 disc 153
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.27, skip_all_slot_cap1 0.00/0.27
- flip, all: n 1799, coins 1799, base +0.1091 ± 0.0070 win 0.83; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0024 ± 0.0068 disc 298; skip_all_slot: +0.0044 ± 0.0081 disc 596; skip_all_slot_cap1: +0.0054 ± 0.0020 disc 500; skip_net_slot: +0.0065 ± 0.0081 disc 643
- flip, second_half: n 900, coins 900, base +0.1125 ± 0.0091 win 0.84; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0089 ± 0.0066 disc 138; skip_all_slot: -0.0035 ± 0.0092 disc 274; skip_all_slot_cap1: +0.0055 ± 0.0027 disc 232; skip_net_slot: -0.0022 ± 0.0089 disc 297
- flip, pre_v1: n 577, coins 577, base +0.1023 ± 0.0098 win 0.80; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0046 ± 0.0137 disc 98; skip_all_slot: +0.0078 ± 0.0159 disc 199; skip_all_slot_cap1: +0.0045 ± 0.0040 disc 168; skip_net_slot: +0.0114 ± 0.0167 disc 213
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.05/0.52, skip_all_slot_cap1 0.00/0.52
- hold5, all: n 1799, coins 1799, base +0.1578 ± 0.0145 win 0.73; overlays: base_protect: +0.0006 ± 0.0012 disc 129; skip_price_only: -0.0079 ± 0.0039 disc 143; skip_all_slot: -0.0099 ± 0.0041 disc 353; skip_all_slot_cap1: +0.0032 ± 0.0017 disc 320; skip_net_slot: -0.0110 ± 0.0044 disc 420
- hold5, second_half: n 900, coins 900, base +0.1690 ± 0.0157 win 0.75; overlays: base_protect: +0.0033 ± 0.0016 disc 59; skip_price_only: -0.0168 ± 0.0040 disc 73; skip_all_slot: -0.0147 ± 0.0056 disc 163; skip_all_slot_cap1: +0.0034 ± 0.0022 disc 144; skip_net_slot: -0.0163 ± 0.0060 disc 197
- hold5, pre_v1: n 577, coins 577, base +0.1265 ± 0.0209 win 0.66; overlays: base_protect: -0.0042 ± 0.0025 disc 54; skip_price_only: -0.0041 ± 0.0064 disc 47; skip_all_slot: -0.0094 ± 0.0067 disc 116; skip_all_slot_cap1: +0.0036 ± 0.0029 disc 106; skip_net_slot: -0.0119 ± 0.0071 disc 138
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.24, skip_all_slot_cap1 0.00/0.24
- twap, all: n 1799, coins 1799, base +0.1211 ± 0.0157 win 0.57; overlays: base_protect: +0.0101 ± 0.0054 disc 1259; skip_price_only: -0.0233 ± 0.0073 disc 827; skip_all_slot: -0.0274 ± 0.0085 disc 1166; skip_all_slot_cap1: -0.0105 ± 0.0037 disc 1162; skip_net_slot: -0.0279 ± 0.0085 disc 1203
- twap, second_half: n 900, coins 900, base +0.1155 ± 0.0171 win 0.56; overlays: base_protect: +0.0241 ± 0.0079 disc 717; skip_price_only: -0.0391 ± 0.0112 disc 448; skip_all_slot: -0.0460 ± 0.0124 disc 597; skip_all_slot_cap1: -0.0181 ± 0.0056 disc 594; skip_net_slot: -0.0490 ± 0.0124 disc 618
- twap, pre_v1: n 577, coins 577, base +0.0984 ± 0.0202 win 0.55; overlays: base_protect: -0.0023 ± 0.0084 disc 349; skip_price_only: -0.0047 ± 0.0074 disc 238; skip_all_slot: -0.0054 ± 0.0093 disc 358; skip_all_slot_cap1: -0.0007 ± 0.0044 disc 357; skip_net_slot: -0.0062 ± 0.0095 disc 367
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.36/0.65, skip_all_slot_cap1 0.08/0.65

## deployed · lane C · 2.0 SOL

Base tie set: **hold5, hold6, hold7** (leader hold6). 
flip +0.1045; leader +0.1527; flip − leader -0.0482 ± 0.0062 (discordant 1664).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| hold6 | +0.1527 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.1504 | -0.0023 ± 0.0025 | yes |
| hold7 | +0.1479 | -0.0047 ± 0.0026 | yes |
| 40late | +0.1321 | -0.0205 ± 0.0042 |  |
| late60 | +0.1316 | -0.0211 ± 0.0049 |  |
| quick35_t1 | +0.1297 | -0.0230 ± 0.0038 |  |
| quick40_t1 | +0.1241 | -0.0286 ± 0.0041 |  |
| dump_twap | +0.1180 | -0.0347 ± 0.0054 |  |
| twap | +0.1167 | -0.0359 ± 0.0064 |  |
| quick35_t0 | +0.1166 | -0.0361 ± 0.0039 |  |
| 20x5 | +0.1152 | -0.0374 ± 0.0072 |  |
| dump_h30 | +0.1132 | -0.0395 ± 0.0065 |  |
| 35_60 | +0.1116 | -0.0411 ± 0.0042 |  |
| quick40_t0 | +0.1091 | -0.0435 ± 0.0042 |  |
| flip | +0.1045 | -0.0482 ± 0.0062 |  |
| 40_30 | +0.1025 | -0.0501 ± 0.0050 |  |
| 17x5_15 | +0.1025 | -0.0502 ± 0.0084 |  |
| 35_30_30 | +0.1008 | -0.0518 ± 0.0057 |  |

- hold6, all: n 1799, coins 1799, base +0.1527 ± 0.0157 win 0.69; overlays: base_protect: -0.0001 ± 0.0017 disc 229; skip_price_only: -0.0085 ± 0.0031 disc 148; skip_all_slot: -0.0128 ± 0.0036 disc 389; skip_all_slot_cap1: +0.0008 ± 0.0015 disc 361; skip_net_slot: -0.0140 ± 0.0040 disc 473
- hold6, second_half: n 900, coins 900, base +0.1650 ± 0.0153 win 0.72; overlays: base_protect: +0.0030 ± 0.0024 disc 113; skip_price_only: -0.0112 ± 0.0052 disc 78; skip_all_slot: -0.0174 ± 0.0053 disc 194; skip_all_slot_cap1: +0.0007 ± 0.0022 disc 179; skip_net_slot: -0.0189 ± 0.0056 disc 219
- hold6, pre_v1: n 577, coins 577, base +0.1222 ± 0.0207 win 0.63; overlays: base_protect: -0.0054 ± 0.0030 disc 89; skip_price_only: -0.0010 ± 0.0048 disc 41; skip_all_slot: -0.0048 ± 0.0053 disc 121; skip_all_slot_cap1: +0.0006 ± 0.0025 disc 112; skip_net_slot: -0.0044 ± 0.0057 disc 153
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.27, skip_all_slot_cap1 0.00/0.27
- flip, all: n 1799, coins 1799, base +0.1045 ± 0.0067 win 0.83; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0028 ± 0.0064 disc 298; skip_all_slot: +0.0035 ± 0.0076 disc 596; skip_all_slot_cap1: +0.0051 ± 0.0019 disc 500; skip_net_slot: +0.0055 ± 0.0076 disc 643
- flip, second_half: n 900, coins 900, base +0.1077 ± 0.0087 win 0.84; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0088 ± 0.0062 disc 138; skip_all_slot: -0.0038 ± 0.0086 disc 274; skip_all_slot_cap1: +0.0052 ± 0.0026 disc 232; skip_net_slot: -0.0026 ± 0.0083 disc 297
- flip, pre_v1: n 577, coins 577, base +0.0979 ± 0.0094 win 0.81; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0049 ± 0.0128 disc 98; skip_all_slot: +0.0067 ± 0.0149 disc 199; skip_all_slot_cap1: +0.0043 ± 0.0038 disc 168; skip_net_slot: +0.0100 ± 0.0156 disc 213
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.05/0.52, skip_all_slot_cap1 0.00/0.52
- hold5, all: n 1799, coins 1799, base +0.1504 ± 0.0138 win 0.73; overlays: base_protect: +0.0006 ± 0.0011 disc 129; skip_price_only: -0.0077 ± 0.0036 disc 143; skip_all_slot: -0.0097 ± 0.0038 disc 353; skip_all_slot_cap1: +0.0031 ± 0.0017 disc 320; skip_net_slot: -0.0107 ± 0.0042 disc 420
- hold5, second_half: n 900, coins 900, base +0.1612 ± 0.0149 win 0.75; overlays: base_protect: +0.0032 ± 0.0015 disc 59; skip_price_only: -0.0160 ± 0.0038 disc 73; skip_all_slot: -0.0142 ± 0.0052 disc 163; skip_all_slot_cap1: +0.0033 ± 0.0021 disc 144; skip_net_slot: -0.0158 ± 0.0057 disc 197
- hold5, pre_v1: n 577, coins 577, base +0.1205 ± 0.0199 win 0.66; overlays: base_protect: -0.0040 ± 0.0023 disc 54; skip_price_only: -0.0040 ± 0.0060 disc 47; skip_all_slot: -0.0091 ± 0.0063 disc 116; skip_all_slot_cap1: +0.0033 ± 0.0027 disc 106; skip_net_slot: -0.0116 ± 0.0067 disc 138
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.24, skip_all_slot_cap1 0.00/0.24
- twap, all: n 1799, coins 1799, base +0.1167 ± 0.0150 win 0.57; overlays: base_protect: +0.0088 ± 0.0052 disc 1259; skip_price_only: -0.0231 ± 0.0070 disc 827; skip_all_slot: -0.0274 ± 0.0081 disc 1166; skip_all_slot_cap1: -0.0103 ± 0.0036 disc 1162; skip_net_slot: -0.0280 ± 0.0081 disc 1203
- twap, second_half: n 900, coins 900, base +0.1113 ± 0.0163 win 0.56; overlays: base_protect: +0.0222 ± 0.0075 disc 717; skip_price_only: -0.0384 ± 0.0107 disc 448; skip_all_slot: -0.0454 ± 0.0118 disc 597; skip_all_slot_cap1: -0.0176 ± 0.0054 disc 594; skip_net_slot: -0.0483 ± 0.0118 disc 618
- twap, pre_v1: n 577, coins 577, base +0.0953 ± 0.0192 win 0.55; overlays: base_protect: -0.0032 ± 0.0080 disc 349; skip_price_only: -0.0052 ± 0.0070 disc 238; skip_all_slot: -0.0061 ± 0.0088 disc 358; skip_all_slot_cap1: -0.0008 ± 0.0042 disc 357; skip_net_slot: -0.0069 ± 0.0090 disc 367
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.36/0.65, skip_all_slot_cap1 0.08/0.65

## deployed · lane C · 3.0 SOL

Base tie set: **hold5, hold6, hold7** (leader hold6). 
flip +0.0995; leader +0.1451; flip − leader -0.0455 ± 0.0059 (discordant 1664).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| hold6 | +0.1451 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.1430 | -0.0021 ± 0.0024 | yes |
| hold7 | +0.1405 | -0.0046 ± 0.0024 | yes |
| 40late | +0.1256 | -0.0195 ± 0.0040 |  |
| late60 | +0.1248 | -0.0203 ± 0.0047 |  |
| quick35_t1 | +0.1236 | -0.0215 ± 0.0037 |  |
| quick40_t1 | +0.1183 | -0.0268 ± 0.0039 |  |
| dump_twap | +0.1118 | -0.0332 ± 0.0052 |  |
| quick35_t0 | +0.1112 | -0.0338 ± 0.0037 |  |
| twap | +0.1107 | -0.0344 ± 0.0061 |  |
| 20x5 | +0.1090 | -0.0361 ± 0.0069 |  |
| dump_h30 | +0.1067 | -0.0384 ± 0.0062 |  |
| 35_60 | +0.1065 | -0.0385 ± 0.0040 |  |
| quick40_t0 | +0.1041 | -0.0410 ± 0.0040 |  |
| flip | +0.0995 | -0.0455 ± 0.0059 |  |
| 40_30 | +0.0978 | -0.0473 ± 0.0048 |  |
| 17x5_15 | +0.0966 | -0.0485 ± 0.0080 |  |
| 35_30_30 | +0.0961 | -0.0490 ± 0.0054 |  |

- hold6, all: n 1799, coins 1799, base +0.1451 ± 0.0150 win 0.69; overlays: base_protect: -0.0001 ± 0.0016 disc 229; skip_price_only: -0.0082 ± 0.0029 disc 148; skip_all_slot: -0.0123 ± 0.0034 disc 389; skip_all_slot_cap1: +0.0008 ± 0.0014 disc 361; skip_net_slot: -0.0135 ± 0.0038 disc 473
- hold6, second_half: n 900, coins 900, base +0.1569 ± 0.0146 win 0.72; overlays: base_protect: +0.0030 ± 0.0023 disc 113; skip_price_only: -0.0108 ± 0.0049 disc 78; skip_all_slot: -0.0167 ± 0.0051 disc 194; skip_all_slot_cap1: +0.0007 ± 0.0021 disc 179; skip_net_slot: -0.0182 ± 0.0053 disc 219
- hold6, pre_v1: n 577, coins 577, base +0.1159 ± 0.0197 win 0.63; overlays: base_protect: -0.0051 ± 0.0029 disc 89; skip_price_only: -0.0012 ± 0.0045 disc 41; skip_all_slot: -0.0048 ± 0.0050 disc 121; skip_all_slot_cap1: +0.0006 ± 0.0023 disc 112; skip_net_slot: -0.0044 ± 0.0053 disc 153
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.27, skip_all_slot_cap1 0.00/0.27
- flip, all: n 1799, coins 1799, base +0.0995 ± 0.0064 win 0.82; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0031 ± 0.0060 disc 298; skip_all_slot: +0.0028 ± 0.0071 disc 596; skip_all_slot_cap1: +0.0049 ± 0.0018 disc 500; skip_net_slot: +0.0046 ± 0.0071 disc 643
- flip, second_half: n 900, coins 900, base +0.1028 ± 0.0084 win 0.84; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0088 ± 0.0058 disc 138; skip_all_slot: -0.0041 ± 0.0080 disc 274; skip_all_slot_cap1: +0.0049 ± 0.0025 disc 232; skip_net_slot: -0.0030 ± 0.0078 disc 297
- flip, pre_v1: n 577, coins 577, base +0.0932 ± 0.0090 win 0.80; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0052 ± 0.0120 disc 98; skip_all_slot: +0.0058 ± 0.0140 disc 199; skip_all_slot_cap1: +0.0041 ± 0.0036 disc 168; skip_net_slot: +0.0089 ± 0.0147 disc 213
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.05/0.52, skip_all_slot_cap1 0.00/0.52
- hold5, all: n 1799, coins 1799, base +0.1430 ± 0.0132 win 0.73; overlays: base_protect: +0.0006 ± 0.0011 disc 129; skip_price_only: -0.0075 ± 0.0034 disc 143; skip_all_slot: -0.0094 ± 0.0036 disc 353; skip_all_slot_cap1: +0.0029 ± 0.0016 disc 320; skip_net_slot: -0.0105 ± 0.0039 disc 420
- hold5, second_half: n 900, coins 900, base +0.1534 ± 0.0142 win 0.75; overlays: base_protect: +0.0031 ± 0.0015 disc 59; skip_price_only: -0.0153 ± 0.0036 disc 73; skip_all_slot: -0.0137 ± 0.0049 disc 163; skip_all_slot_cap1: +0.0031 ± 0.0020 disc 144; skip_net_slot: -0.0152 ± 0.0053 disc 197
- hold5, pre_v1: n 577, coins 577, base +0.1144 ± 0.0190 win 0.66; overlays: base_protect: -0.0038 ± 0.0022 disc 54; skip_price_only: -0.0040 ± 0.0056 disc 47; skip_all_slot: -0.0089 ± 0.0059 disc 116; skip_all_slot_cap1: +0.0032 ± 0.0026 disc 106; skip_net_slot: -0.0113 ± 0.0063 disc 138
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.24, skip_all_slot_cap1 0.00/0.24
- twap, all: n 1799, coins 1799, base +0.1107 ± 0.0143 win 0.57; overlays: base_protect: +0.0084 ± 0.0050 disc 1259; skip_price_only: -0.0227 ± 0.0067 disc 827; skip_all_slot: -0.0271 ± 0.0078 disc 1166; skip_all_slot_cap1: -0.0101 ± 0.0034 disc 1162; skip_net_slot: -0.0277 ± 0.0078 disc 1203
- twap, second_half: n 900, coins 900, base +0.1054 ± 0.0156 win 0.56; overlays: base_protect: +0.0213 ± 0.0073 disc 717; skip_price_only: -0.0375 ± 0.0102 disc 448; skip_all_slot: -0.0445 ± 0.0113 disc 597; skip_all_slot_cap1: -0.0172 ± 0.0052 disc 594; skip_net_slot: -0.0473 ± 0.0113 disc 618
- twap, pre_v1: n 577, coins 577, base +0.0904 ± 0.0183 win 0.55; overlays: base_protect: -0.0032 ± 0.0077 disc 349; skip_price_only: -0.0054 ± 0.0066 disc 238; skip_all_slot: -0.0065 ± 0.0084 disc 358; skip_all_slot_cap1: -0.0010 ± 0.0040 disc 357; skip_net_slot: -0.0073 ± 0.0086 disc 367
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.36/0.65, skip_all_slot_cap1 0.08/0.65

## deployed · lane W · 1.0 SOL

Base tie set: **dump_h30, dump_twap, flip, hold5, hold6, hold7, late60, quick35_t1, quick40_t1** (leader flip). 
flip +0.1031; leader +0.1031; flip − leader -0.0000 ± 0.0000 (discordant None).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| flip | +0.1031 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.1028 | -0.0003 ± 0.0021 | yes |
| hold6 | +0.1028 | -0.0004 ± 0.0022 | yes |
| quick35_t1 | +0.1016 | -0.0015 ± 0.0022 | yes |
| quick40_t1 | +0.1014 | -0.0018 ± 0.0021 | yes |
| hold7 | +0.1012 | -0.0019 ± 0.0025 | yes |
| late60 | +0.0989 | -0.0042 ± 0.0037 | yes |
| 40late | +0.0959 | -0.0072 ± 0.0036 |  |
| dump_twap | +0.0956 | -0.0075 ± 0.0042 | yes |
| dump_h30 | +0.0954 | -0.0077 ± 0.0046 | yes |
| quick35_t0 | +0.0932 | -0.0099 ± 0.0022 |  |
| quick40_t0 | +0.0917 | -0.0114 ± 0.0022 |  |
| 35_60 | +0.0916 | -0.0115 ± 0.0024 |  |
| 20x5 | +0.0914 | -0.0117 ± 0.0053 |  |
| twap | +0.0912 | -0.0119 ± 0.0050 |  |
| 40_30 | +0.0897 | -0.0135 ± 0.0027 |  |
| 17x5_15 | +0.0876 | -0.0155 ± 0.0064 |  |
| 35_30_30 | +0.0866 | -0.0165 ± 0.0034 |  |

- flip, all: n 7227, coins 2901, base +0.1031 ± 0.0066 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0010 ± 0.0029 disc 702; skip_all_slot: -0.0022 ± 0.0043 disc 2760; skip_all_slot_cap1: +0.0017 ± 0.0009 disc 2612; skip_net_slot: -0.0026 ± 0.0044 disc 2825
- flip, second_half: n 3614, coins 1453, base +0.1114 ± 0.0074 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0003 ± 0.0050 disc 390; skip_all_slot: +0.0011 ± 0.0079 disc 1401; skip_all_slot_cap1: +0.0023 ± 0.0012 disc 1311; skip_net_slot: +0.0004 ± 0.0080 disc 1436
- flip, pre_v1: n 2351, coins 1000, base +0.0935 ± 0.0070 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0042 ± 0.0032 disc 208; skip_all_slot: -0.0082 ± 0.0040 disc 848; skip_all_slot_cap1: +0.0014 ± 0.0016 disc 802; skip_net_slot: -0.0089 ± 0.0041 disc 866
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.54, skip_all_slot_cap1 0.00/0.54
- flip, all: n 7227, coins 2901, base +0.1031 ± 0.0066 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0010 ± 0.0029 disc 702; skip_all_slot: -0.0022 ± 0.0043 disc 2760; skip_all_slot_cap1: +0.0017 ± 0.0009 disc 2612; skip_net_slot: -0.0026 ± 0.0044 disc 2825
- flip, second_half: n 3614, coins 1453, base +0.1114 ± 0.0074 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0003 ± 0.0050 disc 390; skip_all_slot: +0.0011 ± 0.0079 disc 1401; skip_all_slot_cap1: +0.0023 ± 0.0012 disc 1311; skip_net_slot: +0.0004 ± 0.0080 disc 1436
- flip, pre_v1: n 2351, coins 1000, base +0.0935 ± 0.0070 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0042 ± 0.0032 disc 208; skip_all_slot: -0.0082 ± 0.0040 disc 848; skip_all_slot_cap1: +0.0014 ± 0.0016 disc 802; skip_net_slot: -0.0089 ± 0.0041 disc 866
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.54, skip_all_slot_cap1 0.00/0.54
- hold5, all: n 7227, coins 2901, base +0.1028 ± 0.0067 win 0.73; overlays: base_protect: -0.0003 ± 0.0006 disc 667; skip_price_only: +0.0008 ± 0.0018 disc 272; skip_all_slot: +0.0006 ± 0.0022 disc 1502; skip_all_slot_cap1: +0.0010 ± 0.0005 disc 1453; skip_net_slot: +0.0001 ± 0.0022 disc 1565
- hold5, second_half: n 3614, coins 1453, base +0.1102 ± 0.0079 win 0.72; overlays: base_protect: -0.0000 ± 0.0010 disc 386; skip_price_only: +0.0003 ± 0.0026 disc 154; skip_all_slot: +0.0014 ± 0.0032 disc 739; skip_all_slot_cap1: +0.0021 ± 0.0007 disc 712; skip_net_slot: +0.0012 ± 0.0032 disc 777
- hold5, pre_v1: n 2351, coins 1000, base +0.0933 ± 0.0071 win 0.74; overlays: base_protect: +0.0005 ± 0.0008 disc 184; skip_price_only: +0.0000 ± 0.0014 disc 81; skip_all_slot: -0.0019 ± 0.0019 disc 472; skip_all_slot_cap1: -0.0004 ± 0.0008 disc 459; skip_net_slot: -0.0031 ± 0.0022 disc 490
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.29, skip_all_slot_cap1 0.00/0.29
- twap, all: n 7227, coins 2901, base +0.0912 ± 0.0083 win 0.62; overlays: base_protect: +0.0039 ± 0.0028 disc 3250; skip_price_only: -0.0102 ± 0.0035 disc 3356; skip_all_slot: -0.0098 ± 0.0048 disc 5321; skip_all_slot_cap1: -0.0022 ± 0.0020 disc 5288; skip_net_slot: -0.0101 ± 0.0049 disc 5337
- twap, second_half: n 3614, coins 1453, base +0.0976 ± 0.0119 win 0.61; overlays: base_protect: +0.0090 ± 0.0039 disc 1714; skip_price_only: -0.0133 ± 0.0053 disc 1759; skip_all_slot: -0.0169 ± 0.0073 disc 2671; skip_all_slot_cap1: -0.0038 ± 0.0032 disc 2652; skip_net_slot: -0.0177 ± 0.0075 disc 2677
- twap, pre_v1: n 2351, coins 1000, base +0.0746 ± 0.0104 win 0.61; overlays: base_protect: +0.0019 ± 0.0038 disc 1052; skip_price_only: -0.0106 ± 0.0043 disc 1028; skip_all_slot: -0.0075 ± 0.0058 disc 1694; skip_all_slot_cap1: -0.0016 ± 0.0023 disc 1682; skip_net_slot: -0.0072 ± 0.0059 disc 1702
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.45/0.74, skip_all_slot_cap1 0.10/0.74

## deployed · lane W · 2.0 SOL

Base tie set: **20x5, 40late, dump_h30, dump_twap, flip, hold5, hold6, hold7, late60, quick35_t1, quick40_t1** (leader flip). 
flip +0.0994; leader +0.0994; flip − leader -0.0000 ± 0.0000 (discordant None).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| flip | +0.0994 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.0990 | -0.0004 ± 0.0020 | yes |
| hold6 | +0.0989 | -0.0005 ± 0.0022 | yes |
| quick35_t1 | +0.0983 | -0.0011 ± 0.0021 | yes |
| quick40_t1 | +0.0980 | -0.0013 ± 0.0021 | yes |
| hold7 | +0.0973 | -0.0020 ± 0.0024 | yes |
| late60 | +0.0954 | -0.0040 ± 0.0036 | yes |
| 40late | +0.0935 | -0.0059 ± 0.0034 | yes |
| dump_twap | +0.0926 | -0.0068 ± 0.0040 | yes |
| dump_h30 | +0.0919 | -0.0075 ± 0.0044 | yes |
| quick35_t0 | +0.0903 | -0.0091 ± 0.0021 |  |
| twap | +0.0896 | -0.0098 ± 0.0048 |  |
| 20x5 | +0.0892 | -0.0102 ± 0.0051 | yes |
| 35_60 | +0.0892 | -0.0102 ± 0.0023 |  |
| quick40_t0 | +0.0889 | -0.0105 ± 0.0021 |  |
| 40_30 | +0.0873 | -0.0121 ± 0.0026 |  |
| 17x5_15 | +0.0857 | -0.0137 ± 0.0061 |  |
| 35_30_30 | +0.0847 | -0.0147 ± 0.0033 |  |

- flip, all: n 7227, coins 2901, base +0.0994 ± 0.0064 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0012 ± 0.0027 disc 702; skip_all_slot: -0.0025 ± 0.0040 disc 2760; skip_all_slot_cap1: +0.0016 ± 0.0008 disc 2611; skip_net_slot: -0.0029 ± 0.0041 disc 2825
- flip, second_half: n 3614, coins 1453, base +0.1074 ± 0.0071 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0006 ± 0.0047 disc 390; skip_all_slot: +0.0005 ± 0.0073 disc 1401; skip_all_slot_cap1: +0.0022 ± 0.0012 disc 1310; skip_net_slot: -0.0002 ± 0.0074 disc 1436
- flip, pre_v1: n 2351, coins 1000, base +0.0901 ± 0.0067 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0042 ± 0.0030 disc 208; skip_all_slot: -0.0080 ± 0.0038 disc 848; skip_all_slot_cap1: +0.0013 ± 0.0015 disc 802; skip_net_slot: -0.0087 ± 0.0039 disc 866
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.54, skip_all_slot_cap1 0.00/0.54
- flip, all: n 7227, coins 2901, base +0.0994 ± 0.0064 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0012 ± 0.0027 disc 702; skip_all_slot: -0.0025 ± 0.0040 disc 2760; skip_all_slot_cap1: +0.0016 ± 0.0008 disc 2611; skip_net_slot: -0.0029 ± 0.0041 disc 2825
- flip, second_half: n 3614, coins 1453, base +0.1074 ± 0.0071 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0006 ± 0.0047 disc 390; skip_all_slot: +0.0005 ± 0.0073 disc 1401; skip_all_slot_cap1: +0.0022 ± 0.0012 disc 1310; skip_net_slot: -0.0002 ± 0.0074 disc 1436
- flip, pre_v1: n 2351, coins 1000, base +0.0901 ± 0.0067 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0042 ± 0.0030 disc 208; skip_all_slot: -0.0080 ± 0.0038 disc 848; skip_all_slot_cap1: +0.0013 ± 0.0015 disc 802; skip_net_slot: -0.0087 ± 0.0039 disc 866
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.54, skip_all_slot_cap1 0.00/0.54
- hold5, all: n 7227, coins 2901, base +0.0990 ± 0.0064 win 0.73; overlays: base_protect: -0.0003 ± 0.0006 disc 667; skip_price_only: +0.0007 ± 0.0017 disc 272; skip_all_slot: +0.0004 ± 0.0020 disc 1502; skip_all_slot_cap1: +0.0009 ± 0.0005 disc 1453; skip_net_slot: -0.0001 ± 0.0021 disc 1565
- hold5, second_half: n 3614, coins 1453, base +0.1060 ± 0.0076 win 0.72; overlays: base_protect: -0.0000 ± 0.0009 disc 386; skip_price_only: +0.0002 ± 0.0024 disc 154; skip_all_slot: +0.0012 ± 0.0030 disc 739; skip_all_slot_cap1: +0.0020 ± 0.0007 disc 712; skip_net_slot: +0.0010 ± 0.0030 disc 777
- hold5, pre_v1: n 2351, coins 1000, base +0.0900 ± 0.0069 win 0.74; overlays: base_protect: +0.0005 ± 0.0008 disc 184; skip_price_only: +0.0000 ± 0.0014 disc 81; skip_all_slot: -0.0019 ± 0.0019 disc 472; skip_all_slot_cap1: -0.0004 ± 0.0008 disc 459; skip_net_slot: -0.0030 ± 0.0021 disc 490
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.29, skip_all_slot_cap1 0.00/0.29
- twap, all: n 7227, coins 2901, base +0.0896 ± 0.0080 win 0.63; overlays: base_protect: +0.0032 ± 0.0027 disc 3250; skip_price_only: -0.0104 ± 0.0033 disc 3356; skip_all_slot: -0.0105 ± 0.0046 disc 5321; skip_all_slot_cap1: -0.0024 ± 0.0019 disc 5288; skip_net_slot: -0.0108 ± 0.0047 disc 5337
- twap, second_half: n 3614, coins 1453, base +0.0955 ± 0.0114 win 0.62; overlays: base_protect: +0.0082 ± 0.0038 disc 1714; skip_price_only: -0.0135 ± 0.0051 disc 1759; skip_all_slot: -0.0174 ± 0.0070 disc 2671; skip_all_slot_cap1: -0.0040 ± 0.0030 disc 2652; skip_net_slot: -0.0182 ± 0.0071 disc 2677
- twap, pre_v1: n 2351, coins 1000, base +0.0738 ± 0.0100 win 0.62; overlays: base_protect: +0.0013 ± 0.0037 disc 1052; skip_price_only: -0.0107 ± 0.0041 disc 1028; skip_all_slot: -0.0080 ± 0.0055 disc 1694; skip_all_slot_cap1: -0.0017 ± 0.0023 disc 1682; skip_net_slot: -0.0078 ± 0.0057 disc 1702
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.45/0.74, skip_all_slot_cap1 0.10/0.74

## deployed · lane W · 3.0 SOL

Base tie set: **40late, dump_h30, dump_twap, flip, hold5, hold6, hold7, late60, quick35_t1, quick40_t1, twap** (leader flip). 
flip +0.0953; leader +0.0953; flip − leader -0.0000 ± 0.0000 (discordant None).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| flip | +0.0953 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.0948 | -0.0004 ± 0.0019 | yes |
| hold6 | +0.0947 | -0.0006 ± 0.0021 | yes |
| quick35_t1 | +0.0943 | -0.0010 ± 0.0020 | yes |
| quick40_t1 | +0.0940 | -0.0012 ± 0.0020 | yes |
| hold7 | +0.0931 | -0.0021 ± 0.0023 | yes |
| late60 | +0.0912 | -0.0041 ± 0.0034 | yes |
| 40late | +0.0898 | -0.0055 ± 0.0033 | yes |
| dump_twap | +0.0883 | -0.0069 ± 0.0038 | yes |
| dump_h30 | +0.0872 | -0.0081 ± 0.0042 | yes |
| quick35_t0 | +0.0866 | -0.0087 ± 0.0021 |  |
| twap | +0.0860 | -0.0092 ± 0.0047 | yes |
| 35_60 | +0.0857 | -0.0096 ± 0.0022 |  |
| 20x5 | +0.0854 | -0.0099 ± 0.0049 |  |
| quick40_t0 | +0.0853 | -0.0100 ± 0.0020 |  |
| 40_30 | +0.0838 | -0.0114 ± 0.0025 |  |
| 17x5_15 | +0.0819 | -0.0133 ± 0.0058 |  |
| 35_30_30 | +0.0813 | -0.0139 ± 0.0032 |  |

- flip, all: n 7227, coins 2901, base +0.0953 ± 0.0061 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0014 ± 0.0025 disc 702; skip_all_slot: -0.0028 ± 0.0037 disc 2760; skip_all_slot_cap1: +0.0015 ± 0.0008 disc 2611; skip_net_slot: -0.0031 ± 0.0038 disc 2825
- flip, second_half: n 3614, coins 1453, base +0.1030 ± 0.0069 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0009 ± 0.0044 disc 390; skip_all_slot: +0.0000 ± 0.0068 disc 1401; skip_all_slot_cap1: +0.0021 ± 0.0011 disc 1310; skip_net_slot: -0.0007 ± 0.0068 disc 1436
- flip, pre_v1: n 2351, coins 1000, base +0.0863 ± 0.0065 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0041 ± 0.0029 disc 208; skip_all_slot: -0.0079 ± 0.0037 disc 848; skip_all_slot_cap1: +0.0013 ± 0.0015 disc 802; skip_net_slot: -0.0085 ± 0.0037 disc 866
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.54, skip_all_slot_cap1 0.00/0.54
- flip, all: n 7227, coins 2901, base +0.0953 ± 0.0061 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0014 ± 0.0025 disc 702; skip_all_slot: -0.0028 ± 0.0037 disc 2760; skip_all_slot_cap1: +0.0015 ± 0.0008 disc 2611; skip_net_slot: -0.0031 ± 0.0038 disc 2825
- flip, second_half: n 3614, coins 1453, base +0.1030 ± 0.0069 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0009 ± 0.0044 disc 390; skip_all_slot: +0.0000 ± 0.0068 disc 1401; skip_all_slot_cap1: +0.0021 ± 0.0011 disc 1310; skip_net_slot: -0.0007 ± 0.0068 disc 1436
- flip, pre_v1: n 2351, coins 1000, base +0.0863 ± 0.0065 win 0.77; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0041 ± 0.0029 disc 208; skip_all_slot: -0.0079 ± 0.0037 disc 848; skip_all_slot_cap1: +0.0013 ± 0.0015 disc 802; skip_net_slot: -0.0085 ± 0.0037 disc 866
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.54, skip_all_slot_cap1 0.00/0.54
- hold5, all: n 7227, coins 2901, base +0.0948 ± 0.0062 win 0.73; overlays: base_protect: -0.0003 ± 0.0006 disc 667; skip_price_only: +0.0006 ± 0.0016 disc 272; skip_all_slot: +0.0003 ± 0.0019 disc 1502; skip_all_slot_cap1: +0.0009 ± 0.0005 disc 1453; skip_net_slot: -0.0002 ± 0.0020 disc 1565
- hold5, second_half: n 3614, coins 1453, base +0.1015 ± 0.0073 win 0.72; overlays: base_protect: +0.0000 ± 0.0009 disc 386; skip_price_only: +0.0001 ± 0.0022 disc 154; skip_all_slot: +0.0010 ± 0.0028 disc 739; skip_all_slot_cap1: +0.0019 ± 0.0007 disc 712; skip_net_slot: +0.0008 ± 0.0028 disc 777
- hold5, pre_v1: n 2351, coins 1000, base +0.0862 ± 0.0066 win 0.74; overlays: base_protect: +0.0005 ± 0.0007 disc 184; skip_price_only: +0.0000 ± 0.0013 disc 81; skip_all_slot: -0.0018 ± 0.0018 disc 472; skip_all_slot_cap1: -0.0003 ± 0.0008 disc 459; skip_net_slot: -0.0029 ± 0.0020 disc 490
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.29, skip_all_slot_cap1 0.00/0.29
- twap, all: n 7227, coins 2901, base +0.0860 ± 0.0077 win 0.63; overlays: base_protect: +0.0030 ± 0.0026 disc 3250; skip_price_only: -0.0104 ± 0.0032 disc 3356; skip_all_slot: -0.0108 ± 0.0044 disc 5321; skip_all_slot_cap1: -0.0026 ± 0.0018 disc 5288; skip_net_slot: -0.0111 ± 0.0045 disc 5337
- twap, second_half: n 3614, coins 1453, base +0.0915 ± 0.0110 win 0.62; overlays: base_protect: +0.0079 ± 0.0037 disc 1714; skip_price_only: -0.0134 ± 0.0049 disc 1759; skip_all_slot: -0.0175 ± 0.0067 disc 2671; skip_all_slot_cap1: -0.0041 ± 0.0029 disc 2652; skip_net_slot: -0.0183 ± 0.0068 disc 2677
- twap, pre_v1: n 2351, coins 1000, base +0.0709 ± 0.0096 win 0.62; overlays: base_protect: +0.0012 ± 0.0035 disc 1052; skip_price_only: -0.0106 ± 0.0040 disc 1028; skip_all_slot: -0.0083 ± 0.0053 disc 1694; skip_all_slot_cap1: -0.0019 ± 0.0022 disc 1682; skip_net_slot: -0.0080 ± 0.0054 disc 1702
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.45/0.74, skip_all_slot_cap1 0.10/0.74

## split · lane C · 1.0 SOL

Base tie set: **hold5, hold6** (leader hold5). 
flip +0.0513; leader +0.0857; flip − leader -0.0343 ± 0.0041 (discordant 1548).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| hold5 | +0.0857 | -0.0000 ± 0.0000 | yes |
| hold6 | +0.0846 | -0.0011 ± 0.0020 | yes |
| hold7 | +0.0794 | -0.0063 ± 0.0028 |  |
| quick35_t1 | +0.0674 | -0.0183 ± 0.0032 |  |
| dump_twap | +0.0648 | -0.0208 ± 0.0044 |  |
| late60 | +0.0642 | -0.0215 ± 0.0043 |  |
| quick40_t1 | +0.0635 | -0.0222 ± 0.0033 |  |
| dump_h30 | +0.0630 | -0.0226 ± 0.0053 |  |
| quick35_t0 | +0.0595 | -0.0261 ± 0.0033 |  |
| 40late | +0.0587 | -0.0270 ± 0.0039 |  |
| 35_60 | +0.0545 | -0.0311 ± 0.0034 |  |
| quick40_t0 | +0.0545 | -0.0312 ± 0.0033 |  |
| flip | +0.0513 | -0.0343 ± 0.0041 |  |
| 40_30 | +0.0414 | -0.0443 ± 0.0039 |  |
| twap | +0.0400 | -0.0456 ± 0.0057 |  |
| 20x5 | +0.0364 | -0.0493 ± 0.0063 |  |
| 35_30_30 | +0.0354 | -0.0503 ± 0.0047 |  |
| 17x5_15 | +0.0208 | -0.0649 ± 0.0073 |  |

- hold5, all: n 2205, coins 2205, base +0.0857 ± 0.0118 win 0.54; overlays: base_protect: +0.0014 ± 0.0010 disc 126; skip_price_only: -0.0076 ± 0.0023 disc 120; skip_all_slot: -0.0086 ± 0.0028 disc 291; skip_all_slot_cap1: +0.0016 ± 0.0011 disc 261; skip_net_slot: -0.0082 ± 0.0030 disc 349
- hold5, second_half: n 1103, coins 1103, base +0.0893 ± 0.0146 win 0.54; overlays: base_protect: +0.0019 ± 0.0010 disc 62; skip_price_only: -0.0101 ± 0.0026 disc 49; skip_all_slot: -0.0136 ± 0.0029 disc 124; skip_all_slot_cap1: +0.0008 ± 0.0016 disc 112; skip_net_slot: -0.0137 ± 0.0032 disc 154
- hold5, pre_v1: n 331, coins 331, base +0.0465 ± 0.0126 win 0.47; overlays: base_protect: -0.0016 ± 0.0026 (prov) disc 17; skip_price_only: -0.0049 ± 0.0025 (prov) disc 15; skip_all_slot: -0.0055 ± 0.0031 disc 40; skip_all_slot_cap1: +0.0006 ± 0.0014 disc 37; skip_net_slot: -0.0070 ± 0.0038 disc 50
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.00/0.17, skip_all_slot_cap1 0.00/0.17
- flip, all: n 2205, coins 2205, base +0.0513 ± 0.0079 win 0.56; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0005 ± 0.0039 disc 206; skip_all_slot: +0.0028 ± 0.0049 disc 434; skip_all_slot_cap1: +0.0039 ± 0.0014 disc 356; skip_net_slot: +0.0047 ± 0.0049 disc 461
- flip, second_half: n 1103, coins 1103, base +0.0599 ± 0.0099 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0010 ± 0.0051 disc 107; skip_all_slot: +0.0035 ± 0.0071 disc 209; skip_all_slot_cap1: +0.0050 ± 0.0019 disc 172; skip_net_slot: +0.0033 ± 0.0068 disc 221
- flip, pre_v1: n 331, coins 331, base +0.0322 ± 0.0081 win 0.48; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0069 ± 0.0042 (prov) disc 21; skip_all_slot: +0.0042 ± 0.0092 disc 52; skip_all_slot_cap1: +0.0017 ± 0.0017 disc 42; skip_net_slot: +0.0112 ± 0.0121 disc 53
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.41, skip_all_slot_cap1 0.00/0.41
- hold5, all: n 2205, coins 2205, base +0.0857 ± 0.0118 win 0.54; overlays: base_protect: +0.0014 ± 0.0010 disc 126; skip_price_only: -0.0076 ± 0.0023 disc 120; skip_all_slot: -0.0086 ± 0.0028 disc 291; skip_all_slot_cap1: +0.0016 ± 0.0011 disc 261; skip_net_slot: -0.0082 ± 0.0030 disc 349
- hold5, second_half: n 1103, coins 1103, base +0.0893 ± 0.0146 win 0.54; overlays: base_protect: +0.0019 ± 0.0010 disc 62; skip_price_only: -0.0101 ± 0.0026 disc 49; skip_all_slot: -0.0136 ± 0.0029 disc 124; skip_all_slot_cap1: +0.0008 ± 0.0016 disc 112; skip_net_slot: -0.0137 ± 0.0032 disc 154
- hold5, pre_v1: n 331, coins 331, base +0.0465 ± 0.0126 win 0.47; overlays: base_protect: -0.0016 ± 0.0026 (prov) disc 17; skip_price_only: -0.0049 ± 0.0025 (prov) disc 15; skip_all_slot: -0.0055 ± 0.0031 disc 40; skip_all_slot_cap1: +0.0006 ± 0.0014 disc 37; skip_net_slot: -0.0070 ± 0.0038 disc 50
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.00/0.17, skip_all_slot_cap1 0.00/0.17
- twap, all: n 2205, coins 2205, base +0.0400 ± 0.0130 win 0.43; overlays: base_protect: +0.0168 ± 0.0069 disc 1634; skip_price_only: -0.0180 ± 0.0061 disc 818; skip_all_slot: -0.0214 ± 0.0068 disc 1187; skip_all_slot_cap1: -0.0094 ± 0.0030 disc 1176; skip_net_slot: -0.0220 ± 0.0068 disc 1217
- twap, second_half: n 1103, coins 1103, base +0.0385 ± 0.0182 win 0.42; overlays: base_protect: +0.0167 ± 0.0093 disc 904; skip_price_only: -0.0247 ± 0.0103 disc 448; skip_all_slot: -0.0249 ± 0.0114 disc 619; skip_all_slot_cap1: -0.0084 ± 0.0049 disc 612; skip_net_slot: -0.0273 ± 0.0115 disc 634
- twap, pre_v1: n 331, coins 331, base +0.0147 ± 0.0138 win 0.41; overlays: base_protect: +0.0029 ± 0.0093 disc 189; skip_price_only: +0.0092 ± 0.0083 disc 94; skip_all_slot: +0.0078 ± 0.0096 disc 143; skip_all_slot_cap1: +0.0010 ± 0.0037 disc 142; skip_net_slot: +0.0084 ± 0.0099 disc 145
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.29/0.55, skip_all_slot_cap1 0.06/0.55

## split · lane C · 2.0 SOL

Base tie set: **hold5, hold6** (leader hold5). 
flip +0.0491; leader +0.0816; flip − leader -0.0325 ± 0.0039 (discordant 1548).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| hold5 | +0.0816 | -0.0000 ± 0.0000 | yes |
| hold6 | +0.0805 | -0.0011 ± 0.0019 | yes |
| hold7 | +0.0755 | -0.0061 ± 0.0027 |  |
| quick35_t1 | +0.0648 | -0.0169 ± 0.0030 |  |
| dump_twap | +0.0626 | -0.0190 ± 0.0042 |  |
| late60 | +0.0611 | -0.0206 ± 0.0041 |  |
| quick40_t1 | +0.0610 | -0.0206 ± 0.0031 |  |
| dump_h30 | +0.0605 | -0.0211 ± 0.0051 |  |
| quick35_t0 | +0.0573 | -0.0243 ± 0.0031 |  |
| 40late | +0.0568 | -0.0249 ± 0.0037 |  |
| 35_60 | +0.0529 | -0.0287 ± 0.0032 |  |
| quick40_t0 | +0.0525 | -0.0291 ± 0.0032 |  |
| flip | +0.0491 | -0.0325 ± 0.0039 |  |
| 40_30 | +0.0403 | -0.0414 ± 0.0037 |  |
| twap | +0.0393 | -0.0424 ± 0.0054 |  |
| 20x5 | +0.0352 | -0.0464 ± 0.0060 |  |
| 35_30_30 | +0.0347 | -0.0470 ± 0.0045 |  |
| 17x5_15 | +0.0203 | -0.0613 ± 0.0069 |  |

- hold5, all: n 2205, coins 2205, base +0.0816 ± 0.0113 win 0.54; overlays: base_protect: +0.0014 ± 0.0010 disc 126; skip_price_only: -0.0073 ± 0.0021 disc 120; skip_all_slot: -0.0084 ± 0.0027 disc 291; skip_all_slot_cap1: +0.0015 ± 0.0010 disc 261; skip_net_slot: -0.0080 ± 0.0028 disc 349
- hold5, second_half: n 1103, coins 1103, base +0.0852 ± 0.0140 win 0.54; overlays: base_protect: +0.0018 ± 0.0010 disc 62; skip_price_only: -0.0097 ± 0.0025 disc 49; skip_all_slot: -0.0130 ± 0.0027 disc 124; skip_all_slot_cap1: +0.0007 ± 0.0015 disc 112; skip_net_slot: -0.0131 ± 0.0030 disc 154
- hold5, pre_v1: n 331, coins 331, base +0.0442 ± 0.0120 win 0.47; overlays: base_protect: -0.0016 ± 0.0025 (prov) disc 17; skip_price_only: -0.0047 ± 0.0024 (prov) disc 15; skip_all_slot: -0.0053 ± 0.0030 disc 40; skip_all_slot_cap1: +0.0006 ± 0.0013 disc 37; skip_net_slot: -0.0067 ± 0.0037 disc 50
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.00/0.17, skip_all_slot_cap1 0.00/0.17
- flip, all: n 2205, coins 2205, base +0.0491 ± 0.0076 win 0.56; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0007 ± 0.0036 disc 206; skip_all_slot: +0.0023 ± 0.0046 disc 434; skip_all_slot_cap1: +0.0037 ± 0.0013 disc 356; skip_net_slot: +0.0042 ± 0.0046 disc 461
- flip, second_half: n 1103, coins 1103, base +0.0573 ± 0.0095 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0013 ± 0.0047 disc 107; skip_all_slot: +0.0029 ± 0.0067 disc 209; skip_all_slot_cap1: +0.0047 ± 0.0018 disc 172; skip_net_slot: +0.0028 ± 0.0064 disc 221
- flip, pre_v1: n 331, coins 331, base +0.0307 ± 0.0077 win 0.48; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0066 ± 0.0041 (prov) disc 21; skip_all_slot: +0.0038 ± 0.0087 disc 52; skip_all_slot_cap1: +0.0016 ± 0.0016 disc 42; skip_net_slot: +0.0104 ± 0.0114 disc 53
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.41, skip_all_slot_cap1 0.00/0.41
- hold5, all: n 2205, coins 2205, base +0.0816 ± 0.0113 win 0.54; overlays: base_protect: +0.0014 ± 0.0010 disc 126; skip_price_only: -0.0073 ± 0.0021 disc 120; skip_all_slot: -0.0084 ± 0.0027 disc 291; skip_all_slot_cap1: +0.0015 ± 0.0010 disc 261; skip_net_slot: -0.0080 ± 0.0028 disc 349
- hold5, second_half: n 1103, coins 1103, base +0.0852 ± 0.0140 win 0.54; overlays: base_protect: +0.0018 ± 0.0010 disc 62; skip_price_only: -0.0097 ± 0.0025 disc 49; skip_all_slot: -0.0130 ± 0.0027 disc 124; skip_all_slot_cap1: +0.0007 ± 0.0015 disc 112; skip_net_slot: -0.0131 ± 0.0030 disc 154
- hold5, pre_v1: n 331, coins 331, base +0.0442 ± 0.0120 win 0.47; overlays: base_protect: -0.0016 ± 0.0025 (prov) disc 17; skip_price_only: -0.0047 ± 0.0024 (prov) disc 15; skip_all_slot: -0.0053 ± 0.0030 disc 40; skip_all_slot_cap1: +0.0006 ± 0.0013 disc 37; skip_net_slot: -0.0067 ± 0.0037 disc 50
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.00/0.17, skip_all_slot_cap1 0.00/0.17
- twap, all: n 2205, coins 2205, base +0.0393 ± 0.0124 win 0.43; overlays: base_protect: +0.0152 ± 0.0066 disc 1634; skip_price_only: -0.0179 ± 0.0058 disc 818; skip_all_slot: -0.0214 ± 0.0064 disc 1187; skip_all_slot_cap1: -0.0092 ± 0.0029 disc 1176; skip_net_slot: -0.0221 ± 0.0065 disc 1217
- twap, second_half: n 1103, coins 1103, base +0.0377 ± 0.0174 win 0.42; overlays: base_protect: +0.0151 ± 0.0089 disc 904; skip_price_only: -0.0244 ± 0.0099 disc 448; skip_all_slot: -0.0250 ± 0.0108 disc 619; skip_all_slot_cap1: -0.0084 ± 0.0047 disc 612; skip_net_slot: -0.0273 ± 0.0109 disc 634
- twap, pre_v1: n 331, coins 331, base +0.0156 ± 0.0132 win 0.42; overlays: base_protect: +0.0019 ± 0.0089 disc 189; skip_price_only: +0.0082 ± 0.0078 disc 94; skip_all_slot: +0.0067 ± 0.0090 disc 143; skip_all_slot_cap1: +0.0009 ± 0.0035 disc 142; skip_net_slot: +0.0073 ± 0.0094 disc 145
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.29/0.55, skip_all_slot_cap1 0.06/0.55

## split · lane C · 3.0 SOL

Base tie set: **hold5, hold6** (leader hold5). 
flip +0.0465; leader +0.0773; flip − leader -0.0309 ± 0.0037 (discordant 1548).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| hold5 | +0.0773 | -0.0000 ± 0.0000 | yes |
| hold6 | +0.0762 | -0.0012 ± 0.0018 | yes |
| hold7 | +0.0714 | -0.0060 ± 0.0026 |  |
| quick35_t1 | +0.0615 | -0.0159 ± 0.0029 |  |
| dump_twap | +0.0590 | -0.0183 ± 0.0040 |  |
| quick40_t1 | +0.0579 | -0.0195 ± 0.0030 |  |
| late60 | +0.0573 | -0.0200 ± 0.0039 |  |
| dump_h30 | +0.0567 | -0.0207 ± 0.0048 |  |
| quick35_t0 | +0.0544 | -0.0229 ± 0.0030 |  |
| 40late | +0.0535 | -0.0238 ± 0.0036 |  |
| 35_60 | +0.0503 | -0.0271 ± 0.0031 |  |
| quick40_t0 | +0.0498 | -0.0275 ± 0.0030 |  |
| flip | +0.0465 | -0.0309 ± 0.0037 |  |
| 40_30 | +0.0380 | -0.0394 ± 0.0035 |  |
| twap | +0.0366 | -0.0408 ± 0.0052 |  |
| 35_30_30 | +0.0325 | -0.0448 ± 0.0043 |  |
| 20x5 | +0.0324 | -0.0449 ± 0.0057 |  |
| 17x5_15 | +0.0179 | -0.0594 ± 0.0066 |  |

- hold5, all: n 2205, coins 2205, base +0.0773 ± 0.0108 win 0.54; overlays: base_protect: +0.0014 ± 0.0009 disc 126; skip_price_only: -0.0071 ± 0.0020 disc 120; skip_all_slot: -0.0081 ± 0.0025 disc 291; skip_all_slot_cap1: +0.0014 ± 0.0010 disc 261; skip_net_slot: -0.0078 ± 0.0027 disc 349
- hold5, second_half: n 1103, coins 1103, base +0.0808 ± 0.0134 win 0.53; overlays: base_protect: +0.0018 ± 0.0009 disc 62; skip_price_only: -0.0093 ± 0.0024 disc 49; skip_all_slot: -0.0124 ± 0.0026 disc 124; skip_all_slot_cap1: +0.0007 ± 0.0015 disc 112; skip_net_slot: -0.0126 ± 0.0029 disc 154
- hold5, pre_v1: n 331, coins 331, base +0.0414 ± 0.0115 win 0.45; overlays: base_protect: -0.0015 ± 0.0024 (prov) disc 17; skip_price_only: -0.0045 ± 0.0023 (prov) disc 15; skip_all_slot: -0.0051 ± 0.0029 disc 40; skip_all_slot_cap1: +0.0005 ± 0.0013 disc 37; skip_net_slot: -0.0065 ± 0.0035 disc 50
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.00/0.17, skip_all_slot_cap1 0.00/0.17
- flip, all: n 2205, coins 2205, base +0.0465 ± 0.0072 win 0.56; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0009 ± 0.0034 disc 206; skip_all_slot: +0.0019 ± 0.0043 disc 434; skip_all_slot_cap1: +0.0035 ± 0.0012 disc 356; skip_net_slot: +0.0037 ± 0.0043 disc 461
- flip, second_half: n 1103, coins 1103, base +0.0544 ± 0.0091 win 0.58; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0014 ± 0.0044 disc 107; skip_all_slot: +0.0025 ± 0.0063 disc 209; skip_all_slot_cap1: +0.0045 ± 0.0017 disc 172; skip_net_slot: +0.0023 ± 0.0060 disc 221
- flip, pre_v1: n 331, coins 331, base +0.0288 ± 0.0074 win 0.47; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0064 ± 0.0039 (prov) disc 21; skip_all_slot: +0.0035 ± 0.0083 disc 52; skip_all_slot_cap1: +0.0015 ± 0.0016 disc 42; skip_net_slot: +0.0096 ± 0.0107 disc 53
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.03/0.41, skip_all_slot_cap1 0.00/0.41
- hold5, all: n 2205, coins 2205, base +0.0773 ± 0.0108 win 0.54; overlays: base_protect: +0.0014 ± 0.0009 disc 126; skip_price_only: -0.0071 ± 0.0020 disc 120; skip_all_slot: -0.0081 ± 0.0025 disc 291; skip_all_slot_cap1: +0.0014 ± 0.0010 disc 261; skip_net_slot: -0.0078 ± 0.0027 disc 349
- hold5, second_half: n 1103, coins 1103, base +0.0808 ± 0.0134 win 0.53; overlays: base_protect: +0.0018 ± 0.0009 disc 62; skip_price_only: -0.0093 ± 0.0024 disc 49; skip_all_slot: -0.0124 ± 0.0026 disc 124; skip_all_slot_cap1: +0.0007 ± 0.0015 disc 112; skip_net_slot: -0.0126 ± 0.0029 disc 154
- hold5, pre_v1: n 331, coins 331, base +0.0414 ± 0.0115 win 0.45; overlays: base_protect: -0.0015 ± 0.0024 (prov) disc 17; skip_price_only: -0.0045 ± 0.0023 (prov) disc 15; skip_all_slot: -0.0051 ± 0.0029 disc 40; skip_all_slot_cap1: +0.0005 ± 0.0013 disc 37; skip_net_slot: -0.0065 ± 0.0035 disc 50
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.00/0.17, skip_all_slot_cap1 0.00/0.17
- twap, all: n 2205, coins 2205, base +0.0366 ± 0.0119 win 0.43; overlays: base_protect: +0.0147 ± 0.0064 disc 1634; skip_price_only: -0.0177 ± 0.0055 disc 818; skip_all_slot: -0.0212 ± 0.0062 disc 1187; skip_all_slot_cap1: -0.0090 ± 0.0027 disc 1176; skip_net_slot: -0.0219 ± 0.0062 disc 1217
- twap, second_half: n 1103, coins 1103, base +0.0350 ± 0.0167 win 0.42; overlays: base_protect: +0.0146 ± 0.0086 disc 904; skip_price_only: -0.0240 ± 0.0094 disc 448; skip_all_slot: -0.0247 ± 0.0103 disc 619; skip_all_slot_cap1: -0.0083 ± 0.0045 disc 612; skip_net_slot: -0.0270 ± 0.0104 disc 634
- twap, pre_v1: n 331, coins 331, base +0.0143 ± 0.0127 win 0.42; overlays: base_protect: +0.0016 ± 0.0085 disc 189; skip_price_only: +0.0075 ± 0.0074 disc 94; skip_all_slot: +0.0060 ± 0.0085 disc 143; skip_all_slot_cap1: +0.0007 ± 0.0034 disc 142; skip_net_slot: +0.0064 ± 0.0088 disc 145
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.29/0.55, skip_all_slot_cap1 0.06/0.55

## split · lane W · 1.0 SOL

Base tie set: **flip, hold5, hold6, hold7** (leader flip). 
flip +0.0525; leader +0.0525; flip − leader -0.0000 ± 0.0000 (discordant None).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| flip | +0.0525 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.0504 | -0.0021 ± 0.0017 | yes |
| hold6 | +0.0495 | -0.0030 ± 0.0019 | yes |
| hold7 | +0.0487 | -0.0038 ± 0.0021 | yes |
| quick40_t1 | +0.0480 | -0.0046 ± 0.0017 |  |
| quick35_t1 | +0.0475 | -0.0050 ± 0.0017 |  |
| late60 | +0.0439 | -0.0086 ± 0.0029 |  |
| dump_twap | +0.0426 | -0.0100 ± 0.0031 |  |
| dump_h30 | +0.0424 | -0.0101 ± 0.0035 |  |
| quick35_t0 | +0.0419 | -0.0106 ± 0.0017 |  |
| quick40_t0 | +0.0415 | -0.0110 ± 0.0017 |  |
| 40late | +0.0411 | -0.0114 ± 0.0030 |  |
| 35_60 | +0.0407 | -0.0118 ± 0.0018 |  |
| 40_30 | +0.0381 | -0.0145 ± 0.0022 |  |
| 35_30_30 | +0.0344 | -0.0181 ± 0.0030 |  |
| 20x5 | +0.0330 | -0.0195 ± 0.0049 |  |
| twap | +0.0318 | -0.0207 ± 0.0045 |  |
| 17x5_15 | +0.0252 | -0.0273 ± 0.0060 |  |

- flip, all: n 39114, coins 4809, base +0.0525 ± 0.0031 win 0.60; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0024 ± 0.0016 disc 3292; skip_all_slot: -0.0024 ± 0.0022 disc 13921; skip_all_slot_cap1: +0.0022 ± 0.0006 disc 13279; skip_net_slot: -0.0028 ± 0.0022 disc 14629
- flip, second_half: n 19557, coins 2387, base +0.0535 ± 0.0037 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0048 ± 0.0016 disc 1692; skip_all_slot: -0.0052 ± 0.0024 disc 6932; skip_all_slot_cap1: +0.0030 ± 0.0009 disc 6603; skip_net_slot: -0.0059 ± 0.0025 disc 7325
- flip, pre_v1: n 4985, coins 734, base +0.0431 ± 0.0036 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: +0.0015 ± 0.0051 disc 349; skip_all_slot: +0.0006 ± 0.0057 disc 1656; skip_all_slot_cap1: +0.0010 ± 0.0012 disc 1579; skip_net_slot: +0.0002 ± 0.0057 disc 1726
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.02/0.49, skip_all_slot_cap1 0.00/0.49
- flip, all: n 39114, coins 4809, base +0.0525 ± 0.0031 win 0.60; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0024 ± 0.0016 disc 3292; skip_all_slot: -0.0024 ± 0.0022 disc 13921; skip_all_slot_cap1: +0.0022 ± 0.0006 disc 13279; skip_net_slot: -0.0028 ± 0.0022 disc 14629
- flip, second_half: n 19557, coins 2387, base +0.0535 ± 0.0037 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0048 ± 0.0016 disc 1692; skip_all_slot: -0.0052 ± 0.0024 disc 6932; skip_all_slot_cap1: +0.0030 ± 0.0009 disc 6603; skip_net_slot: -0.0059 ± 0.0025 disc 7325
- flip, pre_v1: n 4985, coins 734, base +0.0431 ± 0.0036 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: +0.0015 ± 0.0051 disc 349; skip_all_slot: +0.0006 ± 0.0057 disc 1656; skip_all_slot_cap1: +0.0010 ± 0.0012 disc 1579; skip_net_slot: +0.0002 ± 0.0057 disc 1726
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.02/0.49, skip_all_slot_cap1 0.00/0.49
- hold5, all: n 39114, coins 4809, base +0.0504 ± 0.0036 win 0.57; overlays: base_protect: -0.0001 ± 0.0006 disc 6665; skip_price_only: -0.0001 ± 0.0013 disc 1802; skip_all_slot: +0.0000 ± 0.0019 disc 8724; skip_all_slot_cap1: +0.0013 ± 0.0004 disc 8420; skip_net_slot: -0.0003 ± 0.0019 disc 9360
- hold5, second_half: n 19557, coins 2387, base +0.0515 ± 0.0047 win 0.57; overlays: base_protect: +0.0010 ± 0.0009 disc 3694; skip_price_only: -0.0016 ± 0.0013 disc 929; skip_all_slot: -0.0000 ± 0.0025 disc 4364; skip_all_slot_cap1: +0.0019 ± 0.0005 disc 4229; skip_net_slot: -0.0001 ± 0.0025 disc 4715
- hold5, pre_v1: n 4985, coins 734, base +0.0382 ± 0.0045 win 0.56; overlays: base_protect: -0.0019 ± 0.0007 disc 625; skip_price_only: -0.0002 ± 0.0019 disc 178; skip_all_slot: -0.0022 ± 0.0023 disc 1046; skip_all_slot_cap1: +0.0007 ± 0.0008 disc 1013; skip_net_slot: -0.0026 ± 0.0022 disc 1082
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.29, skip_all_slot_cap1 0.00/0.29
- twap, all: n 39114, coins 4809, base +0.0318 ± 0.0059 win 0.49; overlays: base_protect: +0.0090 ± 0.0026 disc 22695; skip_price_only: -0.0099 ± 0.0032 disc 19516; skip_all_slot: -0.0118 ± 0.0044 disc 28911; skip_all_slot_cap1: -0.0040 ± 0.0019 disc 28741; skip_net_slot: -0.0118 ± 0.0044 disc 29039
- twap, second_half: n 19557, coins 2387, base +0.0346 ± 0.0081 win 0.50; overlays: base_protect: +0.0091 ± 0.0039 disc 11760; skip_price_only: -0.0162 ± 0.0052 disc 10019; skip_all_slot: -0.0205 ± 0.0065 disc 14586; skip_all_slot_cap1: -0.0064 ± 0.0027 disc 14494; skip_net_slot: -0.0206 ± 0.0066 disc 14653
- twap, pre_v1: n 4985, coins 734, base +0.0192 ± 0.0103 win 0.49; overlays: base_protect: +0.0042 ± 0.0043 disc 2680; skip_price_only: -0.0033 ± 0.0057 disc 2343; skip_all_slot: +0.0002 ± 0.0088 disc 3565; skip_all_slot_cap1: +0.0008 ± 0.0040 disc 3546; skip_net_slot: +0.0004 ± 0.0089 disc 3568
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.47/0.74, skip_all_slot_cap1 0.11/0.74

## split · lane W · 2.0 SOL

Base tie set: **flip, hold5, hold6, hold7** (leader flip). 
flip +0.0507; leader +0.0507; flip − leader -0.0000 ± 0.0000 (discordant None).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| flip | +0.0507 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.0484 | -0.0022 ± 0.0017 | yes |
| hold6 | +0.0475 | -0.0032 ± 0.0018 | yes |
| hold7 | +0.0467 | -0.0040 ± 0.0020 | yes |
| quick40_t1 | +0.0466 | -0.0041 ± 0.0016 |  |
| quick35_t1 | +0.0461 | -0.0045 ± 0.0017 |  |
| late60 | +0.0424 | -0.0083 ± 0.0028 |  |
| dump_twap | +0.0413 | -0.0094 ± 0.0030 |  |
| quick35_t0 | +0.0408 | -0.0099 ± 0.0017 |  |
| dump_h30 | +0.0406 | -0.0100 ± 0.0034 |  |
| 40late | +0.0406 | -0.0101 ± 0.0029 |  |
| quick40_t0 | +0.0404 | -0.0103 ± 0.0016 |  |
| 35_60 | +0.0401 | -0.0106 ± 0.0018 |  |
| 40_30 | +0.0375 | -0.0132 ± 0.0021 |  |
| 35_30_30 | +0.0342 | -0.0165 ± 0.0029 |  |
| 20x5 | +0.0328 | -0.0179 ± 0.0047 |  |
| twap | +0.0322 | -0.0185 ± 0.0044 |  |
| 17x5_15 | +0.0254 | -0.0253 ± 0.0058 |  |

- flip, all: n 39114, coins 4809, base +0.0507 ± 0.0030 win 0.60; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0025 ± 0.0015 disc 3292; skip_all_slot: -0.0026 ± 0.0021 disc 13920; skip_all_slot_cap1: +0.0021 ± 0.0006 disc 13277; skip_net_slot: -0.0030 ± 0.0021 disc 14628
- flip, second_half: n 19557, coins 2387, base +0.0516 ± 0.0035 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0047 ± 0.0016 disc 1692; skip_all_slot: -0.0052 ± 0.0023 disc 6931; skip_all_slot_cap1: +0.0029 ± 0.0008 disc 6603; skip_net_slot: -0.0059 ± 0.0023 disc 7324
- flip, pre_v1: n 4985, coins 734, base +0.0417 ± 0.0035 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: +0.0011 ± 0.0047 disc 349; skip_all_slot: +0.0002 ± 0.0053 disc 1656; skip_all_slot_cap1: +0.0009 ± 0.0012 disc 1579; skip_net_slot: -0.0001 ± 0.0053 disc 1726
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.02/0.49, skip_all_slot_cap1 0.00/0.49
- flip, all: n 39114, coins 4809, base +0.0507 ± 0.0030 win 0.60; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0025 ± 0.0015 disc 3292; skip_all_slot: -0.0026 ± 0.0021 disc 13920; skip_all_slot_cap1: +0.0021 ± 0.0006 disc 13277; skip_net_slot: -0.0030 ± 0.0021 disc 14628
- flip, second_half: n 19557, coins 2387, base +0.0516 ± 0.0035 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0047 ± 0.0016 disc 1692; skip_all_slot: -0.0052 ± 0.0023 disc 6931; skip_all_slot_cap1: +0.0029 ± 0.0008 disc 6603; skip_net_slot: -0.0059 ± 0.0023 disc 7324
- flip, pre_v1: n 4985, coins 734, base +0.0417 ± 0.0035 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: +0.0011 ± 0.0047 disc 349; skip_all_slot: +0.0002 ± 0.0053 disc 1656; skip_all_slot_cap1: +0.0009 ± 0.0012 disc 1579; skip_net_slot: -0.0001 ± 0.0053 disc 1726
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.02/0.49, skip_all_slot_cap1 0.00/0.49
- hold5, all: n 39114, coins 4809, base +0.0484 ± 0.0035 win 0.57; overlays: base_protect: -0.0001 ± 0.0006 disc 6665; skip_price_only: -0.0003 ± 0.0013 disc 1802; skip_all_slot: -0.0002 ± 0.0018 disc 8724; skip_all_slot_cap1: +0.0013 ± 0.0004 disc 8421; skip_net_slot: -0.0005 ± 0.0018 disc 9360
- hold5, second_half: n 19557, coins 2387, base +0.0495 ± 0.0045 win 0.57; overlays: base_protect: +0.0010 ± 0.0009 disc 3694; skip_price_only: -0.0016 ± 0.0012 disc 929; skip_all_slot: -0.0001 ± 0.0023 disc 4365; skip_all_slot_cap1: +0.0018 ± 0.0005 disc 4230; skip_net_slot: -0.0002 ± 0.0024 disc 4715
- hold5, pre_v1: n 4985, coins 734, base +0.0369 ± 0.0044 win 0.56; overlays: base_protect: -0.0018 ± 0.0007 disc 625; skip_price_only: -0.0002 ± 0.0018 disc 178; skip_all_slot: -0.0022 ± 0.0022 disc 1045; skip_all_slot_cap1: +0.0006 ± 0.0007 disc 1012; skip_net_slot: -0.0025 ± 0.0022 disc 1082
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.29, skip_all_slot_cap1 0.00/0.29
- twap, all: n 39114, coins 4809, base +0.0322 ± 0.0057 win 0.50; overlays: base_protect: +0.0080 ± 0.0025 disc 22695; skip_price_only: -0.0104 ± 0.0031 disc 19516; skip_all_slot: -0.0126 ± 0.0042 disc 28913; skip_all_slot_cap1: -0.0042 ± 0.0018 disc 28743; skip_net_slot: -0.0126 ± 0.0042 disc 29041
- twap, second_half: n 19557, coins 2387, base +0.0348 ± 0.0078 win 0.50; overlays: base_protect: +0.0080 ± 0.0037 disc 11760; skip_price_only: -0.0165 ± 0.0049 disc 10019; skip_all_slot: -0.0211 ± 0.0062 disc 14587; skip_all_slot_cap1: -0.0065 ± 0.0026 disc 14495; skip_net_slot: -0.0212 ± 0.0063 disc 14654
- twap, pre_v1: n 4985, coins 734, base +0.0205 ± 0.0100 win 0.49; overlays: base_protect: +0.0032 ± 0.0042 disc 2680; skip_price_only: -0.0038 ± 0.0055 disc 2343; skip_all_slot: -0.0007 ± 0.0084 disc 3566; skip_all_slot_cap1: +0.0006 ± 0.0038 disc 3547; skip_net_slot: -0.0005 ± 0.0085 disc 3569
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.47/0.74, skip_all_slot_cap1 0.11/0.74

## split · lane W · 3.0 SOL

Base tie set: **flip, hold5, hold6** (leader flip). 
flip +0.0484; leader +0.0484; flip − leader -0.0000 ± 0.0000 (discordant None).

| family | mean/SOL | diff to leader ± SE | tied |
|---|---|---|---|
| flip | +0.0484 | -0.0000 ± 0.0000 | yes |
| hold5 | +0.0460 | -0.0024 ± 0.0016 | yes |
| hold6 | +0.0450 | -0.0033 ± 0.0018 | yes |
| quick40_t1 | +0.0444 | -0.0040 ± 0.0016 |  |
| hold7 | +0.0442 | -0.0041 ± 0.0020 |  |
| quick35_t1 | +0.0439 | -0.0044 ± 0.0016 |  |
| late60 | +0.0400 | -0.0084 ± 0.0028 |  |
| dump_twap | +0.0391 | -0.0093 ± 0.0029 |  |
| quick35_t0 | +0.0388 | -0.0096 ± 0.0016 |  |
| 40late | +0.0386 | -0.0097 ± 0.0028 |  |
| quick40_t0 | +0.0385 | -0.0099 ± 0.0016 |  |
| 35_60 | +0.0383 | -0.0101 ± 0.0017 |  |
| dump_h30 | +0.0382 | -0.0101 ± 0.0032 |  |
| 40_30 | +0.0357 | -0.0126 ± 0.0020 |  |
| 35_30_30 | +0.0326 | -0.0158 ± 0.0028 |  |
| 20x5 | +0.0308 | -0.0176 ± 0.0046 |  |
| twap | +0.0305 | -0.0179 ± 0.0043 |  |
| 17x5_15 | +0.0234 | -0.0249 ± 0.0056 |  |

- flip, all: n 39114, coins 4809, base +0.0484 ± 0.0029 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0026 ± 0.0014 disc 3292; skip_all_slot: -0.0028 ± 0.0020 disc 13921; skip_all_slot_cap1: +0.0020 ± 0.0006 disc 13279; skip_net_slot: -0.0032 ± 0.0020 disc 14629
- flip, second_half: n 19557, coins 2387, base +0.0492 ± 0.0034 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0047 ± 0.0015 disc 1692; skip_all_slot: -0.0053 ± 0.0022 disc 6932; skip_all_slot_cap1: +0.0027 ± 0.0008 disc 6604; skip_net_slot: -0.0059 ± 0.0022 disc 7325
- flip, pre_v1: n 4985, coins 734, base +0.0397 ± 0.0034 win 0.58; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: +0.0008 ± 0.0044 disc 349; skip_all_slot: -0.0000 ± 0.0050 disc 1656; skip_all_slot_cap1: +0.0009 ± 0.0011 disc 1579; skip_net_slot: -0.0004 ± 0.0050 disc 1726
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.02/0.49, skip_all_slot_cap1 0.00/0.49
- flip, all: n 39114, coins 4809, base +0.0484 ± 0.0029 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0026 ± 0.0014 disc 3292; skip_all_slot: -0.0028 ± 0.0020 disc 13921; skip_all_slot_cap1: +0.0020 ± 0.0006 disc 13279; skip_net_slot: -0.0032 ± 0.0020 disc 14629
- flip, second_half: n 19557, coins 2387, base +0.0492 ± 0.0034 win 0.59; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: -0.0047 ± 0.0015 disc 1692; skip_all_slot: -0.0053 ± 0.0022 disc 6932; skip_all_slot_cap1: +0.0027 ± 0.0008 disc 6604; skip_net_slot: -0.0059 ± 0.0022 disc 7325
- flip, pre_v1: n 4985, coins 734, base +0.0397 ± 0.0034 win 0.58; overlays: base_protect: +0.0000 ± 0.0000 (prov) disc 0; skip_price_only: +0.0008 ± 0.0044 disc 349; skip_all_slot: -0.0000 ± 0.0050 disc 1656; skip_all_slot_cap1: +0.0009 ± 0.0011 disc 1579; skip_net_slot: -0.0004 ± 0.0050 disc 1726
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.02/0.49, skip_all_slot_cap1 0.00/0.49
- hold5, all: n 39114, coins 4809, base +0.0460 ± 0.0033 win 0.57; overlays: base_protect: -0.0000 ± 0.0006 disc 6664; skip_price_only: -0.0004 ± 0.0012 disc 1802; skip_all_slot: -0.0003 ± 0.0017 disc 8726; skip_all_slot_cap1: +0.0012 ± 0.0004 disc 8422; skip_net_slot: -0.0006 ± 0.0017 disc 9360
- hold5, second_half: n 19557, coins 2387, base +0.0470 ± 0.0043 win 0.57; overlays: base_protect: +0.0010 ± 0.0009 disc 3693; skip_price_only: -0.0016 ± 0.0012 disc 929; skip_all_slot: -0.0002 ± 0.0022 disc 4365; skip_all_slot_cap1: +0.0017 ± 0.0005 disc 4230; skip_net_slot: -0.0003 ± 0.0023 disc 4715
- hold5, pre_v1: n 4985, coins 734, base +0.0350 ± 0.0042 win 0.56; overlays: base_protect: -0.0017 ± 0.0007 disc 625; skip_price_only: -0.0003 ± 0.0017 disc 178; skip_all_slot: -0.0021 ± 0.0021 disc 1047; skip_all_slot_cap1: +0.0006 ± 0.0007 disc 1014; skip_net_slot: -0.0025 ± 0.0021 disc 1082
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.01/0.29, skip_all_slot_cap1 0.00/0.29
- twap, all: n 39114, coins 4809, base +0.0305 ± 0.0055 win 0.50; overlays: base_protect: +0.0077 ± 0.0024 disc 22695; skip_price_only: -0.0105 ± 0.0030 disc 19516; skip_all_slot: -0.0130 ± 0.0040 disc 28910; skip_all_slot_cap1: -0.0043 ± 0.0018 disc 28740; skip_net_slot: -0.0131 ± 0.0040 disc 29038
- twap, second_half: n 19557, coins 2387, base +0.0329 ± 0.0076 win 0.51; overlays: base_protect: +0.0078 ± 0.0036 disc 11760; skip_price_only: -0.0165 ± 0.0047 disc 10019; skip_all_slot: -0.0212 ± 0.0060 disc 14585; skip_all_slot_cap1: -0.0066 ± 0.0026 disc 14493; skip_net_slot: -0.0214 ± 0.0060 disc 14652
- twap, pre_v1: n 4985, coins 734, base +0.0195 ± 0.0097 win 0.49; overlays: base_protect: +0.0029 ± 0.0041 disc 2680; skip_price_only: -0.0040 ± 0.0053 disc 2343; skip_all_slot: -0.0013 ± 0.0080 disc 3565; skip_all_slot_cap1: +0.0004 ± 0.0037 disc 3546; skip_net_slot: -0.0011 ± 0.0081 disc 3568
  censored at 90 / overlay fired: base 0.00/0.00, skip_all_slot 0.47/0.74, skip_all_slot_cap1 0.11/0.74
