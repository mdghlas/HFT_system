# Findings so far (running log; each entry written as the step finished; the final report supersedes this)

## Data layer (00) — 2026-09-17 00:40 UTC
- 592,411 in-scope rows in the five-day window (W 554,117 of which 42,249 at age 0; C 38,294). Median slot
  447,073,190 ≈ 09-14 21:02 UTC; halves 75 h / 45 h. 381,777 tails joined to vector rows.
- Holder-reward labels: from the rows (v5), by date (v4 before 09-12 15:24), and from chain for 3,968 coins
  (byte 124 of the bonding curve; validated 40/40 + 40/40). 1,632 zero-creator rows excluded by rule.
- Coverage from the slot clock: 3.76% of slots lost in the window; the 09-14 stalls sit in the first half; 36
  of the second half's 45 h are v1-blind. One slot number = 317 ms of wall time on average (not 350).

## H1, the skip mechanism (01) — confirmatory, primary cell lane C × good
- Flow condition (cumulative all-wallet buying > 0): forward 4-slot log-return is LOWER when it holds:
  −0.0129 ± 0.0019 derive, −0.0141 ± 0.0028 confirm (910 discordant rows), same on clean and pre-v1.
- Price condition (≥ 1.10× the previous slot): −0.0092 ± 0.0052 derive, +0.0034 ± 0.0032 confirm: zero.
- Neither adopts (bar: positive on derive, family-wise p ≤ 0.05 on confirm). The secondary cells agree
  (unknown-class creators: flow −0.0072 ± 0.0008; hot wallets ≥ 2 SOL: flow +0.0084 ± 0.0049, price +0.0027
  ± 0.0073, tied with zero). Interpretation stays as logged: no reversion control, so "the premise does not
  hold on these rows", not "the rule is backwards".

## Consistency gate (05) — C2 criterion 2
- Lane W, ≥ 5 prior coins, held-out half: consistent wallets +0.0670 ± 0.0022 per SOL (n 1,443, 84% positive)
  against not-consistent −0.0095 ± 0.0009 (n 3,314, 25% positive); separation +0.0765 ± 0.0022 (bootstrap
  0.0017). Pre-v1 held-out: +0.0573 vs −0.0097. ≥ 10 coins: +0.0623 vs −0.0121.
- Lane C, ≥ 5 launches: +0.0617 ± 0.0048 (n 82) vs −0.0164 ± 0.0014 (n 219); separation +0.0782 ± 0.0048.
- Criterion 2 PASSES in every run. Edge here = the 1 SOL flip at fill position 1 (an idealised fill).

## H2, holding one more slot on the skip signal (02) — confirmatory, logged 2026-09-16 21:35 UTC (finished 21:21 UTC)
- Primary cell lane C × good, hold_6 base: the deferral adds nothing. All-wallet flow arm derive −0.0010,
  confirm +0.0011 ± 0.0009 (family-wise p 0.15); net-flow arm derive −0.0009, confirm +0.0020 ± 0.0010
  (p 0.03) — sign flips between halves, so neither adopts. Clean period and pre-v1: both arms negative.
- Secondary lane C × unknown: +0.0014 to +0.0020 ± 0.0004 on every slice (p ≤ 0.001) — consistent but
  worth 0.2% per SOL, and a secondary cell cannot adopt on its own. Full tables in 02_H2_hold_extension/RESULT.md.

## H3–H5, do the v3 gates still hold (03) — descriptive, logged 2026-09-16 21:35 UTC (finished 21:20 UTC)
- H3a (hold5 beats flip on good creators with G < 0.5 SOL): +0.0279 ± 0.0040 whole window (n 5,560), passes;
  derive half +0.0167 ± 0.0042 does not reach v3's +0.030.
- H3b (blanket G rule loses to hold5): −0.0172 ± 0.0025, passes.
- H4 creator classes keep their sign but the levels are lower than v3: good +0.0424 ± 0.0034 (v3 +0.11),
  bad −0.0188 ± 0.0009, unknown +0.0108 ± 0.0011. Class ordering holds; magnitudes do not.
- H5 hot − cold wallets (lane W ≥ 2 SOL): +0.1248 ± 0.0060 (hot 3,880, cold 28,181), overlapping v3's range.
  The hot-wallet flip alone earns +0.13 per SOL at position 1 — the idealised fill.

## W0–W3, the wallet list (04) — confirmatory, finished 2026-09-16 21:32 UTC
- W0 passes: wallets registered before the median, judged only after it (1,508 wallets, ≥ 5 coins), earn
  +0.0550 ± 0.0012 per SOL over the same-cell crowd (76% positive); the 221 still on the stop's list +0.1008
  ± 0.0019 (98% positive). Before the v1 blind window: +0.0276 ± 0.0026 (list members +0.0842 ± 0.0054).
- W1 (busy share) does not separate: −0.0077 ± 0.0033 between the extreme bands, matching the look's ≈ 0.
- W2 separates harder than the look: wallets whose own entries were in profit before the median earn
  +0.0681 vs +0.0174 for those under water (difference −0.0507 ± 0.0021 against the look's −0.019), so
  "passes" is False only because the look's point sits outside 2 SE — the direction is the same and stronger.
- W3 likewise: wallets with age-0 (creation-slot) triggers earn +0.0183 vs +0.0588 (−0.0405 ± 0.0024, look
  −0.033). Own-profit history and no creation-slot buying are the two gates that separate; busy-ness is not.

## The target's positions and exits (07, 09) — exploratory, finished 2026-09-16 21:40 UTC
- 2,812 positions from his 46,985 transactions; 2,688 on the curve, 124 on PumpSwap; 501 quoted in a non-SOL
  asset; 2,397 curve positions covered by a row + 90-slot tail; 1,778 in scope for the exit study (split 889/889).
- Exit types: single dump 28% (hold p50 6 slots), L35 27% (3 chunks, ticks 9 apart, hold p50 26), L40 23% (2
  chunks, ticks 6 apart, hold 16), L30 14% (6 chunks, ticks 8 apart, hold 54), other 8%.
- The type is only weakly chosen at entry: knowing the signal id predicts the type 33.5% ± 1.6 (always-dump 25%).
- What triggers the single dump (confirm half): the creator selling in the last 3 slots (+0.27 ± 0.08) and price
  ≤ 0.90× entry (+0.23 ± 0.08) — both CONFIRMED; the lead wallet's sell and negative flow are not established.
- **The late-sell condition (B.5):** at a scheduled ladder tick, he holds 40% of the time. Price ≥ 1.10× the
  previous landed chunk is the confirm-half tie-set leader on its own: held 69% when true vs 33% when false
  (+0.36 ± 0.03, precision 0.69, recall 0.33, fires on 19% of ticks). A ≥ 1 SOL buy in the last 3 slots (+0.26
  ± 0.03) and per-slot net buying (+0.13 ± 0.03) also separate but are dominated. Time since entry ≥ 30 slots
  makes holding LESS likely (−0.31 ± 0.02). 147 of 627 held ticks have no candidate true.
- Dynamic chunking (descriptive): when price is ≥ 1.1× entry at the first sell, the first chunk is smaller
  (0.44 vs 0.75 when < 0.9×), dumps are rarer (9% vs 59%) and holds longer (24 vs 6 slots), on both halves.

## The target's entries, follow list and sizing (08) — exploratory, finished 2026-09-16 21:39 UTC
- **He copies wallets in every lane.** Of 2,791 landed entries, a tracked wallet's buy in the same slot or the
  slot before explains 93% of lane-1 entries, 89% of lane 0 and 85% of lane 16 (confirm half: 98 / 91 / 86%);
  the coin's creation itself, a repeat creator or a large stranger's buy explain ~0%. His "creation snipes"
  are copies of tracked wallets that buy at age 0–1 (lane 1: 636 of 1,288 entries at age 0, 199 at age 1;
  curve < 5 SOL; quiet coins). This corrects the reading in CLAUDE.md §4: lane 1/0 is not a creator strategy.
- His list: 18 wallets named in guards + 159 inferred from signal ids = 177 tracked wallets.
- **Copy rule (confirm half, 9,775 tracked-wallet triggers):** copy rate rises with their size (0.5–1 SOL 5%,
  1–2 SOL 26%, 2–3 SOL 28%, 3–5 SOL 31%), with age (age 0: 77%, age 1: 43%, age 2–5: ~0–1%, older: 10–13%),
  with a thin curve (< 5 SOL: 30% vs 11–15%), first buy on the coin (17% vs 7%), and quiet coins (0 other
  wallets in 5 slots: 31%; 6+: 12%). Attempt rates are 2–3× the landed rates (his landing rate is ~40%).
- **Delay and size:** 94% of landed copies land in the tracked wallet's own slot (1,476 of 1,574), index gap
  p50 0; his size / their size p10–p50–p90 = 1.00 / 1.01 / 3.5 — he mirrors their size.
- **Sizing:** the signal id explains 86% of size variation on the confirm half and the tracked wallet's size
  band 50%; lane 20%, age 9%, curve 9%, hour of day 0.4%. 80% of entries sit at their signal's modal size.
  Ladder by lane: lane 16 = 3.0 / 2.0 / 5.0 / 4.0 / 3.5 / 2.5 / 4.5 SOL; lane 1 = 1.8 / 3.0 / 1.2 / 4.2.

## Tails exit replay, honest universe (06) — finished 2026-09-16 21:34 UTC
- Registered-before-median entities judged after it, position-1 fill, tails era: lane C tie set {hold5, hold6}
  at +0.0857 / SOL (1 SOL), flip +0.0513 (hold5 − flip +0.0343 ± 0.0041, 1,548 discordant); at 3 SOL hold5
  +0.0773. Lane W: tie set {flip, hold5, hold6, hold7}, flip +0.0525 (1 SOL), +0.0484 (3 SOL).
- Deployed list at the stop (circular): lane C hold6 +0.160, lane W flip +0.103 — flattered ~2×.
- The skip overlay on the leaders: price-only −0.009 ± 0.003 on hold6 (deployed C), all-flow −0.013 ± 0.004;
  cap-1 +0.001 ± 0.002 — nothing to adopt, consistent with H1/H2.

## His exit rule on our follow-list tails (10, B.6) — out of sample by construction, finished 2026-09-16 22:00 UTC
- His schedules from the derive half of his positions: single dump at slot 6 (D); 40% at slot 1 then the rest at
  7 (L40); 35% at 1, rest at 9 (L35); 30% at 10 then 18/16/17/18% every 8 slots, rest at 50 (L30). Lane mix:
  creation copies 49% D / 26% L40 / 23% L35; older-coin copies 52% L30 / 29% L35 / 17% L40.
- **The late-sell condition (price ≥ 1.10× the previous chunk → hold to the next tick) loses on our tails in
  every family and on both halves.** Honest lane C, 1 SOL: cond − base = −0.008 ± 0.002 on his dump,
  −0.016 ± 0.006 (L40), −0.021 ± 0.006 (L35), −0.020 ± 0.005 (L30); second half −0.009 / −0.019 / −0.025 /
  −0.024. Lane W: −0.001 ± 0.001 on the dump, −0.006 to −0.010 ± 0.003 on the ladders (L30 separated below zero). It describes what he does; it does not pay for us.
- **His ladders lose to a plain 5-slot hold on creators:** honest lane C hold5 +0.0857 ± 0.0118 (n 2,205);
  his L35 −0.016 ± 0.003, L40 −0.018 ± 0.003, L30 −0.043 ± 0.006 against it; his dump-at-6 ties with hold5/hold6
  (−0.001 ± 0.002). Overall tie set: {hold5, hold6, his_D, his_D+cap1, his_D+protect}. Second half the same.
- **Lane W: flip leads and nothing beats it:** honest flip +0.0525 ± 0.0031 (n 39,114); his dump −0.003 ± 0.002
  (tied), his L40 −0.003 ± 0.001 and L35 −0.004 ± 0.002 (just separated below). Overall tie set = {flip, hold5,
  hold6, hold7, his_D and variants}. At 3 SOL the same ordering, ~0.3–0.5 points lower.
- Verdict for the engine: fixed exits — lane C hold5 (tie set hold5/hold6), lane W flip (tie set flip/hold5–7);
  no skip overlay; his late-sell condition is not adopted.

## Where the edge is (11, rerun 22:08 UTC with closing chunks priced) — exploratory for his side, stored sims for ours
- **His positions, market-priced (1,817 covered):** copies +0.032 ± 0.010 net per SOL (n 673, win 0.47), creation
  copies −0.006 ± 0.006 (n 1,144, win 0.34). This prices every chunk at the end-of-slot reserves AFTER his own
  sale and sells marginally into them again, so it double-counts his impact and is a lower bound; it is not
  comparable to the census's +0.081 (real SOL balance deltas), which stays the bar. What it does show: index gap
  0–10 behind the trigger is where his money is (copies +0.041 ± 0.016, snipes +0.020 ± 0.012) and 200+ behind is
  negative (snipes −0.042 ± 0.013); his single dumps are loss cuts (−0.101 ± 0.005, win 0.11), L35 +0.062 ± 0.011.
- **Ours (honest universe, stored sims, 1 SOL):** lane W position 1 flip +0.0528 ± 0.0031 (n 39,926; hot wallets
  +0.1245 ± 0.0031, cold +0.0281 ± 0.0011); position 2 +0.0250; end-of-slot −0.0113. Speed p1 − p2 = +0.0277 ±
  0.0012, p1 − late +0.0640 ± 0.0028; selection (list − every trigger) +0.0427 ± 0.0033; exits: flow − flip
  +0.0030 ± 0.0009, hold5 − flip −0.0014 ± 0.0018, ladder −0.0070, trail −0.0093. Lane C: p1 flip +0.0508 ± 0.0078,
  hold5 +0.0856 ± 0.0117 (good creators flip +0.0573 ± 0.0028, n 2,010); p1 − p2 +0.0344 ± 0.0036; selection
  +0.0403 ± 0.0079; hold5 − flip +0.0348 ± 0.0077. Size: 3 SOL − 1 SOL = −0.0042 (W) / −0.0048 (C) per SOL.

## Addendum, exploratory (declared 22:40 UTC, after the report): his lane-1 kind of trigger on our list — age-0 wallet buys
- Correction: 06 and 10 dropped every lane-W row with age 0 OR unknown age (53,707 tails-era rows); all of them carry a
  position-1 fill. The claim in C.2 that they had none was wrong. Rerun of 10 on lane-W rows at age 0 exactly
  (the wallet bought in the coin's creation slot), honest universe, n 4,426 triggers on 2,538 coins:
- **On age-0 triggers holding beats the flip:** hold6 +0.0949 ± 0.0116, hold5 +0.0921 ± 0.0104, flip +0.0495 ±
  0.0059 (second half: hold5 +0.1041 ± 0.0127, flip +0.0598 ± 0.0071; pre-v1: hold6 +0.0532, flip +0.0383). Tie set
  {hold5, hold6, hold7}; his dump-at-6 is hold6. At 3 SOL hold6 +0.0857 ± 0.0107.
- His late-sell condition with ONE deferral on the dump (hold to 6, hold once more if price ≥ 1.10× the previous
  slot) adds +0.0036 ± 0.0014 on the whole set, +0.0039 ± 0.0044 on the second half — not confirmed; repeated
  deferral costs −0.0095 ± 0.0025; his ladders L35/L40 cost −0.019 / −0.021 against hold6; the conditional
  dump-or-ladder families (check at slot 5) sit below hold6 too. So on the trigger type he lives on, the exit that
  pays for us is a fixed 5–6 slot hold, and "hold while green" is worth at most +0.4 points once, not confirmed.
- This is the first honest figure for his lane 1 on our data: +0.09 per SOL at position 1 in the creation slot,
  above the +0.081 bar, before the landing test. Selection by W3 (wallets WITH age-0 history earn less per wallet at
  the flip) and this (age-0 triggers earn more per trigger with a hold) measure different things and both stand.

## Session 3 (2026-09-17) — correction, the congestion-entry test, the hot class by size

- **Correction (wording, not numbers):** the report called fill position 2 "one slot late". It is not. The
  recorder's definition (scorer/src/recorder.rs, study_v3 SPEC): position 0 = directly behind the trigger's buy;
  position 1 = behind the trigger and its own side wallets, nobody else ahead; position 2 = one other buyer also
  ahead; late = the END of the trigger's slot. Every priced entry is inside the trigger's own slot. Fixed in
  FINAL_MATH_ENGINE.md, RECOMMENDATIONS.md C.5, make_engine.py (JSON regenerated). docs/STREAMS_AND_LATENCY.md:76
  and docs/STUDY_TO_ENGINE.md:20 carry the same phrase from before the study ("one slot late is negative") —
  the honest reading is "the end of the trigger's slot is negative".
- **14 — congestion entry from a post-execution stream (the user's idea; exploratory; PLAN.md written before
  looking).** Unit = one (coin, slot) with a crowd buy, 365,083 units on 27,267 coins; signal = distinct wallets
  in the last 5 slots and their net SOL; fill = end of slot s, s+1 (primary), s+2; hold 1/5/10; 1 SOL, study costs.
  Result: **no cell of the 30 is positive on the derive half at any fill, including zero latency; the declared rule
  derives nothing; rejected.** Every unit: −0.024 ± 0.0003 (land one slot after, hold 5), −0.018 at zero latency.
  More congestion is worse, not better: 21+ wallets −0.028 ± 0.003 (both halves), 10+ net SOL −0.037 ± 0.004 /
  −0.028 ± 0.004; the win rate rises with congestion (0.11 → 0.37) while the mean falls (fewer, larger losers).
  Best cell at zero latency (3–5 wallets, 10+ SOL): −0.010 ± 0.007 first half, −0.000 ± 0.010 second. Same sign
  as the confirmatory mechanism test (forward return is lower when buying is still positive, −0.014 ± 0.003).
- **15 — the walk-forward hot-wallet class on EVERY in-scope trigger (no list), by size and fill (descriptive).**
  53,589 triggers, 11,835 coins, ~10,700 a day. Position 1: flip +0.088 ± 0.002 / +0.090 ± 0.002 (first / second
  half), hold5 +0.091 ± 0.003 / +0.103 ± 0.002; 2 SOL flip +0.084 / +0.087; 3 SOL flip +0.081 / +0.083, hold5
  +0.083 / +0.095. Coin age ≥ 1: flip +0.102 / +0.103 at 1 SOL, +0.094 / +0.095 at 3 SOL. One other buyer ahead
  (position 2): flip +0.048 / +0.049, hold5 +0.051 / +0.061. End of the trigger's slot: flip −0.006 / −0.005,
  hold5 −0.002 / +0.007. The class needs no follow list (rule known at trigger time from the wallet's own prior
  outcomes) and is stable across the halves; all of it lives in the first one or two fills behind the trigger.

## Session 3, part 2 (2026-09-17) — the fetch, skilled-or-lucky, his deferrals valued, exits after his costs

- **16 — B.4 fetch DONE (user's go).** 254 of the 260 uncovered positions fetched (6 had no anchor signature);
  11,712 RPC calls, 0 errors; conservative ledger 117,120 of the 300,000-credit cap (documented cost 1 credit per
  call). Validation before the run: 3 recorded coins reproduced exactly (21/21 slots each). About 40% of active slots
  carry only other bots' no-op transactions on the curve (successful, no trade): a fill pass tried up to 15
  signatures per slot and priced 128 more; the rest are genuine no-trade slots, carried forward.
- **17 — what his own "hold while green" returned, on his own positions (3,403 scheduled ticks, 106 fetched long
  ladders included).** When he holds past a tick he sells ~7 slots later (p90 16). His real deferrals returned
  +1.8% ± 0.6 on the deferred chunk, median −0.25%, only 42% of them gained. On green ticks (price ≥ 1.10× the
  previous chunk) his real deferrals: +2.4% ± 1.4, median −2.3%, 39% gained. Policy view, independent of his choice:
  deferring EVERY green tick by one spacing +4.9% ± 0.9 (derive +3.3 ± 1.3, confirm +6.0 ± 1.2), every non-green tick
  ~+1.5%, every tick +2.0% ± 0.3. His timing adds nothing: a one-spacing deferral returned +2.1% ± 0.5 where he held
  and +2.0% ± 0.3 where he sold. From 30 slots after entry deferral is worth ~0 (+0.3% ± 1.0 real) — and that is
  where he stops doing it. On the fetched long positions: +7.4% ± 3.8, median −0.7% (a few runners).
  Reading: on HIS laddered coins (survivors of his slot-6 cut, age 0–1, 3 SOL, 35–40% already banked) holding longer
  has a positive mean carried by a minority of runners; the green candle raises that mean but most green deferrals
  still sell lower. On OUR triggers the same rule lost on both halves (step 10), except a single deferral on
  age-0 triggers (+0.4 points, not confirmed).
- **18 — skilled or lucky (gates from the first half only, judged on the second).** 3,739 wallets with ≥ 5 coins
  before and ≥ 3 after: rank correlation before ↔ after **+0.71**; top before-quintile +0.132 → +0.101 ± 0.004 after,
  92% of wallets positive; bottom quintile −0.034 → −0.021, 12% positive. Share of an n-coin record that is signal:
  0.72 at 5 coins, 0.84 at 10, 0.91 at 20, 0.96 at 50. Gates judged after: no gate +0.011 (43% of wallets positive);
  consistency gate +0.053 ± 0.001 (1,651 wallets, 84% positive); lower bound (edge − 2·SE > 0 on ≥ 10 coins) +0.065
  ± 0.002 (553 wallets, 92%); both +0.066 (540 wallets; 493 without dev-side); NOT consistent −0.008 (25%).
  **Hot buys of gated wallets: +0.137 ± 0.004 next-slot sale, +0.132 ± 0.005 hold 5 (577 wallets, ~4,260 triggers a
  day; with the lower bound too: 267 wallets, ~2,780 a day, same edge); 2 SOL +0.132, 3 SOL +0.126.** Hot buys of
  wallets with under 5 coins of history: +0.077 ± 0.004. Dev-side wallets (≥ 3 coins, ≥ half from one creator):
  +0.030 ± 0.003, 56% positive; removing them from a gated list changes it by < 0.001.
- **19 — our exits after landing costs at his level.** His own transactions on SOL curves, 75.2 h: per landed buy,
  priority fee mean 0.0484 SOL (median 0.0038, p90 0.12), tip mean 0.0453 (median 0.0011, p90 0.11), plus 0.0280 of
  fees on failed buy copies (2.4 failed per landed); per landed sell 0.0008. All-in 4.5% of his entry SOL at a mean
  entry of 2.74 SOL = 0.1225 SOL per position for one buy + one sell. At that AVERAGE cost: gated-hot next-slot sale
  +0.016 at 1 SOL, +0.071 at 2, **+0.086 at 3 SOL (+0.26 SOL a trade)**; hold 5: +0.011 / +0.066 / +0.081; good
  creators hold 5 at 3 SOL +0.055; age-0 copies hold 6 at 3 SOL +0.046; all buys of gated wallets +0.008 (dropped).
  At his TYPICAL (median) cost, 0.0064 SOL per position, every class keeps its engine figure within 0.5 points.
- **18b — hot buys of consistency-gated wallets, held-out half, by where we land (1 SOL, n 7,965, 2,001 coins):**
  directly behind the tracked wallet's buy +0.159 ± 0.004 (win 0.84); behind it and its own side wallets (the
  engine's fill) +0.137 ± 0.004 (0.80); one other buyer also ahead +0.083 ± 0.003 (0.67); end of the tracked wallet's
  slot −0.004 ± 0.002 (0.30). Hold 5: +0.132 / +0.078 / −0.007. At 3 SOL and the target's average landing cost
  (0.1225 SOL per position) the engine's fill nets +0.086 and "one other buyer ahead" about +0.03; at his typical cost
  (0.0064 SOL) about +0.125 and +0.07. Non-hot buys of the same gated wallets earn about +0.028 (from the two
  trigger-weighted means), which is why "all buys of gated wallets" is dropped. File: 18_wallet_luck/RESULT_by_fill.md.

## Session 3, part 3 (2026-09-17) — dynamic exits on hot buys, prompted by the user's "hold while buys come in"

Hot buys (walk-forward class), coin age ≥ 1, position 1, 1 SOL, the recorder's stored exit sims (no new simulation;
'flow' = the scorer's own policy: hold from s+1, sell on the first slot with net flow ≤ 0 or price ≤ 0.90× the peak,
at the latest s+10). First looked at on the second half, then checked on the first half, the clean period and the
pre-v1 period. Our own price impact is inside every figure (the replay sells on the live reserves with our tokens in
the pool).

| exit | first half (n 13,639) | second half (n 17,200) | clean | pre-v1 |
|---|---|---|---|---|
| flip (end of next slot) | +0.1016 ± 0.0031 | +0.1032 ± 0.0025 | +0.1002 | +0.0990 |
| hold5 | +0.0962 ± 0.0036 | +0.1023 ± 0.0034 | +0.0937 | +0.0948 |
| **flow** | **+0.1071 ± 0.0034** | **+0.1076 ± 0.0029** | +0.1042 | +0.1043 |
| flow − flip | +0.0055 ± 0.0015 | +0.0044 ± 0.0014 | +0.0040 ± 0.0012 | +0.0053 ± 0.0014 |
| flow − hold5 | +0.0109 ± 0.0027 | +0.0053 ± 0.0021 | +0.0104 | +0.0094 |

Second half, other stored policies: hold10 +0.1020 (hold10 − hold5 −0.0003 ± 0.0028: holding longer for its own
sake adds nothing); his ladder (40% at the fill if inflow, dump on a creator sell, the rest by rules to s+15)
+0.0986; trail (0.9× peak, else s+10) +0.1002; the oracle (best single sale in the horizon) +0.2655 — the flow exit
captures 40% of it. Split by what happened AFTER the fill (not actionable, descriptive): when net buying continued
over slots 1–5 (81% of hot buys) hold5 +0.156 vs flip +0.131; when it did not (19%) hold5 −0.128 vs flip −0.016 —
the flow rule gets +0.140 and −0.033 on those two groups, which is how it beats both.
- Reading: a **flow-driven single sale** beats the fixed exits on hot buys by about half a point in both halves
  (3–4 SE); **chunked** exits (his ladder) and **holding longer unconditionally** do not. The user's observation is
  right in its mechanical form (leave on the first slot of net selling) and wrong in its chunked / price-ratio form.
- Not adopted into the acting engine today (the candidate was picked after the user's question, not before the
  study); it is the leading shadow arm for lane W hot buys, adoption rule in decision 37.
