import json, base64, collections

B58 = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58dec(s):
    n = 0
    for c in s:
        n = n * 58 + B58.index(c)
    return n.to_bytes(32, 'big')
def b58enc(b):
    n = int.from_bytes(b, 'big')
    out = ''
    while n:
        n, r = divmod(n, 58)
        out = B58[r] + out
    return '1' * (len(b) - len(b.lstrip(b'\x00'))) + out

PUMP_S = '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P'
PAMM_S = 'pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA'
PUMP, PAMM = b58dec(PUMP_S), b58dec(PAMM_S)

def shortvec(b, i):
    n = 0; sh = 0
    while True:
        c = b[i]; i += 1
        n |= (c & 0x7f) << sh
        if c < 0x80: break
        sh += 7
    return n, i

def parse(wire):
    sigs = []
    if wire[0] == 0x81:
        return 'v1', [], [], [], []
    n, i = shortvec(wire, 0)
    for k in range(n):
        sigs.append(wire[i + 64 * k:i + 64 * (k + 1)])
    i += 64 * n
    ver = 'legacy'
    if wire[i] & 0x80:
        ver = 'v%d' % (wire[i] & 0x7f); i += 1
    i += 3
    nk, i = shortvec(wire, i)
    keys = [wire[i + 32 * k:i + 32 * (k + 1)] for k in range(nk)]
    i += 32 * nk
    if ver == 'legacy':
        return ver, keys, [], [], sigs
    i += 32
    nix, i = shortvec(wire, i)
    ixs = []
    for _ in range(nix):
        pid = wire[i]; i += 1
        na, i = shortvec(wire, i); accs = list(wire[i:i + na]); i += na
        nd, i = shortvec(wire, i); data = wire[i:i + nd]; i += nd
        ixs.append((pid, accs, data))
    nl, i = shortvec(wire, i)
    tabs = []
    for _ in range(nl):
        t = wire[i:i + 32]; i += 32
        nw, i = shortvec(wire, i); w = list(wire[i:i + nw]); i += nw
        nr, i = shortvec(wire, i); r = list(wire[i:i + nr]); i += nr
        tabs.append((b58enc(t), w, r))
    return ver, keys, tabs, ixs, sigs

rows = {}
for line in open('/home/mdghlas/HFT_system/bot/out/rec10_20260919T084649Z/replay_fast/triggers_replay_fast.jsonl'):
    r = json.loads(line); rows[r['sig']] = r

per = collections.defaultdict(collections.Counter)
loaded_all = collections.Counter()
sig_ok = sig_bad = 0
mint_loaded = 0
n_static = collections.Counter()
for line in open('listed_frames.jsonl'):
    d = json.loads(line)
    res = d['params']['result']
    sig = res['signature']
    r = rows[sig]
    wire = base64.b64decode(res['transaction']['transaction'][0])
    meta = res['transaction'].get('meta') or {}
    la = meta.get('loadedAddresses') or {'writable': [], 'readonly': []}
    loaded = list(la['writable']) + list(la['readonly'])
    ver, keys, tabs, ixs, sigs = parse(wire)
    if ver != 'v1':
        if sigs and b58enc(sigs[0]) == sig: sig_ok += 1
        else: sig_bad += 1
    term = r.get('terminal', '?')
    ev = r['ev'] if r['ev'] != 'discard' else 'discard:' + r.get('discard', '?')
    k = f'{term}|{ev}'
    c = per[k]
    c['n'] += 1; c[ver] += 1
    if tabs: c['alt'] += 1
    c['n_tabs'] += len(tabs)
    full = [b58enc(x) for x in keys] + loaded
    statics = set(b58enc(x) for x in keys)
    if PUMP_S in loaded and PUMP_S not in statics: c['pump_alt_only'] += 1
    if PUMP_S in statics: c['pump_static'] += 1
    if PAMM_S in loaded and PAMM_S not in statics: c['pamm_alt_only'] += 1
    if PAMM_S in statics: c['pamm_static'] += 1
    # program id of every top-level instruction: static or loaded?
    for pid, accs, data in ixs:
        if pid >= len(keys): c['ix_program_alt'] += 1
    if r['ev'] == 'discard':
        for a in loaded: loaded_all[a] += 1
        if r.get('mint') and r['mint'] in loaded: mint_loaded += 1
    # coin-mint heuristic: any loaded address ending 'pump' or 'bonk'
    for a in loaded:
        if a.endswith('pump') or a.endswith('bonk'): c['loaded_looks_like_coin_mint'] += 1

out = {
 'sig_selfcheck_ok': sig_ok, 'sig_selfcheck_bad': sig_bad,
 'per': {k: dict(v) for k, v in sorted(per.items())},
 'distinct_loaded_in_discards': len(loaded_all),
 'loaded_in_discards': loaded_all.most_common(),
}
json.dump(out, open('meta_result.json', 'w'), indent=1)
print(json.dumps({k: out[k] for k in ('sig_selfcheck_ok', 'sig_selfcheck_bad', 'distinct_loaded_in_discards')}))
for k, v in out['per'].items(): print(k, v)
print('distinct loaded addresses in the 82 discard frames:')
for a, n in out['loaded_in_discards']: print(' ', a, n)
