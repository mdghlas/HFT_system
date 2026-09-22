#!/usr/bin/env python3
"""14 - congestion entry from a post-execution stream (PLAN.md in this folder, written before this ran).

One streaming pass: rows_slim.tsv.gz (scope flags) in lockstep with the archive's row files (pre_sol_5 and the
end-of-slot reserves are only there). Unit = the last lane-W in-scope row of a (coin, slot). Fill = end of slot
s + k_in (k_in 0/1/2), exit = end of slot s + k_in + h (h 1/5/10), 1 SOL, studylib.Position costs.
Derive on s < median, confirm on s > median. Output: congestion_result.json + RESULT.md.
"""
import gzip, json, glob, os, sys, time, math, collections
from array import array

D = os.path.dirname(os.path.abspath(__file__)); R = os.path.dirname(D)
sys.path.insert(0, R)
import studylib as L

ROWS = "/home/mdghlas/HFT_system/study_archive/rows"
SP = json.load(open(os.path.join(R, "00_data_layer", "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]; STOP = SP["window"]["to_slot"]; MED = SP["median_slot_in_scope"]
V1 = SP["v1_blind_from"]["slot"]
FIRST_FILE = 31                      # files 0-30 lie before the window (00_data_layer/RESULT.md)
KINS = (0, 1, 2); HS = (1, 5, 10)
ARMS = [(k, h) for k in KINS for h in HS]; PRIMARY = ARMS.index((1, 5))
U_EDGES = [(0, 0, "0"), (1, 2, "1-2"), (3, 5, "3-5"), (6, 10, "6-10"), (11, 20, "11-20"), (21, 10 ** 9, "21+")]
V_LABELS = ["<0", "0-1", "1-3", "3-10", "10+"]
NAN = float("nan")


def u_band(u):
    for i, (a, b, _) in enumerate(U_EDGES):
        if a <= u <= b: return i
    return 0


def v_band(v):
    if v < 0: return 0
    if v < 1: return 1
    if v < 3: return 2
    if v < 10: return 3
    return 4


def log(msg):
    print(time.strftime("%H:%M:%S"), msg, flush=True)


def mem_mb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"): return int(line.split()[1]) // 1024
    return 0


# per-unit storage
U_s = array("q"); U_coin = array("l"); U_cell = array("b"); U_age = array("l"); U_u5 = array("l"); U_v5 = array("d")
U_pnl = [array("d") for _ in ARMS]
coin_id = {}
cnt = collections.Counter()


def flush(rec):
    m, s, u5, v5, age, vs, vt = rec
    if not vs or not vt or len(vs) < 13 or len(vt) < 13:
        cnt["short_vectors"] += 1; return
    outs = []
    for (k, h) in ARMS:
        fvs, fvt = vs[k], vt[k]
        if not fvs or not fvt or fvs <= 0 or fvt <= 0 or not vs[k + h] or not vt[k + h]:
            outs.append(NAN); cnt["no_price_arm"] += 1; continue
        P = L.Position(fvs, fvt, 1.0, vs, vt)
        if not P.ok:
            outs.append(NAN); cnt["no_fill_arm"] += 1; continue
        P.sell(P.t_us, k + h)
        outs.append(P.pnl_per_sol())
    cid = coin_id.setdefault(m, len(coin_id))
    U_s.append(s); U_coin.append(cid); U_cell.append(u_band(u5) * 5 + v_band(v5)); U_age.append(-1 if age is None else int(age))
    U_u5.append(u5); U_v5.append(v5)
    for a, x in zip(U_pnl, outs): a.append(x)
    cnt["units"] += 1


def stat(idx, arm):
    """mean, coin-clustered CR1 SE, n, coins, win share over unit indexes idx for arm."""
    xs = []; gs = []
    A = U_pnl[arm]
    for i in idx:
        x = A[i]
        if x == x: xs.append(x); gs.append(U_coin[i])
    m, se, n, G = L.cr1_mean(xs, gs)
    win = (sum(1 for x in xs if x > 0) / n) if n else None
    return {"mean": m, "se": se, "n": n, "coins": G, "win": win}


def main():
    t0 = time.time()
    files = sorted(glob.glob(ROWS + "/triggers_*.jsonl.gz"))
    slim = gzip.open(os.path.join(R, "00_data_layer", "rows_slim.tsv.gz"), "rt")
    cols = slim.readline().rstrip("\n").split("\t"); ci = {c: i for i, c in enumerate(cols)}
    iL, iS, iM, iF, iSc, iC20 = ci["lane"], ci["s"], ci["m"], ci["file"], ci["in_scope"], ci["complete_20"]
    cur_fi = -1; fh = None
    pend = {}; flushed = set(); smax = 0; nline = 0
    for line in slim:
        p = line.rstrip("\n").split("\t")
        fi = int(p[iF])
        if fi < FIRST_FILE: continue
        if fi != cur_fi:
            if fh:
                if fh.readline(): raise SystemExit(f"lockstep broken: file {cur_fi} has more lines than the slim")
                fh.close()
            cur_fi = fi; fh = gzip.open(files[fi], "rt")
            log(f"file {fi}/{len(files)} units {cnt['units']:,} pending {len(pend):,} mem {mem_mb()} MB")
            if mem_mb() < 200: raise SystemExit("memory low, stopping")
        raw = fh.readline()
        if not raw: raise SystemExit(f"lockstep broken: file {fi} ended early")
        nline += 1
        if p[iL] != "W" or p[iSc] != "1": continue
        s = int(p[iS])
        if s < WFROM or s > STOP: continue
        if p[iC20] == "1": cnt["graduated_within_20"] += 1   # kept: complete_20 = the curve completed inside the window, not a data flag
        r = json.loads(raw)
        if r.get("s") != s or r.get("m") != p[iM]: raise SystemExit(f"lockstep mismatch at file {fi}: {r.get('s')} {r.get('m')} vs {s} {p[iM]}")
        cnt["rows_used"] += 1
        key = (p[iM], s)
        hk = hash(key)
        if hk in flushed: cnt["dup_after_flush"] += 1; continue
        pend[key] = (p[iM], s, int(r.get("pre_uniq_5") or 0), float(r.get("pre_sol_5") or 0.0), r.get("age"), r.get("vs_end_k"), r.get("vt_end_k"))
        if s > smax: smax = s
        if len(pend) > 20000:
            cut = smax - 3000
            for k2 in [k for k in pend if k[1] < cut]:
                flush(pend.pop(k2)); flushed.add(hash(k2))
    for k2 in list(pend): flush(pend.pop(k2))
    log(f"pass done: {nline:,} lines, {cnt['units']:,} units, {len(coin_id):,} coins, {time.time() - t0:.0f}s")

    N = len(U_s)
    first = [i for i in range(N) if U_s[i] < MED]; second = [i for i in range(N) if U_s[i] > MED]
    out = {"plan": "14_congestion_entry/PLAN.md", "counts": dict(cnt), "coins": len(coin_id), "arms": [f"in{k}_hold{h}" for k, h in ARMS],
           "primary": "in1_hold5", "n_first": len(first), "n_second": len(second)}

    def cell_table(idx, arm):
        by = collections.defaultdict(list)
        for i in idx: by[U_cell[i]].append(i)
        t = {}
        for c in range(30):
            st = stat(by.get(c, []), arm)
            t[f"U{U_EDGES[c // 5][2]}|V{V_LABELS[c % 5]}"] = st
        return t

    # everything, per arm, per half (descriptive)
    out["all_units"] = {h: {f"in{k}_hold{hh}": stat(idx, a) for a, (k, hh) in enumerate(ARMS)} for h, idx in (("first", first), ("second", second))}
    # by U band and by V band at the primary arm and the zero-latency arm
    for nm, arm in (("primary_in1_hold5", PRIMARY), ("in0_hold5", ARMS.index((0, 5))), ("in0_hold1", ARMS.index((0, 1))), ("in1_hold1", ARMS.index((1, 1))), ("in1_hold10", ARMS.index((1, 10))), ("in2_hold5", ARMS.index((2, 5)))):
        out[f"cells_first__{nm}"] = cell_table(first, arm)
        out[f"cells_second__{nm}"] = cell_table(second, arm)
        for half, idx in (("first", first), ("second", second)):
            byu = collections.defaultdict(list); byv = collections.defaultdict(list)
            for i in idx: byu[U_cell[i] // 5].append(i); byv[U_cell[i] % 5].append(i)
            out[f"byU_{half}__{nm}"] = {U_EDGES[u][2]: stat(byu.get(u, []), arm) for u in range(6)}
            out[f"byV_{half}__{nm}"] = {V_LABELS[v]: stat(byv.get(v, []), arm) for v in range(5)}

    # the declared decision rule
    tf = out["cells_first__primary_in1_hold5"]
    rule = [c for c, st in tf.items() if st["n"] >= 300 and st["se"] is not None and st["mean"] - 2 * st["se"] > 0]
    out["derived_rule_cells"] = rule
    names = list(tf.keys()); rule_idx = {names.index(c) for c in rule}
    if rule:
        sel2 = [i for i in second if U_cell[i] in rule_idx]; sel1 = [i for i in first if U_cell[i] in rule_idx]
        out["rule_first_half"] = {f"in{k}_hold{h}": stat(sel1, a) for a, (k, h) in enumerate(ARMS)}
        out["rule_confirm_second_half"] = {f"in{k}_hold{h}": stat(sel2, a) for a, (k, h) in enumerate(ARMS)}
        out["rule_confirm_young_lt30"] = stat([i for i in sel2 if 0 <= U_age[i] < 30], PRIMARY)
        out["rule_confirm_older_ge30"] = stat([i for i in sel2 if U_age[i] >= 30], PRIMARY)
        out["rule_first_pre_v1_and_second_pre_v1"] = stat([i for i in sel2 if U_s[i] < V1], PRIMARY)
    else:
        out["rule_confirm_second_half"] = None
    # information only: the best first-half cell at the zero-latency arm, and its second half
    a0 = ARMS.index((0, 5)); t0f = out["cells_first__in0_hold5"]
    big = [(st["mean"], c) for c, st in t0f.items() if st["n"] >= 300]
    if big:
        best = max(big)[1]; bi = names.index(best)
        out["info_best_first_half_cell_zero_latency"] = {"cell": best, "first": t0f[best], "second": stat([i for i in second if U_cell[i] == bi], a0)}
    json.dump(out, open(os.path.join(D, "congestion_result.json"), "w"), indent=1)

    # RESULT.md
    def pm(st):
        if not st or st["mean"] is None: return "—"
        return f"{st['mean']:+.4f} ± {st['se']:.4f} (n {st['n']:,}, coins {st['coins']:,}, win {st['win']:.2f})" if st["se"] is not None else f"{st['mean']:+.4f} (n {st['n']})"
    W = []
    W.append("# 14 — congestion entry from a post-execution stream: result\n")
    W.append("Plan: `PLAN.md` (written before this ran). Exploratory. Unit = one (coin, slot) with a crowd buy; fill = END of slot s+k_in; exit = END of slot s+k_in+h; 1 SOL; P&L per SOL net of 1.25% fees each side and the study's tips; SE clustered by coin.\n")
    W.append(f"Units {N:,} on {len(coin_id):,} coins (first half {len(first):,}, second {len(second):,}); counts {dict(cnt)}\n")
    W.append("## Every unit, no signal (what buying any traded coin late earns)\n\n| arm | first half | second half |\n|---|---|---|")
    for a in out["arms"]: W.append(f"| {a} | {pm(out['all_units']['first'][a])} | {pm(out['all_units']['second'][a])} |")
    for nm, title in (("primary_in1_hold5", "PRIMARY: land one slot after the signal, hold 5"), ("in0_hold5", "zero latency (end of the signal slot), hold 5"), ("in0_hold1", "zero latency, hold 1"), ("in1_hold10", "one slot after, hold 10")):
        W.append(f"\n## By unique wallets in the last 5 slots — {title}\n\n| unique wallets | first half | second half |\n|---|---|---|")
        for u in [e[2] for e in U_EDGES]: W.append(f"| {u} | {pm(out[f'byU_first__{nm}'][u])} | {pm(out[f'byU_second__{nm}'][u])} |")
        W.append(f"\n## By net SOL of those wallets — {title}\n\n| net SOL | first half | second half |\n|---|---|---|")
        for v in V_LABELS: W.append(f"| {v} | {pm(out[f'byV_first__{nm}'][v])} | {pm(out[f'byV_second__{nm}'][v])} |")
    W.append("\n## The 30 cells at the primary metric (first half | second half)\n\n| cell | first half | second half |\n|---|---|---|")
    for c in names: W.append(f"| {c} | {pm(out['cells_first__primary_in1_hold5'][c])} | {pm(out['cells_second__primary_in1_hold5'][c])} |")
    W.append(f"\n## Decision rule\n\nDerived rule (first-half cells with n ≥ 300 and mean − 2·SE > 0): **{rule if rule else 'none — rejected on the derive half'}**\n")
    if rule:
        W.append("| arm | first half | confirm (second half) |\n|---|---|---|")
        for a in out["arms"]: W.append(f"| {a} | {pm(out['rule_first_half'][a])} | {pm(out['rule_confirm_second_half'][a])} |")
        W.append(f"\nConfirm half, young coins (< 30 slots): {pm(out['rule_confirm_young_lt30'])}; older: {pm(out['rule_confirm_older_ge30'])}; before the v1 blind window: {pm(out['rule_first_pre_v1_and_second_pre_v1'])}\n")
    if "info_best_first_half_cell_zero_latency" in out:
        b = out["info_best_first_half_cell_zero_latency"]
        W.append(f"\nInformation only — best first-half cell at zero latency, hold 5: {b['cell']}: first {pm(b['first'])}, second {pm(b['second'])}\n")
    open(os.path.join(D, "RESULT.md"), "w").write("\n".join(W) + "\n")
    log("DONE")


if __name__ == "__main__":
    main()
