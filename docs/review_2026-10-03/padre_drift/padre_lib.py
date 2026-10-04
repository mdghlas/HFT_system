"""Shared helpers for the Padre drift diagnosis (2026-10-03).  Pure Python, no network.

* `records(path)`      — the `.hftf(.gz)` record reader (bot/src/frame.rs; 7-byte file header,
                          then u32 LE len, 25 fixed bytes [kind u8, unix u64, mono u64, slot u64], payload).
* `parse_tx(b)`        — legacy / v0 / v1 wire transaction → dict, mirroring what
                          `wincode::deserialize_exact::<VersionedTransaction>` + `TxView::from_tx` give the bot
                          (solana-transaction 4.1.6 `versioned/mod.rs:393-450`; solana-message 4.4.1
                          `versions/v1/message.rs` SchemaRead).  Raises on trailing bytes, like `deserialize_exact`.
* `padre_route_check`  — a line-by-line emulation of `bot/src/detector/routers.rs` `padre_route` (and the
                          `detect()` curve check that follows it), returning the exit that fires.
* `trade_events(meta)` — pump `TradeEvent`s from a WS frame's `meta.innerInstructions` (self-CPI
                          `EVENT_CPI_TAG ‖ TRADE_EVENT_DISC ‖ body`, bot/src/wire/events.rs).
"""
import gzip, hashlib, struct

# ------------------------------------------------------------------ records
def records(path, kinds=None):
    f = gzip.open(path, 'rb') if path.endswith('.gz') else open(path, 'rb')
    f.read(7)
    while True:
        h = f.read(4)
        if len(h) < 4:
            return
        n = struct.unpack('<I', h)[0]
        fx = f.read(25)
        pl = f.read(n - 25)
        if len(pl) < n - 25:
            return
        k = fx[0]
        if kinds is None or k in kinds:
            yield k, struct.unpack('<Q', fx[1:9])[0], struct.unpack('<Q', fx[9:17])[0], struct.unpack('<Q', fx[17:25])[0], pl

# ------------------------------------------------------------------ base58 / PDA (ported from bot/scripts/analysis/axiom_v3/pda.py)
B58 = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
IDX = {c: i for i, c in enumerate(B58)}

def b58d(s):
    n = 0
    for c in s:
        n = n * 58 + IDX[c]
    b = n.to_bytes((n.bit_length() + 7) // 8, 'big') if n else b''
    return b'\0' * (len(s) - len(s.lstrip('1'))) + b

def b58e(b):
    n = int.from_bytes(b, 'big'); s = ''
    while n:
        n, r = divmod(n, 58); s = B58[r] + s
    return '1' * (len(b) - len(b.lstrip(b'\0'))) + s

P = 2 ** 255 - 19
D = (-121665 * pow(121666, P - 2, P)) % P

def on_curve(b):
    y = int.from_bytes(b, 'little'); sign = (y >> 255) & 1; y &= (1 << 255) - 1
    if y >= P:
        return False
    u = (y * y - 1) % P; v = (D * y * y + 1) % P
    x = (u * pow(v, 3, P) * pow(u * pow(v, 7, P), (P - 5) // 8, P)) % P
    if (v * x * x - u) % P == 0:
        pass
    elif (v * x * x + u) % P == 0:
        x = x * pow(2, (P - 1) // 4, P) % P
    else:
        return False
    if x == 0 and sign == 1:
        return False
    return True

def find_pda(seeds, prog_bytes):
    for bump in range(255, -1, -1):
        h = hashlib.sha256(b''.join(seeds) + bytes([bump]) + prog_bytes + b"ProgramDerivedAddress").digest()
        if not on_curve(h):
            return h, bump
    return None, None

PUMP = b58d('6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P')
PAMM = b58d('pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA')
WSOL = b58d('So11111111111111111111111111111111111111112')
PADRE = b58d('term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3')
PUMP_GLOBAL = b58d('4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf')
PADRE_ROUTE_DISC = bytes([0xe5, 0x17, 0xcb, 0x97, 0x7a, 0xe3, 0xad, 0x2a])
PADRE_VALIDATE_NONCE_DISC = bytes([0xde, 0x44, 0xee, 0x3b, 0xb9, 0xb6, 0x3f, 0x88])
EVENT_CPI_TAG = bytes([0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d])
TRADE_EVENT_DISC = bytes([0xbd, 0xdb, 0x7f, 0xd3, 0x4e, 0xe6, 0x61, 0xee])

_pda_cache = {}
def bonding_curve(mint):
    r = _pda_cache.get(mint)
    if r is None:
        r = find_pda([b'bonding-curve', mint], PUMP)[0]
        _pda_cache[mint] = r
    return r

def bonding_curve_v2(mint):
    return find_pda([b'bonding-curve-v2', mint], PUMP)[0]

# ------------------------------------------------------------------ wire transaction parser
class ParseError(Exception):
    pass

def _shortvec(b, o):
    v = 0; s = 0
    for i in range(3):
        if o >= len(b):
            raise ParseError('shortvec eof')
        x = b[o]; o += 1
        v |= (x & 0x7f) << s; s += 7
        if not (x & 0x80):
            return v, o
    raise ParseError('shortvec too long')

def _take(b, o, n):
    if o + n > len(b):
        raise ParseError('eof at %d (+%d of %d)' % (o, n, len(b)))
    return b[o:o + n], o + n

def parse_tx(b):
    """Returns dict(envelope, sigs, header, keys, lookups, ixs=[(prog, accounts(bytes), data)], v1_config).
    Raises ParseError on malformed or trailing bytes (deserialize_exact)."""
    if not b:
        raise ParseError('empty')
    first = b[0]
    if first & 0x80 == 0:
        # legacy / v0: shortvec signatures, then message
        nsig, o = _shortvec(b, 0)
        sigs = []
        for _ in range(nsig):
            s, o = _take(b, o, 64); sigs.append(s)
        msg_start = o
        if b[o] & 0x80:
            ver = b[o] & 0x7f
            if ver != 0:
                raise ParseError('message version %d after shortvec' % ver)
            envelope = 'v0'; o += 1
        else:
            envelope = 'legacy'
        hdr, o = _take(b, o, 3)
        nk, o = _shortvec(b, o)
        keys = []
        for _ in range(nk):
            k, o = _take(b, o, 32); keys.append(k)
        _bh, o = _take(b, o, 32)
        nix, o = _shortvec(b, o)
        ixs = []
        for _ in range(nix):
            p, o = _take(b, o, 1)
            na, o = _shortvec(b, o)
            acc, o = _take(b, o, na)
            nd, o = _shortvec(b, o)
            data, o = _take(b, o, nd)
            ixs.append((p[0], acc, data))
        lookups = []
        if envelope == 'v0':
            nl, o = _shortvec(b, o)
            for _ in range(nl):
                t, o = _take(b, o, 32)
                nw, o = _shortvec(b, o); w, o = _take(b, o, nw)
                nr, o = _shortvec(b, o); r, o = _take(b, o, nr)
                lookups.append((t, w, r))
        if o != len(b):
            raise ParseError('%d trailing bytes' % (len(b) - o))
        return dict(envelope=envelope, sigs=sigs, header=tuple(hdr), keys=keys, lookups=lookups, ixs=ixs, v1_config=None,
                    msg_start=msg_start)
    if first != 0x81:
        raise ParseError('version byte 0x%02x is not v1' % first)
    # v1 (SIMD-0385): 0x81 | header[3] | mask u32 | blockhash | n_ix u8 | n_addr u8 | addrs | config | ix headers | payloads | sigs
    o = 1
    hdr, o = _take(b, o, 3)
    mask_b, o = _take(b, o, 4); mask = struct.unpack('<I', mask_b)[0]
    if mask & ~0x1f or (mask & 3) not in (0, 3):
        raise ParseError('invalid config mask %#x' % mask)
    _bh, o = _take(b, o, 32)
    nix = b[o]; nadr = b[o + 1]; o += 2
    keys = []
    for _ in range(nadr):
        k, o = _take(b, o, 32); keys.append(k)
    cfg = {}
    if mask & 3 == 3:
        v, o = _take(b, o, 8); cfg['priority_fee'] = struct.unpack('<Q', v)[0]
    if mask & 4:
        v, o = _take(b, o, 4); cfg['compute_unit_limit'] = struct.unpack('<I', v)[0]
    if mask & 8:
        v, o = _take(b, o, 4); cfg['loaded_accounts_data_size_limit'] = struct.unpack('<I', v)[0]
    if mask & 16:
        v, o = _take(b, o, 4); cfg['heap_size'] = struct.unpack('<I', v)[0]
    heads = []
    for _ in range(nix):
        h, o = _take(b, o, 4)
        heads.append((h[0], h[1], struct.unpack('<H', h[2:4])[0]))
    ixs = []
    for (p, na, nd) in heads:
        acc, o = _take(b, o, na)
        data, o = _take(b, o, nd)
        ixs.append((p, acc, data))
    sigs = []
    for _ in range(hdr[0]):
        s, o = _take(b, o, 64); sigs.append(s)
    if o != len(b):
        raise ParseError('%d trailing bytes' % (len(b) - o))
    return dict(envelope='v1', sigs=sigs, header=tuple(hdr), keys=keys, lookups=[], ixs=ixs, v1_config=cfg, msg_start=0)

def key_of(tx, idx, loaded=None):
    """TxView::key: static keys first, then the ALT-loaded addresses (`loaded` = list or None)."""
    if idx < len(tx['keys']):
        return tx['keys'][idx]
    if loaded is not None:
        j = idx - len(tx['keys'])
        if 0 <= j < len(loaded):
            return loaded[j]
    return None

def padre_nonce(tx, loaded=None):
    for (p, acc, data) in tx['ixs']:
        if key_of(tx, p, loaded) == PADRE and data[:8] == PADRE_VALIDATE_NONCE_DISC and len(data) >= 10:
            return struct.unpack('<H', data[8:10])[0]
    return None

def u64_at(d, o):
    if o + 8 > len(d):
        return None
    return struct.unpack('<Q', d[o:o + 8])[0]

# ------------------------------------------------------------------ padre_route emulation
def padre_route_check(tx, acc, d, loaded=None, listed=None):
    """Mirror of routers.rs `padre_route` (+ detect()'s curve check).  Returns (exit, info).
    exit is one of: 'unknown_len', 'unknown_marker', 'LD1_count', 'LD2_preblock', 'LD3_curve_pda',
    'nonwsol', 'user_not_listed', 'LD4_ta1_user', 'no_dedup', 'size_zero', 'alt_unresolved', 'OK'."""
    info = {}
    L = len(d)
    if L == 60:
        buy, marker, size_at, mint_i, curve_i, lta_i, n_acct = True, 36, 14, 9, 11, 8, 36
    elif L == 51:
        buy, marker, size_at, mint_i, curve_i, lta_i, n_acct = False, 27, 30, 11, 9, 13, 33
    else:
        return 'unknown_len', info
    op = 0x18 if buy else 0x17
    if d[marker:marker + 3] != bytes([0x05, op, 1]):
        return 'unknown_marker', info
    if len(acc) != n_acct:
        info['n_acct'] = len(acc); info['expected'] = n_acct
        return 'LD1_count', info
    pre_ok = (u64_at(d, 14) == u64_at(d, 39)) if buy else (u64_at(d, 13) == 0)
    if not pre_ok:
        return 'LD2_preblock', info
    def ta(i):
        if i >= len(acc):
            raise KeyError('unknown')
        k = key_of(tx, acc[i], loaded)
        if k is None:
            raise LookupError('alt')
        return k
    try:
        mint = ta(mint_i); curve = ta(curve_i)
    except KeyError:
        return 'unknown', info
    except LookupError:
        return 'alt_unresolved', info
    if bonding_curve(mint) != curve:
        return 'LD3_curve_pda', info
    try:
        q = ta(7)
        if q != WSOL:
            return 'nonwsol', info
    except (KeyError, LookupError):
        pass
    try:
        user = ta(0)
    except LookupError:
        return 'alt_unresolved', info
    if listed is not None and user not in listed:
        return 'user_not_listed', info
    try:
        u1 = ta(1)
    except (KeyError, LookupError):
        u1 = None
    if u1 != user:
        return 'LD4_ta1_user', info
    if padre_nonce(tx, loaded) is None:
        return 'no_dedup', info
    size = u64_at(d, size_at)
    if not size:
        return 'size_zero', info
    info.update(side='buy' if buy else 'sell', size=size, mint=mint, curve=curve, user=user)
    return 'OK', info

# ------------------------------------------------------------------ TradeEvent (SDK 2.0.0 layout; holder_rewards_scan.py)
def decode_trade_body(body):
    if len(body) < 250:
        return None
    u = lambda o: struct.unpack('<Q', body[o:o + 8])[0]
    t = dict(mint=body[0:32], sol_amount=u(32), token_amount=u(40), is_buy=body[48] == 1, user=body[49:81],
             fee_bps=u(153), fee=u(161), creator=body[169:201], creator_fee_bps=u(201), creator_fee=u(209))
    o = 250
    n = struct.unpack('<I', body[o:o + 4])[0]; o += 4
    if o + n > len(body):
        return t
    t['ix_name'] = body[o:o + n].decode('utf8', 'replace'); o += n
    if o + 1 + 32 > len(body):
        return t
    t['mayhem'] = body[o] == 1; o += 1
    t['cashback_bps'] = u(o); o += 8
    t['cashback'] = u(o); o += 8
    o += 16  # buyback bps, buyback fee
    ns = struct.unpack('<I', body[o:o + 4])[0]; o += 4
    o += ns * 34
    if o + 32 + 8 * 5 > len(body):
        return t
    t['quote_mint'] = body[o:o + 32]; o += 32
    t['quote_amount'] = u(o); o += 8
    return t

def trade_events(meta, keys):
    """(top-level index, TradeEvent dict) from meta.innerInstructions (json encoding, base58 data)."""
    out = []
    for grp in (meta or {}).get('innerInstructions') or []:
        for ii in grp.get('instructions', []):
            data = ii.get('data')
            if not data:
                continue
            try:
                raw = b58d(data)
            except KeyError:
                continue
            if len(raw) >= 16 and raw[:8] == EVENT_CPI_TAG and raw[8:16] == TRADE_EVENT_DISC:
                t = decode_trade_body(raw[16:])
                if t:
                    out.append((grp.get('index'), t))
    return out

# ------------------------------------------------------------------ the FIXED padre_route (mirror of fix.diff)
PADRE_FEE_BPS = 100
PADRE_FEE_BLOCK = 3

def padre_route_fixed(tx, acc, d, loaded=None, listed=None, dedup_present=True):
    """Line-by-line mirror of the patched routers.rs `padre_route` (+ detect()'s curve check).
    Returns (verdict, info): 'Unknown' | 'LayoutDrift' | 'NonWsolQuote' | 'UserNotListed' | 'AltUnresolved'
    | 'NoDedupKey' | 'SizeZero' | 'Trade'."""
    L = len(d)
    if L == 60:
        buy, marker, size_at, mint_i, curve_i, lta_i, n_base = True, 36, 14, 9, 11, 8, 36
    elif L == 51:
        buy, marker, size_at, mint_i, curve_i, lta_i, n_base = False, 27, 30, 11, 9, 13, 33
    else:
        return 'Unknown', {}
    op = 0x18 if buy else 0x17
    if d[marker:marker + 3] != bytes([0x05, op, 1]):
        return 'Unknown', {}
    fee_bps = struct.unpack('<H', d[L - 5:L - 3])[0]
    if fee_bps == 0:
        fee_block = 0
    elif fee_bps == PADRE_FEE_BPS:
        fee_block = PADRE_FEE_BLOCK
    else:
        return 'Unknown', {}
    n = len(acc)
    if n != n_base + fee_block:
        return 'LayoutDrift', {'why': 'count'}

    def ta(i):
        if i >= len(acc):
            return None, 'Unknown'
        k = key_of(tx, acc[i], loaded)
        return (k, None) if k is not None else (None, 'AltUnresolved')
    if fee_block > 0:
        if acc[n - 2] != acc[6]:
            return 'LayoutDrift', {'why': 'fee block ta[n-2]'}
        for w in (n - 3, n - 1):
            k, e = ta(w)
            if e is None and k != WSOL:
                return 'LayoutDrift', {'why': 'fee block WSOL'}
    pre_ok = (u64_at(d, 14) == u64_at(d, 39)) if buy else (u64_at(d, 13) == 0)
    if not pre_ok:
        return 'LayoutDrift', {'why': 'pre'}
    mint, e = ta(mint_i)
    if e:
        return e, {}
    curve, e = ta(curve_i)
    if e:
        return e, {}
    if bonding_curve(mint) != curve:
        return 'LayoutDrift', {'why': 'pda'}
    q, e = ta(7)
    if e is None and q != WSOL:
        return 'NonWsolQuote', {}
    user, e = ta(0)
    if e:
        return e, {}
    if listed is not None and user not in listed:
        return 'UserNotListed', {}
    u1, _ = ta(1)
    if u1 != user:
        return 'LayoutDrift', {'why': 'ta1'}
    if not dedup_present:
        return 'NoDedupKey', {}
    declared = u64_at(d, size_at)
    if not declared:
        return 'SizeZero', {}
    if buy:
        size = declared - declared * fee_bps // 10000
        if not size:
            return 'SizeZero', {}
    else:
        size = declared
    lta, _ = ta(lta_i)
    return 'Trade', dict(side='buy' if buy else 'sell', size=size, declared=declared, fee_bps=fee_bps, mint=mint, curve=curve, user=user, lta=lta)
