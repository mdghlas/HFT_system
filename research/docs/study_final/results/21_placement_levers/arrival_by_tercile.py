#!/usr/bin/env python3
"""21f — the arrival curve on the SECOND half, split by the lead's FIRST-half contention tercile (21e A's terciles: share of its
hot triggers with >= 2 non-affiliated rivals, target removed; leads with >= 10 first-half and >= 5 second-half hot triggers).
Three admission rules per send, declared before running: P1 = position 1 only (the trial's guard); P2 = position <= 2 (one
stranger ahead admitted); ALL = no guard. A refused send costs the trial's 0.0018; a fill pays 0.0023 on top of the study's
tips. Per tercile and X: fill share, EV per send, and NET PER SOL FILLED (EV per send / fill share — the unit of the +0.081
bar, with the misses charged to the fills). Two passes over rows_vec.jsonl.gz (terciles first, then the curve). stdlib only."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D)
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
DEC = '/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl'
C_MISS, C_FILL_EXTRA = 0.0018, 0.0023
XS = [0, 5, 20, 35, 64, 113, 175]
his = set()
for line in open(DEC):
    r = json.loads(line)
    if r.get('ours') and r.get('kind') == 'buy' and r.get('landed'): his.add((r.get('slot'), r.get('txi')))
def rows():
    with gzip.open(SRC, 'rt') as f:
        for line in f:
            try: r = json.loads(line)
            except json.JSONDecodeError: continue
            s = r.get('s') or 0
            if r.get('lane') != 'W' or not r.get('hot') or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
            yield r, s
t0 = time.time()
c1 = collections.defaultdict(lambda: [0, 0]); n2 = collections.Counter()
for r, s in rows():
    lt = r.get('lead_txi') or 0
    rex = [b for b in (r.get('after_buys0') or []) if not b[3] and (s, lt + b[0]) not in his]
    if s < MED: c1[r['lead_u']][0] += 1; c1[r['lead_u']][1] += (len(rex) >= 2)
    else: n2[r['lead_u']] += 1
elig = sorted([u for u in c1 if c1[u][0] >= 10 and n2[u] >= 5], key=lambda u: (c1[u][1] / c1[u][0], u))
k = len(elig) // 3
terc = {u: 'low' for u in elig[:k]}; terc.update({u: 'mid' for u in elig[k:2*k]}); terc.update({u: 'high' for u in elig[2*k:]})
print(f'terciles built: {len(elig)} leads, {time.time()-t0:.0f}s', file=sys.stderr)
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
ev = collections.defaultdict(Acc); fills = collections.Counter(); sends = collections.Counter()
for r, s in rows():
    if s < MED: continue
    t = terc.get(r['lead_u'])
    if t is None: continue
    sim1 = (r.get('sim') or {}).get('1') or {}
    ab = r.get('after_buys0') or []
    riv = [b[0] for b in ab if not b[3]]          # the target counts as a rival here
    for X in XS:
        j = sum(1 for d in riv if d < X)
        pos = str(j + 1) if j + 1 <= 4 else 'late'
        e = (sim1.get(pos) or {}).get('flip')
        if e is None: e = (sim1.get('late') or {}).get('flip')
        if e is None: continue
        for rule, ok in (('P1', j == 0), ('P2', j <= 1), ('ALL', True)):
            for g in (t, 'all three'):
                ev[(g, X, rule)].add(e - C_FILL_EXTRA if ok else -C_MISS, r['m'])
                sends[(g, X, rule)] += 1; fills[(g, X, rule)] += ok
out = {}
M = ['# 21f — second-half arrival curve by the lead\'s first-half contention tercile (hot lane W, 1 SOL, flip)', '',
     'P1 = admit position 1 only (the trial\'s guard); P2 = admit one stranger ahead; ALL = no guard. Refused sends cost 0.0018; fills pay 0.0023 beyond the study\'s tips. "Net per SOL filled" = EV per send ÷ fill share = the unit of the +0.081 bar (misses charged to fills). The target counts as a rival.', '',
     '| lead tercile | X | P1 fill share | P1 EV/send | P1 net per SOL filled | P2 fill share | P2 EV/send | P2 net per SOL filled | no guard EV/send |', '|---|---|---|---|---|---|---|---|---|']
for g in ('low', 'mid', 'high', 'all three'):
    for X in XS:
        row = {}
        for rule in ('P1', 'P2', 'ALL'):
            m, se, n = ev[(g, X, rule)].res(); fs = fills[(g, X, rule)] / sends[(g, X, rule)] if sends[(g, X, rule)] else 0
            row[rule] = {'ev_per_send': m, 'se': se, 'n': n, 'fill_share': fs, 'net_per_sol_filled': (m / fs) if fs else None}
        out[f'{g}|X={X}'] = row
        p1, p2, al = row['P1'], row['P2'], row['ALL']
        M.append(f"| {g} | {X} | {p1['fill_share']:.2f} | {p1['ev_per_send']:+.4f} ± {p1['se']:.4f} | {p1['net_per_sol_filled']:+.3f} | {p2['fill_share']:.2f} | {p2['ev_per_send']:+.4f} ± {p2['se']:.4f} | {p2['net_per_sol_filled']:+.3f} | {al['ev_per_send']:+.4f} ± {al['se']:.4f} |")
json.dump(out, open(os.path.join(D, 'arrival_by_tercile.json'), 'w'), indent=1)
open(os.path.join(D, 'RESULT_arrival_by_tercile.md'), 'w').write('\n'.join(M) + '\n')
print('\n'.join(M)); print(f'done in {time.time()-t0:.0f}s', file=sys.stderr)
