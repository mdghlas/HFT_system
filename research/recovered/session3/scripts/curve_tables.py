import json, math
VTOK0=1_073_000_000_000_000  # 1.073e15 raw (6 dec)
VSOL0=30_000_000_000
FEE=0.0125  # 95 bps protocol + 30 bps creator (observed in window)
phi=(1-FEE)**2

def buy_tokens(vsol,vtok,s):  # exact-in, lamports
    return vtok - (vsol*vtok)//(vsol+s) - 1
def sell_sol(vsol,vtok,t):
    return vsol - (vsol*vtok)//(vtok+t)
def roundtrip(V_real_sol, s_sol, F_sol):
    """V_real_sol: real SOL already in the curve; s: our buy; F: net SOL bought by others after us (negative = net sold)"""
    vsol=VSOL0+int(V_real_sol*1e9); vtok=VTOK0*VSOL0//vsol  # constant product k preserved from genesis
    s=int(s_sol*1e9); s_net=int(s*(1-FEE))
    t=buy_tokens(vsol,vtok,s_net); vsol2=vsol+s_net; vtok2=vtok-t
    F=int(F_sol*1e9)
    if F>=0:
        Fn=int(F*(1-FEE)); tF=buy_tokens(vsol2,vtok2,Fn); vsol3=vsol2+Fn; vtok3=vtok2-tF
    else:
        # others sell |F| SOL worth: approximate by removing sol until vsol drops by |F| (pre-fee)
        vsol3=vsol2+F; vtok3=(vsol2*vtok2)//vsol3
    out=sell_sol(vsol3,vtok3,t); out_net=out*(1-FEE)
    return out_net/s
rows=[]
for V in [0,3,6,12,20,30,45]:
    for s in [1.0,1.8,3.0,5.0]:
        r={"V_real_sol":V,"size_sol":s}
        for F in [-2,0,1,2,3,5,8]:
            r[f"F={F}"]=round(roundtrip(V,s,F),4)
        rows.append(r)
# break-even follow-through F* such that roundtrip = 1 + landing_cost/s, landing cost c SOL
def breakeven_F(V,s,c):
    lo,hi=0.0,60.0
    for _ in range(60):
        mid=(lo+hi)/2
        if roundtrip(V,s,mid)*s - s - c > 0: hi=mid
        else: lo=mid
    return round(hi,3)
be=[]
for V in [0,6,12,20,30]:
    for s in [1.0,1.8,3.0,5.0]:
        be.append({"V_real_sol":V,"size_sol":s,"F_star_cost_0.005":breakeven_F(V,s,0.005),"F_star_cost_0.04":breakeven_F(V,s,0.04),"F_star_cost_0.1":breakeven_F(V,s,0.1)})
# impact cap: s such that marginal price ratio ((vsol+s)/vsol)^2 <= 1+I
cap=[]
for V in [0,3,6,12,20,30,45,60]:
    vsol=30+V
    cap.append({"V_real_sol":V,"vsol":vsol,"s_at_I10":round(vsol*(math.sqrt(1.10)-1),3),"s_at_I20":round(vsol*(math.sqrt(1.20)-1),3),"s_at_I30":round(vsol*(math.sqrt(1.30)-1),3)})
# optimal size for a given expected F (deterministic), cost model c = 0.0011 tip + 0.02*s prio-equivalent
opt=[]
for V in [0,6,12,20,30]:
    for F in [1,2,3,5,8,12]:
        best=None
        for s10 in range(5,101):
            s=s10/10
            c=0.0011+0.0*s
            p=roundtrip(V,s,F)*s - s - c
            if best is None or p>best[1]: best=(s,p)
        opt.append({"V_real_sol":V,"F_sol":F,"s_opt_sol":best[0],"profit_sol":round(best[1],4),"profit_at_1.8":round(roundtrip(V,1.8,F)*1.8-1.8-0.0011,4),"profit_at_3.0":round(roundtrip(V,3.0,F)*3.0-3.0-0.0011,4)})
# quick-chunk: after our buy s at V, followers buy G in same slot; we sell q of tokens. value of that chunk vs cost basis
qc=[]
for V in [0,6,12]:
    for s in [1.8,3.0]:
        for G in [0.5,1,2,3,5]:
            vsol=VSOL0+int(V*1e9); vtok=VTOK0*VSOL0//vsol
            sn=int(s*1e9*(1-FEE)); t=buy_tokens(vsol,vtok,sn); vsol2=vsol+sn; vtok2=vtok-t
            Gn=int(G*1e9*(1-FEE)); tG=buy_tokens(vsol2,vtok2,Gn); vsol3=vsol2+Gn; vtok3=vtok2-tG
            for q in [0.35,0.40]:
                out=sell_sol(vsol3,vtok3,int(t*q))*(1-FEE)/1e9
                qc.append({"V":V,"s":s,"G_followers_sol":G,"q":q,"chunk_sol_out":round(out,4),"chunk_cost_basis":round(s*q,4),"recovered_frac_of_cost":round(out/(s),4)})
json.dump({"roundtrip_multiple":rows,"breakeven_follow_through":be,"impact_cap_size":cap,"optimal_size_vs_expected_inflow":opt,"quick_chunk_recovery":qc},open("curve_tables.json","w"),indent=1)
for r in rows[:12]: print(r)
print("---breakeven---"); [print(b) for b in be]
print("---cap---"); [print(c) for c in cap]
print("---opt---"); [print(o) for o in opt]
print("---quick chunk---"); [print(q) for q in qc if q["s"]==1.8 and q["q"]==0.40]
