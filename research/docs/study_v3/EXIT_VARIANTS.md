# Exit variants on the study v3 rows

Re-simulated from `rows_v3.jsonl.gz` (4614 lane C rows, 26917 lane W rows) by `exit_variants.py`, streaming the rows and reusing `study_v3.py`'s fill and sell arithmetic (1.25% fee per side, 0.0011 SOL buy tip, 0.001005 SOL per sell, our own fill's impact carried into every later price). Every figure is SOL of profit per 1 SOL of position; cells show mean / win rate; p10 / p50 / p90, n and capture (mean over the oracle mean of the same rows) are in `exit_variants.json`. Combos (fix 6): sizes 1 / 2 / 3 SOL at positions 0 / 1 / 2, keyed sX_pY - position 0 is the fill directly behind the lead and ahead of its side wallets (the old study's '+1'), position 1 the fill behind the affiliated run; s1_p1 is the main one and the tables below show s1_p0, s1_p1, s1_p2 and s3_p1, the rest are in the JSON. Every flow test reads the row's integer lamport fields and every price is the live constant-product price of study_v3.py. Lane W groups are read at age >= 1 - the group tables, the hold-horizon curves AND the G splits, all through the same filter; the age-0 triggers are the separate age0_all group, and the all-ages horizon curves are kept as the `*_allages` keys of `hold_curve` in the JSON for comparison. Every 'best' in this document is the largest of the advice policies' sample means and travels with a multiplicity guard: the paired margin over the runner-up and how many policies are not separated from it at one standard error.

Reproduction check (study_v3.simulate on the row's own vectors against the stored sim, 200 random rows of 31531, seed 42, 12600 comparisons over every size and position of the combos): max |deviation| flip 5.00e-06, hold5 4.98e-06, flowx 4.98e-06, harvest_a50 5.00e-06, flowx_harvest_a50 5.00e-06, flowx_rel 4.98e-06, costfirst_a50 5.00e-06 - the stored values are rounded to 5 decimals, so 5e-6 is the bound; after rounding the recomputed value to 5 decimals every deviation is exactly 0 (PASSED), which is what the integer lamport flows buy. Full pass: hold_5 vs stored hold5 and hold_10 vs stored hold10 over all 31531 rows, max |deviation| 5.0e-06, mismatches > 1e-4: 0 / 0.

## Findings

1. **What ranks first where, 1 SOL at position 1.** Each group's leader is the largest of 45 correlated sample means, so it is reported with its paired margin over the runner-up and the number of policies not separated from it at one standard error; where that number is large the group's honest answer is the tied set, not the leader. lane C good (n=576): largest mean hold_6_lead +0.145 / 57% [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.005 over the runner-up hold_5_stop, and 6 policies are within one standard error of it (hold_5_stop, hold_6_stop, hold_6, hold_5_lead, hold5, hold_5)], best hold-type hold_6_lead +0.145 / 57%, best flow/harvest-type flow +0.127 / 66%, flowx +0.116 / 65%, flip +0.112 / 65%, oracle +0.364 / 83%; lane C unknown (n=2164): largest mean hold_6_lead +0.042 / 27% [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_6_stop, and 4 policies are within one standard error of it (hold_6_stop, hold_8, hold10, hold_10)], best hold-type hold_6_lead +0.042 / 27%, best flow/harvest-type flowx_t1 +0.029 / 25%, flowx +0.026 / 24%, flip +0.024 / 24%, oracle +0.114 / 40%; lane C all (n=4614): largest mean hold_6_lead +0.036 / 25% [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_5_stop, and 1 policies are within one standard error of it (hold_5_stop)], best hold-type hold_6_lead +0.036 / 25%, best flow/harvest-type flow +0.025 / 25%, flowx +0.022 / 25%, flip +0.021 / 25%, oracle +0.125 / 40%; lane W hot x active >= 2 SOL (n=494): largest mean hold_7 +0.124 / 60% [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.007 over the runner-up hold_7_g, and 12 policies are within one standard error of it (hold_7_g, hold_6, harvest_a50_hold5, hold_6_g, hold_8_g, costfirst_a50, hold_5_g, flow_floor3...)], best hold-type hold_7 +0.124 / 60%, best flow/harvest-type harvest_a50_hold5 +0.121 / 61%, flowx +0.110 / 63%, flip +0.114 / 62%, oracle +0.311 / 83%; lane W hot x quiet >= 2 SOL (n=120): largest mean hold_8 +0.181 / 64% [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.013 over the runner-up hold10, and 16 policies are within one standard error of it (hold10, hold_10, hold_7, hold_5_stop, hold_6_stop, hold_6, hold5, hold_5...)], best hold-type hold_8 +0.181 / 64%, best flow/harvest-type flow +0.164 / 67%, flowx +0.151 / 68%, flip +0.162 / 68%, oracle +0.339 / 82%; lane W cold x active >= 2 SOL (n=2794): largest mean flow +0.048 / 40% [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.002 over the runner-up flip, and 3 policies are within one standard error of it (hold5_lead_t1, flip, flow_2neg)], best hold-type hold5_lead_t1 +0.046 / 42%, best flow/harvest-type flow +0.048 / 40%, flowx +0.043 / 41%, flip +0.046 / 41%, oracle +0.211 / 72%; lane W hot x active >= 3 SOL (n=189): largest mean hold_4 +0.220 / 63% [argmax of 45 policies, NOT a separated winner: +0.004 +/- 0.011 over the runner-up hold5, and 9 policies are within one standard error of it (hold5, hold_5, hold_7, hold_6, hold_5_lead, hold_6_lead, hold_5_stop, hold_8...)], best hold-type hold_4 +0.220 / 63%, best flow/harvest-type harvest_a50_hold5 +0.198 / 67%, flowx +0.165 / 69%, flip +0.171 / 68%, oracle +0.395 / 86%.
2. **The horizon curve.** lane C good, 1 SOL position 1 (n=576): flip +0.112 / 65%, hold 2 +0.114, hold 3 +0.126, hold 4 +0.136, hold 5 +0.142, hold 6 +0.142, hold 7 +0.136, hold 8 +0.135, hold 10 +0.127; the curve peaks at k=6 (+0.142) [the peak is not a choice the data supports: +0.000 +/- 0.005 over k=5, and 2 of the 8 horizons (k = 4, 5) are within one standard error of it], flowx sits at +0.116 / 65% and the oracle at +0.364 / 83%. lane W hot x active >= 2 SOL (n=494): flip +0.114 / 62%, hold 2 +0.106, hold 3 +0.093, hold 4 +0.118, hold 5 +0.119, hold 6 +0.121, hold 7 +0.124, hold 8 +0.114, hold 10 +0.104; the curve peaks at k=7 (+0.124) [the peak is not a choice the data supports: +0.003 +/- 0.004 over k=6, and 2 of the 8 horizons (k = 4, 6) are within one standard error of it], flowx sits at +0.110 / 63% and the oracle at +0.311 / 83%. lane W all >= 2 SOL (the pooled lane W population, the largest group in this file) (n=4550): flip +0.051 / 41%, hold 2 +0.048, hold 3 +0.043, hold 4 +0.048, hold 5 +0.046, hold 6 +0.042, hold 7 +0.041, hold 8 +0.043, hold 10 +0.041; the curve peaks at k=2 (+0.048) [the peak is not a choice the data supports: +0.000 +/- 0.003 over k=4, and 2 of the 8 horizons (k = 4, 5) are within one standard error of it], flowx sits at +0.047 / 41% and the oracle at +0.194 / 69% - no horizon on this curve rises above the flip, so the fixed-hold family does NOT lead everywhere: it leads lane C and the hot lane W cells, and on the pooled lane W >= 2 SOL population every fixed horizon sits below both the flip and the flow. 
3. **The cost of flowx's fill-slot rules.** lane C good best pure hold +0.142 vs best hold with the flowx fill rule +0.123 (-0.019); lane W hot x active best pure hold +0.124 vs best hold with the flowx fill rule +0.121 (-0.003). Split by the G behind the fill: lane C good G <0.5 (n=279): flip +0.017 / 32%, hold5 +0.047 / 44%, flowx +0.017 / 32%, best trail +0.049 / 43%; lane C good G 0.5-1 (n=48): flip +0.027 / 92%, hold5 +0.079 / 65%, flowx +0.017 / 90%, best hold_7 +0.088 / 67%; lane C good G >=1 (n=249): flip +0.234 / 98%, hold5 +0.260 / 78%, flowx +0.245 / 98%, best hold_6_lead +0.267 / 76%; lane C all G <0.5 (n=3759): flip -0.014 / 8%, hold5 -0.003 / 14%, flowx -0.014 / 8%, best hold_6_lead -0.003 / 14%; lane C all G 0.5-1 (n=201): flip +0.021 / 95%, hold5 +0.037 / 71%, flowx +0.022 / 94%, best flow_cum_x +0.061 / 57%; lane C all G >=1 (n=654): flip +0.224 / 97%, hold5 +0.249 / 80%, flowx +0.232 / 97%, best hold_6_lead +0.254 / 76%; lane W hot G <0.5 (n=230): flip -0.018 / 24%, hold5 -0.026 / 33%, flowx -0.018 / 24%, best flip -0.018 / 24%; lane W hot G 0.5-1 (n=35): flip +0.002 / 57%, hold5 -0.048 / 34%, flowx -0.028 / 40%, best flip +0.002 / 57%; lane W hot G >=1 (n=349): flip +0.229 / 89%, hold5 +0.248 / 80%, flowx +0.222 / 92%, best hold_7 +0.258 / 81%; lane W cold G <0.5 (n=2599): flip -0.023 / 16%, hold5 -0.034 / 25%, flowx -0.023 / 16%, best flip -0.023 / 16%; lane W cold G 0.5-1 (n=239): flip +0.001 / 48%, hold5 -0.008 / 45%, flowx -0.001 / 44%, best flow +0.002 / 45%; lane W cold G >=1 (n=1098): flip +0.196 / 88%, hold5 +0.201 / 73%, flowx +0.182 / 89%, best hold_4 +0.204 / 75%.
4. **Flow rules against fixed horizons.** lane C good: flow +0.127 against hold_6_lead +0.145 (-0.018, paired vs hold5 -0.015 +/- 0.009 against +0.004 +/- 0.005); lane C unknown: flowx_t1 +0.029 against hold_6_lead +0.042 (-0.013, paired vs hold5 -0.010 +/- 0.002 against +0.003 +/- 0.001); lane C all: flow +0.025 against hold_6_lead +0.036 (-0.010, paired vs hold5 -0.009 +/- 0.002 against +0.001 +/- 0.001); lane W hot x active >= 2 SOL: harvest_a50_hold5 +0.121 against hold_7 +0.124 (-0.003, paired vs hold5 +0.002 +/- 0.008 against +0.005 +/- 0.005); lane W hot x quiet >= 2 SOL: flow +0.164 against hold_8 +0.181 (-0.017, paired vs hold5 -0.004 +/- 0.022 against +0.013 +/- 0.019); lane W cold x active >= 2 SOL: flow +0.048 against hold5_lead_t1 +0.046 (+0.002, paired vs hold5 +0.009 +/- 0.004 against +0.007 +/- 0.003); lane W hot x active >= 3 SOL: harvest_a50_hold5 +0.198 against hold_4 +0.220 (-0.022, paired vs hold5 -0.018 +/- 0.017 against +0.004 +/- 0.011).
5. **The 5- and 6-slot holds with one early exit (fix 6): the lead-sell exit and the 0.85 x peak stop, without flowx's fill rule in front of them.** lane C good: hold_5 +0.142 / 60%, hold_5_lead +0.142 / 60%, hold_5_stop +0.145 / 60%, hold_6 +0.142 / 58%, hold_6_lead +0.145 / 57%, hold_6_stop +0.143 / 58%; lane C unknown: hold_5 +0.039 / 27%, hold_5_lead +0.039 / 27%, hold_5_stop +0.040 / 27%, hold_6 +0.041 / 26%, hold_6_lead +0.042 / 27%, hold_6_stop +0.042 / 26%; lane C all: hold_5 +0.034 / 26%, hold_5_lead +0.034 / 26%, hold_5_stop +0.035 / 26%, hold_6 +0.035 / 26%, hold_6_lead +0.036 / 25%, hold_6_stop +0.035 / 26%; lane W hot x active >= 2 SOL: hold_5 +0.119 / 59%, hold_5_lead +0.116 / 60%, hold_5_stop +0.116 / 58%, hold_6 +0.121 / 60%, hold_6_lead +0.117 / 60%, hold_6_stop +0.116 / 58%; lane W hot x quiet >= 2 SOL: hold_5 +0.168 / 62%, hold_5_lead +0.167 / 62%, hold_5_stop +0.172 / 62%, hold_6 +0.170 / 64%, hold_6_lead +0.168 / 63%, hold_6_stop +0.171 / 63%; lane W cold x active >= 2 SOL: hold_5 +0.039 / 42%, hold_5_lead +0.037 / 42%, hold_5_stop +0.036 / 41%, hold_6 +0.035 / 42%, hold_6_lead +0.033 / 42%, hold_6_stop +0.031 / 41%; lane W hot x active >= 3 SOL: hold_5 +0.215 / 61%, hold_5_lead +0.212 / 62%, hold_5_stop +0.210 / 60%, hold_6 +0.213 / 61%, hold_6_lead +0.211 / 63%, hold_6_stop +0.209 / 61%. With the fill rule in front (hold5_lead / hold5_lead_t1 / hold5_dd10 / hold5_dd15) lane C good gives hold5_lead +0.122 / 59%, hold5_lead_t1 +0.124 / 62%, hold5_dd10 +0.122 / 59%, hold5_dd15 +0.123 / 59% and lane W hot x active hold5_lead +0.116 / 58%, hold5_lead_t1 +0.115 / 60%, hold5_dd10 +0.114 / 58%, hold5_dd15 +0.115 / 58%.
6. **Position 0 (directly behind the lead, the old study's '+1'), position 1 (behind the affiliated run), position 2, and size 3.** C good s1_p0 (n=576): flip +0.367 / 90%, hold5 +0.400 / 85%, best hold_5_stop +0.404 / 85%; C good s1_p1 (n=576): flip +0.112 / 65%, hold5 +0.142 / 60%, best hold_6_lead +0.145 / 57%; C good s1_p2 (n=576): flip +0.054 / 50%, hold5 +0.084 / 47%, best hold_6_lead +0.087 / 45%; C good s3_p1 (n=576): flip +0.101 / 65%, hold5 +0.127 / 60%, best hold_6_lead +0.130 / 57%; C unknown s1_p0 (n=2164): flip +0.236 / 36%, hold5 +0.251 / 38%, best hold_6_lead +0.255 / 38%; C unknown s1_p1 (n=2164): flip +0.024 / 24%, hold5 +0.039 / 27%, best hold_6_lead +0.042 / 27%; C unknown s1_p2 (n=2164): flip +0.000 / 16%, hold5 +0.014 / 21%, best hold_6_lead +0.017 / 21%; C unknown s3_p1 (n=2164): flip +0.021 / 23%, hold5 +0.034 / 26%, best hold_6_lead +0.036 / 26%; C all s1_p0 (n=4614): flip +0.181 / 42%, hold5 +0.195 / 42%, best hold_6_lead +0.197 / 42%; C all s1_p1 (n=4614): flip +0.021 / 25%, hold5 +0.034 / 26%, best hold_6_lead +0.036 / 25%; C all s1_p2 (n=4614): flip -0.001 / 17%, hold5 +0.013 / 20%, best hold_6_lead +0.014 / 20%; C all s3_p1 (n=4614): flip +0.018 / 25%, hold5 +0.030 / 26%, best hold_6_lead +0.031 / 25%; W active_hot s1_p0 (n=494): flip +0.141 / 65%, hold5 +0.151 / 61%, best hold_7 +0.156 / 62%; W active_hot s1_p1 (n=494): flip +0.114 / 62%, hold5 +0.119 / 59%, best hold_7 +0.124 / 60%; W active_hot s1_p2 (n=494): flip +0.057 / 46%, hold5 +0.059 / 48%, best hold_7_g +0.070 / 45%; W active_hot s3_p1 (n=494): flip +0.106 / 62%, hold5 +0.109 / 59%, best hold_7 +0.114 / 60%; W quiet_hot s1_p0 (n=120): flip +0.227 / 72%, hold5 +0.246 / 66%, best hold10 +0.263 / 64%; W quiet_hot s1_p1 (n=120): flip +0.162 / 68%, hold5 +0.168 / 62%, best hold_8 +0.181 / 64%; W quiet_hot s1_p2 (n=120): flip +0.082 / 55%, hold5 +0.087 / 49%, best hold_8 +0.099 / 48%; W quiet_hot s3_p1 (n=120): flip +0.149 / 68%, hold5 +0.153 / 62%, best hold_8 +0.165 / 64%; W active_cold s1_p0 (n=2794): flip +0.078 / 44%, hold5 +0.071 / 44%, best flow +0.080 / 43%; W active_cold s1_p1 (n=2794): flip +0.046 / 41%, hold5 +0.039 / 42%, best flow +0.048 / 40%; W active_cold s1_p2 (n=2794): flip +0.022 / 33%, hold5 +0.016 / 37%, best flow +0.024 / 32%; W active_cold s3_p1 (n=2794): flip +0.043 / 40%, hold5 +0.035 / 42%, best flow +0.044 / 40%. Position 0 and position 1 are the same rows and the same exits: the whole difference is the affiliated buys that land between the lead and us.
7. **Class mid and class bad.** class mid (n=195): best trail +0.043 / 42%, flowx +0.033 / 54%, hold5 +0.018 / 44%, oracle +0.194 / 76%; class bad (n=1679): best hold_4 -0.006 / 11%, flowx -0.016 / 9%, hold5 -0.007 / 11%, oracle +0.050 / 20%. No exit rescues a class whose launches draw no flow; the entry filter has to.
8. **Age-0 lane W triggers (buys inside the mint's own create slot, >= 2 SOL, n=1729) are kept out of the lane W groups above.** flip +0.025 / 47%, hold5 +0.035 / 49%, flowx +0.024 / 47%, best hold_6_stop +0.042 / 48%, oracle +0.224 / 72%: they are lane C's side-wallet population measured from the other side, and mixing them into lane W was what moved the pre-fix headline.

## Policies

- **source**: docs/study_v3/rows_v3.jsonl.gz, one row per trigger; every policy re-simulated from the row's per-slot vectors with study_v3.py's arithmetic; pnl in SOL per 1 SOL of position
- **integer_flows**: fix 6: every flow test reads the row's integer lamport fields (net_lam_k, lead_sell_lam_k, G_lam), and every price is study_v3.py's live constant-product price (K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross, vt_live = K // vs_live), so a policy re-simulated here is bit-for-bit the policy the study ran
- **combos**: sizes 1 / 2 / 3 SOL at positions 0 / 1 / 2; position 0 is the fill directly behind the lead and ahead of its side wallets (the old study's '+1'), position 1 the fill behind the affiliated run
- **hold_k_lead / hold_k_stop**: fix 6: the pure hold of k slots with an early exit - _lead sells everything at the end of the first slot 1..k-1 in which the lead sells >= 0.5 SOL, _stop sells everything at the end of the first slot from k >= 2 whose live price is <= 0.85 x the peak since entry; no fill-slot rule, so they isolate the exit from flowx's entry decisions (k = 5 and 6)
- **lane_W_age**: the lane W groups below are read at age >= 1 (trigger slot > create slot); the age-0 triggers, which sit inside the mint's own create slot and are really lane C side wallets, are kept apart as age0_all. Fix 8g: the filter now also covers hold_curve.lane_W_* and lane_W_hot_by_G / lane_W_cold_by_G, which applied only the size cut before and therefore printed the all-ages population under the same labels the Findings used for the age >= 1 one (lane W hot x active >= 2 SOL: n=812 / flip +0.083 in the curve against n=494 / +0.114 in Finding 1). The all-ages horizon curves are kept as the *_allages keys of hold_curve
- **best_guard**: every 'best' in this document is the largest of the advice policies' sample means over 45 correlated policies, which is a ranking, not a recommendation. Each best cell therefore carries best_guard: the runner-up, the paired margin over it (d +/- its standard error) and n_within_1se, the number of policies NOT separated from the winner at one standard error of the paired difference. When n_within_1se is large the group's answer is the tied set, not the argmax; the same guard is on the hold curve's peak (peak_guard) and in headline.separated
- **creator_permutation_null**: per_creator_null: the count of creators whose best policy has a positive mean, against a null that shuffles the creator labels across the same rows with every creator's launch count preserved (200 permutations, seed 1). It is the baseline the per-creator table has to beat before any creator-level claim can be made; it is not a walk-forward test, which the six-hour dataset does not support
- **fill_rule**: the flowx fill-slot rule: G = net non-affiliated SOL behind our fill in the fill slot; G >= max(0.5 x S, 1 SOL) -> sell 40% of the original tokens at the end of the fill slot (quick chunk); G < 0.5 -> sell all at the end of s + 1; applied to every new policy except hold_k (pure), quick_hold5 and quick_hold5_dd15 (quick chunk only, no s + 1 exit)
- **hold_k**: sell all at the end of s + k, nothing else (pure horizon curve); hold_k_g = the same behind the fill rule
- **hold5_lead**: fill rule; lead (creator for lane C, U for lane W) sells >= 0.5 SOL in slot k (k = 1..4) -> sell all at the end of k; else sell all at s + 5. hold5_lead_t1 reads the lead sell one slot late (quick chunk at s + 1, lead-sell exit at k + 1, the s + 1 exit and the s + 5 timer unchanged)
- **hold5_dd10 / hold5_dd15**: fill rule; from s + 2, end price <= 0.90 / 0.85 x the peak since entry (peak includes the entry price and the fill-slot end) -> sell all at the end of that slot; else at s + 5
- **flow_cum**: fill rule; from s + 1 sell all on the first slot where G + sum(net non-affiliated flow of slots 1..k) <= 0, or at s + 10; flow_cum_x adds flowx's hard exits (end price <= 0.90 x peak, lead sells >= 0.5 SOL)
- **flow_2neg**: fill rule; sell all at the end of the second consecutive slot (from s + 1) with net non-affiliated flow <= 0, or at s + 10; flow_2neg_x adds the hard exits
- **flow_floor3**: flowx with the net-flow <= 0 exit suppressed for k < 3 (drawdown 0.90, lead-sell and s + 10 exits unchanged)
- **harvest_floor3_a50**: harvest_a50 (fill rule; on a positive slot sell alpha = 0.5 of the slot's net inflow, min 5% of the original tokens; exit on net <= 0, drawdown 0.90, lead sell, s + 10) with no harvest sells before s + 3
- **harvest_a50_hold5**: harvest_a50's fill rule and harvest sells at s + 1..4, the net <= 0 exit removed; hard exits (drawdown 0.90, lead sell) apply; the remaining bag is sold at s + 5
- **quick_hold5**: quick 40% chunk at the end of the fill slot when G >= max(0.5 x S, 1) (no s + 1 exit when G < 0.5); lead sells >= 0.5 SOL in k = 1..4 -> sell all; else sell the rest at s + 5. quick_hold5_dd15 adds the 0.85 x peak stop from s + 2
- **reference**: flip, flow, flowx, flowx_t1, ladder, trail, hold5, hold10, harvest_a50 and oracle are the stored sims of the rows (study_v3.py); hold_5 / hold_10 recomputed here equal hold5 / hold10
- **cells**: mean, win rate, p10 / p50 / p90, n, capture = mean / mean(oracle) of the same rows when the latter > 0; combos s1_p1 = 1 SOL at position 1, s1_p2 = 1 SOL at position 2, s3_p1 = 3 SOL at position 1
- **G_split**: by the G behind the fill of the position simulated (< 0.5, 0.5-1, >= 1 SOL)
- **lane_W_cuts**: ge2 = size_bucket in 2-3 / 3-5 / >= 5 (trigger >= 2 SOL); ge3 = 3-5 / >= 5; quiet = pre_uniq_same + pre_uniq_prev == 0; hot = the walk-forward hot flag
- **per_creator**: lane C creators with >= 5 launches among the rows, size 1 position 1; best = the highest mean among hold_3, hold_5, hold_8, quick_hold5, flow_cum; rug_slot median over the launches with a creator sell within 30 slots, rug rate = their share


## Lane C by creator class


### C.1 size 1 SOL, position 0 (mean / win)

| policy | all (n=4614) | good (n=576) | mid (n=195) | unknown (n=2164) | bad (n=1679) |
|---|---|---|---|---|---|
| flip | +0.181 / 42% | +0.367 / 90% | +0.186 / 74% | +0.236 / 36% | +0.045 / 28% |
| flowx | +0.182 / 42% | +0.370 / 90% | +0.187 / 74% | +0.238 / 36% | +0.045 / 28% |
| flowx_rel | +0.182 / 42% | +0.372 / 90% | +0.193 / 73% | +0.237 / 36% | +0.045 / 28% |
| hold5 | +0.195 / 42% | +0.400 / 85% | +0.171 / 70% | +0.251 / 38% | +0.056 / 29% |
| hold10 | +0.188 / 38% | +0.376 / 76% | +0.182 / 66% | +0.252 / 36% | +0.043 / 25% |
| harvest_a50 | +0.179 / 42% | +0.364 / 89% | +0.185 / 74% | +0.234 / 36% | +0.045 / 28% |
| flowx_harvest_a50 | +0.180 / 42% | +0.366 / 90% | +0.187 / 74% | +0.236 / 36% | +0.045 / 28% |
| hold_3 | +0.190 / 43% | +0.381 / 88% | +0.187 / 73% | +0.246 / 38% | +0.053 / 30% |
| hold_5 | +0.195 / 42% | +0.400 / 85% | +0.171 / 70% | +0.251 / 38% | +0.056 / 29% |
| hold_6 | +0.196 / 41% | +0.398 / 83% | +0.163 / 70% | +0.253 / 37% | +0.056 / 28% |
| hold_3_g | +0.183 / 42% | +0.371 / 89% | +0.185 / 73% | +0.238 / 36% | +0.046 / 28% |
| hold_5_g | +0.183 / 41% | +0.377 / 89% | +0.177 / 72% | +0.238 / 36% | +0.046 / 28% |
| hold_8 | +0.191 / 40% | +0.387 / 79% | +0.172 / 69% | +0.252 / 37% | +0.048 / 26% |
| hold_8_g | +0.183 / 40% | +0.371 / 87% | +0.180 / 70% | +0.239 / 35% | +0.046 / 28% |
| hold_5_lead | +0.195 / 42% | +0.400 / 86% | +0.176 / 71% | +0.251 / 38% | +0.055 / 29% |
| hold_6_lead | +0.197 / 42% | +0.403 / 85% | +0.168 / 71% | +0.255 / 38% | +0.054 / 28% |
| hold_5_stop | +0.196 / 42% | +0.404 / 85% | +0.175 / 70% | +0.252 / 38% | +0.055 / 29% |
| hold_6_stop | +0.196 / 41% | +0.401 / 84% | +0.169 / 70% | +0.254 / 38% | +0.053 / 28% |
| hold5_lead | +0.183 / 41% | +0.377 / 89% | +0.179 / 72% | +0.238 / 36% | +0.046 / 28% |
| hold5_lead_t1 | +0.185 / 42% | +0.377 / 88% | +0.182 / 74% | +0.241 / 37% | +0.047 / 29% |
| hold5_dd10 | +0.183 / 41% | +0.377 / 89% | +0.178 / 72% | +0.238 / 36% | +0.046 / 28% |
| hold5_dd15 | +0.184 / 41% | +0.379 / 89% | +0.178 / 72% | +0.239 / 36% | +0.046 / 28% |
| flow_cum | +0.182 / 40% | +0.363 / 87% | +0.196 / 71% | +0.239 / 35% | +0.046 / 28% |
| flow_cum_x | +0.184 / 41% | +0.372 / 87% | +0.200 / 71% | +0.239 / 35% | +0.045 / 28% |
| flow_2neg | +0.183 / 42% | +0.371 / 90% | +0.181 / 73% | +0.239 / 36% | +0.047 / 28% |
| flow_2neg_x | +0.183 / 42% | +0.373 / 90% | +0.182 / 73% | +0.239 / 36% | +0.047 / 28% |
| flow_floor3 | +0.184 / 42% | +0.379 / 89% | +0.184 / 73% | +0.239 / 36% | +0.046 / 28% |
| harvest_floor3_a50 | +0.182 / 42% | +0.369 / 90% | +0.187 / 74% | +0.237 / 36% | +0.045 / 28% |
| harvest_a50_hold5 | +0.180 / 41% | +0.366 / 89% | +0.181 / 72% | +0.236 / 36% | +0.045 / 28% |
| quick_hold5 | +0.194 / 43% | +0.397 / 88% | +0.180 / 73% | +0.249 / 39% | +0.055 / 29% |
| quick_hold5_dd15 | +0.194 / 43% | +0.398 / 88% | +0.180 / 73% | +0.249 / 39% | +0.055 / 29% |
| oracle | +0.306 / 49% | +0.672 / 93% | +0.386 / 85% | +0.345 / 46% | +0.120 / 34% |

Largest mean among the advice policies, size 1 SOL, position 0 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): all: hold_6_lead +0.197 / 42% (n=4614; +0.002 +/- 0.001 vs hold5, +0.015 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.001 over the runner-up hold_5_stop, and 2 policies are within one standard error of it (hold_5_stop, hold_6_stop)]; good: hold_5_stop +0.404 / 85% (n=576; +0.004 +/- 0.002 vs hold5, +0.034 +/- 0.013 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.006 over the runner-up hold_6_lead, and 3 policies are within one standard error of it (hold_6_lead, hold_6_stop, hold_6)]; mid: flow_cum_x +0.200 / 71% (n=195; +0.029 +/- 0.022 vs hold5, +0.013 +/- 0.019 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.016 over the runner-up trail, and 22 policies are within one standard error of it (trail, hold_10_g, flow_cum, flowx_rel, flow, hold_2, flowx_harvest_a50, flowx...)]; unknown: hold_6_lead +0.255 / 38% (n=2164; +0.004 +/- 0.002 vs hold5, +0.017 +/- 0.004 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.001 over the runner-up hold_6_stop, and 5 policies are within one standard error of it (hold_6_stop, hold_8, hold10, hold_10, trail)]; bad: hold_4 +0.056 / 29% (n=1679; +0.000 +/- 0.002 vs hold5, +0.011 +/- 0.004 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.002 over the runner-up hold5, and 9 policies are within one standard error of it (hold5, hold_5, hold_6, hold_5_stop, hold_5_lead, quick_hold5_dd15, quick_hold5, hold_6_lead...)].

### C.1 size 1 SOL, position 1 (mean / win)

| policy | all (n=4614) | good (n=576) | mid (n=195) | unknown (n=2164) | bad (n=1679) |
|---|---|---|---|---|---|
| flip | +0.021 / 25% | +0.112 / 65% | +0.032 / 54% | +0.024 / 24% | -0.016 / 9% |
| flow | +0.025 / 25% | +0.127 / 66% | +0.038 / 53% | +0.028 / 24% | -0.015 / 9% |
| flowx | +0.022 / 25% | +0.116 / 65% | +0.033 / 54% | +0.026 / 24% | -0.016 / 9% |
| flowx_t1 | +0.025 / 26% | +0.119 / 68% | +0.032 / 56% | +0.029 / 25% | -0.014 / 10% |
| flowx_rel | +0.022 / 25% | +0.117 / 65% | +0.039 / 52% | +0.025 / 24% | -0.016 / 9% |
| ladder | +0.029 / 25% | +0.128 / 60% | +0.019 / 42% | +0.034 / 26% | -0.011 / 10% |
| trail | +0.029 / 25% | +0.133 / 56% | +0.043 / 42% | +0.038 / 27% | -0.021 / 11% |
| hold5 | +0.034 / 26% | +0.142 / 60% | +0.018 / 44% | +0.039 / 27% | -0.007 / 11% |
| hold10 | +0.030 / 25% | +0.127 / 54% | +0.030 / 42% | +0.040 / 27% | -0.016 / 11% |
| flowx_harvest_a50 | +0.021 / 25% | +0.111 / 66% | +0.033 / 54% | +0.024 / 24% | -0.016 / 9% |
| harvest_a50 | +0.020 / 25% | +0.109 / 66% | +0.032 / 53% | +0.023 / 24% | -0.016 / 9% |
| costfirst_a50 | +0.021 / 25% | +0.114 / 66% | +0.033 / 54% | +0.025 / 24% | -0.016 / 9% |
| hold_2 | +0.024 / 26% | +0.114 / 67% | +0.035 / 55% | +0.028 / 25% | -0.014 / 10% |
| hold_3 | +0.030 / 27% | +0.126 / 66% | +0.031 / 52% | +0.034 / 26% | -0.009 / 11% |
| hold_4 | +0.033 / 26% | +0.136 / 61% | +0.031 / 48% | +0.036 / 27% | -0.006 / 11% |
| hold_5 | +0.034 / 26% | +0.142 / 60% | +0.018 / 44% | +0.039 / 27% | -0.007 / 11% |
| hold_6 | +0.035 / 26% | +0.142 / 58% | +0.012 / 43% | +0.041 / 26% | -0.007 / 11% |
| hold_7 | +0.033 / 25% | +0.136 / 57% | +0.017 / 43% | +0.040 / 27% | -0.010 / 10% |
| hold_8 | +0.032 / 25% | +0.135 / 56% | +0.023 / 44% | +0.040 / 27% | -0.013 / 10% |
| hold_10 | +0.030 / 25% | +0.127 / 54% | +0.030 / 42% | +0.040 / 27% | -0.016 / 11% |
| hold_2_g | +0.021 / 25% | +0.111 / 65% | +0.031 / 52% | +0.025 / 24% | -0.015 / 9% |
| hold_3_g | +0.023 / 24% | +0.116 / 64% | +0.030 / 49% | +0.026 / 24% | -0.015 / 8% |
| hold_4_g | +0.023 / 23% | +0.119 / 61% | +0.026 / 47% | +0.026 / 23% | -0.015 / 8% |
| hold_5_g | +0.023 / 23% | +0.122 / 59% | +0.023 / 44% | +0.027 / 23% | -0.015 / 8% |
| hold_6_g | +0.024 / 22% | +0.123 / 57% | +0.022 / 43% | +0.027 / 22% | -0.015 / 7% |
| hold_7_g | +0.023 / 22% | +0.120 / 57% | +0.024 / 41% | +0.027 / 22% | -0.016 / 7% |
| hold_8_g | +0.023 / 21% | +0.119 / 57% | +0.027 / 41% | +0.027 / 22% | -0.015 / 6% |
| hold_10_g | +0.023 / 21% | +0.114 / 54% | +0.039 / 41% | +0.027 / 22% | -0.015 / 6% |
| hold_5_lead | +0.034 / 26% | +0.142 / 60% | +0.022 / 44% | +0.039 / 27% | -0.007 / 11% |
| hold_6_lead | +0.036 / 25% | +0.145 / 57% | +0.017 / 42% | +0.042 / 27% | -0.008 / 11% |
| hold_5_stop | +0.035 / 26% | +0.145 / 60% | +0.021 / 44% | +0.040 / 27% | -0.007 / 11% |
| hold_6_stop | +0.035 / 26% | +0.143 / 58% | +0.017 / 43% | +0.042 / 26% | -0.009 / 11% |
| hold5_lead | +0.023 / 23% | +0.122 / 59% | +0.025 / 44% | +0.026 / 23% | -0.015 / 8% |
| hold5_lead_t1 | +0.025 / 25% | +0.124 / 62% | +0.028 / 48% | +0.029 / 25% | -0.014 / 9% |
| hold5_dd10 | +0.023 / 23% | +0.122 / 59% | +0.024 / 44% | +0.026 / 23% | -0.015 / 8% |
| hold5_dd15 | +0.024 / 23% | +0.123 / 59% | +0.024 / 44% | +0.027 / 23% | -0.015 / 8% |
| flow_cum | +0.023 / 21% | +0.114 / 54% | +0.039 / 41% | +0.027 / 22% | -0.015 / 6% |
| flow_cum_x | +0.023 / 21% | +0.119 / 56% | +0.042 / 41% | +0.026 / 22% | -0.016 / 7% |
| flow_2neg | +0.023 / 24% | +0.117 / 64% | +0.028 / 50% | +0.027 / 23% | -0.015 / 8% |
| flow_2neg_x | +0.023 / 24% | +0.119 / 64% | +0.029 / 50% | +0.027 / 24% | -0.015 / 8% |
| flow_floor3 | +0.024 / 24% | +0.122 / 63% | +0.030 / 50% | +0.027 / 24% | -0.015 / 8% |
| harvest_floor3_a50 | +0.022 / 25% | +0.114 / 65% | +0.033 / 54% | +0.025 / 24% | -0.016 / 9% |
| harvest_a50_hold5 | +0.021 / 23% | +0.112 / 60% | +0.026 / 45% | +0.025 / 23% | -0.016 / 8% |
| quick_hold5 | +0.033 / 27% | +0.137 / 64% | +0.026 / 48% | +0.036 / 28% | -0.008 / 12% |
| quick_hold5_dd15 | +0.033 / 27% | +0.138 / 64% | +0.026 / 48% | +0.037 / 28% | -0.008 / 12% |
| oracle | +0.125 / 40% | +0.364 / 83% | +0.194 / 76% | +0.114 / 40% | +0.050 / 20% |

Largest mean among the advice policies, size 1 SOL, position 1 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): all: hold_6_lead +0.036 / 25% (n=4614; +0.001 +/- 0.001 vs hold5, +0.013 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_5_stop, and 1 policies are within one standard error of it (hold_5_stop)]; good: hold_6_lead +0.145 / 57% (n=576; +0.004 +/- 0.005 vs hold5, +0.030 +/- 0.011 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.005 over the runner-up hold_5_stop, and 6 policies are within one standard error of it (hold_5_stop, hold_6_stop, hold_6, hold_5_lead, hold5, hold_5)]; mid: trail +0.043 / 42% (n=195; +0.025 +/- 0.017 vs hold5, +0.010 +/- 0.022 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.014 over the runner-up flow_cum_x, and 29 policies are within one standard error of it (flow_cum_x, hold_10_g, flow_cum, flowx_rel, flow, hold_2, flowx_harvest_a50, costfirst_a50...)]; unknown: hold_6_lead +0.042 / 27% (n=2164; +0.003 +/- 0.001 vs hold5, +0.016 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_6_stop, and 4 policies are within one standard error of it (hold_6_stop, hold_8, hold10, hold_10)]; bad: hold_4 -0.006 / 11% (n=1679; +0.000 +/- 0.002 vs hold5, +0.010 +/- 0.004 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.002 over the runner-up hold5, and 9 policies are within one standard error of it (hold5, hold_5, hold_5_stop, hold_6, hold_5_lead, quick_hold5_dd15, quick_hold5, hold_6_lead...)].

### C.1 size 1 SOL, position 2 (mean / win)

| policy | all (n=4614) | good (n=576) | mid (n=195) | unknown (n=2164) | bad (n=1679) |
|---|---|---|---|---|---|
| flip | -0.001 / 17% | +0.054 / 50% | +0.003 / 31% | +0.000 / 16% | -0.021 / 5% |
| flowx | +0.000 / 17% | +0.058 / 50% | +0.005 / 31% | +0.002 / 16% | -0.021 / 5% |
| flowx_rel | +0.000 / 17% | +0.059 / 49% | +0.004 / 31% | +0.001 / 16% | -0.021 / 5% |
| hold5 | +0.013 / 20% | +0.084 / 47% | -0.010 / 28% | +0.014 / 21% | -0.012 / 8% |
| hold10 | +0.009 / 20% | +0.070 / 44% | +0.002 / 32% | +0.016 / 21% | -0.021 / 9% |
| harvest_a50 | -0.001 / 17% | +0.054 / 50% | +0.003 / 30% | +0.000 / 17% | -0.021 / 5% |
| flowx_harvest_a50 | -0.000 / 17% | +0.055 / 50% | +0.005 / 31% | +0.001 / 16% | -0.021 / 5% |
| hold_3 | +0.008 / 19% | +0.068 / 50% | +0.003 / 32% | +0.010 / 19% | -0.014 / 7% |
| hold_5 | +0.013 / 20% | +0.084 / 47% | -0.010 / 28% | +0.014 / 21% | -0.012 / 8% |
| hold_6 | +0.013 / 20% | +0.084 / 47% | -0.015 / 30% | +0.016 / 21% | -0.012 / 9% |
| hold_3_g | +0.001 / 16% | +0.058 / 46% | +0.003 / 28% | +0.002 / 16% | -0.021 / 4% |
| hold_5_g | +0.000 / 15% | +0.055 / 42% | -0.002 / 25% | +0.002 / 16% | -0.021 / 4% |
| hold_8 | +0.010 / 20% | +0.077 / 46% | -0.005 / 33% | +0.016 / 21% | -0.018 / 8% |
| hold_8_g | +0.001 / 14% | +0.055 / 40% | -0.009 / 25% | +0.003 / 15% | -0.021 / 4% |
| hold_5_lead | +0.013 / 20% | +0.084 / 46% | -0.006 / 27% | +0.015 / 21% | -0.013 / 8% |
| hold_6_lead | +0.014 / 20% | +0.087 / 45% | -0.011 / 29% | +0.017 / 21% | -0.013 / 8% |
| hold_5_stop | +0.013 / 20% | +0.087 / 47% | -0.007 / 28% | +0.015 / 21% | -0.012 / 8% |
| hold_6_stop | +0.013 / 20% | +0.086 / 46% | -0.011 / 30% | +0.017 / 21% | -0.014 / 9% |
| hold5_lead | +0.000 / 15% | +0.055 / 42% | -0.002 / 25% | +0.003 / 16% | -0.021 / 4% |
| hold5_lead_t1 | +0.002 / 17% | +0.058 / 45% | +0.000 / 28% | +0.005 / 17% | -0.020 / 5% |
| hold5_dd10 | +0.000 / 15% | +0.055 / 42% | -0.002 / 24% | +0.002 / 16% | -0.021 / 4% |
| hold5_dd15 | +0.001 / 15% | +0.056 / 42% | -0.002 / 25% | +0.003 / 16% | -0.021 / 4% |
| flow_cum | -0.000 / 13% | +0.052 / 38% | -0.002 / 23% | +0.002 / 14% | -0.021 / 4% |
| flow_cum_x | +0.000 / 14% | +0.055 / 39% | +0.002 / 24% | +0.002 / 14% | -0.022 / 4% |
| flow_2neg | +0.001 / 16% | +0.059 / 46% | +0.000 / 28% | +0.002 / 16% | -0.020 / 4% |
| flow_2neg_x | +0.001 / 16% | +0.060 / 46% | -0.000 / 28% | +0.002 / 16% | -0.020 / 4% |
| flow_floor3 | +0.001 / 16% | +0.060 / 46% | +0.002 / 28% | +0.002 / 16% | -0.021 / 4% |
| harvest_floor3_a50 | +0.000 / 17% | +0.057 / 50% | +0.005 / 31% | +0.001 / 16% | -0.021 / 5% |
| harvest_a50_hold5 | -0.001 / 15% | +0.050 / 43% | +0.000 / 25% | +0.001 / 15% | -0.021 / 4% |
| quick_hold5 | +0.012 / 20% | +0.081 / 49% | -0.005 / 30% | +0.013 / 21% | -0.013 / 8% |
| quick_hold5_dd15 | +0.012 / 20% | +0.082 / 49% | -0.005 / 30% | +0.014 / 21% | -0.013 / 8% |
| oracle | +0.100 / 34% | +0.295 / 74% | +0.160 / 61% | +0.086 / 34% | +0.044 / 17% |

Largest mean among the advice policies, size 1 SOL, position 2 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): all: hold_6_lead +0.014 / 20% (n=4614; +0.001 +/- 0.001 vs hold5, +0.013 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_5_stop, and 1 policies are within one standard error of it (hold_5_stop)]; good: hold_6_lead +0.087 / 45% (n=576; +0.003 +/- 0.005 vs hold5, +0.029 +/- 0.011 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.005 over the runner-up hold_5_stop, and 7 policies are within one standard error of it (hold_5_stop, hold_6_stop, hold_6, hold_5_lead, hold5, hold_5, quick_hold5_dd15)]; mid: trail +0.014 / 29% (n=195; +0.024 +/- 0.017 vs hold5, +0.010 +/- 0.021 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.005 +/- 0.020 over the runner-up flow, and 27 policies are within one standard error of it (flow, hold_2, flowx_harvest_a50, costfirst_a50, harvest_floor3_a50, flowx, flowx_rel, hold_2_g...)]; unknown: hold_6_lead +0.017 / 21% (n=2164; +0.003 +/- 0.001 vs hold5, +0.016 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_6_stop, and 4 policies are within one standard error of it (hold_6_stop, hold10, hold_8, hold_10)]; bad: hold_4 -0.011 / 8% (n=1679; +0.000 +/- 0.002 vs hold5, +0.009 +/- 0.004 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.002 over the runner-up hold5, and 10 policies are within one standard error of it (hold5, hold_5, hold_5_stop, hold_6, hold_5_lead, quick_hold5, quick_hold5_dd15, hold_6_lead...)].

### C.1 size 3 SOL, position 1 (mean / win)

| policy | all (n=4614) | good (n=576) | mid (n=195) | unknown (n=2164) | bad (n=1679) |
|---|---|---|---|---|---|
| flip | +0.018 / 25% | +0.101 / 65% | +0.029 / 53% | +0.021 / 23% | -0.015 / 9% |
| flowx | +0.020 / 24% | +0.105 / 65% | +0.030 / 53% | +0.023 / 23% | -0.015 / 9% |
| flowx_rel | +0.020 / 24% | +0.106 / 65% | +0.030 / 53% | +0.023 / 23% | -0.015 / 9% |
| hold5 | +0.030 / 26% | +0.127 / 60% | +0.015 / 43% | +0.034 / 26% | -0.007 / 11% |
| hold10 | +0.025 / 25% | +0.111 / 54% | +0.025 / 41% | +0.034 / 26% | -0.017 / 11% |
| harvest_a50 | +0.019 / 25% | +0.106 / 66% | +0.031 / 51% | +0.021 / 24% | -0.015 / 9% |
| flowx_harvest_a50 | +0.019 / 24% | +0.102 / 65% | +0.031 / 53% | +0.022 / 23% | -0.015 / 9% |
| hold_3 | +0.026 / 26% | +0.113 / 66% | +0.028 / 50% | +0.030 / 26% | -0.009 / 11% |
| hold_5 | +0.030 / 26% | +0.127 / 60% | +0.015 / 43% | +0.034 / 26% | -0.007 / 11% |
| hold_6 | +0.030 / 25% | +0.127 / 57% | +0.010 / 42% | +0.035 / 26% | -0.008 / 11% |
| hold_3_g | +0.020 / 23% | +0.105 / 62% | +0.026 / 47% | +0.024 / 23% | -0.015 / 8% |
| hold_5_g | +0.021 / 22% | +0.111 / 58% | +0.020 / 43% | +0.024 / 22% | -0.014 / 8% |
| hold_8 | +0.027 / 25% | +0.119 / 56% | +0.019 / 42% | +0.035 / 27% | -0.014 / 10% |
| hold_8_g | +0.021 / 21% | +0.107 / 55% | +0.025 / 40% | +0.024 / 21% | -0.015 / 6% |
| hold_5_lead | +0.030 / 26% | +0.127 / 59% | +0.019 / 43% | +0.034 / 26% | -0.008 / 11% |
| hold_6_lead | +0.031 / 25% | +0.130 / 57% | +0.014 / 41% | +0.036 / 26% | -0.009 / 11% |
| hold_5_stop | +0.030 / 26% | +0.130 / 60% | +0.018 / 43% | +0.034 / 26% | -0.007 / 11% |
| hold_6_stop | +0.030 / 25% | +0.127 / 57% | +0.013 / 42% | +0.036 / 26% | -0.010 / 11% |
| hold5_lead | +0.021 / 22% | +0.111 / 58% | +0.022 / 44% | +0.024 / 22% | -0.015 / 8% |
| hold5_lead_t1 | +0.022 / 24% | +0.113 / 61% | +0.024 / 46% | +0.026 / 24% | -0.014 / 9% |
| hold5_dd10 | +0.021 / 22% | +0.111 / 58% | +0.021 / 43% | +0.024 / 22% | -0.014 / 8% |
| hold5_dd15 | +0.021 / 22% | +0.113 / 58% | +0.021 / 43% | +0.024 / 22% | -0.014 / 8% |
| flow_cum | +0.020 / 20% | +0.101 / 53% | +0.035 / 40% | +0.024 / 21% | -0.015 / 6% |
| flow_cum_x | +0.020 / 21% | +0.107 / 55% | +0.038 / 41% | +0.024 / 21% | -0.016 / 6% |
| flow_2neg | +0.021 / 24% | +0.106 / 63% | +0.025 / 48% | +0.024 / 23% | -0.014 / 8% |
| flow_2neg_x | +0.021 / 24% | +0.108 / 63% | +0.026 / 48% | +0.024 / 23% | -0.014 / 8% |
| flow_floor3 | +0.021 / 23% | +0.111 / 62% | +0.026 / 47% | +0.024 / 23% | -0.015 / 8% |
| harvest_floor3_a50 | +0.019 / 24% | +0.104 / 65% | +0.030 / 53% | +0.022 / 23% | -0.015 / 9% |
| harvest_a50_hold5 | +0.019 / 22% | +0.105 / 59% | +0.023 / 44% | +0.022 / 22% | -0.015 / 8% |
| quick_hold5 | +0.029 / 27% | +0.124 / 63% | +0.022 / 47% | +0.033 / 27% | -0.008 / 11% |
| quick_hold5_dd15 | +0.029 / 27% | +0.125 / 63% | +0.022 / 47% | +0.033 / 27% | -0.008 / 11% |
| oracle | +0.112 / 39% | +0.327 / 83% | +0.176 / 74% | +0.101 / 39% | +0.044 / 20% |

Largest mean among the advice policies, size 3 SOL, position 1 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): all: hold_6_lead +0.031 / 25% (n=4614; +0.001 +/- 0.001 vs hold5, +0.011 +/- 0.002 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.001 over the runner-up hold_5_stop, and 3 policies are within one standard error of it (hold_5_stop, hold5, hold_5)]; good: hold_6_lead +0.130 / 57% (n=576; +0.003 +/- 0.004 vs hold5, +0.024 +/- 0.010 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.004 over the runner-up hold_5_stop, and 6 policies are within one standard error of it (hold_5_stop, hold_6_stop, hold_5_lead, hold5, hold_5, quick_hold5_dd15)]; mid: flow_cum_x +0.038 / 41% (n=195; +0.023 +/- 0.017 vs hold5, +0.007 +/- 0.015 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.013 over the runner-up trail, and 25 policies are within one standard error of it (trail, hold_10_g, flow_cum, flow, harvest_a50, hold_2, flowx_harvest_a50, costfirst_a50...)]; unknown: hold_6_lead +0.036 / 26% (n=2164; +0.003 +/- 0.001 vs hold5, +0.014 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_6_stop, and 3 policies are within one standard error of it (hold_8, hold10, hold_10)]; bad: hold_4 -0.007 / 11% (n=1679; +0.000 +/- 0.002 vs hold5, +0.009 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.002 over the runner-up hold5, and 7 policies are within one standard error of it (hold5, hold_5, hold_5_stop, hold_6, hold_5_lead, quick_hold5, quick_hold5_dd15)].

Reading: class good (n=576): hold_6_lead ranks first at +0.145 (57% wins), +0.030 over flowx and +0.004 over hold5 [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.005 over the runner-up hold_5_stop, and 6 policies are within one standard error of it (hold_5_stop, hold_6_stop, hold_6, hold_5_lead, hold5, hold_5)]; best hold-type hold_6_lead +0.145 vs best flow/harvest-type flow +0.127; class mid (n=195): trail ranks first at +0.043 (42% wins), +0.010 over flowx and +0.025 over hold5 [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.014 over the runner-up flow_cum_x, and 29 policies are within one standard error of it (flow_cum_x, hold_10_g, flow_cum, flowx_rel, flow, hold_2, flowx_harvest_a50, costfirst_a50...)]; best hold-type hold_10_g +0.039 vs best flow/harvest-type flow_cum_x +0.042; class unknown (n=2164): hold_6_lead ranks first at +0.042 (27% wins), +0.016 over flowx and +0.003 over hold5 [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_6_stop, and 4 policies are within one standard error of it (hold_6_stop, hold_8, hold10, hold_10)]; best hold-type hold_6_lead +0.042 vs best flow/harvest-type flowx_t1 +0.029; class bad (n=1679): hold_4 ranks first at -0.006 (11% wins), +0.010 over flowx and +0.000 over hold5 [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.002 over the runner-up hold5, and 9 policies are within one standard error of it (hold5, hold_5, hold_5_stop, hold_6, hold_5_lead, quick_hold5_dd15, quick_hold5, hold_6_lead...)]; best hold-type hold_4 -0.006 vs best flow/harvest-type flowx_t1 -0.014; class all (n=4614): hold_6_lead ranks first at +0.036 (25% wins), +0.013 over flowx and +0.001 over hold5 [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up hold_5_stop, and 1 policies are within one standard error of it (hold_5_stop)]; best hold-type hold_6_lead +0.036 vs best flow/harvest-type flow +0.025. At position 2 (good) the best is hold_6_lead +0.087 / 45%; at 3 SOL position 1 hold_6_lead +0.130 / 57%.

## Hold horizon curve


### H.lane_C_good lane C, class good, n=576 (pure hold_k / hold_k_g, mean / win)

| k | s1_p0 pure | s1_p0 with fill rule | s1_p1 pure | s1_p1 with fill rule | s1_p2 pure | s1_p2 with fill rule | s3_p1 pure | s3_p1 with fill rule |
|---|---|---|---|---|---|---|---|---|
| flip (1) | +0.367 / 90% | +0.367 / 90% | +0.112 / 65% | +0.112 / 65% | +0.054 / 50% | +0.054 / 50% | +0.101 / 65% | +0.101 / 65% |
| 2 | +0.365 / 89% | +0.364 / 90% | +0.114 / 67% | +0.111 / 65% | +0.057 / 51% | +0.054 / 48% | +0.102 / 67% | +0.100 / 65% |
| 3 | +0.381 / 88% | +0.371 / 89% | +0.126 / 66% | +0.116 / 64% | +0.068 / 50% | +0.058 / 46% | +0.113 / 66% | +0.105 / 62% |
| 4 | +0.393 / 86% | +0.374 / 89% | +0.136 / 61% | +0.119 / 61% | +0.078 / 47% | +0.057 / 44% | +0.122 / 61% | +0.108 / 60% |
| 5 | +0.400 / 85% | +0.377 / 89% | +0.142 / 60% | +0.122 / 59% | +0.084 / 47% | +0.055 / 42% | +0.127 / 60% | +0.111 / 58% |
| 6 | +0.398 / 83% | +0.376 / 88% | +0.142 / 58% | +0.123 / 57% | +0.084 / 47% | +0.055 / 40% | +0.127 / 57% | +0.111 / 56% |
| 7 | +0.390 / 81% | +0.373 / 88% | +0.136 / 57% | +0.120 / 57% | +0.078 / 46% | +0.054 / 40% | +0.120 / 57% | +0.109 / 55% |
| 8 | +0.387 / 79% | +0.371 / 87% | +0.135 / 56% | +0.119 / 57% | +0.077 / 46% | +0.055 / 40% | +0.119 / 56% | +0.107 / 55% |
| 10 | +0.376 / 76% | +0.363 / 87% | +0.127 / 54% | +0.114 / 54% | +0.070 / 44% | +0.052 / 39% | +0.111 / 54% | +0.101 / 53% |
| flowx | +0.370 / 90% | +0.370 / 90% | +0.116 / 65% | +0.116 / 65% | +0.058 / 50% | +0.058 / 50% | +0.105 / 65% | +0.105 / 65% |
| oracle | +0.672 / 93% | - | +0.364 / 83% | - | +0.295 / 74% | - | +0.327 / 83% | - |

Reading: lane C, class good, 1 SOL position 1: the pure hold peaks at k=6 (+0.142; flip +0.112, hold 2 +0.114, hold 10 +0.127), the fill-rule version at k=6 (+0.123); flowx sits at +0.116 and the oracle at +0.364. The fill rule hurts the best horizon by -0.019.

### H.lane_W_hot_active_ge2 lane W, hot x active, trigger >= 2 SOL, n=494 (pure hold_k / hold_k_g, mean / win)

| k | s1_p0 pure | s1_p0 with fill rule | s1_p1 pure | s1_p1 with fill rule | s1_p2 pure | s1_p2 with fill rule | s3_p1 pure | s3_p1 with fill rule |
|---|---|---|---|---|---|---|---|---|
| flip (1) | +0.141 / 65% | +0.141 / 65% | +0.114 / 62% | +0.114 / 62% | +0.057 / 46% | +0.057 / 46% | +0.106 / 62% | +0.106 / 62% |
| 2 | +0.133 / 65% | +0.136 / 65% | +0.106 / 62% | +0.109 / 62% | +0.049 / 48% | +0.054 / 46% | +0.098 / 62% | +0.102 / 63% |
| 3 | +0.119 / 62% | +0.130 / 63% | +0.093 / 60% | +0.103 / 61% | +0.036 / 48% | +0.052 / 44% | +0.086 / 60% | +0.096 / 60% |
| 4 | +0.149 / 61% | +0.146 / 63% | +0.118 / 60% | +0.116 / 60% | +0.058 / 47% | +0.064 / 44% | +0.108 / 60% | +0.108 / 60% |
| 5 | +0.151 / 61% | +0.148 / 62% | +0.119 / 59% | +0.118 / 58% | +0.059 / 48% | +0.066 / 44% | +0.109 / 59% | +0.109 / 58% |
| 6 | +0.153 / 61% | +0.150 / 62% | +0.121 / 60% | +0.119 / 60% | +0.061 / 48% | +0.068 / 45% | +0.111 / 60% | +0.111 / 60% |
| 7 | +0.156 / 62% | +0.152 / 62% | +0.124 / 60% | +0.121 / 60% | +0.065 / 50% | +0.070 / 45% | +0.114 / 60% | +0.113 / 60% |
| 8 | +0.145 / 61% | +0.149 / 61% | +0.114 / 60% | +0.119 / 59% | +0.055 / 48% | +0.068 / 44% | +0.104 / 60% | +0.111 / 59% |
| 10 | +0.135 / 58% | +0.144 / 58% | +0.104 / 56% | +0.114 / 55% | +0.045 / 48% | +0.066 / 43% | +0.095 / 56% | +0.106 / 55% |
| flowx | +0.137 / 66% | +0.137 / 66% | +0.110 / 63% | +0.110 / 63% | +0.054 / 45% | +0.054 / 45% | +0.102 / 62% | +0.102 / 62% |
| oracle | +0.345 / 84% | - | +0.311 / 83% | - | +0.242 / 75% | - | +0.289 / 83% | - |

Reading: lane W, hot x active, trigger >= 2 SOL, 1 SOL position 1: the pure hold peaks at k=7 (+0.124; flip +0.114, hold 2 +0.106, hold 10 +0.104), the fill-rule version at k=7 (+0.121); flowx sits at +0.110 and the oracle at +0.311. The fill rule hurts the best horizon by -0.003.

### H.lane_W_hot_quiet_ge2 lane W, hot x quiet, trigger >= 2 SOL, n=120 (pure hold_k / hold_k_g, mean / win)

| k | s1_p0 pure | s1_p0 with fill rule | s1_p1 pure | s1_p1 with fill rule | s1_p2 pure | s1_p2 with fill rule | s3_p1 pure | s3_p1 with fill rule |
|---|---|---|---|---|---|---|---|---|
| flip (1) | +0.227 / 72% | +0.227 / 72% | +0.162 / 68% | +0.162 / 68% | +0.082 / 55% | +0.082 / 55% | +0.149 / 68% | +0.149 / 68% |
| 2 | +0.225 / 69% | +0.213 / 71% | +0.158 / 65% | +0.149 / 67% | +0.079 / 52% | +0.080 / 54% | +0.145 / 65% | +0.138 / 67% |
| 3 | +0.211 / 68% | +0.206 / 71% | +0.145 / 63% | +0.141 / 67% | +0.067 / 50% | +0.074 / 52% | +0.133 / 63% | +0.130 / 66% |
| 4 | +0.236 / 66% | +0.215 / 69% | +0.158 / 62% | +0.143 / 65% | +0.077 / 48% | +0.078 / 51% | +0.143 / 62% | +0.132 / 64% |
| 5 | +0.246 / 66% | +0.225 / 68% | +0.168 / 62% | +0.153 / 64% | +0.087 / 49% | +0.083 / 52% | +0.153 / 62% | +0.140 / 63% |
| 6 | +0.248 / 67% | +0.226 / 69% | +0.170 / 64% | +0.154 / 65% | +0.089 / 48% | +0.083 / 51% | +0.154 / 64% | +0.141 / 65% |
| 7 | +0.251 / 68% | +0.227 / 70% | +0.173 / 65% | +0.155 / 66% | +0.093 / 48% | +0.089 / 49% | +0.158 / 65% | +0.142 / 66% |
| 8 | +0.260 / 67% | +0.227 / 68% | +0.181 / 64% | +0.155 / 64% | +0.099 / 48% | +0.086 / 50% | +0.165 / 64% | +0.143 / 64% |
| 10 | +0.263 / 64% | +0.225 / 68% | +0.178 / 62% | +0.153 / 64% | +0.098 / 50% | +0.080 / 48% | +0.162 / 62% | +0.141 / 64% |
| flowx | +0.216 / 72% | +0.216 / 72% | +0.151 / 68% | +0.151 / 68% | +0.078 / 54% | +0.078 / 54% | +0.139 / 68% | +0.139 / 68% |
| oracle | +0.428 / 84% | - | +0.339 / 82% | - | +0.246 / 70% | - | +0.309 / 82% | - |

Reading: lane W, hot x quiet, trigger >= 2 SOL, 1 SOL position 1: the pure hold peaks at k=8 (+0.181; flip +0.162, hold 2 +0.158, hold 10 +0.178), the fill-rule version at k=7 (+0.155); flowx sits at +0.151 and the oracle at +0.339. The fill rule hurts the best horizon by -0.026.

### H.lane_C_all lane C, all classes, n=4614 (pure hold_k / hold_k_g, mean / win)

| k | s1_p0 pure | s1_p0 with fill rule | s1_p1 pure | s1_p1 with fill rule | s1_p2 pure | s1_p2 with fill rule | s3_p1 pure | s3_p1 with fill rule |
|---|---|---|---|---|---|---|---|---|
| flip (1) | +0.181 / 42% | +0.181 / 42% | +0.021 / 25% | +0.021 / 25% | -0.001 / 17% | -0.001 / 17% | +0.018 / 25% | +0.018 / 25% |
| 2 | +0.183 / 43% | +0.181 / 42% | +0.024 / 26% | +0.021 / 25% | +0.002 / 18% | -0.000 / 17% | +0.020 / 26% | +0.018 / 24% |
| 3 | +0.190 / 43% | +0.183 / 42% | +0.030 / 27% | +0.023 / 24% | +0.008 / 19% | +0.001 / 16% | +0.026 / 26% | +0.020 / 23% |
| 4 | +0.193 / 42% | +0.183 / 41% | +0.033 / 26% | +0.023 / 23% | +0.011 / 19% | +0.001 / 15% | +0.028 / 26% | +0.020 / 23% |
| 5 | +0.195 / 42% | +0.183 / 41% | +0.034 / 26% | +0.023 / 23% | +0.013 / 20% | +0.000 / 15% | +0.030 / 26% | +0.021 / 22% |
| 6 | +0.196 / 41% | +0.183 / 41% | +0.035 / 26% | +0.024 / 22% | +0.013 / 20% | +0.001 / 15% | +0.030 / 25% | +0.021 / 22% |
| 7 | +0.193 / 40% | +0.183 / 41% | +0.033 / 25% | +0.023 / 22% | +0.011 / 20% | +0.000 / 14% | +0.028 / 25% | +0.020 / 21% |
| 8 | +0.191 / 40% | +0.183 / 40% | +0.032 / 25% | +0.023 / 21% | +0.010 / 20% | +0.001 / 14% | +0.027 / 25% | +0.021 / 21% |
| 10 | +0.188 / 38% | +0.182 / 40% | +0.030 / 25% | +0.023 / 21% | +0.009 / 20% | +0.000 / 14% | +0.025 / 25% | +0.020 / 20% |
| flowx | +0.182 / 42% | +0.182 / 42% | +0.022 / 25% | +0.022 / 25% | +0.000 / 17% | +0.000 / 17% | +0.020 / 24% | +0.020 / 24% |
| oracle | +0.306 / 49% | - | +0.125 / 40% | - | +0.100 / 34% | - | +0.112 / 39% | - |

Reading: lane C, all classes, 1 SOL position 1: the pure hold peaks at k=6 (+0.035; flip +0.021, hold 2 +0.024, hold 10 +0.030), the fill-rule version at k=6 (+0.024); flowx sits at +0.022 and the oracle at +0.125. The fill rule hurts the best horizon by -0.011.

### H.lane_W_all_ge2 lane W, all, trigger >= 2 SOL, n=4550 (pure hold_k / hold_k_g, mean / win)

| k | s1_p0 pure | s1_p0 with fill rule | s1_p1 pure | s1_p1 with fill rule | s1_p2 pure | s1_p2 with fill rule | s3_p1 pure | s3_p1 with fill rule |
|---|---|---|---|---|---|---|---|---|
| flip (1) | +0.081 / 44% | +0.081 / 44% | +0.051 / 41% | +0.051 / 41% | +0.023 / 32% | +0.023 / 32% | +0.047 / 41% | +0.047 / 41% |
| 2 | +0.079 / 45% | +0.075 / 44% | +0.048 / 43% | +0.046 / 41% | +0.021 / 34% | +0.021 / 31% | +0.044 / 43% | +0.042 / 41% |
| 3 | +0.074 / 44% | +0.074 / 42% | +0.043 / 42% | +0.045 / 40% | +0.016 / 35% | +0.020 / 30% | +0.039 / 42% | +0.041 / 39% |
| 4 | +0.080 / 44% | +0.078 / 42% | +0.048 / 42% | +0.048 / 39% | +0.020 / 35% | +0.023 / 30% | +0.044 / 42% | +0.044 / 39% |
| 5 | +0.077 / 44% | +0.078 / 41% | +0.046 / 42% | +0.048 / 38% | +0.018 / 35% | +0.023 / 29% | +0.041 / 42% | +0.044 / 38% |
| 6 | +0.073 / 44% | +0.077 / 41% | +0.042 / 42% | +0.047 / 38% | +0.014 / 36% | +0.022 / 29% | +0.038 / 42% | +0.043 / 38% |
| 7 | +0.072 / 45% | +0.077 / 41% | +0.041 / 42% | +0.046 / 38% | +0.013 / 36% | +0.022 / 29% | +0.037 / 42% | +0.043 / 38% |
| 8 | +0.076 / 45% | +0.079 / 40% | +0.043 / 44% | +0.047 / 38% | +0.015 / 38% | +0.024 / 29% | +0.039 / 44% | +0.044 / 38% |
| 10 | +0.074 / 45% | +0.078 / 40% | +0.041 / 43% | +0.047 / 37% | +0.013 / 38% | +0.023 / 29% | +0.037 / 43% | +0.044 / 37% |
| flowx | +0.077 / 44% | +0.077 / 44% | +0.047 / 41% | +0.047 / 41% | +0.020 / 31% | +0.020 / 31% | +0.043 / 41% | +0.043 / 41% |
| oracle | +0.231 / 71% | - | +0.194 / 69% | - | +0.162 / 64% | - | +0.181 / 69% | - |

Reading: lane W, all, trigger >= 2 SOL, 1 SOL position 1: the pure hold peaks at k=2 (+0.048; flip +0.051, hold 2 +0.048, hold 10 +0.041), the fill-rule version at k=5 (+0.048); flowx sits at +0.047 and the oracle at +0.194. The fill rule hurts the best horizon by -0.000.

The curves above are at age >= 1, the same filter every other lane W table in this document uses. For comparison, the all-ages version of lane W hot x active >= 2 SOL (`hold_curve.lane_W_hot_active_ge2_allages` in the JSON, n=812 against n=494) reads flip +0.083 / 60% and hold 5 +0.101 / 58% against +0.114 / 62% and +0.119 / 59% at age >= 1: the age-0 triggers, which sit inside the mint's own create slot and belong to lane C, move the flip by -0.031. Before this fix the curves in this section were the all-ages ones while Findings 1, 5 and 6 quoted the age >= 1 group under the same label.


## Lane C good by G at the fill


### C.2 class good, size 1 SOL, position 0, split by the G of that position (mean / win)

| policy | G <0.5 (n=277) | G 0.5-1 (n=49) | G >=1 (n=250) |
|---|---|---|---|
| flip | +0.236 / 79% | +0.312 / 100% | +0.523 / 99% |
| flowx | +0.236 / 79% | +0.296 / 98% | +0.533 / 100% |
| flowx_rel | +0.239 / 79% | +0.295 / 100% | +0.533 / 100% |
| hold5 | +0.274 / 76% | +0.365 / 90% | +0.545 / 94% |
| hold10 | +0.269 / 68% | +0.344 / 76% | +0.500 / 84% |
| harvest_a50 | +0.235 / 78% | +0.295 / 100% | +0.521 / 100% |
| flowx_harvest_a50 | +0.236 / 79% | +0.299 / 100% | +0.523 / 100% |
| hold_3 | +0.251 / 78% | +0.322 / 98% | +0.536 / 96% |
| hold_5 | +0.274 / 76% | +0.365 / 90% | +0.545 / 94% |
| hold_6 | +0.274 / 75% | +0.365 / 88% | +0.543 / 92% |
| hold_3_g | +0.236 / 79% | +0.322 / 98% | +0.529 / 99% |
| hold_5_g | +0.236 / 79% | +0.365 / 90% | +0.535 / 98% |
| hold_8 | +0.267 / 70% | +0.357 / 76% | +0.525 / 90% |
| hold_8_g | +0.236 / 79% | +0.357 / 76% | +0.523 / 98% |
| hold_5_lead | +0.277 / 77% | +0.373 / 90% | +0.542 / 94% |
| hold_6_lead | +0.277 / 76% | +0.368 / 88% | +0.549 / 93% |
| hold_5_stop | +0.277 / 77% | +0.368 / 90% | +0.552 / 94% |
| hold_6_stop | +0.277 / 76% | +0.367 / 88% | +0.546 / 93% |
| hold5_lead | +0.236 / 79% | +0.373 / 90% | +0.533 / 99% |
| hold5_lead_t1 | +0.239 / 78% | +0.369 / 92% | +0.532 / 98% |
| hold5_dd10 | +0.236 / 79% | +0.368 / 90% | +0.534 / 99% |
| hold5_dd15 | +0.236 / 79% | +0.368 / 90% | +0.539 / 99% |
| flow_cum | +0.236 / 79% | +0.346 / 76% | +0.508 / 98% |
| flow_cum_x | +0.236 / 79% | +0.359 / 78% | +0.526 / 98% |
| flow_2neg | +0.236 / 79% | +0.292 / 98% | +0.536 / 99% |
| flow_2neg_x | +0.236 / 79% | +0.296 / 98% | +0.540 / 99% |
| flow_floor3 | +0.236 / 79% | +0.336 / 96% | +0.545 / 99% |
| harvest_floor3_a50 | +0.236 / 79% | +0.296 / 98% | +0.531 / 100% |
| harvest_a50_hold5 | +0.236 / 79% | +0.339 / 94% | +0.515 / 99% |
| quick_hold5 | +0.277 / 77% | +0.373 / 90% | +0.533 / 99% |
| quick_hold5_dd15 | +0.277 / 77% | +0.373 / 90% | +0.536 / 99% |
| oracle | +0.505 / 86% | +0.614 / 100% | +0.868 / 100% |

Largest mean among the advice policies, size 1 SOL, position 0 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): G <0.5: hold_5_lead +0.277 / 77% (n=277; +0.003 +/- 0.004 vs hold5, +0.041 +/- 0.019 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.000 over the runner-up quick_hold5, and 13 policies are within one standard error of it (quick_hold5, trail, hold_6_stop, quick_hold5_dd15, hold_6_lead, hold_5_stop, hold5, hold_5...)]; G 0.5-1: hold_7 +0.374 / 86% (n=49; +0.009 +/- 0.024 vs hold5, +0.078 +/- 0.057 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.000 over the runner-up hold_7_g, and 30 policies are within one standard error of it (hold_7_g, hold_5_lead, hold5_lead, quick_hold5, quick_hold5_dd15, hold5_lead_t1, hold_5_stop, hold5_dd10...)]; G >=1: hold_5_stop +0.552 / 94% (n=250; +0.007 +/- 0.003 vs hold5, +0.019 +/- 0.019 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.009 over the runner-up hold_6_lead, and 10 policies are within one standard error of it (hold_6_lead, hold_6_stop, flow_floor3, hold_4, flow, flow_2neg_x, hold_3, flow_2neg...)].

### C.2 class good, size 1 SOL, position 1, split by the G of that position (mean / win)

| policy | G <0.5 (n=279) | G 0.5-1 (n=48) | G >=1 (n=249) |
|---|---|---|---|
| flip | +0.017 / 32% | +0.027 / 92% | +0.234 / 98% |
| flowx | +0.017 / 32% | +0.017 / 90% | +0.245 / 98% |
| flowx_rel | +0.020 / 32% | +0.015 / 88% | +0.245 / 98% |
| hold5 | +0.047 / 44% | +0.079 / 65% | +0.260 / 78% |
| hold10 | +0.045 / 45% | +0.075 / 62% | +0.229 / 63% |
| harvest_a50 | +0.017 / 33% | +0.017 / 88% | +0.231 / 99% |
| flowx_harvest_a50 | +0.017 / 32% | +0.020 / 90% | +0.234 / 98% |
| hold_3 | +0.030 / 43% | +0.035 / 83% | +0.252 / 88% |
| hold_5 | +0.047 / 44% | +0.079 / 65% | +0.260 / 78% |
| hold_6 | +0.046 / 44% | +0.082 / 60% | +0.262 / 73% |
| hold_3_g | +0.017 / 32% | +0.035 / 83% | +0.243 / 95% |
| hold_5_g | +0.017 / 32% | +0.079 / 65% | +0.248 / 88% |
| hold_8 | +0.042 / 43% | +0.075 / 65% | +0.250 / 68% |
| hold_8_g | +0.017 / 32% | +0.075 / 65% | +0.242 / 83% |
| hold_5_lead | +0.049 / 42% | +0.083 / 65% | +0.258 / 79% |
| hold_6_lead | +0.047 / 41% | +0.083 / 58% | +0.267 / 76% |
| hold_5_stop | +0.048 / 43% | +0.081 / 65% | +0.266 / 78% |
| hold_6_stop | +0.047 / 44% | +0.083 / 60% | +0.263 / 73% |
| hold5_lead | +0.017 / 32% | +0.083 / 65% | +0.247 / 88% |
| hold5_lead_t1 | +0.022 / 39% | +0.081 / 65% | +0.247 / 88% |
| hold5_dd10 | +0.017 / 32% | +0.081 / 65% | +0.247 / 88% |
| hold5_dd15 | +0.017 / 32% | +0.081 / 65% | +0.251 / 88% |
| flow_cum | +0.017 / 32% | +0.075 / 62% | +0.229 / 77% |
| flow_cum_x | +0.017 / 32% | +0.075 / 54% | +0.241 / 83% |
| flow_2neg | +0.017 / 32% | +0.018 / 90% | +0.248 / 94% |
| flow_2neg_x | +0.017 / 32% | +0.020 / 90% | +0.252 / 95% |
| flow_floor3 | +0.017 / 32% | +0.043 / 81% | +0.255 / 94% |
| harvest_floor3_a50 | +0.017 / 32% | +0.017 / 90% | +0.242 / 98% |
| harvest_a50_hold5 | +0.017 / 32% | +0.056 / 67% | +0.229 / 90% |
| quick_hold5 | +0.049 / 42% | +0.083 / 65% | +0.247 / 88% |
| quick_hold5_dd15 | +0.048 / 42% | +0.083 / 65% | +0.249 / 89% |
| oracle | +0.230 / 65% | +0.273 / 98% | +0.532 / 100% |

Largest mean among the advice policies, size 1 SOL, position 1 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): G <0.5: trail +0.049 / 43% (n=279; +0.002 +/- 0.013 vs hold5, +0.032 +/- 0.018 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.013 over the runner-up hold_5_lead, and 14 policies are within one standard error of it (hold_5_lead, quick_hold5, quick_hold5_dd15, hold_5_stop, hold5, hold_5, hold_6_lead, hold_6_stop...)]; G 0.5-1: hold_7 +0.088 / 67% (n=48; +0.009 +/- 0.017 vs hold5, +0.070 +/- 0.045 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.000 over the runner-up hold_7_g, and 25 policies are within one standard error of it (hold_7_g, hold_5_lead, hold5_lead, quick_hold5, quick_hold5_dd15, hold_6_lead, hold_6_stop, hold_6...)]; G >=1: hold_6_lead +0.267 / 76% (n=249; +0.007 +/- 0.008 vs hold5, +0.022 +/- 0.018 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.008 over the runner-up hold_5_stop, and 10 policies are within one standard error of it (hold_5_stop, hold_6_stop, hold_6, hold5, hold_5, hold_4, flow, flow_floor3...)].

### C.2 class good, size 1 SOL, position 2, split by the G of that position (mean / win)

| policy | G <0.5 (n=380) | G 0.5-1 (n=55) | G >=1 (n=141) |
|---|---|---|---|
| flip | +0.008 / 28% | +0.016 / 80% | +0.196 / 98% |
| flowx | +0.008 / 28% | +0.009 / 75% | +0.212 / 97% |
| flowx_rel | +0.010 / 28% | +0.009 / 71% | +0.212 / 97% |
| hold5 | +0.046 / 41% | -0.030 / 36% | +0.231 / 69% |
| hold10 | +0.030 / 40% | -0.082 / 27% | +0.240 / 60% |
| harvest_a50 | +0.007 / 29% | +0.009 / 71% | +0.198 / 99% |
| flowx_harvest_a50 | +0.008 / 28% | +0.009 / 75% | +0.199 / 99% |
| hold_3 | +0.018 / 37% | -0.006 / 55% | +0.233 / 82% |
| hold_5 | +0.046 / 41% | -0.030 / 36% | +0.231 / 69% |
| hold_6 | +0.045 / 41% | -0.048 / 31% | +0.242 / 67% |
| hold_3_g | +0.008 / 28% | -0.006 / 55% | +0.218 / 90% |
| hold_5_g | +0.008 / 28% | -0.030 / 36% | +0.217 / 82% |
| hold_8 | +0.033 / 41% | -0.059 / 29% | +0.249 / 67% |
| hold_8_g | +0.008 / 28% | -0.059 / 29% | +0.228 / 76% |
| hold_5_lead | +0.048 / 39% | -0.030 / 36% | +0.227 / 70% |
| hold_6_lead | +0.046 / 38% | -0.037 / 31% | +0.246 / 68% |
| hold_5_stop | +0.048 / 41% | -0.030 / 36% | +0.237 / 70% |
| hold_6_stop | +0.046 / 41% | -0.045 / 31% | +0.242 / 66% |
| hold5_lead | +0.008 / 28% | -0.030 / 36% | +0.214 / 82% |
| hold5_lead_t1 | +0.011 / 34% | -0.029 / 36% | +0.216 / 80% |
| hold5_dd10 | +0.008 / 28% | -0.029 / 36% | +0.214 / 81% |
| hold5_dd15 | +0.008 / 28% | -0.030 / 36% | +0.221 / 81% |
| flow_cum | +0.008 / 28% | -0.071 / 22% | +0.220 / 72% |
| flow_cum_x | +0.008 / 28% | -0.055 / 22% | +0.225 / 75% |
| flow_2neg | +0.008 / 28% | -0.015 / 53% | +0.227 / 91% |
| flow_2neg_x | +0.008 / 28% | -0.006 / 55% | +0.228 / 91% |
| flow_floor3 | +0.008 / 28% | -0.010 / 53% | +0.230 / 90% |
| harvest_floor3_a50 | +0.008 / 28% | +0.009 / 75% | +0.209 / 97% |
| harvest_a50_hold5 | +0.008 / 28% | -0.033 / 36% | +0.197 / 84% |
| quick_hold5 | +0.048 / 39% | -0.030 / 36% | +0.214 / 82% |
| quick_hold5_dd15 | +0.048 / 39% | -0.030 / 36% | +0.218 / 82% |
| oracle | +0.228 / 62% | +0.151 / 95% | +0.533 / 99% |

Largest mean among the advice policies, size 1 SOL, position 2 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): G <0.5: hold_5_stop +0.048 / 41% (n=380; +0.002 +/- 0.002 vs hold5, +0.040 +/- 0.012 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.002 over the runner-up hold_5_lead, and 6 policies are within one standard error of it (hold_5_lead, quick_hold5, quick_hold5_dd15, hold_6_stop, hold_6_lead, hold_6)]; G 0.5-1: flip +0.016 / 80% (n=55; +0.046 +/- 0.024 vs hold5, +0.007 +/- 0.010 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.014 over the runner-up flowx_t1, and 4 policies are within one standard error of it (flowx_t1, flow, flowx, harvest_floor3_a50)]; G >=1: hold_8 +0.249 / 67% (n=141; +0.019 +/- 0.020 vs hold5, +0.037 +/- 0.032 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.018 over the runner-up hold_6_lead, and 15 policies are within one standard error of it (hold_6_lead, hold_6_stop, hold_6, hold10, hold_10, trail, hold_5_stop, hold_4...)].

### C.2 class good, size 3 SOL, position 1, split by the G of that position (mean / win)

| policy | G <0.5 (n=279) | G 0.5-1 (n=48) | G >=1 (n=249) |
|---|---|---|---|
| flip | +0.015 / 32% | +0.024 / 92% | +0.213 / 98% |
| flowx | +0.015 / 32% | +0.015 / 90% | +0.225 / 97% |
| flowx_rel | +0.015 / 32% | +0.025 / 92% | +0.225 / 97% |
| hold5 | +0.041 / 43% | +0.070 / 65% | +0.234 / 78% |
| hold10 | +0.038 / 45% | +0.064 / 62% | +0.203 / 62% |
| harvest_a50 | +0.021 / 34% | +0.015 / 90% | +0.219 / 98% |
| flowx_harvest_a50 | +0.015 / 32% | +0.016 / 90% | +0.217 / 97% |
| hold_3 | +0.026 / 43% | +0.032 / 83% | +0.227 / 88% |
| hold_5 | +0.041 / 43% | +0.070 / 65% | +0.234 / 78% |
| hold_6 | +0.040 / 44% | +0.073 / 60% | +0.234 / 72% |
| hold_3_g | +0.015 / 32% | +0.032 / 83% | +0.221 / 92% |
| hold_5_g | +0.015 / 32% | +0.070 / 65% | +0.227 / 87% |
| hold_8 | +0.035 / 43% | +0.066 / 65% | +0.223 / 68% |
| hold_8_g | +0.015 / 32% | +0.066 / 65% | +0.218 / 80% |
| hold_5_lead | +0.043 / 42% | +0.074 / 65% | +0.232 / 78% |
| hold_6_lead | +0.041 / 40% | +0.074 / 58% | +0.240 / 75% |
| hold_5_stop | +0.042 / 43% | +0.072 / 65% | +0.239 / 78% |
| hold_6_stop | +0.041 / 43% | +0.074 / 60% | +0.234 / 73% |
| hold5_lead | +0.015 / 32% | +0.074 / 65% | +0.225 / 86% |
| hold5_lead_t1 | +0.019 / 38% | +0.072 / 65% | +0.226 / 86% |
| hold5_dd10 | +0.015 / 32% | +0.072 / 65% | +0.226 / 87% |
| hold5_dd15 | +0.015 / 32% | +0.072 / 65% | +0.231 / 86% |
| flow_cum | +0.015 / 32% | +0.064 / 62% | +0.204 / 75% |
| flow_cum_x | +0.015 / 32% | +0.065 / 54% | +0.218 / 81% |
| flow_2neg | +0.015 / 32% | +0.015 / 90% | +0.226 / 93% |
| flow_2neg_x | +0.015 / 32% | +0.017 / 90% | +0.229 / 94% |
| flow_floor3 | +0.015 / 32% | +0.038 / 81% | +0.233 / 91% |
| harvest_floor3_a50 | +0.015 / 32% | +0.015 / 90% | +0.222 / 97% |
| harvest_a50_hold5 | +0.015 / 32% | +0.056 / 65% | +0.216 / 88% |
| quick_hold5 | +0.043 / 42% | +0.074 / 65% | +0.225 / 86% |
| quick_hold5_dd15 | +0.042 / 42% | +0.074 / 65% | +0.228 / 87% |
| oracle | +0.208 / 65% | +0.247 / 98% | +0.477 / 100% |

Largest mean among the advice policies, size 3 SOL, position 1 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): G <0.5: hold_5_lead +0.043 / 42% (n=279; +0.002 +/- 0.003 vs hold5, +0.028 +/- 0.012 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.000 over the runner-up quick_hold5, and 14 policies are within one standard error of it (quick_hold5, quick_hold5_dd15, trail, hold_5_stop, hold5, hold_5, hold_6_lead, hold_6_stop...)]; G 0.5-1: ladder +0.078 / 58% (n=48; +0.008 +/- 0.031 vs hold5, +0.063 +/- 0.054 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.029 over the runner-up hold_7, and 32 policies are within one standard error of it (hold_7, hold_7_g, hold_5_lead, hold5_lead, quick_hold5, quick_hold5_dd15, hold_6_lead, hold_6_stop...)]; G >=1: hold_6_lead +0.240 / 75% (n=249; +0.006 +/- 0.007 vs hold5, +0.015 +/- 0.016 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.007 over the runner-up hold_5_stop, and 13 policies are within one standard error of it (hold_5_stop, hold_6_stop, hold5, hold_5, hold_4, flow_floor3, flow, hold5_dd15...)].

Reading: class good at 1 SOL position 1, G <0.5 (n=279): trail +0.049 / 43% (flowx +0.017, hold5 +0.047, hold_3 +0.030, quick_hold5 +0.049); G 0.5-1 (n=48): hold_7 +0.088 / 67% (flowx +0.017, hold5 +0.079, hold_3 +0.035, quick_hold5 +0.083); G >=1 (n=249): hold_6_lead +0.267 / 76% (flowx +0.245, hold5 +0.260, hold_3 +0.252, quick_hold5 +0.247).

## Lane W by quiet / active x hot


### W.1 trigger >= 2 SOL, size 1 SOL, position 0 (mean / win)

| policy | quiet_hot (n=120) | active_hot (n=494) | quiet_cold (n=1142) | active_cold (n=2794) | all_hot (n=614) | all_cold (n=3936) |
|---|---|---|---|---|---|---|
| flip | +0.227 / 72% | +0.141 / 65% | +0.049 / 32% | +0.078 / 44% | +0.158 / 66% | +0.069 / 40% |
| flowx | +0.216 / 72% | +0.137 / 66% | +0.043 / 32% | +0.073 / 44% | +0.152 / 67% | +0.065 / 40% |
| flowx_rel | +0.217 / 72% | +0.137 / 66% | +0.043 / 32% | +0.074 / 44% | +0.152 / 67% | +0.065 / 40% |
| hold5 | +0.246 / 66% | +0.151 / 61% | +0.044 / 35% | +0.071 / 44% | +0.169 / 62% | +0.063 / 41% |
| hold10 | +0.263 / 64% | +0.135 / 58% | +0.039 / 37% | +0.069 / 45% | +0.160 / 59% | +0.060 / 42% |
| harvest_a50 | +0.214 / 74% | +0.137 / 69% | +0.040 / 33% | +0.066 / 47% | +0.152 / 70% | +0.058 / 43% |
| flowx_harvest_a50 | +0.220 / 73% | +0.139 / 66% | +0.044 / 33% | +0.073 / 44% | +0.155 / 68% | +0.065 / 41% |
| hold_3 | +0.211 / 68% | +0.119 / 62% | +0.042 / 34% | +0.073 / 44% | +0.137 / 63% | +0.064 / 41% |
| hold_5 | +0.246 / 66% | +0.151 / 61% | +0.044 / 35% | +0.071 / 44% | +0.169 / 62% | +0.063 / 41% |
| hold_6 | +0.248 / 67% | +0.153 / 61% | +0.039 / 34% | +0.066 / 44% | +0.171 / 62% | +0.058 / 42% |
| hold_3_g | +0.206 / 71% | +0.130 / 63% | +0.041 / 31% | +0.072 / 42% | +0.145 / 65% | +0.063 / 39% |
| hold_5_g | +0.225 / 68% | +0.148 / 62% | +0.041 / 30% | +0.075 / 41% | +0.163 / 63% | +0.065 / 38% |
| hold_8 | +0.260 / 67% | +0.145 / 61% | +0.041 / 36% | +0.069 / 45% | +0.168 / 62% | +0.061 / 42% |
| hold_8_g | +0.227 / 68% | +0.149 / 61% | +0.042 / 30% | +0.075 / 40% | +0.164 / 63% | +0.065 / 37% |
| hold_5_lead | +0.245 / 65% | +0.148 / 61% | +0.040 / 35% | +0.069 / 44% | +0.167 / 62% | +0.060 / 41% |
| hold_6_lead | +0.246 / 66% | +0.148 / 61% | +0.036 / 35% | +0.065 / 44% | +0.167 / 62% | +0.057 / 42% |
| hold_5_stop | +0.250 / 66% | +0.147 / 60% | +0.041 / 35% | +0.068 / 43% | +0.167 / 61% | +0.060 / 41% |
| hold_6_stop | +0.249 / 66% | +0.147 / 60% | +0.037 / 34% | +0.063 / 43% | +0.167 / 61% | +0.055 / 41% |
| hold5_lead | +0.224 / 68% | +0.146 / 61% | +0.039 / 30% | +0.073 / 41% | +0.161 / 63% | +0.063 / 38% |
| hold5_lead_t1 | +0.237 / 68% | +0.145 / 63% | +0.043 / 32% | +0.078 / 44% | +0.163 / 64% | +0.068 / 40% |
| hold5_dd10 | +0.226 / 68% | +0.144 / 62% | +0.040 / 31% | +0.071 / 41% | +0.160 / 63% | +0.062 / 38% |
| hold5_dd15 | +0.225 / 68% | +0.145 / 61% | +0.040 / 31% | +0.071 / 41% | +0.161 / 62% | +0.062 / 38% |
| flow_cum | +0.225 / 68% | +0.142 / 58% | +0.041 / 29% | +0.075 / 38% | +0.159 / 60% | +0.065 / 36% |
| flow_cum_x | +0.218 / 68% | +0.137 / 60% | +0.041 / 30% | +0.072 / 40% | +0.153 / 61% | +0.063 / 37% |
| flow_2neg | +0.213 / 71% | +0.140 / 65% | +0.044 / 32% | +0.076 / 42% | +0.154 / 66% | +0.067 / 39% |
| flow_2neg_x | +0.210 / 70% | +0.133 / 64% | +0.042 / 32% | +0.072 / 42% | +0.148 / 65% | +0.063 / 39% |
| flow_floor3 | +0.224 / 69% | +0.148 / 64% | +0.041 / 31% | +0.072 / 42% | +0.163 / 65% | +0.063 / 39% |
| harvest_floor3_a50 | +0.215 / 72% | +0.136 / 66% | +0.043 / 32% | +0.073 / 44% | +0.152 / 67% | +0.065 / 40% |
| harvest_a50_hold5 | +0.229 / 70% | +0.151 / 64% | +0.041 / 31% | +0.071 / 42% | +0.166 / 65% | +0.062 / 39% |
| quick_hold5 | +0.231 / 68% | +0.141 / 65% | +0.040 / 36% | +0.064 / 46% | +0.159 / 65% | +0.057 / 43% |
| quick_hold5_dd15 | +0.234 / 70% | +0.141 / 64% | +0.041 / 36% | +0.063 / 46% | +0.160 / 65% | +0.057 / 43% |
| oracle | +0.428 / 84% | +0.345 / 84% | +0.119 / 56% | +0.249 / 74% | +0.361 / 84% | +0.211 / 69% |

Largest mean among the advice policies, trigger >= 2 SOL, size 1 SOL, position 0 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): quiet_hot: hold10 +0.263 / 64% (n=120; +0.016 +/- 0.025 vs hold5, +0.046 +/- 0.041 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.000 over the runner-up hold_10, and 14 policies are within one standard error of it (hold_10, hold_8, hold_7, hold_5_stop, hold_6_stop, hold_6, hold5, hold_5...)]; active_hot: hold_7 +0.156 / 62% (n=494; +0.005 +/- 0.005 vs hold5, +0.019 +/- 0.013 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.004 over the runner-up hold_6, and 9 policies are within one standard error of it (hold_6, costfirst_a50, hold_7_g, harvest_a50_hold5, hold_6_g, hold_8_g, hold_4, hold_5_g...)]; quiet_cold: costfirst_a50 +0.049 / 33% (n=1142; +0.005 +/- 0.006 vs hold5, +0.006 +/- 0.003 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.003 over the runner-up flip, and 7 policies are within one standard error of it (flip, flow, flowx_t1, hold_2, hold5, hold_5, hold_4)]; active_cold: flow +0.080 / 43% (n=2794; +0.009 +/- 0.004 vs hold5, +0.006 +/- 0.002 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.003 over the runner-up costfirst_a50, and 3 policies are within one standard error of it (costfirst_a50, flip, hold5_lead_t1)]; all_hot: hold_7 +0.174 / 63% (n=614; +0.005 +/- 0.004 vs hold5, +0.022 +/- 0.012 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.003 over the runner-up hold_6, and 3 policies are within one standard error of it (hold_6, costfirst_a50, harvest_a50_hold5)]; all_cold: costfirst_a50 +0.071 / 41% (n=3936; +0.007 +/- 0.004 vs hold5, +0.006 +/- 0.002 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.002 over the runner-up flow, and 2 policies are within one standard error of it (flow, flip)].

### W.1 trigger >= 2 SOL, size 1 SOL, position 1 (mean / win)

| policy | quiet_hot (n=120) | active_hot (n=494) | quiet_cold (n=1142) | active_cold (n=2794) | all_hot (n=614) | all_cold (n=3936) |
|---|---|---|---|---|---|---|
| flip | +0.162 / 68% | +0.114 / 62% | +0.023 / 31% | +0.046 / 41% | +0.124 / 63% | +0.039 / 38% |
| flow | +0.164 / 67% | +0.108 / 59% | +0.021 / 31% | +0.048 / 40% | +0.119 / 61% | +0.040 / 37% |
| flowx | +0.151 / 68% | +0.110 / 63% | +0.018 / 31% | +0.043 / 41% | +0.118 / 64% | +0.035 / 38% |
| flowx_t1 | +0.153 / 66% | +0.106 / 62% | +0.021 / 32% | +0.045 / 43% | +0.115 / 63% | +0.038 / 40% |
| flowx_rel | +0.152 / 68% | +0.109 / 63% | +0.018 / 31% | +0.043 / 40% | +0.118 / 64% | +0.035 / 38% |
| ladder | +0.148 / 65% | +0.104 / 57% | +0.016 / 34% | +0.039 / 42% | +0.113 / 59% | +0.033 / 39% |
| trail | +0.160 / 64% | +0.101 / 54% | +0.014 / 37% | +0.034 / 40% | +0.113 / 56% | +0.029 / 39% |
| hold5 | +0.168 / 62% | +0.119 / 59% | +0.017 / 34% | +0.039 / 42% | +0.129 / 60% | +0.033 / 40% |
| hold10 | +0.178 / 62% | +0.104 / 56% | +0.012 / 36% | +0.036 / 43% | +0.118 / 58% | +0.029 / 41% |
| flowx_harvest_a50 | +0.155 / 69% | +0.112 / 63% | +0.019 / 31% | +0.041 / 41% | +0.120 / 64% | +0.035 / 38% |
| harvest_a50 | +0.147 / 70% | +0.109 / 67% | +0.016 / 32% | +0.035 / 44% | +0.117 / 67% | +0.030 / 40% |
| costfirst_a50 | +0.163 / 69% | +0.119 / 63% | +0.022 / 31% | +0.045 / 41% | +0.127 / 64% | +0.038 / 38% |
| hold_2 | +0.158 / 65% | +0.106 / 62% | +0.020 / 32% | +0.045 / 43% | +0.116 / 63% | +0.038 / 40% |
| hold_3 | +0.145 / 63% | +0.093 / 60% | +0.016 / 33% | +0.041 / 42% | +0.103 / 60% | +0.034 / 39% |
| hold_4 | +0.158 / 62% | +0.118 / 60% | +0.017 / 33% | +0.044 / 42% | +0.125 / 60% | +0.036 / 39% |
| hold_5 | +0.168 / 62% | +0.119 / 59% | +0.017 / 34% | +0.039 / 42% | +0.129 / 60% | +0.033 / 40% |
| hold_6 | +0.170 / 64% | +0.121 / 60% | +0.013 / 34% | +0.035 / 42% | +0.131 / 60% | +0.028 / 40% |
| hold_7 | +0.173 / 65% | +0.124 / 60% | +0.012 / 34% | +0.032 / 42% | +0.134 / 61% | +0.026 / 40% |
| hold_8 | +0.181 / 64% | +0.114 / 60% | +0.014 / 35% | +0.037 / 43% | +0.127 / 61% | +0.030 / 41% |
| hold_10 | +0.178 / 62% | +0.104 / 56% | +0.012 / 36% | +0.036 / 43% | +0.118 / 58% | +0.029 / 41% |
| hold_2_g | +0.149 / 67% | +0.109 / 62% | +0.018 / 31% | +0.041 / 40% | +0.117 / 63% | +0.035 / 38% |
| hold_3_g | +0.141 / 67% | +0.103 / 61% | +0.017 / 30% | +0.041 / 39% | +0.111 / 62% | +0.034 / 36% |
| hold_4_g | +0.143 / 65% | +0.116 / 60% | +0.017 / 29% | +0.044 / 39% | +0.121 / 61% | +0.036 / 36% |
| hold_5_g | +0.153 / 64% | +0.118 / 58% | +0.016 / 29% | +0.044 / 38% | +0.125 / 59% | +0.036 / 35% |
| hold_6_g | +0.154 / 65% | +0.119 / 60% | +0.015 / 28% | +0.042 / 37% | +0.126 / 61% | +0.034 / 35% |
| hold_7_g | +0.155 / 66% | +0.121 / 60% | +0.015 / 28% | +0.041 / 37% | +0.128 / 61% | +0.033 / 34% |
| hold_8_g | +0.155 / 64% | +0.119 / 59% | +0.016 / 28% | +0.043 / 37% | +0.126 / 60% | +0.035 / 34% |
| hold_10_g | +0.153 / 64% | +0.114 / 55% | +0.015 / 28% | +0.044 / 36% | +0.122 / 57% | +0.035 / 34% |
| hold_5_lead | +0.167 / 62% | +0.116 / 60% | +0.015 / 34% | +0.037 / 42% | +0.126 / 60% | +0.030 / 40% |
| hold_6_lead | +0.168 / 63% | +0.117 / 60% | +0.011 / 34% | +0.033 / 42% | +0.127 / 60% | +0.027 / 40% |
| hold_5_stop | +0.172 / 62% | +0.116 / 58% | +0.015 / 34% | +0.036 / 41% | +0.127 / 59% | +0.030 / 39% |
| hold_6_stop | +0.171 / 63% | +0.116 / 58% | +0.011 / 34% | +0.031 / 41% | +0.126 / 59% | +0.026 / 39% |
| hold5_lead | +0.152 / 64% | +0.116 / 58% | +0.014 / 29% | +0.042 / 38% | +0.123 / 59% | +0.034 / 35% |
| hold5_lead_t1 | +0.163 / 64% | +0.115 / 60% | +0.017 / 30% | +0.046 / 42% | +0.124 / 61% | +0.038 / 38% |
| hold5_dd10 | +0.154 / 64% | +0.114 / 58% | +0.015 / 29% | +0.040 / 38% | +0.122 / 59% | +0.033 / 35% |
| hold5_dd15 | +0.153 / 64% | +0.115 / 58% | +0.015 / 29% | +0.041 / 38% | +0.122 / 59% | +0.033 / 35% |
| flow_cum | +0.153 / 64% | +0.112 / 55% | +0.015 / 28% | +0.044 / 35% | +0.120 / 57% | +0.035 / 33% |
| flow_cum_x | +0.146 / 64% | +0.107 / 56% | +0.015 / 29% | +0.041 / 36% | +0.115 / 57% | +0.033 / 34% |
| flow_2neg | +0.148 / 67% | +0.113 / 62% | +0.019 / 30% | +0.045 / 39% | +0.120 / 63% | +0.038 / 36% |
| flow_2neg_x | +0.145 / 66% | +0.105 / 61% | +0.017 / 30% | +0.041 / 39% | +0.113 / 62% | +0.034 / 37% |
| flow_floor3 | +0.152 / 65% | +0.118 / 61% | +0.017 / 30% | +0.041 / 39% | +0.124 / 62% | +0.034 / 36% |
| harvest_floor3_a50 | +0.150 / 68% | +0.109 / 63% | +0.018 / 31% | +0.042 / 41% | +0.117 / 64% | +0.035 / 38% |
| harvest_a50_hold5 | +0.157 / 66% | +0.121 / 61% | +0.017 / 30% | +0.039 / 39% | +0.128 / 62% | +0.033 / 36% |
| quick_hold5 | +0.157 / 64% | +0.111 / 63% | +0.015 / 35% | +0.033 / 44% | +0.120 / 63% | +0.027 / 41% |
| quick_hold5_dd15 | +0.161 / 66% | +0.111 / 62% | +0.016 / 36% | +0.032 / 44% | +0.121 / 63% | +0.027 / 41% |
| oracle | +0.339 / 82% | +0.311 / 83% | +0.088 / 55% | +0.211 / 72% | +0.316 / 83% | +0.175 / 67% |

Largest mean among the advice policies, trigger >= 2 SOL, size 1 SOL, position 1 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): quiet_hot: hold_8 +0.181 / 64% (n=120; +0.013 +/- 0.019 vs hold5, +0.030 +/- 0.027 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.013 over the runner-up hold10, and 16 policies are within one standard error of it (hold10, hold_10, hold_7, hold_5_stop, hold_6_stop, hold_6, hold5, hold_5...)]; active_hot: hold_7 +0.124 / 60% (n=494; +0.005 +/- 0.005 vs hold5, +0.015 +/- 0.012 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.007 over the runner-up hold_7_g, and 12 policies are within one standard error of it (hold_7_g, hold_6, harvest_a50_hold5, hold_6_g, hold_8_g, costfirst_a50, hold_5_g, flow_floor3...)]; quiet_cold: flip +0.023 / 31% (n=1142; +0.005 +/- 0.005 vs hold5, +0.004 +/- 0.001 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.002 over the runner-up costfirst_a50, and 2 policies are within one standard error of it (costfirst_a50, flow)]; active_cold: flow +0.048 / 40% (n=2794; +0.009 +/- 0.004 vs hold5, +0.005 +/- 0.002 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.002 over the runner-up flip, and 3 policies are within one standard error of it (hold5_lead_t1, flip, flow_2neg)]; all_hot: hold_7 +0.134 / 61% (n=614; +0.005 +/- 0.004 vs hold5, +0.016 +/- 0.011 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.003 over the runner-up hold_6, and 5 policies are within one standard error of it (hold_6, harvest_a50_hold5, hold_7_g, costfirst_a50, flip)]; all_cold: flow +0.040 / 37% (n=3936; +0.007 +/- 0.003 vs hold5, +0.005 +/- 0.001 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up flip, and 1 policies are within one standard error of it (flip)].

### W.1 trigger >= 2 SOL, size 1 SOL, position 2 (mean / win)

| policy | quiet_hot (n=120) | active_hot (n=494) | quiet_cold (n=1142) | active_cold (n=2794) | all_hot (n=614) | all_cold (n=3936) |
|---|---|---|---|---|---|---|
| flip | +0.082 / 55% | +0.057 / 46% | +0.004 / 20% | +0.022 / 33% | +0.061 / 48% | +0.017 / 29% |
| flowx | +0.078 / 54% | +0.054 / 45% | +0.001 / 19% | +0.020 / 32% | +0.059 / 47% | +0.014 / 29% |
| flowx_rel | +0.078 / 54% | +0.053 / 44% | +0.001 / 19% | +0.020 / 32% | +0.058 / 46% | +0.014 / 28% |
| hold5 | +0.087 / 49% | +0.059 / 48% | -0.002 / 25% | +0.016 / 37% | +0.065 / 49% | +0.011 / 33% |
| hold10 | +0.098 / 50% | +0.045 / 48% | -0.007 / 30% | +0.013 / 39% | +0.056 / 49% | +0.007 / 37% |
| harvest_a50 | +0.077 / 55% | +0.052 / 49% | -0.001 / 20% | +0.014 / 36% | +0.057 / 50% | +0.010 / 31% |
| flowx_harvest_a50 | +0.080 / 55% | +0.054 / 46% | +0.001 / 19% | +0.019 / 33% | +0.059 / 48% | +0.014 / 29% |
| hold_3 | +0.067 / 50% | +0.036 / 48% | -0.002 / 23% | +0.018 / 36% | +0.042 / 48% | +0.012 / 32% |
| hold_5 | +0.087 / 49% | +0.059 / 48% | -0.002 / 25% | +0.016 / 37% | +0.065 / 49% | +0.011 / 33% |
| hold_6 | +0.089 / 48% | +0.061 / 48% | -0.006 / 26% | +0.011 / 37% | +0.067 / 48% | +0.006 / 34% |
| hold_3_g | +0.074 / 52% | +0.052 / 44% | +0.001 / 19% | +0.020 / 31% | +0.056 / 46% | +0.014 / 27% |
| hold_5_g | +0.083 / 52% | +0.066 / 44% | +0.001 / 18% | +0.022 / 31% | +0.070 / 46% | +0.016 / 27% |
| hold_8 | +0.099 / 48% | +0.055 / 48% | -0.005 / 28% | +0.013 / 39% | +0.063 / 48% | +0.008 / 36% |
| hold_8_g | +0.086 / 50% | +0.068 / 44% | +0.001 / 19% | +0.022 / 30% | +0.072 / 45% | +0.016 / 26% |
| hold_5_lead | +0.086 / 49% | +0.057 / 48% | -0.004 / 25% | +0.014 / 36% | +0.062 / 48% | +0.009 / 33% |
| hold_6_lead | +0.087 / 48% | +0.057 / 47% | -0.007 / 26% | +0.010 / 37% | +0.063 / 48% | +0.005 / 34% |
| hold_5_stop | +0.091 / 48% | +0.056 / 48% | -0.003 / 25% | +0.013 / 36% | +0.063 / 48% | +0.008 / 33% |
| hold_6_stop | +0.090 / 47% | +0.056 / 47% | -0.007 / 26% | +0.008 / 36% | +0.063 / 47% | +0.004 / 33% |
| hold5_lead | +0.083 / 52% | +0.066 / 44% | -0.001 / 18% | +0.020 / 31% | +0.069 / 46% | +0.014 / 27% |
| hold5_lead_t1 | +0.083 / 52% | +0.060 / 47% | +0.001 / 21% | +0.022 / 35% | +0.065 / 48% | +0.016 / 31% |
| hold5_dd10 | +0.087 / 52% | +0.063 / 43% | -0.000 / 18% | +0.019 / 30% | +0.067 / 45% | +0.014 / 27% |
| hold5_dd15 | +0.086 / 51% | +0.064 / 44% | -0.001 / 18% | +0.019 / 30% | +0.068 / 45% | +0.014 / 27% |
| flow_cum | +0.080 / 47% | +0.057 / 39% | -0.000 / 18% | +0.023 / 28% | +0.061 / 40% | +0.016 / 25% |
| flow_cum_x | +0.078 / 48% | +0.056 / 40% | -0.001 / 18% | +0.020 / 29% | +0.060 / 42% | +0.014 / 26% |
| flow_2neg | +0.077 / 54% | +0.059 / 45% | +0.002 / 19% | +0.022 / 31% | +0.063 / 47% | +0.016 / 27% |
| flow_2neg_x | +0.077 / 53% | +0.052 / 45% | +0.000 / 19% | +0.019 / 31% | +0.057 / 46% | +0.014 / 27% |
| flow_floor3 | +0.083 / 52% | +0.064 / 44% | +0.000 / 19% | +0.020 / 31% | +0.068 / 46% | +0.014 / 27% |
| harvest_floor3_a50 | +0.077 / 55% | +0.053 / 45% | +0.001 / 19% | +0.019 / 32% | +0.058 / 47% | +0.014 / 29% |
| harvest_a50_hold5 | +0.086 / 52% | +0.067 / 46% | +0.001 / 19% | +0.019 / 32% | +0.070 / 47% | +0.013 / 28% |
| quick_hold5 | +0.080 / 52% | +0.049 / 51% | -0.003 / 26% | +0.010 / 38% | +0.055 / 51% | +0.006 / 34% |
| quick_hold5_dd15 | +0.083 / 52% | +0.049 / 50% | -0.002 / 26% | +0.009 / 37% | +0.056 / 50% | +0.005 / 34% |
| oracle | +0.246 / 70% | +0.242 / 75% | +0.067 / 47% | +0.182 / 68% | +0.242 / 74% | +0.149 / 62% |

Largest mean among the advice policies, trigger >= 2 SOL, size 1 SOL, position 2 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): quiet_hot: hold_8 +0.099 / 48% (n=120; +0.012 +/- 0.017 vs hold5, +0.021 +/- 0.024 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.013 over the runner-up hold10, and 33 policies are within one standard error of it (hold10, hold_10, hold_7, hold_5_stop, hold_6_stop, hold_6, hold_7_g, hold_6_lead...)]; active_hot: hold_7_g +0.070 / 45% (n=494; +0.011 +/- 0.007 vs hold5, +0.016 +/- 0.005 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.003 over the runner-up hold_8_g, and 2 policies are within one standard error of it (hold_8_g, hold_7)]; quiet_cold: flip +0.004 / 20% (n=1142; +0.005 +/- 0.004 vs hold5, +0.003 +/- 0.001 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.002 over the runner-up costfirst_a50, and 2 policies are within one standard error of it (costfirst_a50, flow)]; active_cold: flow +0.024 / 32% (n=2794; +0.009 +/- 0.004 vs hold5, +0.004 +/- 0.002 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.003 over the runner-up hold_10_g, and 5 policies are within one standard error of it (hold_10_g, flow_cum, flip, hold_8_g, flow_2neg)]; all_hot: hold_7_g +0.074 / 46% (n=614; +0.009 +/- 0.006 vs hold5, +0.015 +/- 0.005 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.003 over the runner-up hold_8_g, and 2 policies are within one standard error of it (hold_8_g, hold_7)]; all_cold: flow +0.018 / 29% (n=3936; +0.007 +/- 0.003 vs hold5, +0.004 +/- 0.001 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up flip, and 4 policies are within one standard error of it (flip, hold_10_g, flow_2neg, hold_8_g)].

### W.1 trigger >= 2 SOL, size 3 SOL, position 1 (mean / win)

| policy | quiet_hot (n=120) | active_hot (n=494) | quiet_cold (n=1142) | active_cold (n=2794) | all_hot (n=614) | all_cold (n=3936) |
|---|---|---|---|---|---|---|
| flip | +0.149 / 68% | +0.106 / 62% | +0.020 / 31% | +0.043 / 40% | +0.114 / 63% | +0.036 / 38% |
| flowx | +0.139 / 68% | +0.102 / 62% | +0.017 / 31% | +0.040 / 40% | +0.109 / 63% | +0.033 / 38% |
| flowx_rel | +0.143 / 69% | +0.102 / 62% | +0.017 / 31% | +0.040 / 40% | +0.110 / 64% | +0.033 / 38% |
| hold5 | +0.153 / 62% | +0.109 / 59% | +0.015 / 34% | +0.035 / 42% | +0.118 / 60% | +0.029 / 39% |
| hold10 | +0.162 / 62% | +0.095 / 56% | +0.009 / 36% | +0.032 / 43% | +0.108 / 58% | +0.026 / 41% |
| harvest_a50 | +0.141 / 68% | +0.099 / 65% | +0.016 / 32% | +0.035 / 41% | +0.107 / 65% | +0.029 / 39% |
| flowx_harvest_a50 | +0.143 / 69% | +0.104 / 63% | +0.017 / 31% | +0.039 / 40% | +0.112 / 64% | +0.033 / 38% |
| hold_3 | +0.133 / 63% | +0.086 / 60% | +0.014 / 33% | +0.037 / 42% | +0.095 / 60% | +0.031 / 39% |
| hold_5 | +0.153 / 62% | +0.109 / 59% | +0.015 / 34% | +0.035 / 42% | +0.118 / 60% | +0.029 / 39% |
| hold_6 | +0.154 / 64% | +0.111 / 60% | +0.011 / 34% | +0.031 / 42% | +0.119 / 60% | +0.025 / 39% |
| hold_3_g | +0.130 / 66% | +0.096 / 60% | +0.015 / 30% | +0.039 / 39% | +0.103 / 61% | +0.032 / 36% |
| hold_5_g | +0.140 / 63% | +0.109 / 58% | +0.014 / 29% | +0.041 / 38% | +0.115 / 59% | +0.033 / 35% |
| hold_8 | +0.165 / 64% | +0.104 / 60% | +0.011 / 35% | +0.033 / 43% | +0.116 / 61% | +0.027 / 41% |
| hold_8_g | +0.143 / 64% | +0.111 / 59% | +0.014 / 28% | +0.040 / 37% | +0.117 / 60% | +0.033 / 34% |
| hold_5_lead | +0.152 / 62% | +0.106 / 60% | +0.013 / 34% | +0.034 / 42% | +0.115 / 60% | +0.028 / 40% |
| hold_6_lead | +0.153 / 63% | +0.107 / 60% | +0.009 / 34% | +0.030 / 42% | +0.116 / 60% | +0.024 / 39% |
| hold_5_stop | +0.157 / 62% | +0.105 / 58% | +0.013 / 34% | +0.033 / 41% | +0.115 / 59% | +0.027 / 39% |
| hold_6_stop | +0.157 / 64% | +0.103 / 58% | +0.009 / 34% | +0.028 / 41% | +0.114 / 59% | +0.023 / 39% |
| hold5_lead | +0.139 / 63% | +0.107 / 58% | +0.013 / 29% | +0.039 / 38% | +0.114 / 59% | +0.032 / 35% |
| hold5_lead_t1 | +0.149 / 63% | +0.106 / 60% | +0.015 / 30% | +0.043 / 42% | +0.115 / 61% | +0.035 / 38% |
| hold5_dd10 | +0.141 / 63% | +0.105 / 58% | +0.014 / 29% | +0.037 / 37% | +0.112 / 59% | +0.030 / 35% |
| hold5_dd15 | +0.141 / 63% | +0.106 / 58% | +0.014 / 29% | +0.038 / 37% | +0.113 / 59% | +0.031 / 35% |
| flow_cum | +0.141 / 64% | +0.104 / 55% | +0.013 / 28% | +0.041 / 35% | +0.111 / 57% | +0.033 / 33% |
| flow_cum_x | +0.134 / 64% | +0.099 / 56% | +0.014 / 28% | +0.037 / 36% | +0.106 / 57% | +0.030 / 34% |
| flow_2neg | +0.137 / 67% | +0.105 / 62% | +0.017 / 30% | +0.043 / 39% | +0.111 / 63% | +0.035 / 36% |
| flow_2neg_x | +0.134 / 66% | +0.098 / 61% | +0.015 / 30% | +0.038 / 39% | +0.105 / 62% | +0.031 / 36% |
| flow_floor3 | +0.139 / 64% | +0.110 / 61% | +0.015 / 30% | +0.038 / 38% | +0.115 / 61% | +0.031 / 36% |
| harvest_floor3_a50 | +0.139 / 68% | +0.102 / 63% | +0.017 / 31% | +0.040 / 40% | +0.109 / 64% | +0.033 / 38% |
| harvest_a50_hold5 | +0.145 / 65% | +0.111 / 60% | +0.015 / 30% | +0.036 / 38% | +0.118 / 61% | +0.030 / 36% |
| quick_hold5 | +0.144 / 63% | +0.103 / 63% | +0.013 / 35% | +0.030 / 44% | +0.111 / 63% | +0.025 / 41% |
| quick_hold5_dd15 | +0.148 / 65% | +0.102 / 62% | +0.014 / 35% | +0.029 / 43% | +0.111 / 63% | +0.025 / 41% |
| oracle | +0.309 / 82% | +0.289 / 83% | +0.081 / 55% | +0.197 / 72% | +0.293 / 83% | +0.163 / 67% |

Largest mean among the advice policies, trigger >= 2 SOL, size 3 SOL, position 1 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): quiet_hot: hold_8 +0.165 / 64% (n=120; +0.012 +/- 0.017 vs hold5, +0.025 +/- 0.025 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.012 over the runner-up hold10, and 20 policies are within one standard error of it (hold10, hold_10, hold_7, hold_5_stop, hold_6_stop, hold_6, hold5, hold_5...)]; active_hot: hold_7 +0.114 / 60% (n=494; +0.005 +/- 0.005 vs hold5, +0.012 +/- 0.011 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.006 over the runner-up hold_7_g, and 16 policies are within one standard error of it (hold_7_g, harvest_a50_hold5, hold_6, hold_8_g, hold_6_g, flow_floor3, hold_5_g, costfirst_a50...)]; quiet_cold: flip +0.020 / 31% (n=1142; +0.005 +/- 0.004 vs hold5, +0.004 +/- 0.001 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.002 over the runner-up costfirst_a50, and 2 policies are within one standard error of it (costfirst_a50, flow)]; active_cold: flow +0.044 / 40% (n=2794; +0.009 +/- 0.004 vs hold5, +0.004 +/- 0.002 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.003 over the runner-up flow_2neg, and 4 policies are within one standard error of it (flow_2neg, hold5_lead_t1, flip, costfirst_a50)]; all_hot: hold_7 +0.122 / 61% (n=614; +0.005 +/- 0.004 vs hold5, +0.013 +/- 0.010 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.003 over the runner-up hold_6, and 8 policies are within one standard error of it (hold_6, hold_7_g, harvest_a50_hold5, hold_8_g, hold_6_g, costfirst_a50, flow_floor3, flip)]; all_cold: flow +0.037 / 37% (n=3936; +0.007 +/- 0.003 vs hold5, +0.004 +/- 0.001 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.001 over the runner-up flip, and 3 policies are within one standard error of it (flip, costfirst_a50, flow_2neg)].

### W.1 trigger >= 3 SOL, size 1 SOL, position 1 (mean / win)

| policy | quiet_hot (n=22) | active_hot (n=189) | quiet_cold (n=325) | active_cold (n=1006) | all_hot (n=211) | all_cold (n=1331) |
|---|---|---|---|---|---|---|
| flip | +0.318 / 59% | +0.171 / 68% | +0.071 / 30% | +0.104 / 47% | +0.186 / 67% | +0.096 / 43% |
| flow | +0.329 / 59% | +0.165 / 66% | +0.064 / 29% | +0.102 / 45% | +0.182 / 65% | +0.093 / 41% |
| flowx | +0.306 / 64% | +0.165 / 69% | +0.059 / 30% | +0.097 / 47% | +0.180 / 69% | +0.088 / 43% |
| flowx_t1 | +0.326 / 59% | +0.161 / 66% | +0.070 / 31% | +0.101 / 49% | +0.178 / 65% | +0.094 / 44% |
| flowx_rel | +0.307 / 64% | +0.166 / 69% | +0.059 / 30% | +0.097 / 46% | +0.181 / 69% | +0.088 / 42% |
| ladder | +0.363 / 59% | +0.186 / 61% | +0.070 / 33% | +0.107 / 47% | +0.204 / 61% | +0.098 / 44% |
| trail | +0.384 / 59% | +0.196 / 59% | +0.063 / 34% | +0.099 / 43% | +0.215 / 59% | +0.090 / 41% |
| hold5 | +0.390 / 55% | +0.215 / 61% | +0.067 / 32% | +0.103 / 47% | +0.233 / 60% | +0.094 / 43% |
| hold10 | +0.436 / 55% | +0.197 / 60% | +0.064 / 34% | +0.109 / 45% | +0.222 / 60% | +0.098 / 42% |
| flowx_harvest_a50 | +0.310 / 64% | +0.166 / 69% | +0.063 / 30% | +0.097 / 47% | +0.181 / 69% | +0.088 / 43% |
| harvest_a50 | +0.312 / 64% | +0.164 / 72% | +0.054 / 30% | +0.089 / 50% | +0.179 / 71% | +0.081 / 45% |
| costfirst_a50 | +0.368 / 64% | +0.186 / 69% | +0.073 / 30% | +0.106 / 47% | +0.205 / 69% | +0.098 / 43% |
| hold_2 | +0.324 / 59% | +0.160 / 67% | +0.066 / 31% | +0.099 / 49% | +0.177 / 66% | +0.090 / 44% |
| hold_3 | +0.318 / 55% | +0.158 / 64% | +0.063 / 32% | +0.097 / 47% | +0.174 / 63% | +0.088 / 43% |
| hold_4 | +0.396 / 55% | +0.220 / 63% | +0.066 / 30% | +0.109 / 47% | +0.238 / 62% | +0.099 / 43% |
| hold_5 | +0.390 / 55% | +0.215 / 61% | +0.067 / 32% | +0.103 / 47% | +0.233 / 60% | +0.094 / 43% |
| hold_6 | +0.377 / 64% | +0.213 / 61% | +0.064 / 31% | +0.097 / 45% | +0.230 / 62% | +0.089 / 42% |
| hold_7 | +0.368 / 59% | +0.215 / 64% | +0.064 / 32% | +0.095 / 46% | +0.231 / 64% | +0.088 / 42% |
| hold_8 | +0.387 / 59% | +0.210 / 63% | +0.070 / 32% | +0.111 / 47% | +0.228 / 63% | +0.101 / 43% |
| hold_10 | +0.436 / 55% | +0.197 / 60% | +0.064 / 34% | +0.109 / 45% | +0.222 / 60% | +0.098 / 42% |
| hold_2_g | +0.303 / 64% | +0.165 / 68% | +0.059 / 30% | +0.095 / 47% | +0.179 / 67% | +0.086 / 43% |
| hold_3_g | +0.299 / 64% | +0.164 / 66% | +0.059 / 29% | +0.096 / 45% | +0.178 / 66% | +0.087 / 41% |
| hold_4_g | +0.342 / 64% | +0.198 / 65% | +0.060 / 28% | +0.103 / 45% | +0.212 / 65% | +0.092 / 41% |
| hold_5_g | +0.338 / 59% | +0.195 / 65% | +0.059 / 27% | +0.102 / 44% | +0.210 / 64% | +0.091 / 40% |
| hold_6_g | +0.336 / 64% | +0.193 / 63% | +0.058 / 27% | +0.100 / 44% | +0.208 / 64% | +0.090 / 40% |
| hold_7_g | +0.336 / 64% | +0.195 / 64% | +0.058 / 27% | +0.099 / 43% | +0.210 / 64% | +0.089 / 39% |
| hold_8_g | +0.335 / 64% | +0.194 / 63% | +0.061 / 27% | +0.106 / 43% | +0.209 / 64% | +0.095 / 39% |
| hold_10_g | +0.334 / 64% | +0.185 / 60% | +0.059 / 27% | +0.104 / 42% | +0.201 / 61% | +0.093 / 38% |
| hold_5_lead | +0.390 / 55% | +0.212 / 62% | +0.055 / 32% | +0.097 / 47% | +0.230 / 62% | +0.087 / 43% |
| hold_6_lead | +0.376 / 64% | +0.211 / 63% | +0.051 / 31% | +0.093 / 46% | +0.229 / 64% | +0.083 / 42% |
| hold_5_stop | +0.389 / 55% | +0.210 / 60% | +0.058 / 32% | +0.094 / 46% | +0.229 / 60% | +0.085 / 42% |
| hold_6_stop | +0.375 / 59% | +0.209 / 61% | +0.055 / 31% | +0.089 / 44% | +0.227 / 61% | +0.081 / 41% |
| hold5_lead | +0.338 / 59% | +0.192 / 65% | +0.051 / 27% | +0.097 / 44% | +0.207 / 64% | +0.086 / 40% |
| hold5_lead_t1 | +0.364 / 59% | +0.189 / 64% | +0.062 / 29% | +0.103 / 48% | +0.207 / 64% | +0.093 / 43% |
| hold5_dd10 | +0.341 / 59% | +0.188 / 64% | +0.054 / 28% | +0.095 / 44% | +0.204 / 64% | +0.085 / 40% |
| hold5_dd15 | +0.340 / 59% | +0.192 / 64% | +0.054 / 28% | +0.096 / 44% | +0.207 / 64% | +0.086 / 40% |
| flow_cum | +0.334 / 64% | +0.182 / 59% | +0.059 / 26% | +0.105 / 41% | +0.198 / 60% | +0.094 / 37% |
| flow_cum_x | +0.343 / 64% | +0.181 / 61% | +0.057 / 28% | +0.101 / 43% | +0.198 / 62% | +0.090 / 40% |
| flow_2neg | +0.300 / 64% | +0.165 / 65% | +0.064 / 28% | +0.102 / 45% | +0.179 / 64% | +0.093 / 41% |
| flow_2neg_x | +0.300 / 64% | +0.158 / 67% | +0.058 / 29% | +0.095 / 45% | +0.173 / 66% | +0.086 / 41% |
| flow_floor3 | +0.352 / 64% | +0.193 / 67% | +0.057 / 29% | +0.096 / 45% | +0.209 / 67% | +0.087 / 41% |
| harvest_floor3_a50 | +0.306 / 64% | +0.165 / 69% | +0.060 / 30% | +0.096 / 47% | +0.180 / 69% | +0.087 / 43% |
| harvest_a50_hold5 | +0.350 / 59% | +0.198 / 67% | +0.058 / 30% | +0.096 / 45% | +0.213 / 66% | +0.086 / 41% |
| quick_hold5 | +0.355 / 59% | +0.194 / 67% | +0.056 / 33% | +0.091 / 50% | +0.210 / 66% | +0.083 / 46% |
| quick_hold5_dd15 | +0.356 / 59% | +0.192 / 67% | +0.058 / 34% | +0.088 / 49% | +0.209 / 66% | +0.081 / 45% |
| oracle | +0.566 / 68% | +0.395 / 86% | +0.164 / 53% | +0.298 / 75% | +0.413 / 84% | +0.266 / 70% |

Largest mean among the advice policies, trigger >= 3 SOL, size 1 SOL, position 1 (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): quiet_hot: hold10 +0.436 / 55% (n=22 [PROVISIONAL: below 30 rows]; +0.046 +/- 0.067 vs hold5, +0.131 +/- 0.120 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.000 over the runner-up hold_10, and 18 policies are within one standard error of it (hold_10, hold_4, hold5, hold_5, hold_5_lead, hold_5_stop, hold_8, trail...)]; active_hot: hold_4 +0.220 / 63% (n=189; +0.004 +/- 0.011 vs hold5, +0.054 +/- 0.023 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.004 +/- 0.011 over the runner-up hold5, and 9 policies are within one standard error of it (hold5, hold_5, hold_7, hold_6, hold_5_lead, hold_6_lead, hold_5_stop, hold_8...)]; quiet_cold: costfirst_a50 +0.073 / 30% (n=325; +0.006 +/- 0.017 vs hold5, +0.013 +/- 0.006 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.006 over the runner-up flip, and 13 policies are within one standard error of it (flip, flowx_t1, ladder, hold_8, hold5, hold_5, hold_2, hold_4...)]; active_cold: hold_8 +0.111 / 47% (n=1006; +0.009 +/- 0.006 vs hold5, +0.014 +/- 0.010 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.004 over the runner-up hold10, and 8 policies are within one standard error of it (hold10, hold_4, hold_10, ladder, hold_8_g, costfirst_a50, flip, flow)]; all_hot: hold_4 +0.238 / 62% (n=211; +0.005 +/- 0.010 vs hold5, +0.058 +/- 0.023 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.005 +/- 0.010 over the runner-up hold5, and 10 policies are within one standard error of it (hold5, hold_5, hold_7, hold_5_lead, hold_6, hold_5_stop, hold_6_lead, hold_8...)]; all_cold: hold_8 +0.101 / 43% (n=1331; +0.007 +/- 0.005 vs hold5, +0.013 +/- 0.009 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.005 over the runner-up hold_4, and 8 policies are within one standard error of it (hold_4, hold10, hold_10, costfirst_a50, ladder, flip, flowx_t1, flow)].

Reading: 1 SOL position 1, ge2 quiet_hot (n=120): hold_8 +0.181 / 64%, +0.030 over flowx, +0.013 over hold5 [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.013 over the runner-up hold10, and 16 policies are within one standard error of it (hold10, hold_10, hold_7, hold_5_stop, hold_6_stop, hold_6, hold5, hold_5...)]; best hold-type hold_8 +0.181 vs best flow-type flow +0.164; ge2 active_hot (n=494): hold_7 +0.124 / 60%, +0.014 over flowx, +0.005 over hold5 [argmax of 45 policies, NOT a separated winner: +0.003 +/- 0.007 over the runner-up hold_7_g, and 12 policies are within one standard error of it (hold_7_g, hold_6, harvest_a50_hold5, hold_6_g, hold_8_g, costfirst_a50, hold_5_g, flow_floor3...)]; best hold-type hold_7 +0.124 vs best flow-type harvest_a50_hold5 +0.121; ge2 quiet_cold (n=1142): flip +0.023 / 31%, +0.005 over flowx, +0.005 over hold5 [argmax of 45 policies, NOT a separated winner: +0.001 +/- 0.002 over the runner-up costfirst_a50, and 2 policies are within one standard error of it (costfirst_a50, flow)]; best hold-type hold_2 +0.020 vs best flow-type flow +0.021; ge2 active_cold (n=2794): flow +0.048 / 40%, +0.005 over flowx, +0.008 over hold5 [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.002 over the runner-up flip, and 3 policies are within one standard error of it (hold5_lead_t1, flip, flow_2neg)]; best hold-type hold5_lead_t1 +0.046 vs best flow-type flow +0.048; ge3 quiet_hot (n=22 [PROVISIONAL: below 30 rows]): hold10 +0.436 / 55%, +0.131 over flowx, +0.046 over hold5 [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.000 over the runner-up hold_10, and 18 policies are within one standard error of it (hold_10, hold_4, hold5, hold_5, hold_5_lead, hold_5_stop, hold_8, trail...)]; best hold-type hold10 +0.436 vs best flow-type flow_floor3 +0.352; ge3 active_hot (n=189): hold_4 +0.220 / 63%, +0.054 over flowx, +0.005 over hold5 [argmax of 45 policies, NOT a separated winner: +0.004 +/- 0.011 over the runner-up hold5, and 9 policies are within one standard error of it (hold5, hold_5, hold_7, hold_6, hold_5_lead, hold_6_lead, hold_5_stop, hold_8...)]; best hold-type hold_4 +0.220 vs best flow-type harvest_a50_hold5 +0.198; ge3 quiet_cold (n=325): costfirst_a50 +0.073 / 30%, +0.013 over flowx, +0.006 over hold5 [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.006 over the runner-up flip, and 13 policies are within one standard error of it (flip, flowx_t1, ladder, hold_8, hold5, hold_5, hold_2, hold_4...)]; best hold-type hold_8 +0.070 vs best flow-type flowx_t1 +0.070; ge3 active_cold (n=1006): hold_8 +0.111 / 47%, +0.014 over flowx, +0.008 over hold5 [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.004 over the runner-up hold10, and 8 policies are within one standard error of it (hold10, hold_4, hold_10, ladder, hold_8_g, costfirst_a50, flip, flow)]; best hold-type hold_8 +0.111 vs best flow-type flow_cum +0.105.

## Lane W hot by G at the fill (trigger >= 2 SOL)


### W.2 hot x all, 1 SOL position 1 (mean / win)

| policy | G <0.5 (n=230) | G 0.5-1 (n=35) | G >=1 (n=349) |
|---|---|---|---|
| flip | -0.018 / 24% | +0.002 / 57% | +0.229 / 89% |
| flowx | -0.018 / 24% | -0.028 / 40% | +0.222 / 92% |
| flowx_rel | -0.019 / 24% | -0.022 / 40% | +0.222 / 92% |
| hold5 | -0.026 / 33% | -0.048 / 34% | +0.248 / 80% |
| hold10 | -0.041 / 36% | -0.057 / 26% | +0.242 / 75% |
| harvest_a50 | -0.020 / 25% | -0.011 / 46% | +0.220 / 97% |
| flowx_harvest_a50 | -0.018 / 24% | -0.011 / 49% | +0.224 / 93% |
| hold_3 | -0.031 / 31% | -0.031 / 43% | +0.205 / 81% |
| hold_5 | -0.026 / 33% | -0.048 / 34% | +0.248 / 80% |
| hold_6 | -0.028 / 31% | -0.052 / 34% | +0.253 / 82% |
| hold_3_g | -0.018 / 24% | -0.031 / 43% | +0.210 / 89% |
| hold_5_g | -0.018 / 24% | -0.048 / 34% | +0.236 / 85% |
| hold_8 | -0.038 / 35% | -0.070 / 31% | +0.256 / 80% |
| hold_8_g | -0.018 / 24% | -0.070 / 31% | +0.240 / 87% |
| hold_5_lead | -0.025 / 33% | -0.055 / 34% | +0.244 / 80% |
| hold_6_lead | -0.029 / 31% | -0.058 / 34% | +0.248 / 82% |
| hold_5_stop | -0.021 / 33% | -0.054 / 31% | +0.243 / 79% |
| hold_6_stop | -0.019 / 34% | -0.060 / 31% | +0.241 / 79% |
| hold5_lead | -0.018 / 24% | -0.055 / 34% | +0.233 / 85% |
| hold5_lead_t1 | -0.022 / 30% | -0.054 / 31% | +0.239 / 84% |
| hold5_dd10 | -0.018 / 24% | -0.052 / 31% | +0.231 / 86% |
| hold5_dd15 | -0.018 / 24% | -0.054 / 31% | +0.233 / 85% |
| flow_cum | -0.018 / 24% | -0.059 / 23% | +0.229 / 81% |
| flow_cum_x | -0.018 / 24% | -0.062 / 20% | +0.220 / 83% |
| flow_2neg | -0.018 / 24% | -0.024 / 40% | +0.225 / 90% |
| flow_2neg_x | -0.018 / 24% | -0.039 / 40% | +0.215 / 89% |
| flow_floor3 | -0.018 / 24% | -0.037 / 37% | +0.235 / 89% |
| harvest_floor3_a50 | -0.018 / 24% | -0.023 / 43% | +0.220 / 92% |
| harvest_a50_hold5 | -0.018 / 24% | -0.030 / 43% | +0.240 / 89% |
| quick_hold5 | -0.025 / 33% | -0.055 / 34% | +0.233 / 85% |
| quick_hold5_dd15 | -0.020 / 34% | -0.055 / 31% | +0.232 / 85% |
| oracle | +0.117 / 57% | +0.097 / 83% | +0.470 / 99% |

Largest mean among the advice policies, hot x all (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): G <0.5: flip -0.018 / 24% (n=230; +0.008 +/- 0.011 vs hold5, +0.000 +/- 0.000 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.000 over the runner-up flowx, and 38 policies are within one standard error of it (flowx, flowx_harvest_a50, costfirst_a50, hold_2_g, hold_3_g, hold_4_g, hold_5_g, hold_6_g...)]; G 0.5-1: flip +0.002 / 57% (n=35; +0.050 +/- 0.019 vs hold5, +0.029 +/- 0.014 vs flowx) [argmax of 45 policies; +0.013 +/- 0.007 over the runner-up harvest_a50, and no other policy is within one standard error of it]; G >=1: hold_7 +0.258 / 81% (n=349; +0.009 +/- 0.006 vs hold5, +0.036 +/- 0.016 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.002 +/- 0.009 over the runner-up hold_8, and 1 policies are within one standard error of it (hold_8)].

### W.2 hot x quiet, 1 SOL position 1 (mean / win)

| policy | G <0.5 (n=40) | G 0.5-1 (n=9) | G >=1 (n=71) |
|---|---|---|---|
| flip | +0.008 / 28% | -0.002 / 56% | +0.270 / 93% |
| flowx | +0.008 / 28% | -0.055 / 33% | +0.258 / 94% |
| flowx_rel | +0.008 / 28% | -0.047 / 33% | +0.258 / 94% |
| hold5 | +0.024 / 28% | -0.083 / 33% | +0.281 / 86% |
| hold10 | +0.056 / 35% | -0.071 / 22% | +0.279 / 83% |
| harvest_a50 | +0.012 / 28% | -0.011 / 44% | +0.243 / 97% |
| flowx_harvest_a50 | +0.008 / 28% | -0.002 / 56% | +0.258 / 94% |
| hold_3 | +0.016 / 30% | -0.045 / 44% | +0.241 / 85% |
| hold_5 | +0.024 / 28% | -0.083 / 33% | +0.281 / 86% |
| hold_6 | +0.024 / 28% | -0.072 / 33% | +0.283 / 89% |
| hold_3_g | +0.008 / 28% | -0.045 / 44% | +0.240 / 92% |
| hold_5_g | +0.008 / 28% | -0.083 / 33% | +0.264 / 89% |
| hold_8 | +0.048 / 35% | -0.118 / 22% | +0.294 / 86% |
| hold_8_g | +0.008 / 28% | -0.118 / 22% | +0.272 / 90% |
| hold_5_lead | +0.024 / 28% | -0.083 / 33% | +0.279 / 85% |
| hold_6_lead | +0.024 / 28% | -0.075 / 33% | +0.280 / 87% |
| hold_5_stop | +0.030 / 32% | -0.110 / 22% | +0.288 / 85% |
| hold_6_stop | +0.031 / 32% | -0.110 / 22% | +0.286 / 86% |
| hold5_lead | +0.008 / 28% | -0.083 / 33% | +0.263 / 89% |
| hold5_lead_t1 | +0.020 / 28% | -0.083 / 33% | +0.275 / 89% |
| hold5_dd10 | +0.008 / 28% | -0.110 / 22% | +0.270 / 90% |
| hold5_dd15 | +0.008 / 28% | -0.110 / 22% | +0.269 / 90% |
| flow_cum | +0.008 / 28% | -0.079 / 22% | +0.264 / 90% |
| flow_cum_x | +0.008 / 28% | -0.123 / 11% | +0.258 / 92% |
| flow_2neg | +0.008 / 28% | -0.009 / 44% | +0.247 / 92% |
| flow_2neg_x | +0.008 / 28% | -0.075 / 33% | +0.250 / 92% |
| flow_floor3 | +0.008 / 28% | -0.080 / 22% | +0.262 / 92% |
| harvest_floor3_a50 | +0.008 / 28% | -0.043 / 33% | +0.256 / 94% |
| harvest_a50_hold5 | +0.008 / 28% | -0.042 / 44% | +0.267 / 90% |
| quick_hold5 | +0.024 / 28% | -0.083 / 33% | +0.263 / 89% |
| quick_hold5_dd15 | +0.030 / 32% | -0.110 / 22% | +0.269 / 90% |
| oracle | +0.159 / 50% | +0.122 / 89% | +0.467 / 99% |

Largest mean among the advice policies, hot x quiet (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): G <0.5: hold10 +0.056 / 35% (n=40; +0.032 +/- 0.038 vs hold5, +0.049 +/- 0.050 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.000 over the runner-up hold_10, and 43 policies are within one standard error of it (hold_10, hold_8, hold_4, hold_6_stop, hold_5_stop, quick_hold5_dd15, hold_7, trail...)]; G 0.5-1: flip -0.002 / 56% (n=9 [PROVISIONAL: below 30 rows]; +0.082 +/- 0.050 vs hold5, +0.054 +/- 0.036 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.000 +/- 0.000 over the runner-up flowx_harvest_a50, and 5 policies are within one standard error of it (flow_2neg, harvest_a50, hold_6, hold_6_g, hold_6_lead)]; G >=1: hold_8 +0.294 / 86% (n=71; +0.013 +/- 0.030 vs hold5, +0.036 +/- 0.042 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.006 +/- 0.026 over the runner-up hold_5_stop, and 28 policies are within one standard error of it (hold_5_stop, hold_7, hold_6_stop, hold_6, hold5, hold_5, hold_6_lead, hold_5_lead...)].

### W.2 hot x active, 1 SOL position 1 (mean / win)

| policy | G <0.5 (n=190) | G 0.5-1 (n=26) | G >=1 (n=278) |
|---|---|---|---|
| flip | -0.023 / 23% | +0.003 / 58% | +0.219 / 88% |
| flowx | -0.023 / 23% | -0.018 / 42% | +0.213 / 91% |
| flowx_rel | -0.025 / 23% | -0.013 / 42% | +0.213 / 91% |
| hold5 | -0.037 / 34% | -0.036 / 35% | +0.240 / 79% |
| hold10 | -0.062 / 36% | -0.053 / 27% | +0.232 / 73% |
| harvest_a50 | -0.027 / 25% | -0.011 / 46% | +0.214 / 97% |
| flowx_harvest_a50 | -0.023 / 23% | -0.015 / 46% | +0.215 / 92% |
| hold_3 | -0.041 / 31% | -0.026 / 42% | +0.195 / 81% |
| hold_5 | -0.037 / 34% | -0.036 / 35% | +0.240 / 79% |
| hold_6 | -0.039 / 32% | -0.045 / 35% | +0.246 / 81% |
| hold_3_g | -0.023 / 23% | -0.026 / 42% | +0.202 / 88% |
| hold_5_g | -0.023 / 23% | -0.036 / 35% | +0.229 / 85% |
| hold_8 | -0.057 / 35% | -0.054 / 35% | +0.246 / 79% |
| hold_8_g | -0.023 / 23% | -0.054 / 35% | +0.232 / 86% |
| hold_5_lead | -0.036 / 35% | -0.045 / 35% | +0.235 / 79% |
| hold_6_lead | -0.040 / 32% | -0.052 / 35% | +0.239 / 81% |
| hold_5_stop | -0.032 / 34% | -0.034 / 35% | +0.231 / 78% |
| hold_6_stop | -0.030 / 34% | -0.043 / 35% | +0.230 / 77% |
| hold5_lead | -0.023 / 23% | -0.045 / 35% | +0.226 / 84% |
| hold5_lead_t1 | -0.031 / 31% | -0.043 / 31% | +0.230 / 83% |
| hold5_dd10 | -0.023 / 23% | -0.033 / 35% | +0.221 / 85% |
| hold5_dd15 | -0.023 / 23% | -0.034 / 35% | +0.224 / 83% |
| flow_cum | -0.023 / 23% | -0.052 / 23% | +0.220 / 79% |
| flow_cum_x | -0.023 / 23% | -0.040 / 23% | +0.210 / 81% |
| flow_2neg | -0.023 / 23% | -0.029 / 38% | +0.219 / 90% |
| flow_2neg_x | -0.023 / 23% | -0.026 / 42% | +0.206 / 89% |
| flow_floor3 | -0.023 / 23% | -0.023 / 42% | +0.228 / 88% |
| harvest_floor3_a50 | -0.023 / 23% | -0.016 / 46% | +0.211 / 91% |
| harvest_a50_hold5 | -0.023 / 23% | -0.026 / 42% | +0.233 / 89% |
| quick_hold5 | -0.036 / 35% | -0.045 / 35% | +0.226 / 84% |
| quick_hold5_dd15 | -0.031 / 34% | -0.036 / 35% | +0.222 / 84% |
| oracle | +0.107 / 58% | +0.088 / 81% | +0.471 / 100% |

Largest mean among the advice policies, hot x active (paired difference +/- its standard error; the bracket is the multiplicity guard - it is a ranking, not a recommendation, unless the winner is separated from the field): G <0.5: flip -0.023 / 23% (n=190; +0.013 +/- 0.011 vs hold5, +0.000 +/- 0.000 vs flowx) [argmax of 45 policies, NOT a separated winner: -0.000 +/- 0.000 over the runner-up flowx, and 27 policies are within one standard error of it (flowx, flowx_harvest_a50, costfirst_a50, hold_2_g, hold_3_g, hold_4_g, hold_5_g, hold_6_g...)]; G 0.5-1: flip +0.003 / 58% (n=26 [PROVISIONAL: below 30 rows]; +0.039 +/- 0.019 vs hold5, +0.021 +/- 0.014 vs flowx) [argmax of 45 policies; +0.014 +/- 0.008 over the runner-up harvest_a50, and no other policy is within one standard error of it]; G >=1: hold_7 +0.251 / 80% (n=278; +0.011 +/- 0.007 vs hold5, +0.038 +/- 0.019 vs flowx) [argmax of 45 policies, NOT a separated winner: +0.005 +/- 0.005 over the runner-up hold_6, and 2 policies are within one standard error of it (hold_6, hold_8)].

Reading: hot x all, G <0.5 (n=230): flip -0.018 / 24% (flowx -0.018, hold5 -0.026); hot x all, G 0.5-1 (n=35): flip +0.002 / 57% (flowx -0.028, hold5 -0.048); hot x all, G >=1 (n=349): hold_7 +0.258 / 81% (flowx +0.222, hold5 +0.248); hot x active, G <0.5 (n=190): flip -0.023 / 23% (flowx -0.023, hold5 -0.037); hot x active, G 0.5-1 (n=26): flip +0.003 / 58% (flowx -0.018, hold5 -0.036); hot x active, G >=1 (n=278): hold_7 +0.251 / 80% (flowx +0.213, hold5 +0.240); hot x quiet, G <0.5 (n=40): hold10 +0.056 / 35% (flowx +0.008, hold5 +0.024); hot x quiet, G 0.5-1 (n=9): flip -0.002 / 56% (flowx -0.055, hold5 -0.083); hot x quiet, G >=1 (n=71): hold_8 +0.294 / 86% (flowx +0.258, hold5 +0.281).

## Per creator (lane C, >= 5 launches, 1 SOL position 1)

| creator | n | classes | best | best mean / win | hold_3 | hold_5 | hold_8 | quick_hold5 | flow_cum | oracle | rug_slot p50 | rug rate | dev buy p50 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| bwamJzzt | 94 | bad:91,mid:2,unknown:1 | hold_3 | +0.027 / 27% | +0.027 | +0.010 | -0.047 | +0.005 | +0.005 | +0.213 | 7 | 97% | 5.926 |
| 512uQVCi | 89 | bad:86,unknown:3 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| 6FC9XFBy | 54 | bad:53,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.026 | - | 0% | 0.001 |
| 6ePbEvTD | 42 | bad:18,mid:23,unknown:1 | tie | +0.050 / 33% | +0.041 | +0.011 | +0.050 | +0.026 | +0.050 | +0.288 | 6.0 | 100% | 4.938 |
| cdiiEfpQ | 41 | bad:38,unknown:3 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| 6FGsiDL3 | 33 | bad:32,unknown:1 | tie | -0.011 / 15% | -0.011 | -0.012 | -0.016 | -0.012 | -0.016 | -0.006 | - | 0% | 0.99 |
| 4jVgUHRf | 32 | bad:28,unknown:4 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| iaQFHPUk | 32 | bad:14,good:14,mid:3,unknown:1 | hold_5 | +0.018 / 53% | +0.009 | +0.018 | -0.018 | +0.016 | -0.015 | +0.128 | 10 | 97% | 2.963 |
| 4dZsiYTc | 28 | bad:13,good:8,mid:6,unknown:1 | hold_5 | +0.035 / 43% | +0.033 | +0.035 | +0.028 | +0.013 | -0.020 | +0.307 | 5 | 89% | 6.0 |
| 29yFzeBZ | 27 | good:3,mid:23,unknown:1 | quick_hold5 | +0.071 / 63% | +0.052 | +0.030 | +0.000 | +0.071 | +0.044 | +0.325 | 6 | 100% | 3.0 |
| FUYd4iTv | 25 | bad:8,good:8,mid:8,unknown:1 | hold_3 | +0.008 / 48% | +0.008 | +0.006 | +0.002 | +0.005 | +0.002 | +0.013 | - | 0% | 0.0 |
| 6yUEc3nZ | 23 | bad:22,unknown:1 | tie | +0.022 / 9% | -0.019 | +0.022 | -0.018 | +0.022 | -0.027 | +0.121 | 8.5 | 26% | 1.975 |
| GeUnv1jm | 22 | good:19,mid:3 | flow_cum | -0.009 / 18% | -0.075 | -0.045 | -0.016 | -0.064 | -0.009 | +0.166 | 3.0 | 100% | 4.0 |
| GsvECPMf | 22 | bad:12,unknown:10 | tie | -0.019 / 9% | -0.019 | -0.020 | -0.021 | -0.020 | -0.020 | +0.013 | - | 0% | 0.0 |
| 3TncWoDx | 21 | bad:18,unknown:3 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.0 |
| 7q2TVV2h | 21 | bad:18,unknown:3 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.0 |
| 2bRoascf | 18 | bad:17,unknown:1 | hold_8 | -0.010 / 17% | -0.020 | -0.021 | -0.010 | -0.021 | -0.022 | +0.074 | 11.0 | 100% | 0.5 |
| AVA1cYQc | 18 | bad:15,unknown:3 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 4 | 94% | 0.0 |
| DbG7RyLF | 18 | bad:17,unknown:1 | tie | -0.019 / 6% | -0.019 | -0.021 | -0.029 | -0.020 | -0.020 | +0.050 | 8.0 | 100% | 1.8 |
| chudc2Gn | 18 | bad:17,unknown:1 | flow_cum | -0.011 / 6% | -0.065 | -0.097 | -0.150 | -0.087 | -0.011 | +0.024 | 4.0 | 100% | 2.568 |
| AffVzwKH | 17 | bad:15,unknown:2 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 2.0 | 94% | 0.01 |
| rektLpiv | 17 | bad:16,unknown:1 | tie | -0.012 / 6% | -0.019 | -0.012 | -0.013 | -0.012 | -0.022 | -0.007 | 10 | 6% | 4.938 |
| 6fJpxYXp | 16 | bad:15,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| BT9PhhxA | 16 | bad:6,unknown:10 | tie | -0.017 / 0% | -0.017 | -0.025 | -0.048 | -0.025 | -0.017 | -0.016 | 11 | 31% | 5.0 |
| SnA2GNnk | 16 | good:15,unknown:1 | hold_5 | +0.262 / 81% | +0.233 | +0.262 | +0.145 | +0.243 | +0.209 | +0.401 | 7.0 | 88% | 4.938 |
| 6gAgy3F1 | 15 | good:14,unknown:1 | hold_3 | +0.093 / 93% | +0.093 | +0.047 | +0.038 | +0.086 | +0.064 | +0.220 | 6.0 | 93% | 2.963 |
| 7GhWwhaM | 15 | bad:14,unknown:1 | hold_3 | -0.010 / 13% | -0.010 | -0.017 | -0.122 | -0.017 | -0.024 | +0.014 | 7.5 | 80% | 3.951 |
| 7kGAXsa7 | 15 | bad:13,good:2 | hold_8 | +0.041 / 7% | -0.035 | -0.035 | +0.041 | -0.058 | -0.041 | +0.204 | 13.0 | 80% | 3.0 |
| B6GuMDNa | 15 | bad:13,unknown:2 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.0 |
| DwksECfN | 15 | bad:2,mid:12,unknown:1 | quick_hold5 | +0.105 / 47% | +0.083 | +0.091 | +0.090 | +0.105 | +0.029 | +0.336 | 5 | 73% | 3.0 |
| whamNNP9 | 15 | bad:12,good:2,unknown:1 | hold_3 | +0.013 / 13% | +0.013 | -0.041 | -0.136 | -0.033 | -0.025 | +0.169 | 8 | 100% | 5.0 |
| 3uZ9Pcid | 14 | bad:13,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 1.5 | 86% | 0.001 |
| 3z4vj1nA | 14 | good:13,unknown:1 | hold_5 | +0.225 / 57% | +0.156 | +0.225 | +0.223 | +0.219 | +0.080 | +0.376 | 4.5 | 100% | 3.0 |
| 5FqUo9aB | 14 | bad:11,good:1,mid:1,unknown:1 | flow_cum | +0.011 / 21% | +0.007 | -0.066 | -0.067 | -0.065 | +0.011 | +0.118 | 14 | 93% | 6.0 |
| Aqje5DsN | 14 | good:13,unknown:1 | quick_hold5 | +0.215 / 93% | +0.213 | +0.198 | +0.143 | +0.215 | +0.116 | +0.454 | 10.0 | 100% | 2.75 |
| DpkDcjHj | 14 | bad:5,good:1,mid:7,unknown:1 | tie | +0.059 / 64% | +0.056 | +0.059 | +0.047 | +0.059 | +0.032 | +0.065 | - | 0% | 0.0 |
| H2KbeD7H | 14 | bad:13,unknown:1 | tie | -0.023 / 0% | -0.023 | -0.026 | -0.026 | -0.026 | -0.023 | -0.008 | 11.0 | 100% | 4.0 |
| HAHAFzhW | 14 | bad:13,unknown:1 | tie | +0.040 / 14% | -0.022 | +0.040 | +0.034 | +0.040 | -0.022 | +0.091 | 11.5 | 71% | 3.5 |
| CZ1arE9s | 13 | bad:12,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.024 | - | 0% | 0.002 |
| ENskGQev | 13 | good:11,mid:1,unknown:1 | quick_hold5 | +0.050 / 69% | +0.032 | +0.044 | -0.015 | +0.050 | +0.012 | +0.171 | 7 | 100% | 3.2 |
| FCz1ApQY | 13 | bad:8,unknown:5 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 2 | 100% | 0.001 |
| FwCkCP7j | 13 | bad:9,unknown:4 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.0 |
| 6L3kw3W9 | 12 | bad:11,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| AMV5pooj | 12 | bad:11,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| DqeVuNmy | 12 | good:12 | hold_8 | +0.139 / 75% | +0.044 | +0.108 | +0.139 | +0.086 | +0.097 | +0.302 | 16.0 | 83% | 3.5 |
| EBx24uAP | 12 | bad:10,mid:1,unknown:1 | tie | -0.024 / 0% | -0.024 | -0.071 | -0.104 | -0.071 | -0.024 | -0.010 | 10.5 | 100% | 4.938 |
| FFdBLYqL | 12 | bad:9,mid:2,unknown:1 | flow_cum | -0.035 / 8% | -0.080 | -0.127 | -0.132 | -0.100 | -0.035 | +0.066 | 4.0 | 100% | 7.0 |
| HCfSSxk3 | 12 | good:11,unknown:1 | hold_5 | +0.067 / 50% | +0.021 | +0.067 | -0.002 | +0.061 | -0.006 | +0.205 | 4.0 | 100% | 2.0 |
| HuJznas7 | 12 | bad:8,unknown:4 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 4.0 | 100% | 0.0 |
| KXb1vBWi | 12 | bad:11,unknown:1 | hold_8 | +0.897 / 25% | +0.242 | +0.329 | +0.897 | +0.329 | -0.007 | +1.293 | 8.0 | 67% | 3.0 |
| dtrzJPj7 | 12 | good:8,mid:3,unknown:1 | flow_cum | +0.281 / 75% | +0.026 | +0.160 | +0.210 | +0.166 | +0.281 | +0.561 | 10 | 92% | 9.906 |
| 7naFFwuE | 11 | bad:9,good:1,unknown:1 | tie | +0.160 / 27% | +0.132 | +0.160 | -0.019 | +0.160 | +0.020 | +0.219 | 9 | 82% | 4.0 |
| 8NJ7Ujpj | 11 | good:10,unknown:1 | hold_5 | +0.236 / 82% | +0.182 | +0.236 | +0.165 | +0.190 | +0.122 | +0.510 | 13 | 100% | 3.0 |
| 9H9HbzNN | 11 | bad:10,unknown:1 | tie | -0.011 / 27% | -0.011 | -0.012 | -0.012 | -0.012 | -0.012 | -0.009 | - | 0% | 14.778 |
| AiW4LRjj | 11 | bad:10,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.05 |
| BzwgbMKt | 11 | good:10,unknown:1 | hold_8 | +0.134 / 82% | +0.050 | +0.112 | +0.134 | +0.112 | +0.039 | +0.201 | 9.0 | 36% | 0.988 |
| D9gQ6RhK | 11 | good:10,unknown:1 | hold_5 | +0.184 / 73% | +0.175 | +0.184 | +0.133 | +0.158 | +0.096 | +0.528 | 10.0 | 91% | 2.963 |
| DC99qH3j | 11 | bad:10,unknown:1 | hold_5 | +0.174 / 27% | +0.116 | +0.174 | +0.122 | +0.103 | +0.070 | +0.283 | 9 | 100% | 4.0 |
| F5XvCe42 | 11 | good:10,unknown:1 | hold_5 | +0.233 / 73% | +0.165 | +0.233 | +0.196 | +0.179 | +0.198 | +0.504 | 2 | 100% | 3.0 |
| G7NvZKjo | 11 | bad:5,good:2,mid:3,unknown:1 | tie | +0.011 / 36% | +0.010 | +0.011 | -0.088 | +0.011 | -0.051 | +0.025 | 10 | 64% | 5.0 |
| HmX8ttxG | 11 | bad:10,unknown:1 | hold_3 | +0.014 / 27% | +0.014 | -0.011 | -0.013 | -0.011 | -0.021 | +0.065 | 16 | 27% | 1.5 |
| 8ZN71XTd | 10 | good:7,mid:2,unknown:1 | hold_3 | +0.128 / 90% | +0.128 | +0.122 | +0.096 | +0.100 | +0.069 | +0.456 | 8 | 90% | 4.0 |
| B4tWmhfC | 10 | bad:9,unknown:1 | tie | -0.008 / 30% | -0.009 | -0.009 | -0.016 | -0.008 | -0.013 | -0.007 | 14.0 | 20% | 1.5 |
| BJcMfK5q | 10 | bad:7,mid:2,unknown:1 | tie | +0.001 / 50% | +0.000 | +0.001 | +0.001 | +0.001 | -0.004 | +0.001 | - | 0% | 0.99 |
| DRY2uEb6 | 10 | bad:6,good:2,mid:1,unknown:1 | hold_8 | +0.104 / 40% | +0.068 | +0.091 | +0.104 | +0.072 | +0.032 | +0.425 | 7.0 | 100% | 2.963 |
| HBYzRFKR | 10 | bad:7,good:2,unknown:1 | tie | +0.106 / 20% | +0.013 | +0.106 | +0.054 | +0.106 | -0.021 | +0.127 | 15.5 | 100% | 3.0 |
| 3S7B49r7 | 9 | bad:6,unknown:3 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| 3ZLUvk2k | 9 | bad:8,unknown:1 | tie | -0.023 / 0% | -0.024 | -0.024 | -0.023 | -0.024 | -0.025 | -0.023 | - | 0% | 0.198 |
| 9rDMVCH7 | 9 | good:2,mid:6,unknown:1 | hold_3 | +0.031 / 67% | +0.031 | +0.028 | +0.002 | +0.023 | -0.049 | +0.161 | 7 | 100% | 4.0 |
| AufH68UF | 9 | bad:6,good:2,unknown:1 | hold_3 | +0.150 / 78% | +0.150 | +0.046 | -0.005 | +0.069 | -0.038 | +0.224 | 6 | 100% | 5.0 |
| CzbN6T1g | 9 | good:8,unknown:1 | quick_hold5 | +0.139 / 100% | +0.134 | +0.104 | +0.054 | +0.139 | +0.060 | +0.493 | 4 | 100% | 3.0 |
| D5shRqVi | 9 | bad:8,unknown:1 | hold_3 | -0.008 / 22% | -0.008 | -0.020 | -0.036 | -0.016 | -0.027 | +0.009 | 15.0 | 89% | 4.0 |
| D6bTtoSg | 9 | bad:3,good:3,mid:2,unknown:1 | tie | +0.116 / 33% | +0.110 | +0.116 | -0.091 | +0.116 | -0.025 | +0.224 | 6.0 | 89% | 5.0 |
| EbAaL5z8 | 9 | bad:8,unknown:1 | tie | +0.003 / 44% | +0.002 | +0.003 | -0.009 | +0.003 | +0.001 | +0.003 | 16.0 | 44% | 2.0 |
| FTuqW6J1 | 9 | bad:6,good:2,unknown:1 | flow_cum | +0.245 / 33% | -0.005 | +0.068 | +0.079 | +0.048 | +0.245 | +0.433 | 8.5 | 89% | 7.0 |
| GFA2t9fZ | 9 | bad:3,good:3,mid:2,unknown:1 | hold_3 | -0.002 / 33% | -0.002 | -0.021 | -0.033 | -0.014 | -0.019 | +0.024 | 20.5 | 89% | 2.5 |
| GcjoYTDw | 9 | mid:8,unknown:1 | hold_3 | +0.010 / 67% | +0.010 | -0.002 | -0.003 | -0.002 | -0.006 | +0.014 | 13.0 | 44% | 0.494 |
| GdRSPexh | 9 | bad:4,good:4,unknown:1 | flow_cum | -0.007 / 11% | -0.041 | -0.044 | -0.035 | -0.026 | -0.007 | +0.147 | 3.5 | 89% | 5.0 |
| HZYSfq2C | 9 | bad:8,unknown:1 | tie | -0.024 / 0% | -0.024 | -0.024 | -0.024 | -0.024 | -0.024 | +0.014 | 17 | 33% | 0.494 |
| 24tAAHWN | 8 | bad:5,mid:2,unknown:1 | tie | -0.013 / 25% | -0.013 | -0.013 | -0.013 | -0.013 | -0.013 | -0.013 | - | 0% | 0.02 |
| 2CFywHXD | 8 | bad:7,unknown:1 | flow_cum | -0.022 / 0% | -0.040 | -0.028 | -0.032 | -0.028 | -0.022 | +0.082 | 8.0 | 100% | 3.0 |
| 2FWMpthy | 8 | good:7,unknown:1 | hold_8 | +1.019 / 88% | +0.631 | +0.716 | +1.019 | +0.511 | +0.682 | +1.582 | 1.5 | 25% | 0.0 |
| 2e1YK9TR | 8 | bad:7,unknown:1 | hold_8 | +0.070 / 75% | +0.001 | +0.001 | +0.070 | +0.001 | +0.001 | +0.070 | - | 0% | 0.01 |
| 2puxYmVB | 8 | good:7,unknown:1 | quick_hold5 | +0.103 / 62% | +0.034 | +0.099 | -0.098 | +0.103 | +0.017 | +0.235 | 8.5 | 100% | 4.0 |
| 2rw3Xyzy | 8 | bad:7,unknown:1 | tie | -0.019 / 0% | -0.022 | -0.020 | -0.019 | -0.020 | -0.027 | -0.018 | - | 0% | 0.064 |
| 39HhGp11 | 8 | bad:1,good:6,unknown:1 | hold_3 | +0.059 / 50% | +0.059 | +0.003 | -0.059 | +0.003 | -0.009 | +0.080 | 6.0 | 100% | 1.975 |
| 3DAw2w8K | 8 | bad:7,unknown:1 | tie | -0.025 / 0% | -0.025 | -0.025 | -0.025 | -0.025 | -0.025 | -0.021 | 23 | 88% | 2.65 |
| 4HXb7ivg | 8 | good:7,unknown:1 | hold_5 | +0.176 / 62% | +0.120 | +0.176 | +0.130 | +0.159 | +0.099 | +0.342 | 8.5 | 100% | 4.25 |
| 6ujZxnph | 8 | good:7,unknown:1 | hold_3 | +0.376 / 100% | +0.376 | +0.303 | +0.252 | +0.318 | +0.299 | +0.624 | 6.0 | 100% | 5.0 |
| 7VwYwR92 | 8 | bad:8 | hold_8 | -0.012 / 12% | -0.027 | -0.020 | -0.012 | -0.020 | -0.027 | -0.012 | 7 | 12% | 2.469 |
| 7moqFjvm | 8 | good:7,unknown:1 | flow_cum | +0.328 / 100% | +0.305 | +0.268 | +0.284 | +0.310 | +0.328 | +0.463 | 6.0 | 100% | 3.0 |
| B84q19rL | 8 | bad:1,good:1,mid:5,unknown:1 | hold_8 | +0.072 / 88% | +0.014 | +0.023 | +0.072 | +0.024 | +0.035 | +0.203 | 13.0 | 100% | 0.988 |
| BBhFEWSC | 8 | good:7,unknown:1 | hold_3 | +0.108 / 88% | +0.108 | +0.022 | +0.006 | +0.016 | +0.046 | +0.232 | 10.5 | 100% | 2.963 |
| CJYNMqDZ | 8 | bad:7,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | +0.009 | 24 | 38% | 3.457 |
| CxxcsDAo | 8 | bad:7,unknown:1 | hold_3 | -0.000 / 25% | -0.000 | -0.006 | -0.009 | -0.009 | -0.003 | +0.013 | 24.0 | 50% | 2.5 |
| D6rjoJSb | 8 | good:2,mid:5,unknown:1 | tie | +0.036 / 100% | +0.036 | +0.036 | +0.034 | +0.036 | +0.035 | +0.037 | - | 0% | 1.481 |
| ENxWSvcT | 8 | bad:6,unknown:2 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 20.5 | 50% | 2.0 |
| EQLEvH51 | 8 | bad:6,mid:1,unknown:1 | hold_8 | +0.022 / 38% | -0.016 | -0.016 | +0.022 | -0.016 | -0.023 | +0.148 | 24 | 38% | 1.0 |
| HhC5HDu5 | 8 | good:7,unknown:1 | hold_8 | +0.095 / 75% | +0.068 | +0.092 | +0.095 | +0.094 | +0.092 | +0.346 | 7.5 | 100% | 2.0 |
| 3E4WEFqq | 7 | bad:6,unknown:1 | tie | -0.026 / 0% | -0.027 | -0.027 | -0.026 | -0.027 | -0.027 | -0.026 | - | 0% | 0.7 |
| 3GQAxh9s | 7 | bad:4,good:2,unknown:1 | flow_cum | +0.008 / 29% | -0.020 | -0.054 | -0.133 | -0.060 | +0.008 | +0.065 | 8 | 100% | 4.5 |
| 4TXwHCGu | 7 | good:6,unknown:1 | hold_8 | +0.999 / 100% | +0.301 | +0.653 | +0.999 | +0.572 | +0.415 | +1.392 | - | 0% | 0.0 |
| 4ZT61BB4 | 7 | bad:5,unknown:2 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 26 | 14% | 0.0 |
| 6vj4mbsE | 7 | bad:5,mid:1,unknown:1 | flow_cum | -0.026 / 0% | -0.134 | -0.158 | -0.174 | -0.158 | -0.026 | -0.026 | 4 | 100% | 3.0 |
| 7gVSNfTR | 7 | bad:6,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| 9Gg6Mf8t | 7 | bad:6,unknown:1 | tie | -0.014 / 0% | -0.014 | -0.020 | -0.022 | -0.020 | -0.014 | -0.014 | - | 0% | 3.0 |
| 9L6rT9Mb | 7 | bad:6,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.01 |
| 9MUr8C4k | 7 | bad:6,unknown:1 | tie | -0.021 / 0% | -0.021 | -0.021 | -0.022 | -0.021 | -0.022 | -0.021 | - | 0% | 0.03 |
| 9aztChMY | 7 | bad:1,good:4,mid:1,unknown:1 | hold_5 | +0.482 / 43% | +0.180 | +0.482 | +0.434 | +0.432 | +0.155 | +1.107 | 8 | 100% | 5.0 |
| AHWEB1p1 | 7 | bad:6,unknown:1 | hold_3 | +0.001 / 14% | +0.001 | -0.019 | -0.065 | -0.019 | -0.026 | +0.001 | 12 | 100% | 2.5 |
| AcU7BK4E | 7 | good:6,unknown:1 | hold_8 | +0.516 / 86% | +0.492 | +0.399 | +0.516 | +0.288 | +0.379 | +0.775 | 7 | 71% | 1.75 |
| BRA1Nu2z | 7 | bad:5,unknown:2 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.0 |
| CHBazXUV | 7 | bad:6,unknown:1 | tie | -0.026 / 0% | -0.026 | -0.026 | -0.026 | -0.026 | -0.026 | -0.025 | - | 0% | 3.955 |
| Dqv8whmA | 7 | good:3,mid:3,unknown:1 | flow_cum | +0.007 / 71% | -0.074 | -0.086 | -0.058 | -0.014 | +0.007 | +0.121 | 14 | 71% | 4.0 |
| EAUzkDiV | 7 | bad:6,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| Edxbs9jY | 7 | bad:6,unknown:1 | hold_3 | +0.045 / 29% | +0.045 | +0.041 | -0.019 | +0.041 | -0.020 | +0.045 | - | 0% | 0.2 |
| EnrMT1Jy | 7 | bad:6,unknown:1 | tie | -0.026 / 0% | -0.027 | -0.026 | -0.026 | -0.026 | -0.027 | -0.026 | - | 0% | 0.296 |
| Ex4t6m3M | 7 | good:3,mid:3,unknown:1 | hold_5 | -0.038 / 29% | -0.068 | -0.038 | -0.053 | -0.070 | -0.048 | +0.074 | 2 | 100% | 4.0 |
| FiwwHe2o | 7 | good:6,unknown:1 | hold_8 | +0.697 / 100% | +0.495 | +0.570 | +0.697 | +0.592 | +0.587 | +1.083 | 2 | 100% | 8.0 |
| FvmZuW7p | 7 | good:6,unknown:1 | hold_3 | +0.400 / 86% | +0.400 | +0.276 | +0.304 | +0.257 | +0.230 | +0.555 | 4.0 | 57% | 3.0 |
| N9SyhAXD | 7 | bad:6,unknown:1 | tie | -0.021 / 0% | -0.021 | -0.024 | -0.026 | -0.024 | -0.022 | -0.021 | 14 | 100% | 4.889 |
| RDgUAFoC | 7 | good:5,mid:1,unknown:1 | hold_8 | +0.325 / 100% | +0.175 | +0.184 | +0.325 | +0.162 | +0.161 | +0.361 | - | 0% | 0.0 |
| 2dE3XMa3 | 6 | bad:5,unknown:1 | quick_hold5 | +0.120 / 17% | -0.060 | +0.103 | +0.111 | +0.120 | -0.027 | +0.267 | 2.5 | 67% | 3.0 |
| 3hWXW8BJ | 6 | bad:4,mid:1,unknown:1 | tie | -0.025 / 17% | -0.025 | -0.049 | -0.058 | -0.049 | -0.025 | -0.002 | 4 | 83% | 3.0 |
| 46qTwecW | 6 | good:5,unknown:1 | hold_3 | +0.087 / 100% | +0.087 | +0.065 | +0.017 | +0.052 | +0.037 | +0.198 | 6.0 | 100% | 1.0 |
| 5KpwG4vS | 6 | bad:5,unknown:1 | tie | +0.036 / 17% | +0.036 | +0.036 | -0.031 | +0.036 | -0.024 | +0.037 | - | 0% | 0.0 |
| 5MTjkAZM | 6 | bad:5,unknown:1 | tie | +0.016 / 17% | -0.026 | +0.016 | +0.006 | +0.016 | +0.011 | +0.037 | 25 | 50% | 3.0 |
| 5T6R6mFv | 6 | bad:1,good:4,unknown:1 | tie | +0.075 / 33% | +0.075 | +0.075 | +0.075 | +0.075 | +0.075 | +0.075 | - | 0% | 0.059 |
| 6EaXeYSg | 6 | mid:5,unknown:1 | hold_3 | +0.004 / 50% | +0.004 | -0.032 | -0.023 | -0.032 | -0.037 | +0.081 | 15.5 | 100% | 2.25 |
| 6G5Ksz9Q | 6 | bad:4,unknown:2 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 15.5 | 67% | 2.0 |
| 6GyNVzC8 | 6 | bad:5,unknown:1 | flow_cum | -0.066 / 0% | -0.086 | -0.086 | -0.086 | -0.086 | -0.066 | -0.027 | 1.0 | 100% | 1.0 |
| 6NjB5L7k | 6 | bad:5,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.017 | - | 0% | 0.009 |
| 6Xi3uUvw | 6 | bad:5,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.99 |
| 7fp1SGq7 | 6 | bad:5,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 3.0 |
| 7nXCTkAM | 6 | bad:5,unknown:1 | hold_8 | -0.025 / 0% | -0.026 | -0.026 | -0.025 | -0.026 | -0.026 | -0.025 | - | 0% | 0.001 |
| 7tbx3T6F | 6 | bad:4,mid:1,unknown:1 | tie | -0.022 / 0% | -0.022 | -0.022 | -0.024 | -0.022 | -0.023 | +0.074 | 9.5 | 100% | 4.0 |
| 87uvpeSv | 6 | bad:5,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 2 | 50% | 0.001 |
| 8i5U2uNB | 6 | good:5,unknown:1 | hold_3 | +0.147 / 83% | +0.147 | +0.117 | +0.128 | +0.141 | +0.048 | +0.238 | 9.5 | 100% | 2.963 |
| AGJ5MVS5 | 6 | bad:3,unknown:3 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | 24 | 17% | 0.0 |
| AxqXBbPa | 6 | bad:5,unknown:1 | tie | -0.021 / 0% | -0.021 | -0.021 | -0.025 | -0.021 | -0.023 | -0.015 | 11.5 | 100% | 2.963 |
| Bj93Zw8L | 6 | bad:5,unknown:1 | tie | +0.104 / 33% | +0.017 | +0.104 | +0.097 | +0.104 | -0.010 | +0.180 | 13 | 50% | 2.469 |
| BvmN6CX5 | 6 | bad:4,unknown:2 | tie | -0.021 / 0% | -0.021 | -0.021 | -0.021 | -0.021 | -0.021 | -0.021 | 16.5 | 33% | 1.5 |
| C5RGwtWN | 6 | bad:5,unknown:1 | tie | -0.024 / 0% | -0.024 | -0.024 | -0.024 | -0.024 | -0.024 | +0.009 | - | 0% | 0.025 |
| DwVjLtes | 6 | good:5,unknown:1 | hold_5 | +0.532 / 100% | +0.435 | +0.532 | +0.477 | +0.454 | +0.158 | +0.791 | - | 0% | 0.0 |
| FFPmqVLM | 6 | bad:1,good:1,mid:3,unknown:1 | tie | -0.018 / 17% | -0.019 | -0.082 | -0.117 | -0.065 | -0.018 | +0.078 | 4.0 | 100% | 3.0 |
| FtxGuHg1 | 6 | bad:4,mid:1,unknown:1 | flow_cum | -0.058 / 0% | -0.193 | -0.193 | -0.229 | -0.193 | -0.058 | -0.022 | 2.0 | 100% | 3.951 |
| GLgZJ4dh | 6 | bad:5,unknown:1 | hold_3 | +0.060 / 50% | +0.060 | +0.013 | -0.172 | +0.008 | -0.027 | +0.060 | 7.0 | 100% | 7.0 |
| HxwBjg1h | 6 | bad:5,unknown:1 | tie | -0.024 / 0% | -0.024 | -0.025 | -0.025 | -0.025 | -0.024 | -0.024 | - | 0% | 0.05 |
| NtPCd3x1 | 6 | good:5,unknown:1 | hold_5 | +0.089 / 67% | +0.006 | +0.089 | +0.081 | +0.067 | -0.026 | +0.394 | 4.5 | 100% | 5.0 |
| 295oqa9o | 5 | bad:4,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.024 | - | 0% | 0.0 |
| 2c7pVp3S | 5 | bad:4,unknown:1 | hold_8 | +0.177 / 20% | +0.035 | +0.035 | +0.177 | +0.027 | +0.111 | +0.183 | 19.0 | 40% | 1.975 |
| 3yXpsF7C | 5 | unknown:5 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.001 |
| 424dpHGa | 5 | good:4,unknown:1 | hold_8 | -0.015 / 80% | -0.084 | -0.062 | -0.015 | -0.081 | -0.019 | +0.287 | 3 | 100% | 4.0 |
| 4LBEBNef | 5 | bad:3,good:1,unknown:1 | tie | +0.050 / 20% | -0.026 | +0.050 | -0.055 | +0.050 | -0.026 | +0.102 | 7.0 | 80% | 3.0 |
| 53t5JDK8 | 5 | bad:4,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.988 |
| 6mf9yr6E | 5 | bad:4,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.03 |
| 6r89nTGj | 5 | bad:4,unknown:1 | tie | -0.026 / 0% | -0.026 | -0.026 | -0.026 | -0.026 | -0.027 | -0.024 | - | 0% | 0.0 |
| 6uibcxng | 5 | bad:4,unknown:1 | hold_8 | +0.169 / 40% | -0.015 | +0.153 | +0.169 | +0.153 | -0.019 | +0.176 | 11.5 | 80% | 1.0 |
| 6vXpuTHo | 5 | bad:4,unknown:1 | tie | -0.026 / 0% | -0.026 | -0.026 | -0.026 | -0.026 | -0.027 | -0.026 | 19 | 60% | 2.0 |
| 7BRC4QQ7 | 5 | bad:2,good:2,unknown:1 | tie | +0.071 / 40% | -0.003 | +0.071 | +0.058 | +0.071 | -0.027 | +0.097 | - | 0% | 0.02 |
| 866SrsMf | 5 | good:4,unknown:1 | flow_cum | -0.011 / 40% | -0.175 | -0.126 | -0.190 | -0.100 | -0.011 | +0.051 | 2 | 100% | 2.0 |
| 8BV7t6ET | 5 | good:3,mid:1,unknown:1 | hold_8 | +0.081 / 80% | +0.007 | +0.065 | +0.081 | +0.065 | -0.011 | +0.299 | 9 | 100% | 3.0 |
| 8SQ94NXa | 5 | bad:1,good:3,unknown:1 | hold_3 | +0.127 / 60% | +0.127 | +0.056 | +0.005 | +0.073 | +0.050 | +0.214 | 3 | 100% | 3.0 |
| 8nM4ijq5 | 5 | bad:3,mid:1,unknown:1 | hold_8 | +0.020 / 60% | -0.004 | -0.004 | +0.020 | -0.004 | -0.014 | +0.020 | - | 0% | 1.188 |
| 97eX2fas | 5 | bad:4,unknown:1 | tie | -0.022 / 0% | -0.022 | -0.022 | -0.022 | -0.022 | -0.022 | -0.022 | - | 0% | 0.099 |
| 9KjAtRBj | 5 | bad:4,unknown:1 | flow_cum | -0.027 / 0% | -0.032 | -0.033 | -0.033 | -0.033 | -0.027 | -0.010 | 3 | 100% | 0.1 |
| 9sA8ffrX | 5 | bad:5 | tie | -0.026 / 0% | -0.026 | -0.026 | -0.026 | -0.026 | -0.027 | -0.026 | - | 0% | 0.01 |
| ArkdCAPE | 5 | good:4,unknown:1 | hold_3 | +0.161 / 80% | +0.161 | +0.133 | +0.083 | +0.111 | -0.018 | +0.221 | 10 | 100% | 2.963 |
| AvcWA3ng | 5 | bad:4,unknown:1 | tie | -0.020 / 0% | -0.020 | -0.023 | -0.022 | -0.023 | -0.021 | +0.054 | 16 | 60% | 2.963 |
| BR8jH6iw | 5 | bad:2,mid:2,unknown:1 | flow_cum | +0.536 / 100% | +0.065 | +0.018 | +0.346 | +0.030 | +0.536 | +0.690 | 12 | 100% | 2.469 |
| BUWFh5AN | 5 | bad:4,unknown:1 | tie | -0.021 / 0% | -0.021 | -0.021 | -0.021 | -0.021 | -0.021 | -0.021 | - | 0% | 0.05 |
| BUbKqQEB | 5 | bad:4,unknown:1 | tie | -0.022 / 0% | -0.022 | -0.022 | -0.022 | -0.022 | -0.022 | -0.022 | - | 0% | 0.296 |
| Bepc6QYy | 5 | bad:4,unknown:1 | tie | -0.018 / 0% | -0.018 | -0.020 | -0.027 | -0.020 | -0.018 | -0.018 | 19.5 | 80% | 7.5 |
| CB1Ewe9S | 5 | good:4,unknown:1 | tie | +0.057 / 80% | +0.056 | +0.046 | +0.057 | +0.046 | +0.026 | +0.230 | 16 | 100% | 6.0 |
| CBmFWJS3 | 5 | good:4,unknown:1 | flow_cum | +0.164 / 100% | +0.150 | +0.120 | +0.122 | +0.104 | +0.164 | +0.239 | 13 | 60% | 2.963 |
| CczBgm8R | 5 | bad:4,unknown:1 | tie | -0.025 / 0% | -0.025 | -0.025 | -0.025 | -0.025 | -0.026 | -0.025 | 1 | 100% | 0.0 |
| DKfDdLy9 | 5 | bad:3,mid:1,unknown:1 | tie | +0.038 / 40% | +0.035 | +0.038 | +0.005 | +0.037 | -0.001 | +0.044 | - | 0% | 1.975 |
| DLpQ7UaS | 5 | bad:4,unknown:1 | tie | -0.026 / 0% | -0.026 | -0.026 | -0.026 | -0.026 | -0.026 | -0.026 | - | 0% | 0.01 |
| DnaxzG3H | 5 | good:4,unknown:1 | quick_hold5 | +0.360 / 100% | +0.309 | +0.282 | +0.205 | +0.360 | +0.295 | +0.506 | - | 0% | 0.5 |
| ErehDNhh | 5 | bad:4,unknown:1 | tie | -0.026 / 0% | -0.026 | -0.026 | -0.026 | -0.026 | -0.026 | -0.026 | - | 0% | 2.967 |
| FaBGrHWj | 5 | good:4,unknown:1 | hold_3 | +0.267 / 80% | +0.267 | +0.169 | +0.073 | +0.241 | +0.157 | +0.353 | 9 | 100% | 3.931 |
| FjWUdgbT | 5 | bad:4,mid:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.988 |
| FmBjKvSs | 5 | good:4,unknown:1 | tie | +0.119 / 80% | +0.070 | +0.119 | +0.114 | +0.119 | +0.026 | +0.279 | 6 | 100% | 2.0 |
| FwUB3rBA | 5 | bad:4,unknown:1 | quick_hold5 | +0.111 / 40% | +0.002 | +0.107 | +0.102 | +0.111 | -0.013 | +0.143 | 12 | 100% | 0.2 |
| GH9yk8vg | 5 | good:4,unknown:1 | hold_3 | +0.129 / 80% | +0.129 | +0.100 | +0.053 | +0.106 | +0.111 | +0.417 | 6 | 100% | 3.951 |
| GHyuLRsS | 5 | unknown:5 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.0 |
| GrvPZN6Q | 5 | bad:4,unknown:1 | tie | -0.027 / 0% | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | -0.027 | - | 0% | 0.01 |
| twamXGa9 | 5 | bad:4,unknown:1 | flow_cum | -0.025 / 0% | -0.030 | -0.059 | -0.103 | -0.059 | -0.025 | -0.024 | 5 | 100% | 4.0 |
| wy3r75p7 | 5 | bad:4,unknown:1 | tie | -0.026 / 0% | -0.026 | -0.026 | -0.026 | -0.026 | -0.026 | -0.018 | - | 0% | 0.1 |
| xxxxiSeZ | 5 | bad:4,unknown:1 | hold_3 | +0.126 / 20% | +0.126 | +0.050 | -0.170 | +0.049 | -0.019 | +0.126 | 4 | 100% | 4.938 |

### Best policy by the creator's median rug slot (creators selling within 30 slots on >= 50% of their launches; tie = the top two means within 0.001)

| rug_slot median | creators | tie | hold_3 | hold_5 | hold_8 | quick_hold5 | flow_cum |
|---|---|---|---|---|---|---|---|
| <=4 | 28 | 9 | 3 | 3 | 2 | 2 | 9 |
| 5-7 | 24 | 4 | 9 | 4 | 2 | 3 | 2 |
| >=8 | 56 | 19 | 12 | 6 | 8 | 3 | 8 |
| no rug (rate < 50%) | 82 | 66 | 4 | 1 | 10 | 1 | 0 |

Reading: 190 creators with >= 5 launches; the best policy is tie for 98, hold_3 for 28, hold_8 for 22, flow_cum for 19, hold_5 for 14, quick_hold5 for 9 (a tie means the five means are within 0.001 of each other, mostly launches with no trades behind the fill where every exit sells at the same price); 92 of the 190 are positive under their best policy; the rug_slot medians of the creators that sell within 30 slots run from 1.0 to 26 slots (median 8). The rug slot leans the horizon rather than dictating it: creators that sell by slot 4 lean to flow_cum / hold_3 (12 of 28), creators that sell at slot 8 or later lean to hold_5 / hold_8 (14 of 56, with 12 on hold_3 and 19 ties). That count needs a null: a per-creator argmax over 5 correlated policies on as few as five launches clears 0 by chance on its own. Shuffling the creator labels across the same rows with every launch count preserved (200 permutations, seed 1) gives 143.5 [134-153] positive creators against the observed 92 of 190, so the observed count is BELOW the shuffled band: creator identity concentrates the LOSING books (the dev-buy factories, hundreds of launches each, all negative) rather than marking winners. Either way this table is full-sample with no walk-forward split, so no wallet here is shown to be worth a position on its own; only the large books carry enough rows for their sign to mean anything.

## Headline

`top_ranked` is the largest mean among the 45 advice policies of the group, not a recommendation: `separated` says whether any other policy is within one standard error of the paired difference, and `within_1se` lists the policies that are not separated from it. Where `separated` is false the group's answer is the tied set. A line tagged PROVISIONAL rests on fewer than 30 rows and is not a result.

- C_all: top-ranked hold_6_lead mean +0.0356, win 25.4%, n=4614; vs hold5 +0.001 +/- 0.001 (hold5 +0.0343), vs flowx +0.013 +/- 0.003 (flowx +0.0221); NOT separated - +0.0005 +/- 0.0011 over hold_5_stop, 1 of 45 policies within one standard error
- C_good: top-ranked hold_6_lead mean +0.1453, win 57.3%, n=576; vs hold5 +0.004 +/- 0.005 (hold5 +0.1418), vs flowx +0.030 +/- 0.011 (flowx +0.1156); NOT separated - +0.0005 +/- 0.0049 over hold_5_stop, 6 of 45 policies within one standard error
- C_mid: top-ranked trail mean +0.0429, win 41.5%, n=195; vs hold5 +0.025 +/- 0.017 (hold5 +0.0181), vs flowx +0.010 +/- 0.022 (flowx +0.0329); NOT separated - +0.0013 +/- 0.0144 over flow_cum_x, 29 of 45 policies within one standard error
- C_unknown: top-ranked hold_6_lead mean +0.0420, win 26.5%, n=2164; vs hold5 +0.003 +/- 0.001 (hold5 +0.0389), vs flowx +0.016 +/- 0.003 (flowx +0.0258); NOT separated - +0.0005 +/- 0.0007 over hold_6_stop, 4 of 45 policies within one standard error
- C_bad: top-ranked hold_4 mean -0.0063, win 11.5%, n=1679; vs hold5 +0.000 +/- 0.002 (hold5 -0.0066), vs flowx +0.010 +/- 0.004 (flowx -0.0160); NOT separated - +0.0003 +/- 0.0018 over hold5, 9 of 45 policies within one standard error
- W_ge2_quiet_hot: top-ranked hold_8 mean +0.1811, win 64.2%, n=120; vs hold5 +0.013 +/- 0.019 (hold5 +0.1682), vs flowx +0.030 +/- 0.027 (flowx +0.1513); NOT separated - +0.0028 +/- 0.0133 over hold10, 16 of 45 policies within one standard error
- W_ge2_quiet_cold: top-ranked flip mean +0.0227, win 30.6%, n=1142; vs hold5 +0.005 +/- 0.005 (hold5 +0.0173), vs flowx +0.004 +/- 0.001 (flowx +0.0182); NOT separated - +0.0009 +/- 0.0019 over costfirst_a50, 2 of 45 policies within one standard error
- W_ge2_active_hot: top-ranked hold_7 mean +0.1242, win 60.1%, n=494; vs hold5 +0.005 +/- 0.005 (hold5 +0.1191), vs flowx +0.015 +/- 0.012 (flowx +0.1097); NOT separated - +0.0028 +/- 0.0069 over hold_7_g, 12 of 45 policies within one standard error
- W_ge2_active_cold: top-ranked flow mean +0.0477, win 39.8%, n=2794; vs hold5 +0.009 +/- 0.004 (hold5 +0.0393), vs flowx +0.005 +/- 0.002 (flowx +0.0425); NOT separated - +0.0017 +/- 0.0018 over flip, 3 of 45 policies within one standard error
- W_ge2_all_hot: top-ranked hold_7 mean +0.1338, win 61.1%, n=614; vs hold5 +0.005 +/- 0.004 (hold5 +0.1287), vs flowx +0.016 +/- 0.011 (flowx +0.1178); NOT separated - +0.0032 +/- 0.0033 over hold_6, 5 of 45 policies within one standard error
- W_ge2_all_cold: top-ranked flow mean +0.0401, win 37.3%, n=3936; vs hold5 +0.007 +/- 0.003 (hold5 +0.0329), vs flowx +0.005 +/- 0.001 (flowx +0.0355); NOT separated - +0.0008 +/- 0.0014 over flip, 1 of 45 policies within one standard error
- W_ge2_all: top-ranked flow mean +0.0508, win 40.4%, n=4550; vs hold5 +0.005 +/- 0.003 (hold5 +0.0458), vs flowx +0.004 +/- 0.001 (flowx +0.0466); NOT separated - +0.0001 +/- 0.0013 over flip, 3 of 45 policies within one standard error
- W_ge2_age0_all: top-ranked hold_6_stop mean +0.0419, win 48.4%, n=1729; vs hold5 +0.007 +/- 0.002 (hold5 +0.0349), vs flowx +0.018 +/- 0.006 (flowx +0.0244); NOT separated - +0.0012 +/- 0.0021 over hold_5_stop, 1 of 45 policies within one standard error
- W_ge3_quiet_hot: top-ranked hold10 mean +0.4365, win 54.5%, n=22 [PROVISIONAL: below 30 rows]; vs hold5 +0.046 +/- 0.067 (hold5 +0.3900), vs flowx +0.131 +/- 0.120 (flowx +0.3057); NOT separated - +0.0000 +/- 0.0000 over hold_10, 18 of 45 policies within one standard error
- W_ge3_quiet_cold: top-ranked costfirst_a50 mean +0.0726, win 30.5%, n=325; vs hold5 +0.006 +/- 0.017 (hold5 +0.0669), vs flowx +0.013 +/- 0.006 (flowx +0.0595); NOT separated - +0.0018 +/- 0.0064 over flip, 13 of 45 policies within one standard error
- W_ge3_active_hot: top-ranked hold_4 mean +0.2197, win 63.0%, n=189; vs hold5 +0.004 +/- 0.011 (hold5 +0.2152), vs flowx +0.054 +/- 0.023 (flowx +0.1654); NOT separated - +0.0045 +/- 0.0111 over hold5, 9 of 45 policies within one standard error
- W_ge3_active_cold: top-ranked hold_8 mean +0.1112, win 47.0%, n=1006; vs hold5 +0.009 +/- 0.006 (hold5 +0.1027), vs flowx +0.014 +/- 0.010 (flowx +0.0969); NOT separated - +0.0019 +/- 0.0037 over hold10, 8 of 45 policies within one standard error
