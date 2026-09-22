#!/usr/bin/env python3
"""What the two/four trailing accounts of the GMgnVFR8 instruction are, and
where the trailing system-transfer lamports go (GMGN fee vs relay tip)."""
import gzip, json, os, sys, collections
import idl

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
SYS = "11111111111111111111111111111111"
BUY, SELL = "66063d1201daebea", "33e685a4017f83ad"


def keys_of(tx):
    msg = tx["transaction"]["message"]
    la = tx["meta"].get("loadedAddresses") or {}
    return list(msg["accountKeys"]) + la.get("writable", []) + la.get("readonly", [])


tailacc = {"buy": collections.defaultdict(collections.Counter),
           "sell": collections.defaultdict(collections.Counter)}
transfers = collections.Counter()
amounts = collections.defaultdict(list)
signers = collections.Counter()
n = collections.Counter()

for path in sys.argv[1:]:
    for line in gzip.open(path, "rt"):
        b = json.loads(line)
        tx = b.get("tx")
        if not isinstance(tx, dict) or "meta" not in tx or tx["meta"]["err"]:
            continue
        keys = keys_of(tx)
        msg = tx["transaction"]["message"]
        hdr = msg["header"]
        nsign = hdr["numRequiredSignatures"]
        payer = keys[0]
        top = msg["instructions"]
        side = None
        for ix in top:
            if keys[ix["programIdIndex"]] != G1:
                continue
            data = idl.b58decode(ix["data"])
            d = data[:8].hex()
            side = "buy" if d == BUY else ("sell" if d == SELL else None)
            if side is None:
                continue
            n[side] += 1
            accts = ix["accounts"]
            base = 16 if side == "buy" else 14
            for i in range(base, len(accts)):
                ai = accts[i]
                ad = keys[ai]
                tag = ad if ad == SYS else ("SIGNER" if ai < nsign else ("payer" if ad == payer else "var"))
                tailacc[side][i][tag] += 1
                tailacc[side][str(i) + "_addr"][ad] += 1
        if side:
            for ix in top:
                if keys[ix["programIdIndex"]] != SYS:
                    continue
                raw = idl.b58decode(ix["data"])
                if len(raw) == 12 and int.from_bytes(raw[:4], "little") == 2:
                    lam = int.from_bytes(raw[4:12], "little")
                    dst = keys[ix["accounts"][1]]
                    transfers[dst] += 1
                    amounts[dst].append(lam)

out = {}
for side in ("buy", "sell"):
    ent = {"n": n[side]}
    for i, cc in sorted(tailacc[side].items(), key=lambda kv: str(kv[0])):
        ent[str(i)] = dict(cc.most_common(4))
    out[side] = ent
out["trailing_system_transfer_destinations"] = {
    d: {"n": c, "distinct_lamports": len(set(amounts[d])),
        "min": min(amounts[d]), "p50": sorted(amounts[d])[len(amounts[d]) // 2], "max": max(amounts[d])}
    for d, c in transfers.most_common(12)}
print(json.dumps(out, indent=1))
json.dump(out, open(os.path.join(HERE, "extras.json"), "w"), indent=1)
