# Target wallet, live transactions — Phase 1 (200 bodies)

Wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`.
Decoded against the existing reverse-engineering (no layout was re-derived except
for two opcodes the spec marks unused — flagged explicitly below).

**Scope of this phase: 200 transaction bodies out of 10,655 recorded signatures (1.9%).**
Every figure below carries its n. Anything resting on the 1.9% sample rather than on
the full signature list is labelled *sample*; figures computed from all 10,655
signatures are labelled *corpus* and cost no credits.

---

## 1. Plain-language summary

**On entry** he is running six buy paths at once, not the three the decode
describes. The familiar ones are still there — the direct pump.fun
`buy_exact_sol_in` at ladder sizes (1.2 / 4.0 / 4.5 / 20 SOL), the router `0x0e`,
and the `0x1c` trigger-wallet guarded buy sprayed ~10 copies at a time. What is new
is that he now also buys **directly on Meteora and on Raydium CPMM**, venues that
appear nowhere in the entry section of our decode.

**On exit** the machine is unchanged in its arithmetic but has moved house. He
still sells in chunks through his own router, still expresses each chunk as
"tokens_to_keep", still uses the same ladder percentages (30/17/17/17/17, 35/30/30,
40/rest), and still chains ticks off the previous landed chunk. But **39% of his
transactions in this sample are sells on two venues our decode lists as dead
code** — opcode `0x0c` against Meteora and `0x12` against Raydium CPMM. Sells are
now 76% of everything he sends (149 of 197).

**What it costs him** is far less than we assumed. Landed transactions in the
sample cost 0.5645 SOL in fees and tips (n=81). Failures cost **0.0137 SOL**
(n=116) — because a failed transaction's tip transfer reverts, and 82 of the 116
failures are 5,000-lamport duplicate-copy aborts that were *designed* to fail.
Projected over all 6,171 corpus failures: **≈1.11 SOL per 24 h**. Our decode's
figure of 155.6 SOL of failed-copy priority fees per 48 h does not reproduce.

**What changed versus our decode**, in order of importance: two "unused" opcodes
are now his main sell path; the "USDC" routes turn out not to be USDC at all but
arbitrary token-quoted curves, and went from a rarity to a third of sells; two new
router error codes appear 1,266 times corpus-wide and are in none of our tables; and failures are two orders of magnitude cheaper than
recorded. The fee identity and the chunk arithmetic both survive intact.

---

## 2. Run record

| item | value |
|---|---|
| Signatures recorded (frozen copy) | 10,655 |
| Corpus landed / failed | 4,484 (42.1%) / 6,171 (57.9%) |
| Bodies fetched this phase | 200 (0 errors, 0 nulls) |
| Of those, paid by the target | 197; 3 are third-party txs that merely reference the wallet |
| Sample landed / failed (ours) | 81 / 116 |
| Time span covered | 2026-09-13 16:41 → 2026-09-14 16:29 UTC (23.8 h) |
| Slot span | 446,750,897 → 447,022,426 |
| Sampling design | 12 evenly spaced windows × 17 consecutive records |
| Wall time | 5.7 s, ≤5 requests in flight |
| MemAvailable during run | 1,171–1,174 MB (floor 400 MB, never approached) |

### Credits

`getTransaction` is **1 credit/call** per Helius billing docs. The live response
carries **no credit header** (Cloudflare headers only), so this is the documented
rate, not a header measurement — stated as such rather than asserted as measured.

- Measured cost of the first 200 fetches: **200 credits** (documented rate).
  My fetcher's ledger also tracks a deliberately conservative 10 credits/call =
  2,000, so the run is bounded either way.
- **Projection for the full corpus: 10,655 credits** (or 106,550 at the
  conservative rate). Both sit inside the 150,000 cap, so the complete 5-day
  decode is affordable — the cap is not the binding constraint, wall time and
  disk are (~74 MB of bodies, ~5 min).

Sampling caveat that matters for every *sample* figure: contiguous windows were
chosen deliberately, because multicast copies and consecutive ladder chunks sit
adjacent in slot order and scattered random sampling destroys that structure. The
cost is that the 200 are not independent draws, so proportions carry more
uncertainty than n=200 would suggest.

---

## 3. Entries

Buys in the sample, n=47 of 197.

| route | n | landed | sizes seen |
|---|---|---|---|
| `0x1c` trigger-wallet guarded buy | 20 | 0 | 4.0 SOL ×10, 20.0 SOL ×10 |
| direct pump `buy_exact_sol_in` | 15 | 4 | 1.2 ×10, 4.5 ×3, 4.0, 20.0 SOL |
| direct pump `buy_exact_quote_in_v2` | 8 | 5 | token-quoted — see 3.1 |
| direct **Meteora** `BuyExactIn` | 2 | 2 | not decoded (top-level, no spec layout) |
| router `0x0e` buy curve SOL | 1 | 1 | 1.8 SOL |
| direct **Raydium CPMM** `SwapBaseInput` | 1 | 1 | not decoded |
| bundle fee carrier (ComputeBudget only) | 1 | 1 | 0.125 SOL priority fee, no trade |

Confirmations of the existing decode:
- The 1.2 / 4.0 / 4.5 / 20 SOL sizes are discrete ladder values, consistent with
  "size is a per-signal parameter", not a continuous function.
- `0x1c` still sprays ~10 copies per intent (2 intents → 20 copies, 0 landed) and
  still carries the followed wallet in account 19 and the balance snapshot at
  offset 26.
- The ComputeBudget tail still splits exactly as documented: **7 bytes on buys
  (47), 5 bytes on sells (149)**.
- The bundle fee carrier (a 2-instruction ComputeBudget-only transaction paying
  0.125 SOL of priority fee and no tip) is present, matching `bundle_mode`.

**New, not in the decode's entry section:** direct top-level buys on Meteora
(`LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`) and Raydium CPMM
(`CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C`).

### 3.1 The "USDC" routes are not USDC — they are token-quoted curves

I first assumed `buy_exact_quote_in_v2` was USDC-quoted and scaled by 1e6, which
produced an implausible 22,052,302-unit entry. Reading the quote mint from
instruction account 2 instead of assuming it shows the assumption was wrong in a
more interesting way: **the quote asset is neither USDC nor WSOL.** Four distinct
quote mints appear, with four different decimal scales:

| quote mint | dec | `0x1f` sells | `..._quote_in_v2` buys |
|---|---|---|---|
| `pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn` | 6 | 16 | 3 |
| `he1iusmfkpAdwvxLNGV8Y1iSbj4rUy6yMhEA3fotn9A` | 9 | 12 | 3 |
| `DoGEV7LASBkQbibMc5k5vKnTZoMg423GpJ5QtJEGfm7R` | 8 | 6 | 1 |
| `DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263` | 5 | 0 | 1 |

Correctly scaled, the eight buys are 84,802.45 / 110,839.89 / 55,743.24 (6 dp mint),
3.73 / 1.56 / 3.47 (9 dp), 2,179.56 (8 dp) and 220,523,026.66 (5 dp).

**This narrows a claim in the existing decode.** `docs/verified/target_system.json`
names these routes `BuyCurveUsdcExactIn` / `SellCurveUsdc`, sets
`"quote_asset": "USDC"`, and labels account 15 `associated_quote_user(USDC ATA)`.
In this window **no USDC-quoted trade occurs at all** — every one of the 34 `0x1f`
sells and 8 quote-in buys uses one of the four mints above. The route is a general
SPL-quoted curve route; USDC was one instance of it, and not the live one. Any
copycat that hard-codes the USDC mint or a 1e6 scale will misprice all 42.

Sizes are exact in quote-token units. **Converting them to SOL is not established** —
that needs a price for each quote token, which this phase did not fetch.

### Which wallets he tracks

Only **2 distinct followed wallets** appear, because the sample caught just 2
`0x1c` intents:

| followed wallet | signal id | copies |
|---|---|---|
| `JDFDma1TMb1tWNFY1pruwCsHBybMdzwxveythZB2dcaG` | 12474 | 10 |
| `VJSDW6S74YXR4rRR9P4xwhMvLZJQMhrUb8XMFirUsy1` | 8268 | 10 |

The 1:1 wallet↔signal-id mapping predicted by the decode (75/75) holds on both.
26 distinct signal ids appear overall, and the ids group across routes exactly as
documented — e.g. id 8268 covers a direct buy, a `0x07` sell *and* the `0x1c`
copies of the same intent.

**This is the weakest output of the phase and the one most worth extending.** Two
wallets is not a follow list. Because `0x1c` fires ~10–20 copies per intent, the
full corpus should expose roughly 50–100× more distinct followed wallets for
10,655 credits. Given the standing rule that the follow list is the weakest part
of the system, that is the single highest-value next fetch.

---

## 4. Exits

Sells are **149 of 197 transactions (76%)**.

| sell route | venue | n | landed |
|---|---|---|---|
| `0x0c` | **Meteora `LanMV9…`** | 41 | 17 |
| `0x12` | **Raydium CPMM `CPMMoo8L…`** | 35 | 16 |
| `0x1f` | pump curve, **token-quoted** (see 3.1) | 34 | 15 |
| `0x07` | pump curve SOL | 30 | 15 |
| `0x09` | pump AMM | 9 | 4 |

### The two new opcodes — the headline finding

`docs/verified/target_system.json` records both as dead:
`0x0c -> {"data_len": 9, "used": false}` and `0x12 -> {"data_len": 9, "used": false}`.
ANALYSIS_REPORT.md states "19 accepted opcodes, 7 used". **Both are now live and
together are 39% of his traffic.**

Decoded empirically (this is the one place I derived rather than reused a layout):

- **`0x0c` = sell on Meteora.** Payload `0c | u64 tokens_to_keep`, 9 bytes, 18
  accounts, program `GsaJ3CwK…` (the sibling build), inner CPI to
  `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`, log `Instruction: SellExactIn`.
  Proof the u64 is `tokens_to_keep` and not something else: on the worked example
  the field is 19,698,624,507,604 and the target's post-balance is
  19,698,624,507,604 — exact, and the same keep semantics as `0x07`/`0x09`.
- **`0x12` = sell on Raydium CPMM.** Payload `12 | u64 tokens_to_keep`, 9 bytes,
  14 accounts, inner CPI to `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C`, log
  `Instruction: SwapBaseInput`. 33 of 35 carry keep > 0 (partial chunks), 2 carry
  keep = 0 (final).

So he did not change his exit *logic* to reach these venues — he reused the same
keep-based chunking through the same router, on two opcodes that were already
compiled in and idle when we disassembled it.

### Chunk arithmetic — holds

Tested on 54 non-final landed sells across 18 ladder groups (grouped by mint **and**
seeded token account; grouping by mint alone collides two ladder instances and
destroys R).

- `post_balance == tokens_to_keep`: **54 / 54 exact.** The keep semantics are
  completely intact, including on the two new venues.
- `keep_k = R − (R//100)·cumP_k`: **exact on 12 / 54**, and those 12 are
  *every* sell in the 4 groups where the ladder's starting balance R actually
  falls inside my sampled window. Strict rate 22.2%, but the denominator is
  misleading: the test is only defined when R is observed.
- Of the 42 that are not exact, **13 of 14 groups are internally self-consistent** —
  the chunk sizes are constant (or in small integer ratios) and every chunk implies
  the *same* R, which simply predates my window. Example `3ooMdXcxpq`: three
  identical chunks of 6,125,799,230,070, implied R constant, residual 5 units.
- The recovered P sequences are the documented ladders: **[30,17,17,17,17]**,
  **[35,30,30]**, **[30,17,17]**, **[40]**.
- 1 group (`CR11LpYgLR`, Meteora) is inconsistent: P = [30.9, 12.4, 12.4, 12.4].
  Not explained. Could be a re-buy mid-ladder. **Not established.**

**Verdict: the chunk arithmetic did not change.** The honest match statement is
12/12 where testable, not 12/54.

### Timing and the momentum-hold skip rule — still visible

Inter-chunk slot gaps (n=48 intervals):

- **5–11 slots (one scheduled tick): 37**
- **14–20 slots (exactly one skipped tick): 6**
- plus 1 at 13, and two long tails (38, 47)

The doubled intervals are the skip-rule signature. I tested the five ≥14-slot gaps
directly against the *complete* signature list, which is the one thing a 1.9% body
sample can still do exhaustively:

- 3 of 5 gap windows contain **no wallet transaction whatsoever**
- 2 contain exactly one transaction, and both are **buys of different mints**
  (`7VW2nABVpX`, `8oxXMjvY1b`) — not sells of the ladder's mint

So across a 17-slot and a 15-slot gap on an 8–10 slot schedule, **no sell was
attempted for that mint**. That is a scheduled tick with no transaction sent, which
is the decode's definition of the momentum-hold skip. Confirmed, n=5 windows —
small, but exhaustive within those windows rather than sampled.

Multicast structure is intact: copies per chunk = 1 (×40), 2 (×27), 3 (×4), with
one copy landing and the rest aborting on `170`.

---

## 5. Fees and tips

### The fee identity — holds exactly

`fee = 5000 × signers + ceil(cu_price × cu_limit / 1e6)`

**197 / 197 match. 0 mismatches, 0 untestable.** Unchanged since the redeploy, and
it holds on landed and failed transactions alike.

### Cost, split landed vs failed (sample, n=197)

| | n | base fee | priority fee | total fee | tips | total paid |
|---|---|---|---|---|---|---|
| **Landed** | 81 | 405,000 | 387,843,562 | 388,248,562 | 176,259,200 | **0.5645 SOL** |
| **Failed** | 116 | 580,000 | 13,142,833 | 13,722,833 | 116,600,000 *reverted* | **0.0137 SOL** |

**Tips on failed transactions revert** — the transfer is rolled back while the fee
is still charged. So the 0.1166 SOL of tips attached to failed copies was never
paid, and the true cost of failure is the fee alone.

Why failures are so cheap: 82 of the 116 pay exactly 5,000 lamports, because they
are duplicate multicast copies aborting on `170` / `1120` / `110` / panic. Cost
concentrates in a few failed buys:

| failed route | n | mean fee |
|---|---|---|
| direct `buy_exact_quote_in_v2` | 3 | 2,450,541 |
| `0x1c` guarded buy | 20 | 272,710 |
| direct `buy_exact_sol_in` | 11 | 46,090 |
| all five sell routes | 82 | 5,000 |

### Total SOL burned on failures — the headline number

Projected by weighting each error code's **corpus** frequency by its measured mean
fee in the sample (92.1% of the 6,171 failures are covered by a sampled code; the
remaining 487 are charged at the overall mean):

> **≈1.11 SOL per 24 hours.**

Dominated by `Custom(6042)` slippage failures on buys (664 corpus × 1,277,770 mean
= 0.85 SOL) and `Custom(0)` duplicate-create aborts (578 × 291,714 = 0.17 SOL).

**This contradicts the existing decode**, which records 155.6 SOL of failed-copy
priority fees per 48 h (≈78 SOL/24 h) — a ~70× difference. Two candidate
explanations, which this phase cannot separate: he stopped attaching large priority
fees to copies that fail, or his failure mix shifted toward cheap duplicate sells.
The sample supports the second (82 of 116 failures are 5,000-lamport sell copies),
but per-code means rest on as few as 3 observations. **Order-of-magnitude only.**

### Tips and relays

172 tip transfers from 197 transactions, all now labelled (0 unlabeled after
correcting attribution):

| relay | transfers | lamports (landed) |
|---|---|---|
| node1 | 146 | 62,200,000 |
| J4cL8c22 | 10 | 2,200,000 |
| helius_sender | 9 | 1,500,000 |
| nozomi | 8 | 3,300,000 |
| jito | 7 | 59,959,200 |
| LandXXx | 7 | — |
| bloom | 2 | 36,100,000 |
| DiTm / ste11 / Sp1x | 1 each | 11,000,000 (DiTm) |

Tip values are the documented flat constants: **1,000,000 ×170** (node1 sell tip),
1,100,000 ×11 (buy tip), 110,000 ×6 (Jito sell tip), plus one-off 1,500,000 /
3,300,000 / 11,000,000 / 35,000,000 and a single 59,299,200 Jito "bid" on the lone
`0x0e` buy. All consistent with `landing_engine.tip_table_lamports`.

**Correction to my own first pass:** 54 "tips" of 1 lamport were an artifact. They
are inbound dust from a third-party spam batch (19 System transfers, target SOL
delta **+1**, target not the fee payer). Three sampled transactions are not his at
all — the poller catches them because it polls by address. v2 counts a transfer as
a tip only when the target is the fee payer.

### Compute budgets — drifted from spec

| cu_limit | n | decode says |
|---|---|---|
| 150,000 | 52 | `0x1c` 150,000 ✓ |
| 250,000 | 43 | **not in the decode's table** |
| 100,000 | 36 | nonce-path sell ✓ |
| 160,000 | 29 | multicast sell ✓ |
| 351,498 | 11 | per-tx simulated (Engine A) |
| 500,000 | 8 | seen on `0x1c` ✓ |

The fixed 97,290 / 89,790 / 100,990 buy constants appear only 3 times total. The new
250,000 bucket (n=43) is presumably the Meteora/CPMM sell budget — **not established**.

---

## 6. Corpus-wide failure codes (all 10,655 signatures, zero credits)

| code | n | % of failures | meaning |
|---|---|---|---|
| `Custom(170)` | 2,010 | 32.6% | nothing to sell — duplicate copy (documented) |
| **`Custom(110)`** | 775 | 12.6% | **not in our error table** |
| `Custom(6042)` | 664 | 10.8% | pump `BuySlippageBelowMinTokensOut` |
| `Custom(0)` | 578 | 9.4% | `CreateAccountWithSeed` already in use (documented) |
| **`Custom(1120)`** | 491 | 8.0% | **not in our error table** |
| `Custom(3102)` | 433 | 7.0% | `0x1f` account closed (documented) |
| `Custom(481)` | 397 | 6.4% | slippage guard (documented) |
| `ProgramFailedToComplete` | 336 | 5.4% | panic on closed account (documented) |
| `Custom(8)` | 157 | 2.5% | not identified |
| `Custom(6004)` | 143 | 2.3% | not identified |

The two new codes map cleanly onto the two new venues:

- **`Custom(1120)` (0x460) fires only on `0x0c`** — 23 of 23 in the sample. It is
  the Meteora analogue of `170`.
- **`Custom(110)` (0x6e)** fires on `0x12` (18) and `0x07` (6). Router-emitted.
  Its precise meaning is **not established**.

---

## 7. What is NOT established

- **SOL value of the token-quoted entries.** Sizes are exact in quote-token units
  (3.1) but need per-token prices to express in SOL. Not fetched.
- **The follow list.** 2 wallets only. This is a sampling limit, not a finding.
- **Meaning of `Custom(110)`**, and of `Custom(8)` / `6004` / `6040` / `6000`.
- **Account layouts for `0x0c` and `0x12`.** I identified the payload and venue,
  not the account mapping; the seeded account was found by balance delta.
- **The 155.6 SOL → 1.11 SOL failure-cost change.** Real in the sample, but the
  mechanism (behaviour change vs failure-mix shift) is unresolved.
- **Exit-class proportions, PnL, ladder family frequencies.** 18 ladder groups is
  far too few; no class-level claim is made.
- **`0x1c` landing rate.** 0 of 20 landed here; the decode says 20 of 5,505. Same
  order, but n=20 establishes nothing.
- Entry→first-chunk offsets include negative values, meaning the matched "entry"
  was a re-buy, not the ladder's opening buy. No T+k classification is claimed.

---

## 8. Files

| file | purpose |
|---|---|
| `fetch_bodies.py` | streaming, resumable, credit-capped fetcher (≤5 in flight, 400 MB abort) |
| `decode_bodies.py` | v1 decoder |
| `decode_v2.py` | **corrected decoder** — tip attribution, new opcodes, hidden direct trades |
| `sigs_frozen.jsonl` | frozen copy of the signature list (10,655) |
| `bodies.jsonl` | 200 raw bodies, one JSON per line |
| `decoded2.jsonl` / `aggregates2.json` | v2 decode output and aggregates |
| `progress.json` | credit ledger, resumable |

All under
`/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/target_bodies/`.
`record_sigs.py` and its files were never written to; the live recorder is untouched.

---

## 9. Recommended next phase

Fetch the **full 10,655** for 10,655 credits (~5 min, ~74 MB) rather than a larger
sample. The two questions that a wider fetch actually resolves are the follow list
(currently 2 wallets) and the failure-cost contradiction — both are census
questions where more data is the answer. Everything else above is already at the
resolution where more *searching* would only produce confident noise.
