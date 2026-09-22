import sys,gzip,struct,json,base64,glob,collections
d=sys.argv[1]; term=sys.argv[2]; limit=int(sys.argv[3]) if len(sys.argv)>3 else 400
lines=[json.loads(l) for l in open(glob.glob(d+'/triggers_*.jsonl')[0])]
want=set(l['sig'] for l in lines if l.get('terminal')==term and l['ev']=='discard')
want=set(list(want)[:limit])
f=glob.glob(d+'/frames/*.gz')[0]
def shortvec(b,o):
    n=0;sh=0
    while True:
        x=b[o];o+=1;n|=(x&0x7f)<<sh;sh+=7
        if x<0x80: break
    return n,o
B58='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58(b):
    n=int.from_bytes(b,'big');s=''
    while n: n,r=divmod(n,58); s=B58[r]+s
    return '1'*(len(b)-len(b.lstrip(b'\0')))+s
PROGS={'axiom':'FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9','pump-mobile':'6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB','direct':'6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P','padre':'term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3'}
PROG=PROGS[term]
def parse(tx):
    if tx[0]==0x81:
        p=1; hdr=tx[p:p+3]; p+=3; mask=struct.unpack_from('<I',tx,p)[0]; p+=4; p+=32
        nix=tx[p]; nk=tx[p+1]; p+=2
        keys=[tx[p+32*i:p+32*i+32] for i in range(nk)]; p+=32*nk
        if mask&3: p+=8
        if mask&4: p+=4
        if mask&8: p+=4
        if mask&16: p+=4
        hdrs=[]
        for i in range(nix):
            hdrs.append((tx[p],tx[p+1],struct.unpack_from('<H',tx,p+2)[0])); p+=4
        ixs=[]
        for (prog,na,nd) in hdrs:
            accts=list(tx[p:p+na]); p+=na; dat=tx[p:p+nd]; p+=nd
            ixs.append((prog,accts,dat))
        return 'v1',keys,nk,ixs
    p=0;nsig,p=shortvec(tx,p);p+=64*nsig
    ver=tx[p]; p+=1 if ver&0x80 else 0
    p+=3
    nk,p=shortvec(tx,p); keys=[tx[p+32*i:p+32*i+32] for i in range(nk)]; p+=32*nk
    p+=32; nix,p=shortvec(tx,p); ixs=[]
    for i in range(nix):
        prog=tx[p];p+=1; na,p=shortvec(tx,p); accts=list(tx[p:p+na]);p+=na; nd,p=shortvec(tx,p); dat=tx[p:p+nd];p+=nd
        ixs.append((prog,accts,dat))
    return ('v0' if ver&0x80 else 'legacy'),keys,nk,ixs
shapes=collections.Counter(); shown=0
def key(keys,nk,idx): return b58(keys[idx])[:8] if idx<nk else 'ALT%d'%idx
with gzip.open(f,'rb') as fh:
    fh.read(7)
    while True:
        h=fh.read(4)
        if len(h)<4: break
        ln=struct.unpack('<I',h)[0]; rec=fh.read(ln); kind=rec[0]; payload=rec[25:]
        if kind!=1: continue
        if not want: break
        j=json.loads(payload); r=j['params']['result']
        if r['signature'] not in want: continue
        want.discard(r['signature'])
        tx=base64.b64decode(r['transaction']['transaction'][0])
        ver,keys,nk,ixs=parse(tx)
        for (prog,accts,dat) in ixs:
            if prog<nk and b58(keys[prog])==PROG:
                n=dat[18] if len(dat)>18 else -1
                route=dat[19:19+n].hex() if n>=0 else ''
                shapes[(dat[0], len(dat), route, dat[17] if len(dat)>17 else -1, len(accts), ver)]+=1
                if shown<int(sys.argv[4]) if len(sys.argv)>4 else 3:
                    shown+=1
                    print('sig',r['signature'][:10],ver,'data',dat.hex(),'na',len(accts),'static',nk)
                    print('  named', {i:key(keys,nk,a) for i,a in enumerate(accts)})
                    logs=[l for l in r['transaction']['meta'].get('logMessages',[]) if 'invoke' in l or 'Instruction' in l]
                    print('  logs',[l.replace('Program ','')[:30] for l in logs[:10]])
for k,v in shapes.most_common(15): print(v,k)
