# B.7 — where the edge is: speed, selection and exits priced separately

## His positions, market-priced (covered positions only)

market-priced: each chunk valued at the recorded end-of-slot reserves of its slot (his own sale already inside them), sold marginally; net = minus fees and tips on landed transactions; net_failed = also minus the fees of failed copies on the coin in the window

n = 1817

**by_lane**

| group | n | gross/SOL ± SE | net/SOL ± SE | net after failed copies | win | size p50 |
|---|---|---|---|---|---|---|
| copy | 673 | +0.0540 ± 0.0103 | +0.0317 ± 0.0102 | +0.0313 ± 0.0102 | 0.47 | 3.0 |
| snipe | 1144 | +0.0248 ± 0.0064 | -0.0055 ± 0.0063 | -0.0056 ± 0.0063 | 0.34 | 1.8 |

**by_lane_and_offset**

| group | n | gross/SOL ± SE | net/SOL ± SE | net after failed copies | win | size p50 |
|---|---|---|---|---|---|---|
| ('copy', 'later') | 6 | -0.0192 ± 0.0501 | -0.0265 ± 0.0508 | -0.0265 ± 0.0508 | 0.50 | 5.0 |
| ('copy', 'same slot') | 666 | +0.0548 ± 0.0104 | +0.0324 ± 0.0103 | +0.0320 ± 0.0102 | 0.47 | 3.0 |
| ('snipe', 'same slot') | 1143 | +0.0248 ± 0.0064 | -0.0055 ± 0.0063 | -0.0056 ± 0.0063 | 0.34 | 1.8 |

**by_lane_and_same_slot_gap**

| group | n | gross/SOL ± SE | net/SOL ± SE | net after failed copies | win | size p50 |
|---|---|---|---|---|---|---|
| ('copy', '0-10') | 353 | +0.0628 ± 0.0163 | +0.0411 ± 0.0161 | +0.0407 ± 0.0161 | 0.45 | 3.0 |
| ('copy', '11-50') | 80 | +0.0226 ± 0.0207 | +0.0043 ± 0.0210 | +0.0042 ± 0.0210 | 0.47 | 3.0 |
| ('copy', '200+') | 95 | +0.0795 ± 0.0268 | +0.0509 ± 0.0263 | +0.0502 ± 0.0263 | 0.52 | 3.0 |
| ('copy', '51-200') | 138 | +0.0358 ± 0.0161 | +0.0139 ± 0.0159 | +0.0136 ± 0.0159 | 0.48 | 3.0 |
| ('copy', None) | 7 | -0.0214 ± 0.0424 | -0.0360 ± 0.0440 | -0.0361 ± 0.0440 | 0.43 | 5.0 |
| ('snipe', '0-10') | 407 | +0.0542 ± 0.0120 | +0.0203 ± 0.0117 | +0.0201 ± 0.0117 | 0.41 | 1.8 |
| ('snipe', '11-50') | 189 | +0.0125 ± 0.0137 | -0.0195 ± 0.0134 | -0.0196 ± 0.0134 | 0.31 | 1.8 |
| ('snipe', '200+') | 195 | -0.0156 ± 0.0129 | -0.0421 ± 0.0127 | -0.0423 ± 0.0127 | 0.27 | 1.8 |
| ('snipe', '51-200') | 352 | +0.0199 ± 0.0116 | -0.0074 ± 0.0113 | -0.0075 ± 0.0113 | 0.31 | 1.8 |

**by_exit_type**

| group | n | gross/SOL ± SE | net/SOL ± SE | net after failed copies | win | size p50 |
|---|---|---|---|---|---|---|
| D | 506 | -0.0795 ± 0.0050 | -0.1013 ± 0.0050 | -0.1014 ± 0.0050 | 0.11 | 1.8 |
| L30 | 254 | +0.0122 ± 0.0114 | -0.0071 ± 0.0113 | -0.0074 ± 0.0113 | 0.39 | 3.0 |
| L35 | 484 | +0.0984 ± 0.0111 | +0.0615 ± 0.0109 | +0.0613 ± 0.0109 | 0.55 | 3.0 |
| L40 | 420 | +0.0515 ± 0.0101 | +0.0231 ± 0.0100 | +0.0230 ± 0.0099 | 0.41 | 3.0 |
| other | 153 | +0.2129 ± 0.0335 | +0.1873 ± 0.0336 | +0.1865 ± 0.0336 | 0.74 | 3.0 |

## Our triggers (stored sims, 1 SOL unless stated)

### W | deployed list (circular) (n 10,535, coins 4,275, entities 290)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.1173 | 0.0079 | 0.80 |
| p1 | +0.1022 | 0.0072 | 0.76 |
| p2 | +0.0523 | 0.0043 | 0.60 |
| pL | -0.0039 | 0.0014 | 0.28 |
| hold5 | +0.1002 | 0.0069 | 0.72 |
| hold5L | -0.0044 | 0.0023 | 0.38 |
| flow | +0.1041 | 0.0069 | 0.75 |
| ladder | +0.0939 | 0.0069 | 0.72 |
| trail | +0.0958 | 0.0070 | 0.68 |
| oracle | +0.2294 | 0.0114 | 0.90 |
| p1_s2 | +0.0984 | 0.0070 | 0.76 |
| p1_s3 | +0.0943 | 0.0067 | 0.76 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.1060 ± 0.0067 | 8819 |
| speed: position 1 minus position 2 (flip) | +0.0498 ± 0.0039 | 8816 |
| speed: position 0 minus position 1 (flip) | +0.0152 ± 0.0011 | 1542 |
| speed: position 1 minus late (hold5) | +0.1046 ± 0.0065 | 8822 |
| exits: hold5 minus flip at position 1 | -0.0019 ± 0.0020 | 9308 |
| exits: flow minus flip | +0.0019 ± 0.0010 | 3727 |
| exits: ladder minus flip | -0.0082 ± 0.0020 | 10158 |
| exits: trail minus flip | -0.0063 ± 0.0026 | 9677 |
| exits: oracle minus flip | +0.1272 ± 0.0067 | 8433 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0037 ± 0.0003 | 10521 |
| size: 3 SOL minus 1 SOL | -0.0078 ± 0.0005 | 10524 |

by class (flip p1): {"cold": {"mean": 0.05526197036514376, "se": 0.0014722824888756792, "n": 5669, "clusters": 2933}, "hot": {"mean": 0.1567945807644883, "se": 0.0029062140075453635, "n": 4866, "clusters": 2718}}

### W | registered-before-median, judged after (n 39,926, coins 4,869, entities 2,025)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.0631 | 0.0036 | 0.63 |
| p1 | +0.0528 | 0.0031 | 0.60 |
| p2 | +0.0250 | 0.0021 | 0.46 |
| pL | -0.0113 | 0.0008 | 0.25 |
| hold5 | +0.0513 | 0.0036 | 0.57 |
| hold5L | -0.0121 | 0.0019 | 0.35 |
| flow | +0.0558 | 0.0033 | 0.58 |
| ladder | +0.0458 | 0.0036 | 0.55 |
| trail | +0.0435 | 0.0042 | 0.51 |
| oracle | +0.2027 | 0.0058 | 0.82 |
| p1_s2 | +0.0509 | 0.0030 | 0.60 |
| p1_s3 | +0.0486 | 0.0029 | 0.59 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.0640 ± 0.0028 | 31334 |
| speed: position 1 minus position 2 (flip) | +0.0277 ± 0.0012 | 31257 |
| speed: position 0 minus position 1 (flip) | +0.0104 ± 0.0006 | 4856 |
| speed: position 1 minus late (hold5) | +0.0634 ± 0.0027 | 31330 |
| exits: hold5 minus flip at position 1 | -0.0014 ± 0.0018 | 36122 |
| exits: flow minus flip | +0.0030 ± 0.0009 | 13924 |
| exits: ladder minus flip | -0.0070 ± 0.0017 | 37720 |
| exits: trail minus flip | -0.0093 ± 0.0024 | 36469 |
| exits: oracle minus flip | +0.1499 ± 0.0043 | 31897 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0018 ± 0.0001 | 39872 |
| size: 3 SOL minus 1 SOL | -0.0042 ± 0.0002 | 39884 |

by class (flip p1): {"cold": {"mean": 0.028092549639900384, "se": 0.0010605230258078817, "n": 29714, "clusters": 4677}, "hot": {"mean": 0.1245469222483353, "se": 0.00309790110262926, "n": 10212, "clusters": 2332}}

### W | every in-scope trigger (n 418,595, coins 18,329, entities 57,217)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.0100 | 0.0010 | 0.36 |
| p1 | +0.0046 | 0.0008 | 0.34 |
| p2 | -0.0061 | 0.0006 | 0.26 |
| pL | -0.0186 | 0.0002 | 0.17 |
| hold5 | +0.0058 | 0.0009 | 0.40 |
| hold5L | -0.0171 | 0.0006 | 0.30 |
| flow | +0.0076 | 0.0010 | 0.34 |
| ladder | +0.0027 | 0.0009 | 0.39 |
| trail | +0.0011 | 0.0011 | 0.40 |
| oracle | +0.1083 | 0.0022 | 0.69 |
| p1_s2 | +0.0046 | 0.0008 | 0.34 |
| p1_s3 | +0.0038 | 0.0008 | 0.34 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.0232 ± 0.0007 | 225659 |
| speed: position 1 minus position 2 (flip) | +0.0107 ± 0.0003 | 224585 |
| speed: position 0 minus position 1 (flip) | +0.0054 ± 0.0002 | 29076 |
| speed: position 1 minus late (hold5) | +0.0228 ± 0.0007 | 225717 |
| exits: hold5 minus flip at position 1 | +0.0012 ± 0.0005 | 352824 |
| exits: flow minus flip | +0.0030 ± 0.0003 | 109446 |
| exits: ladder minus flip | -0.0019 ± 0.0006 | 365784 |
| exits: trail minus flip | -0.0036 ± 0.0008 | 377916 |
| exits: oracle minus flip | +0.1037 ± 0.0017 | 342174 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0001 ± 0.0000 | 417969 |
| size: 3 SOL minus 1 SOL | -0.0008 ± 0.0001 | 418196 |

by class (flip p1): {"cold": {"mean": -0.0031515950730378805, "se": 0.00034179806940025836, "n": 387744, "clusters": 18227}, "hot": {"mean": 0.10250692262811578, "se": 0.001955290313226901, "n": 30851, "clusters": 6422}}

### W | every in-scope trigger, s > median (n 198,595, coins 8,667, entities 33,291)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.0165 | 0.0014 | 0.39 |
| p1 | +0.0101 | 0.0011 | 0.37 |
| p2 | -0.0024 | 0.0008 | 0.28 |
| pL | -0.0171 | 0.0004 | 0.18 |
| hold5 | +0.0125 | 0.0013 | 0.42 |
| hold5L | -0.0143 | 0.0008 | 0.31 |
| flow | +0.0137 | 0.0013 | 0.37 |
| ladder | +0.0089 | 0.0013 | 0.41 |
| trail | +0.0079 | 0.0015 | 0.42 |
| oracle | +0.1228 | 0.0031 | 0.70 |
| p1_s2 | +0.0098 | 0.0011 | 0.37 |
| p1_s3 | +0.0089 | 0.0011 | 0.37 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.0271 ± 0.0009 | 112476 |
| speed: position 1 minus position 2 (flip) | +0.0125 ± 0.0004 | 111886 |
| speed: position 0 minus position 1 (flip) | +0.0064 ± 0.0004 | 14590 |
| speed: position 1 minus late (hold5) | +0.0268 ± 0.0009 | 112494 |
| exits: hold5 minus flip at position 1 | +0.0025 ± 0.0008 | 166933 |
| exits: flow minus flip | +0.0037 ± 0.0005 | 54309 |
| exits: ladder minus flip | -0.0012 ± 0.0008 | 174434 |
| exits: trail minus flip | -0.0021 ± 0.0011 | 178216 |
| exits: oracle minus flip | +0.1127 ± 0.0024 | 160531 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0003 ± 0.0000 | 198271 |
| size: 3 SOL minus 1 SOL | -0.0011 ± 0.0001 | 198379 |

by class (flip p1): {"cold": {"mean": 0.001205173968894549, "se": 0.0005423052257184973, "n": 181383, "clusters": 8613}, "hot": {"mean": 0.10326235998140833, "se": 0.002527529090719425, "n": 17212, "clusters": 3274}}

### C | deployed list (circular) (n 2,698, coins 2,698, entities 191)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.3461 | 0.0262 | 0.97 |
| p1 | +0.1089 | 0.0071 | 0.82 |
| p2 | +0.0497 | 0.0039 | 0.62 |
| pL | +0.0121 | 0.0025 | 0.33 |
| hold5 | +0.1429 | 0.0123 | 0.73 |
| hold5L | +0.0430 | 0.0071 | 0.45 |
| flow | +0.1183 | 0.0080 | 0.81 |
| ladder | +0.1218 | 0.0110 | 0.73 |
| trail | +0.1201 | 0.0117 | 0.64 |
| oracle | +0.3330 | 0.0264 | 0.93 |
| p1_s2 | +0.1043 | 0.0068 | 0.82 |
| p1_s3 | +0.0994 | 0.0065 | 0.81 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.0968 ± 0.0065 | 1932 |
| speed: position 1 minus position 2 (flip) | +0.0592 ± 0.0041 | 1932 |
| speed: position 0 minus position 1 (flip) | +0.2372 ± 0.0231 | 2447 |
| speed: position 1 minus late (hold5) | +0.1000 ± 0.0070 | 1932 |
| exits: hold5 minus flip at position 1 | +0.0340 ± 0.0081 | 2364 |
| exits: flow minus flip | +0.0094 ± 0.0024 | 818 |
| exits: ladder minus flip | +0.0129 ± 0.0066 | 2554 |
| exits: trail minus flip | +0.0112 ± 0.0079 | 2552 |
| exits: oracle minus flip | +0.2241 ± 0.0224 | 2048 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0046 ± 0.0003 | 2695 |
| size: 3 SOL minus 1 SOL | -0.0096 ± 0.0006 | 2696 |

by class (flip p1): {"good": {"mean": 0.11010784328642069, "se": 0.0027719151431284273, "n": 2629, "clusters": 2629}, "bad": {"mean": 0.052508124999999996, "se": 0.02083554592225815, "n": 32, "clusters": 32}}

### C | registered-before-median, judged after (n 2,237, coins 2,237, entities 189)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.2775 | 0.0325 | 0.90 |
| p1 | +0.0508 | 0.0078 | 0.56 |
| p2 | +0.0164 | 0.0047 | 0.40 |
| pL | -0.0044 | 0.0028 | 0.22 |
| hold5 | +0.0856 | 0.0117 | 0.54 |
| hold5L | +0.0281 | 0.0078 | 0.36 |
| flow | +0.0585 | 0.0088 | 0.56 |
| ladder | +0.0714 | 0.0102 | 0.53 |
| trail | +0.0697 | 0.0116 | 0.48 |
| oracle | +0.2320 | 0.0237 | 0.75 |
| p1_s2 | +0.0486 | 0.0075 | 0.56 |
| p1_s3 | +0.0460 | 0.0072 | 0.56 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.0552 ± 0.0058 | 1250 |
| speed: position 1 minus position 2 (flip) | +0.0344 ± 0.0036 | 1251 |
| speed: position 0 minus position 1 (flip) | +0.2267 ± 0.0305 | 1970 |
| speed: position 1 minus late (hold5) | +0.0575 ± 0.0061 | 1251 |
| exits: hold5 minus flip at position 1 | +0.0348 ± 0.0077 | 1572 |
| exits: flow minus flip | +0.0076 ± 0.0022 | 374 |
| exits: ladder minus flip | +0.0206 ± 0.0067 | 1737 |
| exits: trail minus flip | +0.0189 ± 0.0085 | 1909 |
| exits: oracle minus flip | +0.1812 ± 0.0190 | 1464 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0022 ± 0.0003 | 2237 |
| size: 3 SOL minus 1 SOL | -0.0048 ± 0.0006 | 2236 |

by class (flip p1): {"good": {"mean": 0.05733070149253731, "se": 0.0027664801924321366, "n": 2010, "clusters": 2010}, "mid": {"mean": -0.003868117647058824, "se": 0.002111806687030056, "n": 170, "clusters": 170}, "bad": {"mean": -0.016301754385964914, "se": 0.010630413308071634, "n": 57, "clusters": 57}}

### C | every in-scope trigger (n 38,295, coins 38,294, entities 17,495)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.4017 | 0.0138 | 0.50 |
| p1 | +0.0082 | 0.0012 | 0.26 |
| p2 | -0.0045 | 0.0008 | 0.20 |
| pL | -0.0135 | 0.0006 | 0.13 |
| hold5 | +0.0220 | 0.0021 | 0.30 |
| hold5L | -0.0001 | 0.0015 | 0.21 |
| flow | +0.0117 | 0.0014 | 0.27 |
| ladder | +0.0179 | 0.0019 | 0.29 |
| trail | +0.0204 | 0.0020 | 0.30 |
| oracle | +0.0935 | 0.0036 | 0.44 |
| p1_s2 | +0.0077 | 0.0012 | 0.26 |
| p1_s3 | +0.0067 | 0.0011 | 0.26 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.0216 ± 0.0009 | 10609 |
| speed: position 1 minus position 2 (flip) | +0.0127 ± 0.0006 | 10611 |
| speed: position 0 minus position 1 (flip) | +0.3935 ± 0.0136 | 20911 |
| speed: position 1 minus late (hold5) | +0.0221 ± 0.0010 | 10617 |
| exits: hold5 minus flip at position 1 | +0.0138 ± 0.0015 | 23534 |
| exits: flow minus flip | +0.0035 ± 0.0004 | 4463 |
| exits: ladder minus flip | +0.0097 ± 0.0014 | 25460 |
| exits: trail minus flip | +0.0123 ± 0.0016 | 28445 |
| exits: oracle minus flip | +0.0853 ± 0.0029 | 25058 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0004 ± 0.0001 | 38258 |
| size: 3 SOL minus 1 SOL | -0.0015 ± 0.0001 | 38279 |

by class (flip p1): {"bad": {"mean": -0.018792219377550205, "se": 0.0003688105883952569, "n": 12499, "clusters": 12499}, "unknown": {"mean": 0.010805042970543856, "se": 0.0011300661221853396, "n": 15243, "clusters": 15242}, "mid": {"mean": 0.0007532708468002583, "se": 0.002045929660486294, "n": 1547, "clusters": 1547}, "good": {"mean": 0.04242802798134577, "se": 0.0012939041574274238, "n": 9006, "clusters": 9006}}

### C | every in-scope trigger, s > median (n 17,092, coins 17,092, entities 8,424)

| fill / exit | mean/SOL | ± SE | win |
|---|---|---|---|
| p0 | +0.3756 | 0.0158 | 0.53 |
| p1 | +0.0105 | 0.0015 | 0.28 |
| p2 | -0.0036 | 0.0010 | 0.21 |
| pL | -0.0122 | 0.0007 | 0.14 |
| hold5 | +0.0303 | 0.0027 | 0.33 |
| hold5L | +0.0070 | 0.0021 | 0.23 |
| flow | +0.0146 | 0.0017 | 0.29 |
| ladder | +0.0256 | 0.0026 | 0.31 |
| trail | +0.0299 | 0.0028 | 0.32 |
| oracle | +0.1111 | 0.0049 | 0.47 |
| p1_s2 | +0.0099 | 0.0015 | 0.28 |
| p1_s3 | +0.0088 | 0.0014 | 0.28 |

| paired difference | diff ± SE | discordant |
|---|---|---|
| speed: position 1 minus late (flip) | +0.0227 ± 0.0011 | 5019 |
| speed: position 1 minus position 2 (flip) | +0.0141 ± 0.0007 | 5019 |
| speed: position 0 minus position 1 (flip) | +0.3652 ± 0.0155 | 9580 |
| speed: position 1 minus late (hold5) | +0.0233 ± 0.0012 | 5024 |
| exits: hold5 minus flip at position 1 | +0.0198 ± 0.0020 | 10322 |
| exits: flow minus flip | +0.0042 ± 0.0006 | 1736 |
| exits: ladder minus flip | +0.0152 ± 0.0019 | 11366 |
| exits: trail minus flip | +0.0194 ± 0.0023 | 12720 |
| exits: oracle minus flip | +0.1006 ± 0.0041 | 11210 |
| size: 2 SOL minus 1 SOL (flip, position 1) | -0.0005 ± 0.0001 | 17083 |
| size: 3 SOL minus 1 SOL | -0.0016 ± 0.0001 | 17087 |

by class (flip p1): {"unknown": {"mean": 0.012136013414989794, "se": 0.0016662120424177508, "n": 6858, "clusters": 6858}, "good": {"mean": 0.04098161340092572, "se": 0.0016662405187892347, "n": 4537, "clusters": 4537}, "bad": {"mean": -0.01701053985080487, "se": 0.0006741581012801811, "n": 5094, "clusters": 5094}, "mid": {"mean": -0.0061259867330016584, "se": 0.0014561924683856515, "n": 603, "clusters": 603}}

- W | selection: deployed list (circular) minus every trigger (flip p1): +0.0975 (SE ≈ 0.0073)
- W | selection: registered-before-median, judged after minus every trigger (flip p1): +0.0427 (SE ≈ 0.0033)
- C | selection: deployed list (circular) minus every trigger (flip p1): +0.1007 (SE ≈ 0.0072)
- C | selection: registered-before-median, judged after minus every trigger (flip p1): +0.0403 (SE ≈ 0.0079)
