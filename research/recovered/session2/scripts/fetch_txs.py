#!/usr/bin/env python3
"""Batch-fetch raw transactions (json, v0) for a list of signatures -> JSONL (one raw result per line).
Usage: fetch_txs.py <sigs.json|sigs.txt> <out.jsonl> [workers]
Resumable: skips signatures already present in out.jsonl."""
import json, sys, time, urllib.request, os, threading
from concurrent.futures import ThreadPoolExecutor, as_completed

KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
BATCH = 20

def rpc_batch(sigs, retries=8):
    body = json.dumps([{"jsonrpc": "2.0", "id": i, "method": "getTransaction", "params": [s, {"encoding": "json", "maxSupportedTransactionVersion": 0, "commitment": "finalized"}]} for i, s in enumerate(sigs)]).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=90) as r:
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
            print("retry", i, str(e)[:200], file=sys.stderr)
            time.sleep(min(30, 1.0 * (2 ** i)))
    raise RuntimeError("batch failed")

def main():
    src, out = sys.argv[1], sys.argv[2]
    workers = int(sys.argv[3]) if len(sys.argv) > 3 else 6
    if src.endswith(".json"):
        d = json.load(open(src))
        sigs = [x["signature"] for x in (d["sigs"] if isinstance(d, dict) else d)]
    else:
        sigs = [l.strip() for l in open(src) if l.strip()]
    done = set()
    if os.path.exists(out):
        for line in open(out):
            try:
                done.add(json.loads(line)["transaction"]["signatures"][0])
            except Exception:
                pass
    todo = [s for s in sigs if s not in done]
    print(f"total {len(sigs)} done {len(done)} todo {len(todo)}", file=sys.stderr)
    batches = [todo[i:i+BATCH] for i in range(0, len(todo), BATCH)]
    lock = threading.Lock()
    n = 0
    with open(out, "a") as f, ThreadPoolExecutor(max_workers=workers) as ex:
        futs = {ex.submit(rpc_batch, b): b for b in batches}
        for fut in as_completed(futs):
            res = fut.result()
            with lock:
                for s, tx in res.items():
                    if tx is None:
                        f.write(json.dumps({"transaction": {"signatures": [s]}, "missing": True}) + "\n")
                    else:
                        f.write(json.dumps(tx) + "\n")
                n += 1
                if n % 25 == 0:
                    f.flush()
                    print(f"{n}/{len(batches)} batches", file=sys.stderr)
    print("DONE", file=sys.stderr)

main()
