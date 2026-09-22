import json, os, sys

D = os.path.dirname(os.path.abspath(__file__))
tag = sys.argv[1] if len(sys.argv) > 1 else 'primary'
r = json.load(open(os.path.join(D, 'depth_result_%s.json' % tag)))
sc = r['scope']


def f(x, nd=4):
    return '  -   ' if x is None else ('%+.*f' % (nd, x))


def se(x, nd=4):
    return '  -   ' if x is None else ('%.*f' % (nd, x))


print('SCOPE: %s | SOL-quoted | holder-reward %s | edge = %s' % (sc['venue'], sc['holder_reward'], sc['edge']))
print('T (median slot, IN-SCOPE rows only) = %s ; per-lane medians %s' % (sc['T_slot'], sc['per_lane_median_slot']))
st = sc['slot_to_ts']
print('slot->time fit: %.6f s/slot from %s rows carrying ts, residual RMS %.1f s'
      % (st['b'] if st['b'] else 0, st['n_rows_with_ts'], st['resid_rms_s'] or 0))
print('rows kept %s (W %s, C %s); duplicates dropped %s; entities %s; mints %s; jackknife blocks %s'
      % (sc['counts'].get('kept'), sc['counts'].get('kept_W'), sc['counts'].get('kept_C'),
         sc['counts'].get('dup_row', 0), sc['n_entities'], sc['n_mints'], sc['n_blocks']))
print('lane C zero-key creator rows dropped: %s' % sc['counts'].get('drop_C_zero_creator', 0))

HDR = ('depth  qualify   post_rows  post_mints   mean_fwd_edge      pearson(pre,post)   '
       'spearman  sign conc/disc  flag')


def table(rows, title):
    print('\n' + title)
    print(HDR)
    print('-' * len(HDR))
    for x in rows:
        if not x.get('n_entities'):
            print('%-6s %-9s EMPTY' % (x['depth'], 0)); continue
        print('%-6s %-9s %-10s %-12s %s +- %s   %s +- %s  %s   %5d/%-5d  %s'
              % (x['depth'], x['n_entities'], x['obs_post_rows'], x['post_mint_clusters'],
                 f(x['mean_fwd']), se(x['mean_fwd_se']),
                 f(x['pearson'], 3), se(x['pearson_se'], 3), f(x.get('spearman'), 3),
                 x['sign_concordant'], x['sign_discordant'],
                 'PROVISIONAL' if x['provisional'] else ''))


for ln in ('W', 'C'):
    L = r['lanes'].get(ln)
    if not L:
        continue
    name = 'LANE W (wallets, by lead_u)' if ln == 'W' else 'LANE C (creators, by creator)'
    print('\n\n' + '=' * 100)
    print('%s  rows %s  entities %s  rows at s==T dropped %s'
          % (name, L['n_rows'], L['n_entities'], L['rows_at_T']))
    d = L['pre_depth_dist']
    print('pre-T depth: entities with any pre-T row %s; p50 %s mints, p90 %s, max %s'
          % (d['n_with_pre'], d['p50'], d['p90'], d['max']))
    print('  entities at each mint floor: %s' % d['n_ge'])
    dd = L['pre_days_dist']
    print('pre-T active days: p50 %s, max %s; at each day floor: %s' % (dd['p50'], dd['max'], dd['n_ge']))
    table(L['by_mints'], 'A. DEPTH = distinct pre-T mints')
    table(L['by_days'], 'B. DEPTH = distinct pre-T active days')
    table(L['by_triggers'], 'C. DEPTH = pre-T trigger count')
    print('\nD. CONSISTENCY (positive in both halves of its own pre-T history)')
    print(HDR)
    print('-' * len(HDR))
    for x in L['consistency']:
        if not x.get('n_entities'):
            print('%-6s %s EMPTY' % (x['depth'], x.get('group'))); continue
        print('%-6s %-9s %-10s %-12s %s +- %s   %s              %s   %5d/%-5d  %s  [%s]'
              % ('>=%s' % x['depth'], x['n_entities'], x['obs_post_rows'], x['post_mint_clusters'],
                 f(x['mean_fwd']), se(x['mean_fwd_se']), f(x['pearson'], 3), f(x.get('spearman'), 3),
                 x['sign_concordant'], x['sign_discordant'],
                 'PROVISIONAL' if x['provisional'] else '', x.get('group')))
