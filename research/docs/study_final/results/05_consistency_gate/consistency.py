#!/usr/bin/env python3
"""The consistency gate (DAY5_EXECUTION_PLAN.md C2 criterion 2), derived on the first half and confirmed on
the second. Entity = the trigger wallet (lane W, age >= 1, q >= 0.5 SOL) or the creator (lane C). Edge = the
1 SOL flip at fill position 1, per-coin means first. T = the in-scope median slot. Pre-T rows of an entity,
in slot order, are cut at their count midpoint; the entity is CONSISTENT when the per-coin-mean edge is > 0 in
both halves. Depth floor: >= 5 pre-T coins (>= 10 as sensitivity). Forward edge = mean over its post-T
per-coin means (>= 1 post-T coin; >= 5 as sensitivity). Separation = mean forward edge of consistent minus
not-consistent entities, SE by delete-one-block jackknife over 20 coin blocks and by a coin-cluster
bootstrap. Lane C counts distinct coins (trap 1) and its member count is asserted non-zero. Provisional when
< 30 entities or < 30 post-T coin clusters in either arm. Thresholds declared before looking (STUDY_PLAN.md).
Criterion 2: on lane W (>= 5 coins) the separation must be >= 2 clustered SEs in the held-out half."""
import gzip, csv, json, os, sys, math, collections, random
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); DL = os.path.join(os.path.dirname(D), "00_data_layer")
csv.field_size_limit(1 << 26)
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
MED = SP["median_slot_in_scope"]; WFROM = SP["window"]["from_slot"]; CLEAN = SP["clean_until"]["slot"]; V1 = SP["v1_blind_from"]["slot"]
def f(x): return float(x) if x not in ("", None) else None

def load(include_prewindow):
    rows = {"W": [], "C": []}
    with gzip.open(os.path.join(DL, "rows_slim.tsv.gz"), "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            if r["in_scope"] != "1": continue
            s = int(r["s"])
            if s < WFROM and not include_prewindow: continue
            flip = f(r["s1p1_flip"])
            if flip is None: continue
            if r["lane"] == "W":
                age = int(r["age"]) if r["age"] else None; q = f(r["q"]) or 0
                if age is None or age < 1 or q < 0.5: continue
                rows["W"].append((s, r["lead_u"], r["m"], flip))
            else:
                rows["C"].append((s, r["creator"], r["m"], flip))
    return rows

def analyse(rows, T, hi, depth, post_min):
    pre = collections.defaultdict(list); post = collections.defaultdict(lambda: collections.defaultdict(list))
    for s, e, m, fl in rows:
        if s < T: pre[e].append((s, m, fl))
        elif T < s < hi: post[e][m].append(fl)
    def edge_of(lst):
        acc = collections.defaultdict(list)
        for s, m, fl in lst: acc[m].append(fl)
        return L.mean([L.mean(v) for v in acc.values()]) if acc else None
    ents = []
    for e, lst in pre.items():
        mints = {m for _, m, _ in lst}
        if len(mints) < depth or len(post.get(e, {})) < post_min: continue
        lst.sort(); h = (len(lst) + 1) // 2
        e1 = edge_of(lst[:h]); e2 = edge_of(lst[h:])
        if e1 is None or e2 is None: continue
        cons = e1 > 0 and e2 > 0
        pm = post[e]
        ents.append({"e": e, "cons": cons, "pre_edge": edge_of(lst), "post": {m: L.mean(v) for m, v in pm.items()}, "n_pre_mints": len(mints)})
    if not ents: return {"n_entities": 0}
    def fwd_mean(sel, drop=None, blk=None):
        vals = []
        for x in ents:
            if not sel(x): continue
            pm = [v for m, v in x["post"].items() if drop is None or blk[m] != drop]
            if pm: vals.append(L.mean(pm))
        return L.mean(vals) if vals else None
    mints_post = sorted({m for x in ents for m in x["post"]})
    blk = {m: (hash(m) * 2654435761) % 20 for m in mints_post}
    out = {"n_entities": len(ents), "n_consistent": sum(1 for x in ents if x["cons"]), "n_not": sum(1 for x in ents if not x["cons"]), "n_post_mints": len(mints_post)}
    for name, sel in (("consistent", lambda x: x["cons"]), ("not_consistent", lambda x: not x["cons"]), ("all", lambda x: True)):
        pt = fwd_mean(sel)
        jk = [fwd_mean(sel, b, blk) for b in range(20)]
        se = L.jack_se_vals(jk) if hasattr(L, "jack_se_vals") else None
        if se is None:
            v = [x for x in jk if x is not None]; B = len(v)
            se = math.sqrt((B - 1.0) / B * sum((x - sum(v) / B) ** 2 for x in v)) if B >= 3 else None
        cl = len({m for x in ents if sel(x) for m in x["post"]})
        out[name] = {"mean_fwd": pt, "se_jackknife": se, "n": sum(1 for x in ents if sel(x)), "post_mint_clusters": cl, "provisional": sum(1 for x in ents if sel(x)) < 30 or cl < 30,
                     "share_fwd_positive": (sum(1 for x in ents if sel(x) and L.mean(list(x["post"].values())) > 0) / max(1, sum(1 for x in ents if sel(x))))}
    d = out["consistent"]["mean_fwd"] - out["not_consistent"]["mean_fwd"] if (out["consistent"]["mean_fwd"] is not None and out["not_consistent"]["mean_fwd"] is not None) else None
    jk = []
    for b in range(20):
        a = fwd_mean(lambda x: x["cons"], b, blk); c = fwd_mean(lambda x: not x["cons"], b, blk)
        if a is not None and c is not None: jk.append(a - c)
    B = len(jk); se_d = math.sqrt((B - 1.0) / B * sum((x - sum(jk) / B) ** 2 for x in jk)) if B >= 3 else None
    # coin-cluster bootstrap on the difference
    by = collections.defaultdict(list)
    for i, x in enumerate(ents):
        for m in x["post"]: by[m].append(i)
    keys = list(by); rng = random.Random(5); bs = []
    for _ in range(300):
        cnt = collections.Counter()
        for _ in range(len(keys)): cnt[keys[rng.randrange(len(keys))]] += 1
        va = []; vb = []
        for x in ents:
            pm = [v for m, v in x["post"].items() for _ in range(cnt[m])]
            if not pm: continue
            (va if x["cons"] else vb).append(L.mean(pm))
        if va and vb: bs.append(L.mean(va) - L.mean(vb))
    se_b = math.sqrt(sum((x - L.mean(bs)) ** 2 for x in bs) / (len(bs) - 1)) if len(bs) > 3 else None
    out["separation"] = {"diff": d, "se_jackknife": se_d, "se_bootstrap": se_b, "separated_2se": bool(d is not None and se_d and d > 2 * se_d),
                         "provisional": out["consistent"]["provisional"] or out["not_consistent"]["provisional"]}
    # the gate's precision: share of consistent entities with positive forward edge vs not
    return out

def main():
    res = {"definition": __doc__, "median_slot": MED, "runs": {}}
    for scope_name, prewin in (("five-day window", False), ("sensitivity: whole archive as prior history", True)):
        rows = load(prewin)
        for lane in ("W", "C"):
            for depth in (5, 10):
                for post_min in (1, 5):
                    for hname, hi in (("held-out: s > median", 1 << 62), ("held-out pre-v1", V1)):
                        key = f"{scope_name} | lane {lane} | >= {depth} pre coins | >= {post_min} post coins | {hname}"
                        res["runs"][key] = analyse(rows[lane], MED, hi, depth, post_min)
                        r = res["runs"][key]
                        if r.get("n_entities"):
                            print(key, "->", f"cons {r['consistent']['mean_fwd']:+.4f}±{r['consistent']['se_jackknife'] or 0:.4f} (n {r['consistent']['n']}) vs not {r['not_consistent']['mean_fwd']:+.4f}±{r['not_consistent']['se_jackknife'] or 0:.4f} (n {r['not_consistent']['n']}); sep {r['separation']['diff']:+.4f} ± {r['separation']['se_jackknife'] or 0:.4f} (boot {r['separation']['se_bootstrap'] or 0:.4f}) separated={r['separation']['separated_2se']} prov={r['separation']['provisional']}")
                        else: print(key, "-> no entities")
    prim = res["runs"]["five-day window | lane W | >= 5 pre coins | >= 1 post coins | held-out: s > median"]
    primc = res["runs"]["five-day window | lane C | >= 5 pre coins | >= 1 post coins | held-out: s > median"]
    res["verdict_C2_criterion_2"] = {"lane_W_separated_2se": prim.get("separation", {}).get("separated_2se"), "lane_W_provisional": prim.get("separation", {}).get("provisional"),
                                     "lane_C_separated_2se": primc.get("separation", {}).get("separated_2se"), "lane_C_provisional": primc.get("separation", {}).get("provisional"),
                                     "lane_C_members_nonzero": primc.get("n_entities", 0) > 0}
    json.dump(res, open(os.path.join(D, "consistency_result.json"), "w"), indent=1, default=str)
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write("# The consistency gate — does 'profitable in both halves of its own history' predict forward edge?\n\n")
        fh.write(f"Derived on the first half (rows before the in-scope median slot {MED}), confirmed on the second. Edge = 1 SOL flip at position 1, per-coin means first. SE: delete-one-block jackknife over 20 coin blocks (a coin-cluster bootstrap beside it).\n\n| run | entities (consistent / not) | consistent fwd/SOL ± SE | not-consistent fwd/SOL ± SE | separation ± SE (boot) | separated at 2 SE | provisional |\n|---|---|---|---|---|---|---|\n")
        for k, r in res["runs"].items():
            if not r.get("n_entities"): fh.write(f"| {k} | 0 | | | | | |\n"); continue
            c = r["consistent"]; n = r["not_consistent"]; s = r["separation"]
            fh.write(f"| {k} | {r['n_entities']} ({c['n']} / {n['n']}) | {L.fmt_pm(c['mean_fwd'], c['se_jackknife'])} | {L.fmt_pm(n['mean_fwd'], n['se_jackknife'])} | {L.fmt_pm(s['diff'], s['se_jackknife'])} ({'n/a' if s['se_bootstrap'] is None else round(s['se_bootstrap'], 4)}) | {s['separated_2se']} | {s['provisional']} |\n")
        fh.write(f"\n**C2 criterion 2:** {json.dumps(res['verdict_C2_criterion_2'])}\n")
    print(json.dumps(res["verdict_C2_criterion_2"]))

if __name__ == "__main__":
    main()
