# W0–W3 — does the scorer's registration carry forward, and do its gates separate?

Confirmatory (section 3.1). Universe: 2466 wallets registered before the in-scope median slot 447073190 (of 3402 ever registered, dropped and demoted included), each judged only on its triggers after the median, ≥5 second-half coins. Follow-list snapshot: 2026-09-16T17:52:15Z (slot 447583931, 291 wallets). Excess = the wallet's 1 SOL flip at position 1 minus the same-cell crowd, leave-own-wallet-out, per-coin means first. SE = mint-cluster bootstrap, 400 draws.

## primary: second half, second-half baseline

wallets 1508, triggers 259,535, coins 11,155

| group | wallets | mean excess/SOL | ± SE | median | share > 0 |
|---|---|---|---|---|---|
| W0 all registered before the median | 1508 | +0.0550 | 0.0012 | +0.0322 | 0.76 |
| W0 still on the stop's follow list | 221 | +0.1008 | 0.0019 | +0.0663 | 0.98 |
| W0 not on the list | 1287 | +0.0471 | 0.0013 | +0.0252 | 0.73 |
| W1 busy share < 0.25 | 121 | +0.0569 | 0.0027 | +0.0306 | 0.79 |
| W1 busy share 0.25-0.5 | 260 | +0.0548 | 0.0019 | +0.0271 | 0.80 |
| W1 busy share 0.5-0.75 | 449 | +0.0630 | 0.0018 | +0.0384 | 0.82 |
| W1 busy share >= 0.75 | 678 | +0.0493 | 0.0019 | +0.0299 | 0.71 |
| W2 own entries in profit before the median | 1037 | +0.0681 | 0.0015 | +0.0403 | 0.81 |
| W2 own entries under water before the median | 320 | +0.0174 | 0.0017 | +0.0107 | 0.62 |
| W2 no first-half own rows | 151 | +0.0443 | 0.0038 | +0.0312 | 0.74 |
| W3 had age-0 triggers in the first half | 144 | +0.0183 | 0.0021 | +0.0088 | 0.55 |
| W3 never age-0 in the first half | 1364 | +0.0588 | 0.0013 | +0.0345 | 0.79 |

Trigger-level mean excess (check, two-way clustered wallet × coin): -0.0001 ± 0.0009, n 259,535, clusters (41763, 11155)

**Verdicts:**

- **W0**: +0.0550 ± 0.0012 (look: +0.065 ± 0.002) → passes = True
- **W1**: -0.0077 ± 0.0033 (look: +0.060 vs +0.063 (≈0)) → passes = False
- **W2**: -0.0507 ± 0.0021 (look: +0.019 vs +0.038 (−0.019)) → passes = False
- **W3**: -0.0405 ± 0.0024 (look: +0.036 vs +0.069 (−0.033)) → passes = False

## sensitivity: second half, all-window baseline

wallets 1508, triggers 259,538, coins 11,155

| group | wallets | mean excess/SOL | ± SE | median | share > 0 |
|---|---|---|---|---|---|
| W0 all registered before the median | 1508 | +0.0596 | 0.0012 | +0.0370 | 0.81 |
| W0 still on the stop's follow list | 221 | +0.1055 | 0.0019 | +0.0702 | 0.99 |
| W0 not on the list | 1287 | +0.0517 | 0.0013 | +0.0293 | 0.78 |
| W1 busy share < 0.25 | 121 | +0.0608 | 0.0027 | +0.0342 | 0.81 |
| W1 busy share 0.25-0.5 | 260 | +0.0592 | 0.0019 | +0.0319 | 0.83 |
| W1 busy share 0.5-0.75 | 449 | +0.0674 | 0.0018 | +0.0430 | 0.87 |
| W1 busy share >= 0.75 | 678 | +0.0544 | 0.0019 | +0.0339 | 0.76 |
| W2 own entries in profit before the median | 1037 | +0.0726 | 0.0015 | +0.0454 | 0.86 |
| W2 own entries under water before the median | 320 | +0.0225 | 0.0017 | +0.0147 | 0.68 |
| W2 no first-half own rows | 151 | +0.0490 | 0.0037 | +0.0352 | 0.76 |
| W3 had age-0 triggers in the first half | 144 | +0.0227 | 0.0021 | +0.0131 | 0.59 |
| W3 never age-0 in the first half | 1364 | +0.0635 | 0.0013 | +0.0387 | 0.83 |

Trigger-level mean excess (check, two-way clustered wallet × coin): +0.0041 ± 0.0009, n 259,538, clusters (41764, 11155)

**Verdicts:**

- **W0**: +0.0596 ± 0.0012 (look: +0.065 ± 0.002) → passes = True
- **W1**: -0.0064 ± 0.0033 (look: +0.060 vs +0.063 (≈0)) → passes = True
- **W2**: -0.0502 ± 0.0021 (look: +0.019 vs +0.038 (−0.019)) → passes = False
- **W3**: -0.0408 ± 0.0024 (look: +0.036 vs +0.069 (−0.033)) → passes = False

## sensitivity: second half before the v1 blind window (baseline second half)

wallets 267, triggers 30,857, coins 1,761

| group | wallets | mean excess/SOL | ± SE | median | share > 0 |
|---|---|---|---|---|---|
| W0 all registered before the median | 267 | +0.0276 | 0.0026 | +0.0137 | 0.66 |
| W0 still on the stop's follow list | 48 | +0.0842 | 0.0054 | +0.0522 | 0.94 |
| W0 not on the list | 219 | +0.0152 | 0.0026 | +0.0077 | 0.60 |
| W1 busy share < 0.25 | 24 | +0.0337 | 0.0053 | +0.0222 | 0.67 |
| W1 busy share 0.25-0.5 | 36 | +0.0214 | 0.0054 | +0.0107 | 0.67 |
| W1 busy share 0.5-0.75 | 72 | +0.0342 | 0.0048 | +0.0274 | 0.76 |
| W1 busy share >= 0.75 | 135 | +0.0246 | 0.0039 | +0.0109 | 0.60 |
| W2 own entries in profit before the median | 189 | +0.0408 | 0.0034 | +0.0222 | 0.74 |
| W2 own entries under water before the median | 76 | -0.0063 | 0.0037 | -0.0045 | 0.45 |
| W2 no first-half own rows | 2 | +0.0600 | 0.019 | +0.0697 | 1.00 |
| W3 had age-0 triggers in the first half | 47 | +0.0038 | 0.0049 | -0.0015 | 0.49 |
| W3 never age-0 in the first half | 220 | +0.0326 | 0.003 | +0.0165 | 0.70 |

Trigger-level mean excess (check, two-way clustered wallet × coin): -0.0063 ± 0.0014, n 30,857, clusters (9364, 1761)

**Verdicts:**

- **W0**: +0.0276 ± 0.0026 (look: +0.065 ± 0.002) → passes = True
- **W1**: -0.0091 ± 0.0064 (look: +0.060 vs +0.063 (≈0)) → passes = True
- **W2**: -0.0471 ± 0.0050 (look: +0.019 vs +0.038 (−0.019)) → passes = False
- **W3**: -0.0288 ± 0.0057 (look: +0.036 vs +0.069 (−0.033)) → passes = True

