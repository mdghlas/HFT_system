#!/usr/bin/env python3
"""What did the buyers AHEAD of us pay?  For every `buy_landed` line of a run, find each `buyers_ahead` (slot, txi) in
the recorded LaserStream frames and read its ComputeBudget instructions (SetComputeUnitLimit = tag 2 ‖ u32, SetComputeUnitPrice =
tag 3 ‖ u64 micro-lamports per CU), the fee payer, and whether a Jito tip account is among its keys.  Ours and the lead's
are read the same way.  Streams the .hftf files (kind 3 = SubscribeUpdate prost bytes) with a minimal protobuf walker;
stdlib only.  Usage: buyers_ahead_fees.py <run_out_dir> [--since <stamp>]  → prints a table and writes buyers_ahead_fees.json.
"""
import sys, os, glob, gzip, struct, json, collections

ALPHABET = b'123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58(b):
    n = int.from_bytes(b, 'big'); out = b''
    while n:
        n, r = divmod(n, 58); out = ALPHABET[r:r+1] + out
    return (b'1' * (len(b) - len(b.lstrip(b'\0'))) + out).decode()

COMPUTE_BUDGET = 'ComputeBudget111111111111111111111111111111'
JITO_TIPS = {'96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5', 'HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe', 'Cw8CFyi9MdxqrzR7ne83T3Qi4W4iq5G4eYBv5e1jn7Tp', 'ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49', 'DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh', 'ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt', 'DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL', '3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT'}

def records(path):
    opener = gzip.open if path.endswith('.gz') else open
    with opener(path, 'rb') as fh:
        head = fh.read(7)
        if head[:4] != b'HFTF':
            return
        while True:
            raw = fh.read(4)
            if len(raw) < 4:
                return
            (ln,) = struct.unpack('<I', raw)
            body = fh.read(ln)
            if len(body) < ln:
                return
            yield body[0], body[25:]

def varint(b, i):
    r = 0; s = 0
    while True:
        c = b[i]; i += 1
        r |= (c & 0x7f) << s
        if c < 0x80:
            return r, i
        s += 7

def fields(b):
    """(field number, wire type, value) for a protobuf message; value = int for varint, bytes for length-delimited."""
    i = 0; n = len(b)
    while i < n:
        key, i = varint(b, i)
        f, wt = key >> 3, key & 7
        if wt == 0:
            v, i = varint(b, i); yield f, wt, v
        elif wt == 2:
            ln, i = varint(b, i); yield f, wt, b[i:i+ln]; i += ln
        elif wt == 1:
            yield f, wt, b[i:i+8]; i += 8
        elif wt == 5:
            yield f, wt, b[i:i+4]; i += 4
        else:
            return

def sub(b, num):
    return [v for f, wt, v in fields(b) if f == num and wt == 2]

def decode_update(payload):
    """slot, txi, signature, account keys, compiled instructions (program index, data) — or None."""
    tx_upd = sub(payload, 4)
    if not tx_upd:
        return None
    slot = next((v for f, wt, v in fields(tx_upd[0]) if f == 2 and wt == 0), 0)
    info = sub(tx_upd[0], 1)
    if not info:
        return None
    info = info[0]
    sig = next((v for f, wt, v in fields(info) if f == 1 and wt == 2), b'')
    txi = next((v for f, wt, v in fields(info) if f == 5 and wt == 0), None)
    tx = sub(info, 3)
    if not tx:
        return None
    msg = sub(tx[0], 2)
    if not msg:
        return None
    msg = msg[0]
    keys = [b58(k) for k in sub(msg, 2)]
    ixs = []
    for ix in sub(msg, 4):
        pidx = next((v for f, wt, v in fields(ix) if f == 1 and wt == 0), None)
        data = next((v for f, wt, v in fields(ix) if f == 3 and wt == 2), b'')
        ixs.append((pidx, data))
    # v1 (SIMD-0385): the budget sits in the message's TransactionConfig (field 7): priority_fee = 1, compute_unit_limit = 2
    cfg = sub(msg, 7)
    v1 = None
    if cfg:
        v1 = {'priority_fee': next((v for f, wt, v in fields(cfg[0]) if f == 1 and wt == 0), None),
              'compute_unit_limit': next((v for f, wt, v in fields(cfg[0]) if f == 2 and wt == 0), None)}
    return slot, txi, b58(sig), keys, ixs, v1

def budget(keys, ixs):
    limit = price = None
    for pidx, data in ixs:
        if pidx is None or pidx >= len(keys) or keys[pidx] != COMPUTE_BUDGET or not data:
            continue
        if data[0] == 2 and len(data) >= 5:
            limit = struct.unpack('<I', data[1:5])[0]
        elif data[0] == 3 and len(data) >= 9:
            price = struct.unpack('<Q', data[1:9])[0]
    return limit, price

def main():
    run = sys.argv[1]
    since = sys.argv[sys.argv.index('--since') + 1] if '--since' in sys.argv else None
    want = {}   # (slot, txi) -> role
    fills = []
    for live in sorted(glob.glob(os.path.join(run, 'live_*.jsonl'))):
        if since and os.path.basename(live) < f'live_{since}.jsonl':
            continue
        for line in open(live):
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                continue
            if r.get('event') != 'buy_landed':
                continue
            fills.append(r)
            want[(r['fill_slot'], r['fill_txi'])] = ('us', r['intent_id'])
            if r.get('trigger_slot') is not None and r.get('lead_txi') is not None:
                want[(r['trigger_slot'], r['lead_txi'])] = ('lead', r['intent_id'])
            for x in r.get('buyers_ahead', []):
                if len(x) == 3:
                    want[(x[0], x[1])] = ('ahead', r['intent_id'])
                else:
                    want[(r['fill_slot'], x[0])] = ('ahead', r['intent_id'])
    slots = {s for s, _ in want}
    found = {}
    frames = sorted(glob.glob(os.path.join(run, 'frames', 'laser_*.hftf*')))
    for fpath in frames:
        for kind, payload in records(fpath):
            if kind != 3:
                continue
            d = decode_update(payload)
            if not d:
                continue
            slot, txi, sig, keys, ixs, v1 = d
            if slot not in slots or (slot, txi) not in want:
                continue
            limit, price = budget(keys, ixs)
            tip = any(k in JITO_TIPS for k in keys)
            rec = {'sig': sig, 'payer': keys[0] if keys else None, 'cu_limit': limit, 'cu_price': price, 'jito_tip': tip, 'v1': v1,
                   'lamports_priority': (limit or 200_000) * (price or 0) / 1e6}
            if v1 and v1.get('priority_fee') is not None:
                # SIMD-0385 carries a flat priority fee in LAMPORTS (no per-CU price); shown as an equivalent per-CU price
                lim = v1.get('compute_unit_limit') or limit or 200_000
                rec['lamports_priority'] = v1['priority_fee']
                rec['cu_price'] = int(v1['priority_fee'] * 1e6 / lim)
                rec['cu_limit'] = lim
            found[(slot, txi)] = rec
    out = []
    for r in fills:
        iid = r['intent_id']
        ours = found.get((r['fill_slot'], r['fill_txi']))
        lead = found.get((r.get('trigger_slot'), r.get('lead_txi')))
        ahead = []
        for x in r.get('buyers_ahead', []):
            key = (x[0], x[1]) if len(x) == 3 else (r['fill_slot'], x[0])
            a = found.get(key)
            ahead.append({'slot': key[0], 'txi': key[1], 'user': x[-1], **(a or {'cu_price': None})})
        out.append({'intent_id': iid, 'lane': r.get('lane'), 'slots_behind': r.get('slots_behind'), 'fill_txi': r['fill_txi'], 'ours': ours, 'lead': lead, 'ahead': ahead})
    # the table
    print(f'{len(fills)} fills, {len(found)} of {len(want)} transactions found in {len(frames)} frame files')
    print('intent lane behind  ours(µlam/CU, lamports)   lead(µlam/CU)   buyers ahead: µlam/CU (jito?)')
    prices_ahead = []
    for o in out:
        ours = o['ours'] or {}
        lead = o['lead'] or {}
        ah = ' '.join((f"{(a.get('cu_price') or 0)/1e6:.1f}M{'J' if a.get('jito_tip') else ''}{'v1' if a.get('v1') else ''}" if a.get('cu_price') is not None else ('0(v1)' if a.get('v1') else '0')) for a in o['ahead'])
        for a in o['ahead']:
            if a.get('cu_price') is not None:
                prices_ahead.append(a['cu_price'])
        print(f"{o['intent_id']:>6} {o['lane']:>4} {o['slots_behind']!s:>6}  {(ours.get('cu_price') or 0)/1e6:>6.1f}M {ours.get('lamports_priority', 0)/1e9:.5f}   {(lead.get('cu_price') or 0)/1e6:>6.1f}M   {ah}")
    if prices_ahead:
        p = sorted(prices_ahead)
        print(f"\nbuyers ahead of us: n {len(p)}, µlam/CU p10 {p[len(p)//10]/1e6:.1f}M p50 {p[len(p)//2]/1e6:.1f}M p90 {p[int(len(p)*0.9)]/1e6:.1f}M; share above ours (12.86M) {sum(1 for x in p if x > 12_857_142)/len(p):.2f}")
    json.dump(out, open(os.path.join(run, 'buyers_ahead_fees.json'), 'w'), indent=1)

if __name__ == '__main__':
    main()
