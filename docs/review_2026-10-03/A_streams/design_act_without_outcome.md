# Acting before the outcome is known, per source and per lane — a design

Review 2026-10-03, surface A, question 8.  A design for the user's decision, not a decision.
Every number carries its tag: [measured] with its file, [doc], [design], [pending].

## 1. What exists today

- One switch, `streams.act_without_outcome` (bool, default `false`) [code: config.rs:658].  `false`:
  a copy with no outcome (a decoded-shred frame, a raw-shred transaction, a pre-confirmation with
  status 2) is a `sighting`; the first copy with an outcome (a pre-confirmation with status 1, or the
  backbone) decides (ingest/mod.rs:1041-1100).  `true`: the first sighting decides, one blind
  decision per lead until the backbone confirms it (`lead_pending`), a lead held back
  `unconfirmed_suspend_slots` after one that never landed (`hold_reason`, ingest/mod.rs:626-641).
- `live_rules` refuses `true` on any config that sends (config.rs:1428) [design, DECISIONS 91(m)].
- The switch is the same for four very different cells.  Lane C (a listed creator's launch) and
  lane W (a listed wallet's buy) fail in different ways, and a BAM pre-confirmation (pre-execution,
  "when the validator commits to executing it" [doc, DECISIONS 70 addendum]) is not a shred
  (read after the leader executed it, outcome unknown).

## 2. The four cells and why they differ

| cell | what a false sighting is | what acting on it costs |
|---|---|---|
| BAM pre-confirmation, lane W | the lead's buy failed or did not land | we buy a coin with no lead buy behind it — the study measured no edge there; a real position, flip exit, plus fees |
| BAM pre-confirmation, lane C | the launch failed (rare) or its block did not stay | our buy has no curve to buy on: the transaction fails, fee only (the guard / pump refuses) |
| shred tier (raw or decoded), lane W | as BAM lane W; measured 62–68% of pump transactions in shreds are not successes network-wide [measured, DECISIONS 91(m)] | as BAM lane W |
| shred tier, lane C | as BAM lane C | fee only |

Lane C is the cell where a false trigger costs only a failed transaction's fee, because a failed
launch leaves no coin to buy.  Lane W is the cell where a false trigger buys a real position
without the signal the study measured.

## 3. Config shape

```json
"streams": {
  "act_without_outcome": {
    "bam_preconf": { "C": false, "W": false },
    "shreds":      { "C": false, "W": false }
  }
}
```

- `serde(untagged)` over `bool | object`, so every existing config (`false`) keeps loading; `true`
  maps to all four cells on (today's meaning).
- `shreds` covers both the raw (`StreamId::Shred`) and decoded (`StreamId::Preproc`) feeds: same
  evidence class.  Split later only if the box measurement shows different false rates.
- `live_rules`: keep refusing any cell `true` until the user signs the cell off; the refusal names
  the cell.  [design]

## 4. Code change (small)

1. `config.rs`: the type above; `OutcomeRule::allows(stream, preconf_status, lane) -> bool`.
2. `ingest/mod.rs` `hold_reason(&lead)` -> `hold_reason(&lead, stream, preconf_status, lane)`:
   `if !self.rule.allows(stream, status, lane) { return Some("observe") }`, the rest unchanged
   (suspension, `lead_pending`, `unconfirmed_full` stay per lead, across cells).
3. Counters keyed by cell (`"bam/W"`, `"bam/C"`, `"shred/W"`, `"shred/C"`), replacing nothing
   (the old totals stay):
   - `sightings_first_by_cell` — the sighting was the signature's first copy;
   - `sighting_lead_ms_by_cell` — histogram (the `feed_lead` buckets) of first sighting -> first copy
     with an outcome, only on signatures later confirmed;
   - `sightings_false_by_cell` — never shown by the backbone within `CONFIRM_SLOTS` (excluding
     sightings whose window overlapped a backbone gap — see note);
   - `acted_without_outcome_by_cell`, `triggers_unconfirmed_by_cell` (with the switch on).
4. A PAPER arm, shadow only, `paper.blind_entry` per cell: on every sighting a cell would act on,
   open a paper position at the sighting's moment with the engine's normal exit; booked like the
   other paper arms; a sighting that turns out false opens a paper position too (that is its
   cost).  Then the shadow run reports, for the same triggers, the default decision's paper P&L and
   the blind decision's paper P&L — the comparison the user needs, per SOL, against the bar.
5. Note on false rates: a sighting is "false" when the backbone never shows it.  A backbone gap
   (a WebSocket backbone has no replay; a LaserStream record dropped on a full channel leaves no
   gap today — finding A3) inflates the false count; the counter must skip windows that overlap a
   backbone gap, or the false rate reads wrong.  Also fix A1 first: today every Padre copy after a
   sighting is swallowed by the nonce ring and reads as false.

## 5. The numbers the user needs, per cell

1. **n** sightings that were the first copy, per hour, and the share of the cell's listed triggers.
2. **lead**: p50 / p90 ms of the sighting over the first copy with an outcome.
3. **false rate**: share of sightings never confirmed, with a clustered (by lead) standard error;
   and the same with the known spam leads removed.
4. **what a ms is worth**: from `docs/PLACEMENT_LEVERS.md` / DECISIONS 72, the most-contested third
   earns +0.073 per SOL deployed at the trial's arrival and +0.090 at the target's [measured]; the
   lane-W slope per ms must come from that table, not be assumed.
5. **cost of a false**: lane C — the failed transaction's fee (priority fee of the burst, one copy
   lands under one nonce); lane W — the paper arm's P&L on false sightings, per SOL.
6. The verdict per cell: turn on only where (share first x lead x value per ms) beats (false rate x
   cost of a false), with the standard errors, on derive / confirm halves (CLAUDE.md §7).

## 6. What is on disk today (laptop smoke runs; the box will replace all of it)

From `bot/out_tiers_smoke/run_1..8/triggers_*.jsonl`, decoded-shred feed against the WebSocket
backbone, the known spam lead `7ovu7sqY…` excluded [measured; script in this folder's notes]:

| cell | sighted first | decided later (confirmed) | never confirmed | lead p50 / p90 ms |
|---|---|---|---|---|
| shred, lane W buys | 57 | 47 | 10 (17.5%) | 4.2 / 9.5 |
| shred, lane C launches | 11 | 11 | 0 | 3.6 / 9.3 |
| shred, lane W sells (not acted on) | 70 | 68 | 2 | 3.4 / 11.2 |

With the spam lead included, lane W's false share was 3,209 of 3,233 in one 110-s run [measured,
DECISIONS 91(m)].  The lead is against the laptop's WebSocket, not LaserStream at the box; DECISIONS
91(j) found no latency gain established [measured].  BAM cell: no data — which status BAM frames
carry today is [pending] (the box's `preconf_status_success / _unknown` counters, DECISIONS 91(t));
the vendor page says 2 [doc].  If they carry 2, the default rule decides BAM-covered triggers on the
backbone copy, p50 7–9 ms, p90 14–38 ms later than the trial did [measured, DECISIONS 70], on the
share of listed triggers that BAM made first in the trial: 44–69% with BAM against 10.6% without
[measured, DECISIONS 70] — i.e. roughly a third to a half of listed triggers.

**Reading for the user (not a recommendation to act yet):** lane C on the shred tier is the cell
where acting early is cheapest to be wrong (fee only) and where the laptop showed no false copy in
11; it is the first cell worth a box measurement with the paper arm.  Lane W blind entries are
where the study's edge does not apply to a false copy; they need the paper arm's P&L, not a false
rate alone.
