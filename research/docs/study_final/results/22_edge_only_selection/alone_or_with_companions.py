#!/usr/bin/env python3
"""22, addendum O: leads that buy alone against leads that buy with their own companions, by our arrival.  Declared
in DECLARATION.md (O) before running; descriptive.  M's cost model, today's on-chain rule, 0.75 SOL.  Stdlib only."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
STUDY_TIPS, SALE, BASE, MISS, MISS_CAP, FLOOR_BID = 0.00211, 0.0015, 0.00001, 0.0018, 0.0046, 0.0029
E3 = {'low': 0.092, 'mid': 0.140, 'high': 0.194}; S = 0.75; XS = [35, 64, 113, 175, 250, 350]
POS = ('1', '2', '3', '4', 'late'); W = []
for line in gzip.open(os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz'), 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if r.get('lane') != 'W' or not r.get('hot') or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    age = r.get('age'); cs = r.get('curve_sol')
    if age is None or age < 1 or age > 300 or (cs is not None and cs > 60): continue
    sim = r.get('sim') or {}
    f1 = {p: ((sim.get('1') or {}).get(p) or {}).get('flip') for p in POS}; f2 = {p: ((sim.get('2') or {}).get(p) or {}).get('flip') for p in POS}
    if f1['1'] is None or f2['1'] is None: continue
    pos0 = (r.get('positions') or {}).get('0') or {}
    ab = sorted(r.get('after_buys0') or [], key=lambda b: b[0])
    W.append((r['lead_u'], 1 if s < MED else 2, r['m'], ab, f1, f2, pos0.get('vs')))
L = collections.defaultdict(lambda: [0, 0, 0, 0])      # first-half triggers, with >= 2 strangers, second-half triggers, first-half with a side buy
for u, h, m, ab, f1, f2, vs0 in W:
    d = L[u]
    if h == 1:
        d[0] += 1; d[1] += (sum(1 for b in ab if not b[3]) >= 2); d[3] += any(b[3] for b in ab)
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
def side_group(u):
    sh = L[u][3] / L[u][0]
    return 'alone (side buys on at most 10% of its triggers)' if sh <= 0.10 else 'sometimes (10-50%)' if sh <= 0.50 else 'mostly with companions (over 50%)'
class Acc:
    def __init__(self): self.by = {}
    def add(self, x, g):
        v = self.by.get(g)
        if v is None: self.by[g] = [x, 1]
        else: v[0] += x; v[1] += 1
    def res(self):
        n = sum(v[1] for v in self.by.values()); G = len(self.by)
        if not n: return None, None, 0
        m = sum(v[0] for v in self.by.values()) / n
        return (m, math.sqrt(sum((v[0] - m * v[1]) ** 2 for v in self.by.values()) / (n * n) * G / (G - 1)), n) if G > 1 else (m, None, n)
V = collections.defaultdict(Acc); V2 = collections.defaultdict(Acc); F = collections.Counter(); N = collections.Counter(); leads = collections.defaultdict(set)
for u, h, m, ab, f1, f2, vs0 in W:
    if u not in terc or h != 2 or not vs0: continue
    nr = sum(1 for b in ab if not b[3]); this_side = any(b[3] for b in ab)
    for X in XS:
        ahead = [b for b in ab if b[0] < X]
        if ahead and (len(ahead[-1]) < 6 or not ahead[-1][4]): continue
        j = sum(1 for b in ahead if not b[3]); p = str(j + 1) if j + 1 <= 4 else 'late'
        e1, e2 = f1[p], f2[p]
        if e1 is None or e2 is None: e1, e2 = f1['late'], f2['late']
        if e1 is None or e2 is None: continue
        ok = ((ahead[-1][4] if ahead else vs0) - vs0) <= vs0 * 25 / 20_000 + 1000
        g1v = e1 + STUDY_TIPS; g2v = e2 + STUDY_TIPS / 2; k = max(0.0, g1v - g2v); g0 = g1v + k
        e3 = E3[terc[u]]; bid = max(FLOOR_BID, min(0.287 * S * e3 if nr > 0 else 0.0, min(0.5 * S * e3, 0.075)))
        fillv = S * (g0 - k * S) - bid - SALE - BASE
        for grp in (('by lead', side_group(u)), ('by trigger', 'this trigger has a side buy' if this_side else 'this trigger has none'), ('all', 'every eligible hot lead')):
            key = (grp, X)
            V[key].add(fillv if ok else -MISS, m); V2[key].add(fillv if ok else -MISS_CAP, m); F[key] += ok; N[key] += 1; leads[key].add(u)
pm = lambda t: 'n/a' if t[0] is None else f'{t[0]:+.4f} ± {t[1]:.4f}' if t[1] is not None else f'{t[0]:+.4f}'
M = ['# 22 — O: leads that buy alone against leads that buy with their own companions, by our arrival (descriptive)', '',
     'DECLARATION.md O. Hot lane-W triggers the bot acts on, SECOND half; the lead\'s side-buy share from the FIRST half; 0.75 SOL; the bids as built (M); today\'s rule '
     '(a fill iff the SOL entered between the lead and our arrival is within the 25 bps allowance); a miss costs 0.0018 or 0.0046 SOL; SE clustered by coin. '
     'Arrival = places behind the lead in its slot. Replay figures: the optimistic reading.', '',
     '| split | group | leads | arrival | sends | fill share | net per send (miss 0.0018) | net per send (miss 0.0046) | net per SOL filled |', '|---|---|---|---|---|---|---|---|---|']
out = {}
for (grp, X) in sorted(V, key=lambda k: (k[0][0], k[0][1], k[1])):
    v = V[(grp, X)].res(); v2 = V2[(grp, X)].res(); fs = F[(grp, X)] / N[(grp, X)]
    out[f'{grp[0]}|{grp[1]}|X={X}'] = {'leads': len(leads[(grp, X)]), 'sends': v[2], 'fill_share': fs, 'ev_0018': v[:2], 'ev_0046': v2[:2], 'net_per_sol_filled': (v[0] / (fs * S)) if fs else None}
    M.append(f"| {grp[0]} | {grp[1]} | {len(leads[(grp, X)])} | {X} | {v[2]:,} | {fs:.2f} | {pm(v)} | {pm(v2)} | {('%+.3f' % (v[0] / (fs * S))) if fs else 'n/a'} |")
open(os.path.join(D, 'RESULT_alone_or_with_companions.md'), 'w').write('\n'.join(M) + '\n')
json.dump(out, open(os.path.join(D, 'alone_or_with_companions.json'), 'w'), indent=1)
print('\n'.join(M[4:]))
