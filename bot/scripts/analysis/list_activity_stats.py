"""Per address: failed share, transactions per hour, the most in one minute (from list_activity_audit.py).  2026-10-03, DECISIONS 92."""
import json, statistics, collections, bisect
S='/home/mdghlas/HFT_system/bot/facts/list_audit_2026-10-03'
d=json.load(open(S+'/list_sigs.json'))
lst=json.load(open('/home/mdghlas/HFT_system/scorer/out_v1/follow_list.json'))
ent={}
for e in lst['entries']: ent.setdefault(e['address'], e)
rows=[]
for a,v in d.items():
    s=v['sigs'] or []
    n=len(s)
    if n==0:
        rows.append(dict(a=a, role=v['role'], n=0)); continue
    fail=sum(1 for x in s if x[2])
    ts=sorted(x[1] for x in s if x[1])
    span_h=max((ts[-1]-ts[0])/3600, 1/60) if len(ts)>1 else None
    # densest minute: the most transactions inside any 60 s window
    best=0
    for i,t in enumerate(ts):
        j=bisect.bisect_right(ts, t+60)
        best=max(best, j-i)
    gaps=[ts[i+1]-ts[i] for i in range(len(ts)-1)]
    hours=len({(t//3600) for t in ts})
    rows.append(dict(a=a, role=v['role'], n=n, fail=fail/n, span_h=span_h, per_h=(n/span_h if span_h else None), max_min=best,
                     gap_p50=(statistics.median(gaps) if gaps else None), age_h=(1791037000-ts[-1])/3600 if ts else None))
json.dump(rows, open(S+'/list_activity_rows.json','w'))
W=[r for r in rows if r['role']=='wallet' and r['n']>0]
C=[r for r in rows if r['role']=='creator' and r['n']>0]
def q(v): 
    v=sorted(x for x in v if x is not None); 
    return [round(v[int(len(v)*p)],3) for p in (0.1,0.25,0.5,0.75,0.9)] if v else None
for name,R in (('wallets',W),('creators',C)):
    print(name, len(R), '| last 1,000 tx (or fewer):')
    print('  failed share p10/25/50/75/90', q([r['fail'] for r in R]))
    print('  tx per hour   p10/25/50/75/90', q([r['per_h'] for r in R]))
    print('  max tx in 60s p10/25/50/75/90', q([r['max_min'] for r in R]))
    print('  hours covered by those txs    ', q([r['span_h'] for r in R]))
    print('  failed share histogram', collections.Counter(min(int(r['fail']*10),9) for r in R))
