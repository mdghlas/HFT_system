import os,json,sys,struct,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from pda import b58e,b58d,fpa
D=os.environ.get('AX4_DIR','./ax4/')
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PAMM="pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
WSOL="So11111111111111111111111111111111111111112"
CURVE_HOPS={'2c','2b','2d','2e'}
cc={}
def curve(m):
    if m not in cc: cc[m]=fpa([b"bonding-curve",b58d(m)],PUMP)[0]
    return cc[m]

S=collections.Counter(); size=collections.Counter(); quotes=collections.Counter()
routes=collections.Counter(); gapc=collections.Counter(); disc=collections.Counter()
slots=[]; ntx=0; tx_with_pumpev=0; ver=collections.Counter(); alt=0
examples=collections.defaultdict(list)

for l in open(D+'d.jsonl'):
    r=json.loads(l); ntx+=1; slots.append(r["slot"]); ver[r["ver"]]+=1
    if r["alt"]: alt+=1
    pump_ev_by_g=collections.defaultdict(list)
    for e in r["ev"]:
        if e["prog"]==PUMP: pump_ev_by_g[e["g"]].append(e)
    if pump_ev_by_g: tx_with_pumpev+=1
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]
        evs=pump_ev_by_g.get(a["i"],[])
        S["ax_toplevel_ix"]+=1
        # --- gate 1: opcode 0x00 and len == 21+n
        if len(b)<22 or b[0]!=0:
            S["gate_not0x00"]+=1; disc[("not_0x00_or_short",bool(evs))]+=1; continue
        n=b[18]
        if len(b)!=21+n:
            S["gate_len_mismatch"]+=1; disc[("len!=21+n",bool(evs))]+=1; continue
        S["wellformed_0x00"]+=1
        hops=[b[19+i] for i in range(n)]
        hx=[f"{h:02x}" for h in hops]
        routes[" ".join(hx)]+=1
        ph=[h for h in hx if h in CURVE_HOPS]
        if not ph:
            S["no_curve_hop"]+=1
            disc[("no_curve_hop_in_route",bool(evs))]+=1
            if evs: examples["MISS_no_curve_hop"].append((r["sig"]," ".join(hx)))
            continue
        if len(ph)>1: S["multi_curve_hop"]+=1
        h=ph[0]
        S["rule_claims_curve_trade"]+=1
        pp=[i for i,k in enumerate(acc) if k==PUMP]
        if not pp:
            S["pump_absent_in_accts"]+=1; continue
        p=pp[0]; gap=(pp[1]-p) if len(pp)>1 else None
        gapc[(h,gap)]+=1
        new = gap in (30,31)
        # --- geometry / PDA, offline, no event
        if new:
            mint=acc[p+6] if p+6<len(acc) else None
            cv  =acc[p+15] if p+15<len(acc) else None
            q   =acc[p+7] if p+7<len(acc) else None
            trd =acc[p+18] if p+18<len(acc) else None
        else:
            mint=acc[p+5] if p+5<len(acc) else None
            cv  =acc[p+6] if p+6<len(acc) else None
            q   =None
            trd =acc[14] if 14<len(acc) else None
        pdaok = (mint is not None and cv is not None and cv==curve(mint))
        S[(h,"block","new" if new else "old")]+=1
        S[(h,"pda_ok",pdaok)]+=1
        if not pdaok: examples["PDA_FAIL"].append((r["sig"],h,gap))
        if new:
            quotes[q]+=1
            S[(h,"quote_is_wsol",q==WSOL)]+=1
        S[(h,"hop0",hx[0]==h)]+=1
        # --- hop id vs gap
        exp = {'2c':14,'2b':14,'2d':30,'2e':31}[h]
        S[(h,"gap_matches_hopid",gap==exp)]+=1
        # --- now the event-based verification
        if len(evs)!=1:
            S[(h,"ev_count",len(evs))]+=1
            continue
        e=evs[0]
        S[(h,"verified_n")]+=1
        # mint
        S[(h,"mint_matches_event",b58e(bytes.fromhex(e["mint"]))==mint)]+=1
        S[(h,"trader_matches_event",b58e(bytes.fromhex(e["user"]))==trd)]+=1
        # SIDE
        declared_sell = (b[17]==1)
        actual_sell = (e["is_buy"]==0)
        S[(h,"SIDE_ok",declared_sell==actual_sell)]+=1
        if declared_sell!=actual_sell: examples["SIDE_FAIL"].append((r["sig"],h,b[17],e["is_buy"]))
        hopid_sell = h in ('2b','2d')
        S[(h,"hopid_side_ok",hopid_sell==actual_sell)]+=1
        S[(h,"ev_sol_zero",e["sol"]==0)]+=1
        if new: S[(h,"wsolquote_iff_solnonzero",(q==WSOL)==(e["sol"]!=0))]+=1
        # SIZE
        p1=struct.unpack_from('<Q',b,1)[0]
        is_hop0 = (hx[0]==h)
        if not is_hop0:
            size[(h,"sell" if actual_sell else "buy","NOT_hop0_no_size_published")]+=1
            # informational: would p1 have been wrong?
            if actual_sell: size[(h,"info_notpub_p1_vs_tok","eq" if p1==e["tok"] else (">" if p1>e["tok"] else "<"))]+=1
            else:
                tot=e["sol"]+(e["fee"] or 0)+(e["cfee"] or 0)
                size[(h,"info_notpub_buy_p1_vs_tot","eq" if p1==tot else (">" if p1>tot else "<"))]+=1
            continue
        if actual_sell:
            if p1==e["tok"]: size[(h,"sell","EXACT")]+=1
            elif p1>e["tok"]: size[(h,"sell","BOUND_OK_declared_gt_exec")]+=1
            else: size[(h,"sell","VIOLATED_declared_lt_exec")]+=1; examples["SIZE_SELL_VIOL"].append((r["sig"],h,p1,e["tok"]))
        else:
            if e["sol"]==0:
                size[(h,"buy","NO_SOL_UNIT_quote_denominated")]+=1; continue
            tot=e["sol"]+(e["fee"] or 0)+(e["cfee"] or 0); d=p1-tot
            if d in (0,-1): size[(h,"buy","EXACT_within_1_lamport")]+=1
            elif d>0: size[(h,"buy","OVERSTATES")]+=1; examples["SIZE_BUY_OVER"].append((r["sig"],h,p1,tot,d))
            else: size[(h,"buy","UNDERSTATES")]+=1; examples["SIZE_BUY_UNDER"].append((r["sig"],h,p1,tot,d))

out={"ntx":ntx,"slot_min":min(slots),"slot_max":max(slots),"tx_with_pump_tradeevent":tx_with_pumpev,
     "versions":dict(ver),"tx_with_alt":alt}
print(json.dumps(out))
print("== counters");
for k,v in sorted(S.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== size");
for k,v in sorted(size.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== gaps");
for k,v in sorted(gapc.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== quotes new-block");
for k,v in quotes.most_common(15): print("  ",v,k)
print("== discards (reason, had_pump_tradeevent)");
for k,v in sorted(disc.items(),key=lambda x:str(x[0])): print("  ",v,k)
print("== routes (top 25)");
for k,v in routes.most_common(25): print("  ",v,repr(k))
print("== examples");
for k,v in examples.items(): print("  ",k,len(v),v[:4])
