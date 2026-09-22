# Target wallet, live transactions — FULL CORPUS (11,663 bodies)

Wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`.
Every recorded signature was fetched and decoded — **11,663 of 11,663, no sampling.**
This supersedes the earlier 200-body phase, whose headline failure-cost number was
wrong by ~18× (see §8). Layouts are reused from the existing reverse-engineering;
the two places where I derived something new are flagged explicitly.

---

## 1. Plain-language summary

**On entry** he runs nine buy paths. The biggest single one is still the direct
pump.fun `buy_exact_sol_in` (1,039), fired at discrete ladder sizes — 5.0, 3.0,
1.8, 1.2, 4.0, 4.5, 4.2, 2.0, 20.0 SOL — never a continuous function. The
trigger-wallet guarded buy `0x1c` (694) is sprayed ~10–20 copies per intent and
**essentially never lands: 4 of 694 (0.6%)**. What our decode does not describe at
all is that a third of his entry traffic is now **token-quoted rather than
SOL-quoted**, and that he buys directly on **Meteora** (278) and **Raydium CPMM**
(24).

**On exit** the arithmetic is unchanged but the venues have moved. He still sells
in chunks through his own router, still expresses each chunk as `tokens_to_keep`,
and the keep semantics are **exact on 2,647 of 2,647** landed chunks. But the
single largest sell route is now `0x1f` (2,838) on token-quoted curves, and
**1,724 sells go through two opcodes our decode marks as dead code** — `0x0c`
against Meteora and `0x12` against Raydium CPMM. Sells are 69% of everything he
sends (7,818 of 11,277).

**What it costs him** is **≈66.5 SOL per 24 h**: 26.9 SOL of landed fees, 27.0 SOL
of landed tips, and **12.6 SOL burned on transactions that failed**. The failed
half is cheap per transaction (5,000 lamports for a duplicate sell copy that
aborts) but expensive in aggregate because the failed *buys* carry full priority
fees — a single failed `buy_exact_sol_in` averages 12,677,811 lamports and there
are 758 of them.

**Tips attached to failed transactions revert** — 6.77 SOL of tips were attached to
failing copies and never paid. Separately, **113.56 SOL of outbound transfers are
internal treasury sweeps, not tips**; counting them as tips (which the previous
decoder did) would have overstated his tip spend by 5×.

**What changed versus our decode**, in order of importance: six opcodes marked
unused are live; the "USDC" routes carry 42 different quote assets and almost never
USDC; failure cost is ~6× lower than recorded (not the 70× the small sample
suggested); and the 1:1 wallet↔signal-id rule has its first counterexample.

---

## 2. Run record

| item | value |
|---|---|
| Signatures frozen | 11,663 (`sigs_frozen2.jsonl`, copied from the live recorder) |
| Bodies fetched | **11,663 — 0 errors, 0 nulls, 0 retries** |
| Of those, paid by the target | 11,277; 386 are third-party txs that merely reference the wallet |
| Corpus landed / failed (recorder `err`) | 4,827 / 6,836 (58.6%) |
| Target's own landed / failed | 4,782 / 6,495 (57.6%) |
| Time span | 2026-09-13 16:08:07 → 2026-09-14 17:04:13 UTC (**24.93 h**) |
| Slot span | 446,744,662 → 447,028,981 |
| Wall time | 307.1 s, ≤5 requests in flight |
| MemAvailable during run | 1,134–1,200 MB (floor 400 MB, never approached) |
| Bodies on disk | 84 MB |
| Live recorder | **never written to** — `record_sigs.py` mtime unchanged (18:29:12); its file grew to 3,495,004 bytes while I worked from a frozen copy |

### Credits — measured, then capped

The hard rule was to measure the first 50 fetches and cap at 150,000.

- **Measured: the first 50 calls cost 50 credits** (1.09 s). Helius responses carry
  **no credit, quota or rate-limit header at all** — I checked every response header
  key for `credit`/`quota`/`ratelimit` and the set is empty (`credit_measurement.json`).
  So per-call cost is the *documented* rate, not a metered one; the rate is 1
  credit/call for standard JSON-RPC, recorded in this repo at
  `docs/launchlab/PRICING.md:206` and `docs/launchlab/price_coverage/volume_ranking.json:21`.
- **Whole run: 11,663 credits** at the documented rate. My ledger deliberately bills
  itself **10×** that (116,630) so the cap binds early if the published rate is ever
  wrong. Both are inside the 150,000 cap; the run never came near stopping.
- The ledger counts **every HTTP attempt**, including retries and unparseable
  responses. This run made 11,413 attempts for 11,413 successes, so the ledger and
  reality agree exactly.

---

## 3. The findings I was asked to verify

All 18 were checked against the code and the data. **All 18 are real**, but three
had details that were wrong, and one proposed a fix that would itself have been
wrong — recorded here because the corrections matter.

| # | finding | verdict |
|---|---|---|
| 1 | failed `0x0c`/`0x12` sells decode with `mint=None` | **confirmed** — 43/43 in the old sample; fix *redesigned*, see below |
| 2 | tips not filtered by destination; sweeps counted as tips | **confirmed — and it mattered 2× more than predicted** |
| 3 | hardcoded `quote="USDC"` and 1e6 scale | **confirmed in substance, one citation wrong** |
| 4 | headline analyses produced by unsaved scripts | confirmed — all analyses now live in `decode_v3.py` |
| 5 | fee identity degenerates to `fee==5000` on 151/197 | **confirmed on the sample; its last clause is false on the corpus** |
| 6 | skip rule "Confirmed" tests the symptom, not the predicate | **confirmed — and the full corpus makes it worse** |
| 7 | program id never recorded; `0x09` quote rule unapplied | confirmed |
| 8 | Meteora/CPMM direction from a whole-tx log scan | confirmed |
| 9 | bundle carrier identified by a fee heuristic | confirmed |
| 10 | fetcher truncates the 12th window (204→200) | confirmed (now moot — v3 takes the whole file) |
| 11 | **Ctrl-C neither stops the run nor saves the ledger** | confirmed |
| 12 | **full-corpus run impossible; selection capped at 204** | confirmed — this was the blocking defect |
| 13 | cap checked only after a call is billed | confirmed |
| 14 | retries and unparseable 200s spend uncounted credits | confirmed |
| 15 | torn line crashes the decoder | confirmed |
| 16 | Cloudflare `__cf_bm` session cookie persisted to disk | confirmed (file deleted; v3 stores no cookies) |
| 17 | fetcher does not lower its own priority | confirmed |
| 18 | 401/403 produce a silent all-errors run | confirmed |

**Three corrections to the findings themselves:**

1. **Finding 1's proposed fix would have been wrong.** It said the sold account
   "sits at instruction-account slot 5 in 31/31, its mint at slot 9 (`0x0c`) / slot
   11 (`0x12`)". Measured, slot 5 is right in 31 of 33, and the mint slot fails on 2
   `ProgramFailedToComplete` transactions whose **account list is shifted by one**
   (the program itself occupies index 0). I scored four candidate rules against
   landed ground truth — the account whose post-balance equals the `keep` field:

   | rule | correct | wrong |
   |---|---|---|
   | **earliest target-owned token account in the instruction** | **54** | **0** |
   | largest pre-balance | 49 | 5 |
   | instruction slot 5 | 43 | 11 |
   | not-the-quote-mint | 23 | 31 |

   I shipped the 54/54 rule, which needs no slot constant and survives the shift.
2. **Finding 3 cites `decode_v2.py:205-208` for `0x1f`, which is wrong** — that
   branch sets no quote at all (measured: all 34 `0x1f` rows carry `quote=None`).
   The hardcoding is real at lines 186-188 (`0x1e`) and 226-228 (`quote_in_v2`), and
   the 1e6 scale at line 360 did corrupt all 8 quote-in buys. Substance confirmed.
3. **Finding 5's "signer-count multiplier exercised by none" is true of the 200-row
   sample but false on the corpus** — 8 transactions have 2 required signatures.
   Thin (n=8) but no longer zero.

---

## 4. Entries

Buys, n=3,033 of 11,277.

| route | n | landed | failed |
|---|---|---|---|
| direct pump `buy_exact_sol_in` | 1,039 | 281 | 758 |
| router `0x1c` trigger-wallet guarded buy | 694 | **4** | 690 |
| direct pump `buy_exact_quote_in_v2` | 688 | 325 | 363 |
| direct **Meteora** `BuyExactIn` | 278 | 127 | 151 |
| router `0x0e` buy curve SOL | 176 | 175 | 1 |
| direct pump-AMM `buy_exact_quote_in` | 61 | 33 | 28 |
| router `0x22` buy AMM after trigger | 45 | **0** | 45 |
| router `0x1e` buy curve quoted | 28 | 27 | 1 |
| direct **Raydium CPMM** `SwapBaseInput` | 24 | 18 | 6 |
| bundle fee carrier (ComputeBudget only) | 77 | 77 | 0 |

**Entry sizes** are a discrete ladder, confirming the decode: 5.0 SOL (370, via
`0x1c`), 3.0 (252), 1.8 (189), 1.2 (137), 4.0 (105+36), 4.5 (71), 5.0 direct (71),
4.2 (63), 2.0 (86), 20.0 (45), 3.5 (44), 2.5 (30), 6.0 (17).

The ComputeBudget tail still splits exactly as documented: **7 bytes on buys
(3,232), 5 bytes on sells (7,856)** (`ANALYSIS_REPORT.md:170`).

### 4.1 The "USDC" routes carry 42 different quote assets

`docs/verified/target_system.json` names these routes `BuyCurveUsdcExactIn` /
`SellCurveUsdc` and sets `"quote_asset": "USDC"`. Reading the quote mint from the
account list instead of assuming it (validated: instruction account 2 on `0x1f`
34/34 and on `quote_in_v2` 8/8; account 4 on `0x09` 9/9) gives **42 distinct quote
mints with decimals ranging 5 to 12**:

| quote mint | dec | rows |
|---|---|---|
| (native SOL) | 9 | 4,649 |
| `pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn` | 6 | 848 |
| `SPCXxcqXj6e5dJDVNovHN8744zkbhM2bYudU45BimGb` | 6 | 390 |
| `So1111…1112` (WSOL, explicit) | 9 | 370 |
| `3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh` | 8 | 341 |
| `DoGEV7LASBkQbibMc5k5vKnTZoMg423GpJ5QtJEGfm7R` | 8 | 311 |
| `DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263` | 5 | 189 |
| **`EPjFWdd5…` (actual USDC)** | 6 | **121** |
| …34 more, 3–177 rows each | 6–12 | |

**USDC is 121 of 9,352 quote-carrying rows (1.3%).** A copycat that hardcodes the
USDC mint or a 1e6 scale misprices the other 98.7%, including a 5-decimal and a
12-decimal mint. Sizes are exact in quote-token units; **converting them to SOL is
not established** — that needs a price per quote token, which this phase did not
fetch.

---

## 5. Exits

Sells are **7,818 of 11,277 (69.3%)**.

| sell route | venue | n | landed | failed |
|---|---|---|---|---|
| `0x1f` | pump curve, **token-quoted** | 2,838 | 1,289 | 1,549 |
| `0x07` | pump curve SOL | 2,634 | 1,229 | 1,405 |
| `0x0c` | **Meteora `LanMV9…`** | 1,270 | 603 | 667 |
| `0x09` | pump AMM | 622 | 293 | 329 |
| `0x12` | **Raydium CPMM `CPMMoo8L…`** | 454 | 208 | 246 |

### Six opcodes the spec marks unused are live

`docs/verified/target_system.json:317,338` record `0x0c` and `0x12` as
`"used": false`; `ANALYSIS_REPORT.md:194` states "19 accepted opcodes, 7 used".
**Thirteen are live.** Beyond `0x0c`/`0x12`:

| opcode | n | landed | data len | accounts | inner instruction |
|---|---|---|---|---|---|
| `0x0b` | 160 | **0** | 34 | 19 | `InitializeAccount3` (144) |
| `0x14` | 38 | 18 | 9 (×25) / 11 (×13) | 15 / 35 | `Swap2` |
| `0x20` | 28 | **0** | 42 | 29 | — |
| `0x11` | 8 | **0** | 34 | 15 | — |

`0x14`'s observed data length (9 and 11 bytes) contradicts the spec's `data_len: 25`.
`0x0b`, `0x11` and `0x20` never land — they look like a path that is misconfigured
or deliberately aborted, and their **meaning is not established** (n=8 for `0x11`).

Program-id split, now recorded per row: `0x1f`, `0x0c`, `0x12`, `0x0b`, `0x14` run
**only** on `GsaJ3…`; `0x07`, `0x0e`, `0x1c`, `0x22`, `0x1e`, `0x20` **only** on
`3hGf…`. `0x09` runs on **both** (3hGf 370, GsaJ3 252), so
`target_system.json:149`'s attribution of "USDC-quoted `0x09` sells" to the sibling
build is not a clean split.

### Chunk arithmetic — keep semantics exact, grid partly

Grouped by mint **and** seeded token account, 1,015 ladder groups:

- **`post_balance == tokens_to_keep`: 2,647 / 2,647 exact.** The keep semantics are
  completely intact, including on both new venues.
- **`keep_k = R − (R//100)·cumP_k`: 1,969 match / 678 mismatch (74.4%).** The test is
  only defined where the ladder's starting balance R falls inside the window, so the
  678 are dominated by ladders that began before the recording started.
- Recovered P sequences include the documented ladders — `[30,17,17,17,17]` (9
  groups), `[35]`, `[60]`, `[40]`, `[40,20,20]`, `[35,60]`, `[40,40]`, `[35,30,30]`,
  `[17×5]`, `[20×4]` — and a family of **fractional sequences that are not in the
  ladder table**, e.g. `[15.2,15.2,10.1×6]`, `[12.4,12.4,10.3,10.3,…]`,
  `[3.1,6.2×15]`. These are consistent with a ladder whose R predates the window
  (so the recovered percentages are scaled), **not established** as new ladders.

### Timing and the momentum-hold skip rule — visible, NOT confirmed

Inter-chunk slot gaps, n=1,930 intervals: **8 slots is the mode (400)**; 5–11 slots
account for 1,410; **409 gaps are ≥14 slots** (one or more skipped ticks).

The previous phase called the skip rule "Confirmed, n=5". Tested exhaustively
against the complete signature list, **that does not hold**:

| what the ≥14-slot gap contains | windows | share |
|---|---|---|
| no wallet transaction at all | 253 | 61.9% |
| other transactions, but no sell of that mint | 91 | 22.2% |
| **an actual attempted sell of the same mint** | **65** | **15.9%** |

So 38% of doubled intervals are not silent, and 16% contain a real sell attempt for
that very mint — which is not a skipped tick at all, it is a tick that fired and
failed. More importantly, **even the 253 empty windows only establish the symptom.**
The blueprint defines the rule on a predicate —
`price_at_tick >= ~1.1 × previous_chunk_price or net_buy_flow > 0`
(`math_engine_blueprint.json` `exit_engine.momentum_hold_skip_rule`) — and neither
price nor flow was fetched. A dropped send, a relay outage or a stalled poller
produces an identical doubled interval. **Supportable: "still visible." Not
supportable: "confirmed."**

---

## 6. Fees and tips

### The fee identity — holds, with the caveat stated

`fee = 5000 × signers + ceil(cu_price × cu_limit / 1e6)`

**11,277 / 11,277 match, 0 mismatches, 0 untestable.** Stated honestly:

- **3,223 rows actually exercise the priority term** (cu_price > 0).
- 8,054 rows have no priority fee, where the identity reduces to `5000 == 5000` —
  these are duplicate multicast copies.
- The signer multiplier is exercised by **8 rows** (2 signatures); the other 11,269
  have 1. Thin, but non-zero.

### Cost, split landed vs failed (n=11,277, 24.93 h)

| | n | fees paid | tips paid | per 24 h |
|---|---|---|---|---|
| **Landed** | 4,782 | 27.9123 SOL | 28.0812 SOL | 53.89 SOL |
| **Failed** | 6,495 | **13.1182 SOL** | 0 (6.7692 SOL attached but **reverted**) | 12.63 SOL |
| **Total** | 11,277 | 41.03 SOL | 28.08 SOL | **≈66.52 SOL** |

**Total SOL burned on failures — the headline number we could never measure:
13.12 SOL over 24.93 h = 12.63 SOL per 24 h.** It is dominated by failed *buys*,
not by the 5,000-lamport sell copies:

| failed route | n | mean fee (lamports) |
|---|---|---|
| direct `buy_exact_sol_in` | 758 | 12,677,811 |
| direct AMM `buy_exact_quote_in` | 28 | 42,079,794 |
| direct `buy_exact_quote_in_v2` | 363 | 3,170,674 |
| direct Meteora `BuyExactIn` | 151 | 5,223,562 |
| `0x1c` guarded buy | 690 | 98,369 |
| `0x1f` / `0x07` / `0x0c` sell copies | 3,621 | ~5,000 |

### Tips, and the 113 SOL that are not tips

Tips are now counted **only** for transfers to a labelled relay. 12 outbound
transfers totalling **113.5593 SOL** go to the three treasury addresses documented
at `math_engine_blueprint.json:46-50` — these are internal balance-restoring sweeps,
not payments for landing. The previous decoder counted them as tips, which would
have reported **141.6 SOL of tips instead of 28.1 SOL, a 5× overstatement.**

| relay | transfers | lamports (landed) |
|---|---|---|
| node1 | 7,679 | 3,705,992,252 |
| jito | 738 | **17,320,533,594** |
| helius_sender | 590 | 4,611,992,309 |
| nozomi | 580 | 1,996,470,131 |
| J4cL8c22 | 443 | 31,900,000 |
| LandXXx | 441 | 41,500,000 |
| bloom | 137 | 239,800,000 |
| ste11 / DiTm / Sp1x | 133 / 89 / 86 | 54.9 M / 41.8 M / 19.8 M |
| astralane / BNA | 6 / 5 | 9.0 M / 7.5 M |

node1 carries the volume, **Jito carries the value** (17.32 of 28.08 SOL). Tip
values are the documented flat constants: 1,000,000 ×8,440 (node1 sell tip),
1,100,000 ×1,343 (buy tip), 110,000 ×484 (Jito sell tip), 1,500,000 ×247,
100,000 ×98, plus priced one-offs (51,120,000 ×34; 14,910,000 ×24; 97,270,000 ×10).

**6 outbound destinations are unlabelled** (17 transfers) and were deliberately
excluded from the tip total rather than assumed: five are Astralane case-variants
(`AsTRADtvb…`, `AstrA1ejL…`, `AstrABAu8…`, `AStRAnpi6…`, `AsTra79FE…`) that the
prefix table misses, and `BM3jhNgmDsXqVK2pLN2cvvQpqzHpXsyXWrSrdG8wPerj` (9
transfers) is **not identified**.

### Compute budgets — drifted from the spec

| cu_limit | n | decode says |
|---|---|---|
| **250,000** | 3,376 | **not in the decode's table** |
| 160,000 | 2,490 | multicast sell ✓ |
| 150,000 | 2,072 | `0x1c` ✓ |
| 100,000 | 628 | nonce-path sell ✓ |
| 97,290 | 239 | direct buy ≤3 SOL ✓ |
| 200,000 / 550,000 / 500,000 | 215 / 167 / 133 | 500,000 on `0x1c` ✓; others new |
| 304 | 77 | bundle carrier ✓ (`ANALYSIS_REPORT.md:190`) |

250,000 is now the **largest single bucket** and is absent from
`ANALYSIS_REPORT.md:189`. It is presumably the Meteora/CPMM sell budget —
**not established.**

---

## 7. Which wallets he tracks

This was the weakest output of the sampled phase (2 wallets). The full corpus gives
**8 distinct followed wallets**, every one of them carried in account 19 of a `0x1c`
guarded buy (and account 27 of `0x22`):

| followed wallet | signal id | copies | landed |
|---|---|---|---|
| `4vw54BmAogeRV3vPKWyFet5yf8DTLcREzdSzx4rw9Ud9` | 1332 | 370 | 1 |
| `VJSDW6S74YXR4rRR9P4xwhMvLZJQMhrUb8XMFirUsy1` | 8268 | 150 (105 `0x1c` + 45 `0x22`) | 3 |
| `2hN82SXLUffhG3vxpezRmae1sGrCBMqHHBDxjmjpagqk` | 11897 | 64 | 0 |
| `JDFDma1TMb1tWNFY1pruwCsHBybMdzwxveythZB2dcaG` | 12474 | 45 | 0 |
| `72LKgbeyzmZRM3xBgKHBSrPcgdb49LZq71rRzqgcEA5H` | **2386** | 33 | 0 |
| `J1XAE4onKYG1kTghgaytnyFgR3otQs1xEnJRRWM3djSQ` | **2386** | 32 | 0 |
| `ACTbvbNm5qTLuofNRPxFPMtHAAtdH1CtzhCZatYHy831` | 3958 | 25 | 0 |
| `GgbCFRHHAPv5i1fqt1D1buf8FPNA31oKrkZvXDyZymsT` | 12021 | 20 | 0 |

**The 1:1 wallet↔signal-id rule has its first counterexample.** `ANALYSIS_REPORT.md:170`
records "each whale wallet maps to one id (75/75)" while allowing an id to cover up
to 5 whales — here **signal id 2386 covers two wallets**, and no wallet carries more
than one id. So the correct statement is: wallet → id is a function; id → wallet is
not injective. That matches the decode's own caveat, and refutes the sampled
phase's claim of a clean 1:1.

**Two caveats, and they are large.** 8 wallets over 25 hours is still a small follow
list, and 739 guarded-buy copies produced **4 landings**. Every trigger slot was
populated (694/694 `0x1c` rows carry a wallet), so this is not a decode gap — it is
genuinely how many distinct wallets he acted on in this window. Whether his
follow list is 8 or whether these 8 are just the ones that fired in 25 hours is
**not established** by this data.

---

## 8. Validation against the existing decode

| claim | our decode | measured here | verdict |
|---|---|---|---|
| Fee identity | 14,062 / 14,062 (`ANALYSIS_REPORT.md:174`) | **11,277 / 11,277** | **holds** (3,223 rows exercise the priority term) |
| Chunk arithmetic | 5,068 / 5,068 non-final (`ANALYSIS_REPORT.md:203`, `math_engine_blueprint.json:4359`) | `post==keep` **2,647/2,647**; grid **1,969/2,647** | **holds**; grid gap is window truncation, not a rule change |
| Failed-copy priority fees | 155.6 SOL / 48 h (`ANALYSIS_REPORT.md:78`, `math_engine_v2.json:322`) | **25.25 SOL / 48 h** | **~6× lower** |
| Tips landed | 146.3 SOL / 48 h (`math_engine_v2.json:322`) | **54.06 SOL / 48 h** | ~2.7× lower |
| Opcodes used | 7 of 19 (`ANALYSIS_REPORT.md:194`) | **13 live** | refuted |
| Quote asset on `0x1f`/`0x09` | USDC (`target_system.json:831`) | 42 mints; USDC 1.3% | refuted |
| Momentum-hold skip | strong (blueprint) | symptom visible, predicate untested | **downgraded to "visible"** |

**The sampled phase's own headline was wrong.** It projected failure cost at
**1.11 SOL/24 h** from 116 failures and called the discrepancy with our decode
"~70×". The true figure is **12.63 SOL/24 h** — the sample understated it by ~18×,
because failure cost is concentrated in a small number of expensive failed buys
that a 1.9% contiguous sample under-represents. The real discrepancy with our decode
is ~6×, not ~70×. This is a clean demonstration of why the tie-set/standard-error
discipline matters: the sample's point estimate was confidently wrong, and only the
census settled it.

---

## 9. What is NOT established

- **SOL value of token-quoted entries.** Exact in quote-token units; needs a price
  per quote token, not fetched.
- **Meaning of `Custom(110)`** (812 corpus occurrences, on `0x07` 545, `0x12` 219,
  `0x09` 31) and **`Custom(1120)`** (515, **exclusively on `0x0c`**, 515/515 — the
  Meteora analogue of `170`). Neither is in our error table.
- **Purpose of `0x0b`, `0x11`, `0x20`** — 196 transactions, **zero landed**. `0x11`
  rests on n=8.
- **Account layouts for `0x0c`/`0x12`.** I identified payload, venue and the sold
  account by a validated rule, not a documented account mapping.
- **Direction of the 24 direct CPMM `SwapBaseInput` transactions.** The discriminator
  does not state a side and I refused to infer it from surrounding logs; the earlier
  report listed these as buys, which its own decoder never established.
- **The 250,000 CU bucket** (n=3,376) and the fractional ladder sequences.
- **Whether the follow list is 8 wallets or 8 that happened to fire.**
- **The 678 grid mismatches** are *consistent with* pre-window ladder starts but were
  not individually reconciled.
- **Per-position PnL, exit-class proportions, entry→exit matching.** Not attempted;
  requires prices.

---

## 10. Files

All under `/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/target_bodies/`.

| file | purpose |
|---|---|
| `fetch_bodies_v3.py` | **corrected fetcher** — whole-corpus selection, SIGINT-safe, pre-flight + per-attempt credit cap, every attempt billed, torn-tail repair, `os.nice(19)`, auth diagnosis, no cookies |
| `decode_v3.py` | **corrected decoder + all analyses** — validated sold-account rule, tip allowlist vs sweeps, real quote mints/decimals, program id, discriminator dispatch, stratified fee identity, torn-line tolerant |
| `sigs_frozen2.jsonl` | frozen signature list (11,663) |
| `bodies.jsonl` | 11,663 raw bodies (84 MB) |
| `decoded3.jsonl` | one decoded row per transaction |
| `aggregates3.json` | route/venue/tip/quote/error census |
| `analysis.json` | chunk arithmetic, ladders, gaps, skip windows, failure cost, corpus errors |
| `progress.json` | credit ledger (11,663 calls = 11,663 credits documented) |
| `credit_measurement.json` | the measured first-50 cost and the absence of credit headers |

Superseded and kept for comparison: `fetch_bodies.py`, `decode_bodies.py`,
`decode_v2.py`, `bodies` from the 200-body phase (`decoded2.jsonl`,
`aggregates2.json`). `headers_sample.json` was **deleted** — it stored a Cloudflare
session cookie for no remaining benefit.

`record_sigs.py` and its files were never written to; the live recorder is untouched.

---

## 11. What a wider fetch would and would not buy

Per the standing rule that more searching on a fixed dataset produces confident
noise rather than edge: **this is now a census, not a sample**, so the remaining
uncertainty is not reducible by more fetching of the same window. The two things
that genuinely need more data are both *time*, not breadth:

1. **The follow list.** 8 wallets in 25 hours. A five-day recording would show
   whether the list is ~8 or ~100, and that is the single most valuable extension.
2. **The failure-cost figure**, which is now measured rather than projected but
   covers one day. Our decode's 48 h window gave 155.6 SOL; this 25 h window gives
   25.25 SOL/48 h. One of the two windows is unusual and only a longer recording
   separates them.

Everything else in this report is at the resolution its data supports.
