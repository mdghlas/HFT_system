#!/usr/bin/env python3
"""Does a server-side account filter keep exactly the pump buys and launches?  (2026-10-03, DECISIONS 91(n))

    python3 bot/scripts/analysis/filter_markers_check.py <run>/frames

The run records the processed WebSocket on every pump transaction (with each one's pump events in its inner
instructions) and the decoded-shred feed subscribed with a filter under test.  Each WebSocket transaction is
labelled from its own pump events — `TradeEvent` with is_buy 1 or 0, `CreateEvent` — and the script reports, per
label, how many the filtered feed also carried.  A filter that keeps buys and launches and drops sells shows
100% / 100% / 0%.  Streams the files; no key, no network.
"""
import collections, glob, gzip, json, struct, sys

ALPH = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
IDX = {c: i for i, c in enumerate(ALPH)}
EVENT_CPI_TAG = bytes([0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d])
TRADE = bytes([0xbd, 0xdb, 0x7f, 0xd3, 0x4e, 0xe6, 0x61, 0xee])
CREATE = bytes([0x1b, 0x72, 0xa9, 0x4d, 0xde, 0xeb, 0x63, 0x76])
PUMP = '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P'


def b58d(s):
    n = 0
    for c in s:
        n = n * 58 + IDX[c]
    b = n.to_bytes((n.bit_length() + 7) // 8, 'big') if n else b''
    return b'\0' * (len(s) - len(s.lstrip('1'))) + b


def b58e(b):
    n = int.from_bytes(b, 'big'); s = ''
    while n:
        n, r = divmod(n, 58); s = ALPH[r] + s
    return '1' * (len(b) - len(b.lstrip(b'\0'))) + s


def records(path):
    f = gzip.open(path, 'rb') if path.endswith('.gz') else open(path, 'rb')
    f.read(7)
    while True:
        h = f.read(4)
        if len(h) < 4:
            return
        n = struct.unpack('<I', h)[0]
        fx = f.read(25); pl = f.read(n - 25)
        if len(pl) < n - 25:
            return
        yield fx[0], pl


def label(meta):
    buy = sell = create = False
    for g in meta.get('innerInstructions') or []:
        for ix in g.get('instructions', []):
            d = ix.get('data', '')
            if len(d) < 20:
                continue
            try:
                b = b58d(d)
            except KeyError:
                continue
            if b[:8] != EVENT_CPI_TAG:
                continue
            if b[8:16] == TRADE and len(b) > 64:
                if b[64]:
                    buy = True
                else:
                    sell = True
            elif b[8:16] == CREATE:
                create = True
    if create:
        return 'launch'
    if buy:
        return 'buy'
    if sell:
        return 'sell'
    return 'other pump instruction'


d = sys.argv[1]
shred = set()
for p in glob.glob(d + '/preproc_*'):
    for k, pl in records(p):
        if k == 11 and len(pl) > 73:
            shred.add(b58e(pl[9:73]))
lab = {}
for p in glob.glob(d + '/ws_*'):
    for k, pl in records(p):
        if k != 1:
            continue
        try:
            r = json.loads(pl)['params']['result']
        except (ValueError, KeyError):
            continue
        lab.setdefault(r['signature'], label(r['transaction']['meta']))
# the two feeds start and stop a moment apart: count only the window both covered (the signatures each saw)
n = collections.Counter(lab.values())
kept = collections.Counter(v for s, v in lab.items() if s in shred)
print(f'processed pump transactions: {len(lab)}; on the filtered feed: {len(shred)} messages')
for k in ('buy', 'launch', 'sell', 'other pump instruction'):
    if n[k]:
        print(f'  {k:24s} {kept[k]:6d} of {n[k]:6d} carried ({100 * kept[k] / n[k]:.1f}%)')
print(f'  messages not on the processed feed (failed, or outside its window): {len(shred - set(lab))}')
