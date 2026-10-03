> ## Documentation Index
> Fetch the complete documentation index at: https://www.helius.dev/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# preconfSubscribe

> Use preconfSubscribe to stream Solana transactions before shredding — Helius preconfirmations carry execution status, BAM preconfirmations arrive pre-execution.

Start a subscription to [Preconfirmations](/docs/pre-confirmations/overview) — transactions delivered before they are collected into entries and converted into shreds. This is the lowest-latency transaction signal Helius offers. One subscription streams both Helius preconfirmations, emitted the instant the leader executes the transaction and carrying its execution status, and [BAM preconfirmations](/docs/pre-confirmations/overview#bam-preconfirmations), emitted when the validator commits to executing it; set `includeBam: false` to receive Helius preconfirmations only.

## Endpoints

`preconfSubscribe` is served from the Helius [Gatekeeper](/docs/gatekeeper/overview) endpoint:

* `wss://beta.helius-rpc.com/?api-key=<API_KEY>`

The `beta` hostname refers to the Gatekeeper rollout, not the maturity of Preconfirmations — it will become the standard endpoint as traffic migrates to Gatekeeper.

<Note>
  The stream is not continuous. Coverage scales with the share of network stake
  forwarding to Helius or running BAM, so expect slots with no messages — handle
  these gaps gracefully. See [Coverage](/docs/pre-confirmations/overview#coverage).
</Note>

## Authorizations

<ParamField query="api-key" type="string" required>
  Your Helius API key, passed as the `api-key` query parameter. Requires a Professional plan or higher.
</ParamField>

## Body

<ParamField body="params" type="array">
  Optional. Omit `params` to receive every transaction from both Helius and BAM. To narrow the stream, pass a filter object as the first element — filtering happens server-side, so you only pay for and receive the transactions you care about.

  <Expandable title="Filter" defaultOpen>
    Every field is optional — a missing field means "no constraint" for that predicate, so an empty filter matches every transaction from both sources. Set fields combine with **AND**, evaluated in the order `includeBam` → `failed` → `regionInclude` → `accountExclude` → `accountRequired` → `accountInclude` → `signerInclude`.

    <ParamField body="includeBam" type="boolean" default="true">
      `false` drops BAM preconfirmations so you receive Helius preconfirmations only. `true`, like omitting the field, keeps both sources.
    </ParamField>

    <ParamField body="failed" type="boolean">
      `true` returns only failed (reverted) transactions; `false` returns only successful transactions. Either value excludes Helius transactions with unknown status. Omit the field to receive all statuses. Preconfirmations with unknown status are still delivered if they match the source, region, account, and signer filters.
    </ParamField>

    <ParamField body="regionInclude" type="string[]">
      If non-empty, the transaction must originate from **one of** these [regions](#region-codes). Transactions without region information are dropped when this is set.
    </ParamField>

    <ParamField body="accountInclude" type="string[]">
      If non-empty, the transaction must reference **at least one** of these accounts (base58 pubkeys). Capped at 500 entries.
    </ParamField>

    <ParamField body="accountExclude" type="string[]">
      The transaction is dropped if it references **any** of these accounts. Takes precedence over `accountInclude`. Capped at 500 entries.
    </ParamField>

    <ParamField body="accountRequired" type="string[]">
      The transaction must reference **all** of these accounts. Capped at 500 entries.
    </ParamField>

    <ParamField body="signerInclude" type="string[]">
      If non-empty, the transaction must be signed by **at least one** of these accounts. Capped at 500 entries.
    </ParamField>
  </Expandable>
</ParamField>

An invalid account value or unrecognized region code returns JSON-RPC error `-32602` (invalid params).

Account filters match more than the transaction's static account keys — Helius resolves v0 [address lookup tables](/docs/glossary#address-lookup-table-alt) server-side, so `accountInclude`, `accountExclude`, and `accountRequired` also match accounts a transaction loads through an ALT.

### Region codes

| Code | Location | Code | Location |
| - | - | - | - |
| `slc` | Salt Lake City | `tyo` | Tokyo |
| `fra` | Frankfurt | `ams` | Amsterdam |
| `lon` | London | `dal` | Dallas |
| `pit` | Pittsburgh | `dub` | Dublin |
| `sgp` | Singapore | `mia` | Miami |
| `ewr` | Newark | `lax` | Los Angeles |
| `iad` | Ashburn | `sea` | Seattle |
| `hkg` | Hong Kong | `sqq` | Šiauliai, Lithuania |

For Helius preconfirmations the region is where Helius ingested the transaction. For BAM preconfirmations it is the regional BAM endpoint that emitted the preconfirmation, not where Helius ingested it. BAM's Singapore and Dallas endpoints map to `sgp` and `dal`.

## Response

<ResponseField name="result" type="integer">
  Subscription id (needed to unsubscribe)
</ResponseField>

<RequestExample>
  ```json Request theme={"system"}
  {
    "jsonrpc": "2.0",
    "id": 1,
    "method": "preconfSubscribe",
    "params": [
      {
        "failed": false,
        "regionInclude": ["ewr", "fra"],
        "accountInclude": ["9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM"]
      }
    ]
  }
  ```

  ```json Helius only theme={"system"}
  {
    "jsonrpc": "2.0",
    "id": 1,
    "method": "preconfSubscribe",
    "params": [{ "includeBam": false }]
  }
  ```

  ```javascript JavaScript theme={"system"}
  const WebSocket = require('ws');

  const ws = new WebSocket('wss://beta.helius-rpc.com/?api-key=<API_KEY>');

  ws.on('open', () => {
    ws.send(JSON.stringify({
      jsonrpc: '2.0',
      id: 1,
      method: 'preconfSubscribe' // Helius and BAM preconfirmations by default
      // Optional filter:
      // params: [{ failed: false, accountInclude: ['9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM'] }]
      // Helius preconfirmations only:
      // params: [{ includeBam: false }]
    }));

    setInterval(() => ws.ping(), 30_000);
  });

  ws.on('message', (data, isBinary) => {
    // The subscribe acknowledgement arrives as a JSON text frame
    if (!isBinary) {
      const msg = JSON.parse(data.toString());
      if (msg.id === 1) console.log('Subscribed, ID:', msg.result);
      return;
    }

    // Notifications arrive as binary frames:
    // version (u8) | slot (u64 LE) | tx_index (u64 LE) | status (u8) | transaction bytes
    const buf = Buffer.from(data);
    const version = buf.readUInt8(0);
    if (version !== 1) return; // unknown schema version; update your decoder
    const slot = buf.readBigUInt64LE(1);
    const txIndex = buf.readBigUInt64LE(9); // always 0 for BAM preconfirmations
    const status = buf.readUInt8(17); // 0 = failed, 1 = success, 2 = unknown
    const txBytes = buf.subarray(18); // transaction in Solana wire format (legacy, v0, or v1)

    console.log('Preconfirmation:', { slot, txIndex, status, bytes: txBytes.length });
  });
  ```
</RequestExample>

<ResponseExample>
  ```json Response theme={"system"}
  { "jsonrpc": "2.0", "id": 1, "result": 24040 }
  ```

  ```text Notification (binary frame) theme={"system"}
  version   u8              payload schema version, currently 1
  slot      u64 (LE)        slot the transaction is scheduled in
  tx_index  u64 (LE)        index of the transaction within the slot (always 0 for BAM)
  status    u8              0 = failed, 1 = success, 2 = unknown
  tx        bytes           transaction in Solana wire format (legacy, v0, or v1)
  ```
</ResponseExample>

## Notifications

After the JSON acknowledgement, notifications are delivered as **binary** WebSocket frames (not JSON). Helius and BAM preconfirmations share the same layout. Each frame is a packed byte layout carrying a single transaction:

| Bytes | Field | Type | Description |
| - | - | - | - |
| 0 | `version` | `u8` | Payload schema version. Currently `1`. |
| 1–8 | `slot` | `u64` (little-endian) | The slot the transaction is scheduled in. |
| 9–16 | `tx_index` | `u64` (little-endian) | Index of the transaction within the slot. Always `0` for BAM preconfirmations, which carry a sequence ID and bundle position instead of a slot index. |
| 17 | `status` | `u8` | Transaction status: `0` = failed, `1` = success, `2` = unknown. |
| 18+ | `transaction` | `bytes` | The transaction in Solana wire format. See [Decoding the transaction](#decoding-the-transaction). |

The payload has no source field. Don't infer a BAM origin from `tx_index = 0`, since Helius preconfirmations can carry the same values.

<Warning>
  **Always read and check the `version` byte first.** It is currently `1`. If
  Helius needs to update the payload format, the version will increment — branch
  on it so your decoder keeps working across schema changes.
</Warning>

A preconfirmation is an early signal, not a guarantee. The transaction has not yet landed onchain and could still fail or be dropped. Confirm landing through standard commitment checks before treating it as final.

### Decoding the transaction

The transaction bytes are forwarded exactly as the validator serialized them, in the standard wire encoding for the transaction's version. Legacy and v0 transactions use the signatures-first layout that `bincode` produces. Transaction v1 ([SIMD-0385](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0385-transaction-v1.md)) uses a message-first layout with signatures at the end, so `bincode` fails on v1 payloads.

Use a decoder that handles every version. In Rust, [`agave-transaction-view`](https://docs.rs/agave-transaction-view) parses legacy, v0, and v1 transactions in place and is the recommended option; [`wincode`](https://docs.rs/wincode) with a current Solana SDK `VersionedTransaction` also works. In JavaScript, make sure your library version supports transaction v1. See the [guide](/docs/pre-confirmations/preconf-subscribe#decoding-the-transaction) for a Rust example.

## Duplicate notifications

Helius and BAM preconfirmations are deduplicated per source, not across sources. A small share of transactions reach Helius through both, so you can receive the same signature twice, and the two copies may report different slots. Deduplicate by signature on the client and make transaction-triggered actions idempotent. See the [guide](/docs/pre-confirmations/preconf-subscribe#duplicate-notifications).

## Pricing

Preconfirmations require a **Professional plan or higher** and cost **10 credits per message** — one message per streamed transaction. See [Credits](/docs/billing/credits) for details.

Billing is per message, not per unique signature. A transaction delivered by both Helius and BAM counts twice. Set `includeBam: false` if you only want Helius preconfirmations.

## Related

<CardGroup cols={2}>
  <Card title="Preconfirmations Overview" icon="bolt" href="/docs/pre-confirmations/overview">
    What Preconfirmations are and where they sit in the validator pipeline.
  </Card>

  <Card title="preconfUnsubscribe" icon="circle-stop" href="/docs/api-reference/pre-confirmations/preconfunsubscribe">
    Stop a subscription by its id.
  </Card>
</CardGroup>


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.