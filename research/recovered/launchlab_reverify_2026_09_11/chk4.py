from hx import *
import base64, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
D={'faea0d7bd59c13ec':'buy_exact_in','9527de9bd37c981a':'sell_exact_in','18d3742869039938':'buy_exact_out','5fc8472208090ba6':'sell_exact_out'}
for SIG in ['512j9F9PNqUHCmP5PYdxXFy8LraYsQHWR7ktE7Yd8d1C1Fgp5aUqgVTp7H9kPULD3sUQsU5fZsxdRwwAErcPV7pm']:
    tx=gettx(SIG); print(SIG[:12],'slot',tx['slot'],'err',tx['meta']['err'])
    raw=base64.b64decode(tx['transaction'][0]); msg=parse_msg(raw); ks=fullkeys(msg,tx['meta'])
    for j,ix in enumerate(msg['ins']):
        pid=ks[ix['pi']]
        print(' top',j,pid,'dlen',len(ix['data']),'nacc',len(ix['accs']))
        if pid=='FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9':
            d=ix['data']; ta=[ks[a] for a in ix['accs']]
            print('   data',d.hex())
            print('   u64@1',struct.unpack_from('<Q',d,1)[0] if len(d)>=9 else None,' data[17]',d[17] if len(d)>17 else None)
            occ=[t for t,k in enumerate(ta) if k==LL]; print('   LL occ',occ)
            if occ:
                q=occ[0]; print('   ta[q+5]',ta[q+5],'ta[q+10]',ta[q+10],'ta[q+11]',ta[q+11])
    for g in tx['meta'].get('innerInstructions',[]):
        for ix in g['instructions']:
            if ks[ix['programIdIndex']]==LL:
                dd=d58(ix['data']); h=dd[:8].hex()
                if h in D:
                    ta=[ks[a] for a in ix['accounts']]
                    print('  INNER',D[h],'args',struct.unpack_from('<Q',dd,8)[0],struct.unpack_from('<Q',dd,16)[0],struct.unpack_from('<Q',dd,24)[0])
                    print('    pool',ta[4],'base',ta[9],'quote',ta[10])
    # pre/post token balances of signer for base mint
    signer=ks[0]; print('  signer',signer)
    for tb in tx['meta'].get('preTokenBalances',[]):
        if tb.get('owner')==signer: print('   pre ',tb['mint'],tb['uiTokenAmount']['amount'])
