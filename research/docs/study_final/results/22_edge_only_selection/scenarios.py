#!/usr/bin/env python3
"""22, L: scenarios for the new system — landing speed x size, wallets + creators. Descriptive (DECLARATION.md L)."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
TIPS, SALE, BASE, FLOOR_BID, MAXBID, JITO, CAPS, MISS = 0.00211, 0.0015, 0.00001, 0.0029, 0.075, 0.287, 0.5, 0.0046
E3 = {'low': 0.092, 'mid': 0.140, 'high': 0.194}; EC = 0.1003
SIZES = [0.75, 1.0, 2.0, 3.0]; XS = [35, 64, 113, 175]
W = []; C = []
for line in gzip.open(os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz'), 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    sim = r.get('sim') or {}
    lane = r.get('lane'); arm = 'flip' if lane == 'W' else 'hold5'
    e = [((sim.get(z) or {}).get('1') or {}).get(arm) for z in ('1', '2', '3')]
    if None in e: continue
    riv = sorted(b[0] for b in (r.get('after_buys0') or []) if not b[3])
    rec = (r.get('lead_u'), 1 if s < MED else 2, r['m'], riv[0] if riv else None, len(riv), e)
    if lane == 'W' and r.get('hot'):
        age = r.get('age'); cs = r.get('curve_sol')
        if age is None or age < 1 or age > 300 or (cs is not None and cs > 60): continue
        W.append(rec)
    elif lane == 'C' and r.get('creator_class') == 'good':
        C.append(rec)
L = collections.defaultdict(lambda: [0, 0, 0, 0.0])
for u, h, m, g1, nr, e in W:
    d = L[u]
    if h == 1: d[0] += 1; d[1] += (nr >= 2); d[3] += (e[0] - 0.0023) if (g1 is None or g1 >= 113) else -0.0018
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
kept = {u for u in elig if L[u][3] > 0}
days2 = (STOP - MED) * 0.4 / 86400
def value(e, S):
    if S == 1.0: return e[0] + TIPS
    if S == 2.0: return e[1] + TIPS / 2
    if S == 3.0: return e[2] + TIPS / 3
    g1, g2 = e[0] + TIPS, e[1] + TIPS / 2; k = max(0.0, g1 - g2); return g1 + k - k * S
def cl(pairs):
    n = len(pairs); by = collections.defaultdict(lambda: [0.0, 0])
    for c, x in pairs: by[c][0] += x; by[c][1] += 1
    m = sum(x[0] for x in by.values()) / n; G = len(by)
    return m, math.sqrt(sum((x - m * k) ** 2 for x, k in by.values()) / (n * n) * G / (G - 1)), n
kw = [w for w in W if w[1] == 2 and w[0] in kept]; gc = [c for c in C if c[1] == 2]
groups = [('kept hot wallets, flip', [(x, 'W') for x in kw]), ('good creators, hold5', [(x, 'C') for x in gc]), ('both together', [(x, 'W') for x in kw] + [(x, 'C') for x in gc])]
M = ['# 22 — L: scenarios for the new system (descriptive; DECLARATION.md L)', '',
     f'Second half: {days2:.2f} days; kept hot-wallet triggers {len(kw):,} ({len(kw) / days2:.0f} a day), good-creator launches {len(gc):,} ({len(gc) / days2:.0f} a day). '
     'Position 1 = our copy lands with no outside buyer ahead (the guard refuses anything later; a refused send costs 0.0046 SOL). Bids as built (max bid 0.075 SOL). Replay figures.', '',
     '| group | arrival (transactions behind the lead) | position-1 rate | size SOL | per SOL filled | per send, SOL | SOL a day (every trigger sent) |', '|---|---|---|---|---|---|---|']
out = []
for gname, rows in groups:
    for X in XS:
        f = sum(1 for (r, _) in rows if r[3] is None or r[3] >= X) / len(rows)
        for S in SIZES:
            vals = []
            for (u, h, m, g1, nr, e), lane in rows:
                e_lead = EC if lane == 'C' else E3[terc[u]]
                bid = max(FLOOR_BID, min(JITO * S * e_lead if nr > 0 else 0.0, CAPS * S * e_lead, MAXBID))
                vals.append((m, S * value(e, S) - bid - SALE - BASE) if (g1 is None or g1 >= X) else (m, -MISS))
            mw, sw, n = cl(vals); per_sol = mw / (f * S); day = mw * len(rows) / days2
            out.append({'group': gname, 'X': X, 'size': S, 'p1_rate': f, 'per_sol_filled': per_sol, 'per_send': [mw, sw], 'sol_per_day': day, 'sends_per_day': len(rows) / days2})
            M.append(f'| {gname} | {X} | {f:.0%} | {S} | {per_sol:+.3f} | {mw:+.4f} ± {sw:.4f} | {day:+.1f} |')
json.dump(out, open(os.path.join(D, 'scenarios.json'), 'w'), indent=1)
open(os.path.join(D, 'RESULT_scenarios.md'), 'w').write('\n'.join(M) + '\n')
print('\n'.join(M))
