#!/usr/bin/env python3
"""GMGN's own service fee on GMgnVFR8 buys/sells, and the owners of the two
constant trailing accounts."""
import gzip, json, os, sys, collections
import idl, rpc

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
SYS = "11111111111111111111111111111111"
BUY, SELL = "66063d1201daebea", "33e685a4017f83ad"


def keys_of(tx):
    la = tx["meta"].get("loadedAddresses") or {}
    return list(tx["transaction"]["message"]["accountKeys"]) + la.get("writable", []) + la.get("readonly", [])


rows = []
for path in sys.argv[1:]:
    for line in gzip.open(path, "rt"):
        b = json.loads(line)
        tx = b.get("tx")
        if not isinstance(tx, dict) or "meta" not in tx or tx["meta"]["err"]:
            continue
        keys = keys_of(tx)
        msg = tx["transaction"]["message"]
        top = msg["instructions"]
        inner = {e["index"]: e["instructions"] for e in (tx["meta"].get("innerInstructions") or [])}
        for gi, ix in enumerate(top):
            if keys[ix["programIdIndex"]] != G1:
                continue
            data = idl.b58decode(ix["data"])
            d = data[:8].hex()
            if d not in (BUY, SELL):
                continue
            a1 = int.from_bytes(data[8:16], "little")
            accts = [keys[a] for a in ix["accounts"]]
            gmgn_fee_acct = accts[16] if d == BUY else accts[16]
            # top-level system transfers
            tl = []
            for ix2 in top:
                if keys[ix2["programIdIndex"]] != SYS:
                    continue
                raw = idl.b58decode(ix2["data"])
                if len(raw) == 12 and int.from_bytes(raw[:4], "little") == 2:
                    tl.append((keys[ix2["accounts"][1]], int.from_bytes(raw[4:12], "little")))
            # inner system transfers under the GMGN ix
            il = []
            for ii in inner.get(gi, []):
                if keys[ii["programIdIndex"]] != SYS:
                    continue
                raw = idl.b58decode(ii["data"])
                if len(raw) == 12 and int.from_bytes(raw[:4], "little") == 2:
                    il.append((keys[ii["accounts"][1]], int.from_bytes(raw[4:12], "little")))
            ev = None
            for ii in inner.get(gi, []):
                e = idl.decode_event(idl.b58decode(ii["data"]))
                if e and e["name"] == "TradeEvent":
                    ev = e["fields"]
            rows.append({"side": "buy" if d == BUY else "sell", "a1": a1,
                         "fee_acct": gmgn_fee_acct, "tl": tl, "il": il,
                         "sol_amount": ev["sol_amount"] if ev else None})

out = {}
for side in ("buy", "sell"):
    rs = [r for r in rows if r["side"] == side]
    c = collections.Counter()
    ratios = collections.Counter()
    for r in rs:
        c["_n"] += 1
        fees = [lam for d, lam in r["tl"] + r["il"] if d == r["fee_acct"]]
        c["transfer_to_ix_account16"] += bool(fees)
        c["inner_sys_transfers_%d" % len(r["il"])] += 1
        c["top_sys_transfers_%d" % len(r["tl"])] += 1
        base = r["a1"] if side == "buy" else (r["sol_amount"] or 0)
        if fees and base:
            ratios[round(fees[0] / base, 5)] += 1
    out[side] = {"counts": dict(c), "fee_over_size_ratio": dict(ratios.most_common(8))}

ids = {}
for a in ("5YxQFdt3Tr9zJLvkFccqXVUwhdTWJQc1fFg2YPbxvxeD",
          "vdEkuekXaMLBuL8U6LEcAYiJceduuofoxKF6EQBQziw",
          "2XUGuGHxSHihXMACgtqTnPtCV5viYsax2dn8QSLHJCFE"):
    r = rpc.rpc("getAccountInfo", [a, {"encoding": "base64"}])
    v = (r or {}).get("value") if isinstance(r, dict) else None
    ids[a] = {"owner": v and v.get("owner"), "lamports": v and v.get("lamports"),
              "executable": v and v.get("executable"), "space": v and v.get("space")}
out["trailing_account_identities"] = ids
print(json.dumps(out, indent=1))
json.dump(out, open(os.path.join(HERE, "fee_and_ids.json"), "w"), indent=1)
