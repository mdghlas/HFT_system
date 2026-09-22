import os,json,urllib.request,sys,time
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
npages=int(sys.argv[1]); skip=int(sys.argv[2]); out=[]; before=None; calls=0
for i in range(npages+skip):
    p={"limit":1000}
    if before: p["before"]=before
    res=rpc("getSignaturesForAddress",[AX,p])["result"]; calls+=1
    if not res: break
    before=res[-1]["signature"]
    if i>=skip: out+=res
err=[s for s in out if s.get("err") is not None]
ok=[s for s in out if s.get("err") is None]
json.dump(err,open(D+'/sigs_err.json','w')); json.dump(ok,open(D+'/sigs_old.json','w'))
print("calls",calls,"total",len(out),"err",len(err),"ok",len(ok))
if out: print("slots",out[0]["slot"],out[-1]["slot"],"bt",out[0].get("blockTime"),out[-1].get("blockTime"))
