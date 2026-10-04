# Review 2026-10-03 — surface A: the streams and how they stay in sync

Reviewer notes, appended as each hypothesis is checked (crash-safe).  Code read at the tree of
2026-10-03 (bb6e7cb + uncommitted).  No build, no network.

## Declared hypotheses (written after a first skim, before deep reading)

- H1 A cross-feed copy of one transaction can reach the decision as a non-signature-keyed duplicate
  (some earlier dedup before `seen_triggers`) and so lose the decision promised by the outcome rule.
- H2 A list reload or a mute reconnects the trigger feeds more often than the documents say
  (unchanged addresses), each reconnect a hole in both trigger feeds.
- H3 The backbone's reconnect path is weaker than the WebSocket's: backoff, drops without a gap
  marker, replayed triggers after `from_slot`.
- H4 The pre-confirmation filter drops lane-C launches whose listed creator is not a signer.
- H5 The rate mute (100 in 225 slots) can mute a top leader.
- H6 A credit stop or cap that is configured does not act.
- H7 The decoded feed's server-side backpressure close can be caused by our decision thread.

## H1 — HELD (finding A1, high)

`Detector::detect` consults the Padre ring keyed on (fee payer, u16 nonce) before validity and
before ingest's per-signature logic (detector/mod.rs:403-409).  The same signature seen on a second
feed has the same key -> `Outcome::Duplicate` -> ingest's Duplicate arm (ingest/mod.rs:1187-1199),
which neither decides a held sighting nor calls `confirm()`.

Measured on the recorded smoke runs (bot/out_tiers_smoke/run_*/triggers_*.jsonl, all Padre rows
grouped by signature): every signature seen on both feeds is `(discard|first copy, Preproc)` then
`(duplicate, Ws)` — e.g. run_7: 11 signatures `discard Preproc -> duplicate Ws`, 2 the other way;
run_8: 7 and 6.  (All are discarded today for `layout_drift` — see cross-surface — which masks the
loss.)  With the outcome rule's default, a valid Padre buy first sighted on the decoded feed, raw
shreds or a BAM (status 2) pre-confirmation is never decided; one decided on a pre-confirmation
"success" is later counted `unconfirmed` (feeds `triggers_unconfirmed` and the mute rate).
Padre = 17.9% of the deployed list's pump_curve trades (bot/facts/terminals.md:163,
TERMINAL_ROUTES.md:423-450); the decoded feed was first on 27 of 29 / 32 of 35 listed trades in the
shadow runs (filter_run_5, shadow_run_4 counters).  So in the three-feed configuration nearly the
whole Padre share of lane W would be lost once Padre decodes again.  The burst (live) config runs
LaserStream only and is not affected today.
Test: tests/padre_cross_feed.rs (2 tests, fail today).  Patch: patches/A1_padre_ring_vs_outcome_rule.diff.

## H2 — HELD (finding A4, medium)

list.rs:150 hashes the whole file text; main.rs:1437 `changed = new_sha != sha` -> `d.set(...)` on
every trigger feed's DynamicInclude; merge.rs:111-117 bumps the version unconditionally; ws.rs:676-681
ends the session on the next mark; ws.rs:510-517 reconnects after `backoff.next_delay()` (>= 1 s).
The scorer writes follow_list.json whenever `follow_dirty` (any new outcome, registry.rs:1523 and
its tests) at report_interval 900 s (scorer config.rs:1012) with a fresh `generated_at`.  So both
trigger feeds (pre-confirmations and decoded shreds) drop together ~96 times a day for >= 1 s +
handshake, though the comment at main.rs:1430-1436 says "re-sent only when the ADDRESSES changed".
Same for each mute and unmute.  Cost: ~0.13% of the day without a trigger tier (triggers then come
from the backbone ~7-9 ms later); the doc/code mismatch is the larger harm.  A sparse session that
ends before 60 s or with zero data frames does not reset the backoff (ws.rs:470-475, 686-689), so
mutes in quick succession grow the hole 1 -> 2 -> 4 s.
Test: tests/dynamic_include_same_list.rs.  Patch: patches/A4_dynamic_include_set_only_on_change.diff.

## H3 — HELD, three parts

(a) A2 (high): `LiveLaserSource::run` (laser.rs:268-289) creates one `Backoff` per process and only
calls `next_delay()`; it never calls `session_ended` (grep: no `session_ended` in laser.rs).  The
delay goes 1, 2, 4, 8, 16, 30 s and stays at 30 s for every later backbone reconnect for the life
of the process.  The backbone carries our own transactions, the nonce accounts, the curves and the
slot boundary; with exposure open the stall watchdog writes KILL after `ops.stall_s` = 5 s
(main.rs:1318-1324, config.rs:1202) and the KILL file stays.  How often LaserStream reconnects on
the box is [pending] (no measurement on disk).

(b) A3 (medium): a full channel drops a LaserStream record silently (laser.rs:377-379: drops++ only).
No `Gap`/`Drop` control is emitted, unlike ws.rs:746-773, so a backbone hole never voids a window
(ingest/mod.rs:384-412 voids only on a Gap/Drop record) — exits would be priced on partial curve
state and an own-transaction update could be lost without trace in the trigger log.  Rare with
channel_capacity 65,536.

(c) A5 (medium): after a reconnect LaserStream replays from the highest slot delivered
(laser.rs:304-309).  The Gap marker voids triggers with slot <= the clock's `now_slot` at that
moment (`on_gap(now_slot)`, ingest/mod.rs:405; decide.rs gap check); a replayed trigger in a LATER
slot gets a fresh `recv_mono_ns` (stamped at replay receipt), so `max_trigger_age_ms = 10`
(build.rs:270-280) passes, and with LaserStream as the only feed (config.burst.json) `now_slot` is the
replayed slot, so the `now_slot > slot + deadline_offset` check (decide.rs:487) passes too.  A
trigger tens of seconds old is sent; the guard's deadline (trigger_slot + offset) has passed on chain
so the copy fails and pays its fee.  Count per reconnect ~ listed triggers in the outage
(~0.07-0.1 a second by DECISIONS 91(p)) — small, but it is an order with no edge.  [pending: the box]

## H4 — DID NOT HOLD (on the data available)

The detector keys a launch on the `creator` ARGUMENT when the signer is not listed
(detector/mod.rs:276-284, the scorer's key per terminals.md:136-138), and `signerInclude` cannot see
that case.  Measured: every lane-C row in the eight smoke runs, decoded from the recorded wire bytes
(scripts/lane_c_signer_check.py, preproc and WS frames): 16 of 16 launches had the listed lead among
the signers (1 v1 skipped).  Small n; the WS frames are pump-wide so the sample is not biased by the
preproc filter.  DECISIONS 91(n) replay: 9 of 9 launches kept.  Residual risk stays documented in
config.rs:313-316.

## H5 — DID NOT HOLD on recorded data; OPEN for a longer window

bot/facts/list_audit_2026-10-03/list_activity_rows.json: 77 of 399 listed wallets have
`max_min * fail >= 100` (>= 100 failed transactions in their peak minute), including leaders with
the highest edges (5YRgrP3m +0.469, 4vw54BmA +0.388, HodLXSGK +0.373 in forward_inflow_rows.json);
19 of the 61 wallets that bought on 2026-10-03 are in that group.  But in the smoke runs (~40 min of
decoded feed) no lead other than 7ovu7sqY had more than 4 never-landed pump sightings in any
225-slot window: their failures are mostly not decodable pump trades on the trigger feed.  The mute
never hides a LANDED trigger (the backbone keeps it), it costs the muted lead its pre-confirmation
sighting for 2,250 slots.  Design note: the rate is pooled over all trigger feeds, so spam on the
decoded feed (0.1 credit) also removes a lead from the pre-confirmation feed, where
`failed: false` already filters failures except BAM's.  Unmute across a reload: `set` keeps the
`muted` set and `unmute` removes it (merge.rs tests) — correct.

## H6 — HELD (finding A6, medium)

`risk.credits_per_day` is never enforced: runtime/mod.rs:1001 builds the RiskSnapshot with
`credits_24h: 0.0`; decide.rs:285 compares that constant against the cap.  `CreditMeter::last_24h`
exists (rpc.rs:286) and is not read there.  Both configs set 100,000,000, so today it would not fire
anyway; the lifetime `streams.credit_budget` stop (main.rs:1174) is the only working brake.  That
one is LIFETIME across restarts (meter.json in out_dir): config.burst.json's 2,600,000 is ~2.5-3
days of LaserStream pump traffic (~37k/h measured, DECISIONS 70) plus curves; the operator must
reset meter.json or the bot drains and stops.

## H7 — DID NOT HOLD

Vendor page (preprocessed-transactions_preprocessed-subscribe.md:206-208): Helius closes a socket
with > 4,000 messages backed up server-side.  The socket reader is its own single-thread runtime
(main.rs:556-562) and hands frames on with `try_send` into a channel of `channel_capacity` (65,536);
a full channel drops locally (counted, `gap_pending`, a trigger-feed gap that voids nothing).  A
slow decision thread therefore cannot make Helius close the socket.  A close, if it comes, is
`Message::Close` -> `Exit::Lost` "server closed the socket" -> reconnect with backoff (ws.rs:631);
it is not counted separately from other closes (only `reconnects` and `last_error`), and nothing is
replayed: the decoded feed has no from_slot, the backbone still delivers what landed.

## A5 confirmed through the code (H3c)

`on_gap(slot)` sets `gap_through_slot = max(now_slot, last_boundary) + 1` (runtime/mod.rs:836-839);
decide refuses `t.key.slot <= gap_through_slot` (Skip(Gap)) and, live, `now_slot > slot +
deadline_offset_slots` (decide.rs:487; the engine's offset is 1).  The curve cache is marked stale
on the gap but a replayed trade event clears it per mint (book.rs:288), so a replayed trigger on an
active coin passes the curve check.  In config.burst.json LaserStream is the only feed, so
`now_slot` IS the replayed slot when the trigger is consumed.  Holds for slots > S+1 of the replay.

## A7 — empty list -> network-wide trigger subscriptions (new, found while checking Q4)

Vendor: `signerInclude` "If non-empty …" (preconf-subscribe.md:96): empty = no constraint.  The mute
guards against emptying it (merge.rs:66-78), the list path does not: main.rs:517-519 (start) and
main.rs:1440-1448 (reload) pass `addresses_filtered(...)` straight to the request / `set`.  The
scorer writes an empty list when no entry is active (scorer report.rs:617, on `follow_dirty` or at
shutdown).  The decoded feed is refused at START only when include AND required are both empty
(main.rs:612-614) — with `require_programs: ["pump"]` an empty list passes and subscribes to every
pump transaction.  Test: tests/dynamic_include_empty_list.rs.

## A9 — head-of-line at the consumer (low; a measurement, not a fix)

`MergedLive::next` emits the smallest `recv_mono_ns` among the heads (merge.rs:324-336).  Records
a LaserStream catch-up stamped before a pre-confirmation frame are all consumed first: the
socket-level isolation of DECISIONS 91(h) (own runtime per trigger feed, try_send) does not reach
the decision thread.  Counted only indirectly (`trigger_age_ms_hist`, live).  Owed: a per-feed
consumer wait (stamp -> consumed) counter on the box.

## Q7 — credits per day (inputs)

| feed | input | per day |
|---|---|---|
| LaserStream, pump `processed`, shadow filter | ~37k credits/h [measured, DECISIONS 70] | ~0.89 M |
| + live filters (curves, own, nonces, block meta) | ~88 pump tx/s on the processed WS [measured: facts/feed_lead_2026-10-03/*_counters.json, frames_ws/T]; one curve update each, ~300 B [estimate] | ~+0.05 M [pending] |
| pre-confirmations, new filter, every region, BAM on | 0.15-0.25 billed msg/s x 10 [doc estimate, DECISIONS 91(p)] | 0.13-0.22 M |
| pre-confirmations, the trial's filter | 13-19 msg/s x 10 [measured, DECISIONS 70] | 11-16 M (for scale) |
| decoded shreds, list filter, after the mute | 0.3-1.3 msg/s x 0.1 [measured, DECISIONS 91(o) run 8] | 3-11 k |
| decoded shreds, spam lead unmuted | 65-165 msg/s x 0.1 [measured, DECISIONS 91(m)] | 0.56-1.4 M |
| RPC | getSlotLeaders every 120 s with raw shreds (metered 1, documented 2), ALT fetches, balance / nonce reads | < 5 k |

config.burst.json (LaserStream only): ~0.95 M/day against a LIFETIME credit_budget of 2.6 M -> the
credit stop drains the bot after ~2.7 days of cumulative runtime unless meter.json is reset.
config.tiers.json: ~1.0-1.2 M/day (spam muted) against 600 k lifetime -> stops within ~12-14 h.
