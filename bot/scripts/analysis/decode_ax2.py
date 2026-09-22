import sys,gzip,struct,json,base64,glob,collections
sys.path.insert(0,'/tmp/claude-1000/-home-mdghlas-HFT-system/d7c30540-f3d9-4a8a-9a45-347dfe7d1615/scratchpad')
d=sys.argv[1]
lines=[json.loads(l) for l in open(glob.glob(d+'/triggers_*.jsonl')[0])]
want=set(l['sig'] for l in lines if l.get('terminal')=='axiom')
f=glob.glob(d+'/frames/*.gz')[0]
B58='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58(b):
    n=int.from_bytes(b,'big');s=''
    while n: n,r=divmod(n,58); s=B58[r]+s
    return '1'*(len(b)-len(b.lstrip(b'\0')))+s
def shortvec(b,o):
    n=0;sh=0
    while True:
        x=b[o];o+=1;n|=(x&0x7f)<<sh;sh+=7
        if x<0x80: break
    return n,o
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
        return hdr[0],keys,ixs
    p=0;nsig,p=shortvec(tx,p);p+=64*nsig
    ver=tx[p]; p+=1 if ver&0x80 else 0
    hdr=tx[p:p+3];p+=3
    nk,p=shortvec(tx,p); keys=[tx[p+32*i:p+32*i+32] for i in range(nk)]; p+=32*nk
    p+=32; nix,p=shortvec(tx,p); ixs=[]
    for i in range(nix):
        prog=tx[p];p+=1; na,p=shortvec(tx,p); accts=list(tx[p:p+na]);p+=na; nd,p=shortvec(tx,p); dat=tx[p:p+nd];p+=nd
        ixs.append((prog,accts,dat))
    return hdr[0],keys,ixs
AX='FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9'
EV='e445a52e51cb9a1d'; TRADE='bddb7fd34ee661ee'
seen=collections.Counter(); stats=collections.defaultdict(collections.Counter)
import hashlib
def sha(x): return hashlib.sha256(x).hexdigest()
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
        nsigners,keys,ixs=parse(tx)
        # events
        evs=[]
        for g in r['transaction']['meta'].get('innerInstructions',[]):
            for ii in g['instructions']:
                dat=base64.b16encode(bytes(__import__('base58').b58decode(ii['data']))).decode().lower() if False else None
        # decode inner data with our own b58 decode
        def b58dec(s):
            n=0
            for c in s: n=n*58+B58.index(c)
            b=n.to_bytes((n.bit_length()+7)//8,'big')
            return b'\0'*(len(s)-len(s.lstrip('1')))+b
        for g in r['transaction']['meta'].get('innerInstructions',[]):
            for ii in g['instructions']:
                dat=b58dec(ii['data'])
                if dat[:8].hex()==EV and dat[8:16].hex()==TRADE:
                    body=dat[16:]
                    mint=b58(body[0:32]); sol=struct.unpack_from('<Q',body,32)[0]; tok=struct.unpack_from('<Q',body,40)[0]; isbuy=body[48]; user=b58(body[49:81]); fee=struct.unpack_from('<Q',body,161)[0]; cfee=struct.unpack_from('<Q',body,209)[0]
                    evs.append((g['index'],mint,sol,tok,isbuy,user,fee,cfee))
        for ixi,(prog,accts,dat) in enumerate(ixs):
            if prog>=len(keys) or b58(keys[prog])!=AX or dat[0]!=0 or len(dat)<22: continue
            n=dat[18]; route=dat[19:19+n].hex(); is_sell=dat[17]; p1=struct.unpack_from('<Q',dat,1)[0]
            ev=[e for e in evs if e[0]==ixi]
            if not ev: stats[route]['noevent']+=1; continue
            e=ev[0]
            k=lambda i: b58(keys[accts[i]]) if i<len(accts) and accts[i]<len(keys) else None
            # candidate positions for mint, user, curve(=pda), ata
            mint_pos=[i for i in range(len(accts)) if k(i)==e[1]]
            user_pos=[i for i in range(len(accts)) if k(i)==e[5]]
            signer_pos=[i for i in range(len(accts)) if accts[i]<nsigners]
            pump_pos=[i for i in range(len(accts)) if k(i)=='6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P']
            amm_pos=[i for i in range(len(accts)) if k(i)=='pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA']
            stats[route]['n']+=1
            stats[route][('na',len(accts))]+=1
            stats[route][('mint',tuple(mint_pos))]+=1
            stats[route][('user',tuple(user_pos))]+=1
            stats[route][('signers',tuple(signer_pos))]+=1
            stats[route][('pump',tuple(pump_pos))]+=1
            stats[route][('amm',tuple(amm_pos))]+=1
            stats[route][('is_sell',is_sell,'ev_is_buy',e[4])]+=1
            if e[4]==1:
                tot=e[2]+e[6]+e[7]
                stats[route][('buy p1-total', min(max(p1-tot,-3),3))]+=1
            else:
                stats[route][('sell p1==tok', p1==e[3], 'p1>=tok', p1>=e[3])]+=1
for route,c in stats.items():
    print('route',route)
    for k,v in sorted(c.items(), key=lambda kv:-kv[1])[:24]: print('   ',v,k)
