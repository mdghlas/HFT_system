#!/usr/bin/env python3
"""21c — the crowd's timing behind a trigger, and the edge by contention (one streaming pass over rows_vec.jsonl.gz).
For every in-scope archive row inside the study window: after_buys0 = the buys of the coin behind the lead inside its slot,
[txi_delta, intra, sol, affiliated, vs_post, vt_post] ascending (bot/facts/streams.md:272). Reports:
  (1) edge by contention bucket (others behind the lead, non-affiliated) for lane W hot and lane C, at the study's fill
      positions (sim['1'][pos][arm]: pos '0' directly behind, '1' position 1, 'late'), first half / second half of the window
      (median slot 447073190), CR1 SE clustered by coin — does the edge grow with contention (the user's inflow argument)?
  (2) the fastest non-affiliated rival's index gap behind the lead on hot lane-W triggers (p10/p50/p90), and the share of
      triggers whose fastest rival sits inside gap 64 (the target's p50) and 175 (our trial's p50);
  (3) on the target's own 728 placed triggers (bot/out/analysis/target_fill_position_rows.json → (mint, slot, lead_txi)):
      his index gap against the fastest OTHER buyer's gap — how much earlier than the crowd he actually is.
Writes crowd_timing.json + RESULT_crowd_timing.md. Memory-light: streaming, per-bucket float lists only."""
import gzip, json, os, sys, collections, math, time
D = os.path.dirname(os.path.abspath(__file__)); RES = os.path.dirname(D); sys.path.insert(0, RES)
import studylib as L
SRC = os.path.join(RES, '00_data_layer', 'rows_vec.jsonl.gz')
SP = json.load(open(os.path.join(RES, '00_data_layer', 'scope_and_split.json')))
WFROM, STOP, MED = SP['window']['from_slot'], SP['window']['to_slot'], SP['median_slot_in_scope']
his = {}
for r in json.load(open('/home/mdghlas/HFT_system/bot/out/analysis/target_fill_position_rows.json')):
    if r.get('k') is not None and r.get('why') is None:
        his[(r['m'], r['s'], r['lead_txi'])] = r
def bucket(n): return '0' if n == 0 else '1' if n == 1 else '2-3' if n <= 3 else '4-7' if n <= 7 else '8+'
def pct(v, q): v = sorted(v); return v[min(len(v)-1, int(q*len(v)))] if v else None
ARMS = [('0', 'flip'), ('1', 'flip'), ('late', 'flip'), ('1', 'hold5'), ('0', 'hold5')]
edge = collections.defaultdict(lambda: collections.defaultdict(lambda: ([], [])))   # (pop, half, bucket) -> arm -> (xs, gs)
rival = collections.defaultdict(list)     # pop -> first non-affiliated rival's txi_delta
rival_share = collections.defaultdict(collections.Counter)
n_rows = 0; his_hits = []
t0 = time.time()
with gzip.open(SRC, 'rt') as f:
    for line in f:
        n_rows += 1
        if n_rows % 200000 == 0: print(f'{n_rows} rows {time.time()-t0:.0f}s', file=sys.stderr)
        try: r = json.loads(line)
        except json.JSONDecodeError: continue
        s = r.get('s') or 0
        ab = r.get('after_buys0') or []
        key = (r.get('m'), s, r.get('lead_txi'))
        if key in his:
            h = his[key]; hd = h['txi'] - h['lead_txi']
            others = [b[0] for b in ab if b[0] != hd and not b[3]]
            his_hits.append({'his_gap': hd, 'first_other_gap': min(others) if others else None, 'n_others': len(others), 'hot': bool(r.get('hot'))})
        if not r.get('in_scope', True) or s < WFROM or s > STOP or s == MED: continue
        lane = r.get('lane'); hot = bool(r.get('hot'))
        if lane == 'W' and not hot: continue
        pop = 'W hot' if lane == 'W' else 'C'
        nonaff = [b for b in ab if not b[3]]
        n0 = len(nonaff); b = bucket(n0); half = 'first' if s < MED else 'second'
        sim = (r.get('sim') or {}).get('1') or {}
        for pos, arm in ARMS:
            v = (sim.get(pos) or {}).get(arm)
            if v is None: continue
            for hh in (half, 'both'):
                xs, gs = edge[(pop, hh, b)][f'{pos}_{arm}']; xs.append(v); gs.append(r.get('m'))
        if nonaff:
            g = nonaff[0][0]; rival[pop].append(g)
            rival_share[pop]['<=64'] += g <= 64; rival_share[pop]['<=175'] += g <= 175; rival_share[pop]['n'] += 1
out = {'rows_read': n_rows, 'edge_by_contention': {}, 'fastest_rival_gap': {}, 'target_vs_crowd': {}}
for (pop, half, b), arms in sorted(edge.items()):
    row = {}
    for a, (xs, gs) in arms.items():
        m, se, n, G = L.cr1_mean(xs, gs); row[a] = {'mean': m, 'se': se, 'n': n, 'coins': G}
    out['edge_by_contention'][f'{pop}|{half}|others={b}'] = row
for pop, v in rival.items():
    out['fastest_rival_gap'][pop] = {'n': len(v), 'p10': pct(v, .1), 'p25': pct(v, .25), 'p50': pct(v, .5), 'p75': pct(v, .75), 'p90': pct(v, .9),
                                     'share_rival_within_64': rival_share[pop]['<=64'] / rival_share[pop]['n'], 'share_rival_within_175': rival_share[pop]['<=175'] / rival_share[pop]['n']}
hh = [h for h in his_hits if h['first_other_gap'] is not None]
out['target_vs_crowd'] = {'his_triggers_found_in_rows': len(his_hits), 'with_at_least_one_other_buyer': len(hh),
                          'his_gap_p10_p50_p90': [pct([h['his_gap'] for h in his_hits], q) for q in (.1, .5, .9)],
                          'first_other_gap_p10_p50_p90': [pct([h['first_other_gap'] for h in hh], q) for q in (.1, .5, .9)],
                          'lead_over_fastest_other_p10_p50_p90 (positive = he is earlier)': [pct([h['first_other_gap'] - h['his_gap'] for h in hh], q) for q in (.1, .5, .9)],
                          'share_he_is_earlier_than_every_other': sum(1 for h in hh if h['his_gap'] < h['first_other_gap']) / len(hh) if hh else None,
                          'share_first_other_within_10_of_him': sum(1 for h in hh if 0 < h['first_other_gap'] - h['his_gap'] <= 10) / len(hh) if hh else None}
json.dump(out, open(os.path.join(D, 'crowd_timing.json'), 'w'), indent=1)
M = ['# 21c — the crowd\'s timing behind a trigger, and the edge by contention', '', f'Rows read {n_rows:,}; window {WFROM}–{STOP}, halves split at {MED}. 1 SOL, study arms net of pump fees and study tips; SE = CR1 clustered by coin.', '',
     '## 1. Edge by how many OTHER (non-affiliated) buyers landed behind the lead in its slot', '', '| population | half | others | n | coins | directly behind the lead, flip | position 1, flip | end of slot, flip | position 1, hold5 |', '|---|---|---|---|---|---|---|---|---|']
def f(x): return f"{x['mean']:+.4f} ± {x['se']:.4f}" if x and x.get('se') is not None else (f"{x['mean']:+.4f}" if x else '—')
for k, row in out['edge_by_contention'].items():
    pop, half, b = k.split('|'); a = row.get('1_flip') or {}
    M.append(f"| {pop} | {half} | {b.replace('others=','')} | {a.get('n',0):,} | {a.get('coins',0):,} | {f(row.get('0_flip'))} | {f(row.get('1_flip'))} | {f(row.get('late_flip'))} | {f(row.get('1_hold5'))} |")
M += ['', '## 2. The fastest non-affiliated rival\'s index gap behind the lead (contested triggers only)', '', '| population | n | p10 | p25 | p50 | p75 | p90 | rival within 64 (his p50) | rival within 175 (our p50) |', '|---|---|---|---|---|---|---|---|---|']
for pop, v in out['fastest_rival_gap'].items():
    M.append(f"| {pop} | {v['n']:,} | {v['p10']} | {v['p25']} | {v['p50']} | {v['p75']} | {v['p90']} | {v['share_rival_within_64']:.2f} | {v['share_rival_within_175']:.2f} |")
M += ['', '## 3. The target against the crowd on his own triggers (index gaps behind the lead)', '', '```', json.dumps(out['target_vs_crowd'], indent=1), '```', '']
open(os.path.join(D, 'RESULT_crowd_timing.md'), 'w').write('\n'.join(M) + '\n')
print('\n'.join(M)); print(f'done in {time.time()-t0:.0f}s', file=sys.stderr)
