#!/usr/bin/env python3
"""Program-level sample: getSignaturesForAddress on a GMGN program, then fetch
bodies for the first N successful+failed signatures (failure census needs both).

usage: fetch_program.py <program> <tag> <n_sigs> <n_bodies>
Writes: sigs_<tag>.json, bodies_<tag>.jsonl.gz
"""
import gzip, json, os, sys
from concurrent.futures import ThreadPoolExecutor
import rpc

HERE = os.path.dirname(os.path.abspath(__file__))
prog, tag, n_sigs, n_bodies = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])

sigs, before = [], None
while len(sigs) < n_sigs:
    batch = rpc.get_sigs_for_address(prog, limit=1000, before=before)
    if not isinstance(batch, list) or not batch:
        print("stop:", str(batch)[:200]); break
    sigs.extend(batch)
    before = batch[-1]["signature"]
sigs = sigs[:n_sigs]
json.dump(sigs, open(os.path.join(HERE, "sigs_%s.json" % tag), "w"))
print(tag, "sigs", len(sigs), "failed", sum(1 for s in sigs if s.get("err")))

# body sample: keep the natural mix but cap
pick = sigs[:n_bodies]
with ThreadPoolExecutor(max_workers=5) as ex:
    bodies = list(ex.map(lambda s: {"sig": s["signature"], "slot": s["slot"],
                                    "sig_err": s.get("err"), "tx": rpc.get_tx(s["signature"])}, pick))
with gzip.open(os.path.join(HERE, "bodies_%s.jsonl.gz" % tag), "wt") as fh:
    for b in bodies:
        fh.write(json.dumps(b) + "\n")
print(tag, "bodies", len(bodies), "missing", sum(1 for b in bodies if not isinstance(b["tx"], dict) or "meta" not in b["tx"]))
