import os,json,sys,struct,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from pda import b58e,b58d,fpa
D=os.environ.get('AX4_DIR','./ax4/')
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"; WSOL="So11111111111111111111111111111111111111112"
cc={}
def curve(m):
    if m not in cc: cc[m]=fpa([b"bonding-curve",b58d(m)],PUMP)[0]
    return cc[m]
S=collections.Counter()
sol_traders=set(); q_traders=set()
hopids=collections.Counter(); pubsize=collections.Counter()
for l in open(D+'d.jsonl'):
    r=json.loads(l)
    pev=collections.defaultdict(list)
    for e in r["ev"]:
        if e["prog"]==PUMP: pev[e["g"]].append(e)
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]; evs=pev.get(a["i"],[])
        if len(evs)!=1 or len(b)<22 or b[0]!=0: continue
        e=evs[0]
        pp=[i for i,k in enumerate(acc) if k==PUMP]
        if len(pp)<2: continue
        p=pp[0]; gap=pp[1]-p
        if gap==14: mint,cv,trd,q=acc[p+5],acc[p+6],acc[14],None
        elif gap in (30,31): mint,cv,trd,q=acc[p+6],acc[p+15],acc[p+18],acc[p+7]
        else: S[("unknown_gap",gap)]+=1; continue
        if cv!=curve(mint): S["geom_pda_fail"]+=1; continue
        S["geom_identified"]+=1
        # is it inside the len gate?
        inlen = (len(b)==21+b[18])
        n=b[18]; hx=[f"{b[19+i]:02x}" for i in range(n)] if 19+n<=len(b) else []
        h0=hx[0] if hx else None
        ph=[x for x in hx if x in ('2b','2c','2d','2e','21','1a')]
        hopids[(gap, ph[0] if ph else ("NONE" if hx else "?"), inlen)]+=1
        S[("geom_side_ok",(b[17]==1)==(e["is_buy"]==0))]+=1
        S[("geom_trader_ok",trd==b58e(bytes.fromhex(e["user"])))]+=1
        S[("geom_ta1_is_trader",acc[1]==trd)]+=1
        S[("geom_mint_ok",mint==b58e(bytes.fromhex(e["mint"])))]+=1
        solq = (e["sol"]!=0)
        (sol_traders if solq else q_traders).add(trd)
        S[("solq_iff_gap14",solq==(gap==14))]+=1
        if q is not None: S[("newblock_quote_wsol",q==WSOL)]+=1
        # size under the PUBLISHED rule (curve hop at route[0])
        if not ph or h0 not in ('2b','2c','2d','2e','21'): continue
        p1=struct.unpack_from('<Q',b,1)[0]
        if e["is_buy"]==0:
            pubsize[(h0,"sell","EXACT" if p1==e["tok"] else ("BOUND_OK" if p1>e["tok"] else "VIOLATED"))]+=1
        else:
            if e["sol"]==0: pubsize[(h0,"buy","no_sol_unit")]+=1; continue
            d=p1-(e["sol"]+(e["fee"] or 0)+(e["cfee"] or 0))
            pubsize[(h0,"buy","EXACT_le1lamport" if d in (0,-1) else ("OVER" if d>0 else "UNDER"))]+=1
for k,v in sorted(S.items(),key=lambda x:str(x[0])): print(" ",v,k)
print("== (gap, curve hop id, len==21+n)")
for k,v in sorted(hopids.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== published size, geometry-anchored rule")
for k,v in sorted(pubsize.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("traders SOL-quoted",len(sol_traders),"quote-quoted",len(q_traders),"BOTH",len(sol_traders&q_traders))
