import json, collections
legs=[json.loads(l) for l in open('census_legs.jsonl')]
txs=[json.loads(l) for l in open('census_tx.jsonl')]
print('legs',len(legs),'txs fetched',len(txs))
print('trade txs',sum(1 for t in txs if t.get('trade')),'nontrade',sum(1 for t in txs if t.get('trade') is False),'fail',sum(1 for t in txs if t.get('fetch') is False or t.get('parse') is False))
print('slots',min(t['slot'] for t in txs if 'slot' in t),max(t['slot'] for t in txs if 'slot' in t))
c=collections.Counter(l['tl_prog'] if l['inner'] else '(top-level)' for l in legs)
for k,v in c.most_common(30): print(' %5d %6.2f%% %s'%(v,100*v/len(legs),k))
print('\ndisc:',collections.Counter(l['disc'] for l in legs))
print('stack:',collections.Counter(str(l['stack']) for l in legs))
alt=[t for t in txs if t.get('trade')]
print('ALT use', sum(1 for t in alt if t['alts']), '/', len(alt))
