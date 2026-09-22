#!/usr/bin/env python3
"""Fetch a stratified sample of full blocks (getBlock json, full tx details) for entry slots of the target's positions,
to benchmark block-level congestion (all txs' cu_price / fee / tips) around the target's entries.
Output blocks_sample/<slot>.json: compact per-tx rows. Usage: fetch_blocks_sample.py positions.json blocks_sample N"""
import json, sys, os, time, urllib.request, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import decode as D
KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
TIP_PREFIXES = ("node1", "4ACfpUFo", "D2L6yPZ2", "9bnz4RSh", "5VY91ws6", "2nyhqdwK", "2q5pghRs", "wyvPkWjV", "3KCKozbA", "4vieeGHP", "4TQLFNWK",
                "96gYZGLn", "HFqU5x63", "Cw8CFyM9", "ADaUMid9", "DfXygSm4", "ADuUkR4v", "DttWaMuV", "3AVi9Tg9", "TEMPaMeC", "noz", "LandXXxD", "J4cL8c22", "b1oomst2", "b1ooM", "B1ooM", "Sp1x2Aqp",
                "astra", "Astr", "AsTR", "ASTR", "AStR", "ste11", "BNA", "Bna", "DiTmWE", "FjmZZrFv", "Gywj98op", "6No2i3aa", "Eb2KpSC8", "FCjUJZ1q", "ENxTWFhs", "6rYLG55Q", "Cix2bHfq", "Nextb", "NexTb", "NeXTBLoC", "HWEoBxYs", "95cfoy47", "3UQUKjhM", "FogxVNs6")

def rpc(method, params, retries=8):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=240) as r:
                d = json.loads(r.read())
            if "error" in d:
                raise RuntimeError(d["error"])
            return d["result"]
        except Exception as e:
            time.sleep(min(30, 1.5 * (2 ** i)))
    raise RuntimeError("rpc failed")

def main():
    pos = json.load(open(sys.argv[1])); outdir = sys.argv[2]; N = int(sys.argv[3])
    os.makedirs(outdir, exist_ok=True)
    random.seed(7)
    slots = sorted(set(min(b["slot"] for b in p["buys"]) for p in pos.values() if p["buys"]))
    sample = sorted(random.sample(slots, min(N, len(slots))))
    for s in sample:
        path = os.path.join(outdir, f"{s}.json")
        if os.path.exists(path):
            continue
        blk = rpc("getBlock", [s, {"encoding": "json", "transactionDetails": "full", "maxSupportedTransactionVersion": 0, "rewards": False}])
        rows = []
        for i, tx in enumerate(blk.get("transactions", [])):
            try:
                keys = tx["transaction"]["message"]["accountKeys"] + ((tx["meta"].get("loadedAddresses") or {}).get("writable", []) + (tx["meta"].get("loadedAddresses") or {}).get("readonly", []))
                cu_limit = None; cu_price = None; tips = 0; progs = set()
                for ix in tx["transaction"]["message"]["instructions"]:
                    p = keys[ix["programIdIndex"]]
                    progs.add(p[:8])
                    data = D.b58d(ix["data"]) if ix.get("data") else b""
                    if p == D.CB and data:
                        if data[0] == 2: cu_limit = D.u32(data, 1)
                        elif data[0] == 3: cu_price = D.u64(data, 1)
                    elif p == D.SYS and len(data) >= 12 and D.u32(data, 0) == 2:
                        to = keys[ix["accounts"][1]]
                        if to.startswith(TIP_PREFIXES):
                            tips += D.u64(data, 4)
                rows.append({"txi": i, "sig": tx["transaction"]["signatures"][0], "signer": keys[0], "err": tx["meta"].get("err"), "fee": tx["meta"].get("fee"), "cu": tx["meta"].get("computeUnitsConsumed"),
                             "cu_limit": cu_limit, "cu_price": cu_price, "tips": tips, "n_sig": tx["transaction"]["message"]["header"]["numRequiredSignatures"], "progs": sorted(progs),
                             "pump": any(k in (D.PUMP, D.AMM) for k in keys), "vote": "Vote111111111111111111111111111111111111111" in keys})
            except Exception as e:
                rows.append({"txi": i, "decode_err": str(e)})
        json.dump({"slot": s, "blockhash": blk.get("blockhash"), "parent": blk.get("parentSlot"), "blockTime": blk.get("blockTime"), "n_txs": len(rows), "txs": rows}, open(path, "w"))
        print(s, len(rows), file=sys.stderr, flush=True)
    print("DONE", file=sys.stderr)

main()
