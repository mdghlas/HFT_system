# HI-3 refutation attempt: verdict partly (high -> medium)

Stands:
- No lead-selection by contention exists. scorer: no `contention_tercile|contention_share` in /home/mdghlas/pump_scorer/src.
  bot: the hint is read only into the fee rule / guard rule (list.rs:47-54,181-182; guard_rule.rs; fee_rule.rs).
  The only list filters in config are feed subscription filters by class / wallets_only (config.rs:291-297, 378-381, 537-539),
  and they do not stop the backbone from triggering. list.rs:467 asserts the scorer does not emit the hint.
- Even after the export, bot/facts/scorer_changes.md §14 (lines 380-396) specifies the tercile only as input to the fee premium
  and admit_strangers, never as an entry filter. So the export alone does not fix it; a filter or a report post-filter is needed.
- Bias direction is right: PLACEMENT_LEVERS.md:44-46 ("a slow copy is only ever first on the uncontested triggers") and
  LANDING_TEST_CRITERION.md:58 (uncontested races over-represented among our fills).

Overstated:
- "pass line declared on the most-contested third": the 24% is the signed criterion's L1 line for the whole hot-wallet
  population (LANDING_TEST_CRITERION.md:267, "12 of 50 (sigma >= 0.24)"), reused in PLACEMENT_LEVERS.md:188. Only the
  restriction and the gap-113 line are derived on the contested third (PLACEMENT_LEVERS.md:36-43).
- Already a known open item: NEXT_SESSION.md:166 lists "the scorer's tercile export" as remaining; :231 "Not started".
  What is missing is that step 5 (NEXT_SESSION.md:271-274) does not name it as a blocker and nothing enforces it.
- Step 5 runs only on the user's approval, 50 sends at 0.01-0.05 SOL; no money moves on this path by itself.
  The harm is a misread go at the phase boundary, caught if the run report splits by tercile.
