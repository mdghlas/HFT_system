import gzip, struct, json, base64, sys, collections

REC = '/home/mdghlas/HFT_system/bot/out/rec10_20260919T084649Z/'
FR = REC + 'frames/ws_20260919T080000Z.hftf.gz'
TRG = REC + 'replay_fast/triggers_replay_fast.jsonl'

B58 = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58dec(s):
    n = 0
    for c in s:
        n = n * 58 + B58.index(c)
    b = n.to_bytes(32, 'big')
    return b

PUMP_S = '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P'
PAMM_S = 'pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA'
PUMP = b58dec(PUMP_S); PAMM = b58dec(PAMM_S)
PADRE_S = b'term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3'

# sig -> row
rows = {}
for line in open(TRG):
    r = json.loads(line)
    rows[r['sig']] = r

def shortvec(b, i):
    n = 0; sh = 0
    while True:
        c = b[i]; i += 1
        n |= (c & 0x7f) << sh
        if c < 0x80: break
        sh += 7
    return n, i

def parse(wire):
    """returns (envelope, static_keys list of bytes, n_lookups, tables list)"""
    if wire[0] == 0x81:
        return 'v1', [], 0, []
    n, i = shortvec(wire, 0)
    i += 64 * n
    ver = 'legacy'
    if wire[i] & 0x80:
        ver = 'v%d' % (wire[i] & 0x7f)
        i += 1
    i += 3  # header
    nk, i = shortvec(wire, i)
    keys = [wire[i + 32 * k:i + 32 * (k + 1)] for k in range(nk)]
    i += 32 * nk
    if ver == 'legacy':
        return ver, keys, 0, []
    i += 32  # blockhash
    nix, i = shortvec(wire, i)
    for _ in range(nix):
        i += 1  # program id index
        na, i = shortvec(wire, i); i += na
        nd, i = shortvec(wire, i); i += nd
    nl, i = shortvec(wire, i)
    tables = []
    for _ in range(nl):
        t = wire[i:i + 32]; i += 32
        nw, i = shortvec(wire, i); i += nw
        nr, i = shortvec(wire, i); i += nr
        tables.append(t)
    return ver, keys, nl, tables

def b58enc(b):
    n = int.from_bytes(b, 'big')
    out = ''
    while n:
        n, r = divmod(n, 58)
        out = B58[r] + out
    return '1' * (len(b) - len(b.lstrip(b'\x00'))) + out

frames = 0
alt_nonempty = 0
feed_term = collections.Counter()
feed_term_alt = collections.Counter()
matched = 0
per = collections.defaultdict(lambda: collections.Counter())
tables_by_term = collections.defaultdict(collections.Counter)
loaded_addr_set = collections.Counter()
pump_alt_frames = 0
pamm_alt_frames = 0
alt_discard_v0 = 0

f = gzip.open(FR, 'rb')
assert f.read(7)[:4] == b'HFTF'
while True:
    b = f.read(4)
    if len(b) < 4:
        break
    ln = struct.unpack('<I', b)[0]
    rec = f.read(ln)
    if rec[0] != 1:
        continue
    p = rec[25:]
    frames += 1
    j = p.find(b'"loadedAddresses":')
    has_alt = False
    if j >= 0:
        seg = p[j:j + 60]
        if not seg.startswith(b'"loadedAddresses":{"writable":[],"readonly":[]}'):
            has_alt = True
            alt_nonempty += 1
    if PADRE_S in p:
        feed_term['padre'] += 1
        if has_alt:
            feed_term_alt['padre'] += 1
    # signature match: only parse frames whose sig is in rows
    k = p.find(b'"signature":"')
    sig = None
    if k >= 0:
        e = p.find(b'"', k + 13)
        sig = p[k + 13:e].decode()
    if sig is None or sig not in rows:
        continue
    r = rows[sig]
    matched += 1
    d = json.loads(p)
    res = d['params']['result']
    wire = base64.b64decode(res['transaction']['transaction'][0])
    la = res.get('meta', {}).get('loadedAddresses') or {'writable': [], 'readonly': []}
    loaded = set(la['writable']) | set(la['readonly'])
    ver, keys, nl, tables = parse(wire)
    term = r.get('terminal', '?')
    ev = r['ev']
    key = (term, ev if ev != 'discard' else 'discard:' + r.get('discard', '?'))
    per[key]['n'] += 1
    per[key][ver] += 1
    if nl:
        per[key]['has_alt'] += 1
    pump_static = PUMP in keys
    pamm_static = PAMM in keys
    pump_loaded = PUMP_S in loaded
    pamm_loaded = PAMM_S in loaded
    if pump_loaded and not pump_static:
        per[key]['pump_alt_only'] += 1
        pump_alt_frames += 1
    if pamm_loaded and not pamm_static:
        per[key]['pamm_alt_only'] += 1
        pamm_alt_frames += 1
    if pump_static:
        per[key]['pump_static'] += 1
    for t in tables:
        tables_by_term[term][b58enc(t)] += 1
    if ev == 'discard':
        for a in loaded:
            loaded_addr_set[a] += 1

f.close()

out = {
    'frames_ws': frames,
    'alt_nonempty_frames': alt_nonempty,
    'alt_share_pct': round(100.0 * alt_nonempty / frames, 2),
    'feed_padre_frames': feed_term['padre'],
    'feed_padre_alt': feed_term_alt['padre'],
    'matched_trigger_rows': matched,
    'total_trigger_rows': len(rows),
    'pump_alt_only_frames': pump_alt_frames,
    'pamm_alt_only_frames': pamm_alt_frames,
    'per_terminal_event': {f'{a}|{b}': dict(c) for (a, b), c in sorted(per.items())},
    'tables_by_terminal': {t: dict(c) for t, c in tables_by_term.items()},
    'distinct_loaded_addresses_in_discards': len(loaded_addr_set),
    'top_loaded_addresses': loaded_addr_set.most_common(25),
}
json.dump(out, open(sys.argv[1], 'w'), indent=1)
print('done')
