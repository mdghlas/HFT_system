#!/usr/bin/env python3
"""18 - skilled or lucky (PLAN.md here)."""
import gzip, csv, json, os, sys, math, collections, statistics
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); sys.path.insert(0, RES)
import studylib as L
csv.field_size_limit(1 << 26)
SP = json.load(open(os.path.join(RES, "00_data_layer", "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]; STOP = SP["window"]["to_slot"]; MED = SP["median_slot_in_scope"]
HOURS_AFTER = SP["second_half_hours"]


def f(x): return float(x) if x not in ("", None) else None


def coin_edge(lst):
    acc = collections.defaultdict(list)
    for m, fl in lst: acc[m].append(fl)
    per = [sum(v) / len(v) for v in acc.values()]
    return per


def spearman(a, b):
    def rank(x):
        o = sorted(range(len(x)), key=lambda i: x[i]); r = [0] * len(x)
        for k, i in enumerate(o): r[i] = k
        return r
    ra, rb = rank(a), rank(b); n = len(a); ma = (n - 1) / 2
    cov = sum((x - ma) * (y - ma) for x, y in zip(ra, rb)); va = sum((x - ma) ** 2 for x in ra)
    return cov / va if va else None


def main():
    pre = collections.defaultdict(list); post = collections.defaultdict(list); crea = collections.defaultdict(lambda: collections.defaultdict(set))
    with gzip.open(os.path.join(RES, "00_data_layer", "rows_slim.tsv.gz"), "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            if r["lane"] != "W" or r["in_scope"] != "1": continue
            s = int(r["s"])
            if s < WFROM or s > STOP or s == MED: continue
            fl = f(r["s1p1_flip"])
            if fl is None: continue
            age = int(r["age"]) if r["age"] else None; q = f(r["q"]) or 0
            if age is None or age < 1 or q < 0.5: continue
            w = r["lead_u"]; hot = r["hot"] == "1"; h5 = f(r["s1p1_hold5"])
            if s < MED:
                pre[w].append((s, r["m"], fl)); crea[w][r["creator"]].add(r["m"])
            else:
                post[w].append((r["m"], fl, hot, h5, f(r["s2p1_flip"]), f(r["s3p1_flip"]), f(r["s2p1_hold5"]), f(r["s3p1_hold5"])))
    out = {"wallets_before": len(pre), "wallets_after": len(post)}
    W = {}
    for w, lst in pre.items():
        coins = {m for _, m, _ in lst}
        if len(coins) < 5: continue
        lst.sort(); h = (len(lst) + 1) // 2
        e1 = coin_edge([(m, fl) for _, m, fl in lst[:h]]); e2 = coin_edge([(m, fl) for _, m, fl in lst[h:]])
        per = coin_edge([(m, fl) for _, m, fl in lst]); n = len(per); mean = sum(per) / n
        sd = statistics.pstdev(per) if n > 1 else 0.0; se = sd / math.sqrt(n) if n > 1 else None
        top = max((len(v) for v in crea[w].values()), default=0)
        W[w] = {"n": n, "edge": mean, "se": se, "sd": sd, "cons": (sum(e1) / len(e1) > 0 and sum(e2) / len(e2) > 0) if e1 and e2 else False,
                "lcb": (n >= 10 and se is not None and mean - 2 * se > 0), "dev": (n >= 3 and top >= 0.5 * n and top >= 3)}
    out["wallets_ge5_coins_before"] = len(W)
    # 1. persistence
    both = []
    for w, a in W.items():
        p = post.get(w)
        if not p: continue
        per = coin_edge([(t[0], t[1]) for t in p])
        if len(per) >= 3: both.append((a["edge"], sum(per) / len(per), w, len(per)))
    both.sort()
    out["persistence"] = {"wallets": len(both), "spearman": spearman([b[0] for b in both], [b[1] for b in both])}
    q = len(both) // 5; qt = []
    for i in range(5):
        seg = both[i * q:(i + 1) * q] if i < 4 else both[4 * q:]
        after = [b[1] for b in seg]
        qt.append({"quintile": i + 1, "wallets": len(seg), "before_edge_mean": sum(b[0] for b in seg) / len(seg), "after_edge_mean": sum(after) / len(after),
                   "after_se": statistics.pstdev(after) / math.sqrt(len(after)), "share_positive_after": sum(1 for x in after if x > 0) / len(after)})
    out["persistence"]["by_before_quintile"] = qt
    # 2. reliability
    ma = sum(b[0] for b in both) / len(both); mb = sum(b[1] for b in both) / len(both)
    cov = sum((b[0] - ma) * (b[1] - mb) for b in both) / (len(both) - 1)
    var_before = sum((b[0] - ma) ** 2 for b in both) / (len(both) - 1)
    within = []
    for b in both: within.append(W[b[2]]["sd"] ** 2)
    noise = sum(within) / len(within)
    out["reliability"] = {"true_between_wallet_variance": cov, "observed_variance_before": var_before, "within_wallet_coin_variance": noise,
                          "true_sd": math.sqrt(cov) if cov > 0 else 0.0, "population_mean_before": ma,
                          "reliability_at_n_coins": {n: (cov / (cov + noise / n) if cov > 0 else 0.0) for n in (5, 10, 20, 50, 100)}}
    # 3. gates judged after
    def judge(sel, rows_filter=None):
        ws = [w for w, a in W.items() if sel(a)]
        xs = []; gs = []; h5 = []; g5 = []; pos = 0; nw = 0; sz = {k: ([], []) for k in ("flip2", "flip3", "hold5_2", "hold5_3")}
        for w in ws:
            p = post.get(w)
            if not p: continue
            p2 = [t for t in p if (rows_filter is None or rows_filter(t))]
            if not p2: continue
            per = coin_edge([(t[0], t[1]) for t in p2]); nw += 1; pos += (sum(per) / len(per) > 0)
            for t in p2:
                m, fl, hot, hh = t[0], t[1], t[2], t[3]
                xs.append(fl); gs.append(m)
                if hh is not None: h5.append(hh); g5.append(m)
                for nm, idx in (("flip2", 4), ("flip3", 5), ("hold5_2", 6), ("hold5_3", 7)):
                    if t[idx] is not None: sz[nm][0].append(t[idx]); sz[nm][1].append(m)
        m_, se, n, G = L.cr1_mean(xs, gs); m5, se5, n5, _ = L.cr1_mean(h5, g5)
        bysz = {}
        for k, (a, b) in sz.items():
            mm, ss, nn, _ = L.cr1_mean(a, b); bysz[k] = {"mean": mm, "se": ss, "n": nn}
        return {"by_size": bysz, "wallets_passing_before": len(ws), "wallets_trading_after": nw, "share_wallets_positive_after": (pos / nw if nw else None),
                "triggers_after": n, "triggers_per_day_after": (n / HOURS_AFTER * 24 if n else 0), "coins_after": G,
                "flip_edge_after": m_, "flip_se": se, "hold5_edge_after": m5, "hold5_se": se5}
    gates = {"G0 >=5 coins": lambda a: True, "G1 consistency gate": lambda a: a["cons"], "G2 lower bound > 0 (>=10 coins)": lambda a: a["lcb"],
             "G3 consistency AND lower bound": lambda a: a["cons"] and a["lcb"], "NOT consistent": lambda a: not a["cons"],
             "dev-side wallets (>=3 coins, >= half from one creator)": lambda a: a["dev"]}
    out["gates"] = {}
    for name, sel in gates.items():
        out["gates"][name] = judge(sel)
        if not name.startswith(("dev", "NOT")):
            out["gates"][name + " | dev-side removed"] = judge(lambda a, sel=sel: sel(a) and not a["dev"])
            out["gates"][name + " | hot rows only"] = judge(sel, rows_filter=lambda t: t[2])
    # 4. hot rows from wallets with NO qualifying history (fewer than 5 coins before)
    xs = []; gs = []; ws = set()
    for w, p in post.items():
        if w in W: continue
        for t in p:
            if t[2]: xs.append(t[1]); gs.append(t[0]); ws.add(w)
    m_, se, n, G = L.cr1_mean(xs, gs)
    out["hot_rows_after_from_wallets_with_under_5_coins_before"] = {"wallets": len(ws), "triggers": n, "coins": G, "flip_edge": m_, "se": se}
    json.dump(out, open(os.path.join(D, "luck_result.json"), "w"), indent=1)
    Wr = ["# 18 — skilled or lucky: how much of a wallet's record repeats\n", "Plan: `PLAN.md`. Edge = 1 SOL, position 1, sold at the end of the next slot, net of fees and study tips; a wallet's edge = mean over its coins. Gates computed only from the first half, judged only on the second.\n",
          f"Wallets with ≥ 5 coins before: {len(W):,}; of them with ≥ 3 coins after: {len(both):,}.\n",
          f"## 1. Persistence\n\nRank correlation before ↔ after: **{out['persistence']['spearman']:+.3f}** ({len(both):,} wallets).\n\n| before-quintile | wallets | edge before | edge after ± SE | wallets positive after |\n|---|---|---|---|---|"]
    for r in qt: Wr.append(f"| {r['quintile']} | {r['wallets']} | {r['before_edge_mean']:+.4f} | {r['after_edge_mean']:+.4f} ± {r['after_se']:.4f} | {r['share_positive_after']:.2f} |")
    rl = out["reliability"]
    Wr.append(f"\n## 2. How much of a record is luck\n\nTrue spread between wallets (SD of true edges): {rl['true_sd']:.4f}; one coin's noise SD: {math.sqrt(rl['within_wallet_coin_variance']):.4f}. Share of an n-coin record that is signal: " + ", ".join(f"n={n}: {v:.2f}" for n, v in rl["reliability_at_n_coins"].items()) + ".\n")
    Wr.append("## 3. Gates (from the first half), judged on the second half\n\n| gate | wallets passing | trading after | wallets positive after | triggers/day after | flip after ± SE | hold5 after ± SE |\n|---|---|---|---|---|---|---|")
    for name, g in out["gates"].items():
        if not g["triggers_after"]: Wr.append(f"| {name} | {g['wallets_passing_before']} | 0 | — | 0 | — | — |"); continue
        Wr.append(f"| {name} | {g['wallets_passing_before']:,} | {g['wallets_trading_after']:,} | {g['share_wallets_positive_after']:.2f} | {g['triggers_per_day_after']:.0f} | {g['flip_edge_after']:+.4f} ± {g['flip_se']:.4f} | {g['hold5_edge_after']:+.4f} ± {g['hold5_se']:.4f} |")
    h = out["hot_rows_after_from_wallets_with_under_5_coins_before"]
    Wr.append(f"\nHot rows after the median from wallets with fewer than 5 coins before it: {h['flip_edge']:+.4f} ± {h['se']:.4f} (n {h['triggers']:,}, wallets {h['wallets']:,}, coins {h['coins']:,}).\n")
    open(os.path.join(D, "RESULT.md"), "w").write("\n".join(Wr) + "\n")
    print("DONE")


if __name__ == "__main__":
    main()
