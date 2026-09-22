# Signal study and execution design (addendum to MATH_ENGINE_V2)

Companion: `docs/signal_study/` (every table below and more slices, as JSON), `math_engine_v2.json` (section `signal_study_calibration` added), `recovered/session3/` (scripts, the six-hour trade dataset in compact form, and the 110,277 per-trigger rows for your own slicing).

Tags: **[measured]** = computed on the new unbiased dataset of section 2; **[proven]** / **[strong]** = from the target's 48 h; **[math]** = curve arithmetic; **[docs]** = Helius documentation; **[design]** = proposal.

All returns below are **SOL of profit per 1 SOL of position**, net of pump fees (1.25% per side) and relay tips, for a copy entry that lands right behind the trigger unless a position is stated. "Win" is the share of positions with positive net profit.

---

## 1. The short answers

**Your conviction idea is half right, and the half that is wrong is the interesting part.** A buy that is a large share of the buyer's balance is a *negative* signal: buys that were 60% or more of the buyer's SOL returned −0.005 per SOL with a 24% win rate, while buys that were under 5% of the buyer's balance returned +0.057 with 52% **[measured]**. Followers copy rich wallets, not brave ones. What does predict flow behind you is absolute size into a shallow curve that is already active: buys of 3 SOL or more into curves holding at most 10 SOL real, with other buyers already present, returned +0.51 per SOL (61% win, n = 311). The terminal matters exactly as you guessed, but as an identity signal: Axiom buyers are followed (+0.053, 55% win), pump mobile buyers are not (−0.017, 14% win). A sudden single-wallet spike out of a quiet window is *worse* than a buy into a crowded window (+0.033 at 38% win vs +0.042 at 48%).

**The most extractable signal is still identity, and the list builds itself.** A walk-forward creator score computed from nothing but the previous hours of the same stream (a creator whose earlier launches drew a median of at least 1 SOL in the five slots after the dev buy) produced 940 launches in six hours with **+0.34 per SOL and a 96% win rate** when the copy lands directly behind the dev buy, +0.22 one position later, +0.12 two positions later, +0.05 three later **[measured]**. A walk-forward hot-wallet score (two or more earlier scored buys, median follow-through at least 1 SOL, hit rate at least 50%) produced 2,521 wallets and 7,970 triggers in six hours; with size at least 2 SOL on curves at most 20 SOL real that class returned +0.26 per SOL at an 80% win rate, 139 opportunities per hour. You do not need a list or a per-wallet backtest; you need a scorer that runs on the stream.

**What decides every trade is the flow that lands behind your fill in the same slot (G), and Preconfirmations let you see it before the slot closes.** Across all classes: G at least 1 SOL → +0.25 to +0.42 per SOL with a 94 to 99% win rate; G below 0.5 SOL → −0.013 to −0.022 with a 10 to 24% win rate **[measured]**. The "god mode" exit is therefore not a price rule. It is: no flow behind you by the end of the fill slot → exit at T+1 and pay only fees; flow behind you → hold while each slot's net flow stays positive and sell everything on the first non-positive slot, a 10% drawdown from the peak, or the creator's pending sell. That policy ("flow") beat every fixed schedule on every class, by a small margin, and reached 55 to 60% of the oracle.

**The target overpaid for nothing.** Its median priority fee on landed buys was 0.006 SOL against a population median of 0.000125 SOL for successful buys of 1 SOL or more, and it landed at a median block index of 673 **[measured]**. Block position is worth real money at a creation (each buy ahead of you costs 0.06 to 0.09 SOL per SOL of size), but position is bought with arrival order and backrun bundles, not with priority fees.

---

## 2. The dataset behind this document

Six one-hour windows spread across the target's 48 hours (start slots 443300000, 443390000, 443480000, 443570000, 443660000, 443750000, each 9,000 slots), every **successful** pump.fun bonding-curve transaction (Helius `getTransactionsForAddress` with `status: succeeded`), decoded from the on-chain TradeEvent so the router does not matter:

| Item | Value |
|---|---|
| Trades | 745,770 |
| Mints traded | 14,299 |
| Creations inside the windows | 6,685 (1,114 per hour) |
| Candidate triggers (buys of 0.3 SOL or more, 20 slots of forward data) | 110,277 |
| Trades per slot p50 / p90 | 13 / 24 |
| Router shares among conviction buys | Axiom 40%, direct 30%, Padre 9%, pump mobile 8%, GMGN 2% |

Simulation: a 1 SOL exact-in copy at the reserves right after the trigger (block index +1) unless stated; pump fees 1.25% per side; tips 0.0011 SOL on the buy and 0.001 per sell; exits at end-of-slot reserves with our own fill's impact carried through; our effect on other participants' behaviour is not modelled (an upward bias, small at 1 SOL, larger at 3 SOL). Mayhem-mode coins are excluded from every class (they lose: −0.03 to −0.08 per SOL). Exit policies: `T1` sell all at the end of the next slot; `T5`; `v2` as in MATH_ENGINE_V2; `flow` as defined in section 5; `oracle` sell all at the 20-slot maximum (upper bound); `v2_late` fill at the end of the trigger slot instead of behind the trigger.

Two sanity checks against reality: the target's own fills, replayed under `T1`, give +0.047 per SOL at 57% win (n = 261), consistent with its measured net of +0.08 to +0.11 per SOL under its own tuned exits; and the position sweep reproduces its creation results exactly (see section 4).

---

## 3. Your "conviction buy" idea, measured

Non-creator buys of at least 1 SOL on existing curves, copy behind the trigger (n = 27,610; overall +0.036 per SOL, 43% win):

| Slice | n | T1 | win | G p50 | Reading |
|---|---|---|---|---|---|
| Size 1–2 SOL | 21,675 | +0.027 | 44% | 0.05 | retail; nothing follows |
| Size 2–3 | 3,903 | +0.027 | 40% | 0.00 | same |
| **Size 3–5** | 1,752 | **+0.151** | 46% | 0.09 | whales get copied |
| Size 5–10 | 256 | +0.124 | 41% | 0.00 | |
| Share of balance < 5% | 8,927 | **+0.057** | **52%** | 0.49 | rich wallet |
| Share 5–15% | 6,160 | +0.036 | 47% | 0.17 | |
| Share 30–60% | 3,507 | +0.027 | 38% | 0.00 | |
| **Share ≥ 60%** | 3,729 | **−0.005** | **24%** | 0.00 | all-in degen, no followers |
| Curve < 2 SOL real | 1,101 | +0.109 | 46% | 0.01 | |
| Curve 2–5 | 1,548 | **+0.100** | **58%** | 0.60 | |
| Curve 5–10 | 3,479 | +0.075 | 56% | 0.49 | |
| Curve 10–20 | 6,716 | +0.050 | 53% | 0.39 | |
| Curve 20–40 | 8,715 | +0.017 | 38% | 0.00 | |
| Curve ≥ 40 | 6,051 | −0.004 | 29% | 0.00 | never |
| Token age 2–10 slots | 3,027 | +0.093 | 60% | 0.89 | creator sells within 20 slots in 69% |
| Age 10–50 | 5,965 | +0.048 | 54% | 0.55 | |
| Age ≥ 300 | 12,240 | +0.017 | 33% | 0.00 | |
| Via Axiom | 11,128 | **+0.053** | **55%** | 0.83 | followed |
| Via Padre | 2,549 | +0.033 | 51% | 0.40 | |
| Direct pump instruction | 8,276 | +0.037 | 35% | 0.00 | bots |
| Via pump mobile | 2,171 | **−0.017** | **14%** | 0.00 | retail, nobody follows |
| Via Jupiter / DFlow | 699 | −0.014 | 18% | 0.00 | |
| Quiet window (no other trade in the previous 400 ms) | 6,876 | +0.033 | 38% | 0.00 | the "sudden spike" is not special |
| Crowded window (2+ other buyers) | 12,611 | +0.042 | 48% | 0.22 | |

Threshold sweep (all combinations of size, share, curve depth, quiet/crowded, age with at least 150 samples), best by mean **[measured]**:

| Rule | n | T1 | win | per hour |
|---|---|---|---|---|
| size ≥ 3, curve ≤ 10 SOL, crowded | 311 | +0.51 | 61% | 52 |
| size ≥ 3, curve ≤ 20, crowded | 677 | +0.34 | 60% | 113 |
| size ≥ 3, curve ≤ 20, crowded, age ≤ 300 | 523 | +0.22 | 63% | 87 |
| size ≥ 3, curve ≤ 20, crowded, trigger wallet **not** hot | 242 | +0.36 | 58% | 40 |
| size ≥ 2, curve ≤ 10, quiet | 307 | +0.25 | 46% | 51 |

So the anonymous version of your idea is real but second-tier: about +0.35 per SOL at a 58 to 61% win rate, with flow behind you in only 45% of cases (versus 94% for good creators). Its role in the engine is a size-limited third lane, and a confirmation for the identity lanes.

---

## 4. Which strategy extracts the most SOL, and the ones you did not mention

Ranked by profit per SOL at the fill position you can realistically buy, with the opportunity rate **[measured]**:

| Class (walk-forward, no external list) | n / 6 h | per hour | pos +1 | pos +2 | pos +3 | pos +4 | win at +1 | P(G ≥ 1) | creator sells ≤ 20 slots |
|---|---|---|---|---|---|---|---|---|---|
| **Good creator**, dev buy 2–10 SOL | 829 | 138 | **+0.34** | +0.22 | +0.12 | +0.05 | 96% | 94% | 89% |
| Good creator, any dev buy | 940 | 157 | +0.32 | +0.20 | +0.11 | +0.05 | 95% | 91% | 87% |
| Unknown creator (first launch seen), dev buy 2–10 | 449 | 75 | +0.26 | +0.17 | +0.10 | +0.05 | 69% | 63% | 66% |
| Bad creator (prior launches drew < 0.5 SOL) | 563 | 94 | +0.02 | 0.00 | −0.01 | −0.02 | 21% | 15% | 41% |
| **Hot wallet**, size ≥ 2, curve ≤ 20 | 835 | 139 | **+0.26** | n/a | n/a | n/a | 80% | 75% | 59% |
| Hot wallet, curve ≤ 20, age ≤ 300 | 4,349 | 725 | +0.21 | | | | 78% | 67% | 50% |
| Hot wallet, strict (3+ prior, median ≥ 1.5, hit ≥ 60%) | 3,764 | 627 | +0.21 | | | | 77% | 68% | 39% |
| Hot wallet, any | 7,970 | 1,328 | +0.14 | | | | 69% | 57% | 32% |
| Anonymous, size ≥ 3, curve ≤ 20, crowded, not hot | 242 | 40 | +0.36 | | | | 58% | 45% | 33% |
| Impulse (3+ buyers, ≥ 3 SOL, no sells), trigger is hot | 6,126 | 1,021 | +0.13 | | | | 63% | 49% | 47% |
| Impulse, trigger not hot | 7,955 | 1,326 | +0.06 | | | | 45% | 31% | 33% |
| Cold wallet (prior median follow-through < 0.5) | 44,348 | | −0.01 | | | | 25% | | |
| The target's own fills (for reference) | 261 | 44 | +0.05 | | | | 57% | | 47% |

Position decay for creation snipes, all launches with a dev buy (n = 2,802): +0.225 at +1, +0.140 at +2, +0.077 at +3, +0.031 at +4, −0.002 at +6. The target lands at +4 on average (three buys ahead) and its creation fills replay at +0.036: the model and its reality agree, which means **the whole creation edge is block position**, and each position is worth about 0.06 to 0.09 SOL per SOL of size on 2 to 10 SOL launches. That is your bid ladder. Two cautions: 63% of launches already have a buy at the very next index and a median 2 SOL sits in the contiguous block right after the create (the launch bundle or the fastest snipers), so treat +2 as the realistic target and +1 as the prize of a backrun-bundle auction (the target won it 29 of 31 times at a 0.035 SOL tip); and position decay was measured for creations only, cut-ins have fewer competitors at the trigger and the +1 numbers are closer to reality there.

Profit per SOL was flat from 0.5 to 3 SOL of size in the replay (+0.225 → +0.218 for creations) because follow-through is large relative to the position; the replay does not model the followers you scare off with a 20% price impact, so keep the impact cap of MATH_ENGINE_V2 (20% at grade A, 2.9 SOL on a fresh curve).

Strategies you did not mention:

1. **Self-building lists.** The two identity classes above used nothing but the stream's own past. Run the scorer from slot one; after a few hours you have hundreds of good creators and thousands of hot wallets, refreshed continuously, with no per-wallet backtest. The target's 203 creators and 82 whales are a subset of this.
2. **The exit is the strategy.** Section 5 shows that given flow behind you the win rate is 94 to 99% under a one-slot flip, and without it the loss is capped at fees. Everything else (chunk ladders, price targets, stops) is second order.
3. **The creator's sell is predictable.** On good-creator launches the creator sells within 20 slots 89% of the time; on 2 to 10 SOL launches 78%. The launch is a scripted pump-and-dump with a public schedule; the engine's job is to be out before the dump, which the pending-sell detection does in the same slot.
4. **Not worth a lane.** Copying the target itself (+0.05 per SOL), quiet single-wallet spikes (38% win), buys into curves above 40 SOL real (negative), mayhem coins (negative), pump-mobile and Jupiter/DFlow buyers (negative).

---

## 5. Exit logic ("god mode"), measured

What decides the outcome is G, the net SOL that lands behind your fill before the fill slot ends **[measured, one-slot flip]**:

| Class | G < 0.5 SOL | G 0.5–1 | G ≥ 1 |
|---|---|---|---|
| Creation (n = 1,197 / 80 / 1,525) | −0.013, win 10% | +0.027, win 95% | **+0.42, win 99.3%** (p10 +0.12, p90 +0.76) |
| Hot wallet (2,737 / 711 / 4,522) | −0.014, win 24% | +0.022, win 70% | **+0.26, win 95%** |
| Impulse 3+ buyers (7,191 / 1,388 / 5,502) | −0.022, win 18% | +0.017, win 67% | **+0.25, win 94%** |

With Preconfirmations you observe G while the slot is still open (every frame with a higher `transaction_index` on your mint after your own frame). The rules:

1. **No flow (G < 0.5 by the end of the fill slot, or any pending sell on the mint):** sell everything immediately so it lands in the next slot. Expected result −0.013 to −0.022 per SOL, i.e. fees. This replaces the target's T+5/6 dump (which cost it −46 SOL on 590 positions because it waited five slots for the same information).
2. **Flow (G ≥ 1):** hold. From T+1, sell everything on the first slot whose net flow (buys minus sells) is ≤ 0, or when price ≤ 0.90 × the peak since entry, or at T+10 at the latest. This is the `flow` policy.
3. **Creator or trigger wallet pending sell of ≥ 0.5 SOL:** sell everything, same slot. In the replay this exit fired on 1,214 of 2,802 creations with a mean of +0.32 per SOL, i.e. it exits winners at the right moment.
4. **Between (0.5 ≤ G < 1):** treat as flow but with T+3 as the latest exit.

Policy comparison, all classes **[measured]**: `flow` +0.227 / `T1` +0.225 / `T1hold` +0.227 / `half_flow` +0.225 / `v2` +0.220 / `trail` +0.208 / `oracle` +0.398 on creations; `flow` +0.149 / `T1` +0.143 / `v2` +0.140 / `oracle` +0.320 on hot wallets. The target's quick 35 to 40% chunk, its T+5 and T+10 checkpoints and its TWAP ladders are not needed once G is observed; keep the chunk arithmetic (`unit = R // 100`) only for partial exits when a position is too large for one slot's liquidity. Landing one slot late is fatal on every class (`v2_late` −0.014 to −0.024 everywhere); this is the whole argument for tier-0 entries and for the deadline guard.

---

## 6. How to use Preconfirmations exactly

The frame is `version u8 | slot u64 | transaction_index u64 | status u8 | bincode(VersionedTransaction)`; status 0 Failed, 1 Success, 2 Unknown **[docs]**. Coverage exists only in slots whose leader forwards to Helius **[docs]**. The engine keeps one object per slot and one per watched mint.

**Per-slot object.** On the first frame of a new slot, mark the slot "covered" and start the local clock. If no frame arrives within the first 100 ms of a slot (boundaries from the tier-1 stream and the epoch leader schedule), mark it "uncovered" and run entries on tier 0b for that slot. Keep a rolling coverage rate per leader; after a day you know which leaders forward and can pre-arm the lane one slot ahead.

**Decode.** Check the static account keys and the address-table lookups first; if none is the pump program or a known router, drop the frame in constant time. Otherwise decode the top-level instructions: direct pump instructions by discriminator, Axiom/Padre/DFlow/pump-mobile with your verified layouts. That covers about 92% of bonding-curve trades; the rest become "unknown pending" events on the mint (sign unknown, still counted as competition).

**Per-mint shadow state.** Apply pending events to a copy of the last confirmed reserves in `(slot, transaction_index)` order. Everything already received for the slot is ahead of you, because your transaction has not been scheduled yet. From this you get `buys_ahead` and the projected fill state V′ (slippage that does not fail), `pending_sells` (entry veto), and, once your own frame comes back with its index, G (section 5) and the creator's pending sell.

**Syncing the decoded terminals.** One ring buffer per mint keyed by local receive time; events carry `{signature, tier, slot, transaction_index or none, wallet, side, sol, decoded_from}`; deduplicate on signature across tiers (a trade can arrive from tier 0, then 0b, then 1); the 400 ms window is a time window over this buffer and never a slot box. The wallet scorer consumes the tier-1 stream only (it needs confirmed outcomes); the entry engine consumes tiers 0/0b; the exit engine consumes both.

**What Preconfirmations cannot do.** They do not tell you your own future index before you send; they are absent in some slots; a scheduled transaction can still fail. So every buy keeps the on-chain guards of section 7 and every decision has a tier-0b and a tier-1 fallback with wider slippage.

**Cost.** 10 credits per message. The pump program alone is about 125 scheduled transactions per slot including failures, on the order of 2.7 million messages per day if you take the firehose; filter as narrowly as the subscription allows and set a daily credit budget before enabling it.

---

## 7. Guarded slot inclusion, his way and the better way

What he does **[proven]**: one durable nonce per intent with `AdvanceNonceAccount` first on every copy (only one copy can execute; losers cost nothing); a deadline guard (the router's `clock.slot <= deadline`, error 101, or Lighthouse on non-nonce copies, `deadline = decision_slot + 1` for router buys); the seeded token account as a third dedup layer; on-chain slippage inside the router before and after the CPI.

The better way **[design]**: keep all of it, and

- compute the deadline from the **frame's slot**: `frame.slot + 1` on tier 0, `frame.slot + 2` on tier 0b; a creation snipe that would land two slots late is a losing cut-in (section 5, `v2_late`), abort it;
- put every lane through the router's slippage path, including the fee-paying node1 lane, because a failed direct `buy_exact_sol_in` still pays its priority fee while a failed router copy on a tip lane pays 5,000 lamports;
- add a reserve guard he does not have: Lighthouse `assert bonding_curve.real_sol_reserves <= X` (offset 32) with `X = V′ + tolerance`, so a copy aborts before the pump CPI when more flow than projected landed ahead of it. This is the cheap version of "did I get the position I bid for".

---

## 8. Fees: what he overpaid for, and how to keep the latency without the bill

Population benchmark, successful bonding-curve buys of at least 1 SOL in the six hours (n = 35,539) **[measured]**:

| | p50 | p75 | p90 | p99 |
|---|---|---|---|---|
| Priority fee (SOL) | 0.000125 | 0.001 | 0.0038 | 0.063 |
| Tip (SOL) | 0 | 0.00016 | 0.003 | 0.062 |

67% of those buys paid no tip at all; 7% paid no priority fee. By block position: index < 10 paid a p50 of 0.001 SOL, index 10–50 0.00038, everything later 0.00012. The target paid a p50 of 0.006 SOL priority plus 0.0011 tip and landed at a median index of 673.

His 48 h bill was 473 SOL against 1,144 SOL gross **[proven]**: 155.6 SOL of priority fees on failed buy copies (pure waste), 99.7 SOL on landed buys (20.9× the competitor p90, mid-block), 71.1 SOL of bundle-mode carriers (fee versus block position r = −0.01), 146.3 SOL of tips (mostly relay minimums; 5.5 SOL burned on the 0x1c spray).

Policy that keeps the latency **[design]**:

- Latency comes from co-location and the tier-0 feed. Send when the frame is decoded; no fee buys back a late send.
- Tip lanes (Sender Max, Jito bundles, node1) carry the whole bid as the tip; the tip reverts with the transaction. Sender requires a non-zero priority fee, so set a token 0.0005 SOL.
- The bid is what the position is worth: at a creation, 0.06 to 0.09 SOL per SOL of size per position (section 4). Bid `0.30 × EV` with EV from section 4, capped at 6% of size, as the backrun-bundle tip; the target's 0.035 SOL won +1 in 29 of 31 cases, which is inside that cap at 1 SOL of size.
- Fee lanes only for leaders no tip lane reaches; there, `max(0.001 SOL, 1.5 × competitor p75 over the last 4 slots of that leader)`, through the router with the reserve guard so a stale copy aborts before the CPI.

Yes, it is possible to cut the bill by an order of magnitude without giving up latency, because none of the things he paid for shortened the path from signal to leader.

---

## 9. What to build first

1. **Tier-1 ingestion and the scorer** (LaserStream account and transaction streams on the pump program; per-mint state; per-wallet and per-creator walk-forward scores exactly as in `docs/signal_study/` scripts). Run it for a day. Deliverable: the live lists and a daily re-run of the replay on the day's data.
2. **Tier-0 ingestion** (Preconfirmations plus the preprocessed fallback), the decoders (direct pump plus your four terminals), the per-slot coverage detector and the per-mint shadow state.
3. **Landing**: the router (from `docs/verified/target_system.json`), nonce pool, Sender Max plus Jito backrun bundle plus node1, the reserve guard, the deadline from the frame slot.
4. **Entry lanes in this order**: good-creator launches with 2 to 10 SOL dev buys (138 per hour, 96% win at +1, 74% at +2), hot wallets with size ≥ 2 SOL on curves ≤ 20 SOL (139 per hour, 80% win), then the anonymous size ≥ 3 rule at half size.
5. **Exit**: the G rule and the `flow` policy, creator pending-sell exit, hard cap T+10.
6. **Paper mode with the fill placed at +2 and +3**, not +1, and go live only if paper profit per SOL is at least +0.10 at +3 over 500 positions.

The numbers in this document are for the two days of 2026-09-01/02; rerun `recovered/session3/scripts/replay_signals.py` on a fresh six-hour pull before trusting any threshold in production.
