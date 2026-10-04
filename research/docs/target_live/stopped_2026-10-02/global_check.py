import json, urllib.request, base64, time
from vault_check import b58enc
RPC = "https://api.mainnet-beta.solana.com"
def rpc(m, p):
    req = urllib.request.Request(RPC, data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": m, "params": p}).encode(), headers={"Content-Type": "application/json"})
    return json.loads(urllib.request.urlopen(req, timeout=30).read())
d = base64.b64decode(rpc("getAccountInfo", ["4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf", {"encoding": "base64"}])['result']['value']['data'][0])
k = lambda o: b58enc(d[o:o + 32]); u = lambda o: int.from_bytes(d[o:o + 8], 'little')
print('Global size', len(d), '(our parser: 1,087 B, needs >= 1,005)')
fee = [k(41)] + [k(162 + 32 * i) for i in range(7)]
buy = [k(741 + 32 * i) for i in range(8)]
print('initial virtual token / sol, real token, supply:', u(73), u(81), u(89), u(97))
print('fee_recipients (ours: @41 + @162..):'); [print('   ', x) for x in fee]
print('buyback_fee_recipients (ours: @741..):'); [print('   ', x) for x in buy]
print('buyback_basis_points @997:', u(997), '| is_cashback_enabled @740:', d[740])
for name, addr in [('post-upgrade buy acct 1 (fee_recipient)', 'AVmoTthdrX6tKt4nDjco2D775W2YK3sDhxPcMmzUAmTY'), ('post-upgrade buy acct 1', '62qc2CNXwrYqQScmEdiZFFAnJR262PxWEuNQtxfafNgV'),
                   ('post-upgrade buy acct 17 (buyback)', 'EHAAiTxcdDwQ3U4bU6YcMsQGaekdzLS3B5SmYo46kJtL'), ('our harness / his failed buy acct 17', '5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6'),
                   ('his failed buy acct 1', 'G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP')]:
    print(f'{name}: {addr[:10]}… in fee_recipients={addr in fee}, in buyback={addr in buy}')
