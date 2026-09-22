# Forward check behind pump_scorer/sidecar/crowd_filter.py (2026-09-13). Universe: every wallet the
# scorer ever registered (dropped ones included, so no survivorship); each judged only on its triggers
# AFTER first_registered_slot, as excess over the crowd (activity x size x age cell, leave-own-wallet-out,
# clustered by mint). Tests W1 busy-share, W2 own entry before listing, W3 bundle history (PRE_REGISTRATION.md §3.1). Run from
# ~/pump_scorer:  python3 ~/hft_system_decoded/docs/study_final/crowd_forward_check.py
import gzip, json, glob, math, statistics, sys, collections
sys.path.insert(0, 'sidecar')
from crowd_filter import act_bucket, size_bucket, sol_curve, own_mark, MIN_TRIGGER_SOL
reg = json.load(open('out/registry.json')); ents = reg['entries'] if isinstance(reg, dict) else reg
U = {e['address']: e for e in ents if e['role'] == 'wallet' and e.get('first_registered_slot')}
fl = json.load(open('out/follow_list.json'))
on_list = {e['address'] for e in fl['entries'] if e['role'] == 'wallet'}
def agebin(a):
    if a is None: return 'unk'
    for hi, n in ((1,'1'),(2,'2'),(5,'3-5'),(20,'6-20'),(300,'21-300')):
        if a <= hi: return n
    return '>300'
cn = collections.defaultdict(int); ct = collections.defaultdict(float)
R = collections.defaultdict(list); age0 = collections.Counter()
for f in sorted(glob.glob('out/rows/triggers_*.jsonl.gz')):
    try:
        with gzip.open(f, 'rt') as fh:
            for line in fh:
                r = json.loads(line)
                if r.get('lane') != 'W': continue
                u = r.get('lead_u')
                if r.get('age') == 0:
                    age0[u] += 1; continue
                if not sol_curve(r): continue
                q = r.get('q') or 0
                if q < MIN_TRIGGER_SOL: continue
                t1 = (((r.get('sim') or {}).get('1') or {}).get('1') or {}).get('flip')
                if t1 is None: continue
                act = act_bucket(r.get('pre_uniq_5') or 0)
                cell = (act, size_bucket(q), agebin(r.get('age')))
                cn[cell] += 1; ct[cell] += t1
                if u in U: R[u].append((r['m'], r['s'], cell, t1, own_mark(r, q), act))
    except (EOFError, OSError):
        pass
def clus(vals_by_mint):
    ms = [sum(v)/len(v) for v in vals_by_mint.values()]
    k = len(ms)
    if k < 2: return None, None, k
    return sum(ms)/k, statistics.stdev(ms)/math.sqrt(k), k
res = []
for u, e in U.items():
    rows = R.get(u, [])
    if not rows: continue
    pc = collections.defaultdict(lambda: [0, 0.0])
    for x in rows: pc[x[2]][0] += 1; pc[x[2]][1] += x[3]
    fr = e['first_registered_slot']
    fwd = collections.defaultdict(list); pre_own = collections.defaultdict(list)
    for (m, s, cell, t1, own, act) in rows:
        if s > fr:
            no = cn[cell] - pc[cell][0]
            if no > 0: fwd[m].append(t1 - (ct[cell] - pc[cell][1]) / no)
        elif own is not None:
            pre_own[m].append(own)
    mu, se, k = clus(fwd)
    if mu is None or k < 5: continue
    po, _, pk = clus(pre_own)
    acts = [x[5] for x in rows]
    busy = sum(1 for a in acts if a in ('busy', 'crowded')) / len(acts)
    res.append(dict(u=u, mu=mu, se=se, k=k, busy=busy, pre_own=po if pk >= 3 else None,
                    listed=u in on_list, demoted=e.get('demoted'), status=e['status'], cls=e['class'],
                    had_age0=age0[u] > 0))
N = len(res)
print(f"registered wallets with >=5 forward mints: {N} (of {len(U)} ever registered)")
def grp(name, sel):
    g = [r for r in res if sel(r)]
    if len(g) < 2: print(f"  {name:<44} n={len(g)}"); return
    ms = [r['mu'] for r in g]
    m = sum(ms)/len(ms); se = statistics.stdev(ms)/math.sqrt(len(ms))
    sep_pos = sum(1 for r in g if r['mu'] - 1.96*r['se'] > 0) / len(g)
    sep_neg = sum(1 for r in g if r['mu'] + 1.96*r['se'] < 0) / len(g)
    print(f"  {name:<44} n={len(g):>4}  mean fwd excess {m:+.4f} ± {se:.4f}  median {statistics.median(ms):+.4f}  sep>0 {sep_pos:5.1%}  sep<0 {sep_neg:5.1%}")
print("\nforward excess over the crowd (activity x size x age baseline, leave-own-wallet-out, clustered by mint):")
grp("ALL ever registered", lambda r: True)
grp("still on today's follow list", lambda r: r['listed'])
grp("NOT on today's list (dropped/excluded/cut)", lambda r: not r['listed'])
print("\nW1 (crowd entry): share of entries into busy/crowded coins (>=3 others in last 5 slots)")
grp("busy_share < 0.25 (enters quiet/light coins)", lambda r: r['busy'] < 0.25)
grp("0.25 <= busy_share < 0.5", lambda r: 0.25 <= r['busy'] < 0.5)
grp("0.5 <= busy_share < 0.75", lambda r: 0.5 <= r['busy'] < 0.75)
grp("busy_share >= 0.75 (mostly crowd entries)", lambda r: r['busy'] >= 0.75)
print("\nW2 (own entry before listing, marked at s+20, >=3 pre-listing mints):")
grp("own entries in profit before listing", lambda r: r['pre_own'] is not None and r['pre_own'] > 0)
grp("own entries under water before listing", lambda r: r['pre_own'] is not None and r['pre_own'] <= 0)
grp("no pre-listing rows (listed before rows began)", lambda r: r['pre_own'] is None)
print("\nW3 bundle history: wallets with some creation-slot (age 0) triggers")
grp("had age-0 triggers", lambda r: r['had_age0'])
grp("never age-0", lambda r: not r['had_age0'])
