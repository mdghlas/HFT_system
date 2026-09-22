import sys, json, base64, struct, collections, threading, queue
sys.path.insert(0,'.')
from hx import rpc, parse_msg, fullkeys, b58, d58, disc
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
for n in ['global:swap','global:swap2','global:route','global:buy_exact_in','global:sell_exact_in','global:buy_exact_out','global:sell_exact_out','account:PoolState','account:GlobalConfig','account:PlatformConfig','event:TradeEvent','anchor:event']:
    print(n, disc(n))
txs=[json.loads(l) for l in open('census_tx.jsonl') if json.loads(l).get('trade')]
import random; random.seed(7)
sample=random.sample(txs,250)
q=queue.Queue()
for t in sample: q.put(t['sig'])
res=[]; lock=threading.Lock()
def w():
    while True:
        try: s=q.get_nowait()
        except queue.Empty: return
        r=rpc('getTransaction',[s,{"encoding":"base64","maxSupportedTransactionVersion":0,"commitment":"confirmed"}])
        if not r: continue
        raw=base64.b64decode(r['transaction'][0]); m=parse_msg(raw)
        la=(r['meta'] or {}).get('loadedAddresses') or {}
        nload=len(la.get('writable',[]))+len(la.get('readonly',[]))
        with lock: res.append((s, LL in m['static'], len(m['static']), nload, len(m['alts'])))
ths=[threading.Thread(target=w) for _ in range(10)]
[t.start() for t in ths]; [t.join() for t in ths]
tot=len(res); stat=sum(1 for r in res if r[1])
print('\nsample',tot,'LL in static accountKeys:',stat,' ALT-only:',tot-stat,'= %.1f%%'%(100*(tot-stat)/tot))
print('median loaded addresses', sorted(r[3] for r in res)[tot//2], 'median static', sorted(r[2] for r in res)[tot//2])
