#!/usr/bin/env python3
"""One streaming pass over the archived tails: keep the tails whose row is in rows_vec.jsonl.gz
(join on lane, m, s, lead_u, lead_txi) and write them compactly (integer vectors) to tails_vec.jsonl.gz.
Also counts every tail, duplicates and tails with no matching vec row."""
import gzip, json, os, sys, time, glob, collections
D = os.path.dirname(os.path.abspath(__file__))
ROWS = "/home/mdghlas/HFT_system/study_archive/rows"
def memavail_mb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"): return int(line.split()[1]) // 1024
    return 0
keys = set(); t0 = time.time()
with gzip.open(os.path.join(D, "rows_vec.jsonl.gz"), "rt") as fh:
    for line in fh:
        r = json.loads(line)
        keys.add((r["lane"], r["m"], r["s"], r["lead_u"], r["lead_txi"]))
sys.stderr.write(f"vec keys {len(keys):,} in {time.time()-t0:.0f}s mem {memavail_mb()} MB\n")
out = gzip.open(os.path.join(D, "tails_vec.jsonl.gz"), "wt", compresslevel=4)
cnt = collections.Counter(); seen = set(); files = sorted(glob.glob(ROWS + "/tails_*.jsonl.gz")); finfo = []
for fi, path in enumerate(files):
    n = 0
    with gzip.open(path, "rt") as fh:
        for line in fh:
            try: t = json.loads(line)
            except Exception: cnt["malformed"] += 1; continue
            n += 1; cnt["tails"] += 1
            k = (t["lane"], t["m"], t["s"], t["lead_u"], t["lead_txi"])
            if k not in keys: cnt["no_vec_row"] += 1; continue
            if k in seen: cnt["duplicate"] += 1; continue
            seen.add(k); cnt["kept"] += 1
            rec = {"lane": t["lane"], "m": t["m"], "s": t["s"], "lead_u": t["lead_u"], "lead_txi": t["lead_txi"], "venue": t.get("venue"),
                   "complete_slot": t.get("complete_slot"), "price_end_k": t["price_end_k"], "vs_end_k": t["vs_end_k"], "vt_end_k": t["vt_end_k"],
                   "buys_all_u": [int(round(x * 1e6)) for x in t["buys_all_k"]], "sells_all_u": [int(round(x * 1e6)) for x in t["sells_all_k"]],
                   "buys_lam_k": t["buys_lam_k"], "sells_lam_k": t["sells_lam_k"], "net_lam_k": t["net_lam_k"],
                   "lead_sell_lam_k": t["lead_sell_lam_k"], "creator_sell_lam_k": t["creator_sell_lam_k"], "n_trades_k": t["n_trades_k"], "file": fi}
            out.write(json.dumps(rec, separators=(",", ":")) + "\n")
            if (cnt["tails"] & 0x3FFF) == 0:
                sys.stderr.write(f"{cnt['tails']:,} tails kept {cnt['kept']:,} file {fi+1}/{len(files)} {time.time()-t0:.0f}s mem {memavail_mb()} MB\n")
    finfo.append({"i": fi, "file": os.path.basename(path), "tails": n})
out.close()
json.dump({"files": finfo, "counts": dict(cnt), "seconds": time.time() - t0}, open(os.path.join(D, "tails_files.json"), "w"), indent=1)
sys.stderr.write(f"DONE {dict(cnt)} in {time.time()-t0:.0f}s\n")
