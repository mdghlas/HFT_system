import json, urllib.request, base64, collections, time, sys
RPC = "https://api.mainnet-beta.solana.com"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
def b58dec(s):
    n = 0
    for ch in s: n = n * 58 + B58.index(ch)
    raw = n.to_bytes((n.bit_length() + 7) // 8, 'big') if n else b''
    pad = len(s) - len(s.lstrip('1'))
    return b'\0' * pad + raw
def rpc(method, params):
    req = urllib.request.Request(RPC, data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode(), headers={"Content-Type": "application/json"})
    for i in range(4):
        try:
            with urllib.request.urlopen(req, timeout=20) as r: return json.loads(r.read())
        except Exception as e:
            time.sleep(1.5 * (i + 1)); err = e
    raise err
DISC = {"38fc74089edfcd5f": "buy_exact_sol_in", "66063d1201daebea": "buy", "33e685a4017f83ad": "sell"}
def pump_ixs(tx):
    msg = tx['transaction']['message']; keys = list(msg['accountKeys'])
    la = (tx.get('meta') or {}).get('loadedAddresses') or {}
    keys += la.get('writable', []) + la.get('readonly', [])
    out = []
    def handle(ix, where):
        if keys[ix['programIdIndex']] != PUMP: return
        d = b58dec(ix['data'])[:8].hex(); name = DISC.get(d)
        if name: out.append((where, name, [keys[a] for a in ix['accounts']]))
    for ix in msg['instructions']: handle(ix, 'top')
    for inner in (tx.get('meta') or {}).get('innerInstructions') or []:
        for ix in inner['instructions']: handle(ix, 'inner')
    return out
def tx(sig):
    r = rpc("getTransaction", [sig, {"encoding": "json", "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}])
    return r.get('result')
mode = sys.argv[1]
if mode == 'recent':
    sigs = rpc("getSignaturesForAddress", [PUMP, {"limit": 60}])['result']
    counts = collections.Counter(); examples = {}
    for s in sigs:
        if s.get('err') is not None: continue
        t = tx(s['signature'])
        if not t: continue
        for where, name, accts in pump_ixs(t):
            counts[(name, len(accts), where)] += 1
            examples.setdefault((name, len(accts)), (s['signature'], s.get('blockTime'), accts))
        time.sleep(0.15)
    print('successful pump trades among the latest 60 signatures: (instruction, account count, level) -> n')
    for k, v in sorted(counts.items()): print('  ', k, v)
    for (name, n), (sig, bt, accts) in sorted(examples.items()):
        print(f'\n{name} with {n} accounts, e.g. {sig[:20]}… at {time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime(bt or 0))}Z')
        for i, a in enumerate(accts): print(f'   {i:2d} {a}')
else:
    for sig in sys.argv[2:]:
        t = tx(sig)
        if not t: print(sig[:20], 'not returned (version?)'); continue
        print(f'\n{sig[:20]}… err={t["meta"]["err"]} slot={t["slot"]}')
        for where, name, accts in pump_ixs(t):
            print(f'  {where} {name} {len(accts)} accounts'); [print(f'   {i:2d} {a}') for i, a in enumerate(accts)]
        logs = t['meta'].get('logMessages') or []
        for l in logs:
            if 'Error' in l or 'failed' in l or 'AnchorError' in l or 'seeds' in l.lower(): print('   log:', l[:300])
