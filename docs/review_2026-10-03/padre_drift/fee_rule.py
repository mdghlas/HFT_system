#!/usr/bin/env python3
"""The Padre platform-fee block of the 2026-10 Route forms: what the three extra accounts are,
what the u16 at `len-5` is, and the exact size rule, verified against the TradeEvent and the
lamport balances of every landed WS copy.

    python3 fee_rule.py <scan.jsonl>
"""
import base64, collections, json, struct, sys
from padre_lib import (parse_tx, key_of, b58e, b58d, PADRE, PUMP, WSOL, PADRE_ROUTE_DISC, bonding_curve, u64_at)

rows = {}
for l in open(sys.argv[1]):
    if not l.startswith('{"run"'):
        continue
    r = json.loads(l)
    if 'wire' not in r:
        continue
    if r['sig'] not in rows or (rows[r['sig']]['stream'] != 'ws' and r['stream'] == 'ws'):
        rows[r['sig']] = r

C = collections.defaultdict(collections.Counter)
fee_wallets = collections.Counter()
ratio_rows = []
by_wallet = collections.defaultdict(collections.Counter)
first_last = {}
for sig, r in rows.items():
    tx = parse_tx(base64.b64decode(r['wire']))
    for i, (p, acc, d) in enumerate(tx['ixs']):
        if key_of(tx, p) != PADRE or d[:8] != PADRE_ROUTE_DISC:
            continue
        L = len(d)
        if not ((L == 60 and d[36:39] == b'\x05\x18\x01') or (L == 51 and d[27:30] == b'\x05\x17\x01')):
            continue
        buy = L == 60
        n = len(acc)
        keys = [key_of(tx, a) for a in acc]
        form = ('buy' if buy else 'sell', n, tx['envelope'])
        bps = struct.unpack('<H', d[L - 5:L - 3])[0]
        C[form]['bps=%d' % bps] += 1
        C[form]['tail=%s' % d[L - 5:].hex()] += 1
        C[form]['n_pre=%d' % struct.unpack('<I', d[8:12])[0]] += 1
        by_wallet[b58e(tx['keys'][0])][form] += 1
        fl = first_last.setdefault(form, [r['unix'], r['unix']])
        fl[0] = min(fl[0], r['unix']); fl[1] = max(fl[1], r['unix'])
        base = 36 if buy else 33
        if n == base + 3:
            # positions 0..base-2 must equal the old list's; the old last account (WSOL) moves
            ws_old_last = keys[base - 1]
            C[form]['ta[base-2]==ta[6] %s' % (keys[base - 2] == keys[6])] += 1   # the user's temp WSOL account
            C[form]['ta[base-1] (new fee wallet)==%s' % b58e(keys[base - 1])[:8]] += 1
            C[form]['ta[base]==WSOL %s' % (keys[base] == WSOL)] += 1
            C[form]['ta[base+1]==ta[6] %s' % (keys[base + 1] == keys[6])] += 1
            C[form]['ta[base+2]==WSOL %s' % (keys[base + 2] == WSOL)] += 1
            fee_wallets[b58e(keys[base - 1])] += 1
            # is the fee wallet a signer / writable?  index in the static keys and the header
            idx = acc[base - 1]
            h = tx['header']; nk = len(tx['keys'])
            writable = (idx < h[0] - h[1]) or (h[0] <= idx < nk - h[2])
            C[form]['fee wallet writable %s' % writable] += 1
        elif n == base:
            C[form]['ta[base-2]==ta[6] %s' % (keys[base - 2] == keys[6])] += 1
            C[form]['ta[base-1]==WSOL %s' % (keys[base - 1] == WSOL)] += 1
        # size rule vs the TradeEvent
        if r['stream'] != 'ws' or r.get('err') is not None:
            continue
        evs = [e for e in r.get('events') or [] if e['ix'] == i]
        if len(evs) != 1:
            C[form]['events=%d' % len(evs)] += 1
            continue
        e = evs[0]
        if buy:
            declared = u64_at(d, 14)
            curve_total = e['sol'] + e['fee'] + e['creator_fee']
            # candidate rules for Padre's cut
            fee_floor = declared * bps // 10000
            fee_ceil = -(-declared * bps // 10000)
            C[form]['declared-floor(declared*bps/1e4)==curve_total %s' % (declared - fee_floor == curve_total)] += 1
            C[form]['declared-ceil(declared*bps/1e4)==curve_total %s' % (declared - fee_ceil == curve_total)] += 1
            C[form]['declared==curve_total %s' % (declared == curve_total)] += 1
            diff = declared - fee_floor - curve_total
            if diff:
                C[form]['diff=%d' % diff] += 1
            ratio_rows.append((form, declared, curve_total, bps))
        else:
            C[form]['sell tokens exact %s' % (u64_at(d, 30) == e['tokens'])] += 1
        # lamport flow to the fee wallet (WS meta pre/post balances, static index)
        if n == base + 3 and r.get('pre') and r.get('post'):
            idx = acc[base - 1]
            delta = r['post'][idx] - r['pre'][idx]
            if buy:
                declared = u64_at(d, 14)
                C[form]['fee wallet +lamports == declared*bps/1e4 (floor) %s' % (delta == declared * bps // 10000)] += 1
            else:
                # on a sell Padre's cut comes out of the SOL received: quote_amount - fee - creator_fee
                net = e['sol'] - e['fee'] - e['creator_fee']
                C[form]['fee wallet +lamports == floor(net_sol*bps/1e4) %s' % (delta == net * bps // 10000)] += 1
                C[form]['fee wallet +lamports == floor(sol*bps/1e4) %s' % (delta == e['sol'] * bps // 10000)] += 1
                if delta not in (net * bps // 10000,):
                    C[form]['sell fee delta-floor(net*bps)=%d' % (delta - net * bps // 10000)] += 1

for form in sorted(C):
    print(form)
    for k, v in sorted(C[form].items()):
        print('    %-70s %d' % (k, v))
print('\nfee wallets:', fee_wallets.most_common(5))
print('\nfirst/last unix per form:')
import datetime
for f, (a, b) in sorted(first_last.items()):
    print('  ', f, datetime.datetime.utcfromtimestamp(a / 1e9).isoformat()[:19], datetime.datetime.utcfromtimestamp(b / 1e9).isoformat()[:19])
print('\nwallets with an old-form (base-count) Route:')
for w, c in by_wallet.items():
    if any(f[1] in (36, 33) and not (f[0] == 'sell' and f[1] == 36) for f in c):
        print('  ', w[:12], dict(c))
print('\nwallets total', len(by_wallet))
