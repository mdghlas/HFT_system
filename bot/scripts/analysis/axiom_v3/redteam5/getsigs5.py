import os,json,urllib.request,sys,time
K=os.environ['HELIUS_API_KEY']
URL=f"https://mainnet.helius-rpc.com/?api-key={K}"
AX="FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
D=os.environ.get('AX5_DIR','./ax5/')
def rpc(m,p):
    req=urllib.request.Request(URL,data=json.dumps({"jsonrpc":"2.0","id":1,"method":m,"params":p}).encode(),headers={"Content-Type":"application/json"})
    for a in range(4):
        try: return json.load(urllib.request.urlopen(req,timeout=90))
        except Exception:
            if a==3: raise
            time.sleep(1.5*(a+1))
calls=0
npages=int(sys.argv[1]); out=[]; before=None
for _ in range(npages):
    p={"limit":1000}
    if before: p["before"]=before
    res=rpc("getSignaturesForAddress",[AX,p])["result"]; calls+=1
    if not res: break
    out+=res; before=res[-1]["signature"]
    if len(res)<1000: break
ok=[s for s in out if s.get("err") is None]
json.dump(ok,open(D+'sigs5.json','w'))
print("calls",calls,"sigs",len(out),"ok",len(ok))
print("slot newest",out[0]["slot"],"oldest",out[-1]["slot"],"bt",out[0].get("blockTime"),out[-1].get("blockTime"))
