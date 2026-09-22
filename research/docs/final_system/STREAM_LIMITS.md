# Stream address-filter limits (verified 2026-09-14 against live Helius docs)

Resolves part of the Phase-0 listening gate. Every figure below carries its source; anything the
docs do not state is listed at the bottom as still needing a live test.

## Address caps per stream

| Stream | Endpoint | Cap per account list | Source |
|---|---|---|---|
| `preconfSubscribe` (pre-confirmation) | `wss://beta.helius-rpc.com` | **500 entries** per `accountInclude` / `accountExclude` / `accountRequired` | helius.dev/docs/pre-confirmations/preconf-subscribe: "Each account list is capped at 500 entries." |
| Enhanced WebSocket `transactionSubscribe` | `wss://mainnet.helius-rpc.com` | **50,000 addresses** across the three lists | helius.dev/docs/enhanced-websockets/transaction-subscribe |
| LaserStream gRPC (Yellowstone-compatible) | LaserStream gRPC | **10,000,000 account includes per stream**; above ~10k use a cuckoo filter (~3-4 bytes/account) | helius.dev/docs/faqs/laserstream |

**The binding fact for us:** `out/follow_list.json` is capped at `--follow-top` 500 and currently holds
exactly 500 entries (312 wallets + 188 creators). That is the pre-confirmation cap exactly, so the
design's "Sub A = every address in the follow list" has **no headroom at all** and cannot grow.

## Connection limits (Helius Professional)

- gRPC (LaserStream): **100** concurrent connections (Business: 10). Mainnet needs Business or higher.
- WebSocket: **1,000** concurrent connections. Enhanced WS allows ~100 subscriptions per connection.
- `preconfSubscribe` requires **Professional or higher** and bills **10 credits per streamed message**
  (helius.dev/docs/pre-confirmations/overview).

## Cost shape

Pre-confirmation is billed per matched message, not per address in the filter. Filtering happens on
the server, so a longer follow list costs more only because it matches more transactions. The bot
therefore needs its own credit meter and budget stop, exactly as the scorer already has.

## Coverage caveat (unchanged, still the main gate)

Helius states pre-confirmation is **not continuous**: "coverage scales with the share of network
stake currently sending to Helius", and during slots whose leader does not forward to Helius there
are **no** pre-confirmation messages for that slot. Coverage must be measured against our own follow
list before anything depends on it.

## Recommended shape

- **Backbone: LaserStream gRPC.** Put the whole follow list in one `account_include` (10M cap), and
  update the filter in place on the live bidirectional stream when the list changes. Yellowstone
  semantics overwrite the whole subscription, so the client must hold the full list locally.
- **Overlay: pre-confirmation for the entries that matter.** Shard at <= 500, using ~400 per shard for
  churn headroom, or run it only for the highest-tier wallets. Treat it as the latency overlay, not
  as the system of record.

## Still not established (live tests before relying on any of it)

1. Whether one pre-confirmation connection can hold several subscriptions (needed to shard past 500
   without one connection per shard).
2. Connection and subscription limits on the pre-confirmation endpoint specifically.
3. Whether pre-confirmation supports in-place filter updates, or needs unsubscribe/re-subscribe, and
   the message-loss window if so.
4. Whether Helius LaserStream honours Yellowstone's in-place filter update (documented by Triton, not
   by Helius).
5. Latency versus filter size on any tier: no published figure.
6. Pre-confirmation hit rate on our own follow-list wallets.
