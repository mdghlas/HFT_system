#!/usr/bin/env python3
"""First pass over the fetched bodies: what the top-level GMGN instruction looks
like and what it wraps.  Prints counters only; no claims."""
import gzip, json, os, sys, collections, base64
import idl

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
G2 = "GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"
PUMP, AMM = idl.PUMP, idl.AMM

def keys_of(tx):
    msg = tx["transaction"]["message"]
    k = list(msg["accountKeys"])
    la = tx["meta"].get("loadedAddresses") or {}
    k += la.get("writable", []) + la.get("readonly", [])
    return k

def top_ixs(tx):
    return tx["transaction"]["message"]["instructions"]

def inner_map(tx):
    return {e["index"]: e["instructions"] for e in (tx["meta"].get("innerInstructions") or [])}

def main(path):
    c = collections.Counter()
    shape = collections.Counter()
    disc = collections.Counter()
    inner_names = collections.Counter()
    logs_ix = collections.Counter()
    n = 0
    for line in gzip.open(path, "rt"):
        rec = json.loads(line)
        tx = rec["tx"]
        if not isinstance(tx, dict) or "meta" not in tx:
            c["no_body"] += 1; continue
        n += 1
        c["version_" + str(tx.get("version"))] += 1
        c["err" if tx["meta"]["err"] else "ok"] += 1
        keys = keys_of(tx)
        im = inner_map(tx)
        progs = collections.Counter(keys[i["programIdIndex"]] for i in top_ixs(tx))
        for p in progs:
            if p in (G1, G2):
                c["toplevel_" + p[:8]] += 1
        for idx, ix in enumerate(top_ixs(tx)):
            p = keys[ix["programIdIndex"]]
            if p in (G1, G2):
                data = idl.b58decode(ix["data"])
                shape[(p[:8], len(data), len(ix["accounts"]))] += 1
                disc[(p[:8], data[:8].hex())] += 1
                for ii in im.get(idx, []):
                    ip = keys[ii["programIdIndex"]]
                    if ip in (PUMP, AMM):
                        d = idl.decode_ix(ip, idl.b58decode(ii["data"]))
                        if d and d["name"]:
                            inner_names[(ip[:6], d["name"])] += 1
                        elif d:
                            ev = idl.decode_event(idl.b58decode(ii["data"]))
                            inner_names[(ip[:6], "event:" + (ev["name"] if ev else d["disc"]))] += 1
            elif p in (PUMP, AMM):
                c["pump_toplevel_" + p[:6]] += 1
        for l in tx["meta"].get("logMessages") or []:
            if l.startswith("Program log: Instruction: "):
                logs_ix[l[26:]] += 1
    print("n", n)
    print("counters:", dict(c))
    print("\nshape (prog, datalen, naccts):")
    for k, v in shape.most_common(30): print("  ", k, v)
    print("\ndiscriminators:")
    for k, v in disc.most_common(30): print("  ", k, v)
    print("\ninner pump/amm ix:")
    for k, v in inner_names.most_common(30): print("  ", k, v)
    print("\ndepth-1 log names:")
    for k, v in logs_ix.most_common(20): print("  ", k, v)

main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "bodies_rows.jsonl.gz"))
