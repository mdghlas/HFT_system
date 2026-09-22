#!/usr/bin/env python3
"""Per-token global context fetch (simulated gRPC replay).
For each position: page getSignaturesForAddress(mint) back to (entry_slot - PRE_SLOTS) and fetch every tx
in [entry_slot - PRE_SLOTS, exit_slot + POST_SLOTS] (or entry+MAX_HOLD if no exit), decode to compact records.
Also records the oldest signature seen (creation tx if history < pages).
Output: token_ctx/<mint>.json  (resumable: skips existing)
Usage: fetch_token_ctx.py positions.json token_ctx_dir [workers] [max_txs_per_token]"""
import json, sys, os, time, urllib.request, threading, struct
from concurrent.futures import ThreadPoolExecutor, as_completed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import decode as D
D.load_idl_discs("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl", "/home/mdghlas/hft_system_decoded/docs/idls/pumpfunammprogram_idl")

KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
PRE_SLOTS = 3
POST_SLOTS = 2
MAX_HOLD_SLOTS = 400   # if no exit found, replay this many slots after entry
BATCH = 20
KNOWN_TIP_PREFIXES = ("node1", "4ACfpUFo", "D2L6yPZ2", "9bnz4RSh", "5VY91ws6", "2nyhqdwK", "2q5pghRs", "wyvPkWjV", "3KCKozbA", "4vieeGHP", "4TQLFNWK",
                      "96gYZGLn", "HFqU5x63", "Cw8CFyM9", "ADaUMid9", "DfXygSm4", "ADuUkR4v", "DttWaMuV", "3AVi9Tg9", "TEMPaMeC", "noz", "LandXXxD", "J4cL8c22", "b1oomst2", "Sp1x2Aqp",
                      "astra", "FjmZZrFv", "Gywj98op", "6No2i3aa", "Eb2KpSC8", "FCjUJZ1q", "ENxTWFhs", "6rYLG55Q", "Cix2bHfq", "Nextb", "NexTb", "NeXTBLoC", "HWEoBxYs", "95cfoy47", "3UQUKjhM", "FogxVNs6")
_lock = threading.Lock()
_last429 = [0.0]

def rpc(method, params, retries=8):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=90) as r:
                d = json.loads(r.read())
            if "error" in d:
                raise RuntimeError(d["error"])
            return d["result"]
        except Exception as e:
            time.sleep(min(30, 1.0 * (2 ** i)))
    raise RuntimeError(f"rpc failed {method}")

def rpc_batch(sigs, retries=8):
    body = json.dumps([{"jsonrpc": "2.0", "id": i, "method": "getTransaction", "params": [s, {"encoding": "json", "maxSupportedTransactionVersion": 0}]} for i, s in enumerate(sigs)]).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=120) as r:
                d = json.loads(r.read())
            if isinstance(d, dict) and "error" in d:
                raise RuntimeError(d["error"])
            out = {}
            for item in d:
                if "result" in item:
                    out[sigs[item["id"]]] = item["result"]
                else:
                    raise RuntimeError(item.get("error"))
            return out
        except Exception as e:
            time.sleep(min(30, 1.0 * (2 ** i)))
    raise RuntimeError("batch failed")

def compact(tx, sig_meta):
    """Compact decoded record for a global tx on the token."""
    if tx is None:
        return {"sig": sig_meta["signature"], "missing": True}
    try:
        rec = D.decode_tx(tx)
    except Exception as e:
        return {"sig": sig_meta["signature"], "slot": sig_meta["slot"], "decode_err": str(e)}
    keys = rec["keys"]
    msg = tx["transaction"]["message"]
    n_sign = msg["header"]["numRequiredSignatures"]
    out = {"sig": rec["sig"], "slot": rec["slot"], "txi": sig_meta.get("transactionIndex"), "bt": rec["blockTime"], "err": rec["err"], "fee": rec["fee"], "cu": rec["cu"],
           "signer": keys[0], "signers": keys[:n_sign], "cu_limit": None, "cu_price": None, "tips": [], "top_progs": [], "trades": [], "events": []}
    for t in rec["top"]:
        p = t["program"]
        out["top_progs"].append(p[:8])
        if p == D.CB:
            if t.get("kind") == "SetComputeUnitLimit":
                out["cu_limit"] = t["units"]
            elif t.get("kind") == "SetComputeUnitPrice":
                out["cu_price"] = t["micro_lamports"]
        elif p == D.SYS and t.get("kind") == "Transfer" and t["to"].startswith(KNOWN_TIP_PREFIXES):
            out["tips"].append({"to": t["to"], "lamports": t["lamports"]})
        elif p in (D.PUMP, D.AMM) and t.get("ix") and t["ix"] not in ("anchor_event",):
            out["trades"].append({"depth": 1, "prog": t.get("prog"), "ix": t["ix"], "args": t.get("args_hex"), "accts": t.get("accounts", [])[:8]})
    for idx, lst in rec["inner"].items():
        for t in lst:
            p = t["program"]
            if p == D.SYS and t.get("kind") == "Transfer" and t.get("to", "").startswith(KNOWN_TIP_PREFIXES):
                out["tips"].append({"to": t["to"], "lamports": t["lamports"], "inner": True})
            if p in (D.PUMP, D.AMM):
                if t.get("ix") == "anchor_event":
                    if t.get("event") == "TradeEvent":
                        tr = t["trade"]
                        out["events"].append({k: tr.get(k) for k in ("mint", "sol_amount", "token_amount", "is_buy", "user", "timestamp", "virtual_sol_reserves", "virtual_token_reserves", "real_sol_reserves", "real_token_reserves", "fee", "creator_fee")})
                    else:
                        out["events"].append({"event": t.get("event"), "prog": "AMM" if p == D.AMM else "PUMP", "data_hex": t["data_hex"][16:16+2*120]})
                elif t.get("ix"):
                    out["trades"].append({"depth": t.get("stack"), "prog": t.get("prog"), "ix": t["ix"], "args": t.get("args_hex"), "accts": t.get("accounts", [])[:8], "parent": keys[msg["instructions"][int(idx)]["programIdIndex"]][:8] if int(idx) < len(msg["instructions"]) else None})
    # also capture pump create instructions at top or inner level
    for t in rec["top"]:
        if t["program"] == D.PUMP and t.get("ix") in ("create", "create_v2"):
            out["create"] = True
    for idx, lst in rec["inner"].items():
        for t in lst:
            if t["program"] == D.PUMP and t.get("ix") in ("create", "create_v2"):
                out["create"] = True
    return out

def do_token(mint, pos, outdir, max_txs):
    path = os.path.join(outdir, mint + ".json")
    if os.path.exists(path):
        return mint, "skip"
    entry_slot = min(b["slot"] for b in pos["buys"]) if pos["buys"] else min(s["slot"] for s in pos["sells"])
    exit_slot = max(s["slot"] for s in pos["sells"]) if pos["sells"] else None
    last_buy = max(b["slot"] for b in pos["buys"]) if pos["buys"] else entry_slot
    lo = entry_slot - PRE_SLOTS
    hi = (exit_slot + POST_SLOTS) if exit_slot else (last_buy + MAX_HOLD_SLOTS)
    # page signatures back from newest until slot < lo
    sigs = []
    before = None
    pages = 0
    oldest = None
    exhausted = False
    while True:
        params = [mint, {"limit": 1000}]
        if before:
            params[1]["before"] = before
        res = rpc("getSignaturesForAddress", params)
        pages += 1
        if not res:
            exhausted = True
            break
        for s in res:
            if lo <= s["slot"] <= hi:
                sigs.append(s)
        oldest = res[-1]
        if res[-1]["slot"] < lo:
            break
        if len(res) < 1000:
            exhausted = True
            break
        before = res[-1]["signature"]
        if pages > 40:
            break
    capped = False
    if len(sigs) > max_txs:
        # keep pre-entry + earliest part of hold window fully, then sample
        sigs.sort(key=lambda s: (s["slot"], s.get("transactionIndex") or 0))
        sigs = sigs[:max_txs]
        capped = True
    # fetch
    recs = []
    for i in range(0, len(sigs), BATCH):
        b = sigs[i:i+BATCH]
        got = rpc_batch([s["signature"] for s in b])
        for s in b:
            recs.append(compact(got.get(s["signature"]), s))
    recs.sort(key=lambda r: (r.get("slot", 0), r.get("txi") or 0))
    out = {"mint": mint, "entry_slot": entry_slot, "exit_slot": exit_slot, "lo": lo, "hi": hi, "pages": pages, "n_sigs": len(sigs), "capped": capped,
           "history_exhausted": exhausted, "oldest_seen": oldest, "txs": recs}
    tmp = path + ".tmp"
    json.dump(out, open(tmp, "w"))
    os.replace(tmp, path)
    return mint, f"{len(sigs)} txs, pages {pages}, exhausted {exhausted}"

def main():
    src, outdir = sys.argv[1], sys.argv[2]
    workers = int(sys.argv[3]) if len(sys.argv) > 3 else 4
    max_txs = int(sys.argv[4]) if len(sys.argv) > 4 else 2500
    os.makedirs(outdir, exist_ok=True)
    pos = json.load(open(src))
    items = [(m, p) for m, p in pos.items() if p["buys"]]
    # prioritize: earliest entry first (deterministic)
    items.sort(key=lambda mp: min(b["slot"] for b in mp[1]["buys"]))
    print(f"tokens {len(items)}", file=sys.stderr)
    n = 0
    with ThreadPoolExecutor(max_workers=workers) as ex:
        futs = [ex.submit(do_token, m, p, outdir, max_txs) for m, p in items]
        for fut in as_completed(futs):
            try:
                m, msg = fut.result()
            except Exception as e:
                m, msg = "?", f"ERR {e}"
            n += 1
            if n % 20 == 0 or msg.startswith("ERR"):
                print(f"{n}/{len(items)} {m[:8]} {msg}", file=sys.stderr)
    print("DONE", file=sys.stderr)

if __name__ == "__main__":
    main()
