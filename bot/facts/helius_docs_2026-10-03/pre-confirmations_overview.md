> ## Documentation Index
> Fetch the complete documentation index at: https://www.helius.dev/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# Preconfirmations: The Earliest Transaction Signal on Solana

> Stream Solana transactions before they are shredded — Helius preconfirmations with execution status, plus Jito BAM, in one WebSocket subscription.

<Tip>
  **Use [Sender Max](/docs/sending-transactions/sender-max) (min tip: 0.001 SOL) to
  act on Preconfirmations.** A preconfirmation only pays off if you land your
  transaction
  first — Sender Max is the fastest way to do that. Build on Sender Max from the
  start to get the full benefit of Preconfirmations.
</Tip>

## Overview

Preconfirmations stream transactions at the earliest point they can be observed — **before** they are collected into entries and converted into shreds. This is the lowest-latency transaction signal Helius offers — earlier than [Shred Delivery](/docs/shred-delivery/raw-shreds) and earlier than processed commitment streams.

You subscribe over a WebSocket with the `preconfSubscribe` method and receive each transaction as it happens. The stream combines two sources, both included by default, and the two emit at different points in the pipeline:

* **Helius preconfirmations** from validators that forward to Helius. Emitted the instant the leader **executes** the transaction, together with its execution status — the first moment the outcome exists anywhere.
* **[BAM preconfirmations](#bam-preconfirmations)** from validators running Jito's Block Assembly Marketplace (BAM) client. Emitted when the validator **commits to executing** the transaction, before it runs — so they carry no execution status.

<Note>
  Preconfirmations are served from the Helius [Gatekeeper](/docs/gatekeeper/overview)
  endpoint, `wss://beta.helius-rpc.com`. The `beta` hostname refers to the
  Gatekeeper rollout, not the maturity of Preconfirmations — it will become the
  standard endpoint as traffic migrates to Gatekeeper.
</Note>

<CardGroup cols={2}>
  <Card title="Lowest Latency" icon="bolt">
    Transactions are delivered ahead of shreds and processed commitment
    streams
  </Card>

  <Card title="WebSocket Streaming" icon="tower-broadcast">
    Subscribe once with `preconfSubscribe` and receive Helius and BAM
    preconfirmations in a single stream
  </Card>

  <Card title="Credit-Based Pricing" icon="coins">
    Professional plan or higher; 10 credits per message (each streamed
    transaction)
  </Card>

  <Card title="Built for Traders" icon="chart-line">
    React to onchain activity before it lands, for propAMMs, snipers, copy
    traders, and liquidation bots
  </Card>
</CardGroup>

## Where Preconfirmations sit in the pipeline

A transaction passes through several stages inside a validator before it lands onchain. Latency increases left to right — the further right you observe, the later you learn about the transaction.

<Frame caption="Preconfirmations deliver transactions ahead of shreds and processed commitment streams.">
  <img src="https://mintcdn.com/helius/8YmEB-0rF0Db0-AR/images/pre-confirmations-latency.png?fit=max&auto=format&n=8YmEB-0rF0Db0-AR&q=85&s=40a2de7b866c2e5f65f1009914b64bc1" alt="Transaction latency flow inside a validator: User Tx to TPU to Scheduler to Preconf (scheduled transaction) to Shreds, with latency increasing left to right." width="1024" height="244" data-path="images/pre-confirmations-latency.png" />
</Frame>

Helius preconfirmations are emitted from the **execution** stage — the instant the leader executes the transaction and its status is known, but before the result is recorded into an entry and turned into shreds. This is the first point in the lifecycle at which a transaction's outcome both exists and can be reported.

BAM preconfirmations are emitted one stage earlier, when the validator commits to executing the transaction but before it has run. Both arrive before the transaction is shredded, which makes them strictly lower latency than shred-based delivery for the same transaction.

## BAM preconfirmations

[BAM (Block Assembly Marketplace)](https://bam.dev/docs/bam/bam-overview/) is Jito's block-building system for Solana. Validators running BAM-compatible clients emit a preconfirmation the instant they commit to executing a transaction. Helius ingests these from Jito's regional BAM endpoints and delivers them through the same `preconfSubscribe` subscription and binary payload as Helius preconfirmations. At launch, BAM added coverage from validators representing over 34% of network stake.

BAM preconfirmations follow the same payload layout but differ in a few fields:

* `tx_index` is always `0`. BAM orders transactions by sequence ID and bundle position rather than a slot index; neither maps onto the Helius field, and neither is carried on the stream. See [Telling the two sources apart](/docs/pre-confirmations/preconf-subscribe#telling-the-two-sources-apart).
* `regionInclude` matches the regional BAM endpoint that emitted the preconfirmation, not the Helius region that ingested it.
* A small share of transactions reach Helius through both sources, so the same signature can arrive twice. See [Duplicate notifications](/docs/pre-confirmations/preconf-subscribe#duplicate-notifications).

To receive Helius preconfirmations only, pass `includeBam: false` in the [subscription filter](/docs/pre-confirmations/preconf-subscribe#filtering).

## When to use Preconfirmations

<CardGroup cols={2}>
  <Card title="Good fit" icon="circle-check">
    propAMMs, snipers, copy traders, and liquidation bots — any strategy that
    needs to react to a transaction as early as physically possible.
  </Card>

  <Card title="Consider alternatives" icon="circle-info">
    For full historical or confirmed data, use [LaserStream](/docs/laserstream) or
    [Enhanced WebSockets](/docs/rpc/websocket/transaction-subscribe). For raw network
    data, see [Shred Delivery](/docs/shred-delivery/raw-shreds).
  </Card>
</CardGroup>

<Warning>
  A preconfirmation is an early signal, not a guarantee. The transaction has not
  yet landed onchain and could still be dropped — and a Helius preconfirmation's
  execution status reflects the leader's local result, which is not final until
  the block is confirmed. Confirm landing through standard commitment checks
  before treating it as final.
</Warning>

## Pricing

Preconfirmations require a **Professional plan or higher** and cost **10 credits per message** — one message per streamed transaction — billed from your plan. See [Credits](/docs/billing/credits) for details.

<Note>
  Preconfirmations is a new product and pricing is subject to change.
</Note>

## Coverage

Preconfirmations are only available for transactions scheduled by validators that forward their stream to Helius or run a BAM-compatible client. Coverage scales with the share of network stake covered by those two sources, so the stream is **not continuous**. Setting `includeBam: false` limits coverage to validators forwarding directly to Helius.

Use [`getPreConfCoverage`](/docs/api-reference/pre-confirmations/getpreconfcoverage) to get Preconfirmations coverage as a percentage of network stake, with a breakdown by region.

<Warning>
  Expect gaps. During slots whose leader is covered by neither source, you'll
  receive no preconfirmation messages for that slot. Design your integration to
  tolerate these gaps — don't assume an unbroken stream, and fall back to other
  signals such as [LaserStream](/docs/laserstream) or [Shred
  Delivery](/docs/shred-delivery/raw-shreds) when you need continuous coverage.
</Warning>

Coverage grows as more validators forward to Helius. If you operate a validator, you can [help close these gaps and earn revenue](/docs/pre-confirmations/for-validators).

## For validators

Operate a validator? You can earn revenue by forwarding your preconfirmation stream to Helius — and improve coverage for everyone consuming Preconfirmations.

<Card title="Validators: earn by sending Preconfirmations" icon="server" href="/docs/pre-confirmations/for-validators">
  Learn how to start forwarding preconfirmations and earn revenue.
</Card>

## Next steps

<CardGroup cols={2}>
  <Card title="preconfSubscribe reference" icon="code" href="/docs/pre-confirmations/preconf-subscribe">
    Subscribe, message format, and a complete WebSocket example.
  </Card>

  <Card title="Helius Sender" icon="rocket" href="/docs/sending-transactions/sender">
    Pair Preconfirmations with Sender to act on what you see with the fastest
    landing.
  </Card>
</CardGroup>


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.