#!/usr/bin/env python3
"""The paper arms of one run, set beside each other and beside the engine's own exit (review batch 9, 2026-10-04).
Read-only; stdlib only; streams the jsonl files (a paper line is read, reduced to its arms' figures, and dropped).

Usage:  arms_report.py <run_out_dir> [--width 1.0] [--json] [--selftest]

Inputs (all written by the bot):
  paper_positions_<stamp>.jsonl   one line per paper position, four kinds (`ev`):
      paper_position      an acted trigger on the STUDY's fill (right behind the lead's buy, `fill_position` 0), 1 and 3 SOL
      paper_live_fill     the same arm set on OUR OWN landed buy (live runs): the real size and entry, `position_id`
      paper_late_default  a default-size paper copy of a trigger the detector refused (end-of-slot fill)
      paper_age_out       (review batch 10) the acted trigger's position on a lane-W trigger the bot SKIPPED only for
                          the coin's age - unknown, or older than the engine's window; `age_slots`, `skip`.  Tabled
                          apart, by age bucket (301-3000 slots, over 3,000, unknown) and by the lead's third
  decisions_<stamp>.jsonl         the lead's contention third (`contention_tercile`) when the follow list carried it
  live_<stamp>.jsonl              buy_landed / sell_landed: what the live exit realised on each position

What it prints, per population and split (all leads; lane W / lane C; the lead's third high / mid / low / none):
  per arm   n positions, mean per SOL +/- a coin-clustered standard error (CR1, studylib.cr1_mean), the share of
            positions that made money, the same mean on the study's timing, the share censored at the horizon,
            and the PAIRED difference against the engine's own exit for that position (the row's `base_arm` with
            protect on: the flip on lane W, the five-slot hold on lane C) with its clustered SE and how many
            positions differ;
  tie set   the arms whose paired difference to the best mean is within `--width` (default 1) clustered SEs —
            the arms the data cannot tell from the best — and, under it, the same at the study's 2 SE.  NEVER a
            bare winner: an arm alone in its tie set is printed with the count it rests on, and one SE is a low bar.
  live      for a live run, the arms on our own fills beside what the live exit REALISED on the same positions:
            each arm before landing costs against the realised curve result (sale net of pump's fee minus the size),
            paired, and the realised result after the real landing costs (the hot key's balance change, both legs).

Per-SOL figures are the row's own (`pnl_live / size`): the study's arithmetic, its 1.25 % pump fee each side, and its
landing costs — 0.0011 SOL on the buy, 0.001005 SOL on EVERY sale, so a six-chunk ladder pays six.  "before landing
costs" leaves those out.  Rows a broken slot voided or a stream gap touched are counted and left out, as the bot's
own tables leave them out.  A row written before the target's arms existed simply has fewer arms: an arm is tabled on
the rows that carry it, and only arms present on EVERY row of a cell enter its tie set.
"""
import collections, glob, json, math, os, sys, tempfile

THIRDS = ('high', 'mid', 'low')
STUDY_WIDTH = 2.0     # the study's own tie sets: within 2 clustered SEs of the leader (studylib.tie_set)
KIND_TITLE = {
    'paper_position': "every acted trigger, on the study's fill (paper: right behind the lead's buy, fill_position 0)",
    'paper_live_fill': 'our own landed buys (live): the arm set on the real fill',
    'paper_late_default': 'late-default paper copies (triggers the detector refused; end-of-slot fill) - never part of the tables above',
    'paper_age_out': "copies of lane-W triggers the bot skipped ONLY for the coin's age (paper: the acted trigger's fill, right behind the lead's buy) - "
                     'a population the engine does not act on, never part of the tables above',
}
# review batch 10 (2026-10-04): the age buckets of study 22 addendum I, and the figures its table gives for them — the flip at
# position 1, 1 SOL, per SOL, +/- a coin-clustered SE, and the triggers it rests on
# (research/docs/study_final/results/22_edge_only_selection/RESULT_addenda_F_to_I.md, section I)
AGE_BUCKETS = (('301-3000', 'coin age 301-3000 slots'), ('over_3000', 'coin age over 3,000 slots'), ('unknown', 'coin age unknown (created before the run saw it)'))
ARCHIVE_FLIP = {'inside': (0.108, 0.002, 23541), '301-3000': (0.090, 0.003, 6656), 'unknown': (0.087, 0.003, 8691), 'over_3000': (0.043, 0.013, 642)}
AGE_OUT_SENTENCE = ('The figure to read against the archive is the flip at position 1: +0.090 ± 0.003 per SOL at coin age 301-3000 and +0.087 ± 0.003 at '
                    "unknown age, against +0.108 inside the window (study 22 addendum I); the engine's window is widened only by a decision taken after these rows.")


# ---------------------------------------------------------------- statistics (studylib.py:27-43, 75-84)
def cr1(x, g):
    """Mean of x and its CR1 standard error clustered on g; SE is None with fewer than two clusters."""
    n = len(x)
    if n == 0:
        return None, None, 0, 0
    m = sum(x) / n
    sums = collections.defaultdict(float)
    for xi, gi in zip(x, g):
        sums[gi] += xi - m
    G = len(sums)
    if G < 2 or n < 2:
        return m, None, n, G
    v = sum(u * u for u in sums.values()) / (n * n) * (G / (G - 1.0))
    return m, math.sqrt(v), n, G


def paired(a, b, g):
    d = [x - y for x, y in zip(a, b)]
    m, se, n, G = cr1(d, g)
    return {'mean': m, 'se': se, 'n': n, 'coins': G, 'differ': sum(1 for x in d if x != 0.0)}


# ---------------------------------------------------------------- reading
def stream(path):
    with open(path) as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                yield json.loads(line)
            except ValueError:
                continue                      # a torn last line of a run that was killed


def arm_label(a):
    return a['id'] + ('+protect' if a.get('protect') else '')


def reduce_row(r):
    """One paper line -> what the tables need (the vectors are dropped here)."""
    size_sol = r['size_lamports'] / 1e9
    arms = {}
    for a in r.get('arms') or []:
        sold = sum(s['sol_live'] for s in a['sales'] if not s.get('unpriced'))
        arms[arm_label(a)] = {
            'live': a['pnl_live'] / size_sol,
            'replay': a['pnl_replay'] / size_sol,
            'gross': (sold - size_sol) / size_sol,           # before landing costs: what the curve paid, net of pump's fee, minus the size
            'censored': bool(a.get('censored')),
            'n_def': a.get('n_def', 0),
            'unpriced': a.get('unpriced', 0),
        }
    return {
        'ev': r.get('ev', 'paper_position'),
        'key': (r['lane'], r['mint'], r['slot'], r['lead'], r['lead_txi']),
        'lane': r['lane'], 'mint': r['mint'], 'size_lamports': r['size_lamports'],
        'base': (r.get('base_arm') or '') + '+protect',
        'void': bool(r.get('broken')) or not arms,
        'gap': bool(r.get('censored')),
        'position_id': r.get('position_id'),
        'fill_position': r.get('fill_position'),
        'age_slots': r.get('age_slots'),
        'skip': r.get('skip'),
        'arms': arms,
    }


def age_bucket(r):
    """The addendum's bucket of an age-out copy: unknown age, older than the window up to 3,000 slots, older still."""
    a = r.get('age_slots')
    if r.get('skip') == 'age_unknown' or not isinstance(a, (int, float)):
        return 'unknown'
    return '301-3000' if a <= 3000 else 'over_3000'


def load(run):
    rows, thirds, buys, sells, files = [], {}, {}, {}, {}
    for p in sorted(glob.glob(os.path.join(run, 'paper_positions_*.jsonl'))):
        n = 0
        for r in stream(p):
            if 'arms' not in r or 'size_lamports' not in r:
                continue
            rows.append(reduce_row(r))
            n += 1
        files[os.path.basename(p)] = n
    for p in sorted(glob.glob(os.path.join(run, 'decisions_*.jsonl'))):
        n = 0
        for d in stream(p):
            n += 1
            t = d.get('contention_tercile')
            if t in THIRDS and 'mint' in d:
                thirds[(d.get('lane'), d['mint'], d.get('slot'), d.get('lead'), d.get('lead_txi'))] = t
        files[os.path.basename(p)] = n
    for p in sorted(glob.glob(os.path.join(run, 'live_*.jsonl'))):
        n = 0
        for e in stream(p):
            n += 1
            if e.get('event') == 'buy_landed':
                buys[e['position_id']] = e
            elif e.get('event') == 'sell_landed':
                sells[e['position_id']] = e
        files[os.path.basename(p)] = n
    for r in rows:
        r['third'] = thirds.get(r['key'])
        if r['ev'] == 'paper_live_fill':
            b, s = buys.get(r['position_id']), sells.get(r['position_id'])
            if r['third'] is None and b and b.get('contention_tercile') in THIRDS:
                r['third'] = b['contention_tercile']
            if s and s.get('sol_in'):
                r['realised_gross'] = s['pnl_sol'] / (s['sol_in'] / 1e9)
                if b is not None:
                    r['realised_net'] = (b.get('hot_delta_lamports', 0) + s.get('hot_delta_lamports', 0)) / s['sol_in']
                r['realised_reason'] = s.get('reason')
    return rows, files


# ---------------------------------------------------------------- one cell
def cell(rows, width, live):
    """The table of one population: `rows` are usable (not void, not gap-touched)."""
    out = {'positions': len(rows), 'coins': len({r['mint'] for r in rows}), 'arms': {}, 'order': []}
    if not rows:
        return out
    order = []
    for r in rows:
        for a in r['arms']:
            if a not in order:
                order.append(a)
    out['order'] = order
    in_every_row = [a for a in order if all(a in r['arms'] for r in rows)]
    for a in order:
        have = [r for r in rows if a in r['arms']]
        g = [r['mint'] for r in have]
        x = [r['arms'][a]['live'] for r in have]
        m, se, n, G = cr1(x, g)
        d = {'n': n, 'coins': G, 'mean': m, 'se': se, 'win': sum(1 for v in x if v > 0) / n,
             'mean_study_timing': sum(r['arms'][a]['replay'] for r in have) / n,
             'mean_before_landing_costs': sum(r['arms'][a]['gross'] for r in have) / n,
             'censored': sum(1 for r in have if r['arms'][a]['censored']) / n,
             'defers': sum(1 for r in have if r['arms'][a]['n_def'] > 0) / n,
             'unpriced': sum(1 for r in have if r['arms'][a]['unpriced']),
             'in_every_row': a in in_every_row}
        based = [r for r in have if r['base'] in r['arms']]
        if based:
            d['vs_own_exit'] = paired([r['arms'][a]['live'] for r in based], [r['arms'][r['base']]['live'] for r in based], [r['mint'] for r in based])
        if live:
            closed = [r for r in have if 'realised_gross' in r]
            if closed:
                d['vs_realised'] = paired([r['arms'][a]['gross'] for r in closed], [r['realised_gross'] for r in closed], [r['mint'] for r in closed])
        out['arms'][a] = d
    # the tie set: the arms the data cannot tell from the best mean, among the arms every row carries
    if in_every_row:
        g = [r['mint'] for r in rows]
        vals = {a: [r['arms'][a]['live'] for r in rows] for a in in_every_row}
        best = max(in_every_row, key=lambda a: out['arms'][a]['mean'])
        ties, ties_2se = [], []
        for a in in_every_row:
            p = paired(vals[best], vals[a], g)
            tied = a == best or p['se'] is None or p['mean'] <= width * p['se']
            out['arms'][a]['to_best'] = {'diff': p['mean'], 'se': p['se'], 'tied': tied}
            if tied:
                ties.append(a)
            if a == best or p['se'] is None or p['mean'] <= STUDY_WIDTH * p['se']:
                ties_2se.append(a)
        out['tie_set'] = {'best_mean_arm': best, 'best_mean': out['arms'][best]['mean'], 'members': ties, 'of': len(in_every_row),
                          'width_se': width, 'separable': out['coins'] >= 2, 'members_at_2_se': ties_2se}
    if live:
        closed = [r for r in rows if 'realised_gross' in r]
        out['realised'] = {'positions': len(rows), 'sale_landed': len(closed)}
        if closed:
            g = [r['mint'] for r in closed]
            m, se, n, G = cr1([r['realised_gross'] for r in closed], g)
            out['realised']['gross'] = {'mean': m, 'se': se, 'n': n, 'coins': G, 'win': sum(1 for r in closed if r['realised_gross'] > 0) / n}
            net = [r for r in closed if 'realised_net' in r]
            if net:
                m, se, n, G = cr1([r['realised_net'] for r in net], [r['mint'] for r in net])
                out['realised']['after_real_landing_costs'] = {'mean': m, 'se': se, 'n': n, 'coins': G}
            out['realised']['by_reason'] = dict(collections.Counter(r.get('realised_reason') or '?' for r in closed))
    return out


def splits(rows):
    """(title, rows) for every lead, each lane, and each third of the lead (lane W; a creator carries no third)."""
    yield 'all leads', rows
    for lane in ('W', 'C'):
        sub = [r for r in rows if r['lane'] == lane]
        if sub and len(sub) != len(rows):
            yield f'lane {lane}', sub
    w = [r for r in rows if r['lane'] == 'W']
    if any(r['third'] for r in w):
        for t in THIRDS:
            sub = [r for r in w if r['third'] == t]
            if sub:
                yield f"lane W, leads of the {'most-contested' if t == 'high' else 'middle' if t == 'mid' else 'least-contested'} third", sub
        sub = [r for r in w if r['third'] is None]
        if sub:
            yield 'lane W, leads with no third on their decision row', sub


def age_out_splits(rows):
    """(title, rows) for the age-out copies: all of them, each age bucket, and each third of the lead when a row has one."""
    yield 'all age-out copies', rows
    for key, title in AGE_BUCKETS:
        sub = [r for r in rows if age_bucket(r) == key]
        if sub:
            yield title, sub
    if any(r['third'] for r in rows):
        for t in THIRDS:
            sub = [r for r in rows if r['third'] == t]
            if sub:
                yield f"leads of the {'most-contested' if t == 'high' else 'middle' if t == 'mid' else 'least-contested'} third (every age bucket)", sub
        sub = [r for r in rows if r['third'] is None]
        if sub:
            yield 'leads with no third on their decision row (every age bucket)', sub


def flip_of(rows):
    """The plain flip on `rows` (the arm the archive's figure is): mean per SOL, clustered SE, positions, coins; None without it."""
    have = [r for r in rows if 'flip' in r['arms']]
    if not have:
        return None
    m, se, n, G = cr1([r['arms']['flip']['live'] for r in have], [r['mint'] for r in have])
    return {'mean': m, 'se': se, 'n': n, 'coins': G}


def analyse(run, width=1.0):
    rows, files = load(run)
    out = {'run': run, 'files': files, 'width_se': width, 'populations': []}
    counts = collections.Counter(r['ev'] for r in rows)
    out['rows'] = dict(counts)
    for ev in ('paper_position', 'paper_live_fill', 'paper_late_default', 'paper_age_out'):
        of_kind = [r for r in rows if r['ev'] == ev]
        if not of_kind:
            continue
        sizes = sorted({r['size_lamports'] for r in of_kind}) if ev in ('paper_position', 'paper_age_out') else [None]
        for size in sizes:
            pop = [r for r in of_kind if size is None or r['size_lamports'] == size]
            usable = [r for r in pop if not r['void'] and not r['gap']]
            entry = {'kind': ev, 'title': KIND_TITLE[ev] + (f', {size / 1e9:g} SOL' if size else ''), 'rows': len(pop),
                     'void_by_a_broken_slot': sum(1 for r in pop if r['void']), 'touched_by_a_gap': sum(1 for r in pop if r['gap'] and not r['void']),
                     'cells': []}
            for title, sub in (age_out_splits(usable) if ev == 'paper_age_out' else splits(usable)):
                c = cell(sub, width, ev == 'paper_live_fill')
                c['split'] = title
                entry['cells'].append(c)
            if ev == 'paper_age_out':
                # the flip per age bucket beside the archive's figure for it, and beside the flip of THIS run's acted
                # lane-W triggers at the same size (inside the window, the same fill) - the like-for-like comparison
                entry['by_skip'] = dict(collections.Counter(r.get('skip') or 'unknown' for r in pop))
                entry['flip_by_age'] = [{'bucket': key, 'title': title, 'here': flip_of([r for r in usable if age_bucket(r) == key]),
                                         'archive': dict(zip(('mean', 'se', 'triggers'), ARCHIVE_FLIP[key]))} for key, title in AGE_BUCKETS]
                inside = [r for r in rows if r['ev'] == 'paper_position' and r['lane'] == 'W' and r['size_lamports'] == size and not r['void'] and not r['gap']]
                entry['flip_inside_the_window'] = {'here': flip_of(inside), 'archive': dict(zip(('mean', 'se', 'triggers'), ARCHIVE_FLIP['inside']))}
                entry['sentence'] = AGE_OUT_SENTENCE
            out['populations'].append(entry)
    return out


# ---------------------------------------------------------------- printing
def pm(m, se, digits=4):
    if m is None:
        return 'n/a'
    return f'{m:+.{digits}f} ± ' + (f'{se:.{digits}f}' if se is not None else 'n/a (one coin)')


def print_cell(c, live):
    print(f"\n### {c['split']} — {c['positions']} positions, {c['coins']} coins")
    if not c['positions']:
        return
    ts = c.get('tie_set')
    if ts:
        if not ts['separable']:
            print(f"tie set: EVERY arm ({ts['of']}) — one coin gives no standard error, so nothing can be told apart on {c['positions']} positions")
        elif len(ts['members']) == 1:
            print(f"tie set (within {ts['width_se']:g} SE of the best mean): {ts['members'][0]} ALONE — every other arm is more than {ts['width_se']:g} clustered SE below it "
                  f"on {c['positions']} positions / {c['coins']} coins.  That is a low bar (the study's tie sets used 2 SE): read the paired column and the count before calling it")
        else:
            print(f"tie set (within {ts['width_se']:g} SE of the best mean, paired by position, clustered by coin): {', '.join(ts['members'])}")
            print(f"  {len(ts['members'])} of {ts['of']} arms cannot be told from the best mean ({ts['best_mean']:+.4f}, {ts['best_mean_arm']}) on {c['positions']} positions / {c['coins']} coins — none of them is a winner")
        if ts['separable'] and ts['width_se'] != STUDY_WIDTH:
            m = ts['members_at_2_se']
            print(f"  at the study's bar (2 SE): {len(m)} of {ts['of']} — " + (', '.join(m) if len(m) < ts['of'] else 'every arm'))
    left_out = [a for a in c['order'] if not c['arms'][a]['in_every_row']]
    if left_out:
        print(f"  not on every row, so outside the tie set (older rows carry fewer arms): {', '.join(left_out)}")
    if live and 'realised' in c:
        r = c['realised']
        line = f"the live exit on these positions: sale landed on {r['sale_landed']} of {r['positions']}"
        if 'gross' in r:
            line += f"; realised before landing costs {pm(r['gross']['mean'], r['gross']['se'])} per SOL (n {r['gross']['n']}, coins {r['gross']['coins']}, win {r['gross']['win']:.2f})"
        if 'after_real_landing_costs' in r:
            a = r['after_real_landing_costs']
            line += f"; after the REAL landing costs {pm(a['mean'], a['se'])} (n {a['n']})"
        if r.get('by_reason'):
            line += f"; sold for: {r['by_reason']}"
        print(line)
    head = '| arm | n | mean/SOL ± SE | win | study timing | before landing costs | vs the engine\'s own exit ± SE (differ) |'
    rule = '|---|---|---|---|---|---|---|'
    if live:
        head += ' vs realised, before costs ± SE (n) |'
        rule += '---|'
    print(head + ' censored | holds | tie |')
    print(rule + '---|---|---|')
    for a in c['order']:
        d = c['arms'][a]
        v = d.get('vs_own_exit')
        vs = f"{pm(v['mean'], v['se'])} ({v['differ']})" if v else ''
        row = f"| {a} | {d['n']} | {pm(d['mean'], d['se'])} | {d['win']:.2f} | {d['mean_study_timing']:+.4f} | {d['mean_before_landing_costs']:+.4f} | {vs} |"
        if live:
            r = d.get('vs_realised')
            row += f" {pm(r['mean'], r['se'])} ({r['n']}) |" if r else ' |'
        tie = '' if 'to_best' not in d else ('tied' if d['to_best']['tied'] else '')
        print(row + f" {d['censored']:.2f} | {d['defers']:.2f} | {tie} |")


def print_report(out):
    print(f"# Arms report — {out['run']}")
    print('files: ' + (', '.join(f'{k} ({v} lines)' for k, v in out['files'].items()) or 'none'))
    print('paper rows: ' + (', '.join(f'{k} {v}' for k, v in sorted(out['rows'].items())) or 'none'))
    print("how to read: mean/SOL is each arm's P&L per SOL of position on the bot's own timing, after the study's landing costs (0.0011 SOL on the buy, "
          "0.001005 SOL on every sale); 'study timing' is the same on the study's end-of-slot convention; 'vs the engine's own exit' is the paired "
          "difference against the exit the bot runs for that position (the flip on lane W, the five-slot hold on lane C, protect on); "
          "'censored' = share still held at the last observed slot; 'holds' = share where his conditional hold fired; 'tied' = in the tie set.")
    print("caution: the best mean is picked among the arms on the same positions, so it is biased upward, and at 1 SE an arm truly equal to it "
          "falls outside the tie set about one time in six by chance; the study's own tie sets used 2 SE (printed under each). "
          "Every figure says how many positions and coins it rests on — a tie set on a handful of coins is a count, not a result.")
    if not out['populations']:
        print('\nno paper position in this folder')
    for i, pop in enumerate(out['populations'], 1):
        print(f"\n## {i}. {pop['title']}")
        print(f"rows {pop['rows']}: left out — void by a broken slot {pop['void_by_a_broken_slot']}, touched by a stream gap {pop['touched_by_a_gap']}")
        if pop['kind'] == 'paper_age_out':
            print_age_out_head(pop)
        for c in pop['cells']:
            print_cell(c, pop['kind'] == 'paper_live_fill')


def print_age_out_head(pop):
    """What the age-out tables are read against (review batch 10): the one sentence, then the flip per age bucket beside the archive."""
    def here(f):
        return 'no usable row' if not f else f"{pm(f['mean'], f['se'])} on {f['n']} positions / {f['coins']} coins"

    def archive(a):
        return f"{a['mean']:+.3f} ± {a['se']:.3f} ({a['triggers']:,} triggers)"
    print(pop['sentence'])
    print("these rows are filled where every acted trigger's paper row is filled - right behind the lead's buy (`fill_position` 0) - while the archive's "
          "position 1 is also behind the lead's side wallets: set the flip here beside the flip of this run's acted lane-W rows (same fill, same size) "
          'before setting either beside the archive.  The age-out copies are opened whatever our own state (caps, nonces, a coin already held).')
    print('by the skip on the decision row: ' + ', '.join(f'{k} {v}' for k, v in sorted(pop['by_skip'].items())))
    print('| coins | the flip here, per SOL ± SE | the archive (flip at position 1, 1 SOL) |')
    print('|---|---|---|')
    inside = pop['flip_inside_the_window']
    print(f"| inside the window (this run's acted lane-W triggers, same size) | {here(inside['here'])} | {archive(inside['archive'])} |")
    for b in pop['flip_by_age']:
        print(f"| {b['title']} | {here(b['here'])} | {archive(b['archive'])} |")


# ---------------------------------------------------------------- self-check
def selftest():
    # 1. the clustered SE against the reference itself (studylib.paired, run 2026-09-19; `paper_tests.rs` pins the same case)
    p = paired([0.10, 0.20, 0.30, -0.10, 0.05], [0.0, 0.05, 0.0, 0.10, 0.05], ['A', 'A', 'B', 'B', 'C'])
    assert abs(p['mean'] - 0.06999999999999999) < 1e-15 and abs(p['se'] - 0.03340658617698014) < 1e-15, p
    assert (p['n'], p['coins'], p['differ']) == (5, 3, 4), p
    assert cr1([0.1, 0.2], ['A', 'A'])[1] is None, 'one coin: no SE, never a wrong one'

    # 2. a synthetic run folder (under the system temp dir, which the caller points at its scratch dir)
    d = tempfile.mkdtemp(prefix='arms_report_selftest_')
    scenarios = [['A study minimum', 0.00211]]

    def arm(i, pnl, protect=False, n_def=0, censored=False, sales=None, size=1.0):
        a = {'id': i, 'protect': protect, 'censored': censored, 'unpriced': 0, 'pnl_replay': pnl, 'pnl_live': pnl,
             'sales': sales or [{'k_decided': 1, 'reason': 'scheduled', 'tokens': 1, 'sol_replay': size + pnl + 0.00211, 'sol_live_first': 0.0, 'sol_live': size + pnl + 0.00211, 'unpriced': False}]}
        if n_def:
            a['n_def'] = n_def
        return a

    def row(ev, lane, mint, slot, base, arms, size=1_000_000_000, **kw):
        r = {'ev': ev, 'lane': lane, 'mint': mint, 'slot': slot, 'lead': 'L' + mint[-1], 'lead_txi': 5, 'creator': 'C', 'class': 'hot', 'engine_class': 'hot',
             'class_ix': 0, 'base_arm': base, 'size_lamports': size, 'fill_position': 0, 'fill_txi': 5, 'vs_fill': 1, 'vt_fill': 1, 's_net': 1, 't_us': 1,
             'p_entry': 1.0, 'last_k': 90, 'complete_k': None, 'broken': False, 'censored': False, 'vs_end_k': [], 'vt_end_k': [], 'buys_all_k': [],
             'sells_all_k': [], 'lead_sell_lam_k': [], 'creator_sell_lam_k': [], 'n_trades_k': [], 'arms': arms, 'scenarios': scenarios, 'txi_known': True}
        r.update(kw)
        return r

    # five lane-W positions on four coins (M1 twice) and one lane-C position.  Per SOL:
    #   flip+protect (the engine's exit on W)  0.10 0.20 0.30 -0.10 0.05   mean 0.11
    #   his_L40                                0.00 0.05 0.00  0.10 0.05   mean 0.04   -> flip+protect - his_L40 = the reference case above
    #   hold5+protect                          0.11 0.21 0.31 -0.09 0.06   mean 0.12   (always 0.01 above the flip: separated from it, SE 0)
    w = [('M1', 100, 0.10, 0.00, 'high'), ('M1', 101, 0.20, 0.05, 'high'), ('M2', 102, 0.30, 0.00, 'mid'), ('M2', 103, -0.10, 0.10, 'low'), ('M3', 104, 0.05, 0.05, None)]
    paper, decisions = [], []
    for mint, slot, flip, his, third in w:
        arms = [arm('flip', flip - 0.001), arm('flip', flip, protect=True), arm('hold5', flip + 0.01, protect=True), arm('his_L40', his, n_def=1 if his else 0)]
        paper.append(row('paper_position', 'W', mint, slot, 'flip', arms))
        dec = {'ev': 'decision', 'lane': 'W', 'mint': mint, 'slot': slot, 'lead': 'L' + mint[-1], 'lead_txi': 5, 'decision': 'act'}
        if third:
            dec['contention_tercile'] = third
        decisions.append(dec)
    # lane C: its own exit is the five-slot hold
    paper.append(row('paper_position', 'C', 'M9', 105, 'hold5', [arm('flip', 0.02), arm('flip', 0.02, protect=True), arm('hold5', 0.08, protect=True), arm('his_L40', 0.01)]))
    # a row from before the target's arms existed (no his_L40), a void row, a gap-touched row, a 3 SOL row
    paper.append(row('paper_position', 'W', 'M4', 106, 'flip', [arm('flip', 0.0), arm('flip', 0.01, protect=True), arm('hold5', 0.02, protect=True)]))
    paper.append(row('paper_position', 'W', 'M5', 107, 'flip', [], broken=True))
    paper.append(row('paper_position', 'W', 'M6', 108, 'flip', [arm('flip', 9.0, protect=True)], censored=True))
    paper.append(row('paper_position', 'W', 'M1', 100, 'flip', [arm('flip', 0.3, protect=True, size=3.0)], size=3_000_000_000))
    # a late-default copy and three own fills (0.05 SOL each; per SOL: flip+protect 0.02 0.04 -0.02, his_L40 0.10 0.00 0.02)
    paper.append(row('paper_late_default', 'W', 'M7', 109, 'flip', [arm('flip', -0.004, protect=True)], fill_position=2, late_terminal='padre'))
    live = []
    for pid, (mint, slot, flip, his, real) in enumerate([('M1', 100, 0.02, 0.10, 0.01), ('M2', 102, 0.04, 0.00, 0.03), ('M3', 104, -0.02, 0.02, None)], start=11):
        size = 50_000_000
        arms = [arm('flip', flip * 0.05, protect=True, size=0.05), arm('his_L40', his * 0.05, size=0.05)]
        paper.append(row('paper_live_fill', 'W', mint, slot, 'flip', arms, size=size, fill_position=3, position_id=pid, fill_slot=slot + 1))
        live.append({'event': 'buy_landed', 'position_id': pid, 'intent_id': pid, 'mint': mint, 'size_lamports': size, 'hot_delta_lamports': -size - 2_200_000})
        if real is not None:
            live.append({'event': 'sell_landed', 'position_id': pid, 'mint': mint, 'sol_in': size, 'net': size + round(real * size), 'pnl_sol': real * size / 1e9,
                         'hot_delta_lamports': size + round(real * size) + 1_600_000 - 1_005_000, 'reason': 'scheduled'})
    def write(folder, files):
        for name, lines in files:
            with open(os.path.join(folder, name), 'w') as fh:
                for x in lines:
                    fh.write(json.dumps(x) + '\n')
            with open(os.path.join(folder, name), 'a') as fh:
                fh.write('{"torn": ')              # a run that was killed mid-line must not crash the report

    # (review batch 10) the folder as a run BEFORE the age-out family wrote it: no `paper_age_out` row anywhere
    d_old = tempfile.mkdtemp(prefix='arms_report_selftest_old_')
    write(d_old, (('paper_positions_t.jsonl', paper), ('decisions_t.jsonl', decisions), ('live_t.jsonl', live)))
    old = analyse(d_old, 1.0)
    assert old['rows'] == {'paper_position': 10, 'paper_live_fill': 3, 'paper_late_default': 1}, old['rows']
    assert not any(p['kind'] == 'paper_age_out' for p in old['populations']), 'a folder without such rows has no such table'

    # ... and the same folder with age-out copies (1 SOL; per SOL, the flip):
    #   coin age 301-3000   M1 0.10 (age 459, lead third high)   M1 0.20 (age 3000, high)   M2 0.30 (age 301, mid)    mean 0.20
    #   coin age over 3000  M8 -0.05 (age 3001, low)                                                                    one coin: no SE
    #   coin age unknown    M2 -0.10 (mid)   M3 0.05 (no third)   M8 0.25 (a row written without the two keys)          mean 0.0667
    # on coins the acted rows trade too (M1, M2, M3), at the same slots as some of them (the keys differ by the lead)
    age = [('M1', 300, 0.10, 459, 'age_out_of_range', 'high'), ('M1', 301, 0.20, 3000, 'age_out_of_range', 'high'), ('M2', 302, 0.30, 301, 'age_out_of_range', 'mid'),
           ('M8', 303, -0.05, 3001, 'age_out_of_range', 'low'), ('M2', 304, -0.10, None, 'age_unknown', 'mid'), ('M3', 305, 0.05, None, 'age_unknown', None)]
    copies, age_decisions = [], []
    for mint, slot, flip, age_slots, skip, third in age:
        arms = [arm('flip', flip), arm('flip', flip - 0.002, protect=True), arm('hold5', flip - 0.01, protect=True), arm('his_L40', flip / 2)]
        copies.append(row('paper_age_out', 'W', mint, slot, 'flip', arms, age_slots=age_slots, skip=skip))
        dec = {'ev': 'decision', 'lane': 'W', 'mint': mint, 'slot': slot, 'lead': 'L' + mint[-1], 'lead_txi': 5, 'decision': skip, 'reason': skip, 'age_slots': age_slots}
        if third:
            dec['contention_tercile'] = third
        age_decisions.append(dec)
    copies.append(row('paper_age_out', 'W', 'M8', 306, 'flip', [arm('flip', 0.25), arm('flip', 0.25, protect=True)]))            # neither key: unknown
    copies.append(row('paper_age_out', 'W', 'M1', 300, 'flip', [arm('flip', 0.9, size=3.0)], size=3_000_000_000, age_slots=459, skip='age_out_of_range'))
    copies.append(row('paper_age_out', 'W', 'M5', 307, 'flip', [], broken=True, age_slots=None, skip='age_unknown'))               # void
    copies.append(row('paper_age_out', 'W', 'M6', 308, 'flip', [arm('flip', 9.0)], censored=True, age_slots=700, skip='age_out_of_range'))  # a gap
    write(d, (('paper_positions_t.jsonl', paper[:5] + copies[:4] + paper[5:] + copies[4:]), ('decisions_t.jsonl', decisions + age_decisions), ('live_t.jsonl', live)))

    out = analyse(d, 1.0)
    assert out['rows'] == {'paper_position': 10, 'paper_live_fill': 3, 'paper_late_default': 1, 'paper_age_out': 10}, out['rows']
    # every table that existed is the table it was: the copies are in none of them
    strip = lambda o: json.dumps([p for p in o['populations'] if p['kind'] != 'paper_age_out'], sort_keys=True)
    assert strip(out) == strip(old), 'the age-out copies changed a table of another kind'
    ao = [p for p in out['populations'] if p['kind'] == 'paper_age_out']
    assert [p['title'].rsplit(', ', 1)[1] for p in ao] == ['1 SOL', '3 SOL'], [p['title'] for p in ao]
    a1 = ao[0]
    assert (a1['rows'], a1['void_by_a_broken_slot'], a1['touched_by_a_gap']) == (9, 1, 1), a1
    assert a1['by_skip'] == {'age_out_of_range': 5, 'age_unknown': 3, 'unknown': 1}, a1['by_skip']
    cells = {c['split']: c for c in a1['cells']}
    assert [c['split'] for c in a1['cells']][:4] == ['all age-out copies', 'coin age 301-3000 slots', 'coin age over 3,000 slots', 'coin age unknown (created before the run saw it)']
    assert (cells['all age-out copies']['positions'], cells['all age-out copies']['coins']) == (7, 4)
    b1, b2, b3 = cells['coin age 301-3000 slots'], cells['coin age over 3,000 slots'], cells['coin age unknown (created before the run saw it)']
    assert (b1['positions'], b1['coins'], b2['positions'], b3['positions'], b3['coins']) == (3, 2, 1, 3, 3), (b1['positions'], b2['positions'], b3['positions'])
    # the bucket's flip: mean 0.20; clustered by coin (M1: 0.10 + 0.20, M2: 0.30) -> residual sums 0.10 and -0.10... against cr1 itself
    m, se, n, G = cr1([0.10, 0.20, 0.30], ['M1', 'M1', 'M2'])
    assert abs(b1['arms']['flip']['mean'] - 0.2) < 1e-12 and abs(b1['arms']['flip']['se'] - se) < 1e-15 and (b1['arms']['flip']['n'], b1['arms']['flip']['coins']) == (3, 2)
    assert abs(se - math.sqrt((0.1 ** 2 + 0.1 ** 2) / 9 * 2)) < 1e-12, se
    assert b2['arms']['flip']['se'] is None and not b2['tie_set']['separable'], 'one coin: no SE, every arm in the tie set'
    assert abs(b3['arms']['flip']['mean'] - (-0.10 + 0.05 + 0.25) / 3) < 1e-12
    # the row without his_L40 does not crash the bucket: the arm is tabled on the rows that carry it, outside the tie set
    assert b3['arms']['his_L40']['n'] == 2 and not b3['arms']['his_L40']['in_every_row'] and 'his_L40' not in b3['tie_set']['members']
    # the paired column is read against the engine's own exit of lane W (flip+protect): flip - (flip - 0.002)
    assert abs(b1['arms']['flip']['vs_own_exit']['mean'] - 0.002) < 1e-12 and b1['tie_set']['best_mean_arm'] == 'flip'
    # by the lead's third, from the copies' own decision rows
    high = cells['leads of the most-contested third (every age bucket)']
    assert (high['positions'], high['coins']) == (2, 1) and not high['tie_set']['separable']
    assert cells['leads of the middle third (every age bucket)']['positions'] == 2 and cells['leads of the least-contested third (every age bucket)']['positions'] == 1
    assert cells['leads with no third on their decision row (every age bucket)']['positions'] == 2
    # the flip per bucket beside the archive, and beside this run's acted lane-W rows (0.099 0.199 0.299 -0.101 0.049 0.0 -> the plain flip)
    by = {b['bucket']: b for b in a1['flip_by_age']}
    assert abs(by['301-3000']['here']['mean'] - 0.2) < 1e-12 and by['301-3000']['archive'] == {'mean': 0.090, 'se': 0.003, 'triggers': 6656}
    assert by['unknown']['archive'] == {'mean': 0.087, 'se': 0.003, 'triggers': 8691} and by['over_3000']['here']['se'] is None
    inside = a1['flip_inside_the_window']
    assert inside['archive']['mean'] == 0.108 and inside['here']['n'] == 6 and abs(inside['here']['mean'] - (0.099 + 0.199 + 0.299 - 0.101 + 0.049 + 0.0) / 6) < 1e-12, inside
    assert '+0.090 ± 0.003' in a1['sentence'] and '+0.087 ± 0.003' in a1['sentence'] and '+0.108' in a1['sentence'] and 'only by a decision' in a1['sentence']
    # the 3 SOL copies are their own table; this run's one acted 3 SOL row carries no plain flip, and the line says so
    assert ao[1]['cells'][0]['positions'] == 1 and ao[1]['flip_inside_the_window']['here'] is None
    print_report(old)
    one = next(p for p in out['populations'] if p['kind'] == 'paper_position' and '1 SOL' in p['title'])
    assert (one['rows'], one['void_by_a_broken_slot'], one['touched_by_a_gap']) == (9, 1, 1), one
    allc = one['cells'][0]
    assert (allc['split'], allc['positions'], allc['coins']) == ('all leads', 7, 5), (allc['split'], allc['positions'], allc['coins'])
    # the row without his_L40 does not crash it: the arm is tabled on the 6 rows that carry it and stays out of the tie set
    assert allc['arms']['his_L40']['n'] == 6 and not allc['arms']['his_L40']['in_every_row']
    assert 'his_L40' not in allc['tie_set']['members'] and allc['tie_set']['of'] == 3
    lane_w = next(c for c in one['cells'] if c['split'] == 'lane W')
    assert (lane_w['positions'], lane_w['coins']) == (6, 4)
    # the paired difference against the engine's own exit, on the five rows of the reference case + the old row
    high = next(c for c in one['cells'] if 'most-contested' in c['split'])
    assert (high['positions'], high['coins']) == (2, 1) and not high['tie_set']['separable'], high['tie_set']
    assert len(high['tie_set']['members']) == high['tie_set']['of'] == 4, 'one coin: nothing can be told apart, every arm is in the tie set'
    none = next(c for c in one['cells'] if 'no third' in c['split'])
    assert none['positions'] == 2, 'the lead without a hint and the row from before the hints'
    # lane C is read against the five-slot hold, lane W against the flip
    lane_c = next(c for c in one['cells'] if c['split'] == 'lane C')
    assert abs(lane_c['arms']['flip+protect']['vs_own_exit']['mean'] - (0.02 - 0.08)) < 1e-12
    assert lane_c['arms']['hold5+protect']['vs_own_exit']['mean'] == 0.0
    five = [r for r in load(d)[0] if r['ev'] == 'paper_position' and r['size_lamports'] == 1_000_000_000 and not r['void'] and not r['gap'] and 'his_L40' in r['arms'] and r['lane'] == 'W']
    c5 = cell(five, 1.0, False)
    v = c5['arms']['his_L40']['vs_own_exit']
    assert abs(v['mean'] + 0.06999999999999999) < 1e-12 and abs(v['se'] - 0.03340658617698014) < 1e-12 and (v['n'], v['coins'], v['differ']) == (5, 3, 4), v
    assert abs(c5['arms']['flip+protect']['mean'] - 0.11) < 1e-12 and c5['arms']['flip+protect']['win'] == 0.8
    # the tie set: hold5+protect has the best mean (0.12); the flip is 0.01 under it on every row (SE 0: separated);
    # his_L40 is 0.08 under it with SE 0.0334 (separated at 1 SE and at 2 SE): hold5+protect stands alone — and says on how many
    assert c5['tie_set']['best_mean_arm'] == 'hold5+protect' and c5['tie_set']['members'] == ['hold5+protect'], c5['tie_set']
    assert c5['arms']['his_L40']['defers'] == 0.6
    assert c5['tie_set']['members_at_2_se'] == ['hold5+protect'], 'and at the study\'s 2 SE: 0.08 > 2 x 0.0334'
    wide = cell(five, 3.0, False)
    assert wide['tie_set']['members'] == ['hold5+protect', 'his_L40'], wide['tie_set']        # 0.08 <= 3 x 0.0334: a wider bar ties it
    # the own fills beside the realised result: three positions, the sale landed on two
    lf = next(p for p in out['populations'] if p['kind'] == 'paper_live_fill')['cells'][0]
    assert (lf['positions'], lf['realised']['sale_landed']) == (3, 2), lf['realised']
    assert abs(lf['realised']['gross']['mean'] - 0.02) < 1e-9, lf['realised']
    assert abs(lf['arms']['flip+protect']['mean'] - (0.02 + 0.04 - 0.02) / 3) < 1e-9
    vr = lf['arms']['his_L40']['vs_realised']
    # before landing costs: the arm's sales minus the size, per SOL = pnl + 0.00211 / 0.05; against realised 0.01 and 0.03
    assert vr['n'] == 2 and abs(vr['mean'] - ((0.10 + 0.00211 / 0.05 - 0.01) + (0.00 + 0.00211 / 0.05 - 0.03)) / 2) < 1e-9, vr
    assert abs(lf['realised']['after_real_landing_costs']['mean'] - ((-2_200_000 + 500_000 + 595_000) + (-2_200_000 + 1_500_000 + 595_000)) / 2 / 50_000_000) < 1e-9
    assert any('most-contested' in c['split'] for c in next(p for p in out['populations'] if p['kind'] == 'paper_live_fill')['cells']), 'the own fills split by the third too'
    late = next(p for p in out['populations'] if p['kind'] == 'paper_late_default')
    assert late['cells'][0]['positions'] == 1
    print_report(out)
    print(f'\nselftest ok: {d} (and, without age-out rows, {d_old})')
    return 0


def main():
    args = sys.argv[1:]
    if '--selftest' in args:
        return selftest()
    if not args or args[0].startswith('-'):
        print(__doc__)
        return 2
    width = float(args[args.index('--width') + 1]) if '--width' in args else 1.0
    out = analyse(args[0], width)
    if '--json' in args:
        json.dump(out, sys.stdout, indent=1)
        print()
    else:
        print_report(out)
    return 0


if __name__ == '__main__':
    sys.exit(main())
