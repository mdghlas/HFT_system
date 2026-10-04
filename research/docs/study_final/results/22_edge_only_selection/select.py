#!/usr/bin/env python3
"""22 — edge-only selection. The hypotheses, populations, costs and decision rules are in DECLARATION.md, written before
this script was run; nothing here chooses a threshold. Two passes over 00_data_layer/rows_vec.jsonl.gz, stdlib only,
streaming (a few MB of state). Conventions are 21f's (21_placement_levers/arrival_by_tercile.py): contention thirds from
the FIRST half with the target's landed buys removed; in every outcome the target counts as a rival; at arrival X the
fill's value is the row's own simulation at position (strangers ahead + 1); a refused send costs C_MISS, a fill pays
C_FILL_EXTRA beyond the study's tips."""
import gzip, json, os, sys, collections, math, time, statistics

D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
DEC = '/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl'
C_MISS, C_FILL_EXTRA = 0.0018, 0.0023
XS = [0, 35, 64, 113, 175]
ARMS = ['flip', 'hold5', 'hold10', 'trail', 'ladder', 'flow', 'flowx', 'harvest_a50']
SLIP = 0.0025                      # the engine's buy_slippage_bps (25)
SNET = int(1e9 / 1.0125)           # 1 SOL after pump's fee, as the study's fill
SIDE_CAP = 5.0                     # the engine's side_cap_lamports (5 SOL)
POPS = ('hot', 'nonhot')

his = set()
for line in open(DEC):
    r = json.loads(line)
    if r.get('ours') and r.get('kind') == 'buy' and r.get('landed'):
        his.add((r.get('slot'), r.get('txi')))


def rows():
    with gzip.open(SRC, 'rt') as f:
        for line in f:
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                continue
            s = r.get('s') or 0
            if r.get('lane') != 'W' or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED:
                continue
            # run 3 (DECLARATION.md, "Correction"): the population the bot acts on — the engine's lane-W rows take a coin
            # of age 1..300 slots (unknown age is skipped) on a curve of at most 60 SOL
            age = r.get('age'); cs = r.get('curve_sol')
            if age is None or age < 1 or age > 300 or (cs is not None and cs > 60):
                continue
            yield r, s, ('hot' if r.get('hot') else 'nonhot')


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
        ss = sum((v[0] - m * v[1]) ** 2 for v in self.by.values())
        return m, math.sqrt(ss / (n * n) * G / (G - 1)), n


def tokens(vs, vt, s):
    return vt - (vs * vt) // (vs + s) - 1


def spearman(xs, ys):
    def rank(v):
        o = sorted(range(len(v)), key=lambda i: v[i]); rk = [0.0] * len(v); i = 0
        while i < len(o):
            j = i
            while j + 1 < len(o) and v[o[j + 1]] == v[o[i]]: j += 1
            for k in range(i, j + 1): rk[o[k]] = (i + j) / 2 + 1
            i = j + 1
        return rk
    if len(xs) < 3: return None
    a, b = rank(xs), rank(ys); ma, mb = sum(a) / len(a), sum(b) / len(b)
    num = sum((x - ma) * (y - mb) for x, y in zip(a, b))
    den = math.sqrt(sum((x - ma) ** 2 for x in a) * sum((y - mb) ** 2 for y in b))
    return num / den if den else None


t0 = time.time()
# ---------------------------------------------------------------- pass 1: the leads, from the first half only
L = collections.defaultdict(lambda: {'n1': 0, 'ge2': 0, 'n2': 0, 'side': [], 'side1': 0, 'side2': 0,
                                     'e_sum': 0.0, 'e_n': 0, 'ev_sum': 0.0, 'ev_n': 0, 'ev5_sum': 0.0, 'ev5_n': 0})
for r, s, pop in rows():
    k = (pop, r['lead_u']); d = L[k]
    ab = r.get('after_buys0') or []
    has_side = any(b[3] for b in ab)
    if s > MED:
        d['n2'] += 1; d['side2'] += has_side
        continue
    lt = r.get('lead_txi') or 0
    rex = [b for b in ab if not b[3] and (s, lt + b[0]) not in his]
    d['n1'] += 1; d['ge2'] += (len(rex) >= 2); d['side1'] += has_side
    d['side'].append(sum(b[2] for b in ab if b[3]))
    sim1 = (r.get('sim') or {}).get('1') or {}
    e1 = (sim1.get('1') or {}).get('flip')
    if e1 is not None:
        d['e_sum'] += e1; d['e_n'] += 1
        j = sum(1 for b in ab if not b[3] and b[0] < 113)
        d['ev_sum'] += (e1 - C_FILL_EXTRA) if j == 0 else -C_MISS; d['ev_n'] += 1
        e5 = (sim1.get('1') or {}).get('hold5')
        if e5 is not None:
            d['ev5_sum'] += (e5 - C_FILL_EXTRA) if j == 0 else -C_MISS; d['ev5_n'] += 1
print(f'pass 1: {len(L)} (pop, lead) keys, {time.time()-t0:.0f}s', file=sys.stderr)

terc, side_p50, score, groups, lead_meta = {}, {}, {}, {}, {}
for pop in POPS:
    elig = sorted([k for k, d in L.items() if k[0] == pop and d['n1'] >= 10 and d['n2'] >= 5],
                  key=lambda k: (L[k]['ge2'] / L[k]['n1'], k[1]))
    kk = len(elig) // 3
    for u in elig[:kk]: terc[u] = 'low'
    for u in elig[kk:2 * kk]: terc[u] = 'mid'
    for u in elig[2 * kk:]: terc[u] = 'high'
    bounds = [L[elig[kk - 1]]['ge2'] / L[elig[kk - 1]]['n1'], L[elig[2 * kk - 1]]['ge2'] / L[elig[2 * kk - 1]]['n1']] if kk else [None, None]
    lead_meta[pop] = {'eligible': len(elig), 'third': kk, 'bounds': bounds}
    for u in elig:
        d = L[u]
        side_p50[u] = min(statistics.median(d['side']) if d['side'] else 0.0, SIDE_CAP)
        cont = d['ge2'] / d['n1']; edge = d['e_sum'] / d['e_n'] if d['e_n'] else 0.0
        ev_flip = d['ev_sum'] / d['ev_n'] if d['ev_n'] else -C_MISS
        ev_h5 = d['ev5_sum'] / d['ev5_n'] if d['ev5_n'] else -C_MISS
        score[u] = {'edge': edge, 'contention': cont, 'edge_x_contention': edge * cont, 'ev113': ev_flip,
                    'ev113x': ev_h5 if terc[u] == 'low' else ev_flip}     # E2: the exit B assigns to the lead's third
    groups[(pop, 'ev113', 'positive')] = set(u for u in elig if score[u]['ev113'] > 0)          # E5 (run 4): flip for every lead
    groups[(pop, 'ev113', 'nonpositive')] = set(u for u in elig if score[u]['ev113'] <= 0)
    groups[(pop, 'ev113x', 'positive')] = set(u for u in elig if score[u]['ev113x'] > 0)
    groups[(pop, 'ev113x', 'nonpositive')] = set(u for u in elig if score[u]['ev113x'] <= 0)
    for sc in ('edge', 'contention', 'edge_x_contention', 'ev113', 'ev113x'):
        o = sorted(elig, key=lambda u: (-score[u][sc], u[1]))
        groups[(pop, sc, 'top_third')] = set(o[:len(o) // 3]); groups[(pop, sc, 'top_half')] = set(o[:len(o) // 2])
    groups[(pop, 'all', 'all')] = set(elig)
print(json.dumps(lead_meta), file=sys.stderr)

# ---------------------------------------------------------------- pass 2: every figure
A_riv = collections.defaultdict(Acc)            # (pop, half, rivals bucket, arm) -> position-1 edge
B0 = collections.defaultdict(Acc)               # (pop, half, tercile, arm) -> raw position-1 edge
B = collections.defaultdict(Acc); Bf = collections.Counter(); Bs = collections.Counter()   # (pop, half, terc, arm, X)
C2 = collections.defaultdict(Acc)               # (pop, half, tercile, side|noside)
C3 = collections.defaultdict(Acc); C3f = collections.Counter(); C3s = collections.Counter()  # (pop, terc, X, rule) 2nd half
C3d = collections.defaultdict(Acc)              # (pop, terc, X, side_only|stranger) edge of fills SIDE admits, TIGHT refuses
Dv = collections.defaultdict(Acc); Df = collections.Counter(); Ds = collections.Counter()    # (pop, score, group, X) 2nd half
lead2 = collections.defaultdict(lambda: [0.0, 0])  # (pop, lead) -> second-half EV113 sum, n
C3p = collections.defaultdict(Acc)              # E1: (pop, terc, X) paired SIDE - TIGHT per row
P5 = collections.defaultdict(Acc)               # E3: (pop, half, terc, X) hold5 - flip on position-1 fills
Dx = collections.defaultdict(Acc); Dxf = collections.Counter(); Dxs = collections.Counter()  # E2: assigned exits
nrows = collections.Counter()
for r, s, pop in rows():
    u = (pop, r['lead_u']); t = terc.get(u)
    if t is None: continue
    half = 'first' if s < MED else 'second'
    sim1 = (r.get('sim') or {}).get('1') or {}
    p1 = sim1.get('1') or {}
    if p1.get('flip') is None: continue
    coin = r['m']; nrows[(pop, half)] += 1
    ab = sorted(r.get('after_buys0') or [], key=lambda b: b[0])
    riv = [b[0] for b in ab if not b[3]]
    nb = len(riv); bucket = '0' if nb == 0 else '1' if nb == 1 else '2-3' if nb <= 3 else '4+'
    has_side = any(b[3] for b in ab)
    for arm in ('flip', 'hold5', 'hold10'):
        e = p1.get(arm)
        if e is not None: A_riv[(pop, half, bucket, arm)].add(e, coin)
    C2[(pop, half, t, 'side' if has_side else 'noside')].add(p1['flip'], coin)
    js = [sum(1 for g in riv if g < X) for X in XS]
    if p1.get('hold5') is not None:
        for X, j in zip(XS, js):
            if j == 0 and X in (113, 175): P5[(pop, half, t, X)].add(p1['hold5'] - p1['flip'], coin)
    for arm in ARMS:
        e = p1.get(arm)
        if e is None: continue
        B0[(pop, half, t, arm)].add(e, coin)
        for X, j in zip(XS, js):
            B[(pop, half, t, arm, X)].add((e - C_FILL_EXTRA) if j == 0 else -C_MISS, coin)
            Bs[(pop, half, t, arm, X)] += 1; Bf[(pop, half, t, arm, X)] += (j == 0)
    if half != 'second': continue
    pos0 = (r.get('positions') or {}).get('0') or {}
    vs0, vt0 = pos0.get('vs'), pos0.get('vt')
    for X in XS[1:]:
        ahead = [b for b in ab if b[0] < X]
        j = sum(1 for b in ahead if not b[3])
        pos = str(j + 1) if j + 1 <= 4 else 'late'
        e = (sim1.get(pos) or {}).get('flip')
        if e is None: e = (sim1.get('late') or {}).get('flip')
        if e is None: continue
        if X in (113, 175):
            v = (e - C_FILL_EXTRA) if j == 0 else -C_MISS
            for (gp, sc, g), members in groups.items():
                if gp == pop and u in members:
                    Dv[(pop, sc, g, X)].add(v, coin); Ds[(pop, sc, g, X)] += 1; Df[(pop, sc, g, X)] += (j == 0)
            if X == 113:
                lead2[u][0] += v; lead2[u][1] += 1
            ex = p1.get('hold5') if t == 'low' else p1.get('flip')
            if ex is not None:
                vx = (ex - C_FILL_EXTRA) if j == 0 else -C_MISS
                for (gp, sc, g), members in groups.items():
                    if gp == pop and sc in ('ev113x', 'ev113', 'all') and u in members:
                        Dx[(pop, sc, g, X)].add(vx, coin); Dxs[(pop, sc, g, X)] += 1; Dxf[(pop, sc, g, X)] += (j == 0)
        if not vs0 or not vt0: continue
        if ahead and len(ahead[-1]) < 6: continue
        rx = (ahead[-1][4], ahead[-1][5]) if ahead else (vs0, vt0)
        if not rx[0] or not rx[1]: continue
        t_x = tokens(rx[0], rx[1], SNET); t_0 = tokens(vs0, vt0, SNET)
        sp = side_p50.get(u, 0.0)
        if sp > 0:
            vs_s = vs0 + int(sp * 1e9); vt_s = (vs0 * vt0) // vs_s; t_ref = tokens(vs_s, vt_s, SNET)
        else:
            t_ref = t_0
        tight_ok = t_x >= t_0 * (1 - SLIP); side_ok = t_x >= t_ref * (1 - SLIP)
        for rule, ok in (('TIGHT', tight_ok), ('SIDE', side_ok), ('P1', j == 0)):
            for g in (t, 'all three'):
                C3[(pop, g, X, rule)].add((e - C_FILL_EXTRA) if ok else -C_MISS, coin)
                C3s[(pop, g, X, rule)] += 1; C3f[(pop, g, X, rule)] += ok
        d_pair = ((e - C_FILL_EXTRA) if side_ok else -C_MISS) - ((e - C_FILL_EXTRA) if tight_ok else -C_MISS)
        for g in (t, 'all three'):
            C3p[(pop, g, X)].add(d_pair, coin)
        if side_ok and not tight_ok:
            for g in (t, 'all three'):
                C3d[(pop, g, X, 'side_only' if j == 0 else 'stranger')].add(e, coin)
print(f'pass 2 done, {time.time()-t0:.0f}s, rows {dict(nrows)}', file=sys.stderr)

# ---------------------------------------------------------------- the report
def f(m, se=None, sign=True):
    if m is None: return 'n/a'
    a = f'{m:+.4f}' if sign else f'{m:.4f}'
    return a + (f' ± {se:.4f}' if se is not None else '')

out = {'lead_meta': lead_meta, 'rows': {f'{k[0]}|{k[1]}': v for k, v in nrows.items()}}
M = ['# 22 — edge-only selection: results (run 3: coin age 1–300 slots, curve ≤ 60 SOL — the population the bot acts on)', '',
     'Declared in `DECLARATION.md` before this ran. Lane W, 1 SOL, SE = CR1 by coin; first half = derive, second half = confirm; '
     f'a refused send costs {C_MISS}, a fill pays {C_FILL_EXTRA} beyond the study\'s tips. Thirds by the lead\'s FIRST-half share of '
     'triggers with ≥ 2 strangers behind it in its slot.', '']
for pop in POPS:
    lm = lead_meta[pop]
    M += [f'# Population: {pop} lane-W rows' + ('' if pop == 'hot' else ' — EXPLORATORY (not the study\'s acting class)'), '',
          f"Leads eligible {lm['eligible']} ({lm['third']} a third; contention bounds {lm['bounds'][0]:.2f} / {lm['bounds'][1]:.2f}); rows used: first half {nrows[(pop,'first')]:,}, second half {nrows[(pop,'second')]:,}.", '']
    # ---- A
    M += ['## A. Position 1 behind an uncontested lead', '',
          '### A1. Second half, flip, position-1 guard, by the lead\'s third',
          '', '| third | X | fill share | EV per send | net per SOL filled | share of all position-1 fills |', '|---|---|---|---|---|---|']
    for X in XS:
        tot = sum(Bf[(pop, 'second', t, 'flip', X)] for t in ('low', 'mid', 'high'))
        for t in ('low', 'mid', 'high'):
            k = (pop, 'second', t, 'flip', X); m, se, n = B[k].res(); fs = Bf[k] / Bs[k] if Bs[k] else 0
            net = m / fs if (m is not None and fs) else None
            sh = Bf[k] / tot if tot else 0
            out[f'A1|{pop}|{t}|X={X}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': net, 'share_of_p1_fills': sh}
            M.append(f'| {t} | {X} | {fs:.2f} | {f(m, se)} | {f(net)} | {sh:.2f} |')
    M += ['', '### A2. Position-1 edge by the number of strangers in the trigger\'s own slot (no arrival, no guard cost)', '',
          '| half | strangers in the slot | flip | hold5 | hold10 | n |', '|---|---|---|---|---|---|']
    for half in ('first', 'second'):
        for b in ('0', '1', '2-3', '4+'):
            cells = []
            for arm in ('flip', 'hold5', 'hold10'):
                m, se, n = A_riv[(pop, half, b, arm)].res(); cells.append(f(m, se))
                out[f'A2|{pop}|{half}|{b}|{arm}'] = {'m': m, 'se': se, 'n': n}
            M.append(f'| {half} | {b} | {cells[0]} | {cells[1]} | {cells[2]} | {n:,} |')
    # ---- B
    M += ['', '## B. Exits by third', '', '### B1. Raw position-1 mean per SOL (no arrival, no guard cost)', '',
          '| third | arm | first half (derive) | second half (confirm) |', '|---|---|---|---|']
    chosen = {}
    for t in ('low', 'mid', 'high'):
        best = None
        for arm in ARMS:
            m1, s1, n1 = B0[(pop, 'first', t, arm)].res(); m2, s2, n2 = B0[(pop, 'second', t, arm)].res()
            out[f'B1|{pop}|{t}|{arm}'] = {'first': [m1, s1, n1], 'second': [m2, s2, n2]}
            M.append(f'| {t} | {arm} | {f(m1, s1)} (n {n1:,}) | {f(m2, s2)} (n {n2:,}) |')
            if m1 is not None and (best is None or m1 > best[1]): best = (arm, m1)
        chosen[t] = best[0] if best else None
    M += ['', 'Arm chosen on the FIRST half per third: ' + ', '.join(f'{t}: `{chosen[t]}`' for t in ('low', 'mid', 'high')) + '.', '',
          '### B2. Second half with the position-1 guard and costs, by arrival', '',
          '| third | arm | X | fill share | EV per send | net per SOL filled | above 0 by 2 SE? |', '|---|---|---|---|---|---|---|']
    for t in ('low', 'mid', 'high'):
        arms_here = ['flip'] + ([chosen[t]] if chosen[t] not in (None, 'flip') else []) + [a for a in ('hold5', 'hold10') if a != chosen[t]]
        for arm in arms_here:
            for X in XS:
                k = (pop, 'second', t, arm, X); m, se, n = B[k].res(); fs = Bf[k] / Bs[k] if Bs[k] else 0
                net = m / fs if (m is not None and fs) else None
                ok = (m is not None and se is not None and m - 2 * se > 0)
                out[f'B2|{pop}|{t}|{arm}|X={X}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': net, 'above0_2se': ok}
                M.append(f'| {t} | {arm}{" (chosen)" if arm == chosen[t] else ""} | {X} | {fs:.2f} | {f(m, se)} | {f(net)} | {"yes" if ok else "no"} |')
    # tie set on the second half, low third, raw position 1
    for t in ('low', 'mid', 'high'):
        res = {arm: B0[(pop, 'second', t, arm)].res() for arm in ARMS}
        lead_arm = max((a for a in ARMS if res[a][0] is not None), key=lambda a: res[a][0], default=None)
        if lead_arm:
            lm_, ls_ = res[lead_arm][0], res[lead_arm][1] or 0
            tie = [a for a in ARMS if res[a][0] is not None and res[a][0] >= lm_ - ls_]
            out[f'B_tie|{pop}|{t}'] = {'leader': lead_arm, 'tie_set': tie}
            M.append(''); M.append(f'Second-half tie set, {t} third, raw position 1: leader `{lead_arm}`, within 1 SE: {", ".join("`"+a+"`" for a in tie)}.')
    out[f'B_chosen|{pop}'] = chosen
    # ---- C
    M += ['', '## C. The lead\'s side wallets', '', '### C1. How often a trigger carries side buys, and whether it persists', '']
    us = [u for u in terc if u[0] == pop]
    x1 = [L[u]['side1'] / L[u]['n1'] for u in us]; x2 = [L[u]['side2'] / L[u]['n2'] for u in us]
    rho = spearman(x1, x2)
    tot1 = sum(L[u]['side1'] for u in us) / max(1, sum(L[u]['n1'] for u in us)); tot2 = sum(L[u]['side2'] for u in us) / max(1, sum(L[u]['n2'] for u in us))
    with_p50 = sum(1 for u in us if side_p50[u] > 0)
    out[f'C1|{pop}'] = {'share_first': tot1, 'share_second': tot2, 'spearman': rho, 'leads_with_side_p50_gt0': with_p50, 'leads': len(us)}
    M += [f'Triggers with at least one side buy: first half {tot1:.1%}, second half {tot2:.1%}. Per-lead share, first half against second: Spearman {f(rho)} over {len(us)} leads. '
          f'Leads whose median side volume is above zero (side buys on most of their triggers): {with_p50} of {len(us)}.', '',
          '### C2. Position-1 flip edge (after the last side buy), with against without side buys', '',
          '| half | third | with side buys | without | difference ± SE |', '|---|---|---|---|---|']
    for half in ('first', 'second'):
        for t in ('low', 'mid', 'high'):
            a = C2[(pop, half, t, 'side')].res(); b = C2[(pop, half, t, 'noside')].res()
            diff = (a[0] - b[0]) if (a[0] is not None and b[0] is not None) else None
            dse = math.sqrt((a[1] or 0) ** 2 + (b[1] or 0) ** 2) if diff is not None else None
            out[f'C2|{pop}|{half}|{t}'] = {'side': a, 'noside': b, 'diff': diff, 'se': dse}
            M.append(f'| {half} | {t} | {f(a[0], a[1])} (n {a[2]:,}) | {f(b[0], b[1])} (n {b[2]:,}) | {f(diff, dse)} |')
    M += ['', '### C3. The guard on the second half: today\'s floor (TIGHT), the floor moved by the lead\'s own median side volume (SIDE), the study\'s ideal (P1)', '',
          '| third | X | TIGHT fill / EV per send / net per SOL filled | SIDE fill / EV per send / net per SOL filled | P1 fill / EV per send / net per SOL filled | SIDE − TIGHT EV per send |', '|---|---|---|---|---|---|']
    for g in ('low', 'mid', 'high', 'all three'):
        for X in XS[1:]:
            cells = []; evs = {}
            for rule in ('TIGHT', 'SIDE', 'P1'):
                k = (pop, g, X, rule); m, se, n = C3[k].res(); fs = C3f[k] / C3s[k] if C3s[k] else 0
                net = m / fs if (m is not None and fs) else None
                evs[rule] = (m, se); out[f'C3|{pop}|{g}|X={X}|{rule}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': net}
                cells.append(f'{fs:.2f} / {f(m, se)} / {f(net)}')
            dm = evs['SIDE'][0] - evs['TIGHT'][0] if evs['SIDE'][0] is not None and evs['TIGHT'][0] is not None else None
            dse = math.sqrt((evs['SIDE'][1] or 0) ** 2 + (evs['TIGHT'][1] or 0) ** 2) if dm is not None else None
            M.append(f'| {g} | {X} | {cells[0]} | {cells[1]} | {cells[2]} | {f(dm, dse)} (unpaired SE: an upper bound) |')
    M += ['', 'Fills SIDE admits and TIGHT refuses, second half (edge per SOL before the fill cost):', '',
          '| third | X | behind side wallets only | with a stranger ahead |', '|---|---|---|---|']
    for g in ('low', 'mid', 'high', 'all three'):
        for X in (113, 175):
            a = C3d[(pop, g, X, 'side_only')].res(); b = C3d[(pop, g, X, 'stranger')].res()
            out[f'C3d|{pop}|{g}|X={X}'] = {'side_only': a, 'stranger': b}
            M.append(f'| {g} | {X} | {f(a[0], a[1])} (n {a[2]:,}) | {f(b[0], b[1])} (n {b[2]:,}) |')
    # ---- D
    M += ['', '## D. The ranking', '', '| score (first half) | Spearman with the lead\'s second-half EV per send (X = 113) | top third: fill share / EV per send, X = 113 | top third, X = 175 | top half, X = 113 | top half, X = 175 |', '|---|---|---|---|---|---|']
    us2 = [u for u in us if lead2[u][1] > 0]
    y = [lead2[u][0] / lead2[u][1] for u in us2]
    for sc in ('edge', 'contention', 'edge_x_contention', 'ev113'):
        rho = spearman([score[u][sc] for u in us2], y); cells = []
        for g in ('top_third', 'top_half'):
            for X in (113, 175):
                k = (pop, sc, g, X); m, se, n = Dv[k].res(); fs = Df[k] / Ds[k] if Ds[k] else 0
                out[f'D|{pop}|{sc}|{g}|X={X}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': (m / fs) if (m is not None and fs) else None}
                cells.append(f'{fs:.2f} / {f(m, se)}')
        out[f'D|{pop}|{sc}|spearman'] = rho
        M.append(f'| {sc} | {f(rho)} | {cells[0]} | {cells[1]} | {cells[2]} | {cells[3]} |')
    cells = []
    for X in (113, 175):
        k = (pop, 'all', 'all', X); m, se, n = Dv[k].res(); fs = Df[k] / Ds[k] if Ds[k] else 0
        out[f'D|{pop}|all|X={X}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs}
        cells.append(f'{fs:.2f} / {f(m, se)}')
    M += [f'| (every eligible lead) | — | {cells[0]} | {cells[1]} | — | — |', '']
    # ---- E (addendum)
    M += ['## E. Addendum (declared after the first run; see DECLARATION.md)', '', '### E1. SIDE − TIGHT, paired per send (second half)', '',
          '| third | X | SIDE − TIGHT EV per send ± paired SE | z |', '|---|---|---|---|']
    for g in ('low', 'mid', 'high', 'all three'):
        for X in XS[1:]:
            m, se, n = C3p[(pop, g, X)].res(); z = (m / se) if (m is not None and se) else None
            out[f'E1|{pop}|{g}|X={X}'] = {'diff': m, 'se': se, 'n': n, 'z': z}
            M.append(f'| {g} | {X} | {f(m, se)} | {z:+.1f} |' if z is not None else f'| {g} | {X} | {f(m, se)} | n/a |')
    M += ['', '### E2. The lead-level gate and the ranking under the assigned exits (hold5 on the low third, flip elsewhere), second half', '',
          '| group of leads (by the first-half score) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |', '|---|---|---|---|']
    for sc, g, label in (('ev113x', 'positive', 'ev113x > 0 (kept by the gate)'), ('ev113x', 'nonpositive', 'ev113x ≤ 0 (refused by the gate)'),
                         ('ev113x', 'top_third', 'top third by ev113x'), ('ev113x', 'top_half', 'top half by ev113x'),
                         ('ev113', 'top_third', 'top third by ev113 (flip score), valued under the assigned exits'), ('all', 'all', 'every eligible lead')):
        cells = []
        for X in (113, 175):
            k = (pop, sc, g, X); m, se, n = Dx[k].res(); fs = Dxf[k] / Dxs[k] if Dxs[k] else 0
            net = (m / fs) if (m is not None and fs) else None
            out[f'E2|{pop}|{sc}|{g}|X={X}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': net, 'leads': len(groups[(pop, sc, g)])}
            cells.append(f'{fs:.2f} / {f(m, se)} / {f(net)}')
        M.append(f'| {label} | {len(groups[(pop, sc, g)])} | {cells[0]} | {cells[1]} |')
    M += ['', '### E5. The gate and the ranking with the FLIP for every lead (run 4), second half', '',
          '| group of leads (by the first-half flip score ev113) | leads | X = 113: fill share / EV per send / net per SOL filled | X = 175: fill share / EV per send / net per SOL filled |', '|---|---|---|---|']
    for g, label in (('positive', 'ev113 > 0 (kept by the gate)'), ('nonpositive', 'ev113 ≤ 0 (refused by the gate)'), ('top_third', 'top third by ev113'), ('top_half', 'top half by ev113')):
        cells = []
        for X in (113, 175):
            k = (pop, 'ev113', g, X); m, se, n = Dv[k].res(); fs = Df[k] / Ds[k] if Ds[k] else 0
            net = (m / fs) if (m is not None and fs) else None
            out[f'E5|{pop}|ev113|{g}|X={X}'] = {'ev': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': net, 'leads': len(groups[(pop, 'ev113', g)])}
            cells.append(f'{fs:.2f} / {f(m, se)} / {f(net)}')
        M.append(f"| {label} | {len(groups[(pop, 'ev113', g)])} | {cells[0]} | {cells[1]} |")
    M += ['', '### E3. hold5 − flip on the position-1 fills (paired), by third — exploratory outside the low third', '',
          '| half | third | X = 113 | X = 175 |', '|---|---|---|---|']
    for half in ('first', 'second'):
        for t in ('low', 'mid', 'high'):
            cells = []
            for X in (113, 175):
                m, se, n = P5[(pop, half, t, X)].res(); out[f'E3|{pop}|{half}|{t}|X={X}'] = {'diff': m, 'se': se, 'n': n}
                cells.append(f'{f(m, se)} (n {n:,})')
            M.append(f'| {half} | {t} | {cells[0]} | {cells[1]} |')
    M += ['', '### E4. Which thirds the top third of each ranking holds', '', '| ranking | low | mid | high |', '|---|---|---|---|']
    for sc in ('edge', 'contention', 'ev113', 'ev113x'):
        c = collections.Counter(terc[u] for u in groups[(pop, sc, 'top_third')])
        out[f'E4|{pop}|{sc}'] = dict(c)
        M.append(f"| {sc} | {c.get('low', 0)} | {c.get('mid', 0)} | {c.get('high', 0)} |")
    M.append('')
json.dump(out, open(os.path.join(D, 'result.json'), 'w'), indent=1, default=lambda o: None)
open(os.path.join(D, 'RESULT_tables.md'), 'w').write('\n'.join(M) + '\n')
print(f'done in {time.time()-t0:.0f}s', file=sys.stderr)
