import json, collections, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
legs=[json.loads(l) for l in open('census_legs.jsonl')]
W={'3pFBoUp5gN7NeXbPnVQURDznSb4CW2xXv22vBEmxWofabcs8gjwFxAJWrMW1oWxY5hAGyi9PZvdqJQ3ni753cSGD',
   '3Uzwc5P2vnZ3VK9QPZKr92bbx9vUF3vsVbC7g6HnoztSTUZMGv9GRmoKYT35uNpY7LGbR2uWaULwWuraGdXfByqU',
   '2iPG93PVgk7Y1dSVNWNfgdnys5wPo4M9ABGysqtJWP1NQPwuzkmyAkis9CQNx4DLxKTwqPZicZZS6LSkqgUKyzxG'}
# Axiom sells: declared @1 vs true vs signer pre-balance of base mint
ax=[l for l in legs if l['tl_prog']=='FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9' and l['disc']=='9527de9bd37c981a']
print('axiom sells',len(ax))
c=collections.Counter(); minfix=0; exact=0
for l in ax:
    d=bytes.fromhex(l['tl_data']); dec=struct.unpack_from('<Q',d,1)[0]; true=l['args'][0]
    pre={m:int(a) for m,a,o in l['pre'] if o==l['signer']}
    bal=pre.get(l['base'])
    if dec==true: exact+=1; c['exact']+=1
    else:
        c['clamped']+=1
        print('  ',l['sig'][:20],'declared',dec,'true',true,'pre_balance',bal,'min(dec,bal)==true?',(bal is not None and min(dec,bal)==true))
        if bal is not None and min(dec,bal)==true: minfix+=1
print('exact',exact,'clamped',c['clamped'],'min(declared,cached_balance) fixes',minfix)
# Jupiter route_v2 circularity
jv=[l for l in legs if l['tl_prog']=='JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4' and l['tl_data'][:16]=='bb64facc31c4af14']
circ=[l for l in jv if len(l['tl_ta'])>4 and l['tl_ta'][3]==l['tl_ta'][4]]
print('\njupiter route_v2 legs',len(jv),' circular (ta[3]==ta[4])',len(circ))
for l in circ[:5]: print('  ',l['sig'][:20],'true',l['disc'])
# how many jup route_v2 buys have ta[4]!=base (would invert)
bad=[l for l in jv if l['disc']=='faea0d7bd59c13ec' and not (len(l['tl_ta'])>4 and l['tl_ta'][4]==l['base'])]
print('route_v2 buys where ta[4]!=base (rule inverts):',len(bad),'of',sum(1 for l in jv if l['disc']=='faea0d7bd59c13ec'))
sell=[l for l in jv if l['disc']=='9527de9bd37c981a']
badsell=[l for l in sell if (len(l['tl_ta'])>4 and l['tl_ta'][4]==l['base'])]
print('route_v2 sells where ta[4]==base (rule inverts):',len(badsell),'of',len(sell))
# guard proposal: require ta[3]!=ta[4]
print('\nGUARD ta[3]!=ta[4]: route_v2 legs passing',sum(1 for l in jv if l['tl_ta'][3]!=l['tl_ta'][4]),'/',len(jv))
