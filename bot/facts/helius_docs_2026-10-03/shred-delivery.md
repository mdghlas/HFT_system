> ## Documentation Index
> Fetch the complete documentation index at: https://www.helius.dev/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# Shred Delivery

> Helius's pre-execution data product. Raw Solana shreds delivered via UDP.

<Card title="Get shreds" icon="rocket" href="https://dashboard.helius.dev/shred-delivery-seats" color="#E84125">
  Start receiving raw shreds — subscribe in your Helius Dashboard.
</Card>

## What is Helius Shred Delivery?

[Shred Delivery](https://www.helius.dev/shreds) is Helius's **pre-execution data product**, designed to give you ultra low-latency access to Solana's transaction data: unprocessed shred packets delivered over UDP as they're produced, with the deshredding implemented on your side.

If you want decoded transactions instead of raw packets, use [Preprocessed Transactions](/docs/preprocessed-transactions/overview) — a separate product built on the same shred pipeline that skips the deshredding step.

Raw shreds offer a competitive edge for propAMMs, snipers, copy traders, liquidation bots, and arbitrage — as well as RPC node operators who want to remove network sync latency.

Note: Shreds carry transactions, not account state.

Both raw shreds and preprocessed transactions deliver *transactions* before they execute. Account and program updates (token balances, bonding-curve state, etc.) don't exist yet at the shred stage — the runtime produces them during execution. If you need real-time account state changes, use **[LaserStream gRPC](/docs/laserstream) at `processed` commitment** instead.

<Tip>
  For an even earlier transaction signal, stream transactions via `preconfSubscribe` WebSocket before they become shreds. See [Preconfirmations](/docs/pre-confirmations/overview) for details.
</Tip>

<CardGroup cols={2}>
  <Card title="Raw Shreds (UDP)" icon="bolt" href="/docs/shred-delivery/raw-shreds">
    Requires deshredding logic on your side. \$1,000/month/IP. Pro plan customers pay \$800/month/IP.
  </Card>

  <Card title="Preprocessed Transactions" icon="binary" href="/docs/preprocessed-transactions/preprocessed-subscribe">
    Decoded shreds delivered as pre-execution transactions over WebSocket — no deshredding required. All paid plans, 0.1 credits per message.
  </Card>
</CardGroup>

<CardGroup cols={2}>
  <Card title="Validator Advantage" icon="star">
    Helius is the top validator by stake and receives shreds faster than validators with less stake and non-staked RPC nodes.
  </Card>

  <Card title="Self-serve" icon="shield" href="/docs/shred-delivery/raw-shreds">
    Add and remove seats from the Shreds tab in your dashboard. Each seat binds to one IP. We auto-detect the closest region to your server.
  </Card>
</CardGroup>

## What are shreds?

In Solana, transactions are broken down into smaller data packets called **"shreds"** to facilitate efficient and rapid propagation across the network.

Each shred is a fragment of transaction data, optimized to fit within standard network packets, ensuring swift distribution and reconstruction into complete blocks by validators.

This architecture is pivotal for maintaining Solana's high throughput and low latency, and Shred Delivery taps directly into this raw data stream before any processing occurs.

<Card title="Deep Dive: Understanding Solana Shreds" icon="book-open" href="https://www.helius.dev/blog/solana-shreds">
  Read our comprehensive blog post explaining how Solana's shred mechanism works and why it matters for trading
</Card>

## Raw Shreds vs. Preprocessed Transactions

[Preprocessed Transactions](/docs/preprocessed-transactions/overview) is a separate product built on the same shred pipeline. Both ship pre-execution data — the difference is how much processing Helius does before handing it to you.

<CardGroup cols={2}>
  <Card title="Raw shreds (UDP)" icon="bolt" color="#E84125" href="/docs/shred-delivery/raw-shreds">
    * Unprocessed shred packets delivered as they're produced
    * Requires deshredding logic
    * Available on all plans. Pay per seat; manage via dashboard.
    * propAMMs, snipers, copy traders, liquidation bots, arbitrage, RPC node operators who want to remove network sync latency
  </Card>

  <Card title="Preprocessed Transactions" icon="binary" color="#E84125" href="/docs/preprocessed-transactions/preprocessed-subscribe">
    * Decoded pre-execution transactions, ahead of `processed`
    * No execution metadata (no balance changes, logs, or errors)
    * `preprocessedSubscribe` WebSocket; no custom deshredding
    * All paid plans, 0.1 credits per message
  </Card>
</CardGroup>

### When to choose which

Pick **[raw shreds](/docs/shred-delivery/raw-shreds)** when every microsecond matters and you have the infrastructure to deshred at line rate.

Pick **[Preprocessed Transactions](/docs/preprocessed-transactions/preprocessed-subscribe)** when you want the head-start over `processed` without having to write deshredding logic — and you don't need execution metadata.

## Shred Delivery vs. LaserStream gRPC

LaserStream gRPC and Shred Delivery sit at different points in the transaction lifecycle:

| Feature | Raw shreds (UDP) | Preprocessed Transactions (WSS) | LaserStream gRPC |
| - | - | - | - |
| **When in the lifecycle** | Pre-execution — raw shred packets | Pre-execution — decoded shreds, ahead of `processed` | Post-execution — processed, confirmed, and finalized commitment levels |
| **Data Type** | Raw shred packets | Decoded transactions, no execution metadata | Full transactions with execution metadata |
| **Latency** | Faster than Preprocessed | Ahead of `processed` | Ultra-low latency processed data |
| **Processing on your side** | Deshredding logic | None | None — turnkey |
| **Replay** | ❌ | ❌ | ✅ 48 hours |
| **Best For** | propAMMs, snipers, copy traders, liquidation bots, arbitrage, RPC nodes | Decoded data without custom deshredding | Production apps, analytics, backend services |
| **Setup** | Pay-per-seat; provision via dashboard | `preprocessedSubscribe` WebSocket (all paid plans, 0.1 credits/message) | Developer-friendly SDKs |

Many teams use **both**: Shred Delivery for the pre-execution signal that drives a trading decision, and LaserStream gRPC for the post-execution confirmation that updates dashboards and persists state.

<CardGroup cols={2}>
  <Card title="Learn About LaserStream gRPC" icon="rocket" href="/docs/laserstream">
    Production-grade gRPC streaming with replay, multi-region failover, and developer-friendly SDKs.
  </Card>

  <Card title="Start Using LaserStream" icon="arrow-right" href="https://dashboard.helius.dev/laserstream">
    Get started with LaserStream from your Helius Dashboard.
  </Card>
</CardGroup>

## The Helius Validator Advantage

Helius is the top validator by stake weight and receives shreds faster than validators with less stake and non-staked RPC nodes.

In Turbine, validators with higher stake weights receive priority in the data propagation tree, meaning block leaders send shreds to high-stake validators like Helius first.

This stake-weighted propagation ensures we receive shreds at the earliest possible moment in the network's data flow. While other providers must wait for secondary propagation or rely on unstaked infrastructure, our validator position grants direct, prioritized access to the raw transaction data as it flows through the network.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.