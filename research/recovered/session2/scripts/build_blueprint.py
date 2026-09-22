#!/usr/bin/env python3
"""Assemble math_engine_blueprint.json from the verified analysis outputs."""
import json, sys
S = "/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad"
L = json.load(open(f"{S}/agent_out/landing/landing_blueprint.json"))
E = json.load(open(f"{S}/agent_out/exit_engine/exit_engine_results.json"))
R = json.load(open(f"{S}/results/router_re.json"))["data"]
X = json.load(open(f"{S}/results/exits.json"))["data"]
F = json.load(open(f"{S}/results/fees_relays.json"))["data"]
C = json.load(open(f"{S}/ctx_summary.json"))
T = json.load(open(f"{S}/trigger_ids.json"))
TT = json.load(open(f"{S}/trigger_timing.json"))
W = json.load(open(f"{S}/tracked_wallets.json"))
A = json.load(open(f"{S}/wallet_accounting.json"))
PA = json.load(open(f"{S}/positions_analysis.json"))["summary"]
EN = json.load(open(f"{S}/results/entries.json"))["data"]
VX = {f: json.load(open(f"{S}/results/{f}")) for f in ("verdict_a85fde6f2a3049c69.json", "verdict_a77982f43336bcdca.json")}
LAM = 1e9

def pick(d, keys):
    return {k: d.get(k) for k in keys if k in d}

bp = {
 "_meta": {
  "target_wallet": "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG",
  "window_utc": "2026-09-01T00:00:00Z .. 2026-09-02T23:59:59Z",
  "window_slots": [443282098, 443828401],
  "dataset": "45,631 transactions referencing the wallet (38,128 wallet-paid), 2,200 positions, 2,200 per-token global replays (every tx on the mint from 3 slots before entry to 12 slots after exit, with block index), creation tx of all 3,930 attempted mints, 546,304 slot leaders, router program disassembly",
  "units": "lamports unless the key says _sol; slots are ~400 ms; txi = transaction index inside the block",
  "confidence_legend": "proven = exact on the full dataset / disassembly; strong = consistent across all tested cases; inferred = best explanation (accuracy given); do_not_rely = weak or unexplained",
  "companion_files": ["ANALYSIS_REPORT.md", "docs/verified/target_system.json"],
  "generated": "2026-09-06"
 },
 "programs_and_accounts": {
  "custom_router": "3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA",
  "custom_router_sibling_usdc_build": "GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU",
  "pump_bonding_curve": "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P",
  "pump_amm": "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA",
  "pump_fee_program": "pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ",
  "lighthouse": "L2TExMFKdjpN9kozasaurPirfHy9P8sbXoAN1qA3S95",
  "durable_nonce_accounts": R["program_ids"]["durable_nonce_accounts"],
  "nonce_roles": F["nonce_policy"]["accounts"],
  "treasury_sweep_destinations": {"9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns": "main (463 SOL / 35 sweeps of ~11.6 SOL)", "GBXnrHXZENJZrpCHjSX177XR78e9Pmjmawp2ZukiJcv6": "21 SOL / 46 sweeps", "3UEJbmddD8zWDKUKZQieGQwTEXrHhyy3MXbsNk6pZFnq": "15 SOL / 32 sweeps"},
  "working_balance_floor_sol": 90,
  "bonding_curve_account_layout_for_grpc": {"discriminator": "17b7f83760d8ac60", "offsets": {"virtual_token_reserves": 8, "virtual_sol_reserves": 16, "real_token_reserves": 24, "real_sol_reserves": 32, "token_total_supply": 40, "complete_bool": 48, "creator_pubkey": 49, "is_mayhem_mode": 81, "is_cashback_coin": 82, "quote_mint": 83}, "price_lamports_per_raw_token": "virtual_sol_reserves / virtual_token_reserves", "completion_pct": "real_sol_reserves / 85e9 * 100 (approx.)"},
  "pump_math": R["math"],
  "pump_fees_bps": {"protocol": 95, "creator_or_cashback": [0, 30], "note": "fees are on top of sol_in for router buys (total paid = 1.0125 x sol_in); direct buy_exact_sol_in spendable is fee-inclusive (3.0 SOL -> 2.963 into the curve)"}
 },
 "strategy_classification": {
  "definition": "SLOT_0_CREATION_SNIPE = entry lands in the same slot as the token's create; VOLUME_IMPULSE_CUT_IN = entry on an existing bonding curve (renamed WALLET_FOLLOW_CUT_IN below because the trigger is a tracked wallet, not anonymous volume); AMM = PumpSwap pool entry",
  "buckets": {b: pick(v, ["n", "pnl_wallet_sol", "pnl_gross_sol", "win_rate", "entry_size_hist_sol", "route_hist"]) | {"hold_slots_p10_p50_p90": [v["hold_slots"].get("p10"), v["hold_slots"].get("p50"), v["hold_slots"].get("p90")]} for b, v in C["buckets"].items()},
  "totals": {"positions": PA["n_positions"], "closed": PA["closed"], "pnl_wallet_sol_positions": PA["pnl_wallet_total_lamports"] / LAM, "pnl_gross_event_sol": PA["pnl_gross_total_lamports"] / LAM, "win_rate": PA["win_rate_closed"], "hold_slots_p10_p50_p90": [PA["hold_slots"]["p10"], PA["hold_slots"]["p50"], PA["hold_slots"]["p90"]]},
  "wallet_level_48h_lamports": {"net_result_before_sweeps": A["categories"]["treasury_sweep"]["sol_delta"] * -1 + (A["last_post_sol"] - A["first_pre_sol"]), "swept_to_treasury": -A["categories"]["treasury_sweep"]["sol_delta"], "balance_start": A["first_pre_sol"], "balance_end": A["last_post_sol"], "by_category": A["categories"]}
 },
 "entry_engine": {
  "signal_model": {
   "confidence": "proven (wallet identity) / strong (mechanism)",
   "summary": "Entries are WALLET-FOLLOWING, not anonymous volume detection. The u32 in the ComputeBudget tail is a signal id (470 ids over 2,200 positions); ids map to specific wallets: token creators for creation snipes and whale wallets for cut-ins. 203 creators were sniped >= 2 times (1,391 of 2,200 positions, top creator 70 tokens in 48h); 82 whale wallets are named explicitly in the 0x1c/0x22 router guard (accounts[19]); 364/425 direct-buy positions sharing an id with a 0x1c wallet show that wallet as a pre-entry buyer.",
   "evidence": {"signal_ids": T["n_tids"], "multi_token_ids": T["multi_token_tids"], "same_creator_share_among_multi_token_ids": T["same_creator_share"], "common_pre_entry_buyer_share": T["common_pre_buyer_400ms_share"], "creators_with_ge2_tokens": W["dev_wallets_followed"]["n_creators_with_ge2_tokens"], "positions_on_repeat_creators": W["dev_wallets_followed"]["positions_on_repeat_creators"], "whale_wallets_in_router_guard": W["whale_wallets_followed_via_0x1c_0x22"]["n"], "direct_positions_with_same_id_whale_as_pre_buyer": T["direct_positions_with_x1c_wallet_of_same_tid_as_pre_buyer"]},
   "tracked_wallets": {"dev_wallets_top": W["dev_wallets_followed"]["top"], "whale_wallets": W["whale_wallets_followed_via_0x1c_0x22"]["top"], "cutin_largest_prior_buyer_top": W["cutin_largest_prior_buyer_top"], "note": "lists are what the target followed in this window; a copycat must curate its own list (see ANALYSIS_REPORT)"}
  },
  "slot0_creation_snipe": {
   "trigger": "create (create_v2) of a token by a tracked creator, normally bundled with the creator's own buy; the target's buy lands in the SAME slot after the creator's buy in 100% of covered cases (never before it)",
   "pre_entry_400ms_window": {"buy_volume_sol_p10_p50_p90": [C["triggers"]["SLOT0"]["pre_buy_sol"]["p10"], C["triggers"]["SLOT0"]["pre_buy_sol"]["p50"], C["triggers"]["SLOT0"]["pre_buy_sol"]["p90"]], "largest_single_buy_sol_p10_p50_p90": [C["triggers"]["SLOT0"]["pre_largest_buy"]["p10"], C["triggers"]["SLOT0"]["pre_largest_buy"]["p50"], C["triggers"]["SLOT0"]["pre_largest_buy"]["p90"]], "dev_buy_sol_p25_p50_p90": [C["triggers"]["SLOT0"]["pre_dev_buy_sol"]["p25"], C["triggers"]["SLOT0"]["pre_dev_buy_sol"]["p50"], C["triggers"]["SLOT0"]["pre_dev_buy_sol"]["p90"]], "unique_buyers_p10_p50_p90": [C["triggers"]["SLOT0"]["pre_unique_buyers"]["p10"], C["triggers"]["SLOT0"]["pre_unique_buyers"]["p50"], C["triggers"]["SLOT0"]["pre_unique_buyers"]["p90"]], "curve_real_sol_before_entry_p50_p90": [C["triggers"]["SLOT0"]["pre_rsol_before_entry"]["p50"], C["triggers"]["SLOT0"]["pre_rsol_before_entry"]["p90"]], "rule_satisfaction": C["triggers"]["SLOT0"]["rules"]},
   "claude_md_hypothesis_pre_entry_le_0_05_sol": {"verdict": "REJECTED", "share_of_slot0_entries_with_le_0_05_sol_pre_volume": C["triggers"]["SLOT0"]["rules"]["pre_buy_sol_le_0.05SOL"], "share_first_buyer": C["triggers"]["SLOT0"]["rules"]["first_buyer"]},
   "landing_position": {"txi_after_create_p10_p50_p90": [C["latency"]["SLOT0"]["txi_after_create"]["p10"], C["latency"]["SLOT0"]["txi_after_create"]["p50"], C["latency"]["SLOT0"]["txi_after_create"]["p90"]], "txi_after_trigger_buy_p10_p50_p90": [C["latency"]["SLOT0"]["trigger_txi_delta"]["p10"], C["latency"]["SLOT0"]["trigger_txi_delta"]["p50"], C["latency"]["SLOT0"]["trigger_txi_delta"]["p90"]], "competitor_ok_txs_ahead_p50_p90": [C["latency"]["SLOT0"]["comp_ok_before_target"]["p50"], C["latency"]["SLOT0"]["comp_ok_before_target"]["p90"]], "trigger_is_creator_share": C["latency"]["SLOT0"]["trigger_is_dev"]["share"]},
   "pnl_by_largest_pre_entry_buy_sol": C["triggers"]["SLOT0"]["pnl_by_pre_largest_buy_bin_sol"],
   "pnl_by_curve_real_sol_before_entry": C["triggers"]["SLOT0"]["pnl_by_pre_rsol_bin_sol"],
   "size_ladder_sol_engine_B": [1.2, 1.5, 1.7, 1.8, 3.0, 4.2, 6.0, 7.0, 9.2],
   "size_selection": {"confidence": "do_not_rely", "note": "size is a per-signal parameter, not a curve function: Spearman(size, curve SOL) = %.2f; 1.2 SOL dominates at curve SOL 0.5-5, 1.8 SOL at 5-20, 3.0 SOL for fresh curves (<0.5 SOL) and larger dev buys" % C["size_rule"]["SLOT0"]["spearman_size_vs"]["pre_rsol"], "size_hist_by_curve_sol_bin": C["size_rule"]["SLOT0"]["size_by_pre_rsol_bin"]}
  },
  "wallet_follow_cut_in": {
   "trigger": "a buy by a tracked wallet on an existing curve; 71% of triggers sit in the entry slot (target lands txi +57 median later), 29% in the previous slot (cross-slot window); largest pre-entry buy is the tracked wallet's",
   "pre_entry_400ms_window": {"buy_volume_sol_p10_p50_p90": [C["triggers"]["CUTIN"]["pre_buy_sol"]["p10"], C["triggers"]["CUTIN"]["pre_buy_sol"]["p50"], C["triggers"]["CUTIN"]["pre_buy_sol"]["p90"]], "largest_single_buy_sol_p05_p10_p50_p90": [C["triggers"]["CUTIN"]["pre_largest_buy"]["p05"], C["triggers"]["CUTIN"]["pre_largest_buy"]["p10"], C["triggers"]["CUTIN"]["pre_largest_buy"]["p50"], C["triggers"]["CUTIN"]["pre_largest_buy"]["p90"]], "unique_buyers_p10_p50_p90": [C["triggers"]["CUTIN"]["pre_unique_buyers"]["p10"], C["triggers"]["CUTIN"]["pre_unique_buyers"]["p50"], C["triggers"]["CUTIN"]["pre_unique_buyers"]["p90"]], "curve_real_sol_before_entry_p10_p50_p90": [C["triggers"]["CUTIN"]["pre_rsol_before_entry"]["p10"], C["triggers"]["CUTIN"]["pre_rsol_before_entry"]["p50"], C["triggers"]["CUTIN"]["pre_rsol_before_entry"]["p90"]], "slots_after_create_p25_p50_p75": [C["triggers"]["CUTIN"]["slots_after_create"]["p25"], C["triggers"]["CUTIN"]["slots_after_create"]["p50"], C["triggers"]["CUTIN"]["slots_after_create"]["p75"]], "share_of_pre_entry_trades_in_previous_slot": C["triggers"]["CUTIN"]["pre_volume_share_prev_slot"], "rule_satisfaction": C["triggers"]["CUTIN"]["rules"]},
   "claude_md_hypothesis_ge_1_sol_in_400ms": {"verdict": "CONSISTENT BUT NOT THE TRIGGER", "share_with_pre_buy_volume_ge_1_sol": C["triggers"]["CUTIN"]["rules"]["pre_buy_sol_ge_1SOL"], "share_with_largest_buy_ge_1_sol": C["triggers"]["CUTIN"]["rules"]["pre_largest_buy_ge_1SOL"], "share_with_le_2_unique_buyers": C["triggers"]["CUTIN"]["rules"]["pre_unique_buyers_le_2"], "note": "the volume comes from ONE tracked wallet's buy (p50 2.4 SOL); an anonymous 1 SOL spike is not sufficient - the wallet identity is the gate"},
   "signal_coverage": TT["cutin_signal_coverage"],
   "landing_position": {"trigger_same_slot_share": C["latency"]["CUTIN"]["trigger_same_slot"]["share"], "txi_after_trigger_same_slot_p10_p50_p90": [C["latency"]["CUTIN"]["trigger_txi_delta"]["p10"], C["latency"]["CUTIN"]["trigger_txi_delta"]["p50"], C["latency"]["CUTIN"]["trigger_txi_delta"]["p90"]], "whale_txi_delta_same_slot_p10_p50_p90": [TT["W_same_tid"]["dtxi_same_slot"]["p10"], TT["W_same_tid"]["dtxi_same_slot"]["p50"], TT["W_same_tid"]["dtxi_same_slot"]["p90"]], "target_lands_before_whale_share": TT["W_same_tid"]["target_before_wallet_share_same_slot"]},
   "pnl_by_largest_pre_entry_buy_sol": C["triggers"]["CUTIN"]["pnl_by_pre_largest_buy_bin_sol"],
   "pnl_by_curve_real_sol_before_entry": C["triggers"]["CUTIN"]["pnl_by_pre_rsol_bin_sol"],
   "size_ladder_sol_engine_A": [2.0, 2.5, 3.0, 3.5, 4.0, 4.3, 4.5, 5.0, 6.0, 8.0],
   "size_selection": {"confidence": "do_not_rely", "size_hist_by_curve_sol_bin": C["size_rule"]["CUTIN"]["size_by_pre_rsol_bin"], "spearman_size_vs_curve_sol": C["size_rule"]["CUTIN"]["spearman_size_vs"]["pre_rsol"]},
   "router_0x1c_whale_backrun": {"confidence": "proven", "data": "1c | u64 deadline_slot | u64 sol_in | u64 min_tokens_out | u8 0 | u64 X = whale's lamport balance BEFORE its pending buy | u8 1", "guard": "execute only if whale.lamports < X (its buy has landed) else Custom(2801) - the buy is sprayed BEFORE the whale's tx lands", "fanout": "4-30 copies over {LandXXx, J4cL8c22, Helius Sender, Nozomi} x 1,000,000 tip, deadline landing+7/8", "outcome_48h": {"intents": 311, "landed": 20, "custom_481_slippage": 2098, "custom_2801_whale_not_landed_yet": 558, "duplicate_custom_0": 2820}, "note": "low hit-rate route; the whale's buy usually moves the price past min_tokens_out first"}
  },
  "amm_entries": {"n": C["buckets"]["AMM"]["n"], "route": "direct PumpSwap buy_exact_quote_in (WSOL), CU 138,500, sizes 3.0 SOL typical", "pnl_gross_sol": C["buckets"]["AMM"]["pnl_gross_sol"], "note": "SOL cash flow runs through the WSOL ATA (wrap/unwrap), so per-position wallet deltas understate AMM PnL"},
  "slippage_policy": {"router_0x0e_min_tokens_out_over_received_p10_p50_p90": R["routes"]["0x0e_BuyCurveSolExactIn"]["proof"]["min_tokens_out_over_received_p10_p50_p90"], "direct_buy_failures_6042_share_of_direct_copies": round((2747 + 253) / 7047, 3), "direct_min_tokens_out": "~4-11% below expected at send time (implied by 0x0e; direct copies fail with 6042 when the trigger moved the price)"},
  "route_selection": {"engine_B_slot0": {"nonces": ["59YRdATerESghxAzt1sj13mwkknrkC9X6UQUfWCZqyoC", "C6LciTeT8gGcw4jByfwPM89Rfpa5jaKzvgqjBgw39ykY"], "routes": "direct buy_exact_sol_in (nonce copy with priority fee) in parallel with ONE 0x0e router copy on the Jito/Helius/bundle lane; whichever lands first wins, the other fails on CreateAccountWithSeed", "landed_split_48h": {"direct": 748, "0x0e": 580}}, "engine_A_cut_in": {"nonce": "B6hb9TFcRkM873EueXBVmKRu5nDuBvaMkLY5q5PQfMoi", "routes": "direct buy_exact_sol_in (per-tx simulated CU, low/zero priority fee + Jito outbid tip) plus 0x1c whale back-run sprays and some 0x0e", "landed_split_48h": {"direct": 645, "0x0e": 137, "0x1c": 17}}, "usdc_quoted": "buy_exact_quote_in_v2 direct (8 landed) / router 0x1e (2); sells via GsaJ3 0x1f"},
  "throughput": {"positions_per_hour_mean": round(PA["n_positions"] / 48, 1), "max_concurrent_intents_per_slot": F["nonce_policy"]["max_distinct_nonces_per_slot"]},
  "entry_logic_agent_data": {
   "note": "independent entry-logic analysis (agent 'entries'); bucket definition differs slightly (CREATION_SLOT1 = entry one slot after the create is split out); its E18 finding stresses that pre-entry buyers are diverse (2,184 wallets / 2,126 positions), see ANALYSIS_REPORT 4.1 for the reconciliation",
   "pump_constants": EN["pump_constants"],
   "buckets": EN["buckets"],
   "size_rule": EN["size_rule"],
   "routes": EN["routes"],
   "slippage": EN["slippage"],
   "triggers": EN["triggers"],
   "re_entries": EN["re_entries"],
   "cadence": EN["cadence"],
   "creator_recurrence": EN["creator_recurrence"],
   "needs_confirmation": EN["needs_confirmation"]
  }
 },
 "landing_engine": {
  "fee_identity": L["fee_identity"],
  "cu_price_construction": L["cu_price_construction"],
  "compute_unit_limits": F["cu_limits"],
  "user_hypothesis_fixed_cu_budgets": "CONFIRMED for engine B buys (97,290 / 89,790), router 0x0e (100,990 / 94,490), sells (160,000 multicast / 100,000 nonce), AMM buys (138,500): constants set ~1.3x (buys) and ~2.7x (sells) above consumption, unchanged over 48h. Engine A instead uses per-transaction simulated limits (limit - consumed p50 6,030 CU, ratio 1.077). CU exhaustion caused 2 failures out of 38,128.",
  "priority_fee_model_direct_buys": F["engines"],
  "routed_0x0e_bid": F["bid_0x0e"],
  "tip_table_lamports": F["tip_table_lamports"],
  "dynamic_scaling_verdict": {
   "confidence": "proven",
   "summary": "Tips are FLAT per relay (1,000,000 sells / 1,100,000 buys node1; 110,000 Jito sells; 200,000 Helius dual-mode sells; 1,000,000 per multicast copy). The only dynamic values are (a) the 0x0e 'bid' (size ladder with x1.01 escalation, rising with curve SOL within a size), (b) competitor+1-lamport Jito outbids on Engine-A copies, (c) node1 buy tip 1.1M -> 11M when size >= 6 SOL. Priority fees on direct buys are a per-size ladder (engine B) or lanes (engine A), NOT a function of pre-entry volume, competitor fees, or congestion.",
   "spearman_target_priority_fee_vs": {"SLOT0": C["fee_benchmark"]["SLOT0"]["scaling_spearman_prio_vs"], "CUTIN": C["fee_benchmark"]["CUTIN"]["scaling_spearman_prio_vs"]},
   "spearman_target_tip_vs": {"SLOT0": C["fee_benchmark"]["SLOT0"]["scaling_spearman_tip_vs"], "CUTIN": C["fee_benchmark"]["CUTIN"]["scaling_spearman_tip_vs"]}
  },
  "competitor_benchmark_entry_slot": {b: {"n": v["n"], "target_priority_fee_p50_p90": [v["target_prio_fee_lamports"].get("p50"), v["target_prio_fee_lamports"].get("p90")], "target_tip_p50": v["target_tip_lamports"].get("p50"), "competitor_priority_fee_p90_median": v["comp_prio_p90"].get("p50"), "competitor_tip_p90_median": v["comp_tip_p90"].get("p50"), "priority_multiplier_vs_comp_p90_p25_p50_p75_p90": [v["prio_multiplier_vs_comp_p90"].get("p25"), v["prio_multiplier_vs_comp_p90"].get("p50"), v["prio_multiplier_vs_comp_p90"].get("p75"), v["prio_multiplier_vs_comp_p90"].get("p90")], "tip_multiplier_vs_comp_p90_p25_p50_p75_p90": [v["tip_multiplier_vs_comp_p90"].get("p25"), v["tip_multiplier_vs_comp_p90"].get("p50"), v["tip_multiplier_vs_comp_p90"].get("p75"), v["tip_multiplier_vs_comp_p90"].get("p90")], "overpaid_gt_3x_comp_p90_share": v["overpaid_gt3x_comp_p90_share"], "priority_fee_zero_share": v["prio_zero_share"]} for b, v in C["fee_benchmark"].items()},
  "cheaper_competitor_landed_ahead": C["cheaper_competitors_ahead"],
  "bundle_mode": F["bundle_mode"],
  "relays": F["relays"],
  "relay_win_rates": L.get("relay_stats"),
  "multicast_fanout": F["multicast_fanout"],
  "retry_rules": F["retry_rules"],
  "nonce_policy": F["nonce_policy"],
  "deadlines": F["deadlines"],
  "compute_budget_tail_tag": F["cb_tail"],
  "seeded_token_account": F["seed"],
  "latency": F["latency"],
  "spend_48h_lamports": F["spend_48h_lamports"],
  "fee_efficiency": {
   "definition": "same_slot_inclusion = share of entries landing in the trigger's slot; overpay = share of entries whose priority fee > 3x the competitor p90 in that slot; burn = priority fees paid on failed copies / all priority fees; net_per_cost = 48h net result / (priority fees + tips)",
   "same_slot_inclusion": {"slot0": 1.0, "cutin": C["latency"]["CUTIN"]["trigger_same_slot"]["share"], "router_0x0e_decision_slot": F["deadlines"]["0x0e"]["same_slot_share"]},
   "overpay_share": {"slot0": C["fee_benchmark"]["SLOT0"]["overpaid_gt3x_comp_p90_share"], "cutin": C["fee_benchmark"]["CUTIN"]["overpaid_gt3x_comp_p90_share"]},
   "burn_share_of_priority_fees": F["spend_48h_lamports"]["fees_on_failed_share"],
   "direct_nonce_buy_intent_landing_rate": 0.344,
   "router_0x0e_intent_landing_rate": 0.992,
   "net_per_cost": round((499.2 + 4.56) / 473.2, 3),
   "score_0_to_1": {"value": round(0.25 * 1.0 + 0.25 * (1 - 0.804) + 0.25 * (1 - 0.476) + 0.25 * min(1, (499.2 + 4.56) / 473.2 / 2), 3), "formula": "mean(same_slot_inclusion, 1-overpay_slot0, 1-burn, min(1, net_per_cost/2))"}
  }
 },
 "exit_engine": {
  "chunk_arithmetic": X["chunk_formula"],
  "ladders_pct_of_original": X["ladders_pct_of_original"],
  "exit_classes": X["exit_classes"],
  "schedule_after_quick_chunk": X["schedule_after_quick"],
  "tick_schedule": {"confidence": "proven (verifier-corrected)", "rule": "ticks are chained from the PREVIOUS LANDED chunk: +8 slots for the 30/17x4/rest ladder, +5/6 for 5-slot ladders, first tick at T+10 (TWAP) / T+5-6 (dump-or-hold) / T+0-1 (quick); landing jitter <= 1 slot; consecutive gaps are uncorrelated (r = -0.03, n = 712), no catch-up after a 9-slot gap", "absolute_offsets_from_entry_p50_for_reference": X["exit_classes"]["twap"]["offsets_p50"]},
  "momentum_hold_skip_rule": {"confidence": "strong (verifier finding)", "rule": "a scheduled tick is SKIPPED (no tx sent) when price_at_tick >= ~1.1 x previous_chunk_price or net_buy_flow_since_previous_chunk > 0; re-evaluated at the next tick (+8)", "evidence": {"twap_intervals_with_skipped_tick": "186 / 1,210 (15.4%) are 15-18 slots with zero sell attempts in between", "skip_rate_by_price_over_prev_chunk": {"<0.9": "0/72", "0.9-1.0": "12/248", "1.0-1.1": "48/295", ">=1.1": "41/71 (57.7%)"}, "net_flow_since_prev_chunk_sol_p50": {"skipped": 1.63, "fired": "<= 0"}}, "note": "the only conditional element in the hold phase is a HOLD; there is never an early sell"},
  "decision_thresholds_inferred": X["decision_thresholds_inferred"],
  "decision_thresholds_verified": {
   "confidence": "strong for T+5/6 and T+10 remainder rules; do_not_rely for the exact T+0 threshold and the T+10 hold rule",
   "T5_6_without_quick_chunk_sell_100pct_if": {"price_over_entry_lt": [1.13, 1.15], "or_net_flow_since_entry_sol_lt": [1.9, 2.6], "accuracy": [0.75, 0.78], "base_rate": 0.63, "time_split_cv": "stable"},
   "T10_11_after_quick_chunk": {"sell_remainder_if_price_over_entry_lt": [1.07, 1.16], "else": "sell 60%, keep 5% moonbag, sell moonbag one tick later (price-independent)", "accuracy": 0.69, "base_rate": 0.61},
   "T0_quick_chunk_trigger": {"rule": "same-slot post-entry buy flow >= ~2.5 SOL or max price >= ~1.09-1.13x", "accuracy": 0.73, "base_rate": 0.65, "time_split_cv": "threshold moves 1.6..4.4 SOL between halves -> do_not_rely on the exact value; the direction (flow-conditional, decided after the fill: keep is exact vs actual balance in 758/758) is proven"},
   "T10_hold_if_price_ge_1_5x_or_inflow_ge_8_7_sol": {"verdict": "REFUTED out of sample (accuracy below base rate in both time halves); do not copy"},
   "quick_chunk_pct_35_vs_40": {"verdict": "per-profile constant tied to the quick sell's priority-fee tier (cu_price 202,500 -> 40% 66/66; 4.8M -> 35% 55/55; 4.5M -> 35% 48/48; 12M/17M/11M -> 40%; multicast quick -> 40% 48/48; 1.7M tier mixed 344/103); regime drifts over time (P0=40 share per 3h block 0.11..0.68)"}
  },
  "profiles": {"confidence": "strong", "summary": "several strategy profiles / engine instances share the wallet: the buy's nonce account partitions the sell priority-fee tiers (after B6hb9T buys: 1.7M 77, 4.5M 50, 11M 14, 6.875M 12; after C6LciT: 1.7M 219, 4.8M 38, 202.5k 34, 12M 14, 17M 9; after 59YRdA: 1.7M 206, 202.5k 32, 11M 18, 4.8M 17), and the tier co-determines first-chunk size, tip amount and ladder family"},
  "close_account_determinant": {"confidence": "proven (verifier finding)", "rule": "positions bought WITHOUT a durable nonce (Lighthouse or bundle-mode buy) get no CloseAccount in the final sell (111/120) and are swept by the standalone close ~30-33 slots later; nonce-path buys append the close (3 exceptions of 2,294); AMM finals 0/79 no-close"},
  "nonce_path_sell_tips_corrected": {"confidence": "proven (verifier recount of 1,002 attempts)", "tip_lamports_hist": {"1500000": 292, "110000": 291, "200000": 275, "1000000": 47, "1020000": 26, "none": 71}, "destinations": "rotating: node1 x4, Jito x8, astra*, b1oom*, Helius Sender accounts (2q5pghRs, D2L6yPZ2, 4vieeGHP, 2nyhqdwK, 4TQLFNWK, 5VY91ws6, wyvPkWjV, 3KCKozbA, 9bnz4RSh)", "cu_price_tiers_microlamports": {"1700000": 617, "4500000": 91, "4800000": 59, "11000000": 57, "12000000": 24, "6875000": 19, "202500": 74}, "cu_limit": {"0x07": 100000, "0x09": 160000, "0x1f": 150000}},
  "global_flow_features_at_chunks": {b: {"single_full_dump": {"slot_rel_p10_p50_p90": [v["single"]["chunk0"]["slot_rel"].get("p10"), v["single"]["chunk0"]["slot_rel"].get("p50"), v["single"]["chunk0"]["slot_rel"].get("p90")], "price_ratio_at_exit_p10_p50_p90": [v["single"]["chunk0"]["price_ratio_at_chunk"].get("p10"), v["single"]["chunk0"]["price_ratio_at_chunk"].get("p50"), v["single"]["chunk0"]["price_ratio_at_chunk"].get("p90")], "global_sell_volume_since_entry_sol_p50_p90": [v["single"]["chunk0"]["cum_sell_sol"].get("p50"), v["single"]["chunk0"]["cum_sell_sol"].get("p90")], "global_buy_volume_since_entry_sol_p50_p90": [v["single"]["chunk0"]["cum_buy_sol"].get("p50"), v["single"]["chunk0"]["cum_buy_sol"].get("p90")], "completion_pct_p50_p90": [v["single"]["chunk0"]["completion_pct"].get("p50"), v["single"]["chunk0"]["completion_pct"].get("p90")], "slots_since_last_global_buy_p50_p90": [v["single"]["chunk0"]["slots_since_last_global_buy"].get("p50"), v["single"]["chunk0"]["slots_since_last_global_buy"].get("p90")], "R_hold_lt1_share": v["single"]["R_hold_lt1_share_chunk0"]}, "multi_chunk_first": {"slot_rel_p10_p50_p90": [v["multi"]["chunk0"]["slot_rel"].get("p10"), v["multi"]["chunk0"]["slot_rel"].get("p50"), v["multi"]["chunk0"]["slot_rel"].get("p90")], "price_ratio_at_chunk_p10_p50_p90": [v["multi"]["chunk0"]["price_ratio_at_chunk"].get("p10"), v["multi"]["chunk0"]["price_ratio_at_chunk"].get("p50"), v["multi"]["chunk0"]["price_ratio_at_chunk"].get("p90")], "R_hold_lt1_share": v["multi"]["R_hold_lt1_share_chunk0"]}, "multi_chunk_last": {"slot_rel_p10_p50_p90": [v["multi"]["last_chunk"]["slot_rel"].get("p10"), v["multi"]["last_chunk"]["slot_rel"].get("p50"), v["multi"]["last_chunk"]["slot_rel"].get("p90")], "completion_pct_p10_p50_p90": [v["multi"]["last_chunk"]["completion_pct"].get("p10"), v["multi"]["last_chunk"]["completion_pct"].get("p50"), v["multi"]["last_chunk"]["completion_pct"].get("p90")], "price_ratio_before_p10_p50_p90": [v["multi"]["last_chunk"]["price_ratio_before_chunk"].get("p10"), v["multi"]["last_chunk"]["price_ratio_before_chunk"].get("p50"), v["multi"]["last_chunk"]["price_ratio_before_chunk"].get("p90")]}} for b, v in C["exit_features"].items()},
  "R_hold_and_sell_pressure_verdict": {"confidence": "strong", "summary": "No R_hold decay, sell-pressure or curve-completion trigger exists: only 2.6% of chunks fire off-schedule and those segments show LESS preceding sell volume (1.27 vs 2.81 SOL); final chunks land at completion 2-42%. Exits are a slot schedule (T+0/1 quick chunk, T+5/6 dump or hold checkpoint, T+10/11 checkpoint, 8-slot TWAP) with price/flow checkpoints of 0.70-0.88 accuracy."},
  "stop_loss": {"exists": False, "note": "single full sells (590, -46 SOL) are T+5/6 follow-through timeouts at price p50 1.01x; multi-chunk finals fire on schedule down to 0.70x"},
  "timeout": X["timeout"],
  "close_account_policy": X["close_policy"],
  "sell_mechanics": X["sell_mechanics"],
  "post_exit_price_within_12_slots": C["post_exit_price_ratio"]
 },
 "stream_architecture_evidence": {
  "entries_require_pre_landing_visibility": {"confidence": "strong", "evidence": ["0x1c copies are sprayed before the whale's buy lands (guard X == whale pre-balance exactly in 681/685; 558 copies executed BEFORE the whale's buy and aborted with 2801) -> the bot sees tracked wallets' transactions before they execute", "slot-0 buys land 27-379 tx indices after the creator's buy within the same slot in 100% of covered cases", "0x0e deadline = decision slot + 1 and 80% land in the decision slot (bundle lane 94.5%)", "92% of entries land in the same slot as the last preceding trade (txi gap p50 64)"], "interpretation": "a pre-execution / pre-propagation transaction feed for tracked wallets (Helius Preconfirmations-class or a validator/relay pending-tx tap) plus direct-to-leader submission; processed-commitment gRPC alone would land one slot later"},
  "holding_phase": {"confidence": "strong", "evidence": ["chunk schedule with 8-slot gaps and T+5/T+10 checkpoints", "2.6% off-schedule chunks", "quick T+0 chunk is decided from same-slot post-entry buy flow >= 2.7 SOL or price >= 1.09x (acc 0.77)"], "interpretation": "a processed-commitment account stream on the bonding curve (LaserStream accountSubscribe on the BondingCurve account: reserves at offsets 8/16/24/32) is sufficient; no per-transaction decoding of third-party routers is needed; only the T+0 quick chunk benefits from sub-slot data"}
 },
 "copycat_defaults": {
  "note": "starting parameters for a Rust engine; keep what is proven, replace the do_not_rely items with your own policy",
  "entry": {"signal": "curated wallet list (dev wallets with repeat launches; whale wallets), pre-landing tx feed", "size_sol": {"slot0": 1.8, "cutin": 3.0}, "max_curve_real_sol_at_entry": 30, "skip_if_pre_entry_sell_volume_gt_buy_volume": True, "min_tokens_out_ratio": 0.89, "router_max_sol_cost_multiplier": 1.02},
  "landing": {"nonce_pool": 4, "direct_buy_priority_fee_ladder_lamports": {"1.2": 10500000, "1.8": 36000000, "3.0": 68500000, "4.2": 127500000, "6+": 115000000}, "router_bid_pct_of_size": {"1.2": 0.013, "1.8": 0.03, "3.0": 0.04, "6+": 0.17}, "tip_lamports": {"node1_like_relay_sell": 1000000, "relay_buy": 1100000, "jito_sell": 110000, "helius_dual_mode_sell": 200000, "multicast_copy": 1000000}, "cu_limits": {"direct_buy": 97290, "router_buy": 100990, "sell_multicast": 160000, "sell_nonce": 100000, "amm_buy": 138500}, "deadline_slots": {"router_buy": 1, "lighthouse": 8}, "sell_copies": 3},
  "exit": {"quick_chunk_pct": 35, "quick_trigger": "decide after the fill from same-slot post-entry flow: sell 35-40% if post-entry buy flow >= ~2.5 SOL or price >= ~1.1x (exact threshold is not stable; tune)", "checkpoint_T5_6": "if no quick chunk: sell 100% if price < ~1.14x entry or net flow since entry < ~2.5 SOL", "checkpoint_T10_11": "after a quick chunk: sell remainder if price < ~1.1x; else sell 60%, keep 5% moonbag and sell it at the next tick", "twap_existing_curves": "30% at T+10 then 17% every +8 slots from the previous landed chunk; skip a tick while price >= 1.1x previous chunk price or net buy flow since previous chunk > 0", "no_stop_loss": True, "no_R_hold_or_completion_trigger": True, "close_account_when": "keep == 0 (append Token.CloseAccount at custom_ix+1)"}
 }
}

# ---- verifier corrections (10 adversarial verifiers + critic, applied after the analysis agents' outputs) ----
bp["programs_and_accounts"]["custom_router_sibling_usdc_build"] = "GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU = the SAME compiled binary (byte-identical in every ELF section) deployed under a second program id / upgrade authority; used for 0x1f and USDC-quoted 0x09 sells. One program suffices for a copycat."
bp["programs_and_accounts"]["treasury_sweep_rule"] = "only 9Bhka… is balance-restoring: once the wallet exceeds ~96-100 SOL it receives (balance - 90 SOL) (35 sweeps, post p50 89.9998); GBXn…/3UEJ… receive small irregular amounts (p50 0.25-0.32 SOL, 36 SOL total). Sweep txs tip 100,000 lamports to Jito; the 100,000 node1 tips belong to standalone CloseAccount txs."
LE = bp["landing_engine"]
LE["routed_0x0e_bid"]["escalation_step"] = None
LE["routed_0x0e_bid"]["lanes"] = "two coexisting first-send lanes X and 1.01X (~50/50 per intent, lane constant within an intent, no retry escalation: only 2 same-mint retries in the window, ratio 1.0); base ladder rebased x0.9467 on day 2 (1.2 SOL 15.75M -> 14.91M, 1.8 SOL 54.0M -> 51.12M, 3.0 SOL 102.75M -> 97.27M) -> operator config, not a derived formula"
LE["routed_0x0e_bid"]["single_copy_single_channel"] = "739/739 intents = 1 copy: Jito tip 328, bundle carrier 185, Helius tip 167, other 26, no bid 29"
LE["tip_table_lamports"]["rule_11M"] = "node1 direct-buy tip = 11,000,000 (instead of 1,100,000) when the copy's priority fee is >= ~0.2 SOL: 100% at >= 200M lamports, 14% at 100-200M, 0% below 100M; a fee-tier rule in both engines, independent of buy size"
LE["tip_table_lamports"]["jito_outbid_claim"] = "REFUTED: large Engine-A tips ending in ...001 (31,050,001 x8, 32,000,001 x6, 60,001,201 x4) are constant ladder values with a '+1' marker; 0/92 have any competitor within 3 lamports on the same mint or in the same block"
LE["dynamic_scaling_verdict"]["summary"] = "Tips are FLAT per relay (1,000,000 node1 sells / 1,100,000 node1 buys; 110,000 Jito sells; 200,000 Helius dual-mode sells (70%) or 1,500,000; 1,000,000 per multicast copy). The only dynamic values are (a) the 0x0e bid (per-size ladder, two lanes X/1.01X, rises with curve SOL within a size, rebased once during the window) and (b) node1 buy tip 1.1M -> 11M when the copy's priority fee >= ~0.2 SOL. Priority fees on direct buys are a per-size ladder (engine B; 115M is a flat lane for >= 3 SOL, fees reach 6.94 SOL for 13.5 SOL buys) or lanes (engine A), NOT a function of pre-entry volume, competitor fees, or congestion. No competitor-outbid logic exists."
LE["priority_fee_model_direct_buys"]["B"]["priority_fee_ladder_lamports"]["lane_rule"] = "lane1 = lane0 * 1.01, chosen ~50/50 per intent at first send (not escalation); lane1 OK-rate not higher (1.2 SOL: 0.549 vs 0.602; 4.2 SOL: 0.208 vs 0.529); 115M is a flat lane for sizes >= 3 SOL, not a cap (6 SOL -> 664M/765M, 7 SOL -> 957M, 9.2 SOL -> 1.30B, 13.5 SOL -> 2.4B, max 6.94 SOL)"
LE["compute_unit_limits"]["determinant"] = "size class: direct buys 97,290 for sizes <= 3.0 SOL and 89,790 for >= 4.2 SOL (0/1,479 mints carry both); router 0x0e 100,990 / 94,490 by the same split; sells 160,000 multicast (2.7x consumption) / 100,000 nonce lane; the '~1.3x headroom' holds for buys only (0x0e 1.33x, direct 1.34x, AMM 1.53x)"
LE["relays"]["node1"]["identity"] = "shared multi-customer tx-landing service (6-7 distinct fee payers per tip account in the last 100 landed txs); the target sends ALL direct buys to node1CVxt only (2,803/2,803) and sells to 3 of the 4 accounts per intent"
LE["relays"]["jito"]["note"] = "losing copies never on-chain; the Jito copy of a sell wins because it is scheduled earlier in the block than the node1 copies (txi gap p50 160), but it is NOT at block top (Jito sell txi p50 548, buy p50 345)"
LE["bundle_mode"]["hypothesis"] = "REFUTED as a fee-priced atomic bundle stage: pair contiguous in 93.7% only (gaps 2-13 in 23/363), carrier fee does not buy block position (r = -0.011); it is a two-transaction submission (tip-less/fee-less trade + 304-CU carrier) accepted by a fixed 54-leader subset (the three largest leaders Fd7btgyS/HEL1USMZ/DRpbCBMx carried 393/414/303 target trades but 0 bundles); leader-side software unverifiable"
LE["bundle_mode"]["leader_aware_routing"]["verdict"] = "ROUTE-level preference only (router/bundle/Jito favoured on bundle-capable leaders, z = +15.6; Lighthouse multicast and 0x1c used less there); NOT copy-level withholding: direct-nonce copies still landed on those leaders via node1 130 / Helius 101 / Nozomi 100 / J4cL 97 times; mixed leaders (21/59) and winner alternations favour a two-lane race under one nonce"
LE["deadlines"]["0x0e"]["anchor"] = "deadline_slot = create/signal slot + 1 in 677/739 (91.6%, lane class 0x09) or + 8 in 59 (lane class 0x0b, Helius Sender tips); the two 0x0e entries at age 11/30 use observed slot + 1; 'landing + 0/+1' is the same rule seen from the landing side"
LE["deadlines"]["0x1c_and_lighthouse"] = "deadline = signal/send slot + 8; copies landing one slot late show +7"
LE["compute_budget_tail_tag"]["verified_semantics"] = "u32 id: groups every copy/route of one signal, reused across 1-6 mints; each 0x1c/0x22 whale maps to one id (75/75) but 19/40 ids cover 2-5 whales; 'attempt' byte = re-send round counter; 'lane'/'class' bytes are labels without a verified meaning (lane 16 also on nonce-lane buys). A copycat needs only distinct bytes per copy."
LE["fee_efficiency"]["intent_level_fill_rates"] = {"creation_intents": 0.67, "direct_nonce_buy_intents": 0.344, "router_0x0e_landed_copies_that_traded": round(717 / 739, 3), "router_0x0e_no_trade_token_not_initialized": 16, "x1c_intents": 0.064, "x22_intents": 0.0, "note": "nonce-lane losing copies never reach the chain, so per-landed-copy rates (99.2%) overstate what a copycat will see"}
EE = bp["entry_engine"]
EE["slot0_creation_snipe"]["dev_buy_is_not_a_gate"] = "launches attempted but never entered (690) have the same dev-buy distribution as entered ones (p50 3.0 vs 2.96 SOL; zero dev buy 15.7% vs 11.0%); 302 attempts targeted launches with zero dev buy; entered share falls with dev-buy size (62/81/76/66/61% for 0/(0,1)/[1,3)/[3,6)/>=6 SOL) = competition, not selection. The trigger is the create tx of a followed creator (77% of creation attempts are on creators launching >= 2 tokens in 48h)."
EE["slot0_creation_snipe"]["router_deadline"] = "create_slot + 1 (92%) or create_slot + 8 (Helius lane)"
EE["wallet_follow_cut_in"]["verifier_signal_coverage_603_true_cutins"] = {"any_listed_whale_buys_in_window": 0.637, "same_id_whale_buys_in_window": 0.614, "same_id_whale_buys_in_window_where_map_known": 0.81, "largest_trigger_buyer_is_listed_whale": 0.405, "note": "cut-ins aged >= 2 slots; the 195 slot+1 entries in the CUTIN bucket are creation snipes that lost the same-slot race"}
EE["wallet_follow_cut_in"]["backrun_lane"] = {"confidence": "proven", "rule": "'plain' direct buys (no nonce, no Lighthouse; 67/67 landed) land at trigger_txi + 1 (34/35 cut-ins) and dev-buy-tx + 1 (29/31 creation snipes); priority fee p50 480,000 lamports, tip 35,000,000 to Helius Sender (40) or bloXroute (16); this is a tipped backrun-bundle lane, distinct from the tip-less bundle mode"}
EE["wallet_follow_cut_in"]["re_entries"] = "179-195 re-buys after a full exit (p50 329-413 slots later, 1.46-1.49x first entry price) and ~30 add-ons are fresh triggers from a DIFFERENT followed wallet on the same mint (94% carry a different signal id); not price momentum"
EE["slippage_policy"]["verified_rule"] = {"creation": "min_tokens_out = tokens_out(reference_state, size) * (1 - s[id]); s is a per-signal-id constant (within-id spread ~0.02 vs 0.22 across ids; s_fresh p50 0.39 vs the 30-SOL fresh curve); some ids use an absolute floor ~8.1e12 tokens", "cut_in": "min_tokens_out ~ 0.90 x tokens_out(state at end of previous slot + own size), IQR 0.05-0.14 (not a fixed percentage)", "fail_rate_6042_direct_copies_by_size": {"1.2": 0.29, "1.8": 0.35, "2.0": 0.42, "2.5": 0.62, "3.0": 0.62, "3.5": 0.80, "4.0": 0.86, "4.3": 0.91, "4.5": 0.93}, "failure_handling": "abandon the mint in 55% of cases; retries are fresh triggers p50 75 slots later with recomputed size (89%) and lower min_out (0.76x); a failed creation snipe is never retried as a creation snipe"}
EE["route_selection"]["leader_dependence_verdict"] = "the winning lane (router via Jito/Helius/bundle vs direct via node1) correlates with the leader through relay connectivity; a leader lookup table cannot be distinguished from a two-lane race under one nonce and the race fits better (21/59 leaders mixed, 125 winner alternations). Copycat: multicast both lanes under one nonce."
bp["verifier_corrections_log"] = [
 "R17 GsaJ3 is the same binary, not a rebuild", "R13 CloseAccount appended iff keep==0 AND nonce-lane entry; other entries use the standalone close sweep", "R16 '1.3x CU headroom' holds for buys only; sells 2.7x", "R12 tail bytes: id->whale not unique (19/40 ids cover 2-5 whales); lane/class semantics unverified",
 "L2 115M is a lane not a cap; x1.01 = coexisting lane, not escalation", "L3 bid = one value per intent; base rebased x0.9467 on day 2", "L5 no competitor-outbid tips; 11M node1 tip = priority-fee tier >= 0.2 SOL, not size", "L12 node1 is a shared service; Jito copies are scheduled earlier but mid-block", "L13 fee-priced bundle stage refuted", "L14 only 9Bhka restores 90 SOL; sweeps tip Jito", "L4 leader awareness is route-level only",
 "E3 dev buy is not a gate", "E6 6042 rates like-for-like: creation sizes 37%, 3.0 SOL 62%, cut-in sizes 76%", "E9 0x0e deadline = create slot + 1 (92%) / + 8 (Helius lane)", "E10 leader-decided routing not supported; race fits", "E11 plain buys = tipped backrun lane at trigger_txi+1 (34/35, 29/31)", "E12 0x1c deadline = signal slot + 8; X = whale pre-balance", "E13 creation min_out = per-id constant slippage", "E15 re-entries = different signal wallet", "E17 latency: p05 gap 3 (cut-in nonce lane) / 17 (slot-0); inference not proof", "E18 cut-in engine IS wallet-following (61-64% same-id whale in window)",
 "X4 TWAP ticks chained from previous landed chunk with a momentum-hold skip (57.7% skip at >= 1.1x)", "X8 T+10 hold rule fails cross-validation; T+5 dump rule robust", "X13 nonce-path sell tips 1.5M/110k/200k, not 1.0M", "X16 35% vs 40% = per-profile constant tied to the sell fee tier", "X7 TWAP entries are old tokens (p50 333 slots after create), AMM entries only half TWAP",
 "C5 F7hM 60-slot expiry is client config (u16 @0x19 = 59)", "C6 copier fills are pullback buys after a tracked wallet sells >= 3 SOL, not dips below the target's entry", "C7 copier tip paths are campaign phases (hunting vs position mode)", "C11 copier fills absorb only 3-22% of the target's first chunk", "C3 tracked set = target + creator (when dev buy > 0.9 SOL) + 1-3 create-slot buyers"
]
bp["_meta"]["critic_open_gaps"] = ["no slot-congestion regression (only hour-of-day and competitor-fee tests)", "no continuous cross-slot competitor p50/p75/p99 table (entry-slot medians only)", "no virtual-reserve-shift table per bucket", "USDC-curve rules unanswerable (1 mint)", "origin of the follow list unknown; per-wallet config table (size, slippage, ladder) not derived", "pre-landing feed vendor unidentifiable from chain data", "nonce-lane fan-out unobservable (losers rejected pre-execution)"]

def clean(o):
    if isinstance(o, float):
        return round(o, 6)
    if isinstance(o, dict):
        return {str(k): clean(v) for k, v in o.items()}
    if isinstance(o, list):
        return [clean(v) for v in o]
    return o

out = clean(bp)
json.dump(out, open("/home/mdghlas/hft_system_decoded/math_engine_blueprint.json", "w"), indent=1)
print("written", len(json.dumps(out)), "chars")
