import json, collections
AUTH='WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh'
legs=[json.loads(l) for l in open('census_legs.jsonl')]
tot=0; poolok=0; miss=collections.Counter()
combos=collections.defaultdict(collections.Counter)
for l in legs:
    ta=l['tl_ta'] if l['inner'] else l['accs']
    p=l['tl_prog'] or '(top)'
    ia=[i for i,k in enumerate(ta) if k==AUTH]
    tot+=1
    if not ia: miss[p]+=1; continue
    a=ia[0]
    if a+3<len(ta) and ta[a+3]==l['pool']: poolok+=1
    else: miss[p]+=1
    # base/quote offsets relative to a, tested positionally
    bo=[d for d in range(-4,20) if 0<=a+d<len(ta) and ta[a+d]==l['base']]
    qo=[d for d in range(-4,20) if 0<=a+d<len(ta) and ta[a+d]==l['quote']]
    combos[p][(tuple(bo),tuple(qo))]+=1
print('pool = ta[i_auth+3]: %d/%d = %.2f%%'%(poolok,tot,100*poolok/tot))
print('misses:',dict(miss))
print()
for p in sorted(combos,key=lambda x:-sum(combos[x].values()))[:12]:
    print('%-30s n=%3d base/quote offsets: %s'%(p[:29],sum(combos[p].values()),combos[p].most_common(3)))
