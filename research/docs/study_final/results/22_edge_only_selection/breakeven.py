#!/usr/bin/env python3
"""22, addendum H: the least position size that does not lose to fixed fees. Arithmetic on the study's rows; see
DECLARATION.md. One pass, stdlib only; conventions as select.py (run 4)."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
F_ROUND, M_MISS, STUDY_TIPS, BAR = 0.0044, 0.0018, 0.00211, 0.081
XS = [113, 175]; SIZES = [0.05, 0.1, 0.15, 0.25, 0.5, 1.0]
t0 = time.time(); W = []; A0 = []; C = []
for line in gzip.open(SRC, 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    sim = r.get('sim') or {}; half = 1 if s < MED else 2
    def e(arm): 
        v = [((sim.get(z) or {}).get('1') or {}).get(arm) for z in ('1', '2', '3')]
        return v if None not in v else None
    if r.get('lane') == 'C':
        if r.get('creator_class') == 'good' and e('hold5'): C.append((half, r['m'], e('hold5')))
        continue
    if r.get('lane') != 'W' or not r.get('hot'): continue
    age = r.get('age'); cs = r.get('curve_sol')
    if age is None or age > 300 or (cs is not None and cs > 60): continue
    riv = sorted(b[0] for b in (r.get('after_buys0') or []) if not b[3])
    if age == 0:
        if e('hold5') and e('flip'): A0.append((half, r['m'], riv[0] if riv else None, e('flip'), e('hold5')))
    elif e('flip'):
        W.append((r['lead_u'], half, r['m'], riv[0] if riv else None, len(riv), e('flip')))
# thirds and the first-half score, as select.py
L = collections.defaultdict(lambda: [0, 0, 0, 0.0])
for u, h, m, g1, nr, ef in W:
    d = L[u]
    if h == 1:
        d[0] += 1; d[1] += (nr >= 2); d[3] += (ef[0] - 0.0023) if (g1 is None or g1 >= 113) else -M_MISS
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'least contested third' for u in elig[:kk]}; terc.update({u: 'middle third' for u in elig[kk:2 * kk]}); terc.update({u: 'most contested third' for u in elig[2 * kk:]})
by_score = sorted(elig, key=lambda u: (-L[u][3] / L[u][0], u)); top = set(by_score[:kk]); pos = {u for u in elig if L[u][3] > 0}
def mean_cl(pairs):                       # pairs: (coin, vector of three sizes) -> means and coin-clustered SE of size 1
    n = len(pairs)
    if not n: return None
    m = [sum(p[1][i] for p in pairs) / n for i in range(3)]
    by = collections.defaultdict(lambda: [0.0, 0])
    for c, v in pairs: by[c][0] += v[0]; by[c][1] += 1
    G = len(by); se = math.sqrt(sum((x - m[0] * k) ** 2 for x, k in by.values()) / (n * n) * G / (G - 1)) if G > 1 else None
    return m, se, n
def curve(m):                             # g(S) gross of every fixed cost, linear below 1 SOL through the 1 and 2 SOL points
    g1, g2 = m[0] + STUDY_TIPS, m[1] + STUDY_TIPS / 2; k = max(0.0, g1 - g2); g0 = g1 + k
    return g0, k
def solve(g0, k, cost, target=0.0):       # least S with S*(g0 - k*S - target) = cost
    a, b = k, g0 - target
    if b <= 0: return None
    if a < 1e-12: return cost / b
    disc = b * b - 4 * a * cost
    return None if disc < 0 else (b - math.sqrt(disc)) / (2 * a)
def fmt(x, d=3): return 'none' if x is None else f'{x:.{d}f}'
rows = []; M = ['# 22 — addendum H: the least position size that does not lose to fixed fees', '',
     f'Arithmetic (DECLARATION.md, H). Fixed costs: {F_ROUND} SOL per round trip that lands, {M_MISS} SOL per copy that lands and reverts (the trial\'s measured figures at today\'s bids). '
     'The edge is the study\'s, per SOL, with pump\'s 1.25% a side inside and the study\'s own tips taken back out; it is extended below 1 SOL on the line through the 1 and 2 SOL figures (our own price impact shrinks with size). '
     'Wallet groups: hot leads, coin age 1–300, second half, thirds and the score from the first half (run 4). SE (clustered by coin) is given for the 1 SOL edge.', '',
     '## 1. If every send filled at position 1 ("landed as we should")', '',
     '| group | fills | edge per SOL at 1 SOL (study tips inside) | edge before any fixed cost, at small size | **break-even size, SOL** | net per SOL at 0.05 / 0.10 / 0.15 / 0.25 / 0.5 / 1 SOL | size that reaches the bar (+0.081 net) |', '|---|---|---|---|---|---|---|']
def line1(name, pairs):
    r = mean_cl(pairs)
    if not r: return
    m, se, n = r; g0, k = curve(m); be = solve(g0, k, F_ROUND); bar = solve(g0, k, F_ROUND, BAR)
    nets = ' / '.join(f'{(g0 - k * S) - F_ROUND / S:+.3f}' for S in SIZES)
    rows.append({'part': 1, 'group': name, 'n': n, 'edge_1sol': m[0], 'se': se, 'g0': g0, 'impact_per_sol': k, 'break_even': be, 'bar_size': bar})
    M.append(f'| {name} | {n:,} | {m[0]:+.4f} ± {se:.4f} | {g0:+.4f} | **{fmt(be)}** | {nets} | {fmt(bar, 2)} |')
W2 = [w for w in W if w[1] == 2]
line1('every hot wallet (all triggers, both halves)', [(w[2], w[5]) for w in W])
for t in ('most contested third', 'middle third', 'least contested third'):
    line1(t, [(w[2], w[5]) for w in W2 if terc.get(w[0]) == t])
line1('top third of leads by the arrival score', [(w[2], w[5]) for w in W2 if w[0] in top])
line1('leads with a score above zero (what the gate keeps)', [(w[2], w[5]) for w in W2 if w[0] in pos])
line1('creators, class good, hold 5 slots (lane C, both halves)', [(c[1], c[2]) for c in C])
line1('exploratory: hot wallet buys in the creation slot, flip', [(a[1], a[3]) for a in A0])
line1('exploratory: hot wallet buys in the creation slot, hold 5', [(a[1], a[4]) for a in A0])
M += ['', '## 2. With the misses: a copy that finds a stranger ahead reverts and still pays', '',
      'A send fills only when no stranger is ahead at our arrival (X transactions behind the lead: 113 = the bar\'s, 175 = the trial\'s). Each fill carries its own round trip and the reverted copies sent for it.', '',
      '| group | X | fill share | fixed cost carried by one fill, SOL | the fills\' edge before fixed cost | **break-even size, SOL** | net per SOL filled at 0.05 / 0.10 / 0.15 / 0.25 / 0.5 / 1 SOL | SOL per 100 sends at 0.05 | size that reaches the bar |', '|---|---|---|---|---|---|---|---|---|']
def line2(name, trig, X):                 # trig: (coin, first stranger gap or None, vector)
    n = len(trig)
    if not n: return
    fills = [(c, v) for c, g1, v in trig if g1 is None or g1 >= X]; f = len(fills) / n
    if not fills: return
    m, se, nf = mean_cl(fills); g0, k = curve(m); cost = F_ROUND + (1 - f) / f * M_MISS
    be = solve(g0, k, cost); bar = solve(g0, k, cost, BAR)
    nets = ' / '.join(f'{(g0 - k * S) - cost / S:+.3f}' for S in SIZES)
    per100 = 100 * (f * (0.05 * (g0 - k * 0.05) - F_ROUND) - (1 - f) * M_MISS)
    rows.append({'part': 2, 'group': name, 'X': X, 'n': n, 'fill_share': f, 'cost_per_fill': cost, 'g0': g0, 'break_even': be, 'bar_size': bar, 'sol_per_100_sends_at_0.05': per100})
    M.append(f'| {name} | {X} | {f:.2f} | {cost:.4f} | {g0:+.4f} | **{fmt(be)}** | {nets} | {per100:+.3f} | {fmt(bar, 2)} |')
for X in XS:
    line2('top third of leads by the arrival score', [(w[2], w[3], w[5]) for w in W2 if w[0] in top], X)
    line2('leads with a score above zero (what the gate keeps)', [(w[2], w[3], w[5]) for w in W2 if w[0] in pos], X)
    line2('every eligible hot lead', [(w[2], w[3], w[5]) for w in W2 if w[0] in terc], X)
    for t in ('most contested third', 'middle third', 'least contested third'):
        line2(t, [(w[2], w[3], w[5]) for w in W2 if terc.get(w[0]) == t], X)
    line2('exploratory: hot wallet buys in the creation slot, hold 5', [(a[1], a[2], a[4]) for a in A0], X)
M += ['', '## 3. The same at other fill shares (for when the box has measured ours)', '',
      'Fills valued as the top third\'s fills at arrival 113; only the fill share changes.', '', '| fill share | fixed cost carried by one fill | break-even size, SOL | net per SOL filled at 0.05 / 0.10 / 0.25 / 0.5 / 1 SOL |', '|---|---|---|---|']
tt = [(w[2], w[5]) for w in W2 if w[0] in top and (w[3] is None or w[3] >= 113)]
if tt:
    m, se, nf = mean_cl(tt); g0, k = curve(m)
    for f in (1.0, 0.75, 0.5, 0.36, 0.24, 0.13, 0.10, 0.07):
        cost = F_ROUND + (1 - f) / f * M_MISS; be = solve(g0, k, cost)
        nets = ' / '.join(f'{(g0 - k * S) - cost / S:+.3f}' for S in (0.05, 0.1, 0.25, 0.5, 1.0))
        rows.append({'part': 3, 'fill_share': f, 'cost_per_fill': cost, 'break_even': be})
        M.append(f'| {f:.2f} | {cost:.4f} | {fmt(be)} | {nets} |')
json.dump(rows, open(os.path.join(D, 'breakeven.json'), 'w'), indent=1)
open(os.path.join(D, 'RESULT_breakeven_tables.md'), 'w').write('\n'.join(M) + '\n')
print(f'W {len(W)} A0 {len(A0)} C {len(C)} leads {len(elig)} done in {time.time()-t0:.0f}s', file=sys.stderr)
