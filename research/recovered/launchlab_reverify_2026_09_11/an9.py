import json, collections
AUTH='WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh'
TP={'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA','TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb'}
SYS='11111111111111111111111111111111'
legs=[json.loads(l) for l in open('census_legs.jsonl')]
for name,rule in [('A: (a+8,a+9) unless both are token programs then (a+6,a+7)','A')]:
    ok=0; wrong=collections.Counter(); nores=collections.Counter()
    for l in legs:
        ta=l['tl_ta'] if l['inner'] else l['accs']
        p=l['tl_prog'] or '(top)'
        ia=[i for i,k in enumerate(ta) if k==AUTH]
        if not ia or ia[0]+9>=len(ta): nores[p]+=1; continue
        a=ia[0]; pool=ta[a+3]
        if ta[a+8] in TP and ta[a+9] in TP:
            if a+7>=len(ta): nores[p]+=1; continue
            base,quote=ta[a+6],ta[a+7]
        else: base,quote=ta[a+8],ta[a+9]
        if base in TP or quote in TP or base==SYS or quote==SYS: nores[p]+=1; continue
        if (pool,base,quote)==(l['pool'],l['base'],l['quote']): ok+=1
        else: wrong[p]+=1
    print(name)
    print('  correct %d/%d = %.2f%%  wrong %d %s  refused %d %s'%(ok,len(legs),100*ok/len(legs),sum(wrong.values()),dict(wrong),sum(nores.values()),dict(nores)))
