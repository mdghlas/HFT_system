# Data quality: what the 2026-09-14 degradation requires of the analysis

Written 18:30 UTC, **before any outcome data has been looked at.** This is an instrumentation
note, not an interim look at results, and it changes **no hypothesis**. The pre-registered
questions, exit policies and go/no-go criteria stand exactly as written. What follows is only
about how to weight and exclude data whose *collection* was faulty.

Companion to `DATA_LOSS_INCIDENTS.md`, which records the incidents themselves.

## The problem in one sentence

Recording quality changed partway through the run, so a difference between the early and late
portions of this dataset may be an artefact of the instrument rather than a fact about the market.

## What is actually established

- Five stalls (16:10, 17:46, 17:58, 18:12, and continuing), each dropping notifications at the
  channel boundary.
- Cumulative at 18:21: **dropped 70,127+, gaps 357, voided 1,261, reconnects 7.**
- Checkpoint duration escalating: 134,781 → 162,850 → 200,529 → **487,079 ms**.
- Large voided blocks during drains, including single gaps of 780, 1,122 and 1,472 slots.

## A confound to avoid — do not use row counts as a coverage measure

Rows written per hourly file:

| file window | trigger rows | tail rows |
|---|---|---|
| 15:08 – 16:09 | 11,847 | 11,592 |
| 16:09 – 17:09 | **15,313** | 14,864 |
| 17:09 – 18:11 | 9,596 | 8,837 |

It is tempting to read 15,313 → 9,596 as the loss. **That inference is not sound.** Trigger volume
is a joint function of market activity and coverage, and the middle hour — which *contains* the
16:06 incident — has the highest count of the three. Row count alone cannot separate "fewer
triggers happened" from "fewer triggers were seen."

The sound instrument is **observed slots against expected slots**: consecutive slot numbers are
dense on-chain, so for any window the expected slot count is known, and the shortfall plus the
engine's own `voided` ranges give a coverage fraction that does not depend on market activity.
Compute that per hour before any per-hour comparison is made.

## What the analysis must do

1. **Build an hourly coverage series first**, from observed-vs-expected slots, and carry it as a
   covariate on every time-sliced figure. Do this before looking at any outcome.
2. **Do not treat `voided` as a complete exclusion list.** During the 17:58 and 18:12 stalls
   `voided` sat frozen while `dropped` climbed by tens of thousands. Voided ranges are windows the
   engine *knows* it missed; notifications discarded at the channel boundary hit slots that are
   never marked. Real coverage loss exceeds the counter.
3. **Check the split-half boundary against the coverage series.** The pre-registered split-half and
   walk-forward tests assume the halves differ only in time. If the split lands near the ~16:00
   instrumentation break, a coverage difference will masquerade as a regime difference. Either
   choose a boundary that does not coincide with it, or report the coverage of each half beside
   the result so the reader can judge.
4. **Re-run the headline comparison on the clean period alone** (recording start → ~16:00
   2026-09-14, roughly 21 h) as a sensitivity check. If a finding holds on the clean subset it is
   robust to this problem; if it appears only in the degraded portion, it is suspect.
5. **Report coverage with every figure whose window overlaps 16:00 onward**, in the same way n and
   the standard error are already required.

## What the analysis must not do

- Do not drop the degraded period silently and present the remainder as the full run.
- Do not add, remove or reweight hypotheses because of this. The temptation to "rescue" a
  weakened dataset by widening the search is precisely the best-of-N failure the study is designed
  against; a smaller clean dataset analysed as pre-registered is worth more than a larger one
  analysed opportunistically.
- Do not treat the tails as unaffected. Tails spanning a voided or dropped window are
  compromised in the same way, and open tails are lost outright at every restart.

## Bearing on the go/no-go decision

`DAY5_EXECUTION_PLAN.md` §C2 sets the stop criteria. Those criteria assume the dataset is large
enough to resolve the comparisons. If coverage from 16:00 onward proves materially worse, the
honest reading may be that the run **did not collect enough clean data to decide**, which is a
distinct outcome from "the edge is not there" and must be reported as such rather than collapsed
into a NO-GO.

## Transaction version 1 (found 2026-09-16 after the stop) — a second, transaction-selective hole

From roughly **2026-09-15 06:00 UTC to the stop**, the recording contains **no transaction of version 1**:
the scorer subscribed at version 0 and Helius delivers v1 transactions to such a subscriber as empty
frames. Measured impact: about **1% of successful pump.fun trades** in sampled blocks, and about a third
of the target wallet's own sells after 09-16 04:33 (he moved 80% of his traffic to v1 that day). The
slot-coverage series does **not** see this. Full measurement, tests and consequences:
`TX_VERSION_1_BLINDNESS.md`. For the tails this leaves a clean window of about 36 hours.
