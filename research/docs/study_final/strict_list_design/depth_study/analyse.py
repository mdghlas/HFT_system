# Depth study: how much pre-T history a wallet (lane W) / creator (lane C) needs before its edge
# predicts its forward edge. Declared grid, no search. Pure stdlib (no numpy on this box).
#
# Edge (task + PRE_REGISTRATION.md §3.1): the 1 SOL flip at fill position 1, sim["1"]["1"].flip,
#   per-mint means first, then the mean across mints.
# Scope (DAY5_EXECUTION_PLAN.md §B.1, PRE_REGISTRATION.md §4.1/§4.2): pump_curve, SOL-quoted,
#   holder-reward rows excluded; lane C rows whose creator is the zero key excluded (§4.2).
# T = median slot over IN-SCOPE rows only (DAY5 trap #2).
# SE: delete-one-mint-block jackknife (mints hashed into NBLK blocks) so coins shared between
#   entities are respected, for both the mean forward edge and the pre/post correlation.
#   Blocks are consumed ONE AT A TIME: holding all of them at once exhausts this box's RAM.
import array, json, math, os, sys, collections

D = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(D, 'compact.tsv')
ZERO_KEY = '11111111111111111111111111111111'
MINT_GRID = [1, 3, 5, 10, 20, 30, 50, 100]
DAY_GRID = [1, 2, 3, 4, 5]
TRIG_GRID = [1, 5, 10, 25, 50, 100, 200]
NBLK = 20
FLOOR = 30
EXCL_AGE0 = os.environ.get('EXCL_AGE0') == '1'
TAG = os.environ.get('TAG', 'primary')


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
        log('ABORT: MemAvailable %d MB' % m); sys.exit(3)
    return m


def load(excl_age0):
    lane = bytearray(); ent = array.array('i'); mint = array.array('i')
    slot = array.array('q'); flip = array.array('d'); tsa = array.array('q')
    ent_map = {}; mint_map = {}; seen = set(); cnt = collections.Counter()
    with open(SRC) as fh:
        for line in fh:
            p = line.rstrip('\n').split('\t')
            if len(p) != 11:
                cnt['bad_field_count'] += 1; continue
            ln, s, ts, m, u, cr, fl, q, age, txi, qis = p
            k = hash((ln, m, s, u, txi))
            if k in seen:
                cnt['dup_row'] += 1; continue
            seen.add(k); cnt['rows'] += 1
            if ln == 'W':
                key = u
                if not key or key == 'None':
                    cnt['drop_W_no_lead'] += 1; continue
                if excl_age0 and age == '0':
                    cnt['drop_W_age0'] += 1; continue
            else:
                key = cr
                if not key or key == 'None' or key == ZERO_KEY:
                    cnt['drop_C_zero_creator'] += 1; continue
            ek = ln + ':' + key
            ei = ent_map.get(ek)
            if ei is None:
                ei = len(ent_map); ent_map[ek] = ei
            mi = mint_map.get(m)
            if mi is None:
                mi = len(mint_map); mint_map[m] = mi
            lane.append(0 if ln == 'W' else 1)
            ent.append(ei); mint.append(mi); slot.append(int(s))
            flip.append(float(fl)); tsa.append(int(ts))
            cnt['kept'] += 1; cnt['kept_' + ln] += 1
            if (cnt['rows'] & 65535) == 0:
                guard()
    del seen
    return lane, ent, mint, slot, flip, tsa, ent_map, mint_map, cnt


def median(xs):
    ys = sorted(xs); n = len(ys)
    if not n:
        return None
    return ys[n // 2] if n % 2 else (ys[n // 2 - 1] + ys[n // 2]) / 2.0


def fit_slot_to_ts(slot, tsa):
    n = 0; sx = sy = sxx = sxy = 0.0
    for s, t in zip(slot, tsa):
        if t > 0:
            n += 1; x = float(s); y = float(t)
            sx += x; sy += y; sxx += x * x; sxy += x * y
    if n < 100:
        return None, None, 0, None
    den = n * sxx - sx * sx
    if den == 0:
        return None, None, 0, None
    b = (n * sxy - sx * sy) / den
    a = (sy - b * sx) / n
    se = sum((t - (a + b * s)) ** 2 for s, t in zip(slot, tsa) if t > 0)
    return a, b, n, math.sqrt(se / n)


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


def spearman(x, y):
    if len(x) < 3:
        return None
    return pearson(rankdata(x), rankdata(y))


def entity_edges(c_ent, c_mint, c_half, c_mean, drop_block=None, blk=None):
    pre_s = collections.defaultdict(float); pre_n = collections.Counter()
    post_s = collections.defaultdict(float); post_n = collections.Counter()
    for i in range(len(c_ent)):
        if drop_block is not None and blk[c_mint[i]] == drop_block:
            continue
        e = c_ent[i]
        if c_half[i] == 0:
            pre_s[e] += c_mean[i]; pre_n[e] += 1
        else:
            post_s[e] += c_mean[i]; post_n[e] += 1
    return pre_s, pre_n, post_s, post_n


def stats_for(qual, pre_s, pre_n, post_s, post_n, want_spearman=False):
    xs = []; ys = []
    for e in qual:
        if post_n.get(e, 0) < 1 or pre_n.get(e, 0) < 1:
            continue
        xs.append(pre_s[e] / pre_n[e]); ys.append(post_s[e] / post_n[e])
    if not ys:
        return None
    r = {'n': len(ys), 'mean_fwd': sum(ys) / len(ys), 'pearson': pearson(xs, ys)}
    if want_spearman:
        r['spearman'] = spearman(xs, ys)
    return r


def jack_se(vals):
    v = [x for x in vals if x is not None]
    B = len(v)
    if B < 3:
        return None
    mb = sum(v) / B
    return math.sqrt((B - 1.0) / B * sum((x - mb) ** 2 for x in v))


def main():
    log('loading', SRC, 'tag', TAG, 'excl_age0', EXCL_AGE0, 'mem', guard(), 'MB')
    lane, ent, mint, slot, flip, tsa, ent_map, mint_map, cnt = load(EXCL_AGE0)
    log('rows', cnt['kept'], 'entities', len(ent_map), 'mints', len(mint_map), 'mem', guard())

    T = int(median(slot))
    per_lane_T = {}
    for lv, ln in ((0, 'W'), (1, 'C')):
        ss = [slot[i] for i in range(len(slot)) if lane[i] == lv]
        per_lane_T[ln] = int(median(ss)) if ss else None
    a, b, nts, resid = fit_slot_to_ts(slot, tsa)
    log('T', T, 'per-lane', per_lane_T, 'b', b, 'resid_s', resid)
    day_of = (lambda s: int((a + b * s) // 86400)) if a is not None else (lambda s: None)

    out = {'tag': TAG,
           'scope': {'venue': 'pump_curve (a row with no venue key IS pump_curve, SPEC.md:204)',
                     'sol_quoted': True, 'holder_reward': 'excluded',
                     'edge': 'sim["1"]["1"].flip (1 SOL, position 1), per-mint means first',
                     'excl_age0': EXCL_AGE0,
                     'T_slot': T, 'T_note': 'median slot over IN-SCOPE rows only',
                     'per_lane_median_slot': per_lane_T,
                     'slot_to_ts': {'a': a, 'b': b, 'n_rows_with_ts': nts, 'resid_rms_s': resid},
                     'counts': dict(cnt), 'n_entities': len(ent_map), 'n_mints': len(mint_map),
                     'n_blocks': NBLK, 'floor': FLOOR},
           'lanes': {}}
    blk = array.array('i', [(h * 2654435761) % NBLK for h in range(len(mint_map))])

    for lv, ln in ((0, 'W'), (1, 'C')):
        idx = [i for i in range(len(ent)) if lane[i] == lv]
        if not idx:
            continue
        sub_ent = array.array('i', (ent[i] for i in idx))
        sub_mint = array.array('i', (mint[i] for i in idx))
        sub_slot = array.array('q', (slot[i] for i in idx))
        sub_flip = array.array('d', (flip[i] for i in idx))
        del idx
        log('lane', ln, 'rows', len(sub_ent), 'mem', guard())

        acc = {}; at_T = 0
        for i in range(len(sub_ent)):
            s = sub_slot[i]
            if s == T:
                at_T += 1; continue
            k = (sub_ent[i], sub_mint[i], 0 if s < T else 1)
            c = acc.get(k)
            if c is None:
                acc[k] = [sub_flip[i], 1]
            else:
                c[0] += sub_flip[i]; c[1] += 1
        c_ent = array.array('i'); c_mint = array.array('i')
        c_half = bytearray(); c_mean = array.array('d')
        for (e, m, h), (ssum, nn) in acc.items():
            c_ent.append(e); c_mint.append(m); c_half.append(h); c_mean.append(ssum / nn)
        del acc
        log('lane', ln, 'cells', len(c_ent), 'rows_at_T', at_T, 'mem', guard())

        pre_mints = collections.Counter(); post_mints = collections.Counter()
        pre_trig = collections.Counter(); post_trig = collections.Counter()
        pre_days = collections.defaultdict(set); pre_rows = collections.defaultdict(list)
        for i in range(len(sub_ent)):
            s = sub_slot[i]
            if s == T:
                continue
            e = sub_ent[i]
            if s < T:
                pre_trig[e] += 1
                d = day_of(s)
                if d is not None:
                    pre_days[e].add(d)
                pre_rows[e].append((s, sub_mint[i], sub_flip[i]))
            else:
                post_trig[e] += 1
        for i in range(len(c_ent)):
            (pre_mints if c_half[i] == 0 else post_mints)[c_ent[i]] += 1

        def edge_of(rr):
            acc2 = {}
            for (_s, mm, ff) in rr:
                c = acc2.get(mm)
                if c is None:
                    acc2[mm] = [ff, 1]
                else:
                    c[0] += ff; c[1] += 1
            if not acc2:
                return None
            return sum(v[0] / v[1] for v in acc2.values()) / len(acc2)

        consistent = {}
        for e, rows in pre_rows.items():
            if len(rows) < 2:
                continue
            rows.sort()
            h = (len(rows) + 1) // 2
            e1 = edge_of(rows[:h]); e2 = edge_of(rows[h:])
            if e1 is not None and e2 is not None:
                consistent[e] = (e1 > 0 and e2 > 0)
        del pre_rows
        guard()

        # qualifying sets, fixed on the FULL sample so the jackknife varies only the data
        quals = {}
        for d in MINT_GRID:
            quals[('mints', d)] = [e for e in pre_mints
                                   if pre_mints[e] >= d and post_mints.get(e, 0) >= 1]
        for d in DAY_GRID:
            quals[('days', d)] = [e for e in pre_mints
                                  if len(pre_days.get(e, ())) >= d and post_mints.get(e, 0) >= 1]
        for d in TRIG_GRID:
            quals[('triggers', d)] = [e for e in pre_mints
                                      if pre_trig.get(e, 0) >= d and post_mints.get(e, 0) >= 1]
        for d in (5, 10):
            for fv in (True, False):
                quals[('cons%d' % d, fv)] = [
                    e for e in pre_mints if pre_mints[e] >= d and post_mints.get(e, 0) >= 1
                    and consistent.get(e) is fv]

        pre_s, pre_n, post_s, post_n = entity_edges(c_ent, c_mint, c_half, c_mean)
        full = {k: stats_for(q, pre_s, pre_n, post_s, post_n, True) for k, q in quals.items()}
        jm = {k: [] for k in quals}; jp = {k: [] for k in quals}
        for bnum in range(NBLK):
            ps, pn, qs, qn = entity_edges(c_ent, c_mint, c_half, c_mean, bnum, blk)
            for k, q in quals.items():
                st = stats_for(q, ps, pn, qs, qn)
                jm[k].append(None if st is None else st['mean_fwd'])
                jp[k].append(None if st is None else st['pearson'])
            del ps, pn, qs, qn
            if bnum % 5 == 0:
                log('  lane', ln, 'block', bnum, 'mem', guard())

        qual_cache = {}

        def clusters_for(k):
            if k not in qual_cache:
                qs_set = set(quals[k])
                qual_cache[k] = len({c_mint[i] for i in range(len(c_ent))
                                     if c_half[i] == 1 and c_ent[i] in qs_set})
            return qual_cache[k]

        def row_for(k, dlabel):
            f = full[k]
            if f is None:
                return {'depth': dlabel, 'n_entities': 0}
            q = quals[k]
            conc = disc = 0
            for e in q:
                if post_n.get(e, 0) < 1 or pre_n.get(e, 0) < 1:
                    continue
                x = pre_s[e] / pre_n[e]; y = post_s[e] / post_n[e]
                if x == 0 or y == 0:
                    continue
                if (x > 0) == (y > 0):
                    conc += 1
                else:
                    disc += 1
            cl = clusters_for(k)
            return {'depth': dlabel, 'n_entities': f['n'],
                    'obs_post_rows': sum(post_trig[e] for e in q), 'post_mint_clusters': cl,
                    'mean_fwd': f['mean_fwd'], 'mean_fwd_se': jack_se(jm[k]),
                    'pearson': f['pearson'], 'pearson_se': jack_se(jp[k]),
                    'spearman': f.get('spearman'),
                    'sign_concordant': conc, 'sign_discordant': disc,
                    'provisional': f['n'] < FLOOR or cl < FLOOR}

        lane_out = {'n_rows': len(sub_ent), 'rows_at_T': at_T,
                    'n_entities': len(set(pre_mints) | set(post_mints)),
                    'by_mints': [row_for(('mints', d), d) for d in MINT_GRID],
                    'by_days': [row_for(('days', d), d) for d in DAY_GRID],
                    'by_triggers': [row_for(('triggers', d), d) for d in TRIG_GRID],
                    'consistency': [dict(row_for(('cons%d' % d, fv), d),
                                         group=('positive both pre-halves' if fv else 'not positive both'))
                                    for d in (5, 10) for fv in (True, False)]}
        dv = sorted(pre_mints.values()); dd = sorted(len(v) for v in pre_days.values())
        lane_out['pre_depth_dist'] = {
            'n_with_pre': len(dv), 'p50': dv[len(dv) // 2] if dv else None,
            'p90': dv[int(len(dv) * 0.9)] if dv else None, 'max': dv[-1] if dv else None,
            'n_ge': {str(d): sum(1 for v in dv if v >= d) for d in MINT_GRID}}
        lane_out['pre_days_dist'] = {
            'p50': dd[len(dd) // 2] if dd else None, 'max': dd[-1] if dd else None,
            'n_ge': {str(d): sum(1 for v in dd if v >= d) for d in DAY_GRID}}
        out['lanes'][ln] = lane_out
        log('lane', ln, 'done mem', guard())
        del c_ent, c_mint, c_half, c_mean, pre_s, pre_n, post_s, post_n, jm, jp, quals, full

    with open(os.path.join(D, 'depth_result_%s.json' % TAG), 'w') as fh:
        json.dump(out, fh, indent=1, default=str)
    log('WROTE depth_result_%s.json' % TAG)


if __name__ == '__main__':
    main()
