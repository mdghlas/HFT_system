> **CONFIRMED AND QUANTIFIED 2026-09-16.** The distinction below stands: pre-confirmation-class
> sight established, pre-execution sight not. Measured against our own five-day recordings, he lands
> 89.5% of creation snipes in the creation slot (index p50 +25 behind the first sniper) and 52% of wallet
> copies in the tracked wallet's own slot (+33% the next; index p50 +362; never ahead). See
> `docs/target_live/ENTRY_LATENCY.md`. An earlier banner here (same day) wrongly called this note's
> retraction wrong; the error was in the assistant's conversational summary, not in this note.

# What is faster than a pre-confirmation stream

> **CORRECTED 2026-09-14.** The first version of this file claimed the target had a private
> **pre-execution** tap and named node1 as that tap. **Both claims are retracted.** node1 sells
> post-execution streams, and the chain evidence does not show pre-execution sight. The corrected
> analysis is below; the retraction detail is in section 4.

## 1. The distinction everything turns on

**Solana has no mempool.** A transaction goes straight to the block producer, not into a public pool.
So there are two categorically different things to watch:

- **Before execution (intent).** Lets you get **in front of** a transaction. Exists only inside the
  delivery path: the leader itself, or a relay holding the transaction.
- **After execution, before confirmation (outcome).** You react sooner than others but cannot get
  ahead of what you just saw. **Every buyable feed is here.**

Vendors say "pre-execution" to mean before the *receiving* node re-executes, not before the
*originating* leader ran it. The first version of this file stated that warning correctly and then
violated it — which is how node1 ended up misclassified.

## 2. The hierarchy, corrected

| Tier | What you see | Timing vs the leader executing it | Buyable |
|---|---|---|---|
| Be the leader / direct ingest | raw transactions as they arrive | before execution | No |
| A relay holding transactions in flight (historically Jito's mempool) | transactions before execution | before execution | **No** — Jito closed the commercial version 2024-03-08 |
| **Helius pre-confirmations** | signature and outcome as the leader executes | **at execution** | Yes, Professional+, 10 credits/message |
| `preprocessedSubscribe` | decoded transactions, no deshredding, over **WebSocket** | after pre-confirmations, before processed | Yes, all paid plans, 0.1 credits/message |
| **node1 Tx Stream** | `slot` + `bincode(VersionedTransaction)` over UDP | **after packing** (a slot exists only once packed); exact upstream **not established** | Yes, ~1500 USDC/mo FRA |
| **node1 Shredstream**, Jito ShredStream, Helius shreds | raw shreds | **after execution** (Turbine) | Yes, node1 800 USDC/mo FRA |
| LaserStream / gRPC at processed | executed transaction, full metadata | after execution | Yes, included |

Helius's own docs settle the ordering: pre-confirmation consumers *"receive execution certainty a full
network hop, and often several milliseconds, before shred subscribers do"*, and it is *"earlier than
Shred Delivery"*. So **a shred-derived feed cannot beat pre-confirmations on a slot both cover.**

## 3. Is anything faster buyable?

**No.** Nothing purchasable is both faster than pre-confirmation and before the leader executes.
Reproducing that would mean running high-stake validators or a relay the target's flow passes through.
Note also: bloXroute, Nozomi, Astralane and 0slot are **send** services, not feeds for watching others.

## 4. The retraction, and what the evidence actually shows

The original claim was "the target saw a followed wallet's buy before the leader executed it, and
landed ahead of it". Both halves fail.

- **It essentially never landed ahead.** On trades that actually filled, the target is ahead of the
  wallet in **1.8%** of same-slot cut-ins (~6 of 342) and ahead of the creator in **0 of 1,192**
  creation snipes. The "ahead" pattern appears only among **aborts**, which is what a guard looks like.
- **The "558" is not 558 front-runs.** They are 558 **failed** copies that hit the `Custom(2801)`
  balance guard and bought nothing, inside a route with a 6.4% intent fill rate.
- **Error 481 is the slippage guard, not "too fast".** The first version of this file had that
  backwards. Since 2801 is checked *before* 481, every 481 is a copy whose whale-guard **passed** —
  i.e. it arrived *after* the wallet's buy. So the route demonstrably fired both before and after the
  wallet's buy on the same signal: the signature of **spraying across an uncertain boundary**, not of
  reliable early sight.
- **The guard input needs no special feed.** The wallet's pre-buy lamport balance requires only an
  account subscription on that wallet — which our own design already specifies with no fast feed.
- **A complete alternative exists.** A pre-confirmed transaction can still fail to land: Helius notes
  an executed transaction *"is not yet a landed transaction… it is still possible for this block to be
  skipped or forked off"*. A bot reacting to a pre-confirmation and firing into the next slot produces
  a 2801 abort every time the wallet's buy fails to land canonically — exactly the observed signature.
  A second untested alternative: the balance snapshot goes stale on wallets with a 254 SOL median.

**What survives:** the target decoded tracked wallets' transactions **before the block was confirmed**.
That is fully supplied by pre-confirmations or shreds. The original source was correctly hedged
("strong inference, not proof"); the overstatement was introduced downstream where it was re-tagged
`[proven]`.

**One residual datum is still unexplained:** `trigger_txi+1` placement at 34/35 and 29/31. That is a
single 67-transaction lane, roughly 0.5% of the window, so it is a narrow special case whose mechanism
is unexplained rather than a refutation.

**Corrected failure breakdown for route 0x1c:** 2,781 duplicate-seed, **2,061 slippage (481)**,
**546 trigger-guard aborts (2801)**, 9 deadline (101). Note three censuses in the repo disagree
(5,505/558/2,098 vs 5,485 vs 5,417/546/2,061); they must be reconciled before any figure is quoted.

## 5. The decisive open question

**Can we land a transaction in the same slot as a signal we just received?** If yes we sit behind the
trigger in its own slot, where the measured edge is largest. If no, we are always a slot late, and one
slot late is negative in every entry class. This gates everything, and a 5 ms feed difference is
irrelevant until it is answered. It costs about 0.01 SOL to test with harmless transactions, and the
result is an integer slot delta, immune to clock error.
