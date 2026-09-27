#!/usr/bin/env python3
"""21b — how contested the target's OWN triggers were, and whether he beat the crowd or avoided it.
Input: bot/out/analysis/target_fill_position_rows.json (decision 55: his 1,241 landed copy-lane buys in the recording window,
728 placed against a recorded trigger; per row n_buys0 = buys of the coin behind the lead inside the lead's slot, him included;
before = buyers between the lead and him). Reports the contention distribution, his first-share per bucket, on the unambiguous
single-trigger subset and by the row's hot flag. Writes target_contention.json + RESULT_target_contention.md."""
import json, os, collections
D = os.path.dirname(os.path.abspath(__file__))
rows = json.load(open('/home/mdghlas/HFT_system/bot/out/analysis/target_fill_position_rows.json'))
placed = [r for r in rows if r.get('k') is not None and r.get('why') is None]
def b(n): return '0' if n == 0 else '1' if n == 1 else '2-3' if n <= 3 else '4-7' if n <= 7 else '8+'
def pct(v, q): v = sorted(v); return v[min(len(v)-1, int(q*len(v)))] if v else None
def table(sub, name):
    out = {'name': name, 'n': len(sub), 'buckets': {}}
    for k in ['0', '1', '2-3', '4-7', '8+']:
        z = [r for r in sub if b(max(0, r['n_buys0'] - 1)) == k]
        if not z: continue
        out['buckets'][k] = {'n': len(z), 'share': len(z)/len(sub), 'he_first': sum(1 for r in z if r['before'] == 0)/len(z),
                             'he_k_le_1': sum(1 for r in z if r['k'] <= 1)/len(z), 'txi_gap_p50': pct([r['txi_gap'] for r in z], .5),
                             'beat_p50': pct([max(0, r['n_buys0'] - 1 - r['before']) for r in z], .5)}
    c = [r for r in sub if r['n_buys0'] - 1 >= 1]; c2 = [r for r in sub if r['n_buys0'] - 1 >= 2]
    out['contested_ge1'] = {'n': len(c), 'share': len(c)/len(sub), 'he_first': sum(1 for r in c if r['before'] == 0)/len(c)}
    out['contested_ge2'] = {'n': len(c2), 'share': len(c2)/len(sub), 'he_first': sum(1 for r in c2 if r['before'] == 0)/len(c2)}
    out['txi_gap_p10_p50_p90'] = [pct([r['txi_gap'] for r in sub], q) for q in (.1, .5, .9)]
    out['buyers_he_beat_total'] = sum(max(0, r['n_buys0'] - 1 - r['before']) for r in sub)
    return out
res = {'all_placed': table(placed, 'all 728 placed copy-lane fills'),
       'single_trigger_subset': table([r for r in placed if r['n_tracked_ahead'] == 1], 'unambiguous: exactly one tracked trigger ahead of him in the slot'),
       'hot_rows': table([r for r in placed if r.get('row_hot')], "trigger row flagged hot"),
       'cold_rows': table([r for r in placed if not r.get('row_hot')], 'trigger row not hot'),
       'in_scope_rows': table([r for r in placed if r.get('row_in_scope')], 'in-scope rows (pump curve, SOL)')}
json.dump(res, open(os.path.join(D, 'target_contention.json'), 'w'), indent=1)
L = ['# 21b — the target\'s own triggers: how contested, and did he beat the crowd', '',
     'Source: decision 55\'s per-row output (`bot/out/analysis/target_fill_position_rows.json`). "others" = buys of the coin behind the lead inside the lead\'s slot, excluding him. "he first" = zero buyers between the lead and him.', '']
for key, t in res.items():
    L += [f"## {t['name']} (n = {t['n']})", '', '| others in the slot | n | share of his fills | he was first | he at k ≤ 1 | his txi gap p50 | buyers he beat p50 |', '|---|---|---|---|---|---|---|']
    for k, v in t['buckets'].items():
        L.append(f"| {k} | {v['n']} | {v['share']:.2f} | {v['he_first']:.2f} | {v['he_k_le_1']:.2f} | {v['txi_gap_p50']} | {v['beat_p50']} |")
    L += ['', f"contested (≥ 1 other): {t['contested_ge1']['share']:.2f} of fills, he first {t['contested_ge1']['he_first']:.2f}; contested (≥ 2 others): {t['contested_ge2']['share']:.2f}, he first {t['contested_ge2']['he_first']:.2f}; txi gap p10/p50/p90 {t['txi_gap_p10_p50_p90']}; buyers he beat in total: {t['buyers_he_beat_total']}", '']
L += ['## Against the trial (docs/TRIAL_REPORT_2026-09-22.md §3)', '', '- our 60 unguarded fills: 10% directly behind the lead, the rest behind 2–7 buyers of the coin; block-index gap p50 175.', '- his 728 placed fills above: first on 82% of contested slots; block-index gap p50 64.', '']
open(os.path.join(D, 'RESULT_target_contention.md'), 'w').write('\n'.join(L) + '\n'); print('\n'.join(L))
