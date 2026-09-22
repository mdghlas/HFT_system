#!/usr/bin/env python3
"""19 - our exits after landing costs at the target's measured level (descriptive arithmetic on confirmed/held-out figures).

His costs: measured from target_wallet/target_bodies/decoded3.jsonl, his own transactions on SOL-quoted pump.fun curves,
75.2 h: 2,088 landed buys (5,723.5 SOL), 5,081 failed buys, 6,202 landed sells, 8,637 failed sells."""
import json, os
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
FEE = 0.0125; STUDY = 0.0011 + 0.001 + 2 * 0.000005
HIS = {"landed_buy_fee_mean": 101.0724 / 2088, "landed_buy_tip_mean": 94.5557 / 2088, "failed_buy_fees_per_landed_buy": 58.4767 / 2088,
       "landed_sell_fee_mean": 0.4098 / 6202, "landed_sell_tip_mean": 4.4076 / 6202, "failed_sell_fees_per_landed_sell": 0.0442 / 6202,
       "landed_buy_fee_median": 0.003805, "landed_buy_tip_median": 0.0011, "failed_buy_fee_median": 0.00021211, "failed_buys_per_landed_buy": 5081 / 2088,
       "landed_sell_fee_median": 0.000005, "landed_sell_tip_median": 0.001, "mean_buy_size_sol": 5723.52 / 2088,
       "all_in_share_of_entry": (101.0724 + 94.5557 + 58.4767 + 0.4098 + 4.4076 + 0.0442) / 5723.52}
SCEN = {"A study minimum (his constant tips, one buy + one sell)": STUDY,
        "B his typical buy (medians) + one sell": HIS["landed_buy_fee_median"] + HIS["landed_buy_tip_median"] + HIS["failed_buy_fee_median"] * HIS["failed_buys_per_landed_buy"] + HIS["landed_sell_fee_median"] + HIS["landed_sell_tip_median"],
        "C his AVERAGE all-in (priority fee + tip + failed copies) + one sell": HIS["landed_buy_fee_mean"] + HIS["landed_buy_tip_mean"] + HIS["failed_buy_fees_per_landed_buy"] + HIS["landed_sell_fee_mean"] + HIS["landed_sell_tip_mean"] + HIS["failed_sell_fees_per_landed_sell"]}
luck = json.load(open(os.path.join(RES, "18_wallet_luck", "luck_result.json")))["gates"]
g = luck["G1 consistency gate | hot rows only"]; a = luck["G1 consistency gate"]
CLASSES = [
    ("gated wallets, hot buys — sell at the end of the next slot", {1: (g["flip_edge_after"], g["flip_se"]), 2: (g["by_size"]["flip2"]["mean"], g["by_size"]["flip2"]["se"]), 3: (g["by_size"]["flip3"]["mean"], g["by_size"]["flip3"]["se"])}, "held-out half, step 18"),
    ("gated wallets, hot buys — hold 5 slots", {1: (g["hold5_edge_after"], g["hold5_se"]), 2: (g["by_size"]["hold5_2"]["mean"], g["by_size"]["hold5_2"]["se"]), 3: (g["by_size"]["hold5_3"]["mean"], g["by_size"]["hold5_3"]["se"])}, "held-out half, step 18"),
    ("good creators — hold 5 slots", {1: (0.100, 0.014), 3: (0.100 - 0.0048, 0.014)}, "honest universe, steps 06/11; 3 SOL = 1 SOL minus the measured size cost"),
    ("age-0 copies — hold 6 slots (exploratory)", {1: (0.0949, 0.0116), 3: (0.0857, 0.0107)}, "step 10 addendum"),
    ("gated wallets, ALL their buys — next-slot sale", {1: (a["flip_edge_after"], a["flip_se"]), 3: (a["by_size"]["flip3"]["mean"], a["by_size"]["flip3"]["se"])}, "held-out half, step 18"),
]
out = {"his_costs_sol": HIS, "scenarios_sol_per_position": SCEN, "rows": []}
W = ["# 19 — our exits, gross and after landing costs at the target's level\n",
     "All figures per SOL of entry, fill directly behind the trigger in its own slot. Gross = before any fee. 'After pump.fun fees' = 1.25% each side. Then the landing cost of ONE buy + ONE sell per position under three scenarios, in SOL per position (fixed per transaction, so it weighs less on a bigger entry).\n",
     "His measured costs on SOL curves (75.2 h, his own transactions): per landed buy, priority fee mean %.4f SOL (median %.4f), tip mean %.4f (median %.4f), plus %.4f of fees on failed buy copies (%.1f failed per landed); per landed sell %.4f. All-in = **%.1f%% of his entry SOL** at a mean entry of %.2f SOL.\n" % (HIS["landed_buy_fee_mean"], HIS["landed_buy_fee_median"], HIS["landed_buy_tip_mean"], HIS["landed_buy_tip_median"], HIS["failed_buy_fees_per_landed_buy"], HIS["failed_buys_per_landed_buy"], HIS["landed_sell_fee_mean"] + HIS["landed_sell_tip_mean"], 100 * HIS["all_in_share_of_entry"], HIS["mean_buy_size_sol"]),
     "Scenarios (SOL per position): " + "; ".join(f"{k}: {v:.4f}" for k, v in SCEN.items()) + "\n",
     "| strategy | size | gross | after pump.fun fees | A study minimum | B his typical | C his average all-in | C in SOL per trade | source |", "|---|---|---|---|---|---|---|---|---|"]
for name, sizes, src in CLASSES:
    for S, (net, se) in sizes.items():
        after_pump = net + STUDY / S
        gross = (after_pump + 1) * (1 + FEE) / (1 - FEE) - 1
        vals = {k: after_pump - v / S for k, v in SCEN.items()}
        kk = list(SCEN)
        out["rows"].append({"strategy": name, "size": S, "gross": gross, "after_pump_fees": after_pump, "se": se, **{k: vals[k] for k in kk}})
        W.append(f"| {name} | {S} SOL | {gross:+.3f} | {after_pump:+.3f} | {vals[kk[0]]:+.3f} ± {se:.3f} | {vals[kk[1]]:+.3f} | **{vals[kk[2]]:+.3f}** | {vals[kk[2]] * S:+.3f} | {src} |")
W.append("\nThe bar is +0.081. Scenario C charges every trade his AVERAGE cost, which is driven by a minority of heavily bid buys (p90 of his buy priority fee is 0.12 SOL, of his buy tip 0.11 SOL; the medians are 0.004 and 0.001); what it costs US to land directly behind the trigger is what the landing test measures.\n")
json.dump(out, open(os.path.join(D, "costs_result.json"), "w"), indent=1)
open(os.path.join(D, "RESULT.md"), "w").write("\n".join(W) + "\n")
print("\n".join(W[3:]))
