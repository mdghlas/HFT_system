# Tails analysis plan — written 2026-09-14, BEFORE any tail data has been looked at

Written in advance deliberately. The tails are **exploratory** (`PRE_REGISTRATION.md` §8.1), and an
analysis plan composed after seeing the data would be worthless. Nothing here may change the live
engine without its own out-of-sample confirmation on data collected afterwards (§6.1).

## 1. What the tails are

One `tails_*.jsonl` line per written row, carrying per-slot vectors for offsets **k = 21..90**:
`buys_lam_k`, `sells_lam_k`, `net_lam_k`, `buys_all_k`, `sells_all_k`, `lead_sell_lam_k`,
`creator_sell_lam_k`, `price_end_k`, `vs_end_k`, `vt_end_k`, `n_trades_k`, plus `complete_slot`.
22 keys, `tail_schema_version` 1. Join to the row on `(lane, m, s, lead_u, lead_txi)`.

They exist because the rows stop at slot 20 while the target's holds run **p50 17 / p90 61 / p99 88
slots** — so the rows can only test the skip rule's first step.

## 1a. The primary purpose, in the user's own words (added 2026-09-14, supersedes the framing below)

The tails exist for one job: **replay the target wallet's exit schedule on our follow-list wallets'
trades, then replay it again with his skip rule on top, and measure the difference.** Concretely, for
every trigger by a follow-list wallet (lane W) or follow-list creator (lane C) since the tails went
live, with the row's slots 0-20 joined to the tail's 21-90:

1. Enter at 1, 2 and 3 SOL behind the trigger, priced through the bonding curve with fees.
2. Sell on each of the target's decoded exit families as the **base**: quick 35/40% then rest; the
   T+5/6 dump checkpoint; TWAP 30/17x4/rest every 8 slots (T+10, 19, 28, 39, 49, 58); 40late
   (T+7, 13, 18, 28); 20x5 (T+13, 20, 28, 35, 41); 17x5+15 (T+18, 27, 35, 43, 51, 60); and the
   remaining ladders (35/60/rest, 40/30/rest, 60/rest, 35/30/30/rest, 40/20/20/rest). Ticks are
   chained from the previous landed chunk. The target has no stop-loss, so the faithful base has no
   protective exit; a variant with lead-sell / creator-sell protection is reported beside it.
3. Replay again with the **skip rule**: at each scheduled chunk, skip it when the market price is
   >= 1.10x the previous landed chunk's price (first chunk: the slot before), or net buying since
   that chunk is still positive; re-check at the next tick; resume the schedule once the condition
   fails. Report the user's version (defer until the buying fades, uncapped within the 90-slot
   window) beside the capped versions (1 and 2 deferrals).
4. Report, per lane, per follow-list class (the registry's stable / strong / strict / good tiers and
   the creator classes) and per entry size: P&L per SOL for base, for base + skip, the difference,
   n, mint-clustered SE, win rate, how often the skip fired, and the discordant count (trades where
   the skip changed at least one sale). Tie sets, never an argmax.

The five questions in section 2 remain valid as secondary descriptive checks, but section 1a is the
question the tails were built to answer.

### 1b. The skip arm to run at the stop, corrected 2026-09-14 by the user

The user's reading, which is the headline arm: **the skip is not a separate exit strategy.** It is
his condition, applied to his own clock, and the moment the condition stops holding the schedule
resumes — "until the slightest sign like the one he uses to return to his scheduled exits". So:

- **Headline arm — his rule exactly, price test only:** postpone the scheduled chunk when the market
  price at the tick is >= 1.10x the price at the previous landed chunk; fire it the moment that is
  false; re-check at the next tick of the base's own clock; no deferral cap, because his rule has
  none. **This price-only arm was NOT computed in the 2026-09-14 interim run and must be**, because
  the interim run suggests the flow half is what jams the rule, not the price half.
- **Beside it, the two flow variants**: flow measured per slot, and flow measured cumulatively since
  the previous landed chunk (his decoded wording). The cumulative one degenerated at 21 h of tails -
  its sign locked positive and 83% of ladder trades ran to the 90-slot clamp, so it measured
  "hold to 90 minus the ladder". Report the censored share with every arm; an arm censored on most
  trades is degenerate and must be labelled as such rather than reported as a result.
- Deferral caps (1, 2) are sensitivity only, not the headline: he does not cap.

## 2. The question, declared now

**Does the skip rule's advantage continue, decay or reverse beyond slot 20?**

Pre-declared analyses, a closed list:

1. **Forward-return continuation.** Extend H1's two triggers past slot 20 using `price_end_k`: given
   the trigger condition held at k, is the forward price ratio higher over k+1..90 than when it did
   not hold? Reported per horizon (k+5, k+10, k+20, to 90), each with n, clustered SE and the
   discordant count.
2. **Where holds actually die.** The distribution of the slot at which a hold would have exited under
   each pre-declared base policy, out to 90 — and how much of the target's p90/p99 hold length the
   20-slot window was missing.
3. **Flow decay.** How `net_lam_k` and the all-wallet flow evolve after slot 20, and whether the
   "buys are still coming" condition the skip rule keys on persists or collapses.
4. **Protective-exit timing.** When `lead_sell_lam_k` and `creator_sell_lam_k` fire relative to the
   trigger, past slot 20 — i.e. how much warning a protective exit actually gets.
5. **Clamp cost.** What the study's `H = 20` clamp gave up, measured directly.

Nothing else. Any question invented while reading the data is recorded as such and waits for the next
recording.

## 3. Biases that must be reported with every tail figure

- **Coverage is shorter than the rows.** Tails began **2026-09-13 14:59:44 UTC**; rows began
  2026-09-10 01:32. At the stop the tails cover roughly **3 days against the rows' 5.7** — about 54%
  of the window, and a *later* slice of it, so regime drift is not controlled between the two.
- **Broken tails are dropped, not written**, when a trade in k = 21..90 decoded with a zero reserve or
  moved tokens for no SOL. Running rate is about **1%** (1,245 of ~141,000). Report the rate and check
  whether the excluded coins differ systematically — this is a selection effect, not noise.
- **Voided tails** are dropped when a stream gap touched k = 21..90. The 2026-09-14 hibernation voided
  a block of them; report the count and the affected window.
- **Open tails die on restart.** Any tail not yet at slot 90 when the scorer stopped is lost — 20–50
  per restart, and there were three restarts on 2026-09-13.
- **Survivorship at the mint level:** a coin that completes or migrates mid-tail holds its state. Check
  `complete_slot` before treating a flat tail as a quiet market.

## 4. Homogeneity

Tail logic has not changed since it deployed at 2026-09-13 14:58:40 UTC; the later restarts (16:23 and
19:22) changed only the registry archive cap. The `tail_broken` rule was present from the first
deploy. So the tail dataset is homogeneous and needs no version split.

## 5. What may not be claimed

The tails cannot adopt anything into the live engine. Their legitimate outputs are: a measured picture
of what happens between slots 21 and 90, and a **pre-registered hypothesis for the next recording** if
something there looks real. If a tail result contradicts a confirmatory H1/H2 verdict, the confirmatory
verdict stands and the contradiction is written down as a reason to record again.
