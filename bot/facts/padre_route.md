# Padre `Route` — layout derived from the 2026-09-19 recording

Scope: `bot/out/rec10_20260919T084649Z/frames/ws_20260919T080000Z.hftf.gz` (205,264 records,
204,640 WS frames, slots 448,357,640–448,359,915, 600.4 s). Streamed record by record; nothing
slurped. Scripts: `scratchpad/scan_padre.py` (extract), `an1`–`an6.py` (derive). Every figure below
is `[measured]` unless tagged otherwise, and carries n / N.

Answers what `docs/DECISIONS.md` 45 and `BUILD_LOG.md` left open: **is `Route` decodable, and does
its 60-/86-byte payload yield side and size?** Yes for the two SOL-quoted pump.fun forms; no for the
multi-leg forms, and that is a property of the instruction, not of our parser.

## 0. Population

`term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` (`scorer/src/route.rs:57`, `tier2.rs:21`) is a
top-level program in **532 of 204,640 frames** — the same 532 `bot/facts/lookup_tables.md` §2 counts.
All 532 are envelope **v0** with a lookup table, all landed (`err: null`; the subscription carries
`failed:false`, so duplicate multicast copies are invisible here).

Top-level Padre instructions in those 532 transactions (n = 1,254):

| disc | name (from `Program log: Instruction:`) | n | data len |
|---|---|---|---|
| `de44ee3bb9b63f88` | ValidateNonce | 532 | 10 |
| `e517cb977ae3ad2a` | **Route** | **358** | 33 / 51 / 60 / 63 / 64 / 73 / 77 / 86 |
| `49f2ace29e1c9a3f` | RouteOpen | 181 | 33–96 |
| `3f09724204f52fa1` | RouteClose | 181 | 21–27 |
| `afaf6d1f0d989bed` | Initialize | 2 | 8 |

`e517cb977ae3ad2a` = `sha256("global:route")[..8]` — the same Anchor name Jupiter uses
(`research/docs/launchlab/ROUTING.md:271`), a different program and a different argument layout.
The verified forms `a0bbe397d2052255` / `9ae782ee072e1373` and every other `padre_verified.json`
trade discriminator appear **0 times in 1,254** [measured] — `padre_verified.json` (2026-09-05) is
stale for trades; its ValidateNonce / RouteOpen / RouteClose sections still hold.

`Route` subsumes the old three-instruction shape. Padre-instruction composition of the 532
transactions: **ValidateNonce + Route = 349**, ValidateNonce + RouteOpen + RouteClose = 174 (the old
shape, venue instruction still top-level — these are the PumpSwap-direct transactions), 
ValidateNonce + RouteOpen + Route + RouteClose = 7 (the length-33 rows), Initialize + ValidateNonce
+ Route = 2. So 351 of 532 need no wrap/unwrap instructions at all.

## 1. The argument grammar (uniquely determined, 358/358)

```
disc              8   e5 17 cb 97 7a e3 ad 2a
u32  n_pre        4   at offset 8: 0,1,2,3 or 4
<pre block>           (see §4 — not fully explained)
u32  n_legs       4
n_legs × leg          leg = u8 venue | u8 op | u8 has_amount | u64 amount_in (only when has_amount == 1)
u64  quoted_out   8   always at len-13
u16               2   0000 in 358/358
u8                1   00/01/02/03  (not explained)
u16               2   0000 in 358/358
```

Validation: for every one of the **358** rows there is **exactly one** offset at which this leg
block parses and lands precisely on `len-13` (`an6.py`; candidate-parse count = 1 for 358/358).
That is the evidence the leg block is real and not a coincidence of masks.

Leg vocabulary seen (n = 439 legs):

| venue:op | n | what the transaction's CPIs and logs show |
|---|---|---|
| `05:18` | 209 | pump.fun bonding curve **buy** (`buy_exact_quote_in`), `is_buy=1` on 209/209 |
| `05:17` | 142 | pump.fun bonding curve **sell** (`sell`), `is_buy=0` on 142/142 |
| `03:15` | 13 | PumpSwap `BuyExactQuoteIn` |
| `03:14` | 26 | PumpSwap, buy side (only inside the length-86 form) |
| `03:13` | 18 | PumpSwap `Sell` |
| `03:12` | 1 | PumpSwap, sell side |
| `00:07` | 29 | venue 0 — **not identified** |
| `01:10` | 1 | venue 1 — **not identified** |

Leg shapes by data length (each length has exactly one shape):

| len | legs | n | quote mint | side |
|---|---|---|---|---|
| 33 | `03 15 00` | 7 | — (no pump event) | PumpSwap buy |
| **51** | `05 17 01` | **121** | **SOL** | sell |
| **60** | `05 18 01` | **177** | **SOL** | buy |
| 63 | `05 17 01`, `00 07 00` | 1 | SOL | sell |
| 64 | `05 17 01`, `03 13 00` | 18 | `CB9dDufT…pump` | sell |
| 73 | `03 15 01`, `05 18 00` | 6 | `CB9dDufT…pump` | buy |
| 77 | `05 17 01`, `01 10 00`/`03 12 00`, `00 07 00` | 2 | `pumpCmXq…` / `CARDS…` | sell |
| 86 | `00 07 01`, `03 14 00`, `05 18 00` | 26 | `pumpCmXq…` (PUMP token) | buy |

**298 of 358 Routes (83.2%) are the two single-leg SOL forms.** The other 60 are token-quoted
(`CB9dDufT…pump`, `pumpCmXq…`, `CARDS…`) or PumpSwap-only.

## 2. The two SOL forms, byte by byte

Masks over every row of the class (`.` = varies, hex = identical in all rows):

**BUY — 60 bytes, 36 accounts, n = 177**
```
e517cb977ae3ad2a020000000100........000000000000000000000000000001000000051801........00000000............00000000010000
```
| off | size | field | evidence |
|---|---|---|---|
| 0 | 8 | disc | 177/177 |
| 8 | 4 | `n_pre` = 2 | 177/177 |
| 12–13 | 2 | `01 00` | 177/177 |
| **14** | **8** | **SOL in, fee-inclusive (lamports)** | see §3 |
| 22–31 | 10 | zero | 177/177 |
| 32 | 4 | `n_legs` = 1 | 177/177 |
| 36–38 | 3 | `05 18 01` = pump curve, buy, amount follows | 177/177 |
| **39** | **8** | same value as offset 14 | equal in **177/177** |
| 47 | 8 | min tokens out | ≤ tokens received 177/177; median 0.711× received — a slippage floor, not a size |
| 55–59 | 5 | `0000 01 0000` | 177/177 |

**SELL — 51 bytes, 33 accounts, n = 121**
```
e517cb977ae3ad2a01000000010000000000000000000001000000051701..............00........000000000000010000
```
(`.` marks a byte that varied; the constant `00` runs inside the two u64 fields are only their high
bytes — every amount observed was below 2^56 / 2^32.)
| off | size | field | evidence |
|---|---|---|---|
| 8 | 4 | `n_pre` = 1 | 121/121 |
| 12 | 1 | `01` | 121/121 |
| 13 | 8 | zero | 121/121 |
| 21–22 | 2 | zero | 121/121 |
| 23 | 4 | `n_legs` = 1 | 121/121 |
| 27–29 | 3 | `05 17 01` = pump curve, sell, amount follows | 121/121 |
| **30** | **8** | **tokens in, exact** | == `TradeEvent.token_amount` **121/121** |
| 38 | 8 | min SOL out | ≤ `quote_amount` 121/121; median 0.606× received |
| 46–50 | 5 | `0000 01 0000` | 121/121 |

Length-independent anchors that hold on both: `quoted_out` at `len-13`; the leg marker
immediately before the first amount; the trailing 5 bytes.

## 3. The size rule, and how exact it is

**Buy (len 60), n = 177.** The u64 at offset 14 (= offset 39) is the **fee-inclusive lamports the
user spends**, exactly:

> `data[14] == TradeEvent.quote_amount + TradeEvent.fee + TradeEvent.creator_fee` — **177 of 177**,
> no exceptions.

Equivalently `data[14] / quote_amount = 1.0125` with `(a − q)/a = 0.012346` on every row
(min = max), the same 95 + 30 bps split `padre_verified.json` measured on the old `a0bb` form. It is
an **exact, executed amount**, not an upper bound: the curve consumed all of it on 177/177.
Declared sizes: min 0.00495 SOL, median 0.100 SOL, max 2.50 SOL; the modes are round numbers
(0.1 SOL ×37, 0.005 ×35, 0.5 ×12).

**Sell (len 51), n = 121.** The u64 at offset 30 is the **exact token amount sold**
(== `TradeEvent.token_amount` 121/121). The SOL received is *not* in the data; only a floor
(offset 38, median 61% of what came back), so a sell's SOL size must come from the curve state, as
for every other terminal.

**`min_tokens_out` / `min_sol_out` are useless as a size**: 71% and 61% of the realised amount at
the median. Do not use either as a bound on the trade.

**No SOL size exists in the multi-leg forms** (64, 73, 77, 86; n = 52). There the pump leg carries
`has_amount = 0` — its input is the *output of the previous leg*, computed on-chain — and the one
amount in the data is denominated in the first leg's input mint, which is a token
(`CB9dDufT…pump`, `pumpCmXq…`), not SOL. This is not a parsing gap: the transaction does not
contain the number. Those rows are also non-SOL-quoted and must be discarded for that reason alone.

## 4. What the grammar does not explain

- **The pre block** (offset 12 up to `n_legs`). Its first u64 duplicates the buy amount (177/177)
  and is zero on sells (121/121); `n_pre` runs 0,1,2,3,4 and the block is 10 bytes per unit in the
  60/86 forms but needs one extra byte in the 33/51 forms. A single Anchor type that fits all five
  values is **[open]**. It is not needed: the leg block carries the amount.
- **The byte at `len-3`** (`00`/`01`/`02`/`03`). Correlates loosely with leg count but 63 (2 legs →
  `01`) breaks it. **[open]** — possibly `platform_fee_bps`.
- **Venues `00` and `01`, ops `07`, `10`, `12`, `14`.** 31 legs, no mapping established.
- Whether the constant bytes are constant in general or only over these 600 s.

## 5. Accounts — where everything sits

The mint, the bonding curve and the user are **all in the static keys**; only infrastructure is
ALT-loaded. Positions are per form (the account list is built per route shape).

**BUY (len 60), 36 accounts, n = 177 — every row identical:**

| index | account | static? |
|---|---|---|
| 0, 1 | user (== signer == fee payer, 177/177) | static |
| 2 | System | static |
| 3, 4, 5 | Token, Token-2022, ATA program | ALT |
| 7, 14, 35 | WSOL | ALT |
| **9 and 13** | **coin mint** | **static** |
| **10** | **pump.fun program** | **ALT** |
| **11** | **bonding curve** (verified: `find_program_address(["bonding-curve", mint], pump)` lands on index 11 in 177/177) | **static** |
| 12 | pump global `4wTV1Ymi…` | ALT |

**SELL (len 51), 33 accounts, n = 121 — every row identical:**

| index | account | static? |
|---|---|---|
| 0, 1 | user (== signer == fee payer, 121/121) | static |
| 2 | System | static |
| 7, 12, 32 | WSOL | ALT |
| **8** | **pump.fun program** | **ALT** |
| **9** | **bonding curve** (PDA check, 121/121) | **static** |
| **11** | **coin mint** | **static** |

Two consequences for `docs/DECISIONS.md` 46 / `lookup_tables.md`:

1. **`lookup_tables.md` §6 item 7 is now closed**: the bonding curve does **not** sit in Padre's
   table — it is static in 298 of 298 SOL-form Routes.
2. **`lookup_tables.md` §3's corollary "re-decoding Padre's `Route` alone recovers nothing" is
   wrong for these two forms.** The venue is named by the leg byte `05`, and the mint, the curve
   and the user are all static, so a decoded `Route` yields a complete trigger with **no ALT
   resolution at all**. The ALT cache is still wanted for tier 1 and for the other terminals; it is
   not a prerequisite for Padre's SOL forms.
   The safe, ALT-free venue check is **structural, not trusting**: take the mint at index 9 (buy) /
   11 (sell), derive the pump.fun bonding-curve PDA, and require it at index 11 (buy) / 9 (sell).
   That binds the coin to pump.fun without reading the table and without believing Padre's own
   venue byte. It held on 298 of 298.

## 6. Side

`venue:op` of the pump leg: `05:18` → buy (209/209 `is_buy = 1`), `05:17` → sell
(142/142 `is_buy = 0`). No side byte elsewhere, no account-arrangement rule needed. For the two SOL
forms the op sits at a fixed offset (37 on the 60-byte buy, 28 on the 51-byte sell) and the data
length alone already separates them (60 ⇒ buy, 51 ⇒ sell, 298/298).

## 7. What this is worth, and what it is not

The 67 discarded listed-wallet Padre transactions of `DECISIONS.md` 45 reproduce exactly from the
follow list (`bot/data/follow_list.json`, 495 addresses): **60 → 35, 51 → 5, 86 → 26, 77 → 1 = 67**,
and by side 61 buys + 6 sells — the same split `lookup_tables.md` §3 reports.

But:

- **Only 40 of the 67 are SOL-denominated pump.fun trades** (35 buys, 5 sells). The other 27 are
  quoted in the PUMP token or `CARDS…`; they carry no SOL amount and must be discarded whatever we
  decode. The "60 or 86 bytes" of `DECISIONS.md` 45 is exactly this split: 60 = SOL buy,
  86 = PUMP-token-quoted buy.
- **The 67 come from 3 wallets.** `2J2rtMBR…` (35 buys + 3 sells), `5htGpHK2…` (2 sells),
  `CzsxDQz6…` (26 + 1, all PUMP-quoted). All 35 listed buys are the *same* size, 0.005 SOL, from
  one wallet. Any restatement of "402 lost buys/hour" or "11.9% of hot buys at +16.2%" as recovered
  edge rests on that; it is one wallet's repeated 0.005 SOL clip in a ten-minute window, not a
  measured edge. **Do not size on it.**
- The size and side rules themselves are *not* thin: they are derived from **177 buys across 67
  distinct wallets and 36 mints**, and **121 sells across 80 wallets and 39 mints** — the whole
  Padre flow, not the listed subset.
- The length-86 form (the one `DECISIONS.md` 45 names beside 60) is **1 wallet, 1 mint, 26 rows**.
  Nothing about it should be generalised.

## 8. Recommended rule (for whoever owns `tier2.rs`)

Accept only the two proven forms; discard the rest with a counter.

```
program == PADRE && data[0..8] == e517cb977ae3ad2a
  len == 60 && data[36..39] == 05 18 01  -> BUY  pump curve
        size  = u64 le at 14   (fee-inclusive lamports, exact; == u64 at 39)
        mint  = ta[9]  (== ta[13]),  curve = ta[11],  user = ta[0] (== ta[1])
  len == 51 && data[27..30] == 05 17 01  -> SELL pump curve
        size  = u64 le at 30   (exact tokens)
        mint  = ta[11], curve = ta[9],   user = ta[0]
  guard (both): bonding_curve_pda(mint) == curve, else Discard
  anything else (33/63/64/73/77/86 and any unseen length) -> Discard(Unknown), counted
```

Dedup stays `(fee payer, u16 nonce at ValidateNonce data[8..10])` — `padre_verified.json` [doc];
not re-measured here, because the recording only carries landed copies.

## 9. What would separate the rules that are still open

- **Is the buy size exact or a ceiling?** Exact on 177/177 here, but every one of those buys was
  fully absorbed by the curve. A buy that *cannot* be absorbed (a coin at the graduation boundary,
  or an exact-out leg) would separate "amount spent" from "amount offered". The transaction that
  settles it is a Route whose pump leg op is **neither `17` nor `18`** — the old form had a separate
  exact-out sell (`def8e0a674678e2f`), so an exact-out op almost certainly exists and we have not
  seen it. Until then: treat an unknown op as Discard, never as a buy.
- **Are the account positions a property of the form or of the leg list?** Both SOL forms have one
  leg. A single-leg `05 18 01` Route with a *different* account count than 36 (or `05 17 01` with
  ≠ 33) would show the positions move with something other than the leg shape. None occurred in 358.
  The PDA guard of §8 makes this failure safe rather than wrong.
- **Venue `00`/`01` and ops `07`/`10`/`12`/`14`.** A window containing a single-leg Route on those
  venues would name them; in 600 s they appeared only as non-amount legs beside a known one.

---

# Out-of-sample test — 2026-09-19, fresh RPC sample

**Verdict: every candidate rule of §6 and §8 held, with no violation, on a fresh sample that does
not touch the recording.** Side 365/365, size 365/365 exact, account positions 365/365, PDA guard
365/365. Three claims above are *corrected* (§B.4, §B.5, §B.6) and two open items are narrowed.

## A. What was fetched, and where from

| | |
|---|---|
| method | `getSignaturesForAddress(term9YPb…, limit 1000)` × 21 pages, then `getTransaction(encoding json, maxSupportedTransactionVersion 1, commitment confirmed)` |
| signatures seen | **21,000** (deduped), slots **448,362,007 – 448,380,249** |
| overlap with the recording (448,357,640–448,359,915) | **0 of 21,000** — the nearest sampled slot is **2,092 slots (~14 min) above** the recording's last |
| span | 18,243 slots ≈ 122 min, i.e. ~12× the recording's 600 s window |
| landed / failed | **8,403 landed, 12,597 failed (60.0%)** |
| transactions fetched | **780**, evenly spaced over the landed list in slot order (1 in 10.8), **0 fetch misses** |
| Routes in them | **526** (1 per transaction on 526, 0 on 254 — never 2) |
| carrying a pump.fun `TradeEvent` | **409** (365 SOL-quoted + 44 token-quoted) — above the 300 the plan asked for |
| **credits** | **801** (21 signature pages + 780 `getTransaction`) |

Scripts: `scratchpad/common.py` (base58, ed25519 PDA, `TradeEvent` decoder ported from
`scorer/src/decode.rs:1753`), `fetch_sigs.py`, `fetch_txs.py`, `analyse.py`, `analyse2.py`,
`analyse3.py`. The PDA code was checked first against two known pump.fun addresses it was not
fitted to: `["global"]` → `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` and `["mint-authority"]` →
`TSLvdd1pWpHVjahSpsvCXUbgwsL3JAcvokwaKt1eokM`.

Sample independence: the 365 SOL-form Routes come from **195 distinct wallets and 104 distinct
mints**; the busiest wallet is **9.9%** of them. This is not one wallet's repeated clip (contrast §7).

## B. Result of each candidate rule

### B.1 SIDE — **holds, 365 of 365**

`len == 60 && data[36..39] == 05 18 01` → BUY, `len == 51 && data[27..30] == 05 17 01` → SELL.

| form | n | transactions with exactly one pump `TradeEvent` | event `is_buy` as predicted |
|---|---|---|---|
| BUY (len 60) | 228 | 228/228 | **228/228 `is_buy = 1`** |
| SELL (len 51) | 137 | 137/137 | **137/137 `is_buy = 0`** |

There was exactly one pump event per SOL-form transaction, so the match was not a choice between
two directions. Across **all 526 Routes / 404 pump legs**, venue `05` carried **only** ops `18`
(247) and `17` (157) — no third pump op appeared in 122 minutes.

### B.2 SIZE — **holds, 365 of 365, exact, zero bound-only and zero violations**

| | n | EXACT | declared > executed (ceiling) | declared < executed (violation) |
|---|---|---|---|---|
| BUY `u64 LE @14` vs `sol_amount + fee + creator_fee` | 228 | **228** | 0 | 0 |
| SELL `u64 LE @30` vs `token_amount` | 137 | **137** | 0 | 0 |

- `data[39] == data[14]` on **228/228** (the pre-block copy).
- Sell pre-block `u64 @13 == 0` on **137/137**.
- Declared buy sizes: min **0.000327**, p10 0.010, **p50 0.100**, p90 1.013, max **3.00 SOL**
  (n = 228). Wider at both ends than the recording's 0.00495–2.50.
- `min_tokens_out @47 ≤ tokens received` **228/228**, median **0.775×** received.
  `min_sol_out @38 ≤ SOL received` **137/137**, median **0.604×** received. Confirms §3: both are
  slippage floors, **useless as a size**.

### B.3 ACCOUNTS — **holds, 365 of 365**

| check | BUY (n=228) | SELL (n=137) |
|---|---|---|
| account count (36 / 33) | 228/228 | 137/137 |
| `ta[0] == ta[1] == fee payer` | 228/228 | 137/137 |
| mint duplicated (`ta[9] == ta[13]`) | 228/228 | n/a (single index 11) |
| pump.fun program at `ta[10]` / `ta[8]` | 228/228 | 137/137 |
| **`bonding_curve_pda(mint)` at `ta[11]` / `ta[9]`** | **228/228** | **137/137** |
| `ta[0] == TradeEvent.user` | 228/228 | 137/137 |
| `TradeEvent.quote_mint` is SOL/WSOL | 228/228 | 137/137 |

The ALT-free trigger of §5 reproduces: mint, curve and user are static in **365/365**, so a decoded
`Route` is a complete trigger with no table resolution.

### B.4 CORRECTION — the buy is *not* a constant 1.0125× multiplier

§3 says `data[14] / quote_amount = 1.0125` with `min = max`. Out of sample the **additive** identity
`data[14] == sol_amount + fee + creator_fee` is exact on 228/228, but the **ratio is not constant**:
1.012500 on **224** rows and 1.012502–1.012505 on **4** — the two `floor()`s in pump's fee maths.
Fee rates were `(fee 95, creator 30, cashback 0) bps` on 228/228, so the deviation is rounding, not a
different coin.

**Consequence for the bot:** `data[14]` is the exact gross the user spends and may be used as the
size directly. Recovering the amount that reaches the curve by dividing by 1.0125 over-states it by
up to ~5 lamports; if that number is ever needed, invert with the fee formula, not the constant.
Creator-fee bps is a per-coin property and only one value occurred here — do not hard-code 125 bps.

### B.5 CORRECTION — "each length has exactly one shape" is **false**; length ≠ account layout

§1's table implies a length fixes the leg shape and §9 asks whether the account positions follow the
length. Out of sample, **length 33 alone carries four leg shapes and four account counts**:

| len | leg shape(s) | account counts |
|---|---|---|
| 33 | `03 15 0` (3), `06 0e 0` (63), `07 0c 0` (5), `0e 0b 0` (46) | 17 (46), 18 (5), 20 (63), 27 (3) |
| **51** | `05 17 1` only (137) | **33 on 137/137** |
| **60** | `05 18 1` (228) | **36 on 228/228** |
| 64 | `05 17 1` + `00 07 0`/`03 13 0`/`04 0d 0` | 44, 50, 56 |
| 73 | `03 15 1`/`00 07 1` + `05 18 0` | 47, 61 |
| 77 | `05 17 1` + `01 10 0`/`02 13 0`/`03 12 0` + `00 07 0` | 64, 66, 67 |
| 81 | `00 07 2` + `05 18 0` (new, see B.6) | 47 |
| 86 | `00 07 1` + `01 0f 0`/`01 10 0`/`02 11 0`/`02 14 0`/`03 14 0` + `05 18 0` | 66, 67, 68, 71 |

So the account list follows the **leg list**, not the data length — §9's second open item is now
answered, and answered the unfavourable way. **But the two shipped forms are unaffected**: len 60 →
36 accounts on 228/228 and len 51 → 33 accounts on 137/137, both single-leg, on top of the 177/121
of the recording. Combined evidence for the shipped account map is now **405 buys / 258 sells across
two disjoint windows**. The §8 PDA guard remains the thing that makes a future layout move a discard
rather than a wrong coin.

New venue:op pairs seen here and never in the recording: `06:0e` (63), `0e:0b` (46), `07:0c` (5),
`00:00` (5), `02:14` (3), `02:13`, `02:11`, `01:0f`, `04:0d`, `14:06` (1 each). Padre's venue table
is much larger than 600 s suggested — the "unknown venue → Discard" default of §8 is load-bearing.

New top-level Padre discriminators, none in the recording: `08076c730dcf1a10` (10),
`2b051ad08e548097` (4), `3dc40d633e0381c7` (3), `86ceda78ecc9b678` (2). Not decoded; none is a Route.

### B.6 CORRECTION — `has_amount` takes the value **2**, not only 0/1

§1's grammar (`u8 has_amount`, amount only when 1) fails outright on the 4 length-81 rows. They carry
`00 07 **02**` followed by **two** u64s, then `05 18 00`, e.g.

```
e517cb977ae3ad2a 03000000 <30-byte pre, n_pre=3> 02000000
  00 07 02  a520110000000000 f7b09e0000000000      <- venue 00, op 07, TWO amounts
  05 18 00                                          <- pump buy, amount from the previous leg
  09fbdea67f000000 0000 02 0000
```

With `has_amount ∈ {0,1,2}` the grammar parses **525 of 526 uniquely** and lands exactly on `len-13`
every time. The remaining row is a length-60 buy for which a spurious 6-leg parse also fits; the
**shipped fixed-offset rule picks the correct parse** (it passed every side, size, account and PDA
check). That is an argument for §8's fixed-offset test over a general grammar walk — do not replace
it with one.

Leg counts: `has_amount` = 0 on 181 legs, 1 on 404, 2 on 4.

### B.7 What the rule throws away — **no SOL-quoted pump.fun trade was lost**

The rule discarded **161 of 526 Routes**. Of those:

| | n | content |
|---|---|---|
| len 33 | 117 | **no pump.fun event at all** (other venues) — correctly dropped |
| len 64/73/77/81/86 | 44 | a pump.fun `TradeEvent`, **all token-quoted** |
| | **0** | a SOL-quoted pump.fun `TradeEvent` |

Quote mints on the 44: `EPjFWdd5Au…` (USDC, 10), `98kfF7rmsg…` (12), `XspzcW1PRt…` (7),
`CARDSccUMF…` (5), `SV151D5pjy…` (4), `pumpCmXqMf…` (2), 4 others (1 each). Every tail parsed
`Complete`, so none is a SOL trade hidden behind a failed tail.

**Recall of the §8 rule over SOL-quoted pump.fun Padre flow in this sample: 365 of 365 (100%),
false positives 0.**

### B.8 Trailing byte at `len-3`

It equals the (corrected) leg count on **409 of 526**; the 117 exceptions are all length-33 rows
(1 leg → byte `0`). Values: 0 (117), 1 (365 — every len-51 and len-60), 2 (24), 3 (20). Still
**[open]**, and still not needed.

## C. What this sample could **not** settle

- **Buy size: exact or ceiling?** Still open, and now on a much larger base: exact on **405 of 405**
  buys across two windows, but venue `05` showed only ops `17`/`18` in 404 legs over 122 minutes, so
  the separating exact-out Route still has not occurred. **This is the one rule that could ever
  over-state our size** (a partially-absorbed buy would declare more than it spent). Ship
  `data[14]`, keep §8's "unknown op → Discard", and let the position book flag any
  declared ≠ reconciled `TradeEvent` as an alarm rather than assuming it cannot happen.
- **Multicast dedup.** Not testable here either: the sample is 1 landed transaction in 10.8, so the
  780 `(fee payer, u16 nonce)` keys being 780 distinct is a property of the sampling, not evidence.
  `padre_verified.json` [doc] still stands unverified. Note the new, separate [measured] fact that
  **60.0% of Padre signatures fail (12,597 of 21,000)** — a rate close to the target wallet's 57.6%
  (`CLAUDE.md` §4), which is what a multicast fleet looks like from the outside.
- **Venues `00`,`01`,`02`,`04`,`06`,`07`,`0e`,`14`.** Still unmapped; more of them now, not fewer.

## D. Net effect on §8

The recommended rule is unchanged and is now supported by **663 SOL-form Routes across two disjoint
windows** (298 in the recording, 365 here). The three things to change are documentation, not code:
drop the "1.0125 constant" wording (B.4), drop "each length has one shape" (B.5), and widen
`has_amount` to `{0,1,2}` if a general grammar walk is ever built (B.6).

---

# The fee form — 2026-10-03 (Padre's platform fee on `Route`)

Source: `docs/review_2026-10-03/padre_drift/REPORT.md` §2–§3 (scripts and outputs in that folder: `census_*.txt`,
`fee_rule_today.txt`, `map_discards_today.txt`, `verify_fix.txt`). Population: every Padre `Route` in the frames of
`bot/out_tiers_smoke/run_1..8` (WS + decoded shreds, 2026-10-03 12:26–14:09Z; 2,371 distinct Padre transactions, 2,364 v1
and 7 v0, 0 parse failures in 2,414 rows) against the 2026-09-20 08:43–08:52Z and 2026-09-21 11:00–11:24Z recordings.
Every figure is `[measured]`. Decoder: `bot/src/detector/routers.rs::padre_route`, `tier2.rs` `PADRE_FEE_BPS` /
`PADRE_FEE_BLOCK`; tests `bot/tests/detector_route.rs` (`padre_route_fee_forms_decode_on_real_v1_bytes`,
`padre_route_fee_block_is_pinned`) on `bot/tests/fixtures/padre_route_fee_20261003.jsonl` (four real v1 transactions,
byte-exact).

## F.1 What changed

Padre began charging a **1% platform fee** on `Route`. Length, marker and pre-block are unchanged
(`u64@14 == u64@39` on 1,263/1,263 buys; `u64@13 == 0` on 1,030/1,030 sells). Two things moved, always together:

- the u16 LE at `len-5` — the field §1 recorded as `0000` on 358/358 — is the fee in basis points: `0x0064` = 100;
- a fee-charging Route carries **three more accounts**: buys 36 → 39, sells 33 → 36.

| sample | trailer `len-5..len` | fee_bps | accounts (buy / sell) |
|---|---|---|---|
| 2026-09-19 (this file, §1) | `0000 01 0000`, 358/358 | 0 | 36 / 33 |
| 2026-09-20 08:43–08:52Z | `0000 01 0000`, 314/314 | 0 | 36 / 33 |
| 2026-09-21 11:00–11:24Z | `0000 01 0000`, 1,945/1,945 | 0 | 36 / 33 |
| **2026-10-03 12:26–14:09Z** | `6400 01 0000` ×2,293; `0000 01 0000` ×19 | **100** / 0 | **39 / 36** and 36 / 33 |

The fee and the block go together on 2,293/2,293; none of the 19 fee-less Routes carries the block. The fee forms come
from 591 payers and 238 mints, the fee-less ones from 12 other payers, and no payer sent both: the fee is set per
account. All 40 multi-leg Routes of the day also read 100.

## F.2 The accounts

Positions `0..n-5` are identical to the fee-less list. The block is inserted before the old final WSOL:

| index | account | check |
|---|---|---|
| `ta[n-4]` | the fee wallet `J5XGHmzrRmnYWbmw45DbYkdZAU2bwERFZ11qCDXPvFB5`, writable | 2,293/2,293 — NOT pinned by the decoder (no rule reads it; a rotated wallet must not cause another outage) |
| `ta[n-3]` | WSOL | pinned when it resolves |
| `ta[n-2]` | the same index as `ta[6]` (the trader's temporary WSOL account) | pinned |
| `ta[n-1]` | WSOL | pinned when it resolves |

Every index the decoder reads (0, 1, 7, 8, 9, 11, 13) sits in front of the block. The lead's token account is still
`ta[8]` (buy) and `ta[13]` (sell): checked against the frames' token balances on 1,226/1,226 and 996/996. The curve PDA
of the mint is at the same index as before on 2,293/2,293.

## F.3 The size rule

Against each frame's own `TradeEvent` and lamport balances (landed WS copies):

| rule | holds |
|---|---|
| buy: `declared − ⌊declared · 100 / 10⁴⌋ == sol + fee + creator_fee` | **1,226 / 1,226** (rounding the cut UP: 1,176) |
| buy: the old rule `declared == sol + fee + creator_fee` | **0 / 1,226** |
| buy: fee wallet credit `== ⌊declared · 1%⌋` | 1,226 / 1,226 |
| sell: `u64@30 == token_amount` | 996 / 996 |
| sell: fee wallet credit `== ⌊(sol − fee − creator_fee) · 1%⌋` | 995 / 996 (the exception is a creator-fee-0 coin) |
| side, mint, user | 2,241 / 2,241 |

So the declared buy amount is now GROSS of Padre's cut, which leaves before the pump leg; the exact fee-inclusive
amount that reaches the curve is `declared − ⌊declared · bps / 10 000⌋`. A sell's token amount is untouched (the cut
comes off the SOL received). Worked example `5mrwnUMy…` (39 accounts): declared 29,562,500; cut 295,625 = the fee
wallet's credit; 29,266,875 = sol 28,905,555 + fee 274,603 + creator_fee 86,717.

## F.4 The rule as built

`fee_bps = u16 LE @ len-5`: **0** → the old count (36 / 33); **100** → the old count + 3 with the block's shape checked
(F.2); **any other rate** → `Discard(unknown)` (the size rule is verified at 100 only). A wrong count for the declared
fee stays `layout_drift`. Everything of §8 is kept: the two lengths and markers, the pre-block, the curve PDA derived
from the mint, the `ta[7]` WSOL cross-check, `ta[0] == ta[1]`, the dedup key before sizing. Buy size as F.3; sell size
`u64@30`.

Under the fixed rule (the Python mirror, `verify_fix.txt`): 314/314 SOL forms of 09-20 and 1,945/1,945 of 09-21 decode
as before; **2,312 of 2,312** of 10-03 decode (the old rule: 19 trades, 2,293 `layout_drift`), sizes exact on 1,237
buys and 1,004 sells; the bot's own 160 Padre rows of the day (117 signatures, 48 intents) become trades instead of 48
`layout_drift` discards and 112 duplicates of them.

## F.5 What it was not, and when

Not the v1 envelope: v1 Routes with the old counts decode end to end (4 buys, 8 sells; fixture records `buy_nofee_v1`,
`sell_nofee_v1`), the PDA sits at the same index in v1 on 1,263/1,263, and the bot counted `envelope_fail` 0 on 13,156 v1
frames in run_7. Padre's move from v0 (100% on 09-20/21) to v1 (99.7% on 10-03) happened in the same window and is
harmless. The change falls between 2026-09-21 16:35Z (the VPS smoke run: 35 Padre triggers) and 2026-10-03 12:26Z (the
first broken frame); nothing was recorded in between.

## F.6 Still open

- Creator-fee-0 coins: the fee-less buy field is a bound there (pump leaves 0.2963% of the input unspent, 9/9 on
  09-21 — the 6 `size_mismatch` of 1,915 in the shadow run); no such buy occurred among the fee forms.
- SOL-quoted multi-leg Routes stay undecoded: len 63 ×2 (pump sell + PumpSwap buy), len 71 ×3 on 10-03.
- A rate other than 0 or 100 has never been seen; it is discarded as `unknown` and the drift alarm's floor
  (`bot/src/drift.rs`, 2026-10-03) speaks after ten such discards if Padre stops decoding again.
