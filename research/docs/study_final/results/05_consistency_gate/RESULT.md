# The consistency gate — does 'profitable in both halves of its own history' predict forward edge?

Derived on the first half (rows before the in-scope median slot 447073190), confirmed on the second. Edge = 1 SOL flip at position 1, per-coin means first. SE: delete-one-block jackknife over 20 coin blocks (a coin-cluster bootstrap beside it).

| run | entities (consistent / not) | consistent fwd/SOL ± SE | not-consistent fwd/SOL ± SE | separation ± SE (boot) | separated at 2 SE | provisional |
|---|---|---|---|---|---|---|
| five-day window | lane W | >= 5 pre coins | >= 1 post coins | held-out: s > median | 4757 (1443 / 3314) | +0.0670 ± 0.0022 | -0.0095 ± 0.0009 | +0.0765 ± 0.0022 (0.0017) | True | False |
| five-day window | lane W | >= 5 pre coins | >= 1 post coins | held-out pre-v1 | 2492 (833 / 1659) | +0.0573 ± 0.0052 | -0.0097 ± 0.0020 | +0.0670 ± 0.0046 (0.0035) | True | False |
| five-day window | lane W | >= 5 pre coins | >= 5 post coins | held-out: s > median | 3120 (1089 / 2031) | +0.0709 ± 0.0021 | -0.0061 ± 0.0009 | +0.0770 ± 0.0019 (0.0019) | True | False |
| five-day window | lane W | >= 5 pre coins | >= 5 post coins | held-out pre-v1 | 666 (215 / 451) | +0.0414 ± 0.0031 | -0.0135 ± 0.0011 | +0.0549 ± 0.0028 (0.0036) | True | False |
| five-day window | lane W | >= 10 pre coins | >= 1 post coins | held-out: s > median | 2733 (811 / 1922) | +0.0623 ± 0.0022 | -0.0121 ± 0.0009 | +0.0744 ± 0.0022 (0.0022) | True | False |
| five-day window | lane W | >= 10 pre coins | >= 1 post coins | held-out pre-v1 | 1684 (541 / 1143) | +0.0486 ± 0.0051 | -0.0125 ± 0.0019 | +0.0611 ± 0.0047 (0.0042) | True | False |
| five-day window | lane W | >= 10 pre coins | >= 5 post coins | held-out: s > median | 2143 (689 / 1454) | +0.0635 ± 0.0024 | -0.0096 ± 0.0007 | +0.0732 ± 0.0023 (0.0024) | True | False |
| five-day window | lane W | >= 10 pre coins | >= 5 post coins | held-out pre-v1 | 580 (182 / 398) | +0.0358 ± 0.0028 | -0.0139 ± 0.0011 | +0.0496 ± 0.0025 (0.0034) | True | False |
| five-day window | lane C | >= 5 pre coins | >= 1 post coins | held-out: s > median | 301 (82 / 219) | +0.0617 ± 0.0048 | -0.0164 ± 0.0014 | +0.0782 ± 0.0048 (0.0039) | True | False |
| five-day window | lane C | >= 5 pre coins | >= 1 post coins | held-out pre-v1 | 158 (47 / 111) | +0.0641 ± 0.0110 | -0.0161 ± 0.0025 | +0.0801 ± 0.0105 (0.0078) | True | False |
| five-day window | lane C | >= 5 pre coins | >= 5 post coins | held-out: s > median | 168 (53 / 115) | +0.0631 ± 0.0049 | -0.0139 ± 0.0013 | +0.0770 ± 0.0054 (0.0038) | True | False |
| five-day window | lane C | >= 5 pre coins | >= 5 post coins | held-out pre-v1 | 50 (19 / 31) | +0.0296 ± 0.0063 | -0.0062 ± 0.0024 | +0.0357 ± 0.0061 (0.0065) | True | True |
| five-day window | lane C | >= 10 pre coins | >= 1 post coins | held-out: s > median | 159 (47 / 112) | +0.0576 ± 0.0060 | -0.0157 ± 0.0015 | +0.0733 ± 0.0066 (0.0043) | True | False |
| five-day window | lane C | >= 10 pre coins | >= 1 post coins | held-out pre-v1 | 100 (30 / 70) | +0.0660 ± 0.0099 | -0.0119 ± 0.0025 | +0.0780 ± 0.0096 (0.0079) | True | False |
| five-day window | lane C | >= 10 pre coins | >= 5 post coins | held-out: s > median | 110 (35 / 75) | +0.0643 ± 0.0055 | -0.0135 ± 0.0017 | +0.0778 ± 0.0062 (0.0041) | True | False |
| five-day window | lane C | >= 10 pre coins | >= 5 post coins | held-out pre-v1 | 40 (16 / 24) | +0.0302 ± 0.0069 | -0.0011 ± 0.0031 | +0.0312 ± 0.0066 (0.0072) | True | True |
| sensitivity: whole archive as prior history | lane W | >= 5 pre coins | >= 1 post coins | held-out: s > median | 6408 (2161 / 4247) | +0.0642 ± 0.0020 | -0.0087 ± 0.0010 | +0.0729 ± 0.0020 (0.0016) | True | False |
| sensitivity: whole archive as prior history | lane W | >= 5 pre coins | >= 1 post coins | held-out pre-v1 | 3044 (1087 / 1957) | +0.0607 ± 0.0046 | -0.0124 ± 0.0018 | +0.0731 ± 0.0040 (0.0033) | True | False |
| sensitivity: whole archive as prior history | lane W | >= 5 pre coins | >= 5 post coins | held-out: s > median | 3814 (1439 / 2375) | +0.0681 ± 0.0018 | -0.0062 ± 0.0008 | +0.0743 ± 0.0017 (0.0017) | True | False |
| sensitivity: whole archive as prior history | lane W | >= 5 pre coins | >= 5 post coins | held-out pre-v1 | 718 (236 / 482) | +0.0449 ± 0.0027 | -0.0131 ± 0.0010 | +0.0580 ± 0.0024 (0.0036) | True | False |
| sensitivity: whole archive as prior history | lane W | >= 10 pre coins | >= 1 post coins | held-out: s > median | 4156 (1468 / 2688) | +0.0639 ± 0.0019 | -0.0110 ± 0.0009 | +0.0749 ± 0.0020 (0.0018) | True | False |
| sensitivity: whole archive as prior history | lane W | >= 10 pre coins | >= 1 post coins | held-out pre-v1 | 2277 (842 / 1435) | +0.0576 ± 0.0048 | -0.0140 ± 0.0020 | +0.0716 ± 0.0042 (0.0036) | True | False |
| sensitivity: whole archive as prior history | lane W | >= 10 pre coins | >= 5 post coins | held-out: s > median | 2959 (1134 / 1825) | +0.0672 ± 0.0020 | -0.0083 ± 0.0008 | +0.0755 ± 0.0017 (0.0019) | True | False |
| sensitivity: whole archive as prior history | lane W | >= 10 pre coins | >= 5 post coins | held-out pre-v1 | 649 (218 / 431) | +0.0429 ± 0.0030 | -0.0129 ± 0.0012 | +0.0558 ± 0.0027 (0.0037) | True | False |
| sensitivity: whole archive as prior history | lane C | >= 5 pre coins | >= 1 post coins | held-out: s > median | 420 (134 / 286) | +0.0838 ± 0.0059 | -0.0159 ± 0.0011 | +0.0997 ± 0.0059 (0.0042) | True | False |
| sensitivity: whole archive as prior history | lane C | >= 5 pre coins | >= 1 post coins | held-out pre-v1 | 182 (54 / 128) | +0.0680 ± 0.0107 | -0.0167 ± 0.0033 | +0.0847 ± 0.0112 (0.0082) | True | False |
| sensitivity: whole archive as prior history | lane C | >= 5 pre coins | >= 5 post coins | held-out: s > median | 205 (76 / 129) | +0.0706 ± 0.0031 | -0.0104 ± 0.0011 | +0.0811 ± 0.0040 (0.0034) | True | False |
| sensitivity: whole archive as prior history | lane C | >= 5 pre coins | >= 5 post coins | held-out pre-v1 | 52 (18 / 34) | +0.0313 ± 0.0068 | -0.0071 ± 0.0022 | +0.0383 ± 0.0067 (0.0066) | True | True |
| sensitivity: whole archive as prior history | lane C | >= 10 pre coins | >= 1 post coins | held-out: s > median | 262 (85 / 177) | +0.0829 ± 0.0053 | -0.0151 ± 0.0011 | +0.0981 ± 0.0054 (0.0043) | True | False |
| sensitivity: whole archive as prior history | lane C | >= 10 pre coins | >= 1 post coins | held-out pre-v1 | 133 (38 / 95) | +0.0758 ± 0.0154 | -0.0115 ± 0.0022 | +0.0873 ± 0.0145 (0.0092) | True | False |
| sensitivity: whole archive as prior history | lane C | >= 10 pre coins | >= 5 post coins | held-out: s > median | 166 (61 / 105) | +0.0723 ± 0.0037 | -0.0112 ± 0.0013 | +0.0835 ± 0.0044 (0.0035) | True | False |
| sensitivity: whole archive as prior history | lane C | >= 10 pre coins | >= 5 post coins | held-out pre-v1 | 46 (17 / 29) | +0.0331 ± 0.0070 | -0.0040 ± 0.0027 | +0.0371 ± 0.0071 (0.0075) | True | True |

**C2 criterion 2:** {"lane_W_separated_2se": true, "lane_W_provisional": false, "lane_C_separated_2se": true, "lane_C_provisional": false, "lane_C_members_nonzero": true}
