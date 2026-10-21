#!/usr/bin/env python3
"""22, addendum N: an allowance wider than today's on the on-chain position check.  Declared in DECLARATION.md (N)
before running.  Run 4's population, thirds, kept group and costs as by_third_with_bids.py computes them.  Stdlib only,
one pass over 00_data_layer/rows_vec.jsonl.gz."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
C_MISS, C_FILL_EXTRA = 0.0018, 0.0023
XS = [113, 175]
AS = [0.25, 0.5, 1.0, 2.0, 3.0, 5.0]
RULES = ['today'] + [f'A={a:g}' for a in AS] + ['ideal: no stranger ahead', 'at most one stranger ahead']
t0 = time.time(); W = []
for line in gzip.open(os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz'), 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if r.get('lane') != 'W' or not r.get('hot') or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    age = r.get('age'); cs = r.get('curve_sol')
    if age is None or age < 1 or age > 300 or (cs is not None and cs > 60): continue
    sim1 = (r.get('sim') or {}).get('1') or {}
    flips = {p: (sim1.get(p) or {}).get('flip') for p in ('1', '2', '3', '4', 'late')}
    if flips['1'] is None: continue
    pos0 = (r.get('positions') or {}).get('0') or {}
    ab = sorted(r.get('after_buys0') or [], key=lambda b: b[0])
    W.append((r['lead_u'], 1 if s < MED else 2, r['m'], ab, flips, pos0.get('vs'), pos0.get('vt')))
# thirds and the kept group, exactly as by_third_with_bids.py (run 4's groups)
L = collections.defaultdict(lambda: [0, 0, 0, 0.0])
for u, h, m, ab, flips, vs0, vt0 in W:
    d = L[u]; riv = [b[0] for b in ab if not b[3]]
    if h == 1:
        d[0] += 1; d[1] += (len(riv) >= 2); d[3] += (flips['1'] - C_FILL_EXTRA) if (not riv or riv[0] >= 113) else -C_MISS
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
kept = {u for u in elig if L[u][3] > 0}
GROUPS = [('most contested third', {u for u in elig if terc[u] == 'high'}), ('middle third', {u for u in elig if terc[u] == 'mid'}),
          ('least contested third', {u for u in elig if terc[u] == 'low'}), ('the leads the scorer keeps', kept), ('every eligible hot lead', set(elig))]


class Acc:
    """mean and CR1-by-coin standard error"""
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


V = collections.defaultdict(Acc); P = collections.defaultdict(Acc); F = collections.Counter(); S = collections.Counter()
E = collections.defaultdict(Acc)        # the flip per SOL of the fills a rule adds over today's
skipped = collections.Counter()
for u, h, m, ab, flips, vs0, vt0 in W:
    if u not in terc: continue
    if not vs0 or not vt0: skipped['no state behind the lead'] += 1; continue
    for X in XS:
        ahead = [b for b in ab if b[0] < X]
        if ahead and (len(ahead[-1]) < 6 or not ahead[-1][4]): skipped['no state at our arrival'] += 1; continue
        j = sum(1 for b in ahead if not b[3])
        e = flips[str(j + 1)] if j + 1 <= 4 else flips['late']
        if e is None: e = flips['late']
        if e is None: skipped['no simulation at that position'] += 1; continue
        sol_ahead = ((ahead[-1][4] if ahead else vs0) - vs0) / 1e9
        ok = {'today': sol_ahead <= vs0 * 25 / 20_000 / 1e9 + 1e-6, 'ideal: no stranger ahead': j == 0, 'at most one stranger ahead': j <= 1}
        for a in AS: ok[f'A={a:g}'] = sol_ahead <= a
        val = {rule: (e - C_FILL_EXTRA) if ok[rule] else -C_MISS for rule in RULES}
        for gname, gset in GROUPS:
            if u not in gset: continue
            for rule in RULES:
                k = (gname, h, X, rule)
                V[k].add(val[rule], m); S[k] += 1; F[k] += ok[rule]
                P[k].add(val[rule] - val['today'], m)
                if ok[rule] and not ok['today']: E[k].add(e, m)
print(f'{len(W)} rows, {len(elig)} eligible leads ({kk} a third), {len(kept)} kept; skipped {dict(skipped)}; {time.time() - t0:.0f}s', file=sys.stderr)

f4 = lambda x: 'n/a' if x is None else f'{x:+.4f}'
out = {'rows': len(W), 'eligible': len(elig), 'third': kk, 'kept': len(kept), 'skipped': dict(skipped), 'cells': {}}
M = ['# 22 — N: an allowance wider than today\'s on the on-chain position check', '',
     'DECLARATION.md N (written before this ran). Hot lane-W triggers the bot acts on; thirds and the kept group from the first half (run 4, as `by_third_with_bids.py`); '
     'the flip, 1 SOL; a refused send 0.0018 SOL, a fill 0.0023 beyond the study\'s tips; SE clustered by coin. A rule fills iff the SOL that entered the curve between the lead\'s buy '
     'and our arrival (113 = the bar\'s, 175 = the trial\'s) is at most A; "today" = virtual SOL × 25 / 20,000 (about 0.05 SOL). A fill is valued at the row\'s own simulation at position '
     '(strangers ahead + 1). "Gain over today" is paired per row. Replay figures: the optimistic reading; the live test is the measure.', '']
verdicts = []
for gname, gset in GROUPS:
    M += [f'## {gname} ({len(gset)} leads)', '',
          '| rule | half | X | sends | fill share | net per send | gain over today, per send | flip per SOL of the fills it adds |', '|---|---|---|---|---|---|---|---|']
    for rule in RULES:
        for h in (1, 2):
            for X in XS:
                k = (gname, h, X, rule); m, se, n = V[k].res(); pm, pse, _ = P[k].res(); em, ese, en = E[k].res()
                fs = F[k] / S[k] if S[k] else 0
                out['cells'][f'{gname}|{rule}|half{h}|X={X}'] = {'sends': n, 'fill_share': fs, 'ev': m, 'se': se, 'gain': pm, 'gain_se': pse, 'added_fills': en, 'added_flip': em, 'added_flip_se': ese}
                gain = '—' if rule == 'today' else f'{f4(pm)} ± {pse:.4f}' if pse is not None else f4(pm)
                added = '—' if not en else f'{f4(em)} ± {ese:.4f} (n {en})' if ese is not None else f'{f4(em)} (n {en})'
                M.append(f"| {rule} | {'first' if h == 1 else 'second'} | {X} | {n:,} | {fs:.2f} | {f4(m)} ± {se:.4f} | {gain} | {added} |")
    # the declared test: the A with the best first-half net per send at 113, judged on the second half at both arrivals
    best = max((f'A={a:g}' for a in AS), key=lambda rule: V[(gname, 1, 113, rule)].res()[0] or -9)
    t = [P[(gname, 2, X, best)].res() for X in XS]
    ok = all(pm is not None and pse is not None and pm - 2 * pse > 0 for pm, pse, _ in t)
    first_gain = P[(gname, 1, 113, best)].res()
    line = (f"**Declared test, {gname}:** the first half names {best} (gain over today there {f4(first_gain[0])} ± {first_gain[1]:.4f}); second half, gain per send over today: "
            + '; '.join(f'{f4(pm)} ± {pse:.4f} at {X}' for X, (pm, pse, _) in zip(XS, t)) + f" — **{'passes' if ok else 'does not pass'}**.")
    M += ['', line, '']; verdicts.append(line); out['cells'][f'{gname}|declared_test'] = {'named': best, 'second_half': [(pm, pse) for pm, pse, _ in t], 'passes': ok}
open(os.path.join(D, 'RESULT_allowance_ahead.md'), 'w').write('\n'.join(M) + '\n')
json.dump(out, open(os.path.join(D, 'allowance_ahead.json'), 'w'), indent=1)
print('\n'.join(verdicts))
