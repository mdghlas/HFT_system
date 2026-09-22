#!/usr/bin/env python3
"""H2 (secondary): the one-slot hold extension. PRE_REGISTRATION.md sections 2.1-2.2.

Base policies, pure (no fill rule, no protect): lane C good -> hold_6; lane C unknown -> hold_6;
lane W hot x active x >= 2 SOL -> hold_7. Size 1 SOL, fill position 1 (positions["1"] reserves), our own
fill priced on the constant product (study_v3.py simulate). At the base exit slot k: defer by one slot when
price_end_k >= 1.10 x price_end_{k-1} (integer form) OR the slot's net flow > 0; primary arm reads all-wallet
flow (buys_all - sells_all > 0, micro-SOL integers), secondary arm net_lam_k > 0. One deferral at most;
fire slot min(k+1, 20). Effect = pnl(defer) - pnl(base) per SOL, paired, CR1 clustered on creator / mint.
Discordant = rows on which the condition fired. Split at the in-scope median; the adoption bar of section 6
applies to the primary cell and the primary arm; the family-wise permutation runs over the two arms."""
import gzip, json, os, sys, math, collections
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import studylib as L
D = os.path.dirname(os.path.abspath(__file__)); DL = os.path.join(os.path.dirname(D), "00_data_layer")
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
MED = SP["median_slot_in_scope"]; WFROM = SP["window"]["from_slot"]; CLEAN = SP["clean_until"]["slot"]; V1 = SP["v1_blind_from"]["slot"]
H = 20
CELLS = {
    "primary: lane C x class good (hold_6)": (lambda r: r["lane"] == "C" and r.get("creator_class") == "good", 6),
    "secondary: lane C x class unknown (hold_6)": (lambda r: r["lane"] == "C" and r.get("creator_class") == "unknown", 6),
    "secondary: lane W x hot x active x >= 2 SOL (hold_7)": (lambda r: r["lane"] == "W" and r.get("hot") is True and r.get("quiet") is False and (r.get("q") or 0) >= 2.0 and (r.get("age") or 0) >= 1, 7),
}

def sims(r, k):
    """Returns (base, defer_all, defer_net, fired_all, fired_net) per SOL, or None."""
    p1 = (r.get("positions") or {}).get("1") or {}
    fvs, fvt = p1.get("vs"), p1.get("vt")
    vs = r["vs_end_k"]; vt = r["vt_end_k"]; pe = r["price_end_k"]
    if not fvs or not fvt or len(vs) < H + 1: return None
    base = L.replay_hold(fvs, fvt, 1.0, vs, vt, k)
    if base is None: return None
    price_cond = (10 * vs[k] * vt[k - 1] >= 11 * vs[k - 1] * vt[k]) if (vs[k - 1] and vt[k] and vt[k - 1]) else False
    fa = price_cond or (r["buys_all_u"][k] - r["sells_all_u"][k] > 0)
    fn = price_cond or (r["net_lam_k"][k] > 0)
    kk = min(k + 1, H)
    da = L.replay_hold(fvs, fvt, 1.0, vs, vt, kk) if fa else base
    dn = L.replay_hold(fvs, fvt, 1.0, vs, vt, kk) if fn else base
    return base, da, dn, fa, fn, price_cond

def analyse(rows, k):
    base = []; da = []; dn = []; g = []; fa = 0; fn = 0; pc = 0
    for r in rows:
        s = sims(r, k)
        if s is None: continue
        base.append(s[0]); da.append(s[1]); dn.append(s[2]); g.append(r["cl"]); fa += s[3]; fn += s[4]; pc += s[5]
    if len(base) < 2: return {"n": len(base)}
    pa = L.paired(da, base, g); pn = L.paired(dn, base, g)
    out = {"n": len(base), "clusters": pa["clusters"], "base_mean": L.mean(base), "fired_all": fa, "fired_net": fn, "fired_price_only": pc,
           "arm_all_wallet": pa, "arm_net_lam": pn}
    if pa["discordant"] >= 2 and pn["discordant"] >= 2:
        out["signflip"] = L.signflip_maxt({"all_wallet": [a - b for a, b in zip(da, base)], "net_lam": [a - b for a, b in zip(dn, base)]}, g)
    return out

def main():
    rows_by_cell = {c: [] for c in CELLS}
    with gzip.open(os.path.join(DL, "rows_vec.jsonl.gz"), "rt") as fh:
        for line in fh:
            r = json.loads(line)
            if not r["in_scope"] or r["s"] < WFROM: continue
            for c, (f, k) in CELLS.items():
                if f(r):
                    r["cl"] = r["creator"] if r["lane"] == "C" else r["m"]; rows_by_cell[c].append(r)
    result = {"definition": __doc__, "median_slot": MED, "cells": {}}
    for c, rows in rows_by_cell.items():
        k = CELLS[c][1]
        sub = {"derive (s < median)": analyse([r for r in rows if r["s"] < MED], k),
               "confirm (s > median)": analyse([r for r in rows if r["s"] > MED], k),
               "whole window": analyse(rows, k),
               "clean period": analyse([r for r in rows if r["s"] < CLEAN], k),
               "pre-v1": analyse([r for r in rows if r["s"] < V1], k)}
        d = sub["derive (s < median)"]; cf = sub["confirm (s > median)"]
        verdict = {}
        for arm in ("arm_all_wallet", "arm_net_lam"):
            key = "all_wallet" if arm == "arm_all_wallet" else "net_lam"
            dd = d.get(arm, {}).get("mean"); cd = cf.get(arm, {}); p = cf.get("signflip", {}).get("p_familywise", {}).get(key)
            disc = cd.get("discordant", 0)
            verdict[arm] = {"derive_diff": dd, "confirm_diff": cd.get("mean"), "confirm_se": cd.get("se"), "p_familywise": p,
                            "discordant": disc, "provisional": disc < 30,
                            "adopt": bool(dd is not None and dd > 0 and p is not None and p <= 0.05 and disc >= 30 and (cd.get("mean") or 0) > 0)}
        sub["verdict"] = verdict; result["cells"][c] = sub
    json.dump(result, open(os.path.join(D, "h2_result.json"), "w"), indent=1)
    with open(os.path.join(D, "RESULT.md"), "w") as fh:
        fh.write("# H2 — does holding one more slot on the skip signal beat the fixed hold?\n\n")
        fh.write(f"Confirmatory, as pre-registered (sections 2.1–2.2). 1 SOL at fill position 1, our own fill priced on the curve, 1.25% fee each side, study tips. Effect = P&L per SOL of the deferred exit minus the fixed hold, on the same rows. Split at slot {MED}.\n\n")
        for c, sub in result["cells"].items():
            fh.write(f"## {c}\n\n| slice | rows | clusters | base mean/SOL | fired (all-wallet / net_lam / price alone) | all-wallet arm: diff ± SE (discordant) | net_lam arm: diff ± SE (discordant) | family-wise p (all / net) |\n|---|---|---|---|---|---|---|---|\n")
            for sl, a in sub.items():
                if sl == "verdict" or "arm_all_wallet" not in a: continue
                pa = a["arm_all_wallet"]; pn = a["arm_net_lam"]; sf = a.get("signflip", {}).get("p_familywise", {})
                fh.write(f"| {sl} | {a['n']} | {a['clusters']} | {a['base_mean']:+.4f} | {a['fired_all']} / {a['fired_net']} / {a['fired_price_only']} | {L.fmt_pm(pa['mean'], pa['se'])} ({pa['discordant']}) | {L.fmt_pm(pn['mean'], pn['se'])} ({pn['discordant']}) | {sf.get('all_wallet', '—')} / {sf.get('net_lam', '—')} |\n")
            fh.write("\n**Verdict (confirm half):**\n\n")
            for arm, x in sub["verdict"].items():
                fh.write(f"- {arm}: derive {L.fmt_pm(x['derive_diff'], None) if x['derive_diff'] is None else f'{x['derive_diff']:+.4f}'}; confirm {L.fmt_pm(x['confirm_diff'], x['confirm_se'])}; p = {x['p_familywise']}; discordant {x['discordant']}{' (PROVISIONAL)' if x['provisional'] else ''}; **adopt = {x['adopt']}**\n")
            fh.write("\n")
    print(json.dumps({c: sub["verdict"] for c, sub in result["cells"].items()}, indent=1))

if __name__ == "__main__":
    main()
