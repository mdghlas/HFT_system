#!/usr/bin/env python3
"""Lane-C launches in the 2026-10-03 smoke runs: is the listed lead a SIGNER of the launch?
A preconf subscription with signerInclude = list misses every launch whose lead is not a signer.
Reads bot/out_tiers_smoke/run_*/triggers_*.jsonl and the run's preproc/ws frames (wire bytes)."""
import gzip, struct, glob, json, base64, re, sys
ALPH='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58(b):
    n=int.from_bytes(b,'big'); s=''
    while n: n,r=divmod(n,58); s=ALPH[r]+s
    return '1'*(len(b)-len(b.lstrip(b'\0')))+s
def records(path):
    f=gzip.open(path,'rb') if path.endswith('.gz') else open(path,'rb')
    f.read(7)
    while True:
        h=f.read(4)
        if len(h)<4: return
        n=struct.unpack('<I',h)[0]
        fx=f.read(25); pl=f.read(n-25)
        if len(pl)<n-25: return
        yield fx[0], pl
def cu16(b,i):
    v=0;s=0
    while True:
        x=b[i]; i+=1; v|=(x&0x7f)<<s; s+=7
        if not x&0x80: return v,i
def signers_legacy_v0(tx):
    ns,i=cu16(tx,0); i+=64*ns
    if tx[i]&0x80: i+=1  # v0 prefix
    nreq=tx[i]; i+=3
    nk,i=cu16(tx,i)
    keys=[tx[i+32*k:i+32*k+32] for k in range(nk)]
    return [b58(k) for k in keys[:nreq]]
root=sys.argv[1] if len(sys.argv)>1 else 'bot/out_tiers_smoke'
tot=0; signer=0; notsigner=[]; v1=0
for run in sorted(glob.glob(root+'/run_*')):
    rows=[json.loads(l) for l in open(glob.glob(run+'/triggers_*.jsonl')[0]) if '"launch"' in l]
    want={r['sig']:r for r in rows}
    if not want: continue
    got={}
    for p in glob.glob(run+'/frames/preproc_*'):
        for k,pl in records(p):
            if k==11 and len(pl)>73:
                s=b58(pl[9:73])
                if s in want and s not in got: got[s]=pl[73:]
    for s,r in want.items():
        if s in got:
            tx=got[s]
            if tx[0]==0x81: v1+=1; continue
            sg=signers_legacy_v0(tx); tot+=1
            if r['lead'] in sg: signer+=1
            else: notsigner.append((run[-5:],r['lead'][:8],r['launch']['creator'][:8],r['launch'].get('is_holder_reward'),r['terminal']))
print(json.dumps({'launch_sigs_decoded':tot,'lead_is_signer':signer,'lead_not_signer':len(notsigner),'v1_skipped':v1}))
for x in notsigner: print('  not signer:',x)
