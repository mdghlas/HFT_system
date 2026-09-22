#!/usr/bin/env python3
"""Stream the newest study_archive trigger files and collect every row whose
trigger_route is "gmgn".  Read-only; streams line by line (3.7 GB box).

Output: gmgn_rows.jsonl  (one compact record per gmgn-routed trigger)
        route_counts.json (all trigger_route labels seen, for context)
"""
import gzip, json, os, sys, collections

ROWS = "/home/mdghlas/HFT_system/study_archive/rows"
OUT = os.path.dirname(os.path.abspath(__file__))

files = sorted(f for f in os.listdir(ROWS) if f.startswith("triggers_"))
NEWEST = int(sys.argv[1]) if len(sys.argv) > 1 else 14
files = files[-NEWEST:]

counts = collections.Counter()
lane_counts = collections.Counter()
kept = []
NEEDLE = '"trigger_route":"gmgn"'

for fn in files:
    path = os.path.join(ROWS, fn)
    with gzip.open(path, "rt") as fh:
        for line in fh:
            i = line.find('"trigger_route":"')
            if i < 0:
                continue  # lane C rows have no trigger_route
            j = line.find('"', i + 17)
            label = line[i + 17:j]
            counts[label] += 1
            if NEEDLE not in line:
                continue
            d = json.loads(line)
            lane_counts[d.get("lane")] += 1
            kept.append({
                "file": fn,
                "s": d["s"], "txi": d["lead_txi"], "u": d["lead_u"], "m": d["m"],
                "lane": d.get("lane"), "q": d.get("q"), "side_sol": d.get("side_sol"),
                "side_n": d.get("side_n"), "venue": d.get("venue"),
                "age": d.get("age"), "hot": d.get("hot"),
                "stack_h": d.get("trigger_ix_stack_height"),
            })

with open(os.path.join(OUT, "gmgn_rows.jsonl"), "w") as fh:
    for r in kept:
        fh.write(json.dumps(r) + "\n")
with open(os.path.join(OUT, "route_counts.json"), "w") as fh:
    json.dump({"files_scanned": files, "route_counts": dict(counts.most_common()),
               "gmgn_by_lane": dict(lane_counts), "gmgn_rows": len(kept)}, fh, indent=1)
print("files", len(files), "gmgn rows", len(kept))
print(counts.most_common(20))
print("lanes", lane_counts)
