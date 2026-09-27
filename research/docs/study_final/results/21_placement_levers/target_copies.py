#!/usr/bin/env python3
"""21a — the target's multicast anatomy, from his own decoded transactions (target_wallet/target_bodies/decoded3.jsonl,
46,985 rows, 09-13 → 09-16 fetch). Per BUY intent (signal_id, mint; fallback mint+slot when no tail): INCLUDED copies (a copy that was never included leaves no trace on chain, so this undercounts what he sent), distinct
relays (tip labels), re-send rounds (attempt byte), slots spanned, which copy landed (attempt, relay, cu_price), and what the
losing copies carried. Joined to bot/out/analysis/target_fill_position_rows.json (his 728 placed copy-lane fills, with the
contention of the trigger's slot) to ask: on CONTESTED triggers, does he send more copies, more rounds, more relays, or a
higher priority fee than on uncontested ones? Streams the file once; stdlib only. Writes target_copies.json + RESULT.md."""
import json, os, sys, collections, time
D = os.path.dirname(os.path.abspath(__file__))
SRC = '/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl'
FP = '/home/mdghlas/HFT_system/bot/out/analysis/target_fill_position_rows.json'

def pct(v, q):
    v = sorted(v); return v[min(len(v) - 1, int(q * len(v)))] if v else None
def dist(v):
    return {'n': len(v), 'p10': pct(v, .1), 'p50': pct(v, .5), 'p90': pct(v, .9), 'max': max(v) if v else None, 'mean': (sum(v) / len(v)) if v else None}

t0 = time.time()
intents = {}
n = 0
with open(SRC) as fh:
    for line in fh:
        n += 1
        try: r = json.loads(line)
        except json.JSONDecodeError: continue
        if not r.get('ours') or r.get('kind') != 'buy': continue
        sid = r.get('signal_id'); m = r.get('mint')
        key = (sid, m) if sid is not None else ('noid', m, r.get('slot'))
        it = intents.setdefault(key, {'copies': [], 'lane': r.get('lane'), 'routes': collections.Counter()})
        labels = tuple(sorted({t.get('label') or 'unlabeled' for t in (r.get('tips') or [])})) or ('none',)
        it['copies'].append({'slot': r.get('slot'), 'txi': r.get('txi'), 'landed': bool(r.get('landed')), 'attempt': r.get('attempt'),
                             'relays': labels, 'cu_price': r.get('cu_price') or 0, 'cu_limit': r.get('cu_limit'), 'tip': r.get('tip_total') or 0,
                             'sig': r.get('signature'), 'err': r.get('err'), 'nonce': r.get('nonce'), 'route': r.get('route'), 'sender_class': r.get('sender_class')})
        it['routes'][r.get('route')] += 1
print(f'read {n:,} rows, {len(intents):,} buy intents in {time.time()-t0:.0f}s', file=sys.stderr)

def lane_of(it):
    return 'copy(16)' if it['lane'] == 16 else 'snipe(1/0)' if it['lane'] in (0, 1) else f"lane{it['lane']}"
agg = collections.defaultdict(lambda: {'n_intents': 0, 'copies': [], 'relays': [], 'rounds': [], 'slots_spanned': [], 'landed_any': 0,
                                       'landed_attempt': collections.Counter(), 'landed_relay': collections.Counter(), 'landed_cu_price': [],
                                       'losing_cu_price_pos': [], 'copies_with_cu_price': 0, 'copies_total': 0, 'landed_tip': [],
                                       'relay_sets': collections.Counter(), 'n_copies_hist': collections.Counter(), 'landed_copies_per_intent': collections.Counter()})
sig_index = {}
for key, it in intents.items():
    cs = it['copies']; L = lane_of(it)
    for grp in (L, 'all'):
        a = agg[grp]; a['n_intents'] += 1; a['copies'].append(len(cs)); a['copies_total'] += len(cs)
        rel = {x for c in cs for x in c['relays']}; a['relays'].append(len(rel)); a['relay_sets'][','.join(sorted(rel))] += 1
        att = [c['attempt'] for c in cs if c['attempt'] is not None]; a['rounds'].append(len(set(att)) if att else 1)
        sl = [c['slot'] for c in cs if c['slot'] is not None]; a['slots_spanned'].append((max(sl) - min(sl)) if sl else 0)
        a['copies_with_cu_price'] += sum(1 for c in cs if c['cu_price'] > 0)
        a['n_copies_hist'][min(len(cs), 30)] += 1
        landed = [c for c in cs if c['landed']]
        a['landed_copies_per_intent'][min(len(landed), 5)] += 1
        if landed:
            a['landed_any'] += 1
            w = min(landed, key=lambda c: (c['slot'] or 0, c['txi'] or 0))
            a['landed_attempt'][str(w['attempt'])] += 1
            a['landed_relay'][','.join(w['relays'])] += 1
            a['landed_cu_price'].append(w['cu_price']); a['landed_tip'].append(w['tip'])
            a['losing_cu_price_pos'] += [c['cu_price'] for c in cs if not c['landed'] and c['cu_price'] > 0]
    for c in cs:
        if c['sig']: sig_index[c['sig'][:12]] = (key, c)

def summ(a):
    return {'n_intents': a['n_intents'], 'copies_per_intent': dist(a['copies']), 'copies_hist': dict(sorted(a['n_copies_hist'].items())),
            'distinct_relays_per_intent': dist(a['relays']), 'relay_sets_top': a['relay_sets'].most_common(12),
            'resend_rounds_per_intent': dist(a['rounds']), 'slots_spanned_per_intent': dist(a['slots_spanned']),
            'share_intents_landed': a['landed_any'] / a['n_intents'] if a['n_intents'] else None,
            'landed_copies_per_intent_hist': dict(sorted(a['landed_copies_per_intent'].items())),
            'landed_copy_attempt': dict(a['landed_attempt'].most_common(12)), 'landed_copy_relay': dict(a['landed_relay'].most_common(12)),
            'landed_copy_cu_price_microlamports': dist(a['landed_cu_price']), 'landed_copy_tip_lamports': dist(a['landed_tip']),
            'losing_copies_cu_price_when_positive': dist(a['losing_cu_price_pos']),
            'share_copies_with_priority_fee': a['copies_with_cu_price'] / a['copies_total'] if a['copies_total'] else None}
out = {'rows_read': n, 'buy_intents': len(intents), 'by_lane': {k: summ(a) for k, a in agg.items()}}

# join with his placed fills: contested vs not
rows = json.load(open(FP))
placed = [r for r in rows if r.get('k') is not None and r.get('why') is None]
joined = collections.defaultdict(lambda: {'n': 0, 'copies': [], 'rounds': [], 'relays': [], 'cu_price': [], 'tip': [], 'attempt': collections.Counter(), 'relay': collections.Counter(), 'first': 0, 'txi_gap': [], 'cu_limit': collections.Counter()})
miss = 0
for r in placed:
    hit = sig_index.get(r['sig'][:12])
    if not hit: miss += 1; continue
    key, c = hit; it = intents[key]; others = r['n_buys0'] - 1
    b = 'uncontested (0 others)' if others <= 0 else '1 other' if others == 1 else '2-3 others' if others <= 3 else '4+ others'
    for grp in (b, 'all placed'):
        j = joined[grp]; j['n'] += 1; j['copies'].append(len(it['copies']))
        att = [x['attempt'] for x in it['copies'] if x['attempt'] is not None]; j['rounds'].append(len(set(att)) if att else 1)
        j['relays'].append(len({x for cc in it['copies'] for x in cc['relays']}))
        j['cu_price'].append(c['cu_price']); j['tip'].append(c['tip']); j['attempt'][str(c['attempt'])] += 1; j['relay'][','.join(c['relays'])] += 1
        j['first'] += 1 if r['before'] == 0 else 0; j['txi_gap'].append(r['txi_gap']); j['cu_limit'][str(c['cu_limit'])] += 1
out['placed_fills_by_contention'] = {k: {'n': j['n'], 'he_was_first': j['first'] / j['n'], 'copies_per_intent': dist(j['copies']), 'rounds': dist(j['rounds']),
                                        'distinct_relays': dist(j['relays']), 'landed_cu_price': dist(j['cu_price']), 'landed_tip': dist(j['tip']),
                                        'landed_attempt': dict(j['attempt'].most_common(8)), 'landed_relay': dict(j['relay'].most_common(8)),
                                        'txi_gap': dist(j['txi_gap']), 'cu_limit': dict(j['cu_limit'].most_common(5))} for k, j in joined.items()}
out['placed_fills_unmatched'] = miss
json.dump(out, open(os.path.join(D, 'target_copies.json'), 'w'), indent=1, default=str)

L = ['# 21a — the target\'s multicast anatomy (his own decoded transactions) and what he does on contested triggers', '',
     f'Rows read {n:,}; buy intents {len(intents):,} (key = signal id + mint). A "round" = distinct values of the attempt byte inside one intent.', '',
     '## Per lane', '', '| lane | intents | INCLUDED copies/intent p50 (p90, max) | relays/intent p50 (max) | rounds p50 (p90, max) | slots spanned p50 (p90) | intents landed | landed copy attempt=0 share | landed copy relay (top) | landed cu_price p50 (p90) µlam/CU | share of copies carrying a priority fee |', '|---|---|---|---|---|---|---|---|---|---|---|']
for k, s in out['by_lane'].items():
    la = s['landed_copy_attempt']; tot = sum(la.values()) or 1
    L.append(f"| {k} | {s['n_intents']:,} | {s['copies_per_intent']['p50']} ({s['copies_per_intent']['p90']}, {s['copies_per_intent']['max']}) | {s['distinct_relays_per_intent']['p50']} ({s['distinct_relays_per_intent']['max']}) | {s['resend_rounds_per_intent']['p50']} ({s['resend_rounds_per_intent']['p90']}, {s['resend_rounds_per_intent']['max']}) | {s['slots_spanned_per_intent']['p50']} ({s['slots_spanned_per_intent']['p90']}) | {s['share_intents_landed']:.2f} | {la.get('0',0)/tot:.2f} (None {la.get('None',0)/tot:.2f}) | {list(s['landed_copy_relay'].items())[:3]} | {s['landed_copy_cu_price_microlamports']['p50']} ({s['landed_copy_cu_price_microlamports']['p90']}) | {s['share_copies_with_priority_fee']:.2f} |")
L += ['', '## His placed copy-lane fills (728, from target_fill_position_rows.json) by how contested the trigger\'s slot was', '',
      '| contention | n | he was first | included copies/intent p50 (max) | rounds p50 (max) | relays p50 | landed cu_price p50 / p90 | landed tip p50 | landed attempt | landed relay | txi gap p50 |', '|---|---|---|---|---|---|---|---|---|---|---|']
for k in ['uncontested (0 others)', '1 other', '2-3 others', '4+ others', 'all placed']:
    j = out['placed_fills_by_contention'].get(k)
    if not j: continue
    L.append(f"| {k} | {j['n']} | {j['he_was_first']:.2f} | {j['copies_per_intent']['p50']} ({j['copies_per_intent']['max']}) | {j['rounds']['p50']} ({j['rounds']['max']}) | {j['distinct_relays']['p50']} | {j['landed_cu_price']['p50']} / {j['landed_cu_price']['p90']} | {j['landed_tip']['p50']} | {j['landed_attempt']} | {j['landed_relay']} | {j['txi_gap']['p50']} |")
L += ['', f"Unmatched placed fills (signature not in decoded3): {miss}.", '']

# cu_price ladder by attempt, and tip/cu_price by relay, on the placed fills
byatt = collections.defaultdict(list); byrel = collections.defaultdict(lambda: {'cu': [], 'tip': []})
for r in placed:
    key, c = sig_index[r['sig'][:12]]
    byatt[min(c['attempt'] if c['attempt'] is not None else -1, 12)].append(c['cu_price'])
    byrel[','.join(c['relays'])]['cu'].append(c['cu_price']); byrel[','.join(c['relays'])]['tip'].append(c['tip'])
out['placed_cu_price_by_attempt'] = {str(k): dist(v) for k, v in sorted(byatt.items())}
out['placed_by_relay'] = {k: {'n': len(v['cu']), 'cu_price': dist(v['cu']), 'tip': dist(v['tip'])} for k, v in sorted(byrel.items(), key=lambda kv: -len(kv[1]['cu']))}
json.dump(out, open(os.path.join(D, 'target_copies.json'), 'w'), indent=1, default=str)
L += ['## Placed fills: priority fee of the landed copy by its attempt byte (is there a fee ladder across rounds?)', '', '| attempt | n | cu_price p10 / p50 / p90 µlam/CU |', '|---|---|---|']
for k, v in out['placed_cu_price_by_attempt'].items():
    L.append(f"| {k} | {v['n']} | {v['p10']} / {v['p50']} / {v['p90']} |")
L += ['', "## Placed fills: which relay's copy was included, and what it carried", '', '| relay (tip label; none = no tip at all) | n | cu_price p50 (p90) | tip p50 |', '|---|---|---|---|']
for k, v in out['placed_by_relay'].items():
    L.append(f"| {k} | {v['n']} | {v['cu_price']['p50']} ({v['cu_price']['p90']}) | {v['tip']['p50']} |")
open(os.path.join(D, 'RESULT_target_copies.md'), 'w').write('\n'.join(L) + '\n')
print('\n'.join(L[-40:]))
print(f'done in {time.time()-t0:.0f}s', file=sys.stderr)
