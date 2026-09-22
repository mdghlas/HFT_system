#!/usr/bin/env python3
"""Phase-2 summary from ctx_features.json + token_ctx + positions_analysis + create_slots.
Produces ctx_summary.json with: buckets/PnL, pre-entry trigger distributions, cross-slot/latency stats,
size rule, fee benchmark multipliers & scaling tests, fee-efficiency score, exit chunk feature percentiles, post-exit price.
Usage: summarize_ctx.py ctx_features.json positions_analysis.json token_ctx create_slots.json ctx_summary.json"""
import json, sys, os, collections, math

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
LAM = 1e9

def pct(xs, p):
    xs = [x for x in xs if x is not None]
    if not xs: return None
    xs = sorted(xs); k = (len(xs) - 1) * p; f = int(k); c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

def dist(xs, scale=1.0):
    xs = [x / scale for x in xs if x is not None]
    if not xs: return {"n": 0}
    return {"n": len(xs), "min": min(xs), "p05": pct(xs, .05), "p10": pct(xs, .1), "p25": pct(xs, .25), "p50": pct(xs, .5), "p75": pct(xs, .75), "p90": pct(xs, .9), "p95": pct(xs, .95), "max": max(xs), "mean": sum(xs) / len(xs)}

def rank(xs):
    order = sorted(range(len(xs)), key=lambda i: xs[i]); r = [0] * len(xs); i = 0
    while i < len(xs):
        j = i
        while j + 1 < len(xs) and xs[order[j + 1]] == xs[order[i]]: j += 1
        for k in range(i, j + 1): r[order[k]] = (i + j) / 2
        i = j + 1
    return r

def spearman(xs, ys):
    pairs = [(x, y) for x, y in zip(xs, ys) if x is not None and y is not None]
    if len(pairs) < 10: return None
    rx = rank([p[0] for p in pairs]); ry = rank([p[1] for p in pairs]); n = len(pairs)
    mx = sum(rx) / n; my = sum(ry) / n
    cov = sum((a - mx) * (b - my) for a, b in zip(rx, ry)); vx = sum((a - mx) ** 2 for a in rx); vy = sum((b - my) ** 2 for b in ry)
    return round(cov / math.sqrt(vx * vy), 4) if vx and vy else None

def price_of(e):
    vt = e.get("virtual_token_reserves") or e.get("vtok") or 0; vs = e.get("virtual_sol_reserves") or e.get("vsol") or 0
    return vs / vt if vt else None

def main():
    feats = json.load(open(sys.argv[1])); pa = json.load(open(sys.argv[2])); ctx_dir = sys.argv[3]; cs = json.load(open(sys.argv[4])); out_path = sys.argv[5]
    rows = feats["rows"]
    pos_by_mint = {p["mint"]: p for p in pa["positions"]}
    for r in rows:
        p = pos_by_mint.get(r["mint"], {})
        r["venue"] = p.get("venue"); r["quote_mint"] = p.get("quote_mint"); r["route_buy"] = p.get("route_buy"); r["pump_ix_buy"] = p.get("pump_ix_buy"); r["opcode_buy"] = p.get("opcode_buy")
        r["pnl_gross"] = p.get("pnl_gross"); r["n_buys"] = p.get("n_buys")
        if not r.get("entry_sol"): r["entry_sol"] = p.get("entry_sol_amount") or p.get("buy_sol_gross")
        r["bucket"] = ("AMM" if r["venue"] == "AMM" else "USDC" if (r.get("quote_mint") or "").startswith("EPjFWdd5") or r.get("pump_ix_buy") == "buy_exact_quote_in_v2" else "SLOT0" if r["slot0"] else "CUTIN")
    out = {"covered": feats["covered"], "n_rows": len(rows)}
    # A. buckets
    B = {}
    for b in ("SLOT0", "CUTIN", "AMM", "USDC"):
        g = [r for r in rows if r["bucket"] == b]
        if not g: continue
        B[b] = {"n": len(g), "pnl_wallet_sol": sum(r["pnl_wallet"] for r in g) / LAM, "pnl_gross_sol": sum((r["pnl_gross"] or 0) for r in g) / LAM, "win_rate": sum(1 for r in g if r["pnl_wallet"] > 0) / len(g),
                "hold_slots": dist([r["hold_slots"] for r in g]), "entry_sol": dist([r["entry_sol"] for r in g], LAM), "n_sells_hist": dict(collections.Counter(min(r["n_sells"], 8) for r in g)),
                "route_hist": dict(collections.Counter(f"{r['route_buy']}|{r['pump_ix_buy']}|{r['opcode_buy']}" for r in g)), "pnl_per_position_sol": dist([r["pnl_wallet"] for r in g], LAM),
                "entry_size_hist_sol": dict(collections.Counter(round((r["entry_sol"] or 0) / LAM, 2) for r in g).most_common(12))}
    out["buckets"] = B
    # B. pre-entry trigger features
    T = {}
    for b in ("SLOT0", "CUTIN"):
        g = [r for r in rows if r["bucket"] == b]
        T[b] = {k: dist([r[k] for r in g], LAM if k in ("pre_buy_sol", "pre_sell_sol", "pre_largest_buy", "pre_dev_buy_sol", "pre_rsol_before_entry", "sol_buy_before_entry", "sol_sell_before_entry") else 1.0)
                for k in ("pre_buy_sol", "pre_sell_sol", "pre_largest_buy", "pre_unique_buyers", "pre_n", "pre_n_prev_slot", "pre_n_same_slot", "pre_dev_buy_sol", "pre_rsol_before_entry", "sol_buy_before_entry", "sol_sell_before_entry", "n_events_before_entry", "slots_after_create", "comp_n_same_slot", "comp_ok_before_target")}
        n = len(g)
        T[b]["rules"] = {
            "pre_buy_sol_ge_1SOL": sum(1 for r in g if r["pre_buy_sol"] >= 1e9) / n, "pre_largest_buy_ge_1SOL": sum(1 for r in g if r["pre_largest_buy"] >= 1e9) / n,
            "pre_largest_buy_ge_0.5SOL": sum(1 for r in g if r["pre_largest_buy"] >= 5e8) / n, "pre_unique_buyers_le_2": sum(1 for r in g if r["pre_unique_buyers"] <= 2) / n,
            "pre_unique_buyers_le_3": sum(1 for r in g if r["pre_unique_buyers"] <= 3) / n, "pre_buy_sol_le_0.05SOL": sum(1 for r in g if r["pre_buy_sol"] <= 5e7) / n,
            "first_buyer": sum(1 for r in g if r["first_buyer"]) / n, "dev_buy_present": sum(1 for r in g if r["pre_dev_buy_sol"] > 0) / n,
            "pre_rsol_le_30SOL": sum(1 for r in g if (r["pre_rsol_before_entry"] or 0) <= 30e9) / n, "pre_rsol_le_50SOL": sum(1 for r in g if (r["pre_rsol_before_entry"] or 0) <= 50e9) / n,
            "pre_n_zero": sum(1 for r in g if r["pre_n"] == 0) / n, "pre_sell_sol_gt_pre_buy_sol": sum(1 for r in g if r["pre_sell_sol"] > r["pre_buy_sol"]) / n,
        }
        T[b]["pre_volume_share_prev_slot"] = (sum(r["pre_n_prev_slot"] for r in g) / max(1, sum(r["pre_n"] for r in g)))
        T[b]["pnl_by_pre_largest_buy_bin_sol"] = {}
        for lo, hi in ((0, 0.5), (0.5, 1), (1, 2), (2, 3), (3, 5), (5, 1e9)):
            gg = [r for r in g if lo * LAM <= r["pre_largest_buy"] < hi * LAM]
            if gg: T[b]["pnl_by_pre_largest_buy_bin_sol"][f"{lo}-{hi}"] = {"n": len(gg), "pnl_sol": sum(r["pnl_wallet"] for r in gg) / LAM, "win": sum(1 for r in gg if r["pnl_wallet"] > 0) / len(gg)}
        T[b]["pnl_by_pre_rsol_bin_sol"] = {}
        for lo, hi in ((0, 1), (1, 5), (5, 10), (10, 20), (20, 40), (40, 85), (85, 1e9)):
            gg = [r for r in g if lo * LAM <= (r["pre_rsol_before_entry"] or 0) < hi * LAM]
            if gg: T[b]["pnl_by_pre_rsol_bin_sol"][f"{lo}-{hi}"] = {"n": len(gg), "pnl_sol": sum(r["pnl_wallet"] for r in gg) / LAM, "win": sum(1 for r in gg if r["pnl_wallet"] > 0) / len(gg), "entry_sol_p50": pct([r["entry_sol"] for r in gg], .5) / LAM if gg else None}
    out["triggers"] = T
    # C/D. trigger event detail + latency from token_ctx (which slot held the largest pre-entry buy, txi delta, competitor fees ahead)
    lat = {"SLOT0": collections.defaultdict(list), "CUTIN": collections.defaultdict(list)}
    post_exit = collections.defaultdict(list)
    cheaper_ahead = []; n_ctx = 0
    for r in rows:
        if r["bucket"] not in ("SLOT0", "CUTIN"): continue
        path = os.path.join(ctx_dir, r["mint"] + ".json")
        if not os.path.exists(path): continue
        c = json.load(open(path)); n_ctx += 1
        txs = [t for t in c["txs"] if not t.get("missing") and not t.get("decode_err")]
        es = r["entry_slot"]; et = r["entry_txi"] or 0
        evs = []
        for t in txs:
            if t.get("err") is not None: continue
            for e in t.get("events", []):
                if "sol_amount" in e and e.get("mint") == r["mint"] and e.get("user") != TARGET:
                    evs.append({"slot": t["slot"], "txi": t.get("txi") or 0, "sol": e["sol_amount"], "is_buy": e["is_buy"], "user": e["user"], "pr": price_of(e), "cu_price": t.get("cu_price"), "fee": t.get("fee")})
        pre = [e for e in evs if e["slot"] == es - 1 or (e["slot"] == es and e["txi"] < et)]
        preb = [e for e in pre if e["is_buy"]]
        L = lat[r["bucket"]]
        if preb:
            trig = max(preb, key=lambda e: e["sol"])
            L["trigger_same_slot"].append(1 if trig["slot"] == es else 0)
            if trig["slot"] == es: L["trigger_txi_delta"].append(et - trig["txi"])
            last = max(pre, key=lambda e: (e["slot"], e["txi"]))
            L["last_pre_trade_same_slot"].append(1 if last["slot"] == es else 0)
            if last["slot"] == es: L["last_pre_trade_txi_delta"].append(et - last["txi"])
            L["trigger_sol"].append(trig["sol"]); L["trigger_is_dev"].append(1 if r.get("creator") and trig["user"] == r["creator"] else 0)
        else:
            L["no_pre_buy"].append(1)
        if r["bucket"] == "SLOT0":
            if r.get("txi_after_create") is not None: L["txi_after_create"].append(r["txi_after_create"])
            L["comp_ok_before_target"].append(r["comp_ok_before_target"])
        # competitor txs in entry slot that landed BEFORE the target with a lower priority fee (cheaper ahead)
        my_prio = (r["entry_fee"] or 5000) - 5000
        comp_ahead = [t for t in txs if t["slot"] == es and t.get("signer") != TARGET and (t.get("txi") or 0) < et and t.get("err") is None]
        cheaper = [t for t in comp_ahead if ((t.get("cu_price") or 0) * (t.get("cu_limit") or 200000)) // 1_000_000 < my_prio]
        cheaper_ahead.append({"bucket": r["bucket"], "n_ahead": len(comp_ahead), "n_cheaper_ahead": len(cheaper), "my_prio": my_prio, "my_tip": r["entry_tips"]})
        # post-exit price: max price in (exit_slot, exit_slot+12] vs price at exit
        if r["chunks"]:
            last_chunk = r["chunks"][-1]; px_exit = last_chunk.get("price_after_chunk"); xs_slot = r["entry_slot"] + last_chunk["slot_rel"]
            after = [e["pr"] for e in evs if e["slot"] > xs_slot and e["pr"]]
            if px_exit and after:
                post_exit[r["bucket"]].append(max(after) / px_exit)
                post_exit[r["bucket"] + "_last"].append(after[-1] / px_exit)
    LAT = {}
    for b, L in lat.items():
        LAT[b] = {k: (dist(v) if k not in ("trigger_same_slot", "last_pre_trade_same_slot", "trigger_is_dev", "no_pre_buy") else {"n": len(v), "share": sum(v) / len(v) if v else None}) for k, v in L.items()}
        if "trigger_sol" in L: LAT[b]["trigger_sol"] = dist(L["trigger_sol"], LAM)
    out["latency"] = LAT
    out["latency"]["n_ctx_files_used"] = n_ctx
    ca = {}
    for b in ("SLOT0", "CUTIN"):
        g = [x for x in cheaper_ahead if x["bucket"] == b]
        if g: ca[b] = {"n": len(g), "share_with_any_cheaper_landed_ahead": sum(1 for x in g if x["n_cheaper_ahead"] > 0) / len(g), "n_ahead": dist([x["n_ahead"] for x in g]), "n_cheaper_ahead": dist([x["n_cheaper_ahead"] for x in g])}
    out["cheaper_competitors_ahead"] = ca
    out["post_exit_price_ratio"] = {k: dist(v) for k, v in post_exit.items()}
    # E. size rule
    SZ = {}
    for b in ("SLOT0", "CUTIN"):
        g = [r for r in rows if r["bucket"] == b and r["entry_sol"]]
        SZ[b] = {"size_by_pre_rsol_bin": {}, "size_by_pre_largest_buy_bin": {}, "spearman_size_vs": {"pre_rsol": spearman([r["pre_rsol_before_entry"] for r in g], [r["entry_sol"] for r in g]), "pre_buy_sol": spearman([r["pre_buy_sol"] for r in g], [r["entry_sol"] for r in g]), "pre_largest_buy": spearman([r["pre_largest_buy"] for r in g], [r["entry_sol"] for r in g]), "pre_dev_buy": spearman([r["pre_dev_buy_sol"] for r in g], [r["entry_sol"] for r in g]), "slots_after_create": spearman([r["slots_after_create"] for r in g], [r["entry_sol"] for r in g])}}
        for lo, hi in ((0, 0.5), (0.5, 2), (2, 5), (5, 10), (10, 20), (20, 40), (40, 85), (85, 1e9)):
            gg = [r for r in g if lo * LAM <= (r["pre_rsol_before_entry"] or 0) < hi * LAM]
            if gg: SZ[b]["size_by_pre_rsol_bin"][f"{lo}-{hi}"] = {"n": len(gg), "size_hist": dict(collections.Counter(round(r["entry_sol"] / LAM, 1) for r in gg).most_common(6))}
        for lo, hi in ((0, 0.5), (0.5, 1), (1, 2), (2, 4), (4, 1e9)):
            gg = [r for r in g if lo * LAM <= r["pre_largest_buy"] < hi * LAM]
            if gg: SZ[b]["size_by_pre_largest_buy_bin"][f"{lo}-{hi}"] = {"n": len(gg), "size_hist": dict(collections.Counter(round(r["entry_sol"] / LAM, 1) for r in gg).most_common(6))}
    out["size_rule"] = SZ
    # F. fee benchmark
    FB = {}
    for b in ("SLOT0", "CUTIN", "AMM"):
        g = [r for r in rows if r["bucket"] == b]
        if not g: continue
        prio = [(r["entry_fee"] or 5000) - 5000 for r in g]
        pm = [((r["entry_fee"] - 5000) / r["comp_prio_p90"]) for r in g if r.get("comp_prio_p90") and r["entry_fee"] and r["entry_fee"] > 5000]
        tm = [(r["entry_tips"] / r["comp_tip_p90"]) for r in g if r.get("comp_tip_p90") and r["entry_tips"]]
        tm50 = [(r["entry_tips"] / r["comp_tip_p50"]) for r in g if r.get("comp_tip_p50") and r["entry_tips"]]
        FB[b] = {"n": len(g), "target_prio_fee_lamports": dist(prio), "target_tip_lamports": dist([r["entry_tips"] for r in g]), "prio_zero_share": sum(1 for x in prio if x <= 1) / len(g),
                 "comp_prio_p50": dist([r["comp_prio_p50"] for r in g]), "comp_prio_p90": dist([r["comp_prio_p90"] for r in g]), "comp_prio_p99": dist([r["comp_prio_p99"] for r in g]),
                 "comp_tip_p50": dist([r["comp_tip_p50"] for r in g]), "comp_tip_p90": dist([r["comp_tip_p90"] for r in g]),
                 "prio_multiplier_vs_comp_p90": dist(pm), "tip_multiplier_vs_comp_p90": dist(tm), "tip_multiplier_vs_comp_p50": dist(tm50),
                 "overpaid_gt3x_comp_p90_share": (sum(1 for x in pm if x > 3) / len(pm)) if pm else None,
                 "scaling_spearman_prio_vs": {"pre_buy_sol": spearman([r["pre_buy_sol"] for r in g], prio), "pre_largest_buy": spearman([r["pre_largest_buy"] for r in g], prio), "pre_dev_buy_sol": spearman([r["pre_dev_buy_sol"] for r in g], prio),
                                              "comp_prio_p90": spearman([r["comp_prio_p90"] for r in g], prio), "comp_n_same_slot": spearman([r["comp_n_same_slot"] for r in g], prio), "comp_ok_before_target": spearman([r["comp_ok_before_target"] for r in g], prio),
                                              "entry_sol": spearman([r["entry_sol"] for r in g], prio), "pre_rsol": spearman([r["pre_rsol_before_entry"] for r in g], prio), "slots_after_create": spearman([r["slots_after_create"] for r in g], prio)},
                 "scaling_spearman_tip_vs": {"pre_buy_sol": spearman([r["pre_buy_sol"] for r in g], [r["entry_tips"] for r in g]), "comp_tip_p90": spearman([r["comp_tip_p90"] for r in g], [r["entry_tips"] for r in g]), "entry_sol": spearman([r["entry_sol"] for r in g], [r["entry_tips"] for r in g]), "comp_n_same_slot": spearman([r["comp_n_same_slot"] for r in g], [r["entry_tips"] for r in g])},
                 "prio_by_route": {}}
        for rt in set(f"{r['route_buy']}|{r['pump_ix_buy']}|{r['opcode_buy']}" for r in g):
            gg = [r for r in g if f"{r['route_buy']}|{r['pump_ix_buy']}|{r['opcode_buy']}" == rt]
            FB[b]["prio_by_route"][rt] = {"n": len(gg), "prio": dist([(r["entry_fee"] or 5000) - 5000 for r in gg]), "tip": dist([r["entry_tips"] for r in gg]), "pnl_sol": sum(r["pnl_wallet"] for r in gg) / LAM, "win": sum(1 for r in gg if r["pnl_wallet"] > 0) / len(gg)}
        # prio by entry size
        FB[b]["prio_by_entry_size"] = {}
        for sz, gg in collections.defaultdict(list, {}).items(): pass
        by_sz = collections.defaultdict(list)
        for r in g: by_sz[round((r["entry_sol"] or 0) / LAM, 1)].append((r["entry_fee"] or 5000) - 5000)
        FB[b]["prio_by_entry_size"] = {str(k): dist(v) for k, v in sorted(by_sz.items()) if len(v) >= 10}
        by_pre = collections.defaultdict(list)
        for r in g:
            k = "0" if r["pre_buy_sol"] == 0 else "<1" if r["pre_buy_sol"] < 1e9 else "1-3" if r["pre_buy_sol"] < 3e9 else "3-6" if r["pre_buy_sol"] < 6e9 else "6-12" if r["pre_buy_sol"] < 12e9 else ">=12"
            by_pre[k].append((r["entry_fee"] or 5000) - 5000)
        FB[b]["prio_by_pre_buy_sol_bin"] = {k: dist(v) for k, v in by_pre.items()}
    out["fee_benchmark"] = FB
    # G. exit chunk features by k and by class (single vs multi)
    EX = {}
    for b in ("SLOT0", "CUTIN"):
        g = [r for r in rows if r["bucket"] == b and r["chunks"]]
        EX[b] = {"n": len(g)}
        for cls in ("single", "multi"):
            gg = [r for r in g if (r["n_sells"] == 1) == (cls == "single")]
            ch0 = [r["chunks"][0] for r in gg]; chl = [r["chunks"][-1] for r in gg if len(r["chunks"]) > 1]
            EX[b][cls] = {"n": len(gg), "chunk0": {k: dist([c.get(k) for c in ch0], LAM if k in ("seg_sell_sol", "seg_buy_sol", "cum_buy_sol", "cum_sell_sol", "largest_seg_sell") else 1.0) for k in ("slot_rel", "seg_sell_sol", "seg_buy_sol", "cum_buy_sol", "cum_sell_sol", "R_hold", "price_ratio_before_chunk", "price_ratio_at_chunk", "max_price_ratio_so_far", "completion_pct", "slots_since_last_global_buy", "seg_unique_sellers", "largest_seg_sell")},
                            "last_chunk": {k: dist([c.get(k) for c in chl], LAM if k in ("seg_sell_sol", "cum_sell_sol", "cum_buy_sol") else 1.0) for k in ("slot_rel", "seg_sell_sol", "cum_buy_sol", "cum_sell_sol", "R_hold", "price_ratio_before_chunk", "completion_pct", "slots_since_last_global_buy")},
                            "R_hold_lt1_share_chunk0": (sum(1 for c in ch0 if c.get("R_hold") is not None and c["R_hold"] < 1) / max(1, sum(1 for c in ch0 if c.get("R_hold") is not None)))}
    out["exit_features"] = EX
    # H. create-slot coverage for attempted-but-never-bought mints (from create_slots.json) - fraction with dev buy etc.
    bought = set(r["mint"] for r in rows)
    nb = [v for m, v in cs.items() if m not in bought and not v.get("missing")]
    out["attempted_not_bought"] = {"n": len(nb), "dev_buy_sol": dist([v.get("dev_buy_sol") for v in nb if v.get("dev_buy_sol") is not None], LAM), "is_create_share": sum(1 for v in nb if v.get("is_create")) / max(1, len(nb))}
    bm = [v for m, v in cs.items() if m in bought and not v.get("missing")]
    out["bought_create_info"] = {"n": len(bm), "dev_buy_sol": dist([v.get("dev_buy_sol") for v in bm if v.get("dev_buy_sol") is not None], LAM), "dev_buy_present_share": sum(1 for v in bm if v.get("dev_buy_sol")) / max(1, len(bm)), "create_cu_price": dist([v.get("cu_price") for v in bm if v.get("cu_price")])}
    json.dump(out, open(out_path, "w"), indent=1)
    print(json.dumps({k: out[k] for k in ("covered", "buckets")}, indent=1)[:6000])

main()
