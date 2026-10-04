#!/usr/bin/env python3
"""22, addendum I: hot wallet buys outside the engine's coin-age window, by half. Descriptive. Conventions as select.py."""
import gzip, json, os, collections, math
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
C_MISS, C_FILL = 0.0018, 0.0023; XS = [0, 113, 175]
A = collections.defaultdict(lambda: collections.defaultdict(lambda: [0.0, 0])); N = collections.Counter(); Fl = collections.Counter(); leads = collections.defaultdict(set)
for line in gzip.open(os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz'), 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if r.get('lane') != 'W' or not r.get('hot') or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    age = r.get('age'); cs = r.get('curve_sol')
    if cs is not None and cs > 60: continue
    b = 'unknown age' if age is None else 'age 1-300 (the window)' if 1 <= age <= 300 else 'age 301-3000' if 300 < age <= 3000 else None
    if b is None: continue
    e1 = (((r.get('sim') or {}).get('1') or {}).get('1') or {}).get('flip')
    if e1 is None: continue
    riv = [x[0] for x in (r.get('after_buys0') or []) if not x[3]]; g1 = min(riv) if riv else None
    for h in ('first' if s < MED else 'second', 'both'):
        N[(b, h)] += 1; leads[(b, h)].add(r['lead_u'])
        for X in XS:
            ok = X == 0 or g1 is None or g1 >= X
            a = A[(b, h, X)][r['m']]; a[0] += (e1 - (C_FILL if X else 0.0)) if ok else -C_MISS; a[1] += 1; Fl[(b, h, X)] += ok
def res(by):
    n = sum(v[1] for v in by.values()); G = len(by); m = sum(v[0] for v in by.values()) / n
    return m, math.sqrt(sum((v[0] - m * v[1]) ** 2 for v in by.values()) / (n * n) * G / (G - 1))
M = ['# 22 — addendum I: hot wallet buys on coins outside the 1–300 slot window', '',
     'Descriptive (DECLARATION.md, I). Hot lane-W rows, curve ≤ 60 SOL, flip, 1 SOL, SE clustered by coin. Arrival columns: position-1 guard, a refused send costs 0.0018, a fill 0.0023 beyond the study\'s tips.', '',
     '| coins | half | triggers | leads | position 1, no delay | arrival 113: fill share / per send / net per SOL filled | arrival 175: fill share / per send / net per SOL filled |', '|---|---|---|---|---|---|---|']
for b in ('age 1-300 (the window)', 'age 301-3000', 'unknown age'):
    for h in ('first', 'second', 'both'):
        n = N[(b, h)]
        if not n: continue
        m0, s0 = res(A[(b, h, 0)]); cells = []
        for X in (113, 175):
            m, se = res(A[(b, h, X)]); f = Fl[(b, h, X)] / n
            cells.append(f'{f:.2f} / {m:+.4f} ± {se:.4f} / {m / f:+.3f}')
        M.append(f'| {b} | {h} | {n:,} | {len(leads[(b, h)]):,} | {m0:+.4f} ± {s0:.4f} | {cells[0]} | {cells[1]} |')
open(os.path.join(D, 'RESULT_older_coins.md'), 'w').write('\n'.join(M) + '\n'); print('\n'.join(M))
