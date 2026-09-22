# pump.fun "Custom Pairs" — what actually changed on chain

Method: mainnet only. Every claim below is anchored to a transaction signature or an
account address that was fetched and decoded from Helius mainnet RPC on 2026-09-10.
Raw artefacts: `/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/custom_pairs/`

Baseline diffed against: `docs/verified/target_system.json`, `math_engine_blueprint.json`,
`docs/idls/` (state as of 2026-09-06).

> **Revision 2 — 2026-09-11.** Corrections applied after an independent verification pass, each
> re-derived from mainnet here: the `create_v2` account growth (§2), the allowlist batch count
> and window (§2), the launch census (§3), the `BondingCurve` size distribution (§4), the router
> list (§5), and graduation, which is no longer "not established" (new §7).

---

## 1. Upgrade history

All three programs were redeployed **within 55 seconds of each other on 2026-09-09**, i.e.
**after** our 2026-09-06 decoding date. Same upgrade authority on all three.

| program | program id | ProgramData account | last deployed slot | UTC | upgrade authority |
|---|---|---|---|---|---|
| bonding curve | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `B5MvUwXdiW1NMM6QFFD3ssPKBujD4zMohncbM73Z2BQu` | 445691021 | 2026-09-09T19:30:47Z | `7gZufwwAo17y5kg8FMyJy2phgpvv9RSdzWtdXiWHjFr8` |
| AMM | `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` | `6naEzKeUuFh1Jeeu51NXQgr5qkXgXtc9WKNct4xynVJc` | 445691085 | 2026-09-09T19:31:07Z | `7gZufwwAo17y5kg8FMyJy2phgpvv9RSdzWtdXiWHjFr8` |
| fee | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | `75Uu23mqWBb8LM8vDppqC1mQAnCcBuLXhVaDezVMQLRw` | 445690911 | 2026-09-09T19:30:12Z | `7gZufwwAo17y5kg8FMyJy2phgpvv9RSdzWtdXiWHjFr8` |

Deploy signatures (from the ProgramData accounts' signature history):
* bonding curve `5bD2JZEjvh8BhrJWbQy6QwhSSDRVJvqkeJNxajCdK84o35bnKL8G7KDkAJo7ahFGSdzrpUvdFFUdzhPZeL9fnjZv`
  (previous deploy: slot 439294082, 2026-08-14T20:20:53Z)
* AMM `3zGwvTyWTd84A8zhy8vkxFFkoCQnR9PZK5wwV7XDSDUarSE7Jnyv7D2fE9vzq6ir4CVJ9MV5Jmf3J7xL82vuuNpi`
  (previous deploy: slot 439294082, 2026-08-14T20:20:53Z)
* fee `5eEZKX51E8q1P47X2XNP2gBRXJ2ngHeU9uP2UqrFWgoaRnLXLk2MexZFYPVCGxrXrYQbpuTosKWBo9nyNbjPwWq8`
  (previous deploy: slot 439029536, 2026-08-13T13:47:01Z)

The programs are 10,485,760-byte ProgramData buffers (bonding curve, AMM) and 948,989 (fee).

---

## 2. The IDL — the on-chain IDL is stale, do not trust it

On-chain Anchor IDL accounts exist and are readable (zlib, 8-byte disc + 32-byte authority
+ u32 length + deflate):

| program | IDL account | size | last written |
|---|---|---|---|
| bonding curve | `AYgC53tU5BbP2NAnv5nConJxAdpQZctvmZK88pu69xRs` | 18938 | `5cewMTev2nEKJaaiP9qDw6VPEAL5Dzm5pUpP9UG36UEir2qRtzhHwjCMtw1c7JLc9V3dJYpgNepoKsqdtMgKmGA7`, slot 419747849, **2026-05-14** |
| AMM | `5fLnXNNoZcZt9Qku6HARM3un3Ttm2cGsR7gN9Zp1R7h3` | 6980 | `552ctRpLZUvVBepvsnXbMaH2BnS3Vptzb5sB2iQFW3S3NiTqC56LknoBYtSokwnqwxgy4xwuzWndMALk1F2V57fJ`, slot 419683407, **2026-05-14** |
| fee | `6hgWp61YgGzJ9QmvxyFtLnGfA8MYgx93Hby6fdq8gG31` | 6926 | `2Nf3RGbd5MB3QtYqNcawqNMeDMJuFXvn161tszTVyDGGSo8Ej5oDmPHt1RMVLatBgknE9TAyZ881x1kLT1mpFTfV`, slot 419683384, **2026-05-14** |

They have not been updated since May 2026 and are **older than our own baseline IDLs** (the
on-chain bonding-curve IDL is missing `UserVolumeAccumulator.stable_cashback_earned` /
`.total_stable_cashback_claimed` that our copy has; the on-chain AMM IDL is missing the whole
boost feature and `Pool.virtual_quote_reserves`). No published pump IDL newer than our copy
was reachable. **The entire diff below was therefore recovered from transaction bytes, not
from an IDL.**

### New instructions (bonding curve `6EF8…F6P`)

| name (from program log) | discriminator | args (bytes) | accounts | evidence |
|---|---|---|---|---|
| `InitializeQuoteControl` | `ef49f5add1b15442` | none (8-byte ix) | quote_control, authority(signer), system_program | `3ULbKDUPuEVADdBEnmmY8owHD1SzjrsDnULe2Qk6nmfLmeDBq8gYrCw9n68TTpRRdTkGBpoFGAoYTPQzsCfJgqH3` inner[3][0] |
| `SetQuoteControlAdmin` | `3e4fa1d3a5aad6d2` | `admin: pubkey` (32) | global, authority(signer), quote_control, event_authority, program | same tx, inner[3][2], data `3e4fa1d3a5aad6d2` + `HJD3cco5sWLatZ67RgqUk9r1CXsoNgKxgASr69mTUMLz` |
| `AddQuoteControlMint` | `020e3d8aaa8e0e5f` | `quote_mint: pubkey` (32) + `initial_virtual_quote_reserves: u64` (8) = 40 | admin(signer), global, quote_control, system_program, event_authority, program | `4uXxjGWxiwxH29VhA812mNp46jJxJMaBXS5XhZ7SekpdG3FvNBzBKaRvZzXbMchhi3NYKx673pNchjwP9RnecQNh` (4 calls) |
| `UpdateCreatorFeeConfig` | `3dafa0f9424288af` | `bool` (1) + `u64` (8) = 9; observed `01` + `100` | global, authority(signer), event_authority, program | `3ULbKD…` inner[3][8], data `3dafa0f9424288af016400000000000000` |

### New instructions (AMM `pAMM…XEA`)

| name | discriminator | args | accounts | evidence |
|---|---|---|---|---|
| `UpdateCreatorFeeConfig` | `3dafa0f9424288af` | `bool` + `u64` (observed `01`, `100`) | authority(signer), global_config `ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw`, system_program, event_authority `GS4CU59F31iL7aR2Q8zVS8DRrcRnXX1yjQ66TqNVQnaR`, program | `3ULbKD…` inner[3][10] |

### New instructions (fee program `pfee…jVZ`)

| name | discriminator | args | accounts | evidence |
|---|---|---|---|---|
| `SetExoticFlatFees` | `1eea958afce62749` | `lp_fee_bps: u64, protocol_fee_bps: u64, creator_fee_bps: u64` (24) | fee_config, authority(signer), target program, system_program, event_authority `D6QxXDt6hhcCpto4HiZKkN2YQ2iZRF5R7S3caCHpUsML`, fee program | `3ULbKD…` inner[3][4] (`0,95,30` for pump) and inner[3][6] (`20,5,5` for AMM) |
| `GetFeesWithQuoteMint` | `9aed8a5ca202a2bb` | `is_pump_pool: bool` (1) + `market_cap_quote: u128` (16) + `quote_mint: pubkey` (32) = 49 | fee_config, calling program | every custom-pair buy, e.g. `4j5CVtQ6SR8mQBFhgAhEhSXg8pw1RFKFtLmMi5izNnjKR86odsjDZeQB5TGWDG2AMtLqb1xJxhuZAS7x7wVmCLgN` inner[7][10] |

`GetFeesWithQuoteMint` replaces the old `get_fees` (`e7257e55cf5b3f34`, args
`is_pump_pool, market_cap_lamports: u128, trade_size_lamports: u64, is_new_quote_mint: OptionBool`,
34 bytes) for quote-mint trades. Caveat: bytes 17..25 of the new payload were zero in all 8
samples collected, so `market_cap_quote: u128` cannot be formally distinguished from
`(market_cap: u64, trade_size: u64 = 0)`. `trade_size` being identically zero across trades
of very different sizes makes the u128 reading overwhelmingly the likely one, but the
`u64/u64` split is **not formally excluded**.

### New events

| event | discriminator | body | evidence |
|---|---|---|---|
| `SetQuoteControlAdminEvent` | `4af88d45ca511ef7` | quote_control(32), authority(32), old_admin(32, zero), new_admin(32), timestamp i64 = 136 B | `3ULbKD…` inner[3][3] |
| `AddQuoteControlMintEvent` | `a4af574a582d213e` | quote_control(32), admin(32), quote_mint(32), initial_virtual_quote_reserves u64, timestamp i64 = 112 B | `4uXxjGWxiwxH…` |
| `UpdateCreatorFeeConfigEvent` | `98c67c7c6af67fbf` | timestamp i64, authority(32), bool, u64 = 49 B | `3ULbKD…` inner[3][9] (pump) and inner[3][11] (AMM) |
| `SetExoticFlatFeesEvent` | `c38a6c0f084d4409` | timestamp i64, authority(32), fee_config(32), lp u64, protocol u64, creator u64 = 96 B | `3ULbKD…` inner[3][5], inner[3][7] |

### New account type

| account | discriminator | address | size | PDA |
|---|---|---|---|---|
| `QuoteControl` | `38f423eec1d5a2c9` | `6z6GDdfb2AjR9ZhJmAUQ5cipJCVxQvLJhB2H8mCwTFBP` | 3828 B (created at 2108 B, grown by `AddQuoteControlMint`) | `find_program_address([b"quote-control"], 6EF8…F6P)`, bump 253 — derived and matched exactly |

Layout, verified against `AddQuoteControlMint` argument bytes:

```
  0..8    discriminator          38f423eec1d5a2c9
  8..40   admin                  HJD3cco5sWLatZ67RgqUk9r1CXsoNgKxgASr69mTUMLz  (a Squads multisig)
 40..104  64 bytes, all zero     (two unused pubkey slots — purpose not established)
104..108  u32 vec length         93
108..3828 93 entries x 40 bytes: { quote_mint: pubkey(32), initial_virtual_quote_reserves: u64(8) }
```

**93 entries — exactly the "93 asset pairs" of the announcement.** They were written by **20**
`AddQuoteControlMint` transactions from the Squads multisig `HJD3cco5…` between
**2026-09-09T19:40:16Z** and 2026-09-09T20:34:08Z, in batches of 1, 2, 4 and 7 (12×4 + 6×7 +
1×2 + 1×1 = 93). *(Corrected: revision 1's "22 batches from 20:19:24Z" counted the admin's
signatures. `getSignaturesForAddress HJD3cco5sWLatZ67RgqUk9r1CXsoNgKxgASr69mTUMLz` returns
exactly 22 signatures, all successful; 20 carry `020e3d8aaa8e0e5f`, the other two are
`MultisigCreateV2` and its setup at 14:22:56Z and 14:32:04Z. First batch
`5MmYwGc5KG2u67EQrMZfmbfDjtbUfa23Hrgai9AEpMc8Z4qPAmZrUSmywuRx8VugTXuZpF38dp68dYgTR8n2KMit`,
last `4uXxjGWxiwxH29VhA812mNp46jJxJMaBXS5XhZ7SekpdG3FvNBzBKaRvZzXbMchhi3NYKx673pNchjwP9RnecQNh`.)* Each `initial_virtual_quote_reserves` is
denominated in that asset's own units and is sized so its USD value is roughly constant
(~$4.3k, the same notional as `Global.initial_virtual_quote_reserves = 4292000000` = 4292 USDC).
Sample verified entries: `RBLXDGRD64AtRamHMFVcjqne3Ar7NLWtFtYNtsrf1cE` (Roblox – Backpack
Securities, 6 dp) → 95760822; `UPSqUeMHcWbkdg784XuBUEF9DtySSnW9ur5LAVdcuB9` (UPS) → 42714967;
`BABANGA4JE7Kkam4nTrALAwAVgsNJUuFJnnkF7S16BZp` (Alibaba) → 38096928;
`XsCPL9dNWBMvFtTmwcCA5v3xWPSMEBCszbQdiLLq6aN` (Alphabet xStock) → 1265463499;
`pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn` (PUMP) → 998139534884.
Full list: `quote_control_entries.json`. The tokenized equities are Token-2022 mints from two
issuers: "… – Backpack Securities" (the Sunrise partnership) and "… xStock" (Backed).

### Changed existing structures

* **`create_v2`** — discriminator **unchanged** `d6904cec5f8b31b4`, **args unchanged**
  (`name, symbol, uri, creator: pubkey, is_mayhem_mode: bool, is_cashback_enabled: OptionBool`).
  Account list grew from **16 | 19 to 20** — **one** account appended, `[19] quote_control`.
  *(Corrected: revision 1 said "16 to 20, four accounts appended". The trailing triple
  `[16] quote_mint`, `[17] associated_quote_bonding_curve`, `[18] quote_token_program` shipped
  with USDC pairs in May 2026 and predates Custom Pairs by three months — pump's own
  `COIN_CREATION.md`, cited in `sources.md`, already said so.)* Optional trailing accounts:
  * 16 accounts = plain SOL launch (e.g. `64gC91krD9sDThp4Fm6p…`, slot 445965660);
    pre-upgrade reference
    `NrNcPpLbfGaaVMvbFYLj55DzQyJgBUm4wcXoZQACxshwszgtMoMJm28u62KSRdaBsk5rGVgvSBXyxQjKFcFhf1h`,
    slot 445691005, blockTime **2026-09-09T19:30:42Z** — 16 **slots** (5 seconds) before the
    deploy slot 445691021 at 19:30:47Z, not "16 seconds".
  * 19 accounts = a quote_mint with no `quote_control` — **and this form is pre-Custom-Pairs**:
    `5ZYYarxPm5ZxXtHZEK1jSLx1qFCGcT7KRWcBSrMAjCHcwzyj3bkwGccYXAdk9b5kCmkwD6HJDTbWYiC59gu61R1J`,
    slot 425413816, **2026-06-09T21:58:17Z**, curve `192AfY4K4opnEbCNmmad66y4cdzEXcWwphYnkL3TQd4`,
    with `[16]` = USDC `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`,
    `[17] 8fJEhus34usxJDoGXEMyEisp8RRjoZLKxcopTFE8MZtY`,
    `[18] TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`, `CreateEvent` 344/344 with 0 leftover.
    A second: `4YkurS72J3355HkPZk3hWp71hjfd2PvrpWrmAUkxkxEAmsqhnw6taRqxfoGVw2qNxfmGVnjqVYKQ4N1j4rBsiwXV`,
    slot 441083800, 2026-08-23T04:58:50Z, curve `14JKuhvtRWChMjPAaBWBq3PaktYPFibrmCf3nvd3926`.
    **A 19-account `create_v2` is a USDC launch, not a Custom Pairs artefact.**
  * 20 accounts = **custom pair** (all three examples below)
* **`CreateEvent`** — discriminator unchanged `1b72a94ddeeb6376`, but **8 bytes longer**.
  Pre-upgrade body parses to exactly 358/358 bytes with our field list; post-upgrade bodies
  leave **8 trailing bytes** after `virtual_quote_reserves`. The value was `0000000000000000`
  in 25/25 post-upgrade samples (SOL, USDC and custom-pair creates alike), so the field is
  present unconditionally. Its identity is **not established** (a `real_quote_reserves: u64`
  would be zero at create and fits).
* **`TradeEvent`** — discriminator unchanged `bddb7fd34ee661ee`, layout **unchanged**: three
  custom-pair TradeEvents parsed to 0 leftover bytes against our documented 32-field list
  (399/399, 365/365, 399/399 bytes).
* **`Global`** (`4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf`) — grew from 1045 to **1054**
  bytes. Our field list still parses byte-for-byte up to offset 1045, then **9 new bytes**:
  `bool` at offset **1045** (= `01`) and `u64` at offset **1046** (= `100`). Written by
  `UpdateCreatorFeeConfig(true, 100)`; field names not established.
  `whitelisted_quote_mints` at offset 1013 is **still a `[pubkey; 1]` holding only USDC** —
  the 93 new assets did **not** go into `Global`; they went into the new `QuoteControl` PDA.
* **`GlobalConfig`** (AMM, `ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw`) — grew from 940 to
  **949** bytes with the identical 9-byte tail: `bool` at **940** (=`01`), `u64` at **941** (=100).
* **`FeeConfig`** (`8f3492bbdb7b4c9b`) — one new 24-byte `Fees { lp_fee_bps: u64,
  protocol_fee_bps: u64, creator_fee_bps: u64 }` appended after `stable_fee_tiers`:
  * pump `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt`, offset **153** → `(0, 95, 30)`
  * AMM `5PHirr8joyTMp9JMm6nW7hNDVyEYdkzDqazxPD7RaTjx`, offset **2073** → `(20, 5, 5)`
  Both match the `SetExoticFlatFees` arguments exactly. This is the "exotic" (non-SOL,
  non-USDC quote) fee table, and for the bonding curve it is **the same 95 bps protocol /
  30 bps creator as a normal SOL launch** — confirming "same protocol fee structure".

### Not changed

`buy`, `sell`, `buy_exact_sol_in`, `buy_exact_quote_in_v2`, `buy_v2`, `sell_v2`, `create`,
AMM `buy` / `sell` / `buy_exact_quote_in` — all keep their baseline discriminators, argument
layouts and account counts. `buy_v2` and `buy_exact_quote_in_v2` still take 27 accounts
(28 when the optional `track_volume` byte is supplied). The self-CPI wrapper is still
`e445a52e51cb9a1d`; `TradeEvent` `bddb7fd34ee661ee`, `CreateEvent` `1b72a94ddeeb6376`,
`CompleteEvent` `5f72619cd42e9808` are unchanged. `add_quote_mint` `6f79153828185ed1` /
`remove_quote_mint` `b141df2658d19e9b` still exist but were **not** used for the 93 assets.

---

## 3. Three live Custom Pair launches (tokenized stocks)

| quote | coin mint | bonding curve | create signature | buy signature |
|---|---|---|---|---|
| RBLX (Roblox – Backpack Securities) `RBLXDGRD64AtRamHMFVcjqne3Ar7NLWtFtYNtsrf1cE` | `CWUMuhcri3mm76T6bhERLaxM4UBZmE9BaxrFR33ipump` | `RaddZTy1gsfzTqwD3C3FhqXEYWLAZ9kfZs82eSP9FbS` | `37cfGCj3P4SwSq7PTtP27QM4P3Vd38fgkYJStUuUcQ2yLz6HqhZ8Dx1addk76NVAngeqF1qjZ1Fj6iSkfQkuzr72` (slot 445944320) | `4j5CVtQ6SR8mQBFhgAhEhSXg8pw1RFKFtLmMi5izNnjKR86odsjDZeQB5TGWDG2AMtLqb1xJxhuZAS7x7wVmCLgN` (slot 445944518) |
| UPS (United Parcel Service – Backpack Securities) `UPSqUeMHcWbkdg784XuBUEF9DtySSnW9ur5LAVdcuB9` | `DKeGf97rakLWHBaZfESNMihV1mex7Xsu6W4bgmSepump` | `3qbnHqQkNp97m4jLeK9zEhrkktZFUV5qEqS8BdHYFpeK` | `2HZiXW3vy4x1SSiMzSoEcLAbgGawEDyYSBgxCvcgRuUrK5eumc7pLCBiNiuhFwZhxo3makv8RfhLc4jkoDYMT6xr` (slot 445959111) | `2cJvz6Q5kAJZ18nv2N3tSWpMu1DhQg52twvYvsG3AuoWHAYSrAifjr2zqGdXsJwwXN5ZeZ6fm7XUi9yW3AWrpp3t` (slot 445959830) |
| BABA (Alibaba – Backpack Securities) `BABANGA4JE7Kkam4nTrALAwAVgsNJUuFJnnkF7S16BZp` | `DeskFT2pj4mWrHjvq9tu9SZhnyqxny6ZTQJ3CTZCpump` | `E4FK8kBhgputbvG3nAf71KAmmsg4mhF7NKi4pwngBdoG` | `D6YCtMn7iSc1ja734JWBuaSr9jE47mPW5DZmcHnruSubNg6APcUQYnbghMkswRXnBNV8mSLWekbsDzWsYaAnqQW` (slot 445909729) | `5KCDp9x1tdhNJueREU6rh9b6VbLBx9dxx43wAazgQ8qGD7B7SySe1rjQxJQphnd1Zf9psUs4ptUqzHk4fJqLMDyT` (slot 445910039) |

Extra confirmed examples: JNJ `H81dGGovh4KywpcVivrJL8hGcQswTU9UXrpTtDyppump`
(create `3mqBNyWy9amsRizuw3TCtd2Tzh8LBuLXr4KWA7BKUX45zwp3fdLWKAGgApnpJRtbDPcieFUDk4dZKUpbjJNxFYfE`,
buy `2ekAmZcbqaR6QiE9f9DsJ5atnAbE4mSjYtxmtB4H3JoKFZ7NZghoeqPLm1yFHRXw622JehMPvovYRyomrr6G79zz`);
MU `DMiieZF2WiXRLhY3EfD7vxfkWsi6wxu26RHNy6v7pump`
(create `47Sy5NpvXiS3qPG27vP8pQfQmrHZHHhACzwM7kUbDnW8Npm4p3K4UKdiqUh6qCYzauUTbt3RwJ1LEM27dQ3RVJfh`,
buy `3m472Bz3G9Fi4a4rvoiVEe2J3XhRKQBrPGgUgN1ZUfpY1z9VWSEoLgvFknDw3UP8sMxm5hTgGVUBNvR4Tbve8KZq`).

**Corrected census.** Revision 1's "759 creates from 962 signatures, 66 of 93 assets" came from
a single un-paginated `getSignaturesForAddress` page. Re-walked to exhaustion (`limit` 1000 +
`before` cursor) over `6z6GDdfb2AjR9ZhJmAUQ5cipJCVxQvLJhB2H8mCwTFBP`: **6,929 signatures**
(6,675 successful, 254 failed), 2026-09-09T18:07:54Z → 2026-09-10T20:40:26Z. Decoding the
`CreateEvent` in each gives **6,484 custom-pair creates across 92 of the 93 assets**, all
non-SOL quoted, 6,483 of them post-deploy; `AddQuoteControlMint` appears exactly 93 times in the
same history, and `CreateEvent` leftover is 8 bytes in 6,483 of 6,484 (the exception being the
one pre-upgrade USDC create at 18:07:54Z, 0 leftover). Busiest: **PUMP 1,332**, SPYx 467,
NVDAx 338, SPCX 310, WBTC 288, AAPLx 238, QQQx 231, TSLAx 209 — MGM is not in the top 15.
This is a **floor**: the walk only sees creates that pass `quote_control` at index 19, and 13
successful signatures could not be fetched.

---

## 4. Byte-level truth

### `create_v2` instruction data (unchanged encoding)

RBLX example, 140 bytes:
`d6904cec5f8b31b4` + `name` + `symbol` + `uri` + `creator: pubkey` + `is_mayhem_mode: u8` +
`is_cashback_enabled: u8`. Nothing quote-related in the data — the quote asset is chosen
purely by the **accounts** (index 16 `quote_mint`, index 19 `quote_control`).

### `CreateEvent` (self-CPI `e445a52e51cb9a1d` + `1b72a94ddeeb6376`)

RBLX: body 348 bytes; our 16 fields consume 340 and leave `0000000000000000`.
`virtual_sol_reserves` = 95,760,822 and `virtual_quote_reserves` = 95,760,822 — i.e. for a
custom pair **`CreateEvent.virtual_sol_reserves` carries the quote-denominated number**, not
lamports. Same for UPS (42,714,967) and BABA (38,096,928). Each equals the `QuoteControl`
entry for that mint exactly.

### buy instruction data

All three buys used `buy_exact_quote_in_v2` `c2ab1c46684d5b2f`, 24 bytes,
`spendable_quote_in: u64` + `min_tokens_out: u64` — unchanged from baseline, 27 accounts:
* RBLX `c2ab1c46684d5b2f` `46250400 00000000` (271,686 RBLX units = 0.271686 RBLX) `01…`
* UPS `f2260000 00000000` (9,970)
* BABA `9bfb0000 00000000` (64,411)

A `buy_v2` (`b817ee6167c5d33d`, 24 B, 27 accounts) against a BABA-quoted curve also exists:
`3uRUaACSLzJKNUoqh6qXB1gXc8Y2g5QpST3LBAaDnGAW7wf77P4AXvoPv5Uiqgm85jtdz5KVeqNhYDVouaj7JdLg`.

### `TradeEvent` (self-CPI `e445a52e51cb9a1d` + `bddb7fd34ee661ee`)

Parses to **zero leftover** against our documented field list. For a custom pair:
* `sol_amount = 0`, `virtual_sol_reserves = 0`, `real_sol_reserves = 0`
* the real numbers are in `quote_amount`, `virtual_quote_reserves`, `real_quote_reserves`
* RBLX: quote_amount 268,331 / vqr 96,029,161 / rqr 268,339; fee 2,550 (95 bps),
  creator_fee 805 (30 bps), buyback_fee 1,275 (5000 bps of the protocol fee); `ix_name = "buy_exact_quote_in"`
* UPS: 9,846 / 42,734,520 / 19,553; fee 94, creator_fee 0, buyback 47
* BABA: 63,615 / 38,160,556 / 63,628; fee 605, creator_fee 191, buyback 302

### `BondingCurve` account — our layout still holds, field by field

Dumped `RaddZTy1gsfzTqwD3C3FhqXEYWLAZ9kfZs82eSP9FbS`, `3qbnHqQkNp97m4jLeK9zEhrkktZFUV5qEqS8BdHYFpeK`,
`E4FK8kBhgputbvG3nAf71KAmmsg4mhF7NKi4pwngBdoG` and a pre-existing SOL curve
`11134iSgWxi8QLbVgrAe48yzbzcgBrd7ZDJjmSC67Wv`:

| field | offset | verdict |
|---|---|---|
| discriminator `17b7f83760d8ac60` | 0 | **holds** — no new account type for custom pairs |
| `virtual_token_reserves` u64 | 8 | holds |
| `virtual_quote_reserves` u64 | 16 | holds — this is the field our docs also call `virtual_sol_reserves`; for a custom pair it is quote-denominated (RBLX 95,760,831) |
| `real_token_reserves` u64 | 24 | holds |
| `real_quote_reserves` u64 | 32 | holds — **yes, `real_sol_reserves` is a quote-denominated field** on a custom-pair curve |
| `token_total_supply` u64 | 40 | holds (1e15) |
| `complete` bool | 48 | holds |
| `creator` pubkey | 49 | holds |
| `is_mayhem_mode` bool | 81 | holds |
| `is_cashback_coin` bool | 82 | holds |
| `quote_mint` pubkey | **83** | **holds** — RBLX / UPS / BABA mints read out correctly at 83 |
| bytes 115..151 | 115 | 36 reserved bytes, all zero in every account sampled (both SOL and custom-pair curves) |

**Corrected: 151 is not the only current size.** Fetching all 6,484 custom-pair curves from the
walk above gives **3,904 at 151 bytes and 2,580 at 124 bytes**, all owned by `6EF8…F6P` under
`17b7f83760d8ac60`. 124 bytes is a *current* post-upgrade size, not a legacy generation: 2,514
of the 2,580 already carry `real_quote_reserves > 0` and 16 have `complete = 1`. The layout is
identical at both sizes — 124 ends 9 zero bytes after `quote_mint` (115..124), 151 ends 36
(115..151). Worked examples: `DDwyhRZmzgr5q6u9pCYofmrpuMYQ1qLLggoTAtUua7iL` (124 B,
`quote_mint` at 83 = `XsDoVfqeBukxuZHWhdvWHBhgEHjGNst4MLodqsJHzoB`) and
`9Ky171Bex9tXsHfWMhFHzyT7mSvwNgs2ZxsQLdEdbA66` (151 B, `quote_mint` at 83 =
`A7bdiYdS5GjqGFtxf17ppRHtDKPkkRqbKtR27dxvQXaS`). A `dataSize` filter of 151 alone misses 40 %
of live custom-pair curves. There is **no separate `virtual_quote_reserves` field beyond offset
16** and **no new account type**.
Note the System `CreateAccount` inside `create_v2` allocates only `0x7c` = 124 bytes
(e.g. `37cfGCj3…` inner[2][3]); the program reallocs to 151 in the same instruction (realloc
is a syscall, so it produces no inner instruction). Older generations at 124 and 150 bytes
still exist on chain under the same discriminator.

---

## 5. The SOL path — pump never sees SOL

Reference: `4j5CVtQ6SR8mQBFhgAhEhSXg8pw1RFKFtLmMi5izNnjKR86odsjDZeQB5TGWDG2AMtLqb1xJxhuZAS7x7wVmCLgN`
(slot 445944518, payer `2JXegfEH3DkLQUuNbMn8U5uHHk4U9XQqtz6eQC5dvVbL`, buying the RBLX-quoted
coin `CWUMuhcri3mm76T6bhERLaxM4UBZmE9BaxrFR33ipump`).

Top-level instructions:
1. `ComputeBudget` ×2
2. ATA create for wSOL `62HpbjKbaAf9WvXq88fgyjQyfsfZ1TASePuo4XNhiDTY`
3. **System `transfer` 123,794,626 lamports (0.123794626 SOL) into the wSOL ATA**
4. Token `SyncNative`
5. ATA create for RBLX `CL8ZM9VwdSdxCrr35KFRhdotExieEv9sK4K95JEdSE8U`
6. ATA create for the pump coin `CuQjteBW5WcGke34N72s5DCJaj6LiWnFmMDtZz8o39XS`
7. **Jupiter `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4`, discriminator `bb64facc31c4af14`,
   in_amount `c2f4600700000000` = 123,794,626 lamports**
8. Token `CloseAccount` on the wSOL ATA (unwrap the dust)

Inside the Jupiter instruction, **exactly two swap hops**:

* **hop 1 — Raydium CLMM `CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK`** (`2b04ed0b1ac91e62`),
  pool `J8u7HvA1g1p2CdhBFdsnTxDzGkekRpdw4GrL9MKU2D3U`:
  123,670,832 lamports wSOL out of the user, **271,686 RBLX units in** (`0c46250400000000`).
* **hop 2 — pump `buy_exact_quote_in_v2`** (`c2ab1c46684d5b2f`, `spendable_quote_in = 271,686`,
  `min_tokens_out = 1`), which is handed the **RBLX that hop 1 just produced**, not SOL.

Fee/settlement legs inside the pump CPI (all Token-2022 `TransferChecked`, all in RBLX):
| leg | amount (RBLX units) | destination |
|---|---|---|
| to the curve's quote ATA `DjAG3f7nf1GFUJX6hvsv5xke4X6Aa7PJJ9ETNmHGPSV7` | 268,331 | bonding curve |
| creator fee (30 bps) → `AoghwXhSYEVDsVBPbGhZNErTDpUbUZ6FJ3r3haUw9xXU` | 805 | creator vault ATA |
| protocol fee (95 bps, half) → `7TSxRVFemjxrCY5CmygZ8987XKjkh5EcDLWem6GzmTD1` | 1,275 | fee recipient ATA |
| buyback (5000 bps of protocol fee) → `86mbH7eab2VXCp1MX9LA1uXf3G8D9R3HDNn9pRNifgd` | 1,275 | buyback recipient ATA |
| **total** | **271,686** | = `spendable_quote_in` exactly |
| base tokens out to the buyer | 2,998,236,056,631 | `0c378ccb14ba020000 06` |

Also inside the pump CPI: `GetFeesWithQuoteMint` to the fee program
(`9aed8a5ca202a2bb01` + market cap `0x0551c8b8` = 89,245,880 RBLX units + the RBLX mint),
then `claim_cashback_v2` `7af3cc415e741d37` and `close_user_volume_accumulator` `f945a4da9667548a`.

**Answer: the pump instruction accepted a pre-swapped quote token.** The SOL→quote conversion
is done by an aggregator, outside the pump program, in the same transaction.

**Corrected router census.** Taking all **61** non-SOL trade transactions in slots
445963300–445963359 and reading every program touched:
`FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` **25**, Jupiter `JUP6Lkb…` **7**, DFlow
`DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH` **2**, and **27 with no router and no swap venue
at all** (a wallet that already holds the quote asset). Venues behind them: Raydium CLMM 26,
Raydium V4 25, Meteora DLMM 18, Orca 12. 14 of the 23 buys wrapped SOL (`SyncNative`) in the
same transaction. Per-router signatures — buy / sell:
FLASHX8 `3CH3QTAf1n82hBEh9t8MPHsrvfvJpUNtqbCpHcD2CnUiDWusNaNKJbRDWoA5ZeXnFw3YNeCfTrVccZm7RCvPn2xj`
/ `4ZuqX429e1CYKV86oCQvM8rDdrZaZwRC6itGu1NVEhVLxwrqP7SguHqLAuk7kH5AGbrAke9LnM1pqiovaY2gwb7e`;
Jupiter `3NNbVy9rCaCuKSbXfjdKgDX9bWVNJ7gSLZv16XHrt32Jo5rv91FTkSey8zYj5gSSFew45L3h2XsRcdyuCDx85rUT`
/ `AWQCUK8HwAq7yuJcGWBS4k77VZMZ7pxwcefnjBR4aMiaTXjmNsspjcThvLCjJs1883k4vs2ZmDdpKodEwcU7jtS`;
DFlow `2sVdJfFiupVeSkPuu6Pd33fRYijREgErszRAZZiwXbzipRDv3guJzujGNJv2efFA9swEhGgaZXYAhEJFBBw2L2jN`
/ `2C7XGjjUnLMWXq6YCJ915qS91pctEzf58Wqksgo4Lq4KnQo89M5W9VPdTfb3Y8cGaduXS4iDDv8KF81eQW8KRtJA`.
**`proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` and `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3`
appear in none of the 61 and were never given a signature — not established.**

There is also a first-party router `J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd` whose
`BuyPumpDelta` (`7a1c5e93b42df061`, 28 B) wraps `BuyExactQuoteInV2` the same way
(`2VYzLMuXG6B8ac9GKcd93yW81VyM6NzXYNYyMULw5RvMxBwQCqkW93zcn6thKTPcFJJ6Ps3ZCrWsPUNEorvptRBY`,
slot 445962743). **That transaction performs no conversion at all**: its complete program set is
`{System, ATA, Token-2022, 6EF8…F6P, pfee…jVZ, J7pour…}` — no AMM, no aggregator, no wSOL, no
`SyncNative`. It is `CreateV2` + `BuyPumpDelta`; the buyer spent 74,381,716 GLDx
(`Xsv9hRk1z5ystj9MhnA7Lq4vjSsLwzL2nxrwmwtD3re`) already held, `sol_amount = 0`, TradeEvent body
365 B, 0 leftover. It proves the wrapper, not a SOL→quote hop.

---

## 6. Not established

* The identity of the new 8-byte `CreateEvent` tail field (always zero so far).
* The names/semantics of the two new `Global` / AMM `GlobalConfig` fields (`bool`, `u64 = 100`)
  written by `UpdateCreatorFeeConfig`, and whether they are Custom-Pairs related at all.
* Whether `GetFeesWithQuoteMint`'s middle 16 bytes are one `u128` or `(u64 market_cap, u64 trade_size)`.
* The purpose of the 64 zero bytes at `QuoteControl` offsets 40..104.
* ~~AMM-side behaviour for custom pairs: no custom-pair curve has completed/migrated yet.~~
  **RESOLVED — see §7.** The claim was false when written: custom-pair curves were migrating
  from 19:42Z on the day of the deploy.
* The `u64` at AMM `Pool` offset **261** (observed 0 in 55 of 59 pools, 10 in one, 100 in three)
  and the 32 bytes at **269..301** (zero in all 59). **Not established.**
* `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` / `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3`
  as custom-pair routers — no signature, absent from all 61 non-SOL transactions in the census.
* Whether the `add_quote_mint` / `remove_quote_mint` instructions still function; they were
  not exercised on 2026-09-09.
* Any change to `sell` / `sell_v2` on a custom-pair curve (no sell was decoded in this pass).

### SOL path — amount reconciliation

```
123,794,626 lamports   System transfer into wSOL ATA  (= Jupiter in_amount)
  -   123,794 lamports Jupiter platform fee (10 bps) -> GyY4VgEpJQhiKZRAJJmoM4hv5Q2xC4pvX68MGrGidxyG
  = 123,670,832 lamports swapped on Raydium CLMM
  ->      271,686 RBLX units received
  ->      271,686 = spendable_quote_in of buy_exact_quote_in_v2
             268,331 to the curve + 805 creator + 1,275 protocol + 1,275 buyback
  ->  2,998,236,056,631 base tokens to the buyer
```

---

## 7. Graduation — decoded (revision 2, 2026-09-11)

Of the **6,484** custom-pair curves recovered in §3, **99 have `complete = 1`** at
`BondingCurve` offset 48 (1.53 %). Walking their signature histories finds a `MigrateV2` for
**59**, each producing a PumpSwap `Pool`.

* Earliest: `RmcYK2xSe1gNfTB8fLWhWXfmsbhqDj2oJDEXg34VC73zwrrZnRvkBDr6Mx6o6XWJGkdN8Riz2MNXFNBGsQWE7Xf`,
  **2026-09-09T19:42:24Z**, 11 min 37 s after the bonding-curve deploy; curve
  `6SoivfareVZN7KDzaoK8zBJECtR4xADJhvCyUgMGboj3`, pool `ZLe9BUo6kmxnZEgHa8rSyMQ7DoWouauJHnK1dgZzG7A`.
* Shape, from `5NE3PwPFqTfnfU8jcUSD1fydWM1rApCMPZwiU1LgeHPj7GykFBGTtWPpNSXemHZG8yrVyWXsDnmuaPooHwM5pWFw`
  (slot 445954557, 2026-09-10T18:40:56Z, curve `7c1EcRn2G9CtGWjjE6xoDyK66HKR89nCFhGNCWKn3kT`,
  151 B, `complete` byte `0x01`, `quote_mint` at 83 = `pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn`):
  top-level pump `MigrateV2` `bbcb121fceedfe29` (29 accounts) → AMM `CreatePool`
  `e992d18ecf6840bc` (18 accounts) → AMM `InitBoost` `8ce9215e845ac28f` (14 accounts). Same
  shape in all 59, `InitBoost` included.
* Resulting `Pool` `Ggm23r4STqiKz9nSeFNCAA8ZBnJ7UAB7cZST1Qj5PUdJ`, owner
  `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`, disc `f19a6d0411b16dbc`, **301 bytes**:

```
   0..8   discriminator             f19a6d0411b16dbc
   8      pool_bump                 254
   9      index u16                 0
  11      creator                   FQDeyxLrZfVubQx8bLHAVD4FsBtRzwUTBocGJNBzJCBJ
  43      base_mint                 9Z37Lmo5zDAFcPeLMGHXckeNqrzfVf276ZycUr62pump
  75      quote_mint                pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn
 107      lp_mint                   BViSApTDuLXGzfsQrcTYiGf2CyWYM4tmpz8qzbLW9NfX
 139      pool_base_token_account   FCFP28Lu87mtNLvxDSgUK2Fu8ApSq7d5KnDZmu7Fd1Bk
 171      pool_quote_token_account  4A8dZY1pY5pxg2CUCKkQwDJN1oMkut5PL9tmjb1xnoAg
 203      lp_supply u64             24190141005910
 211      coin_creator              6Wbun18Ecc4WbFRnQTAR4oMXnegePaUzBFc2PBJzKroL
 243      is_mayhem_mode bool       0
 244      is_cashback_coin bool     0
 245      virtual_quote_reserves i128  585162921885
 261      u64  NOT ESTABLISHED      100
 269..301 32 B NOT ESTABLISHED      all zero
```

  `docs/idls/pumpfunammprogram_idl`'s `Pool` accounts for 0..261 exactly; the last 40 bytes are
  new and unnamed. Four more decoded custom-pair pools, all 301 B, all with 40 zero tail bytes:
  `DseFememet9HaaQgTS8tzLt3MgCzEvSNAeeDQ9qSqEkJ`, `8mAxWMczXkHdRPCiEy8b5kQF4poYzbVPGRUsRbYx7ctN`,
  `G8qVzGcBNqstsRieFVY7LZ36NQWY9dhtQYgW4vGizKRR`, `EmwVkceTW1iYbT16zvVa2xZcEzc3NC23w37YqFRA1bfF`,
  `A2fopDMD25oszec5B32DALdNkDR6cGq8CfCM3bFUUKZL`.
* **301 is not custom-pair-specific.** 194 pools actually traded in slots 445963300–445963319:
  192 at 301 bytes, 2 at 300 — 126 SOL-quoted, 15 USDC, 51 other. The size list in revision 1
  (211/261/300) simply predated the current generation.
* `CompleteEvent` evidence (revision 1 asserted the 136-byte body with no signature):
  `3nDtYgVpdqY3UyQh7dP3w8e37XdErssYstQFXiczVKMzBeQQ1CgNikKfTrf3n3mgQKJi5ECdDbCbhVz1okMd7Faf`,
  slot 445973775, 2026-09-10T20:22:02Z — body **136 B, 0 leftover**,
  `{user FxxXboddiX8VsLhnEb9novYHosY6dqmJpzCkLFjxG7av, mint 8Fh63ZMCFHBYtFRXLuUej4MfffYUqBLwrJfPUzFtpump,
  bonding_curve 5tAZHCWSH7Ae7FXUTHc8hjiyCNFgqGzXbFXSdaZbrXsZ, timestamp 1789071722,
  quote_mint 11111111111111111111111111111111}`.
