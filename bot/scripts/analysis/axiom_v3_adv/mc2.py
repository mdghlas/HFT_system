import json,os,collections,statistics
D=os.environ['AX5_DIR']
def load(f):
    rows=[json.loads(l) for l in open(D+'/'+f)]
    lo=min(r["slot"] for r in rows)
    return [r for r in rows if r["slot"]>lo]
def legs(r):
    return [a for a in r["ax"] if a.get("op")==0 and "p1" in a and a.get("pda_ok")]
def intents(rows):
    I=[]
    for r in rows:
        for a in legs(r):
            I.append(dict(sig=r["sig"],slot=r["slot"],err=r["err"],errv=r["errv"],payer=r["payer"],bh=r["bh"],
                 trader=a.get("trader"),ta1=a.get("ta1"),mint=a.get("mint"),sell=a["is_sell"],p1=a["p1"],
                 route=a["route"],gap=a.get("gap"),quote=a.get("quote"),ev=r["ev"]))
    return I
for fn in ("txF.jsonl","txPRE.jsonl"):
    rows=load(fn); I=intents(rows)
    B=[x for x in I if x["sell"]==0]
    S=[x for x in I if x["sell"]==1]
    print(f"\n===== {fn}: {len(rows)} txs, legs {len(I)} (buys {len(B)}, sells {len(S)}), failed legs {sum(1 for x in I if x['err'])}")
    print("ta1==trader:",sum(1 for x in I if x['ta1']==x['trader']),"/",len(I))
    for nm,sub in (("BUYS",B),("SELLS",S)):
        g=collections.defaultdict(list)
        for x in sub: g[(x['trader'],x['mint'],x['p1'])].append(x)
        h=collections.Counter(len(v) for v in g.values())
        multi=[v for v in g.values() if len(v)>1]
        inmulti=sum(len(v) for v in multi)
        print(f"  {nm} exact-intent(trader,mint,p1): groups {len(g)} hist {dict(sorted(h.items()))} legs-in-dup {inmulti}/{len(sub)} = {100*inmulti/max(1,len(sub)):.1f}%")
        if multi:
            spans=[max(x['slot'] for x in v)-min(x['slot'] for x in v) for v in multi]
            print(f"     slot span of dup groups: min {min(spans)} med {statistics.median(spans)} max {max(spans)}")
            print(f"     same payer in all dup groups: {sum(1 for v in multi if len(set(x['payer'] for x in v))==1)}/{len(multi)}")
            print(f"     same blockhash in all dup groups: {sum(1 for v in multi if len(set(x['bh'] for x in v))==1)}/{len(multi)}")
            print(f"     dup groups where >=1 copy SUCCEEDED: {sum(1 for v in multi if any(not x['err'] for x in v))}/{len(multi)}; groups with >1 success: {sum(1 for v in multi if sum(1 for x in v if not x['err'])>1)}")
            print(f"     mean copies per duplicated intent: {inmulti/len(multi):.2f}; overall copies/intent = {len(sub)/len(g):.2f}")
        # loose: same trader+mint+side within 8 slots
        byk=collections.defaultdict(list)
        for x in sub: byk[(x['trader'],x['mint'])].append(x['slot'])
        cl=0; tot=0
        for k,v in byk.items():
            v=sorted(v); tot+=len(v)
            i=0
            while i<len(v):
                j=i
                while j+1<len(v) and v[j+1]-v[i]<=8: j+=1
                if j>i: cl+=j-i+1
                i=j+1
        print(f"  {nm} same trader+mint+side within 8 slots (any size): {cl}/{tot} = {100*cl/max(1,tot):.1f}%")
