from hx import *
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
DISCS={'faea0d7bd59c13ec':'buy_exact_in','9527de9bd37c981a':'sell_exact_in','18d3742869039938':'buy_exact_out','5fc8472208090ba6':'sell_exact_out'}
SIG='3VD4t3MTukAwM7vbioGja5BNiEonA5rKZ94tMSuCYLREmPEiFNbu1BLmPmeNBnXaFVYGovBD19rYWi5iHmZAAy6B'
import base64
tx=gettx(SIG)
print('slot',tx['slot'],'err',tx['meta']['err'])
raw=base64.b64decode(tx['transaction'][0])
msg=parse_msg(raw)
ks=fullkeys(msg,tx['meta'])
print('nstatic',len(msg['static']),'nfull',len(ks))
for j,ix in enumerate(msg['ins']):
    pid=ks[ix['pi']]
    print(j,pid,ix['data'][:8].hex(),'nacc',len(ix['accs']),'dlen',len(ix['data']))
    if pid=='JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4':
        ta=[ks[a] for a in ix['accs']]
        print('  data[0:24]',ix['data'][:24].hex())
        for t in range(min(14,len(ta))): print('   ta[%d]'%t, ta[t])
        print('  q occurrences', [t for t,k in enumerate(ta) if k==LL])
# inner
for g in tx['meta'].get('innerInstructions',[]):
    for ix in g['instructions']:
        pid=ks[ix['programIdIndex']]
        if pid==LL:
            d=d58(ix['data'])
            h=d[:8].hex()
            if h in DISCS:
                import struct
                a=struct.unpack_from('<Q',d,8)[0]; b_=struct.unpack_from('<Q',d,16)[0]; c=struct.unpack_from('<Q',d,24)[0]
                ta=[ks[a2] for a2 in ix['accounts']]
                print('INNER group',g['index'],'sh',ix.get('stackHeight'),DISCS[h],h,'args',a,b_,c)
                print('   pool',ta[4],'base',ta[9],'quote',ta[10],'naccs',len(ta))
