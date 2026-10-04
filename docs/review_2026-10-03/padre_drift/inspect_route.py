#!/usr/bin/env python3
"""Dump the Padre instructions of one or more transactions from a scan JSONL.

    python3 inspect_route.py <scan.jsonl> [sig-prefix ...]     (no prefix: the first row)
"""
import base64, json, struct, sys
from padre_lib import (parse_tx, key_of, b58e, PADRE, PUMP, WSOL, PUMP_GLOBAL, PADRE_ROUTE_DISC,
                       PADRE_VALIDATE_NONCE_DISC, bonding_curve, bonding_curve_v2, padre_route_check, padre_nonce)

KNOWN = {PUMP: 'PUMP', WSOL: 'WSOL', PADRE: 'PADRE', PUMP_GLOBAL: 'pump_global'}
for name, b58 in [('System', '11111111111111111111111111111111'), ('Token', 'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA'),
                  ('Token22', 'TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb'), ('ATA', 'ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL'),
                  ('pump_event_auth', 'Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1'), ('pump_fee_config', '8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt'),
                  ('PFEE', 'pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ'), ('pump_gva', 'Hq2wp8uJ9jCPsYgNHex8RtqdvMPfVGoYwjvF1ATiwn2Y'),
                  ('ComputeBudget', 'ComputeBudget111111111111111111111111111111'), ('PAMM', 'pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA')]:
    from padre_lib import b58d
    KNOWN[b58d(b58)] = name

def label(k, mint=None):
    if k is None:
        return '<ALT>'
    if k in KNOWN:
        return KNOWN[k]
    s = b58e(k)
    if mint is not None:
        if k == mint:
            return 'MINT ' + s[:8]
        if k == bonding_curve(mint):
            return 'BONDING_CURVE ' + s[:8]
        if k == bonding_curve_v2(mint):
            return 'BONDING_CURVE_V2 ' + s[:8]
    return s[:10] + '…'

def dump(row):
    tx = parse_tx(base64.b64decode(row['wire']))
    print('=' * 100)
    print(row['run'], row['stream'], row['sig'][:20], 'slot', row.get('slot'), 'env', tx['envelope'], 'header', tx['header'],
          'nkeys', len(tx['keys']), 'lookups', len(tx['lookups']), 'v1cfg', tx['v1_config'], 'err', row.get('err'))
    print('nonce', padre_nonce(tx), 'payer', b58e(tx['keys'][0])[:10])
    for i, (p, acc, d) in enumerate(tx['ixs']):
        prog = key_of(tx, p)
        print('  ix%d prog %s nacc %d dlen %d data %s' % (i, label(prog), len(acc), len(d), d.hex()[:80]))
        if prog == PADRE and d[:8] == PADRE_ROUTE_DISC:
            print('    ROUTE data:', d.hex())
            # try to guess the mint: the account that has bonding_curve(k) also in the list
            ks = [key_of(tx, a) for a in acc]
            mint = None
            for k in ks:
                if k is not None and k not in KNOWN and bonding_curve(k) in ks:
                    mint = k; break
            for j, a in enumerate(acc):
                k = key_of(tx, a)
                print('      ta[%2d] = idx %3d %s' % (j, a, label(k, mint)))
            ex, info = padre_route_check(tx, acc, d)
            print('    padre_route exit:', ex, info if ex != 'OK' else {k: (b58e(v) if isinstance(v, bytes) else v) for k, v in info.items()})
    if row.get('events'):
        for e in row['events']:
            print('    TradeEvent', e)
    if row.get('padre_ix_names'):
        print('    logs ix names', row['padre_ix_names'])

rows = [json.loads(l) for l in open(sys.argv[1]) if l.startswith('{"run"')]
prefixes = sys.argv[2:]
if not prefixes:
    dump(rows[0])
else:
    for r in rows:
        if any(r['sig'].startswith(p) for p in prefixes):
            dump(r)
