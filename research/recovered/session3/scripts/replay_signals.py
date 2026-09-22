#!/usr/bin/env python3
"""Signal study on all pump.fun bonding-curve trades in the fetched windows.
For every candidate trigger: features at trigger time, follow-through outcomes, and a simulated
copy entry (1 SOL) behind the trigger with several exit policies. Usage: replay_signals.py out.json pump/w_*.jsonl"""
import json, sys, bisect, collections, math, re, statistics as st
from sys import intern

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
FEE = 0.0125
LAM = 1e9
TIP_BUY = 0.0011; TIP_SELL = 0.001; BASE = 0.000005
S_COPY = 1.0

def buy_tokens(vs, vt, s_net):
    return vt - (vs * vt) // (vs + s_net) - 1
def sell_sol(vs, vt, t):
    return vs - (vs * vt) // (vt + t)

# ---------- load ----------
trades_by_mint = collections.defaultdict(list)   # mint -> list of tuples
creates = {}                                       # mint -> (slot, txi, creator, dev_buy_sol)
fee_rows = []                                      # successful buys: (slot, txi, sol, prio_lamports, tip_lamports, inv, is_target)
KNOWN_TIP_PREFIX = ("node1", "jito", "Cw8CFyq", "DfXygSm", "DttWaMu", "3AVi9Tg", "HFqU5x6", "ADaUMid", "ADuUkR4", "96gYZGL", "4ACfpUF", "D2L6yPZ", "9bnz4RS", "5VY91ws", "2nyhqdw", "2q5pghR", "wyvPkWj", "3KCKozb", "4vieeGH", "4TQLFNW", "TEMPaMe", "noz", "b1oom", "B1ooM", "LandXXx", "J4cL8c2", "Sp1x", "ste11", "DiTm", "BNA", "Bna", "AStRA", "astra", "J1jnSfG", "EQmzpUh")
n = 0
WIN_ENDS = []
for path in sys.argv[2:]:
    mm = re.search(r"w_(\d+)\.jsonl", path)
    if mm: WIN_ENDS.append((int(mm.group(1)), int(mm.group(1)) + 8999))
def in_valid_range(slot):
    if not WIN_ENDS: return True
    return any(lo <= slot <= hi - 20 for lo, hi in WIN_ENDS)
for path in sys.argv[2:]:
    for line in open(path):
        r = json.loads(line)
        n += 1
        if r["k"] == "c":
            m = r["m"]
            if m and m not in creates:
                creates[m] = [r["s"], r["i"], intern(r.get("cr") or r["u"]), 0.0]
            continue
        if r["k"] != "t": continue
        tips = sum(x[1] for x in r["tr"] if x[1] >= 1000 and any(x[0].startswith(p) for p in KNOWN_TIP_PREFIX))
        prio = (r["cp"] or 0) * (r["cl"] or 0) / 1e6
        tup = (r["s"], r["i"] if r["i"] is not None else 0, intern(r["u"]), r["b"], r["q"], r["t"], r["vs"], r["vt"], r["rs"], r["rt"], intern(r["c"]), intern((r.get("inv") or "?")[:8]), intern(r["p"]), r.get("pb") or 0, prio, tips, r.get("mh") or 0, r["n"])
        trades_by_mint[r["m"]].append(tup)
        if r["b"] == 1:
            fee_rows.append((r["s"], tup[1], r["q"], prio, tips, tup[11], r["p"] == TARGET))
print("records", n, "mints", len(trades_by_mint), "creates", len(creates), file=sys.stderr)

# dev buy = first buy by creator in the create slot
for m, ev in trades_by_mint.items():
    ev.sort(key=lambda x: (x[0], x[1]))
    if m in creates:
        cs = creates[m]
        for e in ev:
            if e[0] == cs[0] and e[3] == 1 and e[2] == cs[2]:
                cs[3] = e[4] / LAM; break

# ---------- helpers on a mint sequence ----------
def price(vs, vt): return vs / vt

def state_before(e):
    # reserves before the trade e
    if e[3] == 1:  # buy: curve received q, gave t tokens
        return e[6] - e[4], e[7] + e[5]
    else:
        return e[6] + e[4], e[7] - e[5]

def build_index(ev):
    slots = [e[0] for e in ev]
    return slots

def window_feats(ev, idx, e):
    """events on same mint in slot s-1 and slot s before txi (approx 400 ms)"""
    s = e[0]; txi = e[1]
    j = idx - 1
    nb = 0; ns = 0; sb = 0.0; ss = 0.0; buyers = set(); largest = 0.0; ahead = 0; ahead_sol = 0.0
    while j >= 0:
        x = ev[j]
        if x[0] < s - 1: break
        if x[3] == 1:
            nb += 1; sb += x[4] / LAM; buyers.add(x[2]); largest = max(largest, x[4] / LAM)
            if x[0] == s: ahead += 1; ahead_sol += x[4] / LAM
        else:
            ns += 1; ss += x[4] / LAM
        j -= 1
    return nb, ns, sb, ss, len(buyers), largest, ahead, ahead_sol

def outcomes(ev, idx, e, creator, horizon=20):
    """after event idx: net flow by slot offset, price path, creator sells, first-sell info"""
    s0 = e[0]; p0 = price(e[6], e[7])
    flow_same = 0.0
    F = [0.0] * (horizon + 1)     # cumulative net flow through slot s0+k
    buys = [0.0] * (horizon + 1); sells = [0.0] * (horizon + 1); csells = [0.0] * (horizon + 1)
    pend = [p0] * (horizon + 1)   # price at end of slot s0+k
    maxp = p0; minp = p0; max_k = 0
    csell = 0.0; first_sell_sol = 0.0; first_sell_k = None; last_buy_k = 0
    st_end = [(e[6], e[7])] * (horizon + 1)
    after_buys0 = []
    cur_vs, cur_vt = e[6], e[7]
    k_prev = 0
    j = idx + 1
    nev = 0
    while j < len(ev):
        x = ev[j]
        k = x[0] - s0
        if k > horizon: break
        nev += 1
        v = x[4] / LAM
        if x[3] == 1:
            buys[k] += v; last_buy_k = k
            if k == 0 and len(after_buys0) < 5: after_buys0.append((x[6], x[7]))
        else:
            sells[k] += v
            if x[2] == creator: csell += v; csells[k] += v
            if first_sell_k is None: first_sell_k = k; first_sell_sol = v
        cur_vs, cur_vt = x[6], x[7]
        st_end[k] = (cur_vs, cur_vt)
        p = price(cur_vs, cur_vt)
        if p > maxp: maxp = p; max_k = k
        if p < minp: minp = p
        j += 1
    # forward-fill end-of-slot states and cumulative flows
    cum = 0.0
    for k in range(horizon + 1):
        cum += buys[k] - sells[k]
        F[k] = cum
        if k > 0 and st_end[k] == (e[6], e[7]) and buys[k] == 0 and sells[k] == 0:
            st_end[k] = st_end[k - 1]
        pend[k] = price(*st_end[k])
    return {"F": F, "buys": buys, "sells": sells, "csells": csells, "pend": pend, "st_end": st_end, "maxx": maxp / p0, "minx": minp / p0, "max_k": max_k, "csell": csell, "first_sell_k": first_sell_k, "first_sell_sol": first_sell_sol, "last_buy_k": last_buy_k, "nev": nev, "p0": p0, "after_buys0": after_buys0}

def simulate(o, fill_vs, fill_vt, s_copy, policy, creator_sell_exit=True):
    """copy entry of s_copy SOL at (fill_vs, fill_vt); exits at end-of-slot states. returns net pnl SOL, exit slot, reason"""
    s_lam = int(s_copy * LAM)
    s_net = int(s_lam / (1 + FEE))
    t_us = buy_tokens(fill_vs, fill_vt, s_net)
    if t_us <= 0: return None
    p_entry = (fill_vs + s_net) / (fill_vt - t_us)
    remaining = t_us
    sold_sol = 0.0; n_sells = 0
    maxp = p_entry
    horizon = len(o["pend"]) - 1
    our_sol_out_gross = 0; our_tok_sold = 0
    def sell(frac_of_original, k):
        nonlocal remaining, sold_sol, n_sells, our_sol_out_gross, our_tok_sold
        amt = min(remaining, int(t_us * frac_of_original))
        if amt <= 0: return
        vs, vt = o["st_end"][k]
        vs = vs + s_net - our_sol_out_gross; vt = vt - t_us + our_tok_sold
        if vs <= 0 or vt <= 0: return
        gross = sell_sol(vs, vt, amt)
        out = gross * (1 - FEE) / LAM
        our_sol_out_gross += gross; our_tok_sold += amt
        sold_sol += out; remaining -= amt; n_sells += 1
    quick_done = False; moon_k = None; reason = "timeout"
    hold_since_entry_flow = 0.0
    for k in range(0, horizon + 1):
        p = o["pend"][k]; px = p / p_entry
        if p > maxp: maxp = p
        F_since = o["F"][k]
        G_same = o["buys"][0] - o["sells"][0] if k == 0 else None
        if policy == "T5":
            if k == 5: sell(1.0, k); reason = "T5"; break
            continue
        if policy == "oracle":
            if k == o["max_k"]: sell(1.0, k); reason = "oracle"; break
            continue
        if policy == "T1":
            if k == 1: sell(1.0, k); reason = "T1"; break
            continue
        if policy in ("flow", "T1hold", "half_flow"):
            if k == 0: continue
            net_k = o["buys"][k] - o["sells"][k]
            if policy == "half_flow" and k == 1: sell(0.5, 1)
            if policy == "T1hold" and k == 1:
                if o["F"][1] < 1.0: sell(1.0, 1); reason = "T1"; break
                continue
            if net_k <= 0 or px <= 0.9 * (maxp / p_entry): sell(1.0, k); reason = "flow_stop"; break
            if k == 10: sell(1.0, k); reason = "T10"; break
            continue
        # v2 family
        if k == 0 and policy in ("v2", "v2_nostop"):
            if G_same >= max(0.5 * s_copy, 1.0):
                sell(0.40, 0); quick_done = True
            elif G_same >= 0.25 * s_copy:
                sell(0.25, 0); quick_done = True
            continue
        if policy in ("v2", "trail") and k >= 1 and creator_sell_exit and o["csells"][k] >= 0.5:
            sell(1.0, k); reason = "creator_sell"; break
        if policy in ("v2", "trail") and k >= 2:
            if px <= 0.85 * (maxp / p_entry) and px <= 1.0:
                sell(1.0, k); reason = "drawdown"; break
            if k >= 6 and px < 1.05 and all(o["buys"][kk] == 0 for kk in range(k - 5, k + 1)):
                sell(1.0, k); reason = "stagnation"; break
        if policy == "trail":
            if k >= 1 and px <= 0.90 * (maxp / p_entry): sell(1.0, k); reason = "trail"; break
            if k == 20: sell(1.0, k); reason = "T20"; break
            continue
        if policy in ("v2", "v2_nostop"):
            if k == 5:
                if not quick_done:
                    if px < 1.13 or F_since < 2.0: sell(1.0, k); reason = "T5_dump"; break
                else:
                    if px < 0.955: sell(1.0, k); reason = "T5_rest"; break
            if k == 10 and remaining > 0:
                if px < 1.10: sell(1.0, k); reason = "T10_all"; break
                else:
                    sell(0.60 * remaining / t_us, k); moon_k = 15
            if moon_k is not None and k == moon_k and remaining > 0:
                sell(1.0, k); reason = "moonbag"; break
            if k == horizon and remaining > 0:
                sell(1.0, k); reason = "horizon"; break
    if remaining > 0:
        sell(1.0, horizon); reason = reason if reason != "timeout" else "horizon"
    cost = s_copy + TIP_BUY + BASE + n_sells * (TIP_SELL + BASE)
    return {"pnl": sold_sol - cost, "reason": reason, "n_sells": n_sells, "quick": quick_done}

# ---------- triggers ----------
rows = []
wallet_hist = collections.defaultdict(list)   # wallet -> list of (slot, F5) for walk-forward score
for m, ev in trades_by_mint.items():
    cs = creates.get(m)
    creator = cs[2] if cs else ev[0][10]
    for idx, e in enumerate(ev):
        if e[3] != 1: continue
        q = e[4] / LAM
        if q < 0.3: continue
        if not in_valid_range(e[0]): continue
        vs_b, vt_b = state_before(e)
        V_before = (e[8] - e[4]) / LAM
        nb, ns, sb, ss, uniq, largest, ahead, ahead_sol = window_feats(ev, idx, e)
        o = outcomes(ev, idx, e, creator)
        is_creator = 1 if e[2] == creator else 0
        age = (e[0] - cs[0]) if cs else None
        conv = q / (e[13] / LAM) if (e[2] == e[12] and e[13] > 0) else None
        impact = (e[6] / vs_b) ** 2 - 1
        # copy fill right behind the trigger (backrun) and one slot later (end of trigger slot)
        sims = {}
        for pol in ("T1", "T5", "v2", "v2_nostop", "trail", "oracle"):
            r = simulate(o, e[6], e[7], S_COPY, pol)
            sims[pol] = r["pnl"] if r else None
            if pol == "v2" and r: sims["v2_reason"] = r["reason"]; sims["v2_quick"] = r["quick"]
        vs1, vt1 = o["st_end"][0]
        r = simulate(o, vs1, vt1, S_COPY, "v2")
        sims["v2_late"] = r["pnl"] if r else None
        for pol in ("flow", "T1hold", "half_flow"):
            r = simulate(o, e[6], e[7], S_COPY, pol); sims[pol] = r["pnl"] if r else None
        for sz in (0.5, 2.0, 3.0):
            r = simulate(o, e[6], e[7], sz, "T1"); sims[f"T1_s{sz}"] = (r["pnl"] / sz) if r else None
        if is_creator and age == 0:
            ab = o["after_buys0"]
            for N in (1, 2, 3, 5):
                if len(ab) >= N: fvs, fvt = ab[N - 1]
                else: fvs, fvt = o["st_end"][0]
                r = simulate(o, fvs, fvt, S_COPY, "T1"); sims[f"T1_pos{N}"] = r["pnl"] if r else None
        rows.append({"m": m, "s": e[0], "i": e[1], "u": e[2], "q": q, "V": V_before, "age": age, "cr": is_creator, "conv": conv, "imp": impact,
                     "nb": nb, "ns": ns, "sb": sb, "ss": ss, "uniq": uniq, "lg": largest, "ahead": ahead, "ahead_sol": ahead_sol,
                     "inv": e[11], "mh": e[16], "tgt": 1 if e[12] == TARGET else 0, "prio": e[14] / LAM, "tip": e[15] / LAM,
                     "F0": o["buys"][0] - o["sells"][0], "F1": o["F"][1], "F3": o["F"][3], "F5": o["F"][5], "F10": o["F"][10], "F20": o["F"][20],
                     "px5": o["pend"][5] / o["p0"], "px10": o["pend"][10] / o["p0"], "px20": o["pend"][20] / o["p0"], "maxx": o["maxx"], "minx": o["minx"], "max_k": o["max_k"],
                     "csell": o["csell"], "fsk": o["first_sell_k"], "nev": o["nev"], "sells20": sum(o["sells"]), "buys20": sum(o["buys"]), **sims})
print("triggers", len(rows), file=sys.stderr)

# walk-forward wallet score: prior triggers of the same wallet whose s+5 < current s
rows.sort(key=lambda r: (r["s"], r["i"]))
hist = collections.defaultdict(list)
for r in rows:
    h = [x for x in hist[r["u"]] if x[0] + 5 < r["s"]]
    r["w_n"] = len(h)
    r["w_F5med"] = st.median([x[1] for x in h]) if h else None
    r["w_hit"] = (sum(1 for x in h if x[2] >= 1.10) / len(h)) if h else None
    hist[r["u"]].append((r["s"], r["F5"], r["px5"]))

# ---------- aggregation ----------
def q(xs, p):
    xs = sorted(xs);
    if not xs: return None
    k = (len(xs) - 1) * p; f = math.floor(k); c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

def agg(sub, label):
    if not sub: return {"label": label, "n": 0}
    out = {"label": label, "n": len(sub)}
    for pol in ("T1", "T5", "v2", "v2_late", "trail", "oracle", "flow", "T1hold", "half_flow", "T1_s0.5", "T1_s2.0", "T1_s3.0", "T1_pos1", "T1_pos2", "T1_pos3", "T1_pos5"):
        xs = [r[pol] for r in sub if r.get(pol) is not None]
        if xs:
            out[pol] = {"mean": round(sum(xs) / len(xs), 4), "p50": round(q(xs, 0.5), 4), "win": round(sum(1 for x in xs if x > 0) / len(xs), 3), "p10": round(q(xs, 0.1), 4), "p90": round(q(xs, 0.9), 4)}
    out["F5_p50"] = round(q([r["F5"] for r in sub], 0.5), 3); out["F5_gt1"] = round(sum(1 for r in sub if r["F5"] > 1) / len(sub), 3)
    out["F0_p50"] = round(q([r["F0"] for r in sub], 0.5), 3)
    out["maxx_p50"] = round(q([r["maxx"] for r in sub], 0.5), 3); out["maxx_ge1.2"] = round(sum(1 for r in sub if r["maxx"] >= 1.2) / len(sub), 3)
    out["px5_lt0.9"] = round(sum(1 for r in sub if r["px5"] < 0.9) / len(sub), 3)
    out["csell_gt0"] = round(sum(1 for r in sub if r["csell"] > 0) / len(sub), 3)
    out["dead10"] = round(sum(1 for r in sub if r["nev"] == 0) / len(sub), 3)
    rs = collections.Counter(r.get("v2_reason") for r in sub); out["v2_reasons"] = dict(rs.most_common(6))
    return out

def bins(x, edges):
    for i, e in enumerate(edges):
        if x < e: return f"<{e}" if i == 0 else f"{edges[i-1]}-{e}"
    return f">={edges[-1]}"

res = {"n_triggers": len(rows), "n_mints": len(trades_by_mint), "n_creates": len(creates), "s_copy_sol": S_COPY, "classes": {}}
C = res["classes"]
nonmh = [r for r in rows if not r["mh"]]
# 1. creation snipes: dev buy in create slot by creator
dev = [r for r in nonmh if r["cr"] and r["age"] == 0]
C["CREATE_devbuy_all"] = agg(dev, "creator's own buy in the create slot (copy lands right behind it)")
for b, sub in collections.defaultdict(list, {}).items(): pass
g = collections.defaultdict(list)
for r in dev: g[bins(r["q"], [0.5, 1, 2, 3, 5, 10])].append(r)
C["CREATE_by_devbuy_sol"] = {k: agg(v, k) for k, v in sorted(g.items())}
g = collections.defaultdict(list)
for r in dev: g[bins(r["ahead"], [1, 2, 4, 8])].append(r)
C["CREATE_by_buys_ahead"] = {k: agg(v, k) for k, v in sorted(g.items())}
# 2. conviction: non-creator single buy on existing curve
conv = [r for r in nonmh if not r["cr"] and r["q"] >= 1.0 and (r["age"] is None or r["age"] >= 1)]
C["CONVICTION_all_ge1"] = agg(conv, "non-creator buy >= 1 SOL (copy behind it)")
g = collections.defaultdict(list)
for r in conv: g[bins(r["q"], [2, 3, 5, 10, 20])].append(r)
C["CONVICTION_by_size"] = {k: agg(v, k) for k, v in sorted(g.items())}
g = collections.defaultdict(list)
for r in conv:
    if r["conv"] is not None: g[bins(r["conv"], [0.05, 0.15, 0.3, 0.6])].append(r)
C["CONVICTION_by_share_of_balance"] = {k: agg(v, k) for k, v in sorted(g.items())}
g = collections.defaultdict(list)
for r in conv: g[bins(r["V"], [2, 5, 10, 20, 40])].append(r)
C["CONVICTION_by_curve_sol"] = {k: agg(v, k) for k, v in sorted(g.items())}
g = collections.defaultdict(list)
for r in conv: g[r["inv"]].append(r)
C["CONVICTION_by_router"] = {k: agg(v, k) for k, v in sorted(g.items(), key=lambda kv: -len(kv[1]))[:10]}
g = collections.defaultdict(list)
for r in conv: g[bins(r["age"] if r["age"] is not None else 99999, [2, 10, 50, 300, 3000])].append(r)
C["CONVICTION_by_age_slots"] = {k: agg(v, k) for k, v in sorted(g.items())}
# quiet-before: no other buys in window (pure single-wallet spike) vs crowded
C["CONVICTION_quiet_window"] = agg([r for r in conv if r["nb"] == 0 and r["ns"] == 0], "no other trade in prev slot+same slot before")
C["CONVICTION_crowded_window"] = agg([r for r in conv if r["uniq"] >= 2], "2+ other buyers already in window")
C["CONVICTION_ge2_quiet_curve_le20"] = agg([r for r in conv if r["q"] >= 2 and r["nb"] == 0 and r["ns"] == 0 and r["V"] <= 20], "size>=2, quiet window, curve<=20 SOL")
C["CONVICTION_ge2_share_ge0.3"] = agg([r for r in conv if r["q"] >= 2 and r["conv"] is not None and r["conv"] >= 0.3], "size>=2 and >=30% of buyer balance")
C["CONVICTION_ge3_share_ge0.3_curve_le20"] = agg([r for r in conv if r["q"] >= 3 and r["conv"] is not None and r["conv"] >= 0.3 and r["V"] <= 20], "size>=3, >=30% balance, curve<=20")
# 3. impulse: 2+ unique buyers in window incl. this one, sum >= 1.5, no sells
imp = [r for r in nonmh if not r["cr"] and r["uniq"] + 1 >= 2 and r["sb"] + r["q"] >= 1.5 and r["ns"] == 0]
C["IMPULSE_2buyers_1.5sol_nosell"] = agg(imp, "2+ unique buyers incl. trigger, >=1.5 SOL in window, no sells")
C["IMPULSE_3buyers_3sol_nosell"] = agg([r for r in imp if r["uniq"] + 1 >= 3 and r["sb"] + r["q"] >= 3], "3+ buyers, >=3 SOL")
# 4. hot wallet (walk-forward)
hot = [r for r in nonmh if not r["cr"] and r["w_n"] >= 2 and r["w_F5med"] is not None and r["w_F5med"] >= 1.0 and r["w_hit"] >= 0.5]
C["HOT_WALLET_walkforward"] = agg(hot, "buyer has >=2 prior triggers with median F5>=1 and hit>=50% (no leakage)")
cold = [r for r in nonmh if not r["cr"] and r["w_n"] >= 2 and r["w_F5med"] is not None and r["w_F5med"] < 0.5]
C["COLD_WALLET_walkforward"] = agg(cold, "buyer has >=2 prior triggers with median F5<0.5")
# 5. target benchmark: copy behind the target's buys, and the target's own fills
tg = [r for r in rows if r["tgt"]]
C["TARGET_own_fills"] = agg(tg, "the target's own buys (its fill state) under our exit policies")
# 6. mayhem
C["MAYHEM_conviction_ge1"] = agg([r for r in rows if r["mh"] and not r["cr"] and r["q"] >= 1], "mayhem-mode coins, non-creator buy >= 1 SOL")
# base rates
allb = [r for r in nonmh if not r["cr"]]
C["ALL_noncreator_ge0.3"] = agg(allb, "every non-creator buy >= 0.3 SOL")
# fee benchmark among successful buys >= 1 SOL, by txi position
fb = [x for x in fee_rows if x[2] >= LAM]
res["fee_benchmark_successful_buys_ge1sol"] = {"n": len(fb), "prio_sol_p50_p75_p90_p99": [round(q([x[3] for x in fb], p) / LAM, 6) for p in (0.5, 0.75, 0.9, 0.99)], "tip_sol_p50_p75_p90_p99": [round(q([x[4] for x in fb], p) / LAM, 6) for p in (0.5, 0.75, 0.9, 0.99)], "share_zero_prio": round(sum(1 for x in fb if x[3] == 0) / len(fb), 3), "share_zero_tip": round(sum(1 for x in fb if x[4] == 0) / len(fb), 3)}
g = collections.defaultdict(list)
for x in fb: g[bins(x[1], [10, 50, 150, 400, 900])].append(x)
res["fee_by_txi_position"] = {k: {"n": len(v), "prio_p50": round(q([x[3] for x in v], 0.5) / LAM, 6), "prio_p90": round(q([x[3] for x in v], 0.9) / LAM, 6), "tip_p50": round(q([x[4] for x in v], 0.5) / LAM, 6)} for k, v in sorted(g.items())}
tgf = [x for x in fee_rows if x[6]]
res["target_fee_rows"] = {"n": len(tgf), "prio_p50": round(q([x[3] for x in tgf], 0.5) / LAM, 6) if tgf else None, "tip_p50": round(q([x[4] for x in tgf], 0.5) / LAM, 6) if tgf else None, "txi_p50": q([x[1] for x in tgf], 0.5) if tgf else None}
# per-slot pump activity
slot_counts = collections.Counter()
for m, ev in trades_by_mint.items():
    for e in ev: slot_counts[e[0]] += 1
res["trades_per_slot_p50_p90"] = [q(list(slot_counts.values()), 0.5), q(list(slot_counts.values()), 0.9)]
json.dump(res, open(sys.argv[1], "w"), indent=1)
# dump rows compactly for further slicing
with open(sys.argv[1].replace(".json", "_rows.jsonl"), "w") as f:
    for r in rows:
        f.write(json.dumps({k: (round(v, 5) if isinstance(v, float) else v) for k, v in r.items()}, separators=(",", ":")) + "\n")
print(json.dumps({k: (v if not isinstance(v, dict) or "n" in v else {kk: vv.get("n") for kk, vv in v.items()}) for k, v in C.items()}, indent=0)[:6000], file=sys.stderr)
