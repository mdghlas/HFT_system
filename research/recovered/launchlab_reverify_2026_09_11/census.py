import sys, os, json, time, base64, struct, threading, queue
sys.path.insert(0,'.')
from hx import rpc, b58, d58, parse_msg, fullkeys, SCR
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
D={'faea0d7bd59c13ec':'buy_exact_in','9527de9bd37c981a':'sell_exact_in','18d3742869039938':'buy_exact_out','5fc8472208090ba6':'sell_exact_out'}
EV='e445a52e51cb9a1d'; TE='bddb7fd34ee661ee'
OUT=os.path.join(SCR,'census_legs.jsonl'); TXO=os.path.join(SCR,'census_tx.jsonl')

sigs=[]
before=None
while len(sigs)<1000:
    p=[LL,{"limit":1000}]
    if before: p[1]["before"]=before
    r=rpc('getSignaturesForAddress',p)
    if not r: break
    sigs += r
    before=r[-1]['signature']
    if len(r)<1000: break
sigs=sigs[:1000]
json.dump(sigs, open(os.path.join(SCR,'census_sigs.json'),'w'))
slots=[s['slot'] for s in sigs]
ok=[s for s in sigs if s.get('err') is None]
print('sigs',len(sigs),'slot range',min(slots),max(slots),'err==null',len(ok),flush=True)

q=queue.Queue()
for s in ok: q.put(s['signature'])
lock=threading.Lock()
fleg=open(OUT,'w'); ftx=open(TXO,'w')

def parse_tx(sig, tx):
    meta=tx['meta']
    raw=base64.b64decode(tx['transaction'][0])
    try: msg=parse_msg(raw)
    except Exception: return None
    ks=fullkeys(msg,meta)
    nstatic=len(msg['static'])
    alts=[a['key'] for a in msg['alts']]
    # events in order
    events=[]
    for g in meta.get('innerInstructions',[]):
        for ix in g['instructions']:
            if ks[ix['programIdIndex']]==LL:
                dd=d58(ix['data'])
                if dd[:8].hex()==EV and dd[8:16].hex()==TE:
                    events.append((g['index'], dd[16:]))
    legs=[]
    # top-level LL
    for j,ix in enumerate(msg['ins']):
        pid=ks[ix['pi']]
        if pid==LL and ix['data'][:8].hex() in D:
            legs.append(dict(top_ix=j, top_prog=None, inner=False, stack=1,
                             disc=ix['data'][:8].hex(), data=ix['data'].hex(),
                             accs=[ks[a] for a in ix['accs']]))
    for g in meta.get('innerInstructions',[]):
        for ix in g['instructions']:
            pid=ks[ix['programIdIndex']]
            if pid==LL:
                dd=d58(ix['data'])
                if dd[:8].hex() in D:
                    tp=ks[msg['ins'][g['index']]['pi']]
                    legs.append(dict(top_ix=g['index'], top_prog=tp, inner=True, stack=ix.get('stackHeight'),
                                     disc=dd[:8].hex(), data=dd.hex(), accs=[ks[a] for a in ix['accounts']]))
    if not legs: return {'sig':sig,'slot':tx['slot'],'trade':False}
    # attach events positionally per top_ix
    byix={}
    for gi,body in events: byix.setdefault(gi,[]).append(body)
    used={}
    for L in legs:
        gi=L['top_ix']; k=used.get(gi,0)
        lst=byix.get(gi,[])
        L['ev']=lst[k].hex() if k<len(lst) else None
        used[gi]=k+1
        L['args']=[struct.unpack_from('<Q',bytes.fromhex(L['data']),o)[0] for o in (8,16,24)]
        L['pool']=L['accs'][4]; L['base']=L['accs'][9]; L['quote']=L['accs'][10]
        L['platform_cfg']=L['accs'][3]; L['nacc']=len(L['accs'])
    # top-level instruction record for each distinct top_ix
    tops={}
    for j,ix in enumerate(msg['ins']):
        tops[j]=dict(prog=ks[ix['pi']], data=ix['data'].hex(),
                     ta=[ks[a] for a in ix['accs']])
    for L in legs:
        t=tops[L['top_ix']]
        L['tl_prog']=t['prog']; L['tl_data']=t['data']; L['tl_ta']=t['ta']
    return {'sig':sig,'slot':tx['slot'],'trade':True,'nstatic':nstatic,'nfull':len(ks),
            'alts':alts,'legs':legs,'signer':ks[0],
            'pre':[(b['mint'],b['uiTokenAmount']['amount'],b.get('owner')) for b in meta.get('preTokenBalances',[])],
            'fee':meta.get('fee'), 'cu':meta.get('computeUnitsConsumed')}

def worker():
    while True:
        try: sig=q.get_nowait()
        except queue.Empty: return
        r=rpc('getTransaction',[sig,{"encoding":"base64","maxSupportedTransactionVersion":0,"commitment":"confirmed"}])
        if not r or '__err__' in (r if isinstance(r,dict) else {}):
            with lock: ftx.write(json.dumps({'sig':sig,'fetch':False})+'\n')
            continue
        rec=parse_tx(sig,r)
        with lock:
            if rec is None: ftx.write(json.dumps({'sig':sig,'parse':False})+'\n')
            elif not rec['trade']: ftx.write(json.dumps({'sig':sig,'slot':rec['slot'],'trade':False})+'\n')
            else:
                ftx.write(json.dumps({'sig':sig,'slot':rec['slot'],'trade':True,'nlegs':len(rec['legs']),'alts':rec['alts'],'nstatic':rec['nstatic'],'signer':rec['signer'],'pre':rec['pre'],'fee':rec['fee'],'cu':rec['cu']})+'\n')
                for L in rec['legs']:
                    L['sig']=sig; L['slot']=rec['slot']; L['signer']=rec['signer']; L['pre']=rec['pre']
                    L['nstatic']=rec['nstatic']
                    fleg.write(json.dumps(L)+'\n')
ths=[threading.Thread(target=worker) for _ in range(12)]
[t.start() for t in ths]; [t.join() for t in ths]
fleg.close(); ftx.close()
print('done',flush=True)
