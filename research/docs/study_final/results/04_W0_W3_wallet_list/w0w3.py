#!/usr/bin/env python3
"""W0-W3, the wallet-list confirmations (PRE_REGISTRATION.md section 3.1; DAY5_EXECUTION_PLAN.md section C).

Rows: lane W, pump_curve SOL, holder-reward out, five-day window, age >= 1 (age-0 rows out of every excess,
counted for W3), q >= 0.5 SOL. Edge = the 1 SOL flip at fill position 1 (sim["1"]["1"].flip).
Excess = the trigger's flip minus the mean flip of every OTHER wallet's trigger in the same cell
(activity pre_uniq_5 0 / 1-2 / 3-5 / 6+ x size 0.5-1 / 1-2 / 2-3 / 3-5 / 5+ SOL x age 1 / 2 / 3-5 / 6-20 /
21-300 / >300 / unknown); the baseline is built from the second-half rows themselves (DECISIONS 22), the
all-window baseline is the sensitivity. A wallet's figure = the mean of its per-mint means.
Universe = every wallet with first_registered_slot < the in-scope median (registry and archive, dropped and
demoted included), judged on its triggers after the median only, >= 5 second-half mints (trap 1 is lane C's;
here mints are distinct coins by construction). SE: mint-cluster bootstrap (400 draws) on the wallet-level
means; two-way CR1 on the trigger-level excess as a check.
  W0 universe mean second-half excess > 0            (look: +0.065 +/- 0.002, n 1,744)
  W1 busy share >= 0.75 minus < 0.25 ~ 0             (look: +0.060 vs +0.063); passes if 2 SE contain 0
  W2 first-half own entry <= 0 vs > 0 (>= 3 mints)   (look: +0.019 vs +0.038); predicted negative
  W3 any age-0 trigger in the first half vs none     (look: +0.036 vs +0.069); predicted negative
A W2/W3 confirmation passes when the sign is negative and the look's difference lies inside 2 SE."""
import gzip, csv, json, os, sys, math, collections, random
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); DL = os.path.join(os.path.dirname(D), "00_data_layer")
csv.field_size_limit(1 << 26)
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
MED = SP["median_slot_in_scope"]; WFROM = SP["window"]["from_slot"]; CLEAN = SP["clean_until"]["slot"]; V1 = SP["v1_blind_from"]["slot"]
UNI = json.load(open(os.path.join(DL, "universe.json")))
FIRST_REG = {k.split(":", 1)[1]: v for k, v in UNI["first_registered_slot"].items() if k.startswith("wallet:")}
LIST_W = set(UNI["follow_list"]["wallets"])
FEE = 0.0125; LAM = 1e9; OWN_K = 20
def act_bucket(u5): return 0 if u5 <= 0 else 1 if u5 <= 2 else 2 if u5 <= 5 else 3
def size_bucket(q): return 0 if q < 1 else 1 if q < 2 else 2 if q < 3 else 3 if q < 5 else 4
def age_bucket(a):
    if a is None: return 6
    return 0 if a == 1 else 1 if a == 2 else 2 if a <= 5 else 3 if a <= 20 else 4 if a <= 300 else 5
def f(x): return float(x) if x not in ("", None) else None
def own_mark(vs, vt, q, ve, te):
    if not (vs and vt and ve and te): return None
    sol = q * LAM
    if not (sol > 0 and vs > sol): return None
    tokens = vs * vt / (vs - sol) - vt
    if tokens <= 0: return None
    paid = sol * (1 + FEE)
    return (ve * tokens / (te + tokens) * (1 - FEE) - paid) / paid

def main():
    R = []  # (s, m, u, cell, flip, own, act_busy, age0)
    with gzip.open(os.path.join(DL, "rows_slim.tsv.gz"), "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            if r["lane"] != "W" or r["in_scope"] != "1": continue
            s = int(r["s"])
            if s < WFROM: continue
            u = r["lead_u"]; age = int(r["age"]) if r["age"] else None; q = f(r["q"])
            if age == 0:
                R.append((s, r["m"], u, None, None, None, None, True)); continue
            if q is None or q < 0.5: continue
            flip = f(r["s1p1_flip"])
            if flip is None: continue
            u5 = int(r["pre_uniq_5"]) if r["pre_uniq_5"] else 0
            cell = (act_bucket(u5), size_bucket(q), age_bucket(age))
            own = own_mark(f(r["vs0"]), f(r["vt0"]), q, f(r["vs_end_20"]), f(r["vt_end_20"]))
            R.append((s, r["m"], u, cell, flip, own, u5 >= 3, False))
    print("rows", len(R), "age0", sum(1 for x in R if x[7]))
    def compute(rows, baseline_rows, label, lo, hi):
        """rows judged: s in (lo, hi); baseline from baseline_rows (leave-own-wallet-out)."""
        cs = collections.defaultdict(float); cn = collections.Counter()
        for (s, m, u, cell, flip, own, busy, a0) in baseline_rows:
            if a0: continue
            cs[cell] += flip; cn[cell] += 1
        per_w = collections.defaultdict(list)   # wallet -> [(m, excess)]
        wc_s = collections.defaultdict(float); wc_n = collections.Counter()
        for (s, m, u, cell, flip, own, busy, a0) in rows:
            if a0: continue
            wc_s[(u, cell)] += flip; wc_n[(u, cell)] += 1
        trig = []  # trigger-level (excess, u, m)
        for (s, m, u, cell, flip, own, busy, a0) in rows:
            if a0 or not (lo < s < hi): continue
            n_other = cn[cell] - wc_n[(u, cell)]
            if n_other <= 0: continue
            base = (cs[cell] - wc_s[(u, cell)]) / n_other
            per_w[u].append((m, flip - base)); trig.append((flip - base, u, m))
        # wallet features from the whole window: busy share, first-half own entry, first-half age0
        busy_n = collections.Counter(); busy_d = collections.Counter(); own_fh = collections.defaultdict(lambda: collections.defaultdict(list)); age0_fh = set()
        for (s, m, u, cell, flip, own, busy, a0) in R:
            if a0:
                if s < MED: age0_fh.add(u)
                continue
            busy_d[u] += 1; busy_n[u] += busy
            if s < MED and own is not None: own_fh[u][m].append(own)
        W = {}
        for u, lst in per_w.items():
            if u not in FIRST_REG or FIRST_REG[u] >= MED: continue
            mints = collections.defaultdict(list)
            for m, e in lst: mints[m].append(e)
            if len(mints) < 5: continue
            mu = L.mean([L.mean(v) for v in mints.values()])
            ofh = own_fh.get(u, {})
            po = L.mean([L.mean(v) for v in ofh.values()]) if len(ofh) >= 3 else None
            W[u] = {"mu": mu, "k": len(mints), "busy": busy_n[u] / busy_d[u] if busy_d[u] else None, "pre_own": po, "age0": u in age0_fh, "listed": u in LIST_W,
                    "rows": [(m, e) for m, e in lst]}
        def stat_group(sel):
            def fn(wallets_rows):
                # wallets_rows: list of (u, m, e) resampled by mint
                acc = collections.defaultdict(lambda: collections.defaultdict(list))
                for u, m, e in wallets_rows: acc[u][m].append(e)
                vals = [L.mean([L.mean(v) for v in d.values()]) for u, d in acc.items() if sel(W[u])]
                return L.mean(vals) if vals else None
            return fn
        flat = [{"u": u, "m": m, "e": e} for u, w in W.items() for m, e in w["rows"]]
        def boot(fn, draws=400):
            by = collections.defaultdict(list)
            for x in flat: by[x["m"]].append((x["u"], x["m"], x["e"]))
            keys = list(by); rng = random.Random(11); vals = []
            point = fn([(x["u"], x["m"], x["e"]) for x in flat])
            for _ in range(draws):
                smp = []
                for _ in range(len(keys)): smp.extend(by[keys[rng.randrange(len(keys))]])
                v = fn(smp)
                if v is not None: vals.append(v)
            if len(vals) < 3: return point, None
            mv = sum(vals) / len(vals)
            return point, math.sqrt(sum((v - mv) ** 2 for v in vals) / (len(vals) - 1))
        groups = {
            "W0 all registered before the median": lambda w: True,
            "W0 still on the stop's follow list": lambda w: w["listed"],
            "W0 not on the list": lambda w: not w["listed"],
            "W1 busy share < 0.25": lambda w: w["busy"] is not None and w["busy"] < 0.25,
            "W1 busy share 0.25-0.5": lambda w: w["busy"] is not None and 0.25 <= w["busy"] < 0.5,
            "W1 busy share 0.5-0.75": lambda w: w["busy"] is not None and 0.5 <= w["busy"] < 0.75,
            "W1 busy share >= 0.75": lambda w: w["busy"] is not None and w["busy"] >= 0.75,
            "W2 own entries in profit before the median": lambda w: w["pre_own"] is not None and w["pre_own"] > 0,
            "W2 own entries under water before the median": lambda w: w["pre_own"] is not None and w["pre_own"] <= 0,
            "W2 no first-half own rows": lambda w: w["pre_own"] is None,
            "W3 had age-0 triggers in the first half": lambda w: w["age0"],
            "W3 never age-0 in the first half": lambda w: not w["age0"],
        }
        out = {"label": label, "n_wallets": len(W), "n_triggers": len(trig), "n_mints": len({m for _, _, m in trig}), "groups": {}}
        for name, sel in groups.items():
            n = sum(1 for w in W.values() if sel(w))
            if n < 2: out["groups"][name] = {"n": n}; continue
            pt, se = boot(stat_group(sel))
            ms = sorted(W[u]["mu"] for u in W if sel(W[u]))
            out["groups"][name] = {"n": n, "mean": pt, "se_mint_bootstrap": se, "median": ms[len(ms) // 2], "share_positive": sum(1 for x in ms if x > 0) / n}
        def diff(a, b):
            fa = groups[a]; fb = groups[b]
            fn = lambda rows: (lambda x, y: (x - y) if (x is not None and y is not None) else None)(stat_group(fa)(rows), stat_group(fb)(rows))
            pt, se = boot(fn)
            return {"diff": pt, "se": se, "n_a": out["groups"][a]["n"], "n_b": out["groups"][b]["n"]}
        out["W1_diff_busy_ge075_minus_lt025"] = diff("W1 busy share >= 0.75", "W1 busy share < 0.25")
        out["W2_diff_underwater_minus_profit"] = diff("W2 own entries under water before the median", "W2 own entries in profit before the median")
        out["W3_diff_age0_minus_never"] = diff("W3 had age-0 triggers in the first half", "W3 never age-0 in the first half")
        # trigger-level check, two-way CR1 (wallet x mint)
        if len(trig) > 2:
            m, se, n, G = L.cr1_mean_2way([e for e, u, mm in trig], [u for e, u, mm in trig], [mm for e, u, mm in trig])
            out["trigger_level_excess_2way"] = {"mean": m, "se": se, "n": n, "clusters": G}
        g0 = out["groups"]["W0 all registered before the median"]
        out["verdict"] = {
            "W0": {"mean": g0.get("mean"), "se": g0.get("se_mint_bootstrap"), "passes": bool(g0.get("mean") is not None and g0.get("se_mint_bootstrap") and g0["mean"] - 2 * g0["se_mint_bootstrap"] > 0), "look": "+0.065 ± 0.002"},
            "W1": {"diff": out["W1_diff_busy_ge075_minus_lt025"]["diff"], "se": out["W1_diff_busy_ge075_minus_lt025"]["se"],
                   "passes": bool(out["W1_diff_busy_ge075_minus_lt025"]["se"] and abs(out["W1_diff_busy_ge075_minus_lt025"]["diff"]) <= 2 * out["W1_diff_busy_ge075_minus_lt025"]["se"]), "look": "+0.060 vs +0.063 (≈0)"},
            "W2": {"diff": out["W2_diff_underwater_minus_profit"]["diff"], "se": out["W2_diff_underwater_minus_profit"]["se"],
                   "passes": bool(out["W2_diff_underwater_minus_profit"]["se"] and out["W2_diff_underwater_minus_profit"]["diff"] < 0 and abs(out["W2_diff_underwater_minus_profit"]["diff"] - (-0.019)) <= 2 * out["W2_diff_underwater_minus_profit"]["se"]), "look": "+0.019 vs +0.038 (−0.019)"},
            "W3": {"diff": out["W3_diff_age0_minus_never"]["diff"], "se": out["W3_diff_age0_minus_never"]["se"],
                   "passes": bool(out["W3_diff_age0_minus_never"]["se"] and out["W3_diff_age0_minus_never"]["diff"] < 0 and abs(out["W3_diff_age0_minus_never"]["diff"] - (-0.033)) <= 2 * out["W3_diff_age0_minus_never"]["se"]), "look": "+0.036 vs +0.069 (−0.033)"},
        }
        return out
    second = [x for x in R if x[0] > MED]
    res = {"definition": __doc__, "median_slot": MED, "follow_list_snapshot": {"generated_at": UNI["follow_list"]["generated_at"], "slot": UNI["follow_list"]["slot"], "wallets": len(LIST_W)},
           "universe": {"wallets_with_first_registered_slot": len(FIRST_REG), "registered_before_median": sum(1 for v in FIRST_REG.values() if v < MED)}, "slices": {}}
    res["slices"]["primary: second half, second-half baseline"] = compute(R, second, "primary", MED, 1 << 62)
    res["slices"]["sensitivity: second half, all-window baseline"] = compute(R, R, "allbase", MED, 1 << 62)
    res["slices"]["sensitivity: second half before the v1 blind window (baseline second half)"] = compute(R, second, "pre_v1", MED, V1)
    json.dump(res, open(os.path.join(D, "w0w3_result.json"), "w"), indent=1, default=str)
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write("# W0–W3 — does the scorer's registration carry forward, and do its gates separate?\n\n")
        fh.write(f"Confirmatory (section 3.1). Universe: {res['universe']['registered_before_median']} wallets registered before the in-scope median slot {MED} (of {res['universe']['wallets_with_first_registered_slot']} ever registered, dropped and demoted included), each judged only on its triggers after the median, ≥5 second-half coins. Follow-list snapshot: {UNI['follow_list']['generated_at']} (slot {UNI['follow_list']['slot']}, {len(LIST_W)} wallets). Excess = the wallet's 1 SOL flip at position 1 minus the same-cell crowd, leave-own-wallet-out, per-coin means first. SE = mint-cluster bootstrap, 400 draws.\n\n")
        for name, o in res["slices"].items():
            fh.write(f"## {name}\n\nwallets {o['n_wallets']}, triggers {o['n_triggers']:,}, coins {o['n_mints']:,}\n\n| group | wallets | mean excess/SOL | ± SE | median | share > 0 |\n|---|---|---|---|---|---|\n")
            for g, d in o["groups"].items():
                if "mean" in d: fh.write(f"| {g} | {d['n']} | {d['mean']:+.4f} | {d['se_mint_bootstrap'] if d['se_mint_bootstrap'] is None else round(d['se_mint_bootstrap'], 4)} | {d['median']:+.4f} | {d['share_positive']:.2f} |\n")
                else: fh.write(f"| {g} | {d['n']} | — | | | |\n")
            t = o.get("trigger_level_excess_2way")
            if t: fh.write(f"\nTrigger-level mean excess (check, two-way clustered wallet × coin): {L.fmt_pm(t['mean'], t['se'])}, n {t['n']:,}, clusters {t['clusters']}\n")
            fh.write("\n**Verdicts:**\n\n")
            for k, v in o["verdict"].items():
                val = v.get("mean", v.get("diff"))
                fh.write(f"- **{k}**: {L.fmt_pm(val, v['se'])} (look: {v['look']}) → passes = {v['passes']}\n")
            fh.write("\n")
    print(json.dumps({k: v["verdict"] for k, v in res["slices"].items()}, indent=1, default=str))

if __name__ == "__main__":
    main()
