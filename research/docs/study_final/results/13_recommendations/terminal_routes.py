#!/usr/bin/env python3
"""C.3: where the follow-list wallets route their trades, from the rows' trigger_route field (present on
v4/v5 rows) and the instruction stack height. Per wallet and pooled, deployed follow list at the stop and
the registered-before-median universe; lane C creators' launches and their dev buys likewise."""
import gzip, csv, json, os, sys, collections
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); DL = os.path.join(RES, "00_data_layer")
csv.field_size_limit(1 << 26)
UNI = json.load(open(os.path.join(DL, "universe.json"))); SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]; MED = SP["median_slot_in_scope"]
FLW = set(UNI["follow_list"]["wallets"]); FLC = set(UNI["follow_list"]["creators"])
first = UNI["first_registered_slot"]
pooled = collections.defaultdict(collections.Counter); per_wallet = collections.defaultdict(collections.Counter); stack = collections.defaultdict(collections.Counter)
with gzip.open(os.path.join(DL, "rows_slim.tsv.gz"), "rt") as fh:
    for r in csv.DictReader(fh, delimiter="\t"):
        s = int(r["s"])
        if s < WFROM or r["era"] == "v3": continue
        route = r["trigger_route"] or "(none)"
        groups = []
        if r["lane"] == "W":
            if r["lead_u"] in FLW: groups.append("deployed list wallets")
            fr = first.get("wallet:" + r["lead_u"])
            if fr is not None and fr < MED and s > MED: groups.append("registered-before-median wallets (judged after)")
            groups.append("all lane W triggers")
        else:
            if r["creator"] in FLC: groups.append("deployed list creators (launch trigger)")
            groups.append("all lane C launches")
        for g in groups:
            pooled[(g, r["venue"])][route] += 1; stack[(g, r["venue"])][r["stack"] or "?"] += 1
        if r["lane"] == "W" and r["lead_u"] in FLW and r["venue"] == "pump_curve": per_wallet[r["lead_u"]][route] += 1
out = {"pooled": {}, "per_wallet_dominant_route": {}, "stack_height": {}}
for (g, v), c in sorted(pooled.items()):
    n = sum(c.values()); out["pooled"][f"{g} | {v}"] = {"n": n, "shares": {k: round(x / n, 4) for k, x in c.most_common()}}
    out["stack_height"][f"{g} | {v}"] = {k: round(x / n, 4) for k, x in stack[(g, v)].most_common()}
dom = collections.Counter(); mixed = 0
for u, c in per_wallet.items():
    n = sum(c.values()); top, cnt = c.most_common(1)[0]; dom[top] += 1
    if cnt / n < 0.8: mixed += 1
out["per_wallet_dominant_route"] = {"wallets": len(per_wallet), "dominant_route_counts": dict(dom), "wallets_with_no_route_above_80pct": mixed}
json.dump(out, open(os.path.join(D, "terminal_routes.json"), "w"), indent=1)
with open(os.path.join(D, "TERMINAL_ROUTES.md"), "w") as fh:
    fh.write("# C.3 — which terminals the follow-list wallets trade through\n\nFrom the rows' `trigger_route` (the router that wrapped the pump.fun / LaunchLab instruction, or `direct`) and `trigger_ix_stack_height` (1 = called the venue directly). Five-day window, v4/v5 rows. Follow-list snapshot at the stop.\n\n")
    for k, v in out["pooled"].items():
        fh.write(f"## {k} (n {v['n']:,})\n\n| route | share |\n|---|---|\n")
        for rt, sh in v["shares"].items(): fh.write(f"| {rt} | {sh:.3f} |\n")
        fh.write(f"\nstack height: {out['stack_height'][k]}\n\n")
    fh.write(f"Per deployed-list wallet (pump_curve): {json.dumps(out['per_wallet_dominant_route'])}\n")
print(json.dumps(out["pooled"], indent=1)[:3000]); print(out["per_wallet_dominant_route"])
