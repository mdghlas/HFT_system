#!/usr/bin/env python3
"""Page getSignaturesForAddress for the target wallet backwards until we pass the window start.
Saves every signature whose blockTime falls in [START, END) to sigs_window.json."""
import json, sys, time, urllib.request

KEY = open('.helius_key').read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
ADDR = sys.argv[1] if len(sys.argv) > 1 else "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
START = int(sys.argv[2]) if len(sys.argv) > 2 else 1788220800   # 2026-09-01 00:00:00 UTC
END = int(sys.argv[3]) if len(sys.argv) > 3 else 1788393600     # 2026-09-03 00:00:00 UTC
OUT = sys.argv[4] if len(sys.argv) > 4 else "sigs_window.json"

def rpc(method, params, retries=6):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=60) as r:
                d = json.loads(r.read())
            if "error" in d:
                raise RuntimeError(d["error"])
            return d["result"]
        except Exception as e:
            print("retry", i, e, file=sys.stderr)
            time.sleep(1.5 * (i + 1))
    raise RuntimeError("rpc failed")

before = None
kept = []
pages = 0
total = 0
while True:
    params = [ADDR, {"limit": 1000}]
    if before:
        params[1]["before"] = before
    res = rpc("getSignaturesForAddress", params)
    pages += 1
    if not res:
        break
    total += len(res)
    for s in res:
        bt = s.get("blockTime") or 0
        if START <= bt < END:
            kept.append(s)
    last = res[-1]
    print(f"page {pages}: {len(res)} sigs, last slot {last['slot']} time {last.get('blockTime')} kept so far {len(kept)}", file=sys.stderr)
    if (last.get("blockTime") or 0) < START:
        break
    before = last["signature"]
    if len(res) < 1000:
        break

json.dump({"address": ADDR, "start": START, "end": END, "pages": pages, "scanned": total, "sigs": kept}, open(OUT, "w"))
ok = sum(1 for s in kept if s["err"] is None)
print(f"DONE scanned={total} kept={len(kept)} ok={ok} failed={len(kept)-ok}")
