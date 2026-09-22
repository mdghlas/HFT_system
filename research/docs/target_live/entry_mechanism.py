#!/usr/bin/env python3
"""entry_mechanism.py DECODED.jsonl -- what does he react to, and how fast? Full-decode version.
M4 guarded copies split by coin age at the tracked wallet's buy (creation snipe vs a real copy)
M5 every landed entry on a 'slots since the coin was created' axis, by route and lane byte
M6 direct buys: is one of his tracked wallets in the same slot / the slot before?
M7 where his tracked wallets themselves sit in the block (their txi), so '+N transactions' has a time scale
"""
import collections, glob, gzip, json, os, re, sys, datetime
DEC = sys.argv[1]; ROWS = "/home/mdghlas/study_archive/day5_2026-09-16/rows"
GUARDED = ("router_0x1c_buy_after_trigger", "router_0x22_buy_amm_after_trigger")
his = [json.loads(l) for l in open(DEC)]
buys = [r for r in his if r.get("ours") and r.get("kind") == "buy" and r.get("mint")]
tracked = {r["trigger_wallet"] for r in buys if r.get("trigger_wallet")}
mints = {r["mint"] for r in buys}
lo = min(r["blockTime"] for r in buys if r.get("blockTime"))
start = datetime.datetime.fromtimestamp(lo - 3600, datetime.UTC).strftime("%Y%m%dT%H")
files = [f for f in sorted(glob.glob(ROWS + "/triggers_*.jsonl.gz")) if os.path.basename(f)[9:20] >= start]
mre = re.compile(r'"m":"([1-9A-HJ-NP-Za-km-z]{32,44})"'); ure = re.compile(r'"lead_u":"([1-9A-HJ-NP-Za-km-z]{32,44})"')
rows = collections.defaultdict(list); tracked_rows = []; n = 0
for f in files:
    with gzip.open(f, "rt") as g:
        for line in g:
            m = mre.search(line); u = ure.search(line)
            keep_m = m and m.group(1) in mints; keep_u = u and u.group(1) in tracked
            if not (keep_m or keep_u): continue
            r = json.loads(line); n += 1
            t = (r["s"], r.get("lead_u"), r.get("lead_txi"), r.get("lane"), r.get("age"), r.get("venue"))
            if keep_m: rows[r["m"]].append(t)
            if keep_u: tracked_rows.append((r.get("lead_u"), r["s"], r.get("lead_txi"), r.get("age"), r.get("lane")))
for v in rows.values(): v.sort()
span = (max(r["blockTime"] for r in buys) - lo) / 3600
print(f"window {span:.1f} h | his buys {len(buys)} on {len(mints)} mints | tracked wallets named in guards: {len(tracked)} | rows kept {n:,} from {len(files)} files")
def b(d): return "0" if d == 0 else "1" if d == 1 else "2" if d == 2 else "3-5" if d <= 5 else "6-20" if d <= 20 else ">20"
ORDER = ["0", "1", "2", "3-5", "6-20", ">20"]
def show(c): t = sum(c.values()); return {k: f"{100*c[k]/max(t,1):.0f}%" for k in ORDER if k in c}, t

print("\n== M4. Guarded copies vs the tracked wallet's own buy, split by the coin's age at THEIR buy ==")
grp = {"creation slot (age<=1)": collections.Counter(), "older coin (age>1)": collections.Counter()}
gap = {"creation slot (age<=1)": [], "older coin (age>1)": []}; their_txi = []
for r in buys:
    if r["route"] not in GUARDED: continue
    prev = [x for x in rows.get(r["mint"], []) if x[1] == r.get("trigger_wallet") and x[0] <= r["slot"]]
    if not prev: continue
    s, lu, ltxi, lane, age, venue = prev[-1]; k = "creation slot (age<=1)" if (age is not None and age <= 1) else "older coin (age>1)"
    d = r["slot"] - s; grp[k][b(d)] += 1
    if d == 0 and ltxi is not None and r.get("txi") is not None: gap[k].append(r["txi"] - ltxi); their_txi.append(ltxi)
for k in grp:
    o, t = show(grp[k]); g = sorted(gap[k])
    print(f"  {k:24s} n={t:4d} offset {o}" + (f" | same-slot index gap p10/p50/p90 {g[len(g)//10]}/{g[len(g)//2]}/{g[9*len(g)//10]}" if g else ""))
if their_txi:
    t = sorted(their_txi); print(f"  the tracked wallets' own index in the block (same-slot cases): p10/p50/p90 = {t[len(t)//10]}/{t[len(t)//2]}/{t[9*len(t)//10]}")

print("\n== M5. Landed entries: slots since the coin was created (creation slot = s - age of the nearest earlier trigger) ==")
byr = collections.defaultdict(collections.Counter); bylane = collections.defaultdict(collections.Counter); nomatch = collections.Counter()
for r in buys:
    if not r["landed"]: continue
    prev = [x for x in rows.get(r["mint"], []) if x[0] <= r["slot"] and x[4] is not None]
    if not prev: nomatch[r["route"]] += 1; continue
    s, lu, ltxi, lane, age, venue = prev[-1]; since = r["slot"] - (s - age)
    k = "0" if since == 0 else "1" if since == 1 else "2-5" if since <= 5 else "6-20" if since <= 20 else "21-100" if since <= 100 else ">100"
    byr[r["route"]][k] += 1; bylane[r.get("lane")][k] += 1
for rt, c in sorted(byr.items(), key=lambda kv: -sum(kv[1].values())):
    t = sum(c.values()); print(f"  {rt:36s} n={t:4d} " + str({k: f"{100*c[k]/t:.0f}%" for k in ["0","1","2-5","6-20","21-100",">100"] if k in c}) + f"  (no row: {nomatch[rt]})")
print("  by his lane byte:")
for ln, c in sorted(bylane.items(), key=lambda kv: -sum(kv[1].values())):
    t = sum(c.values()); print(f"    lane {str(ln):4s} n={t:4d} " + str({k: f"{100*c[k]/t:.0f}%" for k in ["0","1","2-5","6-20","21-100",">100"] if k in c}))

print("\n== M6. Landed DIRECT buys: is one of his tracked wallets recorded on that coin in the same slot or the slot before? ==")
same = prevs = none = 0; total = 0
for r in buys:
    if not r["landed"] or r["route"] in GUARDED: continue
    total += 1
    tw = [x for x in rows.get(r["mint"], []) if x[1] in tracked and 0 <= r["slot"] - x[0] <= 1]
    if any(r["slot"] - x[0] == 0 for x in tw): same += 1
    elif tw: prevs += 1
    else: none += 1
print(f"  landed direct buys {total}: tracked wallet in the SAME slot {same} ({100*same/total:.0f}%), in the slot BEFORE {prevs} ({100*prevs/total:.0f}%), neither {none} ({100*none/total:.0f}%)")

print("\n== M7. His tracked wallets' own recorded triggers (all coins): where do THEY land, and on how old a coin? ==")
byw = collections.defaultdict(list)
for u, s, ltxi, age, lane in tracked_rows: byw[u].append((ltxi, age))
for u, v in sorted(byw.items(), key=lambda kv: -len(kv[1]))[:8]:
    tx = sorted(x[0] for x in v if x[0] is not None); ag = [x[1] for x in v if x[1] is not None]
    c0 = sum(1 for a in ag if a <= 1)
    print(f"  {u[:8]}…  triggers {len(v):5d}  their txi p10/p50/p90 {tx[len(tx)//10]}/{tx[len(tx)//2]}/{tx[9*len(tx)//10]}  creation-slot share {100*c0/max(len(ag),1):.0f}%")
