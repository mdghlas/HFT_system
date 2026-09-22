import sys, json, base64, struct, collections
sys.path.insert(0,'.')
from hx import rpc, parse_msg, fullkeys, gettx, d58
TGT='2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG'
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
GSA='GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU'
sigs=rpc('getSignaturesForAddress',[TGT,{"limit":300}])
print('sigs',len(sigs),'ok',sum(1 for s in sigs if s.get('err') is None))
tips=collections.Counter(); sells=0; buys=0; culim=collections.Counter(); tail=collections.Counter()
rows=[]
for s in sigs:
    if s.get('err') is not None: continue
    tx=gettx(s['signature'])
    if not tx or not tx.get('meta'): continue
    raw=base64.b64decode(tx['transaction'][0]); m=parse_msg(raw); ks=fullkeys(m,tx['meta'])
    kind=None; tip=None
    for ix in m['ins']:
        p=ks[ix['pi']]; d=ix['data']
        if p==GSA and d[:1]==b'\x0c': kind='sell'
        if p==LL and d[:8].hex()=='faea0d7bd59c13ec': kind='buy'
        if p=='11111111111111111111111111111111' and len(d)==12 and struct.unpack_from('<I',d,0)[0]==2:
            tip=(struct.unpack_from('<Q',d,4)[0], ks[ix['accs'][1]])
        if p=='ComputeBudget111111111111111111111111111111' and d[:1]==b'\x02':
            culim[(len(d),struct.unpack_from('<I',d,1)[0])]+=1; tail[len(d)-5]+=1
    if kind:
        rows.append((kind,tip,s['signature'],tx['slot']))
        if kind=='sell': sells+=1
        else: buys+=1
        if tip: tips[(kind,)+ (tip[1],)]+=1
print('buys',buys,'sells',sells)
print('CU-limit (dlen,limit):',culim.most_common())
print('CU-limit trailing bytes count:',tail.most_common())
print('\ntip destinations by kind:',tips.most_common(12))
amts=collections.defaultdict(collections.Counter)
for k,t,sg,sl in rows:
    if t: amts[k][t[0]]+=1
for k,v in amts.items(): print(k,'tip amounts',v.most_common(8))
print('\nsample sells:',[(r[2][:16],r[1]) for r in rows if r[0]=='sell'][:8])
