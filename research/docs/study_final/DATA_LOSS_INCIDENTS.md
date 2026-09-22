# Data-loss incidents during the five-day recording

Kept so the day-5 analysis excludes these windows rather than silently averaging over them.
All times UTC. Counters are cumulative as reported by `pump_scorer::watchdog: status`.

## Summary of loss — final, whole run (68h 46m, stop 2026-09-16 17:52 UTC)

| | value |
|---|---|
| Forced reconnects | 24 |
| Stream gaps | 578 |
| Voided triggers | 2,091 |
| Notifications dropped | **127,909** — all on 2026-09-14 between 16:06 and ~18:30 |
| Wallet / creator history evicted | 0 / 0 |
| Transactions of version 1 recorded | **none** (invisible from ~09-15 06:00; incident 6) |

## Incident 1 — 2026-09-14 01:24–02:54, laptop hibernation

Windows critical-battery action fired while unplugged. About 1 h 56 m of chain lost, a
17,382-slot gap. Power-plan timeouts were already set to "never"; critical-battery fires
regardless of that setting. Not a software fault.

## Incident 2 — 2026-09-14 16:06–16:15, first channel-full episode

Silence of 65 s at 16:06:13 forced a reconnect. Drops followed at 16:11–16:13
(1,024 → 2,048 → 4,096 → 8,192), settling at 10,725. 44 gap events in that hour.

The checkpoint immediately before it took **134,781 ms**. Checkpoints then normalised over the
following hour: 27,182 → 12,855 → 12,743 → 10,350 → 4,018 ms.

**Correction to the original diagnosis.** At the time this was attributed to lock contention,
on the evidence of `futex_wait_queue` with all threads at 0% CPU. Incident 3 shows a different
signature (see below), so the lock-contention reading should be treated as **unestablished for
incident 2 as well** — it rested on a single thread snapshot, not on a sustained observation.

## Incident 3 — 2026-09-14 17:39 onward, the same failure repeated

| time | event |
|---|---|
| 17:33:50 | checkpoint 335,463,940 bytes, **14,168 ms** — normal |
| 17:39:36 | stream silent 94 s, forced reconnect (#4) |
| 17:39:38 | gap: 305 slots pump, 306 launchlab — 22 triggers voided |
| 17:41:27 | stream silent 100 s, forced reconnect (#5) |
| 17:41:30 | gap: 324 slots both feeds — 22 more voided (773 → 817) |
| 17:46:08 | engine channel full, dropped=16,384 |
| 17:46:33 | checkpoint 335,796,764 bytes, **162,850 ms** |
| 17:47–17:49 | notif/s pinned at 0.0; dropped 22,189 → 30,775, steady ~2,000 per 30 s |
| 17:50:04 | engine resumes — 74 notif/s, drops stop at **30,886** |
| 17:50:05–17:50:18 | backlog drain: ~40 gap events marked, including 571 slots (pump) and 600 (launchlab) in one block. gaps 168 → **205**, voided 817 → **946** |
| 17:51:35 | stable — 44 notif/s, age 0.0 s, no further drops |

**Total cost of incident 3: 129 voided triggers, 37 gap events, 20,161 dropped notifications.**
Recovery was unaided; the engine drained its own backlog in about four minutes and correctly
voided every slot it could not observe. Note that the gap events appear *after* recovery, not
during the stall — the engine marks unobserved slots as it drains, so a burst of gap warnings is
the accounting, not a second failure.

**Causal order — corrected 17:57, my first write of this file had it backwards.**

I initially recorded this as "slow checkpoint blocks the engine, so the channel fills and drops."
The timestamps refute that:

```
17:33:50  checkpoint  14,168 ms   <- normal
17:39:36  stream silent 94 s      <- fault starts HERE
17:41:27  stream silent 100 s
17:46:08  channel full, dropped=16384
17:46:33  checkpoint 162,850 ms   <- 25 s AFTER the drops began
17:56:14  stream silent 98 s      <- no checkpoint anywhere near this one
```

The silences come first, and the 17:56 silence has no checkpoint near it at all. So the **primary
fault is the stream going silent for 95–100 s**; the reconnect then delivers a catch-up burst that
overruns the 4,096-slot channel, and the slow checkpoint is a *casualty* of the same resource
starvation, not its trigger. The checkpoint figure is still worth recording — 11× longer while the
file grew 0.1%, so size does not explain it — but it is a symptom.

**Host state throughout.** Swap pinned at 1024/1024 MB, free memory 260 → 110 MB, load 4.45 → 8.48,
`Committed_AS` 6.0 GB against a `CommitLimit` of 3.0 GB.

**What distinguishes this from incident 2.** During the drop, scorer thread 294962 was at
**76.5% CPU** and 294964 at 29.4% — the engine was CPU-bound working a backlog, *not* blocked.
That is the opposite of the all-threads-idle snapshot recorded for incident 2.

**Corroborating evidence that the cause is host-level, not the Helius stream.** The independent
target-wallet recorder, which polls Helius over plain HTTP on a 60-second timer, stretched to
~125-second intervals across the same window (17:33:03 → 17:35:04 → 17:38:08 → 17:41:15 →
17:43:21). Both the websocket and the HTTP path degraded together, which points at this machine
rather than at the feed.

**Possible contribution from concurrent work.** A full-corpus fetch of 11,663 transaction bodies
(84 MB) ran 17:09–17:18, and 14.5 MB of derived files were copied at 17:27 — both before the
17:33 onset, on this same box. Memory pressure outlasts the load that creates it, so a
contribution cannot be ruled out, but the timing is not concurrent and **causation is not
established**. The standing rule against compiling while the scorer records exists for this
reason; it should probably extend to any large fetch or bulk copy.

## Incident 4 — 2026-09-14 17:56 onward: this stopped being discrete incidents

A third silence at 17:56:14 (98 s) with **no checkpoint anywhere near it**, then a further
channel-full at 17:58:19. State at 17:58:48: reconnects 7, dropped 34,039, gaps 206,
voided 1,032, notif/s collapsed to 0.3, free memory 38 MB, run queue 8.

**It did not drain like the previous one.** Incident 3 recovered unaided in about four minutes.
This episode was still dropping six minutes in — dropped 34,039 → 47,959 → 49,841 → **51,322**
by 18:03:52, with notif/s pinned at 0.0–4.5 and the scorer's RSS grown to 978 MB. The next
checkpoint took **200,529 ms**, up from 162,850. Free memory 85 MB, swap still 1024/1024.

Note that `gaps` and `voided` stayed frozen at 206/1,032 throughout the stall while `dropped`
climbed by ~29,000. **Dropped notifications are not the same as voided triggers**: the engine
voids trigger windows it knows it missed, but notifications discarded at the channel boundary
affect slots that are never marked. Coverage in this window is therefore worse than the `voided`
counter alone suggests, and the counter cannot be used as a complete exclusion list.

**Resolution.** It recovered unaided at 18:06–18:08, about eleven minutes in (against four for
incident 3). notif/s returned to 76.7 and drops stopped at **62,924**. The engine then drained,
voiding large blocks as it went — 780 and 783 slots, then 430 and 436, several minutes of chain
each. Final for the episode: dropped 30,886 → **62,924** (+32,038), gaps 206 → **356** (+150),
voided 1,032 → **1,249** (+217).

The pattern across the three episodes is that each takes longer to clear than the last while the
checkpoint time grows (134,781 → 162,850 → 200,529 ms). Recovery is still happening unaided, but
the trend is the wrong way.

## Incident 5 — 18:12 onward, and the checkpoint escalation

A further stall at 18:12:27 did **not** recover like the others: notif/s sat at 0.1 with dropped
climbing 67,232 → 70,127 and `voided` frozen at 1,261.

Then at 18:18:01 the checkpoint took **487,079 ms — 8.1 minutes.** The full trajectory:

```
16:12  134,781 ms
17:46  162,850 ms
17:59  200,529 ms
18:18  487,079 ms   <- 2.4x the previous
```

Checkpoints fire roughly every 10 minutes, so at 8.1 minutes the scorer is spending most of each
cycle inside a checkpoint, starving the engine and guaranteeing the next stall. This is a
self-reinforcing loop, not a series of independent incidents.

### Counting correction

Earlier notes in this file implied drops recur "every ~10 minutes" based on the count of
`engine channel full` log lines. That over-counts. Those lines are **power-of-two milestones of a
single cumulative counter** — 16:10:50 alone emitted eight of them (1, 2, 4 … 128) in one second.
The genuine distinct stalls are **16:10, 17:46, 17:58, 18:12**.

### What is and is not at risk

**The study's data is safe from process death.** `triggers_*.jsonl` and `tails_*.jsonl` are
appended continuously and are the actual deliverable. If the scorer crashes or is killed, those
files remain intact on disk; what is lost is `state.json` (resume capability) and any tails not
yet at slot 90 — 20–50 per restart. Disk is not constrained (914 GB free), and the observed risk
is process starvation, not storage failure, so no protective copy is warranted; copying 1 GB
would add exactly the I/O contention that is causing the problem.

This bounds the worst case and is the reason no emergency stop was performed unilaterally.

Silence durations are growing across the day: **60 s → 65 s → 94 s → 100 s → 98 s.**

Voided triggers went 773 → **1,032 in under twenty minutes.** This is a sustained degraded
condition, not a sequence of separate faults.

### Why no unilateral fix was applied

No safe memory intervention exists on this box:

- the scorer itself cannot be touched without losing the run and forcing a large checkpoint;
- `sidecar/quote_prices.py` feeds the scorer's `--quote-prices` input;
- the ~900 MB of VS Code server processes include the extension host that may be running the
  assistant session itself, so killing them risks the user's editor and the session.

The machine is simply undersized for what is on it: scorer ~900 MB + VS Code ~900 MB +
assistant ~400 MB + sidecar + WSL2 overhead, on 3.7 GB with 1 GB of swap already exhausted.
`Committed_AS` stands at 6.0 GB against a 3.0 GB `CommitLimit`.

**This is a decision for the user, not an automatic one:** free memory (close VS Code windows or
other applications), accept degraded coverage for the rest of the run, or stop the recording
early and analyse the ~21 h of clean data already collected. It should be put to them rather
than resolved unilaterally.

## Incident 6 — 2026-09-15 ~06:00 → the stop: transaction version 1 invisible (found after the stop)

Not a stall and not a gap: a format change. Mainnet began carrying transaction version 1 between
09-15 02:00 and 06:00 UTC; the scorer's subscription was capped at version 0 and received every v1
transaction as an empty frame, so none was decoded and no counter moved. About 1% of successful
pump.fun trades in the window, and about a third of the target wallet's sells after 09-16 04:33. See
`TX_VERSION_1_BLINDNESS.md` for the measurements and the live tests.

## Consequence for the analysis

See **`DATA_QUALITY_FOR_ANALYSIS.md`** for what this requires of the day-5 analysis — in
particular that row counts must *not* be used as a coverage measure (market activity confounds
them), and that the split-half boundary must be checked against the ~16:00 instrumentation break.

- Exclude the voided trigger windows — the engine already marks them, so honour `voided` rather
  than assuming coverage.
- The 30,775+ dropped notifications affect slots that are **not** all marked as gaps. Treat the
  16:06–16:15 and 17:39–onward windows as degraded coverage and report them with any figure whose
  window overlaps them.
- Tails open at the time of a gap are voided; tails not yet at slot 90 at any restart are lost.

## Expected recurrence

`state.json` grows roughly 400 KB per 10-minute checkpoint. At the day-5 stop it will be
substantially larger than today's 336 MB, and the stop itself forces a final checkpoint. Budget
several minutes for it, and **do not kill the process during a checkpoint write.**
