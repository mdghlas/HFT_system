# Project map: what every part is, why it exists, and what the live run needs

Written 2026-10-02 from a full read of the tree (seven readers, each claim that a part is unused re-checked by a
skeptic; workflow `wf_21ec78d4-8a0`). Line counts are code lines only: no tests, no comments, no blank lines. Where a
number here and a source file disagree, the source file wins.

## 1. How big it is

| part | code lines | where it runs |
|---|---|---|
| `hft-bot`, the trading binary (`bot/src`: the library + `main.rs`) | **20,368** | the box, one process |
| three operator binaries (`bot/src/bin`: `hft-replay-join` 594, `hft-amm-sell` 144, `hft-quic-pin` 31) | 769 | the box, by hand |
| the on-chain program (`program/src`) | **388** | Solana mainnet, `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii` |
| the scorer (`~/pump_scorer`, its own repository) | 18,848 | the box, its own process |

Since this count (2026-10-02) the shred tier added about 3,100 code lines to the trading binary (2026-10-03, the
three rows marked so in §3; about 1,000 of them are the probe and comparison tools, run by hand).

Beside that, and never in a binary: about 10,700 lines of unit tests inside `bot/src`, 3,198 lines of integration tests
in `bot/tests`, 6,355 lines of program tests in `program/svm-tests`, 57 Python analysis scripts (9,742 lines) and 219
lines of deploy scripts. The bot also carries about 6,100 comment lines.

## 2. One buy, start to finish

```
Helius LaserStream (gRPC, Frankfurt)        the scorer writes follow_list.json every 15 min
        │ every pump.fun transaction                        │
        ▼                                                    ▼
 merge ─► ingest ─► detector tier 1: is a signer on the list? ─► tier 2: decode the app's bytes (Axiom, Padre, GMGN…)
                                                                   │ side, size, coin
                                                                   ▼
          decision engine: the study's rules from bot/engine/*.json (class row, coin age, gates, risk caps)
                                                                   │ act
                                                                   ▼
 build the buy: nonce + compute budget + our on-chain guard + seeded token account + pump buy + tip
 sign 35 copies (one per path; the first 7 go out before the other 28 are signed)
                                                                   │
                                                                   ▼
 relay client: Helius Sender ×7 regions (+ leader copy, SWQoS), node1 QUIC ×5, Jito bundles ×8, Nozomi ×9,
               bloXroute ×3, plain Helius RPC — only one copy can ever land (one durable nonce)
                                                                   │
                                                                   ▼
 LaserStream "own" filter sees our transaction ─► position opened from the real fill ─► exit rule each slot
 (wallets: flip at the next slot; creators: hold 5 slots; protect: lead or creator sells, curve completes) ─► sell
```

A part is on the **trading thread** when it runs between the trigger and the hand-off of the copies. Everything else
runs beside it on its own threads (relay workers, writer, paper arms, chain reads, recorder, metrics).

## 3. Every component

The tables are long; each row says what the part does, why it exists, and whether a live run uses it. "Dead" means
compiled into the binary with no caller in any run mode. The relays themselves are configuration, not code: Helius
Sender (7 regions, 11% of the target's winning copies), Jito (8 regions, 16%), node1 (5 hosts, 24%), Nozomi (9
regions, 8%), bloXroute (3 of 6 regions, 5.5%) and the plain Helius RPC lane (no tip; RECLAIM and SWEEP; his no-tip
lane won 23%).

### Feeds: how the bot sees the chain

| component | files (`bot/src/` unless named) | lines | what it does | why it exists | in a live run |
|---|---|---|---|---|---|
| LaserStream feed (the backbone and the main trigger feed) | `streams/laser.rs` | 415 | Holds one gRPC connection to Helius LaserStream (Frankfurt) at processed commitment. It receives every successful pump.fun transaction, which is how triggers are found. | It is the trigger source and the system of record for positions, exits, nonces and curve state (CLAUDE.md §3.2). Without it the live run cannot see triggers, cannot learn whether its own sends landed or reverted, and cannot price or exit a position. | every buy, on the trading thread |
| Helius WebSocket sources (pre-confirmations and the Enhanced WS firehose) | `streams/ws.rs` | 570 | Two WebSocket feeds share one connection manager (timeouts, pings, backoff, silence watchdog, gap markers). The first is preconfSubscribe: the optional pre-confirmation feed, filtered to the follow list's addresses, binary frames. | Pre-confirmations arrive 7–9 ms (p50) before LaserStream for the listed-wallet buys they cover, so they are the faster optional trigger feed (CLAUDE.md §3.2, decision 70). The Enhanced WS firehose was the backbone before LaserStream was wired in (2026-09-21). | live only if pre-confirmations are on (off in config.burst.json); the WebSocket firehose half is shadow/record only |
| Frame decoders (pre-confirmation binary frame, Enhanced WS JSON) | `streams/wsframe.rs` | 254 | Parses the pre-confirmation binary frame (version, slot, tx index, status, then the raw transaction) and the Enhanced WS notification JSON (the wire transaction plus the meta's inner instructions, which carry pump's trade events). Also provides cheap slot scans for the record header. | The detector works on raw transaction bytes. These decoders pull those bytes, plus the slot and status, out of each feed's envelope. | live only if pre-confirmations are on; the JSON half is shadow/record only |
| Raw shred feed and deshredder (2026-10-03, DECISIONS 91; `docs/SHRED_FEED.md`) | `streams/shred/` (`source`, `wire`, `fec`, `assemble`, `entries`, `txscan`, `leaders`) | 2,056 | Its own OS thread reads Helius Shred Delivery datagrams from a UDP port, checks each erasure set against the slot leader's signature, rebuilds lost shreds, reads the transactions out as their last byte arrives, and hands over only those signed by a listed address (or naming a listed creator in a launch) that can touch pump.fun. | The pre-confirmation feed covers leaders with about half the stake; this sees every leader. It carries no outcome, so its copy is a sighting and the decision waits for a copy that has one (`streams.act_without_outcome`). Its lead is not measured. | only when `streams.shreds.enabled` and a seat is bought (none is); off in every shipped config |
| Helius-decoded shreds (2026-10-03) | `streams/ws.rs` (`Feed::Preprocessed`), `streams/wsframe.rs` | within those files | A third WebSocket feed (`preprocessedSubscribe`): the same shreds decoded and filtered by Helius, 0.1 credit a message. | The shred tier without a seat or a UDP port. From the laptop it missed none of the processed WebSocket's transactions; its median lead ranged from 1.4 ms behind to 9.7 ms ahead by connection. | only when `streams.preprocessed.enabled`; on in `config.tiers.json` (shadow) |
| Shred probe, self-made shreds, feed comparison (2026-10-03) | `streams/shred/probe.rs`, `streams/shred/encode.rs`, `streams/lead.rs`, `tools.rs` | 1,019 | `hft-bot shred-probe`: listen, replay a capture, loopback self-test, bench, compare whole slots with `getBlock`. `hft-bot feed-lead`: run feeds side by side on every transaction of a program and report which showed it first and by how much. | The raw feed has never been received; these check it and measure every feed's lead before the bot relies on it. | by hand, never in a run |
| Live merge | `streams/merge.rs` | 199 | The single consumer loop on the pinned hot core. It polls every live feed and the side-thread injector without blocking and hands on whichever record exists. | One thread must see every feed so that each transaction is decided exactly once, on whichever copy arrives first. Step 3C removed the 500 µs settle hold and the 1 ms idle sleep, so a trigger is acted on the moment its first copy exists. | every buy, on the trading thread |
| Record format and receive stamps | `frame.rs`, `streams/mod.rs` | 219 | Defines the one Record type every feed produces: kind, wall-clock and monotonic receive stamps, slot hint and raw payload. Also defines the record kinds, the control events (connect, gap, drop, stall tick, leader regions, ...), the list-snapshot and clock-mark payloads, and which file each record belongs to. streams/mod.rs adds the process-wide LiveClock that stamps each record on arrival and the UTC file-stamp helper. | One format for live and replay means a recorded run can be fed back through the same code with no conversion. The decision path reads only the record's own stamps, never the OS clock, which makes replays deterministic. | every buy, on the trading thread |
| Ingest pipeline (per-record dispatcher) | `ingest/mod.rs` | 914 | Handles every record on the hot thread. It counts the record, advances the slot clock, then routes it by kind. | This is where a frame becomes a decision. It enforces 'decide once, on the first copy' and 'decide on the reserves before the trigger's own buy moves them'. | every buy, on the trading thread |
| Trigger rows and counters | `ingest/lines.rs` | 303 | Defines the triggers_<stamp>.jsonl row (trigger, duplicate_feed, listed_sell, discard, gap, drift_alarm), the counters.json structure (frames, triggers, discards per terminal and hour, feed leads, merge reorders, drops), the kind-6 list record and the decode-kit helpers. | The trigger log and the counters are the evidence for every measurement: the feed-lead bins Helius asked for, discard baselines, replay-clean diffs. The kind-6 list record makes a replay swap the follow list at the same point the live run did. | every buy, on the trading thread |
| Status line, checkpoint and sweep timers | `ingest/status.rs` | 138 | Timers on the record clock that periodically write a book checkpoint (handed to the writer thread), run the orphan-token sweep, and build the one-minute status line. The same Status is pushed to the metrics socket that the future TUI will read. | A crash must not lose the book (SPEC §7.6). Tokens left behind by failed sells must be found and sold (§7.5). | live, off the trigger path |
| Slot clock | `clock.rs` | 53 | A lock-free clock of the highest slot seen per feed and overall, plus the latest receive times, fed only from records. It reports when the backbone moves to a new slot. | Every decision reads one clock, built from the data rather than the OS, so live and replay agree. The 'new slot' signal drives the exit engine's per-slot evaluation and the trigger_too_old check. | every buy, on the trading thread |
| RPC read client and credit meter | `streams/rpc.rs` | 344 | A JSON-RPC client limited to ten read methods. It cannot send a transaction; sends go through relay/. | Some facts are not on the stream. At start: pump Global, rent, FeeConfig, nonce values, a first blockhash. | live, off the trigger path |
| Frame recorder (.hftf files) | `streams/recorder.rs` | 312 | One writer thread per feed. It writes every record, byte for byte, to frames/<stream>_<stamp>.hftf (one file per hour), gzips finished hours on a side thread, and keeps record_keep files per stream (400 in the live configs). | Replayability (SPEC §11): the run's frames, played back through the same pipeline, must reproduce the decision and intent logs line for line. Frames are also the raw evidence for decode kits and post-run analysis. | live, off the trigger path (fixed today: chain reads and list snapshots now reach the file) |
| Replay source | `streams/replay.rs` | 212 | Reads recorded .hftf(.gz) files back, merges several streams by receive stamp (the same key as the live merge), and paces them fast, at the recorded speed, or at a synthetic slot rate. It skips files of the retired node1 stream. | `hft-bot replay` re-runs a recorded session through the identical pipeline. That is the replay-clean test (SPEC §11), the determinism test (fast = paced) and the way to re-judge old frames after a decoder fix. | **not live**: shadow or replay only |
| Writer threads (logs, journal, book snapshots) | `writer.rs` | 243 | A side thread that does all file I/O for the decision thread: the four newline-JSON logs (triggers, decisions, intents, live), the pre-send intent journal and atomic book/nonce snapshots, in strict FIFO order. Two instances run: one owned by the pipeline (trigger log) and one by the runtime (decisions/intents/live logs, journal, book, stderr status). | A file write or fsync must never stall the thread that decodes, decides, signs and sends. A crash must not lose an intent that was already sent (the journal is written before the send). | live, off the trigger path |

### Detection and decision: which trades to copy

| component | files (`bot/src/` unless named) | lines | what it does | why it exists | in a live run |
|---|---|---|---|---|---|
| Detector, tier 1 (who traded, and which program) | `detector/mod.rs` | 374 | Looks at each incoming transaction and asks one question first: did a wallet or creator on the follow list sign it, or is it a coin launch naming a listed creator? Only if yes does it go further. | This is where a listed wallet's buy or a listed creator's launch becomes a trigger. The rule since decision 41: a trigger whose layout cannot be decoded is thrown away, never bought late and never bought at a default size. | every buy, on the trading thread |
| Detector, tier 2 (per-app decoders: side, size, coin) | `detector/tier2.rs`, `detector/routers.rs` | 743 | Reads each trading app's own instruction bytes and gets out buy or sell, SOL size, coin, bonding curve and the lead's token account. It covers pump.fun direct, PumpSwap, Axiom, Padre, the pump.fun mobile proxy and GMGN's pump proxy, plus launches (create / create_v2) and their dev buy. | The apps hide the trade in their own byte layouts. Without a decoder per app the bot cannot know the side or the size, and decision 41 forbids guessing. | every buy, on the trading thread |
| Mint-extension check (unused) | `detector/mint.rs` | 92 | Code meant to fetch a coin's mint account once and refuse Token-2022 coins with dangerous extensions, such as transfer fees, freeze-by-default, transfer hooks or a permanent delegate. | SPEC §4.4 planned it as a backstop for older coins. It was deliberately never wired: every buyable coin has a witnessed creation (unseen ones are skipped as AgeUnknown, decision 48), and pump is the mint authority of those coins, so the CreateEvent itself counts as the check. | **dead**: nothing calls it |
| Transaction envelope decoder (TxView) | `envelope.rs` | 150 | Turns a transaction's raw bytes into a simple view: signers, fee payer, account keys, instructions and lookup-table references. It handles the legacy, v0 and v1 transaction formats. | The detector needs signers and instructions in one shape, whichever feed the frame came from. Version-1 transactions (first byte 0x81) were invisible to an earlier scorer, so every parser must accept v1. | every buy, on the trading thread |
| Address lookup table (ALT) cache | `alt.rs` | 300 | Keeps a local copy of the address tables that v0 transactions use to shorten their account lists. It fills in the hidden addresses before the detector looks for pump.fun. | About a third of frames use a table. In 74 of 81 venue-blind cases the hidden address was the pump.fun program itself, so without this cache the detector could not even see that those were pump trades. | every buy, on the trading thread |
| Follow list loader | `list.rs` | 280 | Reads the scorer's follow_list.json, up to 500 wallets and creators, each with role, class, consistency flag and hints. It also reads registry.csv next to it for each lead's typical side-wallet SOL. | The scorer decides who to follow and the bot never scores (CLAUDE.md §3.1, §3.3). The 500 cap is the pre-confirmation filter's limit. | every buy, on the trading thread |
| Engine file loader (the study's rules) | `engine_json.rs` | 539 | Loads the study's results file (the 'math engine' JSON). That file holds six class rows (lane W: hot, cold, neutral-consistent; lane C: good, mid, bad), each with act yes/no, size, allowed coin age, minimum trigger size and exit rule, plus the landing block and the risk caps. | Non-negotiable: every rule that moves money comes from the study's file, never from a hand-typed constant (CLAUDE.md §3.3, directive 3). The fail-closed key check stops a live buy from ever being built on placeholder values. | every buy, on the trading thread |
| Decision engine | `decide.rs` | 359 | For each trigger it walks a fixed checklist, and the first failure is a named skip: kill switch, gap, sell or not-on-curve, listed under the right role, class row that may act, coin age, the study's population gates (minimum size, exact size, curve under 60 SOL, mayhem coin, self-buy; for launches holder-reward, non-SOL quote, dust dev buy), curve state, mint check, engine keys, list freshness, a free nonce, trigger not already past its deadline, and the risk caps. If everything passes it returns a buy plan: size, deadline, exit rule, guard minimum and projected price. | The bot must buy exactly the population the study measured: the same class mapping, coin-age window and gates. Otherwise the study's edge does not apply. | every buy, on the trading thread |
| Drift alarm and decode kit | `drift.rs` | 340 | Counts, per trading app per hour, how often decodes fail for two named reasons ('unknown' layout and non-WSOL quote), plus frames with no pump instruction at all. When an hour ends above its baseline by a statistical margin, it raises a level-4 alarm. | App layouts change without notice: Axiom renumbered within two weeks, and Padre went dark. Decision 41 says such a terminal is discarded, not traded late, so the operator needs to know quickly. | live, off the trigger path |
| Priority-fee rule (plumbed OFF) | `fee_rule.rs` | 163 | An optional rule that sets a buy's priority fee from Helius's live fee estimate, raised by a premium for leads whose slots are usually contested, between the flat rung and a cap. When it is off, the buy bids the engine's flat rung exactly. | The target's landed bid grows with the crowd in the slot (p50 1.30M to 47.36M micro-lamports per compute unit from 0 to 4+ rivals; decision 72(a)). This is one of the placement levers for closing the landing gap. | every buy, but switched OFF: it passes the flat fee through |
| Per-lead guard rule (plumbed OFF) | `guard_rule.rs` | 205 | An optional way to set the buy's slippage floor. The floor is what makes a late copy fail instead of overpaying. | The study found a fill behind the lead's side wallets is still the measured position 1. On high-contention leads a fill one stranger behind still pays: +0.1168 per SOL held out, above the +0.081 bar. | every buy, but switched OFF: always the tight floor |
| Error classifier (unused) | `classify.rs` | 208 | A table that maps each failed transaction to an action, keyed on (template, the role of the failing instruction, error code). For example: deadline passed -> intent dead; frozen account or template bug -> stop the buy lane with a level-4 alarm; pump 6042 -> do not chase; compute exhausted -> raise the CU limit. | SPEC §6.4 and SPEC_CORE §8 require reacting by role and code, never by code alone, because the instruction index shifts with the envelope. A template bug must stop buying rather than keep paying fees. | **dead**: nothing calls it |

### Building and sending: the transaction and the relays

| component | files (`bot/src/` unless named) | lines | what it does | why it exists | in a live run |
|---|---|---|---|---|---|
| Buy transaction builder | `templates/buy.rs` | 327 | Builds the buy that every copy of an intent carries, in this order: advance our durable nonce, set the compute limit and price, run our on-chain guard (a deadline, and a check that the tracked wallet still holds the coin), create a new token account from a per-intent seed, initialise it, call pump's buy_exact_sol_in with a minimum-tokens floor, then pay the relay tip. The shared part is built once per intent. | The guard turns a late copy into a cheap failure instead of a buy at the top. Because every copy uses the same durable nonce, at most one copy can land, so 35 copies cost one tip and not 35. | every buy, on the trading thread |
| Template core: signing, pricing, records | `templates/mod.rs` | 409 | Shared plumbing for all the builders. It turns an instruction list into a signed legacy or v1 transaction and checks the 1,232-byte limit. | Every number that moves money must come from the engine JSON, not from constants (CLAUDE.md §3.3). The integer pricing reproduces pump's fills to the unit, so floors neither fail good buys nor admit bad ones. | every buy, on the trading thread |
| RECLAIM and SWEEP builders | `templates/mod.rs` | 26 | RECLAIM is a one-instruction transaction that advances the nonce of a buy that passed its deadline without landing. SWEEP closes an empty token account the book did not close and returns its rent to the hot key. | RECLAIM guarantees that no stray copy of a dead buy can land later, and it frees the nonce. With only 2–8 nonces, the pool would empty after a few misses. | live, off the trigger path |
| Curve sell (sell_keep) | `templates/sell.rs` | 109 | Builds the exit transaction: our program's sell_keep with keep = 0, which sells the whole balance it reads on chain, under a minimum-SOL floor. It then closes the token account to get the rent back and tips the relay. | The study's exits (hold5 for creators, flip for wallets) both sell everything. Reading the amount on chain means the sell can go out without first confirming our balance. | live, off the trigger path |
| FALLBACK sell (program-free pump sell) | `templates/sell.rs` | 15 | An alternative sell that calls pump's own sell instruction with an amount confirmed beforehand, without going through our program. | The spec named it as the exit for orphan positions and as a backup that does not need our program (bot/SPEC.md §7.5). | **dead**: nothing calls it |
| Migrated sell on PumpSwap (sell_keep_amm) | `templates/amm.rs`, `templates/mod.rs` | 223 | Builds a sell on the PumpSwap AMM pool through our program's sell_keep_amm, for a coin that graduated off the bonding curve while we held it. It includes the pool's extend_account call and creating and closing a wrapped-SOL account. | Once the curve completes, every curve sell fails with error 6005. Without this sell the tokens would be stuck. | by hand via hft-amm-sell; the only exit for a coin that graduates |
| Landing core: intents, seeds, nonce pool, copy checks, hand-off | `landing.rs` | 473 | The intent factory and the send gate. For each intent it allocates an id, a unique 12-character seed and, for a buy, a free durable nonce. | One nonce per intent is what makes the copies mutually exclusive. The copy check makes the per-relay landing record truthful, which the landing test is judged on. | every buy, on the trading thread |
| Shadow sender, throw-away key, synthetic nonce pool | `landing.rs` | 93 | ShadowSender records what would have been sent and opens no socket. shadow_keypair derives a key that must never be funded. NoncePool::synthetic fakes nonce values so the whole buy path runs unchanged. | The shadow contract: run the full decide, build and sign path with no risk, and get byte-identical replays. | **not live**: built at start, never read |
| Buy burst (35 paths per buy) | `burst.rs` | 432 | Reads the engine's landing.burst.buy table, which has 35 paths today. Each path names a relay, a send variant (Sender Max, Sender SWQoS-only, node1 QUIC, Jito bundle, Nozomi, bloXroute, plain tipless RPC), a region, a tip and a priority multiplier. | The target's winning copies are spread across relays: node1 24%, a tipless lane 23%, Jito bundles 16%, Sender 11%, Nozomi 8%, bloXroute 5.5%. No single relay wins more than a quarter, so a buy needs several independent paths. | every buy, on the trading thread |
| Leader map (Sender region per slot) | `leader_map.rs` | 177 | Maps each validator to the nearest of the 7 Helius Sender cities, and each upcoming slot to its leader, so the burst's one 'leader' path goes to the Sender region of the slot's leader. The map file comes from bot/scripts/ops/leader_regions.py, run daily by deploy/systemd/hft-leader-regions.timer. | Sending through the Sender region nearest the leader saves a few milliseconds on Amsterdam and London leaders and up to the low tens of milliseconds on far ones. It saves nothing on Frankfurt-led slots. | live, off the trigger path |
| Coin address cache | `coin_addrs.rs` | 55 | Works out a coin's bonding curve, its token vault, the creator vault and the curve-v2 address once, when the coin is first seen, and keeps them with the curve state. | Before this, each copy ran 5 address searches costing tens of microseconds each, between the trigger and the send. Now the buy path runs none. | every buy, on the trading thread |
| Wire constants and address derivations | `wire/mod.rs` | 212 | Program ids (pump, PumpSwap, the token programs), instruction discriminators, our program's opcodes (guard 0x01, sell_keep 0x02, sell_keep_amm 0x03), error codes, the 64-slot deadline horizon, the 1,232-byte size limit, and the PDA and seeded-address derivations. | Every byte the builders write must match pump's and our program's wire format exactly. These are ported from the harness that produced the golden vectors. | every buy, on the trading thread |
| Account layouts | `wire/layout.rs` | 373 | Decoders for pump's Global (fee recipients), FeeConfig (fee tiers), BondingCurve and the TradeEvent prefix, plus PumpSwap's Pool and GlobalConfig. It also has the encoders that write the synthetic accounts into each intent record. | The buy needs the fee recipients and fee tiers read from chain, at start and re-read on a timer. Exits and live verdicts need the curve state and our own fills. | live, off the trigger path |
| Pump event decoder | `wire/events.rs` | 306 | Decodes pump's TradeEvent, CreateEvent and CompleteEvent from each transaction's inner instructions. | The tier-2 detector check, the lane-C launch attribution, the curve reserves cache and our own fills all come from these events. | every buy, on the trading thread |
| Integer price formulas | `wire/quote.rs` | 79 | Pump's buy and sell arithmetic and PumpSwap's, in u128 integers, with fees rounded up exactly as pump rounds them. | min_tokens_out and min_sol_out must match on-chain fills to the unit. An optimistic floor fails buys with 6042, and a wrong sell floor fails sells with 6003. | every buy, on the trading thread |
| Shared types | `types.rs` | 117 | Types shared across modules: lane W or C, venue, envelope (legacy or v1), nonce lease, lifetime (nonce or blockhash), and the serde helpers for signatures and pubkeys. | One definition that wire, templates, landing and the detector all share, without circular dependencies. | every buy, on the trading thread |
| Relay client (LiveSender) | `relay/mod.rs` | 542 | The only code that sends real transactions. On the hot thread each copy is one non-blocking push into its lane's queue (64 deep). | In the trial each lane sent its copies one at a time and waited 4–42 ms per copy. Fire-and-forget is safe because the nonce removes duplicates. | every buy, on the trading thread |
| Rate buckets | `relay/mod.rs` | 55 | One rate limiter per vendor budget. Jito: 1 per second per region. node1: 5 per second per region, with fra and fra2 sharing one. | Going over a vendor's limit brings 429 errors or bans, and a delayed copy would be stale anyway. | every buy, on the trading thread |
| HTTP send lane | `relay/http.rs` | 133 | Posts copies over pooled HTTP/1.1 connections using each vendor's method: JSON-RPC sendTransaction (Sender, Jito transactions, plain Helius RPC), sendBundle (Jito), Nozomi API v2 plain text, and bloXroute's plain-text submit. The timeout is 2 s. | Each relay's own API, built from its documentation. | every buy, on the trading thread |
| node1 QUIC lane | `relay/quic.rs` | 253 | Keeps one authenticated QUIC connection per node1 host with a pinned certificate, and opens one stream per copy. If the connection has closed, it reconnects and resends once. | node1 carried 24% of the target's winning copies, his top lane. | every buy, on the trading thread |
| node1 QUIC probes | `relay/quic.rs` | 80 | quic_pin_probe prints a node1 host's certificate fingerprint; quic_auth_probe tests the login. | To re-pin node1 before every run. | by hand before every run (hft-quic-pin) |
| Warm connections | `relay/warm.rs` | 77 | Keeps each lane's connections warm. Sender gets GET /ping after 5 s idle, Nozomi /ping after 30 s, bloXroute HEAD / after 30 s, and Jito nothing, because every Jito call counts against its 1 per second. | The trial's sends were 30–80 s apart, so each one paid a TCP and TLS handshake inside the send. | live, off the trigger path |
| Lane construction | `relay/wire.rs` | 122 | At start, builds one lane per engine relay, one per burst lane (SWQoS, bundle, regional) and the service lane. For each it picks the endpoint, method and key: NODE1_API_KEY, NOZOMI_API_KEY, BLOXROUTE_AUTH_HEADER, the optional SENDER_API_KEY, or the Helius key on the plain lane. | Endpoints, methods and keys live in one place and are checked before anything is sent. | live, at start only |
| Relay tests | `relay/tests.rs` | — | Unit tests for the relay client. | Prove, for example, that two copies on one lane are on the wire together. | tests only |

### Runtime: positions, exits, safety, start-up

| component | files (`bot/src/` unless named) | lines | what it does | why it exists | in a live run |
|---|---|---|---|---|---|
| Entry point and run orchestration | `main.rs` | 1,220 | The hft-bot command. `run` loads and checks the config and the engine file, loads the hot key and the nonce accounts, opens the streams, starts the helper threads, pins the hot thread to its core and runs the main loop. The helper threads are the duration and credit watchdog, the signal and drain handler, the stall watchdog, the chain reader, the follow-list reloader, the lookup-table fetcher, the leader-map reloader, the KILL/HALT poller and the metrics socket writer. | Something has to do the start-up in the right order and own the threads that keep a live run safe. The drain makes any stop (Ctrl-C, duration reached, credit budget reached) block new buys and wait until open positions are sold, instead of leaving tokens in the account. | live, at start only |
| Configuration and command line | `config.rs` | 910 | Defines the command line (check-config, record, run, replay) and the one JSON config file: endpoints, paths, risk caps, keys, relays, landing options and ops timers. validate() checks every rule. It also reads the Helius key and the relay keys from the environment or .env without ever printing them, and writes a redacted config_effective.json. | It catches a wrong or dangerous setup before anything is sent. A live config is refused without the `live` build feature, with a placeholder executor, without a hot key, or without 2-8 nonce accounts. | live, at start only |
| Crate root and build stamp | `lib.rs`, `bot/build.rs` | 50 | lib.rs declares the library's modules and live_feature(), which reports whether the binary was built with the `live` feature. build.rs writes the build time (BUILD_UNIX) into the binary; it shows in --version, the socket's Hello event and every frame header. | Every run's output can then be tied to the exact build that produced it. The tree had no git hash at the time, so the build time is the identifier. | live, at start only |
| Runtime core: trigger to decision | `runtime/mod.rs`, `runtime/fees.rs`, `runtime/lines.rs` | 1,170 | For each trigger: take the coin's state from the cache (or, for a creator launch, seed it from pump's Global account), fill in the live fee tier, and build the risk snapshot. The snapshot covers open positions, SOL spent in the last hour, failed-copy fees in the last hour, the balance floor, the loss stop, buys in flight and the KILL state. | This is where a copy signal becomes a sized, risk-checked buy. Deciding on the curve state before the lead's own buy is applied keeps the decision honest, and fees come from the chain, never from constants. | every buy, on the trading thread |
| BUY/SELL builder and send | `runtime/build.rs` | 684 | Builds the buy: price, guard floor, the per-path fees and tips of the burst (including the copy routed to the current slot leader's region), and the signatures of every copy in one or two batches. It refuses if the trigger is older than the engine's max_trigger_age_ms. | This is the transaction that reaches the leader. Burst sends and leader-region routing exist to close the arrival gap measured in the trial. | every buy, on the trading thread |
| Intent journal (crash safety) | `runtime/journal.rs` | 85 | Before each send it appends one line per intent to `<paths.out_dir>/book_journal.jsonl`: id, seed, nonce and copy signatures. At start-up those lines are folded onto book.json. | After a crash, every intent sent since the last checkpoint is still known, so no seed is reused and the intent ids keep counting forward. It replaced a whole-book write before every send, which was too slow for the decision thread. | every buy, on the trading thread |
| Live lifecycle: verdicts, nonces, RECLAIM, sweep | `runtime/live.rs` | 1,110 | Books positions from the chain, never from the send. Our own transactions arrive on the LaserStream 'own' filter: a landed copy opens the position with the real fill; a failed copy kills the intent and its fee is counted. | In the trial, booking from the send was a fiction. Only the chain says whether a copy landed, and the nonce account is the ground truth for a buy that went missing. | live, off the trigger path (fixed today: no whole-book write per price update) |
| Slot boundary and exit driver | `runtime/boundary.rs` | 220 | At each new slot it applies HALT, closes the per-position slot observations, ticks the paper thread, confirms tokens, settles shadow paper sales, and runs the exit rule on each open position. On SELL it marks the position Selling and builds and sends the sell. | Exits are time-based (sell at s+1 or s+5), so something must count slots and fire the sells even when nothing else happens. HALT has to be checked on the one path that sends sells. | live, off the trigger path |
| Position book and curve cache | `book.rs` | 650 | The curve cache: every pump coin's reserves, creator, fee tier, age (from its CreateEvent), completion, derived addresses and the buyers in the current slot. Every decision reads it. | The whole decision runs off the stream the bot already pays for, with no RPC read per trigger. A coin whose creation was not seen has an unknown age and is never bought. | every buy, on the trading thread |
| Exit evaluator and state machines | `exit_loop.rs` | 436 | evaluate() is the only exit rule. Protect interrupts sell everything: the lead sells 0.5 SOL or more, the creator sells 1 SOL or more, the curve completes, or 90 slots pass. | The study fixed the exits (creators hold5, wallets flip, no skip overlay). One evaluator fed by the engine file means the live exit and every paper figure use the same rule. | live, off the trigger path |
| Paper arms and paper thread | `paper.rs`, `paper_thread.rs` | 765 | For each acted trigger it opens paper positions at 1 and 3 SOL and values ten exit variants on them: flip, hold5, hold6, flow_all and green1, each with protect on and off, over 90 slots, using the study's own float arithmetic. It also scores 'late-default' entries on discarded triggers and writes paper_positions_<stamp>.jsonl. | It was the shadow study's instrument: comparing exits on the same fills and checking that the bot reproduces the recorded study figures. It was moved off the decision thread after the trial, not removed. | **not live**: runs in every live run, nothing reads it |
| Metrics socket, status line and kill switch | `metrics.rs` | 451 | A bounded, lossy queue (8,192 events) feeds one writer thread. That thread serves a non-blocking Unix socket at `<paths.out_dir>/hft-bot.sock`, one JSON event per line, schema 1. | This is the monitor's (TUI's) feed, built so it can never slow the bot: a full queue or a slow client drops events and counts them. KILL (no new buys, sells continue) and HALT (nothing moves) are the operator's brakes, with no system call on the hot path. | live, off the trigger path |
| Tests for runtime, config, exits and paper | `runtime/tests.rs`, `config_tests.rs`, `exit_loop_tests.rs`, `paper_tests.rs` | — | Unit tests for this subsystem: the journal-before-send rule, checkpoint and journal order, config validation rules, the exit evaluator, and paper reproduction of the study's figures. | They protect the crash-safety and money rules from regressions. | tests only |

### The on-chain program, the operator tools and the tests

| component | files (`bot/src/` unless named) | lines | what it does | why it exists | in a live run |
|---|---|---|---|---|---|
| Program entry and sell forwarder (lib.rs) | `program/src/lib.rs` | 101 | The program's front door. It reads the first byte of the 17-byte instruction (0x01 guard, 0x02 sell_keep, 0x03 sell_keep_amm), rejects anything else with a numbered error, and holds the shared parts: the pump.fun and PumpSwap addresses, the 24-byte sell payload, and the call that hands pump's own sell account list to pump unchanged. | The design is a thin executor with no stored state: no follow list on chain, no config accounts, no logging, and no code path that can panic. That keeps it cheap in compute and leaves no failure modes beyond the listed codes. | every buy, on the trading thread |
| guard instruction (0x01) | `program/src/guard.rs` | 44 | Runs on chain just before our pump.fun buy in the same transaction. It checks that the current slot is no later than the bot's deadline_slot (and that the deadline is no more than 64 slots ahead). | It makes a copy that arrives too late fail cheaply instead of buying at a worse price. In the trial, unguarded fills sat behind 2-7 buyers, and the 1-SOL fills behind three buyers lost 3-10% each. | every buy, on the trading thread |
| sell_keep instruction (0x02) | `program/src/sell_keep.rs` | 57 | Sells our coin on the pump.fun bonding curve: everything above tokens_to_keep, and the bot always sends keep = 0. It reads our token balance at the moment it executes and calls pump's sell for exactly that amount with the bot's min_sol_out floor, passing pump's account list on unchanged. | The exits are timed in slots (lane C hold5, lane W flip), so the sale has to go out before our own buy shows up as confirmed on the stream, which takes 100-400 ms. A top-level sell needs an exact amount and would have to wait for that confirmation; reading the balance on chain removes the wait. | live, off the trigger path |
| sell_keep_amm instruction (0x03) | `program/src/sell_keep_amm.rs` | 71 | The same 'sell everything above keep' for a coin that graduated from the curve to PumpSwap while we held it. It refuses an inverted pool (base = WSOL) and a pool not priced in SOL, and it checks that the WSOL payout account is ours. | Once a curve completes, a curve sale fails forever with pump error 6005, so the tokens can only leave through PumpSwap. The user ordered this instruction added. | by hand via hft-amm-sell; the only exit for a graduated coin |
| token-account classifier | `program/src/token.rs` | 88 | Reads a token account's raw bytes and answers one of four things: absent, malformed / wrong mint / wrong owner, frozen, or 'holds N tokens'. All three instructions use it. | Each instruction can then tell a harmless race (the account is gone because our earlier sale closed it, or the lead has not bought yet) from a bug in the bot's transaction, with separate error codes and without crashing. The target's program crashes on closed accounts: 5,089 times on its curve sell. | every buy, on the trading thread |
| program error codes | `program/src/error.rs` | 27 | The 16 error numbers (201-226) the program can return, each with one meaning. For example: 211 = the deadline passed, 212 = the copied wallet does not hold the coin, 214 = our token account is gone, 215 = frozen, 225 = inverted pool. | They let the bot tell 'too late' (benign) from 'our transaction is built wrong' (stop and alarm). The numbers were chosen so they cannot collide with pump, PumpSwap or Anchor errors. | every buy, on the trading thread |
| SVM test harness (program/svm-tests) | `program/svm-tests/src/lib.rs`, `program/svm-tests/src/mollusk_env.rs`, `program/svm-tests/tests/guard.rs`, `program/svm-tests/tests/sell_keep.rs` … | — | A separate test crate, 6,355 .rs lines and 66 test functions. It loads the built program ELF together with the real mainnet pump, PumpSwap, fee and token binaries and real accounts dumped from mainnet (program/fixtures, 23 MB). | Nothing in the program could be trusted with real SOL without running it against the real pump binaries; the user's go was 'make no mistakes'. Its template_vectors.json is the golden file that bot/tests/templates_golden.rs compares the bot's bytes against. | tests; also the pre-live check of the bot's bytes |
| program docs and evidence | `program/SPEC_CORE.md`, `program/SPEC.md`, `program/TEST_REPORT.md`, `program/PARITY_2026-09-30.md` … | — | SPEC_CORE.md is the binding spec: the three instructions, the exact BUY / SELL / MIGRATED SELL transaction layouts, failure costs per code, and the test plan. SPEC.md is the long earlier reference (1,346 lines) with the bot-side material. | They are the evidence and the contract the program and the bot's transaction templates are built to, and the checklist any future upgrade must pass. | offline analysis |
| hft-amm-sell (hand exit for graduated coins) | `bin/hft-amm-sell.rs` | 144 | An operator command that sells a paused position's whole balance on PumpSwap through our program's sell_keep_amm. It reads the position from book.json, the pool, its reserves and the fee config over Helius RPC (about 8 credits), and prints the quote. | The live bot's PumpSwap exit is deliberately not built. When a held coin graduates, the bot pauses the position and this tool is how the operator gets the SOL back. | by hand (operator tool) |
| hft-quic-pin (node1 certificate pin probe) | `bin/hft-quic-pin.rs` | 31 | Opens one QUIC handshake to a relay host and prints the SHA-256 fingerprint of its certificate, which goes into `relays.<name>.cert_pin_sha256`. With --auth <pin-hex> it also tests the node1 login using NODE1_API_KEY. | node1 rotates its QUIC certificates. A stale pin in the config means the bot's node1 lane cannot connect, and node1 carried 24% of the target's winning copies. | by hand (operator tool) |
| hft-replay-join (offline replay comparison) | `bin/hft-replay-join.rs` | 594 | An offline analysis tool with three jobs. `--diff A B` compares two decisions/intents logs line by line; 0 differences is the 'replay-clean' pass. `--paired` builds the table comparing exit options per SOL with coin-clustered standard errors. The join lines up the bot's decisions and paper positions with the scorer's recorded rows and re-values them at position 1. | To prove that a shadow or replay run decides exactly what the live run did, and to compare exit options the study's way (n and SE on every figure) before anything is adopted. It is also planned for replaying the per-lead guard rule before it is ever enabled. | offline analysis |
| bot integration tests (bot/tests/) | `bot/tests/alt_cache.rs`, `bot/tests/detector.rs`, `bot/tests/detector_guards.rs`, `bot/tests/detector_route.rs` … | — | Nine integration-test files (72 tests, 3,198 lines with common/) plus real-transaction fixtures. They test: the detector on real Axiom, Padre, GMGN and pump mobile transactions (detector, detector_guards, detector_route); lookup-table handling (alt_cache); holder-reward coins; that the default shadow build contains no relay strings (no_relay_strings); that replay output is identical whatever the pace (replay); hft-replay-join's checks (replay_join); and that the bot's transaction bytes equal the SVM harness's vectors (templates_golden). | They guard the parts a unit test cannot: real on-chain bytes in the detector, and byte-for-byte agreement between the bot's transactions and the ones proven to land in the harness. | tests only |
## 4. What the live run does not need

About 2,400 of the trading binary's 20,368 lines do nothing for a live trade (roughly 12%). They fall in four groups.

| group | lines | what it is | recommendation |
|---|---|---|---|
| **dead: nothing calls it** | ≈ 740 | `classify.rs` (208, the error map of SPEC_CORE §8, never wired), `detector/mint.rs` (92, a Token-2022 extension check never wired), about 360 lines in `exit_loop.rs`, `book.rs` and `config.rs` (old sell-loop steps, save/load helpers, two CLI flags that are parsed and never read), the program-free FALLBACK sell (15), and about 65 lines of unused decoders and an old pricing function | delete, except `classify.rs`: wiring it is the better fix (section 5, design questions) |
| **runs live, nothing reads it** | ≈ 880 | the paper arms (`paper.rs` + `paper_thread.rs`, 765: ten exit variants valued at 1 and 3 SOL on every acted trigger) and the "late-default" paper entries (≈ 113). They were the shadow study's instrument | add a switch and turn them off in live: they cost one message per pump trade on the trading thread and a thread of their own |
| **shadow, record and replay only** | ≈ 700 | the replay source and `replay()` (≈ 300), the WebSocket firehose half of `streams/ws.rs` and the JSON half of `streams/wsframe.rs` (roughly 400; the pre-confirmation half stays), the shadow sender with its throw-away key and synthetic nonces (93) | keep: the replay is how a run is proven "replay-clean", and shadow is how every change is tested without SOL |
| **switched off in the shipped files** | 368 | the priority-fee rule (163) and the per-lead guard rule (205). Each runs on every buy but passes the flat values through | keep: they are the two placement levers waiting for their gate |

Inside the binary but used only by an operator tool: the PumpSwap sell builder (`templates/amm.rs`, 205), which only
`hft-amm-sell` calls. It is the only way out of a coin that graduates while held, so it stays.

## 5. What this read found

### Fixed today (DECISIONS 90; live suite 326/0, standard 301/0, clippy clean)

1. **Every price update rewrote the whole position book on the trading thread.** In a live run the LaserStream
   `curves` filter delivers every pump.fun bonding-curve update, and for any coin the bot had seen, the handler
   serialised `book.json` and `nonces.json` and queued two fsync'd writes, on the pinned thread. That could be hundreds
   of times a second, and a full writer queue blocks the thread. Shadow runs never took this path, so no shadow window
   could show it. Now the book is written only when a held position changes (`runtime/live.rs`). The trial's live runs
   carried this cost; how much of the ~40 ms send-side gap it explains is unmeasured.
2. **A LaserStream-only run could not be replayed.** Chain reads, follow-list snapshots, the start-state record and the
   leader-map records fell back only to the WebSocket recorder, which no live config starts. They were dropped without a
   count. They now go into the LaserStream file, which the replay reads by record kind (`ingest/mod.rs`).
3. **`systemctl stop` could kill the bot in the middle of its drain.** The unit's `TimeoutStopSec=200` carried an
   inline comment, which systemd rejects, so the stop timeout fell back to 90 s against a 120 s drain with a position
   open. The comment is on its own line now (`deploy/systemd/hft-bot.service`).
4. **`watch_live.sh` hid every relay rejection.** It filtered with `grep -v '"accepted"'`, and every relay-log line
   carries that key. It now shows `"accepted":false` lines.
5. **`--duration-s 0` stopped the run after one second.** The help text says 0 means "until Ctrl-C"; the code now
   agrees.

### To settle before any live run on the box

**State after the whole-system review (2026-10-04, `docs/REVIEW_2026-10-03.md`, DECISIONS 94)** — the list below is
kept as written on 2026-10-02; what became of each item:

| item below | state |
|---|---|
| no stale-nonce probe tool | **built**: `hft-bot probe-lanes` (`deploy/VPS_RUNBOOK.md` C); no live run before every lane passes it |
| the list goes stale two hours into a run | the age is now counted from the scorer's own write time (`generated_at`), so a bot started on an old file buys nothing; the scorer must still run |
| `config.burst.json` allows 1 SOL per position | **fixed**: 0.05 SOL in `config.live_tiers.json` (the live config, new) and `config.burst.json`; the size inside 0.01–0.05 is the user's |
| the cron guard protects nothing | **rewritten** (`deploy/scripts/guard.sh`: key and folders from the guarded configs, credits from an arming baseline) |
| the placeholder `shadow_seed` | unchanged: filled on the box (runbook B.1) |
| the keys file lacks the Nozomi and bloXroute names | runbook B.2 names the four keys; a run refuses without them |
| node1's tip floor | **open, the user's**: node1's page says 0.002 SOL on 2026-10-03; we tip 0.0011 |
| the end of the trial | `deploy/scripts/close_out.sh` (status, nonces, sweep; dry run by default; never run on a box) |
| design: the unwired error map | **wired** (`runtime/verdicts.rs`): template-bug codes stop the buy lane or pause the position with an alarm |
| design: measurement work before the decision; the book serialised every 10 s | measured on the laptop (the review §3.6), not moved yet |
| design: crash safety of in-flight intents | stated exactly in `bot/SPEC.md` §7.6; the start-up sweep now runs at start |
| design: the side-wallet allowance, the paper arms running live, HALT freezing deadlines, the redundant leader copy | unchanged — open |

Found by the review beyond this list: the bot decoded no Padre trade since about 2026-09-21 (fixed), two recovery
defects that would have ended a live run (fixed), `config.burst.json` refused at start (fixed), and the rest of
`docs/REVIEW_2026-10-03.md` §2.

- **There is no stale-nonce probe tool.** The plan, and my answer of earlier today, said the box's first task is a
  stale-nonce copy through every path, sent at no SOL cost, to prove each relay's wire format. No subcommand, binary or
  script in the tree sends one. A shadow run opens no relay at all. Without the tool, the first real test of Nozomi,
  bloXroute, the Jito regions and the node1 regional hosts is the first live buy. It should be built on the laptop
  before the box exists.
- **The follow list goes stale two hours into any run.** The bot counts the list's age from when it loaded the file,
  and `list.max_age_s` is 7,200. Unless the scorer runs and rewrites the list, every new buy stops after two hours.
  The list on the laptop is from 2026-09-21. The scorer must run through every bot run (your go).
- **`config.burst.json` allows 1 SOL per position** with a 0.5 SOL loss stop. The planned first live round is 0.01 to
  0.05 SOL. Lower `risk.max_sol_per_position` and fund the hot key with the trial amount only.
- **The cron guard protects nothing as written.** `deploy/scripts/guard.sh` watches the swept 2026-09-22 hot key and
  the old `out_live` / `out_probe` folders. Without `SCORER_BASE` in its env file it reads the scorer's lifetime credits
  (7.6M) and would KILL the bot within a minute against the 3M trial cap.
- **Every config still carries the placeholder `shadow_seed`.** Nothing starts until it is replaced. The
  `--init-shadow-seed` command the docs mention does not exist; section 6 gives a one-line way.
- **The runbook's keys file lacks `NOZOMI_API_KEY` and `BLOXROUTE_AUTH_HEADER`.** The burst config refuses to start
  without them, and `check-config` does not catch it.
- **node1's tip floor:** you confirmed 0.001 SOL; its public page shows 0.002 on the entry tier. Re-confirm.
- **The box's disk is destroyed when the hourly box is released**, and the hot key never leaves it. The end of the
  trial needs an order: stop the bot, sell or close every position, close the nonce accounts into the hot key, sweep
  the hot key to your address, and only then release the box. Recording runs about 1.85 GB an hour (≈ 89 GB over two
  days); decide where frames go.

### Design questions, for you to decide

- **The buy's slippage floor.** `guard_rule: tight` also switched off the side-wallet allowance of the 2026-09-22
  trial. The trial's A/B probes found the plain floor rejects fills behind the lead's own side wallets, which the study
  counts as position 1. The per-lead rule that restores it waits for its archive replay.
- **The program's error codes are not acted on.** `classify.rs` was never wired. A failed buy copy just marks the intent
  dead; codes the spec says must stop the buy lane with an alarm (frozen account, template bug) are re-sent until the
  failed-fee cap trips. Wire it, or decide it is not needed and delete it.
- **More work on the trading thread before each decision:** the lookup-table truth check, drift bookkeeping, the
  tier-2 cross-check and the trigger row's JSON all run before the decision; at an hour roll with an alarm, a decode
  kit of up to 1 MB is written synchronously. Moving them after the decision is cheap. The whole book is also
  serialised every 10 s on that thread, and the set of used seeds is never pruned.
- **Crash safety:** the pre-send journal line is queued, not fsynced, and in-flight live intents are not saved. A buy
  that landed during a crash is found by the orphan sweep within 60 s and sold.
- **HALT freezes more than sells:** buy deadlines, RECLAIM and sell-status polls stop too.
- **The leader-region copy is nearly redundant** now that all seven Sender regions get a fixed copy; it is the first
  candidate when the burst is pruned after the first measured round.

## 6. Running the bot by hand on the VPS

Checked command by command against `main.rs`'s command line, `Cargo.toml`, the runbook, the scripts and the systemd
units. Every systemd unit and live config is written for a user called `hft` with the tree at `/home/hft/HFT_system`;
create that user or edit the paths. Always start the bot from `~/HFT_system`: every config path is relative to it, and
the keys are read from `./.env`, then `scorer/.env`.

**Steps that spend SOL or need your go are marked ⚠.**

**1. Log in and set up the machine.** On the laptop, add `Host hft-fra` (the box's IP, the login user, `IdentityFile
~/.ssh/hft_fra_ed25519`) to `~/.ssh/config`. On the box: create `hft`, turn off root and password login, firewall on,
UTC with chrony, raised file limits for `hft`.

```bash
ssh hft-fra
sudo adduser hft && sudo usermod -aG sudo hft
sudo apt install -y build-essential clang cmake protobuf-compiler tmux python3
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sh -c "$(curl -sSfL https://release.anza.xyz/stable/install)"
source ~/.cargo/env; export PATH=$HOME/.local/share/solana/install/active_release/bin:$PATH
```

**2. Put the code there.** GitHub does not have the current work: about 40 files are uncommitted. Either you say
"push" and the box clones both repositories (the scorer at `~/HFT_system/scorer`), or the laptop copies the source:

```bash
# on the laptop
rsync -a --exclude target/ --exclude 'bot/out*/' --exclude 'bot/logs*/' --exclude .env \
      --exclude study_archive --exclude target_wallet --exclude scorer ~/HFT_system/ hft-fra:HFT_system/
rsync -a --exclude target/ --exclude out/ --exclude .env ~/pump_scorer/ hft-fra:HFT_system/scorer/
# the program tests need the deployed program's bytes, which the excludes skip
rsync -a ~/HFT_system/program/target/deploy/pump_copy_executor.so hft-fra:HFT_system/program/target/deploy/
```

On the box, `sha256sum program/target/deploy/pump_copy_executor.so` must start `06e7cd8712c64cfcf8c7aef0`.

**3. Build and test.** Both features are needed: `live` links the relay client, `laserstream` the only feed the burst
config uses. Without `laserstream` the bot starts with no feed at all and only prints a warning.

```bash
cd ~/HFT_system/bot && nice -n 10 cargo build --release --features laserstream,live
cargo test --features laserstream,live --lib && cargo test --features laserstream --tests
cd ~/HFT_system/scorer && nice -n 10 cargo build --release
```

This builds `bot/target/release/hft-bot`, `hft-quic-pin`, `hft-amm-sell` and `hft-replay-join`.

**4. The keys file.** You type the values on the box; never through the chat.

```bash
cd ~/HFT_system && umask 077 && nano .env
# HELIUS_API_KEY=…  NODE1_API_KEY=…  NOZOMI_API_KEY=…  BLOXROUTE_AUTH_HEADER=…   (one per line)
chmod 600 .env && grep -c = .env        # prints 4
```

`scorer/.env` holds the scorer's own Helius key (the Developer plan key).

**5. The hot key, made on the box.** `--silent` keeps the recovery phrase off the screen and out of tmux's scrollback.

```bash
mkdir -p ~/.config/hft/keys && chmod 700 ~/.config/hft/keys
solana-keygen new --no-bip39-passphrase --silent -o ~/.config/hft/keys/hot.json && chmod 600 ~/.config/hft/keys/hot.json
solana-keygen pubkey ~/.config/hft/keys/hot.json
```

⚠ Fund it with the trial amount only.

**6. ⚠ The durable-nonce accounts** (about 0.0011 SOL each). The dry run prints the plan; `--yes` creates them.

```bash
deploy/scripts/create_nonces.sh 8
deploy/scripts/create_nonces.sh 8 --yes
cat ~/.config/hft/keys/nonces/pool.json      # paste the list into keys.nonce_pool of bot/config.burst.json
```

**7. The shadow seed.** Every config carries a placeholder and nothing starts until it is replaced:

```bash
python3 -c "import secrets; print(secrets.token_hex(32))"   # into keys.shadow_seed of every config you use
```

**8. The isolated core for the trading thread.** Add `isolcpus=7 nohz_full=7 rcu_nocbs=7` to the kernel command line
(GRUB), reboot, check `cat /proc/cmdline`. On the EPYC, leave core 7's hyperthread sibling idle too. The bot pins to
core 7 and refuses to start if pinning fails, but it cannot tell whether the core is isolated.

**9. The leader-region map (daily timer).**

```bash
mkdir -p ~/HFT_system/bot/out_burst ~/HFT_system/bot/logs_burst
sudo cp deploy/systemd/hft-leader-regions.{service,timer} /etc/systemd/system/ && sudo systemctl daemon-reload
sudo systemctl enable --now hft-leader-regions.timer && sudo systemctl start hft-leader-regions.service
ls -l bot/out_burst/leader_regions.json
```

**10. ⚠ The scorer** (your go; it has been stopped since 2026-09-22). It must run through every bot run, or new buys
stop two hours in (section 5).

```bash
mkdir -p scorer/logs_v1 scorer/out_v1/rows scorer/prices          # gitignored: absent on a fresh clone, and the unit fails 209/STDOUT without them
solana-keygen pubkey ~/.config/hft/keys/hot.json > ~/.config/hft/keys/hot.pubkey   # the unit's --exclude-wallet-file (our fills are never a leader's inflow)
sudo cp deploy/systemd/hft-prices.service deploy/systemd/hft-scorer.service /etc/systemd/system/ && sudo systemctl daemon-reload
sudo systemctl start hft-prices hft-scorer
python3 -c "import json;print(json.load(open('scorer/out_v1/follow_list.json'))['generated_at'])"
```

**11. node1's certificate pins.** node1 rotates its certificates; a stale pin silently kills every node1 copy (the
bot starts anyway and the failures show only in the relay log).

```bash
for h in fra ams lon ny fra2; do bot/target/release/hft-quic-pin $h.node1.me:16666; done
# compare each fingerprint with relays.node1_<host>.cert_pin_sha256 in bot/config.burst.json; edit on a mismatch
bot/target/release/hft-quic-pin fra.node1.me:16666 --auth <pin-hex>     # tests the login
```

**12. Check the live config.**

```bash
bot/target/release/hft-bot check-config bot/config.live_tiers.json     # 2026-10-04: the live config (35 paths + the three feeds)
```

It ends with `OK … (shadow=false, live_feature=true …)` or names what is missing: the relays against the engine, every
send kind against each relay's published minimum, the list's age, the leader map's age, the hot core's isolation, any
KILL / HALT file. It does not check the four keys. (`bot/config.burst.json` is the same send with LaserStream alone.)

**13. The shadow copy.** "The same config with `mode.shadow: true`" is refused: a shadow config must have no hot key
and no nonce accounts.

Since 2026-10-04 the copy ships: `bot/config.shadow_live_tiers.json` is the live config's twin (a test pins that the
two differ only in mode, keys and folders). Fill its `keys.shadow_seed`, then:

```bash
bot/target/release/hft-bot check-config bot/config.shadow_live_tiers.json
```

**14. The shadow run, in tmux** (sends nothing; costs LaserStream credits, about 37–47k an hour).

```bash
tmux new -s bot
cd ~/HFT_system && mkdir -p bot/logs_shadow_live_tiers
bot/target/release/hft-bot --config bot/config.shadow_live_tiers.json run --duration-s 7200 \
    --out bot/out_shadow_live_tiers/shadow_1 > bot/logs_shadow_live_tiers/shadow_1.log 2>&1
# second pane: Ctrl-b %   then
tail -f bot/logs_shadow_live_tiers/shadow_1.log
```

`--config` goes before `run`. Send the output to a file, not through `| tee`: Ctrl-C would kill tee while the bot
drains. Look at the start line `engine … keys_missing 0`, the status line every 60 s (`grep status`), and
`bot/out_shadow_live_tiers/shadow_1/intents_*.jsonl` (one copy line per burst path), and in `counters.json` the in-box
times `in_box_first_us_hist` / `in_box_last_us_hist` (trigger received to the first and the last copy handed off). Stop with Ctrl-C. Then run the program
harness on the run's own transactions:

```bash
cd ~/HFT_system/program/svm-tests && HFT_SYNC_INTENTS=$HOME/HFT_system/bot/out_shadow_live_tiers/shadow_1/intents_<stamp>.jsonl \
    nice -n 10 cargo test --features e2e --test sync -- --test-threads=1
```

**15. Before any live start** (rewritten 2026-10-04; `deploy/VPS_RUNBOOK.md` sections A.6, B and C). The size and
spend gates are already in `bot/config.live_tiers.json` (0.05 SOL a position — the user's to change inside 0.01–0.05).
Arm the cron guard (`bot/.guard.env` with `GUARD_CONFIGS`, `MIN_BALANCE_SOL`, `MAX_CREDITS`; `guard.sh --arm`; the cron
line). Run the stale-nonce probe through every lane and read its rows — no live run before every lane has passed it:

```bash
bot/target/release/hft-bot --config bot/config.live_tiers.json probe-lanes --mint <a live pump mint>          # plan + safety checks, sends nothing
bot/target/release/hft-bot --config bot/config.live_tiers.json probe-lanes --mint <a live pump mint> --envelopes legacy,v1 --yes
```

**16. ⚠ The live run** (your go). `mode.shadow: false`, a hot key and 2–8 nonce accounts make it live.

```bash
cat bot/out_live_tiers/KILL 2>/dev/null     # a live run refuses to start while it exists; remove it only if it says 'drain: signal' or 'drain: duration reached'
bot/target/release/hft-bot check-config bot/config.live_tiers.json
bot/target/release/hft-bot --config bot/config.live_tiers.json run --duration-s 21600 \
    --out bot/out_live_tiers/run_A > bot/logs_live_tiers/run_A.log 2>&1
```

At start it prints `LIVE: hot key …`, `live: N nonce accounts installed …` and `relay client: N lanes live …`.

**17. Watch and stop.**

```bash
deploy/scripts/watch_live.sh bot/out_live_tiers                    # landings, sales, failed copies, relay rejections
grep '"accepted":false' bot/out_live_tiers/run_A/relay_log_*.jsonl | tail
python3 bot/scripts/analysis/landing_report.py bot/out_live_tiers/run_A --rung L1
touch bot/out_live_tiers/KILL      # no new buys, sells continue
touch bot/out_live_tiers/HALT      # nothing moves (deadlines and RECLAIM stop too)
```

Ctrl-C (or `sudo systemctl stop hft-bot`) starts an orderly stop that sells open positions for up to 120 s. The KILL
and HALT files live in `paths.out_dir` (`bot/out_live_tiers`), not in the run folder. If a coin graduates while held, the
bot pauses the position and alarms; ⚠ `bot/target/release/hft-amm-sell bot/config.live_tiers.json <position_id>` shows the
quote, and the same command with `--yes` sends the sale.

**18. ⚠ Before releasing the hourly box.** Stop the bot and let it drain; confirm no open position in
`bot/out_burst/book.json`; close the nonce accounts into the hot key; sweep the hot key to your address; copy the run
folders off the box. Releasing the box destroys its disk and the hot key with it.

The systemd form of steps 14 and 16: write `HFT_BOT_CONFIG`, `HFT_BOT_DURATION_S` and `HFT_BOT_OUT` into
`bot/.run.env` (template `deploy/systemd/run.env.example`), copy `deploy/systemd/hft-bot.service` to
`/etc/systemd/system/`, `sudo systemctl daemon-reload && sudo systemctl start hft-bot`, and follow it with
`journalctl -u hft-bot -f`.

## 7. The monitor (TUI)

**Status: not built**, by plan: it comes after the live test passes. `tui/` holds only a README.

**What already exists in the bot:** the feed the TUI will read. Every `hft-bot run`, shadow or live, serves
`<paths.out_dir>/hft-bot.sock` (for the burst config, `bot/out_burst/hft-bot.sock`): newline JSON, one event per line,
through a bounded queue of 8,192 that drops rather than waits, so a slow or absent monitor can never slow the bot. The
events are Hello, Status (every 60 s), Trigger, Intent, Position, Alarm, Error and Dropped. You can watch it today with
`socat - UNIX-CONNECT:bot/out_burst/hft-bot.sock`. The brakes stay the KILL / HALT files; the TUI only views.

(2026-10-04: the review checked the console's specification against the bot — `docs/REVIEW_2026-10-03.md` §6; the landing event
belongs in `runtime/live.rs`, where the landing is known, not in the relay runtime.)

**What the live trades screen still lacks:** a landing event (which relay won, slots behind the lead, buyers ahead,
trigger-to-landed milliseconds) and per-position P&L. Today those exist only in `live_<stamp>.jsonl` and
`relay_log_<stamp>.jsonl`, because the relay runtime is started without the metrics channel. Also: the Status event has
no LaserStream statistics, its slot age is always 0 and its tips are always 0, and only one client can connect at a
time.

**What building it takes** (an estimate): about 100–200 lines in the bot (a landing event, the metrics channel passed
to the relay runtime, a schema bump), and a small new crate of about 800–1,500 lines with ratatui: a reconnecting
socket reader and eight panels (streams, list, triggers, positions, landing per relay, costs, P&L, errors), tested on a
recorded run. It does not block the live test.

## 8. The folders

| folder | size | what it is | needed on the live box |
|---|---|---|---|
| `bot/` | 11G | The off-chain trading bot: one Rust crate (hft-bot) plus its configs, engine files, scripts, notes, laptop logs and old run outputs. It sees a listed wallet's or creator's buy, decides, builds and signs the copy, sends it through the relays, books the fill from the chain and runs the exits. | yes |
| `bot/src` | 2.1M | The bot's source. The hft-bot binary is main.rs plus the library: the detector, decision, templates, landing, relays, streams, book, exits, risk and metrics. | yes |
| `bot/src/bin` | 769 shipping lines | Three small extra programs. hft-replay-join is the archive replay and diff tool (SPEC §10.12). hft-amm-sell sells by hand a position whose curve graduated to PumpSwap (runbook §10). hft-quic-pin re-probes node1's QUIC certificate pin and login. | yes |
| `bot/engine` | 892K | The study's rules as JSON (FINAL_MATH_ENGINE_*.json). Every number that moves money comes from here: entry, exits, fees, guard, the burst table. | yes |
| `bot/config*.json` | about 140K | Eleven run configs. config.burst.json is the live burst config for the next run (35 paths, out dir bot/out_burst). The others are the 2026-09-21/22 trial ladder (feeds, probe, probe_L2, probe_preconf, live, live_preconf, preconf_ab), the laptop shadow config (config.json, mode 600, holds the shadow seed), replay, and example. | yes |
| `bot/scripts` | 800K | Scripts around the bot. ops/leader_regions.py is run daily by hft-leader-regions.timer and maps slot leaders to Sender regions. analysis/ holds about 30 Python scripts that produced the decisions, including landing_report.py, the operator's report on a run. The top level has the Phase-2 operator scripts (record10.sh, shadow1h.sh, shadow24h.sh, replay_diff.sh) and extract_terminal_frames.py. | yes |
| `bot/facts` | 412K | Fourteen fact sheets the bot spec was written from: streams, templates, terminals, exits, runtime and safety, lookup tables, scorer changes, and others. | no |
| `bot/plan_2026-09-30` | 100K | The three plans for step 3 (S1 feeds and decision thread, S2 send path, S3 transaction, guard and parity) and the loaded-data-size measurement. | no |
| `bot/archive` | 60K | Retired bot files: two config.json backups from before the trial, the node1 Tx Stream A/B config (it no longer loads) and its 200-account lists. | no |
| `bot/data` | 1.5M | follow_list.json: a copy of the 2026-09-16 archive follow list. | to build and test |
| `bot/tests` | 488K | Integration tests: detector, routes, guards, ALT cache, replay, replay-join and golden template vectors, with fixtures (verified terminal layouts, sample frames). | to build and test |
| `bot/logs` | 4.0M | 284 build, test and clippy logs from the laptop sessions (2026-09-19 to 10-02), plus the hft-bot daily logs of the laptop shadow runs. | no |
| `bot/out` | 8.6G | Laptop run outputs from 2026-09-19 to 09-21: recordings (raw .hftf.gz frames), shadow runs, replay proofs, the step-4 SVM sync runs, and bot/out/analysis (results of the analysis scripts). Also the laptop shadow config's state files at the root (book.json, nonces.json, meter.json, config_effective.json, .hft-bot.lock). | no |
| `bot/out/analysis` | 69M | Results of bot/scripts/analysis: next-slot fill, tail landing, slippage, target fill position, lane-C paired arms, run24h paired table, decode-gap reviews and refutations, loaded-data cache. | no |
| `bot/out/shadow_ext_20260920T164058Z` | 4.9G | The 40-hour shadow extension of 2026-09-20/21: 4.8G of raw frames, plus decisions, triggers, intents, paper positions and decode kits. | no |
| `bot/out/shadow24h_20260920T084331Z` | 2.6G | Leg 1 of the 24-hour shadow run (7h56m): 2.5G of raw frames plus the jsonl logs. | no |
| `bot/out/rec10_20260919T084649Z` | 477M | The first 10-minute live recording (one ws_*.hftf.gz) and its three replays. | no |
| `bot/out/shadow1h_20260919T114452Z` | 328M | The first 1-hour shadow run (frames plus logs). | no |
| `bot/out/{proof2_*, replayproof_*, shadow_sigterm_*, shadow_lanec_bug_*, shadow_nonceleak_*, detfix_*, alt_rec10, step4_*}` | about 300M together | Short debug and proof runs from 2026-09-19: replay-clean proofs, bug captures, detector-fix replays and the step-4 SVM sync inputs. | no |
| `bot/bot` | 12K | Two empty folders (logs/, out/) created 2026-09-19 07:56Z by a bot run started from inside bot/ instead of the repo root. The repo-relative paths bot/out and bot/logs then resolved to bot/bot/out and bot/bot/logs. | no |
| `bot/target` | 2.2G | The laptop's cargo build output (debug 1.5G, release 684M). | to build and test |
| `program/` | 1.2G | The on-chain executor (pinocchio, crate pump_copy_executor). guard checks the deadline and the tracked wallet before our buy; sell_keep and sell_keep_amm sell on the curve or on PumpSwap, reading our balance on chain. Deployed as 3yNH6Tcw... at slot 449,216,440. | to build and test |
| `program/src` | 72K | The executor's code: lib (dispatch), guard, sell_keep, sell_keep_amm, token reads and error codes. | to build and test |
| `program/svm-tests` | 1.1G | The Mollusk/LiteSVM harness. It runs the real ELF against real mainnet program binaries and account dumps, checks compute units, end-to-end buys and sells, and the sync of the bot's intents with the program. | to build and test |
| `program/fixtures` | 23M | Mainnet account dumps (curves, AMM pools, holder accounts), the six real mainnet ELFs (pump, PumpSwap, fee, token, token-2022, ATA) and the scripts that dumped them. | to build and test |
| `program/facts` | 840K | Reference sheets the program spec was written from: pump IDLs, PumpSwap SDK excerpts, the pinocchio API, token layouts, runtime rules, harness notes. | no |
| `program/target` | 63M | Program build output. target/deploy holds the built ELF (pump_copy_executor.so, 11,736 B, the deployed bytes per the runbook) and a program keypair file. The rest is debug and sbpf build cache. | to build and test |
| `deploy/` | 88K | Box operations. VPS_RUNBOOK.md; systemd units (hft-bot = one bounded run per bot/.run.env, hft-scorer, hft-prices, hft-leader-regions service+timer); scripts (create_nonces.sh, deploy_program.sh, guard.sh = minute cron that writes KILL on low balance or credit overrun, import_base58_key.py, watch_live.sh, lib.sh). | yes |
| `docs/` | 2.3M | Design, reports and the project's memory: DECISIONS (1-89), STATUS_LOG, NEXT_SESSION, PLACEMENT_LEVERS, TRIAL_REPORT, TARGET_WALLET, LANDING_TEST_CRITERION, RELAY_FACTS, GLOSSARY, and three partly stale design docs. | no |
| `docs/archive` | 172K | Ten documents superseded on 2026-09-27, kept byte-identical so old file:line citations still resolve. | no |
| `docs/helius_support` | 1.7M | The 2026-09-29 reply to Helius support: the letter, vendor facts, refutations, verification, matched chain examples, hot-key signatures, tip accounts, the trial slot-leader split, and leader-map caches. | no |
| `research/` | 1.3G | The research archive: the reverse engineering of the target wallet (ANALYSIS_REPORT.md, verified/target_system.json), the signal studies, the five-day study and its results (study_final/results/FINAL_MATH_ENGINE.*), the target census, LaunchLab and custom pairs, recovered sessions. | no |
| `scorer -> ~/pump_scorer` | 9.5G | The wallet scorer, its own git repo (mdghlas/pump_scorer). It streams pump.fun, scores wallets and creators, and writes follow_list.json, the only list the bot follows. | yes |
| `study_archive -> ~/study_archive/day5_2026-09-16` | 2.3G | The five-day recording the study used: rows/ and state/ (read-only, with sha256 lists), the stop report and the integrity check. | no |
| `target_wallet -> ~/target_wallet_live` | 555M | The target wallet's decoded transactions (target_bodies 497M, target_watch 59M, analysis). Pollers stopped 2026-09-22 (STOP files). | no |
| `tui/` | 8K | The monitor: only a README, not built. The plan is a separate ratatui process reading the bot's lossy Unix socket, built if the live test passes. | no |
| `CLAUDE.md, README.md` | 16K | The project's state, map and rules (CLAUDE.md), and the GitHub front page (README.md). | no |
| `.git` | 28M | The repository: 794 tracked files (bot 203, program 85, research 452, docs 37, deploy 13). | yes |

**What can go, and what must not.** Safe to delete on the laptop (all rebuildable): `bot/target` (2.2 GB), `program/svm-tests/target` (1.1 GB), `scorer/target` (2.3 GB), the program's `target/debug`, `target/release` and `target/sbpf-solana-solana` (≈ 64 MB; never `cargo clean` the program, which would also delete `target/deploy` with the deployed bytes and a key file), the empty `bot/bot/` (left by a run started inside `bot/`), the `__pycache__` folders, two uncited proof runs in `bot/out` (≈ 120 MB) and the RPC caches of the Helius letter (1 MB). That frees about 5.8 GB. **Move off the laptop rather than delete:** the raw frames of the two long shadow runs (`bot/out/shadow_ext_*/frames` 4.8 GB, `bot/out/shadow24h_*/frames` 2.5 GB): they are the only bot-format recordings of those windows, and the docs cite the logs beside them. **Keep:** `bot/out/analysis` (DECISIONS cites its result files, and since `bot/out` is not in git they exist only on this laptop — the ≈ 2 MB of results should be committed or moved under `docs/`), the first recording and first shadow hour, the bug captures, `program/target/deploy`, everything under `research/` (project rule), and the scorer's outputs (its resume checkpoint and the follow list). Nothing was deleted today.

Docs, by status (CLAUDE.md §0 names the current ones):

- **current:** `CLAUDE.md` (The current state, the map of the tree, the rules); `docs/NEXT_SESSION.md` (The queued work: new server, two-day trial plan, relay endpoints, steps 1-5 (step 3 built, step 4 next)); `docs/PLACEMENT_LEVERS.md` (Why our copies land late, how the target wins contested slots, the ranked levers); `docs/TRIAL_REPORT_2026-09-22.md` (The two-day live trial's numbers and verdict (position-1 fill pays, but only 7-13% of guarded sends reached it)); `docs/DECISIONS.md` (Every decision, numbered 1-89, with its reason; the newest wins); `docs/STATUS_LOG.md` (The dated history of milestones (latest: 2026-10-02 relay loop)); `docs/TARGET_WALLET.md` (The dossier on the reversed target wallet); `docs/LANDING_TEST_CRITERION.md` (The signed pass criterion of the 2026-09-22 landing trial); `docs/RELAY_FACTS.md` (What each sending relay publishes (Nozomi, bloXroute and others), with fetch dates); `docs/GLOSSARY.md` (Plain-word terms (slot, leader, shred, nonce, bundle, guard...)); `docs/helius_support/VENDOR_FACTS_2026-09-29.md` (Helius vendor and protocol facts with exact quotes); `docs/helius_support/trial_slot_leaders.md (+ .json)` (The trial's 252 buy copies split by the slot leader's region); `bot/SPEC.md` (The bot's binding specification (130 KB)); `bot/BUILD_LOG.md` (The bot's dated build log (368 KB), newest last); `bot/facts/*.md (14 sheets)` (Fact sheets behind the spec: streams, templates, terminals, exits, runtime and safety, ALTs, scorer changes, trigger funnel..); `bot/scripts/analysis/README.md` (Which analysis script established which decision; results in bot/out/analysis); `program/SPEC_CORE.md` (The binding program spec); `program/TEST_REPORT.md` (The program's test plan and results (Mollusk, LiteSVM)); `program/PARITY_2026-09-30.md` (Our executor against the target's router); `tui/README.md` (The monitor's intent: a separate process on the bot's lossy Unix socket).
- **partly stale:** `README.md` (Repository front page and reading order; status line dated 2026-09-27, before step 3 was built); `docs/ARCHITECTURE.md` (Four processes and three crates); `docs/STREAMS_AND_LATENCY.md` (The three tiers of sight and latency); `docs/PROGRAM_AND_BOT_DESIGN.md` (The 2026-09-17 Phase 1/2 design); `bot/README.md` (The bot's stages and commands); `program/SPEC.md` (The long reference (154 KB)); `program/README.md` (The three opcodes in a table); `deploy/VPS_RUNBOOK.md` (Box runbook).
- **history:** `docs/archive/README.md` (Index of the archived documents and what to read instead); `docs/archive/CLAUDE_until_2026-09-27.md` (The full earlier CLAUDE.md); `docs/archive/START_PROMPT.md` (First message of the build session, 2026-09-16); `docs/archive/HANDOFF_2026-09-22.md` (The story to the end of the live trial); `docs/archive/OPUS_WINDOW_AUDIT.md` (Audit of the 2026-09-19 to 09-21 work window); `docs/archive/PHASE_AUDIT.md` (Phase audit of 2026-09-19); `docs/archive/PHASE2_START_HERE.md` (The phase-2 resume page); `docs/archive/ROAD_TO_LIVE.md` (The 2026-09-19 inventory of work to a live system); `docs/archive/BUILD_PLAN.md` (The phase order written 2026-09-16); `docs/archive/STUDY_TO_ENGINE.md` (What the study had to decide, written before it ran); `docs/helius_support/REPLY_TO_HELIUS_2026-09-29.md` (The letter sent to Helius support); `docs/helius_support/REFUTATIONS_2026-09-29.md` (Three refuters' checks of the pipeline statement used in the letter); `docs/helius_support/VERIFICATION_2026-09-29.md` (Six-lens verification of draft 2 of the letter); `docs/helius_support/SESSION_LOG.md` (Progress log of the Helius-reply session); `docs/helius_support/examples_2026-09-29.md (+ .json, _for_helius.md, examples_table_for_letter.md)` (Matched trigger/copy examples rebuilt from the chain for the letter); `docs/helius_support/hotkey_signatures.json, tip_accounts.json, v1_transaction_config_sample.json, leader_map/*.json` (Evidence data and caches behind the letter and the leader split); `docs/helius_support/chain_examples_*cache.json, chain_examples_rpc_log.json` (Gitignored RPC caches of the examples rebuild (re-fetchable)); `bot/PHASE2_PLAN.md` (The Phase-2 shadow-bot plan of 2026-09-19); `bot/EXIT_CRITERION.md` (The Phase-2 exit criterion declared before the 24-hour shadow run); `bot/plan_2026-09-30/S1, S2, S3 *.md` (The step-3 plans, now built (DECISIONS 75-82). loaded_data_size.md is still cited as the loaded-data measurement); `bot/archive/README.md` (Index of the archived bot configs and node1 Tx Stream files); `program/BUILD_LOG.md` (Phase-1 program build log); `program/review_*.md (4 files)` (Hostile reviews of the spec bytes, the code and security, 2026-09-17).

## 9. Is it too much?

Not for the code. The live system is small: the 20,368-line trading binary, one engine file, one config and its shadow copy, `deploy/`, two scripts (`bot/scripts/ops/leader_regions.py`, `bot/scripts/analysis/landing_report.py`) and the scorer that writes the follow list. A clone of the repository is about 26 MB. What makes the tree heavy is disk and paper: about 26 GB on the laptop counting the linked folders (old raw recordings, build output, scorer outputs, the study archive), a 368 KB build log, 90 decisions, two long specs, eleven configs where the next run uses one, and six near-identical engine files that make it easy to start a run on the wrong pair. I work from CLAUDE.md, `docs/NEXT_SESSION.md` and this map, and read the rest only when a question needs it.
