import os,json,urllib.request
K=os.environ['HELIUS_API_KEY']
URL=f"https://mainnet.helius-rpc.com/?api-key={K}"
AX="FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
D=os.environ.get('AX4_DIR','./ax4/')
def rpc(m,p):
    req=urllib.request.Request(URL,data=json.dumps({"jsonrpc":"2.0","id":1,"method":m,"params":p}).encode(),headers={"Content-Type":"application/json"})
    return json.load(urllib.request.urlopen(req,timeout=60))
calls=0
r=rpc("getSlot",[{"commitment":"confirmed"}]); calls+=1
print("current slot",r["result"])
out=[];before=None
for _ in range(2):
    p={"limit":1000}
    if before: p["before"]=before
    res=rpc("getSignaturesForAddress",[AX,p])["result"]; calls+=1
    out+=res; before=res[-1]["signature"]
    if len(res)<1000: break
ok=[s for s in out if s.get("err") is None]
json.dump(ok,open(D+'sigs4.json','w'))
print("calls",calls,"sigs",len(out),"ok",len(ok))
print("slot range (newest..oldest)",out[0]["slot"],out[-1]["slot"],"blockTime",out[0].get("blockTime"),out[-1].get("blockTime"))
