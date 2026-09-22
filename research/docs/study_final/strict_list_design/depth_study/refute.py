# Adversarial check on the pre/post edge correlation found by analyse.py.
# The correlation (+0.5..+0.9) is too strong to take at face value. Three independent attempts to
# break it, per lane, at declared depths:
#   BASE     : as analyse.py computes it.
#   NOSHARE  : drop from each entity's POST set any mint that also appears in its PRE set, so a coin
#              that straddles T cannot carry its own level across the split.
#   COINDEMEAN: subtract, from every row, the mean flip of that (mint, half) across ALL entities in
#              the lane. This removes "which coin was I in" entirely and leaves only within-coin,
#              within-window timing. If the correlation dies here it was coin selection, not skill.
#   PLACEBO  : shuffle the entity label across rows (row count per entity preserved). Must give
#              r ~ 0; it validates the estimator rather than the data.
import array, json, math, os, random, sys, collections

D = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(D, 'compact.tsv')
ZERO_KEY = '11111111111111111111111111111111'
DEPTHS = [1, 3, 5, 10, 20, 30]
random.seed(20260914)


def log(*a):
    sys.stderr.write(' '.join(str(x) for x in a) + '\n'); sys.stderr.flush()


def memavail_mb():
    with open('/proc/meminfo') as fh:
        for line in fh:
            if line.startswith('MemAvailable:'):
                return int(line.split()[1]) // 1024
    return 0


def guard():
    m = memavail_mb()
    if m < 400:
        log('ABORT mem %d' % m); sys.exit(3)
    return m


def pearson(x, y):
    n = len(x)
    if n < 3:
        return None
    mx = sum(x) / n; my = sum(y) / n
    sxx = syy = sxy = 0.0
    for a, b in zip(x, y):
        da = a - mx; db = b - my
        sxx += da * da; syy += db * db; sxy += da * db
    if sxx <= 0 or syy <= 0:
        return None
    return sxy / math.sqrt(sxx * syy)


def rankdata(v):
    idx = sorted(range(len(v)), key=lambda i: v[i])
    r = [0.0] * len(v); i = 0
    while i < len(idx):
        j = i
        while j + 1 < len(idx) and v[idx[j + 1]] == v[idx[i]]:
            j += 1
        avg = (i + j) / 2.0 + 1.0
        for k in range(i, j + 1):
            r[idx[k]] = avg
        i = j + 1
    return r


def spearman(x, y):
    return pearson(rankdata(x), rankdata(y)) if len(x) >= 3 else None


def sd(v):
    n = len(v)
    if n < 2:
        return None
    m = sum(v) / n
    return math.sqrt(sum((x - m) ** 2 for x in v) / (n - 1))


# ---- load
lane = bytearray(); ent = array.array('i'); mint = array.array('i')
slot = array.array('q'); flip = array.array('d')
ent_map = {}; mint_map = {}; seen = set()
with open(SRC) as fh:
    for line in fh:
        p = line.rstrip('\n').split('\t')
        if len(p) != 11:
            continue
        ln, s, ts, m, u, cr, fl, q, age, txi, qis = p
        k = hash((ln, m, s, u, txi))
        if k in seen:
            continue
        seen.add(k)
        key = u if ln == 'W' else cr
        if not key or key == 'None' or (ln == 'C' and key == ZERO_KEY):
            continue
        ek = ln + ':' + key
        ei = ent_map.get(ek)
        if ei is None:
            ei = len(ent_map); ent_map[ek] = ei
        mi = mint_map.get(m)
        if mi is None:
            mi = len(mint_map); mint_map[m] = mi
        lane.append(0 if ln == 'W' else 1)
        ent.append(ei); mint.append(mi); slot.append(int(s)); flip.append(float(fl))
del seen
log('rows', len(ent), 'mem', guard())
sl = sorted(slot); T = sl[len(sl) // 2]; del sl
log('T', T)

out = {'T': T, 'lanes': {}}
for lv, ln in ((0, 'W'), (1, 'C')):
    idx = [i for i in range(len(ent)) if lane[i] == lv]
    e_ = array.array('i', (ent[i] for i in idx))
    m_ = array.array('i', (mint[i] for i in idx))
    s_ = array.array('q', (slot[i] for i in idx))
    f_ = array.array('d', (flip[i] for i in idx))
    del idx
    n = len(e_)
    half = bytearray(0 if s_[i] < T else 1 for i in range(n))
    keep = [i for i in range(n) if s_[i] != T]
    log('lane', ln, 'rows', n, 'mem', guard())

    # coin-demeaned outcome: subtract the (mint, half) mean over all entities
    cm = collections.defaultdict(float); cn = collections.Counter()
    for i in keep:
        k = (m_[i], half[i]); cm[k] += f_[i]; cn[k] += 1
    dem = array.array('d', [0.0]) * 0
    dem = array.array('d', (f_[i] - cm[(m_[i], half[i])] / cn[(m_[i], half[i])] if i in () else 0.0
                            for i in range(0)))
    demean = {}
    for k in cm:
        demean[k] = cm[k] / cn[k]

    # per-entity pre mint sets (for NOSHARE) and shuffled labels (for PLACEBO)
    pre_sets = collections.defaultdict(set)
    for i in keep:
        if half[i] == 0:
            pre_sets[e_[i]].add(m_[i])
    perm = list(e_)
    random.shuffle(perm)

    def edges(mode):
        pre = collections.defaultdict(lambda: collections.defaultdict(list))
        post = collections.defaultdict(lambda: collections.defaultdict(list))
        for i in keep:
            e = perm[i] if mode == 'PLACEBO' else e_[i]
            mm = m_[i]
            v = f_[i]
            if mode == 'COINDEMEAN':
                v = f_[i] - demean[(mm, half[i])]
            if half[i] == 0:
                pre[e][mm].append(v)
            else:
                if mode == 'NOSHARE' and mm in pre_sets.get(e, ()):
                    continue
                post[e][mm].append(v)
        E = {}
        for e, d in pre.items():
            E.setdefault(e, [None, 0, None, 0])
            E[e][0] = sum(sum(v) / len(v) for v in d.values()) / len(d)
            E[e][1] = len(d)
        for e, d in post.items():
            if not d:
                continue
            E.setdefault(e, [None, 0, None, 0])
            E[e][2] = sum(sum(v) / len(v) for v in d.values()) / len(d)
            E[e][3] = len(d)
        return E

    lane_rows = []
    for mode in ('BASE', 'NOSHARE', 'COINDEMEAN', 'PLACEBO'):
        E = edges(mode)
        for d in DEPTHS:
            xs = []; ys = []
            for e, (pe, pn, qe, qn) in E.items():
                if pn >= d and qn >= 1 and pe is not None and qe is not None:
                    xs.append(pe); ys.append(qe)
            lane_rows.append({'mode': mode, 'depth': d, 'n': len(xs),
                              'pearson': pearson(xs, ys), 'spearman': spearman(xs, ys),
                              'mean_fwd': (sum(ys) / len(ys)) if ys else None,
                              'sd_pre': sd(xs), 'sd_post': sd(ys)})
        log(' lane', ln, mode, 'done mem', guard())
        del E

    # how much of the post set is a coin the entity already traded before T
    shared = tot = 0
    for i in keep:
        if half[i] == 1:
            tot += 1
            if m_[i] in pre_sets.get(e_[i], ()):
                shared += 1
    out['lanes'][ln] = {'rows': n, 'post_rows': tot, 'post_rows_on_pre_shared_mint': shared,
                        'shared_share': (shared / tot) if tot else None, 'table': lane_rows}
    log('lane', ln, 'shared post rows', shared, '/', tot)

with open(os.path.join(D, 'refute_result.json'), 'w') as fh:
    json.dump(out, fh, indent=1)
log('WROTE refute_result.json')
for ln, L in out['lanes'].items():
    print('\nLANE %s  post rows %d, of which on a coin it already traded pre-T: %d (%.1f%%)'
          % (ln, L['post_rows'], L['post_rows_on_pre_shared_mint'], 100 * (L['shared_share'] or 0)))
    print('mode        depth     n   pearson  spearman   mean_fwd    sd_pre   sd_post')
    for x in L['table']:
        print('%-11s %5s %6s   %s   %s   %s   %s  %s'
              % (x['mode'], x['depth'], x['n'],
                 ' -   ' if x['pearson'] is None else '%+.3f' % x['pearson'],
                 ' -   ' if x['spearman'] is None else '%+.3f' % x['spearman'],
                 ' -   ' if x['mean_fwd'] is None else '%+.4f' % x['mean_fwd'],
                 ' -   ' if x['sd_pre'] is None else '%.4f' % x['sd_pre'],
                 ' -   ' if x['sd_post'] is None else '%.4f' % x['sd_post']))
