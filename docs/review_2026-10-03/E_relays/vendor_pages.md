# Vendor pages re-read 2026-10-03 (WebFetch; each line is [doc], the vendor's statement as summarised by the fetch)

## Helius Sender - https://www.helius.dev/docs/sending-transactions/sender (2026-10-03)
- Min tip: Sender Max "0.001 SOL"; SWQoS-only "0.000005 SOL". Config: min_tip 1,000,000 / swqos 5,000 -> MATCH.
- Tip accounts: 10 listed; config set == page set (checked by script) -> MATCH.
- "Every transaction must include both a tip and a priority fee." Page states no numeric minimum for the priority fee today (config carries 5,000 required / 10,000 recommended from VENDOR_FACTS 4.6 - not on this page today).
- Regions: slc, ewr, lon, fra, ams, sg, tyo as http://<r>-sender.helius-rpc.com/fast; frontend https://sender.helius-rpc.com/fast. -> MATCH.
- /ping for gaps > 5 s. -> MATCH (warm_after_ms 5000).
- sendBundle: up to 4 signed transactions, at least one carries the tip (the bot does not use Sender bundles).
- Rate limit: "Default Rate Limit: 50 transactions per second" - the page does NOT say per region/IP/key today (RELAY_FACTS says "per region"). Bot: one 50-TPS bucket per regional relay.
- encoding base64 mandatory; skipPreflight true; maxRetries 0 in examples. Durable nonce not mentioned.

## Jito - https://docs.jito.wtf/lowlatencytxnsend/ (2026-10-03)
- "1 request per second per IP per region"; 429 on excess. Bot: one 1-TPS bucket per regional relay, shared by jito_fra (sells) and jito_fra/bundle (buys) -> MATCH.
- Min tip 1,000 lamports (bundles and sendTransaction). Config min_tip 1000 -> MATCH.
- 8 tip accounts; config set == page set -> MATCH.
- sendBundle max 5 tx; base64; returns bundle id. sendTransaction: bundleOnly=true for revert protection; 70/30 priority/tip split recommended.
- "sending tips as standalone transactions in bundles may increase exposure to uncle bandit situations" - tip inside the main transaction recommended. Bot: tip inside the one transaction -> MATCH.
- Hosts: global + amsterdam, dublin, frankfurt, london, ny, slc, singapore, tokyo. Config: 8 regional (no global) -> consistent.

## node1 - https://node1.me/docs.html (2026-10-03)
- Hosts: https/http ny.node1.me, ams.node1.me, fra.node1.me. No QUIC details, no lon/fra2 on the page.
- Plans: Entry (free) 5 TPS, Intermediate 20, Advanced 50; "Minimum tip 0.002, tps rate 5"; "Transaction Tip" 0.002 SOL on all plans.
- The page does NOT say whether TPS is per account, key, IP or region (the user's statement: per region, RELAY_FACTS line 66).
- 6 tip accounts; config set == page set -> MATCH.
- "Send a request to /ping every 60 seconds to keep the connection alive reliably."
- CONFLICT: page floor 0.002 SOL = 2,000,000 lamports; config min_tip_lamports 1,000,000; burst tip 1,100,000 on all five node1 paths.

## Nozomi (Temporal) (2026-10-03)
- https://use.temporal.xyz/nozomi/transaction-submission-api-v2: POST /api/sendTransaction2?c=<key>, body base64 text/plain, "200 OK" with empty body, no signature returned. -> MATCH (http.rs NozomiV2).
- https://use.temporal.xyz/nozomi/tipping-and-faq.md: "The default minimum tip is 0.001 SOL." below it "silently dropped"; 17 tip accounts, config set == page set -> MATCH; "Start with 100% of your bid in the Nozomi tip. Only add a priority fee if you observe it improving landing"; "Block builders may deprioritize durable-nonce transactions because they are associated with spam" (every buy copy of ours is a durable-nonce transaction).
- https://use.temporal.xyz/nozomi/endpoints.md: direct hosts pit1, ewr1, ash1, lax1, fra2, ams1, lon1, tyo1, sgp1 (http and https) -> MATCH; rate-limit and ping text not on that page today (RELAY_FACTS: 5/s per key per region, /ping every 60 s under a 65 s idle timeout).

## bloXroute Trader API (2026-10-03)
- https://docs.bloxroute.com/solana/trader-api/api-endpoints/transaction-submisson/submit-plain-text: POST ./api/v2/submit-plain-text, text/plain body, Authorization header, reply {"signature": ...}; table spells skipPreFlight, useStakedRPCs ("Requires 0.001 SOL tip minimum and frontRunningProtection=false"), submitProtection low/medium/high; curl spells skipPreflight, useStakedRpcs. **"Only regional endpoints can be used for this method at the moment."**
- https://docs.bloxroute.com/solana/trader-api/introduction/regions: regional uk, ny, germany, amsterdam, tokyo; global edge global.solana.dex.blxrbdn.com; "We recommend sending to your closest submission region and the global endpoint in parallel".
- CONFLICT: bloxroute_global is burst path 16 on submit-plain-text, which the method page says only regional endpoints serve.
- https://docs.bloxroute.com/solana/trader-api/introduction/rate-limits: Introductory 60 credits / 60 s, per account (not per region), 1 credit per submit, 429 on excess. -> MATCH (group bloxroute, 60/minute).
- https://docs.bloxroute.com/solana/trader-api/introduction/tip-and-tipping-addresses: min 0.001 SOL; 17 addresses; config set == page set (17, same) -> MATCH; "cautions against using address lookup tables" for the tip.
