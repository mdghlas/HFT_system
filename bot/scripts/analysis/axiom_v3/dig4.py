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
cov=collections.Counter()
for l in open(D+'d.jsonl'):
    r=json.loads(l)
    pev=collections.defaultdict(list); pamm=0
    for e in r["ev"]:
        if e["prog"]==PUMP: pev[e["g"]].append(e)
        elif e["prog"]==PAMM: pamm+=1
    cov["pumpswap_tradeevents"]+=pamm
    claimed=set()
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]
        if len(b)<22 or b[0]!=0: continue
        n=b[18]
        if len(b)!=21+n: continue
        hx=[f"{b[19+i]:02x}" for i in range(n)]
        if any(h in CURVE_HOPS for h in hx): claimed.add(a["i"])
    for g,evs in pev.items():
        cov["pump_curve_tradeevents"]+=len(evs)
        if g in claimed: cov["claimed_by_rule"]+=len(evs)
        else:
            cov["MISSED"]+=len(evs)
            ax=[a for a in r["ax"] if a["i"]==g]
            if not ax: cov["missed_not_axiom_toplevel"]+=len(evs); continue
            a=ax[0]; b=bytes.fromhex(a["data"])
            if len(b)<22 or b[0]!=0: why="not_0x00_or_short"
            elif len(b)!=21+b[18]: why="len!=21+n"
            else: why="route="+" ".join(f"{b[19+i]:02x}" for i in range(b[18]))
            print("MISS",r["sig"],"g",g,"len",len(b),"data",a["data"],"why",why,"nacc",len(a["accts"]),
                  "ev",{k:evs[0][k] for k in ("sol","tok","is_buy","blen")})
            pp=[i for i,k in enumerate(a["accts"]) if k==PUMP]
            print("     pump idx",pp,"gap",(pp[1]-pp[0]) if len(pp)>1 else None)
            if len(pp)>1:
                p=pp[0]
                for off in (5,6,7,14,15,18):
                    if p+off<len(a["accts"]):
                        m=a["accts"][p+off]
                        print("      ta[p+%d]"%off,m,"curvePDA(that)=",curve(m) if off in(5,6) else "")
                print("      ev.mint",b58e(bytes.fromhex(evs[0]["mint"])),"ev.user",b58e(bytes.fromhex(evs[0]["user"])))
                print("      accts[:20]",a["accts"][:20])
            cov["missed_"+why[:12]]+=len(evs)
print(json.dumps(dict(cov),indent=1))
