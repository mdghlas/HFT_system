# Data layer — what was read, what is in scope, how it is split

Inputs: the archive's 151 row files (1,370,337 rows) and 74 tail files (789,235 tails), the scorer logs, the
state snapshot at the stop. Scripts here: `build_rows.py` (one pass over the rows → `rows_slim.tsv.gz`, every
row's scalars; `rows_vec.jsonl.gz`, the per-slot vectors of the rows any step needs), `build_tails.py`
(→ `tails_vec.jsonl.gz`), `coverage.py` (→ `coverage_hourly.json/.md`), `hr_label.py` (holder-reward labels
from chain), `split_scope.py` (→ `scope_and_split.json`).

## Schema eras (from `files.json`)

| files | rows | era | keys | window |
|---|---|---|---|---|
| 0–30 (09-10 01:32 → 09-11 10:34) | 202,887 | v3: no `venue`, no `ts`, pump.fun SOL only | 64/65 | entirely **before** the five-day window |
| 31–54 (09-11 17:52 → 09-12 18:40) | 216,531 | v4: venues, quote block, no holder-reward label | 93–103 | inside the window |
| 55–150 (09-12 18:40 → 09-16 17:52) | 950,919 | v5: holder-reward label, creator_raw | 95–105 | inside the window |

The window (`PRE_REGISTRATION.md` §8: five days from 2026-09-11 17:52 UTC) opens exactly where the v4 recorder
started. The v3-era rows are prior history only.

## Holder-reward labels (pre-registration §4.2)

Rows carry `is_holder_reward` from the v5 era. For the rest: v4-era rows before holder-reward coins existed
(09-12 15:24) are labelled *not holder-reward by date* (127,611 rows); every other unlabelled coin (5,127 v5-era
coins whose create the run never saw, plus the v4 rows of the 09-12 15:24 → 18:39 quarantine window) was
labelled from **byte 124 of its bonding-curve account** on chain (`hr_label.py`: 41 `getMultipleAccounts` calls,
validated 40/40 on coins the rows label true and 40/40 on coins they label false; 3,968 coins fetched, 3,963
ordinary, 5 holder-reward; the label propagated to every row of a coin any row labels). Label sources over the
pump.fun SOL rows in the window: row 575,533; date 127,611; chain 87,488; none 1,632 (all zero-key creators,
excluded by rule).

## Scope and split (`scope_and_split.json`)

In scope = `pump_curve`, SOL-quoted, not holder-reward, creator not the zero key, inside the window.

| | lane W | lane C |
|---|---|---|
| in scope, window | 554,117 (42,249 at age 0) | 38,294 |
| of which clean period (< 09-14 16:00) | 253,758 | 19,512 |
| of which before the v1 blind window (< 09-15 06:00) | 308,830 | 24,176 |
| of which in the tails era (≥ 09-13 14:59) | 376,135 | 24,977 |

**Median slot 447,073,190 (about 2026-09-14 21:02 UTC).** First half 296,205 rows over 75 hours; second half
296,205 rows over 45 hours (the market was busier later). Ten rows sit on the median slot and belong to
neither half. The boundary lies 2.5 hours after the last 09-14 stall (18:30) and before the version-1 blind
window (09-15 06:00): the first half contains the 09-14 stalls (127,909 dropped notifications) and the
whole clean period; 36 of the second half's 45 hours are inside the v1 blind window (about 1% of successful
pump.fun trades absent). Every figure is rerun on the clean period and on the pre-v1 period.

## Coverage (`coverage_hourly.md`)

Measured from the status-tick slot clock against the engine's gap log, not from row counts. Over the
five-day window 3.76% of expected slots were lost (downtime + gaps), 4.80% in the clean period (the 09-13
17:15 compile incident and the 09-14 hibernation fall inside it), 5.33% before the v1 window. Hours under
90% coverage inside the window: 09-12 16:00 (the 56-minute outage), 09-13 07:00 (a 3,129-slot gap), 09-13
17:00 (compiling on the box), 09-14 02:00 (hibernation), 09-14 17:00–18:00 (the stalls). Dropped
notifications: 22,991 on 09-13 17:15, 127,909 on 09-14 16:06–18:30, none elsewhere.

**One slot number advanced every 317 ms of wall time** on average over the run (skipped slots included),
not 350 ms: the slot clock ran at 3.16 slots per second. Every "slots" figure in this study is a slot
count; convert with 317 ms.

## Snapshots embedded

Follow list: `study_archive/state/follow_list.json`, generated 2026-09-16T17:52:15Z, slot 447583931, 500
entries (291 wallets, 209 creators), sha256 f68a6cf6…. Universe for the registered-before-median tests:
registry (1,765 entries) ∪ archive (2,465 lines) → 3,402 wallets, 402 creators with their earliest
`first_registered_slot` (`universe.json`).
