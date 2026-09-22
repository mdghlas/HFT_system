from hx import *
import base64, struct
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
D={'faea0d7bd59c13ec':'buy_exact_in','9527de9bd37c981a':'sell_exact_in','18d3742869039938':'buy_exact_out','5fc8472208090ba6':'sell_exact_out'}
SIGS=['5hVNb5j3G9jibusVd2oDQx9qNmSp1hpduPrtDBY55PzzGgqRX7YfQNvivyJizUAJ51VyQXArWgdUjbLdHjeg5R5P',
      '2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo',
      '468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD',
      '322UNCbszbsUQe8UtMrVJgSiHbtA82ZhtYivLopkjEUimkExpKaxpCa3hEyPVVqT2mHvATAgRHahScJSd4C9zGuQ']
for SIG in SIGS:
    tx=gettx(SIG)
    if not tx or 'meta' not in tx: print(SIG[:12],'FETCH FAIL',tx); continue
    raw=base64.b64decode(tx['transaction'][0]); msg=parse_msg(raw); ks=fullkeys(msg,tx['meta'])
    print('\n==',SIG[:20],'slot',tx['slot'],'err',tx['meta']['err'],'fee',tx['meta']['fee'],'ver',msg['ver'],'nalt',len(msg['alts']))
    for j,ix in enumerate(msg['ins']):
        pid=ks[ix['pi']]; d=ix['data']
        extra=''
        if pid=='ComputeBudget111111111111111111111111111111':
            if d[0]==2: extra='SetCULimit %d dlen=%d tail=%s'%(struct.unpack_from('<I',d,1)[0],len(d),d[5:].hex())
            elif d[0]==3: extra='SetCUPrice %d dlen=%d tail=%s'%(struct.unpack_from('<Q',d,1)[0],len(d),d[9:].hex())
            else: extra='CB op %d'%d[0]
        if pid=='11111111111111111111111111111111':
            op=struct.unpack_from('<I',d,0)[0]
            if op==2: extra='SystemTransfer %d -> %s'%(struct.unpack_from('<Q',d,4)[0], ks[ix['accs'][1]])
            else: extra='System op %d'%op
        if pid==LL and d[:8].hex() in D:
            extra='%s args %s nacc %d'%(D[d[:8].hex()],[struct.unpack_from('<Q',d,o)[0] for o in (8,16,24)],len(ix['accs']))
        print(' ',j,pid,d[:12].hex(),extra)
    for g in tx['meta'].get('innerInstructions',[]):
        for ix in g['instructions']:
            if ks[ix['programIdIndex']]==LL:
                dd=d58(ix['data'])
                if dd[:8].hex() in D:
                    ta=[ks[a] for a in ix['accounts']]
                    print('   INNER g%d'%g['index'],D[dd[:8].hex()],[struct.unpack_from('<Q',dd,o)[0] for o in (8,16,24)],'pool',ta[4])
