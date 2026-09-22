import json, collections
AUTH='WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh'
TP={'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA','TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb'}
legs=[json.loads(l) for l in open('census_legs.jsonl')]
ok=0; wrong=collections.Counter(); nores=collections.Counter(); okby=collections.Counter()
for l in legs:
    ta=l['tl_ta'] if l['inner'] else l['accs']
    p=l['tl_prog'] or '(top)'
    ia=[i for i,k in enumerate(ta) if k==AUTH]
    if not ia: nores[p]+=1; continue
    a=ia[0]
    if a+9>=len(ta): nores[p]+=1; continue
    pool=ta[a+3]
    if ta[a+8] in TP and ta[a+9] in TP:
        base,quote=ta[a+6],ta[a+7]
    elif a+11<len(ta) and ta[a+10] in TP and ta[a+11] in TP:
        base,quote=ta[a+8],ta[a+9]
    else:
        nores[p]+=1; continue
    if (pool,base,quote)==(l['pool'],l['base'],l['quote']): ok+=1; okby[p]+=1
    else: wrong[p]+=1
print('UNIVERSAL authority-anchored rule (no router table): correct %d/%d = %.2f%%'%(ok,len(legs),100*ok/len(legs)))
print('  silently wrong:',dict(wrong),sum(wrong.values()))
print('  refused (unavailable):',dict(nores),sum(nores.values()))
print('  correct by router:',okby.most_common())
