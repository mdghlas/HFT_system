import json, collections
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
AUTH='WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh'
TP={'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA','TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb'}
TBL={'FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9':('q',5,10,11),
 'JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4':('q',5,10,11),
 'DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH':('q',5,10,11),
 'BBRouter1cVunVXvkcqeKkZQcBK7ruan37PPm3xzWaXD':('q',5,10,11),
 'GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1':('q',7,10,11),
 'proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u':('q',7,10,11),
 'G7MVcM9YzGxrmLtmobUgyt8A6WhQ2dgQX3aSJcPejdEp':('q',7,10,11),
 'term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3':('q',1,8,9),
 'J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd':('abs',4,9,10),
 'GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU':('abs',4,9,10)}
legs=[json.loads(l) for l in open('census_legs.jsonl')]
ok=0; wrong=collections.Counter(); nores=collections.Counter(); src=collections.Counter()
for l in legs:
    ta=l['tl_ta'] if l['inner'] else l['accs']
    p=l['tl_prog'] or '(top)'
    got=None
    if not l['inner']: got=(ta[4],ta[9],ta[10]); s='top-level'
    elif p in TBL:
        m,a1,a2,a3=TBL[p]; s='table'
        if m=='abs': got=(ta[a1],ta[a2],ta[a3]) if len(ta)>a3 else None
        else:
            o=[i for i,k in enumerate(ta) if k==LL]
            if o and o[0]+a3<len(ta): q=o[0]; got=(ta[q+a1],ta[q+a2],ta[q+a3])
    if got is None:
        s='fallback'
        ia=[i for i,k in enumerate(ta) if k==AUTH]
        if ia and ia[0]+11<len(ta):
            a=ia[0]
            if ta[a+8] in TP and ta[a+9] in TP: got=(ta[a+3],ta[a+6],ta[a+7])
            elif ta[a+10] in TP and ta[a+11] in TP: got=(ta[a+3],ta[a+8],ta[a+9])
    if got is None: nores[p]+=1
    elif got==(l['pool'],l['base'],l['quote']): ok+=1; src[s]+=1
    else: wrong[p]+=1
print('TABLE + strict authority fallback: correct %d/%d = %.2f%%'%(ok,len(legs),100*ok/len(legs)))
print(' by source',dict(src))
print(' SILENTLY WRONG %d %s'%(sum(wrong.values()),dict(wrong)))
print(' REFUSED %d %s'%(sum(nores.values()),dict(nores)))
