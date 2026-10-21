#!/usr/bin/env python3
"""22, addendum N2: an allowance wider than today's on the on-chain position check, under the bids as built (M's cost
model).  Declared in DECLARATION.md (N2) before running.  Stdlib only, one pass over 00_data_layer/rows_vec.jsonl.gz."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
STUDY_TIPS, SALE, BASE, MISS, MISS_CAP, FLOOR_BID = 0.00211, 0.0015, 0.00001, 0.0018, 0.0046, 0.0029
E3 = {'low': 0.092, 'mid': 0.140, 'high': 0.194}             # position-1 flip edge per SOL by the lead's third (run 4)
SIZES = [0.75, 1.0]; XS = [113, 175]; AS = [0.5, 1.0, 2.0, 3.0, 5.0]
RULES = ['today'] + ['at most one stranger ahead'] + [f'A={a:g}' for a in AS] + ['ideal: no stranger ahead']
CAND = ['at most one stranger ahead'] + [f'A={a:g}' for a in AS]
POS = ('1', '2', '3', '4', 'late')
t0 = time.time(); W = []
for line in gzip.open(os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz'), 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if r.get('lane') != 'W' or not r.get('hot') or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    age = r.get('age'); cs = r.get('curve_sol')
    if age is None or age < 1 or age > 300 or (cs is not None and cs > 60): continue
    sim = r.get('sim') or {}
    f1 = {p: ((sim.get('1') or {}).get(p) or {}).get('flip') for p in POS}; f2 = {p: ((sim.get('2') or {}).get(p) or {}).get('flip') for p in POS}
    if f1['1'] is None or f2['1'] is None: continue          # M's own filter
    pos0 = (r.get('positions') or {}).get('0') or {}
    ab = sorted(r.get('after_buys0') or [], key=lambda b: b[0])
    W.append((r['lead_u'], 1 if s < MED else 2, r['m'], ab, f1, f2, pos0.get('vs')))
L = collections.defaultdict(lambda: [0, 0, 0, 0.0])
for u, h, m, ab, f1, f2, vs0 in W:
    d = L[u]; riv = [b[0] for b in ab if not b[3]]
    if h == 1:
        d[0] += 1; d[1] += (len(riv) >= 2); d[3] += (f1['1'] - 0.0023) if (not riv or riv[0] >= 113) else -MISS
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
kept = {u for u in elig if L[u][3] > 0}
GROUPS = [('most contested third', {u for u in elig if terc[u] == 'high'}), ('middle third', {u for u in elig if terc[u] == 'mid'}),
          ('least contested third', {u for u in elig if terc[u] == 'low'}), ('the leads the scorer keeps', kept),
          ('kept leads of the most contested third', kept & {u for u in elig if terc[u] == 'high'}), ('every eligible hot lead', set(elig))]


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
        if G < 2: return m, None, n
        return m, math.sqrt(sum((v[0] - m * v[1]) ** 2 for v in self.by.values()) / (n * n) * G / (G - 1)), n


V = collections.defaultdict(Acc); P = collections.defaultdict(Acc); F = collections.Counter(); S_ = collections.Counter()
NETF = collections.defaultdict(Acc)     # net per fill, SOL, of the fills a rule adds over today's
skipped = collections.Counter()
for u, h, m, ab, f1, f2, vs0 in W:
    if u not in terc: continue
    if not vs0: skipped['no state behind the lead'] += 1; continue
    nr = sum(1 for b in ab if not b[3])
    for X in XS:
        ahead = [b for b in ab if b[0] < X]
        if ahead and (len(ahead[-1]) < 6 or not ahead[-1][4]): skipped['no state at our arrival'] += 1; continue
        j = sum(1 for b in ahead if not b[3]); p = str(j + 1) if j + 1 <= 4 else 'late'
        e1, e2 = f1[p], f2[p]
        if e1 is None or e2 is None: e1, e2 = f1['late'], f2['late']
        if e1 is None or e2 is None: skipped['no simulation at that position'] += 1; continue
        sol_ahead = ((ahead[-1][4] if ahead else vs0) - vs0) / 1e9
        ok = {'today': sol_ahead <= vs0 * 25 / 20_000 / 1e9 + 1e-6, 'ideal: no stranger ahead': j == 0, 'at most one stranger ahead': j <= 1}
        for a in AS: ok[f'A={a:g}'] = sol_ahead <= a
        g1v = e1 + STUDY_TIPS; g2v = e2 + STUDY_TIPS / 2; k = max(0.0, g1v - g2v); g0 = g1v + k
        e3 = E3[terc[u]]
        for S in SIZES:
            bid_cap = min(0.5 * S * e3, 0.075); want = 0.287 * S * e3 if nr > 0 else 0.0
            bid = max(FLOOR_BID, min(want, bid_cap))
            fillv = S * (g0 - k * S) - bid - SALE - BASE
            for miss in (MISS, MISS_CAP):
                val = {rule: fillv if ok[rule] else -miss for rule in RULES}
                for gname, gset in GROUPS:
                    if u not in gset: continue
                    for rule in RULES:
                        key = (gname, h, X, S, miss, rule)
                        V[key].add(val[rule], m); S_[key] += 1; F[key] += ok[rule]; P[key].add(val[rule] - val['today'], m)
                        if ok[rule] and not ok['today'] and miss == MISS: NETF[(gname, h, X, S, rule)].add(fillv, m)
print(f'{len(W)} rows, {len(elig)} eligible leads ({kk} a third), {len(kept)} kept; skipped {dict(skipped)}; {time.time() - t0:.0f}s', file=sys.stderr)

f4 = lambda x: 'n/a' if x is None else f'{x:+.4f}'
pm_ = lambda t: 'n/a' if t[0] is None else f'{t[0]:+.4f} ± {t[1]:.4f}' if t[1] is not None else f'{t[0]:+.4f}'
out = {'rows': len(W), 'eligible': len(elig), 'kept': len(kept), 'skipped': dict(skipped), 'cells': {}}
M = ['# 22 — N2: an allowance wider than today\'s on the on-chain position check, with the bids as built', '',
     'DECLARATION.md N2 (written after N\'s tables, before this ran). N\'s rules under M\'s cost model: a fill earns S × the flip per SOL at its position (study tips added back, on the line '
     'through the row\'s 1 and 2 SOL fills) minus our bid (the cheap copy 0.0029 SOL when no rival bought in the slot, else the Jito copy 0.287 × S × the lead third\'s edge, capped) minus '
     '0.0015; a send that does not fill costs 0.0018 or 0.0046. Hot lane-W triggers the bot acts on; thirds and the kept group from the first half; SE clustered by coin; "gain over today" '
     'is paired per row. Replay figures: the optimistic reading; the live test is the measure.', '']
verdicts = []
for gname, gset in GROUPS:
    M += [f'## {gname} ({len(gset)} leads)', '',
          '| rule | half | X | size | sends | fill share | net per send, miss 0.0018 | gain over today (0.0018) | gain over today (0.0046) | net per fill it adds, SOL | net per SOL filled |', '|---|---|---|---|---|---|---|---|---|---|---|']
    for rule in RULES:
        for h in (1, 2):
            for X in XS:
                for S in SIZES:
                    k1 = (gname, h, X, S, MISS, rule); k2 = (gname, h, X, S, MISS_CAP, rule)
                    v = V[k1].res(); g1 = P[k1].res(); g2 = P[k2].res(); nf = NETF[(gname, h, X, S, rule)].res(); fs = F[k1] / S_[k1] if S_[k1] else 0
                    nps = v[0] / (fs * S) if (v[0] is not None and fs) else None
                    out['cells'][f'{gname}|{rule}|half{h}|X={X}|S={S}'] = {'sends': v[2], 'fill_share': fs, 'ev': v[0], 'se': v[1], 'gain_0018': g1[:2], 'gain_0046': g2[:2], 'added_fills': nf[2], 'added_net_per_fill': nf[0], 'net_per_sol_filled': nps}
                    M.append(f"| {rule} | {'first' if h == 1 else 'second'} | {X} | {S:g} | {v[2]:,} | {fs:.2f} | {pm_(v)} | {'—' if rule == 'today' else pm_(g1)} | {'—' if rule == 'today' else pm_(g2)} | "
                             f"{'—' if not nf[2] else pm_(nf) + f' (n {nf[2]})'} | {f4(nps)} |")
    best = max(CAND, key=lambda rule: V[(gname, 1, 113, 0.75, MISS, rule)].res()[0] or -9)
    tests = [(X, miss, P[(gname, 2, X, 0.75, miss, best)].res()) for X in XS for miss in (MISS, MISS_CAP)]
    ok = all(t[0] is not None and t[1] is not None and t[0] - 2 * t[1] > 0 for _, _, t in tests)
    line = (f"**Declared test, {gname}:** the first half names \"{best}\"; second half at 0.75 SOL, gain per send over today: "
            + '; '.join(f'{pm_(t)} at {X} (miss {miss})' for X, miss, t in tests) + f" — **{'passes' if ok else 'does not pass'}**.")
    M += ['', line, '']; verdicts.append(line); out['cells'][f'{gname}|declared_test'] = {'named': best, 'passes': ok, 'tests': [(X, miss, t[0], t[1]) for X, miss, t in tests]}
open(os.path.join(D, 'RESULT_allowance_ahead_bids.md'), 'w').write('\n'.join(M) + '\n')
json.dump(out, open(os.path.join(D, 'allowance_ahead_bids.json'), 'w'), indent=1)
print('\n'.join(verdicts))
