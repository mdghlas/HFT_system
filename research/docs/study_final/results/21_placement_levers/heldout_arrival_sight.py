#!/usr/bin/env python3
"""21e — three checks the lever review named as cheap and decisive, in ONE streaming pass over rows_vec.jsonl.gz.
Declared before running (2026-09-27, after the lever review, before looking at any of these numbers):

A. HELD-OUT SELECTION. Per hot lane-W lead, the FIRST half of the window (s < median slot) measures contention with the target
   removed as a rival: share of its triggers with >= 2 non-affiliated rivals behind the lead in the lead's slot, and the fastest
   rival's index gap p50 over its contested triggers. The SECOND half measures the position-1 flip edge (1 SOL) and, on triggers
   with >= 1 rival, the position-2 flip edge. Leads need >= 10 first-half and >= 5 second-half hot triggers. Terciles by the
   first-half measure (ties by address). Hypothesis H-A1 (the user's): the most-contested tercile's second-half position-1 edge
   exceeds the least-contested tercile's by > 2 SE of the difference. H-A2: crowd speed persists (Spearman of first- vs second-half
   fastest-rival p50 > 0.3) and the slowest-crowd tercile keeps >= 80% of the middle tercile's second-half edge.
B. ARRIVAL CURVE. For a copy landing at index gap X behind the lead (X in 0,5,10,20,35,64,113,175,300; anchors = the fastest
   rival's quantiles, the target's p50 64, the trial's p50 175), j = non-affiliated buyers of the coin ahead of it (the target
   COUNTS as a rival here — he races us). Guarded (admit position 1 only): value = position-1 edge if j = 0 else -0.0018 (the trial's
   measured miss). Unguarded: value = the edge at position j+1 (j+1 > 4 -> end of slot). Fills pay a further 0.0023 on top of
   the study's tips (trial round trip 0.0044 - study 0.0021). Hot lane W (flip) and lane C (hold5), per half and both. Conditional
   on landing inside the trigger's slot at gap X (the trial landed ~60% of sends in the slot).
C. PRE-EXECUTION SIGHT. His guarded 0x1c copies that aborted with Custom 2801 ("the tracked wallet had not bought yet") in
   decoded3 (67 in this window): where was the lead's buy of the same mint? same slot at a HIGHER index than his copy = his copy
   entered the block before the lead's buy executed (pre-execution sight or a speculative send); a later slot = executed before
   the lead's buy landed anywhere; an earlier slot or none = not sight. Landed (OK) and slippage-failed (481) copies as controls.
Writes heldout_arrival_sight.json + RESULT_heldout_arrival_sight.md. stdlib only."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
DEC = '/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl'
C_MISS, C_FILL_EXTRA = 0.0018, 0.0023
XS = [0, 5, 10, 20, 35, 64, 113, 175, 300]
t0 = time.time()

# --- the target's own buys (for exclusion in A) and his 0x1c copies (for C)
his_buys = set(); dec_lo, dec_hi = 10**12, 0; guarded = []
for line in open(DEC):
    r = json.loads(line)
    s = r.get('slot')
    if s: dec_lo = min(dec_lo, s); dec_hi = max(dec_hi, s)
    if not r.get('ours') or r.get('kind') != 'buy': continue
    if r.get('landed'): his_buys.add((s, r.get('txi')))
    if '0x1c' in (r.get('route') or '') and r.get('trigger_wallet'):
        e = r.get('err') or ''
        cls = 'landed' if r.get('landed') else '2801 not-bought-yet' if '"Custom": 2801' in e else '481 slippage' if '"Custom": 481' in e else None
        if cls: guarded.append({'slot': s, 'txi': r.get('txi'), 'w': r['trigger_wallet'], 'm': r.get('mint'), 'cls': cls})
need = collections.defaultdict(list)          # (lead, mint) -> [(slot, lead_txi)] from the archive
want = {(g['w'], g['m']) for g in guarded}

class Acc:
    """mean with CR1 SE clustered by coin, from per-coin sums (memory-light)."""
    __slots__ = ('by',)
    def __init__(self): self.by = {}
    def add(self, x, g):
        v = self.by.get(g)
        if v is None: self.by[g] = [x, 1]
        else: v[0] += x; v[1] += 1
    def res(self):
        n = sum(v[1] for v in self.by.values()); G = len(self.by)
        if n == 0: return {'mean': None, 'se': None, 'n': 0, 'coins': 0}
        m = sum(v[0] for v in self.by.values()) / n
        if G < 2: return {'mean': m, 'se': None, 'n': n, 'coins': G}
        ss = sum((v[0] - m * v[1]) ** 2 for v in self.by.values())
        return {'mean': m, 'se': math.sqrt(ss / (n * n) * G / (G - 1)), 'n': n, 'coins': G}

lead1 = collections.defaultdict(lambda: {'n': 0, 'n2p': 0, 'fast': []})
lead2 = collections.defaultdict(lambda: {'n': 0, 'n2p': 0, 'fast': [], 'p1': [], 'p2': [], 'beat64': 0, 'beat175': 0})
arr = collections.defaultdict(Acc); arr_fill = collections.Counter(); arr_n = collections.Counter(); arr_fill_edge = collections.defaultdict(Acc)
n = 0; in_dec_range = 0
def edge_at(sim1, pos, arm):
    return ((sim1.get(pos) or {}).get(arm))
with gzip.open(SRC, 'rt') as f:
    for line in f:
        n += 1
        if n % 200000 == 0: print(f'{n} rows {time.time()-t0:.0f}s', file=sys.stderr)
        try: r = json.loads(line)
        except json.JSONDecodeError: continue
        s = r.get('s') or 0; lane = r.get('lane'); lead = r.get('lead_u'); m = r.get('m')
        if lane == 'W' and (lead, m) in want: need[(lead, m)].append((s, r.get('lead_txi')))
        if not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
        if lane == 'W' and not r.get('hot'): continue
        sim1 = (r.get('sim') or {}).get('1') or {}
        arm = 'flip' if lane == 'W' else 'hold5'
        e1 = edge_at(sim1, '1', arm)
        if e1 is None: continue
        ab = r.get('after_buys0') or []
        lt = r.get('lead_txi') or 0
        rivals_all = [b[0] for b in ab if not b[3]]                                   # target counts (B)
        rivals_ex = [b[0] for b in ab if not b[3] and (s, lt + b[0]) not in his_buys]  # target removed (A)
        half = 'first' if s < MED else 'second'
        pop = 'W hot' if lane == 'W' else 'C'
        # ---- B: arrival curve
        for X in XS:
            j = sum(1 for d in rivals_all if d < X)
            eg = e1 - C_FILL_EXTRA if j == 0 else -C_MISS
            pos = str(j + 1) if j + 1 <= 4 else 'late'
            eu = edge_at(sim1, pos, arm)
            if eu is None: eu = edge_at(sim1, 'late', arm)
            if eu is None: continue
            eu -= C_FILL_EXTRA
            for hh in (half, 'both'):
                arr[(pop, hh, X, 'guarded')].add(eg, m); arr[(pop, hh, X, 'unguarded')].add(eu, m)
                arr_n[(pop, hh, X)] += 1; arr_fill[(pop, hh, X)] += (j == 0)
                if j == 0: arr_fill_edge[(pop, hh, X)].add(e1, m)
        # ---- A: held-out selection (hot lane W only)
        if lane != 'W': continue
        if dec_lo <= s <= dec_hi: in_dec_range += 1
        if half == 'first':
            L = lead1[lead]; L['n'] += 1; L['n2p'] += (len(rivals_ex) >= 2)
            if rivals_ex: L['fast'].append(rivals_ex[0])
        else:
            L = lead2[lead]; L['n'] += 1; L['n2p'] += (len(rivals_ex) >= 2)
            if rivals_ex: L['fast'].append(rivals_ex[0])
            L['p1'].append((e1, m))
            if rivals_all:
                e2 = edge_at(sim1, '2', 'flip')
                if e2 is not None: L['p2'].append((e2, m))
            L['beat64'] += (not rivals_all or rivals_all[0] >= 64); L['beat175'] += (not rivals_all or rivals_all[0] >= 175)
print(f'pass done {n:,} rows {time.time()-t0:.0f}s', file=sys.stderr)

def pct(v, q): v = sorted(v); return v[min(len(v)-1, int(q*len(v)))] if v else None
def spearman(a, b):
    def rk(x):
        o = sorted(range(len(x)), key=lambda i: x[i]); r = [0]*len(x); i = 0
        while i < len(o):
            j = i
            while j + 1 < len(o) and x[o[j+1]] == x[o[i]]: j += 1
            for k in range(i, j+1): r[o[k]] = (i + j) / 2
            i = j + 1
        return r
    ra, rb = rk(a), rk(b); ma, mb = sum(ra)/len(ra), sum(rb)/len(rb)
    num = sum((x-ma)*(y-mb) for x, y in zip(ra, rb)); den = math.sqrt(sum((x-ma)**2 for x in ra) * sum((y-mb)**2 for y in rb))
    return num/den if den else None
out = {'rows_read': n, 'decoded3_slot_range': [dec_lo, dec_hi], 'hot_W_rows_inside_decoded3_range': in_dec_range, 'A': {}, 'B': {}, 'C': {}}

# ---- A
elig = [u for u in lead1 if lead1[u]['n'] >= 10 and lead2.get(u, {}).get('n', 0) >= 5]
def tercile_report(key_fn, label, pool):
    pool = sorted(pool, key=lambda u: (key_fn(u), u)); k = len(pool) // 3
    groups = {'low': pool[:k], 'mid': pool[k:2*k], 'high': pool[2*k:]}
    rep = {}
    for g, us in groups.items():
        a1, a2 = Acc(), Acc(); b64 = b175 = nn = 0
        for u in us:
            for e, m in lead2[u]['p1']: a1.add(e, m)
            for e, m in lead2[u]['p2']: a2.add(e, m)
            b64 += lead2[u]['beat64']; b175 += lead2[u]['beat175']; nn += lead2[u]['n']
        rep[g] = {'leads': len(us), 'first_half_measure_range': [key_fn(us[0]), key_fn(us[-1])] if us else None,
                  'second_half_p1_flip': a1.res(), 'second_half_p2_flip_on_rows_with_a_rival': a2.res(),
                  'second_half_triggers': nn, 'second_half_share_first_by_arrival_at_64': b64 / nn if nn else None,
                  'second_half_share_first_by_arrival_at_175': b175 / nn if nn else None}
    hi, lo = rep['high']['second_half_p1_flip'], rep['low']['second_half_p1_flip']
    if hi['se'] and lo['se']:
        d = hi['mean'] - lo['mean']; se = math.sqrt(hi['se']**2 + lo['se']**2); rep['high_minus_low'] = {'diff': d, 'se': se, 'z': d/se}
    return rep
out['A']['eligible_leads'] = len(elig)
out['A']['by_first_half_share_2plus_rivals'] = tercile_report(lambda u: lead1[u]['n2p'] / lead1[u]['n'], 'share>=2', elig)
fast_elig = [u for u in elig if len(lead1[u]['fast']) >= 5 and len(lead2[u]['fast']) >= 3]
out['A']['by_first_half_fastest_rival_p50'] = tercile_report(lambda u: pct(lead1[u]['fast'], .5), 'fastest p50', fast_elig)
out['A']['persistence'] = {
    'share_2plus_spearman_first_vs_second': spearman([lead1[u]['n2p']/lead1[u]['n'] for u in elig], [lead2[u]['n2p']/lead2[u]['n'] for u in elig]),
    'fastest_p50_spearman_first_vs_second': spearman([pct(lead1[u]['fast'], .5) for u in fast_elig], [pct(lead2[u]['fast'], .5) for u in fast_elig]) if fast_elig else None,
    'n_leads_share': len(elig), 'n_leads_speed': len(fast_elig)}

# ---- B
for (pop, hh, X, mode), acc in sorted(arr.items(), key=lambda kv: (kv[0][0], kv[0][1], kv[0][2], kv[0][3])):
    key = f'{pop}|{hh}|X={X}'
    d = out['B'].setdefault(key, {'fill_share': arr_fill[(pop, hh, X)] / arr_n[(pop, hh, X)], 'n': arr_n[(pop, hh, X)], 'edge_of_fills': arr_fill_edge[(pop, hh, X)].res()})
    d[f'ev_per_send_{mode}'] = acc.res()

# ---- C
cls_c = collections.Counter()
for g in guarded:
    cands = [x for x in need.get((g['w'], g['m']), []) if abs(x[0] - g['slot']) <= 5]
    if not (WFROM <= g['slot'] <= STOP): k = 'outside the recording window'
    elif not cands: k = 'no recorded buy by the lead within 5 slots'
    else:
        same = [x for x in cands if x[0] == g['slot']]
        if same:
            k = 'same slot, lead AFTER his copy (copy entered first)' if min(x[1] for x in same) > g['txi'] else 'same slot, lead BEFORE his copy'
        elif min(x[0] for x in cands if True) > g['slot'] and not [x for x in cands if x[0] < g['slot']]:
            k = 'lead bought in a LATER slot'
        else:
            k = 'lead bought in an EARLIER slot'
    cls_c[(g['cls'], k)] += 1
out['C'] = {f'{a} | {b}': v for (a, b), v in sorted(cls_c.items())}
json.dump(out, open(os.path.join(D, 'heldout_arrival_sight.json'), 'w'), indent=1)

# ---- report
def f(x, nd=4):
    return '—' if not x or x.get('mean') is None else (f"{x['mean']:+.{nd}f} ± {x['se']:.{nd}f}" if x.get('se') is not None else f"{x['mean']:+.{nd}f}")
M = ['# 21e — held-out selection, the arrival curve, and the pre-execution-sight check', '',
     f"Rows read {n:,}. Hypotheses and thresholds are declared in the script's docstring, written before the run. 1 SOL; SE = CR1 by coin. Target's decoded range {dec_lo}–{dec_hi} covers {in_dec_range:,} of the hot lane-W rows used in A (outside it he cannot be removed as a rival).", '',
     '## A. Does a lead\'s first-half contention predict its second-half edge? (target removed as a rival)', '']
for key, title in (('by_first_half_share_2plus_rivals', 'terciles of the first-half share of triggers with ≥ 2 rivals'), ('by_first_half_fastest_rival_p50', 'terciles of the first-half fastest-rival index gap p50 (low = fast crowd)')):
    rep = out['A'][key]
    M += [f'### {title}', '', '| tercile | leads | first-half range | second-half position-1 flip | second-half position-2 flip (rows with a rival) | 2nd-half triggers | first by arrival at gap 64 / 175 |', '|---|---|---|---|---|---|---|']
    for g in ('low', 'mid', 'high'):
        x = rep[g]; rg = x['first_half_measure_range']
        M.append(f"| {g} | {x['leads']} | {rg[0]:.2f} – {rg[1]:.2f} | {f(x['second_half_p1_flip'])} (n {x['second_half_p1_flip']['n']:,}) | {f(x['second_half_p2_flip_on_rows_with_a_rival'])} (n {x['second_half_p2_flip_on_rows_with_a_rival']['n']:,}) | {x['second_half_triggers']:,} | {x['second_half_share_first_by_arrival_at_64']:.2f} / {x['second_half_share_first_by_arrival_at_175']:.2f} |")
    if 'high_minus_low' in rep:
        h = rep['high_minus_low']; M.append(f"\nhigh − low second-half position-1 edge: {h['diff']:+.4f} ± {h['se']:.4f} (z {h['z']:+.1f})")
    M.append('')
p = out['A']['persistence']
M += [f"Persistence (Spearman, first half vs second half): share with ≥ 2 rivals {p['share_2plus_spearman_first_vs_second']:+.2f} over {p['n_leads_share']} leads; fastest-rival p50 {p['fastest_p50_spearman_first_vs_second'] if p['fastest_p50_spearman_first_vs_second'] is None else round(p['fastest_p50_spearman_first_vs_second'], 2)} over {p['n_leads_speed']} leads.", '',
      '## B. The arrival curve: value per send if our copy lands at index gap X behind the lead (inside its slot)', '',
      '| population | half | X | first by arrival | edge of those fills | EV per send, guarded (position 1 only) | EV per send, unguarded |', '|---|---|---|---|---|---|---|']
for key, d in out['B'].items():
    pop, hh, X = key.split('|')
    M.append(f"| {pop} | {hh} | {X[2:]} | {d['fill_share']:.2f} | {f(d['edge_of_fills'])} | {f(d.get('ev_per_send_guarded'))} | {f(d.get('ev_per_send_unguarded'))} |")
M += ['', '## C. His guarded copies against the lead\'s recorded buy', '', '| his copy | where the lead\'s buy was | n |', '|---|---|---|']
for k, v in out['C'].items():
    a, b = k.split(' | '); M.append(f'| {a} | {b} | {v} |')
open(os.path.join(D, 'RESULT_heldout_arrival_sight.md'), 'w').write('\n'.join(M) + '\n')
print('\n'.join(M)); print(f'done in {time.time()-t0:.0f}s', file=sys.stderr)
