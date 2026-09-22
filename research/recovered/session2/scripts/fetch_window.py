#!/usr/bin/env python3
"""Fetch every transaction touching ADDR in [LO, HI] slots via Helius getTransactionsForAddress
(full txs, ascending, 1000/page). Each output line = raw getTransaction-style json + "transactionIndex".
Resumable via <out>.state (pagination token). Usage: fetch_window.py ADDR LO HI out.jsonl"""
import json, sys, os, time, urllib.request

KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"

def rpc(method, params, retries=10):
    body = json.dumps({"jsonrpc": "2.0", "id": "1", "method": method, "params": params}).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=300) as r:
                d = json.loads(r.read())
            if "error" in d:
                raise RuntimeError(d["error"])
            return d["result"]
        except Exception as e:
            print("retry", i, str(e)[:300], file=sys.stderr, flush=True)
            time.sleep(min(60, 2.0 * (2 ** i)))
    raise RuntimeError(f"rpc failed {method}")

def main():
    addr, lo, hi, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
    state = out + ".state"
    token = None
    n = 0
    if os.path.exists(state):
        st = json.load(open(state))
        token = st.get("token"); n = st.get("n", 0)
        if st.get("done"):
            print("already done", file=sys.stderr); return
    pages = 0
    with open(out, "a") as f:
        while True:
            params = {"transactionDetails": "full", "limit": 1000, "sortOrder": "asc", "encoding": "json",
                      "maxSupportedTransactionVersion": 0, "filters": {"slot": {"gte": lo, "lte": hi}}}
            if token:
                params["paginationToken"] = token
            res = rpc("getTransactionsForAddress", [addr, params])
            data = (res or {}).get("data") or []
            for tx in data:
                f.write(json.dumps(tx) + "\n")
            f.flush()
            n += len(data); pages += 1
            token = (res or {}).get("paginationToken")
            last_slot = data[-1].get("slot") if data else None
            print(f"page {pages}: +{len(data)} total {n} last_slot {last_slot} token {token}", file=sys.stderr, flush=True)
            json.dump({"token": token, "n": n, "done": not token or len(data) < 1000}, open(state, "w"))
            if not token or len(data) < 1000:
                break
    print(f"DONE total {n}", file=sys.stderr, flush=True)

main()
