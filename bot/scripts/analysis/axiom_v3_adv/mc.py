import json,os,collections
D=os.environ['AX5_DIR']
rows=[json.loads(l) for l in open(D+'/txF.jsonl')]
slots=[r["slot"] for r in rows]
lo,hi=min(slots),max(slots)
print("set F: txs",len(rows),"slots",lo,"-",hi,"failed",sum(1 for r in rows if r["err"]))
rows=[r for r in rows if r["slot"]>lo]   # drop partial boundary slot
print("analysed",len(rows),"txs over",len(set(r['slot'] for r in rows)),"slots")
def legs(r):
    return [a for a in r["ax"] if a.get("op")==0 and "p1" in a and a.get("pda_ok")]
# intent rows
I=[]
for r in rows:
    for a in legs(r):
        I.append(dict(sig=r["sig"],slot=r["slot"],err=r["err"],payer=r["payer"],bh=r["bh"],
                      trader=a.get("trader"),ta1=a.get("ta1"),mint=a.get("mint"),
                      sell=a["is_sell"],p1=a["p1"],p2=a["p2"],route=a["route"],gap=a.get("gap"),
                      quote=a.get("quote")))
print("curve legs",len(I),"failed legs",sum(1 for x in I if x["err"]))
print("distinct signatures",len(set(x['sig'] for x in I)))
def report(keyf,name):
    g=collections.defaultdict(list)
    for x in I: g[keyf(x)].append(x)
    sz=collections.Counter(len(v) for v in g.values())
    dup=[v for v in g.values() if len(v)>1]
    print(f"\n[{name}] groups {len(g)}  size hist {dict(sorted(sz.items()))}")
    print(f"   legs in multi-groups: {sum(len(v) for v in dup)} of {len(I)}")
    for v in sorted(dup,key=lambda v:-len(v))[:6]:
        ss=sorted(set(x['slot'] for x in v)); 
        print("   n=%d slotspan=%d fails=%d payers=%d bh=%d  %s %s p1=%s"%(
            len(v),(max(ss)-min(ss)),sum(1 for x in v if x['err']),len(set(x['payer'] for x in v)),
            len(set(x['bh'] for x in v)), v[0]['trader'][:8], 'sell' if v[0]['sell'] else 'buy', v[0]['p1']))
    return dup
report(lambda x:(x['trader'],x['mint'],x['sell'],x['p1']),"trader+mint+side+p1 (exact intent)")
report(lambda x:(x['trader'],x['mint'],x['sell']),"trader+mint+side (any size)")
report(lambda x:(x['trader'],x['mint'],x['sell'],x['slot']),"trader+mint+side+SAME SLOT")
# duplicate signatures outright
c=collections.Counter(r['sig'] for r in rows)
print("\nrepeated signatures on chain:",sum(1 for k,v in c.items() if v>1))
