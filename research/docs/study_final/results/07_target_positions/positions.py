#!/usr/bin/env python3
"""The target's positions (TARGET_EXIT_TRIGGER_PLAN.md section 3) from decoded3.jsonl, joined to our rows and
tails on the same coin. Writes positions.jsonl (one line per position), positions_summary.json, and the list of
positions the recordings do not cover (for the RPC fetch of B.4).

Position: his landed transactions per mint in (slot, txi) order; opens at a landed buy while none is open;
closes at the landed sell that leaves tok_post == 0 (or keep == 0); a landed buy while open marks re-entry.
Chunk share = (tok_pre - tok_post) / tok_pre. Exit type from the first landed sell: D (>= 95%), L40 / L35 /
L30 (+-1 point), other. Failed transactions of the mint inside the window are attached (attempt vs skip;
fees). Market join: the row on the mint whose trigger slot s lies in [entry - 30, entry], latest; covered
when the final exit slot <= s + 90 and the tail exists; slot offset k = event_slot - s."""
import gzip, json, os, sys, collections, datetime
D = os.path.dirname(os.path.abspath(__file__)); DL = os.path.join(os.path.dirname(D), "00_data_layer")
DEC = "/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl"
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
V1_TARGET_TS = int(datetime.datetime(2026, 9, 16, 4, 33, 41, tzinfo=datetime.timezone.utc).timestamp())

def exit_type(share):
    if share is None: return "none"
    p = round(share * 100)
    if p >= 95: return "D"
    for t in (40, 35, 30):
        if abs(p - t) <= 1: return f"L{t}"
    return "other"

def share_of(s):
    """sold share of a chunk; None unless both balances are known and tok_pre > 0 (tok_post may be None on v1 rows)"""
    a, b = s.get("tok_pre"), s.get("tok_post")
    if a is None or a <= 0: return None
    if b is None:
        # the token account was closed in the same transaction (keep == 0, close_account): everything was sold.
        # 3,329 of his landed sells look like this; 0 have tok_post missing for any other reason (checked 2026-09-16).
        return 1.0 if (s.get("keep") == 0 and s.get("close_account")) else None
    return (a - b) / a

def main():
    his = []
    with open(DEC) as fh:
        for line in fh:
            try: r = json.loads(line)
            except Exception: continue
            if not r.get("ours") or not r.get("mint"): continue
            his.append(r)
    his.sort(key=lambda r: (r["slot"], r.get("txi") or 0))
    by_mint = collections.defaultdict(list)
    for r in his: by_mint[r["mint"]].append(r)
    positions = []; cnt = collections.Counter()
    for mint, txs in by_mint.items():
        cur = None
        for r in txs:
            if not r["landed"]:
                if cur is not None: cur["failed"].append(r)
                continue
            if r.get("kind") == "buy":
                if cur is None:
                    cur = {"mint": mint, "entry": r, "buys": [r], "sells": [], "failed": [], "reentry": False}
                else:
                    cur["buys"].append(r); cur["reentry"] = True
            elif r.get("kind") == "sell":
                if cur is None: cnt["sell_without_open"] += 1; continue
                cur["sells"].append(r)
                closed = (r.get("tok_post") == 0) or (r.get("keep") == 0)
                if closed:
                    positions.append(cur); cur = None
        if cur is not None: cnt["open_at_end"] += 1; cur["unclosed"] = True; positions.append(cur)
    # rows on his mints: (m) -> [(s, lead_u, lead_txi, lane, venue, in_scope, has vectors)]
    rows = collections.defaultdict(list); tails = {}
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line)
            if r["m"] in by_mint:
                rows[r["m"]].append((r["s"], r["lead_u"], r["lead_txi"], r["lane"], r["venue"], r["in_scope"], r.get("age")))
    with gzip.open(os.path.join(DL, "tails_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            t = json.loads(line)
            if t["m"] in by_mint: tails[(t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])] = True
    for v in rows.values(): v.sort()
    out = open(os.path.join(D, "positions.jsonl"), "w"); uncovered = []
    for i, p in enumerate(positions):
        e = p["entry"]; entry_slot = e["slot"]
        sells = p["sells"]; first = sells[0] if sells else None
        share = share_of(first) if first else None
        exit_slot = sells[-1]["slot"] if sells else None
        chunks = [{"slot": s["slot"], "txi": s.get("txi"), "share": share_of(s),
                   "tok_pre": s.get("tok_pre"), "tok_post": s.get("tok_post"), "keep": s.get("keep"), "route": s.get("route"), "venue": s.get("venue"),
                   "lane": s.get("lane"), "fee": s.get("fee"), "tip": s.get("tip_total"), "v": s.get("tx_version"), "sig": s["signature"][:16]} for s in sells]
        cand = [x for x in rows.get(p["mint"], []) if entry_slot - 30 <= x[0] <= entry_slot]
        joined = cand[-1] if cand else None
        covered = False; key = None
        if joined is not None and exit_slot is not None:
            key = (joined[3], p["mint"], joined[0], joined[1], joined[2])
            covered = (exit_slot <= joined[0] + 90) and key in tails
        rec = {"id": i, "mint": p["mint"], "entry_slot": entry_slot, "entry_txi": e.get("txi"), "entry_route": e.get("route"), "entry_venue": e.get("venue"),
               "entry_lane": e.get("lane"), "signal_id": e.get("signal_id"), "size_lam": e.get("size"), "entry_fee": e.get("fee"), "entry_tip": e.get("tip_total"),
               "entry_v": e.get("tx_version"), "entry_bt": e.get("blockTime"), "trigger_wallet": e.get("trigger_wallet"), "trigger_snapshot": e.get("trigger_snapshot"),
               "n_buys": len(p["buys"]), "reentry": p["reentry"], "unclosed": p.get("unclosed", False),
               "buy_sol_total": sum((b.get("size") or 0) for b in p["buys"] if (b.get("quote_mint") in ("SOL", None))) / 1e9,
               "quote_mint": e.get("quote_mint"), "first_share": share, "exit_type": exit_type(share) if not p.get("unclosed") else "unclosed",
               "n_chunks": len(sells), "exit_slot": exit_slot, "hold_slots": (exit_slot - entry_slot) if exit_slot is not None else None,
               "chunks": chunks, "failed": [{"slot": f["slot"], "kind": f.get("kind"), "route": f.get("route"), "fee": f.get("fee"), "err": (f.get("err") or "")[:60], "v": f.get("tx_version")} for f in p["failed"]],
               "row": {"lane": joined[3], "s": joined[0], "lead_u": joined[1], "lead_txi": joined[2], "venue": joined[4], "in_scope": joined[5], "age": joined[6]} if joined else None,
               "covered": covered, "has_tail": bool(key and key in tails), "final_k": (exit_slot - joined[0]) if (joined and exit_slot is not None) else None,
               "v1_exit_window": bool(e.get("blockTime") and e["blockTime"] >= V1_TARGET_TS)}
        out.write(json.dumps(rec, separators=(",", ":")) + "\n")
        if not covered and not p.get("unclosed") and e.get("venue") == "pump_curve":
            uncovered.append({"id": i, "mint": p["mint"], "from_slot": entry_slot - 1, "to_slot": exit_slot, "slots": exit_slot - entry_slot + 1, "has_row": joined is not None, "final_k": rec["final_k"]})
    out.close()
    n = len(positions)
    summ = {"definition": __doc__, "n_positions": n, "counts": dict(cnt),
            "by_exit_type": dict(collections.Counter(exit_type(share_of(s[0]) if s else None) if not p.get("unclosed") else "unclosed" for p in positions for s in [p["sells"]])),
            "by_entry_venue": dict(collections.Counter(p["entry"].get("venue") for p in positions)),
            "by_entry_lane": dict(collections.Counter(p["entry"].get("lane") for p in positions)),
            "reentry": sum(1 for p in positions if p["reentry"]),
            "covered": sum(1 for p in positions if not p.get("unclosed")) , "uncovered_pump_curve": len(uncovered),
            "uncovered_slots_total": sum(u["slots"] for u in uncovered), "uncovered_with_row": sum(1 for u in uncovered if u["has_row"])}
    # coverage detail
    cov = collections.Counter()
    for line in open(os.path.join(D, "positions.jsonl")):
        r = json.loads(line); cov[(r["entry_venue"], "covered" if r["covered"] else ("row_no_tail_or_beyond90" if r["row"] else "no_row"))] += 1
    summ["coverage"] = {f"{a}|{b}": v for (a, b), v in sorted(cov.items(), key=str)}
    json.dump(summ, open(os.path.join(D, "positions_summary.json"), "w"), indent=1)
    json.dump(uncovered, open(os.path.join(D, "uncovered_positions.json"), "w"))
    print(json.dumps({k: v for k, v in summ.items() if k != "definition"}, indent=1))

if __name__ == "__main__":
    main()
