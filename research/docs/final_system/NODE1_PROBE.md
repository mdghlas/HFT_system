# node1.me: what it sells, and what the probe measured

> **CORRECTED 2026-09-14.** The first version inferred that node1's Frankfurt endpoint being on
> TeraSwitch corroborated genuine validator colocation. **That inference is withdrawn** — Helius is on
> the same network in the same city, so the fact distinguishes nothing. Product facts below are from
> node1's own published assets.

## 1. What node1.me actually sells (established)

Operated by "HK Douhum Network Technology Co., Limited" (footer of its site bundle; domain registered
2025-05-20, registrant country HK). It sells **both** directions from one dashboard: the outbound
landing/relay service, and two inbound **receive** products.

- **Tx Stream.** Their wording: *"Each downstream UDP packet starts with an 8-byte little-endian slot,
  followed by one `bincode(VersionedTransaction)`."* **A slot number only exists once a leader has
  packed the transaction into a block**, so this cannot be a mempool feed. Its exact upstream is
  **not established** — node1 never states it.
- **Shredstream.** Setup step 03: *"Receive shreds directly from our optimized Turbine nodes."*
  Turbine is block propagation, so this one is **established as post-execution**.
- **Negative sweep:** across all ten downloaded node1 assets, zero hits for `pre-execution`, `mempool`,
  `in flight`, `before the leader`, `pending transaction`, `gossip`, `内存池` or `执行前`. The Chinese
  copy does sell the front-running use case (*抢跑*), but the delivered payload is unchanged — that is
  positioning, not a delivery-timing claim.

**Delivery:** UDP to a customer-nominated public IPv4 and port (private, loopback, reserved and
broadcast ranges rejected), **up to 200 account filters**, four regions — Amsterdam, **Frankfurt (the
form default)**, New York, London. No SDK required. No stake requirement; email and password signup.

**Price:** Shredstream 500 USDC/mo London/New York, 800 Frankfurt/Amsterdam. Tx Stream is unadvertised
but derivable from the site's pricing functions: **Frankfurt/Amsterdam 1500/mo, 600/week, 150/day**;
London/New York 1000/mo. **There is a free 1-hour trial.**

**Note the filter cap:** 200 accounts, against a follow list of 500. Tighter than the
pre-confirmation stream's 500 (see `STREAM_LIMITS.md`).

## 2. Is the target even a node1 customer? Not established

The four tip accounts the target paid (`node1VwH169…`, `node1CVxt…`, `node1EoLo…`, `node1L7Xa…`)
appear on **neither** node1.me's published six **nor** the six hardcoded by the independent
`sol-trade-sdk`. The identification rests entirely on a five-character vanity prefix, which anyone can
grind. Resolve these accounts on chain before any design decision leans on the link.

## 3. The probe, measured from this laptop

| Host | IP | Location (geolocation DB) | Network |
|---|---|---|---|
| `fra.node1.me` | 64.130.41.143 | Frankfurt | AS20326 TeraSwitch |
| `ams.node1.me` | 198.13.134.45 | Amsterdam | — |
| `ny.node1.me` | 64.130.36.170 | New York | — |
| `lon.node1.me` | 64.130.46.84 | London | — |

ICMP round trip: `fra.node1.me` 65.9/66.6/67.7 ms, `ams.node1.me` 65.9/67.9/71.7,
`beta.helius-rpc.com` 62.8/67.5/80.9, `mainnet.helius-rpc.com` 5.5/10.5/23.9.

## 4. What the probe does **not** show

- **TeraSwitch proves nothing about node1 specifically.** `fra-sender.helius-rpc.com` (64.130.50.91)
  and `beta.helius-rpc.com` (198.13.128.10) are **also** AS20326 TeraSwitch. The earlier inference that
  this corroborated node1's colocation is withdrawn.
- **"Frankfurt" here is a database label, not a measurement.** `fra` and `ams` differ by 1.3 ms, below
  the jitter floor, so these probes resolve continent and ownership and nothing finer.
- **ICMP is not latency.** `mainnet.helius-rpc.com` pings in 10.5 ms, yet our own measured
  `getMultipleAccounts` round trip from this box is a median of **229 ms** — 22 times higher — because
  the DNS answer is an anycast edge. The same trap applies to any node1-versus-Helius ping comparison.
- **Nothing here ranks the two feeds.** That needs both terminating on one Frankfurt box.

## 5. If we test it

Take the **free 1-hour Frankfurt trial** rather than committing 1500 USDC/mo. Terminate node1 and a
Helius pre-confirmation subscription on the same box, timestamp with `CLOCK_MONOTONIC_RAW`, compare
**only the signature intersection** as per-transaction deltas, and report the non-intersection
separately — that coverage number is the one that actually matters, since pre-confirmations are
explicitly *not continuous*. Establishing which tier Tx Stream is really on is the first thing the
trial should settle.

**Boundary respected:** only DNS, ICMP and HTTPS to public endpoints. No port scanning.
