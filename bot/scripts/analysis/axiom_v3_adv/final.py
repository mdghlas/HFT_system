import json,os,collections
D=os.environ['AX5_DIR']
def load(f):
    rows=[json.loads(l) for l in open(D+'/'+f)]
    lo=min(r["slot"] for r in rows); return [r for r in rows if r["slot"]>lo]
rows=load("txPRE.jsonl")+load("txF.jsonl")
print("combined txs",len(rows),"(failed",sum(1 for r in rows if r['err']),")")
# --- trader rule
tr=collections.Counter(); bad=[]
for r in rows:
    if r["err"]: continue
    ls=[a for a in r["ax"] if a.get("op")==0 and a.get("pda_ok")]
    if len(ls)!=1: continue
    a=ls[0]
    ev=[e for e in r["ev"] if e["mint"]==a["mint"]]
    if len(ev)!=1: continue
    e=ev[0]; g=a.get("gap")
    ok_pub = (a.get("trader")==e["user"]); ok_ta1=(a.get("ta1")==e["user"])
    tr[(g,"published_trader_ok",ok_pub)]+=1; tr[(g,"ta1_ok",ok_ta1)]+=1
    if not ok_pub: bad.append((r["sig"],g,a["route"],a.get("trader"),e["user"],a.get("wellformed")))
for k,v in sorted(tr.items(),key=str): print("  ",k,v)
print("published-trader failures:",len(bad))
for b in bad[:5]: print("   ",b[0][:20],"gap",b[1],"route",b[2],"pub",b[3][:10],"ev.user",b[4][:10],"wellformed",b[5])
# --- curve-side identity for 2c/21 buys
n=ok=0; worst=0
for r in rows:
    if r["err"]: continue
    ls=[a for a in r["ax"] if a.get("op")==0 and a.get("gap")==14 and a.get("is_sell")==0 and a.get("pda_ok") and a.get("wellformed")]
    if len(ls)!=1: continue
    a=ls[0]; ev=[e for e in r["ev"] if e["mint"]==a["mint"]]
    if len(ev)!=1: continue
    e=ev[0]; n+=1
    cs=a["p1"]*10000//10125
    if cs==e["sol"]: ok+=1
    else: worst=max(worst,abs(cs-e["sol"]))
print(f"\ncurve_side_amount(p1)==TradeEvent.sol_amount on gap-14 single-hop buys: {ok}/{n}  max abs err {worst}")
# --- STRICT multicast: same payer, same blockhash, same (mint,side,p1), <=4 slots
I=[]
for r in rows:
    for a in r["ax"]:
        if a.get("op")==0 and a.get("pda_ok"):
            I.append((r["payer"],r["bh"],a["mint"],a["is_sell"],a["p1"],r["slot"],r["err"],r["sig"]))
g=collections.defaultdict(list)
for x in I: g[x[:5]].append(x)
for side,lab in ((0,"BUY"),(1,"SELL")):
    sub={k:v for k,v in g.items() if k[3]==side}
    multi=[v for v in sub.values() if len(v)>1 and max(x[5] for x in v)-min(x[5] for x in v)<=4]
    legs=sum(len(v) for v in sub.values()); inm=sum(len(v) for v in multi)
    wfail=[v for v in multi if any(x[6] for x in v)]
    print(f"\nSTRICT multicast {lab} (same payer+blockhash+mint+side+p1, <=4 slots):")
    print(f"   intents {len(sub)}  legs {legs}  copy-groups {len(multi)}  legs in copy-groups {inm} ({100*inm/max(1,legs):.1f}%)")
    print(f"   groups with >=1 FAILED copy {len(wfail)}; groups where ALL copies succeeded {len(multi)-len(wfail)}")
    if multi:
        h=collections.Counter(len(v) for v in multi)
        print(f"   copies/group hist {dict(sorted(h.items()))}  ->  copies per multicast intent {inm/len(multi):.2f}")
        print(f"   inflation factor if undeduped = legs/intents = {legs/len(sub):.3f}")
        for v in sorted(multi,key=lambda v:-len(v))[:3]:
            print("     eg",v[0][7][:18],"n",len(v),"fails",sum(1 for x in v if x[6]),"p1",v[0][4])
