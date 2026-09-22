import os,json,sys,struct,collections
sys.path.insert(0,'/home/mdghlas/HFT_system/bot/scripts/analysis/axiom_v3')
from pda import b58e,b58d,fpa
D=os.environ['AX5_DIR']
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PAMM="pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
WSOL="So11111111111111111111111111111111111111112"
CURVE_HOPS={'2c','2b','2d','2e','21','1a'}
cc={}
def curve(m):
    if m not in cc: cc[m]=fpa([b"bonding-curve",b58d(m)],PUMP)[0]
    return cc[m]
S=collections.Counter(); ex=collections.defaultdict(list)
routes=collections.Counter(); d17=collections.Counter(); evcnt=collections.Counter()
gapmap=collections.Counter(); pdist=collections.Counter(); quotes=collections.Counter()
slots=[]
ntx=0; nax_tx=0
for l in open(D+'/E.jsonl'):
    r=json.loads(l); ntx+=1; slots.append(r["slot"])
    S[("ver",r["ver"])]+=1
    if r["alt_w"]+r["alt_r"]>0:
        S["tx_with_ALT"]+=1; ex["ALT"].append((r["sig"],r["alt_w"],r["alt_r"]))
    nstatic=r["nstatic"]
    pev=collections.defaultdict(list)
    for e in r["ev"]:
        if e["prog"]==PUMP: pev[e["g"]].append(e)
    axidx={a["i"] for a in r["ax"]}
    for g,v in pev.items():
        if g not in axidx: S["pump_ev_group_not_axiom_ix"]+=1; ex["EV_OTHER_IX"].append((r["sig"],g))
    if len(r["ax"])>1: S[("ntoplevel_axiom",len(r["ax"]))]+=1
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]; evs=pev.get(a["i"],[])
        S["ax_ix"]+=1
        if not b: continue
        if b[0]!=0x00:
            S[("nonzero_op",b[0],len(b))]+=1
            if evs: S["NONZERO_OP_WITH_CURVE_EVENT"]+=1; ex["NZOP_EV"].append((r["sig"],b[0],len(b)))
            continue
        if len(b)<22:
            S["short"]+=1; continue
        n=b[18]; wf=(len(b)==21+n)
        hx=[f"{x:02x}" for x in b[19:19+n]] if 19+n<=len(b) else []
        routes[(" ".join(hx), wf)]+=1
        d17[(b[17], bool(evs))]+=1
        evcnt[(len(evs), wf)]+=1
        # --- multi-event case: the headline attack
        if len(evs)>=2:
            S["MULTI_EVENT_IX"]+=1
            ex["MULTI"].append((r["sig"],a["i"]," ".join(hx),[(e["mint"][:8],e["is_buy"],e["sol"],e["tok"]) for e in evs]))
        # --- geometry
        pos=[j for j,k in enumerate(acc) if k==PUMP]
        S[("n_pump_occurrences",len(pos))]+=1
        if len(pos)>=2:
            p=pos[0]; gap=pos[1]-p
            gapmap[(gap,len(pos))]+=1
            if gap==14: pdist[p]+=1
            def ga(k):
                j=p+k
                return acc[j] if 0<=j<len(acc) else None
            if gap==14: mint,cv,trd,q = ga(5),ga(6),(acc[14] if len(acc)>14 else None),None
            elif gap in (30,31): mint,cv,trd,q = ga(6),ga(15),ga(18),ga(7)
            else: mint=cv=trd=q=None
            fires = mint is not None and cv is not None and cv==curve(mint)
            S[("geom_fires",fires,"n_curve_ev",min(len(evs),3))]+=1
            if fires and not evs:
                ex["FALSE_POS"].append((r["sig"],a["i"],gap," ".join(hx)))
            if fires and evs:
                # ALT exposure of the load-bearing indices
                loaded=set(r["keys"][nstatic:])
                for nm,val in (("mint",mint),("curve",cv),("trader",trd),("quote",q)):
                    if val is not None:
                        S[("alt_resolved_"+nm, val in loaded)]+=1
                e=evs[0]
                emint=b58e(bytes.fromhex(e["mint"])); euser=b58e(bytes.fromhex(e["user"]))
                S[("MINT_ok",mint==emint)]+=1
                if mint!=emint: ex["MINT_FAIL"].append((r["sig"],a["i"],gap,mint,emint))
                S[("TRADER_ok",trd==euser)]+=1
                if trd!=euser: ex["TRADER_FAIL"].append((r["sig"],a["i"],gap,trd,euser))
                S[("SIDE_ok",(b[17]==1)==(e["is_buy"]==0))]+=1
                if (b[17]==1)!=(e["is_buy"]==0): ex["SIDE_FAIL"].append((r["sig"],a["i"],gap,b[17],e["is_buy"]," ".join(hx)))
                S[("ta1_is_trader",acc[1]==trd if len(acc)>1 else None)]+=1
                S[("trader_is_feepayer",trd==r["payer"])]+=1
                S[("trader_is_signer",trd in r["signers"])]+=1
                S[("solq_iff_gap14",(e["sol"]!=0)==(gap==14))]+=1
                if q is not None: quotes[q]+=1
                # SHIPPED absolute-index rule (tier2.rs): mint ta[10], curve ta[11], user ta[14]
                if gap==14:
                    sm=acc[10] if len(acc)>10 else None; sc=acc[11] if len(acc)>11 else None
                    S[("SHIPPED_abs_mint_ok",sm==emint)]+=1
                    S[("SHIPPED_abs_curve_ok",sc==(curve(emint)))]+=1
                    if sm!=emint: ex["SHIPPED_MINT_FAIL"].append((r["sig"],a["i"],p,sm,emint))
                # hop-id cross check
                ph=[x for x in hx if x in CURVE_HOPS]
                S[("curve_hops_in_route",len(ph))]+=1
                if len(ph)>=2: ex["MULTI_CURVE_HOP"].append((r["sig"]," ".join(hx),len(evs)))
                S[("gap_vs_hopid",gap,ph[0] if ph else "NONE")]+=1
        else:
            if evs: S["CURVE_EVENT_BUT_PUMP_lt2_IN_ACCTS"]+=1; ex["NOGEOM"].append((r["sig"],a["i"],len(pos)," ".join(hx)))
        # PAMM presence alongside curve
        if PAMM in acc and evs: S["pamm_in_accts_with_curve_ev"]+=1
print(json.dumps({"ntx":ntx,"slot_min":min(slots),"slot_max":max(slots)}))
print("== counters")
for k,v in sorted(S.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== data[17] (value, has_curve_event)")
for k,v in sorted(d17.items()): print("  ",v,k)
print("== events per ax ix (count, wellformed)")
for k,v in sorted(evcnt.items()): print("  ",v,k)
print("== gap,(n pump occurrences)")
for k,v in sorted(gapmap.items()): print("  ",v,k)
print("== p distribution for gap14")
for k,v in sorted(pdist.items()): print("  ",v,k)
print("== quotes new block"); 
for k,v in quotes.most_common(10): print("  ",v,k)
print("== routes top 30")
for k,v in routes.most_common(30): print("  ",v,k)
print("== examples")
for k,v in ex.items(): print("  ",k,len(v),v[:5])
