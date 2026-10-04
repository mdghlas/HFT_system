#!/usr/bin/env python3
"""The fix, measured: the old rule (`padre_route_check`) against the fixed one (`padre_route_fixed`,
a line-by-line mirror of fix.diff) on every Padre Route of the three samples, the size each one
publishes against the frame's own TradeEvent, and the Rust tests' cases emulated on the fixture.

    python3 verify_fix.py
"""
import base64, collections, json, struct
from padre_lib import (parse_tx, key_of, b58e, PADRE, PADRE_ROUTE_DISC, padre_route_check, padre_route_fixed, padre_nonce)

def rows_of(path):
    rows = {}
    for l in open(path):
        if not l.startswith('{"run"'):
            continue
        r = json.loads(l)
        if 'wire' not in r:
            continue
        if r['sig'] not in rows or (rows[r['sig']]['stream'] != 'ws' and r['stream'] == 'ws'):
            rows[r['sig']] = r
    return rows

for label, path in [('2026-09-20 08:43-08:52Z', 'old_padre.jsonl'), ('2026-09-21 11:00-11:24Z', 'old_padre_0921T11.jsonl'),
                    ('2026-10-03 12:26-14:09Z', 'today_padre.jsonl')]:
    rows = rows_of(path)
    V = collections.Counter(); S = collections.Counter()
    for sig, r in rows.items():
        tx = parse_tx(base64.b64decode(r['wire']))
        for i, (p, acc, d) in enumerate(tx['ixs']):
            if key_of(tx, p) != PADRE or d[:8] != PADRE_ROUTE_DISC:
                continue
            old, _ = padre_route_check(tx, acc, d)
            new, info = padre_route_fixed(tx, acc, d, dedup_present=padre_nonce(tx) is not None)
            sol_form = (len(d) == 60 and d[36:39] == b'\x05\x18\x01') or (len(d) == 51 and d[27:30] == b'\x05\x17\x01')
            V[('SOL form' if sol_form else 'other Route', 'old ' + ('Trade' if old == 'OK' else old), 'new ' + new)] += 1
            if new != 'Trade' or r['stream'] != 'ws' or r.get('err') is not None:
                continue
            evs = [e for e in r.get('events') or [] if e['ix'] == i]
            if len(evs) != 1:
                S['no single event'] += 1
                continue
            e = evs[0]
            if info['side'] == 'buy':
                tot = e['sol'] + e['fee'] + e['creator_fee']
                tag = 'exact' if info['size'] == tot else ('over' if info['size'] > tot else 'under')
                S['buy fee=%d %s%s' % (info['fee_bps'], tag, ' (creator fee 0)' if e['creator_fee'] == 0 else '')] += 1
            else:
                S['sell fee=%d %s' % (info['fee_bps'], 'exact' if info['size'] == e['tokens'] else 'MISMATCH')] += 1
            S['side ok' if (e['is_buy'] == (info['side'] == 'buy')) else 'SIDE MISMATCH'] += 1
            S['mint ok' if e['mint'] == b58e(info['mint']) else 'MINT MISMATCH'] += 1
            S['user ok' if e['user'] == b58e(info['user']) else 'USER MISMATCH'] += 1
    print('==', label, '— distinct transactions', len(rows))
    for k, v in sorted(V.items(), key=lambda x: -x[1]):
        print('   %5d  %s' % (v, ' | '.join(k)))
    print('   published sizes vs the frame\'s TradeEvent (landed WS copies):')
    for k, v in sorted(S.items()):
        print('   %5d  %s' % (v, k))

# the bot's own 160 rows of 2026-10-03
mapped = json.load(open('bot_padre_rows_mapped.json'))
today = rows_of('today_padre.jsonl')
B = collections.Counter()
for m in mapped:
    r = today.get(m['sig'])
    tx = parse_tx(base64.b64decode(r['wire']))
    for i, (p, acc, d) in enumerate(tx['ixs']):
        if key_of(tx, p) == PADRE and d[:8] == PADRE_ROUTE_DISC:
            new, info = padre_route_fixed(tx, acc, d, listed={b58e(tx['keys'][0]) and tx['keys'][0]}, dedup_present=padre_nonce(tx) is not None)
            B[(m['ev'], new, info.get('side'))] += 1
print('\n== the bot\'s 160 Padre rows of 2026-10-03 under the fixed rule (listed = the lead):')
for k, v in sorted(B.items(), key=lambda x: -x[1]):
    print('   %5d  %s' % (v, k))
print('   distinct signatures', len({m['sig'] for m in mapped}))

# the Rust tests' cases, emulated on the fixture
print('\n== fixture cases (expected by the Rust tests):')
for l in open('fixture.jsonl'):
    rec = json.loads(l)
    tx = parse_tx(base64.b64decode(rec['wire_b64']))
    i = rec['route_ix']
    p, acc, d = tx['ixs'][i]
    ev = rec['trade_event']
    v, info = padre_route_fixed(tx, acc, d)
    exp = (ev['sol_amount'] + ev['fee'] + ev['creator_fee']) if ev['is_buy'] else ev['token_amount']
    print('   %-14s %s size %s expected %s  cut %s fee wallet credit %s  lta %s' % (
        rec['form'], v, info.get('size'), exp, (rec['declared'] - info['size']) if ev['is_buy'] else '-', rec['fee_wallet_lamports'],
        'ok' if b58e(info['lta']) == rec['lead_token_account'] else 'MISMATCH'))
    if rec['fee_bps']:
        n = len(acc)
        d50 = bytearray(d); d50[len(d) - 5] = 50
        d0 = bytearray(d); d0[len(d) - 5] = 0
        a2 = bytearray(acc); a2[n - 2] = acc[n - 4]
        a1 = bytearray(acc); a1[n - 1] = acc[n - 4]
        cases = [('50 bps', acc, bytes(d50), 'Unknown'), ('0 bps with the block', acc, bytes(d0), 'LayoutDrift'),
                 ('n-1 accounts', acc[:-1], d, 'LayoutDrift'), ('ta[n-2] != ta[6]', bytes(a2), d, 'LayoutDrift'),
                 ('ta[n-1] != WSOL', bytes(a1), d, 'LayoutDrift')]
        for name, a, dd, want in cases:
            got, _ = padre_route_fixed(tx, a, dd)
            print('      %-22s -> %-12s %s' % (name, got, 'as the test expects' if got == want else 'TEST WOULD FAIL (want %s)' % want))
