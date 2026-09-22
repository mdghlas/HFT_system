# GMGN — verified decode (2026-09-19)

Companion to `gmgn_verified.json`. Everything here is a count from one of three read-only samples;
the scripts and the raw bodies are in `gmgn_decode/`.

## 0. The two programs are two different products

The scorer's route table (`scorer/src/route.rs`) maps both ids to one label, `gmgn`. They are not
one terminal. Each program says what it is in its own revert log:

| program | crate (from its AnchorError log) | what it is |
|---|---|---|
| `GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb` | `programs/gmgn-pump-fun/src/instructions/buy.rs:229` | a thin pump.fun **bonding-curve proxy**: two instructions, SOL quote only |
| `GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1` | `programs/gmgn-solana-dex-swap/src/instructions/swap.rs:263` | GMGN's **multi-venue aggregator**: one `swap`, a route blob, 65.6% of its traffic never touches pump.fun |

## 1. Which one carries our follow list's traffic

`gmgn` is the 5th route by volume in the archive: 6,389 of 219,101 lane-W trigger rows (2.9%) over the
newest 20 hourly files (`triggers_20260915T221718Z` … `triggers_20260916T172114Z`, slots
447,361,348–447,583,884). 320 of those rows were resolved to signatures
(`getBlock(slot, transactionDetails=signatures)[lead_txi]`) and fetched:

| venue | GMgnVFR8 | GMGNreQc |
|---|---|---|
| pump.fun SOL bonding curve | **272** | 18 |
| pump.fun non-SOL-quoted curve | 0 | 10 |
| LaunchLab | 0 | 20 |

**On the pump.fun SOL curve the follow list's gmgn traffic is GMgnVFR8: 272/290 = 93.8%.**
GMgnVFR8 was never seen off that curve, and never on PumpSwap (0 AMM CPIs in 722 instructions).

## 2. GMgnVFR8 — the instruction table

Both instructions are **24 bytes of data and exactly 18 accounts**, and both reuse pump.fun's own
discriminators. Accounts 0…15 (buy) / 0…13 (sell) are pump.fun's own account list in IDL order.

| side | disc | `u64 @8` | `u64 @16` | verified |
|---|---|---|---|---|
| buy | `66063d1201daebea` | **SOL lamports in, fee-inclusive** | min tokens out (0 = none, 12/513) | 526/526 shape |
| sell | `33e685a4017f83ad` | **raw token amount, exact** | min SOL out, forwarded verbatim | 196/196 shape |

Relations against the inner pump CPI and the `TradeEvent`:

| claim | count |
|---|---|
| inner `buy.max_sol_cost == u64@8 + 1` | 513/513 |
| inner `buy.amount` (tokens) computed on chain `== TradeEvent.token_amount` | 513/513 |
| `u64@16 <= TradeEvent.token_amount` | 513/513 |
| `u64@8 == TradeEvent.sol_amount + fee + creator_fee` | 368/513 exact, 512/513 within 0–2 lamports |
| `u64@8 / TradeEvent.sol_amount == 1.0125` (the 125 bp pump fee) | p50 1.0000 of the ratio to `max_sol_cost` |
| inner `sell.amount == u64@8` | 194/194 (no clamping on any landed sell) |
| inner `sell.min_sol_output == u64@16` | 194/194 |
| `accounts[2] == TradeEvent.mint` | 707/707 (both sides) |
| `accounts[6] == TradeEvent.user == fee payer` | 707/707 |

**The trap.** pump.fun's own `buy` with the *same* discriminator is `(amount = TOKENS out, max_sol_cost)`.
GMGN's is `(sol_in, min_tokens_out)` — opposite meanings in the same byte positions. Route by program
id first; a discriminator-only decoder reads 0.9 SOL as 900,000,000 tokens. The sell does coincide with
pump's own `sell(amount, min_sol_output)`.

**Where the SOL goes inside the instruction** (as a fraction of `u64@8`): bonding curve 0.98765,
pump fee recipient 0.00469, instruction account 17 0.00469, creator vault 0.00296 — sum 1.0. So
`u64@8` is exactly the SOL leaving the wallet into pump.fun. GMGN's own fee is a **separate top-level
system transfer of exactly 1.00% of `u64@8`** (531 occurrences); the relay tip is a second, variable
top-level transfer.

Account 16 varies per transaction, receives nothing, and several of its values do not exist on chain —
**not established**. Account 17 is a pump fee-program account (owner `pfeeUxB6…`, 208 bytes) that takes
half the protocol fee; `5YxQFdt3…` on 492/513 buys and 194/194 sells.

## 3. Reading it from a raw pre-confirmation frame

**721 of 722 GMgnVFR8 instructions resolve every account from the static account keys** (zero
`loadedAddresses`; one buy used 9), and the program id is never in a lookup table. Side, size, mint and
wallet therefore come straight out of the frame:

```
side  = data[0..8] == 66063d1201daebea ? BUY : data[0..8] == 33e685a4017f83ad ? SELL : unknown
size  = u64_le(data[8..16])          // BUY: lamports into pump (fee-inclusive). SELL: raw tokens.
floor = u64_le(data[16..24])
mint  = accounts[2]   curve = accounts[3]   user_ata = accounts[5]   user = accounts[6]
```

This is the only terminal decoded so far whose buy size is the **SOL amount itself** rather than a
token amount or a bracket. No logs, no inner instructions, no events, no dedup key.

GMGNreQc is the opposite: its accounts come out of lookup tables (only 11/450 instructions use none),
its `u64@8` is the *route's* input amount in the input token's units — an upper bound on a single-leg
sell (54/54, exact on 34/54), not even an upper bound on a buy (59/100) — and on multi-leg routes it is
the first leg's input, which matched the pump leg on only 74/161. Treat a GMGNreQc trigger as
size-unknown from the frame and confirm it on the LaserStream trade event.

## 4. Failure census (1,000 signatures each)

| | GMgnVFR8 | GMGNreQc |
|---|---|---|
| slots | 448,287,608–448,292,587 | 448,290,356–448,292,633 |
| failed signatures | **20 / 1,000 = 2.0%** | **42 / 1,000 = 4.2%** |
| bodies decoded | 450 | 450 |
| dominant reason | `6002 MinAmountOutNotReached` (GMGN's own buy check) ×10 | `6009 MinAmountOutNotReached` ×23 |
| other reasons | pump `6021 NotEnoughTokensToBuy` ×2, pump `6003 TooLittleSolReceived` ×1, pump `6023` ×1, system `Custom 1` ×1 | `Custom 1` on the GMGN ix ×4, on a system transfer ×3 |
| versions | 447 legacy, 1 v0, **2 v1** | 439 v0, 5 legacy, **6 v1** |

2.0% is the cleanest terminal measured here (Padre ≈19% of unique intents, the target wallet 57.6%).

**No multicast.** At most two transactions share a `(slot, fee payer)` — 5 such pairs for GMgnVFR8, 1
for GMGNreQc — against Padre's 536/1,000 duplicate copies. No dedup key is needed for GMGN.

**Neither program ever places a pump.fun or PumpSwap instruction top-level** (0/450 and 0/450), unlike
Padre on the AMM. Every trade is a CPI from the GMGN program.

Both already emit **transaction version 1**; every subscription and fetch must ask for
`maxSupportedTransactionVersion: 1` (`research/docs/study_final/TX_VERSION_1_BLINDNESS.md`).

## 5. What this changes in the scorer

1. `route.rs` merges two different products under one label — every per-route statistic for `gmgn` is a
   mixture. Split into `gmgn-pump` and `gmgn-dex`.
2. `preconf.rs` has a router row for GMGNreQc and **none for GMgnVFR8**, which is the program that
   carries 93.8% of the pump-curve gmgn flow and whose side and size are exact and layout-free.
3. `pump_invoker_census.json`'s "unverified — likely a second GMGN program" for GMGNreQc is confirmed
   and can be named `gmgn-solana-dex-swap`.

## 6. Not established

Instruction account 16 on both GMgnVFR8 instructions; GMGNreQc's route-leg encoding from byte 44 and
the meaning of its `u64@16`; whether GMgnVFR8 refuses graduated coins or GMGN simply routes them
through GMGNreQc; whether GMgnVFR8 clamps an over-balance sell (no landed sell was clamped and the
sample held two failed sells); GMGN's full error table; whether the 1.00% service fee is also charged
on sells.
