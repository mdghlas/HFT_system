# Target exit-trigger study — pre-registration

Written **2026-09-16 ~10:40 UTC, before the recording stopped and before any market feature has been
compared with any of the target's exit decisions.** Everything below is fixed now. Anything invented
while reading the data is exploratory, is labelled as such, and waits for a later recording.

## 0. Purpose, and what this study can and cannot claim

The user's question: how many exit strategies the reversed target wallet
(`2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`) runs, and **what triggers each one**, measured from the
market around every position from his entry until his final exit.

This is **reverse engineering of his behaviour**. A confirmed result here establishes *what he does*.
It does **not** establish that the same rule earns money for us. That is tested separately, by replaying
a confirmed rule on our own follow-list triggers (`TAILS_ANALYSIS_PLAN.md` §1a), and it may enter the
live engine only under `PRE_REGISTRATION.md` §6. This study adds no arm to the closed cell list of
`PRE_REGISTRATION.md` §4.

## 1. What was already seen before this was written (interim looks, logged honestly)

On 2026-09-14 and 09-15, descriptive only, on the census window (09-13 16:08 → 09-14 17:04 UTC):
- 810 complete positions; first-sell share 100%: 244, 40%: 176, 30%: 152, 35%: 117, 60%: 40, 17%: 23,
  20%: 21, 33%: 13; hold p50/p90/p99 = 17/67/114 slots.
- 65% of positions used their signal id's most common exit type; 5 of 53 signal ids (≥ 5 positions)
  always used one type.
- 682 of 810 positions have scorer market data covering entry → final exit.
- A median of 475 market transactions per position (n = 12, per-coin history).
- The census found that 65 of 409 doubled inter-chunk gaps contain an **attempted** sell of the same
  mint — a tick that fired and failed, not a skip.

**Not seen:** any relation between a market feature (price, flow, lead or creator sells) and any exit
decision; any profit figure per exit type.

## 2. Data

- **His transactions:** `docs/target_live/census_decoded.jsonl` plus every body fetched since, in
  `/home/mdghlas/target_wallet_live/target_bodies/bodies.jsonl`, decoded with
  `docs/target_live/decode_v3.py`. **Failed transactions are included** — they are how an attempted tick
  is told apart from a skipped one.
- **Market around each position:** the archived scorer recordings,
  `/home/mdghlas/study_archive/day5_2026-09-16/rows/` (rows: slots k = 0..20 after a trigger; tails:
  k = 21..90).
- **Window:** from tails start, **2026-09-13 14:59:44 UTC**, to the stop, **2026-09-16 17:52 UTC**. If his
  bodies before 09-13 16:08 are missing, fetch them (Helius keeps his history ≥ 60 days; ~1 credit each).

## 3. Definitions, fixed now

**Position.** His landed transactions per mint in slot order. A position opens at a landed buy while none
is open, and closes at the landed sell that leaves a token balance of 0 (`tok_post == 0` or `keep == 0`).
A landed buy while a position is open marks it **re-entry**; re-entry positions are excluded from the
primary analysis and reported beside it.

**Chunk share.** `(tok_pre − tok_post) / tok_pre` of a landed sell.

**Exit type.** The first landed sell's share, rounded to a whole percent: **D** (≥ 95%, the single dump),
**L40**, **L35**, **L30** (± 1 point), and **other** (everything else, descriptive only).

**Market join.** The scorer row on the same mint whose trigger slot `s` lies in `[entry − 30, entry]`,
taking the latest; the position is **covered** if its final exit slot is ≤ `s + 90`. Slot offset
`k = event_slot − s`. Price at a slot = `price_end_k`; flow = `net_lam_k`; lead sell = `lead_sell_lam_k > 0`;
creator sell = `creator_sell_lam_k > 0`.

**Scope.** Primary: `pump_curve` venue, covered, not re-entry, and not overlapping a scorer stream gap
(the `stream gap: slots X..Y` log lines) or the degraded windows of `DATA_LOSS_INCIDENTS.md`.
Sensitivity: all covered positions. Positions on other venues are described, never tested.

**Split.** By time, at the median entry slot of in-scope positions, computed **after** the scope filter.
Every rule is derived on the earlier half and scored once on the later half.

**Attempt versus skip.** A scheduled tick counts as **fired** if any sell of that mint — landed *or
failed* — occurs within ± 2 slots of it; otherwise **skipped**.

**Tick spacing.** Per exit type, the modal gap in slots between consecutive landed chunks, measured on the
derive half only. A tick is expected at `previous landed chunk slot + mode`.

## 4. The questions — a closed list

**Q1. Catalogue (descriptive).** Per exit type: count, share, chunk-share sequence, tick spacing, hold
length, fees and tips per position, each with n and a bootstrap interval clustered by mint.

**Q2. Is the exit type chosen at entry?** Rule derived on the derive half: each signal id with ≥ 5
positions predicts its most common type; any other signal predicts the overall most common type. Scored on
the confirm half against the baseline "always the overall most common type". A second rule adds entry size
in SOL bands (< 2, 2–4, ≥ 4). Nothing else.

**Q3. What triggers the single dump (type D)?** Positions of types D, L40, L35, L30. For each, the window
runs from `entry + 1` to its first sell slot. Four candidates, fixed:
- **C1** the matched trigger's lead wallet sells within the last 3 slots of the window (a proxy: that lead
  wallet is not necessarily the wallet he follows, and this is stated with every figure);
- **C2** the coin's creator sells within the last 3 slots;
- **C3** price at the slot before the first sell is ≤ 0.90 × price at entry;
- **C4** per-slot flow at the slot before the first sell is negative.
Measure: dump rate when the candidate fired minus dump rate when it did not.

**Q4. What makes a ladder skip a tick?** Ladder positions (L40, L35, L30), every expected tick after the
first chunk. Three predicates at the expected tick slot, fixed:
- **P1** price ≥ 1.10 × price at the previous landed chunk (the decoded rule's price half);
- **P2** per-slot flow at the tick > 0 (per-slot, **not** cumulative: the cumulative version locks positive,
  `DAY5_EXECUTION_PLAN.md` trap 4);
- **P3** P1 or P2 (the decoded rule as written).
Measure: skip rate when the predicate holds minus when it does not. Report the share of ticks that fall
past the covered 90 slots (censored) with every figure.

## 5. When a relation counts as confirmed

On the **confirm half**: the difference has the same sign as on the derive half, is at least **2 standard
errors clustered by mint**, and each arm has at least **30 events** (dumps for Q3, ticks for Q4, positions
for Q2). Otherwise it is reported as **"not established at this sample size"** — a real result, not a
failure. Tie sets, never a single winning candidate. Every figure carries n and its standard error.

## 6. What is expected to be too small, stated now

Exit types 60%, 17%, 20% and 33% run about 13–40 positions per day; they cannot reach the event floor in
three days and are described only. The four types above reach it by the stop at the rates measured in §1.

## 7. Output

`docs/study_final/results/target_exit_triggers/` — `RESULT.md` in plain language (which rule, on which
positions, what it means), the script that produced every number, and a JSON of the tables.
