# Feed measurements, 2026-10-03 (laptop, Developer key) — DECISIONS 91

All [measured] on the 3.7 GB WSL laptop over a home connection — not the box. The decoded shred feed is Helius
`preprocessedSubscribe` (`wss://beta.helius-rpc.com`); the reference is the Enhanced WebSocket `transactionSubscribe`
at `processed`, `failed: false` (`wss://mainnet.helius-rpc.com`). LaserStream and pre-confirmations are not on this
plan. The rows are in the order they were run, between 12:13 and 13:10 UTC. "Lead" = the reference's receive stamp minus the decoded feed's, per signature seen on both; positive = the
decoded feed was earlier. Credits spent on all of it: about 31,400.

## 1. Lead of the decoded shred feed over the processed WebSocket — eleven connection pairs

| # | where | filter on the decoded feed | signatures on both | decoded first | lead p10 / p50 / p90 (ms) | file |
|---|---|---|---|---|---|---|
| 1 | `feed-lead` | pump, every signer | 6,417 | 82.0% | −1.8 / **+9.7** / 19.1 | `feed_lead_preproc_ws_20261003.json` |
| 2 | `feed-lead` | pump, every signer | 6,079 | 82.6% | −2.0 / **+9.6** / 18.4 | `…_b.json` |
| 3 | `feed-lead --with-list` | the list (498) + pump | 734 | 93.7% | +1.4 / **+4.4** / 10.1 | `feed_lead_preproc_ws_list_20261003.json` |
| 4 | `feed-lead --with-list`, beside run 6 | list + pump | 467 | 94.4% | +5.1 / **+9.1** / 14.9 | `…_list_20261003_b.json` |
| 5 | the bot, shadow, 240 s | list + pump | 983 | 29% | −3.7 / **−1.4** / +4.1 | `shadow_run_1_counters.json`, frames |
| 6 | the bot, shadow, 120 s | list + pump | 548 | 51.3% | −3.0 / **+0.2** / +6.0 | `shadow_run_2_counters.json` |
| 7 | the bot, shadow, 110 s | list + pump | 931 | 34.7% | −5.0 / **−1.3** / +4.3 | `shadow_run_3_counters.json` |
| 8 | `feed-lead --with-list`, beside run 7 | list + pump | 852 | 63.0% | −5.1 / **+3.6** / 8.9 | log only |
| 9 | `feed-lead --with-list` A (beside B) | list + pump | 547 | 38.9% | −4.4 / **−1.1** / 6.0 | log only |
| 10 | `feed-lead --with-list` B (beside A) | list + pump | 461 | 84.4% | −3.4 / **+2.9** / 8.6 | log only |
| 11 | the bot, shadow, 180 s (outcome rule in) | list + pump | 1,442 | 93.6% | +0.9 / **+3.2** / 8.0 | `shadow_run_4_counters.json` |

The median lead ranges from 1.4 ms behind to 9.7 ms ahead. **No single lead can be claimed.**

## 2. Why: a connection's delay is its own

Pairs run at the same moment on the same machine, stamps of the same signatures compared across the two processes
(`bot/scripts/analysis/feed_stamps_cross.py`, `feed-lead --dump`):

| pair | decoded feed, connection 1 minus connection 2 (ms, p10 / p50 / p90) | WebSocket, 1 minus 2 |
|---|---|---|
| A against B (rows 9, 10), 461 signatures on all four connections | −0.4 / **+4.5** / +7.3 — steady through the run (3.7, 5.0, 4.6, 4.5, 4.9 per 20 s) | −1.0 / 0.0 / +1.2 |
| the bot against `feed-lead` (rows 7, 8), 17,450 / 6,903 signatures | −2.8 / −0.7 / +0.1 | −9.4 / −0.3 / +1.5 |

Two connections to the same decoded feed, opened seconds apart, differed by a steady 4.5 ms; two WebSocket connections
differed by up to 9 ms in a tenth of the transactions. The spread between connections is as large as the lead itself.
Taking the earlier of two decoded connections against the earlier of two WebSocket connections (rows 9, 10): first on
85%, lead p50 +2.8 ms. Whether this holds at the box (same data centre as Helius's Frankfurt edge) is [pending].

## 3. Coverage

- Unfiltered (rows 1, 2): the decoded feed showed 6,417 of 6,417 and 6,079 of 6,079 of the WebSocket's pump transactions.
- In the bot (rows 5–7, 11): every listed trade the backbone showed was also on the decoded feed — 45 of 45, 11 of 11,
  12 of 12, 29 of 29.
- `getPreConfCoverage`: 49.55% of stake (2026-10-03 11:02Z).

## 4. A shred carries no outcome — what that looks like

- Rows 1, 2: 16,949 and 19,299 signatures on the decoded feed against 6,417 and 6,079 on the WebSocket: 62–68% of the
  pump transactions in shreds were not successful transactions.
- With the list filter the decoded feed ran at 65–165 messages a second, 94–99% of them one bot's failing v1
  transactions through a router program (`DhpyNWkd…`, discarded by the detector as an unknown router).
- **Row 7: one listed wallet (`7ovu7sqY…`) sent 3,209 direct 4-SOL buys of one coin in 110 s; none appeared on the
  backbone.** Every one decoded as a listed-wallet buy trigger. In that run they were skipped only because the coin's
  age was unknown to a bot started seconds before. This is why the outcome rule exists (`docs/SHRED_FEED.md` §3).
- Row 11, with the rule: 27 of 29 listed trades sighted first on the decoded feed (lead ≤ 5 ms on 22 of them), 0 decided
  on a shred copy, 29 decided on the backbone's copy, 0 false sightings; the replay of the run's frames reproduces the
  58 rows in order.

## 5. The filters — only what the bot acts on (DECISIONS 91(n), (o))

The bot acts on two things: a listed wallet's pump BUY (lane W) and a listed creator's LAUNCH (lane C). Exits are by
time, never on the lead's sell. Helius filters cannot read an instruction, but they can require an account:

- `pump_buy` = pump's `global_volume_accumulator` `Hq2wp8uJ…`, an account of every bonding-curve buy and of no sell;
- `pump_create` = pump's `mint_authority` `TSLvdd1p…`, an account of every launch and of no trade.

**Check 1, the markers** (`filter_marker_1_counters.json`; `bot/scripts/analysis/filter_markers_check.py`). The
decoded feed subscribed to "touches pump AND references either marker", 75 s, beside the processed WebSocket on every
pump transaction; each WebSocket transaction labelled by its own pump event:

| processed pump transactions | carried by the filtered feed |
|---|---|
| buys | 2,343 of 2,347 (99.8%) |
| launches | 51 of 51 |
| sells | 284 of 1,929 (14.7%) — `SellV2` sometimes carries the buy marker |
| other pump instructions | 2,242 of 2,521 — all of them no-op transactions of four bot programs (below) |

**Check 2, the same with five programs excluded** (`filter_marker_2_counters.json`): buys 2,627 of 2,634 (99.7%), launches
63 of 63, sells 254 of 1,951 (13.0%), other pump instructions 0 of 660; the feed's volume 18,933 → 3,501 messages
(−81%). Of the 7 buys missed, 3 went through an excluded program and 4 were `BuyExactQuoteInV3` (pump-mobile through
Jupiter, no buy marker; 8 of 4,981 buys over both checks); replayed with their signers listed, the detector discards
all of them (`pump-mobile/unknown`). Every buy that carried the marker — in the transaction or through a lookup
table (2,000 of them) — was delivered.

The five excluded programs, none a terminal the detector decodes (each would be `Router` → discarded):
`DhpyNWkd…`, `4WLG3K2p…`, `5k3Kt6rP…`, `BYdq7NJX…` (bots that send conditional transactions carrying all of pump's buy
accounts and usually exit without trading), and `fbA4qhy6…` (a bot whose buys name four listed wallets without being
signed by them — a copy-trader of our list).

**Check 3, the pre-confirmation filter replayed on recorded traffic.** Over 805 s of processed pump transactions that
reference a listed address (runs 1–5), the transactions each filter would pass (successful only, as `failed: false`):

| | trial filter (list as `accountInclude` + pump) | + list as `signerInclude` | + buy or launch marker, − the five programs |
|---|---|---|---|
| bot programs | 4,753 | 948 | 0 |
| other pump instructions | 198 | 3 | 0 |
| buys | 93 | 91 | 90 |
| sells | 87 | 87 | 13 |
| launches | 9 | 9 | 9 |
| **total** | **5,140** | **1,138** | **112 (−98%)** |

**Check 4, a failing listed wallet and the mute.** `7ovu7sqY…` (wallet, strict, rank 427) sent 3,209 direct 4-SOL buys in
110 s (run 3) and 6,854 in 120 s (run 6), none landed; its transactions name six or more other listed wallets (a copy
bot following our list). Failed transactions are billed on a trigger feed when no status filters them: BAM
pre-confirmations carry none, the decoded feed has none. The mute takes a wallet out of the trigger feeds'
subscriptions after 20 failures in a row (`streams.mute_after_unconfirmed`), for 2,250 slots; on the decoded feed it
is also excluded, since its transactions match through the wallets they name. Run 8 (`filter_run_8_counters.json`):
muted at 31.9 s; the feed's 10-second counts went from 115–182 to 3–13. `2KP9miex…` (wallet, neutral, rank 446) sent
13,229 transactions through `DhpyNWkd…` in about 11 minutes and not one decodable trade.

**What the decoded feed still cannot drop.** It has no signer filter, so any program that writes listed wallets'
addresses into its own transactions matches until it is excluded by name — in run 8, `Exw9h2Dt…` (2,171 messages in
about 20 s naming one listed wallet). The pre-confirmation feed matches on the signer and is not exposed to this.

