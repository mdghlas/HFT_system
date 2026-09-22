# 15 — hot-wallet triggers (walk-forward class, every in-scope trigger): edge per SOL by size and fill

Descriptive. `hot` = the recorder's walk-forward rule at trigger time (≥ 2 prior triggers, median net inflow over the next 5 slots ≥ 1 SOL, price ≥ 1.10× after 5 slots on ≥ 50% of them). Fill positions are all inside the trigger's slot: p0 directly behind the trigger, p1 behind it and its own side wallets, p2 one other buyer also ahead, pL the end of the slot. SE clustered by coin.


## all

| size / fill / exit | first half | second half |
|---|---|---|
| s1p0_flip | +0.2196 ± 0.0061 (n 23,983, coins 5,772, win 0.81) | +0.1620 ± 0.0032 (n 29,606, coins 6,063, win 0.78) |
| s1p1_flip | +0.0876 ± 0.0021 (n 23,983, coins 5,772, win 0.69) | +0.0901 ± 0.0017 (n 29,606, coins 6,063, win 0.68) |
| s2p1_flip | +0.0843 ± 0.0020 (n 23,983, coins 5,772, win 0.69) | +0.0869 ± 0.0017 (n 29,606, coins 6,063, win 0.69) |
| s3p1_flip | +0.0807 ± 0.0019 (n 23,983, coins 5,772, win 0.69) | +0.0833 ± 0.0016 (n 29,606, coins 6,063, win 0.68) |
| s1p1_hold5 | +0.0905 ± 0.0027 (n 23,983, coins 5,772, win 0.66) | +0.1026 ± 0.0024 (n 29,606, coins 6,063, win 0.68) |
| s2p1_hold5 | +0.0869 ± 0.0026 (n 23,983, coins 5,772, win 0.66) | +0.0987 ± 0.0024 (n 29,606, coins 6,063, win 0.68) |
| s3p1_hold5 | +0.0829 ± 0.0025 (n 23,983, coins 5,772, win 0.66) | +0.0945 ± 0.0023 (n 29,606, coins 6,063, win 0.68) |
| s1p2_flip | +0.0481 ± 0.0018 (n 23,983, coins 5,772, win 0.55) | +0.0492 ± 0.0015 (n 29,606, coins 6,063, win 0.55) |
| s1p2_hold5 | +0.0513 ± 0.0025 (n 23,983, coins 5,772, win 0.56) | +0.0614 ± 0.0022 (n 29,606, coins 6,063, win 0.58) |
| s1pL_flip | -0.0057 ± 0.0010 (n 23,983, coins 5,772, win 0.25) | -0.0050 ± 0.0008 (n 29,606, coins 6,063, win 0.27) |
| s1pL_hold5 | -0.0015 ± 0.0021 (n 23,983, coins 5,772, win 0.38) | +0.0073 ± 0.0018 (n 29,606, coins 6,063, win 0.40) |

## age>=1

| size / fill / exit | first half | second half |
|---|---|---|
| s1p0_flip | +0.1200 ± 0.0033 (n 13,639, coins 3,150, win 0.75) | +0.1250 ± 0.0032 (n 17,200, coins 3,273, win 0.75) |
| s1p1_flip | +0.1016 ± 0.0031 (n 13,639, coins 3,150, win 0.71) | +0.1032 ± 0.0025 (n 17,200, coins 3,273, win 0.71) |
| s2p1_flip | +0.0977 ± 0.0029 (n 13,639, coins 3,150, win 0.71) | +0.0995 ± 0.0024 (n 17,200, coins 3,273, win 0.71) |
| s3p1_flip | +0.0935 ± 0.0028 (n 13,639, coins 3,150, win 0.71) | +0.0954 ± 0.0023 (n 17,200, coins 3,273, win 0.71) |
| s1p1_hold5 | +0.0962 ± 0.0036 (n 13,639, coins 3,150, win 0.67) | +0.1023 ± 0.0034 (n 17,200, coins 3,273, win 0.68) |
| s2p1_hold5 | +0.0924 ± 0.0035 (n 13,639, coins 3,150, win 0.67) | +0.0984 ± 0.0032 (n 17,200, coins 3,273, win 0.68) |
| s3p1_hold5 | +0.0883 ± 0.0034 (n 13,639, coins 3,150, win 0.67) | +0.0942 ± 0.0031 (n 17,200, coins 3,273, win 0.68) |
| s1p2_flip | +0.0621 ± 0.0027 (n 13,639, coins 3,150, win 0.59) | +0.0614 ± 0.0022 (n 17,200, coins 3,273, win 0.59) |
| s1p2_hold5 | +0.0575 ± 0.0033 (n 13,639, coins 3,150, win 0.58) | +0.0608 ± 0.0031 (n 17,200, coins 3,273, win 0.59) |
| s1pL_flip | -0.0029 ± 0.0014 (n 13,639, coins 3,150, win 0.29) | -0.0035 ± 0.0012 (n 17,200, coins 3,273, win 0.29) |
| s1pL_hold5 | -0.0057 ± 0.0028 (n 13,639, coins 3,150, win 0.38) | -0.0033 ± 0.0024 (n 17,200, coins 3,273, win 0.39) |

## age0_or_unknown

| size / fill / exit | first half | second half |
|---|---|---|
| s1p0_flip | +0.3509 ± 0.0125 (n 10,344, coins 3,990, win 0.89) | +0.2134 ± 0.0064 (n 12,406, coins 4,186, win 0.83) |
| s1p1_flip | +0.0692 ± 0.0026 (n 10,344, coins 3,990, win 0.66) | +0.0721 ± 0.0022 (n 12,406, coins 4,186, win 0.65) |
| s2p1_flip | +0.0667 ± 0.0025 (n 10,344, coins 3,990, win 0.67) | +0.0695 ± 0.0021 (n 12,406, coins 4,186, win 0.65) |
| s3p1_flip | +0.0637 ± 0.0024 (n 10,344, coins 3,990, win 0.66) | +0.0665 ± 0.0021 (n 12,406, coins 4,186, win 0.65) |
| s1p1_hold5 | +0.0830 ± 0.0040 (n 10,344, coins 3,990, win 0.65) | +0.1031 ± 0.0034 (n 12,406, coins 4,186, win 0.68) |
| s2p1_hold5 | +0.0796 ± 0.0038 (n 10,344, coins 3,990, win 0.65) | +0.0991 ± 0.0032 (n 12,406, coins 4,186, win 0.68) |
| s3p1_hold5 | +0.0758 ± 0.0037 (n 10,344, coins 3,990, win 0.65) | +0.0947 ± 0.0031 (n 12,406, coins 4,186, win 0.68) |
| s1p2_flip | +0.0296 ± 0.0020 (n 10,344, coins 3,990, win 0.50) | +0.0323 ± 0.0017 (n 12,406, coins 4,186, win 0.50) |
| s1p2_hold5 | +0.0430 ± 0.0034 (n 10,344, coins 3,990, win 0.54) | +0.0623 ± 0.0030 (n 12,406, coins 4,186, win 0.57) |
| s1pL_flip | -0.0094 ± 0.0012 (n 10,344, coins 3,990, win 0.21) | -0.0072 ± 0.0011 (n 12,406, coins 4,186, win 0.23) |
| s1pL_hold5 | +0.0040 ± 0.0031 (n 10,344, coins 3,990, win 0.38) | +0.0220 ± 0.0027 (n 12,406, coins 4,186, win 0.42) |
