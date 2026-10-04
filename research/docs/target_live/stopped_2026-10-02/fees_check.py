import json, urllib.request, base64, time, collections, sys
sys.path.insert(0, '.')
from vault_check import b58dec, b58enc, rpc, PUMP
EV_TAG = bytes.fromhex('e445a52e51cb9a1d')
def trade_events(t):
    msg = t['transaction']['message']; keys = list(msg['accountKeys']); la = t['meta'].get('loadedAddresses') or {}; keys += la.get('writable', []) + la.get('readonly', [])
    for inner in t['meta'].get('innerInstructions') or []:
        for ix in inner['instructions']:
            if keys[ix['programIdIndex']] != PUMP: continue
            d = b58dec(ix['data'])
            if d[:8] != EV_TAG or len(d) < 16 + 217: continue
            e = d[16:]   # after the event-ix tag and the event discriminator
            sol = int.from_bytes(e[32:40], 'little'); is_buy = e[56]
            fee_bps = int.from_bytes(e[153:161], 'little'); fee = int.from_bytes(e[161:169], 'little')
            cr_bps = int.from_bytes(e[201:209], 'little'); cr_fee = int.from_bytes(e[209:217], 'little')
            yield is_buy, sol, fee_bps, fee, cr_bps, cr_fee
sigs = rpc("getSignaturesForAddress", [PUMP, {"limit": 40}])['result']
tally = collections.Counter(); n = 0
for s in sigs:
    if s.get('err') is not None: continue
    t = rpc("getTransaction", [s['signature'], {"encoding": "json", "maxSupportedTransactionVersion": 1}]).get('result')
    if not t: continue
    for is_buy, sol, fb, f, cb, cf in trade_events(t):
        n += 1; tally[(fb, cb)] += 1
        if n <= 4: print(f"{'buy ' if is_buy else 'sell'} {sol/1e9:.4f} SOL: protocol {fb} bps (fee {f}), creator {cb} bps (fee {cf}); check {f / max(sol,1) * 1e4:.1f} / {cf / max(sol,1) * 1e4:.1f} bps")
    time.sleep(0.12)
print(f'{n} trade events decoded, now (2026-10-04): (protocol bps, creator bps) -> count:', dict(tally))
