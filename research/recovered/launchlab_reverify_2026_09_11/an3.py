import json, collections, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
SIDE={'faea0d7bd59c13ec':'buy','9527de9bd37c981a':'sell','18d3742869039938':'buy','5fc8472208090ba6':'sell'}
legs=[json.loads(l) for l in open('census_legs.jsonl')]
# per-router offset tests
CAND=[(5,10,11),(7,10,11),(6,9,10),(1,8,9),(6,10,11),(4,9,10)]
res=collections.defaultdict(lambda: collections.Counter())
tot=collections.Counter()
for l in legs:
    if not l['inner']:
        tot['(top-level)']+=1
        ta=l['tl_ta']
        if len(ta)>10 and ta[4]==l['pool'] and ta[9]==l['base'] and ta[10]==l['quote']: res['(top-level)']['(4,9,10)']+=1
        continue
    p=l['tl_prog']; tot[p]+=1
    ta=l['tl_ta']; o=[i for i,k in enumerate(ta) if k==LL]
    if not o: res[p]['NO_Q']+=1; continue
    q=o[0]
    for c in CAND:
        try:
            if ta[q+c[0]]==l['pool'] and ta[q+c[1]]==l['base'] and ta[q+c[2]]==l['quote']:
                res[p]['q+%s'%str(c)]+=1
        except IndexError: pass
    # absolute
    if len(ta)>10 and ta[4]==l['pool'] and ta[9]==l['base'] and ta[10]==l['quote']: res[p]['abs(4,9,10)']+=1
for p in sorted(tot, key=lambda x:-tot[x]):
    print('%-45s n=%3d  %s'%(p[:44],tot[p],dict(res[p])))
