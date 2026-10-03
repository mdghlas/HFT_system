# Real shreds, for the deshredder's tests (`tests/shred_fixtures.rs`)

Written 2026-10-03. Every file is in the bot's capture format (`streams/shred/probe.rs`: `HFTSHRED1\n`, then
`kind u8 ‖ mono_ns u64 LE ‖ len u32 LE ‖ payload`; kind 1 = a datagram as received, kind 2 = a leader window).

| file | what | source |
|---|---|---|
| `mainnet_440711995_head.cap` | **mainnet**, 2026-08-21: the first three erasure sets of slot 440,711,995 — 193 datagrams (97 data, 96 coding) in their arrival order with their receive times, and the slot's leader | `github.com/rpcpool/deshred-example` `fixtures/mainnet.shreds` @ `d9d2a629`; the leader is the block's `Fee` reward from `getBlock` |
| `alpenglow_1752420.cap` | an Agave **Alpenglow test cluster** slot, whole: 128 data shreds, a block-header marker, 64 entries, a block-footer marker, one more entry; all 64 transactions are **version 1** | `github.com/Overclock-Validator/mithril` `pkg/turbine/testdata/agave_alpenglow_slot1752420.shreds.gz` @ `c0713888` (each datagram is 1,207 bytes: the shred and a 4-byte repair nonce) |
| `firedancer_demo_head.cap` | shreds made by **Firedancer's** shredder: the first two erasure sets (64 data, 64 coding) of an eight-set batch; every data shred is full, the batch is zero-padded | `github.com/firedancer-io/firedancer` `src/disco/shred/fixtures/demo-shreds.pcap` @ `ba093da9` |
| `expected.json` | what each must decode to, from sources that are not this bot | mainnet: `getBlock(440711995)` at `finalized` (the first 400 of its 1,609 signatures); Alpenglow: an independent Python deshredder's output on the same shreds; Firedancer: the transactions of `demo-shreds.bin` (the entry batch the shreds were made from) that end inside the first two sets |

The full files these were cut from (the whole mainnet capture of 6,000 datagrams over four slots, two testnet slots, a
Firedancer testnet tail that needs erasure recovery) were replayed through `hft-bot shred-probe --replay` on 2026-10-03;
the result is in `bot/BUILD_LOG.md` and `docs/SHRED_FEED.md`. They are not in the tree (13 MB).
