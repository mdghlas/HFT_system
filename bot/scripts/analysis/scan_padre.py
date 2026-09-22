#!/usr/bin/env python3
"""Stream the HFTF recording, pull out every transaction with a top-level Padre instruction.

Writes one JSON line per matching transaction to padre_txs.jsonl.  Streams: never holds
more than one record.
"""
import gzip, struct, json, base64, sys, os

REC = '/home/mdghlas/HFT_system/bot/out/rec10_20260919T084649Z/frames/ws_20260919T080000Z.hftf.gz'
OUT = '/tmp/claude-1000/-home-mdghlas-HFT-system/d7c30540-f3d9-4a8a-9a45-347dfe7d1615/scratchpad/padre_txs.jsonl'

B58 = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
B58I = {c: i for i, c in enumerate(B58)}


def b58enc(b):
    n = int.from_bytes(b, 'big')
    s = ''
    while n:
        n, r = divmod(n, 58)
        s = B58[r] + s
    pad = 0
    for c in b:
        if c == 0:
            pad += 1
        else:
            break
    return '1' * pad + s


def b58dec(s):
    n = 0
    for c in s:
        n = n * 58 + B58I[c]
    body = n.to_bytes((n.bit_length() + 7) // 8, 'big') if n else b''
    pad = 0
    for c in s:
        if c == '1':
            pad += 1
        else:
            break
    return b'\x00' * pad + body


PADRE = b58dec('term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3')
assert len(PADRE) == 32


def shortvec(b, o):
    n = 0
    shift = 0
    while True:
        c = b[o]
        o += 1
        n |= (c & 0x7F) << shift
        if not c & 0x80:
            return n, o
        shift += 7


def parse_tx(b):
    """legacy / v0 only; returns dict or None."""
    o = 0
    nsig, o = shortvec(b, o)
    sigs_off = o
    o += 64 * nsig
    first = b[o]
    if first & 0x80:
        ver = first & 0x7F
        o += 1
    else:
        ver = None  # legacy
    if ver not in (None, 0):
        return {'version': ver, 'unsupported': True}
    hdr = b[o:o + 3]
    o += 3
    nkeys, o = shortvec(b, o)
    keys = [b[o + 32 * i:o + 32 * (i + 1)] for i in range(nkeys)]
    o += 32 * nkeys
    o += 32  # blockhash
    nix, o = shortvec(b, o)
    ixs = []
    for _ in range(nix):
        prog = b[o]
        o += 1
        na, o = shortvec(b, o)
        accts = list(b[o:o + na])
        o += na
        dl, o = shortvec(b, o)
        data = b[o:o + dl]
        o += dl
        ixs.append({'program': prog, 'accounts': accts, 'data': data})
    lookups = []
    if ver == 0:
        nl, o = shortvec(b, o)
        for _ in range(nl):
            tbl = b[o:o + 32]
            o += 32
            nw, o = shortvec(b, o)
            w = list(b[o:o + nw]); o += nw
            nr, o = shortvec(b, o)
            r = list(b[o:o + nr]); o += nr
            lookups.append({'table': b58enc(tbl), 'w': w, 'r': r})
    return {'version': 0 if ver == 0 else 'legacy', 'header': list(hdr), 'keys': keys,
            'ixs': ixs, 'lookups': lookups,
            'sig': b58enc(b[sigs_off:sigs_off + 64])}


TX_A = b'"transaction":["'
TX_B = b'","base64"]'

EVENT_CPI = bytes.fromhex('e445a52e51cb9a1d')
TRADE = bytes.fromhex('bddb7fd34ee661ee')


def main():
    out = open(OUT, 'w')
    f = gzip.open(REC, 'rb')
    f.read(7)  # file magic "HFTF" + version
    n_rec = n_ws = n_padre_tx = n_v1 = 0
    while True:
        h = f.read(4)
        if len(h) < 4:
            break
        ln = struct.unpack('<I', h)[0]
        body = f.read(ln)
        if len(body) < ln:
            break
        n_rec += 1
        if body[0] != 1:
            continue
        pay = body[25:]
        n_ws += 1
        i = pay.find(TX_A)
        if i < 0:
            continue
        j = pay.find(TX_B, i)
        if j < 0:
            continue
        raw = base64.b64decode(pay[i + len(TX_A):j])
        if PADRE not in raw:
            continue
        tx = parse_tx(raw)
        if tx.get('unsupported'):
            n_v1 += 1
            continue
        keys = tx['keys']
        hits = [(k, ix) for k, ix in enumerate(tx['ixs'])
                if ix['program'] < len(keys) and keys[ix['program']] == PADRE]
        if not hits:
            continue
        j2 = json.loads(pay)
        res = j2['params']['result']
        meta = (res.get('transaction') or {}).get('meta') or res.get('meta') or {}
        la = meta.get('loadedAddresses') or {}
        resolved = [b58enc(k) for k in keys] + list(la.get('writable') or []) + list(la.get('readonly') or [])
        n_static = len(keys)
        # pump TradeEvents from the inner instructions
        events = []
        for grp in meta.get('innerInstructions') or []:
            for inner in grp['instructions']:
                try:
                    d = b58dec(inner['data'])
                except Exception:
                    continue
                if d[:8] == EVENT_CPI and d[8:16] == TRADE:
                    events.append({'outer': grp['index'], 'stack': inner.get('stackHeight'),
                                   'prog_idx': inner['programIdIndex'], 'body': d[16:].hex()})
        rec = {
            'sig': res.get('signature'),
            'slot': res.get('slot'),
            'version': tx['version'],
            'n_static': n_static,
            'n_loaded_w': len(la.get('writable') or []),
            'n_loaded_r': len(la.get('readonly') or []),
            'resolved': resolved,
            'lookups': tx['lookups'],
            'header': tx['header'],
            'err': meta.get('err'),
            'fee': meta.get('fee'),
            'padre_ixs': [{'i': k, 'data': ix['data'].hex(), 'accounts': ix['accounts']} for k, ix in hits],
            'all_top': [{'i': k, 'prog': b58enc(keys[ix['program']]) if ix['program'] < len(keys) else f"idx{ix['program']}",
                         'disc': ix['data'][:8].hex(), 'len': len(ix['data']), 'naccts': len(ix['accounts'])}
                        for k, ix in enumerate(tx['ixs'])],
            'events': events,
            'pre_tok': meta.get('preTokenBalances'),
            'post_tok': meta.get('postTokenBalances'),
            'pre_bal': meta.get('preBalances'),
            'post_bal': meta.get('postBalances'),
            'inner': [{'i': g['index'], 'ix': [{'p': x['programIdIndex'], 'a': x['accounts'], 'd': b58dec(x['data']).hex(), 's': x.get('stackHeight')} for x in g['instructions']]} for g in (meta.get('innerInstructions') or [])],
            'logs': [l for l in (meta.get('logMessages') or []) if 'Instruction:' in l or 'invoke' in l],
        }
        out.write(json.dumps(rec) + '\n')
        n_padre_tx += 1
    f.close()
    out.close()
    print(json.dumps({'records': n_rec, 'ws': n_ws, 'padre_txs': n_padre_tx, 'v1_skipped': n_v1}))


if __name__ == '__main__':
    main()
