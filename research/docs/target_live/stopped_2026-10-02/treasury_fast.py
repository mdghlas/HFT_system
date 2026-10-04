"""Sweeps from the target's trading wallet into his main treasury, per month, since 2026-05-15, and money the treasury
sent back to that wallet. Public RPC, 6 threads, no key."""
import json, urllib.request, time, collections, threading, queue
RPC = "https://api.mainnet-beta.solana.com"
TREAS = "9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns"; TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
SINCE = 1778803200   # 2026-05-15 00:00 UTC
def rpc(m, p):
    req = urllib.request.Request(RPC, data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": m, "params": p}).encode(), headers={"Content-Type": "application/json"})
    for i in range(10):
        try:
            out = json.loads(urllib.request.urlopen(req, timeout=40).read())
            if 'error' in out: raise RuntimeError(out['error'])
            return out
        except Exception: time.sleep(min(30, 1.5 * (i + 1)))
    return {}
sigs = []; before = None
while True:
    p = {"limit": 1000}
    if before: p["before"] = before
    page = (rpc("getSignaturesForAddress", [TREAS, p]) or {}).get('result') or []
    if not page: break
    sigs += [s for s in page if s.get('err') is None and (s.get('blockTime') or 0) >= SINCE]
    before = page[-1]['signature']
    if (page[-1].get('blockTime') or 0) < SINCE: break
print(f'{len(sigs)} treasury transactions since 2026-05-15', flush=True)
q = queue.Queue(); [q.put(s['signature']) for s in sigs]
lock = threading.Lock(); res = {k: collections.Counter() for k in ('in_target', 'n_target', 'in_other', 'back_to_target', 'out_other')}
done = [0]
def work():
    while True:
        try: sig = q.get_nowait()
        except queue.Empty: return
        t = (rpc("getTransaction", [sig, {"encoding": "json", "maxSupportedTransactionVersion": 1}]) or {}).get('result')
        if t:
            keys = list(t['transaction']['message']['accountKeys']); la = t['meta'].get('loadedAddresses') or {}; keys += la.get('writable', []) + la.get('readonly', [])
            pre, post = t['meta']['preBalances'], t['meta']['postBalances']
            if TREAS in keys:
                j = keys.index(TREAS); d = (post[j] - pre[j]) / 1e9; day = time.strftime('%Y-%m-%d', time.gmtime(t.get('blockTime') or 0))
                tgt_d = ((post[keys.index(TARGET)] - pre[keys.index(TARGET)]) / 1e9) if TARGET in keys else 0
                with lock:
                    if d > 0 and keys[0] == TARGET: res['in_target'][day] += d; res['n_target'][day] += 1
                    elif d > 0: res['in_other'][day] += d
                    elif d < 0 and tgt_d > 0: res['back_to_target'][day] += -d
                    elif d < 0: res['out_other'][day] += -d
        with lock:
            done[0] += 1
            if done[0] % 300 == 0: print(f'  {done[0]}/{len(sigs)}', flush=True)
threads = [threading.Thread(target=work) for _ in range(6)]; [th.start() for th in threads]; [th.join() for th in threads]
json.dump(res, open('treasury_fast.json', 'w'), indent=1)
months = sorted({d[:7] for k in res for d in res[k]})
print('\nmonth | swept in from the trading wallet (sweeps) | sent back to it | in from other wallets | sent elsewhere | days with sweeps')
for m in months:
    s = lambda k: sum(v for d, v in res[k].items() if d.startswith(m))
    days = sum(1 for d, v in res['in_target'].items() if d.startswith(m) and v > 0)
    print(f"{m} | {s('in_target'):9.1f} SOL ({int(s('n_target'))}) | {s('back_to_target'):7.1f} | {s('in_other'):8.1f} | {s('out_other'):8.1f} | {days}")
act = sorted(d for d, v in res['in_target'].items() if v > 0)
tot = sum(res['in_target'].values()) - sum(res['back_to_target'].values())
if act: print(f"\nnet swept {tot:.1f} SOL over {len(act)} days with sweeps ({act[0]} .. {act[-1]}) = {tot / len(act):.1f} SOL a sweeping day")
print('DONE')
