#!/usr/bin/env python3
"""Resolve the archive's gmgn-routed lane-W triggers to signatures (getBlock
signatures-only at the row's slot, index = lead_txi) and fetch the bodies.

Writes: sigs_from_rows.jsonl (row -> signature), bodies_rows.jsonl.gz (raw getTransaction)
Max 5 requests in flight.
"""
import gzip, json, os, random, sys, threading
from concurrent.futures import ThreadPoolExecutor
import rpc

HERE = os.path.dirname(os.path.abspath(__file__))
N = int(sys.argv[1]) if len(sys.argv) > 1 else 300

rows = [json.loads(l) for l in open(os.path.join(HERE, "gmgn_rows.jsonl"))]
random.seed(7)
sample = random.sample(rows, min(N, len(rows)))

lock = threading.Lock()
block_cache = {}

def sig_for(r):
    s = r["s"]
    with lock:
        hit = s in block_cache
    if not hit:
        b = rpc.get_block_sigs(s)
        with lock:
            block_cache[s] = b
    b = block_cache[s]
    if not isinstance(b, dict) or "signatures" not in b:
        return None, ("block_err", str(b)[:80])
    sigs = b["signatures"]
    if r["txi"] >= len(sigs):
        return None, ("txi_out_of_range", "%d/%d" % (r["txi"], len(sigs)))
    return sigs[r["txi"]], None

out_sigs, bodies, errs = [], [], []

def work(r):
    sig, err = sig_for(r)
    if err:
        return {"row": r, "err": err}
    body = rpc.get_tx(sig)
    return {"row": r, "sig": sig, "body": body}

with ThreadPoolExecutor(max_workers=5) as ex:
    for i, res in enumerate(ex.map(work, sample)):
        if "err" in res:
            errs.append(res); continue
        out_sigs.append({k: res["row"][k] for k in ("s", "txi", "u", "m", "q", "lane")} | {"sig": res["sig"]})
        bodies.append({"sig": res["sig"], "row": res["row"], "tx": res["body"]})
        if (i + 1) % 50 == 0:
            print("fetched", i + 1, flush=True)

with open(os.path.join(HERE, "sigs_from_rows.jsonl"), "w") as fh:
    for x in out_sigs:
        fh.write(json.dumps(x) + "\n")
with gzip.open(os.path.join(HERE, "bodies_rows.jsonl.gz"), "wt") as fh:
    for x in bodies:
        fh.write(json.dumps(x) + "\n")
print("ok", len(bodies), "errs", len(errs))
if errs:
    print(json.dumps(errs[:5], default=str)[:800])
