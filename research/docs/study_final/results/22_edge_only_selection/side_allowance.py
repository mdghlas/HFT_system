#!/usr/bin/env python3
"""22, addendum P: an allowance for the lead's own side wallets on the on-chain check.  Declared in DECLARATION.md (P)
before running.  O's population and M's cost model, 0.75 SOL.  Stdlib only."""
import gzip, json, os, sys, collections, math, statistics
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
STUDY_TIPS, SALE, BASE, MISS, MISS_CAP, FLOOR_BID = 0.00211, 0.0015, 0.00001, 0.0018, 0.0046, 0.0029
E3 = {'low': 0.092, 'mid': 0.140, 'high': 0.194}; S = 0.75; XS = [35, 64, 113, 175, 250]; CAP = 5.0
POS = ('1', '2', '3', '4', 'late'); RULES = ['today', 'side50', 'side75', 'side75+1']; W = []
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
    W.append((r['lead_u'], 1 if s < MED else 2, r['m'], sorted(r.get('after_buys0') or [], key=lambda b: b[0]), f1, f2, pos0.get('vs')))
L = collections.defaultdict(lambda: {'n1': 0, 'ge2': 0, 'n2': 0, 'with_side': 0, 'side': [], 'stranger': []})
for u, h, m, ab, f1, f2, vs0 in W:
    d = L[u]
    if h == 1:
        d['n1'] += 1; riv = [b for b in ab if not b[3]]; d['ge2'] += (len(riv) >= 2)
        sd = sum(b[2] for b in ab if b[3])
        if sd > 0: d['with_side'] += 1; d['side'].append(sd)
        if riv: d['stranger'].append(riv[0][2])
    else: d['n2'] += 1
elig = sorted([u for u, d in L.items() if d['n1'] >= 10 and d['n2'] >= 5], key=lambda u: (L[u]['ge2'] / L[u]['n1'], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
def pct(v, q):
    v = sorted(v); return v[min(len(v) - 1, int(q * len(v)))] if v else 0.0
allow = {}
for u in elig:
    d = L[u]; s50 = min(statistics.median(d['side']) if d['side'] else 0.0, CAP); s75 = min(pct(d['side'], 0.75), CAP)
    g = min(statistics.median(d['stranger']) if d['stranger'] else 0.0, CAP) if terc[u] == 'high' else 0.0
    allow[u] = {'today': 0.0, 'side50': s50, 'side75': s75, 'side75+1': s75 + g}
def grp(u):
    sh = L[u]['with_side'] / L[u]['n1']
    return 'buys alone (a side buy on at most 10% of its triggers)' if sh <= 0.10 else 'sometimes with companions (10-50%)' if sh <= 0.50 else 'mostly with companions (over 50%)'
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
V = collections.defaultdict(Acc); P = collections.defaultdict(Acc); F = collections.Counter(); N = collections.Counter(); NL = collections.defaultdict(set)
ADD = collections.defaultdict(Acc)
for u, h, m, ab, f1, f2, vs0 in W:
    if u not in terc or not vs0: continue
    nr = sum(1 for b in ab if not b[3])
    for X in XS:
        ahead = [b for b in ab if b[0] < X]
        if ahead and (len(ahead[-1]) < 6 or not ahead[-1][4]): continue
        j = sum(1 for b in ahead if not b[3]); p = str(j + 1) if j + 1 <= 4 else 'late'
        e1, e2 = f1[p], f2[p]
        if e1 is None or e2 is None: e1, e2 = f1['late'], f2['late']
        if e1 is None or e2 is None: continue
        entered = ((ahead[-1][4] if ahead else vs0) - vs0) / 1e9
        base = vs0 * 25 / 20_000 / 1e9 + 1e-6
        g1v = e1 + STUDY_TIPS; g2v = e2 + STUDY_TIPS / 2; k = max(0.0, g1v - g2v); g0 = g1v + k
        e3 = E3[terc[u]]; bid = max(FLOOR_BID, min(0.287 * S * e3 if nr > 0 else 0.0, min(0.5 * S * e3, 0.075)))
        fillv = S * (g0 - k * S) - bid - SALE - BASE
        ok = {rule: entered <= base + allow[u][rule] for rule in RULES}
        for miss in (MISS, MISS_CAP):
            val = {rule: fillv if ok[rule] else -miss for rule in RULES}
            for gname in (grp(u), 'every eligible hot lead'):
                for rule in RULES:
                    key = (gname, h, X, miss, rule)
                    V[key].add(val[rule], m); P[key].add(val[rule] - val['today'], m); N[key] += 1; F[key] += ok[rule]; NL[gname].add(u)
                    if miss == MISS and ok[rule] and not ok['today']: ADD[(gname, h, X, rule)].add(fillv, m)
pm = lambda t: 'n/a' if t[0] is None else f'{t[0]:+.4f} ± {t[1]:.4f}' if t[1] is not None else f'{t[0]:+.4f}'
print('allowances (SOL) beyond today\'s, over the eligible leads: side50 > 0 on %d of %d leads (median of those %.2f); side75 > 0 on %d (median %.2f)' % (
    sum(1 for u in elig if allow[u]['side50'] > 0), len(elig), statistics.median([allow[u]['side50'] for u in elig if allow[u]['side50'] > 0] or [0]),
    sum(1 for u in elig if allow[u]['side75'] > 0), statistics.median([allow[u]['side75'] for u in elig if allow[u]['side75'] > 0] or [0])))
M = ['# 22 — P: an allowance for the lead\'s own side wallets on the on-chain check', '',
     'DECLARATION.md P (written before this ran). Hot lane-W triggers the bot acts on; allowances from the FIRST half; SECOND half judged; 0.75 SOL; the bids as built; SE clustered by coin; '
     '"gain" is paired per row against today\'s rule. Replay figures: the optimistic reading.', '']
out = {}
for gname in ['every eligible hot lead', 'buys alone (a side buy on at most 10% of its triggers)', 'sometimes with companions (10-50%)', 'mostly with companions (over 50%)']:
    M += [f'## {gname} ({len(NL[gname])} leads)', '', '| rule | arrival | sends | fill share | net per send (miss 0.0018) | gain over today (0.0018) | gain over today (0.0046) | net per fill it adds |', '|---|---|---|---|---|---|---|---|']
    for rule in RULES:
        for X in XS:
            k1 = (gname, 2, X, MISS, rule); k2 = (gname, 2, X, MISS_CAP, rule); v = V[k1].res(); a = ADD[(gname, 2, X, rule)].res()
            fs = F[k1] / N[k1] if N[k1] else 0
            out[f'{gname}|{rule}|X={X}'] = {'sends': v[2], 'fill_share': fs, 'ev': v[:2], 'gain_0018': P[k1].res()[:2], 'gain_0046': P[k2].res()[:2], 'added_n': a[2], 'added_net': a[0]}
            M.append(f"| {rule} | {X} | {v[2]:,} | {fs:.2f} | {pm(v)} | {'—' if rule == 'today' else pm(P[k1].res())} | {'—' if rule == 'today' else pm(P[k2].res())} | {'—' if not a[2] else pm(a) + f' (n {a[2]})'} |")
    best = max(RULES[1:], key=lambda rule: V[(gname, 1, 113, MISS, rule)].res()[0] or -9)
    tests = [(X, miss, P[(gname, 2, X, miss, best)].res()) for X in (113, 175) for miss in (MISS, MISS_CAP)]
    ok = all(t[0] is not None and t[1] is not None and t[0] - 2 * t[1] > 0 for _, _, t in tests)
    line = f"**Declared test, {gname}:** the first half names {best}; second half, gain per send over today: " + '; '.join(f'{pm(t)} at {X} (miss {miss})' for X, miss, t in tests) + f" — **{'passes' if ok else 'does not pass'}**."
    M += ['', line, '']; print(line)
open(os.path.join(D, 'RESULT_side_allowance.md'), 'w').write('\n'.join(M) + '\n')
json.dump(out, open(os.path.join(D, 'side_allowance.json'), 'w'), indent=1)
print('\n'.join(l for l in M if l.startswith('| ') and ('| 113 |' in l or '| 175 |' in l or '| 64 |' in l) or l.startswith('## ')))
