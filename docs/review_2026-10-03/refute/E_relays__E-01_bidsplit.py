import json, collections
SRC='/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl'
FP='/home/mdghlas/HFT_system/bot/out/analysis/target_fill_position_rows.json'
idx={}
for line in open(SRC):
    try: r=json.loads(line)
    except: continue
    if not r.get('ours') or r.get('kind')!='buy' or not r.get('signature'): continue
    labels=tuple(sorted({t.get('label') or 'unlabeled' for t in (r.get('tips') or [])})) or ('none',)
    idx[r['signature'][:12]]=(r.get('cu_price') or 0, r.get('cu_limit') or 0, r.get('tip_total') or 0, labels)
rows=json.load(open(FP))
placed=[r for r in rows if r.get('k') is not None and r.get('why') is None]
def pct(v,q):
    v=sorted(v); return v[min(len(v)-1,int(q*len(v)))] if v else None
g=collections.defaultdict(lambda: collections.defaultdict(list))
for r in placed:
    h=idx.get(r['sig'][:12])
    if not h: continue
    cp,cl,tip,lab=h; o=r['n_buys0']-1
    b='0' if o<=0 else '1' if o==1 else '2-3' if o<=3 else '4+'
    fam='jito' if 'jito' in lab else 'sender' if 'helius_sender' in lab else 'other'
    g[b]['all_cp'].append(cp); g[b]['total_bid'].append(tip+cp*cl/1e6)
    if fam=='other': g[b]['nonjs_cp'].append(cp); g[b]['nonjs_prio'].append(cp*cl/1e6)
    g[b]['sol'].append(r.get('sol') or r.get('size_sol') or 0)
    if fam=='jito': g[b]['jito_tip'].append(tip)
ours_cp=1_800_000*1e6/105000
for b in ['0','1','2-3','4+']:
    d=g[b]
    print(b,'n',len(d['all_cp']),'all p50',pct(d['all_cp'],.5),'non-jito/sender n',len(d['nonjs_cp']),'p50 cu_price',pct(d['nonjs_cp'],.5),'ours/his %.2f'%(ours_cp/max(1,pct(d['nonjs_cp'],.5))),
      'his prio lamports p50',round(pct(d['nonjs_prio'],.5)),'total bid p50',round(pct(d['total_bid'],.5)),'jito tip p50',pct(d['jito_tip'],.5), len(d['jito_tip']))
print(list(placed[0].keys()))
print('--- per SOL (size field)')
gg=collections.defaultdict(list)
for r in placed:
    h=idx.get(r['sig'][:12])
    if not h or not r.get('size'): continue
    cp,cl,tip,lab=h; o=r['n_buys0']-1
    b='0' if o<=0 else '1' if o==1 else '2-3' if o<=3 else '4+'
    sz=r['size']; sz = sz/1e9 if sz>1000 else sz
    gg[b].append(((tip+cp*cl/1e6)/sz, sz))
for b in ['0','1','2-3','4+']:
    v=gg[b]; print(b,len(v),'bid per SOL p50 %.0f'%pct([x[0] for x in v],.5),'size p50 %.2f'%pct([x[1] for x in v],.5))
