#!/usr/bin/env python3
"""20 — same-slot contention behind a trigger (precondition 11(b) of docs/LANDING_TEST_CRITERION.md, computed 2026-09-22
after the first probes showed our fills landing in the trigger's slot but behind 2–7 other buyers).

For every archive row (a trigger): `after_buys0` = the buys of the coin that landed behind the lead INSIDE the trigger's
slot, in order (`scorer/src/curve.rs:673`).  n0 = len(after_buys0) is the number of contenders a same-slot copy has to
beat to be position 1.  Streams rows_vec.jsonl.gz once; writes result.json + RESULT.md.  Per lane × hot, per age bucket,
per size bucket, per hour, and per lead wallet (lane W) / creator (lane C) with ≥ 20 triggers.
"""
import gzip, json, sys, collections, os, time
SRC = os.path.join(os.path.dirname(__file__), '..', '00_data_layer', 'rows_vec.jsonl.gz')
OUT = os.path.dirname(__file__)

def bucket(n):
    return '0' if n == 0 else '1' if n == 1 else '2-3' if n <= 3 else '4-7' if n <= 7 else '8+'

def main():
    t0 = time.time()
    hist = collections.defaultdict(collections.Counter)        # (lane, hot) -> bucket -> n
    by_age = collections.defaultdict(collections.Counter)      # (lane, hot, age bucket) -> bucket
    by_size = collections.defaultdict(collections.Counter)     # (lane, hot, size_bucket)
    by_hour = collections.defaultdict(collections.Counter)     # (lane, hot, hour)
    by_lead = collections.defaultdict(collections.Counter)     # (lane, lead) -> bucket   (hot rows only)
    lead_hot = {}
    n = 0
    with gzip.open(SRC, 'rt') as f:
        for line in f:
            n += 1
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                continue
            if not r.get('in_scope', True):
                continue
            lane = r.get('lane'); hot = bool(r.get('hot'))
            n0 = len(r.get('after_buys0') or [])
            b = bucket(n0)
            hist[(lane, hot)][b] += 1
            age = r.get('age')
            ab = 'unknown' if age is None else '0' if age == 0 else '1' if age == 1 else '2-20' if age <= 20 else '21-300' if age <= 300 else '300+'
            by_age[(lane, hot, ab)][b] += 1
            by_size[(lane, hot, str(r.get('size_bucket')))][b] += 1
            hr = r.get('hr')
            by_hour[(lane, hot, str(hr))][b] += 1
            if hot:
                key = r.get('lead_u') if lane == 'W' else r.get('creator')
                by_lead[(lane, key)][b] += 1
            if n % 200000 == 0:
                print(f'{n} rows {time.time()-t0:.0f}s', file=sys.stderr)
    def summ(c):
        tot = sum(c.values())
        return {'n': tot, 'share0': c['0'] / tot if tot else None, 'share01': (c['0'] + c['1']) / tot if tot else None, 'hist': dict(c)}
    res = {
        'rows_read': n,
        'overall': {f'{k[0]}|hot={k[1]}': summ(c) for k, c in sorted(hist.items(), key=lambda kv: str(kv[0]))},
        'by_age': {f'{k[0]}|hot={k[1]}|age={k[2]}': summ(c) for k, c in sorted(by_age.items(), key=lambda kv: str(kv[0]))},
        'by_size': {f'{k[0]}|hot={k[1]}|size={k[2]}': summ(c) for k, c in sorted(by_size.items(), key=lambda kv: str(kv[0]))},
        'by_hour': {f'{k[0]}|hot={k[1]}|hr={k[2]}': summ(c) for k, c in sorted(by_hour.items(), key=lambda kv: str(kv[0]))},
        'by_lead_hot_min20': {f'{k[0]}|{k[1]}': summ(c) for k, c in by_lead.items() if sum(c.values()) >= 20},
    }
    json.dump(res, open(os.path.join(OUT, 'result.json'), 'w'), indent=1)
    lines = ['# 20 — same-slot contention behind a trigger (n0 = buys of the coin behind the lead inside its slot)', '',
             f'Rows read: {n:,}. share0 = triggers with NOBODY behind the lead in its slot (a same-slot copy is position 1 for free); share01 = at most one contender.', '',
             '| population | n | share n0=0 | share n0≤1 | n0 histogram |', '|---|---|---|---|---|']
    for k, v in res['overall'].items():
        lines.append(f"| {k} | {v['n']:,} | {v['share0']:.3f} | {v['share01']:.3f} | {v['hist']} |")
    lines += ['', '## by age (lane W hot, lane C)', '', '| population | n | share0 | share01 |', '|---|---|---|---|']
    for k, v in res['by_age'].items():
        if ('W|hot=True' in k or 'C|' in k) and v['n'] >= 200:
            lines.append(f"| {k} | {v['n']:,} | {v['share0']:.3f} | {v['share01']:.3f} |")
    lines += ['', '## by trigger size (hot)', '', '| population | n | share0 | share01 |', '|---|---|---|---|']
    for k, v in res['by_size'].items():
        if 'hot=True' in k and v['n'] >= 200:
            lines.append(f"| {k} | {v['n']:,} | {v['share0']:.3f} | {v['share01']:.3f} |")
    leads = sorted(res['by_lead_hot_min20'].items(), key=lambda kv: -kv[1]['share0'])
    lines += ['', f'## per lead wallet / creator (hot rows, ≥ 20 triggers): {len(leads)} listed — the 25 least contested and the 10 most', '',
              '| lane | lead | n | share0 | share01 |', '|---|---|---|---|---|']
    for k, v in leads[:25] + leads[-10:]:
        lane, lead = k.split('|', 1)
        lines.append(f"| {lane} | `{lead[:12]}…` | {v['n']} | {v['share0']:.2f} | {v['share01']:.2f} |")
    open(os.path.join(OUT, 'RESULT.md'), 'w').write('\n'.join(lines) + '\n')
    print(f'done {n:,} rows in {time.time()-t0:.0f}s → {OUT}/result.json, RESULT.md')

if __name__ == '__main__':
    main()
