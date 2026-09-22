#!/usr/bin/env python3
"""17 - value of the target's own deferrals on his own positions (PLAN.md here)."""
import gzip, json, os, sys, collections, statistics
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); sys.path.insert(0, RES)
import studylib as L
DL = os.path.join(RES, "00_data_layer"); PD = os.path.join(RES, "07_target_positions")
DEG = (447017414, 447045000); SPLIT = 447304067
SPACING = {"L40": 6, "L35": 8, "L30": 8}


def load_market(keys):
    rows = {}; tails = {}
    for name, dst in (("rows_vec.jsonl.gz", rows), ("tails_vec.jsonl.gz", tails)):
        with gzip.open(os.path.join(DL, name), "rt") as fh:
            for line in fh:
                if '"lane": "W"' not in line[:40] and '"lane": "C"' not in line[:40]: pass
                r = json.loads(line); k = (r["lane"], r["m"], r["s"], r["lead_u"], r["lead_txi"])
                if k in keys: dst[k] = {"vs": r["vs_end_k"], "vt": r["vt_end_k"], "price": r["price_end_k"]}
    return rows, tails


def chunk_tokens(c):
    a, b = c.get("tok_pre"), c.get("tok_post")
    if a is None or a <= 0: return None
    if b is None: return a if c.get("keep") == 0 else None
    return a - b


def stat(xs, gs):
    if not xs: return None
    m, se, n, G = L.cr1_mean(xs, gs)
    return {"mean": m, "se": se, "n": n, "coins": G, "median": statistics.median(xs), "share_pos": sum(1 for x in xs if x > 0) / n}


def main():
    P = [json.loads(l) for l in open(os.path.join(PD, "positions.jsonl"))]
    keys = {(p["row"]["lane"], p["mint"], p["row"]["s"], p["row"]["lead_u"], p["row"]["lead_txi"]) for p in P if p["row"]}
    rows, tails = load_market(keys)
    ev = []; cnt = collections.Counter()
    for p in P:
        if p["entry_venue"] != "pump_curve" or p["unclosed"] or p["reentry"] or not p["covered"]: continue
        if p["exit_type"] not in SPACING: continue
        k0 = (p["row"]["lane"], p["mint"], p["row"]["s"], p["row"]["lead_u"], p["row"]["lead_txi"])
        if k0 not in rows or k0 not in tails: continue
        if DEG[0] <= p["entry_slot"] <= DEG[1] or p["quote_mint"] not in ("SOL", None): continue
        vs = list(rows[k0]["vs"]) + list(tails[k0]["vs"]); vt = list(rows[k0]["vt"]) + list(tails[k0]["vt"]); px = list(rows[k0]["price"]) + list(tails[k0]["price"])
        s0 = p["row"]["s"]; mode = SPACING[p["exit_type"]]
        chunks = [c for c in p["chunks"]]; landed = [c["slot"] for c in chunks]
        sells = set(landed) | {f["slot"] for f in p["failed"] if f["kind"] == "sell"}
        half = "derive" if p["entry_slot"] < SPLIT else "confirm"
        for i in range(len(landed) - 1):
            exp = landed[i] + mode; k = exp - s0; kprev = landed[i] - s0
            if k > 90 or k - 1 < 0: cnt["censored"] += 1; continue
            nxt = chunks[i + 1]; T = chunk_tokens(nxt); kn = nxt["slot"] - s0
            if not T or T <= 0: cnt["no_tokens"] += 1; continue
            fired = any(abs(x - exp) <= 2 for x in sells)
            pp = px[kprev] if 0 <= kprev < len(px) else None; pk = px[k] if k < len(px) else None
            P1 = bool(pp and pk and pk >= 1.10 * pp)

            def sol_at(kk, undo_tokens=0):
                """SOL for selling T into the pool at the end of slot kk, with `undo_tokens` of his already-sold tokens put back."""
                if kk < 0 or kk >= len(vs) or not vs[kk] or not vt[kk]: return None
                a, b = vs[kk], vt[kk]
                if undo_tokens:
                    b2 = b - undo_tokens
                    if b2 <= 0: return None
                    a = (a * b) // b2; b = b2
                return L.sell_sol(a, b, T)
            base = sol_at(k - 1)                                  # what the chunk fetched at the scheduled tick
            if not base: cnt["no_pool"] += 1; continue
            e = {"mint": p["mint"], "half": half, "held": not fired, "P1": P1, "type": p["exit_type"], "delay": kn - k}
            if not fired:
                if kn - 1 > 90: cnt["actual_beyond_90"] += 1
                else:
                    act = sol_at(kn - 1)
                    if act: e["r_actual"] = act / base - 1.0
            # one-spacing deferral, like for like: pool at the end of slot k+mode-1 with every chunk he sold in [k-2, k+mode-1] put back
            kk = k + mode - 1
            if kk <= 90:
                undo = sum((chunk_tokens(c) or 0) for c in chunks[i + 1:] if c["slot"] - s0 <= kk)
                # put back everything he had sold by then from the due chunk onwards, then sell only the due chunk T
                fx = sol_at(kk, undo_tokens=undo)
                if fired:
                    # what he actually got is the pool just before his real sale, not the scheduled slot
                    base_f = sol_at(kn - 1) or base
                    if fx: e["r_fixed"] = fx / base_f - 1.0
                elif fx: e["r_fixed"] = fx / base - 1.0
            ev.append(e)
    out = {"n_ticks": len(ev), "counts": dict(cnt), "held_share": sum(1 for e in ev if e["held"]) / len(ev)}
    def block(sel, key):
        xs = [e[key] for e in ev if sel(e) and key in e]; gs = [e["mint"] for e in ev if sel(e) and key in e]
        return stat(xs, gs)
    for half in ("all", "derive", "confirm"):
        hs = (lambda e: True) if half == "all" else (lambda e, h=half: e["half"] == h)
        o = {}
        o["held: what his real deferral returned (actual sale vs scheduled tick)"] = block(lambda e: hs(e) and e["held"], "r_actual")
        o["held & price>=1.10x prev chunk: real deferral"] = block(lambda e: hs(e) and e["held"] and e["P1"], "r_actual")
        o["held & price<1.10x: real deferral"] = block(lambda e: hs(e) and e["held"] and not e["P1"], "r_actual")
        o["held: one-spacing deferral (like for like)"] = block(lambda e: hs(e) and e["held"], "r_fixed")
        o["fired: one-spacing deferral he did NOT take (counterfactual)"] = block(lambda e: hs(e) and not e["held"], "r_fixed")
        o["green (price>=1.10x) ticks, held: one-spacing"] = block(lambda e: hs(e) and e["P1"] and e["held"], "r_fixed")
        o["green ticks, fired: one-spacing counterfactual"] = block(lambda e: hs(e) and e["P1"] and not e["held"], "r_fixed")
        o["not-green ticks, held: one-spacing"] = block(lambda e: hs(e) and not e["P1"] and e["held"], "r_fixed")
        o["not-green ticks, fired: one-spacing counterfactual"] = block(lambda e: hs(e) and not e["P1"] and not e["held"], "r_fixed")
        o["ALL green ticks (rule: always defer when green): one-spacing"] = block(lambda e: hs(e) and e["P1"], "r_fixed")
        o["ALL ticks (rule: always defer): one-spacing"] = block(lambda e: hs(e), "r_fixed")
        out[half] = o
    delays = [e["delay"] for e in ev if e["held"]]
    out["held_delay_slots"] = {"p50": statistics.median(delays), "p90": sorted(delays)[int(len(delays) * .9)], "mean": sum(delays) / len(delays)} if delays else None
    json.dump(out, open(os.path.join(D, "deferral_result.json"), "w"), indent=1)
    def pm(s):
        return "—" if not s else f"{s['mean']:+.4f} ± {s['se']:.4f} (median {s['median']:+.4f}, positive {s['share_pos']:.2f}, n {s['n']:,}, coins {s['coins']:,})"
    W = ["# 17 — what the target's own deferrals returned, on his own positions\n",
         "Plan: `PLAN.md`. Return = SOL the due chunk fetches later ÷ SOL it would have fetched at the comparison point − 1 (pool values, his own sales put back where needed; fees and the tip are identical on both sides). SE clustered by coin.\n",
         f"Ticks {out['n_ticks']:,}; held share {out['held_share']:.2f}; counts {out['counts']}; when he holds, his sale comes {out['held_delay_slots']} slots after the scheduled tick.\n"]
    for half in ("all", "derive", "confirm"):
        W.append(f"\n## {half}\n\n| what | return of deferring |\n|---|---|")
        for k, v in out[half].items(): W.append(f"| {k} | {pm(v)} |")
    open(os.path.join(D, "RESULT.md"), "w").write("\n".join(W) + "\n")
    print("DONE", out["n_ticks"])


if __name__ == "__main__":
    main()
