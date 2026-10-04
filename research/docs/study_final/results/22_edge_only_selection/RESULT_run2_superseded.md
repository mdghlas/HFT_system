# 22 — which leads pay us, with which exit, behind which guard, in which order (2026-10-04)

Asked by the user on 2026-10-04. Declared before any figure was computed: `DECLARATION.md` (and its addendum, written
after the first run and before the second, labelled as such). Tables: `RESULT_tables.md` (run 2; run 1 is
`RESULT_tables_run1.md`), numbers `result.json`, script `select.py`. All [measured] on the five-day recording
(`00_data_layer/rows_vec.jsonl.gz`): hot lane-W triggers, 363 leads with at least 10 first-half and 5 second-half
triggers, thirds by the lead's first-half share of triggers with ≥ 2 strangers behind it in its slot (bounds 0.62 /
0.80 — the same thirds as `21_placement_levers`), every figure below from the SECOND half (10,053 triggers) unless it
says otherwise, 1 SOL, SE clustered by coin. Costs: a refused send 0.0018 SOL, a fill 0.0023 SOL beyond the study's
tips. "Arrival" = how many transactions behind the lead our copy lands in the lead's slot: 113 is the bar's arrival,
175 the trial's. "Net per SOL filled" charges the misses to the fills — the unit of the +0.081 bar.

## 1. A position-1 flip behind an uncontested lead earns nothing — the user's claim is correct

| the lead's third | share of our sends that fill at position 1 (arrival 113 / 175) | net per SOL filled, flip (113 / 175) | share of ALL position-1 fills (113 / 175) |
|---|---|---|---|
| least contested | 0.65 / 0.59 | +0.005 / −0.001 | 47% / 50% |
| middle | 0.38 / 0.32 | +0.067 / +0.060 | 28% / 27% |
| most contested | 0.30 / 0.24 | +0.081 / +0.073 | 24% / 23% |

By the trigger's own slot (position 1, no arrival effect): with no stranger behind the lead the flip earns +0.014 ±
0.003 per SOL, with one +0.035, with two or three +0.090, with four or more +0.202.

What it means: at our arrival about half of the position-1 fills we would get are behind leads nobody follows fast.
They are easy to land and earn nothing on a flip. A pass line that counts "position 1 or 2" over every lead would be
met largely by those fills.

## 2. With a five-slot hold the least-contested third does pay a little

Chosen on the first half (the best of flip, hold5, hold10, trail, ladder, flow, flowx, harvest on the low third: hold5,
+0.061 against the flip's +0.038), judged on the second:

| least-contested third | at position 1, no arrival | net per SOL filled at arrival 113 | at arrival 175 | EV per send (113 / 175) |
|---|---|---|---|---|
| flip | +0.038 ± 0.002 | +0.005 | −0.001 | +0.003 ± 0.002 / −0.001 ± 0.001 |
| hold 5 slots | +0.061 ± 0.005 | +0.032 | +0.028 | +0.021 ± 0.004 / +0.017 ± 0.004 |

On the same fills the hold beats the flip by +0.027 ± 0.006 per SOL, on each half. The reason is in §1's second
table: where nobody follows inside the slot the price does not jump in that slot; what inflow comes arrives over the
next slots (no stranger in the slot: hold5 +0.040 against the flip's +0.014).

So the least-contested third is not to be ignored outright: held five slots it nets about +0.03 per SOL filled at our
arrival — real, positive by four standard errors, and far under the +0.081 bar. Which of its leads are worth a send
is §4's gate.

Seen on both halves but NOT declared beforehand, so left to the live test's paper arms: on the middle third the hold
also beats the flip on our fills (+0.013 ± 0.006 first half, +0.019 ± 0.005 second); on the most-contested third there
is no difference (−0.014 ± 0.009, +0.001 ± 0.008).

## 3. The lead's side wallets: landing behind them pays less than behind a lead alone, and today's floor refuses it

- 32–40% of hot triggers carry at least one side buy (a wallet of the lead buying right behind it); it is a property of
  the lead (first half against second, Spearman +0.64 over 363 leads); 108 of the 363 have side buys on most triggers.
- A fill right after the side wallets earns less than a fill behind a lead that has none: +0.011 against +0.058 per SOL
  on the least-contested third, +0.087 against +0.129 on the middle, +0.124 against +0.180 on the most contested (each
  difference beyond two standard errors). The side wallets take the first part of the move. It still pays on the upper
  two thirds.
- Today's price floor (the quote right behind the lead, 25 bps) cannot tell a side wallet from a stranger: it refuses
  both. A floor that allows for the lead's OWN median side volume (over all its triggers, capped at 5 SOL; zero for a
  lead whose side wallets buy on fewer than half its triggers):

| third, arrival 113 | today's floor: fill share / EV per send / net per SOL filled | side-inclusive floor | the gain per send (paired) |
|---|---|---|---|
| middle | 0.24 / +0.016 / +0.067 | 0.32 / +0.022 / +0.069 | +0.0054 ± 0.0008 |
| most contested | 0.21 / +0.016 / +0.075 | 0.26 / +0.019 / +0.076 | +0.0033 ± 0.0005 |
| least contested | 0.31 / +0.002 / +0.007 | 0.49 / +0.003 / +0.007 | +0.0012 ± 0.0007 |

  (the same at arrival 175: +0.0046 ± 0.0008 and +0.0027 ± 0.0005 on the upper two thirds). Of the fills it adds, 81%
  are behind side wallets only (they earn +0.078 per SOL on the middle third, +0.105 on the most contested); the rest
  have a stranger ahead and still earn (+0.053, +0.025) on the upper thirds, lose on the lowest (−0.015).
- **Adopted by the declared rule:** the side-inclusive floor — a third more fills at the same net per SOL filled. Not
  tested here and not adopted: admitting a stranger on top of it.

## 4. The ranking for our use: each lead's own net per send at our arrival

Four scores computed on the first half, judged on the second (EV per send at arrival 113 with the position-1 guard):

| lead score | top third of leads: fill share / EV per send | every lead |
|---|---|---|
| its position-1 edge (today's ranking in spirit) | 0.28 / +0.030 ± 0.002 | 0.44 / +0.018 ± 0.001 |
| how contested it is | 0.30 / +0.025 ± 0.002 | |
| edge × contention | 0.30 / +0.030 ± 0.002 | |
| **its own EV per send at our arrival** (edge when nobody beats us × how often nobody does, minus the misses) | **0.51 / +0.055 ± 0.003** | |

With each lead valued under the exit of §2 (hold5 on the least-contested third, flip elsewhere):

| leads, by that first-half score | leads | arrival 113: fill share / EV per send / net per SOL filled | arrival 175 |
|---|---|---|---|
| top third | 121 | 0.60 / +0.058 ± 0.004 / **+0.097** | 0.50 / +0.046 ± 0.004 / **+0.092** |
| top half | 181 | 0.54 / +0.048 ± 0.003 / +0.088 | 0.46 / +0.037 ± 0.003 / +0.081 |
| score above zero (kept) | 276 | 0.47 / +0.032 ± 0.002 / +0.068 | 0.40 / +0.024 ± 0.002 / +0.062 |
| score zero or below (refused) | 87 | 0.37 / +0.003 ± 0.002 / +0.007 | 0.33 / +0.001 ± 0.002 / +0.002 |
| every lead | 363 | 0.44 / +0.024 ± 0.002 / +0.054 | 0.38 / +0.018 ± 0.002 / +0.047 |

- **Adopted:** rank the follow wallets by their own net per send at our arrival; refuse a lead whose score is zero or
  below ("if they don't get us money, ignore them": those 87 leads earn nothing on the held-out half).
- The top third by this ranking is not "the most contested leads": it holds 46 least-contested, 43 middle and 32
  most-contested leads. What it selects is leads where a fill is both reachable for us and worth having.
- Tie, stated: the same score computed with the flip for every lead gives a top third within one standard error
  (+0.055 ± 0.003 per send, +0.109 net per SOL filled).

## 5. What these figures are not

- An archive replay at 1 SOL. At 0.05 SOL a position the fixed fees are twenty times larger per SOL: nothing here says
  the 0.05 SOL test makes money — it says which sends would at a size where fees are small.
- §4 uses the study's ideal guard (a fill only when no stranger is ahead). No price floor can do that exactly; with
  today's floor the fill shares are about 40% lower (§3), with the side-inclusive floor about 20% lower.
- "Arrival" is a position inside the lead's slot. The trial's live fills were rarer than this replay gives at the same
  median gap (7–13% of guarded sends against 22% for today's floor at 175): copies that miss the slot are not in it.
- Non-hot lane-W wallets (exploratory, same rules): they lose at our arrival in every third; even the leads the gate
  keeps earn +0.004 per send. Nothing here changes the study's verdict on them.
- The exit for the middle third and the per-trigger form of the hold (hold when the slot stayed empty) are not settled
  here; the live test's paper arms, valued on our own fills, settle them.
