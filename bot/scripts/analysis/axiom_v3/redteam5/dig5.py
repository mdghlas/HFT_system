import os,json,sys,struct,collections
sys.path.insert(0,'/home/mdghlas/HFT_system/bot/scripts/analysis/axiom_v3')
from pda import b58e,b58d,fpa
D=os.environ['AX5_DIR']
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PAMM="pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
WSOL="So11111111111111111111111111111111111111112"
IDS={'2c','2b','2d','2e','21','1a'}
cc={}
def curve(m):
    if m not in cc: cc[m]=fpa([b"bonding-curve",b58d(m)],PUMP)[0]
    return cc[m]
S=collections.Counter(); out=collections.defaultdict(list)
percurve=collections.Counter()
for l in open(D+'/E.jsonl'):
    r=json.loads(l)
    pev=collections.defaultdict(list)
    for e in r["ev"]:
        if e["prog"]==PUMP: pev[e["g"]].append(e)
    fired=[]
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]; evs=pev.get(a["i"],[])
        if not b or b[0]!=0 or len(b)<22: 
            if PAMM in acc: S["pamm_ix_nonzero_op"]+=1
            continue
        n=b[18]; wf=(len(b)==21+n)
        hx=[f"{x:02x}" for x in b[19:19+n]] if 19+n<=len(b) else []
        pos=[j for j,k in enumerate(acc) if k==PUMP]
        if '2a' in hx: S[("pumpswap_route_pump_occurrences",len(pos))]+=1
        if len(pos)<2:
            continue
        p=pos[0]; gap=pos[1]-p
        if gap==14: mint,cv,trd,q=acc[p+5],acc[p+6],acc[14],None
        elif gap in (30,31): mint,cv,trd,q=acc[p+6],acc[p+15],acc[p+18],acc[p+7]
        else: S[("odd_gap",gap)]+=1; continue
        if cv!=curve(mint): S["pda_fail"]+=1; continue
        ph=[(i,x) for i,x in enumerate(hx) if x in IDS]
        e=evs[0] if len(evs)==1 else None
        fired.append((a["i"],mint,b[17],hx,gap,q,e["is_buy"] if e else None))
        # curve hop position
        S[("curve_hop_position",gap, ph[0][0] if ph else "NONE")]+=1
        # SOL-quoted (gap14) and hop not first -> size would be wrong if published
        if gap==14 and ph and ph[0][0]!=0:
            out["SOLQ_CURVE_NOT_HOP0"].append((r["sig"]," ".join(hx),b[17]))
        if gap==14 and not ph:
            out["SOLQ_NO_KNOWN_ID"].append((r["sig"]," ".join(hx),b[17],b.hex()))
        if ph and ph[0][1] in ('1a','21'):
            out["OLD_ID"].append((r["sig"]," ".join(hx),"d17=%d"%b[17],"ev_is_buy=%s"%(e["is_buy"] if e else None),"gap=%d"%gap,
                                  "p1=%d"%struct.unpack_from('<Q',b,1)[0],"tok=%d"%(e["tok"] if e else -1),"sol=%d"%(e["sol"] if e else -1)))
        if not ph:
            out["NO_KNOWN_ID"].append((r["sig"]," ".join(hx),"gap=%d"%gap,"d17=%d"%b[17],"ev_is_buy=%s"%(e["is_buy"] if e else None),"q=%s"%q))
        if not wf:
            out["LEN_MISMATCH_WITH_CURVE"].append((r["sig"],b.hex(),"gap=%d"%gap,"n=%d"%n,"len=%d"%len(b),"ev=%s"%(e["is_buy"] if e else None)))
        if PAMM in acc:
            out["MIXED_PAMM_CURVE"].append((r["sig"]," ".join(hx),"gap=%d"%gap,"q_wsol=%s"%(q==WSOL if q else "old")))
    percurve[len(fired)]+=1
    if len(fired)>1:
        mints={f[1] for f in fired}; sides={f[2] for f in fired}
        S[("multi_curve_ix_per_tx","mints=%d"%len(mints),"sides=%d"%len(sides))]+=1
        out["MULTI_IX_TX"].append((r["sig"],[(f[0],f[1][:6],f[2],"|".join(f[3])) for f in fired]))
    if r["ver"]!=1:
        out["NON_V1"].append((r["sig"],r["ver"],r["alt_w"]+r["alt_r"],len(r["ax"]),[a["data"][:4] for a in r["ax"]]))
print("== counters")
for k,v in sorted(S.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== firing curve ixs per tx"); 
for k,v in sorted(percurve.items()): print("  ",v,k)
for k,v in out.items():
    print("==",k,len(v))
    for x in v[:8]: print("   ",x)
