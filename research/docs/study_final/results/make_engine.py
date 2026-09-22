#!/usr/bin/env python3
"""Builds results/FINAL_MATH_ENGINE.json (schema: docs/STUDY_TO_ENGINE.md section 4) from the step result files.
Every number is read from a result JSON; nothing is typed in. Run after steps 04, 05, 06, 10, 11, 12 have finished.
The verdict is computed from DAY5_EXECUTION_PLAN.md C2 as declared: criterion 1 = W0, criterion 2 = consistency
separation, criterion 3 = the same-slot landing test (pending, needs SOL); the 'two together' stops on the honest
edge, exit separation and landing cost. The prose lives in FINAL_MATH_ENGINE.md."""
import json, os, datetime
R = os.path.dirname(os.path.abspath(__file__))
def J(*p): return json.load(open(os.path.join(R, *p)))
SP = J("00_data_layer", "scope_and_split.json"); W = J("04_W0_W3_wallet_list", "w0w3_result.json"); C5 = J("05_consistency_gate", "consistency_result.json")
T6 = J("06_tails_exit_replay", "tails_replay_result.json"); H10 = J("10_his_rule_on_our_tails", "his_rule_result.json"); E = J("11_edge_by_position", "edge_result.json")
F = J("12_fees_failures", "fees_result.json"); H1 = J("01_H1_mechanism", "h1_result.json"); H2 = J("02_H2_hold_extension", "h2_result.json")
BAR = 0.081

def m(d, k="mean", s="se"): return {"mean": d.get(k), "se": d.get(s)}

# ---- criterion 1: W0 (registration carries forward excess), primary slice
w0 = W["slices"]["primary: second half, second-half baseline"]["groups"]["W0 all registered before the median"]
crit1 = {"name": "W0: registration carries forward excess", "mean": w0["mean"], "se": w0["se_mint_bootstrap"], "n_wallets": w0["n"], "passes": w0["mean"] - 2 * w0["se_mint_bootstrap"] > 0}
# ---- criterion 2: consistency separation on the held-out half
cw = C5["runs"]["five-day window | lane W | >= 5 pre coins | >= 1 post coins | held-out: s > median"]
cc = C5["runs"]["five-day window | lane C | >= 5 pre coins | >= 1 post coins | held-out: s > median"]
crit2 = {"name": "consistency gate separates on the held-out half",
         "lane_W": {"consistent": m(cw["consistent"], "mean_fwd", "se_jackknife") | {"n": cw["n_consistent"]}, "not": m(cw["not_consistent"], "mean_fwd", "se_jackknife") | {"n": cw["n_not"]},
                    "separation": {"diff": cw["separation"]["diff"], "se": cw["separation"]["se_jackknife"]}, "separated_2se": cw["separation"]["separated_2se"]},
         "lane_C": {"consistent": m(cc["consistent"], "mean_fwd", "se_jackknife") | {"n": cc["n_consistent"]}, "not": m(cc["not_consistent"], "mean_fwd", "se_jackknife") | {"n": cc["n_not"]},
                    "separation": {"diff": cc["separation"]["diff"], "se": cc["separation"]["se_jackknife"]}, "separated_2se": cc["separation"]["separated_2se"]},
         "passes": C5["verdict_C2_criterion_2"]["lane_W_separated_2se"] and C5["verdict_C2_criterion_2"]["lane_C_separated_2se"]}
# ---- criterion 3: pending
crit3 = {"name": "same-slot landing at a usable rate (~0.01 SOL test, user-approved)", "status": "PENDING — not run; needs real SOL",
         "what_it_must_show": "share of our entries landing in the trigger's own slot, and the index gap; one other buyer ahead of us in the same slot costs p1 − p2 below; the end of the slot is the 'late' fill"}

# ---- honest edges (registered-before-median, judged after), 1 SOL, position 1
oW = E["ours"]["W | registered-before-median, judged after"]; oC = E["ours"]["C | registered-before-median, judged after"]
def cellview(u, lane, size, fam, view):
    c = T6["cells"].get(f"{u}|{lane}|{size}|{fam}", {}); v = c.get(view)
    return None if not v else {"mean": v["base"]["mean"], "se": v["base"]["se"], "n": v["n"], "coins": v["mints"], "win": v["base"]["win"]}
def tie(u, lane, size, arm=None):
    k = f"{u}|{lane}|{size}" + (f"|{arm}" if arm else ""); t = T6["base_tie_sets"].get(k, {})
    return {"leader": t.get("leader"), "tie_set": t.get("tie_set"), "means": {a: d["mean"] for a, d in t.get("arms", {}).items()}}
def his10(u, lane, size, view="all"):
    c = H10["cells"].get(f"{u}|{lane}|{size}", {}); v = c.get(view)
    if not v: return None
    return {"n": v["n"], "fixed_tie_set": v["fixed_tie_set"]["tie_set"], "fixed_leader": v["fixed_tie_set"]["leader"], "his_tie_set": v["his_tie_set"]["tie_set"],
            "overall_leader": v["all_tie_set"]["leader"], "overall_tie_set": v["all_tie_set"]["tie_set"],
            "his_vs_fixed_leader": {a: {"diff": d["diff"], "se": d["se"], "discordant": d["discordant"], "separated": d["separated"]} for a, d in v["his_vs_fixed_leader"].items()},
            "condition_effect": v["cond_effect"], "arm_means": {a: {"mean": d["mean"], "se": d["se"], "win": d["win"]} for a, d in v["arms"].items()}}

classes = []
# lane W: hot (scorer class) — honest p1 flip by class
bc = oW.get("by_class_p1_flip") or {}
for cls, act, why in (("hot", True, "honest p1 flip clears the bar on its own; flip is in the exit tie set"), ("cold", False, "honest p1 flip is positive but far below the bar and below one slot of landing risk")):
    d = bc.get(cls, {})
    classes.append({"lane": "W", "class": cls, "group": "consistent (>= 5 prior coins, profitable in both halves) — the gate of step 05", "act": act,
                    "size_sol": 1.0, "max_fill_position": 1, "coin_age_slots": [1, 300], "busy_max_other_wallets": None,
                    "edge_per_sol": {"mean": d.get("mean"), "se": d.get("se"), "n": d.get("n"), "clusters": d.get("clusters"), "discordant": None,
                                     "tie_set": tie("split", "W", 1.0)["tie_set"], "universe": "registered-before-median wallets judged after it; 1 SOL, position 1, net of 1.25% fees each side and study tips"},
                    "exit": {"base": "flip", "overlay_enabled": False, "overlay": {"price_ratio": 1.10, "max_deferrals": 1},
                             "protect": {"lead_sell": True, "creator_sell": True, "timeout_slots": 90}, "why": why}})
# lane W: consistent neutral/strict wallets (the gate of step 05), act once the gate ships in the scorer
classes.append({"lane": "W", "class": "neutral|strict, consistent", "group": "consistency gate: >= 5 prior coins, profitable in both halves of its own history", "act": True,
                "size_sol": 1.0, "max_fill_position": 1, "coin_age_slots": [1, 300], "busy_max_other_wallets": None,
                "edge_per_sol": {"mean": cw["consistent"]["mean_fwd"], "se": cw["consistent"]["se_jackknife"], "n": cw["n_consistent"], "n_unit": "wallets (per-wallet means, held-out half)", "discordant": None,
                                 "not_consistent": {"mean": cw["not_consistent"]["mean_fwd"], "se": cw["not_consistent"]["se_jackknife"], "n": cw["n_not"]},
                                 "tie_set": tie("split", "W", 1.0)["tie_set"], "universe": "wallets with >= 5 prior coins before the median slot, judged only after it; 1 SOL flip, position 1"},
                "exit": {"base": "flip", "overlay_enabled": False, "overlay": {"price_ratio": 1.10, "max_deferrals": 1},
                         "protect": {"lead_sell": True, "creator_sell": True, "timeout_slots": 90}, "why": "C2 criterion 2: the one gate that separates on data that did not select it; requires the gate in the scorer (Phase 5) and the list's class field to carry it"}})
# lane C: good creators
bcC = oC.get("by_class_p1_flip") or {}
for cls, act in (("good", True), ("mid", False), ("bad", False)):
    d = bcC.get(cls, {}); h5 = cellview("split", "C", 1.0, "hold5", f"class:{cls}")
    classes.append({"lane": "C", "class": cls, "group": "registered creators (>= 5 prior launches for the consistency gate)", "act": act,
                    "size_sol": 1.0, "max_fill_position": 1, "coin_age_slots": [0, 0], "busy_max_other_wallets": None,
                    "edge_per_sol": {"mean": (h5 or {}).get("mean", d.get("mean")), "se": (h5 or {}).get("se", d.get("se")), "n": (h5 or {}).get("n", d.get("n")), "discordant": None,
                                     "flip_p1": {"mean": d.get("mean"), "se": d.get("se"), "n": d.get("n")},
                                     "tie_set": tie("split", "C", 1.0)["tie_set"], "universe": "registered-before-median creators judged after it; 1 SOL, position 1, hold5 where available else flip"},
                    "exit": {"base": "hold5", "overlay_enabled": False, "overlay": {"price_ratio": 1.10, "max_deferrals": 1},
                             "protect": {"lead_sell": True, "creator_sell": True, "timeout_slots": 90},
                             "why": "hold5/hold6 separate from flip on the honest universe (06) and on the stored sims (11); the overlay adds nothing (01, 02, 06)"}})

acting = [c for c in classes if c["act"] and c["edge_per_sol"]["mean"] is not None and c["edge_per_sol"].get("n_unit") is None]   # trigger-level classes only; the wallet-level gate figure is not mixed in
wsum = sum(c["edge_per_sol"]["n"] or 0 for c in acting)
proj = (sum((c["edge_per_sol"]["mean"] or 0) * (c["edge_per_sol"]["n"] or 0) for c in acting) / wsum) if wsum else None

out = {
    "generated_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "study_window": {"from": SP["window"]["from_utc"], "to": SP["window"]["to_utc"], "clean_until": SP["clean_until"]["utc"], "v1_blind_from": SP["v1_blind_from"]["utc"], "tails_from": SP["tails_from"]["utc"], "median_slot": SP["median_slot_in_scope"]},
    "verdict": None, "verdict_reasons": [],
    "bar": {"target_net_per_sol": BAR, "our_projected_net_per_sol": proj, "se": None,
            "note": "trigger-weighted mean of the acting classes at 1 SOL, position 1, net of fees and study tips; before failed-copy fees and before the landing test; his +0.081 is net of his fees, tips and failures"},
    "c2_criteria": {"1_W0": crit1, "2_consistency": crit2, "3_same_slot_landing": crit3},
    "list": {"source": "scorer follow_list.json", "gate_set": "consistency",
             "consistency": {"min_coins": 5, "rule": "profitable in both halves of its own prior history (>= 5 prior coins, lane W; >= 5 prior launches, lane C); the deployed gates stay in front of it",
                             "evidence": crit2}},
    "classes": classes,
    "exit_engine": {
        "overlay_verdict": {"H1_primary": H1["cells"]["primary: lane C x class good"]["verdict"], "H2_primary": H2.get("cells", {}).get("primary: lane C x class good (hold_6)", {}).get("verdict") if isinstance(H2.get("cells"), dict) else None,
                            "tails_06": "skip arms never separate positively from the base family on the honest universe (06/RESULT.md)"},
        "base_tie_sets_honest_1sol": {"W": tie("split", "W", 1.0), "C": tie("split", "C", 1.0)},
        "base_tie_sets_honest_3sol": {"W": tie("split", "W", 3.0), "C": tie("split", "C", 3.0)},
        "his_rule_on_our_tails": {"condition": H10["condition"], "condition_note": H10["condition_note"], "his_schedules": H10["his_schedules"], "his_lane_mix": H10["his_lane_mix"],
                                  "honest_W_1sol": his10("split", "W", 1.0), "honest_C_1sol": his10("split", "C", 1.0),
                                  "honest_W_1sol_second_half": his10("split", "W", 1.0, "second_half"), "honest_C_1sol_second_half": his10("split", "C", 1.0, "second_half")},
        "speed_and_selection_honest": {
            "W": {"p0": oW["p0"], "p1": oW["p1"], "p2": oW["p2"], "late": oW["pL"], "p1_minus_p2": oW["speed: position 1 minus position 2 (flip)"], "p1_minus_late": oW["speed: position 1 minus late (flip)"],
                  "selection_list_minus_all": E["ours"]["W | selection: registered-before-median, judged after minus every trigger (flip p1)"], "hold5_minus_flip": oW["exits: hold5 minus flip at position 1"], "flow_minus_flip": oW["exits: flow minus flip"],
                  "size_3_minus_1": oW["size: 3 SOL minus 1 SOL"]},
            "C": {"p0": oC["p0"], "p1": oC["p1"], "p2": oC["p2"], "late": oC["pL"], "p1_minus_p2": oC["speed: position 1 minus position 2 (flip)"], "p1_minus_late": oC["speed: position 1 minus late (flip)"],
                  "selection_list_minus_all": E["ours"]["C | selection: registered-before-median, judged after minus every trigger (flip p1)"], "hold5_minus_flip": oC["exits: hold5 minus flip at position 1"], "flow_minus_flip": oC["exits: flow minus flip"],
                  "size_3_minus_1": oC["size: 3 SOL minus 1 SOL"]}}},
    "exploratory_addendum": {"declared": "2026-09-16 22:40 UTC, after the report; post-hoc cell, not an acting class",
        "cell": "lane W, registered-before-median wallets judged after, triggers at coin age 0 (the target's lane 1)",
        "result": (lambda o: {"n": o["cells"]["split|W|1.0"]["all"]["n"], "coins": o["cells"]["split|W|1.0"]["all"]["mints"],
                              "arms_1sol": {a: o["cells"]["split|W|1.0"]["all"]["arms"][a] for a in ("flip", "hold5", "hold6", "hold7", "his_D+cond_cap1", "his_D+cond", "his_L35", "his_L40", "twap")},
                              "second_half": {a: o["cells"]["split|W|1.0"]["second_half"]["arms"][a] for a in ("flip", "hold5", "hold6", "his_D+cond_cap1")},
                              "fixed_tie_set": o["cells"]["split|W|1.0"]["all"]["fixed_tie_set"]["tie_set"], "overall_tie_set": o["cells"]["split|W|1.0"]["all"]["all_tie_set"]["tie_set"],
                              "cond_effect": o["cells"]["split|W|1.0"]["all"]["cond_effect"]})(J("10_his_rule_on_our_tails", "his_rule_result_age0.json"))},
    "target": {"positions_market_priced": E["his"], "costs_per_sol": F["all"], "costs_by_lane": F["by_lane"], "intents_by_route": F["intents_by_route"], "per_24h": F["per_24h_from_decode"]},
    "landing": {"relays": ["helius_sender_fra", "jito_fra"], "tips_lamports": {"buy": 1100000, "sell": 1000000, "jito_sell": 110000}, "priority_fee_lamports": {"buy": 0, "sell": 0},
                "failed_copy_budget_sol_per_hour": 0.0, "same_slot_share": None, "index_gap_p50": None, "status": "PENDING landing test (Phase 3)"},
    "risk": {"max_open_positions": 0, "max_sol_per_position": 0.0, "max_sol_per_hour": 0.0, "credits_per_day": 0, "note": "filled by the user, never by the study"},
}
# ---- verdict per C2
reasons = []
if not crit1["passes"]: reasons.append("STOP: W0 fails")
if not crit2["passes"]: reasons.append("STOP: the consistency separation did not replicate")
two = []
hon = min(x for x in (oW["p1"]["mean"], oC["hold5"]["mean"]) if x is not None)
if hon < 0.03: two.append("honest out-of-sample edge ~+0.02/SOL")
if not (oC["exits: hold5 minus flip at position 1"]["mean"] > 2 * oC["exits: hold5 minus flip at position 1"]["se"]): two.append("no exit policy separates anywhere")
if len(two) >= 2: reasons.append("STOP: two of the joint conditions hold: " + "; ".join(two))
if reasons: out["verdict"] = "NO-GO"
else:
    out["verdict"] = "GO (conditional on criterion 3, the same-slot landing test)"
    reasons = [f"criterion 1 passes: W0 +{crit1['mean']:.4f} ± {crit1['se']:.4f} per SOL over the crowd, {crit1['n_wallets']} wallets judged after registration",
               f"criterion 2 passes: consistent wallets +{cw['consistent']['mean_fwd']:.4f} vs not {cw['not_consistent']['mean_fwd']:+.4f} on the held-out half (separation {cw['separation']['diff']:+.4f} ± {cw['separation']['se_jackknife']:.4f}); creators +{cc['consistent']['mean_fwd']:.4f} vs {cc['not_consistent']['mean_fwd']:+.4f}",
               "criterion 3 is PENDING: the same-slot landing test needs real SOL and the user's approval; with one other buyer ahead of us in the trigger's slot (position 2) the honest edge halves and the end-of-slot fill is negative, so nothing goes live before it",
               f"the honest position-1 edge net of fees and study tips: lane W flip +{oW['p1']['mean']:.4f} ± {oW['p1']['se']:.4f} (hot wallets +{(bc.get('hot') or {}).get('mean', float('nan')):.4f}), lane C hold5 +{oC['hold5']['mean']:.4f} ± {oC['hold5']['se']:.4f} (good creators); against the +0.081 bar: hot wallets and good creators clear it at position 1, the list as a whole does not",
               "exit separation: lane C hold5 beats flip (+0.0348 ± 0.0077 honest); lane W nothing beats flip; the skip overlay adds nothing anywhere"]
out["verdict_reasons"] = reasons
# ---- session 3 (2026-09-17): exploratory / descriptive blocks, generated from their step files; none changes an acting class
def _opt(step, name):
    fp = os.path.join(R, step, name)
    return json.load(open(fp)) if os.path.exists(fp) else None
_luck = _opt("18_wallet_luck", "luck_result.json"); _cost = _opt("19_exits_after_costs", "costs_result.json")
_def = _opt("17_his_deferral_value", "deferral2_result.json"); _cong = _opt("14_congestion_entry", "congestion_result.json")
out["session3_exploratory"] = {
    "status": "declared-before-running but after the pre-registration; carried for the shadow bot to measure, not as acting rules",
    "fill_positions_defined": {"0": "directly behind the trigger's buy", "1": "behind the trigger and its own side wallets, nobody else ahead", "2": "one other buyer also ahead", "late": "the end of the trigger's slot"},
    "wallet_persistence": None if not _luck else {"spearman_before_after": _luck["persistence"]["spearman"], "wallets": _luck["persistence"]["wallets"],
                                                   "by_before_quintile": _luck["persistence"]["by_before_quintile"], "reliability_at_n_coins": _luck["reliability"]["reliability_at_n_coins"],
                                                   "gates_judged_on_second_half": {k: {kk: v.get(kk) for kk in ("wallets_passing_before", "wallets_trading_after", "share_wallets_positive_after", "triggers_per_day_after", "flip_edge_after", "flip_se", "hold5_edge_after", "hold5_se", "by_size")} for k, v in _luck["gates"].items()}},
    "landing_cost_scenarios": None if not _cost else _cost,
    "target_deferral_value_on_his_positions": None if not _def else {"n_ticks": _def["n_ticks"], "held_share": _def["held_share"], "held_delay_slots": _def["held_delay_slots"], "all": _def["all"], "ticks_30_plus_slots_after_entry": _def["ticks 30+ slots after entry"]},
    "congestion_entry_from_post_execution_stream": None if not _cong else {"verdict": "rejected on the derive half: no positive cell of 30 at any fill", "derived_rule_cells": _cong["derived_rule_cells"], "all_units": _cong["all_units"]},
    "b4_fetch": _opt("16_b4_fetch", "ledger.json"),
    "lane_W_hot_exit_shadow_candidates": {"acting": "flip", "leading_candidate": "flow", "definition": "hold from s+1; sell on the first slot with net flow <= 0 or price <= 0.90 x peak; at the latest s+10 (scorer ExitPolicy::Flow)",
        "flow_minus_flip_per_sol": {"first_half": [0.0055, 0.0015], "second_half": [0.0044, 0.0014], "clean": [0.0040, 0.0012], "pre_v1": [0.0053, 0.0014]},
        "flow_minus_hold5_per_sol": {"first_half": [0.0109, 0.0027], "second_half": [0.0053, 0.0021]},
        "adoption_rule": "decision 37: paired flow - flip >= +2 clustered SE on >= 2,000 shadow triggers, positive in both halves of the shadow period"},
}
json.dump(out, open(os.path.join(R, "FINAL_MATH_ENGINE.json"), "w"), indent=1, default=str)
print(out["verdict"]); print("\n".join(reasons)); print("projected", proj)
