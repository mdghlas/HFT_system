import os,json,sys,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from pda import b58e,b58d,fpa
D=os.environ.get('AX4_DIR','./ax4/')
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
cc={}
def curve(m):
    if m not in cc: cc[m]=fpa([b"bonding-curve",b58d(m)],PUMP)[0]
    return cc[m]
S=collections.Counter(); ex=[]
for l in open(D+'d.jsonl'):
    r=json.loads(l)
    pev=collections.defaultdict(int)
    for e in r["ev"]:
        if e["prog"]==PUMP: pev[e["g"]]+=1
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]
        if len(b)<22 or b[0]!=0: S["skip_not0x00"]+=1; continue
        pp=[i for i,k in enumerate(acc) if k==PUMP]
        fires=False
        if len(pp)>=2:
            p=pp[0]; gap=pp[1]-p
            if gap==14 and p+6<len(acc): fires = acc[p+6]==curve(acc[p+5])
            elif gap in (30,31) and p+15<len(acc): fires = acc[p+15]==curve(acc[p+6])
        n=pev.get(a["i"],0)
        S[("geom_fires",fires,"pump_curve_events",min(n,2))]+=1
        if fires and n==0: ex.append((r["sig"],a["i"],a["data"][:60],len(acc)))
        if (not fires) and n>0: S["MISS_geom"]+=1
for k,v in sorted(S.items(),key=lambda x:str(x[0])): print(" ",v,k)
print("false positives:",len(ex)); [print("   ",x) for x in ex[:6]]
