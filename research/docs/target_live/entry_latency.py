#!/usr/bin/env python3
"""entry_latency.py DECODED.jsonl -- how late is the target behind the trigger, in slots and in
transaction index, measured by joining his buys to the scorer's recorded triggers.

Rows scanned: the archive copy only, files from the hour before his earliest transaction.
Memory: streaming; keeps only rows whose mint he traded."""
import collections, glob, gzip, json, os, re, sys
DEC = sys.argv[1]
ROWS = "/home/mdghlas/study_archive/day5_2026-09-16/rows"
GUARDED = ("router_0x1c_buy_after_trigger", "router_0x22_buy_amm_after_trigger")

his = [json.loads(l) for l in open(DEC)]
his = [r for r in his if r.get("ours") and r.get("kind") == "buy" and r.get("mint")]
mints = {r["mint"] for r in his}
lo_bt = min(r["blockTime"] for r in his if r.get("blockTime"))
import datetime
start = datetime.datetime.utcfromtimestamp(lo_bt - 3600).strftime("%Y%m%dT%H")
files = [f for f in sorted(glob.glob(ROWS + "/triggers_*.jsonl.gz")) if os.path.basename(f)[9:20] >= start]
mre = re.compile(r'"m":"([1-9A-HJ-NP-Za-km-z]{32,44})"')
rows = collections.defaultdict(list)   # mint -> [(s, lead_u, lead_txi, lane, age, venue)]
n = 0
for f in files:
    with gzip.open(f, "rt") as g:
        for line in g:
            m = mre.search(line)
            if m and m.group(1) in mints:
                r = json.loads(line); n += 1
                rows[r["m"]].append((r["s"], r.get("lead_u"), r.get("lead_txi"), r.get("lane"), r.get("age"), r.get("venue")))
for v in rows.values(): v.sort()
print(f"his buys: {len(his)} on {len(mints)} mints | rows scanned from {len(files)} files, {n:,} rows on his mints, {len(rows)} mints with a row")

def bucket(d): return "0" if d == 0 else "1" if d == 1 else "2" if d == 2 else "3-5" if d <= 5 else "6-20" if d <= 20 else ">20"

# ---- M1: guarded copies vs THEIR OWN tracked wallet's recorded trigger ----
print("\n== M1. Guarded copy-buys (0x1c/0x22) vs the tracked wallet's own recorded buy on that coin ==")
off = collections.Counter(); dtxi = []; nomatch = 0; before = 0; found_ahead = 0
for r in his:
    if r["route"] not in GUARDED: continue
    cands = [x for x in rows.get(r["mint"], []) if x[1] == r.get("trigger_wallet")]
    if not cands: nomatch += 1; continue
    prev = [x for x in cands if x[0] <= r["slot"]]
    if not prev: before += 1; continue
    s, lu, ltxi, lane, age, venue = prev[-1]
    d = r["slot"] - s; off[bucket(d)] += 1
    if d == 0 and ltxi is not None and r.get("txi") is not None:
        dtxi.append(r["txi"] - ltxi)
tot = sum(off.values())
print(f"  copies with the tracked wallet's buy in our rows: {tot}; no row for that wallet+coin: {nomatch}; his copy BEFORE their first recorded buy: {before}")
print("  slot offset (copy slot - their buy slot):", {k: f"{v} ({100*v/max(tot,1):.0f}%)" for k, v in sorted(off.items(), key=lambda kv: ["0","1","2","3-5","6-20",">20"].index(kv[0]))})
if dtxi:
    dtxi.sort(); print(f"  same-slot: his index minus theirs, p10/p50/p90 = {dtxi[len(dtxi)//10]} / {dtxi[len(dtxi)//2]} / {dtxi[9*len(dtxi)//10]}; ahead of them (negative): {sum(1 for x in dtxi if x<0)} of {len(dtxi)}; at exactly +1: {sum(1 for x in dtxi if x==1)}")

# ---- M2: every LANDED buy vs the latest recorded trigger on that coin ----
print("\n== M2. Landed buys (all routes) vs the latest recorded trigger on the same coin ==")
byroute = collections.defaultdict(lambda: {"off": collections.Counter(), "dtxi": [], "none": 0, "lane": collections.Counter(), "age0": 0, "n": 0})
for r in his:
    if not r["landed"]: continue
    b = byroute[r["route"]]; b["n"] += 1
    prev = [x for x in rows.get(r["mint"], []) if x[0] <= r["slot"] and r["slot"] - x[0] <= 60]
    if not prev: b["none"] += 1; continue
    s, lu, ltxi, lane, age, venue = prev[-1]
    d = r["slot"] - s; b["off"][bucket(d)] += 1; b["lane"][lane] += 1
    if age is not None and age <= 1: b["age0"] += 1
    if d == 0 and ltxi is not None and r.get("txi") is not None: b["dtxi"].append(r["txi"] - ltxi)
for rt, b in sorted(byroute.items(), key=lambda kv: -kv[1]["n"]):
    tot = sum(b["off"].values())
    o = {k: f"{100*v/max(tot,1):.0f}%" for k, v in sorted(b["off"].items(), key=lambda kv: ["0","1","2","3-5","6-20",">20"].index(kv[0]))}
    line = f"  {rt:36s} landed {b['n']:4d} | with a trigger <=60 slots before: {tot:4d} ({100*tot/b['n']:.0f}%) | offset {o} | trigger lane {dict(b['lane'])} | coin age<=1 slot at trigger: {b['age0']}"
    if b["dtxi"]:
        t = sorted(b["dtxi"]); line += f"\n{'':40s}same-slot index gap p10/p50/p90 = {t[len(t)//10]}/{t[len(t)//2]}/{t[9*len(t)//10]}, ahead {sum(1 for x in t if x<0)}, at +1: {sum(1 for x in t if x==1)}, within +10: {sum(1 for x in t if 0<x<=10)} of {len(t)}"
    print(line)

# ---- M3: intents, not copies ----
print("\n== M3. Intents (signal id + coin), not copies ==")
byi = collections.defaultdict(lambda: collections.defaultdict(lambda: [0, 0]))
for r in his:
    k = (r.get("signal_id"), r["mint"]); byi[r["route"]][k][0] += 1; byi[r["route"]][k][1] += r["landed"]
for rt, d in sorted(byi.items(), key=lambda kv: -len(kv[1])):
    copies = sum(v[0] for v in d.values()); landed_i = sum(1 for v in d.values() if v[1] > 0)
    print(f"  {rt:36s} intents {len(d):4d}  copies {copies:4d} ({copies/len(d):.1f}/intent)  intents that landed {landed_i:4d} ({100*landed_i/len(d):.0f}%)")
