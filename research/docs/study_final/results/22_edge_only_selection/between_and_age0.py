#!/usr/bin/env python3
"""22, third addendum (DECLARATION.md): F = landing between the lead and its side wallets; G = lane-W triggers in the
creation slot. Descriptive and exploratory. One pass over rows_vec.jsonl.gz, stdlib only. Conventions as select.py."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
DEC = '/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl'
C_MISS, C_FILL_EXTRA = 0.0018, 0.0023
XS = [5, 20, 35, 64, 113, 175]
his = set()
for line in open(DEC):
    r = json.loads(line)
    if r.get('ours') and r.get('kind') == 'buy' and r.get('landed'): his.add((r.get('slot'), r.get('txi')))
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
        ss = sum((v[0] - m * v[1]) ** 2 for v in self.by.values())
        return m, math.sqrt(ss / (n * n) * G / (G - 1)), n
def f(m, se=None):
    if m is None: return 'n/a'
    return f'{m:+.4f}' + (f' ± {se:.4f}' if se is not None else '')
def q(v, p):
    if not v: return None
    v = sorted(v); return v[min(len(v) - 1, int(p * (len(v) - 1) + 0.5))]
t0 = time.time()
N = collections.Counter(); gaps = collections.defaultdict(list)
A = collections.defaultdict(Acc); F_ = collections.Counter(); S_ = collections.Counter()
for line in gzip.open(SRC, 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if r.get('lane') != 'W' or not r.get('hot') or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    age = r.get('age'); cs = r.get('curve_sol')
    if age is None or (cs is not None and cs > 60): continue
    if age == 0: pop = 'age0'
    elif 1 <= age <= 300: pop = 'acting'
    else: continue
    sim1 = (r.get('sim') or {}).get('1') or {}
    p0, p1 = sim1.get('0') or {}, sim1.get('1') or {}
    if p1.get('flip') is None or p0.get('flip') is None: continue
    half = 'first' if s < MED else 'second'; coin = r['m']; lt = r.get('lead_txi') or 0
    ab = sorted(r.get('after_buys0') or [], key=lambda b: b[0])
    aff = [b[0] for b in ab if b[3]]; riv = [b[0] for b in ab if not b[3]]
    for h in (half, 'both'):
        k = (pop, h); N[k + ('rows',)] += 1
        for arm in ('flip', 'hold5', 'hold10'):
            if p0.get(arm) is not None and p1.get(arm) is not None:
                A[k + ('pos0', arm)].add(p0[arm], coin); A[k + ('pos1', arm)].add(p1[arm], coin)
        if aff:
            N[k + ('side',)] += 1; g1 = aff[0]; gaps[k].append(g1)
            N[k + ('side_contig',)] += (g1 == 1)
            for X in XS: N[k + ('side_gap_gt', X)] += (g1 > X)
            N[k + ('stranger_between',)] += any(g < g1 for g in riv)
            tg = [b[0] for b in ab if (s, lt + b[0]) in his]
            if tg:
                N[k + ('target_present',)] += 1; N[k + ('target_between',)] += (min(tg) < g1)
            for arm in ('flip', 'hold5'):
                if p0.get(arm) is not None and p1.get(arm) is not None:
                    A[k + ('side_pos0', arm)].add(p0[arm], coin); A[k + ('side_pos1', arm)].add(p1[arm], coin)
                    A[k + ('side_pos0_minus_pos1', arm)].add(p0[arm] - p1[arm], coin)
        # the arrival curve: position-1 guard (no stranger ahead); value at position 0 when NO buy at all is ahead
        for X in XS:
            j = sum(1 for g in riv if g < X); any_ahead = any(b[0] < X for b in ab)
            for arm in ('flip', 'hold5', 'hold10'):
                e1 = p1.get(arm); e0 = p0.get(arm)
                if e1 is None or e0 is None: continue
                ok = (j == 0)
                A[k + ('conv', arm, X)].add((e1 - C_FILL_EXTRA) if ok else -C_MISS, coin)                       # runs 1-4: always position 1
                A[k + ('between', arm, X)].add(((e1 if any_ahead else e0) - C_FILL_EXTRA) if ok else -C_MISS, coin)  # before the side wallets: position 0
            S_[k + (X,)] += 1; F_[k + (X,)] += (j == 0); N[k + ('first_of_all', X)] += (not any_ahead)
out = {}; M = ['# 22 — third addendum: landing between the lead and its side wallets (F), and creation-slot wallet triggers (G)', '',
     'Descriptive and exploratory (DECLARATION.md, third addendum). Hot lane-W rows, 1 SOL, SE clustered by coin; a refused send costs 0.0018, a fill 0.0023 beyond the study\'s tips. '
     '"acting" = coin age 1–300 slots (what the bot trades); "age0" = the trigger is in the coin\'s creation slot (the engine\'s lane-W rows exclude it). Position 0 = right behind the lead, before its side wallets; position 1 = after the last side buy.', '']
for pop in ('acting', 'age0'):
    M += [f'## Population: {pop}', '']
    M += ['| half | triggers | with a side buy | first side buy at the very next index | first side buy further than 5 / 20 / 35 / 64 / 113 / 175 indexes | its gap p25 / p50 / p75 / p90 | a stranger landed in between | the target present / in between |', '|---|---|---|---|---|---|---|---|']
    for h in ('first', 'second', 'both'):
        k = (pop, h); n = N[k + ('rows',)]; sn = N[k + ('side',)]
        if not n: continue
        g = gaps[k]
        gt = ' / '.join(f"{N[k + ('side_gap_gt', X)] / sn:.2f}" if sn else 'n/a' for X in XS)
        out[f'{pop}|{h}|counts'] = {'rows': n, 'side': sn, 'contig': N[k + ('side_contig',)], 'gap_gt': {X: N[k + ('side_gap_gt', X)] for X in XS},
                                    'gap_q': [q(g, p) for p in (0.25, 0.5, 0.75, 0.9)], 'stranger_between': N[k + ('stranger_between',)],
                                    'target_present': N[k + ('target_present',)], 'target_between': N[k + ('target_between',)]}
        M.append(f"| {h} | {n:,} | {sn:,} ({sn / n:.1%}) | {N[k + ('side_contig',)] / sn:.2f} | {gt} | {q(g, .25)} / {q(g, .5)} / {q(g, .75)} / {q(g, .9)} | {N[k + ('stranger_between',)] / sn:.2f} | {N[k + ('target_present',)]} / {N[k + ('target_between',)]} |" if sn else f'| {h} | {n:,} | 0 | | | | | |')
    M += ['', '| half | position 0, every trigger: flip / hold5 / hold10 | position 1, every trigger: flip / hold5 / hold10 | triggers with a side buy: position 0 flip / position 1 flip / difference | same, hold5 |', '|---|---|---|---|---|']
    for h in ('first', 'second', 'both'):
        k = (pop, h)
        if not N[k + ('rows',)]: continue
        c0 = ' / '.join(f(*A[k + ('pos0', a)].res()[:2]) for a in ('flip', 'hold5', 'hold10'))
        c1 = ' / '.join(f(*A[k + ('pos1', a)].res()[:2]) for a in ('flip', 'hold5', 'hold10'))
        cells = []
        for a in ('flip', 'hold5'):
            x0 = A[k + ('side_pos0', a)].res(); x1 = A[k + ('side_pos1', a)].res(); d = A[k + ('side_pos0_minus_pos1', a)].res()
            out[f'{pop}|{h}|side|{a}'] = {'pos0': x0, 'pos1': x1, 'diff': d}
            cells.append(f'{f(x0[0], x0[1])} / {f(x1[0], x1[1])} / {f(d[0], d[1])} (n {d[2]:,})')
        for a in ('flip', 'hold5', 'hold10'):
            out[f'{pop}|{h}|all|{a}'] = {'pos0': A[k + ('pos0', a)].res(), 'pos1': A[k + ('pos1', a)].res()}
        M.append(f'| {h} | {c0} | {c1} | {cells[0]} | {cells[1]} |')
    M += ['', 'Arrival curve, position-1 guard and costs. "as runs 1–4" values every fill at position 1; "between" values a copy that arrives before every other buy (side wallets included) at position 0.', '',
          '| half | X | fill share | first of all (nothing ahead) | flip: as runs 1–4 EV per send / net per SOL filled | flip: between | hold5: as runs 1–4 | hold5: between | hold10: between |', '|---|---|---|---|---|---|---|---|---|']
    for h in ('first', 'second', 'both'):
        k = (pop, h)
        if not N[k + ('rows',)]: continue
        for X in XS:
            fs = F_[k + (X,)] / S_[k + (X,)] if S_[k + (X,)] else 0; fa = N[k + ('first_of_all', X)] / S_[k + (X,)] if S_[k + (X,)] else 0
            cells = []
            for kind, arm in (('conv', 'flip'), ('between', 'flip'), ('conv', 'hold5'), ('between', 'hold5'), ('between', 'hold10')):
                m, se, n = A[k + (kind, arm, X)].res(); net = m / fs if (m is not None and fs) else None
                out[f'{pop}|{h}|{kind}|{arm}|X={X}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': net}
                cells.append(f'{f(m, se)} / {f(net)}')
            M.append(f'| {h} | {X} | {fs:.2f} | {fa:.2f} | ' + ' | '.join(cells) + ' |')
    M.append('')
json.dump(out, open(os.path.join(D, 'between_and_age0.json'), 'w'), indent=1, default=lambda o: None)
open(os.path.join(D, 'RESULT_between_and_age0_tables.md'), 'w').write('\n'.join(M) + '\n')
print(f'done in {time.time()-t0:.0f}s', file=sys.stderr)
