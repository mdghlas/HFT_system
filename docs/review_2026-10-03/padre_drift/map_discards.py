#!/usr/bin/env python3
"""Every Padre row the bot logged on 2026-10-03 (triggers_*.jsonl: discard + duplicate) → the
`padre_route` exit our emulation fires on the same transaction, by (run, stream, signature).

    python3 map_discards.py <scan.jsonl> <out_tiers_smoke dir>
"""
import base64, collections, glob, json, sys
from padre_lib import parse_tx, key_of, PADRE, PADRE_ROUTE_DISC, padre_route_check, padre_nonce, b58e

scan = collections.defaultdict(dict)    # (run, stream) -> sig -> row
for l in open(sys.argv[1]):
    if l.startswith('{"run"'):
        r = json.loads(l)
        if 'wire' in r:
            scan[(r['run'], r['stream'])][r['sig']] = r

res = collections.Counter()
per_row = []
for tf in sorted(glob.glob(sys.argv[2] + '/run_*/triggers_*.jsonl')):
    run = tf.split('/')[-2]
    for line in open(tf):
        if '"padre"' not in line:
            continue
        o = json.loads(line)
        if o.get('terminal') != 'padre':
            continue
        stream = {'Ws': 'ws', 'Preproc': 'preproc'}.get(o['stream'], o['stream'])
        r = scan[(run, stream)].get(o['sig'])
        if r is None:
            res[(o['ev'], o.get('discard'), 'NOT FOUND in frames')] += 1
            continue
        tx = parse_tx(base64.b64decode(r['wire']))
        exits = []
        for (p, acc, d) in tx['ixs']:
            if key_of(tx, p) == PADRE and d[:8] == PADRE_ROUTE_DISC:
                ex, info = padre_route_check(tx, acc, d)
                exits.append('%s(len %d, %d accts)' % (ex, len(d), len(acc)))
        nonce = padre_nonce(tx)
        ok_nonce = (o.get('dedup_nonce') is None) or (o['dedup_nonce'] == nonce)
        res[(o['ev'], o.get('discard'), tx['envelope'], ' + '.join(exits) or 'no Route', 'nonce ok' if ok_nonce else 'NONCE MISMATCH')] += 1
        per_row.append(dict(run=run, stream=stream, ev=o['ev'], discard=o.get('discard'), sig=o['sig'], lead=o.get('lead'), exits=exits, nonce=nonce))

for k, v in sorted(res.items(), key=lambda x: -x[1]):
    print(v, k)
print('rows', sum(res.values()), 'distinct sigs', len({r['sig'] for r in per_row}))
json.dump(per_row, open('bot_padre_rows_mapped.json', 'w'), indent=0)
