# 22 — edge-only selection: declared before any figure was computed (2026-10-04)

The user's instruction (2026-10-04): do not remove wallets for being under the +8.1% bar, but take nothing that loses to
fees or breaks even; for the least-contested leads test exits other than the flip ("hold for some slots or something
else"), and ignore them if nothing pays; let the scorer give the lead's side wallets and see whether landing behind the
lead AND its side wallets (acting as position 1 after them) pays; give the optimal ranking of the follow wallets for our
use; and check the claim "a position-1 fill behind an uncontested lead has no edge".

Data: `00_data_layer/rows_vec.jsonl.gz`, lane W, in scope, the five-day window, split at the median slot (first half =
derive, second half = confirm), as `21_placement_levers/arrival_by_tercile.py` (21f). Size 1 SOL. SE = CR1 by coin.
Leads: at least 10 first-half and 5 second-half triggers in the population. Contention of a lead = the share of its
FIRST-half triggers with at least 2 non-affiliated buyers behind it in its slot (the target's landed buys removed when
the thirds are built, counted as a rival in every outcome), cut into thirds — 21e/21f's definition, unchanged.
Costs as 21f: a refused send costs 0.0018 SOL; a fill pays 0.0023 SOL beyond the study's tips. "Net per SOL filled" =
EV per send ÷ fill share (misses charged to the fills). Arrival X = index gap behind the lead; X ∈ {0, 35, 64, 113, 175}
(113 = the bar's arrival, 175 = the trial's, 64 = the target's).
Primary population: `hot` rows (the study's acting class). Secondary, reported apart and labelled exploratory: the
non-hot lane-W rows under the same rules.

## The few hypotheses, each with its decision rule

**A. "Position 1 behind an uncontested lead has no edge."** Confirmed if, on the second half, the least-contested third's
position-1 flip nets (per SOL filled, misses charged) under +0.02 at X = 113 and X = 175, while those fills are a
material share (≥ 20%) of all position-1 fills there. Reported beside: the same by the number of rivals in the
trigger's own slot (0 / 1 / 2–3 / 4+).

**B. Another exit for the least-contested third.** Arms (all already simulated in the rows, none added): flip, hold5,
hold10, trail, ladder (the target's schedule), flow, flowx, harvest_a50. The arm is chosen on the FIRST half (highest
position-1 mean on the low third) and judged on the SECOND half. "It pays" only if the chosen arm's net per SOL filled
with the position-1 guard is above 0 by 2 SE at X = 113 AND at X = 175 on the second half. Otherwise the low third is
ignored. The second-half tie set (arms within 1 SE of the best) is reported, never an argmax. The same table is shown
for the mid and high thirds for context only.

**C. Landing behind the lead and its side wallets.** Side wallets = the buys the recorder marks affiliated with the lead
in its slot (`after_buys0[..][3]`); the study's position 1 is already "after the last affiliated buy".
- C1: how often a lead's triggers carry side buys, and whether that persists from half to half (Spearman over leads).
- C2: the position-1 flip edge of triggers WITH side buys against those WITHOUT, second half, by third. "Landing behind
  the side wallets pays" if the with-side edge is not lower than the without-side edge by more than 2 SE.
- C3: the guard. TIGHT = today's floor (the quote right behind the lead, 25 bps); SIDE = the floor moved by the lead's own
  first-half median side volume (capped 5 SOL), 25 bps — the engine's `per_lead` side reference; P1 = the study's ideal
  (admit iff no stranger is ahead). For each: fill share, EV per send, net per SOL filled, on the second half, by third,
  at each X; and, for the fills SIDE admits and TIGHT refuses, how many are behind side wallets only and how many have a
  stranger ahead, with their edge. SIDE is adopted only if its EV per send is above TIGHT's by 2 SE at X = 113 and X = 175
  on the high and mid thirds AND its net per SOL filled is not lower than TIGHT's by more than 0.01.

**D. The ranking.** Four lead scores computed on the first half only: `edge` (mean position-1 flip edge — today's
ranking in spirit), `contention` (the share above), `edge×contention`, `ev113` (the lead's own first-half EV per send at
X = 113 with the position-1 guard, net of costs). Judged on the second half: the EV per send at X = 113 (position-1
guard) of the top third and the top half of leads by each score, and the Spearman of the score against the lead's
second-half EV per send. The ranking adopted is the score with the highest top-third second-half EV per send; scores
within 1 SE of it are a tie, reported as such.

Nothing else is tested. No threshold above is to be moved after the figures are seen.

## Addendum, written 2026-10-04 after the first run's tables (`RESULT_tables_run1.md`) and before the second run

Stated plainly: the items below were added AFTER seeing A–D. E1 only completes a declared rule; E2 is the lead-level
form of the user's "if they don't get us money, ignore them"; E3 is information, not a decision.

**E1. The paired form of C3's test.** C3's rule compares SIDE with TIGHT "by 2 SE"; the first run printed an unpaired SE
(an upper bound). The second run adds the per-row difference SIDE − TIGHT with its CR1 SE. The adoption rule is C3's,
unchanged, read on the paired SE.

**E2. A lead-level gate: "ignore what does not pay".** Each lead gets the exit B assigns to its third (hold5 on the low
third — B's confirmed result — flip on the other two) and a first-half score `ev113x` = its own EV per send at X = 113
with the position-1 guard, costs included, under that exit. The gate "list the lead only if `ev113x` > 0" is adopted if,
on the SECOND half at X = 113 and X = 175, the leads it refuses do not earn above 0 by 2 SE per send and the leads it
keeps do. `ev113x` also joins D's scores under the same choice rule (top-third second-half EV per send), with every
group valued under the assigned exits.

**E3. Information for the shadow arms, no decision.** The paired difference hold5 − flip on the position-1 fills at
X = 113 and X = 175, by third, on each half. Only the low third's exit was declared (B); the mid and high thirds' figures
are exploratory and are to be settled by the live test's paper arms on our own fills.

**E4. Composition.** How many low / mid / high leads the top third by `ev113` and by `ev113x` contains.

## Correction, written 2026-10-04 after run 2 and before run 3 — the population was too wide

Found by the scorer batch's cross-check (`docs/review_2026-10-03/fixes/batch7_scorer.md`, "Follow-up" (B)): runs 1 and 2
kept every hot lane-W row in scope, including triggers in the coin's creation slot (age 0: 26% of the hot rows) and rows
of unknown age. The bot never acts on those: the engine's lane-W rows require a coin age of 1 to 300 slots, an unknown
age is skipped, and a curve holding more than 60 SOL is skipped. Most of the side buys of runs 1–2 sit in creation slots
(72% of age-0 hot triggers carry one, against 18% at age ≥ 1). `21_placement_levers` (21e, 21f) used the same wide
population.

**Run 3 changes one thing: the population is the one the bot acts on** — coin age known and between 1 and 300 slots,
curve depth at most 60 SOL (unknown depth kept). Leads, thirds, costs, arms, hypotheses and every decision rule are as
declared above, read on run 3 only. Runs 1 and 2 are kept (`RESULT_tables_run1.md`, `RESULT_tables_run2.md`,
`RESULT_run2_superseded.md`) and are superseded where they differ. The thirds are recomputed inside the new population,
so their bounds may move.

## Second addendum, written 2026-10-04 after run 3 and before run 4

Run 3 (the bot's population) no longer supports B's run-2 outcome: on the least-contested third the arm chosen on the
first half is `flow`, ahead of the flip by about 0.01 per SOL and not separated from it, and the five-slot hold is not
ahead of the flip on the confirm half (+0.009 ± 0.007 on our fills). No exit separates from the flip on any third. E2
was written with "hold5 on the low third", which run 3 withdraws. **Run 4 adds one table, E5: E2's gate and ranking with
the FLIP for every lead** — the leads whose first-half `ev113` (flip) is above zero against those at or below it, on the
second half at X = 113 and X = 175, under E2's own rule (the gate is adopted if the refused leads do not earn above 0 by
2 SE per send at both arrivals and the kept ones do). Nothing else changes.

## Third addendum, written 2026-10-04 before `between_and_age0.py` was run — descriptive, asked by the user

The user: "the bot really trades only coins from 1–300 slots age? like the slot 0 creation slots we can't buy?" and "we
can land in between our follow list's wallet and its side wallets sometimes if we bid hard … the target wallet did it
before, since the side wallets don't execute atomically". Two measurements, **descriptive and exploratory — no rule is
adopted from them** (the hot age-0 rows were already seen mixed into runs 1–2, and the study's own post-hoc addendum on
age-0 wallet triggers exists in `FINAL_MATH_ENGINE.md` §2: a confirmation needs data not yet looked at):

**F. Landing between the lead and its side wallets** (the bot's population, hot, age 1–300, curve ≤ 60 SOL): among
triggers with a side buy, how far behind the lead the first side buy sits (contiguous = the next index, as in one
bundle; or further), how often a stranger — and the target — landed in between, what a fill right behind the lead
(the row's position 0) is worth against a fill after the side wallets (position 1), and the arrival curve when a copy
that arrives before the side wallets is valued at position 0 instead of position 1 (runs 1–4 valued it at position 1,
which is conservative).

**G. Wallet triggers in the creation slot (age 0)**, which the engine's lane-W rows exclude: the same hot rows at age 0
— share with side buys, position 0 and position 1 under flip, hold5 and hold10, and the arrival curve with the
position-1 guard and costs, by half. To be read beside the study's addendum (hold5 +0.092 ± 0.010 at position 1).

**H. Break-even position size (arithmetic, no hypothesis; `breakeven.py`).** The user: "what's the least SOL per
position which doesn't let us lose to fees, like make us profitable if we landed as we should". Fixed costs are per
transaction (the trial's measured 0.0044 SOL per round trip that lands, 0.0018 SOL per copy that lands and reverts;
`docs/TRIAL_REPORT_2026-09-22.md`), the study's edge is per SOL at 1, 2 and 3 SOL with its own tips (0.00211 SOL a round
trip) inside. The script takes the tips back out (g(S) = edge(S) + 0.00211 / S), extends g to small sizes on the line
through 1 and 2 SOL (our own price impact shrinks with size), and solves S · g(S) = fixed cost: once with every send
filled at position 1, once with the fill share and the fills' own edge at arrival 113 and 175. Groups as run 4 (second
half, thirds and the score from the first half); lane C `good` under hold5 and the age-0 wallet rows are added with no
arrival figure for lane C (none was studied).

**I. Wallet buys on coins older than 300 slots or of unknown age (written 2026-10-04 before `older_coins.py`; the
pooled position-1 flip of these buckets had already been seen: +0.090 ± 0.003 at age 301–3000, +0.087 ± 0.003 at
unknown age, against +0.108 inside the window).** Descriptive: by half, the position-1 flip and the arrival curve
(position-1 guard, costs as run 4) for hot rows at age 301–3000 and at unknown age, curve ≤ 60 SOL, beside the acting
window. No rule is adopted from it: the lane-W window is the study's, and a wider one needs a declared test on data not
yet seen (a paper family in the bot on triggers skipped for age only).

**J. The position size for the landing test with the target's bids (written 2026-10-04 before `size_with_bids.py`; the
user: "we can increase our position size for what lets us not lose and bid enough to know our bids don't fail the live
test for tiny bid or inappropriate tips").** Arithmetic on run 4's groups (second half; thirds and score from the first
half), no hypothesis: per send at arrival X ∈ {113, 175}, a fill (no stranger ahead at X) earns S × (flip + 0.00211)
minus the buy bid minus 0.0015 SOL of sale costs; the buy bid is the target's median landed bid for the slot's rival
band (0.0049 / 0.0094 / 0.023 / 0.039 SOL at 0 / 1 / 2–3 / 4+ non-affiliated buyers, `refute/E_relays__E-01.md`)
capped at half the win's value (0.5 × S × the lead third's position-1 edge, the user's capped rule) and never below
today's 0.0029; a send that does not fill costs 0.0018 (and, as a stress case, the capped priority share of the bid).
Sizes 0.1 / 0.25 / 0.5 / 0.75 / 1 SOL. The choice rule, fixed before the numbers: the smallest size at which (a) the
leads the scorer keeps earn more than zero per send by two standard errors at BOTH arrivals under the stress case, and
(b) the cap reaches the target's 4+ median bid (0.039 SOL) on the most-contested third.

**J, sensitivity (written AFTER J's table, labelled as such):** J's rule picked no size up to 1 SOL because its stress
case lets every miss land an expensive priority copy. The batch-11 design can bound that: big bids only as tips (a
reverted copy's tip transfer reverts) and Jito bundle tips (a losing bundle is never included), and the priority a copy
carries capped at the target's node1 median, 44M µlamports/CU ≈ 0.0046 SOL at our 105k CU limit. `size_with_bids_sens.py`
re-runs J with a miss costing max(0.0018, min(0.0046, half the capped bid)), adds 1.5 SOL, and reports the spread of
one send's result and the cumulative result of 50 and 100 sends at the 5th percentile. Not a confirmation of anything.

**J2, a check of J against the ladder as built (written 2026-10-04 after batch 11 and the edge correction, DECISIONS
102; labelled as an after-the-fact check).** J priced a fill at the target's median bid for the slot's rival band; the
built ladder bids its own: a fill in a slot with no rival is taken by the cheap copy (0.0029 SOL), a fill in a contested
slot by the costliest copy — the Jito tip, 0.287 × W, W = S × the lead third's edge, capped at 0.5 × W and 0.075 SOL; a
miss costs 0.0018 (base) or the priority cap 0.0046 (bound). `size_with_bids_built.py`, sizes 0.5 / 0.75 / 1 SOL.

**K. Our edge with the built bids, by size and exit, beside the target (written 2026-10-04 before `realistic_table.py`;
descriptive, asked by the user: "a table of our realistic edge according to these bids, and if our flip can match his
PnLs which depend on higher sizes and other exits of his").** J2's rules (the ladder as built, misses 0.0018 and the
0.0046 bound), the second half, sizes 0.75 / 1 / 3 SOL (3 = his median copy size; 3 SOL read from the rows' own 3-SOL
fills, the others on the 1–2 SOL line), arrivals 113 / 175, three exits on the same sends — flip (ours), hold5 (the
closest the rows carry to his slot-6 dump) and `ladder` (the study's model of his schedule) — for the kept hot leads, the
top third by the arrival score, and lane-C good creators (no score; their class figure 0.1003 prices the bid).

**L. Scenarios for the new system (written 2026-10-04 before `scenarios.py`; descriptive, the user asked for "what you
think we can get" across sizes, landing rates and positions).** K's rules (the ladder as built, misses 0.0046 SOL),
arrivals 35 (the fastest rival on our hot list, p50), 64 (the target's p50), 113 (the bar's) and 175 (the trial's),
sizes 0.75 / 1 / 2 / 3 SOL (2 and 3 from the rows' own 2- and 3-SOL fills), kept hot wallets (flip), good creators
(hold5), and the two together weighted by their sends; sends a day = the second half's trigger count over its span
(400 ms slots), every trigger acted, no cap. No rule is chosen from it.

**M. Our edge with the built bids, by the lead's contention third (written 2026-10-05 before `by_third_with_bids.py`;
descriptive, asked by the user: "how much our edge per sol is after our bid modifications, and how often we would land
and for which classes, the congested ones and the middle ones, i need to see the edge in sol and percentages").** J2's
rules unchanged — the ladder as built (the cheap copy, 0.0029 SOL, when no rival bought in the slot; else the Jito copy,
0.287 × S × the lead third's edge, capped at half of it and at 0.075 SOL), 0.0015 of sale costs and base fees, a miss
0.0018 or the 0.0046 priority cap — the second half, run 4's thirds and arrival score from the first half, the flip,
sizes 0.75 (the live size) and 1 SOL, arrivals 113 / 175. Cells: each third (most contested, middle, least contested) ×
(every eligible hot lead in it | the leads the scorer keeps in it), and both over every third. Per cell: sends, leads,
coins, the share of sends that fill (no stranger ahead at our arrival); on the fills: the flip per SOL before our bid,
the mean bid, the net per fill in SOL and per SOL; per send: the mean in SOL with its coin-clustered SE at both miss
costs; net per SOL filled with the misses charged to the fills. No rule is chosen from it.

**N. An allowance wider than today's on the on-chain position check (written 2026-10-05 17:35Z before
`allowance_ahead.py` was run; asked by the user: "are you sure … wouldn't let us miss any positions 1 or 2?").** Since
`0x04 guard_fill` (SYSTEM_LIVE decisions 120–122) the rule the chain enforces is exact: a copy fills iff the SOL that
entered the curve between the lead's buy and our execution is at most an allowance A. Today A is the tight floor said
in SOL (virtual SOL × 25 / 20,000, about 0.05 SOL): position 1 only. **One hypothesis:** on the most-contested third of
the hot leads the bot acts on, a larger A raises the net per send. Population, halves, thirds, the kept group and the
costs are run 4's as `by_third_with_bids.py` computes them (hot lane-W rows the bot acts on; thirds by the lead's
first-half share of triggers with at least two strangers behind it; kept = first-half arrival score above zero; a
refused send 0.0018 SOL, a fill 0.0023 SOL beyond the study's tips), the flip, 1 SOL, arrivals 113 and 175. Rules
compared, each "a fill iff the virtual SOL of the curve at our arrival less the virtual SOL right behind the lead is at
most A": today's A; A = 0.25, 0.5, 1, 2, 3, 5 SOL; and two references that are not allowances — the study's ideal guard
(no stranger ahead) and "at most one stranger ahead". A fill is valued at the row's own simulation at position
(strangers ahead + 1), as run 4 does. **Decision rule:** for each third and for the kept leads, the A with the highest
net per send at arrival 113 on the FIRST half is named; it is proposed for that group only if, on the SECOND half, its
paired gain per send over today's rule (per row, coin-clustered SE) is above zero by two standard errors at BOTH
arrivals. Every A is reported on both halves — a tie set, never the best cell alone. A pass is a proposal for a shadow
window with a per-lead allowance (the scorer's contention third), not a live change; where the test fails, today's rule
stays.

**N2. The same with the bids as built (written 2026-10-05 17:40Z, AFTER N's tables were read and BEFORE
`allowance_ahead_bids.py` was run).** N charges a fill run 4's flat 0.0023 SOL. The bot pays more on a contested
trigger: the ladder of decision 101. A fill behind strangers earns less than a position-1 fill and pays the same bid, so
N's gain may not survive it. N2 repeats N's rules under M's cost model, unchanged: a fill earns S × the flip per SOL at
its position (study tips added back, on the line through the row's 1 and 2 SOL fills at that position) minus our bid
(the cheap copy, 0.0029 SOL, when no rival bought in the slot; else the Jito copy, 0.287 × S × the lead third's edge,
capped at half of it and at 0.075 SOL) minus 0.0015 of sale costs and base fees; a send that does not fill costs 0.0018
or the 0.0046 priority cap. Sizes 0.75 (the live size) and 1 SOL. **Decision rule:** a rule wider than today's is
proposed for a group only if, on the SECOND half at 0.75 SOL, its paired gain per send over today's rule is above zero
by two coin-clustered standard errors at BOTH arrivals and at BOTH miss costs; the rule named for the test is the one
with the highest first-half net per send at arrival 113, 0.75 SOL, miss 0.0018, among "at most one stranger ahead" and
A = 0.5, 1, 2, 3, 5 SOL. Every rule is reported. N2 governs over N where they differ: it is the cost model the bot has.

**O. Leads that buy alone against leads that buy with their own companions, by our arrival (written 2026-10-05
18:58Z before `alone_or_with_companions.py` was run; descriptive, asked by the user after the first live sends: "we
dont need to act on the uncongested wallets, we need ones with inflow only after our lands").** The first live run
(SYSTEM_LIVE decision 126; 24 wallet copies) showed that half of the triggers had the lead's own companion wallets
buying within a few places of it, that a fill behind them was worth about nothing, and that a fill behind a lead
that bought alone was worth +18% of the position. On the archive: hot lane-W triggers the bot acts on, run 4's
eligible leads, split by the lead's FIRST-half share of triggers that carry a side buy (the rows' own side flag) —
"alone" at most 0.10, "sometimes" up to 0.50, "mostly with companions" above — and, as a second split, by whether THIS
trigger carries a side buy. SECOND half, 0.75 SOL, M's cost model (the bids as built), today's rule (a fill iff the
SOL entered between the lead and our arrival is within the 25 bps allowance), arrivals 35, 64, 113, 175, 250 and 350
places behind the lead. Per cell: leads, sends, the share that fills, net per send at both miss costs with its
coin-clustered SE, net per SOL filled. No rule is chosen from it; a selection rule would be declared separately.

**P. An allowance for the lead's OWN side wallets on the on-chain check (written 2026-10-05 19:17Z before
`side_allowance.py` was run; asked by the user: "the target wallet landed in between the follow wallet and its side
wallets sometimes, so optimize our guards and buy TXs upon that, we dont need too strict rules which make us lose some
congested trades").** Today's rule refuses a copy as soon as more than about 0.05 SOL entered behind the lead — so a
lead's own companion wallets, buying in the same breath, cost us every such trigger (O: they fill 1–6%). **One
hypothesis:** letting the lead's own usual side volume in ahead of us raises the net per send. Population, halves,
thirds, costs: O's (second half judged, 0.75 SOL, the bids as built, a miss 0.0018 or 0.0046). Rules, each "a fill
iff the SOL entered between the lead and our arrival is at most A": today's A; **side50** = today's + the lead's
first-half MEDIAN side SOL over its triggers that had a side buy (0 for a lead that never had one), capped at 5 SOL;
**side75** = the same with the 75th percentile; **side75+1** = side75 plus, on the most-contested third only, the
lead's first-half median size of the first stranger, capped at 5 SOL. A fill is valued at the row's simulation at
position (strangers ahead + 1) — position 1 is "behind the lead and its side wallets" in the rows. **Decision rule:**
the rule with the highest first-half net per send at arrival 113 (miss 0.0018) is named; it is adopted only if, on
the SECOND half, its paired gain per send over today's rule is above zero by two coin-clustered standard errors at
arrivals 113 AND 175 and at both miss costs. Arrivals 35, 64 and 250 are reported beside them, and the three lead
groups of O apart. A pass is a rule for the bot's `fill` guard (the allowance from the scorer's per-lead side
volume), to be run in shadow before it is sent.

