#!/usr/bin/env python3
"""For each tip destination used by the target, find: owner, balance, sweep destinations (outgoing transfers),
top fee payers into it (is it used by many wallets?), and creation/funding tx. Output tip_accounts.json"""
import json, sys, os, time, urllib.request, collections
KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"

def rpc(method, params, retries=8):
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
            time.sleep(min(20, 1.5 * (2 ** i)))
    return None

def rpc_batch(sigs):
    body = json.dumps([{"jsonrpc": "2.0", "id": i, "method": "getTransaction", "params": [s, {"encoding": "json", "maxSupportedTransactionVersion": 0}]} for i, s in enumerate(sigs)]).encode()
    for i in range(8):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=120) as r:
                d = json.loads(r.read())
            return [x.get("result") for x in sorted(d, key=lambda x: x["id"])]
        except Exception as e:
            time.sleep(min(20, 1.5 * (2 ** i)))
    return [None] * len(sigs)

def main():
    addrs = json.load(open(sys.argv[1]))
    out = {}
    for A in addrs:
        info = rpc("getAccountInfo", [A, {"encoding": "base64"}]) or {}
        v = (info or {}).get("value") or {}
        sigs = rpc("getSignaturesForAddress", [A, {"limit": 300}]) or []
        ok = [s["signature"] for s in sigs if s["err"] is None][:100]
        txs = []
        for i in range(0, len(ok), 20):
            txs += rpc_batch(ok[i:i+20])
        payers = collections.Counter()
        sweeps = []
        tips_in = []
        progs = collections.Counter()
        for tx in txs:
            if not tx:
                continue
            keys = tx["transaction"]["message"]["accountKeys"] + ((tx["meta"].get("loadedAddresses") or {}).get("writable", []) + (tx["meta"].get("loadedAddresses") or {}).get("readonly", []))
            if A not in keys:
                continue
            i = keys.index(A)
            delta = tx["meta"]["postBalances"][i] - tx["meta"]["preBalances"][i]
            payers[keys[0]] += 1
            for ix in tx["transaction"]["message"]["instructions"]:
                progs[keys[ix["programIdIndex"]][:8]] += 1
            if delta < 0:
                dests = [(k, post - pre) for k, pre, post in zip(keys, tx["meta"]["preBalances"], tx["meta"]["postBalances"]) if post - pre > 0]
                sweeps.append({"sig": tx["transaction"]["signatures"][0], "slot": tx["slot"], "delta": delta, "signer": keys[0], "dests": dests[:4]})
            else:
                tips_in.append(delta)
        # oldest history page for funding
        oldest = None
        before = None
        for _ in range(3):
            page = rpc("getSignaturesForAddress", [A, {"limit": 1000, **({"before": before} if before else {})}]) or []
            if not page:
                break
            oldest = page[-1]
            if len(page) < 1000:
                break
            before = page[-1]["signature"]
        out[A] = {"owner": v.get("owner"), "lamports": v.get("lamports"), "n_recent_sigs": len(sigs), "fail_share_recent": (sum(1 for s in sigs if s["err"]) / len(sigs)) if sigs else None,
                  "distinct_payers_in_100ok": len(payers), "top_payers": payers.most_common(6), "top_programs": progs.most_common(8),
                  "tip_in_amounts": collections.Counter(tips_in).most_common(6), "sweeps": sweeps[:5], "oldest_sig_seen": oldest}
        print(A, json.dumps(out[A], default=str)[:600], file=sys.stderr)
    json.dump(out, open(sys.argv[2], "w"), indent=1, default=str)

main()
