import json, collections
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
AUTH='WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh'; EVA='2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr'
legs=[json.loads(l) for l in open('census_legs.jsonl')]
# relative offsets of AUTH and EVA from q, per router
r=collections.defaultdict(lambda: collections.Counter())
for l in legs:
    if not l['inner']: continue
    ta=l['tl_ta']; o=[i for i,k in enumerate(ta) if k==LL]
    if not o: continue
    q=o[0]
    a=[i-q for i,k in enumerate(ta) if k==AUTH]
    e=[i-q for i,k in enumerate(ta) if k==EVA]
    r[l['tl_prog']][(tuple(a),tuple(e))]+=1
for p,c in sorted(r.items(), key=lambda x:-sum(x[1].values()))[:12]:
    print('%-45s n=%3d %s'%(p[:44],sum(c.values()),c.most_common(3)))
# proposed alternative universal anchor: (pool,base,quote) = (q+5,q+10,q+11) OR (q+7,q+10,q+11) OR (q+1,q+8,q+9) OR abs(4,9,10)
ok=0; miss=collections.Counter()
for l in legs:
    ta=l['tl_ta'] if l['inner'] else l['accs']
    o=[i for i,k in enumerate(ta) if k==LL]
    cands=[]
    if o:
        q=o[0]
        for c in [(5,10,11),(7,10,11),(1,8,9),(6,9,10),(6,10,11)]:
            if q+c[2]<len(ta): cands.append((ta[q+c[0]],ta[q+c[1]],ta[q+c[2]]))
    if len(ta)>10: cands.append((ta[4],ta[9],ta[10]))
    if (l['pool'],l['base'],l['quote']) in cands: ok+=1
    else: miss[l['tl_prog'] or '(top)']+=1
print('\nunion-of-5-constants identity recovery: %d/%d = %.2f%%'%(ok,len(legs),100*ok/len(legs)))
print('misses:',dict(miss))
