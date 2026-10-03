# Streams fact sheet — what the bot consumes, records and replays

Written 2026-09-19 for Phase 2 (`bot/PHASE2_PLAN.md` W-A). Read-only survey; nothing here is a decision unless tagged [design].
Tags: **[measured]** from data or code in this tree · **[doc]** from a document in this tree · **[helius]** from Helius docs fetched
2026-09-19 (URL given) · **[open]** not established — a live test or a Helius answer is needed. Paths are relative to `/home/mdghlas/HFT_system/`.

## 0. The four feeds at a glance

| feed | tier | endpoint | filter cap | cost | plan | delivers |
|---|---|---|---|---|---|---|
| Enhanced WebSocket `transactionSubscribe` (the scorer's, and shadow's) | post-execution, `processed` | `wss://mainnet.helius-rpc.com/?api-key=` (also `wss://beta.helius-rpc.com`, the Gatekeeper edge) | 50,000 addresses across the three lists | 2 credits / 0.1 MB uncompressed + 1 per connection | Developer+ | JSON: base64 tx + full `meta` (logs, inner instructions, balances) |
| `preconfSubscribe` (the entry trigger) | pre-shred: Helius at leader execution (with status), BAM at commit-to-execute | `wss://beta.helius-rpc.com/?api-key=` | **500** per list | **10 credits per message** (a signature seen from both sources bills twice) | **Professional+** | binary: `version u8 ‖ slot u64 LE ‖ tx_index u64 LE ‖ status u8 ‖ wire tx` — **no meta, no logs, no inner instructions** |
| LaserStream gRPC (backbone, position/exit feed) | post-execution, `processed` | `https://laserstream-mainnet-fra.helius-rpc.com` (`-ams`, `-fra-untruncated`) | 10,000,000 account includes per stream | 2 credits / 0.1 MB (or LaserStream Plus TB tiers) | Business+ (10 conns) / Professional (100 conns) | protobuf `SubscribeUpdate`: decoded message + full meta, 24 h replay |
| JSON-RPC backfill | history | `https://mainnet.helius-rpc.com/?api-key=` | — | 1 credit per call | any | `getSignaturesForAddress` ≤1,000/page; `getTransaction` v1; `getSignatureStatuses` ≤256 |

Sources: rows 1–4 [helius] §1–§4 below; caps also in `research/docs/final_system/STREAM_LIMITS.md:6-23` [doc]; the tier names follow
`docs/STREAMS_AND_LATENCY.md:5-20` [doc]. A sibling feed the design has not considered, `preprocessedSubscribe`, is in §2.6.

## 1. Enhanced WebSocket `transactionSubscribe` — exactly as the scorer uses it

### 1.1 The request the scorer sends [measured: `scorer/src/ws.rs:228-250`, `:254-257`; constants `scorer/src/config.rs:15-17`]

```json
{"jsonrpc":"2.0","id":1,"method":"transactionSubscribe","params":[
  {"accountInclude":["6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"],"accountExclude":[],"vote":false,"failed":false},
  {"commitment":"processed","encoding":"base64","transactionDetails":"full","showRewards":false,"maxSupportedTransactionVersion":0}]}
```

- `id` 1 is the pump.fun feed; a second request, `id` 2, subscribes Raydium LaunchLab on the same connection under `--venue pump,launchlab`
  (`ws.rs:259-276`). `accountExclude` holds the Mayhem program only under `--exclude-mayhem-program`, which drops every `create_v2` (`ws.rs:252-257`).
- `commitment` defaults to `processed` (`config.rs:297-299`); endpoint `wss://mainnet.helius-rpc.com` with the key appended as `?api-key=` (`config.rs:43-44`, `ws.rs:333-339`).
- **The bot must send `"maxSupportedTransactionVersion": 1`** (the JSON integer). The scorer's `0` is the recorded blind spot: measured live on 2026-09-16,
  a version-0 subscriber in base64 receives a v1 transaction as `transaction: {}` — no body, no meta, no version (111 of 9,375 frames in 150 s); a
  version-1 subscriber receives an 824-byte body beginning `81 01 …` with inner instructions and logs [measured: `research/docs/study_final/TX_VERSION_1_BLINDNESS.md:19-29`].
  Helius: "Set `maxSupportedTransactionVersion: 1` on `transactionSubscribe` with `transactionDetails: "accounts"` or `"full"`"; omitted or `0` fails
  `getTransaction` with `-32015` [helius: https://www.helius.dev/docs/rpc/transaction-v1].
- Documented filter fields: `vote`, `failed`, `signature`, `accountInclude`, `accountExclude`, `accountRequired`, `tokenAccounts` (`balanceChanged|all|none`);
  options `commitment` (`processed|confirmed|finalized`, default processed), `encoding` (`base58|base64|jsonParsed`, default base64), `transactionDetails`
  (`full|signatures|accounts|none`), `showRewards`, `maxSupportedTransactionVersion` (`0|1`). Address lists: "up to 50,000 addresses in the
  `accountInclude`, `accountExclude` and `accountRequired` arrays" [helius: https://www.helius.dev/docs/enhanced-websockets/transaction-subscribe].
  So **yes, `accountInclude` exists on this feed** and could carry the whole follow list; the scorer filters on the program instead and reads wallets from the events.
- Plan: `transactionSubscribe` "require[s] a Developer, Business, or Professional plan" [helius: https://www.helius.dev/docs/enhanced-websockets]. The
  scorer's rejection hint says the same (`ws.rs:323-330`).

### 1.2 The notification frame [helius: transaction-subscribe page above; measured: `scorer/src/decode.rs:548-624`]

```
{"jsonrpc":"2.0","method":"transactionNotification","params":{"subscription":<u64>,"result":{
  "signature":"<base58>","slot":<u64>,"transactionIndex":<u64, present in the doc example, optional in the parser>,
  "transaction":{"transaction":["<base64>","base64"],
                 "meta":{"err":null,"status":{"Ok":null},"fee":5000,"preBalances":[..],"postBalances":[..],
                         "preTokenBalances":[..],"postTokenBalances":[..],"logMessages":[..],"innerInstructions":[{"index":n,"instructions":[{"programIdIndex","accounts","data":"<base58>"}]}],
                         "rewards":null,"loadedAddresses":{"writable":[..],"readonly":[..]},"computeUnitsConsumed":n}}}}}
```

- v1 adds `costUnits` to `meta` and `transactionConfig` (`computeUnitLimit`, `priorityFee` as a lamport total, `loadedAccountsDataSizeLimit`, `heapSize`)
  to the JSON message [doc: `TX_VERSION_1_BLINDNESS.md:10-13`; helius: transaction-v1 page]. With base64 encoding the config is in the wire bytes, not in JSON.
- What the scorer reads: `meta.err` (non-null → `Parsed::Failed`), `innerInstructions[*].instructions[*].data` (base58; a self-CPI whose data is
  `e445a52e51cb9a1d` + event discriminator + Borsh event: TradeEvent `bddb7fd34ee661ee`, CreateEvent `1b72a94ddeeb6376`, CompleteEvent `5f72619cd42e9808`),
  `logMessages` (`Program <id> invoke [1]` lines → the route; a `Log truncated` line voids the route), `preBalances` + `loadedAddresses` (user pre-balance),
  `preTokenBalances` (LaunchLab audit only), and only the **prefix** of the base64 transaction (signatures, version byte, header, static keys)
  [measured: `decode.rs:1-40`, `:607-624`, `:746-761`, `:1029-1061`]. `read_prefix` returns `None` for any version byte other than `0x80`
  (`decode.rs:1033-1037`) — the bot's parser replaces this, see `program/facts/runtime_rules.md:520-590` for the v1 byte layout.
- Entry points: `parse_message_routed(text, buf, source_of)` (`decode.rs:854-892`) is the live path; `parse_message` (`decode.rs:826-829`) is `#[cfg(test)]`
  only. The venue is resolved from `params.subscription` **before** any event is decoded (`decode.rs:831-847`, `pipeline.rs:68-79`), never from the payload.
  `decode_rpc_result` (`decode.rs:894-916`) parses a `getTransaction` reply with the same decoder — the shape the bot's backfill and replay tests can reuse.
- Frame sizes: a notification is "about 10 to 17 KB", a JSON-RPC reply under 200 bytes (`ws.rs:67-70`); the decoder scratch buffer is 4,096 bytes (`decode.rs:98`).

### 1.3 Connection handling, gaps and the bounded channel [measured: `scorer/src/ws.rs`, `config.rs`, `pipeline.rs`, `watchdog.rs`]

| behaviour | value | where |
|---|---|---|
| connect timeout / ack timeout | 20 s / 20 s; up to 32 frames tolerated before the pump ack, forwarded in arrival order | `ws.rs:54-59`, `:591-603` |
| client ping | every 30 s (Helius closes idle sockets after 10 min; Helius: "send a ping at least once per minute") | `config.rs:51-52`, `ws.rs:523-525`, `:566-571`; [helius: enhanced-websockets page] |
| silence watchdog | warn at 20 s, force reconnect at 60 s of no frames | `config.rs:53-56`, `watchdog.rs:190-200` |
| reconnect backoff | 1 s doubling to 30 s; resets only after a session that streamed ≥ 60 s | `config.rs:57-62`, `ws.rs:419-479` |
| rejections (HTTP 4xx, JSON-RPC error reply) | 3 in a row before any ack, 20 after → fatal exit 2; a LaunchLab-side error never counts | `config.rs:63-70`, `ws.rs:24-32` |
| socket → engine channel | `tokio::mpsc` bounded, `--channel-capacity` **4096**, `try_send` only; full → drop + count, never block | `config.rs:633-635`, `ws.rs:786-827` |
| gap marker | `Frame::Gap { feeds }` precedes the next frame after a lost session or a drop; the engine voids triggers whose window overlaps it | `ws.rs:14-19`, `:215-222`, `:777-781`, `pipeline.rs:57-64` |
| drop attribution | a bounded scan of the first 256 / last 64 bytes for `"subscription":N` names the feed; unknown → every acked feed | `ws.rs:60-66`, `:283-315`, `:747-757` |
| slot clock | `engine.max_slot` = highest notification slot seen | `pipeline.rs:117-119` |
| backlog metric | `capacity − tx.capacity()` after each send | `ws.rs:804-810` |

What went wrong in the recording, and what the bot must size for [measured: `study_archive/STOP_REPORT.md:15`, `research/docs/study_final/DATA_LOSS_INCIDENTS.md:23-26`, `:68-75`]:
24 reconnects, 578 gaps, 2,091 voided triggers and **127,909 dropped notifications** in 68 h 46 m, all drops inside 2026-09-14 16:06–18:30 UTC: silences of
65–100 s, then a catch-up burst that overran the 4,096-slot channel while the host was swapping. Rates: 63.6 pump notifications/s at the stop, status-line
peaks of 176/s on 09-14 (`study_archive/logs/scorer.log.2026-09-14`), 126,746 MB received in total (16,062 MB of it LaunchLab) ≈ 1.6 GB/h for pump.fun alone.

### 1.4 Credits [helius: https://www.helius.dev/docs/billing/credits; measured: `config.rs:45-50`, `STOP_REPORT.md:15`]

Not per notification: **2 credits per 0.1 MB of uncompressed streamed data + 1 credit per connection**. A 10–17 KB frame is therefore 0.2–0.34 credits.
The scorer's meter counts every received byte (`ws.rs:740-745`); measured 36,857 credits/h with both feeds at the stop (6.11 M in 68.8 h), ~24,000/h in the
original pump-only probe (`config.rs:49-50`). The scorer's `--credit-budget` stop is the pattern the bot copies (CLAUDE.md §3.3 item 6).

### 1.5 Gatekeeper [helius: https://www.helius.dev/docs/llms.txt, "Gatekeeper"]
`wss://beta.helius-rpc.com/?api-key=` serves the same `transactionSubscribe` with "identical responses, same pricing", minus Cloudflare, "tens to hundreds of
milliseconds" faster. The scorer already takes `--ws-url` (`config.rs:653-655`). Whether it helps here is [open] — measure `slot age` on both.

## 2. `preconfSubscribe` — the pre-confirmation entry trigger

[helius] unless marked. Sources: https://www.helius.dev/docs/api-reference/pre-confirmations/preconfsubscribe (API reference),
https://www.helius.dev/docs/pre-confirmations/preconf-subscribe (guide), https://www.helius.dev/docs/pre-confirmations/overview,
https://www.helius.dev/docs/api-reference/pre-confirmations/preconfunsubscribe; in-tree: `research/docs/final_system/STREAM_LIMITS.md:6-36`,
`docs/STREAMS_AND_LATENCY.md:24-31`, `docs/PROGRAM_AND_BOT_DESIGN.md:253-271` [doc].

### 2.1 Subscribe, acknowledge, unsubscribe

```json
{"jsonrpc":"2.0","id":1,"method":"preconfSubscribe","params":[{"includeBam":false,"failed":false,"regionInclude":["fra","ams"],
  "accountInclude":["<up to 500 base58 keys>"],"accountExclude":[],"accountRequired":[]}]}
→ {"jsonrpc":"2.0","id":1,"result":24040}
{"jsonrpc":"2.0","id":2,"method":"preconfUnsubscribe","params":[24040]}   → {"jsonrpc":"2.0","id":2,"result":true}
```

| field | meaning (doc wording) |
|---|---|
| `params` omitted | "receive every transaction from both Helius and BAM" — never do this: ~27 M credits/day for pump.fun alone was the program-level estimate [measured: `feasibility_redteam.json`, CLAUDE.md §3.2] |
| `includeBam` (default true) | `false` "drops BAM preconfirmations so you receive Helius preconfirmations only" |
| `failed` | `true` failed only, `false` successful only; "either value excludes Helius transactions with unknown status"; omit → all |
| `regionInclude` | `slc fra lon pit sgp ewr tyo ams dal dub mia lax iad sea hkg sqq`; "transactions without region information are dropped when this is set" |
| `accountInclude` | "must reference at least one of these accounts … Capped at 500 entries" |
| `accountExclude` | dropped if any; "takes precedence over `accountInclude`"; 500 |
| `accountRequired` | must reference all; 500 |
| evaluation | AND, in the order `includeBam → failed → regionInclude → accountExclude → accountRequired → accountInclude`; ALT-loaded accounts are matched server-side |
| errors | invalid key or region → JSON-RPC `-32602` |

### 2.2 The binary frame (every notification after the JSON ack)

| bytes | field | type | doc wording |
|---|---|---|---|
| 0 | `version` | u8 | "Payload schema version. Currently 1." — "Always read and check the version byte first" |
| 1–8 | `slot` | u64 LE | "The slot the transaction is scheduled in" |
| 9–16 | `tx_index` | u64 LE | "Index of the transaction within the slot. Always 0 for BAM preconfirmations" |
| 17 | `status` | u8 | `0` failed, `1` success, `2` unknown (BAM is always 2) |
| 18+ | `transaction` | bytes | "The transaction in Solana wire format" — legacy, v0 or v1, "exactly as the validator serialized them" |

"The payload has no source field. Don't infer a BAM origin from `tx_index = 0`." Duplicates: "deduplicated per source, not across sources … you can receive the
same signature twice, and the two copies may report different slots. Deduplicate by signature." "A preconfirmation is an early signal, not a guarantee."
**No meta, no logs, no inner instructions** — the bot decodes the top-level instruction itself (CLAUDE.md §3.3 tier 1/2).

### 2.3 Decoding the bytes — a correction to `docs/ARCHITECTURE.md:19`
"Legacy and v0 transactions use the signatures-first layout that `bincode` produces. Transaction v1 (SIMD-0385) uses a message-first layout with signatures
at the end, so **`bincode` fails on v1 payloads**." Recommended Rust decoder: `agave-transaction-view` ("parses legacy, v0, and v1 transactions in place");
`wincode` with a current SDK `VersionedTransaction` also works [helius: preconfsubscribe reference, "Decoding the transaction"; crates.io 2026-09-19:
`agave-transaction-view` 7.0.0, `wincode` 0.6.1]. The architecture's "parse frame → bincode tx" step must read "v1-aware parser". The target sends 80% v1
(`TX_VERSION_1_BLINDNESS.md:44-49`), so a bincode-only path would drop most of his traffic and every fast sender like him.

### 2.4 Limits, plan, cost, coverage
- **500 entries per list; Professional or higher; 10 credits per message**, "billing is per message, not per unique signature. A transaction delivered by both
  Helius and BAM counts twice" → subscribe with `includeBam: false` unless BAM's earlier commit-to-execute signal is proven worth double billing [open].
- Coverage: "The stream is not continuous. Coverage scales with the share of network stake forwarding to Helius or running BAM" (34% of stake at launch),
  "During slots whose leader is covered by neither source, you'll receive no preconfirmation messages for that slot." Hit rate on our list: [open], measured in shadow.
- Stated nowhere [open]: connections or subscriptions per key, message rate limits, reconnect guidance, ms latency figures (`STREAM_LIMITS.md:47-57` lists the same gaps).
- Keepalive: the doc example pings every 30 s (`setInterval(() => ws.ping(), 30_000)`).

### 2.5 Re-subscribing when the follow list changes
No filter-update method is documented — a list change is `preconfUnsubscribe` + `preconfSubscribe` (or a second subscription first, then unsubscribing the old
one, if one connection may hold two: [open]). The loss window is one round trip, which is why the list changes on the scorer's 900 s report cadence and not per
trigger [doc: `PROGRAM_AND_BOT_DESIGN.md:261-267`; `config.rs:300-302`]. 500 is exactly `--follow-top 500` (`config.rs:625-626`): no headroom (`STREAM_LIMITS.md:14-16`).

### 2.6 A sibling feed on the current plan: `preprocessedSubscribe` [helius: https://www.helius.dev/docs/preprocessed-transactions/preprocessed-subscribe, /overview]
Same endpoint `wss://beta.helius-rpc.com`, "available on all paid plans", **0.1 credits per message**, "each API key is limited to 10 concurrent
connections/subscriptions", lists of **5,000** addresses, `accountInclude`/`accountRequired` must name at least one account, ALT resolution server-side.
Binary frame: `version u8 ‖ slot u64 LE ‖ signature[64] ‖ wire tx` (73-byte prefix; the signature is there "so you can identify and deduplicate … without decoding").
Tier: "primarily shreds decoded directly as they arrive at the validator", "~8 ms faster on average than the processed commitment level", "typically after
Preconfirmations, before processed"; no execution status. It is the shred tier `docs/STREAMS_AND_LATENCY.md:10-12` names, at 1/100 of the credit price and
without the Professional gate. **Not in the design** — a candidate for measuring the pre-confirmation-class hit rate in shadow before the plan upgrade (decision
39.1); whether its timing reaches the trigger's slot is [open] and must be measured against `ENTRY_LATENCY.md`'s bar, not assumed.

## 3. LaserStream gRPC — the backbone

[helius] sources: https://www.helius.dev/docs/laserstream/grpc, https://www.helius.dev/docs/api-reference/laserstream/grpc/subscribe,
https://www.helius.dev/docs/laserstream/clients, https://www.helius.dev/docs/laserstream/historical-replay, https://www.helius.dev/docs/laserstream/log-truncation,
https://www.helius.dev/docs/faqs/laserstream, https://www.helius.dev/docs/rpc/transaction-v1. Proto: `yellowstone-grpc-proto/proto/{geyser,solana-storage}.proto`
(github rpcpool/yellowstone-grpc master, fetched 2026-09-19) [doc, external].

### 3.1 Endpoints, auth, plan, cost
- Frankfurt `https://laserstream-mainnet-fra.helius-rpc.com`, Amsterdam `…-ams…`, London `…-lon…`; the doc's own advice: "if deploying in Europe, use
  Amsterdam (ams) or Frankfurt (fra)". Untruncated-log twins `…-fra-untruncated…` / `…-ewr-untruncated…` exist because **log messages are truncated to 10 KB by
  default**; the untruncated endpoints have **no historical replay**. The bot reads events from inner instructions, not logs, so the standard endpoint suffices.
- Auth: gRPC metadata `x-token: <API key>` ("Verify your x-token and endpoint" in the FAQ); the Rust SDK takes `LaserstreamConfig { api_key, endpoint, .. }`.
- Mainnet needs Business or Professional; **10 concurrent gRPC connections on Business, 100 on Professional**; "up to 10 million account includes per stream,
  unlimited program filters"; billing 2 credits / 0.1 MB uncompressed, or LaserStream Plus 5 TB $400 … 100 TB $6,000/month (Professional only). Measured
  pump.fun firehose: 36 msg/s p50, 113/s p99, ≈5–14 GB/day [doc: `PROGRAM_AND_BOT_DESIGN.md:281-285`]. `zstd` is opt-in and adds CPU: "benchmark it … before
  enabling it for latency-sensitive streams".

### 3.2 Client crates [helius: transaction-v1 page "Minimum version with transaction v1 support"; crates.io 2026-09-19]

| crate | minimum for v1 (`transactionConfig` fields present) | current | notes |
|---|---|---|---|
| `helius-laserstream` (Rust) | **0.6.3** | 0.7.1 | auto-reconnect + replay from the last seen slot built in; depends on its own `laserstream-core-proto ^12`, `tonic ^0.12.1`, `prost ^0.12` |
| `yellowstone-grpc-client` | **13.3.0** | 13.5.1 | raw Yellowstone client, "works against the same endpoints"; `tonic ^0.14`, `yellowstone-grpc-proto ^12.7.0` |
| `yellowstone-grpc-proto` | **12.6.0** | 12.7.0 | carries `Message.config: TransactionConfig` (SIMD-0385) |
| `solana-sdk` / `solana-transaction-status` | "a release built on Agave 4.2 crates" | — | needed to *send* v1 (`program/facts/runtime_rules.md:588-589`) |

[design note] The two stacks pull different `tonic` majors (0.12 vs 0.14); on the 3.7 GB box compile one, not both. The Helius SDK gives reconnect+replay for
free; the raw client gives control over the bidirectional sink. Pick in `bot/SPEC.md`.

### 3.3 The subscribe request for one program at `processed`
```json
{"transactions":{"pump":{"vote":false,"failed":false,"account_include":["6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"],"account_exclude":[],"account_required":[]}},
 "slots":{"clock":{"filter_by_commitment":true}},"commitment":0,"accounts":{},"blocks":{},"blocks_meta":{},"entry":{},"accounts_data_slice":[]}
```
Rust (`SubscribeRequest::default()`, `request.transactions.insert("pump", SubscribeRequestFilterTransactions { vote: Some(false), failed: Some(false),
account_include: vec![PUMP], ..Default::default() })`, `request.commitment = Some(CommitmentLevel::Processed as i32)`) — the doc's own example shape
[helius: clients page, Rust quick start]. `CommitmentLevel` = `PROCESSED 0 | CONFIRMED 1 | FINALIZED 2`. Filter semantics: fields AND, list values OR,
`account_required` all; `account_include` matches static keys **and** ALT-loaded addresses; `token_accounts` (tag 30) and `match_mints` (tag 32) widen matching
and are not wanted here. Add PumpSwap `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` and our own nonce accounts to the include list (SPEC.md §5.1b reads nonce
changes from the stream). Failed transactions off: our own failed copies are then invisible on this feed and must be counted from `getSignatureStatuses` (§4.3) — or
turn `failed: true` on for a second, `account_include = [hot key]` filter [design choice, open].

### 3.4 Replay (`from_slot`), keepalive, filter replacement
- `from_slot` (u64, field 11): "replay is currently limited to the last 216,000 slots (≈24 hours)"; older than the window → the request is rejected with
  `Operation was attempted past the valid range`; **older than ~20 minutes returns finalized-only data** even on a `processed` subscription (no forks, no
  intra-slot updates); the last ~20 min carry true commitment semantics. Historical replay honours the transaction filters.
- Ping: **do not put `ping` in the initial `SubscribeRequest`** — "causes LaserStream to silently ignore all subscription filters"; send
  `SubscribeRequest { ping: Some(SubscribeRequestPing { id }), .. }` separately on the open sink; the server sends a Ping every 15 s and answers with Pong.
  Idle-timeout length: not stated [open]. Yellowstone README says the same about `ping` (README "Filters for streamed data").
- Filter replacement: `Subscribe` is `rpc Subscribe(stream SubscribeRequest) returns (stream SubscribeUpdate)` (geyser.proto:11), i.e. the client may send
  further requests on the open stream; Yellowstone semantics overwrite the whole subscription with the new request (`STREAM_LIMITS.md:40-42`, from Triton's
  docs). **Helius documents no in-place update and promises no losslessness** [open: `STREAM_LIMITS.md:54-55`, `PROGRAM_AND_BOT_DESIGN.md:291-294`]. The design
  sidesteps it: subscribe to the pump.fun program once and select mints in memory (`PROGRAM_AND_BOT_DESIGN.md:296-313`) [design].

### 3.5 What a transaction update carries [doc: `solana-storage.proto:23-48`, `:62-84`; `geyser.proto:176-229`]
`SubscribeUpdate { filters: [label], transaction: SubscribeUpdateTransaction { slot, transaction: SubscribeUpdateTransactionInfo { signature: bytes, is_vote,
transaction: Transaction { signatures: [bytes], message: Message { header, account_keys: [bytes], recent_blockhash, instructions: [CompiledInstruction
{program_id_index, accounts: bytes, data: bytes}], versioned: bool, address_table_lookups, config: Option<TransactionConfig { priority_fee, compute_unit_limit,
loaded_accounts_data_size_limit, heap_size }> (v1 only) } }, meta: TransactionStatusMeta { err, fee, pre_balances, post_balances, inner_instructions
[+ inner_instructions_none], log_messages [+ log_messages_none; truncated at 10 KB], pre_token_balances, post_token_balances, rewards, loaded_writable_addresses,
loaded_readonly_addresses, return_data, compute_units_consumed, cost_units }, index: u64 } }, created_at: Timestamp }`.
So: **yes** to meta with logs and inner instructions; the message arrives **decoded into protobuf fields, not as wire bytes** — the bot's tier-2 layout decoder
must accept both the raw bytes (pre-confirmation) and this structured form. `index` is the transaction's position in its block, the field the scorer's
`lead_txi` comes from on the WebSocket (`transactionIndex`); whether the two agree is [open] — check on the first shared hour. Slot updates carry
`SlotStatus { PROCESSED 0, CONFIRMED 1, FINALIZED 2, FIRST_SHRED_RECEIVED 3, COMPLETED 4, CREATED_BANK 5, DEAD 6 }` (geyser.proto:29-37), the bot's slot clock.

## 4. Backfill — `getSignaturesForAddress`, `getTransaction`, `getSignatureStatuses`

| call | request | limits | credits | in use |
|---|---|---|---|---|
| `getSignaturesForAddress` | `[address, {"limit":1000,"before":"<sig>","until":"<sig>","commitment":..,"minContextSlot":..}]` → `[{signature, slot, err, memo, blockTime, confirmationStatus}]` | `limit` 1–1,000 per page; "never inspects transaction bodies, so v1 signatures list normally" | 1 | `target_wallet/target_watch/record_sigs.py:30-31`, `:97-116` (page 1000, one call a minute) |
| `getTransaction` | `[sig, {"encoding":"base64"|"json","maxSupportedTransactionVersion":1}]` | `1` must be the JSON integer; omitted or `0` → error `-32015` on a v1 transaction; base64 needed for client-side decoding and for bodies over 1,232 bytes | 1 | `target_wallet/target_bodies/fetch_bodies_v3.py:234-236` (json, v1; 429/5xx → backoff `:262-278`; an RPC error recorded, never a null body) |
| `getSignatureStatuses` | `[[sig…], {"searchTransactionHistory":true}]` → per sig `{slot, confirmations, err, confirmationStatus}` | **≤ 256 signatures per call**; `searchTransactionHistory` searches the ledger cache beyond the recent status cache | 1 | `program/SPEC.md:870-876` (§5.1b step 5: every copy of an intent in one call) |

Sources: [helius: https://www.helius.dev/docs/api-reference/rpc/http/getsignaturesforaddress, …/getsignaturestatuses, https://www.helius.dev/docs/billing/credits
(standard RPC 1 credit; `getSignaturesForAddress`, `getTransaction`, `getSignatureStatuses` each listed at 1); https://www.helius.dev/docs/rpc/transaction-v1];
[doc: `program/facts/spec_evidence.md:313-319`, `research/docs/target_live/CENSUS_RESULT.md` via `docs/STREAMS_AND_LATENCY.md:31`]. Rate limits: Developer
50, Business 200, Professional 500 RPC req/s [helius: https://www.helius.dev/docs/billing/plans]. Measured: 50 `getTransaction` calls in 1.09 s with no
credit headers in the reply (`target_bodies/credit_measurement.json`); the fetcher's own ledger bills itself 10× the documented rate so the cap binds early
(`fetch_bodies_v3.py:56-61`). Backfill is never on the hot path; within 24 h prefer LaserStream `from_slot` (§3.4), beyond it the RPC pair
[doc: `PROGRAM_AND_BOT_DESIGN.md:273-279`].

## 5. What the scorer's recorder writes — the study's ground truth a replay tool compares to

[measured: `scorer/src/recorder.rs:1-45`, `:807-854`, `:1016`, `:1509-1525`, `:1883-1888`; `scorer/src/config.rs:214`, `:498-529`;
`study_archive/rows/recorder_meta.json`; `study_archive/STOP_REPORT.md:39-50`, `:72-82`; `scorer/docs/study_v3/SPEC.md:165-254`]

- **Files** (`out/rows/`, archived read-only at `study_archive/rows/`): `triggers_<YYYYmmddTHHMMSS>Z.jsonl.gz` (rows, 151 files) and
  `tails_<stamp>.jsonl.gz` (74 files), rotated every `--record-rotate` (1 h), compressed by external `gzip` at rotation, swept to `--record-keep` (48) per family;
  plus `recorder_meta.json` (schema version, every field definition, hygiene list, `sim_sizes [1,2,3]`). Written off the engine mutex from a bounded
  `try_send` queue (rows dropped 0, tails dropped 0 in the run). Archive: 1,370,337 rows (W 1,283,723 / C 86,614), 789,235 tails, join 100%, malformed 0.
- **Row = one evaluated trigger**, written when the window closes (lane W at s+21, lane C at s+31). Schema version **5**. Key counts: lane C 95, lane W 96
  on `pump_curve`; a non-`pump_curve` venue row carries 9 audit keys more (`admission_frac`, `admission_rule`, `arith_ok`, `preconf_rule`, `preconf_side`,
  `preconf_size`, `preconf_size_status`, `sim_status`, `venue_ix`) — measured on `triggers_20260916T172114Z`; **`STOP_REPORT.md:81` calls these "the
  exit-extension block", which is wrong** (they are SPEC.md §4.2's audit keys of the rows-only venues). Three eras: 65/64 keys from 09-10 01:32 (no `venue`
  = `pump_curve`), 94/93 from 09-12 06:55, 96/95 from 09-13 08:57; tails only from 09-13 14:59:44 UTC.
- **Row keys, grouped** (names exact; SPEC.md §1–§2 defines them):
  - identity/join: `lane` (C|W), `m` (mint), `s` (trigger slot), `lead_u` (trigger wallet), `lead_txi` (its transaction index), `w` (window), `venue`, `pool`, `ts`, `ts_source`;
  - trigger: `q` (W: size SOL), `size_bucket`, `trigger_route` (`axiom`, `padre`, …), `trigger_ix_stack_height`, `u_share`, `fee_rate_ppm`, `curve_sol`/`curve_quote_total`,
    `txi_frac`, `txi_bucket`, `txi_max`; C: `create_txi`, `dev_buy_sol`, `has_dev_buy`, `dev_bucket`, `ahead_of_lead`;
  - walk-forward class (what the engine reads): W `hot`, `prior_triggers`, `prior_f5_median`, `prior_hit`, `age`, `age_bucket`, `quiet`, `activity`,
    `pre_uniq_same/prev/5/20/100`, `pre_sol_5/20`, `last_trade_gap`; C `creator_class`, `prior_launches`, `prior_f5_median`, `prior_rug_rate`, `prior_rug_n`, `prior_side_n_median`, `prior_dev_buy_median`;
  - affiliation: `side_n`, `side_sol`, `side_sol_q`, `side_same_tx`, `side_contiguous`, `run`, `rules{balance,payer,route,run,sell}`, `verdicts`, `after_buys0`
    (`[txi_delta, intra, sol, affiliated, vs_post, vt_post]` per buy behind the lead), `n_buys0`, `n_cands`, `last_aff`, hindsight twins `side_n_hind`, `last_aff_hind`;
  - per-slot vectors k = 0..20 (21 entries): `buys_k`, `sells_k`, `buys_all_k`, `sells_all_k`, integer `buys_lam_k`, `sells_lam_k`, `net_lam_k`, `lead_sell_k`,
    `lead_sell_lam_k`, `creator_sell_k`, `creator_sell_lam_k`, `price_end_k`, `vs_end_k`, `vt_end_k`, and `*_q_k` twins (byte-identical on SOL rows);
  - fills: `positions{"0","1",…,"late"}` each `{vs, vt, before_fill, at_end, others_ahead, G, F5, G_lam, F5_lam, G_q, F5_q}` (C positions 0–6, W 0–4 + late);
    `sim{"1","2","3"}{position}{policy → pnl per SOL}` computed by the writer (`--record-sim writer`);
  - outcomes: `F5_all`, `F5_class`, `G0`, `G0_lam`, `px5_all`, `complete_20`, `trigger_sold_k`, `rug_slot`, `rug_sol`, `rug_sol_30`, `creator_sold_5`, `n_trades_20`, `n_trades_mint`;
  - quote block (v4): `quote_mint`, `quote_decimals` (read it, never assume 9), `quote_is_sol`, `quote_price_num/den` (decimal strings), `quote_price_pool/slot/age_slots/conf_bp/status`,
    `base_token_program`, `quote_token_program`, `base_transfer_fee_ppm`, `quote_transfer_fee_ppm`, `scaled_ui_multiplier`, `scaled_ui_effective_ts`; v5: `creator`, `creator_raw`, `is_holder_reward`.
- **Tail = the same trigger, slots s+21 … s+90** (`tail_schema_version` 1, 22 keys, every vector 70 long): `lane, m, s, lead_u, lead_txi, venue, creator, k0=21, k1=90,
  complete_slot`, and `buys_all_k, sells_all_k, buys_lam_k, sells_lam_k, net_lam_k, lead_sell_lam_k, creator_sell_lam_k, n_trades_k, price_end_k, vs_end_k, vt_end_k`.
  Join key **(lane, m, s, lead_u, lead_txi)**; written once the slot clock passes s+90; not written when the window touched a gap (voided), held a broken
  trade (zero reserve / tokens for no SOL), or the process stopped (`recorder_meta.json` `tails.*`).
- **Hygiene vetoes** (no row for): a mayhem or non-SOL mint, a decoder-broken mint anywhere in the window, a create with no trade, a window overlapping a
  stream gap, a wallet in `--exclude-wallet` (`recorder_meta.json` `hygiene`).
- **For a decision-replay comparison** the bot must emit, per trigger it sees, the same five-field key plus what it decided (`act`, class, size, fill position,
  exit base) and its curve state at s+k (`vs_end_k`, `vt_end_k`), so a tool can join it to the row and check: same trigger recognised (tier 1), same
  class from `follow_list.json` (`class`, `hot`), same fill arithmetic (`positions[k].vs/vt` after our size), same exit tick, and the acting classes of
  `research/docs/study_final/results/FINAL_MATH_ENGINE.json` `classes[]` (`lane, class, act, size_sol 1.0, max_fill_position 1`). The rows exist only as derived
  records: no raw frames were kept in the recording, so replaying the archive **through the bot's ingest is impossible**; replay is possible only from the
  bot's own frame files (§6). The `pump_curve` rows with `venue` absent read as `pump_curve` (SPEC.md:202-204).

## 6. Recommendation — the bot's frame recorder and replay source [design, proposed for `bot/SPEC.md`]

**Why raw frames, not rows:** the exit criterion is "24 h replay-clean; decisions match a study-code replay of the same hours" (`bot/PHASE2_PLAN.md` §3,
`docs/archive/BUILD_PLAN.md:23-25`). Only raw frames let the same bytes run through detector → decision → landing (send disabled) twice with identical results, and
the scorer's rows (§5) cannot be turned back into frames.

**Recorder** — one thread per stream, fed by a bounded channel with `try_send` and a drop counter (the scorer's rule, `ws.rs:786-827`; never on the hot path):
- one file per stream per hour: `frames/<stream>_<YYYYmmddTHHMMSS>Z.hftf` while open, `gzip`ped on rotation and swept like the scorer's rows
  (`config.rs:514-526`; plain-while-open means a crash leaves the current hour readable); `<stream>` ∈ `ws`, `preconf`, `laser`, `rpc`.
- **header record** first in every file: magic `HFTF`, format version u16, stream kind u8, bot git hash, host, endpoint with the key stripped, plan tier, the
  subscribe request **exactly as sent** (so a replay can assert the same filter), `maxSupportedTransactionVersion`, open time (unix ns), the follow list's
  path, size and sha256 at open, and the slot clock at open.
- **record** = `u32 LE len ‖ u8 kind ‖ u64 LE recv_unix_ns ‖ u64 LE recv_mono_ns ‖ u64 LE slot_hint ‖ payload`. Kinds: 1 WS text frame (the JSON, byte-exact);
  2 pre-confirmation binary frame (byte-exact, 18-byte prefix included); 3 LaserStream `SubscribeUpdate` (prost-encoded bytes, not re-serialised);
  4 control event as JSON (`connect`, `subscribe_sent`, `ack {subscription}`, `close {reason}`, `gap {feeds}`, `drop {count}`, `ping`, `pong`, `reconnect`);
  5 RPC pair as JSON (`request`, `response`, `latency_ms`) for backfill; 6 follow-list snapshot (the whole `follow_list.json` inline — ≤500 entries — with its
  sha256, at start and on every reload); 7 clock mark every second (`slot`, `unix_ns`, `mono_ns`, stream health) so a replay can reproduce `slot age`.
  `slot_hint` = the frame's own slot where cheap to read (bytes 1–8 of a pre-confirmation frame; the `"slot":` scan for WS, like `scan_subscription`), else 0.
- sizing at recorded rates: WS ≈ 1.6 GB/h raw (§1.3); compression ratio [open] until measured; disk is not the constraint on the laptop (909 GB free) but
  retention is: `--record-keep` per stream, default 48 hours, and the shadow run's 24 h window kept aside read-only before analysis (the archive's rule).
- what is deliberately **not** recorded: the API key (stripped from every URL), signed transactions' private material (only the intent id, the unsigned template
  hash and the signature are logged in the decision log, which is a separate file — `decisions_<stamp>.jsonl` — keyed by the §5 join key).

**Replay source** — implements the same `Frame`-producing trait as the live ingest, per stream, from the `.hftf(.gz)` files in stamp order:
- `--pace fast`: as fast as possible; every clock the bot reads (slot clock, `now()`) comes from the frames — kinds 7 and the frame slots — never from
  `Instant::now()`, so a fast replay makes exactly the decisions a slot-paced one makes. This is the determinism test: fast and paced runs must produce
  byte-identical decision logs.
- `--pace slot`: sleep to reproduce `recv_mono_ns` deltas (real inter-arrival timing, including the 65–100 s silences and catch-up bursts of §1.3), the mode
  for exercising channel sizing and the silence watchdog.
- `--pace slot=350ms`: synthetic pacing from slot numbers alone, for files whose timing is not trusted.
- control records are replayed too: a recorded `gap` re-emits `Frame::Gap`, a recorded list snapshot re-loads that list, so the follow list at replay
  time t is the one the live bot had at t.
- multi-stream merge: by `recv_mono_ns` across the stream files of the same run (one run id in every header); a run's streams are replayed together or
  not at all, because dedup-by-signature (`docs/ARCHITECTURE.md:32-33`) depends on their relative order.
- the decision log format is the comparison unit for both the 24 h replay-clean test and the study join of §5: one JSON line per trigger with the join key,
  `first_seen_stream`, `first_seen_recv_ns`, tier-1 fields (wallet, mint, program), tier-2 fields (side, size, terminal, or `discard` reason), the class read
  from the list, the decision and its reason, the intent id if any, and, for exits, every tick with the curve state it read.

## 7. Open questions, in one place

1. Pre-confirmation hit rate on our ≤500 list, and whether one connection can hold two `preconfSubscribe` subscriptions (to swap lists without a gap). [open]
2. Whether `preprocessedSubscribe` (§2.6, available now, 0.1 credits) reaches the trigger's slot early enough to stand in for `preconfSubscribe` in shadow. [open]
3. LaserStream in-place filter update losslessness (moot while the whole-program subscription stands). [open]
4. WebSocket `transactionIndex` vs LaserStream `index` vs pre-confirmation `tx_index` equality on the same transaction — the row join key depends on it. [open]
5. Gatekeeper (`beta.helius-rpc.com`) latency gain on `transactionSubscribe` for the shadow feed. [open]
6. Frame compression ratio and the recorder's disk rate at live volume. [open]
7. `helius-laserstream` (tonic 0.12) vs `yellowstone-grpc-client` (tonic 0.14): one stack, chosen in `bot/SPEC.md`, compiled with `--jobs 1` per `PHASE2_PLAN.md`. [design]

## 8. Addendum 2026-10-03 — the shred tier (DECISIONS 91; design in `docs/SHRED_FEED.md`)

The vendor pages as fetched on 2026-10-03 are kept verbatim in `bot/facts/helius_docs_2026-10-03/` (public pages, no
key); the research pass's notes on the shred format and the cluster are `RESEARCH_NOTES.md` in the same folder.

| fact | tag | source |
|---|---|---|
| `preconfSubscribe` gained `signerInclude` ("signed by at least one of these accounts", cap 500) beside `accountInclude` | [doc] | `api-reference_pre-confirmations_preconfsubscribe.md` |
| `getPreConfCoverage` 14:29Z: 49.53% of network stake; of the covered stake fra 0.25, ams 0.24, sqq 0.09, tyo 0.09, iad 0.07, sgp 0.07, ewr 0.06, lon 0.05, sea 0.03, dub 0.02, hkg / lax / pit / slc 0.01 each, dal 0.00 | [measured] | `bot/facts/feed_lead_2026-10-03/preconf_coverage_20261003T142937Z.json` |
| the pre-confirmation region is where Helius took the transaction in (Helius) or the BAM endpoint that emitted it (BAM); it is a subscription filter, not in the message; with `regionInclude` set, messages without region information are dropped | [doc] | `pre-confirmations_preconf-subscribe.md` §Location filtering |
| pre-confirmations cover only leaders that forward to Helius or run BAM; "the stream is not continuous … fall back to … LaserStream or Shred Delivery" | [doc] | `pre-confirmations_overview.md` §Coverage |
| `getPreConfCoverage` = 49.55% of network stake, 2026-10-03 11:02Z | [measured] | one call on the Developer key |
| `preprocessedSubscribe`: `wss://beta.helius-rpc.com`, every paid plan, 0.1 credit a message, filters `accountInclude` / `accountExclude` / `accountRequired` (≤ 5,000; no signer filter, no `failed` flag), frame `version u8 ‖ slot u64 LE ‖ signature[64] ‖ wire transaction`, sources "primarily shreds decoded directly as they arrive at the validator, supplemented by preconfirmation signals", "typically after Preconfirmations, before `processed`" | [doc] | `preprocessed-transactions_preprocessed-subscribe.md`, `_overview.md` |
| the decoded-shred feed against the processed WebSocket, from the laptop, eleven connection pairs: every transaction the WebSocket showed was on the decoded feed (12,496 of 12,496 unfiltered; 97 of 97 listed trades in the bot); its median lead ranged from −1.4 to +9.7 ms (+9.7 / +9.6 unfiltered; −1.1 … +9.1 with the list filter; −1.4 … +3.2 inside the bot) — **no single lead can be claimed** | [measured] | `bot/facts/feed_lead_2026-10-03/RESULTS.md` (`bot/logs` is not in git) |
| two connections to the decoded feed, opened seconds apart on one machine, differed by a steady 4.5 ms on the same 461 signatures; two WebSocket connections by up to 9 ms on a tenth of the transactions | [measured] | same, §2 |
| a shred carries no outcome: 16,949 and 19,299 signatures on the unfiltered decoded feed against 6,417 and 6,079 on the WebSocket (`failed: false`); with the list filter 94–99% of the decoded feed was one listed bot's failing transactions (65–165 messages a second); one listed wallet sent 3,209 never-landed 4-SOL buys in 110 s | [measured] | same, §4 |
| Raw Shred Delivery: UDP to an `IP:PORT` set in the dashboard, one seat per IP, $1,000 a month ($800 on Professional), no credits, regions ams / fra / ewr / lon / pit / sgp / tyo; a new token is issued when a seat's IP changes | [doc] | `shred-delivery_raw-shreds.md`, `shred-delivery.md`, `shred-delivery_llms.txt` (the regions; "We auto-detect the closest region to your server") |
| not in the public pages: whether repair (coding) shreds are sent, any wrapper around the datagram, duplicates, source IPs, how the token is used | [pending] | first `shred-probe` run on the box; a question to Helius |
| shred format (Agave 4.3 `f1d3533c`, master `ffa314a0`): data shred 1,203 bytes, coding 1,228; variant byte `0x90` / `0xB0` data, `0x60` / `0x70` coding; fixed 32 + 32 erasure sets; Merkle proof 6 × 20 bytes; one leader signature per set, over the 32-byte root | [doc] | the source trees; reproduced byte for byte by `streams/shred/encode.rs` against Agave's two golden shreds |
| mainnet on 2026-10-03: shred version 50093; slot ≈ 267 ms; Agave 4.3 ≈ 84% of stake, the Firedancer family ≈ 15.5%; v1 transactions 6.7% of 8,314 sampled | [measured by the research pass on the public RPC, not re-run here] | `RESEARCH_NOTES.md` |
| an Agave leader batches entries for up to 50 ms before shredding (`ENTRY_COALESCE_DURATION`) — a shred cannot be earlier than that batching, a pre-confirmation is | [doc] | Agave source |
| Jito's ShredStream was shut down on 2026-09-05 and its proxy cannot decode v1 transactions | [reported by the research pass, not re-checked] | `RESEARCH_NOTES.md` |

Open question 2 of §7 stays open: from the laptop the decoded feed is somewhere between 1 ms behind and 10 ms ahead
of the processed WebSocket, by connection; against LaserStream at the box it is the first measurement of
`deploy/VPS_RUNBOOK.md` §13. It cannot "stand in for `preconfSubscribe`" as that question put it: it has no outcome,
and the bot decides only on a copy that has one (DECISIONS 91(m)).
