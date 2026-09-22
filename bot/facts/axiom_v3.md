# Axiom's "new form", decoded — 2026-09-19

**Headline: Axiom did not change its envelope, its opcode or its byte layout. It started routing
pump.fun's NON-SOL-QUOTED bonding curves.** The 114 (now 213) `unknown` discards in the live shadow run
are pump.fun curve trades whose quote asset is an arbitrary SPL token (79% `DoGEV7LASBkQ…`), reached
through Raydium hops that convert SOL ↔ that quote. They are fully identifiable, and they are **not
copyable by the SOL-only Phase-2 system**. Decoding them buys back the meaning of the discard alarm,
not edge.

Correction to `bot/BUILD_LOG.md`'s last entry, which this file supersedes on these points: the data is
NOT `[u64 amount][u64 min_out][flags and hop bytes at the TAIL]` with "hop ids at the TAIL, not a
leading opcode". It is the **same `0x00` layout as `terminals.md` §4.3**, unchanged. The hex quoted
there (`9e7fdc06…0d0e`, "24 B") is `data[1..]` with the leading `0x00` dropped: `p1 u64@1`,
`p2 u64@9`, `is_sell u8@17`, `n u8@18`, `route u8[n]@19`, two client-config bytes at the end,
`len == 21 + n` exactly. `0d 0e` / `2d 2a` are the **first two route bytes**, not a tail.
The claim "about half of our biggest edge source is dark" is wrong in the way that matters: that half
is dark **and** untradeable on a SOL-quoted book.

## 1. Population and method [measured]

RPC only (no recording touched; `extract_terminal_frames.py` skips v1 and every Axiom envelope is v1).
`getSignaturesForAddress` on `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9`, paged, then
`getTransaction` (`jsonParsed`, `maxSupportedTransactionVersion: 1`, `confirmed`); inner-instruction
`data` decoded as **base58** (the trap in `scripts/analysis/README.md`); pump `TradeEvent` read at the
event self-CPI `e445a52e51cb9a1d` + `bddb7fd34ee661ee` with `decode.rs:1754` offsets.

| set | window | txs | Axiom `0x00` top-level ixs |
|---|---|---|---|
| **A (derivation)** | slots 448,408,535–448,408,856 | 1,500 | 1,058 well-formed + 439 `len != 21+n` |
| **B (out of sample)** | slots 448,406,125–448,406,193, ~10 min earlier, inside the shadow run's own window | 300 | 45 pump-curve |
| **C (the run's own discards)** | 50 sampled from the 213 `terminal=axiom, discard=unknown` rows of `bot/out/shadow1h_20260919T114452Z/triggers_20260919T114452Z.jsonl` | 50 | 50 |

**Envelope: v1 on 600 of 600** in the first block fetched (`"version": 1`); **0 of 600 carried a lookup
table** (`meta.loadedAddresses` empty) — consistent with trap 9, so every account index resolves from the
static keys. RPC spend: **2,024 calls ≈ 2,024 credits**.

## 2. The forms — there are two pump-curve blocks, told apart by the pump program's own spacing

Axiom carries the venue program **twice** in the instruction's account array (trap 2). Anchor on the
**lowest** index `p`. The gap between the two occurrences names the block:

| hop id | side | gap `p[1]-p[0]` | mint | bonding curve | quote mint | trader | n (set A) |
|---|---|---|---|---|---|---|---|
| `2c` | buy | **14** | `ta[p+5]` | `ta[p+6]` | — (none in the account list) | `ta[14]`, p=5 | 111 |
| `2b` | sell | **14** | `ta[p+5]` | `ta[p+6]` | — | `ta[14]`, p=5 | 94 |
| **`2d`** | **sell** | **30** | **`ta[p+6]`** | **`ta[p+15]`** | **`ta[p+7]`** | **`ta[p+18]`** | **250** |
| **`2e`** | **buy** | **31** | **`ta[p+6]`** | **`ta[p+15]`** | **`ta[p+7]`** | **`ta[p+18]`** | **237** |

Verifications, all set A unless noted:
- `ta[p+6]` is the mint and `ta[p+15]` **is** `PDA(["bonding-curve", mint], pump)` — **487 of 487**
  (set B 10/10, set C 47/47). The old block's `ta[p+6]` is the PDA of `ta[p+5]` — **205 of 205** (set B 35/35).
  The PDA check is the layout-free confirmation: it needs no event and no RPC.
- `ta[p+18]` is the `TradeEvent.user` — **487 of 487** (set B 10/10). `ta[1]` is that same wallet on
  **487 of 487**, and it is the fee payer on **482 of 487** (5 relayed).
- `ta[p+7]` is `TradeEvent.tail.quote_mint` — **50 of 50** sampled (20 `2d`, 30 `2e`).
- The `0x01` 10-byte WSOL-wrap sibling and the new 1-byte `0x05` / 9-byte `0x06` siblings are not trades.
- `len != 21 + n` is still a safe discard: **0 of 439** such instructions carried a pump CPI (set A),
  3 of 3 in set C. Keep the existing guard.

**Hop id → the program at `ta[5]` when that hop is first** [measured, 600 txs]: `2d`/`2c`/`2b` → pump
(107/56/20), `0d` → Raydium AMM V4 `675kPX9M…` (94), `2a` → PumpSwap (80), `0f` → Raydium CPMM
`CPMMoo8L…` (37), `07` → Raydium LaunchLab `LanMV9s…` (11), `0e` → Raydium CLMM `CAMMCzo5…` (3),
`00` → unwrap terminator. `2e` was never first, so its `ta[5]` was never observed.

**Route shapes carrying a pump curve leg** (set A, 1,058 ixs): `2d 0e 0d 00` 212 · `0d 0e 2e 00` 184 ·
`2c` 111 · `2b` 94 · `0d 2e 00` 39 · `2d 0d 00` 19 · `2a 2e 00` 10 · `2d 0e 00` 9 · `2d 2a 00` 6 ·
`0d 2a 2e 00` 4 · `2d 2a 0d 00` 4. Plus 189 PumpSwap routes (`2a` present, no curve hop) and 176 with
no pump venue at all.

## 3. Why the new block exists: the quote asset is not SOL

`TradeEvent.sol_amount == 0` on **487 of 487** `2d`/`2e` trades and on **0 of 205** `2b`/`2c` trades
(set B: 10/10 and 0/35). The event's tail quote block names a real quote mint on the new block and is
zeroed on the old one. `ta[p+7]` is **never WSOL — 0 of 544** (487 set A + 10 set B + 47 set C).

Quote mints seen at `ta[p+7]`, set A (487): `DoGEV7LASBkQbibMc5k5vKnTZoMg423GpJ5QtJEGfm7R` 386 (79%),
USDC `EPjFWdd5Aufq…` 55, `Ai66LHZG9M…pump` 16, `CARDSccUMFKo…` 10, `PEPEqnuuCDbB…` 9,
`pumpCmXqMfrs…` 8, `EKpQGSJtjMFq…` 3. Seven distinct quotes, 0 of them SOL.

That explains the routes exactly: **`2d` (a sell) is always hop 0 — 250 of 250, set B 1/1, set C 25/25**
(sell the coin for its quote, then Raydium-hop the quote back to SOL and unwrap); **`2e` (a buy) is never
hop 0 — 0 of 237, set B 0/9, set C 0/22** (wrap SOL, Raydium-hop into the quote, then buy).

Consequence for the SOL-denominated fields: on the new block, `fee` and `creator_fee` in the event are
quote-denominated too, so **no lamport reading of a `2d`/`2e` event is valid**. A decoder that treats
them as SOL invents prices.

## 4. Side — derivable without the trade event ✔

`data[17]`: `0` buy, `1` sell. Agrees with `TradeEvent.is_buy` on **692 of 692** across all four curve
hops in set A (`2b` 94, `2c` 111, `2d` 250, `2e` 237), **45 of 45** in set B, **47 of 47** in set C.
The existing `SideRule::AxiomByte` needs no change; only the route-slice allow-list does.
The hop id is redundant with it here but is not a substitute: dispatch on the **whole route slice**
(`terminals.md` §4.3), and read the side from `data[17]`.

## 5. Size — exact for `2d`, **not established** for `2e`

- **`2d` (sell, always hop 0):** `p1 == TradeEvent.token_amount` on **248 of 250**; `p1 >` on 2 of 250
  (Axiom's balance clamp, the known `edge_cases.sell_clamp`). Set B 1/1 `eq`, set C not cross-checked.
  So it is the same **upper bound, equal 99.2% of the time**, in base-token units —
  `SizeRule::DeclaredSellAt(1)` already covers it. Unchanged from `2b`.
- **`2c` (buy, always hop 0):** unchanged and still exact — `p1 - (sol_amount + fee + creator_fee)`
  ∈ {0, −1} on **111 of 111**, `p1 / sol_amount = 1.0125` on 107 of 111 (4 at 1.01251, rounding).
  Set B 17/17.
- **`2e` (buy, never hop 0): the pump leg's size is NOT in the top-level data. [open]** `p1` is the
  amount entering hop 0, which is a Raydium hop, not the pump leg. On `0d 0e 2e 00` it equals the
  `0x01` wrap sibling's u64 on **67 of 67**, yet on the three transactions inspected by hand it is
  *smaller than the pump leg's own fee field* (e.g. `MW4dz8vD…`: p1 = 990,000 against fee 1,164,829 +
  creator fee 367,841, both quote-denominated), so **what `p1` denominates on this route is not
  established** and must not be published as a size. The pump leg's real input is the quote amount
  produced by the preceding hops — unknowable before execution. `p2` is a min-out on the last hop and
  is never forwarded to pump (`terminals.md` §4.3), so it is not a substitute.

**Rule: publish a size only when the pump-curve hop is route[0].** That holds for `2c`/`2b`/`2d` and
fails for `2e`. Never infer `2e`'s size from `p1`.

## 6. The coin ✔

Mint at `ta[p+6]`, curve at `ta[p+15]`, **both in the static keys** (0 of 600 transactions used a
lookup table), and the curve is verifiable offline as `PDA(["bonding-curve", mint], pump)` — 544 of 544
across all three sets. The quote mint at `ta[p+7]` is what decides tradability, and it is in the same
static list. Nothing here needs an RPC round trip.

## 7. What to do, and the coverage it buys

**Proposed rule for `tier2.rs`** (not implemented here — the shadow run owns the compile lock):

1. Keep the `0x00` / `len == 21 + n` gate and the route-slice dispatch unchanged.
2. Add `AXIOM_HOP_CURVE_SELL_V3 = 0x2d` and `AXIOM_HOP_CURVE_BUY_V3 = 0x2e`, matched **anywhere in the
   route slice**, not only at position 0.
3. For those: `p = ` lowest index of `PUMP` in the account array; require the second occurrence at
   `p+30` (sell) or `p+31` (buy); `mint = ta[p+6]`; assert `ta[p+15] == PDA(["bonding-curve", mint])`;
   `user = ta[p+18]`; `side = data[17]` (and require it to agree with the hop id).
4. **`quote = ta[p+7]`; if `quote != WSOL` → `Tier2::Discard(DiscardReason::NonWsolQuote)`** — the
   reason the bot already has, and the honest one: identified, priced in another asset, not copyable.
   This is every `2d`/`2e` seen so far (544 of 544), so in practice the branch always ends here today.
5. Only if `ta[p+7] == WSOL` (never yet observed) does a `2d`/`2e` become a trade — and then a size is
   published **only** when the curve hop is `route[0]`.

**Coverage.** Of the live run's 213 `axiom / discard=unknown` rows, a 50-row systematic sample is
**47 new-block curve trades** (25 `2d` sells, 22 `2e` buys — every one with its curve PDA confirmed and
its quote non-WSOL) and **3 correctly-discarded `len != 21+n` non-pump payloads**. Extrapolated,
**~94% of the Axiom discards (≈200 of 213) become named, quote-classified rows** and the residual
`unknown` rate falls to roughly 6% of Axiom traffic, which is what the SPEC §11 alarm should be
watching. **None of them becomes a tradable trigger**: 0 of 544 is SOL-quoted.

What stays discarded: `len != 21+n` (non-pump hop payloads, 439 in set A, 0 with a pump CPI);
the 176 routes with no pump venue; the USDC routes already listed in `terminals.md`; and the
`2a`-only PumpSwap routes, which are handled by the existing AMM branch where the pool check passes.

**So the edge accounting is:** Axiom's *SOL-quoted* pump-curve flow (`2c`/`2b`) was never lost — the run
decoded 119 Axiom rows while discarding 213. The DECISIONS 41 figure (Axiom ≈ 60% of hot-buy edge) was
measured on SOL-quoted curve trades and is unaffected. The new form is additional, parallel traffic on
a book we do not trade.

## 8. Open, and the trap to carry forward

- **[open]** What `p1` denominates on a route whose hop 0 is not the pump leg (`2e`). Unresolved;
  publish no size there.
- **[open]** Whether `2d`/`2e` are pump's `buy_v2`/`sell_v2` instruction pair or a third pair. The
  instruction name in the event body is `"buy"`; the body is 366/367 bytes on `2e` and 401 on 17 of 20
  `2d` samples, so the tail differs between them. Not needed for the rule above, which keys on
  geometry and the PDA.
- **[open]** Whether a `2d`/`2e` route can ever be SOL-quoted. 0 of 544 so far. The rule tests
  `ta[p+7]` directly rather than assuming, so it degrades correctly either way.
- **[open]** Whether `[2e]` alone (a wallet already holding the quote token, buying directly) occurs;
  0 of 237. Its size rule would be unverified, so it must publish none until measured.
- **Non-stationary**: the new block was **10 of 45** pump-curve instructions in set B (22%, 10 minutes
  earlier) against **487 of 692** in set A (70%). The share moved sharply inside one hour; a discard-rate
  alarm calibrated on this morning's numbers will keep firing. Calibrate it on the *named*
  `non_sol_quote` counter, not on total Axiom volume.
- **Trap to add to `terminals.md` §7**: on the new Axiom curve block the pump program's two occurrences
  are **30 / 31** apart, not 14, and the mint sits at `p+6`, not `p+5`. A decoder that hard-codes the
  14-gap or the `+5` mint reads the wrong account — it will not fail loudly, because `ta[p+5]` on the
  new block is a real pubkey. Derive the curve PDA and compare; that is the only check that fails safe.

## 9. Reproduce

Scripts: `/tmp/claude-1000/-home-mdghlas-HFT-system/d7c30540-f3d9-4a8a-9a45-347dfe7d1615/scratchpad/ax3/`
(`getsigs.py`, `fetch.py`, `pda.py` — pure-python `find_program_address`, sanity-checked against pump's
known `Global` PDA `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` — then `f13.py` geometry/PDA/quote,
`f17.py` out of sample, `f18.py` the live run's own discards). They are session-scratch; promote the
three that matter to `bot/scripts/analysis/` before this file is cited by a decision that moves money.

---

## 10. Out-of-sample test — 2026-09-19, set D [measured]

Independent agent, fresh RPC pull, **no overlap with the derivation**. Verdict: **REFINED** — every
rule that moves money (side, accounts, size, exactness) replicates at 100%, and **two gating claims of
§2 and §7 are refuted**: the hop-id allow-list is incomplete, and `len != 21 + n` is not a safe discard.

### 10.1 Window and population

| set | slots | when | txs | pump-curve TradeEvents |
|---|---|---|---|---|
| A (derive) | 448,408,535–448,408,856 | ~12:34 UTC | 1,500 | 692 ixs |
| B (derive, earlier) | 448,406,125–448,406,193 | ~12:24 UTC | 300 | 45 ixs |
| **D (this test)** | **448,412,380–448,412,753** | **~12:52 UTC** | **1,850** | **452** |

Set D begins **3,524 slots (≈20.6 min) after set A's last slot** — disjoint from both derive windows.
Method identical to §1 (`getSignaturesForAddress` → `getTransaction` `jsonParsed`,
`maxSupportedTransactionVersion: 1`, `confirmed`; inner `data` as base58; pump `TradeEvent` at
`e445a52e51cb9a1d`+`bddb7fd34ee661ee`). An event is attributed to the Axiom instruction whose
top-level index equals the inner-instruction group index — a per-instruction match, stricter than
set A's "exactly one event in the transaction".

**Envelope:** v1 on **1,849 of 1,850** (1 legacy); **0 of 1,850 carried a lookup table**. §6 holds.
**RPC spend: 1,853 calls ≈ 1,853 credits.**

3,923 top-level Axiom instructions: 2,073 not `0x00` (siblings), 1,758 well-formed `0x00`, 92 `len != 21+n`.

### 10.2 Side — confirmed, 452 / 452 [measured]

`data[17]` (0 buy, 1 sell) agrees with `TradeEvent.is_buy` on **452 of 452**, **0 wrong**:
`2c` 250/250, `2b` 129/129, `2d` 30/30, `2e` 42/42, `21` 1/1. The hop-id cross-check also held on
450/450 of the allow-listed ids (`2d` sell 30/30, `2e` buy 42/42). §4 stands unchanged.

### 10.3 Accounts and geometry — confirmed, and it is the *only* thing that should gate

| check | result |
|---|---|
| gap `p[1]-p[0]` matched the hop id (14 / 30 / 31) | **450 / 450** |
| `curve == PDA(["bonding-curve", mint], pump)` | **452 / 452** |
| mint (`ta[p+5]` old, `ta[p+6]` new) == `TradeEvent.mint` | **452 / 452** |
| trader (`ta[14]` old, `ta[p+18]` new) == `TradeEvent.user` | **452 / 452** |
| `ta[1]` == that trader | **452 / 452** |
| new-block quote `ta[p+7]` is WSOL | **0 of 72** |
| `TradeEvent.sol_amount == 0` on the new block | **72 / 72**; `!= 0` on **380 / 380** old |
| "SOL-quoted **iff** gap 14" | **452 / 452** |

**False-positive test (new, not run in derivation).** The geometry anchor alone — lowest `PUMP` index
`p`, second occurrence at `p+14/30/31`, curve at `p+6`/`p+15` equal to the mint's bonding-curve PDA —
fires on **452 of 452** pump-curve instructions and on **0 of 1,398** Axiom `0x00` instructions that
carry no pump curve event. Perfect separation, no event and no RPC needed.

### 10.4 Size — 410 published, **410 exact, 0 bound-only, 0 violated** [measured]

Published only when the pump-curve hop is `route[0]`, exactly as §5 says:

| form | side | published | exact | declared > executed (bound) | **violated** |
|---|---|---|---|---|---|
| `2c` | buy | 250 | **250** (`p1 − (sol+fee+cfee) ∈ {0,−1}`) | — | **0** |
| `21` | buy | 1 | **1** (same identity, `p1/sol = 1.0125`) | — | **0** |
| `2b` | sell | 129 | **129** (`p1 == token_amount`) | 0 | **0** |
| `2d` | sell | 30 | **30** (`p1 == token_amount`) | 0 | **0** |
| `2e` | buy | **0** (never `route[0]`: 0 of 42) | — | — | — |

No clamp fired in this window (set A saw 2 of 250); the sell rule was exact, not merely an upper
bound, on all 159 sells. **Nothing over-stated.** `SizeRule::DeclaredSellAt(1)` keeps `PreconfSize::Bracket{hi}`
semantics, so even the clamp case stays a declared upper bound collapsed by the balance.

**`2e` counterfactual — the "not established" call is vindicated.** Had `p1` been published, it
**exceeds** the pump leg's own (quote-denominated) `fee + creator_fee` on **41 of 42** and falls
**below** on **1 of 42**. There is no consistent direction, so `p1` is not even usable as a bound on
this route. Publish no size — confirmed out of sample at n = 42, not 3.

### 10.5 Two refutations — the discard gates are wrong [measured]

The published rule (hop-id allow-list `{2b,2c,2d,2e}` **and** `len == 21+n`) identified
**450 of 452** (99.56%). Both misses are real pump-curve trades, verified field by field:

1. **Hop id `21` is still live.** `DECISIONS 45` recorded the renumber `21`→`2c`; **both ids run in
   parallel**. `5u6VwLJg3VGJSftMk6dW3hbDMUvu8jcC9Z5WcWdRpo5HfuMLQdyv7L6aAptwfDxcdqZjVJ1gUUf2vRojUHZgx2iB`
   — route `21`, len 22, gap 14, curve == PDA ✔, `data[17]=0` == buy ✔, `ta[14]` == `TradeEvent.user` ✔,
   `p1 = 2,025,000` vs `sol = 2,000,000` → ratio exactly 1.0125, identity exact. **1 of 380 old-block
   trades (0.26%).** An id allow-list drops it silently. `1a` (the old sell id) was **not** observed —
   0 of 452 — so nothing is claimed for it.
2. **`len != 21 + n` is NOT a safe discard.** Set A saw 0 of 439; set D sees **1 of 92**.
   `5jyPH1ocZmgw8HkazMGnNzXcJzaa9sUJsunzYG4dkpK53hsgAAfD5CMuhvDrHjgnRchgkcetXZ2r72NSW29ac4s8`
   — `data = 00 e54d9080e4000000 3d2da00100000000 01 04 2d0a0800 02000000000001000d 3200`, `n = 4`,
   route `2d 0a 08 00`, **len 35 = 25 + 10**: ten extra bytes sit between the route slice and the usual
   two config bytes (hops `0a`/`08` are unseen ids that evidently carry a payload). It is a genuine
   `2d` curve **sell**: gap 30 ✔, curve == PDA ✔, `data[17]=1` == sell ✔, `p1 == token_amount` **exactly**.

**Consequence for `tier2.rs` §7.** Keep `len == 21+n` as the *route-parse* precondition, but do **not**
let either it or the id allow-list be the thing that decides "this is not a pump trade". Gate on the
**geometry + PDA anchor** (10.3), which was 452/452 with 0 false positives, and use the hop id and the
length only as cross-checks that raise a named counter when they disagree. That inverts §7 steps 1–2:
id-first dispatch is the fragile half, and it is the half Axiom changes.

### 10.6 Coverage of Axiom's pump flow, set D

| | n | share of the 452 |
|---|---|---|
| identified by the geometry+PDA rule | **452** | 100% |
| identified by the published id/len rule | 450 | 99.56% |
| **tradable — SOL-quoted curve (`2c`/`2b`/`21`)** | **380** | **84.1%** |
| named but not tradable — non-SOL quote (`2d`/`2e`) | 72 | 15.9% |

Outside the curve: 1,398 Axiom `0x00` instructions carry no pump curve at all — 1,110 `2a 00`
PumpSwap routes (the existing AMM branch), 197 other no-curve routes, 91 non-pump `len != 21+n`
payloads. **0 PumpSwap `TradeEvent`s were counted**: PumpSwap uses different event discriminators, so
this measurement scopes to the bonding curve only and says nothing about the `2a` branch.

### 10.7 Open items moved [measured]

- **Non-stationarity is worse than §8 said.** New-block share of pump-curve trades: set B **22%**
  (10/45, 12:24) → set A **70%** (487/692, 12:34) → set D **15.9%** (72/452, 12:52). It swung 70 → 16
  in under twenty minutes. A discard-rate alarm on Axiom volume is useless; alarm on the named
  `non_sol_quote` counter, as §8 says, and expect that counter itself to be volatile.
- **Do the same wallets trade both books? Yes, but barely.** 221 distinct Axiom traders in set D:
  172 SOL-quoted, 53 quote-quoted, **4 in both (1.8%)**. The quote-quoted flow is almost a disjoint
  population, so it carries little information about the SOL-quoted positions we can hold. [measured]
- **Quote mints at `ta[p+7]` have rotated.** Set D's 72: `Xsv9hRk1z5ystj9MhnA7Lq4vjSsLwzL2nxrwmwtD3re`
  55, `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` 9, `DoGEV7LASBkQ…` 5, `XspzcW1PRtgf…` 1,
  `Ai66LHZG9M…pump` 1. `DoGEV7LASBkQ…` was 79% in set A and is 7% here; **no USDC at all**. Another
  reason nothing may hard-code a quote list — test `ta[p+7] == WSOL` and nothing else.
- Still **[open]**: what `p1` denominates on `2e`; whether `2d`/`2e` are pump's `*_v2` pair; whether a
  `2d`/`2e` route can be SOL-quoted (now **0 of 616** across A+B+C+D); whether `[2e]` alone occurs
  (still 0); what the `0a`/`08` hop payload in 10.5(2) contains.

### 10.8 Reproduce

`bot/scripts/analysis/axiom_v3/` — `pda.py` (pure-python `find_program_address`), `getsigs4.py`,
`fetch4.py` (fetch), `an4.py` (the published rule, per form), `dig4.py` (misses + coverage),
`sup4.py` (geometry-anchored rule, trader overlap), `fp4.py` (false-positive test).
Set `AX4_DIR` to a scratch directory; the key comes from `HELIUS_API_KEY` in the environment.

---

## 11. Adversarial attack on the SIDE and COIN rules — 2026-09-19, sets E / F / G [measured]

Independent red-team agent, fresh RPC, windows disjoint from A, B, C and D. Brief: **refute** side, coin,
wallet, CPI attribution, ALT exposure, AMM-vs-curve confusion and old-vs-new-form confusion.
**Verdict: the SIDE and COIN rules are NOT refuted** — no wrong coin, no wrong side, no wrong wallet in
780 fresh curve trades — but **three more gating claims fall, and the false-positive evidence is shown to
be scoped to successful transactions only.**

### 11.1 Populations

| set | slots | when | txs | Axiom `0x00` ixs | curve trades |
|---|---|---|---|---|---|
| **E** | 448,413,839–448,415,103 | ~13:01 UTC | 1,300 (stride-sampled from 5,742 successful) | 1,298 | **603** |
| **F** | 448,416,055–448,416,353 | ~13:06 UTC | **85 — every FAILED Axiom tx** in a 2,000-signature page | 85 | 34 fired |
| **G** | 448,390,324–448,390,721 | ~11:11 UTC (**1.8 h earlier**) | 220 | 219 | **177** |

RPC spend: **1,760 calls ≈ 1,760 credits** (7 pages of `getSignaturesForAddress` across three probes + 1,605
`getTransaction`). No recording read, no cargo, nothing under `bot/src/` touched.

### 11.2 The rules held, on every field, in both windows

| check (E + G) | result |
|---|---|
| `data[17]` (0 buy / 1 sell) vs `TradeEvent.is_buy` | **780 / 780**, 0 wrong |
| …and on set F's **reverted** transactions | **8 / 8** |
| `data[17]` ever a value other than 0 or 1 | **0 of 1,517** `0x00` instructions |
| mint (`ta[p+5]` old, `ta[p+6]` new) == `TradeEvent.mint` | **780 / 780** |
| `curve == PDA(["bonding-curve", mint], pump)` | **780 / 780** |
| trader (`ta[14]` old, `ta[p+18]` new) == `TradeEvent.user` | **780 / 780** |
| `ta[1]` == trader | **780 / 780** |
| trader is a signer / is the fee payer | 780 / 780 · **780 / 780** (no relayed tx in these windows) |
| SOL-quoted **iff** gap 14 | **780 / 780** |
| PUMP occurrences in an Axiom instruction's account list | **only 0 or 2 — never 1, never 4**, 3,135 ixs |
| a pump curve `TradeEvent` in a group that is *not* an Axiom top-level ix | **0 of 1,520 txs** |
| ≥2 pump curve `TradeEvent`s from one Axiom instruction | **0 of 780** |
| ≥2 firing curve instructions in one transaction | **0 of 1,520 txs** |
| `meta.loadedAddresses` non-empty (ALT) | **0 of 1,520** (running total **0 of ~3,970** across A+B+D+E+G) |
| mint / curve / trader / quote ever ALT-resolved | **0 / 0 / 0 / 0** |
| PumpSwap `2a` routes carrying PUMP in their account list | **0 of 378** — AMM legs cannot reach the curve branch |

**Old-vs-new confusion fails safe, and now it is measured.** On the 72 new-block instructions a stale
old-block decoder (`mint = ta[p+5]`, `curve = ta[p+6]`) reads pump's own `Global` PDA `4wTV1Ymi…` as the
"mint": wrong on **72 of 72**, and the bonding-curve PDA check rejects it on **72 of 72**. §8's trap is
confirmed: the PDA comparison is the only check that fails safe.

### 11.3 Three more refutations — all of them cost triggers, none of them can over-state

1. **`1a`, the old sell id, is live.** §10.5 recorded "`1a` … was **not** observed — 0 of 452 — so nothing
   is claimed for it." Set E has **3 of 550 old-block trades (0.55%)**, e.g.
   `5S26dkT3wVQietgtgZ3aeM9iNUT4TzpyEoii2VvsNN36m7XFGKFSjzfa4ZNLXADELYLgvU8V7Y41KRQC8vrG8ZU5` — route `1a`,
   gap 14, curve == PDA ✔, `data[17]=1` == sell ✔, `p1 = 22,000,000 == token_amount` exactly. So **four**
   curve-buy/sell id pairs run in parallel (`21`/`1a` and `2c`/`2b`). The shipped `tier2.rs` happens to
   accept `[1a]`; the §2 table and the §7 allow-list do not.
2. **An allow-listed hop id is not even necessary.** `Fcz1iKCa3Fbx8D2mEo9BDEr7UGViuta3vQY1Rgsh2g7TD6LyYH2U511eH2Fhb853zZYFRdJgEWVScaQS9MUcLF4`
   — route **`0a 0a 00`**, `n = 3`, **len 36 ≠ 21 + n**, gap 31, curve == PDA ✔, `data[17]=0` == buy ✔ —
   is a genuine new-block curve **buy** carrying **no curve hop id at all**. Independent second instance of
   §10.5(2) (`len != 21+n` is not a safe discard) and the first with no allow-listed id. The same
   `0a`/`08` family recurs in set F (`0a 0a 00` ×4, `2d 0a 08` ×2).
3. **`p` is not 5 on the new block.** `ta[5] == PUMP` on **41 of 41** `2d` (gap 30, always route[0]) but on
   **0 of 31** `2e` (gap 31): p ∈ {15, 27, 34, 35, 37, 39}. The shipped detector's anchor
   (`anchor = ta(view, ix, 5)`, `tier2.rs:539`) therefore cannot be kept when §7/§10.5's geometry rule is
   implemented — the anchor must be "lowest index of PUMP", never a fixed index. (No wrong read follows:
   today those routes are discarded.)

### 11.4 The one real hole: the false-positive test excluded every failing transaction [measured]

§10.3's "fires on 452/452 real curve trades and **0/1,398** non-curve instructions" was computed on
**successful transactions only** — as was every set before it (`getSignaturesForAddress` results were
filtered to `err is None`). Set F is the missing slice: **all 85 failed Axiom transactions** from one
2,000-signature page (4.25% of Axiom traffic).

- The geometry+PDA anchor **fires on 34 of 85**, and **all 34 are phantom** — the transaction reverted, so
  no trade occurred. 26 carry no `TradeEvent` at all; 8 carry one that was rolled back (and on those 8 the
  side, mint and trader all matched, 8/8 — the bytes are right, the trade is not).
- **14 of the 34 are SOL-quoted (gap 14)** — the tradable class: 10 buys, 4 sells.
- Scaled by the population shares (85 failed / 1,915 successful per 2,000 signatures, with 547 of 1,300
  successful txs firing SOL-quoted): phantom triggers are **≈1.7% of all SOL-quoted Axiom triggers
  (14 of ~820)** [measured, one window].
- On the **pre-confirmation lane this is a floor, not a ceiling**: preconf delivers the transaction before
  anyone knows whether it lands, so the reader sees this population *and* the transactions that never land
  at all. The bot's own preconf hit-rate counters are the only way to size it (§3.2 "measure before relying").

Failure codes seen: `Custom: 100` (39), `Custom: 103` (16), `Custom: 1` (9), `Custom: 6022` (4),
`InsufficientFundsForRent` (3) — slippage and funding, i.e. exactly the copy-worthy-looking trades.

### 11.5 What is still **not established** [open]

- **Two curve legs in one Axiom instruction.** Never observed (0 of 780 here, 0 across A/B/C/D). If it ever
  happens, `data[17]` is a **single byte for the whole route** and cannot carry two sides, and the
  lowest-PUMP anchor names only the first block's mint. A rule that keys on geometry must therefore also
  require **exactly two PUMP occurrences** and refuse anything else — that guard costs nothing today
  (3,135 of 3,135 instructions have 0 or 2) and is the only thing standing between the coin rule and this form.
- **Relayed transactions.** 0 of 780 here had fee payer ≠ trader (set A had 5 of 487). The trader rule reads
  the account, not the payer, and was right in both; but `ta[1] == trader` is a *coincidence of these
  windows*, not a verified invariant, and must stay a cross-check, never the source.
- Whether a `2d`/`2e` route can be SOL-quoted: now **0 of 688** across A+B+C+D+E+G.
- Envelope: **3 of 1,520 Axiom transactions are version 0** (all one-byte `05` non-trades, 0 ALTs). "Every
  Axiom envelope is v1" is false at the 0.2% level; it remains true that no Axiom transaction has ever
  carried a lookup table.

### 11.6 Reproduce

`bot/scripts/analysis/axiom_v3/redteam5/` — `getsigs5.py`, `sigs_err.py` (paged, keeps the **failed**
signatures), `f5.py` / `f5b.py` (fetch), `a5.py` (all side/coin/wallet/ALT/attribution counters),
`dig5.py` (anomalies), `af.py` (the failed-transaction population), `silent.py` (stale-decoder and
`p`-distribution test). `AX5_DIR` points at a scratch directory; the key comes from `HELIUS_API_KEY`.
