#!/usr/bin/env python3
"""The target's exits: TARGET_EXIT_TRIGGER_PLAN.md Q1-Q4 as written, plus B.5's dynamic chunking and the
late-sell condition (candidates declared in STUDY_PLAN.md section 3 before this ran).

Scope (primary): pump_curve entries, covered by a row + tail (final exit <= s + 90), not re-entry, entry not
inside the 09-14 16:06-18:30 degraded window. Split at the median entry slot of in-scope positions.
Market at slot offset k = event_slot - s: price_end_k, net_lam_k (non-affiliated flow, the plan's "flow"),
all-wallet flow (buys_all - sells_all), lead_sell_lam_k, creator_sell_lam_k; volume = buys_all + sells_all
(per-slot trade counts exist only in the tails, so the declared 'volume' candidate reads SOL volume).
Attempt vs skip: a tick counts as fired if any sell of the mint, landed or failed, lies within +-2 slots."""
import gzip, json, os, sys, math, collections, random, statistics
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); DL = os.path.join(RES, "00_data_layer"); PD = os.path.join(RES, "07_target_positions")
DEG = (447017414, 447045000)   # 09-14 16:06 -> ~18:30 UTC, from slot_marks (3.159 slots/s)

def load_market(keys):
    rows = {}; tails = {}
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line); k = (r["lane"], r["m"], r["s"], r["lead_u"], r["lead_txi"])
            if k in keys: rows[k] = r
    with gzip.open(os.path.join(DL, "tails_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            t = json.loads(line); k = (t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])
            if k in keys: tails[k] = t
    return rows, tails

def series(r, t):
    S = {"price": list(r["price_end_k"]) + list(t["price_end_k"]),
         "net": list(r["net_lam_k"]) + list(t["net_lam_k"]),
         "all": [a - b for a, b in zip(list(r["buys_all_u"]) + list(t["buys_all_u"]), list(r["sells_all_u"]) + list(t["sells_all_u"]))],
         "buys": list(r["buys_all_u"]) + list(t["buys_all_u"]),
         "vol": [a + b for a, b in zip(list(r["buys_all_u"]) + list(t["buys_all_u"]), list(r["sells_all_u"]) + list(t["sells_all_u"]))],
         "lead": list(r["lead_sell_lam_k"]) + list(t["lead_sell_lam_k"]), "cre": list(r["creator_sell_lam_k"]) + list(t["creator_sell_lam_k"])}
    return S

def rate_diff(events, cond_key, out_key, g_key):
    """events: dicts. Difference in mean(out) between cond true and false, CR1 clustered on g_key."""
    a = [e for e in events if e[cond_key]]; b = [e for e in events if not e[cond_key]]
    if len(a) < 2 or len(b) < 2: return {"n_true": len(a), "n_false": len(b)}
    m1 = L.mean([e[out_key] for e in a]); m0 = L.mean([e[out_key] for e in b])
    u = collections.defaultdict(float)
    for e in a: u[e[g_key]] += (e[out_key] - m1) / len(a)
    for e in b: u[e[g_key]] -= (e[out_key] - m0) / len(b)
    G = len(u); v = sum(x * x for x in u.values()) * (G / (G - 1.0)) if G > 1 else 0
    return {"n_true": len(a), "n_false": len(b), "rate_true": m1, "rate_false": m0, "diff": m1 - m0, "se": math.sqrt(v) if v > 0 else None, "clusters": G}

def confirm(d_derive, d_confirm, floor=30):
    if "diff" not in d_derive or "diff" not in d_confirm or not d_confirm.get("se"): return "not computable"
    if d_confirm["n_true"] < floor or d_confirm["n_false"] < floor: return "not established (fewer than 30 events in an arm)"
    if (d_derive["diff"] > 0) == (d_confirm["diff"] > 0) and abs(d_confirm["diff"]) >= 2 * d_confirm["se"]: return "CONFIRMED"
    return "not established at this sample size"

def main():
    P = [json.loads(l) for l in open(os.path.join(PD, "positions.jsonl"))]
    keys = {(p["row"]["lane"], p["mint"], p["row"]["s"], p["row"]["lead_u"], p["row"]["lead_txi"]) for p in P if p["row"]}
    rows, tails = load_market(keys)
    cnt = collections.Counter(); pos = []
    for p in P:
        cnt["all"] += 1
        if p["entry_venue"] != "pump_curve": cnt["not_pump_curve"] += 1; continue
        if p["unclosed"]: cnt["unclosed"] += 1; continue
        if p["reentry"]: cnt["reentry"] += 1; continue
        if not p["covered"]: cnt["not_covered"] += 1; continue
        k = (p["row"]["lane"], p["mint"], p["row"]["s"], p["row"]["lead_u"], p["row"]["lead_txi"])
        if k not in rows or k not in tails: cnt["market_missing"] += 1; continue
        if DEG[0] <= p["entry_slot"] <= DEG[1]: cnt["degraded_window"] += 1; continue
        if p["quote_mint"] not in ("SOL", None): cnt["quoted_entry"] += 1; continue
        p["S"] = series(rows[k], tails[k]); p["ke"] = p["entry_slot"] - p["row"]["s"]; pos.append(p); cnt["in_scope"] += 1
    pos.sort(key=lambda p: p["entry_slot"]); med = pos[len(pos) // 2]["entry_slot"] if pos else None
    derive = [p for p in pos if p["entry_slot"] < med]; confirm_h = [p for p in pos if p["entry_slot"] >= med]
    out = {"definition": __doc__, "counts": dict(cnt), "median_entry_slot": med, "n_derive": len(derive), "n_confirm": len(confirm_h)}
    # ---------------- Q1 catalogue
    def catalogue(ps):
        by = collections.defaultdict(list)
        for p in ps: by[p["exit_type"]].append(p)
        cat = {}
        for t, lst in by.items():
            gaps = [c2["slot"] - c1["slot"] for p in lst for c1, c2 in zip(p["chunks"], p["chunks"][1:])]
            seqs = collections.Counter(tuple(round((c["share"] or 0) * 100) for c in p["chunks"]) for p in lst)
            holds = sorted(p["hold_slots"] for p in lst)
            fees = [sum((c["fee"] or 0) + (c["tip"] or 0) for c in p["chunks"]) + (p["entry_fee"] or 0) + (p["entry_tip"] or 0) + sum(f["fee"] or 0 for f in p["failed"]) for p in lst]
            cat[t] = {"n": len(lst), "share": len(lst) / len(ps), "chunks_p50": statistics.median([p["n_chunks"] for p in lst]),
                      "top_sequences": [(list(s), c) for s, c in seqs.most_common(5)],
                      "tick_gap_mode": (collections.Counter(gaps).most_common(1)[0][0] if gaps else None), "tick_gap_p50": (statistics.median(gaps) if gaps else None), "n_gaps": len(gaps),
                      "hold_p50": holds[len(holds) // 2], "hold_p90": holds[int(len(holds) * 0.9)], "fees_tips_per_position_sol": L.mean(fees) / 1e9,
                      "size_p50_sol": statistics.median([(p["size_lam"] or 0) / 1e9 for p in lst])}
        return cat
    out["Q1_catalogue_derive"] = catalogue(derive); out["Q1_catalogue_confirm"] = catalogue(confirm_h); out["Q1_catalogue_all"] = catalogue(pos)
    # ---------------- Q2 exit type chosen at entry?
    def q2(derive, confirm_h):
        overall = collections.Counter(p["exit_type"] for p in derive).most_common(1)[0][0]
        by_sig = collections.defaultdict(collections.Counter)
        for p in derive: by_sig[p["signal_id"]][p["exit_type"]] += 1
        rule = {s: c.most_common(1)[0][0] for s, c in by_sig.items() if sum(c.values()) >= 5}
        def band(x): return "<2" if x < 2 else ("2-4" if x < 4 else ">=4")
        by_sig_size = collections.defaultdict(collections.Counter)
        for p in derive: by_sig_size[(p["signal_id"], band((p["size_lam"] or 0) / 1e9))][p["exit_type"]] += 1
        rule2 = {k: c.most_common(1)[0][0] for k, c in by_sig_size.items() if sum(c.values()) >= 5}
        def acc(ps, f):
            hits = [1 if f(p) == p["exit_type"] else 0 for p in ps]
            m, se, n, G = L.cr1_mean(hits, [p["mint"] for p in ps]); return {"accuracy": m, "se": se, "n": n}
        return {"overall_most_common": overall, "n_signals_with_rule": len(rule),
                "baseline_always_overall": acc(confirm_h, lambda p: overall),
                "rule_signal": acc(confirm_h, lambda p: rule.get(p["signal_id"], overall)),
                "rule_signal_and_size": acc(confirm_h, lambda p: rule2.get((p["signal_id"], band((p["size_lam"] or 0) / 1e9)), rule.get(p["signal_id"], overall))),
                "share_confirm_positions_with_signal_rule": sum(1 for p in confirm_h if p["signal_id"] in rule) / max(1, len(confirm_h))}
    out["Q2"] = q2(derive, confirm_h)
    # ---------------- Q3 what triggers the dump
    def q3_events(ps):
        ev = []
        for p in ps:
            if p["exit_type"] not in ("D", "L40", "L35", "L30") or not p["chunks"]: continue
            S = p["S"]; ke = p["ke"]; kf = p["chunks"][0]["slot"] - p["row"]["s"]
            if kf <= ke or kf > 90: continue
            win = range(ke + 1, kf + 1); last3 = [k for k in win if k >= kf - 2]
            pe = S["price"][ke]; pb = S["price"][kf - 1] if kf - 1 >= 0 else None
            ev.append({"mint": p["mint"], "dump": 1 if p["exit_type"] == "D" else 0,
                       "C1_lead_sells_last3": any((S["lead"][k] or 0) > 0 for k in last3), "C2_creator_sells_last3": any((S["cre"][k] or 0) > 0 for k in last3),
                       "C3_price_le_090_entry": bool(pe and pb and pb <= 0.90 * pe), "C4_flow_negative_before": bool(kf - 1 >= 0 and (S["net"][kf - 1] or 0) < 0),
                       "window_slots": kf - ke})
        return ev
    q3 = {}
    ed = q3_events(derive); ec = q3_events(confirm_h)
    for c in ("C1_lead_sells_last3", "C2_creator_sells_last3", "C3_price_le_090_entry", "C4_flow_negative_before"):
        dd = rate_diff(ed, c, "dump", "mint"); dc = rate_diff(ec, c, "dump", "mint")
        q3[c] = {"derive": dd, "confirm": dc, "verdict": confirm(dd, dc)}
    q3["n_events"] = {"derive": len(ed), "confirm": len(ec), "dump_share_derive": L.mean([e["dump"] for e in ed]) if ed else None}
    out["Q3"] = q3
    # ---------------- Q4 ladder tick skips, and B.5 late-sell candidates
    spacing = {t: out["Q1_catalogue_derive"].get(t, {}).get("tick_gap_mode") for t in ("L40", "L35", "L30")}
    def all_sell_slots(p):
        s = {c["slot"] for c in p["chunks"]} | {f["slot"] for f in p["failed"] if f["kind"] == "sell"}
        return s
    def ticks(ps, ladders_only=True):
        ev = []; censored = 0
        for p in ps:
            if ladders_only and p["exit_type"] not in ("L40", "L35", "L30"): continue
            mode = spacing.get(p["exit_type"]) or 8
            S = p["S"]; s0 = p["row"]["s"]; sells = all_sell_slots(p); ke = p["ke"]
            landed = [c["slot"] for c in p["chunks"]]
            vol3 = [sum(S["vol"][max(0, k - 2):k + 1]) for k in range(ke, min(90, p["exit_slot"] - s0) + 1)]
            vmed = statistics.median(vol3) if vol3 else 0
            for i in range(len(landed) - 1):
                exp = landed[i] + mode
                if exp - s0 > 90: censored += 1; continue
                k = exp - s0; kprev = landed[i] - s0
                fired = any(abs(x - exp) <= 2 for x in sells)
                pp = S["price"][kprev]; pk = S["price"][k]
                ev.append({"mint": p["mint"], "skip": 0 if fired else 1, "held": 0 if fired else 1,
                           "P1_price_ge_110_prev_chunk": bool(pp and pk and pk >= 1.10 * pp), "P2_flow_slot_positive": (S["net"][k] or 0) > 0,
                           "c_all_flow_positive": (S["all"][k] or 0) > 0,
                           "c_large_buy_last3": any((S["buys"][j] or 0) >= 1_000_000 for j in range(max(0, k - 2), k + 1)),
                           "c_volume_last3_above_median": sum(S["vol"][max(0, k - 2):k + 1]) > vmed,
                           "c_lead_sold_last3": any((S["lead"][j] or 0) > 0 for j in range(max(0, k - 2), k + 1)),
                           "c_creator_sold_last3": any((S["cre"][j] or 0) > 0 for j in range(max(0, k - 2), k + 1)),
                           "c_time_since_entry_ge30": (k - ke) >= 30})
                ev[-1]["P3_P1_or_P2"] = ev[-1]["P1_price_ge_110_prev_chunk"] or ev[-1]["P2_flow_slot_positive"]
        return ev, censored
    td, cd = ticks(derive); tc, cc = ticks(confirm_h)
    q4 = {"tick_spacing_mode_by_type": spacing, "n_ticks": {"derive": len(td), "confirm": len(tc)}, "censored_ticks": {"derive": cd, "confirm": cc},
          "skip_share": {"derive": L.mean([e["skip"] for e in td]) if td else None, "confirm": L.mean([e["skip"] for e in tc]) if tc else None}}
    for pr in ("P1_price_ge_110_prev_chunk", "P2_flow_slot_positive", "P3_P1_or_P2"):
        dd = rate_diff(td, pr, "skip", "mint"); dc = rate_diff(tc, pr, "skip", "mint"); q4[pr] = {"derive": dd, "confirm": dc, "verdict": confirm(dd, dc)}
    out["Q4"] = q4
    # late-sell condition: all declared candidates, every expected tick of every ladder position, plus accuracy
    cands = ["P1_price_ge_110_prev_chunk", "P2_flow_slot_positive", "c_all_flow_positive", "c_large_buy_last3", "c_volume_last3_above_median", "c_lead_sold_last3", "c_creator_sold_last3", "c_time_since_entry_ge30", "P3_P1_or_P2"]
    late = {"n_ticks": {"derive": len(td), "confirm": len(tc)}, "held_share": q4["skip_share"], "candidates": {}}
    for c in cands:
        dd = rate_diff(td, c, "held", "mint"); dc = rate_diff(tc, c, "held", "mint")
        tp = sum(1 for e in tc if e[c] and e["held"]); fp = sum(1 for e in tc if e[c] and not e["held"]); fn = sum(1 for e in tc if not e[c] and e["held"])
        late["candidates"][c] = {"derive": dd, "confirm": dc, "verdict": confirm(dd, dc),
                                 "confirm_precision": tp / (tp + fp) if tp + fp else None, "confirm_recall": tp / (tp + fn) if tp + fn else None,
                                 "confirm_fires_share": L.mean([1 if e[c] else 0 for e in tc]) if tc else None}
    nothing = sum(1 for e in tc if e["held"] and not any(e[c] for c in cands[:-1])); late["held_ticks_with_no_candidate_true_confirm"] = {"n": nothing, "of_held": sum(1 for e in tc if e["held"])}
    # tie set among candidates on the confirm half: those within 2 SE of the largest confirm diff
    best = max((c for c in cands if late["candidates"][c]["confirm"].get("diff") is not None), key=lambda c: late["candidates"][c]["confirm"]["diff"], default=None)
    if best:
        bd = late["candidates"][best]["confirm"]
        late["tie_set_confirm"] = {"leader": best, "members": [c for c in cands if late["candidates"][c]["confirm"].get("diff") is not None and late["candidates"][c]["confirm"].get("se") and
                                                                     bd["diff"] - late["candidates"][c]["confirm"]["diff"] <= 2 * math.hypot(bd["se"], late["candidates"][c]["confirm"]["se"])]}
    out["B5_late_sell_condition"] = late
    # dynamic chunking (descriptive)
    def dyn(ps):
        rows_ = []
        for p in ps:
            if not p["chunks"]: continue
            S = p["S"]; ke = p["ke"]; kf = min(90, p["chunks"][0]["slot"] - p["row"]["s"])
            if kf <= ke: continue
            pr = S["price"][kf] / S["price"][ke] if S["price"][ke] else None
            flow = sum((S["all"][k] or 0) for k in range(ke + 1, kf + 1)) / 1e6
            rows_.append({"mint": p["mint"], "first_share": p["first_share"], "n_chunks": p["n_chunks"], "hold": p["hold_slots"], "type": p["exit_type"],
                          "px_band": ("<0.9" if pr < 0.9 else "0.9-1.1" if pr < 1.1 else "1.1-1.5" if pr < 1.5 else ">=1.5") if pr else "n/a", "flow_sign": "pos" if flow > 0 else ("neg" if flow < 0 else "zero"),
                          "gap1": (p["chunks"][1]["slot"] - p["chunks"][0]["slot"]) if len(p["chunks"]) > 1 else None})
        res = {}
        for keyname in ("px_band", "flow_sign"):
            by = collections.defaultdict(list)
            for r in rows_: by[r[keyname]].append(r)
            res[keyname] = {b: {"n": len(v), "first_share_mean": L.mean([r["first_share"] for r in v if r["first_share"] is not None]), "dump_share": L.mean([1 if r["type"] == "D" else 0 for r in v]),
                               "chunks_mean": L.mean([r["n_chunks"] for r in v]), "hold_p50": statistics.median([r["hold"] for r in v]),
                               "gap1_p50": statistics.median([r["gap1"] for r in v if r["gap1"] is not None]) if any(r["gap1"] is not None for r in v) else None} for b, v in by.items()}
        return res
    out["B5_dynamic_chunking"] = {"derive": dyn(derive), "confirm": dyn(confirm_h)}
    json.dump(out, open(os.path.join(D, "exits_result.json"), "w"), indent=1, default=str)
    # ---- plain-language result
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write("# The target's exits — what he does, measured from the market around each position\n\n")
        fh.write(f"Positions: {cnt['all']} total; in scope {cnt['in_scope']} ({dict(cnt)}). Split at entry slot {med}: derive {len(derive)}, confirm {len(confirm_h)}. Establishes what HE does; not that it pays for us (that is 10_his_rule_on_our_tails).\n\n")
        fh.write("## Q1 — catalogue (all in-scope positions)\n\n| type | n | share | chunks p50 | tick gap mode / p50 (n gaps) | hold p50 / p90 | fees+tips per position | size p50 | top sequences |\n|---|---|---|---|---|---|---|---|---|\n")
        for t, c in sorted(out["Q1_catalogue_all"].items(), key=lambda kv: -kv[1]["n"]):
            fh.write(f"| {t} | {c['n']} | {c['share']:.2f} | {c['chunks_p50']} | {c['tick_gap_mode']} / {c['tick_gap_p50']} ({c['n_gaps']}) | {c['hold_p50']} / {c['hold_p90']} | {c['fees_tips_per_position_sol']:.4f} SOL | {c['size_p50_sol']} | {c['top_sequences'][:3]} |\n")
        q2 = out["Q2"]
        fh.write(f"\n## Q2 — is the exit type chosen at entry?\n\nOverall most common type (derive): {q2['overall_most_common']}; signals with ≥5 derive positions: {q2['n_signals_with_rule']}. On the confirm half: always-{q2['overall_most_common']} accuracy {q2['baseline_always_overall']['accuracy']:.3f} ± {q2['baseline_always_overall']['se']:.3f}; signal rule {q2['rule_signal']['accuracy']:.3f} ± {q2['rule_signal']['se']:.3f}; signal + size rule {q2['rule_signal_and_size']['accuracy']:.3f} ± {q2['rule_signal_and_size']['se']:.3f} (n {q2['rule_signal']['n']}).\n\n")
        fh.write("## Q3 — what triggers the single dump\n\n| candidate | derive: dump rate when true / false (n) | confirm: rate true / false (n) | confirm diff ± SE | verdict |\n|---|---|---|---|---|\n")
        for c, v in out["Q3"].items():
            if c == "n_events": continue
            d = v["derive"]; e = v["confirm"]
            fh.write(f"| {c} | {d.get('rate_true', float('nan')):.2f} / {d.get('rate_false', float('nan')):.2f} ({d['n_true']}/{d['n_false']}) | {e.get('rate_true', float('nan')):.2f} / {e.get('rate_false', float('nan')):.2f} ({e['n_true']}/{e['n_false']}) | {L.fmt_pm(e.get('diff'), e.get('se'), 3)} | {v['verdict']} |\n")
        fh.write(f"\nEvents: {out['Q3']['n_events']}\n\n## Q4 — what makes a ladder skip a tick\n\nTick spacing modes (derive): {spacing}. Ticks: {q4['n_ticks']}, censored past slot 90: {q4['censored_ticks']}, skip share: {q4['skip_share']}.\n\n| predicate | derive: skip rate true / false (n) | confirm: true / false (n) | confirm diff ± SE | verdict |\n|---|---|---|---|---|\n")
        for pr in ("P1_price_ge_110_prev_chunk", "P2_flow_slot_positive", "P3_P1_or_P2"):
            d = q4[pr]["derive"]; e = q4[pr]["confirm"]
            fh.write(f"| {pr} | {d.get('rate_true', float('nan')):.2f} / {d.get('rate_false', float('nan')):.2f} ({d['n_true']}/{d['n_false']}) | {e.get('rate_true', float('nan')):.2f} / {e.get('rate_false', float('nan')):.2f} ({e['n_true']}/{e['n_false']}) | {L.fmt_pm(e.get('diff'), e.get('se'), 3)} | {q4[pr]['verdict']} |\n")
        fh.write("\n## B.5 — the late-sell condition: when he holds past a scheduled tick, what was true at that moment?\n\n| candidate | confirm: held rate when true / false (n) | diff ± SE | precision | recall | fires | verdict |\n|---|---|---|---|---|---|---|\n")
        for c, v in late["candidates"].items():
            e = v["confirm"]
            fh.write(f"| {c} | {e.get('rate_true', float('nan')):.2f} / {e.get('rate_false', float('nan')):.2f} ({e['n_true']}/{e['n_false']}) | {L.fmt_pm(e.get('diff'), e.get('se'), 3)} | {v['confirm_precision'] if v['confirm_precision'] is None else round(v['confirm_precision'], 2)} | {v['confirm_recall'] if v['confirm_recall'] is None else round(v['confirm_recall'], 2)} | {v['confirm_fires_share'] if v['confirm_fires_share'] is None else round(v['confirm_fires_share'], 2)} | {v['verdict']} |\n")
        fh.write(f"\nHeld ticks with no candidate true (confirm): {late['held_ticks_with_no_candidate_true_confirm']}. Tie set on the confirm half: {late.get('tie_set_confirm')}\n\n")
        fh.write("## B.5 — dynamic chunking (descriptive)\n\n")
        for half in ("derive", "confirm"):
            for keyname, table in out["B5_dynamic_chunking"][half].items():
                fh.write(f"**{half} by {keyname}** (price ratio / flow since entry at the first sell):\n\n| band | n | first-chunk share mean | dump share | chunks mean | hold p50 | gap to 2nd chunk p50 |\n|---|---|---|---|---|---|---|\n")
                for b, v in table.items():
                    fh.write(f"| {b} | {v['n']} | {v['first_share_mean'] if v['first_share_mean'] is None else round(v['first_share_mean'], 3)} | {v['dump_share']:.2f} | {v['chunks_mean']:.2f} | {v['hold_p50']} | {v['gap1_p50']} |\n")
                fh.write("\n")
    print(json.dumps({"counts": dict(cnt), "Q3": {c: v["verdict"] for c, v in out["Q3"].items() if c != "n_events"}, "Q4": {c: q4[c]["verdict"] for c in ("P1_price_ge_110_prev_chunk", "P2_flow_slot_positive", "P3_P1_or_P2")}, "late": {c: v["verdict"] for c, v in late["candidates"].items()}}, indent=1))

if __name__ == "__main__":
    main()
