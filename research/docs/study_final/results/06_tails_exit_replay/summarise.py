#!/usr/bin/env python3
"""Plain-language summary of tails_replay_result.json: per universe x lane x size, the base tie set (families that
cannot be separated from the leader at 2 clustered SE), the flip and the leader, and what each skip arm adds on the
leader family. Views: all tails-era rows, second half, pre-v1. Written as RESULT.md."""
import json, os
D = os.path.dirname(os.path.abspath(__file__)); o = json.load(open(os.path.join(D, "tails_replay_result.json")))
def pm(m, se): return f"{m:+.4f} ± {se or 0:.4f}"
lines = ["# Tails exit replay (section 1a/1b) — summary\n",
         f"Rows: {o['n_joined']:,} follow-list or registered-before-median triggers with a 90-slot tail (age-0 lane-W rows excluded: {o['counts']['age0_skipped']:,}). "
         "Entry = our fill at position 1 right behind the trigger, priced through the curve, 1.25% fee each side, study tips. P&L per SOL. "
         "'deployed' = the stop's follow list (chosen on these same days — flattered by circularity); 'split' = wallets/creators registered before the median slot, judged only after it (honest). "
         "SE two-way clustered (coin × wallet/creator). Tie set = families within 2 SE of the leader on the same rows. Every table in RESULT_TABLES.md.\n"]
for key in sorted(o["base_tie_sets"]):
    if key.count("|") != 2: continue
    u, lane, size = key.split("|"); ts = o["base_tie_sets"][key]; lead = ts["leader"]
    lines.append(f"## {u} · lane {lane} · {size} SOL\n")
    a = ts["arms"]; lines.append(f"Base tie set: **{', '.join(ts['tie_set'])}** (leader {lead}). ")
    lines.append(f"flip {a['flip']['mean']:+.4f}; leader {a[lead]['mean']:+.4f}; flip − leader {-a['flip']['diff_to_leader']:+.4f} ± {a['flip']['se']:.4f} (discordant {a['flip'].get('discordant')}).\n")
    lines.append("| family | mean/SOL | diff to leader ± SE | tied |\n|---|---|---|---|")
    for fam, d in sorted(a.items(), key=lambda kv: -kv[1]["mean"]):
        lines.append(f"| {fam} | {d['mean']:+.4f} | {-d['diff_to_leader']:+.4f} ± {d['se']:.4f} | {'yes' if d['tied'] else ''} |")
    lines.append("")
    # skip arms on the leader and on flip/hold5, three views
    for fam in (lead, "flip", "hold5", "twap"):
        ck = f"{u}|{lane}|{size}|{fam}"; c = o["cells"].get(ck)
        if not c: continue
        for view in ("all", "second_half", "pre_v1"):
            v = c.get(view)
            if not v: continue
            arms = v["arms"]; parts = [f"{a2}: {pm(d['diff'], d['se'])}{' (prov)' if d['provisional'] else ''} disc {d['discordant']}" for a2, d in arms.items() if a2 in ("base_protect", "skip_price_only", "skip_all_slot", "skip_all_slot_cap1", "skip_net_slot")]
            lines.append(f"- {fam}, {view}: n {v['n']}, coins {v['mints']}, base {pm(v['base']['mean'], v['base']['se'])} win {v['base']['win']:.2f}; overlays: " + "; ".join(parts))
        sh = c["shares"]; lines.append(f"  censored at 90 / overlay fired: " + ", ".join(f"{a2} {x['censored']:.2f}/{x['fired']:.2f}" for a2, x in sh.items() if a2 in ("base", "skip_all_slot", "skip_all_slot_cap1")))
    lines.append("")
open(os.path.join(D, "RESULT.md"), "w").write("\n".join(lines)); print("\n".join(lines)[:6000])
