#!/usr/bin/env python3
"""Batch 7 follow-up (B): the study rows against the scorer's stored outcomes for the same wallets and triggers."""
import json, statistics, sys
S = sys.argv[1]
d = json.load(open(S + '/side_check.json'))
WFROM, STOP, MED = d['window']
stored = {}
for line in open('/tmp/claude-1000/batch7_dryrun/wallets.dry_run.jsonl'):
    r = json.loads(line); stored[r['address']] = r
tot = {'matched': 0, 'sol_equal': 0, 'n_equal': 0}
for label, key in (('the ten with the highest side share (all age 0)', 'top'), ('the ten with no age-0 trigger', 'top_clean')):
    print(f'\n## {label}')
    print('wallet | study rows in window (hot) | stored outcomes | same trigger in both | side SOL equal | side count equal | study: share / median over the matched | stored: share / median over the matched | stored over its whole ring: share / median (n_side)')
    for u in d[key]:
        rows = {}
        for (s, m, q, age, hot, side_sol, side_n) in d['rows'][u]:
            rows.setdefault(s, []).append((q, age, hot, side_sol, side_n))
        st = stored.get(u)
        if st is None:
            print(f'{u} | {len(d["rows"][u])} | none'); continue
        outs = {}
        for o in st['outcomes']:
            outs.setdefault(o[0], []).append(o)
        matched = []
        for s, lst in outs.items():
            if s in rows and len(lst) == 1 and len(rows[s]) == 1:
                matched.append((rows[s][0], lst[0]))
        sol_eq = sum(1 for (r, o) in matched if abs(r[3] - o[4]) < 2e-4)
        n_eq = sum(1 for (r, o) in matched if r[4] == o[3])
        tot['matched'] += len(matched); tot['sol_equal'] += sol_eq; tot['n_equal'] += n_eq
        def sm(vals):
            vals = list(vals)
            return ('-', '-') if not vals else (f'{sum(1 for v in vals if v > 0)/len(vals):.3f}', f'{statistics.median(vals):.4f}')
        a = st['arrival']
        r_sh, r_md = sm(r[3] for (r, o) in matched); o_sh, o_md = sm(o[4] for (r, o) in matched)
        nhot = sum(1 for x in d['rows'][u] if x[4])
        fmt = lambda v: '-' if v is None else f'{v:.3f}'
        print(f'{u} | {len(d["rows"][u])} ({nhot}) | {len(st["outcomes"])} | {len(matched)} | {sol_eq} | {n_eq} | {r_sh} / {r_md} | {o_sh} / {o_md} | {fmt(a["side_share"])} / {fmt(a["side_sol_p50_all"])} ({a["n_side"]})')
        bad = [(r, o) for (r, o) in matched if abs(r[3] - o[4]) >= 2e-4 or r[4] != o[3]]
        for (r, o) in bad[:3]:
            print(f'    differs at slot {o[0]}: row q {r[0]} age {r[1]} side_sol {r[3]} side_n {r[4]}  |  stored size {o[2]} age {o[1]} affiliated_sol {o[4]} affiliated_n {o[3]} run_n {o[5]} gen {o[7]}')
print(f'\ntriggers present in both: {tot["matched"]}; affiliated SOL equal on {tot["sol_equal"]}, affiliated count equal on {tot["n_equal"]}')
# a few stored outcomes of two wallets, as asked
for u in (d['top'][0], d['top_clean'][0]):
    st = stored.get(u)
    if st:
        print(f'\nstored outcomes of {u} (first 6): [slot, age, size_sol, affiliated_n, affiliated_sol, run_n, reach_pos, policy_gen, strangers, gap_txi]')
        for o in st['outcomes'][:6]: print('   ', o)
