# 21d — per lead: rivals, the fastest rival's speed, and the position-1 edge (hot lane W, window, 1 SOL flip)

Rows read 525,642. Leads with ≥ 20 hot triggers: 616. "his" = the lead is one of the target's own copied wallets (from his 728 placed fills). Index gap 64 = his own p50 behind the lead; a rival inside 64 is one we would have to beat at his speed.

## 1. Cells: number of rivals × speed of the fastest rival

| population | rivals | fastest rival | n | coins | position-1 flip edge |
|---|---|---|---|---|---|
| all hot W | 0 | no rival | 13,698 | 6,163 | +0.0108 ± 0.0013 |
| all hot W | 1 | fastest rival at 64+ | 5,271 | 2,968 | +0.0144 ± 0.0017 |
| all hot W | 1 | fastest rival within 64 | 3,848 | 2,416 | +0.0559 ± 0.0027 |
| all hot W | 2-3 | fastest rival at 64+ | 6,062 | 3,184 | +0.0568 ± 0.0019 |
| all hot W | 2-3 | fastest rival within 64 | 8,088 | 3,775 | +0.0936 ± 0.0020 |
| all hot W | 4+ | fastest rival at 64+ | 5,122 | 2,618 | +0.1492 ± 0.0038 |
| all hot W | 4+ | fastest rival within 64 | 11,500 | 3,779 | +0.2143 ± 0.0038 |
| his leads | 0 | no rival | 418 | 309 | +0.1149 ± 0.0110 |
| his leads | 1 | fastest rival at 64+ | 208 | 175 | +0.0735 ± 0.0147 |
| his leads | 1 | fastest rival within 64 | 273 | 226 | +0.1540 ± 0.0138 |
| his leads | 2-3 | fastest rival at 64+ | 418 | 341 | +0.1186 ± 0.0093 |
| his leads | 2-3 | fastest rival within 64 | 723 | 494 | +0.1701 ± 0.0089 |
| his leads | 4+ | fastest rival at 64+ | 688 | 514 | +0.2266 ± 0.0098 |
| his leads | 4+ | fastest rival within 64 | 2,112 | 930 | +0.2794 ± 0.0076 |
| not his | 0 | no rival | 13,280 | 6,049 | +0.0075 ± 0.0013 |
| not his | 1 | fastest rival at 64+ | 5,063 | 2,861 | +0.0119 ± 0.0016 |
| not his | 1 | fastest rival within 64 | 3,575 | 2,290 | +0.0484 ± 0.0027 |
| not his | 2-3 | fastest rival at 64+ | 5,644 | 3,001 | +0.0522 ± 0.0019 |
| not his | 2-3 | fastest rival within 64 | 7,365 | 3,574 | +0.0861 ± 0.0020 |
| not his | 4+ | fastest rival at 64+ | 4,434 | 2,353 | +0.1372 ± 0.0041 |
| not his | 4+ | fastest rival within 64 | 9,388 | 3,471 | +0.1997 ± 0.0043 |

## 2. Leads: the 30 highest position-1 edges among leads with ≥ 20 triggers, with how beatable their rivals are

| lead | his? | n | share ≥2 rivals | rivals mean | fastest rival p25 / p50 | edge ± SE | second-half edge (n) |
|---|---|---|---|---|---|---|---|
| `5JTvwLFy1E…` |  | 20 | 1.00 | 10.3 | 2 / 2 | +1.211 ± 0.091 | — (0) |
| `6yVb4pxNwD…` | yes | 35 | 0.74 | 5.2 | 73 / 112 | +0.727 ± 0.057 | +0.504 (16) |
| `Gf2wYM2k5o…` |  | 21 | 0.81 | 8.6 | 9 / 19 | +0.609 ± 0.078 | +0.636 (16) |
| `5m1GCXJqvY…` |  | 21 | 0.81 | 7.0 | 3 / 22 | +0.544 ± 0.076 | +0.647 (12) |
| `PUMPRLSwFo…` | yes | 27 | 0.89 | 9.3 | 3 / 5 | +0.544 ± 0.058 | +0.534 (20) |
| `HSeCG7T2KC…` |  | 22 | 0.86 | 7.0 | 3 / 6 | +0.540 ± 0.075 | +0.570 (13) |
| `HodLXSGKAp…` | yes | 26 | 0.92 | 9.2 | 4 / 10 | +0.529 ± 0.060 | +0.538 (20) |
| `TWiNYzgnpq…` | yes | 25 | 0.84 | 8.4 | 3 / 7 | +0.514 ± 0.060 | +0.471 (18) |
| `DiCKcr9k9f…` | yes | 27 | 0.85 | 8.7 | 6 / 8 | +0.510 ± 0.062 | +0.481 (20) |
| `6QGRJVuAGg…` |  | 21 | 0.86 | 7.0 | 3 / 6 | +0.486 ± 0.070 | +0.552 (12) |
| `8MaVa9kdt3…` | yes | 27 | 0.89 | 8.9 | 7 / 42 | +0.485 ± 0.052 | +0.475 (21) |
| `HT5EVAzfn1…` |  | 20 | 0.80 | 8.4 | 7 / 18 | +0.484 ± 0.076 | +0.422 (16) |
| `ENGkTtUanF…` |  | 22 | 0.77 | 6.5 | 3 / 6 | +0.483 ± 0.085 | +0.584 (13) |
| `BprdjjAzFL…` | yes | 41 | 0.98 | 9.9 | 2 / 19 | +0.453 ± 0.050 | +0.382 (31) |
| `5YRgrP3mjG…` | yes | 64 | 0.73 | 4.8 | 37 / 126 | +0.433 ± 0.044 | +0.457 (18) |
| `BwPFmWgirM…` |  | 21 | 0.81 | 6.5 | 3 / 19 | +0.427 ± 0.056 | +0.437 (9) |
| `2Xjizmu5Fw…` | yes | 41 | 1.00 | 9.7 | 4 / 13 | +0.423 ± 0.050 | +0.349 (31) |
| `B8dc6dVcvL…` |  | 21 | 0.90 | 11.5 | 4 / 9 | +0.421 ± 0.063 | +0.320 (7) |
| `4GNQELSYdc…` |  | 20 | 0.95 | 12.8 | 2 / 3 | +0.415 ± 0.054 | +0.414 (7) |
| `4vw54BmAog…` | yes | 110 | 0.90 | 10.3 | 10 / 29 | +0.413 ± 0.025 | +0.376 (65) |
| `EsaeTGMeyi…` |  | 20 | 0.85 | 11.7 | 3 / 5 | +0.397 ± 0.050 | +0.340 (7) |
| `1HmLQuRJFT…` |  | 21 | 0.76 | 11.6 | 4 / 6 | +0.384 ± 0.066 | +0.544 (7) |
| `GijFWw4oNy…` | yes | 29 | 0.97 | 9.4 | 5 / 25 | +0.382 ± 0.054 | +0.366 (26) |
| `9LXWa7V3AE…` |  | 60 | 0.60 | 3.3 | 57 / 116 | +0.377 ± 0.022 | +0.382 (55) |
| `F9SEDR9c2Y…` |  | 21 | 0.86 | 11.3 | 4 / 12 | +0.374 ± 0.053 | +0.441 (7) |
| `J4iit8MmXd…` |  | 52 | 0.48 | 4.2 | 2 / 2 | +0.368 ± 0.077 | -0.006 (34) |
| `Hn2MNLTuPy…` | yes | 27 | 0.93 | 5.7 | 5 / 30 | +0.356 ± 0.045 | +0.356 (27) |
| `AMiZ7CFi8R…` |  | 22 | 0.82 | 11.0 | 5 / 9 | +0.344 ± 0.056 | +0.382 (7) |
| `GZ1yiJKTq8…` | yes | 34 | 0.94 | 5.9 | 6 / 17 | +0.340 ± 0.035 | +0.340 (34) |
| `6S8GezkxYU…` | yes | 20 | 0.65 | 3.2 | 4 / 15 | +0.335 ± 0.056 | +0.302 (14) |

## 3. His leads against the rest (leads with ≥ 20 hot triggers)

| group | leads | median share ≥2 rivals | median fastest-rival p50 | median edge |
|---|---|---|---|---|
| his leads | 83 | 0.8113207547169812 | 17 | 0.1768141304347826 |
| the other hot leads | 533 | 0.6708860759493671 | 27 | 0.0787615 |

