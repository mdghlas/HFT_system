# pump.fun "Custom Pairs" — what changed, and what it means for us

Compiled 2026-09-10. Baseline diffed against `docs/verified/target_system.json`,
`math_engine_blueprint.json` and `docs/idls/` as they stood on **2026-09-06**.

Machine-readable companion: [`custom_pairs.json`](custom_pairs.json).
Supporting recon: [`onchain.md`](onchain.md) (byte-level), [`sources.md`](sources.md)
(public record), [`quote_mints_onchain.json`](quote_mints_onchain.json) (the 93 assets),
[`quote_control_entries_raw.txt`](quote_control_entries_raw.txt) (raw allowlist bytes).

**Evidence rule used throughout:** every byte, offset or discriminator claim below names the
mainnet signature or account address it was decoded from. Anything that could not be pinned
to bytes is in §2.4 "Unverified", not in the body.

> **Revision 2 — 2026-09-11.** An independent verification pass found six material errors in
> revision 1. Every corrected claim below was re-derived from mainnet in this pass, with its own
> signature or account address. The corrections, in order of consequence:
> **(1)** `create_v2` did **not** gain four accounts — the 19-account form predates Custom Pairs
> by three months and only `[19] quote_control` is new (§2.3).
> **(2)** Graduation is **not** unmodelled — 99 custom-pair curves have completed, 59 verified
> migrations exist, and the stock-quoted `Pool` is decoded at 301 bytes (new §2.5).
> **(3)** The launch census was an 8× undercount: **6,484** creates, not 759; **92 of 93** assets,
> not 66 (§6).
> **(4)** The skip protects the study rows, not the wallets/creators books the sniper reads —
> new **CS8** (§5).
> **(5)** The stated fail-open trigger was the wrong one (§5).
> **(6)** `J7pour…` is a first-party wrapper, not a SOL→quote router; `proVF4…` and `term9…` had
> no signature and are demoted to §2.4 (§4). Plus three minors: 20 allowlist batches from
> 19:40:16Z (not 22 from 20:19:24Z), 14 distinct quote mints in the census (not 15), "16 slots
> (5 seconds)" before the deploy (not 16 seconds), and a signature for the `CompleteEvent` body.

---

## 1. What changed, in plain words

On **2026-09-09** pump.fun shipped **Custom Pairs**: a creator can now launch a pump.fun coin
whose bonding curve is priced in something other than SOL or USDC — tokenized US equities and
ETFs, wrapped BTC/ETH and other majors, and metals. Reportedly **93 asset pairs**, with the
same protocol fee structure as a normal launch
([The Defiant, 2026-09-09](https://thedefiant.io/news/defi/pump-fun-lets-creators-launch-coins-priced-in-tokenized-stocks);
[@Pumpfun announcement](https://x.com/Pumpfun/status/2097785975434846285) — reported, x.com
returned HTTP 402 to our fetch). The equity supply is Backed Finance ("xStock") and Backpack
Securities via the Sunrise partnership
([CryptoBriefing, 2026-09-09](https://cryptobriefing.com/sunrise-tokenized-stocks-solana-backpack/)).

The on-chain record matches the announcement to the minute. All three pump programs were
redeployed inside 55 seconds:

| program | ProgramData | slot | UTC |
|---|---|---|---|
| fee `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | `75Uu23mqWBb8LM8vDppqC1mQAnCcBuLXhVaDezVMQLRw` | 445690911 | 2026-09-09T19:30:12Z |
| bonding curve `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `B5MvUwXdiW1NMM6QFFD3ssPKBujD4zMohncbM73Z2BQu` | 445691021 | 2026-09-09T19:30:47Z |
| AMM `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` | `6naEzKeUuFh1Jeeu51NXQgr5qkXgXtc9WKNct4xynVJc` | 445691085 | 2026-09-09T19:31:07Z |

…followed 58 seconds later by the activation transaction
`3ULbKDUPuEVADdBEnmmY8owHD1SzjrsDnULe2Qk6nmfLmeDBq8gYrCw9n68TTpRRdTkGBpoFGAoYTPQzsCfJgqH3`
(slot 445691266, 2026-09-09T19:32:05Z), and by **20 `AddQuoteControlMint` transactions**
(93 mints, in batches of 1, 2, 4 and 7) between **2026-09-09T19:40:16Z** and **20:34:08Z**,
which wrote 93 quote assets into a brand-new account. *(Corrected in revision 2: the earlier "22
batches from 20:19:24Z" counted the admin's signatures, not its batches. The admin
`HJD3cco5sWLatZ67RgqUk9r1CXsoNgKxgASr69mTUMLz` has exactly 22 signatures, all successful; 20
carry `020e3d8aaa8e0e5f` and sum to 93 mints, and the other 2 are the Squads `MultisigCreateV2`
and its setup at 14:22:56Z and 14:32:04Z. First batch
`5MmYwGc5KG2u67EQrMZfmbfDjtbUfa23Hrgai9AEpMc8Z4qPAmZrUSmywuRx8VugTXuZpF38dp68dYgTR8n2KMit`
19:40:16Z, last
`4uXxjGWxiwxH29VhA812mNp46jJxJMaBXS5XhZ7SekpdG3FvNBzBKaRvZzXbMchhi3NYKx673pNchjwP9RnecQNh`
20:34:08Z.)*

**Mechanically it is small.** A Custom Pair is nothing but a pump.fun bonding curve whose
existing `BondingCurve.quote_mint` field (offset 83, shipped for USDC in May 2026) holds a
non-default, allowlisted SPL or Token-2022 mint. The curve holds that asset in an ATA instead
of native lamports; reserves, price, market cap and both fee legs are denominated in it. pump
widened an allowlist from 1 asset to 93 and moved that allowlist out of `Global` into a new
PDA. No new curve type, no new trade instruction, no new event discriminator.

**Why:** it is a distribution play against the tokenized-stock memecoin race — every equity,
metal or major becomes a launchpad denomination, and pump collects the same 95 bps protocol
fee in that asset (see §2.3, `FeeConfig` exotic tier `(0, 95, 30)`).

---

## 2. The on-chain diff

pump published **no IDL and no developer note** for this. The on-chain Anchor IDL accounts
(`AYgC53tU5BbP2NAnv5nConJxAdpQZctvmZK88pu69xRs`,
`5fLnXNNoZcZt9Qku6HARM3un3Ttm2cGsR7gN9Zp1R7h3`,
`6hgWp61YgGzJ9QmvxyFtLnGfA8MYgx93Hby6fdq8gG31`) were last written **2026-05-14** and are
*older* than our own `docs/idls/` copies. Everything below was recovered from transaction
bytes.

### 2.1 New instructions

| program | name (from program log) | discriminator | ix data | args | evidence |
|---|---|---|---|---|---|
| bonding curve | `InitializeQuoteControl` | `ef49f5add1b15442` | 8 B | none | `3ULbKD…qH3` inner[3][0] |
| bonding curve | `SetQuoteControlAdmin` | `3e4fa1d3a5aad6d2` | 40 B | `admin: pubkey` = `HJD3cco5sWLatZ67RgqUk9r1CXsoNgKxgASr69mTUMLz` | `3ULbKD…qH3` inner[3][2] |
| bonding curve | `AddQuoteControlMint` | `020e3d8aaa8e0e5f` | 48 B | `quote_mint: pubkey`, `initial_virtual_quote_reserves: u64` | `4uXxjGWxiwxH29VhA812mNp46jJxJMaBXS5XhZ7SekpdG3FvNBzBKaRvZzXbMchhi3NYKx673pNchjwP9RnecQNh` |
| bonding curve | `UpdateCreatorFeeConfig` | `3dafa0f9424288af` | 17 B | `bool`, `u64` (observed `true, 100`) | `3ULbKD…qH3` inner[3][8], raw `3dafa0f9424288af016400000000000000` |
| AMM | `UpdateCreatorFeeConfig` | `3dafa0f9424288af` | 17 B | same | `3ULbKD…qH3` inner[3][10] |
| fee | `SetExoticFlatFees` | `1eea958afce62749` | 32 B | `lp_fee_bps, protocol_fee_bps, creator_fee_bps: u64` | `3ULbKD…qH3` inner[3][4] = `(0,95,30)`, inner[3][6] = `(20,5,5)` |
| fee | `GetFeesWithQuoteMint` | `9aed8a5ca202a2bb` | 57 B | `is_pump_pool: bool`, `market_cap_quote: u128`, `quote_mint: pubkey` | `4j5CVtQ6SR8mQBFhgAhEhSXg8pw1RFKFtLmMi5izNnjKR86odsjDZeQB5TGWDG2AMtLqb1xJxhuZAS7x7wVmCLgN` inner[7][10] |

`GetFeesWithQuoteMint` is what a custom-pair trade calls instead of the old `get_fees`
(`e7257e55cf5b3f34`, 34 B). Note the `UpdateCreatorFeeConfig` pair shipped in the same
transaction but has **no proven connection to Custom Pairs** — see §2.4.

### 2.2 New events

| event | discriminator | body | fields | evidence |
|---|---|---|---|---|
| `SetQuoteControlAdminEvent` | `4af88d45ca511ef7` | 136 B | quote_control, authority, old_admin (zero), new_admin, timestamp | `3ULbKD…qH3` inner[3][3] |
| `AddQuoteControlMintEvent` | `a4af574a582d213e` | 112 B | quote_control, admin, quote_mint, initial_virtual_quote_reserves, timestamp | `4uXxjGWxiwxH…` |
| `UpdateCreatorFeeConfigEvent` | `98c67c7c6af67fbf` | 49 B | timestamp, authority, bool, u64 | `3ULbKD…qH3` inner[3][9] and [3][11] |
| `SetExoticFlatFeesEvent` | `c38a6c0f084d4409` | 96 B | timestamp, authority, fee_config, lp/protocol/creator bps | `3ULbKD…qH3` inner[3][5] and [3][7] |

All still wrapped in the unchanged self-CPI discriminator `e445a52e51cb9a1d`.

### 2.3 Changed accounts and structures

**`QuoteControl` — the one genuinely new account type.** Discriminator `38f423eec1d5a2c9`,
address `6z6GDdfb2AjR9ZhJmAUQ5cipJCVxQvLJhB2H8mCwTFBP`, PDA
`find_program_address([b"quote-control"], 6EF8…F6P)` bump 253 (derived and matched), owner
`6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`, **3828 bytes** (2108 at init, grown by
`AddQuoteControlMint`). Re-fetched and re-decoded independently on 2026-09-10 for this
document:

```
  0..8    discriminator          38f423eec1d5a2c9
  8..40   admin                  HJD3cco5sWLatZ67RgqUk9r1CXsoNgKxgASr69mTUMLz  (Squads multisig)
 40..104  64 bytes, all zero     purpose NOT ESTABLISHED
104..108  u32 vec length         93
108..3828 93 x 40 B entries      { quote_mint: pubkey(32), initial_virtual_quote_reserves: u64(8) }
```

`108 + 40 × 93 = 3828` exactly. **The press "93 asset pairs" is literally this u32.**
Composition of the 93 (symbols resolved via Helius DAS `getAssetBatch`, 2026-09-10):
**35 xStocks** (Backed Finance, Token-2022, 8 dp, `Xs…` vanity prefix), **35 "– Backpack
Securities"** equities (Sunrise, Token-2022, 6 dp, ticker vanity prefix), **23 crypto/other**
(WBTC, WETH, HYPE, ZEC, NEAR, wXRP, XMR, TAO, DOGE, ARB, MORPHO, PONS, PUMP, SILV, LIT, …;
mixed SPL and Token-2022, 6–12 dp). Each `initial_virtual_quote_reserves` is sized so its USD
value is roughly constant (~$4.3k, matching `Global.initial_virtual_quote_reserves = 4292000000`
= 4292 USDC): RBLX → 95,760,822 (6 dp); UPS → 42,714,967; BABA → 38,096,928;
GOOGLx → 1,265,463,499 (8 dp); PUMP → 998,139,534,884.

**Total quote assets = 95**: the 93 above, plus SOL (`quote_mint = Pubkey::default()` =
`11111111111111111111111111111111`) and USDC. USDC and wSOL are **not** in the 93 — verified
by lookup against the decoded list.

**`Global`** `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` (disc `a7e8e8b1c86c727f`) grew
**1045 → 1054 bytes**. Our field list still parses byte-for-byte to 1045, then 9 new bytes:
`bool` at **1045** (`01`) and `u64` at **1046** (`100`) — raw tail `016400000000000000`,
written by `UpdateCreatorFeeConfig(true, 100)`. Field names **not established**.
Critically: **`whitelisted_quote_mints` at offset 1013 is still a `[pubkey; 1]` holding only
USDC** `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`. The 93 assets did not go into `Global`.
(Re-verified independently on 2026-09-10.)

**AMM `GlobalConfig`** `ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw` (disc `95089ccaa0fcb0d9`)
grew **940 → 949 bytes** with the identical 9-byte tail: `bool` at 940 (`01`), `u64` at 941 (`100`).

**`FeeConfig`** (disc `8f3492bbdb7b4c9b`) gained one 24-byte `Fees { lp_fee_bps, protocol_fee_bps,
creator_fee_bps }` after `stable_fee_tiers` — the **exotic** (non-SOL, non-USDC quote) flat tier:

* bonding curve `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt`, offset **153** → `(0, 95, 30)`
  — re-verified independently 2026-09-10
* AMM `5PHirr8joyTMp9JMm6nW7hNDVyEYdkzDqazxPD7RaTjx`, offset **2073** → `(20, 5, 5)`

Both equal the `SetExoticFlatFees` arguments. **95 bps protocol / 30 bps creator is exactly a
normal SOL launch** — "same protocol fee structure" is literally true. The difference is that
the fee is paid **in the quote asset**.

**`create_v2`** — discriminator **unchanged** `d6904cec5f8b31b4`, **args unchanged**
(`name, symbol, uri, creator: pubkey, is_mayhem_mode: bool, is_cashback_enabled: OptionBool`).
The account list grew from **16 | 19** to **20** — **exactly one new account**, `[19]
quote_control`. **Correction (revision 2):** the earlier reading of this section ("grew from 16
to 20, four accounts appended") was wrong. The 19-account form — `[16] quote_mint`,
`[17] associated_quote_bonding_curve`, `[18] quote_token_program` — shipped with the USDC pair
in May 2026 and predates Custom Pairs by three months. Re-derived from mainnet for this
revision:

| form | accounts | evidence | slot | UTC |
|---|---|---|---|---|
| SOL | 16 | `NrNcPpLbfGaaVMvbFYLj55DzQyJgBUm4wcXoZQACxshwszgtMoMJm28u62KSRdaBsk5rGVgvSBXyxQjKFcFhf1h` | 445691005 | 2026-09-09T19:30:42Z |
| USDC, **pre-upgrade** | 19 | `5ZYYarxPm5ZxXtHZEK1jSLx1qFCGcT7KRWcBSrMAjCHcwzyj3bkwGccYXAdk9b5kCmkwD6HJDTbWYiC59gu61R1J` | 425413816 | **2026-06-09T21:58:17Z** |
| USDC, **pre-upgrade** | 19 | `4YkurS72J3355HkPZk3hWp71hjfd2PvrpWrmAUkxkxEAmsqhnw6taRqxfoGVw2qNxfmGVnjqVYKQ4N1j4rBsiwXV` | 441083800 | **2026-08-23T04:58:50Z** |
| custom pair | 20 | `37cfGCj3P4SwSq7PTtP27QM4P3Vd38fgkYJStUuUcQ2yLz6HqhZ8Dx1addk76NVAngeqF1qjZ1Fj6iSkfQkuzr72` | 445944320 | 2026-09-10 |

The 2026-06-09 transaction carries `[16] EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` (USDC),
`[17] 8fJEhus34usxJDoGXEMyEisp8RRjoZLKxcopTFE8MZtY`, `[18] TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`
and its `CreateEvent` body parses to 344/344 with **0 leftover** — 92 days before the bonding-curve
deploy at slot 445691021 (2026-09-09T19:30:47Z, read from the `B5MvUwXdiW1NMM6QFFD3ssPKBujD4zMohncbM73Z2BQu`
ProgramData header, `last_deployed_slot` at offset 4). The 16-account SOL control at slot
445691005 sits **16 slots — but only 5 seconds — before** the deploy slot 445691021
(`getBlockTime` 445691005 = 2026-09-09T19:30:42Z, 445691021 = 19:30:47Z; revision 1 said
"16 s", which was the slot count in seconds' clothing). The bracket argument is unaffected:
the control is genuinely on the pre-upgrade side, and its `CreateEvent` parses 358/358 with
0 leftover. **Practical consequence: a 19-account `create_v2` is not a Custom Pairs artefact —
it is a USDC launch. Only 20 accounts is one.**
**The quote asset is still chosen purely by accounts — nothing quote-related is in the
instruction data.**

**`CreateEvent`** — discriminator unchanged `1b72a94ddeeb6376`, but **8 bytes longer**. The
pre-upgrade body above parses to exactly 358/358 with our field list; every post-upgrade body
leaves **8 trailing bytes** after `virtual_quote_reserves`, value `0000000000000000` in 25/25
samples (SOL, USDC and custom-pair creates alike — so the field is unconditional). Its
identity is **not established**; a `real_quote_reserves: u64` (zero at create) fits.
**Trap:** on a custom pair, `CreateEvent.virtual_sol_reserves` carries the *quote-denominated*
number, identical to `virtual_quote_reserves` (RBLX 95,760,822 — the `QuoteControl` entry
exactly; UPS 42,714,967; BABA 38,096,928).

**`TradeEvent`** — discriminator `bddb7fd34ee661ee`, **layout unchanged**. Three custom-pair
TradeEvents parsed to **exactly 0 leftover bytes** against our documented 32-field list
(399/399, 365/365, 399/399); across 1,874 TradeEvents decoded by hand, zero bytes left unread.
**Trap:** on a custom pair `sol_amount = 0`, `virtual_sol_reserves = 0`, `real_sol_reserves = 0`;
the real numbers live in `quote_amount`, `virtual_quote_reserves`, `real_quote_reserves`.
RBLX example: quote_amount 268,331 / vqr 96,029,161 / rqr 268,339; fee 2,550 (95 bps),
creator_fee 805 (30 bps), buyback 1,275; `ix_name = "buy_exact_quote_in"`.

**`CompleteEvent`** — discriminator `5f72619cd42e9808` unchanged; body is 136 bytes
(104 + a 32-byte `quote_mint` that was already in our 2026-09-05 IDL). *Evidence added
2026-09-10 (the first version of this document asserted the 136 bytes with no signature,
against its own evidence rule):* sig
`3nDtYgVpdqY3UyQh7dP3w8e37XdErssYstQFXiczVKMzBeQQ1CgNikKfTrf3n3mgQKJi5ECdDbCbhVz1okMd7Faf`,
slot 445973775, 2026-09-10T20:22:02Z — self-CPI `e445a52e51cb9a1d` + `5f72619cd42e9808`, body
**136 B, 0 leftover**, `{user FxxXboddiX8VsLhnEb9novYHosY6dqmJpzCkLFjxG7av, mint
8Fh63ZMCFHBYtFRXLuUej4MfffYUqBLwrJfPUzFtpump, bonding_curve
5tAZHCWSH7Ae7FXUTHc8hjiyCNFgqGzXbFXSdaZbrXsZ, timestamp 1789071722, quote_mint
11111111111111111111111111111111}`.

**`BondingCurve`** — **no change at all.** 151 bytes, discriminator `17b7f83760d8ac60`, every
documented offset holds on custom-pair curves. Independently re-verified for this document on
`RaddZTy1gsfzTqwD3C3FhqXEYWLAZ9kfZs82eSP9FbS` (the RBLX-quoted curve): 151 bytes, disc
`17b7f83760d8ac60`, `creator` at 49 = `ECde9EfMpSdK5uDfkFiCJcket9FWa3UaC51gs2pkCgtA`,
**`quote_mint` at 83 = `RBLXDGRD64AtRamHMFVcjqne3Ar7NLWtFtYNtsrf1cE`**, bytes 115..151 all
zero. Also checked on `3qbnHqQkNp97m4jLeK9zEhrkktZFUV5qEqS8BdHYFpeK` (UPS),
`E4FK8kBhgputbvG3nAf71KAmmsg4mhF7NKi4pwngBdoG` (BABA) and the SOL control
`11134iSgWxi8QLbVgrAe48yzbzcgBrd7ZDJjmSC67Wv`. **The fields at offsets 16 and 32 —
`virtual_sol_reserves` / `real_sol_reserves` in our older naming — are quote-denominated on a
custom pair.**

**Correction (revision 2) — 151 is not the only current size.** Fetching all **6,484**
custom-pair curves recovered by the `QuoteControl` walk below gives **3,904 at 151 bytes and
2,580 at 124 bytes** — every one owned by `6EF8…F6P` under `17b7f83760d8ac60`, and 124 bytes is
a *current* post-upgrade size, not an older generation: 2,514 of the 2,580 have already taken
quote inflow (`real_quote_reserves > 0`) and 16 of them have `complete = 1`. The documented
layout holds identically at both sizes — the 124-byte form ends 9 zero bytes after `quote_mint`
(83..115), the 151-byte form 36. Worked example at 124 bytes:
`DDwyhRZmzgr5q6u9pCYofmrpuMYQ1qLLggoTAtUua7iL`, disc `17b7f83760d8ac60`, `creator` at 49
`7YrVncayDZcvnYC43zL2vwsQoti1XbHz5bEcuTNRddP6`, **`quote_mint` at 83
`XsDoVfqeBukxuZHWhdvWHBhgEHjGNst4MLodqsJHzoB`**, `115..124` all zero; at 151 bytes:
`9Ky171Bex9tXsHfWMhFHzyT7mSvwNgs2ZxsQLdEdbA66`, `quote_mint` at 83
`A7bdiYdS5GjqGFtxf17ppRHtDKPkkRqbKtR27dxvQXaS`, `115..151` all zero. (This matters for anyone
sizing a `getProgramAccounts` filter on `dataSize`: filtering on 151 alone misses 40 % of live
custom-pair curves.) Older 150-byte accounts also still exist under the same discriminator.

### 2.4 Unverified — listed separately, do not build on these

* Identity of the new 8-byte `CreateEvent` tail (always zero so far).
* Names and semantics of the new `Global` (1045/1046) and AMM `GlobalConfig` (940/941)
  fields, **and whether they relate to Custom Pairs at all** — they merely shipped in the same
  transaction.
* Whether `GetFeesWithQuoteMint`'s middle 16 bytes are one `u128 market_cap_quote` or
  `(u64 market_cap, u64 trade_size = 0)`. Bytes 17..25 were zero in all 8 samples; `trade_size`
  being identically zero across very different trade sizes makes the `u128` reading far more
  likely, but it is **not formally excluded**.
* Purpose of the 64 zero bytes at `QuoteControl` 40..104.
* ~~AMM `Pool` layout for a stock-quoted pool — no custom-pair curve had completed.~~
  **RESOLVED 2026-09-10, see §2.5.** The claim was false when it was written: custom-pair curves
  had been graduating since 19:42Z on the day of the deploy.
* The 40-byte tail of the 301-byte AMM `Pool` (§2.5): the `u64` at offset **261** took the
  values 0 (55 pools), 10 (1) and 100 (3) across the 59 custom-pair pools decoded, and the
  32 bytes at **269..301** were zero in every one. Field names **not established**.
* Whether `add_quote_mint` `6f79153828185ed1` / `remove_quote_mint` `b141df2658d19e9b` still
  function — they exist but were **not** used for the 93 assets.
* Any change to `sell` / `sell_v2` argument layout on a custom-pair curve: two custom-pair
  sells were observed executing, but no sell `TradeEvent` tail was byte-diffed in this pass.
* The exact wording of the pump.fun announcement post (x.com HTTP 402; text from a search index).
* **`proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` and `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3`
  as custom-pair routers** — named in revision 1 with no signature, and absent from all 61
  non-SOL trade transactions in the census window (§4). **Not established.**
* Identity of the `u64` at AMM `Pool` offset 261 and the 32 bytes at 269..301 (§2.5).

### 2.5 Graduation — decoded (revision 2, 2026-09-11)

A custom-pair curve **does** complete and **does** migrate, and it did so from the first hour of
the feature. Of the **6,484** custom-pair curves recovered below, **99 have `complete = 1`** at
`BondingCurve` offset 48 (1.53 %). Walking their signature histories finds a `MigrateV2` for
**59** of them, every one producing a PumpSwap `Pool`.

* Earliest custom-pair graduation:
  `RmcYK2xSe1gNfTB8fLWhWXfmsbhqDj2oJDEXg34VC73zwrrZnRvkBDr6Mx6o6XWJGkdN8Riz2MNXFNBGsQWE7Xf`,
  **2026-09-09T19:42:24Z — 11 minutes 37 seconds after the bonding-curve deploy**, curve
  `6SoivfareVZN7KDzaoK8zBJECtR4xADJhvCyUgMGboj3`, pool `ZLe9BUo6kmxnZEgHa8rSyMQ7DoWouauJHnK1dgZzG7A`.
* Shape of the migration (`5NE3PwPFqTfnfU8jcUSD1fydWM1rApCMPZwiU1LgeHPj7GykFBGTtWPpNSXemHZG8yrVyWXsDnmuaPooHwM5pWFw`,
  slot 445954557, 2026-09-10T18:40:56Z, curve `7c1EcRn2G9CtGWjjE6xoDyK66HKR89nCFhGNCWKn3kT`,
  `complete` byte read as `0x01` by us): one top-level pump `MigrateV2` `bbcb121fceedfe29`
  (29 accounts) which CPIs AMM `CreatePool` `e992d18ecf6840bc` (18 accounts) and then AMM
  `InitBoost` `8ce9215e845ac28f` (14 accounts). All 59 sampled migrations had the same shape,
  `InitBoost` included.
* **The resulting `Pool` is 301 bytes**, disc `f19a6d0411b16dbc` — a size our §2.4 list
  (211/261/300) did not contain. Decoded from
  `Ggm23r4STqiKz9nSeFNCAA8ZBnJ7UAB7cZST1Qj5PUdJ` (owner `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`):

```
   0..8   discriminator             f19a6d0411b16dbc
   8      pool_bump                 254
   9      index u16                 0
  11      creator                   FQDeyxLrZfVubQx8bLHAVD4FsBtRzwUTBocGJNBzJCBJ
  43      base_mint                 9Z37Lmo5zDAFcPeLMGHXckeNqrzfVf276ZycUr62pump
  75      quote_mint                pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn   <- the stock/asset leg
 107      lp_mint                   BViSApTDuLXGzfsQrcTYiGf2CyWYM4tmpz8qzbLW9NfX
 139      pool_base_token_account   FCFP28Lu87mtNLvxDSgUK2Fu8ApSq7d5KnDZmu7Fd1Bk
 171      pool_quote_token_account  4A8dZY1pY5pxg2CUCKkQwDJN1oMkut5PL9tmjb1xnoAg
 203      lp_supply u64             24190141005910
 211      coin_creator              6Wbun18Ecc4WbFRnQTAR4oMXnegePaUzBFc2PBJzKroL
 243      is_mayhem_mode bool       0
 244      is_cashback_coin bool     0
 245      virtual_quote_reserves i128  585162921885   (non-zero: the pool is boosted)
 261      u64  NOT ESTABLISHED      100   (0 in 55 of 59, 10 in 1, 100 in 3)
 269..301 32 bytes NOT ESTABLISHED  all zero in all 59
```

  Our `docs/idls/pumpfunammprogram_idl` `Pool` type accounts for bytes 0..261 exactly; the last
  40 bytes are new and unnamed.
* **301 is not custom-pair-specific.** Sampling 194 pools actually traded in slots
  445963300–445963319 gives 192 at 301 bytes and 2 at 300, across SOL (126), USDC (15) and other
  quotes (51) alike. The stock-quoted pool is structurally an ordinary current PumpSwap pool
  whose `quote_mint` is not wSOL.

---

## 3. What still holds from our earlier decoding

Safe to keep building on, explicitly re-checked against post-upgrade mainnet:

* **All program ids.** `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`,
  `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`,
  `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ`,
  `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf`,
  `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` — unchanged.
* **Every trade discriminator in `docs/verified/target_system.json`.** `buy` `66063d1201daebea`,
  `sell` `33e685a4017f83ad`, `buy_exact_sol_in` `38fc74089edfcd5f`,
  `buy_exact_quote_in_v2` `c2ab1c46684d5b2f`, `buy_v2` `b817ee6167c5d33d`,
  `sell_v2` `5df6823ce7e940b2`, `create` `181ec828051c0777`, `create_v2` `d6904cec5f8b31b4`,
  AMM `buy` `66063d1201daebea`, `sell` `33e685a4017f83ad`,
  `buy_exact_quote_in` `c62e1552b4d9e870`. Argument layouts and account counts unchanged;
  `buy_v2` / `buy_exact_quote_in_v2` still take 27 accounts (28 with the optional
  `track_volume` byte).
* **The `BondingCurve` layout, in full**, including `quote_mint` at 83 — re-verified on a real
  stock-quoted curve (§2.3).
* **The self-CPI wrapper** `e445a52e51cb9a1d` and the event ids `TradeEvent`
  `bddb7fd34ee661ee`, `CreateEvent` `1b72a94ddeeb6376`, `CompleteEvent` `5f72619cd42e9808`.
* **The `TradeEvent` field list**, byte-for-byte, on custom pairs as well as SOL curves.

**Now wrong in the baseline:**

1. `docs/idls/pumpfunbondingcurve_idl` ends `CreateEvent` at `virtual_quote_reserves`. **It is
   8 bytes short since 2026-09-09.**
2. Any statement that the quote-asset allowlist lives in `Global.whitelisted_quote_mints` is
   now incomplete — that array still holds only USDC; the real allowlist is the `QuoteControl`
   PDA.
3. `Global` is 1054 bytes, not 1045; AMM `GlobalConfig` is 949, not 940; `FeeConfig` has one
   more `Fees` struct than our copy.
4. Any note that a non-SOL pump curve means USDC is obsolete: there are 95 possible quotes.

---

## 4. How a SOL buyer reaches a stock-quoted curve

Worked example: `4j5CVtQ6SR8mQBFhgAhEhSXg8pw1RFKFtLmMi5izNnjKR86odsjDZeQB5TGWDG2AMtLqb1xJxhuZAS7x7wVmCLgN`
(slot 445944518, payer `2JXegfEH3DkLQUuNbMn8U5uHHk4U9XQqtz6eQC5dvVbL`, buying the RBLX-quoted
coin `CWUMuhcri3mm76T6bhERLaxM4UBZmE9BaxrFR33ipump` on curve `RaddZTy1gsfzTqwD3C3FhqXEYWLAZ9kfZs82eSP9FbS`).

Top-level instructions:

1. `ComputeBudget` × 2
2. create wSOL ATA `62HpbjKbaAf9WvXq88fgyjQyfsfZ1TASePuo4XNhiDTY`
3. **System `transfer` 123,794,626 lamports (0.1238 SOL) into that wSOL ATA**
4. Token `SyncNative`
5. create RBLX ATA `CL8ZM9VwdSdxCrr35KFRhdotExieEv9sK4K95JEdSE8U`
6. create pump-coin ATA `CuQjteBW5WcGke34N72s5DCJaj6LiWnFmMDtZz8o39XS`
7. **Jupiter `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4`**, disc `bb64facc31c4af14`,
   `in_amount = 123,794,626`
8. Token `CloseAccount` on the wSOL ATA (unwrap the dust)

Inside the Jupiter instruction, **exactly two hops**:

* **hop 1 — Raydium CLMM** `CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK` (`2b04ed0b1ac91e62`),
  pool `J8u7HvA1g1p2CdhBFdsnTxDzGkekRpdw4GrL9MKU2D3U`: 123,670,832 lamports in → **271,686 RBLX
  units out**.
* **hop 2 — pump `buy_exact_quote_in_v2`** (`c2ab1c46684d5b2f`, `spendable_quote_in = 271,686`,
  `min_tokens_out = 1`), handed the RBLX hop 1 just produced.

Settlement inside the pump CPI, **every leg a Token-2022 `TransferChecked` in RBLX**:

| leg | RBLX units | destination |
|---|---|---|
| curve quote ATA | 268,331 | `DjAG3f7nf1GFUJX6hvsv5xke4X6Aa7PJJ9ETNmHGPSV7` |
| creator fee (30 bps) | 805 | `AoghwXhSYEVDsVBPbGhZNErTDpUbUZ6FJ3r3haUw9xXU` |
| protocol fee (95 bps) | 1,275 | `7TSxRVFemjxrCY5CmygZ8987XKjkh5EcDLWem6GzmTD1` |
| buyback | 1,275 | `86mbH7eab2VXCp1MX9LA1uXf3G8D9R3HDNn9pRNifgd` |
| **total** | **271,686** | = `spendable_quote_in` exactly |

Base tokens out: 2,998,236,056,631.

Amount reconciliation:

```
123,794,626 lamports  System transfer into wSOL ATA (= Jupiter in_amount)
  -   123,794         Jupiter platform fee, 10 bps -> GyY4VgEpJQhiKZRAJJmoM4hv5Q2xC4pvX68MGrGidxyG
  = 123,670,832       swapped on Raydium CLMM
  ->      271,686 RBLX units = spendable_quote_in
         268,331 curve + 805 creator + 1,275 protocol + 1,275 buyback
  ->  2,998,236,056,631 base tokens
```

**pump never sees SOL.** The SOL→quote conversion is done by an aggregator, outside the pump
program, in the same transaction.

**Corrected in revision 2 — the router list was wrong twice over.** The first version merged a
first-party wrapper into the aggregator list and named two routers with no signature at all.
Re-derived by taking every one of the **61 non-SOL trade transactions** in the census window
(slots 445963300–445963359) and reading its full program set:

| router | non-SOL txs (of 61) | verified buy (SOL in) | verified sell (quote out) |
|---|---|---|---|
| `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` | 25 | `3CH3QTAf1n82hBEh9t8MPHsrvfvJpUNtqbCpHcD2CnUiDWusNaNKJbRDWoA5ZeXnFw3YNeCfTrVccZm7RCvPn2xj` (slot 445963313, wSOL wrap + Raydium V4/Orca) | `4ZuqX429e1CYKV86oCQvM8rDdrZaZwRC6itGu1NVEhVLxwrqP7SguHqLAuk7kH5AGbrAke9LnM1pqiovaY2gwb7e` |
| Jupiter `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` | 7 | `3NNbVy9rCaCuKSbXfjdKgDX9bWVNJ7gSLZv16XHrt32Jo5rv91FTkSey8zYj5gSSFew45L3h2XsRcdyuCDx85rUT` (slot 445963305) and the worked example above | `AWQCUK8HwAq7yuJcGWBS4k77VZMZ7pxwcefnjBR4aMiaTXjmNsspjcThvLCjJs1883k4vs2ZmDdpKodEwcU7jtS` |
| DFlow `DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH` | 2 | `2sVdJfFiupVeSkPuu6Pd33fRYijREgErszRAZZiwXbzipRDv3guJzujGNJv2efFA9swEhGgaZXYAhEJFBBw2L2jN` | `2C7XGjjUnLMWXq6YCJ915qS91pctEzf58Wqksgo4Lq4KnQo89M5W9VPdTfb3Y8cGaduXS4iDDv8KF81eQW8KRtJA` |
| `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` | **0** | — | — |
| `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` | **0** | — | — |

14 of the 23 buys in that window wrapped SOL (`SyncNative`) in the same transaction; 27 of the
61 transactions touched no known router and no swap venue at all — a wallet that already holds
the quote asset trades the curve directly. Swap venues seen behind the routers: Raydium CLMM
(26), Raydium V4 (25), Meteora DLMM (18), Orca (12). **`proVF4…` and `term9…` remain unsourced
and are therefore moved to §2.4.**

**`J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd` is not an aggregator.** It is pump's own
first-party router: its `BuyPumpDelta` (`7a1c5e93b42df061`, 28 B) wraps `BuyExactQuoteInV2`,
and the transaction previously cited for it does **no SOL→quote conversion whatever**. Decoding
`2VYzLMuXG6B8ac9GKcd93yW81VyM6NzXYNYyMULw5RvMxBwQCqkW93zcn6thKTPcFJJ6Ps3ZCrWsPUNEorvptRBY`
(slot 445962743) end to end, the complete program set across every top-level and inner
instruction is `{11111111111111111111111111111111, ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL,
TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb, 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P,
pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ, J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd}` —
no AMM, no aggregator, no wSOL, no `SyncNative`. It is a `CreateV2` + `BuyPumpDelta` in one
transaction; the buyer spent 74,381,716 units of GLDx
(`Xsv9hRk1z5ystj9MhnA7Lq4vjSsLwzL2nxrwmwtD3re`) they already held, `sol_amount = 0`, TradeEvent
body 365 B with 0 leftover. The signature proves the wrapper; it proves nothing about a
SOL→quote hop.

**What it costs, versus a direct SOL buy:**

* **Hops:** one extra AMM swap on the way in, and one on the way out (sell path confirmed:
  `NgB35dF62MHwRc2wiwdVgXodEgXHoVe5kCtDE2YbEptLysD7RXMRbfQ7tJ3h91pfNBSXeiF36Ekoo7oR98fREWZ`,
  pump `SellV2` → Orca; `3wqgL4HuEx94GkyD7WiX5NQWSuU2wriHMc2A2MFd43XdALA4wPjnXftf3LcaQBRDjTYmQUrJLuPJx5XSFKRHWAfY`,
  DFlow → Raydium CLMM → `UnwrapSol`).
* **Fees:** pump's own fees are unchanged (95 bps protocol + 30 bps creator, charged in the
  quote asset). On top: the aggregator's platform fee — **10 bps** measured here, 123,794
  lamports — plus the CLMM pool fee, which is folded into the 123,670,832 → 271,686 quote and
  was not separated. Round-trip that is at least two aggregator fees and two pool spreads
  that a SOL-quoted curve does not pay at all.
* **Latency and landing:** three ATA creations, a `SyncNative` and a `CloseAccount` before and
  after the pump CPI, plus a whole aggregator instruction with its own account set — materially
  more accounts and CU than a direct pump buy, and a second independent failure mode (the
  aggregator route can go stale or the quote hop can slip). First-block entry on a custom pair
  is strictly harder than on a SOL curve.

---

## 5. What it means for the scorer

The live scorer was not touched by this work.

### Is our skip correct?

**Yes for the study rows. No for the books.** `engine.rs:824` skips a non-SOL `TradeEvent`
before any state is written; `engine.rs:763` marks a non-SOL create's mint `skip = true`.
Against the tail pump actually emits today the parser reads `quote_mint` at the right offset on
every real custom-pair event decoded by hand.

**But `MintState::skip` does not gate the sniper's inputs.** Re-checked against the crate on
2026-09-10 (read-only): `facts.skip` (`engine.rs:1067`) travels onto `RecorderRow.facts` and is
consumed **only** by `RecorderRow::admissible()` (`recorder.rs:289-293`), which filters the
JSONL study rows in `out/rows/`. `Engine::evaluate` calls `record_wallet` / `record_creator`
(`engine.rs:1103-1104`) **unconditionally** — no `facts.skip` test, no `o.detail.broken` test —
and those two build the `wallets` / `creators` books behind `registry.csv`,
`creators_latest.json` and `follow_list.json`. Two consequences:

* **(a) A live leak today.** `m.skip` is set *retroactively* at `engine.rs:820` when a mayhem
  trade lands on a mint that already has a trigger scheduled. That trigger still reaches
  `record_wallet`/`record_creator`; only its row is dropped. This is not hypothetical: the live
  `out/state.json` at 2026-09-10T23:49Z reports `skipped_mayhem` 2,207,646 against `trades`
  4,482,264.
* **(b) The books are the larger population.** Same state file: `evaluated_wallet` 456,801 +
  `evaluated_dev` 27,197 = **483,998 book entries against 125,034 `recorder_rows`** — the books
  are ~3.9× the population this document's clean-parse evidence was gathered on. Everything
  §5 says about "clean today" was measured on the rows, not on the books.
* **(c) The remediation this document first published did not close the hole.** CS1/CS4/CS5 all
  said "mark the mint `skip`". Marking `skip` neither retracts a pending trigger nor gates
  `record_wallet`/`record_creator`, so under the fail-open scenario below the poisoned outcome
  would still reach the books. **CS8 below is the fix that actually closes it.**

### Is anything contaminated?

**Study rows: clean today. Books: not protected, and already leaking. Both: fragile by
construction.** *(Revision 1 said only "clean today, fragile by construction" — it had measured
the study rows and called them the system.)*

* Every custom-pair `TradeEvent` decoded by hand left **0 bytes unread** (1,874 events in
  revision 1; all 1,277 in the re-run 60-slot census, and 6,483 of 6,484 `CreateEvent`s in the
  paginated walk leave exactly the documented 8).
* `decode_complete` reads 104 of the 136-byte `CompleteEvent` body — no misread, but it cannot
  tell a custom-pair graduation from a SOL one.
* `decode_create` leaves **8 trailing bytes unread on every create since 2026-09-09** — the new
  field lands *after* `quote_mint`, so it is harmless, but **pump appended a field to a struct
  we parse and nothing in our system noticed.** That is the finding that matters.

The fragility: `decode_trade_tail` (`decode.rs:859`) and `decode_create` (`decode.rs:892`) are
**fail-open**. Any field that stops fitting leaves `quote_mint = None`, and `is_sol_quote()`
(`decode.rs:172` / `decode.rs:210`) returns **true** for `None`.

**Corrected in revision 2 — the trigger is not the one this document first named.** The first
version said "one field appended *before* `quote_mint` silently reclassifies every custom-pair
curve as SOL". That is not what happens. Simulating an 8-byte insertion at each tail boundary
of two **real** post-upgrade bodies — custom-pair TradeEvent
`4ZuqX429e1CYKV86oCQvM8rDdrZaZwRC6itGu1NVEhVLxwrqP7SguHqLAuk7kH5AGbrAke9LnM1pqiovaY2gwb7e`
(351 B), SOL TradeEvent
`5YjFX2bLPYhMhnNFnqvVpinHhLKmRw6o61dsSmpVK3JGHu3M25h5vbeS85CtxrxFxyjnUNWZPMRH4PT6YLxjyJae`
(350 B), custom-pair CreateEvent
`3VVuAEy4ak3WpEy1q5ja42gpt1qcZq7ccbTzBTRhavirx54VnUJy6QUDgJG7FXdZj4vAkwDf5V9sVAE5qhTbME45`
(361 B) — through the exact reader logic of `decode_trade_tail` / `decode_create`:

| insertion point | custom-pair result | classified |
|---|---|---|
| immediately before `quote_mint` (TradeEvent) | reads 8 zero bytes + 24 bytes of the real mint → a **non-zero** garbage pubkey | **not SOL → still skipped (fails CLOSED)** |
| before the `shareholders` u32 | same, garbage non-zero pubkey | **not SOL → still skipped** |
| **after `ix_name`, before `mayhem_mode`** | the `shareholders` `u32` desynchronises, `take(n_sh*34)` fails, `decode_trade_tail` returns early | **`quote_mint = None` → SOL → ADMITTED** |
| before `is_mayhem_mode` or before `quote_mint` (CreateEvent) | garbage non-zero pubkey | **not SOL → mint still marked `skip`** |

So the real fail-open path is an insertion **early in the tail**, not a field appended before
`quote_mint`: anything that desynchronises the `shareholders` count makes the reader run out of
bytes and return `quote_mint = None`, which `is_sol_quote()` calls SOL. The same insertion also
misreads `mayhem_mode` as `false`, so **the mayhem skip fails open in the same stroke** — and
`skipped_mayhem` is half of all decided events. On a SOL curve the surrounding bytes are zeros,
so all three insertions still classify SOL correctly; the damage is one-sided.

Once admitted, the engine reads `virtual_sol_reserves` — 0 in a custom-pair `TradeEvent`, the
*quote-denominated* number in its `CreateEvent` — as lamports. An RBLX curve would present as a
0.0957-SOL launch, and (per (a)–(c) above) that outcome would enter the wallets/creators books
whether or not the mint is marked `skip`.

### Measured impact

| checkpoint | trades | skipped_quote | skipped_mayhem |
|---|---|---|---|
| 2026-09-08T05:15:19Z (`state.json.v1.bak`) | 3,637 | 6 | 728 |
| 2026-09-08T17:34:46Z (`state.json.v4.bak`) | 459,203 | 588 | 162,614 |
| 2026-09-10T01:31:13Z (`state.json.v7.bak`) | 3,312,443 | 201,911 | 1,454,802 |
| 2026-09-10T19:36:21Z (live `state.json`) | 4,375,372 | 317,313 | 2,137,207 |

Share of quote-decided trades: **~0.13 % before the feature** (pre-existing USDC coins) →
**~9.8 %** over 2026-09-10T01:31Z→19:36Z, and **25.97 %** in the 18:57Z→19:12Z report window.
Independently, an on-chain block census (slots 445963300–445963359, 1,277 pump TradeEvents)
found **61 non-SOL = 4.78 %**, of which 48 hit the `skipped_quote` path and 13 were mayhem;
**14** distinct quote mints appeared, led by GLDx (18), USDC (13), ZEC (7), SPCX (6), then
SPYx (4), AAPLx (4), DOGE (2) and 7 mints with one each — 18+13+7+6+4+4+2+7 = 61 exactly.
*(Corrected in revision 2: the first version said 15, an off-by-one; the same 60 slots re-run
byte-for-byte give 1,277 TradeEvents, 61 non-SOL, 13 mayhem, and* **0 leftover bytes on all
1,277**.)

*(The live `out/state.json` read at 2026-09-10T23:49Z for revision 2 adds a fifth point:
trades 4,482,264 / skipped_quote 330,088 / skipped_mayhem 2,207,646, with
`evaluated_wallet` 456,801 + `evaluated_dev` 27,197 = 483,998 book entries against 125,034
`recorder_rows`.)*

**These two numbers disagree and both are believed.** `engine.rs` tests mayhem (`:818`) and
quote (`:824`) *before* `skipped_completed` (`:837`) and `stats.trades += 1` (`:840`), so
mayhem and completed-curve trades are removed from the `trades` denominator while a non-SOL
trade is counted whatever the curve's state. The counter ratio therefore *must* exceed the
on-chain share; the census is also a 24-second window. Read the on-chain 4.8 % as "share of
pump trade flow that is custom-pair" and the ~10 % as "share of the trades our engine would
otherwise have decided on".

`decode_failures` rose 3.3/h (09-08) → 6.0/h (09-09, monotone, **no step at the 19:30Z
upgrade**) → 15/h (09-10). That is under 0.03 % of ~1 M trades/day and it is **not** custom-pair
events. The cause is **not established**; the leading candidate is a foreign Anchor program
reusing the `TradeEvent` discriminator inside a pump-mentioning transaction.

### What breaks if we do nothing

Nothing today. What breaks is the *next* silent tail change: pump has now demonstrated it will
append fields to `CreateEvent` with no IDL, no docs and no developer note. If the next field
lands before `quote_mint` rather than after it, the scorer will start scoring stock-quoted
curves as SOL curves with reserve numbers off by orders of magnitude — and, exactly as this
time, nothing will alarm.

### Code sites to change, with recommended defaults

| id | file:lines | problem | change | recommended default |
|---|---|---|---|---|
| **CS1** | `decode.rs:172-178`, `decode.rs:210-216` (`is_sol_quote`) | `None => true`: an unparsed tail is classified as SOL | return `{ Sol, Quote(Pubkey), Unknown }`, or keep the bool and add `quote_known()`; treat `Unknown` as not-SOL for admission | **fail CLOSED** — skip the trade and mark the mint `skip` when the quote is unknown |
| **CS2** | `decode.rs:859-890` (`decode_trade_tail`) | best-effort tail with no record of where it stopped and no leftover check | record the reader offset at each early return (`TradeTail::stopped_at`), expose `bytes_unread`, bump a metric when non-zero | metric on; admission unchanged for a clean parse |
| **CS3** | `decode.rs:892-923` (`decode_create`) | leaves 8 bytes unread on every create since 2026-09-09 and says nothing | read the trailing `u64` into `CreateEvent::unknown_tail_u64` (candidate `real_quote_reserves`); `bytes_unread` metric as CS2 | parse and ignore the value; **alert only if non-zero** |
| **CS4** | `engine.rs:824-826` (`on_trade` non-SOL skip) | correct but silent: one counter for 93 assets, and the mint is not marked `skip` | keep the skip; also set `m.skip = true` for a known mint; break `skipped_quote` out per quote mint (`HashMap<Pubkey, u64>`) | **skip stays ON**; add per-quote-mint attribution — **and note that marking `skip` alone does not protect the books; CS8 is required with it** |
| **CS5** | `engine.rs:763-765` (`on_create` skip) | the non-SOL reason is fused with mayhem, so downstream cannot tell them apart | split the skip reason into `Mayhem \| NonSolQuote \| Unknown` on `MintState` | **skip stays ON** — **again only effective together with CS8** |
| **CS6** | `decode.rs:925-932` (`decode_complete`) | reads 104 of the 136-byte body; cannot tell a custom-pair graduation | read the trailing 32-byte `quote_mint` (already in the 2026-09-05 IDL) onto `CompleteEvent` | parse it; use it to confirm the skip at graduation |
| **CS7** | `decode.rs:128-131`, `199-203` (quote handling / `WSOL`) | the SOL test is `q == ZERO \|\| q == WSOL`; USDC and all 93 assets collapse into one bucket | embed the 93-mint allowlist with decimals from `docs/custom_pairs/custom_pairs.json` so a quote asset can be named and later priced | data only, **no behaviour change yet** |
| **CS8** (new, blocker) | `engine.rs:1103-1104` (`Engine::evaluate` → `record_wallet` / `record_creator`) and `engine.rs:818-821` (retroactive `m.skip`) | `facts.skip` and `o.detail.broken` gate only `RecorderRow::admissible()` (`recorder.rs:289-293`), i.e. the study rows. The wallets/creators books — `registry.csv`, `creators_latest.json`, `follow_list.json`, the sniper's actual inputs — take every evaluated trigger, skip or no skip. 483,998 book entries vs 125,034 rows on the live state | (i) return before `record_wallet`/`record_creator` when `facts.skip` is set **or** the lead trade is decoder-broken — note `broken` is computed unconditionally at `curve.rs:886` but only surfaced onto `o.detail` when `params.detail` (`= want_row`, `engine.rs:1035/1048`), so it must be promoted out of the detail box or recomputed; (ii) retract pending triggers for a mint at the moment `m.skip` is set at `engine.rs:820`, exactly the way `vetoed_dust` already does at `engine.rs:919-929` | **gate the books, both tests, and retract on retroactive skip** |

**Overall recommended default: keep skipping non-SOL curves; make the skip fail-closed (CS1),
observable (CS2/CS3/CS4) and — first — actually load-bearing (CS8). Do not enable any
quote-asset trading before a per-quote-mint volume series exists.**

---

## 6. What it means for the sniper

**Does the entry logic change?** In *shape*, no. Same `create_v2`, same
`buy_exact_quote_in_v2`, same `BondingCurve` at the same offsets, same constant-product curve.
In *units*, entirely: `virtual_quote_reserves` (offset 16) and `real_quote_reserves` (offset 32)
are denominated in the quote asset's own units — 6 dp for Backpack Securities equities, 8 dp
for xStocks, 9 for HYPE/NEAR/TAO, **12 for XMR**. Every SOL-denominated constant in
`math_engine_v2.json` — dust veto, minimum trade size, the per-SOL edge itself — is **invalid**
on these curves until multiplied by a live quote/SOL price. Worse, a threshold expressed in
lamports does not error: `sol_amount` and `virtual_sol_reserves` are literally **0** in a
custom-pair `TradeEvent`, so a lamport threshold reads as zero and every veto silently passes
or silently fires.

**Can the same math be used?** The curve math itself is unit-agnostic and ports directly. What
does not port is anything that crosses the unit boundary: sizing, dust, fee-adjusted edge, and
every comparison against a SOL number.

**What does a per-SOL edge even mean here?** It is undefined at the pool. Edge is earned in the
quote asset and can only be realised through the same aggregator hop that got you in — so the
SOL P&L of a stock-quoted position is *pool edge × quote/SOL price*, minus two aggregator legs,
plus the quote asset's own price risk. A tokenized equity can gap at the US open and move the
SOL value of the position with no pump.fun trade occurring at all. And the equity's venue
closes while the curve does not, so the hedge leg is not continuously available. That is a
different instrument from what our study measured, not a rescaling of it.

**Does the flow-behind-the-fill signal survive?** In principle yes: `TradeEvent` is
byte-identical, so buyer identity, ordering, reserve path and the shareholder vector are all
still there, and the whole signal can be re-derived on quote units. But it must be *re-derived*,
not reused — the study's thresholds are in lamports, and on these curves the lamport fields are
zero. Until that re-derivation is done on a per-quote-asset basis, the signal is not available
in this lane.

**Landing and exit.** Both are worse. Entry needs three ATA creations, a `SyncNative`, a
`CloseAccount` and an aggregator instruction inside the same transaction as the pump CPI (§4) —
more accounts, more CU, and a second failure mode. Exit is symmetric: `sell_v2` pays out the
quote asset, which then has to be swapped back, and the achievable exit size is bounded by the
**quote asset's own SOL liquidity**, not by the curve. **Graduation is now modelled** (§2.5):
99 of 6,484 custom-pair curves have `complete = 1`, 59 verified `MigrateV2` → `CreatePool` →
`InitBoost` migrations exist, and the stock-quoted `Pool` is an ordinary 301-byte PumpSwap pool
whose `quote_mint` is the equity/asset leg. That removes graduation from the list of unknowns —
but it also means an exit through the pool is an exit into the quote asset, not into SOL.

**Is the lane worth trading yet? No — instrument it, don't trade it.** The volume evidence:

* **Trade side, unchanged and still the binding number: 4.78 %** of pump TradeEvents in a
  60-slot census (61/1,277), across **14** distinct quote mints in 24 seconds.
* **Create side — corrected, an 8× undercount in revision 1.** Revision 1 said "759 creates,
  962 signatures, 66 of 93 assets, PUMP 210, MGM 25". 962 is one un-paginated
  `getSignaturesForAddress` page. Re-walked with pagination (`limit` 1000 + `before` cursor) over
  `QuoteControl` `6z6GDdfb2AjR9ZhJmAUQ5cipJCVxQvLJhB2H8mCwTFBP`:
  **6,929 signatures** (6,675 successful, 254 failed), spanning 2026-09-09T18:07:54Z →
  2026-09-10T20:40:26Z. Fetching every successful one and decoding its `CreateEvent` from the
  self-CPI gives **6,484 custom-pair creates across 92 of the 93 assets** — every one non-SOL
  quoted, and 6,483 of 6,484 post-date the deploy (the single exception is the USDC create at
  18:07:54Z, sig
  `xHCSEK1oPs7c5UaCYMThHR1juqZyAvLqEAfjsFsmfL1XJnx7jURJ124Arf9ugaCihFzrbUtDpkQZJ6xxctqcJmJ`,
  with 0 leftover bytes). Busiest assets: **PUMP 1,332**, SPYx 467, NVDAx 338, SPCX 310,
  WBTC 288, AAPLx 238, QQQx 231, TSLAx 209. MGM is nowhere near the top 15. In the same walk,
  `AddQuoteControlMint` appears exactly **93** times and `CreateEvent` leftover is 8 bytes on
  6,483 of 6,484 — the tail claim of §2.3 re-confirmed at scale.
  **This is a floor, not a total:** the walk can only see creates that pass `quote_control` at
  index 19, and 13 successful signatures could not be fetched.
* **Graduation rate, new:** **99 of 6,484** custom-pair curves (1.53 %) have `complete = 1`;
  **59** verified migrations; first one 11 min 37 s after the deploy (§2.5).
* The pump frontend's newest 1,050 coins: 870 SOL, 51 USDC, 26 null, **~103 across 28 distinct
  custom quote mints** (≈9.8 % of new launches).
* Press (reported, not verified by us): wETH ~$3.07 M, NVDAx ~$1.13 M, TSLAx ~$836,210 liquidity.

**The verdict survives the correction, but two of its four legs do not.**

* *Dead:* "graduation is unverified" — it is verified (§2.5).
* *Dead:* "flow is thin" on the **create** side — 6,484 launches in ~26 hours across 92 of 93
  assets, and ~9.8 % of the frontend's newest coins, is not thin. Revision 1's own frontend
  sample already contradicted its own "thin" claim.
* *Standing:* **flow is thin where it counts — on the trade side.** 4.78 % of pump TradeEvents,
  split 14 ways in the census and 92 ways across the feature, is what a market maker would
  actually have to trade against. A high launch count with a low trade share is worse than a low
  launch count: it means most of these curves never get flow.
* *Standing:* the equity leg has market hours the curve does not; and two extra swap legs per
  round trip eat the edge the SOL-lane study actually measured (§4: 10 bps aggregator fee plus
  an unseparated pool spread, each way).

**What would flip the verdict:** a single quote asset holding a sustained double-digit share of
pump **trade** flow (not launch count); a measured quote↔SOL round-trip cost below the measured
per-trade edge; and a per-quote-asset volume series long enough to re-derive the
flow-behind-the-fill thresholds in quote units.

---

## 7. Open questions and what to measure next

0. **Close CS8 first.** Everything else in this list is instrumentation; CS8 is a hole. The
   wallets/creators books take every evaluated trigger regardless of `facts.skip` or
   `o.detail.broken`, and a retroactive `m.skip` does not retract a scheduled trigger. Until
   that is gated, "our skip protects us" is true of the study rows only.
1. **Instrument the skip.** Per-quote-mint `skipped_quote` (CS4) turns one
   opaque counter into the volume series that decides §6. Cheapest, highest-value change here.
2. **Alarm on unread bytes** (CS2/CS3). pump appended a field with no announcement and we found
   out four days later, by hand. This must be automatic.
3. ~~Catch a custom-pair graduation.~~ **Done — §2.5.** 99 completed curves, 59 verified
   migrations, `Pool` decoded at 301 bytes. What is left of this item: name the `u64` at
   `Pool` offset 261 (observed 0/10/100) and the 32 zero bytes at 269..301, and measure whether
   a stock-quoted PumpSwap pool actually receives flow after migration.
4. **Byte-diff a custom-pair `sell` / `sell_v2` TradeEvent tail** — the only trade path not
   diffed in this pass.
5. **Identify the 8-byte `CreateEvent` tail** by finding the first non-zero instance; watch for
   it on a curve that has already taken quote inflow.
6. **Establish whether `Global` 1045/1046 and AMM `GlobalConfig` 940/941 are Custom-Pairs
   related at all** — they may be an unrelated creator-fee change riding the same deploy.
7. **Measure the real round-trip cost** on one deep asset (wETH or GLDx): aggregator fee + pool
   spread, in and out, against a matched SOL-curve trade. That number, not the pool math, is
   what decides whether the lane can ever pay.
8. **Find the source of the rising `decode_failures`** — confirm or kill the "foreign Anchor
   program reusing `bddb7fd34ee661ee`" hypothesis by logging the first 32 bytes of a failing
   body.
