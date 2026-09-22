from hx import *
import base64, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
DISCS={'faea0d7bd59c13ec':'buy_exact_in','9527de9bd37c981a':'sell_exact_in','18d3742869039938':'buy_exact_out','5fc8472208090ba6':'sell_exact_out'}
SIG='47iykd9i1DH8naomTgZuL72XoBF6tzTQAMHexJ5mmZtUzxitpijjkpdWohFcE9XiWfpWPNsEUN7TQ3Z6dPGdUQeL'
tx=gettx(SIG); print('slot',tx['slot'],'err',tx['meta']['err'])
raw=base64.b64decode(tx['transaction'][0]); msg=parse_msg(raw); ks=fullkeys(msg,tx['meta'])
for j,ix in enumerate(msg['ins']):
    pid=ks[ix['pi']]
    print(j,pid,'nacc',len(ix['accs']),'dlen',len(ix['data']))
    if pid=='DDDDUigGhUBq9LGJFEsbNckwuQiYJY6y5kFXF5tbpL9Z':
        d=ix['data']; print('  payload',d.hex())
        p=d.find(bytes.fromhex('faea0d7bd59c13ec'))
        print('  embedded LL disc at',p, d[p:p+32].hex() if p>=0 else '')
        if p>=0:
            print('  emb args', struct.unpack_from('<Q',d,p+8)[0], struct.unpack_from('<Q',d,p+16)[0], struct.unpack_from('<Q',d,p+24)[0])
for g in tx['meta'].get('innerInstructions',[]):
    for ix in g['instructions']:
        pid=ks[ix['programIdIndex']]
        if pid==LL:
            dd=d58(ix['data']); h=dd[:8].hex()
            if h in DISCS:
                ta=[ks[a] for a in ix['accounts']]
                print('INNER',DISCS[h],struct.unpack_from('<Q',dd,8)[0],struct.unpack_from('<Q',dd,16)[0],struct.unpack_from('<Q',dd,24)[0])
                print('  pool',ta[4],'base',ta[9],'quote',ta[10])
# exhaustive u64 scan for 90248 in payload
for j,ix in enumerate(msg['ins']):
    if ks[ix['pi']]=='DDDDUigGhUBq9LGJFEsbNckwuQiYJY6y5kFXF5tbpL9Z':
        d=ix['data']
        hits=[o for o in range(len(d)-7) if struct.unpack_from('<Q',d,o)[0]==90248]
        hits4=[o for o in range(len(d)-3) if struct.unpack_from('<I',d,o)[0]==90248]
        print('u64 scan for 90248:',hits,'u32 scan:',hits4,'payload len',len(d))
