# R3 — How LaunchLab trades reach the chain

Raydium LaunchLab `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`.
Compiled 2026-09-11 from mainnet bytes only. Every discriminator, offset and account index below
was re-derived from transactions fetched in this session with
`getTransaction(encoding=json, maxSupportedTransactionVersion=0, commitment=confirmed)` and is
quoted with a signature. Anchor sighashes are checked against `sha256("global:<name>")[..8]`.
Where a claim could not be established from bytes it says **not established**.

Companion machine-readable file: `routing.json`.

---

## 0. The census

Two disjoint windows, taken by paging `getSignaturesForAddress(LanMV9s…)` and fetching every
successful signature:

| window | slots | UTC | signatures pulled | `err == null` | fetched | carried a trade ix |
|---|---|---|---|---|---|---|
| **A** | 446,060,801 – 446,061,726 | 2026-09-11 04:00:54 → 04:05:49 | 4,000 | 3,578 (89.5 %) | 2,600 | **2,592** |
| **B** | 445,984,819 – 445,985,156 | 2026-09-10 21:20:20 → 21:22:05 | 7,000 | 1,218 (17.4 %) | 1,200 | **1,026** + 174 `buy_exact_out` = 1,200 |

Total analysed: **3,792 successful transactions carrying a LaunchLab trade instruction**
(1,882 `buy_exact_in`, 1,747 `sell_exact_in`, 174 `buy_exact_out`, 0 `sell_exact_out`).
Window B is deliberately the window of the target's own trade
(`2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`,
slot 445,985,156) so the two windows bracket a quiet regime and a contention burst.

### Instruction set actually seen on the wire

| name | sighash | verified | len | accts | count |
|---|---|---|---|---|---|
| `buy_exact_in` | `faea0d7bd59c13ec` | = `sha256("global:buy_exact_in")[..8]` | 32 | 18 | 1,882 |
| `sell_exact_in` | `9527de9bd37c981a` | = `sha256("global:sell_exact_in")[..8]` | 32 | 18 | 1,747 |
| `buy_exact_out` | `18d3742869039938` | = `sha256("global:buy_exact_out")[..8]` | 32 | 18 | 174 |
| `migrate_to_cpswap` | `885cc8671cda908c` | = `sha256("global:migrate_to_cpswap")[..8]` | — | — | 1 |
| `initialize_with_token_2022` | `25be7ede2c9aab11` | = `sha256("global:initialize_with_token_2022")[..8]` | 160–174 | 16 | 30 |
| `claim_platform_fee_from_vault` | `75f1c6a8f8da501d` | = `sha256("global:claim_platform_fee_from_vault")[..8]` | 8 | 9 | 5 |
| anchor event self-CPI | `e445a52e51cb9a1d` | — | 155 / 253–267 | 1 | 3,811 |

**`buy_exact_in` / `sell_exact_in` args re-confirmed**: `u64 amount_in @8`, `u64 minimum_amount_out @16`,
`u64 share_fee_rate @24`. The earlier decoding is correct.

**`buy_exact_out` is new to our decoding** and is an *exact-out* call:
`u64 amount_out @8`, `u64 maximum_amount_in @16`, `u64 share_fee_rate @24 (0 on 174/174)`.
Evidence `211SWR2LrCPgNB9rcGgzZCp4Y8qERxvwRjPYyeowWFZQ6qu77oVe5JGM4FajtCZanPSbfii4aWL4q96jFWNh4i9Y`:
data `18d3742869039938 eb368e5800000000 780c000000000000 0000000000000000`
→ `amount_out = 1,485,715,179`, and the user's base token account gains **exactly 1,485,715,179**
(6 of 6 samples match; the quote actually spent is ~91 % of `maximum_amount_in`).
A decoder that assumes `amount_in @8` reads a **base-token** figure as a **quote** figure on these.

---

## 1. Top level vs inner, by top-level program

Classification: a transaction is attributed to the program of the **top-level instruction under
which the LaunchLab trade instruction executes**; `TOPLEVEL` means LaunchLab itself is the
top-level program.

| rank | top-level program | n | combined | window A | window B | buys | sells | uses an ALT |
|---|---|---|---|---|---|---|---|---|
| 1 | `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` — **Axiom** | 1,782 | **46.99 %** | 46.64 % | 47.75 % | 924 | 858 | 1,782 / 1,782 |
| 2 | *(none)* — **top-level LaunchLab** | 590 | **15.56 %** | 9.18 % | 29.33 % | 113 + 174 exact-out | 303 | 200 / 590 |
| 3 | `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` — **Jupiter v6** | 579 | **15.27 %** | 18.21 % | 8.92 % | 298 | 281 | 525 / 579 |
| 4 | `DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH` — **DFlow** | 303 | **7.99 %** | 10.42 % | 2.75 % | 181 | 122 | 303 / 303 |
| 5 | `GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1` — **GMGN** | 195 | **5.14 %** | 5.79 % | 3.75 % | 103 | 92 | 195 / 195 |
| 6 | `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` — **Padre** | 113 | **2.98 %** | 2.62 % | 3.75 % | 113 | 0 | 113 / 113 |
| 7 | `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` — name **not established** | 101 | **2.66 %** | 3.67 % | 0.50 % | 59 | 42 | 101 / 101 |
| 8 | `G7MVcM9YzGxrmLtmobUgyt8A6WhQ2dgQX3aSJcPejdEp` — **not established** | 17 | 0.45 % | 0.58 % | 0.17 % | 6 | 11 | 17 |
| 9 | `BhXyRawr5GikuipLCCAQw61kKEvjUzTDbNfiTbFaUP9Z` — **not established** | 16 | 0.42 % | 0 % | 1.33 % | 10 | 6 | 16 |
| 10 | `J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd` — **not established** | 15 | 0.40 % | 0.46 % | 0.25 % | 15 | 0 | 15 |
| 11 | `MaestroAAe9ge5HTc64VbBQZ6fP77pwvrhM8i1XWSAx` — **Maestro** | 13 | 0.34 % | 0.50 % | 0 % | 8 | 5 | 13 |
| 12 | `DDDDUigGhUBq9LGJFEsbNckwuQiYJY6y5kFXF5tbpL9Z` — **not established** | 12 | 0.32 % | 0.39 % | 0.17 % | 6 | 6 | 12 |
| 13 | `b1oomGGqPKGD6errbyfbVMBuzSC8WtAAYo8MwNafWW1` — **Bloom** | 9 | 0.24 % | 0.35 % | 0 % | 9 | 0 | 9 |
| 14 | `DJtncJgdXjcbbYHgN2fXN6DzEFzrW7Zf5Qi7SDgv1wbW` — **not established** | 9 | 0.24 % | 0.19 % | 0.33 % | 2 | 7 | 9 |
| 15 | `4KRSet9YXoCKDamKQfoTc4MsnPU4w847KhPoYBcrRooY` — **not established** | 9 | 0.24 % | 0 % | 0.75 % | 9 | 0 | 9 |
| 16 | `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` — **the target's own router** | 7 | 0.18 % | 0.27 % | 0 % | 0 | 7 | 0 |
| 17 | `AveaiuA1emN71q9mS2QQ9BEWNAAHmp8sHSvwLFHQjufM` | 6 | 0.16 % | | | 4 | 2 | 6 |
| 18 | `routeUGWgWzqBWFcrCfv8tritsqukccJPu3q5GPP3xS` | 5 | 0.13 % | | | 4 | 1 | 5 |
| 19 | `4jKaNVZiHKDskK5Eqc6g2CWhk4s4hp8YuW1xwLf8PYJp` | 4 | 0.11 % | | | 2 | 2 | 4 |
| 20 | `3CSRQSomjeEdimgg2jZxWLaq53drtzVnu25PTBpL2rhi` | 3 | 0.08 % | | | 3 | 0 | 3 |
| 21–24 | `7obtMdiXQaLCao2mCRzsanxRusUH8QAz8eT5PJyUTHFQ`, `B3111yJCeHBcA1bizdJjUFPALfhAfSRnAbJzGUtnt56A`, `7UkjsRbLRbEbSZpVZTYQxDnByNe9ycgv5QxNGPp3TgYP`, `BBRouter1cVunVXvkcqeKkZQcBK7ruan37PPm3xzWaXD` | 1 each | 0.03 % | | | | | |

**Headline: 84.4 % of LaunchLab trades are an inner instruction under a router; only 15.6 % are
top-level.** A pre-confirmation listener keyed on `accountInclude = [LanMV9s]` still sees all of
them (the program id is in the account key list either way), but a decoder keyed on *top-level
program == LaunchLab* would see one trade in six.

The top-level share is regime-dependent: 9.2 % in the quiet window, 29.3 % in the burst, because
the burst is snipers and copy-bots firing raw `buy_exact_in` / `buy_exact_out` at a hot pool.

Nesting depth: 2,359 of 2,360 inner LaunchLab trade instructions in window A are at
`stackHeight = 2` (direct CPI from the top-level router); one is at 3.

### Routers that are NOT on LaunchLab

Scanned all 3,800 census transactions for these program ids anywhere in the account key list
(static or ALT-loaded) — **zero occurrences of each**:

* OKX DEX router `6m2CDdhRgxpH4WjvdzxAYbGxwdGUz5MziiL5jek2kBma` (and `okxDEXFcjcuFKFNgtcH1Cs9tA6EyTMQ5yYVPMGSFmTV`)
* pump.fun mobile proxy `6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB`
* the target's other router `3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA`
* pump Mayhem `MAyhSmzXzV1pTf7LsNkrNwkWKTo4ougAJ1PPg47MD4e`
* Photon `BSfD6SHZigAfDWSjzD5Q41jw8LmKwtmjskPH9XW1mrRW`, Trojan `AKbotMAGJmYPwV8z55Lqiqgijt2KcjLeFGue5sw1noHM`, BullX `H9JwZmZqD7kbv931FLcJCWmdqvKeUasjggGKPtK7TYHR`

All seven of those **do** appear on pump.fun in the same period (see §5), so their absence on
LaunchLab is a real routing fact, not a sampling artefact. `3hGfV` handles the target's pump
book; only `GsaJ3` reaches LaunchLab.

### The failed traffic — what a pre-confirmation feed actually carries

`transactionSubscribe` with `failed:false` hides this, but a shred/`processed` feed does not.
Fetching the failures in both windows:

* **Window A** (422 failures / 4,000 signatures, 10.6 %): 129 top-level LaunchLab, 53 Axiom,
  24 Jupiter, and 184 that never reach a LaunchLab instruction at all.
* **Window B** (1,500 failures sampled of 5,782, ≥ 82 % failure rate): **1,229 are
  `EZjW2mg3yjQ8Xv6SQp4U3jn7HRbM9Y3NBTzPgh32komh` aborting with `Custom(7)` before any CPI**
  (e.g. `36jjugFbj2ncBTmxqzBt3JJQSPtpCvsk8KtXWfuEeaXnvUF4tZKLzzbkGvWJQyf57rAwhExZqxoqCQHiEC5na31D`,
  top-level programs `ComputeBudget, ComputeBudget, EZjW2m…`), and 208 are
  `3pKoJtQNiAfmZdxQ2iVNDwcmwVPUa9uN5HM6HzpywDcQ` aborting with `Custom(3)` at its own
  instruction before the LaunchLab leg
  (`4iSuB4PGVRPBH7syvvoyZ4xyZJCsGmNUTi6skveESn4nkKbjnjGrfz7dkkYeuyAQH7RpoqD3ikai3N3LboA6qdJn`,
  programs `ComputeBudget, ComputeBudget, 3pKoJt…, whirLbMi…, LanMV9s…, System`).
  Both are atomic-arb bots that list the LaunchLab program (via ALT) and bail on no-profit.
  They are **not trades** and must be dropped before they reach the scorer.
  Genuine failed LaunchLab trades in window B: 217 top-level + 2 Jupiter.

---

## 2. The terminals

### 2.1 Axiom — `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` — 46.99 %

Axiom reaches LaunchLab through the same `0x00` multi-hop swap instruction we already decoded.
The only new fact is the **hop id**.

* **LaunchLab hop id = `0x07`.** Verified on 1,782 / 1,782: every route byte string that produces
  a LaunchLab CPI contains `07`, and `accounts[5]` (the first hop's program) is
  `LanMV9s…` exactly on the routes whose first byte is `07`.
* Instruction layout unchanged: `00 | u64 p1 @1 | u64 p2 @9 | u8 is_sell @17 | u8 n @18 | u8[n] route @19 | … | u8 cfg_a @len-2 | u8 cfg_b @len-1`.
* **`is_sell = data[17]` is an exact side oracle**: `1` ⇔ `sell_exact_in`, `0` ⇔ `buy_exact_in`, 1,782 / 1,782.

Route census (window A, 1,209 Axiom LaunchLab transactions):

| route bytes | is_sell | n | `accounts[5]` | `p1 == inner amount_in` |
|---|---|---|---|---|
| `07 0e 0e 0d 00` | 1 | 317 | `LanMV9s…` | 314 / 317 |
| `0d 0e 0e 07 00` | 0 | 296 | `675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8` (Raydium v4) | 0 / 296 |
| `0d 0a 0a 00` | 0 | 152 | Raydium v4 | 0 / 152 |
| `07 0e 0d 00` | 1 | 89 | `LanMV9s…` | 82 / 89 |
| `07 0a 08 00` | 1 | 82 | `LanMV9s…` | 82 / 82 |
| `0c 07 00` | 0 | 52 | `whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc` (Orca) | 0 / 52 |
| `07 1f 00` | 1 | 23 | `LanMV9s…` | 23 / 23 |
| `07 0c 07` | 1 | 22 | `LanMV9s…` | 22 / 22 |
| `1f 07 00` | 0 | 14 | `pAMMBay6…` | 0 / 14 |
| `07 00` | 1 | 4 | `LanMV9s…` | 4 / 4 |

**The structural rule that decides everything below: on a SELL the LaunchLab hop is always
FIRST; on a BUY it is always LAST.** The user sells the coin into the curve for the quote asset
and the remaining hops convert quote → SOL; on a buy the earlier hops convert SOL → quote and
the LaunchLab hop consumes whatever they produced.

**Account block.** Axiom lays out, per hop, `[hop program id][the venue's full account list]`.
For LaunchLab the block is the 18 accounts verbatim and the program id also reappears as the
block's own `program` slot, so the block is found by: *the index `q` where `account_keys[ta[q]] ==
LanMV9s` and `ta[q+15]` is the same key*. Verified contiguous on 1,209 / 1,209 with offsets
`q+1 … q+18`, so

```
pool_state  = ta[q+5]      base_mint = ta[q+10]     quote_mint = ta[q+11]
user_base   = ta[q+6]      user_quote = ta[q+7]     base_vault = ta[q+8]   quote_vault = ta[q+9]
```

Worked sell — `AZYUabsaZQtWvMqeZqsK193ZKVAGXH7viUSha6Js17V49QbPj1XMT8cDviTM6tSCLmed4m86ck3xZ6SaY8592tq`
(slot 446,061,707), data `00 fd1c00221c110000 03a8ff4c00000000 01 05 07 0e 0e 0d 00 32 00`,
89 accounts, `q = 5`, pool `kX15MN7oqp9sfdyXLpMXV8DUrSqUBvzAbSZ6iRTosWt` at `ta[10]`,
base `7Pdoa2kgTsLZjH58QWbR245txK3iyA2a7kAwoN68SXHr` at `ta[15]`,
quote `6GmAFSYs4gk3FDao5FzzySQpPZaWsa4rUJHacpMpUNgx` (STONK) at `ta[16]`;
inner `sell_exact_in amount_in = 18,812,527,189,245 = p1`.

Worked buy — `5dZXthXkedM7oqRsfWXZbPNbjK849ELVYXwDyFjqpoLBVD4W5K8xayh9L9zMMCJGvbMbhEorDSLubqdKs5TpYNqq`
(slot 446,061,726), data `00 aaafa40000000000 00a8e799010c0000 00 05 0d 0e 0e 07 00 32 00`,
88 accounts, `q = 60`, pool at `ta[65]`, base at `ta[70]`, quote at `ta[71]`;
`p1 = 10,792,874` lamports of SOL, inner `buy_exact_in amount_in = 3,850,562,716` STONK units —
`p1` is the **SOL** budget, not the quote amount.

### 2.2 Top-level LaunchLab — 15.56 %

Nothing to route. 32-byte data, 18 accounts in IDL order, so
`pool = accounts[4]`, `base = accounts[9]`, `quote = accounts[10]`, `user = accounts[0]`,
`amount @8`, `min/max @16`, `share_fee_rate @24`.
Example sell `2igZnoZaB1g9K4ecYAhJVT9Qx3oYhYYKdAXE1my3qtHgZvo91VT71L6nNC38ypPFyDQ4KkMHb4zwR1y9si3s4rmT`
(`9527de9bd37c981a 083ac4c0b8000000 7e45576c05000000 0000000000000000`).

### 2.3 Jupiter v6 — `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` — 15.27 %

Two instructions:

| sighash | verified | n | data len |
|---|---|---|---|
| `bb64facc31c4af14` | = `sha256("global:route_v2")[..8]` | 490 | 43–114, mode 52 |
| `e517cb977ae3ad2a` | = `sha256("global:route")[..8]` | 89 | 43–54 |

* **`route_v2`**: `u64 in_amount @8`. On sells `in_amount == inner amount_in` on **201 / 202**;
  on buys it is the *input* of the first hop (SOL/wSOL), matching the LaunchLab leg only 1 / 288.
* **`route_v2` side oracle**: `ta[4]` is the destination mint. `ta[4] == base_mint` ⇔ buy
  (288 / 288); on sells `ta[4]` is never the base mint (202 / 202; it is wSOL on 164 and the
  quote mint on 4).
* **`route`**: `in_amount` sits after the `Vec<RoutePlanStep>`, so its offset is data-dependent —
  observed 24 (3 simple steps, len 43), 28 (4 steps, len 47), 30, 33. The route plan must be
  parsed; a fixed offset is wrong.
* **Account block**: same `q` rule as Axiom (`LanMV9s` appears at `q` and `q+15`, 579 / 579),
  and `ta[q+1 … q+15]` equals LaunchLab accounts 0…14 exactly; only the last three slots
  (`system`, `platform_fee_vault`, `creator_fee_vault`) sit at `q+17 / q+18 / q+19` instead of
  `q+16 / q+17 / q+18`. `pool = ta[q+5]`, `base = ta[q+10]`, `quote = ta[q+11]` on 579 / 579.

Examples: buy `4GFaXDcPtPzqda2QY5gRK6d9pP2bConNJY8cMQvjNzsxt6fgZaaPMyxC9coXik8pySr9RsiFHzaEKxhRj5r2EnqQ`
(`bb64facc31c4af14 40420f0000000000 c8cdbcc20d000000 d007 00 00 …`, 46 accounts);
sell `67KKBvmqMpqz2SuE4ZZD7J8iXRKfjXhBfvWNFod9kBdATVGW4zAEJybsvhNitXzQzEJdsxbrZxd6ZtRSESRFBDhT`
(`bb64facc31c4af14 44999685fd020000 …`, `in_amount = 3,287,891,220,804` = the inner
`sell_exact_in amount_in`).

### 2.4 DFlow — `DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH` — 7.99 %

| sighash | verified | n |
|---|---|---|
| `f8c69e91e17587c8` | = `sha256("global:swap")[..8]` | 280 |
| `414b3f4ceb5b5b88` | = `sha256("global:swap2")[..8]` | 18 |
| `a8ac184dc59c8765`, `5f7bd5f67a0156e7` | **not established** | 3 |

* **Account block**: `LanMV9s` appears **once** in `ta` (303 / 303), at `q`, and
  `pool = ta[q+5]`, `base = ta[q+10]`, `quote = ta[q+11]`, `event_authority = ta[q+12]`,
  `platform_fee_vault = ta[q+13]`, `creator_fee_vault = ta[q+14]` — all 303 / 303.
  `user_base_ata` / `user_quote_ata` swap places between `q+6` and `q+7` by side
  (buy: base at `q+7`, quote at `q+6`; sell: base at `q+6`, quote at `q+7`), which is itself a
  side oracle but needs the ATA identities, which are not in the raw bytes.
* **Size**: the `swap` payload is a serialized route plan with an embedded 32-byte blob; the
  amount's offset moves with the plan (observed 90–136). **Not extractable at a fixed offset.**
  Examples: buy `5PjdHkbBewgYJkthx9j9JtiHQanRJCPkcmoXW4ykEApc4idq8Lm2GGHzun8Y2qF9gbX7bTnXkaqHJ3UVFemKqzjY`
  (124 B), sell `3TDU52N7BSDXyMoNJNmwFV3kXfMvpCjxWXbe1APFCfteGomRxErKaJ3xDVN29YG8Ga7FhCYPz4kCA1carCkVm9Eu`
  (124 B, `amount_in` at offset 92 in that particular plan).
* **Side**: no fixed-offset byte and no fixed account index found. **Not established** without
  parsing DFlow's plan encoding.

### 2.5 GMGN — `GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1` — 5.14 %

* One instruction, `f8c69e91e17587c8` (`sha256("global:swap")[..8]`), 72 B (141) or 82 B (9),
  34–59 accounts.
* **Account block**: `LanMV9s` once, at `q`; `authority = ta[q+4]`, `global_config = ta[q+5]`,
  `platform_config = ta[q+6]`, **`pool_state = ta[q+7]`**, `base_vault = ta[q+8]`,
  `quote_vault = ta[q+9]`, **`base_mint = ta[q+10]`, `quote_mint = ta[q+11]`**,
  `event_authority = ta[q+14]`, all 195 / 195. Note the block is *not* contiguous with the LL
  order: the user ATAs are at `q+3` / `q+2`.
* **Side oracle (fixed account index)**: `ta[3] == base_mint` ⇔ buy (77 / 77);
  `ta[1] == base_mint` ⇔ sell (73 / 73).
* **Size, sells**: `u64 @8` == inner `amount_in` on **92 / 92** (also echoed at `@36`).
  Example `4Zs7rb9J7GHRQ1j72esAvxuiyYStLmUZ7kjYpY3TSNNmJnLBDurDdAZfCNu57KdWW2ykFnWpGm1d3jM4Pjip3Lqc`,
  data `f8c69e91e17587c8 9959e120f6020000 d6f9fc0c00000000 af7b170900000000 01000000 9959e120f6020000 …`
  → `3,256,136,849,817` = `sell_exact_in.amount_in`.
* **Size, buys**: `u64 @8` is the SOL leg, not the LaunchLab leg (0 / 103 match).
  Example `xxtZzDs4ht1BQvSdgoFJgBCkP7LTaLUMYrdTVtFXbiJEDoN2J9togSbfo3ZBAsmpNEVccPqUt3APxK8TdPEYNCf`
  (`@8 = 18,000,000` lamports; inner `amount_in = 6,492,802,535` quote units).

### 2.6 Padre — `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` — 2.98 %

Padre **does** route to LaunchLab, buys only in the census (113 / 113 `buy_exact_in`, 0 sells).
The instruction is **new since `padre_verified.json`**:

* sighash `e517cb977ae3ad2a` = `sha256("global:route")[..8]` (same name as Jupiter's, different
  program), **33 bytes, 20 accounts**, 113 / 113.
* Byte census over all 113: bytes 0–19 are **constant**
  `e517cb977ae3ad2a 00000000 00 01000000 06 0e 00`; bytes 20–27 are a varying `u64`;
  bytes 28–32 are always zero. The `u64 @20` is Padre's own **min-base-out floor**, enforced
  after the CPI — the inner `minimum_amount_out` is 0 on 113 / 113.
* **The quote amount is not in this instruction.** Padre puts the SOL → quote hop in a *separate
  top-level instruction*, `RouteOpen` `49f2ace29e1c9a3f`, which CPIs the venue itself.
  Worked example `3r3qzqvyEZSS9MaupV4wqCC3HTDJhg2TkaTutkWtkC9nEXhTzKp7PDCeVxBrPphcaGhWfpcgH528HUb6Wip1usb7`
  (slot 446,061,725), template `ComputeBudget ×2 | ValidateNonce | RouteOpen | route | RouteClose | System ×2`:
  `RouteOpen` data
  `49f2ace29e1c9a3f 03000000 00 8093dc1400000000 01 07000000 "pdr-flr" … 8093dc1400000000 ec35bb461c000000`
  wraps **350,000,000 lamports** and CPIs Meteora DLMM `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo`
  with `414b3f4ceb5b5b88 | 8093dc1400000000 (350,000,000 in) | ec35bb461c000000 (min out)`,
  producing **126,248,938,190** STONK units, which is exactly the `buy_exact_in.amount_in`
  in the next top-level instruction.
* **Account map** (20 accounts, `LanMV9s` at `q = 6`, 113 / 113):
  `pool = ta[q+1]`, `global_config = ta[q+2]`, `platform_config = ta[q+3]`,
  `user_quote_ata = ta[q+4]`, `user_base_ata = ta[q+5]`, `base_vault = ta[q+6]`,
  `quote_vault = ta[q+7]`, **`base_mint = ta[q+8]`, `quote_mint = ta[q+9]`**,
  `authority = ta[q+10]`, `event_authority = ta[q+11]`,
  `platform_fee_vault = ta[q+12]`, `creator_fee_vault = ta[q+13]`; `payer = ta[0]`.
  In absolute terms: pool 7, base 14, quote 15.
* Dedup: `ValidateNonce` `de44ee3bb9b63f88` is still present and still the multicast dedup key.

### 2.7 `proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u` — 2.66 % — previously undecoded

Identity **not established** (no on-chain name; the vanity prefix is not evidence).
Decoded far enough to get mint, side and size:

* Two sighashes: `aa2955b184501f35` (85, names **not established**) and `bbc9d433109bec3c` (10).
  Data length 57–164, 63–101 accounts.
* **Account block**, `LanMV9s` once at `q`, 93 / 93: `user_quote_ata = ta[q+2]`,
  `user_base_ata = ta[q+3]`, `authority = ta[q+4]`, `global_config = ta[q+5]`,
  `platform_config = ta[q+6]`, **`pool_state = ta[q+7]`**, `base_vault = ta[q+8]`,
  `quote_vault = ta[q+9]`, **`base_mint = ta[q+10]`, `quote_mint = ta[q+11]`**,
  `base_token_program = ta[q+12]`, `quote_token_program = ta[q+13]`, `system = ta[q+14]`,
  `platform_fee_vault = ta[q+15]`, `creator_fee_vault = ta[q+16]`, `event_authority = ta[q+17]`.
* **Side oracle**: `ta[4] == base_mint` ⇔ buy (51 / 51); `ta[3] == base_mint` ⇔ sell (37 / 37).
* **Size, sells**: `u64 @16` == inner `amount_in` on **40 / 40**. Example
  `jynZ72iWH9GGLMqjN7B6499QH4YTZ2EmjevDodsgFQ4kQPTAuuxUtSrugJY9vNjn8UUxgBDYKcJYXYngBXnBoLc`,
  `aa2955b184501f35 58beb73b00000000 6985a8dcbb190000 81cabf0800000000 …` →
  `@16 = 28,294,651,610,473` = `sell_exact_in.amount_in`; `@8 = 1,001,357,656` is a slot/deadline-like
  field, **not established**.
* **Size, buys**: not in the data (LaunchLab is the last hop). **Could not be extracted.**
* **Also could not be extracted**: instruction names, the meaning of `@8`, and the min-out floor
  (no offset matched the inner `minimum_amount_out` consistently).

### 2.8 The target's own routers

* **`GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` opcode `0x0c`** — 7 in the census, all sells.
  Data is 9 bytes `0c | u64 tokens_to_keep @1`, 18 accounts which are the LaunchLab account list
  **verbatim in IDL order** (`pool = ta[4]`, `base = ta[9]`, `quote = ta[10]`, `LanMV9s = ta[14]`,
  7 / 7), no ALT at all. Example
  `322UNCbszbsUQe8UtMrVJgSiHbtA82ZhtYivLopkjEUimkExpKaxpCa3hEyPVVqT2mHvATAgRHahScJSd4C9zGuQ`
  (`0c 0000000000000000`, inner `sell_exact_in amount_in = 20,666,460,040,364`).
  **The size is not in the instruction**: the router reads the token balance on chain and sells
  `balance − keep`. Pre-execution the *upper bound* is all that is knowable, and only if the
  balance is cached.
* **`3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA`**: **zero LaunchLab traffic** in 3,800
  transactions. It is the pump-side router only.
* `J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd` (0.40 %) has the same shape as `GsaJ3 0x0c`:
  sighash `3e71a40cd95b16e7` (**not established**), 28 B, 18 accounts = the LaunchLab list
  verbatim (`pool = ta[4]`, `base = ta[9]`, `quote = ta[10]`, 16 / 16), `min_out` at `@8`,
  amount not in the data. Example
  `4Y1K5KsRatucBkuRxXn775A6vvREpSczy2eGR5eazpJSyqHrho94hHsbfadhBSd5xRPaWoPyuNWuyFEEkUV8Gko1`.

### 2.9 Routers that embed the whole CPI in their payload

`DDDDUigGhUBq9LGJFEsbNckwuQiYJY6y5kFXF5tbpL9Z`, `DJtncJgdXjcbbYHgN2fXN6DzEFzrW7Zf5Qi7SDgv1wbW`,
`b1oomGGqPKGD6errbyfbVMBuzSC8WtAAYo8MwNafWW1` and `3CSRQSomjeEdimgg2jZxWLaq53drtzVnu25PTBpL2rhi`
(0.9 % combined) carry the LaunchLab **instruction bytes themselves** inside their payload,
preceded by an account-index map. E.g.
`48tQa9bqb91UHkiAZDMuwxvXKhn5KwkxSfwiTrt9U1fijprNKNXLpCFbYcUwmLQfy3uuEbcu3VPzCorrWAkr2oSF`
(`DJtnc…`) contains `… 20 00 9527de9bd37c981a 3234f8b5b0000000 …` → the sell discriminator and
`amount_in = 758,967,186,482` literally, at data offset 32. These are the only routers where the
**buy** size is readable pre-execution, because the buy amount is baked in. Their format is a
length-prefixed VM; a full decoder was **not established** here (n ≤ 9 each).

---

## 3. The decoding contract for a pre-confirmation feed

The question: given only the raw transaction bytes before execution, can we determine
**pool, base mint, quote mint, side, size**?

### 3.1 What is always available, and at what cost

| field | where it comes from | cost |
|---|---|---|
| top-level program ids | `message.instructions[i].programIdIndex` → static key | free |
| per-instruction account **indices** | `message.instructions[i].accounts` | free |
| the **keys** those indices resolve to | static keys, *or* an address-lookup-table entry | **ALT resolution required** |
| instruction data | `message.instructions[i].data` | free |

**The single most important number in this report: 3,341 of 3,792 trades (88.1 %) use at least
one ALT, and on every router except the target's own `GsaJ3`, the LaunchLab program id itself is
ALT-loaded** (Axiom 1,782 / 1,782; DFlow 303 / 303; GMGN 195 / 195; Padre 113 / 113;
proVF4p 99 / 99; Jupiter 473 / 579). Since the `q` rule that locates the account block is
"find the slot whose key is `LanMV9s`", **locating the trade at all requires a resolved ALT
cache**. An unresolved v0 message gives you nothing but the router's data bytes.

Provenance of the three identity fields, over the census:

| router | `pool_state` | `base_mint` | `quote_mint` |
|---|---|---|---|
| Axiom (n=1,782) | static 1,782 | static 1,782 | **ALT 1,782** |
| Jupiter (n=579) | static 578 / ALT 1 | static 578 / ALT 1 | ALT 505 / static 74 |
| top-level (n=420 sampled) | static 420 | static 420 | ALT 171 / static 249 |
| DFlow (n=303) | static 303 | static 303 | ALT 299 / static 4 |
| GMGN (n=195) | static 195 | static 195 | ALT 146 / static 49 |
| Padre (n=113) | static 113 | static 113 | ALT 112 / static 1 |
| proVF4p (n=99) | **ALT 96** / static 3 | **ALT 96** / static 3 | ALT 98 / static 1 |
| GsaJ3 (n=7) | static 7 | static 7 | static 7 |

So: **pool and base mint are static keys almost everywhere** (the router puts the hot accounts in
the static list so the ALT stays small), **the quote mint is usually ALT-loaded**, and the
**program id that anchors the block is essentially always ALT-loaded**.

### 3.2 Per-route contract

`q` below = the index in the top-level instruction's account array whose key is
`LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`. All offsets verified on the census sizes given.

| route | pool | base mint | quote mint | side | size | verified n |
|---|---|---|---|---|---|---|
| **top-level LaunchLab** | `accounts[4]` | `accounts[9]` | `accounts[10]` | **discriminator** `data[0..8]` | `u64 @8` — exact (`buy/sell_exact_in`) or **base-out** (`buy_exact_out`) | 590 |
| **Axiom** `0x00` | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | **`data[17]`** (1 = sell) | sell: `u64 @1` (839/851 exact, rest clamped down); **buy: NOT AVAILABLE** — `@1` is the SOL budget | 1,782 |
| **Jupiter `route_v2`** `bb64facc31c4af14` | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | **`ta[4] == base_mint` ⇒ buy** (490/490) | sell: `u64 @8` (201/202); **buy: NOT AVAILABLE** | 490 |
| **Jupiter `route`** `e517cb977ae3ad2a` | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | **not established** | sell: `in_amount` after `Vec<RoutePlanStep>` — parse required (obs. 24/28/30/33) | 89 |
| **DFlow `swap`/`swap2`** | `ta[q+5]` | `ta[q+10]` | `ta[q+11]` | ATA slot swap at `q+6`/`q+7` (needs ATA identities) | **plan-dependent offset; NOT AVAILABLE at a fixed offset** | 303 |
| **GMGN `swap`** | `ta[q+7]` | `ta[q+10]` | `ta[q+11]` | **`ta[3]==base` ⇒ buy; `ta[1]==base` ⇒ sell** (150/150) | sell: `u64 @8` (92/92); **buy: NOT AVAILABLE** | 195 |
| **Padre `route`** | `ta[q+1]` (abs 7) | `ta[q+8]` (abs 14) | `ta[q+9]` (abs 15) | buy-only observed; `data[17..20] = 06 0e 00` constant | **NOT in this instruction**; the SOL budget is in the sibling `RouteOpen` `49f2ace29e1c9a3f`; `u64 @20` is a base-out floor | 113 |
| **proVF4p** | `ta[q+7]` | `ta[q+10]` | `ta[q+11]` | **`ta[4]==base` ⇒ buy; `ta[3]==base` ⇒ sell** (88/88) | sell: `u64 @16` (40/40); **buy: NOT AVAILABLE** | 99 |
| **GsaJ3 `0x0c`** | `ta[4]` | `ta[9]` | `ta[10]` | always sell | **NOT AVAILABLE** — `u64 @1` is `tokens_to_keep`; the size is `cached_balance − keep` | 7 |
| **J7pour** `3e71a40cd95b16e7` | `ta[4]` | `ta[9]` | `ta[10]` | buy-only observed | **NOT AVAILABLE**; `u64 @8` is `min_out` | 15 |
| **embedded-CPI routers** (DDDD…, DJtnc…, b1oom…, 3CSRQ…) | from the embedded account map | idem | idem | **discriminator inside the payload** | **AVAILABLE** — the inner `amount_in` is literally in the payload | 33 |

### 3.3 What this means in aggregate

Counting the 3,792 census trades by whether the **size in the LaunchLab leg** is recoverable
from raw bytes + a resolved ALT cache, with no account reads and no execution:

* **Sells — 1,747 of 1,747 are addressable**, and the size is at a fixed offset for
  Axiom (`@1`), Jupiter `route_v2` (`@8`), GMGN (`@8`), proVF4p (`@16`), top-level (`@8`) —
  1,497 of 1,747 = **85.7 %** exactly; the remainder (DFlow, Jupiter `route`, `GsaJ3`, embedded)
  need a plan parse or a cached balance.
* **Buys — the quote-in amount is NOT recoverable for any multi-hop router.** It is the output of
  the preceding SOL→quote hop. Recoverable only for the 287 top-level buys (`@8`, exact) and the
  20 embedded-CPI ones: **307 of 2,045 buys = 15.0 %**.
  For the other 85.0 % all we get is a *SOL budget* (Axiom `@1`, Jupiter `in_amount`, GMGN `@8`,
  Padre's `RouteOpen` wrap) plus a client-side `min_tokens_out` floor, which together bracket the
  trade but do not give the quote amount.
* **Pool, base mint and quote mint are recoverable for 3,685 of 3,792 = 97.2 % of trades**
  (every router with a verified offset map above; the 107 remaining are the long tail of
  sub-0.5 % routers). **Side is recoverable for 89.7 %** — everything except DFlow (303) and
  Jupiter `route` (89), i.e. 392 of 3,792 = 10.3 % lack a *verified* side rule; for those the
  side can only be read from the instruction the router emits, which a pre-confirmation feed
  does not have.

### 3.4 What must be cached to price the trade

Even with pool/base/quote/side/size, a LaunchLab price needs `PoolState`
(429 bytes, discriminator `f7ede3f5d7c3de46 = sha256("account:PoolState")[..8]`,
`virtual_base @37`, `virtual_quote @45`, `real_base @53`, `real_quote @61`,
`base_decimals @18`, `quote_decimals @19`) and, for fees, the per-quote-mint `GlobalConfig`
and the `PlatformConfig`. Those are account reads, not transaction bytes. In the census the
`PlatformConfig` is `6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt` (StonkFun) on **3,338 of
3,630** trade legs, `4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7` on 287, three others once or
twice — so one cached `PlatformConfig` covers 92 %.

**And there is no single quote asset.** The census touched **303 distinct pools / 303 distinct
base mints** against **40+ distinct quote mints** with decimals 5, 6, 8 and 9, split across the
legacy Token program and Token-2022:

| quote | symbol | decimals | token program | legs |
|---|---|---|---|---|
| `6GmAFSYs4gk3FDao5FzzySQpPZaWsa4rUJHacpMpUNgx` | STONK | 9 | Tokenkeg | 1,106 |
| `XspzcW1PRtgf6Wj92HCiZdjzKCyFekVD8P5Ueh3dRMX` | MSFTx | 8 | Token-2022 | 610 |
| `Ce2gx9KGXJ6C9Mp5b5x1sn9Mg87JwEbrQby4Zqo3pump` | neet | 6 | Tokenkeg | 349 |
| `3ZLekZYq2qkZiSpnSvabjit34tUkjSwD1JFuW9as9wBG` | NEAR | 9 | Tokenkeg | 275 |
| `3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh` | WBTC | 8 | Tokenkeg | 188 |
| `Xsv9hRk1z5ystj9MhnA7Lq4vjSsLwzL2nxrwmwtD3re` | GLDx | 8 | Token-2022 | 101 |
| `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` | SPYx | 8 | Token-2022 | 34 |
| `So11111111111111111111111111111111111111112` | wSOL | 9 | Tokenkeg | **27** |
| … 30+ more (GOOGLx, DOGE, WETH, TAO, PUMP, ANTHROPIC, GIGA, KNOTS, DNUT, …) | | 5–9 | both | |

wSOL is **0.7 %** of LaunchLab quote legs. A scorer that only understands SOL-quoted curves sees
essentially nothing here, and a scorer that assumes 9 decimals mis-scales most of it.

---

## 4. pump.fun Custom Pairs — the same question

### 4.1 What the instruction tells you before execution

Three curve instructions can carry a non-SOL quote. All three were re-verified on mainnet in this
session:

| instruction | sighash | data | args | accts | base | quote | curve | user |
|---|---|---|---|---|---|---|---|---|
| `buy_exact_quote_in_v2` | `c2ab1c46684d5b2f` | 24 B | `u64 spendable_quote_in @8`, `u64 min_tokens_out @16` | 27 | `[1]` | **`[2]`** | `[10]` | `[13]` |
| `buy_v2` | `b817ee6167c5d33d` | 24 B | `u64 amount @8` (**base tokens out**), `u64 max_sol_cost @16` (**quote units**) | 27 | `[1]` | **`[2]`** | `[10]` | `[13]` |
| `sell_v2` | `5df6823ce7e940b2` | 24 B | `u64 amount @8` (base tokens in), `u64 min_sol_output @16` (**quote units**) | 26 | `[1]` | **`[2]`** | `[10]` | `[13]` |

Evidence, fetched today:

* `4EjbtBQA6vYCubP3h2uB5mSUuajYpGsg2TFJ15RtRfBeRcYZFP8BaDC7G6nR1JdjEGidvHnSe6ujjUyJzM8n3Dnd`
  (slot 445,778,235): **top-level** `buy_exact_quote_in_v2`, data
  `c2ab1c46684d5b2f 8d70500300000000 fdebad5f4b370000` = 55,603,341 in / 60,796,867,308,541 min out;
  27 accounts; `[1] = CWMy6qBC8P5kAKES7wMD8ttMuvHJxVJgnRasBpvxpump` (static),
  `[2] = XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` SPYx (**static**),
  `[10] = 9cmdPgHeFk9gDnnqrYvKhUVyfPFzB8pgzFLuKmxiMPkV`, `[13] =` the target.
* `Rmnygv7AU5zWH62rybhNNJAUt6rv8cdxB2doaWLDhPmqzL5UU8H9PghvNmsDr4jUWbTBgLBh4gVizSeNqYPhSmC`
  (slot 445,909,920): router `3hGfV` opcode `0x1e`, 25 B,
  `1e a00b941a00000000 e100680100000000 59178255be190000` = deadline 445,909,920 /
  `quote_in = 23,593,185` / `min_tokens_out = 6,905,866,725,209`, 28 accounts;
  the CPI it emits is **`buy_v2`** `b817ee6167c5d33d 7841ddce291d0000 18346f0100000000`
  = `amount = 32,065,401,471,352` base out, `max_sol_cost = 24,065,048` quote units — i.e. the
  router turns a quote-in figure into an **exact-out** call on chain.
* `5rzrre42XAYAbEtPHwJ9nAtG61nixCzNR4BSCyoatvaSSzzrki5KMtL6nS6uMqnhQsnBA8CSXfM9i4FXSNNiTGiY`
  (slot 446,063,596): **Jupiter `route_v2`** → `sell_v2`.
  Jupiter data `bb64facc31c4af14 066378e9ac000000 05d3bb0100000000 …` — `in_amount @8 =
  742,651,355,910` is byte-identical to the inner `sell_v2 amount`. 26 accounts,
  `[1] = 8t856g1Do7TNehssfDaFfp4K8Tpooed474T1Hzatpump` (static),
  `[2] = XsoCS1Tf…` SPYx (**ALT-loaded**), `[10] = QzRzByG7SKoCjZUrz2wNR8hJM3mmMc98W25GcFncV85`.

So for Custom Pairs, **unlike LaunchLab, the quote mint is a first-class account at a fixed index
(`[2]`) of the venue instruction** and the size is a fixed `u64 @8`/`@16`. Everything needed is in
the bytes — *provided* the LaunchLab-style ALT problem is handled: in the sample the quote mint
is static sometimes and ALT-loaded other times (233 ALT / 62 static over a 678-instruction census
of the pump `Global` PDA).

### 4.2 How much of pump is now v2

Census of 703 transactions touching the pump `Global` PDA
`4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` (every bonding-curve trade touches it),
2026-09-11, 678 curve trade instructions:

| instruction | count |
|---|---|
| `sell` `33e685a4017f83ad` | 186 |
| `buy` `66063d1201daebea` | 145 |
| `sell_v2` `5df6823ce7e940b2` | 113 |
| `buy_exact_quote_in_v2` `c2ab1c46684d5b2f` | 104 |
| `buy_v2` `b817ee6167c5d33d` | 78 |
| `buy_exact_sol_in` `38fc74089edfcd5f` | 52 |

**43.5 % of pump curve trades now use the v2 (quote-aware) instruction family.** Of those 295 v2
instructions the quote mint is wSOL on 176, `pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn` (PUMP,
6 decimals) on **110**, and DOGE / USDC / an xStock / one other on 9.
**Non-SOL-quoted curve trades are 119 of 678 = 17.6 % of all pump curve trade instructions.**

Routers on v2: Axiom 80, pump mobile `6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB` 74,
top-level 68, Jupiter 28, Padre 23, GMGN 13, DFlow 3, proVF4p 3, `BBRouter1c…` 2.
Routers on v1: Mayhem `MAyhSmzXzV1pTf7LsNkrNwkWKTo4ougAJ1PPg47MD4e` 115, Axiom 115,
top-level 107, DFlow 18, `GMgnVFR8…` 9, BullX 6, Trojan 3, others.

### 4.3 What our current decoder gets wrong

`pump_scorer` decodes **events, not instructions**: `decode.rs` walks inner instructions for the
Anchor self-CPI `e445a52e51cb9a1d` and parses `TradeEvent` / `CreateEvent` / `CompleteEvent`.
`ws.rs` subscribes with `accountInclude = [PUMP_PROGRAM]`, `failed: false`, `commitment:
processed`, `encoding: base64`. `engine.rs` then drops anything where `is_sol_quote()` is false
(`decode.rs:170-177`: true iff `tail.quote_mint` is absent, the zero key, or wSOL).

Concretely:

1. **It is not a pre-confirmation decoder at all.** The `TradeEvent` only exists *after* the
   instruction runs. A `processed`-commitment `transactionSubscribe` frame is post-execution, so
   today the scorer is a fast confirmed-trade reader, not a pre-trade one. Decoding the raw
   instruction (§3, §4.1) is a different code path that does not exist yet.
2. **It drops 17.6 % of pump curve trades** — every non-SOL quote — at `engine.rs:824`
   (`skipped_quote`). On LaunchLab it would drop **99.3 %**, since wSOL is 27 of 3,630 legs.
3. **`buy_v2` is an exact-out instruction.** A raw-instruction decoder that copies the v1
   convention ("`u64 @8` is the amount the user spends") reads `amount` — a **base-token** count —
   as a quote amount, and ignores `max_sol_cost @16`, which is the only quote-side figure and is a
   *cap*, ~2 % above the actual spend (`Rmnygv7…`: cap 24,065,048 vs 23,593,185 delivered).
4. **The `max_sol_cost` / `min_sol_output` field names lie.** On a custom pair they are denominated
   in the **quote mint's** units and decimals, not lamports. `SPYx` and `MSFTx` are 8 decimals,
   `PUMP` and `neet` 6, `GIGA` 5. Any lamports→SOL division by 1e9 is wrong by 10× to 10,000×
   *before* the missing price conversion.
5. **`quote_mint` must come from the account list, not the event tail.** For a pre-execution
   decode, `accounts[2]` of `buy_v2` / `sell_v2` / `buy_exact_quote_in_v2` is the quote mint;
   it is ALT-loaded most of the time, so the decoder needs the same ALT cache as §3.1.
6. **The SOL-quoted v2 trades must not be skipped.** 176 of 295 v2 instructions carry
   `quote_mint == wSOL`; `is_sol_quote()` correctly returns true for those, but a naïve
   "v2 ⇒ non-SOL" shortcut in a new decoder would drop 26 % of all curve trades.
7. **A non-SOL quote is not a price.** `spendable_quote_in = 55,603,341` SPYx units is only a size
   once multiplied by a SPYx/SOL price that appears **nowhere in the transaction**. The scorer's
   whole `sol_amount` axis needs an external price feed per quote asset before these rows are
   comparable to SOL rows. (This is the same conclusion `TARGET_CUSTOM_PAIRS.md` §3.3 reached for
   the target's sizing.)

---

## 5. Landing — tips, relays, priority fees, and position in the block

### 5.1 Population statistics (window A, per top-level program)

Median over successful LaunchLab trades; "tip" = a top-level `System::transfer` whose destination
is not a token account of the route.

| router | n | median fee (lam) | median CU price (µlam) | median CU limit | median CU used | median ALT-loaded keys |
|---|---|---|---|---|---|---|
| Axiom | 1,209 | 56,173 | 87,212 | 700,000 | 193,376 | 46 |
| Jupiter | 472 | 11,874 | 6,343 | 254,872 | 144,075 | 16 |
| DFlow | 270 | 410,000 | 1,000,000 | 330,674 | 241,116 | 24 |
| GMGN | 150 | 197,500 | 428,455 | 500,047 | 189,682 | 22 |
| Padre | 68 | 2,005,000 | 4,166,666 | 480,000 | 194,869 | 25 |
| proVF4p | 95 | 90,614 | 141,354 | 455,665 | 339,514 | 43 |
| top-level | 238 | 1,005,000 | 2,083,333 | 250,000 | 73,966 | 5 |
| GsaJ3 (target) | 7 | 5,000 | — (none) | 150,000 | 55,086 | 0 |

Durable nonces are used by the top-level lane (35 / 238), Maestro (13 / 13),
`DDDDUig…` (10 / 10), Axiom (7 / 1,209) and Jupiter (1 / 472).

### 5.2 The target's own lane, as the worked example

100 LaunchLab-touching transactions of `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`,
slots 446,056,428 – 446,063,639 (2026-09-11 ≈ 03:40–04:10 UTC): **27 landed, 73 failed.**
90 are `GsaJ3 0x0c` sells, 9 are top-level `buy_exact_in`, 1 a top-level `sell_exact_in`.
Quote mints: WBTC 89, DOGE 7, ANTHROPIC 3, one xStock.

**Buy template** (`5hVNb5j3G9jibusVd2oDQx9qNmSp1hpduPrtDBY55PzzGgqRX7YfQNvivyJizUAJ51VyQXArWgdUjbLdHjeg5R5P`):

```
0  System  AdvanceNonceAccount   (04000000)                nonce 59YRdATerESghxAzt1sj13mwkknrkC9X6UQUfWCZqyoC
1  ComputeBudget SetComputeUnitPrice 11,235,955 µlam       (037372ab0000000000)
2  ComputeBudget SetComputeUnitLimit 89,000 + 5 tail bytes (02a85b01002923000001)
3  System  CreateAccountWithSeed  (seed 6 hex bytes, Token-2022 rent)
4  Token-2022 InitializeAccount3
5  LanMV9s buy_exact_in           (faea0d7bd59c13ec | amount_in | min_out | 0)   18 accounts
6  System  transfer 1,100,000 lamports  → relay
```

**Sell template** (`322UNCbszbsUQe8UtMrVJgSiHbtA82ZhtYivLopkjEUimkExpKaxpCa3hEyPVVqT2mHvATAgRHahScJSd4C9zGuQ`):

```
0  ComputeBudget SetComputeUnitLimit 150,000 + tail  (02f0490200f32a000002)
1  GsaJ3 0x0c  (0c | u64 tokens_to_keep)             18 accounts, no ALT
2  Token-2022 CloseAccount (optional)
3  System transfer 1,000,000 lamports → relay
```

**No `SetComputeUnitPrice` on the sells** — base fee 5,000 lamports, 0 priority fee. The whole
landing bid on a sell is the flat 0.001 SOL tip. Buys add ~0.00065–0.001 SOL of priority fee
(11.2M–17.2M µlamports × 58k–89k CU) on top of a 0.0011 SOL tip.

**Relays used** (destination of the tip, over the 27 landed + 73 failed):

| destination | tip | note |
|---|---|---|
| `node1CVxtFas2Pw5Vcf86Pq89Hqx4jveo1ntY7ARFMK` | 1,000,000 / 1,100,000 | node1 |
| `node1VwH169UqyJHr5MYCH3EBuwrdvn5KHXAkhEEfav` | 1,000,000 | node1 |
| `node1L7Xat2tSkRNNi6TSuUScMYfj64ovhr2aceJm9g` | 1,000,000 | node1 |
| `node1EoLojAvoUmyDytcvgdXs6GPtY3zpQXPCRVncEA` | 1,000,000 | node1 |
| `noz3jAjPiHuBPqiSPkkugaJDkJscPuRhYnSpbi8UvC4` | 1,100,000 | Temporal |
| `3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT` | 100,000 | a Jito tip account |
| `DiTmWENJsHQdawVUUKnUXkconcpW4Jv52TnMWhkncF6t` | 1,100,000 | **not established** |

i.e. the wallet multicasts across at least four node1 endpoints plus Temporal, and occasionally
uses a Jito tip account at a tenth of the size. **Sells are pinned to node1; buys rotate.**

**Failure mode of the buys**: `InstructionError[5, Custom(6004)]` — the LaunchLab
`buy_exact_in` at index 5 rejecting the client-side `minimum_amount_out`. 73 of 100 attempts.
This is the target racing and losing on price, not a routing problem.

### 5.3 Where in the block, relative to the trigger

Three blocks fetched in full (`getBlock transactionDetails=full`) and filtered to transactions
touching the same LaunchLab pool:

**Slot 446,061,284** (1,496 transactions), pool `C4FexcGpPCrWdrEYUfSyZbdTTwuVv8qPuSWNkyiuzar6`:

| position | signer | route | side | amount_in |
|---|---|---|---|---|
| 190 / 1,496 | `DVMkhiQe1D8yen…` | Padre | BUY | 129,133 |
| 217 / 1,496 | `FczAVrSD8WPAym…` | Padre | BUY | 129,131 |
| **378 / 1,496** | **`2CQgjcdNEo7Wtb…` (target)** | **top-level** | **BUY** | **645,927** |
| 425 / 1,496 | `T6gA5NMehW5Go6…` | top-level | BUY (failed) | 1,051,313 |

**Slot 446,060,608** (1,441 transactions), pool `2oN2aLbTJDEDv2ckEQWoQc2wZEK6c5wzSGDaZHakiT1v`:

| position | signer | route | side | amount_in |
|---|---|---|---|---|
| 411 | `4k92XBen2ofaTY…` | Axiom | BUY | 147,328 |
| 412 | **`VJSDW6S74YXR4r…`** | Axiom | BUY | 136,355 |
| 446 | `3VwmH9qYgqSSun…` | Axiom | BUY | 163,986 |
| **830 / 1,441** | **target** | **top-level** | **BUY** | **387,750** |
| 1,427 | `AaAhDvxPVgDHtY…` | top-level | BUY | 446,708 |

`VJSDW6S74YXR4rRR9P4xwhMvLZJQMhrUb8XMFirUsy1` is the wallet that appears as account **[18]** of
the target router's (broken) trigger-guarded LaunchLab opcode `0x0b` — i.e. this is the
trigger wallet, buying at block position 412, with the target's copy at position 830 of the same
block.

**Slot 446,061,244** (2,158 transactions), pool `7rqkLZiHsrFpmHXSfSsatSW3crKtgmrr3aVHErnYAUVR`:
first buyer at position 34 (`min_out = 1`, a deployer/sniper), **target at 251**, a third buyer at
287.

**The landing fact:** the target lands in the **same slot** as its trigger, between **~190 and
~420 transaction positions later** in the block's execution order. It never lands in the trigger's
slot ahead of it, and it never waits a slot. Its size is 2.8×–5× the trigger's. With a ~400 ms
slot and a leader that packs 1,500–2,200 transactions, that is a sub-slot reaction on a durable
nonce with a 0.0011 SOL tip — and the 73 % `Custom(6004)` failure rate says that reaction is
already at the edge of what its `minimum_amount_out` tolerates.

---

## 6. Consequences for the scorer (spec only — no code changed)

1. **Subscribing to `accountInclude = [LanMV9s]` is necessary and sufficient to *see* the flow**
   (all 3,792 trades carry the program id), but 84 % of it is an inner instruction, so an
   `accountInclude` subscription must be paired with an **instruction-level** decoder, not a
   top-level-program filter.
2. **An ALT cache is a hard prerequisite.** 88 % of trades use an ALT and the program id that
   anchors the account block is ALT-loaded on every router but `GsaJ3`. Without resolution a
   pre-confirmation feed cannot even locate the trade.
3. **The `q` rule generalises**: find the slot in the top-level instruction's account array whose
   key is the LaunchLab program, then apply a per-router constant offset for pool / base / quote.
   Five constants cover 95 % of flow: `(+5, +10, +11)` for Axiom, Jupiter and DFlow;
   `(+7, +10, +11)` for GMGN and proVF4p; `(+1, +8, +9)` for Padre; `(4, 9, 10)` for top-level and
   `GsaJ3`.
4. **Sell flow is fully observable pre-execution; buy flow is not.** Plan the signal around
   (a) exact sell sizes, (b) buy *SOL budgets* plus `min_tokens_out` floors, and (c) the fact that
   the quote-in amount of a routed buy only becomes known when the transaction executes.
5. **The quote asset is the axis that breaks everything downstream.** 40+ quote mints, decimals
   5–9, two token programs, wSOL at 0.7 %. `PoolState.quote_decimals @19` gives the scale; the
   price does not exist on chain and has to come from a feed.
6. **`buy_exact_out` must be handled** — 4.6 % of trades, and its `u64 @8` is base tokens, not
   quote.
7. **Drop the arb spam.** In a burst, > 80 % of signatures that mention the LaunchLab program are
   `EZjW2mg3…` / `3pKoJt…` atomic-arb attempts that never reach a CPI. Filter on "a LaunchLab
   trade discriminator is actually present in some instruction", not on "the program id is in the
   account list".
