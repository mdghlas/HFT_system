#!/usr/bin/env python3
"""Phase-2 feature extraction over token_ctx/<mint>.json (simulated gRPC replay).
For each target position: creation/slot-0 status, pre-entry sweep (2 slots before + same-slot earlier txs),
hold-window flow (buy/sell volume, R(t) at each chunk, price ratios, completion), competitor fee benchmark in the entry slot.
Usage: analyze_ctx.py positions.json sigs_window.json token_ctx_dir ctx_features.json"""
import json, sys, os, collections, statistics

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
PUMP_FEE_BPS = 125  # 95 protocol + 30 creator (approx, informational)
CURVE_COMPLETE_SOL = 85_000_000_000  # real SOL reserves at migration (approx, informational)

def pct(xs, p):
    if not xs:
        return None
    xs = sorted(xs)
    k = (len(xs) - 1) * p
    f = int(k); c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

def price_of(ev):
    """price in lamports per token unit (raw) from virtual reserves"""
    vt = ev.get("virtual_token_reserves") or 0
    vs = ev.get("virtual_sol_reserves") or 0
    return (vs / vt) if vt else None

def main():
    pos = json.load(open(sys.argv[1]))
    sigs = {s["signature"]: s for s in json.load(open(sys.argv[2]))["sigs"]}
    ctx_dir = sys.argv[3]
    out_path = sys.argv[4]
    rows = []
    covered = 0
    for m, p in pos.items():
        if not p["buys"]:
            continue
        cp = os.path.join(ctx_dir, m + ".json")
        if not os.path.exists(cp):
            continue
        c = json.load(open(cp))
        covered += 1
        txs = [t for t in c["txs"] if not t.get("missing") and not t.get("decode_err")]
        buys = sorted(p["buys"], key=lambda b: (b["slot"], (sigs.get(b["sig"]) or {}).get("transactionIndex") or 0))
        sells = sorted(p["sells"], key=lambda s: (s["slot"], (sigs.get(s["sig"]) or {}).get("transactionIndex") or 0))
        b0 = buys[0]
        b0_txi = (sigs.get(b0["sig"]) or {}).get("transactionIndex")
        entry_slot = b0["slot"]
        create_slot = c.get("create_slot")
        create_tx = next((t for t in txs if t.get("create")), None)
        create_txi = create_tx["txi"] if create_tx else None
        creator = None
        if create_tx:
            creator = create_tx.get("signer")
        # order key
        def okey(t):
            return (t["slot"], t.get("txi") or 0)
        # events flattened with tx info (successful txs only)
        evs = []
        for t in txs:
            if t.get("err") is not None:
                continue
            for e in t.get("events", []):
                if "sol_amount" in e and e.get("mint") == m:
                    evs.append({"slot": t["slot"], "txi": t.get("txi") or 0, "sig": t["sig"], "signer": t["signer"], "user": e.get("user"), "is_buy": e["is_buy"], "sol": e["sol_amount"], "tok": e["token_amount"],
                                "vsol": e.get("virtual_sol_reserves"), "vtok": e.get("virtual_token_reserves"), "rsol": e.get("real_sol_reserves"), "rtok": e.get("real_token_reserves"), "fee": t.get("fee"), "cu_price": t.get("cu_price"), "tips": t.get("tips", [])})
        evs.sort(key=lambda e: (e["slot"], e["txi"]))
        # target's entry event index
        entry_idx = next((i for i, e in enumerate(evs) if e["sig"] == b0["sig"]), None)
        # ---- pre-entry sweep: events in [entry_slot-1, entry_slot] strictly before the target's buy (block order) ----
        pre = [e for e in evs if (e["slot"] == entry_slot - 1) or (e["slot"] == entry_slot and (b0_txi is None or e["txi"] < b0_txi))]
        pre = [e for e in pre if e["sig"] != b0["sig"] and e["user"] != TARGET]
        pre_prev_slot = [e for e in pre if e["slot"] == entry_slot - 1]
        pre_same_slot = [e for e in pre if e["slot"] == entry_slot]
        pre_buys = [e for e in pre if e["is_buy"]]
        pre_sells = [e for e in pre if not e["is_buy"]]
        # all history before entry (within window lo..entry)
        hist_before = [e for e in evs if (e["slot"] < entry_slot) or (e["slot"] == entry_slot and (b0_txi is None or e["txi"] < b0_txi))]
        hist_before = [e for e in hist_before if e["user"] != TARGET]
        # competitor fees in the entry slot (all txs on the token in entry_slot, excluding target)
        comp = [t for t in txs if t["slot"] == entry_slot and t.get("signer") != TARGET]
        comp_prio = [((t.get("cu_price") or 0) * (t.get("cu_limit") or 200000)) // 1_000_000 for t in comp]
        comp_fee = [(t.get("fee") or 0) for t in comp]
        comp_tips = [sum(x["lamports"] for x in t.get("tips", [])) for t in comp if t.get("tips")]
        comp_ok_before = [t for t in comp if t.get("err") is None and (t.get("txi") or 0) < (b0_txi or 0)]
        # ---- hold window ----
        ev_entry = b0.get("event") or {}
        entry_price = price_of(ev_entry) if ev_entry else None
        hold = []
        if entry_idx is not None:
            hold = [e for e in evs[entry_idx + 1:]]
        chunk_feats = []
        cum_buy = 0; cum_sell = 0; n_buy = 0; n_sell = 0
        last_e_idx = 0
        max_price = entry_price or 0
        last_buy_slot = entry_slot
        for k, s in enumerate(sells):
            s_txi = (sigs.get(s["sig"]) or {}).get("transactionIndex") or 0
            # events between previous chunk and this chunk (block order), excluding target
            seg = []
            while last_e_idx < len(hold):
                e = hold[last_e_idx]
                if (e["slot"], e["txi"]) < (s["slot"], s_txi):
                    if e["user"] != TARGET:
                        seg.append(e)
                    last_e_idx += 1
                else:
                    break
            for e in seg:
                if e["is_buy"]:
                    cum_buy += e["sol"]; n_buy += 1; last_buy_slot = e["slot"]
                else:
                    cum_sell += e["sol"]; n_sell += 1
                pr = price_of(e)
                if pr and pr > max_price:
                    max_price = pr
            sev = s.get("event") or {}
            s_price = price_of(sev) if sev else None
            # price just before the chunk: last event price in seg or entry
            pre_chunk_price = price_of(seg[-1]) if seg else (chunk_feats[-1]["price_after_chunk"] if chunk_feats else entry_price)
            chunk_feats.append({
                "k": k, "slot_rel": s["slot"] - entry_slot, "opcode": s.get("opcode"), "tokens_sold": -s.get("tok_delta", 0), "sol_out": sev.get("sol_amount") or sev.get("user_quote_amount_out") or sev.get("quote_amount_out"),
                "seg_buys": sum(1 for e in seg if e["is_buy"]), "seg_sells": sum(1 for e in seg if not e["is_buy"]), "seg_buy_sol": sum(e["sol"] for e in seg if e["is_buy"]), "seg_sell_sol": sum(e["sol"] for e in seg if not e["is_buy"]),
                "cum_buy_sol": cum_buy, "cum_sell_sol": cum_sell, "R_hold": (cum_buy / (cum_sell + 1e-9)) if (cum_buy or cum_sell) else None,
                "price_ratio_before_chunk": (pre_chunk_price / entry_price) if (entry_price and pre_chunk_price) else None,
                "price_ratio_at_chunk": (s_price / entry_price) if (entry_price and s_price) else None,
                "max_price_ratio_so_far": (max_price / entry_price) if entry_price else None,
                "price_after_chunk": s_price,
                "rsol_after_chunk": sev.get("real_sol_reserves"), "completion_pct": (sev.get("real_sol_reserves") / CURVE_COMPLETE_SOL * 100) if sev.get("real_sol_reserves") is not None else None,
                "slots_since_last_global_buy": s["slot"] - last_buy_slot,
                "seg_unique_buyers": len(set(e["user"] for e in seg if e["is_buy"])),
                "seg_unique_sellers": len(set(e["user"] for e in seg if not e["is_buy"])),
                "largest_seg_sell": max((e["sol"] for e in seg if not e["is_buy"]), default=0),
                "largest_seg_buy": max((e["sol"] for e in seg if e["is_buy"]), default=0),
            })
        # activity after exit (did price go up after the target left? informational)
        rows.append({
            "mint": m, "entry_slot": entry_slot, "entry_txi": b0_txi, "create_slot": create_slot, "create_txi": create_txi, "creator": creator,
            "slot0": (create_slot == entry_slot) if create_slot else None, "slots_after_create": (entry_slot - create_slot) if create_slot else None,
            "txi_after_create": (b0_txi - create_txi) if (b0_txi is not None and create_txi is not None and create_slot == entry_slot) else None,
            "n_events_before_entry": len(hist_before), "sol_buy_before_entry": sum(e["sol"] for e in hist_before if e["is_buy"]), "sol_sell_before_entry": sum(e["sol"] for e in hist_before if not e["is_buy"]),
            "first_buyer": len([e for e in hist_before if e["is_buy"]]) == 0,
            "pre_n": len(pre), "pre_n_prev_slot": len(pre_prev_slot), "pre_n_same_slot": len(pre_same_slot), "pre_buy_sol": sum(e["sol"] for e in pre_buys), "pre_sell_sol": sum(e["sol"] for e in pre_sells),
            "pre_unique_buyers": len(set(e["user"] for e in pre_buys)), "pre_largest_buy": max((e["sol"] for e in pre_buys), default=0),
            "pre_dev_buy_sol": sum(e["sol"] for e in pre_buys if creator and e["user"] == creator),
            "pre_rsol_before_entry": (ev_entry.get("real_sol_reserves") - ev_entry.get("sol_amount")) if ev_entry.get("real_sol_reserves") is not None and ev_entry.get("sol_amount") is not None else None,
            "entry_sol": ev_entry.get("sol_amount"), "entry_route": b0["route"], "entry_opcode": b0.get("opcode"), "entry_pump_ix": b0.get("pump_ix"),
            "entry_fee": b0["fee"], "entry_cu_price": b0.get("cu_price"), "entry_tips": sum(t["lamports"] for t in (b0.get("tips") or [])),
            "comp_n_same_slot": len(comp), "comp_ok_before_target": len(comp_ok_before),
            "comp_prio_p50": pct(comp_prio, .5), "comp_prio_p75": pct(comp_prio, .75), "comp_prio_p90": pct(comp_prio, .9), "comp_prio_p99": pct(comp_prio, .99),
            "comp_tip_p50": pct(comp_tips, .5), "comp_tip_p75": pct(comp_tips, .75), "comp_tip_p90": pct(comp_tips, .9), "comp_tip_p99": pct(comp_tips, .99), "comp_tip_n": len(comp_tips),
            "n_sells": len(sells), "hold_slots": (sells[-1]["slot"] - entry_slot) if sells else None,
            "hold_total_buy_sol": cum_buy, "hold_total_sell_sol": cum_sell, "hold_n_buy": n_buy, "hold_n_sell": n_sell,
            "chunks": chunk_feats,
            "pnl_wallet": sum(s.get("sol_delta") or 0 for s in sells) + sum(b.get("sol_delta") or 0 for b in buys),
            "ctx_n_txs": c["n_sigs"], "ctx_capped": c.get("capped"),
        })
    json.dump({"covered": covered, "rows": rows}, open(out_path, "w"))
    # summary
    s0 = [r for r in rows if r["slot0"]]
    cut = [r for r in rows if r["slot0"] is False]
    print(f"covered {covered}; slot0 {len(s0)}; cut-in {len(cut)}; unknown {len(rows)-len(s0)-len(cut)}")
    for name, grp in (("slot0", s0), ("cutin", cut)):
        if not grp:
            continue
        print(name, "pnl_wallet_sum", sum(r["pnl_wallet"] for r in grp), "win", sum(1 for r in grp if r["pnl_wallet"] > 0) / len(grp),
              "pre_buy_sol p50", pct([r["pre_buy_sol"] for r in grp], .5), "p90", pct([r["pre_buy_sol"] for r in grp], .9),
              "pre_largest_buy p50", pct([r["pre_largest_buy"] for r in grp], .5), "pre_unique_buyers p50", pct([r["pre_unique_buyers"] for r in grp], .5),
              "first_buyer share", sum(1 for r in grp if r["first_buyer"]) / len(grp),
              "entry_sol p50", pct([r["entry_sol"] or 0 for r in grp], .5))
    print("txi_after_create hist", collections.Counter(min(r["txi_after_create"], 30) for r in s0 if r["txi_after_create"] is not None).most_common(15))
    print("slots_after_create hist", collections.Counter(min(r["slots_after_create"], 50) for r in rows if r["slots_after_create"] is not None).most_common(20))
    tipratio = [r["entry_tips"] / r["comp_tip_p90"] for r in rows if r.get("comp_tip_p90") and r["entry_tips"]]
    print("tip multiplier (target tip / competitor p90 tip): p50", pct(tipratio, .5), "p90", pct(tipratio, .9), "n", len(tipratio))
    prioratio = [(r["entry_fee"] - 5000) / r["comp_prio_p90"] for r in rows if r.get("comp_prio_p90") and r["entry_fee"] and r["entry_fee"] > 5000]
    print("prio multiplier (target prio fee / competitor p90 prio): p50", pct(prioratio, .5), "p90", pct(prioratio, .9), "n", len(prioratio))

main()
