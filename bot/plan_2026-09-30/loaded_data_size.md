# loaded_accounts_data_size — measured on our landed trial transactions (2026-09-30)

Method: SIMD-0186 reading: sum over distinct keys of (data_len + 64) + sum over upgradeable-loader programs of (programdata_len + 64); absent account = 64; recommended = ceil((sum + 65536) / 32768) x 32768; cost = ceil(limit / 32768) x 8 CU.  RPC calls this run: 2 (the rest from the cache).

| kind | signature | slot | token program | keys | plain bytes | SIMD-186 bytes | recommended limit | cost CU |
|---|---|---|---|---|---|---|---|---|
| buy | `3p5CcULoWQa9fsku…` | 449238204 | Token-2022 | 25 | 12,854,470 | 12,856,326 | 12,943,360 | 3160 |
| sell | `4h1JzK935JH2pnbS…` | 449389346 | Token-2022 | 19 | 12,847,734 | 12,849,206 | 12,943,360 | 3160 |

Per token program (buys): {
 "Token-2022": {
  "simd186_bytes": 12856326,
  "recommended_limit": 12943360,
  "recommended_cost_cu": 3160,
  "signature": "3p5CcULoWQa9fskunuvdgQXPxAAktYw8aSyamEGWY4w9czVRyTPNbZN83jndruTYBy6kZrnB7UqVvQSa1qvCBu2V",
  "measured": true
 },
 "Token": {
  "simd186_bytes": 11582893,
  "recommended_limit": 11665408,
  "recommended_cost_cu": 2848,
  "measured": false,
  "swap": {
   "from": "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb",
   "to": "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
   "simd186_bytes_estimate": 11582893,
   "dest_program_bytes": 36,
   "dest_programdata_bytes": 108645,
   "ata_delta": -17,
   "note": "estimate, no landed transaction of ours on this program exists (0 of 252 trial buys): source program + programdata out, destination program (+ programdata) in, ATA 165<->182, mint kept as measured"
  }
 }
}

Per token program (sells): {
 "Token-2022": {
  "simd186_bytes": 12849206,
  "recommended_limit": 12943360,
  "recommended_cost_cu": 3160,
  "signature": "4h1JzK935JH2pnbS5H9xuBMPC7j85kdithYXk9GBQDSuQcBvdkooojLFEUvmrDQx8t8pSpsFWaYd5gnjeXgX1qmH",
  "measured": true
 },
 "Token": {
  "simd186_bytes": 11575773,
  "recommended_limit": 11665408,
  "recommended_cost_cu": 2848,
  "measured": false,
  "swap": {
   "from": "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb",
   "to": "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
   "simd186_bytes_estimate": 11575773,
   "dest_program_bytes": 36,
   "dest_programdata_bytes": 108645,
   "ata_delta": -17,
   "note": "estimate, no landed transaction of ours on this program exists (0 of 252 trial buys): source program + programdata out, destination program (+ programdata) in, ATA 165<->182, mint kept as measured"
  }
 }
}

Our programdata: 24621 bytes (the harness's LiteSVM fixture carries none — plan S3 section 1.1).


## buy `3p5CcULoWQa9fskunuvdgQXPxAAktYw8aSyamEGWY4w9czVRyTPNbZN83jndruTYBy6kZrnB7UqVvQSa1qvCBu2V`

| account | owner | exec | bytes | counted | note |
|---|---|---|---|---|---|
| `B5MvUwXdiW1NMM6QFFD3ssPKBujD4zMohncbM73Z2BQu` | `BPFLoaderUpg…` |  | 10,485,760 | 10,485,824 | programdata of 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P |
| `DoU57AYuPFu2QU514RktNPG22QhApEjnKxnBcu4BHDTY` | `BPFLoaderUpg…` |  | 1,382,061 | 1,382,125 | programdata of TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb |
| `75Uu23mqWBb8LM8vDppqC1mQAnCcBuLXhVaDezVMQLRw` | `BPFLoaderUpg…` |  | 948,989 | 949,053 | programdata of pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ |
| `2zDUdKRhBvygZ48QtLKfZEtP55i3Hd9VLvU97tbicMVo` | `BPFLoaderUpg…` |  | 24,621 | 24,685 | programdata of 3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii |
| `SysvarRecentB1ockHashes11111111111111111111` | `Sysvar111111…` |  | 6,008 | 6,072 |  |
| `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | `pfeeUxB6jkeY…` |  | 4,097 | 4,161 |  |
| `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | `6EF8rrecthR5…` |  | 1,087 | 1,151 |  |
| `Hq2wp8uJ9jCPsYgNHex8RtqdvMPfVGoYwjvF1ATiwn2Y` | `6EF8rrecthR5…` |  | 600 | 664 |  |
| `HTiNu87Tq5GCU8Chbrw44XDTKFRafooo4nJ8yj7Ppump` | `TokenzQdBNbL…` |  | 394 | 458 |  |
| `5YxQFdt3Tr9zJLvkFccqXVUwhdTWJQc1fFg2YPbxvxeD` | `pfeeUxB6jkeY…` |  | 208 | 272 |  |
| `3en5Hs8uGCmNVobHHoDG8KcNxSQjVANj4sUvHoL1XebL` | `TokenzQdBNbL…` |  | 170 | 234 |  |
| `9tMX55jSSfDuBRB3Kc5ehy55G4iL92nvtFmvaZEPN3M5` | `6EF8rrecthR5…` |  | 151 | 215 |  |
| `X4SGdmzKw5ht54gfU1WSb9XauSGuKmEXtukVg82aNrV` | `6EF8rrecthR5…` |  | 137 | 201 |  |
| `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `BPFLoaderUpg…` | y | 36 | 100 | pump.fun program |
| `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | `BPFLoaderUpg…` | y | 36 | 100 |  |
| `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | `BPFLoaderUpg…` | y | 36 | 100 |  |
| `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii` | `BPFLoaderUpg…` | y | 36 | 100 | our executor program |
| `ComputeBudget111111111111111111111111111111` | `NativeLoader…` | y | 22 | 86 |  |
| `11111111111111111111111111111111` | `NativeLoader…` | y | 21 | 85 |  |
| `SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |
| `4ACfpUFoaSD9bfPdeu6DBt89gB6ENTeHBXCAi87NhDEE` | `111111111111…` |  | 0 | 64 |  |
| `62qc2CNXwrYqQScmEdiZFFAnJR262PxWEuNQtxfafNgV` | `111111111111…` |  | 0 | 64 |  |
| `795cr9oXSmVca3M8X6jDvNxKvJRS6CCZGRUPftezpjkw` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |
| `D45ypzPZchiikc5QxU54QiNrE13CXES2LY9yeRbfgoPi` | `111111111111…` |  | 0 | 64 |  |
| `GgiqreVUQeLonShLN7UP7BRjNcJq5tHpyTvWjj4rU4gY` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |
| `8msjYZejUYVoukijsEYDyLG9nwjrRDQRhZpykAxJYvBW` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |
| `8x2xqyMJ4cwkKQqp7N2b4Xbx2tekFh3A6s1mMdr3u9di` | `111111111111…` |  | 0 | 64 |  |
| `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | `111111111111…` |  | 0 | 64 |  |
| `HsrNDRsrCNBbv2xt9cpKEqKLDz8XU9Bc5VDRVEVdL2EF` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |

## sell `4h1JzK935JH2pnbS5H9xuBMPC7j85kdithYXk9GBQDSuQcBvdkooojLFEUvmrDQx8t8pSpsFWaYd5gnjeXgX1qmH`

| account | owner | exec | bytes | counted | note |
|---|---|---|---|---|---|
| `B5MvUwXdiW1NMM6QFFD3ssPKBujD4zMohncbM73Z2BQu` | `BPFLoaderUpg…` |  | 10,485,760 | 10,485,824 | programdata of 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P |
| `DoU57AYuPFu2QU514RktNPG22QhApEjnKxnBcu4BHDTY` | `BPFLoaderUpg…` |  | 1,382,061 | 1,382,125 | programdata of TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb |
| `75Uu23mqWBb8LM8vDppqC1mQAnCcBuLXhVaDezVMQLRw` | `BPFLoaderUpg…` |  | 948,989 | 949,053 | programdata of pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ |
| `2zDUdKRhBvygZ48QtLKfZEtP55i3Hd9VLvU97tbicMVo` | `BPFLoaderUpg…` |  | 24,621 | 24,685 | programdata of 3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii |
| `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | `pfeeUxB6jkeY…` |  | 4,097 | 4,161 |  |
| `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | `6EF8rrecthR5…` |  | 1,087 | 1,151 |  |
| `3WLScHaLLyA5PVCT48gWhKhseBcomv2Tjf1HhYNBAZgC` | `TokenzQdBNbL…` |  | 403 | 467 |  |
| `GXPFM2caqTtQYC2cJ5yJRi9VDkpsYZXzYdwYpGnLmtDL` | `pfeeUxB6jkeY…` |  | 208 | 272 |  |
| `SkCfjkhPMaRy9vmYRLWLp9hdZehwBH98hrd5C6KmUL2` | `TokenzQdBNbL…` |  | 170 | 234 |  |
| `GircA6wHqrkQGwYiRoGKMr9gMHu9ozDhspmw41TUufLd` | `6EF8rrecthR5…` |  | 151 | 215 |  |
| `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `BPFLoaderUpg…` | y | 36 | 100 | pump.fun program |
| `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | `BPFLoaderUpg…` | y | 36 | 100 |  |
| `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | `BPFLoaderUpg…` | y | 36 | 100 |  |
| `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii` | `BPFLoaderUpg…` | y | 36 | 100 | our executor program |
| `ComputeBudget111111111111111111111111111111` | `NativeLoader…` | y | 22 | 86 |  |
| `11111111111111111111111111111111` | `NativeLoader…` | y | 21 | 85 |  |
| `SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |
| `4Z9cCZCrLsoKdESraLt9ECRUxNYJaBfjBvAajLLfz445` | `111111111111…` |  | 0 | 64 |  |
| `4vieeGHPYPG2MmyPRcYjdiDmmhN3ww7hsFNap8pVN3Ey` | `111111111111…` |  | 0 | 64 |  |
| `7hTckgnGnLQR6sdH7YkqFTAA7VwTfYFaZ6EhEsU3saCX` | `111111111111…` |  | 0 | 64 |  |
| `FqpfzDANCE5EYQwyG8UHw4zFZgETYbv5NL3kMZazF8Vh` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |
| `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | `111111111111…` |  | 0 | 64 |  |
| `EgWt3yrRgaBMrb6p6ACUtcAFLhGfZ9rSjQ5qHwEmx3es` | `<absent>…` |  | 0 | 64 | absent at read time (created in the transaction, or empty) |
