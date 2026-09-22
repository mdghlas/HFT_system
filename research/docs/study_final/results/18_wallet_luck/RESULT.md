# 18 — skilled or lucky: how much of a wallet's record repeats

Plan: `PLAN.md`. Edge = 1 SOL, position 1, sold at the end of the next slot, net of fees and study tips; a wallet's edge = mean over its coins. Gates computed only from the first half, judged only on the second.

Wallets with ≥ 5 coins before: 6,172; of them with ≥ 3 coins after: 3,739.

## 1. Persistence

Rank correlation before ↔ after: **+0.710** (3,739 wallets).

| before-quintile | wallets | edge before | edge after ± SE | wallets positive after |
|---|---|---|---|---|
| 1 | 747 | -0.0341 | -0.0212 ± 0.0008 | 0.12 |
| 2 | 747 | -0.0193 | -0.0154 ± 0.0008 | 0.15 |
| 3 | 747 | -0.0040 | +0.0030 ± 0.0012 | 0.44 |
| 4 | 747 | +0.0252 | +0.0247 ± 0.0015 | 0.74 |
| 5 | 751 | +0.1324 | +0.1006 ± 0.0039 | 0.92 |

## 2. How much of a record is luck

True spread between wallets (SD of true edges): 0.0670; one coin's noise SD: 0.0930. Share of an n-coin record that is signal: n=5: 0.72, n=10: 0.84, n=20: 0.91, n=50: 0.96, n=100: 0.98.

## 3. Gates (from the first half), judged on the second half

| gate | wallets passing | trading after | wallets positive after | triggers/day after | flip after ± SE | hold5 after ± SE |
|---|---|---|---|---|---|---|
| G0 >=5 coins | 6,172 | 4,757 | 0.43 | 60549 | +0.0106 ± 0.0007 | +0.0109 ± 0.0012 |
| G0 >=5 coins | dev-side removed | 5,649 | 4,332 | 0.42 | 58056 | +0.0098 ± 0.0007 | +0.0103 ± 0.0012 |
| G0 >=5 coins | hot rows only | 6,172 | 676 | 0.87 | 4669 | +0.1290 ± 0.0034 | +0.1238 ± 0.0046 |
| G1 consistency gate | 1,651 | 1,443 | 0.84 | 18828 | +0.0525 ± 0.0013 | +0.0471 ± 0.0021 |
| G1 consistency gate | dev-side removed | 1,456 | 1,270 | 0.84 | 17676 | +0.0520 ± 0.0014 | +0.0463 ± 0.0022 |
| G1 consistency gate | hot rows only | 1,651 | 577 | 0.92 | 4257 | +0.1367 ± 0.0035 | +0.1316 ± 0.0047 |
| G2 lower bound > 0 (>=10 coins) | 553 | 508 | 0.92 | 9170 | +0.0651 ± 0.0018 | +0.0616 ± 0.0026 |
| G2 lower bound > 0 (>=10 coins) | dev-side removed | 505 | 460 | 0.92 | 8758 | +0.0643 ± 0.0018 | +0.0609 ± 0.0027 |
| G2 lower bound > 0 (>=10 coins) | hot rows only | 553 | 269 | 0.92 | 2787 | +0.1368 ± 0.0040 | +0.1295 ± 0.0053 |
| G3 consistency AND lower bound | 540 | 496 | 0.92 | 9002 | +0.0656 ± 0.0018 | +0.0620 ± 0.0026 |
| G3 consistency AND lower bound | dev-side removed | 493 | 449 | 0.92 | 8590 | +0.0649 ± 0.0018 | +0.0612 ± 0.0027 |
| G3 consistency AND lower bound | hot rows only | 540 | 267 | 0.92 | 2780 | +0.1368 ± 0.0040 | +0.1296 ± 0.0053 |
| NOT consistent | 4,521 | 3,314 | 0.25 | 41720 | -0.0083 ± 0.0005 | -0.0054 ± 0.0009 |
| dev-side wallets (>=3 coins, >= half from one creator) | 523 | 425 | 0.56 | 2492 | +0.0298 ± 0.0032 | +0.0249 ± 0.0057 |

Hot rows after the median from wallets with fewer than 5 coins before it: +0.0765 ± 0.0036 (n 8,464, wallets 3,307, coins 2,216).

