import os,json,urllib.request,sys,time,struct
K=os.environ['HELIUS_API_KEY']
URL=f"https://mainnet.helius-rpc.com/?api-key={K}"
AX="FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PAMM="pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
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
        try: return json.load(urllib.request.urlopen(req,timeout=90))
        except Exception:
            if a==3: raise
            time.sleep(1.5*(a+1))
D=os.environ.get('AX4_DIR','./ax4/')
sigs=json.load(open(D+'sigs4.json'))
sel=sigs[int(sys.argv[1]):int(sys.argv[2])]
calls=0
with open(D+sys.argv[3],'w') as fo:
    for i in range(0,len(sel),10):
        chunk=sel[i:i+10]
        reqs=[{"jsonrpc":"2.0","id":j,"method":"getTransaction","params":[s["signature"],{"encoding":"jsonParsed","maxSupportedTransactionVersion":1,"commitment":"confirmed"}]} for j,s in enumerate(chunk)]
        resp=batch(reqs); calls+=len(chunk)
        for r in resp:
            tx=r.get("result")
            if not tx: continue
            msg=tx["transaction"]["message"]; meta=tx["meta"]
            la=meta.get("loadedAddresses") or {}
            axixs=[]
            for ixi,ix in enumerate(msg["instructions"]):
                if ix.get("programId")!=AX: continue
                axixs.append({"i":ixi,"data":b58dec(ix["data"]).hex(),"accts":ix["accounts"]})
            evs=[]
            for g in meta.get("innerInstructions",[]):
                for ii in g["instructions"]:
                    if "data" not in ii: continue
                    try: dat=b58dec(ii["data"])
                    except Exception: continue
                    if len(dat)>=130 and dat[:8].hex()==EV and dat[8:16].hex()==TRADE:
                        b=dat[16:]
                        evs.append({"g":g["index"],"prog":ii.get("programId"),"blen":len(b),
                          "mint":b[0:32].hex(),"sol":struct.unpack_from('<Q',b,32)[0],"tok":struct.unpack_from('<Q',b,40)[0],
                          "is_buy":b[48],"user":b[49:81].hex(),
                          "fee":struct.unpack_from('<Q',b,161)[0] if len(b)>=169 else None,
                          "cfee":struct.unpack_from('<Q',b,209)[0] if len(b)>=217 else None})
            fo.write(json.dumps({"sig":tx["transaction"]["signatures"][0],"slot":tx["slot"],"ver":tx.get("version"),
              "alt":len(la.get("writable",[]))+len(la.get("readonly",[])),
              "feepayer":msg["accountKeys"][0]["pubkey"],
              "has_pump":any(PUMP in l for l in (meta.get("logMessages") or [])),
              "ax":axixs,"ev":evs})+"\n")
print("calls",calls)
