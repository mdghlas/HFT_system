#!/usr/bin/env python3
"""Census of Padre Route instructions in a scan JSONL (deduplicated by signature; WS copy preferred
because it carries meta).  Per (envelope, data len, marker, n accounts): count and the
`padre_route` exit; for the two SOL forms, which positions hold the mint / curve / user / PUMP /
WSOL / bonding-curve-v2 and whether the size matches the TradeEvent.

    python3 census.py <scan.jsonl> [--listed bot/data/follow_list.json]
"""
import base64, collections, json, sys
from padre_lib import (parse_tx, key_of, b58e, b58d, PADRE, PUMP, WSOL, PUMP_GLOBAL, PADRE_ROUTE_DISC,
                       bonding_curve, bonding_curve_v2, padre_route_check, u64_at)

rows = {}
for l in open(sys.argv[1]):
    if not l.startswith('{"run"'):
        continue
    r = json.loads(l)
    if 'wire' not in r:
        continue
    prev = rows.get(r['sig'])
    if prev is None or (prev['stream'] != 'ws' and r['stream'] == 'ws'):
        if prev is not None:
            r['also'] = prev['stream']
        rows[r['sig']] = r
    elif prev is not None:
        prev['also'] = r['stream']

forms = collections.Counter()
exits = collections.Counter()
exits_by_form = collections.defaultdict(collections.Counter)
env = collections.Counter()
errs = collections.Counter()
pos = collections.defaultdict(collections.Counter)
size_check = collections.defaultdict(collections.Counter)
examples = {}
for sig, r in rows.items():
    tx = parse_tx(base64.b64decode(r['wire']))
    env[tx['envelope']] += 1
    errs[json.dumps(r.get('err'))[:40] if r['stream'] == 'ws' else 'preproc-no-meta'] += 1
    for i, (p, acc, d) in enumerate(tx['ixs']):
        if key_of(tx, p) != PADRE or d[:8] != PADRE_ROUTE_DISC:
            continue
        L = len(d)
        marker = d[36:39].hex() if L == 60 else (d[27:30].hex() if L == 51 else '-')
        form = (tx['envelope'], L, marker, len(acc))
        forms[form] += 1
        ex, info = padre_route_check(tx, acc, d)
        exits[ex] += 1
        exits_by_form[form][ex] += 1
        examples.setdefault(form, sig)
        if L in (60, 51) and marker in ('051801', '051701'):
            keys = [key_of(tx, a) for a in acc]
            # positions of the well-known accounts
            def where(k):
                return tuple(j for j, x in enumerate(keys) if x == k)
            mint = None
            for k in keys:
                if k is not None and k not in (PUMP, WSOL, PUMP_GLOBAL) and bonding_curve(k) in keys:
                    mint = k
                    break
            fk = (L, len(acc), tx['envelope'])
            pos[fk]['mint@' + str(where(mint) if mint else None)] += 1
            if mint:
                pos[fk]['curve@' + str(where(bonding_curve(mint)))] += 1
                pos[fk]['curve_v2@' + str(where(bonding_curve_v2(mint)))] += 1
            pos[fk]['PUMP@' + str(where(PUMP))] += 1
            pos[fk]['WSOL@' + str(where(WSOL))] += 1
            pos[fk]['payer@' + str(where(tx['keys'][0]))] += 1
            pos[fk]['nkeys_static=%d' % len(tx['keys'])] += 1
            # size vs TradeEvent (WS only)
            evs = [e for e in r.get('events') or [] if e['ix'] == i]
            if r['stream'] == 'ws' and r.get('err') is None:
                if len(evs) != 1:
                    size_check[fk]['events=%d' % len(evs)] += 1
                else:
                    e = evs[0]
                    buy = (L == 60)
                    size = u64_at(d, 14 if buy else 30)
                    if buy:
                        tot = e['sol'] + e['fee'] + e['creator_fee']
                        tag = 'exact' if size == tot else ('declared>exec' if size > tot else 'declared<exec')
                        size_check[fk]['buy ' + tag] += 1
                        size_check[fk]['buy pre==leg %s' % (u64_at(d, 14) == u64_at(d, 39))] += 1
                    else:
                        tag = 'exact' if size == e['tokens'] else ('declared>exec' if size > e['tokens'] else 'declared<exec')
                        size_check[fk]['sell ' + tag] += 1
                        size_check[fk]['sell pre==0 %s' % (u64_at(d, 13) == 0)] += 1
                    size_check[fk]['side ok %s' % (e['is_buy'] == buy)] += 1
                    size_check[fk]['event user == ta0 %s' % (e['user'] == b58e(keys[0]) if keys[0] else None)] += 1
                    size_check[fk]['event mint == mint %s' % (mint is not None and e['mint'] == b58e(mint))] += 1
                    size_check[fk]['quote %s' % ('SOL' if e.get('quote_mint') in (None, '11111111111111111111111111111111', b58e(WSOL)) else e.get('quote_mint'))] += 1

print('transactions (distinct sigs):', len(rows), dict(env))
print('ws err:', dict(errs))
print('\nRoute forms (envelope, data len, marker, n accounts) -> n, exits:')
for f, n in sorted(forms.items(), key=lambda x: (-x[1])):
    print('  ', f, n, dict(exits_by_form[f]), 'e.g.', examples[f][:16])
print('\nexits overall:', dict(exits))
print('\nSOL-form account positions:')
for fk in sorted(pos):
    print('  ', fk, dict(sorted(pos[fk].items())))
print('\nSOL-form size / side / user checks vs TradeEvent (landed WS copies):')
for fk in sorted(size_check):
    print('  ', fk, dict(sorted(size_check[fk].items())))
