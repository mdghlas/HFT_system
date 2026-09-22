#!/usr/bin/env python3
"""Stream every SUCCESSFUL pump.fun bonding-curve transaction in [LO, HI] via Helius
getTransactionsForAddress (status=succeeded) and write compact trade/create records.
No raw storage. Resumable via <out>.state. Usage: fetch_pump.py LO HI out.jsonl"""
import json, sys, os, time, urllib.request, struct
sys.path.insert(0, "/home/mdghlas/hft_system_decoded/recovered/session2/scripts")
import base58
import decode as D
D.load_idl_discs("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl", "/home/mdghlas/hft_system_decoded/docs/idls/pumpfunammprogram_idl")

HERE = os.path.dirname(os.path.abspath(__file__))
KEY = open(os.path.join(HERE, '.helius_key')).read().strip()
RPC = f"https://mainnet.helius-rpc.com/?api-key={KEY}"
PUMP = D.PUMP
EVENT_DISC = "e445a52e51cb9a1d"
TRADE_DISC = D.TRADE_EVENT_DISC.hex()
CREATE_NAMES = {"create", "create_v2"}

# create ix account index for mint / user from IDL
IDL = json.load(open("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl"))
CREATE_ACC = {}
for ix in IDL["instructions"]:
    if ix["name"] in CREATE_NAMES:
        names = [a["name"] for a in ix["accounts"]]
        CREATE_ACC[ix["name"]] = {"mint": names.index("mint") if "mint" in names else 0, "user": names.index("user") if "user" in names else None, "creator": names.index("creator") if "creator" in names else None}

def rpc(method, params, retries=12):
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
            print("retry", i, str(e)[:200], file=sys.stderr, flush=True)
            time.sleep(min(60, 1.5 * (2 ** i)))
    raise RuntimeError(f"rpc failed {method}")

def parse_rest(rest):
    """after last_update_timestamp: ix_name string (u32 len), mayhem_mode bool, ... best effort"""
    out = {}
    try:
        n = struct.unpack_from("<I", rest, 0)[0]
        if 0 < n < 64:
            out["ixn"] = rest[4:4+n].decode(errors="replace")
            o = 4 + n
            if len(rest) > o: out["mh"] = rest[o]
    except Exception:
        pass
    return out

def compact(tx):
    keys = D.all_keys(tx)
    msg = tx["transaction"]["message"]; meta = tx["meta"]
    fee_payer = keys[0]
    pre0 = (meta.get("preBalances") or [None])[0]
    cu_price = None; cu_limit = None; transfers = []
    top = msg["instructions"]
    top_prog = [keys[ix["programIdIndex"]] for ix in top]
    for ix, prog in zip(top, top_prog):
        if prog == D.CB:
            data = base58.b58decode(ix["data"])
            if data and data[0] == 2 and len(data) >= 5: cu_limit = D.u32(data, 1)
            elif data and data[0] == 3 and len(data) >= 9: cu_price = D.u64(data, 1)
        elif prog == D.SYS:
            data = base58.b58decode(ix["data"])
            if len(data) >= 12 and D.u32(data, 0) == 2:
                accts = ix.get("accounts", [])
                if accts and keys[accts[0]] == fee_payer:
                    transfers.append([keys[accts[1]], D.u64(data, 4)])
    base = {"s": tx["slot"], "i": tx.get("transactionIndex"), "g": tx["transaction"]["signatures"][0][:24], "p": fee_payer, "pb": pre0, "cp": cu_price, "cl": cu_limit, "f": meta.get("fee"), "cu": meta.get("computeUnitsConsumed"), "tr": transfers}
    recs = []
    # creates: top-level or inner pump ix with create discriminator
    def check_create(ix, invoker, is_top):
        prog = keys[ix["programIdIndex"]]
        if prog != PUMP: return
        data = base58.b58decode(ix["data"]) if ix.get("data") else b""
        name = D.PUMP_DISC.get(data[:8].hex())
        if name in CREATE_NAMES:
            m = CREATE_ACC.get(name, {"mint": 0, "user": None})
            accts = ix.get("accounts", [])
            r = dict(base); r["k"] = "c"; r["ixn"] = name
            r["m"] = keys[accts[m["mint"]]] if accts else None
            r["u"] = keys[accts[m["user"]]] if m["user"] is not None and len(accts) > m["user"] else fee_payer
            r["cr"] = keys[accts[m["creator"]]] if m.get("creator") is not None and len(accts) > m["creator"] else r["u"]
            r["inv"] = "DIRECT" if is_top else invoker
            recs.append(r)
    for ix, prog in zip(top, top_prog):
        check_create(ix, prog, True)
    inner = meta.get("innerInstructions") or []
    n_trades = 0
    for grp in inner:
        invoker = top_prog[grp["index"]] if grp["index"] < len(top_prog) else None
        for ix in grp["instructions"]:
            prog = keys[ix["programIdIndex"]]
            if prog != PUMP: continue
            data = base58.b58decode(ix["data"]) if ix.get("data") else b""
            h = data[:8].hex()
            if h == EVENT_DISC and data[8:16].hex() == TRADE_DISC:
                ev = D.decode_trade_event(data[16:])
                if ev.get("_err"): continue
                r = dict(base); r["k"] = "t"
                r["m"] = ev["mint"]; r["u"] = ev["user"]; r["b"] = 1 if ev["is_buy"] else 0
                r["q"] = ev["sol_amount"]; r["t"] = ev["token_amount"]
                r["vs"] = ev["virtual_sol_reserves"]; r["vt"] = ev["virtual_token_reserves"]
                r["rs"] = ev["real_sol_reserves"]; r["rt"] = ev["real_token_reserves"]
                r["c"] = ev["creator"]; r["fb"] = ev["fee_basis_points"]; r["cb"] = ev["creator_fee_basis_points"]
                r["fe"] = ev["fee"] + ev["creator_fee"]
                rest = bytes.fromhex(ev["_rest_hex"]) if ev.get("_rest_hex") else b""
                r.update(parse_rest(rest))
                # invoker: top-level program of this CPI group; DIRECT if the group's top ix is pump itself
                r["inv"] = "DIRECT" if invoker == PUMP else invoker
                n_trades += 1
                recs.append(r)
            else:
                check_create(ix, invoker, False)
    for r in recs:
        r["n"] = n_trades
    return recs

def main():
    lo, hi, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
    state = out + ".state"
    token = None; n = 0; nrec = 0
    if os.path.exists(state):
        st = json.load(open(state)); token = st.get("token"); n = st.get("n", 0); nrec = st.get("nrec", 0)
        if st.get("done"):
            print("already done", file=sys.stderr); return
    pages = 0; t0 = time.time()
    with open(out, "a") as f:
        while True:
            params = {"transactionDetails": "full", "limit": 1000, "sortOrder": "asc", "encoding": "json",
                      "maxSupportedTransactionVersion": 0, "filters": {"slot": {"gte": lo, "lte": hi}, "status": "succeeded"}}
            if token: params["paginationToken"] = token
            res = rpc("getTransactionsForAddress", [PUMP, params])
            data = (res or {}).get("data") or []
            for tx in data:
                if not tx.get("transaction"): continue
                try:
                    for r in compact(tx):
                        f.write(json.dumps(r, separators=(",", ":")) + "\n"); nrec += 1
                except Exception as e:
                    print("parse err", str(e)[:120], file=sys.stderr)
            f.flush()
            n += len(data); pages += 1
            token = (res or {}).get("paginationToken")
            last_slot = data[-1].get("slot") if data else None
            if pages % 10 == 0:
                print(f"{out} page {pages} txs {n} recs {nrec} last_slot {last_slot} {time.time()-t0:.0f}s", file=sys.stderr, flush=True)
            json.dump({"token": token, "n": n, "nrec": nrec, "done": not token or len(data) < 1000}, open(state, "w"))
            if not token or len(data) < 1000: break
    print(f"DONE {out} txs {n} recs {nrec} {time.time()-t0:.0f}s", file=sys.stderr, flush=True)

if __name__ == "__main__":
    main()
