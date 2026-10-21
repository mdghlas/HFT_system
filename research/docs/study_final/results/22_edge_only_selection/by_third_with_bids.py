#!/usr/bin/env python3
"""22, addendum M: our edge with the built bids, by the lead's contention third.  Declared in DECLARATION.md (M) before
running.  J2's rules and conventions (size_with_bids_built.py, run 4's groups).  Stdlib only, one pass."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
STUDY_TIPS, SALE, BASE, MISS, MISS_CAP, FLOOR_BID = 0.00211, 0.0015, 0.00001, 0.0018, 0.0046, 0.0029
E3 = {'low': 0.092, 'mid': 0.140, 'high': 0.194}             # position-1 flip edge per SOL by the lead's third (run 4)
SIZES = [0.75, 1.0]; XS = [113, 175]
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
# thirds and the first-half score, exactly as size_with_bids_built.py (run 4's groups)
L = collections.defaultdict(lambda: [0, 0, 0, 0.0])
for u, h, m, g1, nr, e1, e2 in W:
    d = L[u]
    if h == 1:
        d[0] += 1; d[1] += (nr >= 2); d[3] += (e1 - 0.0023) if (g1 is None or g1 >= 113) else -MISS
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
kept = {u for u in elig if L[u][3] > 0}
NAME = {'high': 'most contested', 'mid': 'middle', 'low': 'least contested', 'all': 'every third'}
groups = []
for t in ('high', 'mid', 'low', 'all'):
    inside = set(elig) if t == 'all' else {u for u in elig if terc[u] == t}
    groups.append((t, 'every eligible hot lead', inside)); groups.append((t, 'leads the scorer keeps', inside & kept))
def cl(pairs):
    n = len(pairs); by = collections.defaultdict(lambda: [0.0, 0])
    for c, v in pairs: by[c][0] += v; by[c][1] += 1
    m = sum(v[0] for v in by.values()) / n; G = len(by)
    return m, (math.sqrt(sum((x - m * k) ** 2 for x, k in by.values()) / (n * n) * G / (G - 1)) if G > 1 else float('nan')), n, G
out = []
M = ['# 22 — M: our edge with the bids as built, by the lead\'s contention third (descriptive)', '',
     'DECLARATION.md M. Hot lane-W triggers the bot acts on, SECOND half of the recording; thirds and the scorer\'s arrival score from the first half (run 4). '
     'A send FILLS when no stranger is ahead at our arrival X (113 = the bar\'s, 175 = the trial\'s) — "how often we land" is that share. '
     'A fill earns S × the flip per SOL (study tips added back, on the line through the 1 and 2 SOL fills) minus our bid minus 0.0015 of sale costs and base fees; '
     'our bid is the cheap copy (0.0029 SOL) when no rival bought in the slot, else the Jito copy: 0.287 × S × the lead third\'s edge, capped at half of it and at 0.075 SOL. '
     'A send that does not fill costs 0.0018 (the cheap copy\'s priority) or 0.0046 (the priority cap). SE clustered by coin. Replay figures: the optimistic reading; the live test is the measure.', '',
     '| the lead\'s third | leads | n leads | X | size SOL | sends | fill share | flip per SOL on a fill, before our bid | our bid on a fill, SOL (share of size) | net per fill, SOL (per SOL) | per send, SOL, miss 0.0018 | per send, SOL, miss 0.0046 | net per SOL filled (0.0018 / 0.0046) | SOL per 100 sends (0.0046) |',
     '|---|---|---|---|---|---|---|---|---|---|---|---|---|---|']
for t, gname, gset in groups:
    rows = [w for w in W if w[1] == 2 and w[0] in gset]
    if not rows: continue
    for X in XS:
        for S in SIZES:
            base, cap, bids, gross, nets = [], [], [], [], []
            for u, h, m, g1, nr, e1, e2 in rows:
                g1v = e1 + STUDY_TIPS; g2v = e2 + STUDY_TIPS / 2; k = max(0.0, g1v - g2v); g0 = g1v + k
                e3 = E3[terc[u]]; bid_cap = min(0.5 * S * e3, 0.075); want = 0.287 * S * e3 if nr > 0 else 0.0
                bid = max(FLOOR_BID, min(want, bid_cap))
                if g1 is None or g1 >= X:
                    per_sol = g0 - k * S; v = S * per_sol - bid - SALE - BASE
                    base.append((m, v)); cap.append((m, v)); bids.append(bid); gross.append(per_sol); nets.append(v)
                else:
                    base.append((m, -MISS)); cap.append((m, -MISS_CAP))
            mb, sb, n, coins = cl(base); mc, sc, _, _ = cl(cap); fills = len(nets); f = fills / n
            rec = {'third': t, 'leads': gname, 'n_leads': len(gset), 'X': X, 'size': S, 'sends': n, 'coins': coins, 'fills': fills, 'fill_share': f,
                   'flip_per_sol_on_fill': sum(gross) / fills if fills else None, 'mean_bid_fill': sum(bids) / fills if fills else None,
                   'net_per_fill_sol': sum(nets) / fills if fills else None, 'ev_send_miss18': mb, 'se_miss18': sb, 'ev_send_miss46': mc, 'se_miss46': sc,
                   'net_per_sol_filled_miss18': mb / (f * S) if f else None, 'net_per_sol_filled_miss46': mc / (f * S) if f else None}
            out.append(rec)
            if not fills: continue
            M.append(f"| {NAME[t]} | {gname} | {len(gset)} | {X} | {S} | {n} | {f:.2f} | {rec['flip_per_sol_on_fill']:+.3f} | {rec['mean_bid_fill']:.4f} ({rec['mean_bid_fill'] / S:.1%}) | "
                     f"{rec['net_per_fill_sol']:+.4f} ({rec['net_per_fill_sol'] / S:+.1%}) | {mb:+.4f} ± {sb:.4f} | {mc:+.4f} ± {sc:.4f} | {rec['net_per_sol_filled_miss18']:+.1%} / {rec['net_per_sol_filled_miss46']:+.1%} | {100 * mc:+.2f} |")
json.dump({'rows': out}, open(os.path.join(D, 'by_third_with_bids.json'), 'w'), indent=1)
open(os.path.join(D, 'RESULT_by_third_with_bids.md'), 'w').write('\n'.join(M) + '\n')
print('\n'.join(M)); print(f'{time.time() - t0:.0f}s', file=sys.stderr)
