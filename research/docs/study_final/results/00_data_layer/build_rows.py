#!/usr/bin/env python3
"""One streaming pass over the archived rows.

Writes, under results/00_data_layer/:
  rows_slim.tsv.gz  - one line per row (every row), scalar fields only
  rows_vec.jsonl.gz - the per-slot vectors, positions and sims of the rows any step needs:
                      in-scope lane C; in-scope lane W with q >= 2 SOL and age >= 1 or hot; lane W whose
                      wallet is in registry/archive/follow list; any row on a coin the target traded
  files.json        - per-file line counts, slot and time spans, schema era
Memory: one line at a time; the known-address sets and the target's mints are small.
"""
import gzip, json, os, sys, time, glob, collections
D = os.path.dirname(os.path.abspath(__file__))
ROWS = "/home/mdghlas/HFT_system/study_archive/rows"
ZERO = "11111111111111111111111111111111"
uni = json.load(open(os.path.join(D, "universe.json")))
KNOWN_W = set(uni["wallets"]); KNOWN_C = set(uni["creators"])
TMINTS = set(json.load(open(os.path.join(D, "target_mints.json"))))
MARKS = json.load(open(os.path.join(D, "slot_marks.json")))
HR_START = MARKS["hr_start"]["slot"]; HR_FIX = MARKS["hr_fix"]["slot"]
LABELS = json.load(open(os.path.join(D, "hr_labels.json")))["labels"]

SIM_POLS = ("flip", "flow", "flowx", "hold5", "hold10", "ladder", "trail", "oracle")
COLS = ["lane","s","lead_txi","m","lead_u","creator","venue","sol","hr","era","ts","w","q","age",
        "pre_uniq_5","pre_uniq_20","pre_uniq_same","pre_uniq_prev","hot","quiet","size_bucket","txi_frac","txi_max",
        "n_trades_20","complete_20","curve_sol","curve_quote_total","trigger_route","stack","creator_class",
        "dev_bucket","dev_buy_sol","has_dev_buy","prior_launches","prior_f5_median","prior_rug_rate",
        "prior_triggers","prior_hit","side_n","last_aff","run","n_cands","F5_all","px5_all",
        "G0_lam","F5_0_lam","vs0","vt0","G1_lam","F5_1_lam","vs1","vt1","oa1","vsL","vtL",
        "vs_end_20","vt_end_20","p0","p20","lead_sell_first_k","creator_sell_first_k","rug_slot","creator_sold_5",
        "s1p0_flip"] + [f"s1p1_{p}" for p in SIM_POLS] + ["s1p2_flip","s1p2_hold5","s1pL_flip","s1pL_hold5","s1pL_oracle",
        "s2p1_flip","s2p1_hold5","s3p1_flip","s3p1_hold5","sim_status","file","vec","in_scope","hrsrc","hrwin"]

def memavail_mb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return 0

def fmt(v):
    if v is None: return ""
    if v is True: return "1"
    if v is False: return "0"
    if isinstance(v, float): return repr(v)
    return str(v)

def first_pos(vec):
    if not vec: return ""
    for i, x in enumerate(vec):
        if x and x > 0: return str(i)
    return "-1"

def main():
    files = sorted(glob.glob(ROWS + "/triggers_*.jsonl.gz"))
    out_slim = gzip.open(os.path.join(D, "rows_slim.tsv.gz"), "wt", compresslevel=4)
    out_vec = gzip.open(os.path.join(D, "rows_vec.jsonl.gz"), "wt", compresslevel=4)
    out_slim.write("\t".join(COLS) + "\n")
    finfo = []; t0 = time.time(); ntot = 0; nvec = 0; cnt = collections.Counter()
    for fi, path in enumerate(files):
        name = os.path.basename(path); n = 0; smin = None; smax = None; tmin = None; tmax = None; eras = collections.Counter()
        with gzip.open(path, "rt") as fh:
            for line in fh:
                try:
                    r = json.loads(line)
                except Exception:
                    cnt["malformed"] += 1; continue
                n += 1; ntot += 1
                lane = r.get("lane"); s = r.get("s"); m = r.get("m"); u = r.get("lead_u"); cr = r.get("creator")
                venue = r.get("venue")
                era = "v3" if venue is None else ("v5" if "is_holder_reward" in r else "v4")
                eras[era] += 1
                if venue is None: venue = "pump_curve"
                sol = r.get("quote_is_sol")
                if sol is None: sol = (r.get("quote_mint") is None)
                hr = r.get("is_holder_reward"); hrsrc = "row"
                if era == "v3": hr = False; hrsrc = "date"
                elif hr is None:
                    if era == "v4" and s < HR_START: hr = False; hrsrc = "date"
                    else:
                        lab = LABELS.get(m)
                        if lab is None: hrsrc = "none"
                        else: hr = bool(lab); hrsrc = "chain"
                hrwin = (era == "v4" and HR_START <= s < HR_FIX)
                ts = r.get("ts")
                if smin is None or s < smin: smin = s
                if smax is None or s > smax: smax = s
                if ts:
                    if tmin is None or ts < tmin: tmin = ts
                    if tmax is None or ts > tmax: tmax = ts
                in_scope = (venue == "pump_curve" and sol is True and hr is False and cr != ZERO)
                if venue == "pump_curve" and sol is True and hr is None and cr != ZERO: cnt["unlabelled_hr"] += 1
                q = r.get("q"); age = r.get("age"); hot = r.get("hot")
                P = r.get("positions") or {}; p0 = P.get("0") or {}; p1 = P.get("1") or {}; pL = P.get("late") or {}
                S = r.get("sim") or {}; s1 = S.get("1") or {}; s2 = S.get("2") or {}; s3 = S.get("3") or {}
                s1p0 = s1.get("0") or {}; s1p1 = s1.get("1") or {}; s1p2 = s1.get("2") or {}; s1pL = s1.get("late") or {}
                s2p1 = s2.get("1") or {}; s3p1 = s3.get("1") or {}
                ve = r.get("vs_end_k") or []; te = r.get("vt_end_k") or []; pe = r.get("price_end_k") or []
                want_vec = False
                if in_scope and lane == "C": want_vec = True
                elif in_scope and lane == "W" and ((q is not None and q >= 2.0 and (age or 0) >= 1) or hot is True): want_vec = True
                elif lane == "W" and u in KNOWN_W and in_scope: want_vec = True
                elif lane == "C" and cr in KNOWN_C: want_vec = True
                if m in TMINTS: want_vec = True
                vals = [lane, s, r.get("lead_txi"), m, u, cr, venue, sol, hr, era, ts, r.get("w"), q, age,
                        r.get("pre_uniq_5"), r.get("pre_uniq_20"), r.get("pre_uniq_same"), r.get("pre_uniq_prev"), hot, r.get("quiet"),
                        r.get("size_bucket"), r.get("txi_frac"), r.get("txi_max"), r.get("n_trades_20"), r.get("complete_20"),
                        r.get("curve_sol"), r.get("curve_quote_total"), r.get("trigger_route"), r.get("trigger_ix_stack_height"),
                        r.get("creator_class"), r.get("dev_bucket"), r.get("dev_buy_sol"), r.get("has_dev_buy"), r.get("prior_launches"),
                        r.get("prior_f5_median"), r.get("prior_rug_rate"), r.get("prior_triggers"), r.get("prior_hit"), r.get("side_n"),
                        r.get("last_aff"), r.get("run"), r.get("n_cands"), r.get("F5_all"), r.get("px5_all"),
                        p0.get("G_lam"), p0.get("F5_lam"), p0.get("vs"), p0.get("vt"), p1.get("G_lam"), p1.get("F5_lam"), p1.get("vs"), p1.get("vt"),
                        p1.get("others_ahead"), pL.get("vs"), pL.get("vt"),
                        ve[20] if len(ve) > 20 else None, te[20] if len(te) > 20 else None, pe[0] if pe else None, pe[20] if len(pe) > 20 else None,
                        first_pos(r.get("lead_sell_lam_k")), first_pos(r.get("creator_sell_lam_k")), r.get("rug_slot"), r.get("creator_sold_5"),
                        s1p0.get("flip")] + [s1p1.get(p) for p in SIM_POLS] + [s1p2.get("flip"), s1p2.get("hold5"), s1pL.get("flip"), s1pL.get("hold5"), s1pL.get("oracle"),
                        s2p1.get("flip"), s2p1.get("hold5"), s3p1.get("flip"), s3p1.get("hold5"), r.get("sim_status"), fi, want_vec, in_scope, hrsrc, hrwin]
                out_slim.write("\t".join(fmt(v) for v in vals) + "\n")
                if want_vec:
                    nvec += 1
                    rec = {"lane": lane, "m": m, "s": s, "lead_u": u, "lead_txi": r.get("lead_txi"), "creator": cr, "in_scope": in_scope,
                           "q": q, "age": age, "hot": hot, "quiet": r.get("quiet"), "creator_class": r.get("creator_class"),
                           "dev_bucket": r.get("dev_bucket"), "size_bucket": r.get("size_bucket"), "pre_uniq_5": r.get("pre_uniq_5"),
                           "venue": venue, "era": era, "ts": ts, "complete_20": r.get("complete_20"), "file": fi, "hrsrc": hrsrc, "hrwin": hrwin, "hr": hr,
                           "price_end_k": pe, "vs_end_k": ve, "vt_end_k": te,
                           "buys_all_u": [int(round(x * 1e6)) for x in (r.get("buys_all_k") or [])],
                           "sells_all_u": [int(round(x * 1e6)) for x in (r.get("sells_all_k") or [])],
                           "buys_lam_k": r.get("buys_lam_k"), "sells_lam_k": r.get("sells_lam_k"), "net_lam_k": r.get("net_lam_k"),
                           "lead_sell_lam_k": r.get("lead_sell_lam_k"), "creator_sell_lam_k": r.get("creator_sell_lam_k"),
                           "positions": {k: {"vs": v.get("vs"), "vt": v.get("vt"), "G_lam": v.get("G_lam"), "F5_lam": v.get("F5_lam"),
                                             "at_end": v.get("at_end"), "others_ahead": v.get("others_ahead")} for k, v in P.items()},
                           "sim": S, "sim_status": r.get("sim_status"), "side_n": r.get("side_n"), "last_aff": r.get("last_aff"),
                           "after_buys0": r.get("after_buys0"), "txi_max": r.get("txi_max"), "txi_frac": r.get("txi_frac"),
                           "n_trades_20": r.get("n_trades_20"), "curve_sol": r.get("curve_sol"), "trigger_route": r.get("trigger_route")}
                    out_vec.write(json.dumps(rec, separators=(",", ":")) + "\n")
                if (ntot & 0xFFFF) == 0:
                    ma = memavail_mb()
                    sys.stderr.write(f"{ntot:,} rows {nvec:,} vec  file {fi+1}/{len(files)} {time.time()-t0:.0f}s mem {ma} MB\n"); sys.stderr.flush()
                    if ma < 350:
                        sys.stderr.write("ABORT: memory\n"); sys.exit(3)
        finfo.append({"i": fi, "file": name, "rows": n, "slot_min": smin, "slot_max": smax, "ts_min": tmin, "ts_max": tmax, "eras": dict(eras)})
    out_slim.close(); out_vec.close()
    json.dump({"files": finfo, "rows_total": ntot, "vec_rows": nvec, "counts": dict(cnt), "seconds": time.time() - t0}, open(os.path.join(D, "files.json"), "w"), indent=1)
    sys.stderr.write(f"DONE rows {ntot:,} vec {nvec:,} in {time.time()-t0:.0f}s; counts {dict(cnt)}\n")

if __name__ == "__main__":
    main()
