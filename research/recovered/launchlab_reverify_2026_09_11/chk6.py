from hx import *
import base64, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
D={'faea0d7bd59c13ec':'buy_exact_in','9527de9bd37c981a':'sell_exact_in','18d3742869039938':'buy_exact_out','5fc8472208090ba6':'sell_exact_out'}
names=['total_base_sell','virtual_base','virtual_quote','real_base_before','real_quote_before','real_base_after','real_quote_after','amount_in','amount_out','protocol_fee','platform_fee','creator_fee','share_fee']
def ev(b):
    E={'pool':b58(b[0:32])}
    for i,n in enumerate(names): E[n]=struct.unpack_from('<Q',b,32+8*i)[0]
    E['dir']=b[136]; E['status']=b[137]
    if len(b)>138: E['exact_in']=b[138]
    return E
for SIG in ['211SWR2LrCPgNB9rcGgzZCp4Y8qERxvwRjPYyeowWFZQ6qu77oVe5JGM4FajtCZanPSbfii4aWL4q96jFWNh4i9Y']:
    tx=gettx(SIG); print(SIG[:14],'slot',tx['slot'],'err',tx['meta']['err'])
    raw=base64.b64decode(tx['transaction'][0]); msg=parse_msg(raw); ks=fullkeys(msg,tx['meta'])
    for j,ix in enumerate(msg['ins']):
        pid=ks[ix['pi']]; h=ix['data'][:8].hex()
        print(' top',j,pid,h,'nacc',len(ix['accs']),'dlen',len(ix['data']))
        if pid==LL and h in D:
            ta=[ks[a] for a in ix['accs']]
            print('   ARGS',D[h],struct.unpack_from('<Q',ix['data'],8)[0],struct.unpack_from('<Q',ix['data'],16)[0],struct.unpack_from('<Q',ix['data'],24)[0])
            print('   platform_cfg',ta[3],'pool',ta[4],'base',ta[9],'quote',ta[10],'btp',ta[11],'qtp',ta[12])
    for g in tx['meta'].get('innerInstructions',[]):
        for ix in g['instructions']:
            if ks[ix['programIdIndex']]==LL:
                dd=d58(ix['data'])
                if dd[:8].hex()=='e445a52e51cb9a1d' and dd[8:16].hex()=='bddb7fd34ee661ee':
                    E=ev(dd[16:]); print('   EVENT len',len(dd)-16)
                    for k,v in E.items(): print('     ',k,v)
                    globals()['EE']=E
