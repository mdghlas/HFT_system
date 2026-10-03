#!/usr/bin/env python3
"""Two processes' receive stamps of the same transactions, feed by feed.

    python3 bot/scripts/analysis/feed_stamps_cross.py <run>/frames <feed-lead --dump file>

The run's recorded frames against the `feed,recv_unix_ns,signature` lines of a `hft-bot feed-lead
--dump` that ran at the same time on the same machine: per feed, how far apart the two
connections' stamps of one signature are; per process, the decoded feed's lead over the
WebSocket.  A steady offset between two connections to the same feed is the vendor's side, not
ours.  Written 2026-10-03 (DECISIONS 91).
"""
import gzip, struct, sys, re, statistics, collections, glob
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
        yield fx[0], struct.unpack('<Q',fx[1:9])[0], pl
d=sys.argv[1]
bot={'preproc':{}, 'ws':{}}
for k,u,pl in records(glob.glob(d+'/preproc_*')[0]):
    if k==11 and len(pl)>73: bot['preproc'].setdefault(b58(pl[9:73]),u)
rx=re.compile(rb'"signature":"([1-9A-HJ-NP-Za-km-z]{80,90})"')
for k,u,pl in records(glob.glob(d+'/ws_*')[0]):
    if k==1:
        g=rx.search(pl[:600])
        if g: bot['ws'].setdefault(g.group(1).decode(),u)
fl={'preproc':{}, 'ws':{}}
for line in open(sys.argv[2]):
    f,u,s=line.strip().split(',')
    fl[f].setdefault(s,int(u))
def q(v):
    v=sorted(v); n=len(v)
    return 'n %d p10 %.2f p50 %.2f p90 %.2f'%(n, v[n//10], statistics.median(v), v[9*n//10]) if n else 'n 0'
for feed in ('preproc','ws'):
    d_=[(bot[feed][s]-fl[feed][s])/1e6 for s in bot[feed] if s in fl[feed]]
    print(feed, 'bot stamp minus stand-alone stamp, ms:', q(d_))
for name,src in (('bot',bot),('stand-alone',fl)):
    d_=[(src['ws'][s]-src['preproc'][s])/1e6 for s in src['ws'] if s in src['preproc']]
    print(name,'preproc lead over ws, ms:', q(d_), 'first %.3f'%(sum(1 for x in d_ if x>0)/max(1,len(d_))))
