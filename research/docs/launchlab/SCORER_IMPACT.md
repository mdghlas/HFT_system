# R6 — What `pump_scorer` would have to become

Generated 2026-09-11. Companion: `scorer_impact.json`.

Scope: the crate at `/home/mdghlas/pump_scorer/src` was **read only**. Nothing was edited, no
`cargo` was run, the live process was not touched, and nothing was written into `out/` or `logs/`.
Every line number below is from the files as they stood on 2026-09-11 08:00 UTC
(`decode.rs` 1,403 lines, `curve.rs` 3,091, `engine.rs` 2,451, `score.rs` 4,843, `registry.rs` 3,674,
`recorder.rs` 1,981, `ws.rs` 466, `config.rs` 936).

Everything measured here was measured by this document between **08:05 and 08:55 UTC on
2026-09-11**, on mainnet, with the signature or slot range quoted. Where a fact could not be
established it says so.

---

## 0. The five findings that matter

1. **LaunchLab's `TradeEvent` discriminator is byte-identical to pump.fun's.** Both are
   `sha256("event:TradeEvent")[..8]` = `bddb7fd34ee661ee`, and both are wrapped in the same Anchor
   event-CPI tag `e445a52e51cb9a1d`. I recomputed both digests and read the bytes off the target's
   own trade `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`
   (slot 445985156): inner instruction, 155 bytes, `e445a52e51cb9a1d` ++ `bddb7fd34ee661ee` ++ a
   139-byte body. `decode.rs:711-745` dispatches on the discriminator **alone**, with no check of
   which program emitted the inner instruction. Today the only thing that saves the scorer is that
   the LaunchLab body is 139 bytes and `decode_trade` (`decode.rs:820-822`) requires
   `TRADE_PREFIX_LEN = 250` (`decode.rs:50`). That is an accident of length, not a check of identity.
2. **The LaunchLab `TradeEvent` carries no mint, no user and no timestamp.** It carries
   `pool_state` and thirteen `u64`s. The base mint, the quote mint and the buyer are only in the
   **instruction account list**, which `decode.rs` does not parse at all — `tx_prefix`
   (`decode.rs:644-678`) stops after the static keys. And the Helius `transactionNotification`
   carries no `blockTime`: measured `has_blockTime_field: 0` across 3,599 notifications.
3. **Ingestion is a doubling, not a rounding error, and the two streams are disjoint.** In a
   100.2-second classified subscription on `accountInclude: [pump, LaunchLab]` (08:26 UTC), 3,599
   notifications arrived with 3,599 distinct signatures, **3,108 pump / 491 LaunchLab / 0 both**.
   Helius sends one frame per transaction however many `accountInclude` entries match, so there is
   nothing to de-duplicate and nothing double-billed — the extra cost is exactly the LaunchLab
   stream.
4. **`FEE = 0.0125` (`curve.rs:84`) is accidentally right on StonkFun and wrong on LaunchLab.** On
   the reference trade the realised fee is `protocol_fee 300,717 + platform_fee 1,202,867` on
   `amount_in 120,286,675` = **exactly 1.250000 %** — 25 bps `GlobalConfig.trade_fee_rate` plus
   100 bps `PlatformConfig.fee_rate`. It is a sum of two account fields plus a creator rate plus a
   caller-supplied `share_fee_rate` argument, so it is per-pool state that happens to equal the
   constant today.
5. **The single unavoidable price is in `Position::pnl` (`curve.rs:1420-1422`).** Everything else in
   the engine is either a pure ratio (safe), a quote-raw-integer (safe once the unit is per-asset),
   or a threshold that is better re-expressed as a fraction of the curve than converted. `pnl` adds
   `sold_sol` (quote proceeds) to `TIP_BUY + BASE_FEE + n_sells * (TIP_SELL + BASE_FEE)` (real SOL
   paid to the relay and the validator). Those two are in different currencies.

---

## 1. Ingestion

### 1.1 What the scorer does today

`ws.rs:57-81` builds one `transactionSubscribe` (id 1) on one connection:

```
accountInclude: [PUMP_PROGRAM]          accountExclude: [] (or [MAYHEM] behind --exclude-mayhem-program)
vote: false   failed: false
commitment: processed  encoding: base64  transactionDetails: full  showRewards: false  maxSupportedTransactionVersion: 0
```

Billing is metered in the crate at `CREDITS_PER_MB = 20.0` (`config.rs:21`) and
`CREDITS_PER_CONNECTION = 1.0` (`config.rs:23`). That matches Helius' published rule — *"WebSocket
usage is metered at 2 credits per 0.1 MB of uncompressed streamed data. Opening a connection costs
1 credit"* (helius.dev/docs/enhanced-websockets, fetched 2026-09-11) — and it reconciles against the
live checkpoint: `out/state.json` holds `bytes_streamed 87,766,369,227` and
`credits_used 1,755,357.38`; 87,766.37 MB x 20 = 1,755,327 credits. **Credits are bytes, not
notifications.** That is what makes the LaunchLab estimate a byte estimate.

### 1.2 The baseline, from the scorer's own meters

`logs/scorer.log.2026-09-11`, status line 05:02:33Z, after 8 h 33 m of continuous streaming:

| quantity | value |
|---|---|
| notifications | 26.1 /s, 8.2 /slot |
| streamed | 11,790.52 MB in 8 h 33 m 20 s = **1,378 MB/h** |
| credits | **27,561 /h** (lifetime 1,758,233) |
| budget | `--credit-budget` default 8,500,000 (`config.rs:241`) -> 245 h left |

19.8 M credits per 30 days on pump.fun alone. Helius' plans (helius.dev/pricing, fetched
2026-09-11): Free 1 M/mo (no `transactionSubscribe`), Developer 10 M ($49), Business 100 M ($499),
Professional 200 M ($999). pump-only already exceeds Developer.

### 1.3 The measurement of LaunchLab

Four independent measurements, all mine, all today. The program id is
`LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`.

**(a) Live `transactionSubscribe`, LaunchLab only, identical parameters to `ws.rs:59-76`.**

| run | window | notifications | unique sigs | slots | bytes | notif/s | B/notif | MB/h | credits/h |
|---|---|---|---|---|---|---|---|---|---|
| A 08:07Z | 45.16 s | 483 | 483 | 128 | 8,643,780 | 10.70 | 17,896 | 689.1 | **13,782** |
| B 08:13Z | 60.11 s | 779 | 779 | 172 | 13,647,584 | 12.96 | 17,519 | 817.3 | **16,346** |

**(b) pump-only control, same script, 08:12Z, 60.05 s:** 1,161 notifications, 183 slots,
12,340,971 B -> 19.34 notif/s, 10,630 B/notif, 739.9 MB/h, 14,798 credits/h. (Below the 8.5-hour
average: pump flow is bursty; the 8.5-hour figure is the planning number, this one is the
same-minute control for the ratio.)

**(c) Combined, classified per transaction.** `accountInclude: [pump, LaunchLab]`; each
notification's account list was decoded (static keys from the base64 message plus
`meta.loadedAddresses`) and attributed. Two windows:

*240.0 s, 760 slots, 08:31Z — the reference window:*

| class | notifications | /s | /slot | bytes | B/notif | credits/h |
|---|---|---|---|---|---|---|
| pump | 6,154 | 25.64 | **8.10** | 64,718,709 | 10,517 | 19,416 |
| LaunchLab | 2,088 | 8.70 | 2.75 | 35,166,088 | **16,842** | **10,550** |
| **both** | **0** | | | | | |
| total | 8,242 (= 8,242 unique signatures) | 34.34 | 10.84 | 99,884,797 | 12,119 | 29,965 |

This window is the one to plan on: its pump figure, **8.10 notifications per slot**, reproduces the
live scorer's own 8.2 /slot over 8 h 33 m almost exactly, so the window is representative and the
LaunchLab figure beside it can be trusted at the same weight.

*100.16 s, 319 slots, 08:26Z — a quiet LaunchLab window, kept for the range:* pump 3,108
(9.74 /slot, 31,377,496 B, 22,556 credits/h); LaunchLab 491 (1.54 /slot, 8,437,335 B, 17,183 B/notif,
6,065 credits/h); both 0; total 3,599 notifications = 3,599 unique signatures.

**(d) Block census, 25 consecutive blocks, slots 446071410-446071434, `getBlock` full.** 29,263
transactions, 24,976 successful; **193** mention the pump program, **125** mention LaunchLab,
**0 mention both**. Mean serialised transaction object: pump 11,279 B, LaunchLab 17,522 B
(p90 20,913).

**(e) `getSignaturesForAddress`** (for the failure share only): LaunchLab 4,000 signatures over 67 s
(slots 446071492-446071704) of which 1,113 succeeded — **72 % of LaunchLab transactions fail**, and
`failed: false` keeps every one of them off the socket. pump: 2,000 signatures over 24 s, 645
succeeded (68 % fail).

### 1.4 What the numbers say

The **per-notification size is stable** across every measurement: LaunchLab 17,183-17,896 B,
pump 10,096-10,630 B. LaunchLab frames are **1.65x** a pump frame — Token-2022 on both legs, 18
accounts on the trade instruction, two extra fee-vault accounts, and larger `meta` blocks.

The **notification rate is not stable**: LaunchLab measured 1.54, 3.77, 4.53 and 5.00 per slot in
four windows within thirty minutes, against pump's 6.34, 7.72, 8.2 and 9.74. The ratio
LaunchLab/pump ranged **0.16 to 0.65 by count** and **0.27 to 1.10 by bytes**.

So the honest planning range is:

| basis | LaunchLab bytes / pump bytes | added credits/h on the 27,561/h baseline |
|---|---|---|
| **combined classified, 240 s, 760 slots (reference)** | 35,166,088 / 64,718,709 = **0.543** | **+15,000** |
| combined classified, 100 s, 319 slots (quiet) | 8,437,335 / 31,377,496 = 0.269 | +7,400 |
| block census, 25 slots (count x mean size) | 0.648 x 1.554 = 1.007 | +27,700 |
| standalone A / same-minute pump control | 689.1 / 739.9 = 0.931 | +25,700 |
| standalone B / same-minute pump control | 817.3 / 739.9 = 1.105 | +30,500 |

**Plan for +15,000 credits/h, with a +30,000 ceiling.** The 240-second window is the only one whose
pump half reproduces the eight-and-a-half-hour average, so it carries the most weight; the standalone
runs and the block census bracket the busy case. Combined: **42,500 credits/h central, 58,000 worst
case**, i.e. **30.6 M credits per 30 days central, 41.8 M worst case**, against 19.8 M today. On a
Business plan (100 M/mo) that is 31-42 % utilisation. On a Developer plan (10 M/mo) it is impossible —
pump alone is already 2x over. The crate's `--credit-budget 8,500,000` hard stop (`config.rs:241`,
enforced at `watchdog.rs:141`) would be reached in **159 h instead of 245 h**; it must be raised in
the same change or the process will exit mid-week.

### 1.5 The options

**Option 1 — one subscription, two programs in `accountInclude`.**
`accountInclude: [PUMP, LanMV9...]`. One connection, one filter, one ack, no change to `ws.rs`
beyond the array. Cost: exactly the sum of the two streams (measurement (c): zero overlap, one frame
per transaction, so nothing is saved by merging and nothing is paid twice). **Cost: +28,000
credits/h.**
*Defect:* the decoder can no longer tell the venue from the subscription. Because the two programs
share the event-CPI tag and the `TradeEvent` discriminator (finding 1), the decoder **must** be
program-gated first (D1 below). This option is safe only after D1 ships.

**Option 2 — two subscriptions on the one connection. (Recommended.)**
Send `transactionSubscribe` twice on the same socket, ids 1 and 2. Identical bytes, identical
credits, one connection. Each `transactionNotification` carries `params.subscription`, so the venue
is known before a single byte of the payload is parsed.
*Code cost:* `decode.rs:280-289` (`Params`) must keep `subscription`; `Parsed::Notification` must
carry it; `ws.rs:300-320` (`await_ack`) must accept two acknowledgements rather than returning on the
first; the gap marker (`ws.rs:415-425`) becomes per-subscription. About 60 lines.
*Why it wins:* it is the only option that makes the venue a property of the transport rather than a
property of a payload whose discriminators collide. D1 is still required as defence in depth (a
router can invoke both programs in one transaction — 0 of 3,599 did today, but the pump Custom Pairs
aggregator path makes that a matter of time), but the common case never depends on it.

**Option 3 — a second connection and a second `WsTask`.**
Two independent sockets feeding the one engine channel. Cost: +1 credit per connection (noise) and
the same bytes.
*For:* a LaunchLab outage cannot stall the pump stream; the two can carry different commitments; the
rejection logic (`ws.rs:180-205`, which kills the process after
`MAX_REJECTIONS_AFTER_SUBSCRIBED = 20`) stops being shared.
*Against:* `Frame::Gap` (`ws.rs:50-53`) becomes ambiguous — a gap on the LaunchLab socket currently
voids every pending trigger, pump ones included (`engine` voids by slot window, not by venue), so
the marker must be tagged and the void must be venue-scoped. Two watchdogs, two backoffs, two sets
of metrics. **Recommend only if venue isolation is later wanted; not for the first ship.**

**Option 4 — narrow the LaunchLab filter.** LaunchLab is mostly not our market: of 1,322,978 live
`PoolState` accounts, 1,044,011 are SOL-quoted and 251,364 USD1-quoted (`PRICING.md` §0.1, by
`getProgramAccounts` on `dataSize: 429`). Two narrowings are available and both are free:

* **`accountInclude: [4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7]`** — the StonkFun
  `platform_config`. I re-verified on the reference trade that it is **account index 3 of every
  `buy_exact_in`**, so it is present in every StonkFun trade and in nothing else. Measured twice:
  **08:36Z, 128.3 s, 32 slots: 39 notifications, 611,323 B, 0.30 notif/s, 15,675 B/notif,
  17.2 MB/h = 343 credits/h**; and **08:50Z, 301.2 s, 92 slots: 139 notifications, 2,188,275 B,
  0.46 notif/s, 15,743 B/notif, 26.2 MB/h = 523 credits/h**. Call it **~500 credits/h**: **20x
  cheaper** than the whole program and **1.8 % of the current pump bill**. Every notification in
  both runs was LaunchLab; none was pump; the per-notification size is stable at 15.7 kB. Caveat:
  it sees only StonkFun, so a LaunchLab pool launched by any other platform is invisible.
* **`accountInclude: [LanMV9...]` + `accountExclude: [So111...112]`** — the quote mint is **account
  index 10** of the trade instruction (verified: `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` =
  SPYx on the reference trade), so excluding wrapped SOL drops every SOL-quoted LaunchLab trade —
  1,044,011 of the 1,322,978 live pools. **Measured (08:44Z, 182.85 s, 172 slots): 233
  notifications, 2,769,134 B, 1.27 notif/s, 11,885 B/notif, 54.5 MB/h = 1,090 credits/h.** A **10x**
  reduction against the whole program, **4.0 %** of the current pump bill, and it keeps every
  platform rather than just StonkFun. *Caveat:* it also drops any transaction that touches WSOL for
  another reason — which is exactly the SOL-funded aggregator path `TARGET_CUSTOM_PAIRS.md`
  describes, so it hides how a SOL buyer reaches these curves. The drop in bytes per notification
  from 16,842 to 11,885 is that missing router traffic showing up in the measurement.
* `accountRequired` is also accepted by `transactionSubscribe` and expresses the AND
  (`accountInclude: [LanMV9...]`, `accountRequired: [4E876q...]`) if the program id is wanted in the
  filter for clarity.

### 1.5.1 The options side by side

| option | connections | subs | filter | added credits/h | share of today's bill | measured |
|---|---|---|---|---|---|---|
| OPT1 one subscription, two programs | 1 | 1 | `accountInclude: [pump, LanMV9...]` | **+15,000** (ceiling +30,000) | +54 % | M4 / M5 |
| **OPT2 two subscriptions, one connection** | 1 | 2 | same sets, kept apart | **+15,000** (ceiling +30,000) | +54 % | M4 / M5 (same bytes) |
| OPT3 two connections | 2 | 2 | same sets | +15,000 and +1 credit per connection | +54 % | M4 / M5 |
| OPT4a StonkFun only | 1 | 2 | `accountInclude: [4E876q...]` | **+500** | **+1.8 %** | M8, M8b |
| OPT4b LaunchLab minus WSOL | 1 | 2 | `accountInclude: [LanMV9...]`, `accountExclude: [So111...112]` | **+1,090** | **+4.0 %** | M9 |

### 1.6 Recommendation

**Option 2 (two subscriptions, one connection), with the StonkFun `platform_config` narrowing
available as a flag.** Ship D1 (program-gated dispatch) first regardless. Raise
`--credit-budget` in the same change. Keep `processed`, `base64`, `transactionDetails: full`,
`failed: false`, `vote: false` — `failed: false` alone is already suppressing **72 %** of LaunchLab's
transactions, and `transactionDetails: full` is not optional: the LaunchLab event does not carry the
mint or the buyer, so the instruction account list must arrive with it (finding 2).

---

## 2. Decoding — one list

The custom-pairs fixes `CS1`-`CS8` from `docs/custom_pairs/CUSTOM_PAIRS.md` §5 are folded in as
`D15`-`D22` so this is one ordered list rather than two.

### 2.0 What breaks today if a LaunchLab trade arrives at the current parser

Three steps, each re-checked against the code and against
`2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`:

1. **It arrives only if the transaction also mentions the pump program**, because
   `accountInclude` is pump-only. Measured overlap: **0 of 3,599** notifications in the 100 s
   classified window and **0 of 318** relevant transactions in the 25-slot block census. So today
   it essentially never arrives — but "essentially never" is not "never", and
   `CUSTOM_PAIRS.md` §5 already names *"a foreign Anchor program reusing the `TradeEvent`
   discriminator inside a pump-mentioning transaction"* as the leading explanation of the
   unexplained `decode_failures` (50 in 8 h 33 m on the live process). **This is that program.**
2. **`decode_events` (`decode.rs:711-745`) walks every inner instruction of every group and never
   asks which program emitted it.** `InnerIx` (`decode.rs:453-458`) deserialises only `data`; it
   does not even keep `programIdIndex`. So the LaunchLab self-CPI reaches the test at
   `decode.rs:723`, `bytes[8..16] == TRADE_EVENT_DISC`, and **passes it**, because
   `sha256("event:TradeEvent")[..8] == bddb7fd34ee661ee` for both programs (recomputed) and both use
   `EVENT_CPI_DISC = e445a52e51cb9a1d` (`decode.rs:37`), Anchor's `sha256("anchor:event")[..8]`
   little-endian.
3. **`decode_trade` (`decode.rs:820-822`) then rejects it only on length.** The self-CPI payload is
   155 bytes, so `body = &bytes[16..]` is **139 bytes** and `139 < TRADE_PREFIX_LEN (250)` returns
   `None`; `decode.rs:728` increments `tx.decode_failures` and the trade is dropped in silence.

**Net effect today: silent loss, no corruption.** Net effect if either side's payload ever changes
length: `decode_trade` would read `mint` from the first 32 bytes of `pool_state`, `sol_amount` from
`total_base_sell` (793,100,000,000,000 -> "793,100 SOL"), `is_buy` from a byte of `virtual_quote`,
`user` from the rest of the reserves, and the whole thing would enter the books. The guard is a
coincidence of two unrelated struct sizes. **D1 is the highest-severity item in this report.**

### 2.1 Structural — must land before anything else

| id | file:lines | change |
|---|---|---|
| **D1** | `decode.rs:453-458`, `711-745` | `InnerIx` gains `programIdIndex`. `decode_events` resolves it against the full key list and dispatches on **`(emitting program, event discriminator)`**, never on the discriminator alone. Every unmatched `(program, disc)` pair gets its own counter instead of the shared `decode_failures`. |
| **D2** | `decode.rs:498-499`, `679-709` | Ordering: `decode_events` currently runs **before** `attach_accounts`, which is the only place the full key list (static keys ++ `meta.loadedAddresses.writable` ++ `.readonly`) is built. Build the key list first and pass it to `decode_events`, which now needs it for D1 and for D5. |
| **D3** | `decode.rs:635-678` (`tx_prefix`) | The prefix parser stops at the static keys. It must continue: the shortvec of compiled instructions, and for each one `program_id_index: u8`, `accounts: shortvec<u8>`, `data: shortvec<u8>`. Without this the LaunchLab mint and buyer are unreachable (finding 2). Cap the walk the way `MAX_STATIC_KEYS` (`decode.rs:533`) caps the keys. |

### 2.2 LaunchLab

| id | item | detail |
|---|---|---|
| **D4** | program + event constants | `LAUNCHLAB_PROGRAM = LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`. `LL_TRADE_EVENT_DISC` is the **same eight bytes** as `TRADE_EVENT_DISC` and must therefore be a program-scoped constant, never a global match arm. `LL_POOL_CREATE = 97d7e20976a173ae`, `LL_CLAIM_VESTED = 15c2725778d3e220`, `LL_CREATE_VESTING = 96980bb334d2bf7d` (all recomputed as `sha256("event:<Name>")[..8]`). |
| **D5** | `LaunchLabTradeEvent` | 139-byte body, read off the reference trade: `pool_state` pubkey @0, then `u64` @32 `total_base_sell`, @40 `virtual_base`, @48 `virtual_quote`, @56 `real_base_before`, @64 `real_quote_before`, @72 `real_base_after`, @80 `real_quote_after`, @88 `amount_in`, @96 `amount_out`, @104 `protocol_fee`, @112 `platform_fee`, @120 `creator_fee`, @128 `share_fee`, then `u8` @136 `trade_direction`, @137 `pool_status`, @138 `exact_in`. Verified values on `2WoZ...`: `[793100000000000, 1073025605907025, 393240329, 222232475216698, 102716828, 386626848602453, 221499919, 120286675, 164394373385755, 300717, 1202867, 0, 0]`, direction 0, status 0, exact_in 1. |
| **D6** | length branch | **Branch on body length, do not assume.** 139 = current; **130 = the legacy build** (`t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4`, slot 359600900), which has no `creator_fee` and no `exact_in` and emitted **no `Program data:` log at all**. Anything else: reject and count, never best-effort. This is the opposite policy to `decode_trade_tail`. |
| **D7** | mint / buyer / quote from accounts | The event has none of them. From the `buy_exact_in` / `sell_exact_in` account list (re-verified index by index on `2WoZ...`, 18 accounts on chain): `0 payer` (the buyer, `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`), `1 vault_authority` (`WLHv2UAZ...`), `2 global_config`, `3 platform_config` (`4E876q...` = StonkFun), `4 pool_state`, `5 user_base_token`, `6 user_quote_token`, `7 base_vault`, `8 quote_vault`, `9 base_token_mint`, `10 quote_token_mint` (`XsoCS1Tf...` = SPYx), `11/12 token programs`, `13 event_authority`, `14 program`, `15 system_program`, `16 platform_fee_vault`, `17 creator_fee_vault`. Bind the self-CPI in inner-group `i` to the top-level instruction at index `i` (the group index is already used for routes, `decode.rs:442-451`). |
| **D8** | direction | `trade_direction` (0 = quote in / base out = buy) replaces `is_buy`. **`amount_in` / `amount_out` swap roles with the direction** — unlike pump, where `sol_amount` and `token_amount` have fixed roles. `exact_in` says which of the four instruction variants produced the event. |
| **D9** | reserves | `vs := virtual_quote + real_quote_after`, `vt := virtual_base - real_base_after` (from `base_reserve = virtual_base - real_base`, `quote_reserve = virtual_quote + real_quote`, `LAUNCHLAB_PROGRAM.md` §5, curve_type 0 on all 509 `GlobalConfig` accounts). `rs := real_quote_after`. These drop straight into `Trade.vs` / `Trade.vt` / `Trade.rs` (`curve.rs:177-179`) with no change to the constant-product arithmetic. |
| **D10** | fill rounding | `curve.rs:234-241` `buy_tokens` computes `vt - floor(vs*vt/(vs+s)) - 1`. LaunchLab computes `floor(net_in * base_reserve / (quote_reserve + net_in))`; `LAUNCHLAB_PROGRAM.md` §5 shows the first form gives **one unit too high** on the reference trade. A venue branch (or a per-venue fill function) is required, or every simulated fill is off by one raw unit. |
| **D11** | fees | Four fields, not two: `protocol_fee` (`GlobalConfig.trade_fee_rate`, offset 27, = 2500 on all 509 configs), `platform_fee` (`PlatformConfig.fee_rate`, offset 104, = 10000 on StonkFun), `creator_fee` (`PlatformConfig.creator_fee_rate`, offset 720, = 0 on StonkFun), `share_fee` (the **third `u64` argument** of the instruction, 0 on the target's trades). Total rate denominator 1,000,000. One total fee is taken first, then split with floor division and the protocol fee absorbs the dust. Realised total on the reference trade: 1.250000 % exactly. |
| **D12** | `PoolCreateEvent` | `pool_state` @8, `creator` @40, `config` @72, then `MintParams{decimals, name, symbol, uri}` (borsh strings — **no fixed offsets past 104**), `CurveParams`, `VestingParams`, `amm_fee_on`. It carries **no base mint and no virtual reserves**; the base mint is an `initialize*` account and the virtual reserves are derived by the program from the curve params (the derivation is **not established** in our decoding). Consequence for `engine.rs:768-789`: the `--dev-trigger-no-buy` synthetic trade, which exists to give a launch a position-0 fill state, has **no reserves to carry** on LaunchLab until the first real trade. |
| **D13** | graduation | LaunchLab has **no `CompleteEvent`**. The curve ends when `pool_status` (byte 137 of the event body) leaves 0, and/or when `migrate_to_amm` `cf52c091fecf91df` / `migrate_to_cpswap` `885cc8671cda908c` appears. `MintState::completed` / `complete_slot` (`engine.rs:313-315`) must be driven from those. |
| **D14** | keying | The engine keys everything on `mint: Pubkey` (`engine.rs` `self.mints: HashMap<Pubkey, MintState>`; `WalletOutcome.mint: u64` is `Pubkey::hash64`, `score.rs:379`, `decode.rs:87-91`). On LaunchLab the market is the **pool**, and `pool_state = PDA["pool", base_mint, quote_mint]` — one base mint can in principle carry several pools. The key must become `(venue, pool)`. |
| **D15** | Token-2022 | Verified on `3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF`: instruction `amount_in` 319,726,978,670 against `TradeEvent.amount_in` 316,529,708,883 — a 1 % Token-2022 transfer fee on the way in. **Always take the curve inputs from the event, never from the instruction arguments.** |
| **D16** | timestamp | `Trade.ts` (`curve.rs:184`) feeds the UTC day ring (`score.rs` `DayRow`, `HISTORY_DAYS = 30`, `config.rs:71`) and `last_seen_utc`. LaunchLab's event has no timestamp and the notification has no `blockTime` (measured across 3,599 frames). It must be estimated from the slot (`SLOTS_PER_SECOND`, `config.rs`) against a periodically re-anchored slot/time pair, and the row must record which it was. |

### 2.3 pump Custom Pairs — `CUSTOM_PAIRS.md` §5 carried over verbatim

| id | was | file:lines | change |
|---|---|---|---|
| **D17** | CS1 | `decode.rs:172-178`, `210-216` | `is_sol_quote()` returns **true** for `None`. Replace the bool with `{ Sol, Mint(Pubkey), Unknown }`; `Unknown` is **not** SOL. Fail closed. |
| **D18** | CS2 | `decode.rs:859-890` | `decode_trade_tail` is best-effort with no record of where it stopped. Record the reader offset at each early return; expose `bytes_unread`; metric when non-zero. |
| **D19** | CS3 | `decode.rs:892-923` | `decode_create` leaves **8 bytes unread on every create since 2026-09-09**. Read the trailing `u64`; alert only if non-zero. |
| **D20** | CS6 | `decode.rs:925-932` | `decode_complete` reads 104 of a 136-byte body; read the trailing `quote_mint` so a graduation can be attributed. |
| **D21** | CS7 | `decode.rs:44-48`, `172`, `210` | The SOL test is `q == ZERO \|\| q == WSOL`; all 93 allowlisted quote assets collapse into one bucket. Embed the allowlist **with decimals and token program** from `docs/custom_pairs/custom_pairs.json`. Decimals measured 6, 8 and 9 across the live set (`PRICING.md` §4.1) — never assume 9. |
| **D22** | CS4 | `engine.rs:824-826` | Keep the skip; also set `m.skip`; break `skipped_quote` out per quote mint. |
| **D23** | CS5 | `engine.rs:763-765` | Split the skip reason into `Mayhem \| NonSolQuote \| Unknown` on `MintState` (`engine.rs:319`, one `skip: bool` today). |
| **D24** | CS8 (blocker) | `engine.rs:1103-1104`, `818-821`; `recorder.rs:289-293` | `facts.skip` and `detail.broken` gate **only** `RecorderRow::admissible()`, i.e. the study rows. `record_wallet` / `record_creator` run unconditionally, so the wallets/creators books — the sniper's real inputs — take every evaluated trigger. Live state today: `evaluated_wallet 514,611 + evaluated_dev 32,211 = 546,822` book entries against `recorder_rows 184,148`. Gate the books on both tests, and retract pending triggers when `m.skip` is set retroactively, the way `vetoed_dust` already does at `engine.rs:919-929`. |

---

## 3. The unit problem — every SOL- or lamport-denominated thing in the engine

Verdict key: **[Q]** becomes per-quote-asset (the same integer, a different unit and a different
`10^decimals` scale); **[P]** must be converted at a price; **[F]** must be re-derived, best as a
fraction of the curve; **[=]** dimensionless, unchanged; **[X]** loses its meaning and needs a new
input.

The general result, stated once: **the engine's returns are already dimensionless and survive
untouched; its thresholds are not.** Every `t1*`, `flow*`, `exit_*`, `edge*`, `sharpe`, `win`,
`capture` and every `sim` cell is *profit per unit of position* — a ratio of two quantities in the
same currency. Those pool across venues with no conversion. What does not survive is (a) the
absolute flow thresholds, (b) the `10^9` scale factor, (c) the fee constant, and (d) the SOL costs
inside the P&L.

### 3.1 `curve.rs`

| line | item | today | verdict |
|---|---|---|---|
| 84 | `FEE: f64 = 0.0125` | pump's per-side fee | **[F]** per-pool: `(trade_fee_rate + platform_fee_rate + creator_fee_rate + share_fee_rate) / 1e6`. Realised 1.250000 % on the reference LaunchLab trade — accidentally equal today, structurally different. |
| 86 | `TIP_BUY = 0.0011` | SOL relay tip | **[P]** real SOL, paid whatever the curve's quote asset. The target paid a 0.0011 SOL node1 tip on the SPYx trade. |
| 88 | `TIP_SELL = 0.001` | SOL | **[P]** |
| 90 | `BASE_FEE = 0.000005` | SOL signature fee | **[P]** |
| 91 | `LAMPORTS: f64 = 1e9` | raw -> display divisor | **[Q]** `10^decimals`; measured 6 / 8 / 9 across the sixteen live quote assets. |
| 93 | `COPY_SOL = 1.0` | our position size | **[P]** for the cap; **[F]** for the resulting edges, which must be re-measured (depth, fees and the trader population all differ). |
| 102-104 | `BALANCE_TWIN_REL 0.01`, `BALANCE_TWIN_ABS_LAMPORTS 10_000_000` | affiliation pre-balance twin | **[X]** The input is `meta.preBalances`, the wallet's **SOL** balance. On a quote-asset curve the buyer spends token inventory and its SOL barely moves (`TARGET_CUSTOM_PAIRS.md`: the target never spends SOL). The rule stays *valid* and becomes *powerless*. It needs a second leg reading `meta.preTokenBalances` / `postTokenBalances`, which `decode.rs` does not parse at all. |
| 112 | `FLOWX_LEAD_SELL_LAMPORTS = 500_000_000` | "the lead dumped 0.5 SOL" | **[F]** It means "about a sixtieth of the curve". StonkFun's median `virtual_quote` across every live pool is 27.4-33.3 SOL-equivalent for 15 of 16 assets (`PRICING.md` §4.3), so converting lands within +/-10 % — but the exact test is `lead_sell_q_k / (virtual_quote + real_quote)` and that needs **no price at all**. |
| 115 | `ONE_SOL_LAMPORTS = 1_000_000_000` | floor of the quick-chunk gate `G >= max(S/2, 1 SOL)` | **[F]** half the gate is already size-relative and free; the floor is the SOL half. |
| 124 | `LADDER_T5_F5_LAMPORTS = 2 SOL` | s+5 survival checkpoint | **[F]** |
| 135 | `LADDER_CREATOR_SELL_LAMPORTS` | = line 112 | **[F]** |
| 96-98 | `FLOW_MAX_K`, `FLOW_DRAWDOWN 0.90` | | **[=]** |
| 117-140 | `LADDER_QUICK_BIG/SMALL`, `LADDER_T5_PX 1.13`, `LADDER_T5_REST_PX 0.955`, `LADDER_T10_PX 1.10`, `LADDER_T10_SHARE`, `LADDER_MOONBAG_K`, `LADDER_DRAWDOWN 0.85`, `LADDER_STAGNATION_*`, `TRAIL_DRAWDOWN 0.90` | price ratios | **[=]** and provably safe: they compare the pool price to itself over at most 20 slots (~8 s), while `PRICING.md` §5 measures the quote asset's own FX drift at **35 bp/hour** = 0.08 bp over the window. The stops are 450-1,500 bp wide. FX cannot fire them. |
| 141 | `SIZE_TWIN_REL 0.05` | two buy sizes within 5 % | **[=]** both candidates are on the same pool, so the unit cancels. |
| 162 | `PEAK_STOP 0.85` | | **[=]** |
| 169-205 | `struct Trade`: `.sol` (175), `.vs` (177), `.rs` (179) | integer lamports | **[Q]** quote raw units |
| 188 | `Trade.pre_lamports` | | **[X]** see 102-104 |
| 184 | `Trade.ts` | event timestamp | **[X]** LaunchLab has none; estimate from the slot and tag the source. |
| 213-215 | `Trade::sol_f()` | `/ LAMPORTS` | **[Q]** |
| 219-225 | `price(vs, vt)` | lamports per raw token | **[Q]** ratios of it are safe, its absolute value is not comparable across pools. |
| 228-231 | `copy_net_lamports` | `(copy_sol * 1e9) / (1 + FEE)` | **[Q]** + **[F]**: both constants are wrong at once. |
| 234-241 | `buy_tokens` | integer constant product | **[=]** arithmetic, but **[F]** rounding: LaunchLab's floor form differs by one raw unit (D10). |
| 244-250 | `sell_sol` | integer constant product | **[=]** |
| 296-310 | `Candidate.sol` (304), `.pre_lamports` (302) | | **[Q]** / **[X]** |
| 334-337 | `balance_twin` | | **[X]** |
| 340-343 | `size_twin` | | **[=]** |
| 418-553 | `Outcome`: `.buys` `.sells` `.csells` `.lsells` `.cum` `.cum_others` `.cum_reach` (421-494) | `f64` SOL vectors | **[Q]** display only |
| 444 | `.creator_sold_sol` | | **[Q]** |
| 488 | `.affiliated_sol: f32` | | **[Q]** |
| 434 | `.st_end: (vs, vt, rs)` | | **[Q]** on elements 0 and 2 |
| 420, 432, 442 | `.p0`, `.pend`, `.maxx` | prices | **[Q]** absolute; **[=]** as ratios |
| 516-542 | `.buys_lam` `.sells_lam` `.net_lam` `.cum_reach_lam` `.buys_all_lam` `.sells_all_lam` `.lead_sell_lam` `.creator_sell_lam` | **integer lamports — the re-simulation invariant** | **[Q]** rename to `*_q`, same integers, different unit. `MATH_ENGINE_V3` §4's "all flow tests read integer lamports" survives verbatim. |
| 562 | `AfterBuy.sol_lam` | | **[Q]** |
| 590, 592, 601, 617 | `OutcomeDetail.lead_sell_first_lam`, `.lead_sell_rug_lam`, `.g_prefix`, `.side_sol_lam` | | **[Q]** |
| 694-695 | `PreFeatures.sol_5`, `.sol_20` | integer lamports | **[Q]** |
| 1242-1290 | `g()` `f()` `g_others()` `f_others()` `g_reach()` `f_reach()` divide by `LAMPORTS`; `g_reach_lam()` `f_reach_lam()` integer | | **[Q]** |
| 1291-1298 | `px(k)` | ratio | **[=]** |
| 1300-1302 | `reach_sol(k)` | `st_end.2 / LAMPORTS` | **[Q]** |
| 1313 | `fill_at_position` | | **[=]** |
| 1339 | `Position.entry_px` | lamports per raw token | **[Q]** |
| 1343 | `Position.sold_sol` | | **[Q]** |
| 1402-1403 | `sell_frac`: `gross * (1 - FEE) / LAMPORTS` | | **[Q]** + **[F]** |
| **1420-1422** | **`Position::pnl`** = `sold_sol - (copy_sol + TIP_BUY + BASE_FEE + n_sells*(TIP_SELL + BASE_FEE))` | | **[P] — the one mandatory price in the whole engine.** `sold_sol` and `copy_sol` are quote; the three cost constants are SOL. On a same-asset round trip the *gross* return needs no price at all; only netting the relay tip out of it does. |
| 1449-1710 | the thirteen `simulate_*`, all `copy_sol: f64` | | **[Q]**/**[P]** through `Position` |
| 1505-1507 | `simulate_ladder`: `s_lam = copy_sol * LAMPORTS`, `quick_big_lam = max(s_lam/2, ONE_SOL_LAMPORTS)`, `quick_small_lam = s_lam/4` | | **[F]** |
| 1526 | `creator_sell_lam[k] >= LADDER_CREATOR_SELL_LAMPORTS` | | **[F]** |
| 1545 | `f5_lam < LADDER_T5_F5_LAMPORTS` | | **[F]** |
| 1614 | `simulate_hold_lead`: `lead_sell_lam[j] >= FLOWX_LEAD_SELL_LAMPORTS` | | **[F]** |

### 3.2 `engine.rs`

| line | item | verdict |
|---|---|---|
| 93 | `DEFAULT_SIZES: [f64; 3] = [COPY_SOL, 2.0, 3.0]` | **[P]** cap; **[F]** edges |
| 103 | `per_sol(pnl, size)` | **[=]** provided both are one unit |
| 191 | `Params.min_trigger_sol` (default 0.5, `config.rs:259`) | **[F]** the scoring pool floor; it is a curve fraction wearing a SOL costume |
| 192 | `Params.min_dev_buy_sol` (0.0, `config.rs:282`) | **[F]** |
| 193 | `Params.max_curve_sol` (60.0, `config.rs:319`) | **[F]** — "a curve holding at most 60 SOL" is "at most twice the launch size" on a ~30-SOL-equivalent StonkFun curve |
| 212 | `veto_dust_dev_buy` (0.001 SOL, `config.rs:284`) | **[F]** |
| 288, 392 | `CreateInfo.dev_buy_sol`, `Launch.dev_buy_sol` | **[Q]** |
| 763-765 | create skip on `!c.is_sol_quote()` | **[X]** must become a venue/quote decision, not a skip |
| 768-789 | the synthetic `create` trade: `sol: 0`, `vs: c.virtual_sol_reserves`, `vt: c.virtual_token_reserves`, `rs: 0` | **[X]** LaunchLab's `PoolCreateEvent` has no virtual reserves (D12), so lane C has no position-0 state until the first trade |
| 820 | retroactive `m.skip = true` on a mayhem trade | see D24 |
| 824-826 | trade skip on `!t.is_sol_quote()`, `stats.skipped_quote` | **[X]** |
| 847-855 | the `Trade` build: `sol: t.sol_amount`, `vs: t.virtual_sol_reserves`, `rs: t.real_sol_reserves`, `ts: t.timestamp`, `pre_lamports: t.user_pre_lamports` | **[Q]**, plus **[X]** on `ts` and `pre_lamports` |
| 875 | `let sol = trade.sol_f();` | **[Q]** |
| 885 | `c.dev_buy_sol = sol` | **[Q]** |
| 893 | `sol > 0.0 && sol < p.veto_dust_dev_buy` | **[F]** |
| 895 | `sol >= p.min_dev_buy_sol` | **[F]** |
| 908 | `curve_before = (trade.rs - trade.sol) as f64 / LAMPORTS` | **[Q]** |
| 909 | `sol >= p.min_trigger_sol && curve_before <= p.max_curve_sol` | **[F]** — the whole lane-W admission test |
| 1172-1173 | `curve_sol`, `size_sol` onto the outcome | **[Q]** |
| 1184, 1283 | `affiliated_sol` | **[Q]** |
| 1258, 1267 | `dev_buy_sol` | **[Q]** |
| 1271 | `reach_sol: o.reach_sol(10)` | **[Q]** |
| 1273 | `creator_sold_sol` | **[Q]** |
| 1293 | `dev_bucket(dev.dev_buy_sol)` | **[F]** the bucket edges are SOL |
| 1149, 1153, 1237, 1245, 1247-1248 | the `per_sol` wrappers around `simulate_t1` / `simulate_flow` | **[=]** |
| — | `self.mints: HashMap<Pubkey, MintState>` | **[X]** key must become `(venue, pool)` (D14) |

### 3.3 `score.rs`

| line | item | verdict |
|---|---|---|
| 82 | `CONF_MIN_F5_OTHERS: f64 = 1.0` | **[F]** a confidence gate in SOL |
| 95 | `DEFAULT_WALLET_TRIGGER_MIN_SOL = 2.0` | **[F]** the headline gate |
| 76, 78, 80-83 | `SHARPE_STD_FLOOR`, `HIT_PX 1.10`, `CONF_MIN_N`, `CONF_MIN_T`, `CONF_MIN_FOLLOWERS` | **[=]** |
| 379-384 | `WalletOutcome.f5`, `.g`, `.px5`, `.t1`, `.flow` | **[Q]** on `f5`/`g`; **[=]** on `px5`/`t1`/`flow` |
| 385-386 | `.curve_sol`, `.size_sol` | **[Q]** |
| 396-397 | `.g_others`, `.f5_others` | **[Q]** |
| 417 | `.affiliated_sol` | **[Q]** |
| 420-424 | `.g_reach`, `.f5_reach` | **[Q]** |
| 688-698 | `dev_bucket` edges `0.001 / 0.5 / 2.0 / 10.0` SOL | **[F]** |
| 722, 726, 728, 755 | `CreatorOutcome.dev_buy_sol`, `.reach_sol`, `.creator_sold_sol`, `.affiliated_sol` | **[Q]** |
| 725, 727, 737, 740 | `.f5`, `.g`, `.f5_others`, `.g_others` | **[Q]** |
| 1246-1251 | `if s.g >= 1.0`, `s.f5_others >= 1.0` -> `n_g_ge1`, `n_f5_others_ge1` | **[F]** all-time counters keyed on a SOL threshold |
| 1264-1268 | `s.g_reach >= 1.0`, `s.f5_reach >= 1.0` -> `n_g_reach_ge1`, `n_f5_reach_ge1` | **[F]** |
| 1400-1418 | the same comparisons in the eviction path | **[F]** |
| 2256-2258 | `MOTION_MIN_G_OTHERS = 0.5`, `MOTION_MIN_FOLLOWERS = 2.0`, `MOTION_MIN_P_F5_OTHERS = 0.5` | **[F]** on the first; **[=]** on the other two |
| 2282-2284 | `motion()` | **[F]** through `g_reach_median` |
| 2290-2297 | `follow_score()` | **[=]** — it reads `sharpe_all`, `p_g_reach_ge1_all`, `motion`, days and hours; the only unit inside is `p_g_reach_ge1_all`, which is itself **[F]** |
| 2739-2754 | `class_default_policy(..., size_median)` with `size_median >= 3.0` | **[F]** |
| 3285-3293 | wallet class: `f5_median >= 1.5` -> strict, `>= 1.0` -> hot, `< 0.5` -> cold | **[F]** and **re-fit, not converted** — these were calibrated on pump SOL curves, and StonkFun's launch cost fell 0.29 -> 0.03 SOL on 2026-09-05/06, which changes the creator population outright |
| 3300 | `size_median` | **[Q]** |
| 3311 | headline `size_sol >= p.wallet_trigger_min_sol` | **[F]** |
| 3379-3381, 3391 | `curve_sol`, `size_sol`, `creator_sold`, `curve_p90` | **[Q]** |
| 3436-3443 | creator class: `f5_median >= 1.0` -> good/strong, `< 0.5` -> bad, `p_g_ge1 >= 0.8` | **[F]**, re-fit |
| 3450 | `dev_buy_median` | **[Q]** |
| 3499-3503 | `reach_sol`, `dev_buy_sol`, `creator_sold_sol` | **[Q]** |
| 3253 | `side_sol_p50` over `run_n > 0` rows | **[Q]** |
| 2127 | `recency()` half-life | **[=]** |

### 3.4 `registry.rs`

| line | item | verdict |
|---|---|---|
| 80 | `SIZE_HINT_BIG: f64 = 3.0` | **[P]** |
| 68 | imports `IMPACT_CAP_SOL` (`config.rs:80`, 1.0) and `MAX_SIZE_SOL` (`config.rs:126`, 10.0) | **[P]** |
| 259-263 | mirrored `curve_sol`, `size_sol`, `size_median`, `curve_p90`, `creator_sold` | **[Q]** |
| 285-287 | mirrored `reach_sol`, `dev_buy_sol`, `dev_buy_median` | **[Q]** |
| 747-749 | `edge_by_size()` | **[=]** (per-SOL returns) |
| 780-805 | `size_hint_sol()` — `SIZE_HINT_BIG` vs `IMPACT_CAP_SOL`, clamped by `w.size_median` and `MAX_SIZE_SOL` | **[P]** and **the second place a price is unavoidable**: the size to send is a SOL decision even when the market is quoted in SPYx (it is our capital). |
| 826 | the guard string `"lamports(...) < its balance before the pending buy (the target's 0x1c guard)"` | **[X]** `TARGET_CUSTOM_PAIRS.md` records that the target spends quote-asset inventory and never SOL on these markets, so the SOL-balance guard does not describe the quote-asset path. |
| 835 | `expected_g_sol_p50` | **[Q]** |
| 837 | `side_sol_p50` | **[Q]** |
| 842 | `size_hint_sol` | **[P]** |
| 1502 | `QUICK_CHUNK_RULE` ("... >= max(0.5 x size, 1 SOL)") | **[F]** the prose must change with the rule |
| 1520 | `LEAD_RULE` ("... sells at least 0.5 SOL") | **[F]** |
| 1596, 1604, 1622 | `BotHints.expected_g_sol_p50`, `.side_sol_p50`, `.size_hint_sol` | **[Q]**/**[P]** |
| 1923 | the `units:` documentation string | must name the quote asset per entry |
| 2078, 2085 | CSV headers `curve_sol,size_sol,size_median,curve_p90` and `reach_sol,dev_buy_sol,dev_buy_median` | **[Q]** — a CSV column whose unit varies per row is a trap; add a `quote` column beside them |
| 2226 | `EXIT_HEADER` `side_sol_p50` | **[Q]** |
| 99 | `BOT_HINTS_DEF` | prose, must be re-written with the unit |
| **caps** | `config.rs:51` `MAX_OUTCOMES = 50`; `config.rs:59-68` `MAX_WALLET_OUTCOMES_TOTAL = 2,000,000` / `MAX_CREATOR_OUTCOMES_TOTAL = 1,000,000` (184 B and 200 B per row, documented 568 MB + ~690 MB of accumulators); `config.rs:463/466` `max_wallets 300,000` / `max_creators 100,000` | the binding constraint on §4 |

### 3.5 `recorder.rs`

| line | item | verdict |
|---|---|---|
| 80 | `SIZE_EDGES = [2.0, 3.0, 5.0]` (lane-W size buckets) | **[F]** |
| 81 | `DEV_BUCKETS` | **[F]** |
| 707-710 | `sol6(lam) = round6(lam / LAMPORTS)` | **[Q]** — one function, every SOL field in the row goes through it |
| 792 | `side_sol` | **[Q]** |
| 820-821, 825-828 | `buys_k`, `sells_k`, `buys_all_k`, `sells_all_k`, `lead_sell_k`, `creator_sell_k` | **[Q]** |
| 822-824, 829-830 | `buys_lam_k`, `sells_lam_k`, `net_lam_k`, `lead_sell_lam_k`, `creator_sell_lam_k` | **[Q]** the integer twins — the re-simulation contract |
| 831-833 | `price_end_k`, `vs_end_k`, `vt_end_k` | **[Q]** |
| 839 | `F5_all` | **[Q]** |
| 866 | `dev_buy_sol` | **[Q]** |
| 882-883 | `rug_sol`, `rug_sol_30` | **[Q]** |
| 885-887 | `F5_class`, `G0`, `G0_lam` | **[Q]** |
| 897, 899 | `q`, `size_bucket` | **[Q]** / **[F]** |
| 900 | `curve_sol` | **[Q]** |
| 908-909 | `pre_sol_5`, `pre_sol_20` | **[Q]** |
| 918-920 | `u_share` = trigger SOL / buyer's pre-balance | **[X]** numerator is quote, denominator is SOL lamports — the ratio is meaningless on a quote-asset curve unless the denominator becomes the buyer's quote-token balance |
| 955-962 | `positions[*]` `G`, `F5`, `G_lam`, `F5_lam` | **[Q]** |
| `config.rs:155` | `RECORD_SCHEMA_VERSION = 3` | must go to 4 |

---

## 4. The books — how a wallet or creator score should treat a mix of venues and quote assets

### 4.1 The three candidate models

**A. Separate accumulators per (venue x quote asset).** Perfect comparability inside a bucket, none
across, and it is arithmetically impossible on this machine. The live registry holds **60,800
wallets** and **11,890 creators** with `MAX_OUTCOMES = 50` each (`config.rs:51`); the live checkpoint
records `evaluated_wallet 514,611` over 8 h 33 m, i.e. about **8.5 outcomes per wallet per lifetime**.
Splitting by 3 venues x 16 quote assets = 48 buckets puts the median wallet under **0.2 outcomes per
bucket**, against `min_samples = 3` (`config.rs:244`), `CONF_MIN_N = 5` (`score.rs:80`) and
`DEFAULT_EXIT_MIN_ROWS = 30` (`score.rs:89`). No entry would ever be confirmed again. Memory is
worse: the per-entry fixed cost is the 88-byte `RouteHist` (`route.rs`, asserted at
`route.rs` test `4 * LABELS.len() + 4 + 32 + 4`) plus a 120-byte all-time history plus up to 600 B of
30-day ring; x48 is ~39 kB per wallet, or **11.7 GB at the 300,000-wallet cap** on a 3.7 GB box.
**Rejected.**

**B. One book, everything normalised into SOL at the row's price.** Best sample size, best
comparability, unchanged memory. Two objections. The small one is measurable and tolerable:
`PRICING.md` §3 measures 3-30 bp of disagreement between the two deepest venues for each asset
(SPYx 7.7 bp, NVDAx 9.0, WBTC 12.7, worst SPCXx 58.0) against a smallest actionable edge of
+0.020 SOL/SOL = 200 bp, so the conversion costs 1.5-15 % of the marginal edge. The large one is not:
it **pretends two populations are one**. `PRICING.md` §4.3 is explicit that the good/bad and hot/cold
gates were fitted on pump SOL curves and that StonkFun is a different launchpad with a different
deployment cost (0.03 SOL since 2026-09-05/06, down from 0.29) and a different creator population.
Normalising makes `f5_median >= 1.0` comparable in *units* while remaining incomparable in *meaning*.

**C (recommended). One book per (role, address); dimensionless accumulators stay single; the
unit-bearing gates move onto a curve fraction; venue and quote ride on the row as two bytes.**

### 4.2 The recommendation in detail

1. **Returns pool with no conversion at all.** `t1`, `t1_reach`, `flow`, `flow_reach`, the twelve
   `ext` exit means, `t1_s2/s3`, `t1_reach_s2/s3` are all *profit per unit of position* — a ratio of
   two quantities in one currency. They already drive `edge_reach`, `std_reach`, `sharpe`, `t_stat`,
   `win_reach`, `conf`, `capture`, `exit_advice` and `follow_score`. **Nothing changes**, and the
   sample size is preserved in full. This is the whole reason model C works.
2. **The unit-bearing figures get two representations on the outcome row.** The exact integer in the
   pool's own quote raw units (the re-simulation contract), and a **curve fraction**
   `x / (virtual_quote + real_quote)` — dimensionless, exact, and **free**: both terms are in the
   `PoolState` the decoder already reads (offsets 45 and 61) and in the `TradeEvent` itself. The
   gates at `score.rs:1246-1268`, `score.rs:3285-3293`, `score.rs:3436-3443`, `score.rs:2256`,
   `engine.rs:909`, `curve.rs:112/115/124/135` move onto the fraction. No price is needed for any of
   them.
3. **Venue and quote become one byte each on the outcome row.** `venue: u8` over
   `{pump_curve, pump_curve_custom_quote, launchlab}` and `quote: u8` indexing the asset table of
   `docs/custom_pairs/custom_pairs.json` (93 entries) plus the LaunchLab set. That is enough to
   re-score a subset without a second accumulator: `score_wallet` already filters its own ring twice
   (`live_rows(os, &w, 2)` at `score.rs:3304`, the age split at `score.rs:3302-3308`), so a
   `by_venue` cut is the same pattern.
4. **Venue mix is reported with the histogram the crate already has.** `route::RouteHist`
   (`route.rs:100-140`) is exactly the right shape — a fixed array of known labels plus one
   Boyer-Moore "other" bucket, 88 bytes, constant memory, mergeable across checkpoints. Add a
   parallel `VenueHist` with 4 labels (32 + 4 + 32 + 4 = 72 B) rather than inventing anything.
5. **The price is stored on the row and used for exactly three things**: netting the SOL tips out of
   `Position::pnl` (`curve.rs:1420-1422`), `size_hint_sol` (`registry.rs:780-805`), and cross-asset
   reporting. It is stored as the exact rational `(num, den)` plus `price_pool`, `price_slot`,
   `price_conf_bp` per `PRICING.md` §4.1, never as an `f64`, so a row re-prices itself.
6. **The classes are re-fitted per venue, not converted.** `WalletClass` and `CreatorClass`
   (`score.rs:2305-2367`) keep their shape; the numbers `1.5 / 1.0 / 0.5` (`score.rs:3285-3293`) and
   `1.0 / 0.5 / 0.8` (`score.rs:3436-3443`) become a per-venue table seeded from the pump values and
   re-measured from the study week. Until a venue has enough rows, its entries are `Neutral` — which
   is already how the crate treats `n < 2`.

### 4.3 The trade-offs, stated

| | A: per venue x asset | B: one normalised book | C: recommended |
|---|---|---|---|
| sample size | ~0.2 outcomes/bucket — nothing is ever confirmed | full | **full for every return figure**; the fraction-based gates also pool |
| comparability | none across buckets | apparent, but the gates mean different things per venue | returns comparable everywhere; gates comparable within a venue and explicitly re-fitted across |
| memory | ~39 kB/entry, 11.7 GB at cap — impossible | unchanged | +2 B (venue, quote) + 2 x f32 (two curve fractions) + a 72 B `VenueHist` per entry |
| price dependence | none | **every figure** | **three call sites** |
| re-derivable offline | yes | no — a normalised row cannot be un-normalised | yes, the raw integers and the rational price are both on the row |

### 4.4 The memory cost against the documented caps

A wallet outcome row is 184 B and a creator row 200 B (`config.rs:59-68`, asserted in
`score::tests::outcome_sizes_match_the_documented_budget`), capped at 2,000,000 + 1,000,000 rows =
the documented **568 MB**. Adding `venue: u8`, `quote: u8` and two `f32` curve fractions is
**+10 B** per row after padding: +5.4 % on a wallet row, +5.0 % on a creator row, or **+30 MB** of
the 568 MB.

The crate has already made this exact decision once and recorded it: when checkpoint version 8 took
the wallet row from 136 B to 184 B, the wallet cap was cut from 3,000,000 to 2,000,000 *"to hold the
documented 568 MB total constant rather than let the budget grow by 184 MB behind the reader's
back"* (`config.rs:64-68`). Follow it: cut `MAX_WALLET_OUTCOMES_TOTAL` to **1,900,000** and
`MAX_CREATOR_OUTCOMES_TOTAL` to **950,000**, and the budget is unchanged. The cost is a shorter tail
before global eviction — from 40,000 to 38,000 fully loaded wallets — which is far from binding at
today's 60,800 wallets averaging 8.5 outcomes each.

---

## 5. The recorder and the study

The recorder writes the `rows_v3` schema of `docs/study_v3/SPEC.md` §4 at
`RECORD_SCHEMA_VERSION = 3` (`config.rs:155`), and `docs/study_v3/study_v3.py --tables-only` rebuilds
every table of `MATH_ENGINE_V3.md` from it. The user wants a one-week study after the scorer starts
listening, so the schema has to be right **before** the week starts.

### 5.1 What `study_v3.py` actually reads

`compact_rows` (`study_v3.py:1013-1045`) reads a **fixed list of keys by name** and ignores every
other key on the line. So **adding keys is free and breaks nothing** — including the 30 MB of rows
already recorded and the 184,148 rows on the live process. Renaming a key is not free.

It reads, per row: the whole `sim` block (`size -> position -> policy`, dimensionless per-unit
returns), `positions[key]["G"]`, and then `s`, `w`, `txi_bucket`, `side_n`, `side_n_hind`, `n_buys0`,
`last_aff`, `last_aff_hind`; on lane C `creator_class`, `creator`, `dev_bucket`, `dev_buy_sol`,
`has_dev_buy`, `prior_launches`, `F5_class`, `rug_slot`, `creator_sold_5`, `complete_20`,
`rug_sol_30`; on lane W `q`, `size_bucket`, `quiet`, `activity`, `hot`, `curve_sol`, `age`,
`age_bucket`, `pre_uniq_5`, `pre_uniq_20`, `last_trade_gap`, `trigger_route`, `trigger_sold_k`.

### 5.2 What to add — ten fields

Add, never rename. For a SOL-quoted pump row every new field takes its trivial value and the row is
byte-comparable with what is being written today.

| # | field | type | why |
|---|---|---|---|
| 1 | `venue` | string `{pump_curve, pump_curve_custom_quote, launchlab}` | **impossible to add later.** A row already on disk has no way to say where it came from; back-filling would mean assuming `pump_curve`, which is right today and wrong the first minute the scorer listens to two venues. |
| 2 | `pool` | base58 | the market's identity. `m` (base mint) stops being unique once a mint can have several pools (D14). |
| 3 | `quote_mint` / `quote_decimals` / `quote_is_sol` | base58 or null / u8 / bool | the unit of every `*_q_*` field on the row. Back-fillable from chain in principle, but only if `pool` exists (#2). |
| 4 | `quote_price_num` / `quote_price_den` / `quote_price_pool` / `quote_price_slot` / `quote_price_conf_bp` | u128 / u128 / base58 / u64 / u16 | **impossible to add later, and the single most important addition.** It is a point-in-time observation of a moving pool. A week of rows without it can never be re-priced: `PRICING.md` §5 measures SPYx/SOL moving 35 bp per hour and 146 bp overnight, so a price fetched a week afterwards is not the price that applied. Store the exact rational, per `PRICING.md` §4.1. |
| 5 | `fee_rate_bps` | u32 | **impossible to add later.** `study_v3.py:33 FEE = 0.0125` is a module constant, and on LaunchLab the realised rate is `trade_fee_rate + platform_fee_rate + creator_fee_rate + share_fee_rate` read from two accounts and one instruction argument, all of which can be moved by `update_config` / `update_platform_config`. Record what applied at the trigger. |
| 6 | `curve_quote_total` | u64 | `virtual_quote + real_quote` at the trigger. With this, **every** SOL threshold in the study can be re-expressed offline as a curve fraction, with no price at all (§3, §4.2 item 2). One `u64`, and it retires four hard-coded constants. |
| 7 | `buys_q_k`, `sells_q_k`, `net_q_k`, `lead_sell_q_k`, `creator_sell_q_k`, `G_q`, `F5_q`, `side_sol_q` | integer arrays / u64 | the quote-raw-unit twins of the existing `*_lam_*` fields. For a SOL row they are identical integers; keep both names so `exit_variants.py` and the existing rows keep working. |
| 8 | `ts` + `ts_source` | i64 + string `{chain_event, slot_estimate}` | LaunchLab's `TradeEvent` has no timestamp and the notification has no `blockTime` (measured over 3,599 frames, `has_blockTime_field: 0`). A row must say which it carries. |
| 9 | `base_token_program`, `quote_token_program`, `base_transfer_fee_bps`, `quote_transfer_fee_bps` | base58 x2, u16 x2 | Token-2022 transfer fees change what reached the curve — verified 1 % on `3K68Sy...`. Without them the row's own `sim` cannot be reproduced from the instruction side. |
| 10 | `scaled_ui_multiplier`, `scaled_ui_effective_ts` | f64, i64 | `ScaledUiAmountConfig` (Token-2022 extension type 25) on SPYx is 1.005714560286254 and **ratchets on a schedule** (`PRICING.md` §4.1). It is a display transform the scorer must never apply, but a human reconciling a row against an equity quote needs it, and it is only knowable at the time. |

Everything else — the base mint's decimals, the pool's creator, the platform config, the curve
params — is static and can be back-filled from chain at leisure. **Items 1, 4, 5 and 10 cannot.**

### 5.3 Does `study_v3.py` itself need changing?

For the existing tables on existing rows: **no.** `compact_rows` ignores unknown keys, and the `sim`
block is already dimensionless.

For the new rows: **four changes, each one line, each impossible without the fields above.**

| `study_v3.py` | today | change |
|---|---|---|
| `:33 FEE = 0.0125`, `:37-39 TIP_BUY / TIP_SELL / BASE` | module constants | read `fee_rate_bps` off the row; the three SOL costs must be divided by the row's price before they are netted (`:352`, `:399`) |
| `:34-36 LAM / LAM_I / HALF_LAM` used as absolute thresholds inside `simulate` at `:452, :469, :487, :491, :510, :513, :528, :540` | 1 SOL, 0.5 SOL | scale by the row's `quote_decimals`, or better, compare against `curve_quote_total` fractions |
| `:75 LANE_W_MIN = 1.0`, `:586-587 SIZE_LABELS / SIZE_EDGES = (2, 3, 5)` | SOL cuts | per-venue, or curve-fraction cuts |
| `:751 cls = "good" if f5_med >= 1.0 else ("bad" if f5_med < 0.5 ...)`, `:791 hot` | SOL medians | per-venue tables (§4.2 item 6) |

One further change is structural rather than numeric: `compact_rows` builds one lane-C and one
lane-W list. Add `venue` to the `base` dict it builds (`:1029-1031`) so every table can be cut by
venue; without that, a mixed rows file silently averages two populations into each cell — exactly the
failure `SPEC.md [A5]` was written to prevent.

### 5.4 The ordering constraint

**The venue tag and the price block must exist on the row before the first LaunchLab or custom-pair
notification is admitted.** If the stream is switched on first, that week's rows are unusable for
anything except pump, and the books are permanently mixed with no way to separate them.

---

## 6. Continuity — the checkpoint, the migration, and what can ship without losing the books

### 6.1 The checkpoint already knows how to do this

`out/state.json` is at `version 8` and holds the accumulators as **positional** rows:
`WalletRow` (`score.rs:365-374`, 33 elements) and `CreatorRow` (`score.rs:705-720`, 33 elements),
with a hand-written deserialiser that accepts a 16-, 25-, 26- or 33-element row and defaults what is
missing (`score.rs:620-660` and `:870-905`). `import::migrate` then lands a pre-reach row at
`--dev-bundle-floor + 1` with `t1_reach` taken from its own `t1` ladder.

So the migration is the one the crate has already done three times:

* **Append** the new elements (`venue: u8`, `quote: u8`, `g_reach_frac: f32`, `f5_reach_frac: f32`)
  **after** the existing 33, exactly as version 8 appended the context and per-size columns after the
  nested extension block, and for the same reason (`score.rs:712-719`).
* A version-8 file read by a version-9 binary yields `venue = pump_curve`, `quote = SOL`, fractions
  `0.0` — which is **correct** for every row in the book today, because every one of them is a pump
  SOL curve. **No book is lost, no entry is re-scored, no `follow_list` entry moves.**
* Gate every figure that reads a fraction behind the existing generation mechanism.
  `WalletOutcome.ext.policy_gen` (`score.rs:360`) already does this job for the per-size columns:
  `live_rows(os, &w, 2)` at `score.rs:3304` excludes rows written before the sweep existed, so the
  report never quotes a decay that was never measured. Bump it to `3` (or add a parallel `unit_gen`)
  and a fraction-based gate reads `0` only on rows that genuinely have none.
* `registry_archive.jsonl` is append-only, keyed by address, last line wins
  (`registry.rs:88 ARCHIVE_DEF`). It is unaffected.
* `EngineStats::add` (`engine.rs:435-...`) sums every counter field-by-field and is pinned by
  `stats_add_covers_every_field`; new counters (`skipped_quote_by_mint`, the per-`(program, disc)`
  decode counters of D1) must be added there in the same commit or the test fails — which is the
  intended behaviour.

### 6.2 What can ship on its own, in order

| step | ships | checkpoint | books | why it is safe alone |
|---|---|---|---|---|
| **1** | **D1-D3**: program-gated event dispatch, `InnerIx.programIdIndex`, the instruction-list parser | unchanged (v8) | unchanged | No new subscription, no schema change. It closes the discriminator collision (finding 1) and turns the 50 unexplained `decode_failures` into named per-`(program, discriminator)` counters. Ship this first, on its own, today. |
| **2** | **D17-D21** (CS1-CS3, CS6-CS7): fail-closed quote classification, `bytes_unread` metrics, the 93-asset table | unchanged | unchanged | Pure decoding hygiene. It changes **which** trades are admitted only in the case that is currently failing open, which is the case nobody wants admitted. |
| **3** | **D22-D24** (CS4, CS5, CS8): per-quote-mint attribution, split skip reasons, and **gating the books** | unchanged | **changes** | CS8 stops a live leak: `facts.skip` gates only the study rows today, and the books hold 546,822 entries against 184,148 rows. Snapshot `out/registry.json`, `out/state.json` and the latest `creators_*.json` before it lands, and record the change in the report's `definitions` — the numbers will move and a reader must be told why. |
| **4** | **rows_v3 schema v4 + checkpoint v9** (§5.2, §6.1) | **v8 -> v9**, back-compatible | unchanged | Must land **before** the study week. Items 1, 4, 5 and 10 of §5.2 cannot be back-filled. |
| **5** | **The LaunchLab subscription and D4-D16**, behind a `--venue launchlab` flag defaulting **off** | v9 | unchanged until the flag is set | Ingestion and decoding only. With the flag off, not one byte of the books changes; with it on, every new outcome carries `venue = launchlab` and is separable forever. Raise `--credit-budget` in the same change (§1.4). |
| **6** | **The unit re-derivation**: curve fractions replacing the lamport thresholds (§3), per-venue class tables (§4.2 item 6) | v9 | **changes** | Last, and behind a flag, because it moves every gate. Run it in shadow first: the crate can compute both the lamport gate and the fraction gate on the same row and report the disagreement rate before either is made load-bearing. |

### 6.3 The two things that are irreversible

1. **Admitting a non-pump outcome into the books before the venue tag exists.** There is no
   after-the-fact way to tell a LaunchLab outcome from a pump one inside an accumulator: the ring
   holds `WalletOutcome`s, and `mint` is already a 64-bit truncation (`Pubkey::hash64`,
   `decode.rs:87-91`). Step 4 must precede step 5.
2. **Recording a study week without the price block.** §5.2 item 4. There is no archival query that
   recovers the price that applied at a given slot cheaply, and the quote asset moves 35 bp/hour.

### 6.4 What is not established

* The derivation of `virtual_base` / `virtual_quote` from the `CurveParams` in `PoolCreateEvent` — so
  a LaunchLab launch has no position-0 fill state before its first trade (D12). Whether `initialize*`
  can be read for it instead: **not established**.
* Whether Helius bills a second `transactionSubscribe` on the same connection separately from the
  first. The metering rule quoted is per-byte on the connection, and the two-subscription option
  streams the same bytes as the one-subscription option, so it should be identical — but this was
  **not measured**: every measurement here used a single subscription per connection.
* Whether the pump Custom Pairs aggregator path ever puts the pump program and LaunchLab in one
  transaction. Measured 0 of 8,242 notifications (240 s), 0 of 3,599 (100 s) and 0 of 318 block-census transactions, which is
  evidence of rarity, not of impossibility.
* The share of LaunchLab volume that is StonkFun rather than the 1,044,011 SOL-quoted and 251,364
  USD1-quoted pools. The `platform_config` filter was measured twice (39 notifications over 128 s,
  139 over 301 s) and the two agree, but neither covers a full trading session, and both were taken
  with the US equity market shut.
* The `accountExclude: [WSOL]` filter was measured once, over 182.85 s. Its first attempt was
  refused with HTTP 429 — the account is rate-limited on concurrent WebSocket handshakes while the
  live scorer holds its own connection, which is itself worth knowing before a second connection is
  opened (OPT3).
