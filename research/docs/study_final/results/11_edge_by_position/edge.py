#!/usr/bin/env python3
"""B.7: where the edge is — speed, selection and exits priced separately.
HIS: realised P&L per SOL per complete SOL-quoted pump_curve position (his own buys and sells, net of the fees
and tips on landed transactions; failed-copy fees reported beside), by entry offset from the nearest recorded
trigger on the coin (same slot / next slot / later) and by same-slot index gap band (0-10 / 11-50 / 51-200 / 200+).
OURS: the rows' stored sims on follow-list triggers (deployed list at the stop; registered-before-median universe
judged after it): the 1 SOL flip at position 1 vs position 2 vs the end-of-slot ("late") fill = speed; the list
vs every in-scope trigger of the lane = selection; hold5 / flow / ladder / trail vs flip at position 1 = exits.
Mint-clustered SEs; two-way (mint x wallet) for list figures."""
import gzip, csv, json, os, sys, math, collections, statistics
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); DL = os.path.join(RES, "00_data_layer"); PD = os.path.join(RES, "07_target_positions")
csv.field_size_limit(1 << 26)
SP = json.load(open(os.path.join(DL, "scope_and_split.json"))); UNI = json.load(open(os.path.join(DL, "universe.json")))
WFROM = SP["window"]["from_slot"]; MED = SP["median_slot_in_scope"]; STOP = SP["window"]["to_slot"]
FLW = set(UNI["follow_list"]["wallets"]); FLC = set(UNI["follow_list"]["creators"]); first = UNI["first_registered_slot"]
DEC = "/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl"
def f(x): return float(x) if x not in ("", None) else None

def his_side():
    P = [json.loads(l) for l in open(os.path.join(PD, "positions.jsonl"))]
    # SOL out per position from his landed sells: need sol received; decoded3 sells carry no SOL amount field, so use
    # the token accounting: proceeds are not decoded. Fall back: P&L from the coin's price path is not available for
    # uncovered positions. So HIS realised P&L uses the pre/post SOL balance of his fee payer? Not decoded either.
    # => We measure his P&L per position from the recorded market: the joined row/tail's end-of-slot price at each
    #    chunk's slot, applied to his token amounts (his own impact is inside the recorded reserves already), for
    #    covered positions only. Reported as "market-priced P&L", labelled so.
    keys = {(p["row"]["lane"], p["mint"], p["row"]["s"], p["row"]["lead_u"], p["row"]["lead_txi"]) for p in P if p["row"] and p["covered"]}
    rows = {}; tails = {}
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line); k = (r["lane"], r["m"], r["s"], r["lead_u"], r["lead_txi"])
            if k in keys: rows[k] = (r["vs_end_k"], r["vt_end_k"], r["lead_txi"], r["lane"])
    with gzip.open(os.path.join(DL, "tails_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            t = json.loads(line); k = (t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])
            if k in keys: tails[k] = (t["vs_end_k"], t["vt_end_k"])
    ev = []
    for p in P:
        if p["unclosed"] or p["reentry"] or not p["covered"] or p["entry_venue"] != "pump_curve" or p["quote_mint"] not in ("SOL", None) or not p["size_lam"]: continue
        k = (p["row"]["lane"], p["mint"], p["row"]["s"], p["row"]["lead_u"], p["row"]["lead_txi"])
        if k not in rows or k not in tails: continue
        vs = list(rows[k][0]) + list(tails[k][0]); vt = list(rows[k][1]) + list(tails[k][1]); s0 = p["row"]["s"]
        tokens0 = p["chunks"][0]["tok_pre"] if p["chunks"] and p["chunks"][0].get("tok_pre") else None
        if not tokens0: continue
        sol_out = 0.0; ok = True
        for c in p["chunks"]:
            kk = c["slot"] - s0
            post = c.get("tok_post")
            if post is None and c.get("keep") == 0: post = 0   # account closed in the sell: everything sold (decision 26)
            if kk < 0 or kk > 90 or c.get("tok_pre") is None or post is None: ok = False; break
            amt = c["tok_pre"] - post
            # value the chunk at the end-of-slot reserves of its slot (his own sale is inside them): proceeds ~ amt * vs/vt after fee
            if vt[kk] <= 0: ok = False; break
            gross = vs[kk] - (vs[kk] * vt[kk]) // (vt[kk] + amt)   # marginal: sells amt into the post-slot pool (conservative)
            sol_out += gross * (1 - L.FEE) / 1e9
        if not ok: continue
        size = p["size_lam"] / 1e9
        costs = ((p["entry_fee"] or 0) + (p["entry_tip"] or 0) + sum((c["fee"] or 0) + (c["tip"] or 0) for c in p["chunks"])) / 1e9
        failed = sum((x["fee"] or 0) for x in p["failed"]) / 1e9
        off = p["entry_slot"] - s0
        gap = (p["entry_txi"] - rows[k][2]) if (off == 0 and p["entry_txi"] is not None and rows[k][2] is not None) else None
        ev.append({"m": p["mint"], "lane": p["entry_lane"], "row_lane": rows[k][3], "off": "same slot" if off == 0 else ("next slot" if off == 1 else "later"),
                   "gap": None if gap is None else ("0-10" if gap <= 10 else "11-50" if gap <= 50 else "51-200" if gap <= 200 else "200+"),
                   "pnl_gross": (sol_out - size) / size, "pnl_net": (sol_out - size - costs) / size, "pnl_net_failed": (sol_out - size - costs - failed) / size, "size": size, "type": p["exit_type"]})
    out = {"n": len(ev), "note": "market-priced: each chunk valued at the recorded end-of-slot reserves of its slot (his own sale already inside them), sold marginally; net = minus fees and tips on landed transactions; net_failed = also minus the fees of failed copies on the coin in the window"}
    def grp(name, keyfn):
        by = collections.defaultdict(list)
        for e in ev: by[keyfn(e)].append(e)
        res = {}
        for k, v in sorted(by.items(), key=lambda kv: str(kv[0])):
            if len(v) < 5: continue
            g = [e["m"] for e in v]
            res[str(k)] = {"n": len(v), "gross": L.cr1_mean([e["pnl_gross"] for e in v], g)[:2], "net": L.cr1_mean([e["pnl_net"] for e in v], g)[:2], "net_after_failed": L.cr1_mean([e["pnl_net_failed"] for e in v], g)[:2],
                           "win": sum(1 for e in v if e["pnl_net"] > 0) / len(v), "size_p50": statistics.median([e["size"] for e in v])}
        out[name] = res
    grp("by_lane", lambda e: {0: "snipe", 1: "snipe", 16: "copy"}.get(e["lane"], str(e["lane"])))
    grp("by_lane_and_offset", lambda e: ({0: "snipe", 1: "snipe", 16: "copy"}.get(e["lane"], str(e["lane"])), e["off"]))
    grp("by_lane_and_same_slot_gap", lambda e: ({0: "snipe", 1: "snipe", 16: "copy"}.get(e["lane"], str(e["lane"])), e["gap"]))
    grp("by_exit_type", lambda e: e["type"])
    return out

def our_side():
    R = []
    with gzip.open(os.path.join(DL, "rows_slim.tsv.gz"), "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            if r["in_scope"] != "1": continue
            s = int(r["s"])
            if s < WFROM: continue
            if r["lane"] == "W" and (int(r["age"] or 0) < 1 or (f(r["q"]) or 0) < 0.5): continue
            addr = r["lead_u"] if r["lane"] == "W" else r["creator"]
            listed = (addr in FLW) if r["lane"] == "W" else (addr in FLC)
            fr = first.get(("wallet:" if r["lane"] == "W" else "creator:") + addr); split = fr is not None and fr < MED and s > MED
            R.append({"lane": r["lane"], "m": r["m"], "addr": addr, "s": s, "listed": listed, "split": split, "cls": r["creator_class"] if r["lane"] == "C" else ("hot" if r["hot"] == "1" else "cold"),
                      "p0": f(r["s1p0_flip"]), "p1": f(r["s1p1_flip"]), "p2": f(r["s1p2_flip"]), "pL": f(r["s1pL_flip"]), "hold5": f(r["s1p1_hold5"]), "hold5L": f(r["s1pL_hold5"]), "flow": f(r["s1p1_flow"]),
                      "ladder": f(r["s1p1_ladder"]), "trail": f(r["s1p1_trail"]), "oracle": f(r["s1p1_oracle"]), "p1_s2": f(r["s2p1_flip"]), "p1_s3": f(r["s3p1_flip"])})
    out = {}
    for lane in ("W", "C"):
        for uni_name, sel in (("deployed list (circular)", lambda r: r["listed"]), ("registered-before-median, judged after", lambda r: r["split"]), ("every in-scope trigger", lambda r: True), ("every in-scope trigger, s > median", lambda r: r["s"] > MED)):
            rows = [r for r in R if r["lane"] == lane and sel(r) and r["p1"] is not None and r["pL"] is not None and r["hold5"] is not None]
            if len(rows) < 30: out[f"{lane} | {uni_name}"] = {"n": len(rows)}; continue
            g1 = [r["m"] for r in rows]; g2 = [r["addr"] for r in rows]
            d = {"n": len(rows), "mints": len(set(g1)), "entities": len(set(g2))}
            for key in ("p0", "p1", "p2", "pL", "hold5", "hold5L", "flow", "ladder", "trail", "oracle", "p1_s2", "p1_s3"):
                v = [r[key] for r in rows if r[key] is not None]
                if len(v) >= 30:
                    m, se, n, G = L.cr1_mean_2way(v, [r["m"] for r in rows if r[key] is not None], [r["addr"] for r in rows if r[key] is not None]); d[key] = {"mean": m, "se": se, "n": n, "win": sum(1 for x in v if x > 0) / n}
            def pd_(a, b):
                v = [(r[a], r[b]) for r in rows if r[a] is not None and r[b] is not None]
                return L.paired([x for x, _ in v], [y for _, y in v], [r["m"] for r in rows if r[a] is not None and r[b] is not None], [r["addr"] for r in rows if r[a] is not None and r[b] is not None])
            d["speed: position 1 minus late (flip)"] = pd_("p1", "pL"); d["speed: position 1 minus position 2 (flip)"] = pd_("p1", "p2"); d["speed: position 0 minus position 1 (flip)"] = pd_("p0", "p1")
            d["speed: position 1 minus late (hold5)"] = pd_("hold5", "hold5L")
            d["exits: hold5 minus flip at position 1"] = pd_("hold5", "p1"); d["exits: flow minus flip"] = pd_("flow", "p1"); d["exits: ladder minus flip"] = pd_("ladder", "p1"); d["exits: trail minus flip"] = pd_("trail", "p1"); d["exits: oracle minus flip"] = pd_("oracle", "p1")
            d["size: 2 SOL minus 1 SOL (flip, position 1)"] = pd_("p1_s2", "p1"); d["size: 3 SOL minus 1 SOL"] = pd_("p1_s3", "p1")
            # by class
            byc = collections.defaultdict(list)
            for r in rows: byc[r["cls"]].append(r)
            d["by_class_p1_flip"] = {c: dict(zip(("mean", "se", "n", "clusters"), L.cr1_mean([r["p1"] for r in v], [r["m"] for r in v]))) for c, v in byc.items() if len(v) >= 30}
            out[f"{lane} | {uni_name}"] = d
    # selection = list minus every trigger (unpaired difference of means, mint-clustered)
    for lane in ("W", "C"):
        for uni_name in ("deployed list (circular)", "registered-before-median, judged after"):
            a = out.get(f"{lane} | {uni_name}", {}); b = out.get(f"{lane} | every in-scope trigger" + (", s > median" if "median" in uni_name else ""), {})
            if "p1" in a and "p1" in b:
                out[f"{lane} | selection: {uni_name} minus every trigger (flip p1)"] = {"diff": a["p1"]["mean"] - b["p1"]["mean"], "se_approx": math.hypot(a["p1"]["se"], b["p1"]["se"])}
    return out

def main():
    out = {"definition": __doc__, "his": his_side(), "ours": our_side()}
    json.dump(out, open(os.path.join(D, "edge_result.json"), "w"), indent=1, default=str)
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write("# B.7 — where the edge is: speed, selection and exits priced separately\n\n## His positions, market-priced (covered positions only)\n\n" + out["his"]["note"] + f"\n\nn = {out['his']['n']}\n\n")
        for grp in ("by_lane", "by_lane_and_offset", "by_lane_and_same_slot_gap", "by_exit_type"):
            fh.write(f"**{grp}**\n\n| group | n | gross/SOL ± SE | net/SOL ± SE | net after failed copies | win | size p50 |\n|---|---|---|---|---|---|---|\n")
            for k, v in out["his"].get(grp, {}).items():
                fh.write(f"| {k} | {v['n']} | {L.fmt_pm(*v['gross'])} | {L.fmt_pm(*v['net'])} | {L.fmt_pm(*v['net_after_failed'])} | {v['win']:.2f} | {v['size_p50']} |\n")
            fh.write("\n")
        fh.write("## Our triggers (stored sims, 1 SOL unless stated)\n\n")
        for k, d in out["ours"].items():
            if "n" not in d or "p1" not in d:
                if "diff" in d: fh.write(f"- {k}: {d['diff']:+.4f} (SE ≈ {d['se_approx']:.4f})\n")
                continue
            fh.write(f"### {k} (n {d['n']:,}, coins {d['mints']:,}, entities {d['entities']:,})\n\n| fill / exit | mean/SOL | ± SE | win |\n|---|---|---|---|\n")
            for key in ("p0", "p1", "p2", "pL", "hold5", "hold5L", "flow", "ladder", "trail", "oracle", "p1_s2", "p1_s3"):
                if key in d: fh.write(f"| {key} | {d[key]['mean']:+.4f} | {d[key]['se']:.4f} | {d[key]['win']:.2f} |\n")
            fh.write("\n| paired difference | diff ± SE | discordant |\n|---|---|---|\n")
            for key, v in d.items():
                if isinstance(v, dict) and "discordant" in v: fh.write(f"| {key} | {L.fmt_pm(v['mean'], v['se'])} | {v['discordant']} |\n")
            fh.write(f"\nby class (flip p1): {json.dumps(d.get('by_class_p1_flip'), default=str)}\n\n")
    print("done", out["his"]["n"], [k for k in out["ours"]][:4])

if __name__ == "__main__":
    main()
