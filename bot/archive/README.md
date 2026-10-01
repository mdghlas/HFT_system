# Archived bot files

Moved here on 2026-09-27; content unchanged.

| file | what it was |
|---|---|
| `config.json.bak`, `config.json.bak_20260920` | backups of `bot/config.json` from before the live trial |
| `config.node1_ab.json` | the shadow config of the 2026-09-23 node1 Tx Stream hour — it no longer loads: `streams.node1_txstream` is refused by name since 2026-09-30, when the source (`streams/udp.rs`) was removed |
| `node1_txstream_accounts.csv`, `node1_txstream_accounts.txt` | the 200 accounts given to node1's Tx Stream for that hour |

Streams are Helius-only since `docs/DECISIONS.md` 73a, so the node1 Tx Stream files are history. node1 as a
transaction relay is still part of the design.
