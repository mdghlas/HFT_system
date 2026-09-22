import json,os,collections
D=os.environ['AX5_DIR']
def load(f):
    rows=[json.loads(l) for l in open(D+'/'+f)]
    lo=min(r["slot"] for r in rows); return [r for r in rows if r["slot"]>lo]
rows=load("txPRE.jsonl")+load("txF.jsonl")
# 1. any gap-14 (old block) instruction whose route is NOT a single byte?
g14=collections.Counter(); g14ml=[]
allroutes=collections.Counter()
for r in rows:
    for a in r["ax"]:
        if a.get("op")!=0 or "p1" not in a: continue
        allroutes[(a["route"],a.get("gap"),a["is_sell"],a.get("wellformed"))]+=1
        if a.get("gap")==14:
            g14[a["route"]]+=1
            if a["n"]>1: g14ml.append((r["sig"],a["route"],a["p1"],a["is_sell"]))
print("gap-14 routes:",dict(g14))
print("gap-14 with >1 hop:",len(g14ml), g14ml[:5])
print("\nALL 0x00 route/gap/side/wellformed (n>=2):")
for k,v in allroutes.most_common(40):
    if v>=2: print("   ",k,v)
print("\nsingletons:",[k for k,v in allroutes.items() if v==1][:30])
# 2. curve-hop id position: where does a known curve id appear in routes with a pump curve?
pos=collections.Counter()
for r in rows:
    for a in r["ax"]:
        if a.get("op")!=0 or not a.get("pda_ok"): continue
        rb=[a["route"][i:i+2] for i in range(0,len(a["route"]),2)]
        ids=[i for i,b in enumerate(rb) if b in ("2b","2c","2d","2e","21","1a")]
        pos[(a.get("gap"),tuple(rb),tuple(ids))]+=1
print("\n(gap, route, positions-of-known-curve-ids) -> n:")
for k,v in pos.most_common(20): print("   ",k,v)
# 3. wrap sibling mirror for 2c buys
mm=[0,0,0]
ex=[]
for r in rows:
    if r["err"]: continue
    cs=[a for a in r["ax"] if a.get("op")==0 and a.get("gap")==14 and a.get("is_sell")==0 and a.get("pda_ok")]
    wr=[a for a in r["ax"] if a.get("op")==1]
    if len(cs)==1 and len(wr)==1:
        h=wr[0].get("hex","")
        if len(h)>=18:
            v=int.from_bytes(bytes.fromhex(h[2:18]),'little')
            if v==cs[0]["p1"]: mm[0]+=1
            elif v>cs[0]["p1"]: mm[1]+=1; ex.append((r["sig"][:20],v,cs[0]["p1"]))
            else: mm[2]+=1; ex.append((r["sig"][:20],v,cs[0]["p1"]))
print("\n0x01 wrap u64 vs 2c p1: equal",mm[0],"wrap>p1",mm[1],"wrap<p1",mm[2])
for e in ex[:8]: print("   ",e)
