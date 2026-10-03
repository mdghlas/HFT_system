#!/usr/bin/env python3
"""The decoded-shred feed's lead over the WebSocket feed, from a run's own recorded frames.

    python3 bot/scripts/analysis/feed_lead_from_frames.py <run>/frames

Reads `preproc_*.hftf(.gz)` and `ws_*.hftf(.gz)`, pairs the records by signature and prints the
share the decoded feed showed first and its lead (ms: positive = the decoded feed was earlier),
then the same per minute of the run.  Written 2026-10-03 (DECISIONS 91); streams the files.
"""
import gzip, struct, sys, re, statistics, collections, json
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
        yield fx[0], struct.unpack('<Q',fx[1:9])[0], struct.unpack('<Q',fx[9:17])[0], struct.unpack('<Q',fx[17:25])[0], pl
d=sys.argv[1]
import glob
pre={}; first_byte=collections.Counter()
for k,u,m,s,pl in records(glob.glob(d+'/preproc_*')[0]):
    if k==11 and len(pl)>73:
        sig=b58(pl[9:73]); pre.setdefault(sig,(m,s))
        first_byte['v1' if pl[73]==0x81 else 'other']+=1
ws={}; rx=re.compile(rb'"signature":"([1-9A-HJ-NP-Za-km-z]{80,90})"')
for k,u,m,s,pl in records(glob.glob(d+'/ws_*')[0]):
    if k==1:
        g=rx.search(pl)
        if g: ws.setdefault(g.group(1).decode(),(m,s))
both=[(ws[s][0]-pre[s][0])/1e6 for s in ws if s in pre]
both.sort()
n=len(both)
print(json.dumps({'preproc_sigs':len(pre),'ws_sigs':len(ws),'both':n,'preproc_first_share':round(sum(1 for x in both if x>0)/n,3),
 'lead_ms_p10':round(both[n//10],2),'lead_ms_p50':round(statistics.median(both),2),'lead_ms_p90':round(both[9*n//10],2),'preproc_v1_share':round(first_byte['v1']/sum(first_byte.values()),3),
 'ws_only':sum(1 for s in ws if s not in pre),'preproc_only':sum(1 for s in pre if s not in ws)}))
# by time through the run (minutes)
t0=min(v[0] for v in ws.values())
bym=collections.defaultdict(list)
for s in ws:
    if s in pre: bym[int((ws[s][0]-t0)/60e9)].append((ws[s][0]-pre[s][0])/1e6)
for mnt in sorted(bym): 
    v=sorted(bym[mnt]); print('minute',mnt,'n',len(v),'p50 %.2f'%statistics.median(v),'first %.2f'%(sum(1 for x in v if x>0)/len(v)))
