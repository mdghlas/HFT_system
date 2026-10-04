# Review E - relays and the send path (2026-10-03)

## Declared hypotheses (before deep reading)
- H1 rate buckets mis-scoped: node1 / Jito / Nozomi / bloXroute / Sender limits are per account or per IP across regions, but the config buckets them per lane -> the relay 429s copies, or a second intent inside 1 s loses lanes silently.
- H2 Jito bundle lanes (8 of 35) bid 1.1M lamports tip with zero priority, against the target's Jito winners at p50 103M -> they cannot win the auction where it matters; and bundle composition (tip inside the nonce tx?) unverified.
- H3 priority fee: one fixed rung (1.8M lamports / 105k CU = ~17.1M micro-lamports/CU) on every lane; plain tipless lane far under the target's 'none' lane (564M/CU); any lane under a relay's minimum.
- H4 v1 envelope gate has a hole (some lane, the sell path, or the bundle path not checked).
- H5 leader-region copy: map staleness/fallback; the leader copy duplicates a fixed regional copy (identical bytes or same lane).
- H6 duplicate signatures: two paths with identical bytes (same tip account, same priority, same lane) -> a relay refuses one as duplicate, or the burst wastes a lane.
- H7 wire format per relay wrong (bloXroute Trader API is REST /api/v2/submit with Authorization, not JSON-RPC; Nozomi needs ?c=key) -> every copy on those lanes rejected.
- H8 warm connections: Jito lanes have no ping; Nozomi/bloXroute warm every 30 s; first copy after start or idle goes cold.


## Vendor pages (Q1) - see vendor_pages.md
Tip accounts of Helius / Jito / node1 / Nozomi / bloXroute: config sets == today's pages (script over config.burst.json).
Conflicts: node1 page floor 0.002 SOL vs 1.1M tip (known open item in RELAY_FACTS line 66); bloXroute submit-plain-text "Only regional endpoints" vs burst path bloxroute_global; Nozomi "deprioritize durable-nonce transactions" (every buy copy is one); Sender rate limit scope not stated today.

## H6 duplicate signatures - DID NOT HOLD
Simulated intents 1..199 over the 35-path table with the config's rotated tip lists: 0 pairs of fixed copies with equal (tip account, tip, priority). Leader copy picks an account no fixed copy uses (burst.rs:560-566); send_copies refuses equal signatures anyway (landing.rs:785-797).

## H1 rate buckets - PARTLY HELD
Code: relay/mod.rs:461 one bucket per rate_limit_group else per config relay. Jito per IP per region (page) = per regional relay: MATCH. bloXroute per account, minute window: MATCH. Nozomi per key per region: MATCH (RELAY_FACTS). node1: config per region (user statement, DECISIONS 89) while node1.me page gives plan TPS without scope and the engine's own burst derivation says "5 TPS per account = 1 per host" -> doc/code contradiction; if per account, 5 node1 copies per intent = the whole second, a sell or 2nd intent within 1 s is 429'd by node1 with our buckets still allowing it. box_measurement.
Sender: page says 50 TPS, no scope; 9 Sender copies per intent; each regional relay own 50/s bucket -> fine unless >5 intents/s.

## H7 wire format - PARTLY HELD
Sender, Jito sendBundle, Nozomi v2, bloXroute plain-text match the pages. bloxroute_global sends submit-plain-text to the global edge; the method page says regional only -> likely refused, spends 1 of 60 credits/min per intent. Probe will tell.

## H2 / H3 bids - HELD (as an edge question, user_decision)
Rung L1 1.8M lamports / cu_limit 105,000 = 17,142,858 micro-lamports/CU on every non-Jito path; Jito bundle 0 priority + 1.1M tip.
Target landed (RESULT_target_copies.md): node1 p50 43.96M/CU; none p50 564.4M/CU; jito tip p50 103M lamports; sender tip p50 31.24M; by contention 1.30M / 10.38M / 21.92M / 47.36M per CU at 0/1/2-3/4+ others.
=> at 2-3 others we bid 0.78x his p50, at 4+ others 0.36x; Jito bundle tip 1/94 of his Jito winners; plain path 1/33 of his 'none' winners. Fee rule (contention premium) exists but enabled:false. The burst derivation states this choice openly (unscaled, pending per-SOL join).

## Minimum checks only on burst buys - HELD (medium)
burst.rs:356-383 checks min tip and Sender min priority for burst BUY paths only. Sells and non-burst buys go through landing::relay_targets (landing.rs:423) with no check against relays.<r>.min_tip_lamports / min_priority_fee_lamports (grep: the only readers of both keys are burst.rs and tests). Engine v2 (used by config.json, config.tiers.json, config.feeds.json, config.preconf_ab.json) has priority 0 buy AND sell: the shadow tiers smoke intents (out_tiers_smoke/run_1..8) carry priority_fee_lamports 0 on every helius_sender_fra copy (90 rows), which Sender rejects live ("Every transaction must include both a tip and a priority fee"). Node1 sells tip 1,000,000 vs page floor 2,000,000.

## H4 v1 gate - mostly DID NOT HOLD
relay/wire.rs:88-121: buy v1 + burst gates every burst lane incl. regional Sender lanes (b.lanes() includes region_lanes); sell v1 gates engine relays; RECLAIM/SWEEP are legacy only (templates::build_reclaim/build_sweep take no envelope). Hole: accepts_v1 is per RELAY, not per lane/method: a probe on jito_fra's sendTransaction clears jito_fra/bundle (sendBundle) and helius_sender_fra clears /swqos. Low.

## H5 leader copy - low
All 7 Sender regions carry fixed copies; the leader path is a 2nd copy into the leader's region on another tip account. Map staleness unchecked (generated_at never compared with now, leader_map.rs); fallback = fra (counted). Value of the 2nd copy unmeasured; costs 1 signature in the first batch ahead of sender_max_fra.

## H8 warm - low
Jito lanes: no ping (deliberate, warm.rs:16-22) -> first copy after start and after any server-side idle close pays TCP+TLS; no warm action at start (warms()=false). node1: quinn keep-alive 2 s, background connect at start. Nozomi 30 s under its 65 s idle; bloXroute HEAD / 30 s.

## Sum of tips over copies in sol_hour (cross-surface C)
runtime/build.rs:391-392 and 459-460 add the SUM of all copies' tips (34 x 1.1M + 5,000 = 37.4M lamports = 0.0374 SOL) to the hourly SOL meter per intent; only one copy can land. With max_sol_per_hour 1000 it is harmless today.

## Bids measured (tests/bids_vs_target.py, run from repo root)
rung 1.8M / cu 105,000 -> 17,142,858 ulam/CU on every rung-1.0 path. Ours/his landed p50: 13.15x at 0 others, 1.65x at 1, 0.78x at 2-3, 0.36x at 4+.
Winning copy cost 1,105,000 (Jito bundle) to 2,905,000 lamports (tip 1.1M + priority 1.8M + 5,000 base). Two copies cannot both land: every copy's ix0 advances the one nonce (map equality enforced, landing.rs:655-670); the first to execute moves the value; the rest fail the age check before fees.
His Jito winners tip p50 103,000,000; ours 1,100,000 with 0 priority. His Sender winners tip p50 31,240,000; ours 1,100,000 + 1,800,000 priority.
Trial (TRIAL_REPORT:58-59) [measured]: node1 accepted 51/65 copies at 1.1M tip, two fills landed through node1 - so 1.1M landed then, whatever the page's 0.002 says.

## Q8 probe: patches/relay_probe.rs (module), patches/probe_cli.rs (driver), patches/probe_wiring.diff (mod/http/config/main)
Construction: durable-nonce BUY copy (ix0 AdvanceNonce) whose recent_blockhash = sha256("hft-bot/stale-nonce-probe/v1" || account || current || stamp || k): never a durable nonce (sha256("DURABLE_NONCE"||blockhash)) nor a blockhash -> BlockhashNotFound at the age check, no fee. Defence in depth: guard deadline 1,000 slots in the past. Safety checks 1-6 in the module header; after-read alarm exit 4.
