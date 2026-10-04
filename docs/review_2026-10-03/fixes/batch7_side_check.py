#!/usr/bin/env python3
"""Batch 7 follow-up (B): the lead's side buys in the study rows, one streaming pass over rows_vec.jsonl.gz.
Lane W, in scope, the five-day window (select.py's row filter), split hot / non-hot and by mint age."""
import gzip, json, os, sys, collections, statistics, time
RES = '/home/mdghlas/HFT_system/research/docs/study_final/results'
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
OUT = sys.argv[1]
t0 = time.time()
# per (lead): lists over hot rows in the window
L = collections.defaultdict(lambda: {'n1': 0, 'n2': 0, 'side1': [], 'rows': []})
tot = collections.Counter()
allrows = collections.defaultdict(list)   # every lane-W row of a lead in the window (hot or not), kept small
with gzip.open(SRC, 'rt') as f:
    for line in f:
        try:
            r = json.loads(line)
        except json.JSONDecodeError:
            continue
        s = r.get('s') or 0
        if r.get('lane') != 'W' or not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED:
            continue
        ab = r.get('after_buys0') or []
        side_sol = sum(b[2] for b in ab if b[3])
        side_n = sum(1 for b in ab if b[3])
        age = r.get('age'); q = r.get('q') or 0.0; hot = bool(r.get('hot'))
        a0 = (age == 0)
        pop = 'hot' if hot else 'nonhot'
        for key in (pop, pop + ('|age0' if a0 else '|age>=1'), pop + ('|age>=1,q>=2' if (not a0 and q >= 2.0) else '|other')):
            tot[key + '|n'] += 1; tot[key + '|side'] += (side_n > 0)
        u = r['lead_u']
        allrows[u].append((s, r['m'], round(q, 4), age, hot, round(side_sol, 6), side_n))
        if hot:
            d = L[u]
            if s > MED: d['n2'] += 1
            else: d['n1'] += 1; d['side1'].append(side_sol)
            d['rows'].append((s, q, age, side_sol, side_n))
print(f'pass done in {time.time()-t0:.0f}s', file=sys.stderr)

def share(k): return tot[k + '|side'] / tot[k + '|n'] if tot[k + '|n'] else float('nan')
print('## hot / non-hot lane-W rows in the window: share of triggers with at least one affiliated buy')
for k in ('hot', 'hot|age0', 'hot|age>=1', 'hot|age>=1,q>=2', 'nonhot', 'nonhot|age0', 'nonhot|age>=1', 'nonhot|age>=1,q>=2'):
    print(f'{k:22s} n {tot[k+"|n"]:7d}  with side {tot[k+"|side"]:6d}  share {share(k):.3f}')

elig = [u for u, d in L.items() if d['n1'] >= 10 and d['n2'] >= 5]
pos = [u for u in elig if statistics.median(L[u]['side1']) > 0]
print(f'\n## select.py reproduction: eligible hot leads {len(elig)}; first-half median side SOL > 0 on {len(pos)}')
# the same leads, age-0 triggers left out (what the scorer keeps with the gates on)
def stats(rows):
    if not rows: return (0, float('nan'), float('nan'))
    n = len(rows); sh = sum(1 for x in rows if x[4] > 0) / n; med = statistics.median(x[3] for x in rows)
    return (n, sh, med)
n_age0_leads = sum(1 for u in elig if any(x[2] == 0 for x in L[u]['rows']))
pos_all = sum(1 for u in elig if stats(L[u]['rows'])[2] > 0)
ge1 = {u: [x for x in L[u]['rows'] if x[2] != 0] for u in elig}
pos_ge1 = sum(1 for u in elig if len(ge1[u]) >= 10 and stats(ge1[u])[2] > 0)
n_ge1_10 = sum(1 for u in elig if len(ge1[u]) >= 10)
ge1q2 = {u: [x for x in ge1[u] if x[1] >= 2.0] for u in elig}
pos_q2 = sum(1 for u in elig if len(ge1q2[u]) >= 10 and stats(ge1q2[u])[2] > 0)
n_q2_10 = sum(1 for u in elig if len(ge1q2[u]) >= 10)
only0 = sum(1 for u in elig if stats(L[u]['rows'])[2] > 0 and (len(ge1[u]) < 10 or stats(ge1[u])[2] <= 0))
print(f'eligible leads with at least one age-0 hot trigger in the window: {n_age0_leads}')
print(f'whole-window median side SOL > 0 (all hot triggers): {pos_all} of {len(elig)}')
print(f'the same over the age >= 1 hot triggers only (leads with at least 10 of them: {n_ge1_10}): {pos_ge1}')
print(f'the same over the age >= 1, q >= 2 SOL hot triggers (leads with at least 10 of them: {n_q2_10}): {pos_q2}')
print(f'leads positive over all triggers but not over their age >= 1 triggers: {only0}')
age0_share = [sum(1 for x in L[u]["rows"] if x[2] == 0) / len(L[u]["rows"]) for u in elig if stats(L[u]["rows"])[2] > 0]
print(f'among the {pos_all} positive leads: median share of their hot triggers that are age 0 = {statistics.median(age0_share):.3f}; leads with more than half age-0 triggers: {sum(1 for x in age0_share if x > 0.5)}')

top = sorted(elig, key=lambda u: (-stats(L[u]['rows'])[1], u))[:10]
print('\n## ten eligible hot leads with the highest share of hot triggers carrying an affiliated buy (whole window, every trigger from 0.5 SOL)')
print('lead | hot triggers | share with side | median side SOL (all) | age-0 triggers | age>=1: n / share / median | q range | slots')
for u in top:
    rows = L[u]['rows']; n, sh, med = stats(rows); g = ge1[u]; gn, gsh, gmed = stats(g)
    print(f'{u} | {n} | {sh:.3f} | {med:.4f} | {sum(1 for x in rows if x[2]==0)} | {gn} / {gsh:.3f} / {gmed:.4f} | {min(x[1] for x in rows):.2f}-{max(x[1] for x in rows):.2f} | {min(x[0] for x in rows)}-{max(x[0] for x in rows)}')
# the same ranking among leads whose hot triggers are all age >= 1 (what a listable wallet looks like)
clean = [u for u in elig if not any(x[2] == 0 for x in L[u]['rows'])]
top_clean = sorted(clean, key=lambda u: (-stats(L[u]['rows'])[1], u))[:10]
print(f'\n## the same among the {len(clean)} eligible hot leads with NO age-0 trigger in the window')
for u in top_clean:
    rows = L[u]['rows']; n, sh, med = stats(rows)
    print(f'{u} | {n} | {sh:.3f} | {med:.4f} | q {min(x[1] for x in rows):.2f}-{max(x[1] for x in rows):.2f} | {min(x[0] for x in rows)}-{max(x[0] for x in rows)}')
json.dump({'top': top, 'top_clean': top_clean, 'rows': {u: allrows[u] for u in set(top) | set(top_clean)},
           'window': [WFROM, STOP, MED]}, open(OUT, 'w'))
print(f'\nwrote {OUT}', file=sys.stderr)
