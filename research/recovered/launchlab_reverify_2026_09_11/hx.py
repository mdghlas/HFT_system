import sys, os, json, time, urllib.request, hashlib
sys.path.insert(0,'/home/mdghlas/hft_system_decoded/base58-2.1.1-py3-none-any.whl')
import base58
SCR='/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/launchlab'
K=None
for line in open('/home/mdghlas/pump_scorer/.env'):
    if line.startswith('HELIUS_API_KEY'):
        K=line.split('=',1)[1].strip().strip('"').strip("'")
URL='https://mainnet.helius-rpc.com/?api-key='+K

def rpc(method, params, tries=5):
    body=json.dumps({"jsonrpc":"2.0","id":1,"method":method,"params":params}).encode()
    for i in range(tries):
        try:
            req=urllib.request.Request(URL, data=body, headers={'Content-Type':'application/json'})
            with urllib.request.urlopen(req, timeout=60) as r:
                d=json.loads(r.read())
            if 'error' in d:
                if 'rate' in json.dumps(d['error']).lower(): time.sleep(1+i); continue
                return {'__err__':d['error']}
            return d.get('result')
        except Exception as e:
            time.sleep(0.5+i)
    return None

def gettx(sig, cache=True):
    p=os.path.join(SCR,'tx',sig+'.json')
    if cache and os.path.exists(p):
        return json.load(open(p))
    r=rpc('getTransaction',[sig,{"encoding":"base64","maxSupportedTransactionVersion":0,"commitment":"confirmed"}])
    if r: json.dump(r,open(p,'w'))
    return r

def getacc(pk):
    p=os.path.join(SCR,'tx','ACC_'+pk+'.json')
    if os.path.exists(p): return json.load(open(p))
    r=rpc('getAccountInfo',[pk,{"encoding":"base64"}])
    if r: json.dump(r,open(p,'w'))
    return r

def b58(b): return base58.b58encode(bytes(b)).decode()
def d58(s): return base58.b58decode(s)
def disc(name): return hashlib.sha256(name.encode()).digest()[:8].hex()

# ---- minimal solana message parser (legacy + v0) ----
def rdu16c(b,i):
    v=0; s=0
    while True:
        c=b[i]; i+=1; v |= (c&0x7f)<<s
        if not (c&0x80): break
        s+=7
    return v,i

def parse_msg(raw):
    b=raw; i=0
    sigcnt,i = rdu16c(b,i); i += 64*sigcnt
    ver=None
    if b[i]&0x80:
        ver=b[i]&0x7f; i+=1
    else: ver='legacy'
    numreq=b[i]; numro_signed=b[i+1]; numro_unsigned=b[i+2]; i+=3
    nkeys,i = rdu16c(b,i)
    keys=[]
    for _ in range(nkeys):
        keys.append(b58(b[i:i+32])); i+=32
    bh=b58(b[i:i+32]); i+=32
    nins,i = rdu16c(b,i)
    ins=[]
    for _ in range(nins):
        pid=b[i]; i+=1
        na,i = rdu16c(b,i)
        accs=list(b[i:i+na]); i+=na
        dl,i = rdu16c(b,i)
        data=bytes(b[i:i+dl]); i+=dl
        ins.append({'pi':pid,'accs':accs,'data':data})
    alts=[]
    if ver==0:
        nalt,i = rdu16c(b,i)
        for _ in range(nalt):
            k=b58(b[i:i+32]); i+=32
            nw,i = rdu16c(b,i); w=list(b[i:i+nw]); i+=nw
            nr,i = rdu16c(b,i); r=list(b[i:i+nr]); i+=nr
            alts.append({'key':k,'w':w,'r':r})
    return {'ver':ver,'static':keys,'ins':ins,'alts':alts,'numreq':numreq,'ro_signed':numro_signed,'ro_unsigned':numro_unsigned}

def fullkeys(msg, meta):
    ks=list(msg['static'])
    la=(meta or {}).get('loadedAddresses') or {}
    ks += la.get('writable',[]) + la.get('readonly',[])
    return ks
