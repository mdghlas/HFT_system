import os,json,sys,collections,struct
sys.path.insert(0,'/home/mdghlas/HFT_system/bot/scripts/analysis/axiom_v3')
from pda import b58e,b58d,fpa
D=os.environ['AX5_DIR']; F=sys.argv[1]
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
WSOL="So11111111111111111111111111111111111111112"
cc={}
def curve(m):
    if m not in cc: cc[m]=fpa([b"bonding-curve",b58d(m)],PUMP)[0]
    return cc[m]
S=collections.Counter(); ex=collections.defaultdict(list); errs=collections.Counter()
ntx=0
for l in open(D+'/'+F):
    r=json.loads(l); ntx+=1
    S[("ver",r["ver"])]+=1
    if r["alt_w"]+r["alt_r"]>0: S["ALT"]+=1; ex["ALT"].append((r["sig"],r["alt_w"],r["alt_r"]))
    errs[(r.get("err") or "OK")[:60]]+=1
    pev=collections.defaultdict(list)
    for e in r["ev"]:
        if e["prog"]==PUMP: pev[e["g"]].append(e)
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]; evs=pev.get(a["i"],[])
        if not b or b[0]!=0 or len(b)<22: continue
        n=b[18]; hx=[f"{x:02x}" for x in b[19:19+n]] if 19+n<=len(b) else []
        pos=[j for j,k in enumerate(acc) if k==PUMP]
        if len(pos)<2: 
            if evs: S["ev_no_geom"]+=1
            continue
        p=pos[0]; gap=pos[1]-p
        if gap==14: mint,cv,trd,q=acc[p+5],acc[p+6],acc[14],None
        elif gap in (30,31): mint,cv,trd,q=acc[p+6],acc[p+15],acc[p+18],acc[p+7]
        else: S[("odd_gap",gap)]+=1; continue
        fires = (cv==curve(mint))
        S[("fires",fires,"ev",len(evs))]+=1
        if fires:
            S[("FIRED_side_from_byte","sell" if b[17]==1 else "buy","solq" if gap==14 else "quote")]+=1
            if not evs:
                ex["FIRED_NO_TRADE"].append((r["sig"]," ".join(hx),"gap=%d"%gap,"d17=%d"%b[17],"mint=%s"%mint[:8],(r.get("err") or "")[:50]))
            else:
                e=evs[0]
                S[("mint_ok",mint==b58e(bytes.fromhex(e["mint"])))]+=1
                S[("side_ok",(b[17]==1)==(e["is_buy"]==0))]+=1
                S[("trader_ok",trd==b58e(bytes.fromhex(e["user"])))]+=1
print("ntx",ntx)
for k,v in sorted(S.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== errs")
for k,v in errs.most_common(10): print("  ",v,k)
for k,v in ex.items():
    print("==",k,len(v))
    for x in v[:10]: print("   ",x)
