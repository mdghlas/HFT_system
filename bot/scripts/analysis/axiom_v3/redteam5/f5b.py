import os,json,urllib.request,sys,time,struct
K=os.environ['HELIUS_API_KEY']
URL=f"https://mainnet.helius-rpc.com/?api-key={K}"
AX="FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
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
            time.sleep(2.0*(a+1))
D=os.environ['AX5_DIR']
sigs=json.load(open(D+'/'+sys.argv[1]))
n_want=int(sys.argv[2]); outf=sys.argv[3]
stride=max(1,len(sigs)//n_want)
sel=sigs[::stride][:n_want]
calls=0; fo=open(D+'/'+outf,'w')
for i in range(0,len(sel),10):
    chunk=sel[i:i+10]
    reqs=[{"jsonrpc":"2.0","id":j,"method":"getTransaction","params":[s["signature"],{"encoding":"jsonParsed","maxSupportedTransactionVersion":1,"commitment":"confirmed"}]} for j,s in enumerate(chunk)]
    resp=batch(reqs); calls+=len(chunk)
    for r in resp:
        tx=r.get("result")
        if not tx: continue
        msg=tx["transaction"]["message"]; meta=tx["meta"] or {}
        la=meta.get("loadedAddresses") or {}
        allkeys=[k["pubkey"] for k in msg["accountKeys"]]
        nstatic=len(allkeys)-len(la.get("writable",[]))-len(la.get("readonly",[]))
        ax=[]
        for ixi,ix in enumerate(msg["instructions"]):
            if ix.get("programId")!=AX: continue
            ax.append({"i":ixi,"data":b58dec(ix["data"]).hex(),"accts":ix["accounts"]})
        if not ax: continue
        evs=[]
        for g in meta.get("innerInstructions",[]) or []:
            for k,ii in enumerate(g["instructions"]):
                if "data" not in ii: continue
                try: dat=b58dec(ii["data"])
                except Exception: continue
                if len(dat)>=130 and dat[:8].hex()==EV and dat[8:16].hex()==TRADE:
                    b=dat[16:]
                    evs.append({"g":g["index"],"k":k,"prog":ii.get("programId"),"blen":len(b),"sh":ii.get("stackHeight"),
                      "mint":b[0:32].hex(),"sol":struct.unpack_from('<Q',b,32)[0],"tok":struct.unpack_from('<Q',b,40)[0],
                      "is_buy":b[48],"user":b[49:81].hex(),
                      "fee":struct.unpack_from('<Q',b,161)[0] if len(b)>=169 else None,
                      "cfee":struct.unpack_from('<Q',b,209)[0] if len(b)>=217 else None})
        fo.write(json.dumps({"sig":tx["transaction"]["signatures"][0],"slot":tx["slot"],"ver":tx.get("version"),
          "nsig":len(tx["transaction"]["signatures"]),"alt_w":len(la.get("writable",[])),"alt_r":len(la.get("readonly",[])),
          "nstatic":nstatic,"payer":allkeys[0],"signers":[k["pubkey"] for k in msg["accountKeys"] if k.get("signer")],
          "keys":allkeys,"err":json.dumps(meta.get("err"))[:160] if meta.get("err") else None,
          "ax":ax,"ev":evs,"inner":[]})+"\n")
fo.close(); print("MARKER_F5B calls",calls,"sel",len(sel))
