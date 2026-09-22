import json, collections, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
SIDE={'faea0d7bd59c13ec':'buy','9527de9bd37c981a':'sell','18d3742869039938':'buy','5fc8472208090ba6':'sell'}
legs=[json.loads(l) for l in open('census_legs.jsonl')]
def u64(h,o):
    b=bytes.fromhex(h)
    return struct.unpack_from('<Q',b,o)[0] if o+8<=len(b) else None
sideres=collections.Counter(); sidebyr=collections.defaultdict(collections.Counter)
sizeres=collections.Counter(); sizebyr=collections.defaultdict(collections.Counter)
wrongs=[]
for l in legs:
    true_side=SIDE[l['disc']]; true_size=l['args'][0]
    p=l['tl_prog'] or '(top)'
    ta=l['tl_ta'] if l['inner'] else l['accs']
    d=l['tl_data'] if l['inner'] else l['data']
    o=[i for i,k in enumerate(ta) if k==LL]; q=o[0] if o else None
    s=None; sz=None
    if not l['inner']:
        s=true_side; sz=l['args'][0]   # discriminator + u64@8  (exact by construction)
    elif p=='FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9':
        b=bytes.fromhex(d)
        if len(b)>17:
            s='sell' if b[17]==1 else 'buy'
            if s=='sell': sz=u64(d,1)
    elif p=='JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4' and d[:16]=='bb64facc31c4af14':
        s='buy' if (len(ta)>4 and ta[4]==l['base']) else 'sell'
        if s=='sell': sz=u64(d,8)
    elif p=='GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1':
        if len(ta)>3 and ta[3]==l['base']: s='buy'
        elif len(ta)>1 and ta[1]==l['base']: s='sell'
        if s=='sell': sz=u64(d,8)
    elif p=='proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u':
        if len(ta)>4 and ta[4]==l['base']: s='buy'
        elif len(ta)>3 and ta[3]==l['base']: s='sell'
        if s=='sell': sz=u64(d,16)
    elif p=='term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3': s='buy'
    elif p=='J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd': s='buy'
    elif p=='GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU': s='sell'
    # side
    if s is None: sideres['unavailable']+=1; sidebyr[p]['unavail']+=1
    elif s==true_side: sideres['correct']+=1; sidebyr[p]['ok']+=1
    else:
        sideres['SILENTLY_WRONG']+=1; sidebyr[p]['WRONG']+=1
        wrongs.append((p,l['sig'],true_side,s,true_size,sz))
    # size
    if sz is None: sizeres['unavailable']+=1; sizebyr[p]['unavail']+=1
    elif sz==true_size: sizeres['exact']+=1; sizebyr[p]['exact']+=1
    else:
        sizeres['WRONG']+=1; sizebyr[p]['WRONG']+=1
        if (p,l['sig'],true_side,s,true_size,sz) not in wrongs: wrongs.append((p,l['sig'],true_side,s,true_size,sz))
print('SIDE  :',dict(sideres), 'n=%d'%len(legs))
print('SIZE  :',dict(sizeres))
print('\nper router side:',{k:dict(v) for k,v in sidebyr.items()})
print('\nper router size:',{k:dict(v) for k,v in sizebyr.items()})
print('\nWRONG cases:')
for w in wrongs: print('  ',w[0][:12],w[1],'true',w[2],w[4],'-> decoded',w[3],w[5], 'ratio %.4g'%((w[5]/w[4]) if (w[5] and w[4]) else 0))
