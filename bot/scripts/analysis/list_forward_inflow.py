"""Out of sample: other wallets' net SOL into the coin and the price move from a listed wallet's buy to the end of the next slot,
from the shadow runs' recorded processed frames (bot/out_tiers_smoke/*/frames).  2026-10-03, DECISIONS 92."""
import json, glob, gzip, struct, collections, statistics, sys
sys.path.insert(0,'/home/mdghlas/HFT_system/bot/scripts/analysis')
src=open('/home/mdghlas/HFT_system/bot/scripts/analysis/filter_markers_check.py').read(); exec(src[:src.index("d = sys.argv[1]")])
S='/home/mdghlas/HFT_system/bot/facts/list_audit_2026-10-03'
act={r['a']:r for r in json.load(open(S+'/list_activity_rows.json'))}
lst=json.load(open('/home/mdghlas/HFT_system/scorer/out_v1/follow_list.json'))
wal={e['address']:e for e in lst['entries'] if e['role']=='wallet'}
ev=[]  # (slot, txi, k, mint, is_buy, sol, user, vsr, vtr)
seen=set(); bounds=[]
for d in sorted(glob.glob('/home/mdghlas/HFT_system/bot/out_tiers_smoke/*/frames')):
    smin=None; smax=None
    for p in glob.glob(d+'/ws_*'):
        for k,pl in records(p):
            if k!=1: continue
            try: r=json.loads(pl)['params']['result']
            except Exception: continue
            sig=r['signature']
            if sig in seen: continue
            seen.add(sig)
            slot=r['slot']; txi=r.get('transactionIndex') or 0
            smin=slot if smin is None else min(smin,slot); smax=slot if smax is None else max(smax,slot)
            kk=0
            for g in r['transaction']['meta'].get('innerInstructions') or []:
                for ix in g.get('instructions',[]):
                    dd=ix.get('data','')
                    if len(dd)<100: continue
                    try: b=b58d(dd)
                    except KeyError: continue
                    if b[:16]!=EVENT_CPI_TAG+TRADE or len(b)<137: continue
                    mint=b[16:48]; sol=struct.unpack('<Q',b[48:56])[0]; isb=b[64]==1; user=b58e(b[65:97])
                    vsr=struct.unpack('<Q',b[105:113])[0]; vtr=struct.unpack('<Q',b[113:121])[0]
                    if vsr==0 or vtr==0: continue
                    ev.append((slot,txi,kk,mint,isb,sol,user,vsr,vtr)); kk+=1
    if smin: bounds.append((smin,smax))
ev.sort()
bymint=collections.defaultdict(list)
for e in ev: bymint[e[3]].append(e)
def covered(s):  # the slot and the next are inside one recording
    return any(a<=s and s+1<=b-2 for a,b in bounds)
out=[]
for m,es in bymint.items():
    for i,e in enumerate(es):
        slot,txi,kk,mint,isb,sol,user,vsr,vtr=e
        if not isb or user not in wal or not covered(slot): continue
        p0=vsr/vtr; inflow=0; pend=p0; n_after=0
        for f in es[i+1:]:
            if f[0]>slot+1: break
            if f[6]==user: continue
            inflow+= f[5] if f[4] else -f[5]; pend=f[7]/f[8]; n_after+=1
        a=act.get(user,{})
        out.append(dict(user=user, sol=sol/1e9, inflow=inflow/1e9, ret=pend/p0-1, n_after=n_after, fail=a.get('fail'), max_min=a.get('max_min'), verdict=wal[user]['gate']['verdict'], edge=wal[user]['edge']))
print('recordings (slot ranges):', len(bounds), '| pump trade events', len(ev), '| listed-wallet buys with s+1 recorded', len(out), 'by', len({o["user"] for o in out}), 'wallets')
def show(name, key):
    g=collections.defaultdict(list)
    for o in out:
        if o['fail'] is None: continue
        g[key(o)].append(o)
    print(name)
    for k in sorted(g):
        v=g[k]; ws=len({o['user'] for o in v})
        infl=[o['inflow'] for o in v]; ret=[o['ret'] for o in v]
        pos=sum(1 for x in infl if x>0)/len(v)
        se=statistics.pstdev(ret)/len(v)**0.5 if len(v)>1 else 0
        print(f'  {k:11s} buys {len(v):3d} wallets {ws:3d} | others net SOL in, through s+1: median {statistics.median(infl):+.2f}  mean {statistics.mean(infl):+.2f}  positive {pos:.0%} | price after it -> end of s+1: mean {statistics.mean(ret):+.3f} +/- {se:.3f}, median {statistics.median(ret):+.3f}')
show('by failed share:', lambda o: '<10%' if o['fail']<0.1 else ('10-50%' if o['fail']<0.5 else ('50-90%' if o['fail']<0.9 else '>=90%')))
show('by the most transactions in one minute:', lambda o: '<=30/min' if o['max_min']<=30 else ('31-100/min' if o['max_min']<=100 else '>100/min'))
show('by the scorer verdict:', lambda o: o['verdict'])
json.dump(out, open(S+'/forward_inflow_rows.json','w'))
