import json,sys,collections
sys.path.insert(0,'/home/mdghlas/HFT_system/bot/scripts/analysis/axiom_v3')
from pda import b58e,b58d,fpa
PUMP="6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
cc={}
def curve(m):
    if m not in cc:
        try: cc[m]=fpa([b"bonding-curve",b58d(m)],PUMP)[0]
        except Exception: cc[m]=None
    return cc[m]
S=collections.Counter(); ex=[]
for fn in ('E.jsonl','G.jsonl'):
  for l in open(fn):
    r=json.loads(l)
    pev=collections.defaultdict(list)
    for e in r["ev"]:
        if e["prog"]==PUMP: pev[e["g"]].append(e)
    for a in r["ax"]:
        b=bytes.fromhex(a["data"]); acc=a["accts"]; evs=pev.get(a["i"],[])
        if not b or b[0]!=0 or len(b)<22: continue
        n=b[18]; hx=[f"{x:02x}" for x in b[19:19+n]] if 19+n<=len(b) else []
        pos=[j for j,k in enumerate(acc) if k==PUMP]
        if len(pos)<2: continue
        p=pos[0]; gap=pos[1]-p
        S[("p_for_gap",gap,p)]+=1
        if gap in (30,31):
            # what a stale OLD-block decoder would read
            om = acc[p+5] if p+5<len(acc) else None
            oc = acc[p+6] if p+6<len(acc) else None
            ou = acc[14] if len(acc)>14 else None
            S[("stale_old_pda_would_pass", om is not None and oc==curve(om))]+=1
            if evs:
                em=b58e(bytes.fromhex(evs[0]["mint"])); eu=b58e(bytes.fromhex(evs[0]["user"]))
                S[("stale_old_mint_correct", om==em)]+=1
                S[("stale_old_user_correct", ou==eu)]+=1
                if om!=em and om is not None: ex.append((r["sig"]," ".join(hx),"read=%s"%om[:8],"true=%s"%em[:8],"pda_pass=%s"%(oc==curve(om))))
            S[("shipped_route_would_match", tuple(hx) in (('2b',),('2c',),('21',),('1a',)))]+=1
            S[("shipped_anchor_ta5_is_pump", len(acc)>5 and acc[5]==PUMP)]+=1
for k,v in sorted(S.items(),key=lambda x:str(x[0])): print(v,k)
print("wrong-coin examples (stale old decoder on a new block):",len(ex))
for x in ex[:5]: print("  ",x)
