import json, collections
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
AUTH='WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh'; EVA='2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr'
legs=[json.loads(l) for l in open('census_legs.jsonl')]
ok=0; bad=[]; multi=0
for l in legs:
    ta=l['tl_ta'] if l['inner'] else l['accs']
    hits=[i for i in range(len(ta)-17) if ta[i+1]==AUTH and ta[i+13]==EVA]
    got=False
    for i in hits:
        if ta[i+4]==l['pool'] and ta[i+9]==l['base'] and ta[i+10]==l['quote']: got=True
    if len(hits)>1: multi+=1
    if got: ok+=1
    else: bad.append((l['tl_prog'],l['sig'],len(hits)))
print('universal 18-key fallback (idx+1==authority, idx+13==event_authority): %d/%d = %.2f%%'%(ok,len(legs),100*ok/len(legs)))
print('legs with >1 candidate block:',multi)
print('misses:',collections.Counter(b[0] for b in bad))
for b in bad[:6]: print('  ',b)
