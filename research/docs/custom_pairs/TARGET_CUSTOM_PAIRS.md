# The target wallet on pump.fun Custom Pairs

`2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`, 2026-09-09 19:30:47 UTC → 2026-09-10 21:44:39 UTC
(slots 445,691,021 → 445,989,418, 26.231 h — from the pump bonding-curve redeploy that shipped Custom Pairs).

Companions: `target_census.md` (scale), `BUY_PATH_D1.md` + `target_buy_path_D1.json` (entry), `target_sell_path.md`
(exit), `D3_ROUTER_LAUNCHLAB_INVENTORY.md` (router/venue inventory), `CUSTOM_PAIRS.md` + `custom_pairs.json`
(the feature itself), `target_custom_pairs.json` (this document, machine-readable).

Method: `getTransaction` with `maxSupportedTransactionVersion: 0`, `jsonParsed` and `base64`, through Helius.
Every discriminator, argument and account index below was decoded from the raw instruction bytes; every
byte claim carries its mainnet signature. Anything not established is in §8.

**Revision r2 (2026-09-11).** Every corrected claim below was re-derived from mainnet. Changed: the worked
example's rank on its mint (1 → **5**, §3.4); the second timing example's create (block index 977 → **175**,
§3.4); the SOL-side total (0.705830182 → **0.681363376 SOL**, §5.2, and the four break-evens that depend on it);
the cashback economics, which hold for **14 of 43** pump-curve coins, not all of them (§1, §5.1); account #18's
derivation, now given (§3.2a, §4.2); the census headline, now split into wallet-only and quote-ATA rows (§2);
the multicast histogram, which now sums to its own denominator (§4.1); the `SetComputeUnitPrice` byte string
(§3.1); and the LaunchLab sell receipt's 25 bps leg, which is an in-vault accrual and not a transfer (§5.1).
**Withdrawn** as arithmetically invalid: the pump-curve "returned +3.48% against a 2.77% break-even" comparison
(§5.4) and the "+1.42 vs +10.5 SOL/hour" throughput argument (§5.5, §7). §5.5, §6.1 and §7 are restated under
our own 15 SOL / one-position-at-a-time constraints. The verdict is unchanged; two of its three legs are new.

---

## 1. The verdict

**The wallet does not buy these coins with SOL, and no top-level `buy_exact_sol_in` on a non-SOL curve exists —
not for this wallet and not for anybody, because the pump program rejects it.** In all 100 successful custom-pair
buys in the window the input is the quote asset itself, debited from a quote ATA the wallet already owned; the
mint `So111…112` appears in **zero** account slots of those transactions, and there is no wrap, `syncNative`,
`closeAccount(WSOL)` or aggregator instruction anywhere in them. The one place the user is right is the second
half of the claim: the USDC-quoted coin **is** traded through the pump.fun program — but the buy is
`buy_exact_quote_in_v2` and the sells are a CPI from the sibling router, not top-level pump instructions.

The decisive bytes. `buy_exact_sol_in` is `38fc74089edfcd5f` (bytes 0..8;
`docs/verified/target_system.json:anchor_discriminators.pump_buy_exact_sol_in`). That discriminator appears at
top level in 1,338 transactions of the wallet in the window and in **0** of the ones that reference any of the 93
`QuoteControl` mints. What is there instead, top level:

| discriminator (bytes 0..8) | instruction | successful buys |
|---|---|---|
| `c2ab1c46684d5b2f` | pump.fun `buy_exact_quote_in_v2` (log `Instruction: BuyExactQuoteInV2`) | 44 |
| `faea0d7bd59c13ec` | Raydium LaunchLab `buy_exact_in` | 52 |
| `8fbe5adac41e33de` | Raydium CPMM `swap_base_input` | 2 |
| router `3hGfV…` opcode `0x1e` → CPI pump `buy_v2` `b817ee6167c5d33d` | | 2 |

Program-level impossibility, from two third-party control transactions in the same blocks as the wallet's own
fills: `5h2p4zrpHm2tdPiDztx3nR4ZzamURbZ3tW1rTFwvJH8KA9qFqukQ3XVwW4fJVnQKWMDfrgmJt1wXtP9QFG7zQtvq`
(slot 445,778,235, tx index 1217, CPI data `38fc74089edfcd5f 9142e2c300000000 0100000000000000` =
`buy_exact_sol_in(sol_in = 3,286,762,129, min_base_out = 1)` on the SPYx-quoted curve
`CWMy6qBC8P5kAKES7wMD8ttMuvHJxVJgnRasBpvxpump`) failed `InstructionError[4] Custom(6063)` with
`AnchorError caused by account: bonding_curve. Error Code: UnsupportedQuoteMint. Error Number: 6063.`, burning
180,005,000 lamports. `2UCc1K7kgnMR8k5shyVMgh99HHe1RqLcERdgEwSdvGuLm4YEYUb7AQKnhh7AhDfMUtf6hnUgGrQGUDqG59eKfZBM`
(slot 445,779,134, NVDAx curve) failed the same way. **A SOL-in instruction on a non-SOL curve is a program
error, not a route.**

Where the quote asset comes from: **one wallet upstream, in a different transaction.** The treasury
`9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns` (ANALYSIS_REPORT §3.1) ran 9 aggregator conversions on
2026-09-09 19:55–20:49 UTC totalling ~100 SOL — `SystemTransfer` SOL → its WSOL ATA
`BwVoC3boVHokUghcyW6YAu2BuzEg9Ts8EFSb4QN9Hd2G` → `syncNative` → OKX router
`proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` (`aa2955b184501f35`, 1 tx), Jupiter v6
(`bb64facc31c4af14` / `d19853937cfed8e9`, 7 tx) or the RFQ filler `61DFfeTKM7trxYcPQCM78bJ794ddZprZpAwAnLiwTpYH`
(`a860b7a35c0a28a0`, 2 tx) → `closeAccount` → plain SPL `transferChecked` of the quote into the target's quote
ATA. Worked example
`3KDtRVb4CycaDyzneseFdt81wVzye7yGFJYTcDU1uEMih99ByfAwMcXSLDf1WngmRutRMAR3kHtYa4sF9hSCD8kZ` (slot 445,695,571):
10.0 WSOL → 10 bps router commission → Raydium CLMM WSOL/USDC → 1,020.580362 USDC → split across three SPYx
venues → **1.32991228 SPYx** delivered to the treasury ATA. The target wallet itself tried the hop exactly once,
`4zRc9HQegYG4MKj38pZQqUKkK8enCDD5jLHwqMnnx3yULPneUi358Q5anZ4CcDGsyGwsvgBnied8iGa5n6XGo5ps` (Jupiter
`shared_accounts_route_v2`, bytes 9..17 = `00e40b5402000000` = 10.0 SOL in, buying PUMP), and it **failed** with
`Custom(6001)` slippage.

So our earlier third-party finding and the user's observation are both partly right and describe different
wallets: an aggregator hop does convert SOL→quote before pump sees it (that is how a SOL-only buyer reaches these
curves, `CUSTOM_PAIRS.md` §4), but **this** wallet does not do it in the trade transaction at all — it keeps a
standing quote-asset inventory and its buy transaction is a single-hop, single-program spend of that inventory.

**Correction to D1/D2, established here from the TradeEvent bytes.** The third fee leg on the pump curve — 30 bps,
called "creator fee" in the earlier passes — is **cashback paid back to the trader**. In
`4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd` the anchor CPI event
(outer `e445a52e51cb9a1d`, inner `bddb7fd34ee661ee`, body 365 B, fully consumed by the IDL layout) decodes as
`creator_fee_basis_points = 0`, `creator_fee = 0`, `cashback_fee_basis_points = 30`, `cashback = 164,751`,
`fee_basis_points = 95`, `fee = 521,711`, `buyback_fee_basis_points = 5000`, `buyback_fee = 260,855`. The 164,751
SPYx went to `HiBeEwBgN6GhCiFa231VoSWAsrUn1f9BR9ByDs6KTssP`, which is exactly
`ATA(B17Y67n9scCKUGGRcjqy1G2mTJHiBUtKsdN6mfDweFJ1, SPYx, Token-2022)`, and `B17Y67n9…` is exactly
`PDA(["user_volume_accumulator", 2CQgjcdN…], 6EF8…)` (bump 255, re-derived), an account whose data carries
discriminator `56ff700e66359afa` = `sha256("account:UserVolumeAccumulator")[:8]` with `user = 2CQgjcdN…` at
offset 8. The coin's real creator is `AKtRfNN7anBbCiPMr5CwHxAuCiqKgpWem9DhZpu27maR` (BondingCurve offset 49) and
its creator vault `HGEYDu2MQiykRRRRKY446sobaobBXsXaN8n1ZFUD7aKm` received nothing. The gate is
`BondingCurve.is_cashback_coin` at offset 82 (`0x01` on this curve). **On a cashback coin the pump venue fee to
third parties is 95 bps a side, not 125 — but only 14 of the 43 pump-curve coins this wallet bought are cashback
coins.** On the other 29 (offset 82 = `0x00`) the identical 30 bps is a creator fee that leaves permanently, and
the venue fee is a hard 125 bps a side. Census and counter-example in §5.1.

---

## 2. The census

| | |
|---|---|
| Transactions signed by / touching the wallet address | 9,307 (2,638 succeeded, 6,669 failed) |
| … plus transactions touching only its quote ATAs | +7 (all successful) = 9,314 / 2,645 |
| Touching a non-SOL, non-USDC `QuoteControl` mint | 1,618 (481 ok, 1,137 failed) — 1,625 / 488 counting the 7 |
| Touching USDC | 7 |
| Successful custom-pair trades | 461 = 100 buys + 361 sell chunks |
| Distinct coins traded on a non-SOL quote | 84 (= 84 positions, 82 fully exited) |
| Inbound quote transfers from the treasury | 12 — **all inbound; zero outbound quote transfers** |

**Adaptation speed.** The pump programs redeployed at slot 445,691,021 (2026-09-09 19:30:47 UTC). Both of the
wallet's routers had already been redeployed **8 h 14 m earlier**: `3hGfVcg87…` at slot 445,597,163
(11:15:26 UTC, sig `5SUftYkV5iew43b2hA3durbF1xUfUGL2m5c7vji3RnbXicEBFcZCenjixEcvHuae6iHKnXeSEKe4ngCv5KJTZs23`)
and `GsaJ3CwKW…` at slot 445,597,392 (11:16:38 UTC, sig
`L2ELyErPr85KenCpVsXXAiMjd5ezfyAF2cuchWtFZN1DZpUHZwJxdx3SqtEJHAaLrbXPHoBfga2B6HyLZrJGJmh`). The operator
shipped first and waited. Then:

| t after deploy | event |
|---|---|
| +0:15:15 | first USDC-quoted buy `3ifoAvD9sUkZUxmLrAAdmbZhPnDRsPCPP9pP97tjYP1LqUpozbWMChuvrSaCwQoumS48m4gwnCPpamUb539gQauL`, `c2ab1c46684d5b2f`, 204.000000 USDC |
| +0:24:27 | treasury's first SOL→quote conversion `3KDtRVb4…` (10 SOL → 1.32991228 SPYx) |
| +0:37:17 | first SPYx lands in the wallet, `aZJdnaBr4LJ2PwdDvoE1DBDjntJS5Xt5Nvr5f1qvHZ4vGcwGqbvyNgzryxdVe3ZetbushWftf5r5qHpbhipJShx` |
| +7:41:12 | first non-SOL, non-USDC trade `4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd` (0.55603341 SPYx into `CWMy6qBC…pump`) |

The routers gained **no new opcodes**: the dispatch table of the current binary (re-derived from `.text`
instructions 1576–1692 of the 30,837-line disassembly; both program ids are byte-identical, ELF 292,912 B,
sha256 `e64ee459…`) accepts the same 19 opcodes as the 2026-09-06 baseline. What changed is that three
previously-dead opcodes went live: `0x0c` (LaunchLab sell), `0x12` (CPMM sell), `0x0b` (LaunchLab guarded buy,
still broken).

**Venues and routes.** Successful custom-pair transactions by top-level instruction:

| route | ok | failed |
|---|---|---|
| `GsaJ3` `0x0c` → LaunchLab `sell_exact_in` `9527de9bd37c981a` | 228 | 444 |
| `GsaJ3` `0x1f` → pump `sell_v2` `5df6823ce7e940b2` | 122 | 261 |
| LaunchLab `buy_exact_in` (top level) | 52 | 39 |
| pump `buy_exact_quote_in_v2` (top level) | 44 | 133 |
| `GsaJ3` `0x12` → CPMM `swap_base_input` | 11 | 196 |
| CPMM `swap_base_input` (top level) | 2 | 1 |
| `3hGfV` `0x1e` → pump `buy_v2` | 2 | 0 |
| `GsaJ3` `0x0b` (LaunchLab guarded buy) | 0 | 61 |

Positions by venue: pump curve 43, LaunchLab 39, CPMM 2.

**Quote assets.** Positions: NVDAx 21, SPYx 20, WBTC 17, DOGE 13, QQQx 7, HOODx 4, TSLAx 2. Transactions also
touched PUMP (105), SPCX (9), MSTRx (3). Current inventory: 12,433.15 DOGE, 8.875 NVDAx, 8.811 HOODx,
7.665 MSTRx, 6.446 SPYx, 2.858 TSLAx, 1.925 QQQx, 0.0276 WBTC, plus 9,945.04 USDC and 63.87 WSOL on
91.51 SOL of native balance.

**Size and clock.** Entry notional clusters at 1.2 / 1.5 / 1.8 / 2.5 / 3.0 / 3.4 / 4.0 / 4.2 SOL-equivalent
(median 2.97, max 10.1) — the same SOL-denominated ladder the SOL book uses, converted into quote units
off-chain. Median buy → first sell 7 slots; median gap between sell chunks 8 slots; median position life
32 slots (~13 s); 52 of 84 positions live under 50 slots. Median 4 sell chunks per exit (mean 3.6, max 11).

---

## 3. The buy template

One transaction, **no retry copies** (measured: 250 of 251 buy intents in the window are a single transaction;
sells are multicast). Durable nonce on 100 of 100 successful buys. Worked example throughout:
`4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd`,
slot 445,778,235, tx index 1222, 1,044 bytes, 30 accounts, LUT `FC7J2SLXXFZU25E3jGbrQyQWbznDBnvbhNfzWrHRgWnW`,
142,908 CU consumed.

### 3.1 The instruction list (7 top-level instructions, 90 of 100 buys)

| # | program | instruction | data |
|---|---|---|---|
| 0 | System | `AdvanceNonceAccount` | nonce `59YRdATerESghxAzt1sj13mwkknrkC9X6UQUfWCZqyoC`, authority = payer |
| 1 | ComputeBudget | `SetComputeUnitPrice` | `03` + u64 LE; here `0319ba650000000000` (9 B: `03` + u64 LE) = 6,666,777 µlamports/CU |
| 2 | ComputeBudget | `SetComputeUnitLimit` | `02` + u32 LE + **private tail**; here `02f0490200` = 150,000, tail `e70f00`… (see §3.4) |
| 3 | System | `CreateAccountWithSeed` | new `GLxjtUnx…`, 2,157,600 lamports, space **182**, owner Token-2022, seed 12 hex chars (`4243d3d2c067`) |
| 4 | Token-2022 | `InitializeAccount3` | that account, mint = the coin, owner = payer |
| 5 | **venue buy** | see §3.2 | |
| 6 | System | `transfer` | relay tip; 1,100,000 lamports in 93 of 100 buys, 1,000,000 in 7 |

The coin token account is **not** an ATA. It is a seeded account (`CreateAccountWithSeed` + `InitializeAccount3`,
182 bytes, 2,157,600 lamports) — cheaper than the ATA path, and the 12-hex-char seed is the intent's dedup key.
The rent is fully reclaimed by the `keep = 0` flush sell (§4). The **quote** ATA must already exist and already
hold the quote asset; the buy instruction does not create it (see the 6010 failure mode in §6.2).

### 3.2 The venue instruction, account by account

**(a) pump.fun `buy_exact_quote_in_v2`** — program `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`,
27 accounts, data 24 B: `c2ab1c46684d5b2f | spendable_quote_in u64 @8 | min_tokens_out u64 @16`.
Example `c2ab1c46684d5b2f 8d70500300000000 fdebad5f4b370000` = 55,603,341 SPYx units in, min 60,796,867,308,541
base out. Every role below was re-derived on chain (PDA bump in brackets):

| # | IDL name | value in `4Ejbt…` | derivation |
|---|---|---|---|
| 0 | `global` | `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | `PDA(["global"], pump)` [255] |
| 1 | `base_mint` | `CWMy6qBC…pump` | the coin |
| 2 | `quote_mint` | `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` | from `BondingCurve` offset 83 |
| 3 | `base_token_program` | `TokenzQdBNb…` | the coin's owner program |
| 4 | `quote_token_program` | `TokenzQdBNb…` | the quote's owner program (`Tokenkeg…` for WBTC/DOGE) |
| 5 | `associated_token_program` | `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` | constant |
| 6 | `fee_recipient` | `G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP` | `Global` bytes 354..386 (2nd entry of the fee-recipient array). The wallet used this one value on **44 of 44** pump buys |
| 7 | `associated_quote_fee_recipient` | `41Vaob3Xmc3QJGzaGQFvtC6MaUmM3cQntzx8jBR2jv4r` | `ATA(#6, quote)` |
| 8 | `buyback_fee_recipient` | `3BpXnfJaUTiwXnJNe7Ej1rcbzqTTQUvLShZaWazebsVR` | `Global` bytes 837..869. Also **44 of 44** |
| 9 | `associated_quote_buyback_fee_recipient` | `2j2Wm47KSgbZK69Hynss2mTeLypyx1obVGxQybVDPcS8` | `ATA(#8, quote)` |
| 10 | `bonding_curve` | `9cmdPgHeFk9gDnnqrYvKhUVyfPFzB8pgzFLuKmxiMPkV` | `PDA(["bonding-curve", coin], pump)` [254] |
| 11 | `associated_base_bonding_curve` | `EmWmyVts1ZXiKq9DYrYp1PmVj1V82aXnVni73b2PSyag` | `ATA(#10, coin)` [254] |
| 12 | `associated_quote_bonding_curve` | `9hdchq9EjYKLkygmF7JbufBiaE5wLCaF3NE7qSkNc3w1` | `ATA(#10, quote)` [255] |
| 13 | `user` | the wallet | signer, writable |
| 14 | `associated_base_user` | `GLxjtUnxDLwiqGrZYBMkwhbyBF29yTvq6fwSCHuVcxzw` | **the seeded account from ix 3, not an ATA** |
| 15 | `associated_quote_user` | `HQEXr7qWJmw8YwxxJBP6m4zbpfhuFcFcZbQM9BGWgMYq` | `ATA(user, quote)` [254] — must pre-exist |
| 16 | `creator_vault` | `HGEYDu2MQiykRRRRKY446sobaobBXsXaN8n1ZFUD7aKm` | `PDA(["creator-vault", creator], pump)` [255]. `creator` is `BondingCurve` @49 **as of the trade**, equivalently `TradeEvent.creator`: re-reading the curve today reproduces 39 of the 44 buys, and the 5 misses are coins whose creator was changed after the trade (e.g. `HKUcFJbgYt7H…`: curve now says `135gdryV…`, the trade used `8EmAjS1V…` → `cz2oUiHB…`) |
| 17 | `associated_creator_vault` | `DT5SLEyGM8FnoeW5VSfCETs3Q5r4pVY4cwy3gpGFCjc1` | `ATA(#16, quote)` |
| 18 | `sharing_config` | `9etMd94Ef9xSku4a9bTU7MuqBnwF2EEdf6QQRd9oYskB` | `PDA(["sharing-config", base_mint], pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ)`, canonical bump (255 here; 254/253/252/251/249 also observed). Re-derived on **168 of 168** pump/router instructions over 43 coins. **May be uninitialised** — `getAccountInfo` is `null` on 32 of the 43 coins (this one included); the other 11 are pfee-owned, 1,024 B |
| 19 | `global_volume_accumulator` | `Hq2wp8uJ9jCPsYgNHex8RtqdvMPfVGoYwjvF1ATiwn2Y` | `PDA(["global_volume_accumulator"], pump)` [255] |
| 20 | `user_volume_accumulator` | `B17Y67n9scCKUGGRcjqy1G2mTJHiBUtKsdN6mfDweFJ1` | `PDA(["user_volume_accumulator", user], pump)` [255] |
| 21 | `associated_user_volume_accumulator` | `HiBeEwBgN6GhCiFa231VoSWAsrUn1f9BR9ByDs6KTssP` | `ATA(#20, quote)` [255] — **receives the 30 bps cashback**; pump `createIdempotent`s it inside the CPI |
| 22 | `fee_config` | `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | `PDA(["fee_config", pump], pfee)` [253] |
| 23 | `fee_program` | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | constant |
| 24 | `system_program` | `1111…1111` | constant |
| 25 | `event_authority` | `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | `PDA(["__event_authority"], pump)` [255] |
| 26 | `program` | `6EF8rrec…` | self |

Settlement inside the CPI, every leg a `TransferChecked` in the **quote** asset:
54,916,879 → curve quote vault (#12), 260,856 → #7, 260,855 → #9, 164,751 → #21; total 55,603,341 = the argument
exactly. `net_to_curve × 1.0125 = gross`; fees are charged **on top of** the amount that reaches the curve, so the
fee is 123.4568 bps of the gross. The pfee program (`9aed8a5ca202a2bb`, log `GetFeesWithQuoteMint`) returns
24 bytes = `u64[3]{0, 95, 30}` (`Program return: AAAAAAAAAABfAAAAAAAAAB4AAAAAAAAA`); the 95 is split in two
equal halves (`fee` / `buyback_fee`, `buyback_fee_basis_points = 5000` in the TradeEvent) and the 30 is cashback.

**(b) Raydium LaunchLab `buy_exact_in`** — program `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`, 18 accounts,
data 32 B: `faea0d7bd59c13ec | amount_in u64 @8 | minimum_amount_out u64 @16 | share_fee_rate u64 @24 (always 0)`.
Example `4yuzTpkebU6gyzR4ZrJRZWCiNEMrN9WGwKhmxeJ7pKVysHgMqTp7ZrZWK6ybmPRGJHr45H4WhxTxhoq6uq4W7Kpu`:
`amount_in = 471,224,930,948` DOGE units. Accounts:
0 payer/signer · 1 authority PDA `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` · 2 `global_config`
(**per quote mint**: `E4RpUdyh…` for DOGE, `B7ctMMdG…` for SPYx, `83KjqrTT…` for QQQx; 371 B each) ·
3 `platform_config` `6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt` (944 B, constant) · 4 `pool_state` ·
5 user base token account (the seeded one) · 6 user quote ATA · 7 base vault · 8 quote vault · 9 base mint ·
10 quote mint · 11 base token program · 12 quote token program · 13 event authority
`2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` · 14 program · 15 System · 16 **platform fee quote ATA**
(owner `56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p`) · 17 share-fee quote ATA (owner
`9sHpTfmVpCfP2zexRNK6j38NBchMv1RWpdXPK5NEcZan`, always 0 because `share_fee_rate = 0`).
Fee on the buy: **100 bps of `amount_in` flat** to #16 (4,712,249,309 of 471,224,930,948); the pool receives
466,512,681,639 = 99.00%.

**(c) Raydium CPMM `swap_base_input`** — program `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C`, 13 accounts,
data 24 B: `8fbe5adac41e33de | amount_in u64 @8 | minimum_amount_out u64 @16`. Example
`3YqXYTSJrECSteq6PXdsY5DR22KmSC3hKUWbcPfLeU3HtFUotA3F5yUsYe79Ah5W935RHSSdtkzrg5CNtdzSj61R`
(`aeed050000000000` = 388,526 WBTC units). Accounts: 0 payer · 1 authority `GpMZbSM2…` · 2 `amm_config` ·
3 `pool_state` · 4 input (quote) token account · 5 output (coin) token account = the seeded one · 6 input vault ·
7 output vault · 8 input token program · 9 output token program · 10 input mint · 11 output mint ·
12 observation state. No separate fee transfer: the 25 bps is inside the constant product.

**(d) router `3hGfV` opcode `0x1e`** (2 of 100 buys) — 28 accounts = the pump `buy_v2` list plus
`SysvarRent111…` appended; data 25 B: `1e | deadline_slot u64 @1 | quote_in u64 @9 | min_tokens_out u64 @17`.
Example `Rmnygv7AU5zWH62rybhNNJAUt6rv8cdxB2doaWLDhPmqzL5UU8H9PghvNmsDr4jUWbTBgLBh4gVizSeNqYPhSmC`:
`1e a00b941a00000000 e100680100000000 59178255be190000` — the deadline is 445,909,920 = the landing slot itself;
`quote_in` 23,593,185 is exactly what reached the curve vault, and the wallet paid 23,888,101 =
23,593,185 + 112,068 + 112,068 + 70,780. The router converts a quote-in figure into the exact-out `buy_v2` call
on chain; that is the only guarded buy path used on custom pairs.

### 3.3 Argument derivation

* `spendable_quote_in` / `amount_in` = `round(target_size_sol / sol_per_quote_unit × 10^quote_decimals)`, where
  `target_size_sol` comes from the shared size ladder {1.2, 1.5, 1.8, 2.5, 3.0, 3.4, 4.0, 4.2, …} SOL and
  `sol_per_quote_unit` is an off-chain price. Nothing in the transaction contains a SOL leg, so **the price
  source is not on chain**; the only on-chain anchors are the treasury's own conversions (§5).
* `min_tokens_out` / `minimum_amount_out` is always **non-zero** on a buy (e.g. 60,796,867,308,541 in `4Ejbt…`;
  `2n22YRFNshzkknT8Esa7D5BZVjLWgc9XwYJdRrW3kz226P1z8QY4ZqxMc9JrU9cX8XxGGjhF4EzNbX3HX6hZQ4yU` carries
  32,368,387,606,862) — computed client-side from the last observed reserves. This is the asymmetry with the
  sell side, where `min_out` is 0 on all 361 chunks.
* `share_fee_rate` = 0 on every LaunchLab buy observed.

### 3.4 Compute budget, guards and lane

* CU limit: 150,000 modal on pump buys; 46,400–89,000 on LaunchLab/CPMM buys (they consume 32k–61k). CU price is
  set on 90 of 100 buys — 6,666,666 / 6,666,777 / 11,235,955 µlamports/CU are the modal values, giving a
  1,000,000–1,100,000-lamport priority fee at a 150,000 limit. Fee identity from ANALYSIS_REPORT holds:
  `5000 × signers + ceil(cu_price × cu_limit / 1e6)`.
* **Private tail on the CU-limit instruction.** `SetComputeUnitLimit` is `02` + u32; the wallet appends bytes the
  ComputeBudget program ignores. On buys the tail is **7 bytes**: `u32 trigger_id` + 3 bytes
  (e.g. `a91b0000 10 01 09` → trigger 7,081). On sells it is **5 bytes**: `u32 trigger_id` + 1 lane byte
  (e.g. `900f0000 02` → trigger 3,984, lane 2). 68 distinct trigger ids cover the window; one trigger id ties a
  buy to every chunk of its exit ladder. The meaning of the buy tail's last 3 bytes is not established (§8).
* **Guards.** None of the 100 buys uses a trigger-gated opcode (`0x1c` buy-after-trigger-wallet, `0x22`
  AMM-after-trigger); no trigger wallet is referenced in any of them; no Lighthouse instruction appears. The only
  on-chain guard on the direct paths is `min_tokens_out`; the `0x1e` path adds a `deadline_slot`.
* **Landing lane.** One tip transfer, no bundle carrier, no multicast. Destinations on successful buys:
  `node1CVxtFas2Pw5Vcf86Pq89Hqx4jveo1ntY7ARFMK` (53), Nozomi `noz3jAjPiHuBPqiSPkkugaJDkJscPuRhYnSpbi8UvC4` (25),
  `4ACfpUFoaSD9bfPdeu6DBt89gB6ENTeHBXCAi87NhDEE` (7), `DiTmWENJsHQdawVUUKnUXkconcpW4Jv52TnMWhkncF6t` (4),
  Temporal `TEMPaMeCRFAS9EKF53Jd6KpHxgL47uWLcpFArU1Fanq`, `LandXXxDXaSS8MjrqG9nri51htrfM6V4R3zXDVCeV8R`,
  `J4cL8c22KNLHwheuWxK1SCYBWASWPGhEi6xvcGyf6o3S` on failures. Flat 1,100,000 lamports.
* **Timing.** The pump-curve buys are **same-slot-as-create cut-ins, not rank-1 snipes.** `4Ejbt…` is the
  **5th** transaction ever to touch `CWMy6qBC…pump`, not the first: the mint has 272 signatures and the oldest
  four are, in slot 445,778,235, block index 1033
  `1Zas5L9np8Z6k4ay89qARWtfDZ6xyrNyojm9jEo8hEjka6zNUvfWPrsdiNrC1QLXVqfhScFNsUKZxu6tEocqSL9` — a `create_v2`
  (`d6904cec5f8b31b4` = `sha256("global:create_v2")[:8]`, 119 B) plus a dev `buy_exact_quote_in_v2`
  (`c2ab1c46684d5b2f`) in one transaction — then two more third-party `buy_exact_quote_in_v2` at indices 1034
  and 1035, then the failed third-party `buy_exact_sol_in` `5h2p4zrp…` at 1217. The wallet's buy is at block
  index **1222 of 1261**, 189 index positions behind the create and behind three landed buys.
  `4gmj2mJ9Gpw52Kf9ckZtP3QfbUKC6TGWoZ8MX6WV1BcRvZfGw9en2xsFeKDyLNMFsrgboNaPPbZmACXP5zFVB2W1` is rank **2** on
  `EUDTDjoNNeKZGq6PptrWSz2DQsTEYXji3gqsSjEHpump` and landed at index 971 of slot 445,784,632 against the
  create `428EhnDQVApp63bAr4wopNwsiwXd1MouxG1wmvyJ26M6eFfyTwaGnBo3i56usBYG8w4HgPW1g7VtiPXa8wHBWM19`
  at index **175** of the same slot — 796 index positions *after* it, not 6 before it. (Index 977 in that slot
  is `5QAREhWdw1fin6Fd…`, an unrelated third-party transaction that **failed** `InstructionError[3] Custom(2002)`
  in program `ESQHZej9SVn8fm…`; it is merely the third signature on the mint. The earlier text mistook it for the
  create.) No rank-1 example exists in this book. The LaunchLab and CPMM buys are cut-ins: 103 and 1,104 slots
  after the pool's creation, rank 26 and 21.

---

## 4. The sell template

**Every non-SOL-quoted sell goes through the sibling router `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU`.
There is not one top-level pump/LaunchLab/CPMM sell in the window.** The wallet's SOL-quoted sells use the
byte-identical `3hGfVcg87…` with opcode `0x07` and the same 17-byte payload — one code base, two program ids.

### 4.1 The instruction list (3 top-level instructions, 251 of 361 chunks)

| # | program | instruction |
|---|---|---|
| 0 | ComputeBudget | `SetComputeUnitLimit` + 5-byte private tail. **No `SetComputeUnitPrice`** on 349 of 361 chunks — the sell pays only the 5,000-lamport base fee plus a tip |
| 1 | router `GsaJ3…` | one of `0x1f` / `0x0c` / `0x12` (below) |
| 2 | Token-2022 | `CloseAccount` on the seeded coin account → payer — **only on the flush chunk** (98 of 361), refunding 2,157,600 lamports |
| 3 | System | `transfer` tip, 1,000,000 lamports (243), 110,000 (106, the Jito value) or 1,500,000 (12) |

No durable nonce on 349 of 361 chunks (sells ride a recent blockhash). CU limit 150,000 (230) / 160,000 (120) /
100,000 (11).

**Multicast.** A sell intent is broadcast as **3 identical transactions** (mode). Intent = one identical
`(opcode‖payload, account list)` burst, split whenever the gap between copies exceeds 4 slots. Over the 1,262
router-sell transactions on a `QuoteControl`-quoted coin there are **440 intents**; the **361** of them that
produced a landed chunk (exactly one landed chunk each, reconciling with the 361 sell chunks in §2) break down:

| copies broadcast | intents with a landed chunk | all intents |
|---|---|---|
| 1 | 30 | 54 |
| 2 | 35 | 62 |
| 3 | **204** | 223 |
| 4 | 92 | 95 |
| 5 | 0 | 3 |
| 6 | 0 | 2 |
| 8 | 0 | 1 |
| **total** | **361** (1,080 copies) | **440** (1,262 copies) |

Median slot spread within an intent is 0 (mean 0.37, max 5 for the landed ones). The first to land wins; the
losers abort cheaply — see §6.2. Buys are never multicast. *(The earlier "201 of 359 / 88 / 33 / 30" figures did
not sum to their own denominator; this table does.)*

### 4.2 The three opcodes

| opcode | data | accounts | CPI |
|---|---|---|---|
| `0x1f` | 17 B: `1f \| tokens_to_keep u64 @1 \| min_quote_out u64 @9` | 26 = the pump `sell_v2` account list verbatim | pump `sell_v2` `5df6823ce7e940b2` |
| `0x0c` | 9 B: `0c \| tokens_to_keep u64 @1` | 18 = the LaunchLab list | LaunchLab `sell_exact_in` `9527de9bd37c981a` |
| `0x12` | 9 B: `12 \| tokens_to_keep u64 @1` | 14 — **account[0] is the CPMM program itself, account[1] the payer** | CPMM `swap_base_input` `8fbe5adac41e33de` |

The `0x1f` account list is the pump `sell_v2` IDL order exactly: 0 `global` · 1 `base_mint` · 2 `quote_mint` ·
3/4 token programs · 5 ATA program · 6 `fee_recipient` · 7 its quote ATA · 8 `buyback_fee_recipient` · 9 its
quote ATA · 10 `bonding_curve` · 11/12 its base/quote ATAs · 13 `user` (signer) · 14 `associated_base_user`
(the seeded account) · 15 `associated_quote_user` · 16 `creator_vault` · 17 its quote ATA ·
18 `sharing_config` = `PDA(["sharing-config", base_mint], pfee…VojVZ)` (see §3.2a #18) · 19 `user_volume_accumulator` · 20 its quote ATA (**cashback**) · 21 `fee_config` ·
22 `fee_program` · 23 System · 24 `event_authority` · 25 `program`. Verified on
`2cnecLrpJGf1XE9SVinWHC9d5NqpxMDcMF3zzJmSeveKFx4nSfKaaYjDicuv1m2zkK16XHbqGuSZxZLWvdGvdv4J`.

### 4.3 "Sell everything" and the ladder

`tokens_to_keep` is an **absolute post-trade token target**, not a fraction. The router reads the coin token
account balance at runtime and CPIs `amount = balance − tokens_to_keep`. Verified on 31 of 31 chunks of three
complete ladders: the post-trade balance equals the `keep` field exactly, and the next chunk's inner amount
equals the previous chunk's `keep`.

* **Sell everything = `keep = 0`.** `2cnec…` carries `1f00000000000000000000000000000000`: keep 0, min_out 0, and
  the inner `sell_v2` amount is 73,951,553,970,823 = the entire balance. That chunk also closes the coin account.
* **Partial chunk.** `4wZPeKqdt4ywuQix3ZuAnKd7FgNTq7kudbkBfUH1K486WtZeKoyosNsjLX195Axy2honmnAA6hmEbppZyUF4v1ES`
  carries `1f 97da6d58f9140000 0000000000000000`: keep 23,061,163,006,615 against a pre-balance of
  32,944,518,580,855, and the inner amount is exactly the difference, 9,883,355,574,240.
* Chunk sizes are constant inside one ladder (e.g. 5 × 5,658,432,657,603 then a flush) but differ across ladders;
  the rule that picks the size is client-side and is **not established** (§8).
* **`min_out` is 0 on all 361 chunks**, in both the router field and the inner program field. Get out at any
  price. Buys always carry a non-zero minimum. That asymmetry is the single clearest sign this is a flipper and
  not a market maker.

### 4.4 Where the proceeds go

**Nowhere.** Proceeds land in the wallet's quote ATA and stay there. All 12 quote-asset SPL transfers touching
the wallet in the window are **inbound** from the treasury; there is not one outbound quote transfer, no
`closeAccount` on a WSOL account inside a sell, and no aggregator CPI in any of the 361 chunks. The only
transaction in the window referencing both WSOL and a quote-control mint is the failed Jupiter buy `4zRc9HQe…`.
Cross-check: quote inventory now = 143.257 SOL-equivalent, total inbound quote received = 104.433, difference
+38.824 against the position table's +38.026 (the gap is the two unexited positions plus the unpriced
PUMP/SPCX/HYPE/TTWO holdings). **The wallet's profit is denominated in tokenised stocks and never converted
back.**

---

## 5. The economics

### 5.1 Cost per leg, from the bytes

| venue | entry venue fee | exit venue fee | of which returns to the trader | break-even price move (venue only) |
|---|---|---|---|---|
| pump curve, **non-cashback coin (29 of the 43 positions)** | **123.457 bps of gross in** (95 protocol + **30 creator**, charged on top of the net) | **125.000 bps of gross out** | **none** | **251.9 bps** |
| pump curve, **cashback coin (14 of the 43)** | same 123.457 bps, but the 30 bps leg is cashback into `ATA(user_volume_accumulator, quote)` | same 125.000 bps | 30 bps each side, **if `claim_cashback_v2` works on a quote mint — not established (§8)** | **251.9 bps** unclaimed; **191.8 bps** claimed |
| Raydium LaunchLab | **100.000 bps of `amount_in`** flat | **125.000 bps of gross out** (25 protocol + 100 platform) | none | **228.9 bps** |
| Raydium CPMM | 25 bps embedded in the constant product (no separable transfer) | 25 bps on the coin leg + 100 bps creator on the quote leg | none | **~152 bps** (lower bound) |
| Token-2022 coin transfer fee | 0 / 100 / 300 bps **per coin transfer** — charged on the buy credit **and again on every sell chunk** | | none | adds `(1 + n_chunks) × rate` |

**The 30 bps leg is cashback only when `BondingCurve.is_cashback_coin` (offset 82) is `0x01`.** I read offset 82
on all 43 bonding curves the wallet bought on the pump curve: **14 are `0x01`, 29 are `0x00`.** On the 29 the
identical 30 bps is a creator fee that leaves the trader for good. Counter-example from this document's own
§3.2(d) transaction `Rmnygv7AU5zWH62rybhNNJAUt6rv8cdxB2doaWLDhPmqzL5UU8H9PghvNmsDr4jUWbTBgLBh4gVizSeNqYPhSmC`
(coin `A3Sdj2V46FG1zrBgWEerCvcjShohu7X4WtpFfn9Qpump`, curve `4gPkY8wDP9AnZsv8uBDUVGjykzhLKgdUTHTCcnJQ2Vzq`,
offset 82 = `0x00`): the `TradeEvent` (`e445a52e51cb9a1d` / `bddb7fd34ee661ee`, 350-byte body, 0 left over)
decodes `creator_fee_basis_points = 30`, `creator_fee = 70,780`, `cashback_fee_basis_points = 0`, `cashback = 0`,
`fee = 224,136`, `buyback_fee = 112,068`, `quote_amount = 23,593,185` — and the 70,780 SPYx `TransferChecked`
goes to `3CecuE6x1A6CeNsSNrGfzDr8pMnNR3wVoEDqgMK5T1tG`, which is exactly
`ATA(PDA(["creator-vault", BZC7VEj5Y9Ege3cTRGBZW2zW7pjw3hpiSkcAoYKysvue], pump), SPYx, Token-2022)` — account
#17, the creator vault — not `HiBeEwBg…`. **So the 30 bps is returnable on a third of the pump-curve book and a
hard cost on the other two thirds.** Realised return does not separate them: the 14 cashback positions returned
+3.56% on 41.47 SOL of notional, the 29 non-cashback +3.44% on 80.57 SOL.

Worked receipts: pump `4Ejbt…` 55,603,341 gross → 54,916,879 curve + 260,856 + 260,855 + 164,751 (123.457 bps);
pump sell `2cnec…` 60,087,283 gross → 59,336,191 net + 285,415 + 285,415 + 180,262 (125.000 bps); LaunchLab buy
`4yuzTpke…` 471,224,930,948 → 466,512,681,639 pool + 4,712,249,309 platform (100.000 bps); LaunchLab sell
`57o5RaD7TsTy2pP4ZAvvPAMtTq2PTphCY15mhL9K9EAz83DjwhKfj3mxXts2DGAZfRrxdPFyBxmg1Vrk9bciBdGC` 11,612,136 gross →
11,466,984 net + 29,031 + 116,121 (125.000 bps) — **but only two of those three legs are transfers.** The quote
vault's balance delta is −11,583,105 = 11,466,984 (`TransferChecked` to the wallet) + 116,121 (`TransferChecked`
to the platform fee ATA, owner `56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p`). The 25 bps protocol leg, 29,031,
**stays in the pool's quote vault as an accrual and is never transferred in this transaction**; it is visible
only in the LaunchLab trade event (`bddb7fd34ee661ee`, 131-byte body: `amount_in` 8,319,805,823,755 @32+56,
`amount_out` 11,466,984 @96, **protocol_fee 29,031 @104**, platform_fee 116,121 @112, share_fee 0 @120). The
same receipt also shows the coin-side Token-2022 fee: the wallet debits 8,403,844,266,420 and the vault receives
8,319,805,823,755, a withholding of 84,038,442,665 = exactly 1.0000%. Token-2022 withholding measured on the credit leg: DOGE-quoted
`7yJbJQRk…` 1.0000%, QQQx-quoted `CxNFsqNj…` 3.0000%, WBTC/CPMM `2UVDQZ4C…` 1.0000%; zero on all seven pump-curve
buys.

### 5.2 SOL-side cost

| item | window total (lamports) | per position (84) |
|---|---|---|
| base + priority fees on the 461 landed transactions | 94,345,385 | 1,123,159 |
| relay tips on those | 381,960,000 | 4,547,143 |
| fees on the 1,137 failed attempts | 205,057,991 | 2,441,167 |
| **total SOL burned on the custom-pair book** | **681,363,376 = 0.681363376 SOL** | **8,111,469 = 0.008111469 SOL** |

*(Corrected. An earlier revision printed 0.705830182 SOL / 0.0084027 SOL per position, which is 24,466,806
lamports more than its own three components and is not derivable from anything in this document. The three
components are right and reproduce exactly: 94,345,385 + 381,960,000 + 205,057,991 = 681,363,376.)*

Splitting the same numbers by leg: buys are 100 transactions, 90,500,385 lamports of fee (905,004 each — they are
the only leg that sets a CU price) and 109,300,000 of tips (1,100,000 × 93 + 1,000,000 × 7); sell chunks are 361
transactions, 3,845,000 of fee (10,651 each) and 272,660,000 of tips (1,000,000 × 243 + 110,000 × 106 +
1,500,000 × 12) — the 243 / 106 / 12 split is exactly §4.1's.

= **16.01 bps** of the 297.55 SOL notional counting only landed transactions, **22.90 bps** counting the
failures. Seeded-account rent (2,157,600 lamports) is reclaimed by the flush sell and is excluded. Tip
destinations on the 461 landed transactions are the private `node1*` set (`node1CVxt…` 120, `node1VwH1…` 65,
`node1EoLo…` 59, `node1L7Xa…` 55) plus Nozomi 25 and a long tail.

### 5.3 Realised result

| | positions | notional (SOL-eq) | realised (SOL-eq) | return | win rate | median hold |
|---|---|---|---|---|---|---|
| Raydium LaunchLab | 39 | 169.59 | **+31.70** | +18.69% | 30/39 = 76.9% | 56 slots |
| Raydium CPMM | 2 | 5.91 | +2.07 | +35.07% | 2/2 | 78 slots |
| pump.fun curve | 43 | 122.04 | +4.25 | +3.48% | 13/43 = 30.2% | 6 slots |
| **all** | **84** | **297.55** | **+38.03** | **+12.78%** | 45/84 = 53.6% | 32 slots |

**These are net figures.** Every row is built from the wallet's own pre/post token-balance deltas, so the venue
fee, the cashback withhold and the coin's Token-2022 transfer fee are already inside them. Read straight off
mainnet: on the buy `4Ejbt…` the wallet's SPYx delta is **−55,603,341** — the *gross* debit, of which the curve
got 54,916,879 and 260,856 / 260,855 / 164,751 went to `G5UZAVbA…`, `3BpXnfJa…` and the cashback ATA
`HiBeEwBg…`; on the sell `2cnec…` the wallet's SPYx delta is **+59,336,191** — the *net* credit, 60,087,283 gross
less 285,415 + 285,415 + 180,262. Applying the §5.1 rates to the table's own notional and proceeds, the venue
cost already paid is **254.4 bps** of notional on the pump book, **250.2 bps** on LaunchLab and **196.0 bps** on
CPMM. Nothing below may be compared against a break-even a second time.

After SOL gas and tips (0.681363376 SOL): **+37.344 SOL**, i.e. **+0.4446 SOL per position**, **+1.424 SOL/hour**. By quote:
SPYx +13.27 (20 pos), WBTC +11.05 (17), NVDAx +9.40 (21), QQQx +3.53 (7), DOGE +0.65 (13), TSLAx +0.23 (2),
HOODx −0.11 (4). Exact quote-unit P&L (no conversion): DOGE +755.94095158, NVDAx +4.29957416, SPYx +1.76871776,
QQQx +0.50246276, TSLAx +0.06477249, WBTC +0.01445462, HOODx −0.09692732. Concentration: the top 3 positions
are +13.05 of the +38.03; median position return is only +3.36%.

### 5.4 Break-even follow-through — and what it may *not* be compared to

Break-even is a **forward** number: it tells a builder pricing a new trade how far the quote-denominated price
must move before a round trip clears. Adding the corrected **22.90 bps** of SOL-side cost to §5.1 (entry fee
charged on top of the net, exit fee deducted from the gross):

| venue | venue-only | + SOL-side cost |
|---|---|---|
| pump curve (either kind of coin, cashback unclaimed) | `1.0123457 / 0.9875 − 1` = **251.9 bps** | **274.8 bps** |
| pump curve, cashback claimed on both legs (14 coins only, and see §8) | `1.0095 / 0.9905 − 1` = **191.8 bps** | **214.7 bps** |
| Raydium LaunchLab | `1 / (0.99 × 0.9875) − 1` = **228.8 bps** | **251.7 bps** |
| Raydium CPMM | `1 / (0.9975 × 0.9875) − 1` = **152.0 bps** | **174.9 bps** |

Add `(1 + n_sell_chunks) ×` the coin's Token-2022 transfer fee where the coin has one.

**These may not be subtracted from §5.3.** An earlier revision argued that "the 43 pump-curve snipes returned
+3.48% against a 2.77% break-even". That double-counts: +3.48% is what *survived* the venue cost, not a gross
move to be tested against it. The same error was applied to the CPMM line, adding "~600 bps" of Token-2022
transfer fee to a break-even against a realised +35.07% that had already paid it.

**The right statement about the pump-curve half is stronger, not weaker.** The 43 pump-curve positions returned
**+4.25 SOL on 122.04 SOL of notional = +3.48% net of a 2.54% venue cost**, i.e. **+0.0348 SOL per SOL of
notional**, or **+0.0320 after the 0.008111 SOL/position of gas**. `LIVE_SYSTEM_DESIGN.md`'s Phase-2 gate is
**+0.10 per SOL**. The bucket fails it on its own arithmetic, by a factor of three — and the sample cannot even
rule out zero:

* bootstrap over the 43 positions (20,000 resamples, seed 7): mean **+0.0988 SOL/position**, 95% CI
  **[−0.0325, +0.2734]**, **P(mean ≤ 0) = 0.090**;
* equal-weight mean position return **+1.59%**, 95% CI **[−1.55%, +5.17%]**; **median −2.37%**; 13 of 43 winners;
* **excluding its three best positions the bucket is −0.75 SOL.**

LaunchLab is a different animal on the same test: mean **+0.8129 SOL/position**, 95% CI **[+0.3907, +1.2799]**,
**P(mean ≤ 0) = 0.000**, median position return +10.45%, 30 of 39 winners, and +18.65 SOL still left after
removing its own top three. **The custom-pair edge in this window came from the LaunchLab cut-ins, not from
sniping the new curves** — and that conclusion now rests on a dispersion test rather than on a fee comparison
that was counted twice.

### 5.5 Against the SOL lane — and against *our* constraints

SOL per hour is the wrong axis for us, because the two books do not run on the same capital. Our stated
constraints are **15 SOL and one position at a time**. Measured against those:

| | custom-pair lane (this window, realised) | SOL lane (target, 48 h 2026-09-01/02, realised) |
|---|---|---|
| positions | 84 in 26.231 h (3.20/h) | 2,200 in 48 h (45.8/h) |
| concurrent positions | p-max **2**, mean concurrency **0.045** | p50 **3**, p90 **6**, max **12** |
| peak concurrent open notional | **15.83 SOL** | **56 SOL** (p50 11, p90 21.7) |
| largest single position | **9.98 SOL** (median 2.97, mean 3.54) | — |
| working capital actually required | **31.72 SOL-eq** (see §6.1) | wallet balance held **73.4–109.6 SOL**; 41.7–260.8 SOL deployed per hour |
| **reproducible at 15 SOL, one position at a time?** | **yes, nearly as observed** | **no** |
| per position, after gas | **+0.4446 SOL** | +0.2342 SOL |
| SOL-side cost per position | **0.008111 SOL (22.90 bps of size)** | 0.182 SOL (607–1,013 bps of a 1.8–3.0 SOL size) |
| priority+base fee per landed trade | **204,654 lamports** | ~10,000,000 lamports |
| execution outflow per hour | **0.026 SOL/h** | **9.86 SOL/h** (326.7 priority + 146.3 tips + 0.19 base over 48 h) |
| P&L per hour | +1.424 SOL/h | +10.50 SOL/h |
| **P&L per unit of working capital** | **+1.199× in 26.2 h = +1.10 bankroll-turns/day** | +503.8 / 56 = 9.00× in 48 h = 4.50 turns/day (on max exposure); 2.75 turns/day on the 91.5 SOL mid balance |

Two things follow, and neither is "the rate cannot support a bankroll".

**First, the +10.5 SOL/hour comparator is out of scope for us.** `recovered/session2/results/entries.json`
(`cadence`) records what producing it took: 3 concurrent positions at the median and up to 12, 11 SOL of open
exposure at the median and up to 56, a working balance of 73.4–109.6 SOL, and 41.7–260.8 SOL deployed per hour.
At 15 SOL, one position at a time, that book is not a thing we can choose. Comparing to it is comparing to a
business we cannot enter.

**Second, the custom-pair book *is* reproducible at our size, and this document never said so.** Under a strict
greedy one-position-at-a-time rule, **77 of the 84 positions survive and carry +36.24 of the +38.03 SOL
(95.3%)**; no position exceeds 9.98 SOL of notional; peak concurrent exposure is 15.83 SOL and peak concurrent
count is 2. Better still, the capital is per-quote and the quotes are not equally productive (§6.1). Funding the
four best — **WBTC, SPYx, NVDAx, TSLAx, 14.34 SOL-equivalent of standing inventory in total** — captures **60 of
the 84 positions and +33.96 of the +38.03 SOL (89.3%)**, with a peak concurrent exposure of **12.89 SOL**. That
fits inside 15 SOL with room. On that footing the lane returns **+1.29 SOL/hour on 14.34 SOL-eq of deployed
capital ≈ 2.2 bankroll-turns per day.**

The reason the per-trade number is better than the SOL book's is not that the coins are better — it is that
nobody is competing: the wallet pays 204k lamports of priority fee per landed custom-pair trade against ~10M
lamports on the SOL book, a 52× difference, for a comparable fill rate (30% vs 28%).

Two honest caveats. First, the custom-pair SOL figures are quote-unit P&L multiplied by a **fixed** quote/SOL
price taken from the treasury's own 2026-09-09 executions (SPYx 7.504976, NVDAx 2.186572, WBTC 764.202318,
QQQx 7.031920, TSLAx 3.596475, DOGE 0.00085637, HOODx 1.130075, MSTRx 1.304608 SOL per unit); the wallet never
traded quote against SOL, so nothing here is marked to a market and any drift of SPYx/NVDAx/WBTC against SOL over
26 h is uncaptured. Second, the SOL-lane column is a different 48-hour window and the `MATH_ENGINE_V3` column is
our own simulated fill, not the target's realised — the three columns are indicative, not like-for-like.

---

## 6. What it takes to copy it

### 6.1 Inventory: mandatory, and measured — 31.72 SOL-equivalent, not 70–105

**A standing quote-asset balance is mandatory.** `buy_exact_quote_in_v2` reverts if
`associated_quote_user` is not an initialised Token-2022/Token account: 98 of the wallet's own buy failures are
`InstructionError[5] Custom(6010)`, `AnchorError thrown in programs/pump/src/buy_v2.rs:108. Error Code:
AccountTypeNotSupported`, with `Program log: Left: 11111111111111111111111111111111 / Right:
TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` — a System-owned account where a token account was required
(`u5qD7g2cLNUfyfF8J85X6bd3hKmnTTfxyagdkvymd64PQpv5dgWBnWueU9UWLfjUh5uEjfhxkDCbPDfYZg2znXB`). **All 98 are on
PUMP (91) and SPCX (7) — exactly the two quotes the wallet has no inventory in.** It attempted 103 PUMP-quoted
trades and landed 2; its single attempt to buy PUMP with 10 SOL through Jupiter failed on slippage. That is the
whole inventory problem in one wallet's data.

Practical consequences for us:

* One ATA and one funded balance **per quote asset we want to trade**. The address space is **95 quote assets:
  the 93 `QuoteControl` mints plus SOL (`quote_mint = Pubkey::default()`) and USDC**, neither of which is in the
  93 (`CUSTOM_PAIRS.md`; and `grep` for either in `quote_mints_onchain.json` returns nothing). This document's
  own USDC half depends on that: the USDC-quoted coin it trades, `7U5vgQafT3mxnx3osr5FQn51MpeNLZxyUnn4GRh2pump`,
  has `BondingCurve` `Phx8iqJZwEa3HLN63e3CVgjKdRWHjZ59yLML4QvpLtT` with offset 83 =
  `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` — outside the 93. A copy sized to "the 93" would omit the very
  quote asset used to confirm the second half of the user's claim. The target concentrates on 7.
* **The requirement is measured, not guessed, and it is 31.72 SOL-equivalent in total — not the 70–105 an
  earlier revision implied by prescribing "~10–15 SOL-equivalent per quote asset" across 7 quotes.** The
  minimum standing balance that would have funded the book is the maximum drawdown of each quote balance over
  the 461 landed trades, in trade order:

  | quote | positions | required standing balance | = SOL-eq | realised P&L | P&L ÷ requirement | peak concurrent notional |
  |---|---|---|---|---|---|---|
  | DOGE | 13 | 10,478.413637 | 8.973 | +0.647 | 0.07× | 15.83 (2 open) |
  | QQQx | 7 | 0.94290690 | 6.630 | +3.533 | 0.53× | 7.02 (1) |
  | NVDAx | 21 | 1.90892985 | 4.174 | +9.401 | 2.25× | 9.98 (2) |
  | SPYx | 20 | 0.55603341 | 4.173 | +13.274 | 3.18× | 9.03 (2) |
  | TSLAx | 2 | 1.15865382 | 4.167 | +0.233 | 0.06× | 4.17 (1) |
  | WBTC | 17 | 0.00238753 | 1.825 | +11.046 | 6.05× | 9.87 (2) |
  | HOODx | 4 | 1.57452330 | 1.779 | −0.110 | −0.06× | 1.78 (1) |
  | **all** | **84** | | **31.722** | **+38.026** | **1.20×** | **15.83** |

  Note what this says about sizing: **inventory *held* and inventory *required* are different numbers.** The
  target's 143 SOL-equivalent of quote holdings is an accumulated profit position, not a working requirement.
  The working requirement is 31.72 SOL-eq, and four of the seven quotes (WBTC, SPYx, NVDAx, TSLAx) account for
  14.34 SOL-eq of it and +33.96 of the +38.03 SOL. **Inventory is a real constraint, but it is not the binding
  one at our size.** The binding constraints are the quote-price risk in the third bullet and the venue decode
  in §6.3.
* Inventory has to be topped up **out of band**, in a separate wallet and a separate transaction, exactly as the
  treasury does: `transfer → syncNative → aggregator → closeAccount → transferChecked`. Putting the aggregator
  hop into the trade transaction (which is what the third-party route in `CUSTOM_PAIRS.md` §4 does) costs an
  extra AMM hop, ~10 bps of aggregator platform fee and the CLMM pool fee, plus the CU and the account slots.
* **We carry the quote asset's price risk.** The target holds SPYx/NVDAx/WBTC positions worth 143 SOL-equivalent
  and never sells them for SOL. A copy that measures P&L in SOL is running an unhedged long in tokenised
  equities on top of its trading book. That is a business decision, not an implementation detail.

### 6.2 The extra failure modes, with counts

| error | n | route | meaning |
|---|---|---|---|
| `Custom(1120)` = 0x460 | 348 | `GsaJ3 0x0c` | router "nothing to sell": `keep ≥ balance`. Verified: on every sampled failure `keep == balance` exactly (e.g. `4xoe54t1eAUEqEphSkSfdHEFm5bKNUQ7Lz9hUR5kfLQhXfgmoDtuxDBRJ58jP6QaPWeowkwKxjMdZE6StQzLvqcA`). The LaunchLab analogue of `0x07`/`0x1f`'s 170 |
| `Custom(35)` = 0x23 | 178 | Token-2022 `CloseAccount` at ix 2 | **new to custom pairs**: `An account can only be closed if its withheld fee balance is zero, harvest fees to the mint and try again`. Any coin with a Token-2022 transfer fee blocks the rent-refunding close (`4zmE9GKwseMFqk3QabiWFqd7DWHKoaLnND16WmTedNoEW471WrtNz8Em7qQHVzdoFyVhXez7Ufu2cUfs46hkHjvg`) |
| `Custom(170)` = 0xaa | 160 | `GsaJ3 0x1f` | router "nothing to sell", losing multicast copy |
| `Custom(3102)` = 0xc1e | 98 | `GsaJ3 0x1f` | `associated_base_user.data_len < 165` — the winning copy already closed the account |
| `Custom(6010)` | 98 | pump buy | `AccountTypeNotSupported`: missing quote ATA (§6.1) |
| `ProgramFailedToComplete` (`** PANICKED **`) | 96 + 40 | `GsaJ3 0x0c`, `0x0b` | router panics reading a token account with `data_len < 72` |
| `Custom(6004)` | 34 | LaunchLab buy | `ExceededSlippage` (`buy_exact_in.rs:228`) |
| `Custom(6042)` | 24 | pump buy | `BuySlippageBelowMinTokensOut` (`buy_v2.rs:858`) |
| `Custom(110)` = 0x6e | 18 | `GsaJ3 0x12` | CPMM "nothing to sell", same `keep == balance` proof |
| `Custom(6005)` | 1 | CPMM buy | `ExceededSlippage` (`swap_base_input.rs:150`) |

Three of these are genuinely new relative to the SOL lane: the **Token-2022 close block** (which strands
2,157,600 lamports of rent per affected coin and forces a `HarvestWithheldTokensToMint` before the close),
the **missing-quote-ATA revert**, and the **broken `0x0b`** guarded LaunchLab buy (61 attempts, 0 successes, a
Rust panic after 863 CU on a 34-byte payload — the operator shipped it and it has never worked).

### 6.3 What changes in the scorer

The scorer today reads SOL-denominated pump.fun activity. To see this book at all it needs:

1. **A quote dimension on every trade row.** Read `BondingCurve.quote_mint` at offset 83 and stop assuming SOL.
   The `TradeEvent` on a custom pair has `sol_amount = 0`, `virtual_sol_reserves = 0`, `real_sol_reserves = 0`;
   the live numbers are `quote_amount`, `virtual_quote_reserves`, `real_quote_reserves` at the **end** of the
   event body, after the variable-length `ix_name` string and the `shareholders` vector. Any decoder that reads
   the SOL fields silently records zeros.
2. **The full `TradeEvent` tail.** `docs/idls/pumpfunbondingcurve_idl` already carries it and it is correct — I
   re-verified the whole struct byte-exact against mainnet (`4Ejbt…` 365 B body, `2cnec…` 351 B, zero left over
   in both): after `last_update_timestamp` come `ix_name: string`, `mayhem_mode: bool`,
   `cashback_fee_basis_points: u64`, `cashback: u64`, `buyback_fee_basis_points: u64`, `buyback_fee: u64`,
   `shareholders: Vec<Shareholder>`, `quote_mint: pubkey`, `quote_amount: u64`, `virtual_quote_reserves: u64`,
   `real_quote_reserves: u64`. The risk is not the IDL, it is any hand-rolled decoder that stops at
   `last_update_timestamp` or reads fixed offsets: `ix_name` and `shareholders` are variable-length, so every
   field after them must be parsed sequentially. (`CreateEvent` **is** 8 bytes short in our copy — see
   `CUSTOM_PAIRS.md` §3.)
3. **A quote→SOL price map** so sizes and scores are comparable across quotes, refreshed from an oracle or from
   our own conversions. Everything in §5 depends on it and it is the weakest number in this document.
4. **Two more venues.** 39 of 84 positions and +31.70 of the +38.03 SOL are on **Raydium LaunchLab**, which the
   scorer does not decode at all today (`buy_exact_in` `faea0d7bd59c13ec`, `sell_exact_in` `9527de9bd37c981a`,
   per-quote `global_config`), and 2 more on Raydium CPMM. A pump-only scorer would have seen the least
   profitable third of this book.
5. **`is_cashback_coin` / `is_mayhem_mode`** (BondingCurve offsets 82 and 81) in the cost model, because they
   move the effective fee between 95 and 125 bps a side.

### 6.4 What changes in the sniper design

Against `LIVE_SYSTEM_DESIGN.md`:

* **§8, the router.** The three planned opcodes are SOL-only. A custom-pair copy needs a quote-generic sell
  (`keep`, `min_quote_out`, 26 accounts, CPI `sell_v2`) and a quote-generic LaunchLab sell — i.e. the target's
  `0x1f` and `0x0c` exactly. The good news is that the sell payload is unchanged: `{keep u64, min_out u64}` is
  the same 17 bytes our `0x02 Sell` already specifies, and the `keep ≥ balance → 170` guard we planned is
  literally what the target's router does. The buy side needs **no** router work at all: 96 of 100 buys are
  top-level direct program calls, because with no SOL leg there is nothing for a router to compute.
* **§6, landing.** Cheaper and simpler: no priority fee on sells, a flat 1.0–1.1 M lamport tip, one buy copy and
  three sell copies. Our planned Sender + Jito lanes are adequate; the target's private `node1` advantage matters
  much less here than on the SOL book, because nothing is contested.
* **§7, exits.** The target's exit is a slot-clocked ladder with `min_out = 0` and a median of 4 chunks — the
  same machine, re-pointed. Our `unit = R // 100` chunk arithmetic does not apply; the observed chunks are a
  constant absolute size per ladder. The `keep = 0` flush must be able to **retry without the close** when the
  coin has a Token-2022 transfer fee (§6.2).
* **New: an inventory manager.** Nothing in the current design owns a non-SOL balance. It needs the treasury
  pattern (a separate funding wallet, an aggregator quote, a slippage-tolerant retry — the target's own single
  attempt failed on slippage), a per-quote floor and ceiling, and a decision about whether to hedge or hold.
* **§4, streams.** Sub B currently subscribes to a mint's bonding-curve account. LaunchLab pools and CPMM pools
  are different account types with different layouts; two-thirds of the money here is behind them.

---

## 7. Recommendation

**Do not build the custom-pair lane now. Add the observability for it now, and revisit in a week.** The verdict
is unchanged from the previous revision, but two of the three arguments that carried it were wrong and are
withdrawn.

**Withdrawn: the throughput comparison.** "+1.42 SOL/hour against the SOL book's +10.5 SOL/hour — a rate that
cannot support a bankroll" is not an argument we are entitled to make. The +10.5 SOL/hour comparator required
3–6 concurrent positions, up to 56 SOL of open exposure and a 73.4–109.6 SOL working balance
(`recovered/session2/results/entries.json`, `cadence`); at **15 SOL, one position at a time** it is not
reproducible and therefore not a choice. And "cannot support a bankroll" is false at our size: the custom-pair
book needed **31.72 SOL-equivalent** of working inventory and returned **+38.03 SOL in 26.2 h = +120%, or ~1.1
bankroll-turns per day**; a 14.34 SOL-eq four-quote subset (WBTC/SPYx/NVDAx/TSLAx) captures 89.3% of the P&L at
**+1.29 SOL/hour ≈ 2.2 turns/day**, and 77 of 84 positions survive a strict one-at-a-time rule (§5.5).

**Withdrawn: the pump-curve break-even comparison.** "+3.48% against a 2.77% break-even" double-counted the
venue fee, which is already inside the realised number (§5.4). The correct — and stronger — version: the 43
pump-curve positions returned **+0.0348 SOL per SOL of notional net of a 2.54% venue cost (+0.0320 after gas)**
against Phase 2's **+0.10 per SOL** gate, with a bootstrap 95% CI on the mean of **[−0.03, +0.27] SOL/position,
P(mean ≤ 0) = 0.09**, a **median position return of −2.37%**, 13 of 43 winners, and **−0.75 SOL excluding its
three best positions.** The pump-curve half of this book fails the gate by a factor of three and cannot be
distinguished from zero.

**What actually carries the verdict**, now that those two are gone:

1. **Optionality, not rate.** 83% of the profit is on Raydium LaunchLab, a venue we do not decode at all, and
   2 more positions are on CPMM. The lane that maps onto our existing creation-snipe machinery — the pump curve
   — is the unprofitable third. Building "a custom-pair pump sniper" would be building the wrong half.
2. **A business decision we have not taken.** The working inventory has to be *held as tokenised equities*:
   31.72 SOL-eq (14.34 for the four-quote subset) of unhedged SPYx/NVDAx/WBTC/TSLAx, priced by a number we
   cannot source on chain (§5.5 caveats, §8). That is an equity-exposure decision, not an execution decision,
   and it is the same decision whether the lane earns 1.3 or 13 SOL an hour.
3. **Sample.** 84 positions in one 26-hour window, one operator, on a feature that is two days old. The top 3
   of 84 positions are a third of the P&L.

The case for the observability is that it is cheap and it is the thing that decays if we skip it: the decoder
changes in §6.3 are a day of work, they are needed anyway because a SOL-field decoder now silently records zeros
for a growing share of pump volume, and because `CreateEvent` in our IDL copy is 8 bytes short for **every**
launch, SOL-quoted or not.

**What would change the recommendation:**

1. **Rate, measured per unit of capital.** If a second 24-hour census holds the book at ≥ **1 bankroll-turn per
   day on ≤ 15 SOL-equivalent of working inventory** — the metric our constraints actually bind on — the lane is
   worth building. (This window cleared it: 1.10 turns/day on 31.72 SOL-eq, 2.2 on the 14.34 SOL-eq subset.) The
   old test, "hourly P&L within 2× of the SOL lane's", is withdrawn: it compares against a book that needs
   73–110 SOL and 3–6 concurrent positions.
2. **Competition.** The 204k-lamport priority fee per landed trade is a measurement of an empty room. If it
   stays under ~1M lamports for a week while volume grows, the edge is durable and worth taking early; if it
   converges on the SOL book's ~10M, the window has closed and we should not enter at all.
3. **Where the money is.** If the LaunchLab result (+18.69% over 39 positions) holds in a second window, the
   right project is a **LaunchLab cut-in lane**, quote-agnostic, not a custom-pair pump sniper — and that is a
   different build with a different signal.
4. **Inventory.** If we decide we will not hold tokenised stocks, the lane is off regardless of the returns,
   because there is no SOL-in path: the program rejects it (§1).

Interim: implement §6.3 items 1, 2 and 5 in the scorer this week; add a `quote_mint` column and a
`venue ∈ {pump, launchlab, cpmm}` column to the study rows; run the census again at +7 days; leave the sniper
roadmap unchanged.

---

## 8. Open questions and what to watch

**Not established.**

* The client-side rule that sets the chunk size. It is constant inside a ladder (5,658,432,657,603 /
  7,236,455,869,475 / 8,403,844,266,420 across three ladders) and is not a fixed fraction of the entry; the
  router does not compute it.
* The last 3 bytes of the buy's 7-byte ComputeBudget tail. Observed: byte 4 ∈ {0x01, 0x10}, byte 5 a small
  counter 0x00–0x16, byte 6 ∈ {0x07, 0x09, 0x0f}. The leading `u32` is the trigger id (shared with the sell's
  5-byte tail); the lane byte on sells takes values 0–3.
* Router opcode `0x0b`'s semantics beyond the payload shape (`0b | deadline_slot u64 | quote_in u64 |
  min_tokens_out u64 | 0x00 | max_lamports_of_trigger_wallet u64`, 19 accounts). 61 attempts, 0 successes,
  always the same panic.
* Whether the quote-denominated cashback is claimable, and how. `claim_cashback` (`253a237ebe35e4c5`) and
  `claim_cashback_v2` (`7af3cc415e741d37`) exist in the pump IDL, and the wallet's own
  `UserVolumeAccumulator` shows `cashback_earned = 1,073,681,026,247` against
  `total_cashback_claimed = 1,056,981,102,983` lamports (1,073.68 vs 1,056.98 SOL — it does claim on the SOL
  lane) plus `stable_cashback_earned = 7,179,491,638` and `total_stable_cashback_claimed = 2,584,161,355` in
  units we have not identified. No claim transaction was observed in the window, and the quote cashback ATAs
  still hold their balances (SPYx 0.01000578, NVDAx 0.03800037, USDC 12.827969, HOODx 0.00943363,
  WBTC 0.00008279). The 191.8 bps figure in §5.1 assumes the claim works; the 253.2 bps figure assumes it does
  not.
* The quote/SOL price path over the window. The wallet never traded quote against SOL, so the SOL translation
  is a unit conversion at 2026-09-09 execution prices, not a marked P&L.
* Whether `sharing_config` (account 18) ever carries a live fee split for these coins. Its derivation is now
  established — `PDA(["sharing-config", base_mint], pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ)`, canonical
  bump, reproduced on 168 of 168 instructions over 43 coins — and so is its state: **32 of the 43 pump-curve
  coins have no such account at all (`getAccountInfo` → `null`) and 11 have a pfee-owned 1,024-byte account**.
  What the 1,024 bytes mean is still not established; `shareholders` is empty in both decoded `TradeEvent`s.
* Byte-level diff of the routers' 2026-08-12 and 2026-09-09 builds. BPFLoaderUpgradeable keeps no history and no
  hash of the old build exists on disk; the change is proven only by the +193-instruction listing delta and the
  moved entrypoint/handler offsets.
* The identity of the minor tip destinations (`96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5`,
  `Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY`, `ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt`,
  `DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh`).

**Watch list.**

1. Positions per hour and P&L per hour on a second 24-hour census — the recommendation turns on these two.
2. Priority fee per landed custom-pair trade. It is the competition gauge; 204k lamports today.
3. Whether the pump-curve half stays unprofitable while LaunchLab carries the book.
4. Whether the operator fixes `0x0b`. A working guarded LaunchLab buy would mean it is scaling the profitable
   half, and is the strongest single leading indicator that this lane is being taken seriously.
5. Whether the wallet ever sends a quote asset **out** — the first outbound quote transfer or the first
   quote→SOL swap changes the whole inventory picture.
6. The `QuoteControl` allowlist. 93 mints today; a growth in the traded set beyond the current 7 means the
   operator has solved the inventory problem at scale.
7. `claim_cashback_v2` on a quote mint. It is worth 60 bps of round-trip cost on every pump-curve trade.
