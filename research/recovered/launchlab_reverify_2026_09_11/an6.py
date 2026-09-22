import json, collections
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
AUTH='WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh'
legs=[json.loads(l) for l in open('census_legs.jsonl')]
stat=collections.defaultdict(collections.Counter)
pooloff=collections.defaultdict(collections.Counter); baseoff=collections.defaultdict(collections.Counter); quoteoff=collections.defaultdict(collections.Counter)
noauth=collections.Counter()
for l in legs:
    ta=l['tl_ta'] if l['inner'] else l['accs']
    p=l['tl_prog'] or '(top)'
    ia=[i for i,k in enumerate(ta) if k==AUTH]
    if not ia: noauth[p]+=1; continue
    a=ia[0]
    pooloff[p][ ta.index(l['pool'])-a if l['pool'] in ta else None ]+=1
    baseoff[p][ ta.index(l['base'])-a if l['base'] in ta else None ]+=1
    quoteoff[p][ ta.index(l['quote'])-a if l['quote'] in ta else None ]+=1
print('legs with no authority in top-level array:',dict(noauth), 'total', sum(noauth.values()))
print('\n%-30s %-16s %-16s %-16s'%('router','pool-auth','base-auth','quote-auth'))
for p in sorted(pooloff,key=lambda x:-sum(pooloff[x].values())):
    print('%-30s %-16s %-16s %-16s n=%d'%(p[:29],pooloff[p].most_common(2),baseoff[p].most_common(2),quoteoff[p].most_common(2),sum(pooloff[p].values())))
