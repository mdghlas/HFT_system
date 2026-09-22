import json, collections, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
D={'faea0d7bd59c13ec':'buy','9527de9bd37c981a':'sell','18d3742869039938':'buy','5fc8472208090ba6':'sell'}
legs=[json.loads(l) for l in open('census_legs.jsonl')]
# q occurrence structure
occ=collections.defaultdict(collections.Counter)
for l in legs:
    if not l['inner']: continue
    o=[i for i,k in enumerate(l['tl_ta']) if k==LL]
    occ[l['tl_prog']][tuple(o)]+=1
for p,c in sorted(occ.items(), key=lambda x:-sum(x[1].values()))[:10]:
    n=sum(c.values()); two=sum(v for k,v in c.items() if len(k)==2); one=sum(v for k,v in c.items() if len(k)==1)
    gaps=set(k[1]-k[0] for k in c if len(k)==2)
    print('%-45s n=%3d  1occ=%3d 2occ=%3d gaps=%s  top=%s'%(p[:44],n,one,two,gaps,c.most_common(5)))
