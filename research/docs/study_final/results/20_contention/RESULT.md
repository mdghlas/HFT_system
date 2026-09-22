# 20 — same-slot contention behind a trigger (n0 = buys of the coin behind the lead inside its slot)

Rows read: 525,642. share0 = triggers with NOBODY behind the lead in its slot (a same-slot copy is position 1 for free); share01 = at most one contender.

| population | n | share n0=0 | share n0≤1 | n0 histogram |
|---|---|---|---|---|
| C|hot=False | 50,194 | 0.429 | 0.594 | {'2-3': 9318, '1': 8304, '8+': 2023, '0': 21526, '4-7': 9023} |
| W|hot=False | 240,916 | 0.388 | 0.620 | {'0': 93509, '1': 55792, '2-3': 56467, '8+': 6783, '4-7': 28365} |
| W|hot=True | 74,165 | 0.156 | 0.317 | {'2-3': 22224, '1': 11941, '0': 11559, '4-7': 20572, '8+': 7869} |

## by age (lane W hot, lane C)

| population | n | share0 | share01 |
|---|---|---|---|
| C|hot=False|age=unknown | 50,194 | 0.429 | 0.594 |
| W|hot=True|age=0 | 20,769 | 0.077 | 0.234 |
| W|hot=True|age=1 | 547 | 0.172 | 0.327 |
| W|hot=True|age=2-20 | 11,171 | 0.144 | 0.288 |
| W|hot=True|age=21-300 | 21,467 | 0.181 | 0.338 |
| W|hot=True|age=300+ | 10,231 | 0.235 | 0.408 |
| W|hot=True|age=unknown | 9,980 | 0.196 | 0.382 |

## by trigger size (hot)

| population | n | share0 | share01 |
|---|---|---|---|
| W|hot=True|size=1-2 | 57,525 | 0.165 | 0.325 |
| W|hot=True|size=2-3 | 10,653 | 0.135 | 0.310 |
| W|hot=True|size=3-5 | 3,223 | 0.134 | 0.316 |
| W|hot=True|size=>=5 | 2,764 | 0.075 | 0.176 |

## per lead wallet / creator (hot rows, ≥ 20 triggers): 859 listed — the 25 least contested and the 10 most

| lane | lead | n | share0 | share01 |
|---|---|---|---|---|
| W | `7cp6zxvhxbfS…` | 48 | 0.77 | 0.90 |
| W | `3EF1xj2q1u3i…` | 26 | 0.73 | 0.92 |
| W | `Dc5jWrKdSTPh…` | 25 | 0.72 | 0.84 |
| W | `67ssv7q66uSc…` | 20 | 0.70 | 0.90 |
| W | `6KFomSJp1g8T…` | 39 | 0.67 | 0.79 |
| W | `2ba3hzYSfodn…` | 31 | 0.65 | 0.87 |
| W | `4uBwHYxrnYqN…` | 25 | 0.64 | 0.80 |
| W | `M973PBs8wz4k…` | 22 | 0.64 | 0.95 |
| W | `A8Z1ejQGk45E…` | 21 | 0.62 | 0.76 |
| W | `945TEaPnvq1p…` | 26 | 0.62 | 0.96 |
| W | `GgGFP5nWXsWu…` | 56 | 0.59 | 0.64 |
| W | `5a6ahL6Xd9Ka…` | 44 | 0.57 | 0.75 |
| W | `HTEqZXEfyDDw…` | 27 | 0.56 | 0.67 |
| W | `7j7uWebZAnS9…` | 28 | 0.54 | 0.71 |
| W | `HPj4dTYrLd4d…` | 37 | 0.51 | 0.68 |
| W | `BLJKFXmkquuW…` | 45 | 0.51 | 0.80 |
| W | `2o7X9WDFfvyc…` | 198 | 0.51 | 0.78 |
| W | `DhvMrV29pYmi…` | 46 | 0.50 | 0.89 |
| W | `9NLkzNtUokTD…` | 63 | 0.49 | 0.75 |
| W | `2uWRF2DtML2L…` | 39 | 0.49 | 0.74 |
| W | `6Cu6Nk5J2f7r…` | 23 | 0.48 | 0.78 |
| W | `HXHoJwF5p5L9…` | 23 | 0.48 | 0.78 |
| W | `Fr1crPdEsKSR…` | 32 | 0.47 | 0.75 |
| W | `5uNSPFVU24yg…` | 45 | 0.47 | 0.56 |
| W | `8rYxcCFLXpJF…` | 24 | 0.46 | 0.96 |
| W | `DJEKps5b5U7o…` | 33 | 0.00 | 0.21 |
| W | `HWHYdhjogZZY…` | 50 | 0.00 | 0.04 |
| W | `79LUfcNEu4Pf…` | 22 | 0.00 | 0.05 |
| W | `8qxGygDUVErQ…` | 21 | 0.00 | 0.00 |
| W | `3tpEYZ4zKmzt…` | 30 | 0.00 | 0.17 |
| W | `4y1Rn9x9iBus…` | 45 | 0.00 | 0.00 |
| W | `EN6A1F5ApL4G…` | 33 | 0.00 | 0.00 |
| W | `FNCHnhPYjWEw…` | 33 | 0.00 | 0.00 |
| W | `J5hSkdoCFYUW…` | 33 | 0.00 | 0.15 |
| W | `9i8dyLepAvhk…` | 25 | 0.00 | 0.12 |
