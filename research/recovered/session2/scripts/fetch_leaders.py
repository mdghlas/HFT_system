#!/usr/bin/env python3
"""Fetch slot leaders for the whole window (getSlotLeaders, 5000 per call). Output slot_leaders.json: {"start": LO, "leaders": [..]}"""
import json, sys, os, time, urllib.request
KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
LO, HI = 443282098, 443828401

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
            time.sleep(min(30, 1.5 * (2 ** i)))
    raise RuntimeError("rpc failed")

leaders = []
s = LO
while s <= HI:
    n = min(5000, HI - s + 1)
    leaders += rpc("getSlotLeaders", [s, n])
    s += n
    print(s, len(leaders), file=sys.stderr, flush=True)
json.dump({"start": LO, "end": HI, "leaders": leaders}, open("slot_leaders.json", "w"))
print("DONE", len(leaders), file=sys.stderr)
