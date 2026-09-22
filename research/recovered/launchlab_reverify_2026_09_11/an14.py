import json, collections, struct
legs=[json.loads(l) for l in open('census_legs.jsonl')]
txs=[json.loads(l) for l in open('census_tx.jsonl')]
names=['total_base_sell','virtual_base','virtual_quote','real_base_before','real_quote_before','real_base_after','real_quote_after','amount_in','amount_out','protocol_fee','platform_fee','creator_fee','share_fee']
def ev(h):
    b=bytes.fromhex(h); return {n:struct.unpack_from('<Q',b,32+8*i)[0] for i,n in enumerate(names)}
# arg vs event gap
gap=collections.Counter(); ex=[]
for l in legs:
    if not l.get('ev'): continue
    E=ev(l['ev']); arg=l['args'][0]
    tgt=E['amount_out'] if l['disc']=='18d3742869039938' else E['amount_in']
    if arg==tgt: gap['equal']+=1
    else:
        r=(arg-tgt)/tgt
        bps=round(-r*10000) if l['disc']!='18d3742869039938' else round((tgt-arg)/tgt*10000)
        gap['bps_%d'%bps]+=1
        if len(ex)<4: ex.append((l['sig'],l['disc'],arg,tgt))
print('arg vs event:',gap.most_common(12))
print('examples:',ex)
# DFlow discriminators
df=collections.Counter(); dfl=collections.Counter()
for l in legs:
    if l['tl_prog']=='DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH':
        df[l['tl_data'][:16]]+=1; dfl[(l['tl_data'][:16],len(l['tl_data'])//2)]+=1
print('\nDFlow top-level discriminators:',df.most_common())
print('  by (disc,len):',dfl.most_common(12))
# GMGN discs
gm=collections.Counter(l['tl_data'][:16] for l in legs if l['tl_prog']=='GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1')
print('GMGN discs:',gm.most_common())
ax=collections.Counter(l['tl_data'][:2] for l in legs if l['tl_prog']=='FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9')
print('Axiom opcode byte0:',ax.most_common())
jp=collections.Counter(l['tl_data'][:16] for l in legs if l['tl_prog']=='JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4')
print('Jupiter discs:',jp.most_common())
g7=collections.Counter(l['tl_data'][:16] for l in legs if l['tl_prog']=='G7MVcM9YzGxrmLtmobUgyt8A6WhQ2dgQX3aSJcPejdEp')
print('G7MVcM9Y discs:',g7.most_common())
# ALT: program id ALT-only
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
tr=[t for t in txs if t.get('trade')]
print('\ntrade txs',len(tr),'with >=1 ALT',sum(1 for t in tr if t['alts']))
alttabs=collections.Counter()
for t in tr:
    for a in t['alts']: alttabs[a]+=1
print('distinct ALT tables',len(alttabs),'total refs',sum(alttabs.values()))
print('top tables',alttabs.most_common(5))
# quote mint distribution
qm=collections.Counter(l['quote'] for l in legs); print('\ndistinct quote mints',len(qm),qm.most_common(10))
pools=collections.Counter(l['pool'] for l in legs); print('distinct pools',len(pools))
pc=collections.Counter(l['platform_cfg'] for l in legs); print('platform configs',pc.most_common(5))
