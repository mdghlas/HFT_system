#!/usr/bin/env python3
"""B.1 entries (what he reacted to), B.2 his follow list and copy rule, B.3 sizing. Candidates declared in
STUDY_PLAN.md section 3 before this ran. Inputs: decoded3.jsonl (his transactions), rows_slim.tsv.gz (every
recorded trigger: scalars), universe. Split: his landed entries / the tracked wallets' triggers ordered by
slot, first half derives, second half confirms. Mint-clustered SEs."""
import gzip, csv, json, os, sys, math, collections, statistics, datetime
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); DL = os.path.join(RES, "00_data_layer")
DEC = "/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl"
csv.field_size_limit(1 << 26)
SP = json.load(open(os.path.join(DL, "scope_and_split.json"))); WFROM = SP["window"]["from_slot"]; STOP = SP["window"]["to_slot"]
GUARDED = ("router_0x1c_buy_after_trigger", "router_0x22_buy_amm_after_trigger")
def f(x): return float(x) if x not in ("", None) else None
def age_band(a): return "unknown" if a is None else ("0" if a == 0 else "1" if a == 1 else "2" if a == 2 else "3-5" if a <= 5 else "6-20" if a <= 20 else "21-300" if a <= 300 else ">300")
def size_band(q): return "<0.5" if q < 0.5 else "0.5-1" if q < 1 else "1-2" if q < 2 else "2-3" if q < 3 else "3-5" if q < 5 else "5+"
def curve_band(c): return "n/a" if c is None else ("<5" if c < 5 else "5-15" if c < 15 else "15-35" if c < 35 else "35+")
def busy_band(u): return "0" if u <= 0 else "1-2" if u <= 2 else "3-5" if u <= 5 else "6+"
def hour_band(bt): 
    h = datetime.datetime.fromtimestamp(bt, datetime.timezone.utc).hour; return f"{(h // 6) * 6:02d}-{(h // 6) * 6 + 6:02d}"

def main():
    his = []
    with open(DEC) as fh:
        for line in fh:
            try: r = json.loads(line)
            except Exception: continue
            if r.get("ours") and r.get("mint"): his.append(r)
    buys = [r for r in his if r.get("kind") == "buy"]
    landed = [r for r in buys if r["landed"] and WFROM <= r["slot"] <= STOP]
    mints = {r["mint"] for r in buys}
    guard_wallets = {r["trigger_wallet"] for r in buys if r.get("trigger_wallet")}
    # rows on his mints (scalars) and every row led by a candidate wallet
    rows_m = collections.defaultdict(list); rows_by_wallet = collections.defaultdict(list); crowd_cell = collections.Counter()
    with gzip.open(os.path.join(DL, "rows_slim.tsv.gz"), "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            s = int(r["s"])
            if s < WFROM: continue
            rec = (s, r["lead_u"], int(r["lead_txi"]) if r["lead_txi"] else None, r["lane"], int(r["age"]) if r["age"] else None, r["venue"], f(r["q"]), f(r["curve_sol"]),
                   int(r["pre_uniq_5"]) if r["pre_uniq_5"] else 0, r["creator"], r["m"], r["sol"] == "1", r["hr"] == "1")
            if r["m"] in mints: rows_m[r["m"]].append(rec)
            if r["lane"] == "W": rows_by_wallet[r["lead_u"]].append(rec)
    for v in rows_m.values(): v.sort()
    # ---------- his inferred list: guard wallets + per signal id the wallet leading the same-slot recorded trigger on >= 3 landed copies
    sig_lead = collections.defaultdict(collections.Counter)
    for r in landed:
        if r.get("lane") != 16: continue
        same = [x for x in rows_m.get(r["mint"], []) if x[0] == r["slot"] and x[3] == "W"]
        for x in same: sig_lead[r.get("signal_id")][x[1]] += 1
    inferred = {u for sid, c in sig_lead.items() for u, n in c.items() if n >= 3}
    tracked = guard_wallets | inferred
    # ---------- B.1 what he reacted to
    creators_seen = set(); ev = []
    for r in sorted(landed, key=lambda r: (r["slot"], r.get("txi") or 0)):
        prev = [x for x in rows_m.get(r["mint"], []) if x[0] <= r["slot"] and r["slot"] - x[0] <= 60]
        near = [x for x in prev if r["slot"] - x[0] <= 1]
        cre = prev[-1][9] if prev else None
        a = any(x[3] == "W" and x[1] in tracked for x in near)
        b = any(x[3] == "C" for x in near)
        c = bool(cre and cre in creators_seen and not b)
        d = any(x[3] == "W" and (x[6] or 0) >= 1.0 and x[1] not in tracked for x in near)
        cls = "a_tracked_wallet_buy" if a else "b_creation" if b else "c_repeat_creator" if c else "d_large_buy_other" if d else "e_nothing_visible"
        last = prev[-1] if prev else None
        ev.append({"slot": r["slot"], "mint": r["mint"], "lane": r.get("lane"), "route": r.get("route"), "cls": cls, "has_row": bool(prev),
                   "age": (r["slot"] - (last[0] - last[4])) if (last and last[4] is not None) else None, "busy": last[8] if last else None, "curve_sol": last[7] if last else None,
                   "size": (r.get("size") or 0) / 1e9 if r.get("quote_mint") in ("SOL", None) else None, "bt": r.get("blockTime"), "sid": r.get("signal_id"),
                   "tw_size": next((x[6] for x in near if x[3] == "W" and x[1] in tracked), None)})
        if b and cre: creators_seen.add(cre)
        if cre: creators_seen.add(cre)
    ev.sort(key=lambda e: e["slot"]); med = ev[len(ev) // 2]["slot"]
    def b1(evs):
        by_lane = collections.defaultdict(collections.Counter)
        for e in evs: by_lane["lane %s" % e["lane"]][e["cls"]] += 1
        out = {}
        for ln, c in by_lane.items():
            n = sum(c.values()); out[ln] = {"n": n, "shares": {k: v / n for k, v in c.items()}}
        cov = {}
        for ln in by_lane:
            sub = [e for e in evs if "lane %s" % e["lane"] == ln and e["has_row"]]
            cov[ln] = {"n_with_row": len(sub), "age_bands": dict(collections.Counter(age_band(e["age"]) for e in sub)), "busy_bands": dict(collections.Counter(busy_band(e["busy"] or 0) for e in sub)),
                       "curve_bands": dict(collections.Counter(curve_band(e["curve_sol"]) for e in sub))}
        return {"classes": out, "context": cov, "n": len(evs), "no_row": sum(1 for e in evs if not e["has_row"])}
    B1 = {"derive": b1([e for e in ev if e["slot"] < med]), "confirm": b1([e for e in ev if e["slot"] >= med]), "all": b1(ev), "tracked_wallets": {"guard": len(guard_wallets), "inferred_extra": len(inferred - guard_wallets), "total": len(tracked)}}
    # ---------- B.2 copy rule: which of the tracked wallets' recorded buys he copied
    his_buys_by_mint = collections.defaultdict(list)
    for r in buys: his_buys_by_mint[r["mint"]].append((r["slot"], r["landed"], (r.get("size") or 0) / 1e9 if r.get("quote_mint") in ("SOL", None) else None, r.get("txi")))
    first_on = {}
    for u, lst in rows_by_wallet.items():
        for x in lst: first_on[(u, x[10])] = min(first_on.get((u, x[10]), 1 << 62), x[0])
    trig = []
    for u in tracked:
        for x in rows_by_wallet.get(u, []):
            if not x[11] or x[12] or x[5] != "pump_curve": continue
            s, m = x[0], x[10]
            hb = [h for h in his_buys_by_mint.get(m, []) if 0 <= h[0] - s <= 5]
            landed_c = [h for h in hb if h[1]]
            trig.append({"u": u, "m": m, "s": s, "size": size_band(x[6] or 0), "age": age_band(x[4]), "curve": curve_band(x[7]), "first": first_on.get((u, m)) == s, "busy": busy_band(x[8]),
                         "attempted": 1 if hb else 0, "copied": 1 if landed_c else 0, "delay": (min(h[0] for h in landed_c) - s) if landed_c else None,
                         "ratio": ((landed_c[0][2] / x[6]) if (landed_c and landed_c[0][2] and x[6]) else None), "txi_gap": ((landed_c[0][3] - x[2]) if (landed_c and landed_c[0][0] == s and landed_c[0][3] is not None and x[2] is not None) else None)})
    trig.sort(key=lambda t: t["s"]); tmed = trig[len(trig) // 2]["s"] if trig else None
    def b2(ts):
        out = {"n": len(ts), "copy_rate": L.mean([t["copied"] for t in ts]) if ts else None, "attempt_rate": L.mean([t["attempted"] for t in ts]) if ts else None, "cuts": {}}
        for cut in ("size", "age", "curve", "first", "busy"):
            by = collections.defaultdict(list)
            for t in ts: by[str(t[cut])].append(t)
            out["cuts"][cut] = {}
            for b, v in sorted(by.items()):
                m, se, n, G = L.cr1_mean([t["copied"] for t in v], [t["m"] for t in v])
                out["cuts"][cut][b] = {"n": n, "copy_rate": m, "se": se, "attempt_rate": L.mean([t["attempted"] for t in v])}
        cop = [t for t in ts if t["copied"]]
        out["delay_slots"] = dict(collections.Counter(t["delay"] for t in cop)); 
        rat = sorted(t["ratio"] for t in cop if t["ratio"] is not None); gaps = sorted(t["txi_gap"] for t in cop if t["txi_gap"] is not None)
        out["size_ratio_p10_p50_p90"] = [rat[len(rat) // 10], rat[len(rat) // 2], rat[9 * len(rat) // 10]] if rat else None
        out["same_slot_txi_gap_p10_p50_p90"] = [gaps[len(gaps) // 10], gaps[len(gaps) // 2], gaps[9 * len(gaps) // 10]] if gaps else None
        out["per_wallet"] = {u: {"n": len(v), "copy_rate": L.mean([t["copied"] for t in v])} for u, v in collections.defaultdict(list, {u: [t for t in ts if t["u"] == u] for u in {t["u"] for t in ts}}).items()}
        return out
    B2 = {"tracked_wallets": sorted(tracked), "derive": b2([t for t in trig if t["s"] < tmed]) if trig else None, "confirm": b2([t for t in trig if t["s"] >= tmed]) if trig else None, "all": b2(trig) if trig else None}
    # ---------- B.3 sizing
    sz = [e for e in ev if e["size"] and e["size"] > 0]
    def eta2(items, keyfn):
        ys = [math.log(e["size"]) for e in items]; mu = L.mean(ys); tot = sum((y - mu) ** 2 for y in ys)
        by = collections.defaultdict(list)
        for e, y in zip(items, ys): by[keyfn(e)].append(y)
        bet = sum(len(v) * (L.mean(v) - mu) ** 2 for v in by.values())
        return {"eta2": bet / tot if tot else None, "groups": len(by), "n": len(items)}
    cands = {"signal_id": lambda e: e["sid"], "lane": lambda e: e["lane"], "coin_age_band": lambda e: age_band(e["age"]), "curve_sol_band": lambda e: curve_band(e["curve_sol"]),
             "hour_band_utc": lambda e: hour_band(e["bt"]) if e["bt"] else "n/a", "tracked_wallet_size_band": lambda e: size_band(e["tw_size"]) if e["tw_size"] else "n/a"}
    B3 = {"ladder": dict(collections.Counter(round(e["size"], 1) for e in sz).most_common(20)), "eta2": {}}
    for nm, fn in cands.items():
        B3["eta2"][nm] = {"derive": eta2([e for e in sz if e["slot"] < med], fn), "confirm": eta2([e for e in sz if e["slot"] >= med], fn)}
    by_sid = collections.defaultdict(list)
    for e in sz: by_sid[e["sid"]].append(round(e["size"], 1))
    modal = {str(s): {"n": len(v), "modal_size": collections.Counter(v).most_common(1)[0][0], "modal_share": collections.Counter(v).most_common(1)[0][1] / len(v)} for s, v in by_sid.items() if len(v) >= 10}
    B3["modal_size_per_signal_ge10"] = modal; B3["share_of_entries_at_signal_modal_size"] = L.mean([1 if round(e["size"], 1) == modal[str(e["sid"])]["modal_size"] else 0 for e in sz if str(e["sid"]) in modal]) if modal else None
    B3["size_by_lane"] = {str(ln): dict(collections.Counter(round(e["size"], 1) for e in sz if e["lane"] == ln).most_common(8)) for ln in {e["lane"] for e in sz}}
    out = {"definition": __doc__, "n_landed_entries_window": len(landed), "median_entry_slot": med, "B1": B1, "B2": B2, "B3": B3}
    json.dump(out, open(os.path.join(D, "entries_result.json"), "w"), indent=1, default=str)
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write(f"# The target's entries, his follow list and copy rule, and his sizing\n\nLanded entries in the window: {len(landed)}; split at slot {med}. Tracked wallets: {B1['tracked_wallets']}.\n\n## B.1 — what he reacted to (first matching class in the declared order)\n\n")
        for half in ("derive", "confirm", "all"):
            fh.write(f"**{half}** (n {B1[half]['n']}, no row within 60 slots: {B1[half]['no_row']})\n\n| lane | n | " + " | ".join(["a tracked wallet's buy", "the creation", "a repeat creator", "a large buy by another wallet", "nothing visible"]) + " |\n|---|---|---|---|---|---|---|\n")
            for ln, c in B1[half]["classes"].items():
                sh = c["shares"]; fh.write(f"| {ln} | {c['n']} | " + " | ".join(f"{sh.get(k, 0):.2f}" for k in ("a_tracked_wallet_buy", "b_creation", "c_repeat_creator", "d_large_buy_other", "e_nothing_visible")) + " |\n")
            fh.write("\n")
        fh.write("Context at his entries (all): " + json.dumps(B1["all"]["context"]) + "\n\n## B.2 — which of the tracked wallets' buys he copies\n\n")
        for half in ("derive", "confirm"):
            b = B2[half]
            if not b: continue
            fh.write(f"**{half}**: triggers {b['n']}, copied (landed within 0–5 slots) {b['copy_rate']:.3f}, attempted {b['attempt_rate']:.3f}; delay of landed copies {b['delay_slots']}; size ratio p10/p50/p90 {b['size_ratio_p10_p50_p90']}; same-slot index gap p10/p50/p90 {b['same_slot_txi_gap_p10_p50_p90']}\n\n")
            for cut, tb in b["cuts"].items():
                fh.write(f"| {cut} | n | copy rate ± SE | attempt rate |\n|---|---|---|---|\n")
                for band, v in tb.items(): fh.write(f"| {band} | {v['n']} | {L.fmt_pm(v['copy_rate'], v['se'], 3)} | {v['attempt_rate']:.3f} |\n")
                fh.write("\n")
        fh.write("## B.3 — sizing\n\nLadder (landed SOL entries in the window): " + json.dumps(B3["ladder"]) + "\n\n| candidate | derive eta² (groups, n) | confirm eta² (groups, n) |\n|---|---|---|\n")
        for nm, v in B3["eta2"].items():
            fh.write(f"| {nm} | {v['derive']['eta2'] if v['derive']['eta2'] is None else round(v['derive']['eta2'], 3)} ({v['derive']['groups']}, {v['derive']['n']}) | {v['confirm']['eta2'] if v['confirm']['eta2'] is None else round(v['confirm']['eta2'], 3)} ({v['confirm']['groups']}, {v['confirm']['n']}) |\n")
        fh.write(f"\nShare of entries at their signal's modal size (signals with ≥10 entries): {B3['share_of_entries_at_signal_modal_size']}. Size by lane: {json.dumps(B3['size_by_lane'])}\n")
    print(json.dumps({"B1_all": B1["all"]["classes"], "B2_copy_rate": {h: (B2[h] or {}).get("copy_rate") for h in ("derive", "confirm")}, "B3_eta2": {k: (v["derive"]["eta2"], v["confirm"]["eta2"]) for k, v in B3["eta2"].items()}}, indent=1, default=str))

if __name__ == "__main__":
    main()
