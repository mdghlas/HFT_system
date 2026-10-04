# The shred tier — a second trigger feed for the leaders pre-confirmations do not cover

2026-10-03, DECISIONS 91. Built and tested on the laptop; nothing here has run on a box, and the raw-shred half has
never seen a Helius datagram (no seat is bought). Tags as in `CLAUDE.md`: **[measured]** with the file, **[doc]** = a
vendor's or a source tree's own statement, **[design]**, **[pending]**.

**The two things to know first.** (1) A transaction read from a shred carries **no outcome** — it may have failed —
so by default a shred copy is *measured* and the decision is made on the first copy whose outcome is known (§3). In
one 110-second test a single listed wallet sent 3,209 buys that never landed; acted on blind, each would have been a
trigger. (2) **No latency gain is established yet.** From the laptop the decoded shred feed was between 1.4 ms behind
and 9.7 ms ahead of the processed WebSocket at the median, depending on the connection (§7). What the tier gives for
certain is a sighting on every leader; what it is worth in milliseconds is the first measurement at the box.

## 0. In one picture

```
 tier 1  Helius pre-confirmations   WebSocket   leaders with ~50% of stake    carries the outcome     10 credits a message
 tier 2  shreds                      every leader, NO outcome
         a) raw Shred Delivery       UDP → our deshredder                      $1,000 a month per IP, no credits
         b) Helius-decoded shreds    WebSocket (`preprocessedSubscribe`)       0.1 credit a message, any paid plan
 tier 3  LaserStream (processed)     gRPC        every leader, with events     the backbone: state, fills, confirmations
                                                                                and the trigger of last resort

 every feed ──► its own thread and its own bounded queue ──► one decision thread
                                                             ONE decision per signature, on the first copy
                                                             whose outcome is known; every other copy is
                                                             logged with how far ahead or behind it was
```

Words used below. A **leader** is the validator producing the current slot (≈ 267 ms). A **shred** is one UDP-sized
piece (1,203 or 1,228 bytes) of the block the leader is producing; leaders send blocks to the network as shreds while
they are still building them. **Deshredding** is putting the pieces back together and reading the transactions out.
An **erasure set** is 32 data shreds plus 32 repair ("coding") shreds: any 32 of the 64 rebuild the set. The
**backbone** is the feed that carries what actually happened on chain (events, balances, our own fills).

## 1. Why

Helius, pre-confirmations overview [doc, `bot/facts/helius_docs_2026-10-03/pre-confirmations_overview.md`]:
"Preconfirmations are only available for transactions scheduled by validators that forward their stream to Helius or
run a BAM-compatible client … the stream is **not continuous** … During slots whose leader is covered by neither
source, you'll receive no preconfirmation messages for that slot … fall back to other signals such as LaserStream or
Shred Delivery when you need continuous coverage."

`getPreConfCoverage` answered **49.55% of network stake** on 2026-10-03 11:02Z [measured, one call]. In the trial the
pre-confirmation feed delivered first on 10.6% of listed-wallet triggers without BAM and 44–69% with BAM [measured,
DECISIONS 70]. So on about half of all slots the first sight of a lead's buy was the processed backbone.

The user's instruction (2026-10-03): pre-confirmations first, shreds for the uncovered slots, LaserStream for
bonding-curve updates and confirmations. This reverses the 2026-09-22 choice not to build a shred client.

## 2. Each feed's job

| feed | what it is for | what it is NOT used for |
|---|---|---|
| pre-confirmation (`streams.preconf`) | the earliest trigger on covered leaders; carries success / failed / unknown, and only "success" is taken | state, fills, the slot boundary |
| raw shreds (`streams.shreds`) | a sighting of a listed wallet's transaction on every leader, as early as the leader's own shreds reach us | the same; it has no outcome, so by default it does not decide (§3) |
| decoded shreds (`streams.preprocessed`) | the same tier without a seat or a UDP port; later than raw by Helius's decode and a WebSocket hop | the same |
| LaserStream (`streams.laserstream`) | pump events, bonding-curve accounts, our own transactions, nonces, block meta, confirmations, the slot boundary — and the trigger when nothing earlier showed it | — |

"Backfill" is built as a **race, not a switch** [design]: tiers 1 and 2 run all the time and every copy is timed
against the others. Reasons: Helius publishes coverage by stake and region, not per leader or per slot, so there is
nothing to switch on; a covered leader's pre-confirmation can still fail to arrive; a raw seat costs the same whether
it is read on half the slots or all of them; and on covered slots the shred copy measures the pre-confirmation's lead
for free (every later copy's row carries `feed_lead_ns`).

## 3. How the feeds work together

**No duplicates.** Every copy of a transaction, whatever feed, reaches the same detector, and a signature is decided
once (`ingest/mod.rs` `seen_triggers`, DECISIONS 75). Every other copy is a row in the trigger log with the feed it
came on and `feed_lead_ns` — how far it was from the first copy. One buy can produce one intent, never two.

**The outcome rule** [design, DECISIONS 91(m)]. The copy that decides is one whose transaction is known to have
succeeded: a pre-confirmation with status "success" (status "failed" and "unknown" frames were already dropped), or
the backbone's copy (it carries successful transactions only). A shred copy has no outcome, so:

| `streams.act_without_outcome` | what a shred copy does |
|---|---|
| `false` — the default (until 2026-10-04 the only value a config that sends accepted; the live config now sets all four cells `true`, DECISIONS 98). The same holds for a pre-confirmation with status 2, "unknown" — every BAM frame, by Helius's page today (in the trial every frame reported success; DECISIONS 91(q), (t)) | it is a `sighting` row: decoded, timed, never decided. The first copy with an outcome decides, exactly as before the tier existed, and its row says which feed had sighted it and how long before. A sighting the backbone has not shown 16 slots later is an `unconfirmed` row: a false trigger the bot did not act on |
| `true` — the live config and its shadow twin since 2026-10-04 (DECISIONS 98) | the shred copy decides at once, with two limits per lead: one unconfirmed trigger at a time (`lead_pending`), and after a trigger the backbone never confirmed the lead's shred copies are held for `unconfirmed_suspend_slots` (2,250 ≈ 10 minutes, `lead_suspended`); held copies are decided by their copy with an outcome |

Why the default is "measure" [measured, `bot/facts/feed_lead_2026-10-03/RESULTS.md` §4]: of the pump transactions
the decoded feed showed, 62–68% were not successful ones; with the list filter on, 94–99% of the feed was one bot's
failing transactions; and in one run a listed wallet sent 3,209 direct 4-SOL buys of one coin in 110 seconds, none of
which reached the backbone. The study's lane-W edge is measured on lead buys that landed. A failed buy is not one of
its triggers, and the on-chain guard (`tracked_min = 1`, "their buy landed and they have not sold") does not cover the
case where the lead already holds the coin. Whether to act on a shred copy in a run that sends is the user's decision,
on the shadow numbers: `sightings_first_*` (how often the tier was first), `feed_lead` (by how much),
`sightings_unconfirmed` (how many were false).

**No feed blocks another.** Each WebSocket feed has its own one-thread runtime; the raw-shred receiver is its own OS
thread (optionally pinned to its own core, never `ops.hot_core`); each feed writes into its own bounded queue with
`try_send` — a full queue drops and counts, it never waits; the decision thread polls all queues without blocking
(`MergedLive`). A burst on one feed cannot delay a frame on another.

**Trigger feeds and the backbone are different kinds of feed** (`StreamId::is_trigger_only` / `is_backbone`). Three
defects that came from treating them alike were found and fixed here:

| before | now |
|---|---|
| a trigger feed's frame for a new slot moved the slot boundary, so exits were evaluated on a partial slot (the "one slot late" note in the runbook's §10) | only the backbone moves the boundary (`clock.rs` `observe`) |
| a gap on a trigger feed voided the observation windows of every open position | a trigger feed's gap is counted (`trigger_feed_gaps`); only a backbone gap voids windows |
| the stall watchdog counted any feed's frames as life, so a dead backbone behind a lively trigger feed went unnoticed | the watchdog watches backbone feeds only |

## 4. The filters — only what the bot acts on

The bot acts on two things: a listed wallet's pump **buy** (lane W) and a listed creator's **launch** (lane C). Exits
are by time (sell at the end of the next slot, or after five), never on the lead's sell, so a sell is of no use on a
trigger feed. Every other transaction a feed delivers is billed and then thrown away. Helius filters cannot read an
instruction, but they can require an account, and pump has one for each: `global_volume_accumulator` is in every
bonding-curve buy and in no sell (`pump_buy`); `mint_authority` is in every launch and in no trade (`pump_create`).
Checked on live traffic [measured, `bot/facts/feed_lead_2026-10-03/RESULTS.md` §5]: 99.7–99.8% of buys and 100% of
launches carry them; 13–15% of sells do.

| feed | where | the filter (`bot/config.tiers.json`) |
|---|---|---|
| pre-confirmation (10 credits a message) | Helius | from every region (no `regionInclude`: a region filter keeps only the leaders whose pre-confirmations originate there — fra + ams held 49% of the covered stake on 2026-10-03 — and drops every message without region information; DECISIONS 91(p)) **and** signed by a listed address (`signerInclude`, `match_signer`) **and** touches pump (`accountRequired`) **and** is a buy or a launch (`accountInclude` = `require_any: ["pump_buy", "pump_create"]`) **and** not through a program the detector can never act on (`accountExclude` = `exclude`, five measured programs) **and** not failed (`failed: false`). Replayed over 805 s of recorded traffic: 112 transactions pass where the trial's filter passed 5,140 (−98%), keeping 90 of 91 listed buys and 9 of 9 launches |
| decoded shreds (0.1 credit) | Helius | references a listed address (`accountInclude`; the method has no signer filter) **and** touches pump **and** not through the five programs or a muted wallet (`accountExclude`). It cannot drop other people's transactions that merely name a listed wallet — copy bots do that — until their program is excluded by name |
| raw shreds (flat rate) | our receive thread (`TxFilter`) | a signer in the list (role and classes as configured); the program in the static keys, or a lookup table present; the listed signer's own signature verified; plus a launch that names a listed creator in its arguments; **minus** the excluded programs (`streams.shreds.exclude`, exact here: a top-level program is always a static key) and the muted leads. Nothing is billed per message, so this saves the decision thread's work; the buy and launch markers are not required here (40% of buys carry the buy marker only through a lookup table, which this thread does not resolve; the detector tells buys from sells exactly) |
| LaserStream | Helius | the pump program (and our own key, nonces, block meta, curves when live) — unchanged; it is the backbone and must see every outcome |

**The mute** [design, DECISIONS 91(o)]. Failed transactions are billed wherever no status filters them: BAM
pre-confirmations carry no status, the decoded feed has no status filter. A listed wallet that sends buys that never
land — measured: 6,854 in 120 seconds from one strict-class wallet — is left out of both trigger subscriptions after
20 failures in a row (`streams.mute_after_unconfirmed`) for 2,250 slots (≈ 10 minutes), then put back. On the decoded
feed it is also excluded, because its transactions name other listed wallets. It stays on the backbone, so a landed
trade of it is still a trigger. Rows `muted` / `unmuted`, counters `leads_muted` / `leads_unmuted`.

The list is swapped on every feed when the scorer rewrites `follow_list.json` (the reloader re-subscribes the
WebSocket feeds and hands the raw-shred thread the new snapshot); mutes survive a reload.

Not on any trigger feed's filter: a launch that names a listed creator only in its instruction data (no account
filter can match it; raw shreds and the backbone see it), and pump's `BuyExactQuoteInV3` (no buy marker; 8 of 4,981
buys, all through pump-mobile and Jupiter, all discarded by the detector today). If pump moves ordinary buys to an
instruction without the marker, the trigger feeds go quiet for them while the backbone still sees them — watch the
share of triggers the backbone shows first (`triggers_first_laser`).

## 5. The two shred variants

| | raw Shred Delivery | Helius-decoded (`preprocessedSubscribe`) |
|---|---|---|
| transport | UDP datagrams to an `IP:PORT` set in the dashboard | WebSocket, `wss://beta.helius-rpc.com` |
| cost [doc] | $1,000 a month per IP ($800 on Professional), no credits | 0.1 credit a message, every paid plan |
| work on our side | the deshredder (§6), a UDP port, a firewall rule, a big receive buffer | none |
| filter | ours, after decoding everything | Helius's, before sending |
| lead over `processed` | [pending] — Helius: "faster than Preprocessed" | Helius: "~8 ms"; ours, from the laptop against the processed WebSocket: between 1.4 ms behind and 9.7 ms ahead at the median, by connection [measured, §7] |
| authenticity | we verify the leader's signature on every erasure set | Helius's TLS |
| regions [doc] | ams, fra, ewr, lon, pit, sgp, tyo | — |

Both are built, behind `streams.shreds.enabled` and `streams.preprocessed.enabled`, default off. They can run
together: they are two feeds to the same signature table, so the run itself reports which one led and by how much. **Decoded shreds
need no purchase and work on the current plan; the raw seat is a spend decision for the user** — the recommended order
is §9.

## 6. The deshredder (`bot/src/streams/shred/`, about 4,300 lines with its unit tests)

Path of one datagram: `source.rs` (receive, `recvmmsg` in batches of 64) → `wire.rs` (parse the header, refuse what
Agave's own ingest refuses) → `assemble.rs` (verify, place in its erasure set, rebuild if needed, feed the data to the
slot's cursor) → `entries.rs` (a streaming reader of the leader's entry batches) → `txscan.rs` (find where one
transaction ends without decoding it) → the list filter → a `SHRED_TX` record on the feed's queue.

- **A transaction is handed out when its last byte arrives** — not when its batch, erasure set or slot completes.
- **Authenticity** [design]: UDP has no sender proof, so an erasure set is used only when its Merkle root carries the
  slot leader's signature (leaders from `getSlotLeaders`, refreshed every 2 minutes, 2 credits a refresh) and every
  shred hashes into that root. One signature check per set (64 shreds). A rebuilt set is accepted only when the
  rebuilt tree equals the signed root. Optionally datagrams are taken from listed source IPs only.
- **Loss**: with any 32 of a set's 64 shreds the missing data shreds are rebuilt (Reed-Solomon, the crate Agave uses).
  A set that can be rebuilt waits `recover_after_us` (default 1 ms) for its own data shreds first.
- **Order**: shreds may arrive in any order and more than once; transactions come out once, and with their index in
  the block where the slot was read from its start.
- **Three layouts of the same format** are read: Agave 4.3 (≈ 84% of stake), Agave 4.4+, and the Firedancer family
  (≈ 15.5%) [doc, `bot/facts/helius_docs_2026-10-03/RESEARCH_NOTES.md`]. Version-1 transactions (first byte `0x81`,
  ≈ 6–7% of mainnet since 2026-09-15) are read; Jito's public ShredStream proxy cannot read them [doc].
- **Bounded**: 16 slots of state at most, created only for shreds that passed verification; a malformed or forged
  datagram costs a parse and is counted by reason.

## 7. What was verified [measured, 2026-10-03, laptop]

| check | result | file |
|---|---|---|
| our encoder against Agave's two golden shreds | byte for byte | `bot/tests/fixtures/agave_shred_golden.json` |
| a real mainnet capture, slots 440,711,993–996 (6,000 datagrams) | 100 of 100 erasure sets verified against the real leaders' signatures; 3 sets rebuilt, 0 failed; slot 440,711,995 read whole: **1,609 of 1,609 signatures equal to `getBlock`, in order** | `bot/tests/shred_fixtures.rs`, `bot/tests/fixtures/shreds/` |
| an Alpenglow test slot (block markers, v1 transactions) | 64 of 64 | same |
| Firedancer-made shreds, incl. rebuilding from repair shreds alone | 44 of 44; a 1,280-transaction demo batch in order | same |
| two testnet slots | 2,293 of 2,293 and 417 of 417, in order | `bot/BUILD_LOG.md` |
| loss, reordering, duplicates, forged shreds, lying repair shreds, mid-slot join, garbage | 12 tests over the three layouts, on 372 real mainnet transactions (130 legacy, 160 v0, 82 v1) | `bot/src/streams/shred/tests.rs` |
| the receive thread over a real UDP socket (loopback) | 11,776 shreds, 8 of 8 slots whole, 4,800 of 4,800 transactions, 0 drops | `bot/logs/shred_selftest_20261003.log` |
| deshredder speed, one laptop core | 344,000–366,000 shreds a second with signature checks (≈ 2.8 µs a shred), 450,000–486,000 without — mainnet is in the tens of thousands a second | `shred-probe --bench` |
| the tier in the pipeline: sightings, the outcome rule, false triggers, a lead held back, gap and slot-boundary roles | 5 tests | `bot/tests/shred_tier.rs` |
| the bot end to end, shadow, live feeds (decoded shreds + processed WebSocket, the real follow list) | four runs; every listed trade seen on both feeds and decided once; the last run's frames replayed give the same 58 rows in the same order | `bot/facts/feed_lead_2026-10-03/RESULTS.md` |
| whole suite | live build 368 unit + 79 integration passed / 0 failed; standard 343 + 80 / 0; default 338 + 80 / 0; clippy `--all-targets -D warnings` clean on all three builds | `bot/logs/shred_tests_*_20261003.log`, `shred_clippy_20261003.log` |

**The live comparison** — Helius-decoded shreds against the processed WebSocket (`transactionSubscribe`, `failed:
false`), from the laptop on the Developer key: eleven connection pairs, about 31,400 credits. The full table is
`bot/facts/feed_lead_2026-10-03/RESULTS.md`; "lead" is how much earlier the decoded feed showed a transaction both
feeds showed.

| what was run | pairs | decoded feed first | its median lead |
|---|---|---|---|
| `feed-lead`, every pump transaction, no list (2 × 90 s; 6,417 and 6,079 transactions) | 2 | 82.0%, 82.6% | +9.7, +9.6 ms |
| `feed-lead --with-list`, the subscription a run sends (461–852 transactions each) | 5 | 38.9% – 94.4% | −1.1, +2.9, +3.6, +4.4, +9.1 ms |
| the bot itself, shadow (548–1,442 transactions each) | 4 | 29% – 93.6% | −1.4, −1.3, +0.2, +3.2 ms |

- **The lead depends on the connection.** Two connections to the decoded feed opened seconds apart, on the same
  machine, differed by a steady 4.5 ms on the same 461 signatures for the whole run; two WebSocket connections
  differed by up to 9 ms on a tenth of the transactions. The spread between connections is as large as the lead.
- **Coverage is complete.** Without the list filter the decoded feed showed 12,496 of 12,496 of the WebSocket's pump
  transactions; in the bot's runs every listed trade the backbone showed was on the decoded feed too (97 of 97).
- **Most of what a shred shows did not succeed** (§3): 16,949 and 19,299 signatures on the decoded feed against 6,417
  and 6,079 on the WebSocket.

Read with care: the laptop is not the box, the reference is the Enhanced WebSocket and not LaserStream gRPC, and
neither LaserStream nor pre-confirmations are on the Developer plan. The comparison against LaserStream at the box is
one command (§9).

## 8. What it gains — and what it cannot

**Coverage — gained.** Before: a sighting ahead of the backbone only on the leaders the pre-confirmation feed covers,
49.55% of stake today. Now: a sighting on every leader, on a feed that showed every transaction the processed feed
showed [measured, §7].

**Latency — not established.** On the slots pre-confirmations do not cover, the shred copy was between 1.4 ms behind
and 9.7 ms ahead of the processed WebSocket at the median, depending on the connection [measured from the laptop,
§7]; inside the bot it was first on 14 of 45, 4 of 11, 4 of 12 and 27 of 29 listed trades in four runs. Against LaserStream — a faster
reference than the WebSocket — the lead can only be smaller. On covered slots nothing changes: the pre-confirmation is
first (7–9 ms ahead of LaserStream at the trial's box, DECISIONS 70; Helius: decoded shreds arrive "typically after
Preconfirmations, before `processed`"). Raw shreds remove Helius's decode and a WebSocket hop — Helius calls them
"faster than Preprocessed" — and are [pending]: they need the seat. **And a lead in the feed is a lead in the bot only
if the shred copy is allowed to decide**, which by default it is not (§3).

**What it cannot do.**
- It cannot show a transaction before the leader ships it. Agave leaders batch entries for up to 50 ms before
  shredding [doc, `ENTRY_COALESCE_DURATION`]; a pre-confirmation is emitted at execution, before that batching. So
  shreds will not beat pre-confirmations on covered leaders.
- It does not close the gap to the crowd. Of the ≈ 50 ms we trail the crowd by, about 40 ms is after our send
  (`docs/PLACEMENT_LEVERS.md` §4, `docs/NEXT_SESSION.md`); the feed's share is the smaller part, and this tier moves a
  few milliseconds of it on half the slots at best.
- It does not tell success from failure (§3).

**A lever the measurements suggest** [pending, not built]: since one connection to the decoded feed can sit 4–5 ms
behind another, two connections with the first copy taken (the signature table already does this) would give the
better of the two at twice the feed's credits — the earlier of two decoded connections led the earlier of two
WebSocket connections on 85% of 461 transactions, by a median 2.8 ms. Worth testing at the box before the seat.

## 9. Running it

Config (`bot/config.tiers.json` is the shadow three-tier config; every other config is unchanged and runs without the
tier):

```
"preconf":      { "enabled": true, "match_signer": true, "wallets_only": false, "require_programs": ["pump"], … }
"preprocessed": { "enabled": true, "require_programs": ["pump"] }
"shreds":       { "enabled": false, "bind": "0.0.0.0:20000", "verify": "leader", "core": 6, … }
"act_without_outcome": false          // a shred copy is measured; the copy with an outcome decides (§3)
```

Recommended order [design]:
1. `hft-bot --config bot/config.tiers.json feed-lead --feeds preproc,laser --with-list` at the box, twice at once
   with `--dump` — the lead against LaserStream, and how far two connections differ there.
2. The shadow window on `bot/config.tiers.json` with `preprocessed` on and `shreds` off — no purchase. Read
   `counters.json`: `sightings_first_preproc` and `sightings_decided_later` (how often the tier showed a real trigger
   first), `feed_lead["preproc>laser"]` (by how much), `sightings_unconfirmed` and `leads_suspended` (false ones).
3. Only if 1 and 2 show a lead worth having: the raw seat (the user's spend, $1,000 or $800 a month), then
   `deploy/VPS_RUNBOOK.md` §13: register the IP:PORT, open the port, raise the receive buffer, run
   `shred-probe --seconds 60 --check-blocks 5`, then `feed-lead --feeds shred,preproc,laser`.
4. Whether a shred copy may decide in a run that sends (`act_without_outcome`) — the user, on those numbers.

Tools: `hft-bot shred-probe` (`--bench`, `--selftest`, `--replay <capture>`, `--capture`, `--check-blocks N`,
`--dump-sigs`), `hft-bot feed-lead --feeds a,b[,c]` (the last feed is the reference; `--with-list` sends the
subscription a run sends; `--dump` writes every sighting's stamp), `bot/scripts/analysis/feed_lead_from_frames.py`
and `feed_stamps_cross.py` (the same from a run's recorded frames, and across two processes).

Counters (`counters.json`): `frames_shred`, `frames_preproc`; `sightings_held` (+ `_by_reason`),
`sightings_first_shred` / `_preproc`, `sightings_decided_later`, `sightings_unconfirmed`; with the switch on,
`acted_without_outcome`, `triggers_first_shred` / `_preproc`, `triggers_unconfirmed`, `leads_suspended`;
`unconfirmed_by_feed`, `feed_lead`, `trigger_feed_gaps`, `preconf_status_{success,failed,unknown}`, and
the block `shred` (packets, sets verified / rebuilt / failed, refusals by reason, kernel drops, `set_fill` — how long
an erasure set took to arrive, the number that sets `recover_after_us`).

## 10. Open, for the box and for Helius [pending]

- The raw feed has never been received: whether Helius sends repair shreds as well as data shreds, whether datagrams
  are wrapped, whether a shred arrives more than once, from which source IPs, and how the seat's "token" is used are
  not in the public pages. The first `shred-probe` run answers all but the token; ask Helius for the token and the IPs.
- The raw feed's lead over decoded shreds, pre-confirmations and LaserStream at the box.
- The decoded feed's lead over LaserStream at the box, and whether connections differ there as they do from the
  laptop (§7); whether the list filter itself costs time (the two unfiltered pairs were the fastest; five filtered
  pairs were slower, which two pairs cannot separate from connection luck).
- The decoded feed with the list filter ran at 65–165 messages a second, almost all of it one listed bot's failing
  transactions: about 0.5–1.4 million credits a day at 0.1 a message. The scorer's list is the place to drop such a
  wallet; until then it is a cost to watch on the box.
- With BAM on, whether BAM pre-confirmations arrive as status "unknown" in the share Helius's page implies
  (`preconf_status_*` counts it).
- `net.core.rmem_max` on the box (the laptop grants 425,984 bytes of the 64 MiB asked).
- SIMD-0571 (an idea-stage proposal that would treat a durable-nonce transaction's priority price as zero) bears on
  the nonce buy lane, not on this feed; watch it.
