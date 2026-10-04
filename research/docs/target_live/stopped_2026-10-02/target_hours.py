import json, urllib.request, time, collections
RPC = "https://api.mainnet-beta.solana.com"; TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
def rpc(method, params):
    req = urllib.request.Request(RPC, data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode(), headers={"Content-Type": "application/json"})
    for i in range(8):
        try:
            with urllib.request.urlopen(req, timeout=30) as r: return json.loads(r.read())
        except Exception: time.sleep(2 * (i + 1))
    return {}
before = None; per_hour = collections.defaultdict(lambda: [0, 0]); oldest = None
while True:
    p = {"limit": 1000}
    if before: p["before"] = before
    page = (rpc("getSignaturesForAddress", [TARGET, p]) or {}).get('result') or []
    if not page: break
    for s in page:
        h = time.strftime('%m-%d %H', time.gmtime(s.get('blockTime') or 0)); per_hour[h][0 if s.get('err') is None else 1] += 1
    before = page[-1]['signature']; oldest = page[-1].get('blockTime') or 0
    if oldest < 1790726400: break   # 2026-09-30 00:00 UTC
    time.sleep(0.3)
print('hour (UTC) | ok | failed   (his wallet, newest last)')
for h in sorted(per_hour): print(f'{h} | {per_hour[h][0]:5d} | {per_hour[h][1]:5d}')
