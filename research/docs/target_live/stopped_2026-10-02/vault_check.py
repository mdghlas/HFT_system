import json, urllib.request, base64, hashlib, time
RPC = "https://api.mainnet-beta.solana.com"
B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
def b58dec(s):
    n = 0
    for ch in s: n = n * 58 + B58.index(ch)
    raw = n.to_bytes((n.bit_length() + 7) // 8, 'big') if n else b''
    return b'\0' * (len(s) - len(s.lstrip('1'))) + raw
def b58enc(b):
    n = int.from_bytes(b, 'big'); out = ''
    while n: n, r = divmod(n, 58); out = B58[r] + out
    return '1' * (len(b) - len(b.lstrip(b'\0'))) + out
P = 2**255 - 19; D = (-121665 * pow(121666, P - 2, P)) % P
def on_curve(b):
    y = int.from_bytes(b, 'little') & ((1 << 255) - 1)
    if y >= P: return False
    u = (y * y - 1) % P; v = (D * y * y + 1) % P
    x2 = u * pow(v, P - 2, P) % P
    if x2 == 0: return True
    x = pow(x2, (P + 3) // 8, P)
    if (x * x - x2) % P != 0:
        x = x * pow(2, (P - 1) // 4, P) % P
        if (x * x - x2) % P != 0: return False
    return True
def pda(seeds, program):
    prog = b58dec(program)
    for bump in range(255, -1, -1):
        h = hashlib.sha256(b''.join(seeds) + bytes([bump]) + prog + b"ProgramDerivedAddress").digest()
        if not on_curve(h): return b58enc(h), bump
def rpc(method, params):
    req = urllib.request.Request(RPC, data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode(), headers={"Content-Type": "application/json"})
    for i in range(4):
        try:
            with urllib.request.urlopen(req, timeout=20) as r: return json.loads(r.read())
        except Exception as e: time.sleep(1.5 * (i + 1)); err = e
    raise err
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
mint = "9Abp9bwiYpgBYSDAGWjrustaRPUeNe7tFiEtLWEpump"; curve = "6s7ZVxGkBkG4gT1xk7MFyxPjTh2jhcTfR9xJAhcHmbno"; his_vault = "9iLJB3mC4DHimZ4aFRNiyJx7CketXPGeDNhhaMpPh4dx"
# self-check of the PDA code: the bonding curve itself
c_pda, _ = pda([b"bonding-curve", b58dec(mint)], PUMP); print('bonding-curve PDA matches the tx:', c_pda == curve)
acc = rpc("getAccountInfo", [curve, {"encoding": "base64"}])['result']['value']
data = base64.b64decode(acc['data'][0]); print('curve account size', len(data))
creator = b58enc(data[49:81]); print('creator stored at bytes 49..81:', creator)
vault, _ = pda([b"creator-vault", b58dec(creator)], PUMP)
print('creator_vault from the stored creator:', vault, '| his:', his_vault, '| equal:', vault == his_vault)
v2, _ = pda([b"bonding-curve-v2", b58dec(mint)], PUMP)
a2 = rpc("getAccountInfo", [v2, {"encoding": "base64"}])['result']['value']
print('bonding_curve_v2', v2, 'exists:', a2 is not None, ('size %d' % len(base64.b64decode(a2['data'][0]))) if a2 else '')
if a2:
    d2 = base64.b64decode(a2['data'][0]); print('v2 bytes 8..', d2[8:8+80].hex())
# what successful buyers of this coin passed as creator_vault
sigs = rpc("getSignaturesForAddress", [curve, {"limit": 40}])['result']
seen = {}
for s in sigs:
    if s.get('err') is not None: continue
    t = rpc("getTransaction", [s['signature'], {"encoding": "json", "maxSupportedTransactionVersion": 1}]).get('result')
    if not t: continue
    msg = t['transaction']['message']; keys = list(msg['accountKeys']); la = t['meta'].get('loadedAddresses') or {}; keys += la.get('writable', []) + la.get('readonly', [])
    ixs = list(msg['instructions']) + [ix for inner in (t['meta'].get('innerInstructions') or []) for ix in inner['instructions']]
    for ix in ixs:
        if keys[ix['programIdIndex']] != PUMP: continue
        disc = b58dec(ix['data'])[:8].hex()
        if disc in ('38fc74089edfcd5f', '66063d1201daebea'):
            cv = keys[ix['accounts'][9]]; seen[cv] = seen.get(cv, 0) + 1
            seen.setdefault('first_time_' + cv, time.strftime('%Y-%m-%d %H:%M', time.gmtime(t.get('blockTime') or 0)))
    time.sleep(0.12)
print('creator_vault passed by successful buys of this coin:', {k: v for k, v in seen.items() if not k.startswith('first_time_')})
print({k: v for k, v in seen.items() if k.startswith('first_time_')})
