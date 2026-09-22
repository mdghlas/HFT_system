import json,os,collections,statistics
D=os.environ['AX5_DIR']
def load(f):
    rows=[json.loads(l) for l in open(D+'/'+f)]
    lo=min(r["slot"] for r in rows); return [r for r in rows if r["slot"]>lo]
rows=load("txPRE.jsonl")+load("txF.jsonl")
print("combined txs",len(rows))
res=collections.defaultdict(list)
viol=[]; noev=0
for r in rows:
    if r["err"]: continue
    ls=[a for a in r["ax"] if a.get("op")==0 and "p1" in a and a.get("pda_ok")]
    if len(ls)!=1: continue
    a=ls[0]
    # match event by mint+user
    ev=[e for e in r["ev"] if e["mint"]==a["mint"] and e["user"]==a.get("trader")]
    if len(ev)!=1: noev+=1; continue
    e=ev[0]
    route=a["route"]; first=route[:2]
    key=(first, "sell" if a["is_sell"] else "buy", a.get("gap"), route==first)
    if a["is_sell"]:
        d=a["p1"]-e["tok"]
        res[key].append(("selldiff",d,a,e,r))
    else:
        tot=e["sol"]+ (e["fee"] or 0) + (e["cfee"] or 0)
        res[key].append(("buydiff",a["p1"]-tot,a,e,r))
print("legs with no unique matching event:",noev)
print("\nform (route[0], side, gap, single-hop) -> n, diff stats  [diff = p1 - executed]")
for k,v in sorted(res.items(), key=lambda kv:-len(kv[1])):
    ds=[x[1] for x in v]
    n=len(ds); exact=sum(1 for d in ds if d in (0,-1))
    over=sum(1 for d in ds if d>0); under=sum(1 for d in ds if d<-1)
    print(f"  {k}: n={n} exact(0/-1)={exact} p1>exec={over} p1<exec-1={under} min={min(ds)} max={max(ds)}")
    if over and k[1]=="buy":
        for x in v:
            if x[1]>0: viol.append(x)
# buy fee ratio
print("\nBUY ratio p1/sol_amount distribution (single-hop curve buys):")
rat=collections.Counter()
for k,v in res.items():
    if k[1]!="buy": continue
    for tag,d,a,e,r in v:
        if e["sol"]: rat[round(a["p1"]/e["sol"],6)]+=1
for k,v in sorted(rat.items()): print("   ",k,v)
print("\nBUY implied fee bps (fee+cfee)/sol:")
fb=collections.Counter()
for k,v in res.items():
    if k[1]!="buy": continue
    for tag,d,a,e,r in v:
        if e["sol"]: fb[round(10000*((e["fee"] or 0)+(e["cfee"] or 0))/e["sol"],1)]+=1
for k,v in sorted(fb.items()): print("   ",k,"bps",v)
if viol:
    print("\nBUY p1 > executed cases:",len(viol))
    for tag,d,a,e,r in viol[:10]:
        print("   ",r["sig"][:22],"route",a["route"],"p1",a["p1"],"sol",e["sol"],"fee",e["fee"],"cfee",e["cfee"],"diff",d)
