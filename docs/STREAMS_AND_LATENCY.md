# Streams and latency

Tags: [measured] with source, [design], [test] = must be measured on the trial before anything depends on it.

## 1. Three tiers of sight, in plain words

- **Pre-execution:** seeing a transaction before the leader has executed it (a mempool-like tap).
  **Not established** for the target, and not sold by any vendor we found: node1's Tx Stream prefixes every
  transaction with its slot, which only exists once the leader has packed it [measured: `NODE1_PROBE.md`].
- **Pre-confirmation (shred-level):** seeing the transaction as the leader packs and broadcasts it,
  before the block is confirmed. Tens of milliseconds after execution. **Established** for the target
  (`ENTRY_LATENCY.md`) and what Helius `preconfSubscribe`, node1 Tx Stream and Jito ShredStream sell.
- **Post-execution RPC:** an RPC node replays the block and notifies at processed / confirmed / finalized
  commitment. 100–400 ms after execution. What the scorer uses today, and what LaserStream gRPC at
  processed commitment delivers (faster than a websocket, still this tier).

The target lands 89.5% of creation snipes in the creation slot, ~25 transactions behind the first sniper,
and 52% of wallet copies in the tracked wallet's own slot, ~362 behind [measured]. A slot is **350 ms**
(SIMD-0525, active since 2026-08-22; further reductions toward 200 ms are proposed) [measured:
`COLOCATION_AND_LANDING.md`]. Only the pre-confirmation tier reaches that.

## 2. The streams

| stream | tier | endpoint | address cap | cost | delivers | notes |
|---|---|---|---|---|---|---|
| Helius `preconfSubscribe` | pre-confirmation | `wss://beta.helius-rpc.com` | **500** per `accountInclude` / `accountExclude` / `accountRequired` | **10 credits per message**; Professional or higher | the transaction | **not continuous**: no messages for slots whose leader does not forward to Helius; hit rate on our list is [test] |
| node1 Tx Stream | pre-confirmation (post-packing) | UDP to a whitelisted public IPv4 + port; Frankfurt default | **200** account filters | ~1,500 USDC/month Frankfurt; **free 1-hour trial** | `u64 slot ‖ bincode(VersionedTransaction)` | upstream not stated; whether the target uses node1.me is not established |
| node1 Shredstream | shreds (Turbine) | UDP | — | 800 USDC/month Frankfurt | raw shreds | post-execution propagation; needs shred reassembly |
| Helius LaserStream gRPC | post-execution, processed | gRPC | **10,000,000** includes (cuckoo filter above ~10k) | plan-based; Business or higher for mainnet; 100 connections on Professional, 10 on Business | Yellowstone-compatible account / transaction / slot updates, with replay | the backbone and system of record |
| Enhanced WebSocket `transactionSubscribe` | post-execution | `wss://mainnet.helius-rpc.com` | 50,000 addresses | plan-based | parsed transactions | what the scorer uses; fallback only |
| `getSignaturesForAddress` / `getTransaction` | history | JSON-RPC | — | 1 credit per call [measured: `research/docs/target_live/CENSUS_RESULT.md`] | bodies, ≥60 days back | backfill after gaps |

Sources: `research/docs/final_system/STREAM_LIMITS.md`, `NODE1_PROBE.md`, `COLOCATION_AND_LANDING.md`.

**Transaction version 1** [measured 2026-09-16, `research/docs/study_final/TX_VERSION_1_BLINDNESS.md`]:
every subscription and fetch must set `maxSupportedTransactionVersion: 1`. On the Enhanced WebSocket a
version-0 subscriber receives a v1 transaction as an empty frame in base64 encoding (and as a
version-less notification in json); `getTransaction` returns an error. The target moved 80% of his
traffic to v1 within a day of its activation.

**Ruled out** [measured: `feasibility_redteam.json`]: filtering the pre-confirmation stream on the
pump.fun *program* (every trade on the platform) — about 27M credits a day.

## 3. What each stream is for [design]

- **Entries:** Helius pre-confirmation carrying the top 500 of the follow list (node1 is not used —
  `DECISIONS.md` #12). Both parsed by the two-tier detector.
- **Everything after the entry:** LaserStream. Our own transaction's landing (confirmation), the coin's
  trades (curve state for the exit engine), the lead's and creator's sells, graduation to PumpSwap.
  Add PumpSwap to the exit stream from day one [measured: red team].
- **Gaps:** the scorer's five-day run lost data to stream silences of 60–100 s followed by catch-up bursts
  that overran a 4,096-slot channel (127,909 notifications dropped, all on 2026-09-14 under memory
  starvation) [measured: `research/docs/study_final/DATA_LOSS_INCIDENTS.md`]. The bot's ingest must
  (a) never share memory pressure with anything else, (b) size channels to a full catch-up burst
  (~138 messages/s was measured), and (c) backfill any gap by signature history rather than pretend
  coverage. Positions opened during a gap are managed on backfilled state, never on stale state.

## 4. The latency budget for a same-slot entry [design, numbers to verify on the box]

```
 leader packs the trigger ........................ t = 0
 pre-confirmation message reaches the bot ........ + 20–80 ms   [test: Helius vs node1, Frankfurt box]
 tier-1 detect + tier-2 decode ................... + < 0.2 ms
 decide, build from template, sign ............... + < 0.5 ms
 send to N relays ................................ + < 0.5 ms
 relay → current leader (Frankfurt cloud) ........ + 5–30 ms    [test: per relay, per leader region]
                                                   ─────────────
 arrives at the leader ........................... ~ 30–110 ms after the trigger was packed
```

A slot is 350 ms, so a same-slot landing needs the trigger to arrive in roughly the first 60–70% of the
slot and the relay to reach the leader before the slot closes. The target's +25 transactions on
creation snipes says his whole chain is single-digit milliseconds behind the fastest snipers — that is
colocation plus shred-level sight, and it is the ceiling we are measuring against, not a promise.

**Where the study's numbers bite:** on our recorded rows "one slot late is negative in every entry
class" [measured: `DAY5_EXECUTION_PLAN.md` §C2]. If the landing test shows we land mostly one slot
late, the arithmetic of the design collapses and §C2 stop criterion 3 fires.

## 5. What is measured before money moves [test] — reduced 2026-09-16 by the user's decision

1. **Shadow mode, 24 h, free:** the bot decides without sending; its decisions must match a replay through
   the study's code. The pre-confirmation hit rate on our list and the credit rate are read from the
   bot's own counters during this run.
2. **The same-slot landing test, ~0.01 SOL, user-approved:** the share of our entries that land in the
   trigger's own slot, and the index gap. This is C2 stop criterion 3 and is not optional.

Dropped: the node1 trial (Helius only, `DECISIONS.md` #12), the relay-reach study (relays are chosen
from the target's measured practice and adjusted from live landing counts), and the credit day.

## 6. Colocation [measured: `COLOCATION_AND_LANDING.md`, provisional numbers]

Frankfurt holds about 35% of leader slots, Frankfurt + Amsterdam about 52%; Europe about 73%. Leaders
rotate stake-weighted, so the goal is to sit inside the densest leader cloud, not next to one validator.
Frankfurt primary, Amsterdam failover. Relay endpoints: Helius Sender `fra-sender` / `ams-sender`
(tip tiers 0.001 SOL full routing, 0.000005 SOL stake-weighted only), Jito block engines in Frankfurt
and Amsterdam (8 tip accounts, pick at random; tips do nothing at leaders not running a Jito client —
most but not all do). Re-measure the 35% ourselves before committing capital.

---

**Status note, 2026-09-27** (appended at the end so no cited line number moves). The premise of §1, that a pre-confirmation-class feed sees transactions 100–400 ms before a processed stream, did not hold from our box: Helius pre-confirmations lead LaserStream by p50 7–9 ms and node1's Tx Stream leads Helius's WebSocket by 4.6 ms (`docs/DECISIONS.md` 70, `bot/BUILD_LOG.md` 2487–2517). Streams are Helius only (decision 73a). The gap to the crowd sits mostly after the lead's buy executes, not in sight (`docs/PLACEMENT_LEVERS.md`).
