import os,json,urllib.request,time
K=os.environ['HELIUS_API_KEY']
URL=f"https://mainnet.helius-rpc.com/?api-key={K}"
AX="FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
D=os.environ['AX5_DIR']
def rpc(m,p):
    req=urllib.request.Request(URL,data=json.dumps({"jsonrpc":"2.0","id":1,"method":m,"params":p}).encode(),headers={"Content-Type":"application/json"})
    for a in range(4):
        try: return json.load(urllib.request.urlopen(req,timeout=90))
        except Exception:
            if a==3: raise
            time.sleep(1.5*(a+1))
calls=0
r=rpc("getSlot",[{"commitment":"confirmed"}]); calls+=1
print("current slot",r["result"])
out=[];before=None
for _ in range(4):
    p={"limit":1000}
    if before: p["before"]=before
    res=rpc("getSignaturesForAddress",[AX,p])["result"]; calls+=1
    out+=res; before=res[-1]["signature"]
    if len(res)<1000: break
json.dump(out,open(D+'/sigsADV.json','w'))
nerr=sum(1 for s in out if s.get("err") is not None)
print("calls",calls,"sigs",len(out),"failed",nerr,"ok",len(out)-nerr)
print("slots newest..oldest",out[0]["slot"],out[-1]["slot"])
