#!/usr/bin/env python3
"""Per-token global context fetch v2 using Helius getTransactionsForAddress (slot-filtered, full txs, ascending).
For each position (mint): fetch all txs touching the MINT in [entry_slot - PRE_SLOTS, exit_slot + POST_SLOTS]
(or entry + MAX_HOLD_SLOTS when no exit), plus the token's first-ever tx (creation). Compact-decode.
Output: token_ctx/<mint>.json (resumable).
Usage: fetch_token_ctx2.py positions.json token_ctx_dir [workers] [max_pages]"""
import json, sys, os, time, urllib.request, threading
from concurrent.futures import ThreadPoolExecutor, as_completed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import decode as D
from fetch_token_ctx import compact  # reuse compact decoder
D.load_idl_discs("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl", "/home/mdghlas/hft_system_decoded/docs/idls/pumpfunammprogram_idl")

KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
PRE_SLOTS = 3
POST_SLOTS = 2
MAX_HOLD_SLOTS = 400

def rpc(method, params, retries=8):
    body = json.dumps({"jsonrpc": "2.0", "id": "1", "method": method, "params": params}).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=180) as r:
                d = json.loads(r.read())
            if "error" in d:
                raise RuntimeError(d["error"])
            return d["result"]
        except Exception as e:
            time.sleep(min(30, 1.5 * (2 ** i)))
    raise RuntimeError(f"rpc failed {method}")

def do_token(mint, pos, outdir, max_pages):
    path = os.path.join(outdir, mint + ".json")
    if os.path.exists(path):
        return mint, "skip"
    entry_slot = min(b["slot"] for b in pos["buys"]) if pos["buys"] else min(s["slot"] for s in pos["sells"])
    exit_slot = max(s["slot"] for s in pos["sells"]) if pos["sells"] else None
    last_buy = max(b["slot"] for b in pos["buys"]) if pos["buys"] else entry_slot
    lo = entry_slot - PRE_SLOTS
    hi = (exit_slot + POST_SLOTS) if exit_slot else (last_buy + MAX_HOLD_SLOTS)
    # creation tx (first ever)
    first = rpc("getTransactionsForAddress", [mint, {"transactionDetails": "signatures", "limit": 1, "sortOrder": "asc"}])
    first_tx = (first.get("data") or [None])[0] if first else None
    # window txs
    txs = []
    token = None
    pages = 0
    capped = False
    while True:
        params = {"transactionDetails": "full", "limit": 1000, "sortOrder": "asc", "encoding": "json", "maxSupportedTransactionVersion": 0, "filters": {"slot": {"gte": lo, "lte": hi}}}
        if token:
            params["paginationToken"] = token
        res = rpc("getTransactionsForAddress", [mint, params])
        pages += 1
        data = (res or {}).get("data") or []
        for tx in data:
            meta = {"signature": tx["transaction"]["signatures"][0], "slot": tx.get("slot"), "transactionIndex": tx.get("transactionIndex")}
            txs.append(compact(tx, meta))
        token = (res or {}).get("paginationToken")
        if not token or len(data) < 1000:
            break
        if pages >= max_pages:
            capped = True
            break
    txs.sort(key=lambda r: (r.get("slot", 0), r.get("txi") or 0))
    out = {"mint": mint, "entry_slot": entry_slot, "exit_slot": exit_slot, "lo": lo, "hi": hi, "pages": pages, "n_sigs": len(txs), "capped": capped,
           "first_tx": first_tx, "create_slot": (first_tx or {}).get("slot"), "txs": txs}
    tmp = path + ".tmp"
    json.dump(out, open(tmp, "w"))
    os.replace(tmp, path)
    return mint, f"{len(txs)} txs, pages {pages}, create_slot {(first_tx or {}).get('slot')} entry {entry_slot}"

def main():
    src, outdir = sys.argv[1], sys.argv[2]
    workers = int(sys.argv[3]) if len(sys.argv) > 3 else 4
    max_pages = int(sys.argv[4]) if len(sys.argv) > 4 else 6
    os.makedirs(outdir, exist_ok=True)
    pos = json.load(open(src))
    items = [(m, p) for m, p in pos.items() if p["buys"]]
    items.sort(key=lambda mp: min(b["slot"] for b in mp[1]["buys"]))
    print(f"tokens {len(items)}", file=sys.stderr, flush=True)
    n = 0
    with ThreadPoolExecutor(max_workers=workers) as ex:
        futs = [ex.submit(do_token, m, p, outdir, max_pages) for m, p in items]
        for fut in as_completed(futs):
            try:
                m, msg = fut.result()
            except Exception as e:
                m, msg = "?", f"ERR {e}"
            n += 1
            if n % 25 == 0 or msg.startswith("ERR"):
                print(f"{n}/{len(items)} {m[:8]} {msg}", file=sys.stderr, flush=True)
    print("DONE", file=sys.stderr, flush=True)

main()
