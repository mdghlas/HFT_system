#!/usr/bin/env python3
"""B.8: what his failed copies cost him per landed position, by lane and route, from positions.jsonl (his
complete positions with the failed transactions of the same coin inside the position's window) and from
decoded3.jsonl for the intent-level failure shares (an intent = signal id + coin + route + slot bucket)."""
import json, os, sys, collections, statistics
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); PD = os.path.join(RES, "07_target_positions")
DEC = "/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl"
P = [json.loads(l) for l in open(os.path.join(PD, "positions.jsonl"))]
P = [p for p in P if not p["unclosed"] and p["quote_mint"] in ("SOL", None) and p["size_lam"]]
def lane_name(l): return {0: "snipe (lane 0)", 1: "snipe (lane 1)", 16: "copy (lane 16)"}.get(l, f"lane {l}")
out = {"definition": __doc__, "n_positions": len(P), "by_lane": {}, "by_route": {}, "by_venue": {}}
def summarise(ps):
    rows = []
    for p in ps:
        size = p["size_lam"] / 1e9
        landed_fees = (p["entry_fee"] or 0) + sum((c["fee"] or 0) for c in p["chunks"]); landed_tips = (p["entry_tip"] or 0) + sum((c["tip"] or 0) for c in p["chunks"])
        failed_buy = sum((f["fee"] or 0) for f in p["failed"] if f["kind"] == "buy"); failed_sell = sum((f["fee"] or 0) for f in p["failed"] if f["kind"] == "sell")
        rows.append({"m": p["mint"], "size": size, "landed_fees": landed_fees / 1e9, "landed_tips": landed_tips / 1e9, "failed_buy": failed_buy / 1e9, "failed_sell": failed_sell / 1e9,
                     "n_failed_buy": sum(1 for f in p["failed"] if f["kind"] == "buy"), "n_failed_sell": sum(1 for f in p["failed"] if f["kind"] == "sell"), "n_chunks": p["n_chunks"]})
    if not rows: return None
    def per_sol(key): 
        v = [r[key] / r["size"] for r in rows]; m, se, n, G = L.cr1_mean(v, [r["m"] for r in rows]); return {"mean": m, "se": se}
    tot = [ (r["landed_fees"] + r["landed_tips"] + r["failed_buy"] + r["failed_sell"]) / r["size"] for r in rows]
    m, se, n, G = L.cr1_mean(tot, [r["m"] for r in rows])
    return {"n": len(rows), "size_p50": statistics.median([r["size"] for r in rows]),
            "landed_fees_per_sol": per_sol("landed_fees"), "landed_tips_per_sol": per_sol("landed_tips"), "failed_buy_fees_per_sol": per_sol("failed_buy"), "failed_sell_fees_per_sol": per_sol("failed_sell"),
            "total_cost_per_sol": {"mean": m, "se": se}, "failed_buys_per_position": L.mean([r["n_failed_buy"] for r in rows]), "failed_sells_per_position": L.mean([r["n_failed_sell"] for r in rows]),
            "chunks_per_position": L.mean([r["n_chunks"] for r in rows]), "sol_per_day_all_costs": None}
for key, fn in (("by_lane", lambda p: lane_name(p["entry_lane"])), ("by_route", lambda p: p["entry_route"]), ("by_venue", lambda p: p["entry_venue"])):
    by = collections.defaultdict(list)
    for p in P: by[fn(p)].append(p)
    out[key] = {k: summarise(v) for k, v in by.items() if len(v) >= 10}
out["all"] = summarise(P)
# intent-level failure shares from decoded3 (buys): intent = (signal id, mint, route, slot // 4)
his = []
with open(DEC) as fh:
    for line in fh:
        try: r = json.loads(line)
        except Exception: continue
        if r.get("ours") and r.get("kind") == "buy" and r.get("mint"): his.append(r)
intents = collections.defaultdict(lambda: [0, 0, 0.0])
for r in his:
    k = (r.get("signal_id"), r["mint"], r.get("route"), r["slot"] // 4)
    intents[k][0] += 1; intents[k][1] += 1 if r["landed"] else 0; intents[k][2] += (r.get("fee") or 0) if not r["landed"] else 0
byr = collections.defaultdict(lambda: {"intents": 0, "copies": 0, "landed_intents": 0, "failed_fee_lam": 0})
for (sid, m, route, sb), (n, nl, ff) in intents.items():
    b = byr[route]; b["intents"] += 1; b["copies"] += n; b["landed_intents"] += 1 if nl > 0 else 0; b["failed_fee_lam"] += ff
out["intents_by_route"] = {r: dict(v, copies_per_intent=v["copies"] / v["intents"], landed_share=v["landed_intents"] / v["intents"], failed_fee_sol_per_landed_intent=(v["failed_fee_lam"] / 1e9) / max(1, v["landed_intents"])) for r, v in byr.items()}
# per-day cost from decoded3 (all his transactions, the census method)
tot = collections.Counter(); span = [None, None]
with open(DEC) as fh:
    for line in fh:
        try: r = json.loads(line)
        except Exception: continue
        if not r.get("ours"): continue
        bt = r.get("blockTime")
        if bt: span[0] = bt if span[0] is None else min(span[0], bt); span[1] = bt if span[1] is None else max(span[1], bt)
        if r["landed"]: tot["fees_landed"] += r.get("fee") or 0; tot["tips_landed"] += r.get("tip_total") or 0
        else: tot["fees_failed"] += r.get("fee") or 0
hours = (span[1] - span[0]) / 3600
out["per_24h_from_decode"] = {"hours": hours, "fees_landed_sol": tot["fees_landed"] / 1e9 / hours * 24, "tips_landed_sol": tot["tips_landed"] / 1e9 / hours * 24, "fees_failed_sol": tot["fees_failed"] / 1e9 / hours * 24}
json.dump(out, open(os.path.join(D, "fees_result.json"), "w"), indent=1)
with open(os.path.join(D, "RESULT.md"), "w") as fh:
    fh.write("# B.8 — what his fees, tips and failed copies cost per landed position\n\nPer SOL of entry size, over his complete SOL-quoted positions; failed transactions are those of the same coin inside the position's window. SE clustered by coin.\n\n| group | positions | size p50 | landed fees/SOL | landed tips/SOL | failed-buy fees/SOL | failed-sell fees/SOL | total cost/SOL ± SE | failed buys / sells per position | chunks |\n|---|---|---|---|---|---|---|---|---|---|\n")
    for grp in ("all", "by_lane", "by_route", "by_venue"):
        items = {"all": out["all"]}.items() if grp == "all" else out[grp].items()
        for k, v in items:
            if not v: continue
            fh.write(f"| {grp}: {k} | {v['n']} | {v['size_p50']} | {v['landed_fees_per_sol']['mean']:.4f} | {v['landed_tips_per_sol']['mean']:.4f} | {v['failed_buy_fees_per_sol']['mean']:.4f} | {v['failed_sell_fees_per_sol']['mean']:.4f} | {L.fmt_pm(v['total_cost_per_sol']['mean'], v['total_cost_per_sol']['se'])} | {v['failed_buys_per_position']:.2f} / {v['failed_sells_per_position']:.2f} | {v['chunks_per_position']:.2f} |\n")
    fh.write("\n## Intents (signal id × coin × route × 4-slot bucket), buys\n\n| route | intents | copies per intent | landed share | failed fees per landed intent (SOL) |\n|---|---|---|---|---|\n")
    for r, v in sorted(out["intents_by_route"].items(), key=lambda kv: -kv[1]["intents"]):
        fh.write(f"| {r} | {v['intents']} | {v['copies_per_intent']:.1f} | {v['landed_share']:.2f} | {v['failed_fee_sol_per_landed_intent']:.4f} |\n")
    d = out["per_24h_from_decode"]; fh.write(f"\nPer 24 h over the {d['hours']:.1f} h decode: landed fees {d['fees_landed_sol']:.1f} SOL, landed tips {d['tips_landed_sol']:.1f} SOL, fees on failed transactions {d['fees_failed_sol']:.1f} SOL.\n")
print(json.dumps({"all": out["all"], "per_24h": out["per_24h_from_decode"]}, indent=1))
