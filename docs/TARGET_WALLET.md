# The reversed target wallet — everything measured

Wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`. This is the dossier the live system copies from.
Every figure names its source. Three datasets exist, and they disagree in places — the newest wins:

| dataset | window | size | where |
|---|---|---|---|
| 48-hour decode | 2026-09-01/02 | 14,062 successful transactions, disassembly of his router | `research/ANALYSIS_REPORT.md`, `research/math_engine_blueprint.json`, `research/docs/verified/target_system.json` |
| census | 09-13 16:08 → 09-14 17:04 UTC (24.9 h) | 11,663 transactions **including the 57.6% that failed** | `research/docs/target_live/CENSUS_RESULT.md`, `census_decoded.jsonl`, `census_analysis.json` |
| full decode | 09-13 16:08 → 09-16 17:04 UTC (73 h) | 46,985 transactions — complete, including 4,509 of version 1 | `target_wallet/target_bodies/decoded3.jsonl`, `research/docs/target_live/ENTRY_LATENCY.md` |

He redeployed his router on 2026-09-09. The 48-hour decode predates that; where it conflicts with the
census, the census is what he does now.

## 1. What he is

A wallet-following sniper with two strategies, told apart by a lane byte he writes into every buy's
compute-budget instruction (7 bytes on buys: signal id u32, lane, attempt, class; 5 on sells):

| lane byte | landed entries (73 h) | slots since the coin was created | strategy |
|---|---|---|---|
| 1 and 0 | 1,420 | 84% in the creation slot, 16% the slot after | **creation snipes** of launches |
| 16 | 1,062 | 1% creation slot; 13% at 6–20; 29% at 21–100; 56% older than 100 slots | **wallet copies** on established coins |

The guarded copy-buy (opcode 0x1c) is always lane 16. On **sells** the lane byte takes the values 1, 2, 3
and 5 (tens of thousands of each on v0; first seen 09-13 16:08, the start of the census) — sell engines,
not strategies; their meaning is not established. His signal ids map to wallets one way (each wallet
has one id) but not the other (id 2386 covers two wallets).

## 2. How fast he is [measured: `ENTRY_LATENCY.md`]

Joined to our own five-day recordings on the same coins:

- **Creation snipes:** 89.5% land in the same slot as the earliest recorded buy in the creation slot;
  10% the next slot. His index minus the first recorded sniper's: p10 / p50 / p90 = **0 / 25 / 266**. In
  at least 10% of cases he is the first recorded buyer. Never ahead of the create.
- **Wallet copies** (the wallet named in account 19 of his guarded buy, 1,881 copies): 52% land in the
  tracked wallet's own slot, 33% the next, 2% at +2, 3% at +3–5, 10% more than 20 later. Same slot, his
  index minus theirs: **44 / 362 / 1,075**; never ahead; never at exactly +1. The tracked wallets
  themselves land at index p50 ~200 in those slots.
- A slot is 350 ms; blocks here hold at least ~1,400 transactions. +25 is under 10 ms; +362 under 100 ms.
- 694 of 739 guarded copies carry the tracked wallet's **positive post-buy balance** as the guard
  snapshot: he knew their buy size when he built the copy.

**Conclusion:** pre-confirmation-class sight — he sees transactions as the leader packs them, before the
block confirms — and direct-to-leader submission. Pre-execution sight (a tap before the leader executes)
is **not** established. See `research/docs/final_system/VISIBILITY_LATENCY.md`.

Two weeks earlier [48-hour decode]: same-slot inclusion in 100% of creation snipes, 27 / 93 / 379
indices behind the create, and backrun placements at exactly trigger-index + 1 on a bundle lane. The
bundle lane is gone; he is slower behind the create than he was, and still in the slot.

## 3. Entries [census unless noted]

Buys 3,033 of 11,277 own transactions in 25 h.

| route | copies | landed | failed | by intent (73 h) |
|---|---|---|---|---|
| direct pump `buy_exact_sol_in` | 1,039 | 281 | 758 | 691 intents, 277 landed (40%), 1.5 copies each |
| router 0x1c guarded buy | 694 | 4 | 690 | 35 intents, 4 landed (11%), ~20 copies each |
| direct pump `buy_exact_quote_in_v2` (token-quoted) | 688 | 325 | 363 | 605 intents, 323 landed (53%) |
| direct Meteora `BuyExactIn` | 278 | 127 | 151 | — |
| router 0x0e buy curve SOL | 176 | 175 | 1 | 173 intents, 172 landed (99%) |
| direct PumpSwap `buy_exact_quote_in` | 61 | 33 | 28 | 60 intents, 33 landed |
| router 0x22 guarded AMM buy | 45 | 0 | 45 | 1 intent, ~45 copies |
| router 0x1e buy curve quoted | 28 | 27 | 1 | 28 intents, 27 landed |
| direct Raydium CPMM `SwapBaseInput` | 24 | 18 | 6 | — |
| bundle fee carrier (ComputeBudget only, cu limit 304, ~0.125 SOL priority) | 77 | 77 | 0 | — |

**Sizes are a discrete ladder**, never a continuous function: 5.0 SOL (370 via 0x1c), 3.0 (252), 1.8
(189), 1.2 (137), 4.0 (105 + 36), 4.5 (71), 5.0 direct (71), 4.2 (63), 2.0 (86), 20.0 (45), 3.5 (44),
2.5 (30), 6.0 (17).

**The guard** (0x1c layout, `target_system.json`; 20 accounts): byte 1 deadline slot u64, byte 9 size u64,
byte 17 min tokens out u64, byte 26 tracked-wallet balance snapshot u64; account 2 mint, account 5 his
token account, **account 19 the tracked wallet**. 0x22 is the PumpSwap twin with the wallet at account 27.

**Why his guarded copies fail** (corpus error codes, 6,836 failures): Custom(170) 2,231 "nothing to
sell / duplicate copy"; Custom(110) 812 (router, meaning not established; on 0x07/0x12/0x09);
Custom(6042) 703 pump `BuySlippageBelowMinTokensOut`; Custom(1120) 515 (only on 0x0c, the Meteora
analogue of 170); Custom(3102) 454 (0x1f account closed); Custom(481) 452 slippage guard; Custom(0)
619 `CreateAccountWithSeed` already in use (the other copies of a multicast); Custom(8) 341;
ProgramFailedToComplete 328 (panic on a closed account); Custom(6004) 149.

**Compute budgets** (n): 250,000 (3,376, not in the old table, presumably Meteora/CPMM sells), 160,000
(2,490, multicast sell), 150,000 (2,072, 0x1c), 100,000 (628, nonce-path sell), 97,290 (239, direct buy
≤3 SOL), 200,000 / 550,000 / 500,000 (215 / 167 / 133), 304 (77, the bundle carrier). Fee identity
`fee = 5000 × signers + ceil(cu_price × cu_limit / 1e6)` holds on 11,277 of 11,277 (3,223 exercise the
priority term).

**Durable nonces** on some lanes (`B6hb9TFc…` engine A direct; `59YRdATe…`, `C6LciTeT…` engine B 0x0e;
`BqA2ayyT…` sells) and occasional Lighthouse assertions (`L2TExMFK…`) [census decoder tables].

## 4. Exits [census + `census_analysis.json`]

Sells are 7,818 of 11,277 (69%).

| route | venue | copies | landed |
|---|---|---|---|
| 0x1f | pump curve, token-quoted | 2,838 | 1,289 |
| 0x07 | pump curve, SOL | 2,634 | 1,229 |
| 0x0c | Meteora `LanMV9…` | 1,270 | 603 |
| 0x09 | PumpSwap | 622 | 293 |
| 0x12 | Raydium CPMM `CPMMoo8L…` | 454 | 208 |

**Chunk arithmetic:** every sell is "tokens to keep". `post_balance == tokens_to_keep` on **2,647 of
2,647** landed chunks; the grid `keep_k = R − (R // 100) · cumP_k` matches 1,969 of 2,647, the rest being
ladders that began before the window. Recovered ladders: [30,17,17,17,17] (the most common multi-chunk),
[35,30,30], [40,20,20], [40], [60], [35], [35,60], [40,40], [17×5], [20×4]; and fractional sequences
(e.g. [15.2,15.2,10.1×6]) consistent with a pre-window start, not established as new families.

**Timing:** 1,930 inter-chunk intervals; mode **8 slots** (400); 5–11 slots 1,410; 409 of ≥14 slots.
Ticks chain from the previous **landed** chunk. From the 48-hour decode, the named schedules:
quick 35/40% then the rest; the T+5/6 dump checkpoint (sell all if price < ~1.13–1.15× entry or net flow
since entry < ~1.9–2.6 SOL); TWAP 30/17×4/rest at T+10, 19, 28, 39, 49, 58; 40late at T+7, 13, 18, 28;
20×5 at T+13, 20, 28, 35, 41; 17×5+15 at T+18, 27, 35, 43, 51, 60. **No stop-loss.**

**Positions** (census window, 810 complete): hold p50 / p90 / p99 = **17 / 67 / 114 slots** (max 365);
~780 complete positions a day; chunks per position 1: 244, 2: 166, 3: 78, 4: 70, 5: 52, 6: 163; first
sell share 100%: 244, 40%: 176, 30%: 152, 35%: 117, 60%: 40, 17%: 23, 20%: 21, 33%: 13; closing venue
pump curve 777, PumpSwap 33. Exit type versus signal: 65% of positions use their signal's usual type;
only 5 of 53 signals with ≥5 positions always use one type — the market overrides the plan.

**The momentum-hold skip rule** (skip a scheduled tick when price ≥ 1.10× the previous chunk's price, or
net buying since it is still positive): of 409 gaps ≥14 slots, 253 contain no transaction of his, 91
contain other transactions, and **65 contain an attempted sell of that same coin** — a tick that fired
and failed. Status: **visible, not confirmed**; the predicate was never tested on price or flow. On our
own recorded rows it added nothing (5 of 639 cells positive against 122 negative,
`research/docs/study_final/interim_exit_replay/`). The price-only arm on the 90-slot tails is the study's
job (`TAILS_ANALYSIS_PLAN.md` §1b). What actually triggers each exit type is pre-registered in
`research/docs/study_final/TARGET_EXIT_TRIGGER_PLAN.md`.

## 5. Costs, tips and relays [census, 24.93 h]

| | n | fees | tips | per 24 h |
|---|---|---|---|---|
| landed | 4,782 | 27.91 SOL | 28.08 SOL | 53.89 SOL |
| failed | 6,495 | 13.12 SOL | 0 (6.77 SOL attached, **reverted**) | 12.63 SOL |
| total | 11,277 | 41.03 SOL | 28.08 SOL | **≈66.5 SOL** |

Failure cost is dominated by failed **buys**: direct `buy_exact_sol_in` 758 failures at 12,677,811
lamports each on average; the 5,000-lamport sell copies are cheap. **113.56 SOL of outbound transfers
are treasury sweeps** (to `9BhkaAyb…` and two others), not tips.

Relays (transfers / lamports on landed): node1-prefixed accounts 7,679 / 3.71 SOL; Jito 738 /
**17.32 SOL**; Helius Sender 590 / 4.61; Nozomi 580 / 2.00; J4cL8c22 443; LandXXx 441; bloom 137 / 0.24;
ste11 133; DiTm 89; Sp1x 86; Astralane 6; BNA 5. Tip constants: 1,000,000 × 8,440 (node1 sell tip),
1,100,000 × 1,343 (buy tip), 110,000 × 484 (Jito sell tip), 1,500,000 × 247, 100,000 × 98; priced
one-offs 51,120,000 × 34, 14,910,000 × 24, 97,270,000 × 10. Whether the node1-prefixed tip accounts
belong to node1.me is **not established** (five-character vanity prefix; not on node1's published list —
`NODE1_PROBE.md` §2).

## 6. Who he follows [full decode]

18 distinct wallets named in guards over 73 h (8 in the first 25 h). In the 25-hour census the copies
aimed at one named wallet ranged from 20 to 370. Those wallets are **not** creation snipers (0% creation-slot share) and land
mid-block (index p50 460–680). Which **creators** he snipes is not measured; the scorer's creator lane is
the analogue and the study prices it.

## 7. What changed after 2026-09-09, and what the design takes from it

- Six opcodes marked unused in the disassembly are live; **13 opcodes** run, on two program ids
  (`3hGfVcg8…` main: 0x07, 0x0e, 0x1c, 0x22, 0x1e, 0x20; `GsaJ3CwK…` sibling: 0x1f, 0x0c, 0x12, 0x0b,
  0x14; 0x09 on both). 0x0b / 0x11 / 0x20 never land (196 transactions).
- The "USDC" routes carry **42 quote mints**; USDC is 121 of 9,352 quote rows.
- Failure cost is ~6× lower than the 48-hour decode's 155.6 SOL / 48 h.
- The bundle/backrun lane is gone.
- **He adopted transaction version 1 on 2026-09-16** from 04:33 UTC: 2% of his transactions that hour,
  80% by 15:00. In the complete decode (46,985 rows): 41,200 v0, 26 legacy, 4,509 v1. His tail is
  present on 94% of v1 transactions and the fee identity held on 4,011 of 4,011 testable v1 rows. The
  recording (a version-0 subscriber) holds none of them; see `research/docs/study_final/TX_VERSION_1_BLINDNESS.md`.

**What the design copies:** the guard, tokens-to-keep chunking, discrete sizes, multicast landing with
per-relay flat tips, a treasury separate from the hot key, and the two-lane split. **What it does not
copy yet:** the venues beyond pump.fun and PumpSwap, quote-inventory trading, and the ladder families
themselves — those come from the study, not from imitation.
