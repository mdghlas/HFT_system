# Research notes (progress log, 2026-10-03) — scratch only

## Measured on mainnet via api.mainnet-beta.solana.com (scripts: feat.py feat2.py feat3.py nodes.py dist.py blksize.py)
- epoch 1048, slot ~452.91M, public RPC node = solana-core 4.3.0, shredVersion 50093
- Feature accounts: alpenglow A1pengvu.. NO ACCOUNT; a1penGLz.. NO ACCOUNT; getAgGenesisCert -> null
- enforce_fixed_fec_set fixfec.. ACTIVE slot 403,920,000 (epoch 935, 2026-03-03)
- discard_unexpected_data_complete_shreds disCA4.. ACTIVE slot 434,160,000 (epoch 1005, 2026-07-20)
- enable_tx_v1 txv1aq.. ACTIVE slot 447,120,000 (epoch 1035, 2026-09-15)
- drop_unchained_merkle_shreds ACTIVE slot 354,672,000 (2025-07-21); chacha8 turbine ACTIVE 408,672,000
- reduce_slot_time 350ms ACTIVE 440,208,000 (ep 1019, 08-19); 300ms 441,936,000 (ep 1023, 08-26); 250ms 447,552,000 (ep 1036, 09-16); 200ms NO ACCOUNT
- measured slot time ~267 ms (Sep 20 - Oct 3)
- validate_chained_block_id(+_2) ACTIVE 428,544,000; VAT 434,592,000; BLS pubkey 431,568,000
- enforce_correct_proof_size turbzz.. (master only) NO ACCOUNT
- stake by gossip clientId: AgaveBam 36.07, JitoLabs 27.76, HarmonicAgave 18.45, HarmonicFiredancer 6.83, Frankendancer 3.58, Firedancer 3.42, FireBAM 1.69, Agave 1.12, Rakurai 0.87
- 4.3.x line ~84% stake; Firedancer-family 26.9.x/0.1204/0.1106 ~15.5%
- 8 blocks sampled: 430-885 KB tx bytes/slot, mean 519 KB => ~17 FEC sets/slot; v1 txs 554 of 8314 (6.7%); max tx 2654 B

## Source (agave v4.3 f1d3533c, master ffa314a0; firedancer v26.09.5, v0.1204.40300; jito-solana v4.3.0-jito)
- see src-v4.3/, agave-master/, fd/, jito/, crates/
- ShredData 1203, ShredCode 1228, headers 83/88/89, variants 0x60/0x70/0x90/0xb0 only, proof 6x20, chained root 32
- capacity 963 (resigned 899); FEC payload 30,816 / 28,768
- Agave: ENTRY_COALESCE_DURATION 50ms; target 2 FEC sets; pad < 5%; padding = empty data shreds; DATA_COMPLETE on last data shred of FEC set
- Firedancer: batch zero-padded to multiple of FEC payload, all shreds full size; wmark 2 FEC sets, no timer; first microblock of slot flushed
- Jito v4.3 branch (v4.3.0-jito.0, 2026-10-02): first entry of new slot sent immediately
- Entry = wincode; v1 tx = message first, sigs last, no length prefix (solana-transaction 4.2.0)
- BlockComponent markers only on Alpenglow blocks (should_allow_block_markers == is_alpenglow_block)
- Jito shredstream-proxy: ShredStream shut down 2026-09-05; proxy pins solana-entry 2.2.1 + bincode (cannot decode v1)

## Helius docs (helius/ folder) — nothing public on: data+coding, wrapper header, source IPs, token use, duplicates
- regions ams fra ewr lon pit sgp tyo (shred-delivery/llms.txt, last_updated 2026-07-14)
- preconf: signerInclude on preconfSubscribe (cap 500); preprocessedSubscribe only accountInclude/Exclude/Required (5,000)
- coverage: BAM >34% at launch (Sep 9 2026); docs example networkSharePercent 45.84
