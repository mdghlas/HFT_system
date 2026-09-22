#!/usr/bin/env python3
"""For every mint the target attempted to buy (successful or failed, any route), fetch the token's first-ever tx
(getTransactionsForAddress asc limit 1) and also that create tx's full record (to get the creator, dev-buy size, create slot/txi).
Output create_slots.json: mint -> {create_sig, create_slot, create_txi, creator, dev_buy_sol, create_ix, err}
Usage: fetch_create_slots.py norm_slim.jsonl create_slots.json [workers]"""
import json, sys, os, time, urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import decode as D
D.load_idl_discs("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl", "/home/mdghlas/hft_system_decoded/docs/idls/pumpfunammprogram_idl")
KEY = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"

def rpc(method, params, retries=8):
    body = json.dumps({"jsonrpc": "2.0", "id": "1", "method": method, "params": params}).encode()
    for i in range(retries):
        try:
            req = urllib.request.Request(RPC, data=body, headers={"content-type": "application/json"})
            with urllib.request.urlopen(req, timeout=120) as r:
                d = json.loads(r.read())
            if "error" in d:
                raise RuntimeError(d["error"])
            return d["result"]
        except Exception as e:
            time.sleep(min(30, 1.5 * (2 ** i)))
    raise RuntimeError("rpc failed")

def do_mint(mint):
    res = rpc("getTransactionsForAddress", [mint, {"transactionDetails": "full", "limit": 1, "sortOrder": "asc", "encoding": "json", "maxSupportedTransactionVersion": 0}])
    data = (res or {}).get("data") or []
    if not data:
        return mint, {"missing": True}
    tx = data[0]
    out = {"create_sig": tx["transaction"]["signatures"][0], "create_slot": tx.get("slot"), "create_txi": tx.get("transactionIndex"), "err": tx["meta"].get("err"), "blockTime": tx.get("blockTime")}
    try:
        rec = D.decode_tx(tx)
        out["signer"] = rec["fee_payer"]
        out["fee"] = rec["fee"]; out["cu"] = rec["cu"]
        ixs = [t for t in rec["top"] if t["program"] == D.PUMP] + [t for lst in rec["inner"].values() for t in lst if t["program"] == D.PUMP]
        out["pump_ixs"] = [t.get("ix") for t in ixs if t.get("ix") != "anchor_event"]
        out["is_create"] = any(t.get("ix") in ("create", "create_v2") for t in ixs)
        for t in ixs:
            if t.get("ix") == "anchor_event" and t.get("event") == "TradeEvent":
                tr = t["trade"]
                out["dev_buy_sol"] = tr.get("sol_amount"); out["dev_buy_tokens"] = tr.get("token_amount"); out["creator"] = tr.get("creator"); out["dev_user"] = tr.get("user")
                out["post_vsol"] = tr.get("virtual_sol_reserves"); out["post_rsol"] = tr.get("real_sol_reserves")
        for t in rec["top"]:
            if t["program"] == D.CB and t.get("kind") == "SetComputeUnitPrice":
                out["cu_price"] = t["micro_lamports"]
            if t["program"] == D.CB and t.get("kind") == "SetComputeUnitLimit":
                out["cu_limit"] = t["units"]
        out["top_progs"] = [t["program"][:8] for t in rec["top"]]
        out["n_top"] = len(rec["top"])
    except Exception as e:
        out["decode_err"] = str(e)
    return mint, out

def main():
    src, dst = sys.argv[1], sys.argv[2]
    workers = int(sys.argv[3]) if len(sys.argv) > 3 else 3
    mints = set()
    for line in open(src):
        r = json.loads(line)
        if r['fee_payer'] != TARGET:
            continue
        side = r.get('side')
        c = r.get('custom')
        if not side and c and c.get('opcode') in (14, 28, 30, 34):
            side = 'BUY'
        if side != 'BUY':
            continue
        m = r.get('mint') or (c or {}).get('mint_acct2')
        if m:
            mints.add(m)
    done = {}
    if os.path.exists(dst):
        done = json.load(open(dst))
    todo = sorted(m for m in mints if m not in done)
    print(f"mints {len(mints)} todo {len(todo)}", file=sys.stderr, flush=True)
    n = 0
    with ThreadPoolExecutor(max_workers=workers) as ex:
        futs = [ex.submit(do_mint, m) for m in todo]
        for fut in as_completed(futs):
            try:
                m, o = fut.result()
                done[m] = o
            except Exception as e:
                print("ERR", e, file=sys.stderr)
            n += 1
            if n % 200 == 0:
                json.dump(done, open(dst, "w"))
                print(n, file=sys.stderr, flush=True)
    json.dump(done, open(dst, "w"))
    print("DONE", len(done), file=sys.stderr, flush=True)

main()
