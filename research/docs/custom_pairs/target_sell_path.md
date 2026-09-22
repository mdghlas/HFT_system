# Target wallet — the SELL path and the exit economics (Task D2)

Wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`. Window slot 445,691,021 → 445,989,418 (2026-09-09 19:30:47Z → 2026-09-10 21:44:39Z, 26.2 h).
Every discriminator, argument and offset below was decoded from base58 instruction data returned by `getTransaction` (jsonParsed, maxSupportedTransactionVersion 0). Labeller output is not used anywhere.

## 1. The one-line answer

**Every** non-SOL-quoted sell in the window goes through the custom router `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` — never as a top-level pump instruction — and the router's only argument is an absolute **`tokens_to_keep`** target. `tokens_to_keep = 0` means dump everything. `min_out` is **zero on all 361 sell chunks**. Proceeds are paid in the quote asset and **are never converted back to SOL**, in that transaction or any later one.

| router opcode | data length | CPI'd program / instruction | successful | failed |
|---|---|---|---|---|
| `0x1f` | 17 B: `[0]` opcode, `[1:9]` u64 `tokens_to_keep`, `[9:17]` u64 `min_quote_out` | pump.fun `6EF8..` `sell_v2` `5df6823ce7e940b2` | 122 | 261 |
| `0x0c` | 9 B: `[0]` opcode, `[1:9]` u64 `tokens_to_keep` | Raydium LaunchLab `LanMV9sA..` `sell_exact_in` `9527de9bd37c981a` | 228 | 444 |
| `0x12` | 9 B: `[0]` opcode, `[1:9]` u64 `tokens_to_keep` | Raydium CPMM `CPMMoo8L..` `swap_base_input` `8fbe5adac41e33de` | 11 | 196 |
| `0x07` (sibling router `3hGfV..`) | 17 B, same layout | pump.fun `sell` `33e685a4017f83ad` — the **SOL-quoted** control path | — | — |

The buys are the mirror image: 96 of 100 are **top-level direct program calls** (44 × pump `buy_exact_quote_in_v2` `c2ab1c46684d5b2f`, 52 × LaunchLab `buy_exact_in` `faea0d7bd59c13ec`), only 2 via router `3hGfV` `0x1e`. Buys always carry a non-zero `minimum_amount_out`; sells never do.

## 2. Decoded sells

### `DDKkC4MfBKTVRhfKf5eAwfDy8b4D5B2t8uRVVEZF26zbDbzrniTvs2Dot3A5Nv7rYFk1hQkoS41gX5EBshREK34`
**SELL 1 of 1 - USDC-quoted pump.fun coin, full dump** — slot 445693907, pumpfun_bonding_curve, coin `7U5vgQafT3mxnx3osr5FQn51MpeNLZxyUnn4GRh2pump`, quote **USDC**.

Path: custom router GsaJ3 opcode 0x1f -> CPI pump.fun 6EF8.. sell_v2

```
[0] ComputeBudget              0200710200900f000002                     cu_limit=160000 trigger_id=3984 lane=2
[1] target router GsaJ3 (sibling) 1f00000000000000000000000000000000       0x1f {"tokens_to_keep": 0, "min_out": 0}
   └[1.0] h2 pump.fun bonding curve 5df6823ce7e940b2 pump sell_v2 {"amount(tokens) [8:16]": 7688149040905, "min_quote_out [16:24]": 0}
   └[1.1] h3 pump fee program       9aed8a5ca202a2bb pump fee program get_fees_with_quote_mint {}
   └[1.2] h3 Token-2022             transferChecked {"mint": "7U5vgQafT3mxnx3osr5FQn51MpeNLZxyUnn4GRh2pump", "tokenAmount": {"amount": "7688149040905", "decimals"
   └[1.3] h3 SPL Token              transferChecked {"mint": "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", "tokenAmount": {"amount": "103246", "decimals": 6, "u
   └[1.4] h3 SPL Token              transferChecked {"mint": "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", "tokenAmount": {"amount": "33984927", "decimals": 6, 
   └[1.5] h3 SPL Token              transferChecked {"mint": "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", "tokenAmount": {"amount": "163472", "decimals": 6, "u
   └[1.6] h3 SPL Token              transferChecked {"mint": "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", "tokenAmount": {"amount": "163472", "decimals": 6, "u
   └[1.7] h3 pump.fun bonding curve e445a52e51cb9a1d anchor event CPI (log) {}
[2] Token-2022                 {"info": {"account": "3SjkUaJhd58vqQ6eXrLmFdD47Jcrym5MoQLdrgftAYDC", "destination": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG", "owner": "2CQgjcdN
[3] System                     {"info": {"destination": "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5", "lamports": 110000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** tokens_to_keep = 0 at bytes [1:9] of 1f00000000000000000000000000000000; the router read the wallet ATA balance and put 7,688,149,040,905 into the inner sell_v2 amount field (bytes [8:16] of 5df6823ce7e940b2097f6409fe06000000000...)
- **proceeds in:** USDC (EPjFWdd5..)
- **swapped back to SOL?** NO - not in this transaction and not in any later transaction in the window; the USDC stays in the wallet ATA 6mKNrzGAi6pYszVvk1eUBAirzN66qaMyBcojKFZdDEeL
- **gross quote out of the pool:** 34415117 → **net to wallet:** 33984927 (fee 125.0 bps)
  - fee 163472 → BMqY71czEnfwxTp7zTc3Wdkushpn8VfSJ6NGZX11djM1 (owner G5UZAVbAf46s.., pump fee recipient)
  - fee 163472 → 4EcDKGwpgYLVnMmjJCDrUN2DVLQKSpSKyMhqU1GbuMsv (owner 5cjcW9wExnJ.., second pump fee recipient)
  - fee 103246 → 5d8nKdZoynWkL3Ljz1CWYnpBjYNNzcg7VWTHA97M3cpY (owner B17Y67n9scC.., creator vault)
- signer SOL delta 2042600 lamports (tx fee 5000, tip 110000, ATA rent refund 2157600)

### `2cnecLrpJGf1XE9SVinWHC9d5NqpxMDcMF3zzJmSeveKFx4nSfKaaYjDicuv1m2zkK16XHbqGuSZxZLWvdGvdv4J`
**SELL 1 of 1 - SPYx-quoted pump.fun coin, full dump 5 slots after the buy** — slot 445778240, pumpfun_bonding_curve, coin `CWMy6qBC8P5kAKES7wMD8ttMuvHJxVJgnRasBpvxpump`, quote **SPYx**.

Path: custom router GsaJ3 opcode 0x1f -> CPI pump.fun 6EF8.. sell_v2

```
[0] ComputeBudget              0200710200e70f000002                     cu_limit=160000 trigger_id=4071 lane=2
[1] target router GsaJ3 (sibling) 1f00000000000000000000000000000000       0x1f {"tokens_to_keep": 0, "min_out": 0}
   └[1.0] h2 pump.fun bonding curve 5df6823ce7e940b2 pump sell_v2 {"amount(tokens) [8:16]": 73951553970823, "min_quote_out [16:24]": 0}
   └[1.1] h3 pump fee program       9aed8a5ca202a2bb pump fee program get_fees_with_quote_mint {}
   └[1.2] h3 Token-2022             transferChecked {"mint": "CWMy6qBC8P5kAKES7wMD8ttMuvHJxVJgnRasBpvxpump", "tokenAmount": {"amount": "73951553970823", "decimals
   └[1.3] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "180262", "decimals": 8, "ui
   └[1.4] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "59336191", "decimals": 8, "
   └[1.5] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "285415", "decimals": 8, "ui
   └[1.6] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "285415", "decimals": 8, "ui
   └[1.7] h3 pump.fun bonding curve e445a52e51cb9a1d anchor event CPI (log) {}
[2] Token-2022                 {"info": {"account": "GLxjtUnxDLwiqGrZYBMkwhbyBF29yTvq6fwSCHuVcxzw", "destination": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG", "owner": "2CQgjcdN
[3] System                     {"info": {"destination": "node1L7Xat2tSkRNNi6TSuUScMYfj64ovhr2aceJm9g", "lamports": 1000000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** tokens_to_keep = 0; inner sell_v2 amount = 73,951,553,970,823 = the entire ATA balance; min_quote_out = 0
- **proceeds in:** SPYx (Token-2022 S&P xStock)
- **swapped back to SOL?** NO - never; SPYx accumulates in ATA HQEXr7qWJmw8YwxxJBP6m4zbpfhuFcFcZbQM9BGWgMYq
- **gross quote out of the pool:** 60087283 → **net to wallet:** 59336191 (fee 125.0 bps)
  - fee 285415 → 41Vaob3Xmc3QJGzaGQFvtC6MaUmM3cQntzx8jBR2jv4r (owner G5UZAVbAf46s..)
  - fee 285415 → 2j2Wm47KSgbZK69Hynss2mTeLypyx1obVGxQybVDPcS8 (owner 3BpXnfJaUTi..)
  - fee 180262 → HiBeEwBgN6GhCiFa231VoSWAsrUn1f9BR9ByDs6KTssP (owner B17Y67n9scC.., creator vault)
- signer SOL delta 1152600 lamports (tx fee 5000, tip 1000000, ATA rent refund 2157600)

### `4wZPeKqdt4ywuQix3ZuAnKd7FgNTq7kudbkBfUH1K486WtZeKoyosNsjLX195Axy2honmnAA6hmEbppZyUF4v1ES`
**SELL chunk 1 of 5 - NVDAx-quoted pump.fun coin, PARTIAL sell with a non-zero keep** — slot 445959258, pumpfun_bonding_curve, coin `A7dJiwmmAkjtiF4K3suvFQeHtiqxSTHYgryCgjFupump`, quote **NVDAx**.

Path: custom router GsaJ3 opcode 0x1f -> CPI pump.fun sell_v2

```
[0] ComputeBudget              02007102003304000001                     cu_limit=160000 trigger_id=1075 lane=1
[1] target router GsaJ3 (sibling) 1f97da6d58f91400000000000000000000       0x1f {"tokens_to_keep": 23061163006615, "min_out": 0}
   └[1.0] h2 pump.fun bonding curve 5df6823ce7e940b2 pump sell_v2 {"amount(tokens) [8:16]": 9883355574240, "min_quote_out [16:24]": 0}
   └[1.1] h3 pump fee program       9aed8a5ca202a2bb pump fee program get_fees_with_quote_mint {}
   └[1.2] h3 Token-2022             transferChecked {"mint": "A7dJiwmmAkjtiF4K3suvFQeHtiqxSTHYgryCgjFupump", "tokenAmount": {"amount": "9883355574240", "decimals"
   └[1.3] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "135606", "decimals": 8, "ui
   └[1.4] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "44636944", "decimals": 8, "
   └[1.5] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "214709", "decimals": 8, "ui
   └[1.6] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "214710", "decimals": 8, "ui
   └[1.7] h3 pump.fun bonding curve e445a52e51cb9a1d anchor event CPI (log) {}
[2] System                     {"info": {"destination": "node1CVxtFas2Pw5Vcf86Pq89Hqx4jveo1ntY7ARFMK", "lamports": 1000000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** NOT everything: tokens_to_keep = 23,061,163,006,615 (bytes [1:9] = 97da6d58f9140000). Pre-balance 32,944,518,580,855, post-balance 23,061,163,006,615 EXACTLY equal to the keep field; the router derived the inner sell_v2 amount 9,883,355,574,240 = balance - keep
- **proceeds in:** NVDAx
- **swapped back to SOL?** NO
- **gross quote out of the pool:** 45201969 → **net to wallet:** 44636944 (fee 125.0 bps)
  - fee 214710 → BLiA6X2t21RJSqnFoibxbZWfYyfoGf7GAvrETeWD14T6 (owner G5UZAVbAf46s..)
  - fee 214709 → GzgNJF3DT1rSDjttZ4cw6HuaqMgYXG5ZSSjHvmCLWWbk (owner 3BpXnfJaUTi..)
  - fee 135606 → GyfSFbtG7G9hVnQQcF15AaBW4morNNbX9uF9rwRotjxg (owner B17Y67n9scC.., creator vault)
- signer SOL delta -1005000 lamports (tx fee 5000, tip 1000000, ATA rent refund 0)

### `3kGq6Vg42ZMTbg7V6ieEwmnPSHvB6Q9LgvBWUNQeZjk12KT5TYG4ddZefgCBXFxooHNYLrkbULtTnYgHNqSJBH5b`
**SELL chunk 5 of 5 (final flush) of the second entry in the same NVDAx coin** — slot 445959389, pumpfun_bonding_curve, coin `A7dJiwmmAkjtiF4K3suvFQeHtiqxSTHYgryCgjFupump`, quote **NVDAx**.

Path: custom router GsaJ3 opcode 0x1f -> CPI pump.fun sell_v2

```
[0] ComputeBudget              02007102003304000001                     cu_limit=160000 trigger_id=1075 lane=1
[1] target router GsaJ3 (sibling) 1f00000000000000000000000000000000       0x1f {"tokens_to_keep": 0, "min_out": 0}
   └[1.0] h2 pump.fun bonding curve 5df6823ce7e940b2 pump sell_v2 {"amount(tokens) [8:16]": 1046502067570, "min_quote_out [16:24]": 0}
   └[1.1] h3 pump fee program       9aed8a5ca202a2bb pump fee program get_fees_with_quote_mint {}
   └[1.2] h3 Token-2022             transferChecked {"mint": "A7dJiwmmAkjtiF4K3suvFQeHtiqxSTHYgryCgjFupump", "tokenAmount": {"amount": "1046502067570", "decimals"
   └[1.3] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "9602", "decimals": 8, "uiAm
   └[1.4] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "3160336", "decimals": 8, "u
   └[1.5] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "15202", "decimals": 8, "uiA
   └[1.6] h3 Token-2022             transferChecked {"mint": "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh", "tokenAmount": {"amount": "15202", "decimals": 8, "uiA
   └[1.7] h3 pump.fun bonding curve e445a52e51cb9a1d anchor event CPI (log) {}
[2] Token-2022                 {"info": {"account": "7fePnL7x3bjetbRXpk59fqHpimZYbDoSNW2RdJQsZLvY", "destination": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG", "owner": "2CQgjcdN
[3] System                     {"info": {"destination": "node1VwH169UqyJHr5MYCH3EBuwrdvn5KHXAkhEEfav", "lamports": 1000000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** tokens_to_keep = 0 -> dump the remainder. Pre 1,046,502,067,570 -> post 0; inner sell_v2 amount = 1,046,502,067,570 (bytes [8:16] = 724d62a8f3000000). The keep of the PREVIOUS chunk (f3a8624d72 = 1,046,502,067,570) is exactly this amount, proving the ladder is client-computed
- **proceeds in:** NVDAx
- **swapped back to SOL?** NO
- **gross quote out of the pool:** 3200342 → **net to wallet:** 3160336 (fee 125.0 bps)
  - fee 40006 → pump fee recipients + creator vault (3 transferChecked: 15,202 + 15,202 + 9,602)
- signer SOL delta 1152600 lamports (tx fee 5000, tip 0, ATA rent refund 2157600)

### `57o5RaD7TsTy2pP4ZAvvPAMtTq2PTphCY15mhL9K9EAz83DjwhKfj3mxXts2DGAZfRrxdPFyBxmg1Vrk9bciBdGC`
**SELL chunk 1 of 6 - SPYx-quoted Raydium LaunchLab coin** — slot 445980767, raydium_launchlab, coin `AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi`, quote **SPYx**.

Path: custom router GsaJ3 opcode 0x0c -> CPI Raydium LaunchLab sell_exact_in

```
[0] ComputeBudget              02f0490200af30000001                     cu_limit=150000 trigger_id=12463 lane=1
[1] target router GsaJ3 (sibling) 0cfe0fa75dcd2a0000                       0x0c {"tokens_to_keep": 47061527891966}
   └[1.0] h2 Raydium LaunchLab      9527de9bd37c981a launchlab sell_exact_in {"amount_in(tokens) [8:16]": 8403844266420, "minimum_amount_out [16:24]": 0, "share_fee_rate [24:32]": 0}
   └[1.1] h3 Raydium LaunchLab      e445a52e51cb9a1d anchor event CPI (log) {}
   └[1.2] h3 Token-2022             transferChecked {"mint": "AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi", "tokenAmount": {"amount": "8403844266420", "decimals"
   └[1.3] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "11466984", "decimals": 8, "
   └[1.4] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "116121", "decimals": 8, "ui
[2] System                     {"info": {"destination": "node1EoLojAvoUmyDytcvgdXs6GPtY3zpQXPCRVncEA", "lamports": 1000000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** NOT everything: tokens_to_keep = 47,061,527,891,966 (fe0fa75dcd2a0000). Pre 55,465,372,158,386 -> post 47,061,527,891,966 = keep exactly; inner amount_in 8,403,844,266,420 = balance - keep; minimum_amount_out = 0
- **proceeds in:** SPYx
- **swapped back to SOL?** NO
- **gross quote out of the pool:** 11612136 → **net to wallet:** 11466984 (fee 125.0 bps)
  - fee 29031 → LaunchLab protocol_fee (accrued in vault, TradeEvent u64@112)
  - fee 116121 → CQyewq7mj1yoQbWzdHkuyVJNAhApuFoNosmvNzAq2XCR platform_fee (TradeEvent u64@120)
- **extra:** the coin mint AEA6Cfp.. is Token-2022 WITH a 100 bps transfer fee: wallet sent 8,403,844,266,420, pool received 8,319,805,823,755, 84,038,442,665 withheld
- signer SOL delta -1005000 lamports (tx fee 5000, tip 1000000, ATA rent refund 0)

### `5fPNVxxiFAGhjv6Sb9uNMHBMxxhjZToGobTLLHUjSMufdGAXa6us9d5FERyJby61q2LZVfApGKL57daLdzdoUo8e`
**SELL chunk 4 of 4 (final flush) of the second entry in the same LaunchLab coin** — slot 445981547, raydium_launchlab, coin `AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi`, quote **SPYx**.

Path: custom router GsaJ3 opcode 0x0c -> CPI LaunchLab sell_exact_in

```
[0] ComputeBudget              02f0490200e630000001                     cu_limit=150000 trigger_id=12518 lane=1
[1] target router GsaJ3 (sibling) 0c0000000000000000                       0x0c {"tokens_to_keep": 0}
   └[1.0] h2 Raydium LaunchLab      9527de9bd37c981a launchlab sell_exact_in {"amount_in(tokens) [8:16]": 9082537363440, "minimum_amount_out [16:24]": 0, "share_fee_rate [24:32]": 0}
   └[1.1] h3 Raydium LaunchLab      e445a52e51cb9a1d anchor event CPI (log) {}
   └[1.2] h3 Token-2022             transferChecked {"mint": "AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi", "tokenAmount": {"amount": "9082537363440", "decimals"
   └[1.3] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "11340452", "decimals": 8, "
   └[1.4] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "114840", "decimals": 8, "ui
   └[1.5] h2 Token-2022             harvestWithheldTokensToMint {"mint": "AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi"}
[2] Token-2022                 {"info": {"account": "9FzVRMiFwQeYJy5DHzxZTFsaW6ffRbypKhdx6fQGS2FW", "destination": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG", "owner": "2CQgjcdN
[3] System                     {"info": {"destination": "node1VwH169UqyJHr5MYCH3EBuwrdvn5KHXAkhEEfav", "lamports": 1000000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** tokens_to_keep = 0 -> dump the remainder 9,082,537,363,440; inner amount_in bytes [8:16] = f0c769b142080000
- **proceeds in:** SPYx
- **swapped back to SOL?** NO
- **gross quote out of the pool:** 11484003 → **net to wallet:** 11340452 (fee 125.0 bps)
  - fee 28711 → LaunchLab protocol_fee
  - fee 114840 → platform_fee CQyewq7m..
- signer SOL delta 1152600 lamports (tx fee 5000, tip 0, ATA rent refund 0)

### `5wVqVAawZ88Q436gL9mesDM2optnBpuDnyNxxC2v5h2jAZu6gLSswCNvNcQLWyJGZpCMsJCKEDAcxN8iis34oE7t`
**SELL chunk - SPYx-quoted Raydium CPMM pool (a graduated custom-pair coin)** — slot 445986046, raydium_cpmm, coin `8N1JqzCd3jv6nQww8TyxdXv4dgApMSWgiPc9iuhJ9ti4`, quote **SPYx**.

Path: custom router GsaJ3 opcode 0x12 -> CPI Raydium CPMM swap_base_input

```
[0] ComputeBudget              02a0860100a91b000001                     cu_limit=100000 trigger_id=7081 lane=1
[1] target router GsaJ3 (sibling) 1270850e73fe000000                       0x12 {"tokens_to_keep": 1092852024688}
   └[1.0] h2 CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C 8fbe5adac41e33de cpmm swap_base_input {"amount_in [8:16]": 3278556073788, "minimum_amount_out [16:24]": 0}
   └[1.1] h3 Token-2022             transferChecked {"mint": "8N1JqzCd3jv6nQww8TyxdXv4dgApMSWgiPc9iuhJ9ti4", "tokenAmount": {"amount": "3278556073788", "decimals"
   └[1.2] h3 Token-2022             transferChecked {"mint": "XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W", "tokenAmount": {"amount": "10382909", "decimals": 8, "
[2] System                     {"info": {"destination": "node1L7Xat2tSkRNNi6TSuUScMYfj64ovhr2aceJm9g", "lamports": 1000000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** NOT everything: tokens_to_keep = 1,092,852,024,688 (70850e73fe000000). Pre 4,371,408,098,476 -> post 1,092,852,024,688 = keep exactly; inner amount_in 3,278,556,073,788 = balance - keep; minimum_amount_out = 0
- **proceeds in:** SPYx
- **swapped back to SOL?** NO
- **gross quote out of the pool:** 10487787 → **net to wallet:** 10382909 (fee 100 bps creator fee on the quote leg + 25 bps trade fee on the coin leg + 100 bps Token-2022 transfer fee on the coin (input_transfer_fee 32,785,560,738) = ~225 bps round bps)
  - fee 8114426283 → CPMM trade_fee (kept in the coin vault, SwapEvent u64@153, in COIN units)
  - fee 104878 → CPMM creator_fee in SPYx (SwapEvent u64@161)
- signer SOL delta -1005000 lamports (tx fee 5000, tip 1000000, ATA rent refund 0)

### `5UE23ewTxFrK39BTz38kDrdyRAkCNwziVPPrdwzmMbSPpQ5TM6zzVJdcpxwD8228sBvDiUiDuuDhbc6PxPWdxP5N`
**CONTROL: an ordinary SOL-quoted pump.fun sell by the same wallet 96 slots later, for shape comparison** — slot 445985252, pumpfun_bonding_curve, coin `ns52eFupLHEUNovcndinfR41kWi4h6E5ThswQiapump`, quote **SOL**.

Path: custom router 3hGfV opcode 0x07 (SellCurveSol) -> CPI pump.fun sell (33e685a4017f83ad)

```
[0] ComputeBudget              0200710200bf16000001                     cu_limit=160000 trigger_id=5823 lane=1
[1] target router 3hGfV        0700000000000000000000000000000000       0x07 {"tokens_to_keep": 0, "min_out": 0}
   └[1.0] h2 pump.fun bonding curve 33e685a4017f83ad pump sell {"amount(tokens) [8:16]": 4317535677271, "min_sol_output [16:24]": 0}
   └[1.1] h3 pump fee program       9aed8a5ca202a2bb pump fee program get_fees_with_quote_mint {}
   └[1.2] h3 Token-2022             transferChecked {"mint": "ns52eFupLHEUNovcndinfR41kWi4h6E5ThswQiapump", "tokenAmount": {"amount": "4317535677271", "decimals":
   └[1.3] h3 pump.fun bonding curve e445a52e51cb9a1d anchor event CPI (log) {}
[2] Token-2022                 {"info": {"account": "3kg3TDbjxeZ4fPBrHvFy2UTan3EvP9GHtHhXQPH33DNv", "destination": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG", "owner": "2CQgjcdN
[3] System                     {"info": {"destination": "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY", "lamports": 110000, "source": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"}
```
- **sell everything?** tokens_to_keep = 0, min_sol_output = 0; inner sell amount 4,317,535,677,271 = full balance; SAME 17-byte layout as 0x1f
- **proceeds in:** SOL (lamports, +239,646,264 to the signer)
- **swapped back to SOL?** N/A - already SOL
- signer SOL delta 239646264 lamports (tx fee 5000, tip 0, ATA rent refund 2157600)

## 3. How the ladder is built

The router does not compute the chunk size. The client does, and it re-reads its own balance each time: **`tokens_to_keep` of chunk *n* is exactly the post-trade balance of chunk *n*, and exactly the inner sell amount of the following chunk when that chunk is the flush.** Three complete ladders, byte-verified:

**`FWgko75YFxPg2NVKAcxujFthmnPYnFswpGpFWbMSCAFL`**

| +slots | kind | router data | tokens_to_keep | inner amount | coin pre | coin post | keep==post | quote Δ |
|---|---|---|---|---|---|---|---|---|
| +0 | buy | `(top-level buy)` |  | None | 0 | 43327382201144 |  | -82156653 |
| +6 | sell | `0c0000000000000000` | 0 | 43327382201144 | 43327382201144 | 0 | ✔ | +80661176 |
| +266 | buy | `(top-level buy)` |  | None | 0 | 32952049006047 |  | -136927755 |
| +284 | sell | `0c1c9d4ecad2180000` | 27293616348444 | 5658432657603 | 32952049006047 | 27293616348444 | ✔ | +39080273 |
| +292 | sell | `0c59447055ad130000` | 21635183690841 | 5658432657603 | 27293616348444 | 21635183690841 | ✔ | +37794365 |
| +300 | sell | `0c96eb91e0870e0000` | 15976751033238 | 5658432657603 | 21635183690841 | 15976751033238 | ✔ | +36436215 |
| +309 | sell | `0cd392b36b62090000` | 10318318375635 | 5658432657603 | 15976751033238 | 10318318375635 | ✔ | +33957968 |
| +318 | sell | `0c103ad5f63c040000` | 4659885718032 | 5658432657603 | 10318318375635 | 4659885718032 | ✔ | +35245499 |
| +326 | sell | `0c0000000000000000` | 0 | 4659885718032 | 4659885718032 | 0 | ✔ | +26972645 |
| +495 | buy | `(top-level buy)` |  | None | 0 | 42141713592853 |  | -91285170 |
| +504 | sell | `0c9b8daa95b61a0000` | 29371497352603 | 12770216240250 | 42141713592853 | 29371497352603 | ✔ | +26434348 |
| +512 | sell | `0c78e148b721140000` | 22135041483128 | 7236455869475 | 29371497352603 | 22135041483128 | ✔ | +14615876 |
| +520 | sell | `0c5535e7d88c0d0000` | 14898585613653 | 7236455869475 | 22135041483128 | 14898585613653 | ✔ | +14370843 |
| +528 | sell | `0c328985faf7060000` | 7662129744178 | 7236455869475 | 14898585613653 | 7662129744178 | ✔ | +15244839 |
| +537 | sell | `0c0fdd231c63000000` | 425673874703 | 7236455869475 | 7662129744178 | 425673874703 | ✔ | +15134079 |
| +546 | sell | `0c0000000000000000` | 0 | 425673874703 | 425673874703 | 0 | ✔ | +882135 |

**`A7dJiwmmAkjtiF4K3suvFQeHtiqxSTHYgryCgjFupump`**

| +slots | kind | router data | tokens_to_keep | inner amount | coin pre | coin post | keep==post | quote Δ |
|---|---|---|---|---|---|---|---|---|
| +0 | buy | `(top-level buy)` |  | None | 0 | 32944518580855 |  | -136654446 |
| +10 | sell | `1f97da6d58f91400000000000000000000` | 23061163006615 | 9883355574240 | 32944518580855 | 23061163006615 | ✔ | +44636944 |
| +11 | sell | `1fb7ea8732fc0b00000000000000000000` | 13177807432375 | 9883355574240 | 23061163006615 | 13177807432375 | ✔ | +43344031 |
| +19 | sell | `1fa7c0a736e40600000000000000000000` | 7577239273639 | 5600568158736 | 13177807432375 | 7577239273639 | ✔ | +22498082 |
| +27 | sell | `1f9796c73acc0100000000000000000000` | 1976671114903 | 5600568158736 | 7577239273639 | 1976671114903 | ✔ | +20853950 |
| +36 | sell | `1f00000000000000000000000000000000` | 0 | 1976671114903 | 1976671114903 | 0 | ✔ | +7291139 |
| +81 | buy | `(top-level buy)` |  | None | 0 | 52325103375658 |  | -136654446 |
| +91 | sell | `1fe28e7005502100000000000000000000` | 36627572362978 | 15697531012680 | 52325103375658 | 36627572362978 | ✔ | +35831613 |
| +100 | sell | `1f86fe2cee381900000000000000000000` | 27732304789126 | 8895267573852 | 36627572362978 | 27732304789126 | ✔ | +19700278 |
| +108 | sell | `1f2a6ee9d6211100000000000000000000` | 18837037215274 | 8895267573852 | 27732304789126 | 18837037215274 | ✔ | +22631526 |
| +117 | sell | `1fcedda5bf0a0900000000000000000000` | 9941769641422 | 8895267573852 | 18837037215274 | 9941769641422 | ✔ | +22358729 |
| +133 | sell | `1f724d62a8f30000000000000000000000` | 1046502067570 | 8895267573852 | 9941769641422 | 1046502067570 | ✔ | +27193809 |
| +141 | sell | `1f00000000000000000000000000000000` | 0 | 1046502067570 | 1046502067570 | 0 | ✔ | +3160336 |

**`AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi`**

| +slots | kind | router data | tokens_to_keep | inner amount | coin pre | coin post | keep==post | quote Δ |
|---|---|---|---|---|---|---|---|---|
| +0 | buy | `(top-level buy)` |  | None | 0 | 55465372158386 |  | -39223915 |
| +16 | sell | `0cfe0fa75dcd2a0000` | 47061527891966 | 8403844266420 | 55465372158386 | 47061527891966 | ✔ | +11466984 |
| +22 | sell | `0c4a1680b128230000` | 38657683625546 | 8403844266420 | 47061527891966 | 38657683625546 | ✔ | +11308468 |
| +29 | sell | `0c961c5905841b0000` | 30253839359126 | 8403844266420 | 38657683625546 | 30253839359126 | ✔ | +10746798 |
| +43 | sell | `0c0688d3ae66150000` | 23530763945990 | 6723075413136 | 30253839359126 | 23530763945990 | ✔ | +9345002 |
| +47 | sell | `0c76f34d58490f0000` | 16807688532854 | 6723075413136 | 23530763945990 | 16807688532854 | ✔ | +9089269 |
| +51 | sell | `0cc2f926aca4070000` | 8403844266434 | 8403844266420 | 16807688532854 | 8403844266434 | ✔ | +9599620 |
| +58 | sell | `0c0000000000000000` | 0 | 8403844266434 | 8403844266434 | 0 | ✔ | +13128254 |
| +734 | buy | `(top-level buy)` |  | None | 0 | 52892423468972 |  | -39223915 |
| +737 | sell | `0ce22b7f32191f0000` | 34193081838562 | 18699341630410 | 52892423468972 | 34193081838562 | ✔ | +15300343 |
| +752 | sell | `0c7e8fd36285100000` | 18165074726782 | 16028007111780 | 34193081838562 | 18165074726782 | ✔ | +13802194 |
| +779 | sell | `0cf0c769b142080000` | 9082537363440 | 9082537363342 | 18165074726782 | 9082537363440 | ✔ | +11006129 |
| +796 | sell | `0c0000000000000000` | 0 | 9082537363440 | 9082537363440 | 0 | ✔ | +11340452 |

Chunks per exit across all 100 buy→sell cycles: median 4, mean 3.6, max 11; 30 cycles are a single `keep=0` dump. Buy → first sell: median 7 slots (~2.8 s). Between chunks: median 8 slots (~3.2 s).

## 4. Sell-side fees

- **pump_bonding_curve** — 125 bps of the curve-side quote amount on BOTH legs (95 bps protocol split across two fee recipients + 30 bps creator vault); pump fee program pfeeUxB6.. returns u64[3]{0,95,30}, e.g. sig DDKkC4Mf.. gross 34,415,117 USDC -> 163,472 + 163,472 + 103,246 fee, net 33,984,927
- **raydium_launchlab** — 125 bps (25 bps protocol_fee accrued in the vault + 100 bps platform_fee to CQyewq7m..), TradeEvent u64@112/@120, e.g. 57o5RaD7.. 11,612,136 gross -> 29,031 + 116,121, net 11,466,984
- **raydium_cpmm** — 25 bps trade_fee taken on the coin leg + 100 bps creator_fee on the quote leg (SwapEvent u64@153/@161), e.g. 5wVqVAaw.. trade_fee 8,114,426,283 coin units, creator_fee 104,878 SPYx
- **token_2022_transfer_fee** — some custom-pair coins carry a 100 bps Token-2022 transfer fee on the coin itself (AEA6Cfp.., 8N1JqzCd..); it is charged again on every chunk
- **round_trip_total** — ~250 bps of quote notional on pump/LaunchLab, ~325 bps + per-chunk transfer fee on CPMM. All of it is already inside quote_in/quote_out, so the P&L table below is NET of venue fees.

## 5. Round-trip cost in SOL

| item | value |
|---|---|
| successful position transactions | 461 (100 buys + 361 sell chunks) |
| base + priority fees | 94345385 lamports = 0.094345 SOL |
| relay tips (Nozomi / `node1*`, `noz*`) | 381960000 lamports = 0.3820 SOL |
| net signer SOL delta over all position txs | -500772191 lamports = -0.500772 SOL |
| failed custom-pair transactions | 1137, 0.205058 SOL of fees |
| **total SOL burned on the whole custom-pair book** | **0.705830 SOL** |
| typical lamports per position (fee+tip) | 4785005 |

Every buy also pays 2,157,600 lamports of Token-2022 ATA rent, which the `keep=0` flush sell reclaims with a `closeAccount` — that is why the net delta (-0.50 SOL) is far below fees+tips (0.48 SOL) plus rent.

> over the same window the wallet's SOL-quoted business burned 50.57 SOL of transaction fees across 7,689 transactions; the custom-pair book burned 0.71 SOL across 1,625

## 6. Prices used for the SOL translation

the only on-chain SOL<->quote executions in the cluster: the treasury 9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns buying each quote asset with 10 SOL (20 for the second SPYx) through OKX/Jupiter/RFQ on 2026-09-09 19:55-20:49 UTC. Realised execution prices, not an oracle. The target wallet itself never executed a SOL<->quote swap in the window.

| quote | SOL per unit | source signature |
|---|---|---|
| SPYx | 7.504976 | `3KDtRVb4CycaDyzneseFdt81wVzye7yGFJYTcDU1uEMih99ByfAwMcXSLDf1WngmRutRMAR3kHtYa4sF9hSCD8kZ` |
| NVDAx | 2.186572 | `5MMY63cLHfi4fNvXfkHTQ2VQhbLpXq4J2Dmm4Qizi5Q3UVShpzie6p9yDQunLz2J1xg7ZUrZD4SmTya6NtVrjp5j` |
| WBTC | 764.202318 | `FczW4fJaGXjSfQMjjwk7wzyAhYEsHEzQ8Fvo4WGpLzSCjgR3HGtcr4PbzS2t2DPxy6tmhM1ED6EqgPp6ZUPdqNk` |
| QQQx | 7.031920 | `3ZNKJGU6d9tMFP2y3tEcHekwPfjXareguq756ksDegetMTU2B5Gsa9mTYynrA6S9J3JUcqpwwxNPsoQ69NMeUj4c` |
| TSLAx | 3.596475 | `4BopjUaoNxq7uV57KqPN4utv8fcqohk9hkq4m8kGfXDFHtfGr1ZJrbpUtKg4oAkdGtXUECYNoWPqSaj9oCiACb3V` |
| DOGE | 0.000856 | `4dEQXv7N2RWJJSMaxuv3WvcVsMmJrviur7ZxgPHge5wGo9oxa4FNydKeL8AxyVJWWQQXyvmsudTpY5VzYs7vbBQJ` |
| HOODx | 1.130075 | `2yY9Mnjzj6T5DSWXkxPxP4B9fjukpXkNwv71DaVx3iux5Vc4xT3KxRZLGDJsyrgYNB3Z7qxufxzhDLw6fh3HwnTY` |
| MSTRx | 1.304608 | `3XrJfDvx7QBjomxvkGfcqmcn79EXKAeC2oWdsKggh54xS4Y4zoHVFxW61JsdzoefYuqdbeVW72WETjWTSAHkVBWw` |

## 7. Position-level P&L (84 positions)

`quote_in` / `quote_out` are the wallet's own quote debits and credits, so this table is already **net of venue fees**.

| coin | quote | venue | buys | chunks | quote in | quote out | P&L (quote) | ret % | P&L (SOL) | life slots |
|---|---|---|---|---|---|---|---|---|---|---|
| `CW6vSda1s5GdXWGjiCLLFPWQpzbRsiUooQK8HDScTFt6` | NVDAx | ray_launchlab | 2 | 9 | 4.56425850 | 7.51920528 | +2.95494678 | +64.74 | +6.4612 | 526 |
| `AEA6CfpT2ojkGFULRsQqcKUXqhmdrLCvqesekmMJn3gi` | SPYx | ray_launchlab | 2 | 11 | 0.78447830 | 1.26133513 | +0.47685683 | +60.79 | +3.5788 | 796 |
| `GfeqmzidJVKMHu2VibLUdRdP1onbUGjHMBhBiGdc9Cfi` | WBTC | ray_launchlab | 1 | 8 | 0.00388137 | 0.00782263 | +0.00394126 | +101.54 | +3.0119 | 67 |
| `9P8516DYsmRdpxrWDthcFHCmdktoUS7ou9BHBDwTpump` | SPYx | pump_curve | 1 | 8 | 1.04597109 | 1.42468512 | +0.37871403 | +36.21 | +2.8422 | 44 |
| `57bkKwBKSNXfBKgziCkF4rQKCWwpHfPQzs6VxyNp1x2W` | DOGE | ray_launchlab | 2 | 11 | 8946.46439745 | 11835.23817276 | +2888.77377531 | +32.29 | +2.4739 | 194 |
| `D3gT1WASfzgtvFV5aHwdCfuhKXubMCUpDeTz8VcD3y7K` | SPYx | ray_launchlab | 1 | 8 | 0.45875638 | 0.75628429 | +0.29752791 | +64.86 | +2.2329 | 76 |
| `Cq8TZGJpQPeW41jdbhUPo1fMy11Ut4BT72HoELrUp2xz` | QQQx | ray_launchlab | 2 | 10 | 0.68485328 | 0.99725737 | +0.31240409 | +45.62 | +2.1968 | 1321 |
| `JBncvYeaCQME9ikCpHU9QnxHjx5CbQWH5enBCnks5AMf` | WBTC | ray_launchlab | 1 | 3 | 0.00544208 | 0.00791943 | +0.00247735 | +45.52 | +1.8932 | 35 |
| `7WdhYQ9hDCuXPu87CcHcfB7qxZAn8QhkRZpLUmnAjXpd` | SPYx | ray_launchlab | 1 | 6 | 0.45761235 | 0.70348740 | +0.24587505 | +53.73 | +1.8453 | 67 |
| `A4e7YMg3LXbzpj1CTvPD5oPsx9EStS1a3ku4CxLKpMk9` | WBTC | ray_launchlab | 1 | 4 | 0.00232766 | 0.00474051 | +0.00241285 | +103.66 | +1.8439 | 61 |
| `5Q381As3jnGG3rJhF1ay9QFx9yc9XWUabYjQSW1nye5W` | WBTC | ray_launchlab | 1 | 4 | 0.00543936 | 0.00770155 | +0.00226219 | +41.59 | +1.7288 | 38 |
| `8N1JqzCd3jv6nQww8TyxdXv4dgApMSWgiPc9iuhJ9ti4` | SPYx | ray_cpmm | 1 | 6 | 0.39223915 | 0.61610073 | +0.22386158 | +57.07 | +1.6801 | 91 |
| `FWgko75YFxPg2NVKAcxujFthmnPYnFswpGpFWbMSCAFL` | NVDAx | ray_launchlab | 3 | 13 | 3.10369578 | 3.76830261 | +0.66460683 | +21.41 | +1.4532 | 546 |
| `2jfs14RSphRVwEtzHr9tbaiAVas2DHvFgyHEtGfYpump` | WBTC | pump_curve | 1 | 6 | 0.00388526 | 0.00553297 | +0.00164771 | +42.41 | +1.2592 | 70 |
| `9vn1pqfyeLieVF7NVaTgdhkRjuBg5pZboPQWnWa4hzXC` | NVDAx | ray_launchlab | 2 | 7 | 2.19522576 | 2.76098524 | +0.56575948 | +25.77 | +1.2371 | 584 |
| `8UQKdoUCcEzC4HnE8aLHAhoCmzmeUTy6yrhEFZ9jpump` | DOGE | pump_curve | 2 | 10 | 7094.90245526 | 8145.41590369 | +1050.51344843 | +14.81 | +0.8996 | 115 |
| `7yJbJQRkirAmaDxe1GB5LYnTUTUt8oh42PWdyyLRxc4L` | DOGE | ray_launchlab | 2 | 10 | 8246.43629159 | 9104.95971347 | +858.52342188 | +10.41 | +0.7352 | 110 |
| `HNwFLWMyPYvuTCmFx7hajoquTqMcNyn2LPerCAzuABdm` | NVDAx | ray_launchlab | 1 | 6 | 1.36927755 | 1.67982414 | +0.31054659 | +22.68 | +0.6790 | 64 |
| `33YWY5A6cHd6tyS6NrjhAAZfVKYNtS9qgYXg4Gmxeptx` | SPYx | ray_launchlab | 1 | 1 | 1.20286675 | 1.28613121 | +0.08326446 | +6.92 | +0.6249 | 6 |
| `EPbDEKALwZuRFPgTsRKpQS6hhaYbHvLbDXUF883A42Y5` | SPYx | ray_launchlab | 2 | 6 | 0.56502401 | 0.64039940 | +0.07537539 | +13.34 | +0.5657 | 52 |
| `sA4Fx845FfFrK7Gb9wp4gMnMpKPCKHuqud4jfWHnJt3` | SPYx | ray_launchlab | 1 | 6 | 0.45761235 | 0.52911737 | +0.07150502 | +15.63 | +0.5366 | 74 |
| `9y5g1SiYBrSPqLnCYPtzew7NgGn1sNY8s6Wq2PaBZzX4` | SPYx | ray_launchlab | 1 | 6 | 0.39028529 | 0.45893880 | +0.06865351 | +17.59 | +0.5152 | 56 |
| `D1DWrg8xcyrBsSv7nhXFCD5JWHDTziSVojrLw4ehgXMk` | QQQx | ray_launchlab | 1 | 4 | 0.99874436 | 1.06622799 | +0.06748363 | +6.76 | +0.4745 | 38 |
| `3WtHcSGkti2vnk9iNnfhzeETcz4G1rguw5Gzs7vKfPFp` | QQQx | ray_launchlab | 1 | 2 | 0.25681998 | 0.31701118 | +0.06019120 | +23.44 | +0.4233 | 6 |
| `2UVDQZ4CB66CmJ3kXZx3ba6nzJbBhbpJsxRFT6J29c9z` | WBTC | ray_cpmm | 1 | 5 | 0.00388526 | 0.00439997 | +0.00051471 | +13.25 | +0.3933 | 64 |
| `CxNFsqNjJoGnTyzTpp8EizW1RAjyH76PTdzgjrfDTHeN` | QQQx | ray_launchlab | 1 | 5 | 0.57071106 | 0.62654852 | +0.05583746 | +9.78 | +0.3926 | 48 |
| `83Qwo6HFhbpTA5E9qEpHrfbVZckXfpnbZfRDjJEupump` | WBTC | pump_curve | 1 | 1 | 0.00387169 | 0.00430605 | +0.00043436 | +11.22 | +0.3319 | 6 |
| `3Xejo4PD9QX4u2BjmWUESK5L8iBH8BHu8H6yQH33pump` | DOGE | pump_curve | 1 | 3 | 2147.15145538 | 2520.78911977 | +373.63766439 | +17.40 | +0.3200 | 33 |
| `CWMy6qBC8P5kAKES7wMD8ttMuvHJxVJgnRasBpvxpump` | SPYx | pump_curve | 1 | 1 | 0.55603341 | 0.59336191 | +0.03732850 | +6.71 | +0.2801 | 5 |
| `FBwM2NCbiveQE7Z7k2ZQShPRgBvNKabJc6KG7NRpump` | TSLAx | pump_curve | 1 | 1 | 1.15865382 | 1.23611266 | +0.07745884 | +6.68 | +0.2786 | 5 |
| `GBbH8GRDU1n6F5Kcdvtsgdvnxo2omfjyHDnwQQi7ZVPE` | NVDAx | ray_launchlab | 1 | 4 | 1.12746719 | 1.24533308 | +0.11786589 | +10.45 | +0.2577 | 32 |
| `4kcxEUra29Prw6vFBuTttNuSi3hEwpCJ74EhRBVxSTNK` | WBTC | ray_launchlab | 1 | 2 | 0.00233115 | 0.00264064 | +0.00030949 | +13.28 | +0.2365 | 15 |
| `BqnLPe4rRJc5qAfKzS6jGSV6KH22sVHns9mEUvBwX3Nc` | WBTC | ray_launchlab | 1 | 6 | 0.00555497 | 0.00585862 | +0.00030365 | +5.47 | +0.2321 | 59 |
| `J4bsUxPpsdWpZiQuq2eiuXNPuvEkW5Eoz4mLt44RbQ5v` | WBTC | ray_launchlab | 1 | 2 | 0.00234049 | 0.00263247 | +0.00029198 | +12.47 | +0.2231 | 16 |
| `8GJT5Cg2zs45LNdTenSw4QcsDy6uGSKhYkS44H7dpump` | NVDAx | pump_curve | 1 | 2 | 0.54335115 | 0.64387222 | +0.10052107 | +18.50 | +0.2198 | 16 |
| `Gfn4tx4bBa9yqM82qz81PPZN1AxdUDT2dFg2EQHLpump` | WBTC | pump_curve | 1 | 1 | 0.00388137 | 0.00415867 | +0.00027730 | +7.14 | +0.2119 | 5 |
| `5NXmbuxZbC3m7zWaR8Q9BrYbEd2NyktifqjU2MFicctT` | NVDAx | pump_curve | 1 | 6 | 1.81479285 | 1.89891024 | +0.08411739 | +4.63 | +0.1839 | 59 |
| `F6rNZyzLRRonUEBB88GXVZ2bPLewNxzE2t2byWjXSTNK` | NVDAx | ray_launchlab | 1 | 5 | 1.95480412 | 2.03383769 | +0.07903357 | +4.04 | +0.1728 | 50 |
| `53cRfjnsJnwpCQtmJCUQ9LNfutSsPqBpGDrNHEP3xHbE` | QQQx | ray_launchlab | 1 | 2 | 0.25681998 | 0.27982873 | +0.02300875 | +8.96 | +0.1618 | 4 |
| `3qdfuoagEeKUyJsb8ocHgvaP6du32vrwQNzgxNijpump` | NVDAx | pump_curve | 1 | 6 | 1.14106462 | 1.19219760 | +0.05113298 | +4.48 | +0.1118 | 60 |
| `A3Sdj2V46FG1zrBgWEerCvcjShohu7X4WtpFfn9Qpump` | SPYx | pump_curve | 1 | 3 | 0.23888101 | 0.25099774 | +0.01211673 | +5.07 | +0.0909 | 20 |
| `AqATovG1P3KwMnDveZJvKb4HEH9VNe1cd9K3Gqgapump` | WBTC | pump_curve | 1 | 1 | 0.00233932 | 0.00245482 | +0.00011550 | +4.94 | +0.0883 | 6 |
| `hcEvE2aJ7GWUq1Vmea8QqRDibcSsLY8qZRJsTCfSTNK` | DOGE | ray_launchlab | 1 | 2 | 3560.75970570 | 3656.37033809 | +95.61063239 | +2.69 | +0.0819 | 6 |
| `HTCEfrNy5aXkgxtKhQNu15rQ5dbvb6s55SuB6MCWSTNK` | SPYx | ray_launchlab | 1 | 2 | 0.23534349 | 0.23953319 | +0.00418970 | +1.78 | +0.0314 | 5 |
| `BvygBW3hgtcMpTRJXe6GYyndySoXSc3oYmQXncehQyUn` | DOGE | ray_launchlab | 1 | 4 | 2967.29975475 | 2978.14930190 | +10.84954715 | +0.37 | +0.0093 | 29 |
| `85BugzpKBCxfZNPAarmnS91mXktWbdU8QjtjMwZvpump` | HOODx | pump_curve | 1 | 1 | 1.57452330 | 1.56958687 | -0.00493643 | -0.31 | -0.0056 | 5 |
| `FYRf7hVbW3GnFz3LvLU9PiN9UQ5PJWZDBgWaZxn3pump` | NVDAx | pump_curve | 1 | 2 | 1.37201610 | 1.36889114 | -0.00312496 | -0.23 | -0.0068 | 10 |
| `E7nxXMeEHYHzEMedmHqkkjNd5uiP5KRhRRTnzVQBvRaM` | DOGE | ray_launchlab | 1 | 2 | 2141.79696298 | 2112.53161196 | -29.26535102 | -1.37 | -0.0251 | 6 |
| `4hqC8cACsHFPi7rTL4c4RqTXHN9mbpNYaEj4TZfipump` | DOGE | pump_curve | 1 | 1 | 3534.18698211 | 3503.11576834 | -31.07121377 | -0.88 | -0.0266 | 5 |
| `EvHUJX4S7fjvLynuxny8Z9TuSHgLUJroDQqjEvUapump` | WBTC | pump_curve | 1 | 1 | 0.00388526 | 0.00384863 | -0.00003663 | -0.94 | -0.0280 | 6 |
| `BTHAqqsPAZuZGYZXuydP1jm8GMXRisodsjhNg9ZHpump` | WBTC | pump_curve | 1 | 1 | 0.00154945 | 0.00151116 | -0.00003829 | -2.47 | -0.0293 | 6 |
| `GvymJAn4zwpmqiE3AY3RiBkM2XRbkpQi6TSQiLBV73mL` | NVDAx | pump_curve | 1 | 1 | 0.54226662 | 0.52887729 | -0.01338933 | -2.47 | -0.0293 | 6 |
| `4QkCnnZmAXxizBVSZvVMnQF3hgCDGntToqdzv89M9fnS` | HOODx | pump_curve | 1 | 3 | 1.04968220 | 1.02376406 | -0.02591814 | -2.47 | -0.0293 | 19 |
| `8KBMv9j3HCj5DiG2QokXDt7R1pNcbZUdZV4E8JK3bN2z` | HOODx | pump_curve | 1 | 3 | 1.04968220 | 1.02376406 | -0.02591814 | -2.47 | -0.0293 | 20 |
| `8s374dSfcZuAxr2jyHNVUYzzgBHsr3E2pxy2CeEKpump` | NVDAx | pump_curve | 1 | 1 | 0.54335115 | 0.52993506 | -0.01341609 | -2.47 | -0.0293 | 6 |
| `FeorRddsevpmESPFJynZ5rTTjJNxMTNq87pFUFNspump` | NVDAx | pump_curve | 1 | 1 | 0.54335115 | 0.52993506 | -0.01341609 | -2.47 | -0.0293 | 5 |
| `EUDTDjoNNeKZGq6PptrWSz2DQsTEYXji3gqsSjEHpump` | WBTC | pump_curve | 1 | 1 | 0.00195139 | 0.00190318 | -0.00004821 | -2.47 | -0.0368 | 7 |
| `GQfXFJrWFkDGcSSs5ARCfEkg7F2A3714TYPyJnBfpump` | NVDAx | pump_curve | 2 | 7 | 3.27316039 | 3.25336831 | -0.01979208 | -0.60 | -0.0433 | 135 |
| `BqeAxzZqwpobmMGtAAXFYWScHD5Ypo5s8yMWEB7dW1mE` | NVDAx | pump_curve | 1 | 1 | 0.81992667 | 0.79968154 | -0.02024513 | -2.47 | -0.0443 | 6 |
| `DgFh5AAQZ4ZNtNpWviQf77Hgm2HZw9WKTgsqUBpypump` | QQQx | pump_curve | 1 | 6 | 0.42803330 | 0.42169785 | -0.00633545 | -1.48 | -0.0446 | 61 |
| `EkpiYcEbHAPLLUvwYQUccZ2zaoP95XApRpZ81mqSpump` | NVDAx | pump_curve | 1 | 1 | 0.82851873 | 0.80806144 | -0.02045729 | -2.47 | -0.0447 | 6 |
| `7YZFReqGAqS2z8W9PxaaYmmkQ9dwYBgPibqKgrNbpump` | HOODx | pump_curve | 1 | 1 | 1.04968220 | 1.00952759 | -0.04015461 | -3.83 | -0.0454 | 6 |
| `H2F1CJDHoPrdq3Ys4vZFYPGct82Y5bLPYhWaSajchUTH` | TSLAx | pump_curve | 1 | 3 | 0.49458560 | 0.48189925 | -0.01268635 | -2.56 | -0.0456 | 20 |
| `HeiWAKxiJycUz4u3dHn8una5JGTCDWjrHy1anDnjpump` | DOGE | pump_curve | 1 | 1 | 1417.20897982 | 1362.99500215 | -54.21397767 | -3.83 | -0.0464 | 6 |
| `6EkTUHNrQy9XQfaiafgFxn8CYXCbwU2Dd9QHiAVq9tXZ` | SPYx | ray_launchlab | 1 | 1 | 0.39223915 | 0.38452958 | -0.00770957 | -1.97 | -0.0579 | 6 |
| `GmrUmphgjR61rAN1JHpM7KuVVuddTFdfseYiNqPnpump` | SPYx | pump_curve | 1 | 1 | 0.39223915 | 0.38346918 | -0.00876997 | -2.24 | -0.0658 | 6 |
| `ES7R5R35ayXVRJ3xtFtRfvWnox6LNMnBAzNpgfhKpump` | QQQx | pump_curve | 1 | 1 | 0.42803330 | 0.41790638 | -0.01012692 | -2.37 | -0.0712 | 5 |
| `9hE9QcfVX5ZX3eoWU6j1Tr9ogtmwh6eJgNqNBAUxpump` | SPYx | pump_curve | 1 | 1 | 0.39223915 | 0.38255420 | -0.00968495 | -2.47 | -0.0727 | 6 |
| `2AJ4T3DMYfAvJsNCaCHNAjHdvNfpAvD7ESfCqbQtpump` | WBTC | pump_curve | 1 | 1 | 0.00388720 | 0.00379119 | -0.00009601 | -2.47 | -0.0734 | 6 |
| `A7dJiwmmAkjtiF4K3suvFQeHtiqxSTHYgryCgjFupump` | NVDAx | pump_curve | 2 | 11 | 2.73308892 | 2.69500437 | -0.03808455 | -1.39 | -0.0833 | 141 |
| `HKUcFJbgYt7HLe7GeobY2nP4KYVruXkXrRzD1facpump` | SPYx | pump_curve | 1 | 1 | 0.54776541 | 0.53424032 | -0.01352509 | -2.47 | -0.1015 | 6 |
| `3NiEwsGVkTWyqETLny2YgiWoSffStnQL6ZGyPtBLpump` | DOGE | pump_curve | 1 | 1 | 3525.37354824 | 3390.51374597 | -134.85980227 | -3.83 | -0.1155 | 6 |
| `FwzBJhui3kBuUZT8tTLjbSfGh8Ks2XGrsmEnK5MYpump` | NVDAx | pump_curve | 1 | 1 | 1.90553249 | 1.85106184 | -0.05447065 | -2.86 | -0.1191 | 5 |
| `H7VBPuAzcjnDERvjbsfNgR4j2EuZ6reZps754zfL4LH2` | NVDAx | ray_launchlab | 1 | 6 | 1.81117051 | 1.73749623 | -0.07367428 | -4.07 | -0.1611 | 58 |
| `8JdwFTjGx9BcSwpnKS7rHeZYWu1MGRqR12FnQNpHLBTw` | SPYx | ray_launchlab | 1 | 5 | 0.32686596 | 0.30255702 | -0.02430894 | -7.44 | -0.1824 | 34 |
| `371o18xDFSKrboxwrYfbAq7ZpEf3nyMBLW18888Zpump` | SPYx | pump_curve | 1 | 3 | 0.39617628 | 0.37176353 | -0.02441275 | -6.16 | -0.1832 | 19 |
| `D24GZ6t8fsmkzhk9NLkEi4GA3ZVjFwYRPZ15BUY4pump` | SPYx | pump_curve | 1 | 6 | 0.32686596 | 0.29647735 | -0.03038861 | -9.30 | -0.2281 | 51 |
| `HzJQbqpQcgMGocE1K3yWQ4ZfN6eXruy4TqJg2tSoitt` | WBTC | ray_launchlab | 2 | 9 | 0.00904945 | 0.00873486 | -0.00031459 | -3.48 | -0.2404 | 6489 |
| `jjGdUJkeeuiod4fHgnxemUJSne8sFBH7awfjyLDSTNK` | NVDAx | ray_launchlab | 2 | 9 | 2.28669350 | 2.15765360 | -0.12903990 | -5.64 | -0.2822 | 299 |
| `6EZ8jDYyZzKpgAybS7x2dYX1a4ApjC2gqG6TXPhPpump` | NVDAx | pump_curve | 1 | 4 | 1.35566655 | 1.12582048 | -0.22984607 | -16.95 | -0.5026 | 24 |
| `Fx5fT6FEFNubkzAUeX4ufYYXykYEa8uRS9bXfVnvgbwb` | DOGE | ray_launchlab | 1 | 6 | 9542.89535729 | 8948.59694745 | -594.29840984 | -6.23 | -0.5089 | 56 |
| `E2eMag2YYTirSrLbh2kdsXaTUchUeAbXHGFZV1jLpump` | SPYx | pump_curve | 1 | 6 | 0.39223915 | 0.30448808 | -0.08775107 | -22.37 | -0.6586 | 59 |
| `6SjTfCMqGgupFkCPUcEVjm28DfVWFxgxaQBpb1jZd2SM` | DOGE | ray_launchlab | 2 | 12 | 7121.51941141 | 5501.99739703 | -1619.52201438 | -22.74 | -1.3869 | 68 |
| `FrRnnqEXDWCfPe9HMx4KHmELeYqXsgMTeVZDKJ3hwZNj` | DOGE | ray_launchlab | 2 | 9 | 7121.51941140 | 5062.78264238 | -2058.73676902 | -28.91 | -1.7630 | 40 |

**Totals:** 297.55 SOL of notional deployed, **+38.026 SOL realised** (12.8% on notional), +37.320 SOL after gas and tips. 45 of 84 positions profitable.

Independent check: quote inventory now = 143.257 SOL-equivalent, total inbound quote received = 104.433 SOL-equivalent, difference +38.824 SOL vs the position table's +38.026 SOL (the 0.8 SOL gap is the 2 positions not fully exited plus the unpriced PUMP/SPCX/HYPE/TTWO quotes).

## 8. Does the quote come back to SOL?

**NOT AT ALL - not in the same transaction, not in a later one**

- every one of the 361 sell chunks credits the wallet's quote ATA and nothing else; there is no wrap/unwrap, no closeAccount on a WSOL account and no aggregator CPI in any of them
- cp_events: all 12 quote-asset SPL transfers touching the wallet in the window are INBOUND (positive delta, signer = treasury 9BhkaAyb..); there is not one outbound quote transfer
- the only transaction in the window that references both WSOL and a quote-control mint is 4zRc9HQegYG4MKj38pZQqUKkK8enCDD5jLHwqMnnx3yULPneUi358Q5anZ4CcDGsyGwsvgBnied8iGa5n6XGo5ps - a Jupiter shared_accounts_route_v2 (d19853937cfed8e9) spending 10.0 SOL to BUY PUMP, and it FAILED with Custom(6001) slippage
- the SOL->quote conversion happens one wallet upstream: treasury 9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns, 9 aggregator swaps (OKX proVF4pM, Jupiter JUP6, RFQ filler 61DFfeTK) totalling 100 SOL on 2026-09-09 19:55-20:49 UTC, then plain transferChecked of the quote to the wallet's quote ATA
- the treasury's other 39 transactions in the window are System transfers and SPL transferChecked only - no reverse quote->SOL leg anywhere

## 9. Strategy verdict

**FLIPPING - the same directional scalper it runs on SOL-quoted coins, re-pointed at the new custom-pair venue and dialled down. It is NOT market-making and it is NOT moving inventory between quote assets.**

### Evidence it is flipping

- shape: every position is strictly buy-then-sell; 82 of 84 positions have tokens_bought_raw == tokens_sold_raw (fully flat in the coin at the end); the two exceptions are both Raydium CPMM positions whose ladder was still running at the window edge: 8N1JqzCd.. holds 1,092,852,024,688 (4.0% of the entry, and that number is literally the tokens_to_keep of its last chunk 5wVqVAaw..) and 2UVDQZ4C.. holds 1,381,122,062,489 (10.1%)
- speed: median position life 32 slots (~13 s), 52 of 84 under 50 slots (20 s); median buy -> first sell 7 slots (~2.8 s); median gap between sell chunks 8 slots (~3.2 s)
- asymmetric slippage: every buy carries a NON-ZERO minimum_amount_out (e.g. 2n22YRFN.. min_tokens_out = 32,368,387,606,862; 5UcytnfM.. minimum_amount_out = 49,492,784,070,637) while EVERY sell chunk sets min_out = 0 in both the router field and the inner program field. That is 'get out at any price', not a two-sided quote
- size ladder: entry notionals cluster at ~1.2 / 1.8 / 3.0 / 4.2 SOL-equivalent (median 2.97 SOL) across 84 distinct coins in 26 h - a size-standardised scanner
- same code path as the SOL book: the SOL-quoted sell 5UE23ewTxFrK39.. uses router 3hGfV opcode 0x07 with the identical 17-byte {keep,min_out} layout and keep=0; the quote-asset sells use the byte-identical sibling GsaJ3 with 0x1f / 0x0c / 0x12
- the compute-budget private tail links each buy and its sell chunks under one trigger_id (e.g. trigger 1075 covers the A7dJiwmm.. buy and all 10 chunks; trigger 4376 covers the FWgko.. second entry and its 6 chunks), i.e. one signal -> one entry -> one laddered exit

### Evidence it is not market-making

- no two-sided quoting is even possible: 43 of 84 positions are on a pump.fun bonding curve and 39 on Raydium LaunchLab, both single-sided AMMs with no resting orders
- the wallet never bids after selling inside a cycle; re-entries (14 positions with 2 buys, 1 with 3) always start AFTER the previous ladder flushed the balance to zero
- min_out = 0 on all 361 sell chunks: a maker would not cross unconditionally
- 45 of 84 positions profitable (53.6%) with P&L concentrated in a handful of large winners (top 3 = +13.05 SOL of +38.03) - a directional-tail distribution, not a spread-capture distribution

### Evidence it is not rotating inventory between quote assets

- quote_in and quote_out are the SAME mint for all 84 positions; there is not one quote->quote trade
- zero quote->SOL conversions by the wallet in the window (see quote_never_returns_to_sol)
- the quote assets are only ever topped up inbound from the treasury; the wallet's stock of them grows monotonically with P&L

### How the custom-pair book differs from the SOL book

- route: on SOL coins the BUY also goes through the router (0x0e guarded buy, 0x1c trigger-wallet buy); on custom pairs 96 of 100 buys are TOP-LEVEL direct program calls (44 pump buy_exact_quote_in_v2, 52 launchlab buy_exact_in) and only 2 use router 3hGfV 0x1e
- priority fee: the SOL-quoted book paid 50.57 SOL of transaction fees over 7,689 transactions (~10.0 M lamports per successful trade - a latency war); the custom-pair book paid 0.094 SOL over 461 successful transactions (~194 k lamports each, ~52x less) plus a flat 1,000,000 lamport Nozomi/node1 relay tip. Nobody is contesting these fills yet
- fill quality: 488 of 1,625 custom-pair attempts land (30%) vs 2,157 of 7,689 on the SOL book (28%) - similar, but the custom-pair failures cost 180 k lamports each instead of 5.2 M
- venue mix: the money is made on Raydium LaunchLab (39 positions, 169.6 SOL notional, +31.70 SOL, 30/39 winners) not on the pump.fun curve (43 positions, 122.0 SOL notional, +4.25 SOL, 13/43 winners)

### Caveat

all SOL figures are the quote P&L multiplied by a FIXED on-chain quote/SOL price taken from the treasury's own 2026-09-09 executions. The wallet never traded quote against SOL, so there is no market price of its own to mark against, and any move in SPYx/NVDAx/WBTC/DOGE against SOL over the 26 h window is not captured. The quote-unit P&L (DOGE +755.94, NVDAx +4.29957416, SPYx +1.76871776, WBTC +0.01445462, QQQx +0.50246276, TSLAx +0.06477249, HOODx -0.09692732) is exact; the SOL translation is not.
