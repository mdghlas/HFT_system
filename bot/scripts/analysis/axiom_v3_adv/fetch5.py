import os,json,urllib.request,sys,time,struct
sys.path.insert(0,'/home/mdghlas/HFT_system/bot/scripts/analysis/axiom_v3')
from pda import fpa,b58d,b58e
K=os.environ['HELIUS_API_KEY']
URL=f"https://mainnet.helius-rpc.com/?api-key={K}"
AX="FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
WSOL="So11111111111111111111111111111111111111112"
EV="e445a52e51cb9a1d"; TRADE="bddb7fd34ee661ee"
B58='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
IDX={c:i for i,c in enumerate(B58)}
def b58dec(s):
    n=0
    for c in s: n=n*58+IDX[c]
    b=n.to_bytes((n.bit_length()+7)//8,'big')
    return b'\0'*(len(s)-len(s.lstrip('1')))+b
def batch(reqs):
    req=urllib.request.Request(URL,data=json.dumps(reqs).encode(),headers={"Content-Type":"application/json"})
    for a in range(4):
        try: return json.load(urllib.request.urlopen(req,timeout=120))
        except Exception:
            if a==3: raise
            time.sleep(2*(a+1))
PDAC={}
def curve_pda(mint):
    if mint not in PDAC:
        PDAC[mint]=fpa([b"bonding-curve",b58d(mint)],PUMP)[0]
    return PDAC[mint]
D=os.environ['AX5_DIR']
sigs=json.load(open(D+'/sigsADV.json'))
sel=sigs[int(sys.argv[1]):int(sys.argv[2])]
calls=0
fo=open(D+'/'+sys.argv[3],'w')
for i in range(0,len(sel),10):
    chunk=sel[i:i+10]
    reqs=[{"jsonrpc":"2.0","id":j,"method":"getTransaction","params":[s["signature"],{"encoding":"jsonParsed","maxSupportedTransactionVersion":1,"commitment":"confirmed"}]} for j,s in enumerate(chunk)]
    resp=batch(reqs); calls+=len(chunk)
    for r in resp:
        tx=r.get("result")
        if not tx: continue
        msg=tx["transaction"]["message"]; meta=tx["meta"]
        keys=[k["pubkey"] for k in msg["accountKeys"]]
        la=meta.get("loadedAddresses") or {}
        keys=keys+la.get("writable",[])+la.get("readonly",[])
        signers=[k["pubkey"] for k in msg["accountKeys"] if k.get("signer")]
        axixs=[]
        for ixi,ix in enumerate(msg["instructions"]):
            if ix.get("programId")!=AX: continue
            d=b58dec(ix["data"]); acc=ix["accounts"]
            rec={"i":ixi,"len":len(d),"op":d[0] if d else None,"accn":len(acc)}
            if d and d[0]==0x00 and len(d)>=22:
                n=d[18]
                rec.update({"p1":struct.unpack_from('<Q',d,1)[0],"p2":struct.unpack_from('<Q',d,9)[0],
                            "is_sell":d[17],"n":n,"route":d[19:19+n].hex(),"wellformed":len(d)==21+n,
                            "tail":d[19+n:].hex()})
                # geometry
                pos=[j for j,a in enumerate(acc) if a==PUMP]
                rec["pumppos"]=pos
                if len(pos)>=2:
                    p=pos[0]; gap=pos[1]-p
                    rec["gap"]=gap
                    def ga(k):
                        j=p+k
                        return acc[j] if 0<=j<len(acc) else None
                    if gap==14: mi,ci,ui,qi=5,6,None,None
                    else: mi,ci,ui,qi=6,15,18,7
                    mint=ga(mi); curve=ga(ci)
                    rec["mint"]=mint; rec["curve"]=curve
                    rec["pda_ok"]= (mint is not None and curve==curve_pda(mint))
                    rec["quote"]= ga(qi) if qi is not None else None
                    rec["trader"]= (acc[14] if len(acc)>14 else None) if gap==14 else ga(ui)
                rec["ta1"]=acc[1] if len(acc)>1 else None
            elif d:
                rec["hex"]=d.hex()[:40]
            axixs.append(rec)
        if not axixs: continue
        evs=[]
        for g in meta.get("innerInstructions",[]) or []:
            for ii in g["instructions"]:
                if "data" not in ii: continue
                try: dat=b58dec(ii["data"])
                except Exception: continue
                if len(dat)>=130 and dat[:8].hex()==EV and dat[8:16].hex()==TRADE:
                    b=dat[16:]
                    evs.append({"g":g["index"],"blen":len(b),
                      "mint":b58e(b[0:32]),"sol":struct.unpack_from('<Q',b,32)[0],"tok":struct.unpack_from('<Q',b,40)[0],
                      "is_buy":b[48],"user":b58e(b[49:81]),
                      "fee":struct.unpack_from('<Q',b,161)[0] if len(b)>=169 else None,
                      "cfee":struct.unpack_from('<Q',b,209)[0] if len(b)>=217 else None})
        fo.write(json.dumps({"sig":tx["transaction"]["signatures"][0],"nsig":len(tx["transaction"]["signatures"]),
          "slot":tx["slot"],"ver":tx.get("version"),"err":meta.get("err") is not None,
          "errv":json.dumps(meta.get("err"))[:120] if meta.get("err") else None,
          "alt":len(la.get("writable",[]))+len(la.get("readonly",[])),
          "payer":keys[0],"signers":signers,"bh":msg.get("recentBlockhash"),
          "ax":axixs,"ev":evs})+"\n")
fo.close()
print("calls",calls)
