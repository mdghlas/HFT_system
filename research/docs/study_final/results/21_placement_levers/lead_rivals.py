#!/usr/bin/env python3
"""21d — per lead: how many rivals, how FAST the fastest rival is, and the position-1 edge. Two different things: the edge
grows with the NUMBER of rivals (21c §1), reachability depends on the SPEED of the fastest rival (21c §2). A lead with many
slow rivals is both profitable and landable. One streaming pass over rows_vec.jsonl.gz, hot lane-W rows in the window (second
half also reported alone). The target's own leads = the distinct lead_u of his 728 placed fills (a proxy for his tracked set).
Writes lead_rivals.json + RESULT_lead_rivals.md."""
import gzip, json, os, sys, collections, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); sys.path.insert(0, RES)
import studylib as L
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
HIS = {r['lead_u'] for r in json.load(open('/home/mdghlas/HFT_system/bot/out/analysis/target_fill_position_rows.json')) if r.get('k') is not None and r.get('why') is None}
def pct(v, q): v = sorted(v); return v[min(len(v)-1, int(q*len(v)))] if v else None
per = collections.defaultdict(lambda: {'n': 0, 'rivals': [], 'fastest': [], 'edge': [], 'coins': [], 'edge2': [], 'coins2': [], 'n2': 0})
cell = collections.defaultdict(lambda: {'edge': [], 'coins': [], 'n_rivals': []})
t0 = time.time(); n = 0
with gzip.open(SRC, 'rt') as f:
    for line in f:
        n += 1
        if n % 200000 == 0: print(f'{n} rows {time.time()-t0:.0f}s', file=sys.stderr)
        try: r = json.loads(line)
        except json.JSONDecodeError: continue
        s = r.get('s') or 0
        if not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED or r.get('lane') != 'W' or not r.get('hot'): continue
        ab = [b for b in (r.get('after_buys0') or []) if not b[3]]
        e = ((r.get('sim') or {}).get('1') or {}).get('1', {}).get('flip')
        if e is None: continue
        p = per[r['lead_u']]; p['n'] += 1; p['rivals'].append(len(ab)); p['edge'].append(e); p['coins'].append(r['m'])
        if ab: p['fastest'].append(ab[0][0])
        if s >= MED: p['n2'] += 1; p['edge2'].append(e); p['coins2'].append(r['m'])
        # cell: number of rivals × fastest-rival speed (unreachable = fastest within 64; slow = ≥ 64; none)
        nb = '0' if not ab else '1' if len(ab) == 1 else '2-3' if len(ab) <= 3 else '4+'
        sp = 'no rival' if not ab else 'fastest rival within 64' if ab[0][0] < 64 else 'fastest rival at 64+'
        for grp in ('all hot W', 'his leads' if r['lead_u'] in HIS else 'not his'):
            c = cell[(grp, nb, sp)]; c['edge'].append(e); c['coins'].append(r['m']); c['n_rivals'].append(len(ab))
leads = []
for u, p in per.items():
    if p['n'] < 20: continue
    m, se, nn, G = L.cr1_mean(p['edge'], p['coins']); m2, se2, n2, G2 = L.cr1_mean(p['edge2'], p['coins2']) if p['n2'] >= 5 else (None, None, p['n2'], 0)
    leads.append({'lead': u, 'his': u in HIS, 'n': p['n'], 'share_2plus_rivals': sum(1 for x in p['rivals'] if x >= 2) / p['n'], 'rivals_mean': sum(p['rivals']) / p['n'],
                  'fastest_rival_p50': pct(p['fastest'], .5), 'fastest_rival_p25': pct(p['fastest'], .25), 'edge_p1_flip': m, 'se': se, 'coins': G, 'edge_second_half': m2, 'n_second_half': n2})
leads.sort(key=lambda x: -(x['edge_p1_flip'] or 0))
out = {'rows_read': n, 'n_leads_ge20': len(leads), 'leads': leads, 'cells': {}}
for (grp, nb, sp), c in sorted(cell.items()):
    m, se, nn, G = L.cr1_mean(c['edge'], c['coins']); out['cells'][f'{grp}|rivals={nb}|{sp}'] = {'n': nn, 'coins': G, 'edge_p1_flip': m, 'se': se}
json.dump(out, open(os.path.join(D, 'lead_rivals.json'), 'w'), indent=1)
M = ['# 21d — per lead: rivals, the fastest rival\'s speed, and the position-1 edge (hot lane W, window, 1 SOL flip)', '',
     f'Rows read {n:,}. Leads with ≥ 20 hot triggers: {len(leads)}. "his" = the lead is one of the target\'s own copied wallets (from his 728 placed fills). Index gap 64 = his own p50 behind the lead; a rival inside 64 is one we would have to beat at his speed.', '',
     '## 1. Cells: number of rivals × speed of the fastest rival', '', '| population | rivals | fastest rival | n | coins | position-1 flip edge |', '|---|---|---|---|---|---|']
for k, v in out['cells'].items():
    grp, nb, sp = k.split('|'); M.append(f"| {grp} | {nb.replace('rivals=','')} | {sp} | {v['n']:,} | {v['coins']:,} | {v['edge_p1_flip']:+.4f} ± {(v['se'] or 0):.4f} |")
M += ['', '## 2. Leads: the 30 highest position-1 edges among leads with ≥ 20 triggers, with how beatable their rivals are', '',
      '| lead | his? | n | share ≥2 rivals | rivals mean | fastest rival p25 / p50 | edge ± SE | second-half edge (n) |', '|---|---|---|---|---|---|---|---|']
for x in leads[:30]:
    M.append(f"| `{x['lead'][:10]}…` | {'yes' if x['his'] else ''} | {x['n']} | {x['share_2plus_rivals']:.2f} | {x['rivals_mean']:.1f} | {x['fastest_rival_p25']} / {x['fastest_rival_p50']} | {x['edge_p1_flip']:+.3f} ± {(x['se'] or 0):.3f} | {('%+.3f' % x['edge_second_half']) if x['edge_second_half'] is not None else '—'} ({x['n_second_half']}) |")
his_leads = [x for x in leads if x['his']]; other = [x for x in leads if not x['his']]
def agg(z, k): v = [x[k] for x in z if x[k] is not None]; return pct(v, .5)
M += ['', '## 3. His leads against the rest (leads with ≥ 20 hot triggers)', '', '| group | leads | median share ≥2 rivals | median fastest-rival p50 | median edge |', '|---|---|---|---|---|',
      f"| his leads | {len(his_leads)} | {agg(his_leads, 'share_2plus_rivals')} | {agg(his_leads, 'fastest_rival_p50')} | {agg(his_leads, 'edge_p1_flip')} |",
      f"| the other hot leads | {len(other)} | {agg(other, 'share_2plus_rivals')} | {agg(other, 'fastest_rival_p50')} | {agg(other, 'edge_p1_flip')} |", '']
open(os.path.join(D, 'RESULT_lead_rivals.md'), 'w').write('\n'.join(M) + '\n'); print('\n'.join(M)); print(f'done in {time.time()-t0:.0f}s', file=sys.stderr)
