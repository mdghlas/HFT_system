# 22 — which leads pay us, with which exit, behind which guard, in which order (2026-10-04)

Asked by the user on 2026-10-04. Declared before any figure was computed: `DECLARATION.md`, with two addenda and one
**correction**, each written before the run it governs and labelled as such. Tables: `RESULT_tables.md` (run 4, the one
that decides), numbers `result.json`, script `select.py`. Earlier runs are kept: `RESULT_tables_run1.md`, `_run2.md`,
`_run3.md`, and `RESULT_run2_superseded.md` (this page as first written on run 2).

**The correction, first.** Runs 1 and 2 used every hot lane-W row in scope — the population of `21_placement_levers`
(21e, 21f). A quarter of those rows are triggers in the coin's creation slot (age 0) and the bot never acts on them: the
engine's lane-W rows take a coin 1 to 300 slots old on a curve of at most 60 SOL. Found by the scorer batch's
cross-check, not by this study. Runs 3 and 4 use the bot's own population, and three of run 2's conclusions do not
survive it (§2, §3, and the size of §4). **Everything below is run 4.** All [measured] on the five-day recording
(`00_data_layer/rows_vec.jsonl.gz`): hot lane-W triggers the bot would act on, 143 leads with at least 10 first-half and
5 second-half such triggers, thirds by the lead's first-half share of triggers with ≥ 2 strangers behind it in its slot
(bounds 0.70 / 0.88), figures from the SECOND half (3,636 triggers) unless stated, 1 SOL, SE clustered by coin. Costs:
a refused send 0.0018 SOL, a fill 0.0023 SOL beyond the study's tips. "Arrival" = how many transactions behind the lead
our copy lands in the lead's slot: 113 is the bar's arrival, 175 the trial's. "Net per SOL filled" charges the misses
to the fills — the unit of the +0.081 bar.

## 1. A position-1 flip behind the least-contested leads earns little — the user's claim holds in substance

| the lead's third | at position 1 with no delay | share of our sends that fill at position 1 (arrival 113 / 175) | net per SOL filled (113 / 175) | share of ALL position-1 fills (113 / 175) |
|---|---|---|---|---|
| least contested | +0.092 | 0.40 / 0.36 | **+0.024 / +0.013** | 41% / 44% |
| middle | +0.140 | 0.25 / 0.20 | +0.065 / +0.057 | 33% / 32% |
| most contested | +0.194 | 0.21 / 0.16 | **+0.094 / +0.089** | 27% / 25% |

By the trigger's own slot (position 1, no delay): no stranger behind the lead +0.029 ± 0.008 per SOL; one +0.054; two
or three +0.111; four or more +0.222.

Read against the declared test (under +0.02 at both arrivals, and at least 20% of the fills): met at 175 (+0.013), just
missed at 113 (+0.024). So: not literally "no edge" — landed with no delay those leads pay +0.09 — but at the arrivals
we have, the least-contested third pays a quarter to a seventh of the most-contested third, and it is 41–44% of all the
position-1 fills. A pass line that counts position 1 or 2 over every lead is met largely by fills that earn little.

## 2. No other exit rescues them (run 2's "hold five slots" is withdrawn)

On the least-contested third, position 1, per SOL: flip +0.095 ± 0.006, hold5 +0.097 ± 0.008, hold10 +0.092, trail
+0.096, ladder +0.090, flow +0.104 ± 0.007. The arm chosen on the first half is `flow`; with the guard and costs it nets
+0.034 / +0.021 per SOL filled at arrival 113 / 175 against the flip's +0.024 / +0.013 — ahead by about 0.01, not
separated. The five-slot hold is not ahead of the flip on the confirm half (on our fills: +0.025 ± 0.011 first half,
+0.009 ± 0.007 second). On the middle third every arm is inside one standard error of the flip; on the most-contested
third the flip, hold10, trail, ladder and flow tie and hold5 is behind. **The study's exit stands: flip.** The hold's
advantage in run 2 came from creation-slot triggers.

## 3. The lead's side wallets: landing behind them pays about half as much, and a wider floor gains nothing

- In the bot's population 19–21% of hot triggers carry a side buy (a wallet of the lead buying right behind it); it is a
  property of the lead (first half against second, Spearman +0.55), but only 6 of 143 leads have side buys on most of
  their triggers. (In the wide population it was 32–40% and 108 of 363: creation-slot bundles.)
- A fill right after the side wallets earns less than a fill behind a lead that has none: +0.053 against +0.104 per SOL
  on the least-contested third, +0.087 against +0.154 on the middle, +0.146 against +0.211 on the most contested (each
  beyond two standard errors). It still pays; the side wallets take the first part of the move.
- A price floor that allows for the lead's own median side volume changes nothing measurable (paired, per send:
  −0.0001 ± 0.0001 over all leads): the leads with regular side wallets are too few. **Not adopted; today's floor stays.**
- What today's floor costs against the study's ideal guard: at arrival 113 it fills 0.22 of sends against 0.28 and earns
  +0.013 per send against +0.016, at the same net per SOL filled (+0.058 against +0.056).

## 4. The ranking for our use: each lead's own net per send at our arrival

Four scores computed on the first half, judged on the second (EV per send at arrival 113, position-1 guard):

| lead score | Spearman with its second-half EV per send | top third of leads: fill share / EV per send |
|---|---|---|
| its position-1 edge (today's ranking in spirit) | +0.24 | 0.20 / +0.023 ± 0.003 |
| how contested it is | +0.21 | 0.21 / +0.017 ± 0.003 |
| edge × contention | +0.25 | 0.20 / +0.024 ± 0.003 |
| **its own EV per send at our arrival** (its edge when nobody beats us × how often nobody does, minus the misses) | **+0.35** | **0.36 / +0.030 ± 0.004** |
| every lead | — | 0.28 / +0.016 ± 0.002 |

| leads, by that first-half score | leads | arrival 113: fill share / EV per send / net per SOL filled | arrival 175 |
|---|---|---|---|
| top third | 47 | 0.36 / +0.030 ± 0.004 / **+0.082** | 0.31 / +0.022 ± 0.003 / **+0.070** |
| top half | 71 | 0.34 / +0.027 ± 0.003 / +0.078 | 0.29 / +0.019 ± 0.003 / +0.065 |
| score above zero | 103 | 0.30 / +0.021 ± 0.002 / +0.070 | 0.25 / +0.015 ± 0.002 / +0.059 |
| score zero or below | 40 | 0.23 / +0.0045 ± 0.0019 / +0.019 | 0.19 / +0.0023 ± 0.0018 / +0.012 |
| every lead | 143 | 0.28 / +0.016 ± 0.002 / +0.056 | 0.23 / +0.011 ± 0.002 / +0.046 |

- **Adopted: rank the follow wallets by their own net per send at our arrival.** The top third nets +0.082 per SOL
  filled at the bar's arrival and +0.070 at the trial's, against +0.056 / +0.046 for the list taken whole. It is not
  "the most contested leads": the top third holds 22 least-contested, 13 middle and 12 most-contested leads.
- **The gate "score zero or below → not listed": by the declared test it does NOT pass** — the 40 leads it refuses
  still earn above zero by two standard errors at arrival 113 (+0.0045 ± 0.0019 per send, +0.019 per SOL filled); at
  175 they are at about zero (+0.0023 ± 0.0018, +0.012). They are leads at about break-even. The user's rule ("nothing
  that loses to fees or breaks even") refuses them; the statistics say they are slightly positive if our arrival
  reaches 113. The scorer keeps the gate on by the user's rule, with one flag to re-admit them.

## 5. What these figures are not

- An archive replay at 1 SOL. At 0.05 SOL a position the fixed fees are twenty times larger per SOL: nothing here says
  the 0.05 SOL test makes money — it says which sends would at a size where fees are small. The size at which the
  fixed fees are cleared: `RESULT_addenda_F_to_I.md` §H (0.08–0.105 SOL at the bar's arrival on the leads kept).
- §4 uses the study's ideal guard (a fill only when no stranger is ahead); today's floor fills about a fifth fewer.
- "Arrival" is a position inside the lead's slot. With today's floor at arrival 175 the replay fills 12–17% of sends on
  the upper two thirds — the trial's 7–13% — but values those fills at +0.055 to +0.086 per SOL, where the trial's
  nine guarded fills earned about +0.008 gross. The replay is the optimistic reading; the live test is the measure.
- 143 leads and 3,636 held-out triggers: the thirds hold 47 leads each. Figures between thirds differ by many standard
  errors; figures between exits inside a third mostly do not.
- `21_placement_levers` (21e, 21f; DECISIONS 72) was computed on the wide population. Its direction holds here (the
  edge rises with contention; arrival is the lever) but its numbers are not the bot's: on the bot's population the
  position-1 edge by third is +0.092 / +0.140 / +0.194 (there +0.038 / +0.117 / +0.166), and the most-contested third
  nets +0.094 at the bar's arrival and +0.089 at the trial's (there +0.081 / +0.073).
- Non-hot lane-W wallets (exploratory, same rules, same population, 539 leads): they lose at our arrival in every third
  (−0.006 / −0.007 per send over all of them), and even the 180 whose first-half score was above zero earn about nothing
  on the second half (+0.0012 ± 0.0011 per send at arrival 113, −0.0015 ± 0.0010 at 175). The study's verdict on them
  is unchanged; what a consistent-neutral wallet is worth to us is decided wallet by wallet by the scorer's score.
