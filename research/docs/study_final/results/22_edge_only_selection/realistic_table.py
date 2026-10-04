#!/usr/bin/env python3
"""22, K: our edge with the bids as built, by size and exit, at our arrival. Descriptive (DECLARATION.md K)."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
TIPS, SALE, BASE, FLOOR_BID, MAXBID, JITO, CAPS = 0.00211, 0.0015, 0.00001, 0.0029, 0.075, 0.287, 0.5
E3 = {'low': 0.092, 'mid': 0.140, 'high': 0.194}; EC = 0.1003
SIZES = [0.75, 1.0, 3.0]; XS = [113, 175]; ARMS = ['flip', 'hold5', 'ladder']; MISSES = [0.0018, 0.0046]
t0 = time.time(); W = []; C = []
for line in gzip.open(os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz'), 'rt'):
    try: r = json.loads(line)
    except json.JSONDecodeError: continue
    s = r.get('s') or 0
    if not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
    sim = r.get('sim') or {}
    v = {}
    for arm in ARMS:
        e = [((sim.get(z) or {}).get('1') or {}).get(arm) for z in ('1', '2', '3')]
        if None in e: break
        v[arm] = e
    else:
        riv = sorted(b[0] for b in (r.get('after_buys0') or []) if not b[3])
        rec = (r.get('lead_u'), 1 if s < MED else 2, r['m'], riv[0] if riv else None, len(riv), v)
        if r.get('lane') == 'W' and r.get('hot'):
            age = r.get('age'); cs = r.get('curve_sol')
            if age is None or age < 1 or age > 300 or (cs is not None and cs > 60): continue
            W.append(rec)
        elif r.get('lane') == 'C' and r.get('creator_class') == 'good':
            C.append(rec)
L = collections.defaultdict(lambda: [0, 0, 0, 0.0])
for u, h, m, g1, nr, v in W:
    d = L[u]
    if h == 1: d[0] += 1; d[1] += (nr >= 2); d[3] += (v['flip'][0] - 0.0023) if (g1 is None or g1 >= 113) else -0.0018
    else: d[2] += 1
elig = sorted([u for u, d in L.items() if d[0] >= 10 and d[2] >= 5], key=lambda u: (L[u][1] / L[u][0], u)); kk = len(elig) // 3
terc = {u: 'low' for u in elig[:kk]}; terc.update({u: 'mid' for u in elig[kk:2 * kk]}); terc.update({u: 'high' for u in elig[2 * kk:]})
by_score = sorted(elig, key=lambda u: (-L[u][3] / L[u][0], u)); top = set(by_score[:kk]); kept = {u for u in elig if L[u][3] > 0}
def value(e, S):                       # per-SOL edge at size S: the row's own 3-SOL figure at 3, else the 1-2 SOL line
    if S >= 3.0: return e[2] + TIPS / 3
    g1, g2 = e[0] + TIPS, e[1] + TIPS / 2; k = max(0.0, g1 - g2); return g1 + k - k * S
def cl(pairs):
    n = len(pairs); by = collections.defaultdict(lambda: [0.0, 0])
    for c, x in pairs: by[c][0] += x; by[c][1] += 1
    m = sum(x[0] for x in by.values()) / n; G = len(by)
    return m, math.sqrt(sum((x - m * k) ** 2 for x, k in by.values()) / (n * n) * G / (G - 1)), n
groups = [('hot wallets the scorer keeps', [w for w in W if w[1] == 2 and w[0] in kept], 'W'),
          ('top third by the arrival score', [w for w in W if w[1] == 2 and w[0] in top], 'W'),
          ('good creators (lane C, all launches)', [c for c in C if c[1] == 2], 'C')]
out = []; M = ['# 22 — K: our edge with the bids as built, by size and exit, at our arrival (descriptive)', '',
     'DECLARATION.md K. Second half of the recording. A send fills when no stranger is ahead at our arrival X (113 = the bar\'s, 175 = the trial\'s). A fill earns S × the exit\'s edge per SOL (study tips added back; 3 SOL from the rows\' own 3-SOL fills) minus our bid (the cheap copy, 0.0029 SOL, when nobody else bought in the slot; else the Jito copy, 0.287 × S × the lead\'s edge, capped at half of it and at 0.075 SOL) minus 0.0015 of sale costs. A send that does not fill costs 0.0018 (the cheap copy\'s priority) or 0.0046 (the priority cap). SE clustered by coin. Replay figures: the optimistic reading.', '',
     '| group | X | size | fill share | exit | net per SOL filled (miss 0.0018 / 0.0046) | per send, SOL (miss 0.0046) | per 100 sends, SOL (0.0046) | mean bid on a fill |', '|---|---|---|---|---|---|---|---|---|']
for gname, rows, lane in groups:
    for X in XS:
        for S in SIZES:
            fills = sum(1 for r in rows if r[3] is None or r[3] >= X); f = fills / len(rows)
            for arm in ARMS:
                res = {}
                bids = []
                for miss in MISSES:
                    vals = []
                    for u, h, m, g1, nr, v in rows:
                        e_lead = EC if lane == 'C' else E3[terc[u]]
                        cap = min(CAPS * S * e_lead, MAXBID); want = JITO * S * e_lead if nr > 0 else 0.0
                        bid = max(FLOOR_BID, min(want, cap))
                        if g1 is None or g1 >= X:
                            vals.append((m, S * value(v[arm], S) - bid - SALE - BASE)); bids.append(bid)
                        else: vals.append((m, -miss))
                    res[miss] = cl(vals)
                mb, sb, n = res[0.0018]; mw, sw, _ = res[0.0046]
                net_b = mb / (f * S); net_w = mw / (f * S)
                rec = {'group': gname, 'X': X, 'size': S, 'arm': arm, 'n': n, 'fill_share': f, 'net_per_sol_filled': [net_b, net_w], 'ev_send_0046': [mw, sw], 'mean_bid': sum(bids) / len(bids)}
                out.append(rec)
                M.append(f"| {gname} | {X} | {S} | {f:.2f} | {arm} | {net_b:+.3f} / {net_w:+.3f} | {mw:+.4f} ± {sw:.4f} | {100 * mw:+.2f} | {rec['mean_bid']:.4f} |")
json.dump(out, open(os.path.join(D, 'realistic_table.json'), 'w'), indent=1)
open(os.path.join(D, 'RESULT_realistic_table.md'), 'w').write('\n'.join(M) + '\n')
print('\n'.join(M)); print(f'{time.time() - t0:.0f}s; W {len(W)} C {len(C)} kept {len(kept)} top {len(top)}', file=sys.stderr)
