import json, urllib.request, time, collections
RPC = "https://api.mainnet-beta.solana.com"; TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
NAMES = {"6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P": "pump", "3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA": "his router", "GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU": "his sibling", "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA": "pumpswap", "11111111111111111111111111111111": "system", "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb": "token22", "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA": "token", "ComputeBudget111111111111111111111111111111": "compute"}
def rpc(m, p):
    req = urllib.request.Request(RPC, data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": m, "params": p}).encode(), headers={"Content-Type": "application/json"})
    for i in range(8):
        try: return json.loads(urllib.request.urlopen(req, timeout=30).read())
        except Exception: time.sleep(2 * (i + 1))
    return {}
lo, hi = 1790955000, 1790978400   # 2026-10-02 13:30 .. 20:00 UTC (upgrade at 15:47:21)
before = None; windows = {'before the upgrade (13:30-15:47)': [], 'after the upgrade (15:47-20:00)': []}
while True:
    p = {"limit": 1000}
    if before: p["before"] = before
    page = (rpc("getSignaturesForAddress", [TARGET, p]) or {}).get('result') or []
    if not page: break
    for s in page:
        bt = s.get('blockTime') or 0
        if lo <= bt <= hi and s.get('err') is not None:
            windows['before the upgrade (13:30-15:47)' if bt < 1790963241 else 'after the upgrade (15:47-20:00)'].append(s['signature'])
    before = page[-1]['signature']
    if (page[-1].get('blockTime') or 0) < lo: break
for wname, sigs in windows.items():
    tally = collections.Counter(); sample = sigs[:: max(1, len(sigs) // 40)][:40]
    for sig in sample:
        t = (rpc("getTransaction", [sig, {"encoding": "json", "maxSupportedTransactionVersion": 1}]) or {}).get('result')
        if not t: continue
        err = t['meta']['err']; keys = list(t['transaction']['message']['accountKeys']); la = t['meta'].get('loadedAddresses') or {}; keys += la.get('writable', []) + la.get('readonly', [])
        if isinstance(err, dict) and 'InstructionError' in err:
            idx, e = err['InstructionError']; prog = keys[t['transaction']['message']['instructions'][idx]['programIdIndex']]
            logs = [l for l in (t['meta'].get('logMessages') or []) if 'Error' in l or 'error' in l]
            tally[(NAMES.get(prog, prog[:8]), json.dumps(e), (logs[0][:110] if logs else ''))] += 1
        else: tally[(json.dumps(err), '', '')] += 1
        time.sleep(0.12)
    print(f'\n{wname}: {len(sigs)} failed txs, sampled {len(sample)}')
    for k, v in tally.most_common(8): print(f'  {v:3d}  {k}')
