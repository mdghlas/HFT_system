from hx import *
import base64, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
SIG='7EeVJHfCCggzWnHAAkJSvrPYWGfxchMLfCNVXVfuuqjpynMcSVAweAgyhdtYsyGKvbSd3MbE4bdu73sBfC3V2za'
tx=gettx(SIG); print('slot',tx['slot'],'err',tx['meta']['err'])
raw=base64.b64decode(tx['transaction'][0]); msg=parse_msg(raw); ks=fullkeys(msg,tx['meta'])
CPI='e445a52e51cb9a1d'
def dump_ll(ix, accs, data, where):
    h=data[:8].hex()
    if h=='faea0d7bd59c13ec':
        ta=[ks[a] for a in accs]
        print(where,'buy_exact_in args',struct.unpack_from('<Q',data,8)[0],struct.unpack_from('<Q',data,16)[0],struct.unpack_from('<Q',data,24)[0])
        for i,k in enumerate(ta): print('   acc[%d]'%i,k)
    if h==CPI:
        ev=data[8:]
        print(where,'EVENT disc',ev[:8].hex(),'bodylen',len(ev)-8)
        globals()['EVBODY']=ev[8:]
for j,ix in enumerate(msg['ins']):
    if ks[ix['pi']]==LL: dump_ll(ix,ix['accs'],ix['data'],'TOP%d'%j)
    else: print('top',j,ks[ix['pi']],ix['data'][:8].hex(),len(ix['data']))
for g in tx['meta'].get('innerInstructions',[]):
    for ix in g['instructions']:
        if ks[ix['programIdIndex']]==LL:
            dump_ll(ix,ix['accounts'],d58(ix['data']),'INNER g%d sh%s'%(g['index'],ix.get('stackHeight')))
b=EVBODY
print('event body len',len(b),b.hex())
