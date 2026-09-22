#!/usr/bin/env python3
"""Deep pass: for every top-level GMGN instruction in a bodies file, line the
raw bytes up against the inner pump/PumpSwap CPI args, the TradeEvent and the
token/SOL balance deltas, and count every relation.

usage: analyze.py <bodies.jsonl.gz> [...]   -> prints counters, writes analysis_<tag>.json
"""
import gzip, json, os, sys, collections
import idl

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
G2 = "GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"
GS = (G1, G2)
PUMP, AMM = idl.PUMP, idl.AMM
WSOL = "So11111111111111111111111111111111111111112"
SYS = "11111111111111111111111111111111"


def keys_of(tx):
    msg = tx["transaction"]["message"]
    k = list(msg["accountKeys"])
    la = tx["meta"].get("loadedAddresses") or {}
    return k + la.get("writable", []) + la.get("readonly", [])


def token_deltas(tx, owner):
    """mint -> raw delta for `owner` from pre/post token balances."""
    pre, post = {}, {}
    for side, tgt in ((tx["meta"].get("preTokenBalances") or [], pre),
                      (tx["meta"].get("postTokenBalances") or [], post)):
        for b in side:
            if b.get("owner") == owner:
                tgt[(b["accountIndex"], b["mint"])] = int(b["uiTokenAmount"]["amount"])
    out = collections.Counter()
    for k, v in post.items():
        out[k[1]] += v
    for k, v in pre.items():
        out[k[1]] -= v
    return dict(out)


def u64s(data):
    return [int.from_bytes(data[i:i + 8], "little") for i in range(0, len(data) - 7)]


def analyse(paths):
    recs = []
    for path in paths:
        for line in gzip.open(path, "rt"):
            recs.append(json.loads(line))

    c = collections.Counter()
    rows = []
    for rec in recs:
        tx = rec.get("tx")
        if not isinstance(tx, dict) or "meta" not in tx:
            c["no_body"] += 1
            continue
        keys = keys_of(tx)
        msg = tx["transaction"]["message"]
        payer = keys[0]
        err = tx["meta"]["err"]
        inner = {e["index"]: e["instructions"] for e in (tx["meta"].get("innerInstructions") or [])}
        top = msg["instructions"]
        tdelta = token_deltas(tx, payer)
        lam_delta = tx["meta"]["postBalances"][0] - tx["meta"]["preBalances"][0]

        for gi, ix in enumerate(top):
            prog = keys[ix["programIdIndex"]]
            if prog not in GS:
                continue
            data = idl.b58decode(ix["data"])
            accts = [keys[a] for a in ix["accounts"]]
            row = {"sig": rec.get("sig"), "slot": rec.get("slot") or (rec.get("row") or {}).get("s"),
                   "prog": prog, "err": bool(err), "version": tx.get("version"),
                   "disc": data[:8].hex(), "dlen": len(data), "naccts": len(accts),
                   "payer": payer, "ix_index": gi,
                   "u64_at": {str(o): int.from_bytes(data[o:o + 8], "little")
                              for o in range(8, len(data) - 7)},
                   "tail_hex": data[8:].hex(),
                   "accts": accts, "lam_delta": lam_delta, "tdelta": tdelta,
                   "inner": [], "events": []}
            for ii in inner.get(gi, []):
                ip = keys[ii["programIdIndex"]]
                if ip not in (PUMP, AMM):
                    continue
                d = idl.b58decode(ii["data"])
                dec = idl.decode_ix(ip, d)
                ev = idl.decode_event(d)
                if ev:
                    row["events"].append({"program": ip, "name": ev["name"], "fields": ev["fields"]})
                elif dec and dec.get("name"):
                    row["inner"].append({"program": ip, "name": dec["name"], "args": dec["args"],
                                         "accts": [keys[a] for a in ii["accounts"]],
                                         "acct_names": dec.get("account_names", []),
                                         "stack": ii.get("stackHeight")})
                else:
                    row["inner"].append({"program": ip, "name": None,
                                         "disc": d[:8].hex(), "accts": [keys[a] for a in ii["accounts"]]})
            rows.append(row)
            c[("toplevel", prog[:8], data[:8].hex(), len(data))] += 1
    return rows, c


def report(rows):
    out = {}
    by = collections.defaultdict(list)
    for r in rows:
        by[(r["prog"], r["disc"], r["dlen"])].append(r)
    for k, rs in sorted(by.items(), key=lambda kv: -len(kv[1])):
        prog, disc, dlen = k
        key = "%s/%s/len%d" % (prog[:8], disc, dlen)
        ent = {"n": len(rs), "failed": sum(1 for r in rs if r["err"]),
               "naccts": dict(collections.Counter(r["naccts"] for r in rs).most_common()),
               "inner_names": {" + ".join("%s.%s" % (i["program"][:6], i["name"]) for i in r["inner"]) or "-": n
                               for r, n in [(rs[0], 0)]} if False else dict(collections.Counter(
                   " + ".join("%s.%s" % (i["program"][:6], i["name"]) for i in r["inner"]) or "-" for r in rs).most_common(8)),
               "events": dict(collections.Counter(
                   " + ".join(e["name"] for e in r["events"]) or "-" for r in rs).most_common(8))}
        out[key] = ent
    return out


if __name__ == "__main__":
    paths = sys.argv[1:] or [os.path.join(HERE, "bodies_rows.jsonl.gz")]
    rows, c = analyse(paths)
    tag = os.path.basename(paths[0]).replace("bodies_", "").replace(".jsonl.gz", "")
    with gzip.open(os.path.join(HERE, "rows_decoded_%s.jsonl.gz" % tag), "wt") as fh:
        for r in rows:
            fh.write(json.dumps(r) + "\n")
    rep = report(rows)
    print(json.dumps(rep, indent=1)[:6000])
    json.dump(rep, open(os.path.join(HERE, "analysis_%s.json" % tag), "w"), indent=1)
