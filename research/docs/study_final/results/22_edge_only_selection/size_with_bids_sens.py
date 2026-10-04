#!/usr/bin/env python3
"""22, addendum J: the position size for the landing test with the target's bids, capped at half the win's value.
Declared in DECLARATION.md (J) before running. Conventions as select.py / breakeven.py (run 4). Stdlib only, one pass."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
STUDY_TIPS, SALE, BASE, MISS, FLOOR_BID = 0.00211, 0.0015, 0.00001, 0.0018, 0.0029
HIS = {0: 0.0049, 1: 0.0094, 2: 0.023, 4: 0.039}          # his median landed total bid by rival band (E-01 refutation)
E3 = {'low': 0.092, 'mid': 0.140, 'high': 0.194}             # position-1 flip edge per SOL by the lead's third (run 4)
SIZES = [0.5, 0.75, 1.0, 1.5]; XS = [113, 175]
def band(k): return 0 if k == 0 else 1 if k == 1 else 2 if k <= 3 else 4
t0 = time.time(); W = []
for line in gzip.open(os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz'), 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if r.get('lane') != 'W' or not r.get('hot') or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    age = r.get('age'); cs = r.get('curve_sol')
    if age is None or age < 1 or age > 300 or (cs is not None and cs > 60): continue
    sim = r.get('sim') or {}
    e1 = ((sim.get('1') or {}).get('1') or {}).get('flip'); e2 = ((sim.get('2') or {}).get('1') or {}).get('flip')
    if e1 is None or e2 is None: continue
    riv = sorted(b[0] for b in (r.get('after_buys0') or []) if not b[3])
    W.append((r['lead_u'], 1 if s < MED else 2, r['m'], riv[0] if riv else None, len(riv), e1, e2))
# thirds and the first-half score, exactly as breakeven.py (run 4's groups)
L = collections.defaultdict(lambda: [0, 0, 0, 0.0])
for u, h, m, g1, nr, e1, e2 in W:
    d = L[u]
    if h == 1:
        d[0] += 1; d[1] += (nr >= 2); d[3] += (e1 - 0.0023) if (g1 is None or g1 >= 113) else -MISS
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
by_score = sorted(elig, key=lambda u: (-L[u][3] / L[u][0], u)); top = set(by_score[:kk]); kept = {u for u in elig if L[u][3] > 0}
groups = [('leads the scorer keeps (score > 0)', kept), ('top third by the arrival score', top), ('every eligible hot lead', set(elig))]
def cl(pairs):
    n = len(pairs); by = collections.defaultdict(lambda: [0.0, 0])
    for c, v in pairs: by[c][0] += v; by[c][1] += 1
    m = sum(v[0] for v in by.values()) / n; G = len(by)
    return m, (math.sqrt(sum((x - m * k) ** 2 for x, k in by.values()) / (n * n) * G / (G - 1)) if G > 1 else float('nan')), n
out = []; M = ['# 22 — addendum J, SENSITIVITY (after the fact): misses bounded by the design', '',
     'Declared in DECLARATION.md (J) before running. Hot lane-W triggers the bot acts on, SECOND half, groups from the first half (run 4). A send fills when no stranger is ahead at our arrival X. '
     'A fill earns S × (the row\'s flip + the study\'s tips, extended to size S on the line through 1 and 2 SOL) minus the buy bid, 0.0015 of sale costs and base fees; the buy bid is the target\'s median landed bid for the slot\'s rival band, '
     'capped at half the win\'s value (0.5 × S × the lead third\'s edge) and never below today\'s 0.0029. A send that does not fill costs 0.0018; under STRESS it costs max(0.0018, half the capped bid) (an expensive priority copy landing late). SE clustered by coin.', '',
     '| leads | X | size SOL | fill share | EV per send (misses 0.0018) | EV per send (DESIGN: miss ≤ 0.0046) | net per SOL filled (design) | mean bid on a fill | SD of one send (design) | 5th percentile after 50 / 100 sends (design) |', '|---|---|---|---|---|---|---|---|---|---|']
for gname, gset in groups:
    rows = [w for w in W if w[1] == 2 and w[0] in gset]
    for X in XS:
        for S in SIZES:
            base, stress, bids, capb, fills = [], [], [], 0, 0
            for u, h, m, g1, nr, e1, e2 in rows:
                g1v = e1 + STUDY_TIPS; g2v = e2 + STUDY_TIPS / 2; k = max(0.0, g1v - g2v); g0 = g1v + k
                e3 = E3[terc[u]]; cap = 0.5 * S * e3; want = HIS[band(nr)]
                bid = max(FLOOR_BID, min(want, cap)); capb_row = want > cap
                if g1 is None or g1 >= X:
                    v = S * (g0 - k * S) - bid - SALE - BASE
                    base.append((m, v)); stress.append((m, v)); bids.append(bid); fills += 1; capb += capb_row
                else:
                    base.append((m, -MISS)); stress.append((m, -max(MISS, min(0.0046, 0.5 * bid))))
            mb, sb, n = cl(base); ms, ss, _ = cl(stress); f = fills / n
            vals = [v for _, v in stress]; mu = sum(vals) / n; sd = math.sqrt(sum((v - mu) ** 2 for v in vals) / (n - 1))
            p5_50 = 50 * mu - 1.645 * sd * math.sqrt(50); p5_100 = 100 * mu - 1.645 * sd * math.sqrt(100)
            net = ms / (f * S) if f else float('nan')
            rec = {'group': gname, 'X': X, 'size': S, 'n': n, 'fill_share': f, 'ev_base': mb, 'se_base': sb, 'ev_stress': ms, 'se_stress': ss,
                   'net_per_sol_filled_stress': net, 'sd_send': sd, 'p5_50': p5_50, 'p5_100': p5_100, 'mean_bid_fill': sum(bids) / len(bids) if bids else None, 'cap_binds_share': capb / fills if fills else None}
            out.append(rec)
            M.append(f"| {gname} | {X} | {S} | {f:.2f} | {mb:+.4f} ± {sb:.4f} | {ms:+.4f} ± {ss:.4f} | {net:+.3f} | {rec['mean_bid_fill']:.4f} | {sd:.4f} | {p5_50:+.3f} / {p5_100:+.3f} |")
# the declared rule
def ok(S):
    rs = [r for r in out if r['group'].startswith('leads the scorer keeps') and r['size'] == S]
    a = all(r['ev_stress'] - 2 * r['se_stress'] > 0 for r in rs); b = 0.5 * S * E3['high'] >= HIS[4]
    return a, b
M += ['', '## The declared rule', '', '| size SOL | (a) kept leads > 0 by 2 SE at both arrivals, DESIGN case | (b) cap reaches 0.039 SOL on the most-contested third (cap there) |', '|---|---|---|']
choice = None
for S in SIZES:
    a, b = ok(S); M.append(f'| {S} | {"yes" if a else "no"} | {"yes" if b else "no"} ({0.5 * S * E3["high"]:.4f}) |')
    if a and b and choice is None: choice = S
M += ['', f'**The rule picks: {choice} SOL a position.**' if choice else '**No size in the grid meets both parts of the rule.**']
json.dump({'rows': out, 'choice': choice}, open(os.path.join(D, 'size_with_bids_sens.json'), 'w'), indent=1)
open(os.path.join(D, 'RESULT_size_with_bids_sens.md'), 'w').write('\n'.join(M) + '\n')
print('\n'.join(M)); print(f'{time.time() - t0:.0f}s', file=sys.stderr)
