# Transaction version 1: a blind spot in the recording, and a requirement for the live system

Found 2026-09-16 while fetching the target wallet's transaction bodies. Every figure below was
measured that day; the scripts are in `tx_version_1/`.

## What happened

Solana mainnet began carrying **transaction version 1** between 2026-09-15 02:00 and 06:00 UTC. Blocks
sampled at 09-11 05:36, 09-13 01:03, 09-13 22:41, 09-14 20:21, 09-14 22:00 and 09-15 02:00 contain none;
the block at 09-15 06:00 contains 17 (of 1,110 transactions). A v1 transaction is a new **envelope**, not
only a new message: the first byte is `0x81`, and the message may carry the compute budget in a
`transactionConfig` field (`computeUnitLimit`, `priorityFee`, `loadedAccountsDataSizeLimit`, `heapSize`)
instead of ComputeBudget instructions; `meta` gains `costUnits`.

The scorer subscribed with `maxSupportedTransactionVersion: 0` (`scorer/src/ws.rs:245`) in base64
encoding and parses the raw bytes itself; its parser rejects any message version other than 0
(`scorer/src/decode.rs`, `read_prefix`).

**Measured on the live Helius Enhanced WebSocket** (two subscriptions on one connection, pump.fun
program, successful transactions, 150 s each):

| encoding | version-0 subscriber receives for a v1 transaction | version-1 subscriber receives |
|---|---|---|
| json | the notification, with the `version` field absent (presented as legacy) — 63 of 9,311 | the same, `version: 1` |
| **base64 (the scorer's)** | **the notification with `transaction: {}` — no body, no meta, no version** — 111 of 9,375 | an 824-byte body beginning `81 01 …`, meta with inner instructions and logs |

So every v1 transaction reached the scorer as an empty frame: nothing to decode, nothing to count. That
is exactly why its `decode fail` and `unresolved` counters read 0 for the whole run, and why no gap was
logged. **The recording contains no v1 transactions from the activation to the stop.**

## How much was missed

One block sampled per hour across the exposed window (`tx_version_1/block_versions.py`):

| | all transactions | pump.fun, including failed | pump.fun, **successful** |
|---|---|---|---|
| pooled share in v1 | 715 of 16,862 (4.2%) | 92 of 1,491 (6.2%) | **2 of 179 (1.1%)** |

The pump.fun v1 traffic is bursty (0% in some blocks, 25% in one) and overwhelmingly **failed
multicast copies**, which produce no trade and never reached the recording anyway. The share of
*successful* pump.fun trades missing is on the order of 1%, on a small sample; neither of the two was the
target's.

**The target wallet** started sending v1 at 04:33:41 UTC on 09-16 (slot 447432528) and ramped from 2%
of his transactions in that hour to **80% by 15:00**. Of his 4,509 v1 transactions in the complete
decode, 1,469 landed and 3,040 failed; they are sells on every lane he uses (router 0x07,
0x0c, 0x09, 0x12) plus Meteora and CPMM buys and 0x0b copies. His landed v1 **sells** — roughly a third of
those 4,509 — are absent from the recording's flow, `lead_sell` and `creator_sell` fields for the coins
involved, from 09-16 04:33 to the stop. His buys in that window are mostly v0 and were recorded.

## What the analysis must do

- Treat **2026-09-15 06:00 UTC → the stop** as **transaction-selective degraded coverage**: slots were
  observed, but ~1% of successful pump.fun trades (and a third of the target's sells after 09-16 04:33)
  are absent. The coverage series of `DATA_QUALITY_FOR_ANALYSIS.md` (observed vs expected slots) does
  **not** detect this; carry it as a separate flag on the window.
- Rerun headline results on the window **before 09-15 06:00** as a sensitivity check, in addition to the
  clean-period rerun already required. For the tails this shrinks the clean window to 09-13 14:59 →
  09-15 06:00 minus the 09-14 stall — about 36 hours; report that plainly.
- Where the target himself is the lead wallet, do not use his exit timing from the recording after
  09-16 04:33; use his own transactions (`~/target_wallet_live/target_bodies/decoded3.jsonl`, which now
  includes v1).
- No hypothesis changes. This is instrumentation, logged in `PRE_REGISTRATION.md` §8.1.

## What the live system must do

- Subscribe with `maxSupportedTransactionVersion: 1` on every stream (LaserStream, pre-confirmation,
  websocket) and on every `getTransaction`.
- Parse the v1 envelope (first byte `0x81`) and read the compute budget from `transactionConfig` when
  present. The scorer's parser must be upgraded before it runs again; a version-0 scorer on today's
  network is blind to a growing share of exactly the fastest senders.
- Use a Solana SDK / decoder version that supports v1 in the bot and the program tests.
- The target's tail (signal id, lane, attempt, class) is still present on 94% of his v1 transactions;
  the fee identity `5000 × signers + ceil(cu_price × cu_limit / 1e6)` held on 4,011 of 4,011 testable
  v1 rows. `priorityFee` inside `transactionConfig` was not exercised in his data and its unit is
  unverified.

## Corrections this made to earlier statements

- The 09-16 fetcher recorded Helius's version error as a null body; 3,315 of his transactions were
  marked fetched but empty. Fixed (`fetch_bodies_v3.py`: requests v1; an RPC error is recorded as an
  error and retried), and every body has now been fetched (46,985 decoded).
- The morning claim that "the v1 compute-budget tail is gone" rested on one body; across his v1
  transactions the tail is present on 94%.
