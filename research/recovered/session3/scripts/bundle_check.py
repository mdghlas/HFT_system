import json, glob, collections, statistics as st
creates = {}
for p in glob.glob("pump/w_*.jsonl"):
    for line in open(p):
        r = json.loads(line)
        if r["k"] == "c" and r["m"] and r["m"] not in creates:
            creates[r["m"]] = (r["s"], r["i"], r.get("cr") or r["u"], r["g"])
ev = collections.defaultdict(list)
for p in glob.glob("pump/w_*.jsonl"):
    for line in open(p):
        r = json.loads(line)
        if r["k"] != "t": continue
        c = creates.get(r["m"])
        if c and r["s"] == c[0]:
            ev[r["m"]].append((r["i"], r["u"], r["b"], r["q"] / 1e9, r["g"], r["p"], r.get("inv", "")[:8]))
print("creates", len(creates), "with same-slot events", len(ev))
gap1 = collections.Counter(); contig_len = collections.Counter(); share_contig = []; n_dev = 0; n_after = []
first_gap = []; contig_sol = []; later_sol = []; dev_present = 0
same_payer = 0; contig_buys_total = 0
rows = []
for m, lst in ev.items():
    cs = creates[m]; lst.sort()
    dev = [x for x in lst if x[0] == cs[1] and x[2] == 1]
    if dev: dev_present += 1
    after = [x for x in lst if x[0] > cs[1]]
    buys_after = [x for x in after if x[2] == 1]
    if not buys_after: n_after.append(0); continue
    n_after.append(len(buys_after))
    g = buys_after[0][0] - cs[1]; first_gap.append(g)
    # contiguous block right after the create tx: txi == create_txi+1, +2, ... (buys only, consecutive)
    k = 0; t = cs[1]; sol_c = 0.0; payers = set()
    for x in buys_after:
        if x[0] == t + 1:
            k += 1; t = x[0]; sol_c += x[3]; payers.add(x[5])
        else: break
    contig_len[k] += 1
    contig_sol.append(sol_c); later_sol.append(sum(x[3] for x in buys_after) - sol_c)
    if k > 0 and cs[2] in payers: same_payer += 1
    rows.append({"k": k, "sol_c": sol_c, "later": sum(x[3] for x in buys_after) - sol_c, "n_after": len(buys_after), "first_gap": g, "dev_sol": dev[0][3] if dev else 0})
def q(xs, p):
    xs = sorted(xs); return xs[int((len(xs) - 1) * p)] if xs else None
print("dev buy present", dev_present, "/", len(ev))
print("first buy gap after create tx (txi): p10/p50/p90", q(first_gap, .1), q(first_gap, .5), q(first_gap, .9), " share gap==1:", round(sum(1 for g in first_gap if g == 1) / len(first_gap), 3))
print("contiguous buy block length right after create:", sorted(contig_len.items()))
print("contiguous block SOL p50/p90", q(contig_sol, .5), q(contig_sol, .9), " later-in-slot SOL p50/p90", q(later_sol, .5), q(later_sol, .9))
print("share of same-slot buy SOL that is contiguous (mean of ratios):", round(st.mean([r["sol_c"] / (r["sol_c"] + r["later"]) for r in rows if r["sol_c"] + r["later"] > 0]), 3))
print("contiguous block where creator pays for a buy:", same_payer)
# by dev buy size bins
bins = collections.defaultdict(list)
for r in rows:
    d = r["dev_sol"]; b = "<0.5" if d < .5 else "0.5-2" if d < 2 else "2-5" if d < 5 else ">=5"
    bins[b].append(r)
for b, rs in sorted(bins.items()):
    print(b, "n", len(rs), "contig_len p50", q([r["k"] for r in rs], .5), "contig_sol p50", round(q([r["sol_c"] for r in rs], .5), 3), "later_sol p50", round(q([r["later"] for r in rs], .5), 3), "n_after p50", q([r["n_after"] for r in rs], .5))
json.dump({"first_gap_hist": collections.Counter(min(g, 20) for g in first_gap), "contig_len": dict(contig_len)}, open("bundle_check.json", "w"))
