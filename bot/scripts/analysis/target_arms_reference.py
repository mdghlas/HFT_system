#!/usr/bin/env python3
"""The study's own arithmetic for the target's exit arms, on a few recorded rows — the reference the bot's paper
arms are tested against (review batch 9, 2026-10-04; `bot/src/paper_tests.rs` `target_arms_reproduce_the_studys_replay`).

It runs `research/docs/study_final/results/06_tails_exit_replay/tails_replay.py` `replay()` — the function
`10_his_rule_on_our_tails/his_rule.py` calls for every arm — UNCHANGED (imported, never copied), with:
  the families of `tails_replay.py:27-32` (late60, 40late, quick35_t1, twap, 20x5, 17x5_15, 35_30_30, flip, hold5, hold6);
  his four schedules as `10_his_rule_on_our_tails/his_rule_result.json` `his_schedules` holds them (D, L40, L35, L30);
  his one condition `P1_price_ge_110_prev_chunk` as `his_rule.py:99` defines it (the hook returns `by_price`),
  in the forms `+cond` (cap None) and `+cond_cap1` (cap 1), as `his_rule.py:115-117` builds them.
Nothing is sent, nothing under `research/` is written.  Rows: `00_data_layer/rows_vec.jsonl.gz` (k = 0..20) joined to
`00_data_layer/tails_vec.jsonl.gz` (k = 21..90) on (lane, m, s, lead_u, lead_txi); both files are STREAMED.

Selection (so the fixture exercises the rule, not only its quiet path): of the first `--scan` joined rows of the tails
era (in scope, position 1 present, lane W at coin age >= 1 as the study's row set), a greedy cover of: a deferral on
each conditional arm, two or more deferrals on one chunk, a chain censored at slot 90, a sale that lands on slot 90,
both lanes; then, up to `--keep` rows, the rows with the most deferrals that are left, lane C and lane W in turn.

Usage:  target_arms_reference.py <out.json> [--scan 400] [--keep 8]
Output: {"source": ..., "arms": [...], "rows": [{lane, m, s, lead_u, lead_txi, fill: {vs, vt}, vs_end_k[91], vt_end_k[91],
         expected: {"1": {arm: {pnl, sales: [[k, tokens], ...], censored, n_def}}, "3": {...}}}]}
"""
import gzip, json, os, re, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
RES = os.path.normpath(os.path.join(HERE, '..', '..', '..', 'research', 'docs', 'study_final', 'results'))
DL = os.path.join(RES, '00_data_layer')
sys.dont_write_bytecode = True   # nothing is written under research/
sys.path.insert(0, RES)
sys.path.insert(0, os.path.join(RES, '06_tails_exit_replay'))
import tails_replay as T      # noqa: E402  (module main() is guarded; it loads two small JSON files at import)

SIZES = (1.0, 3.0)            # the bot's two paper sizes (`paper.rs` PAPER_SIZES_LAM)
COND = 'P1_price_ge_110_prev_chunk'


def his_schedules():
    d = json.load(open(os.path.join(RES, '10_his_rule_on_our_tails', 'his_rule_result.json')))
    assert d['condition'] == COND, d['condition']
    return {f'his_{t}': [tuple(c) for c in v['chunks']] for t, v in d['his_schedules'].items()}


def hook(k, kref, landed, by_price):
    """`his_rule.py:99`: table['P1_price_ge_110_prev_chunk'] = lambda k, bp: bp"""
    return bool(by_price)


def arms(his):
    """(label, family, use_cond, cap) — `his_rule.py:112-117`, protect off on every one."""
    out = [('flip', 'flip', False, None), ('hold5', 'hold5', False, None), ('hold6', 'hold6', False, None)]
    for h in ('his_L40', 'his_L35', 'his_L30'):
        assert h in his, h
        out += [(h, h, False, None), (f'{h}+cond', h, True, None), (f'{h}+cond_cap1', h, True, 1)]
    out += [('his_D', 'his_D', False, None), ('hold6+cond', 'hold6', True, None), ('hold6+cond_cap1', 'hold6', True, 1)]
    out += [(f, f, False, None) for f in ('late60', '40late', 'quick35_t1', 'twap', '20x5', '17x5_15', '35_30_30')]
    return out


def main():
    args = sys.argv[1:]
    if not args:
        print(__doc__)
        return 2
    out_path = args[0]
    scan = int(args[args.index('--scan') + 1]) if '--scan' in args else 400
    keep = int(args[args.index('--keep') + 1]) if '--keep' in args else 8
    t0 = time.time()
    his = his_schedules()
    T.FAM.update({name: T._prep(ch) for name, ch in his.items()})
    ARMS = arms(his)
    tails_from = T.SP['tails_from']['slot']
    slot_re = re.compile(r'"s":(\d+)')
    cands = {}
    with gzip.open(os.path.join(DL, 'rows_vec.jsonl.gz'), 'rt') as fh:
        for line in fh:
            m = slot_re.search(line[:400])
            if not m or int(m.group(1)) < tails_from:
                continue
            r = json.loads(line)
            if not r['in_scope'] or r['s'] < T.WFROM or r.get('venue') != 'pump_curve':
                continue
            if r['lane'] == 'W' and ((r.get('age') or 0) < 1):
                continue
            if not (r.get('positions') or {}).get('1', {}).get('vs'):
                continue
            cands[(r['lane'], r['m'], r['s'], r['lead_u'], r['lead_txi'])] = r
            if len(cands) >= scan:
                break
    print(f'candidate rows {len(cands)} ({time.time() - t0:.0f}s)', file=sys.stderr)
    last_s = max(k[2] for k in cands)
    joined = []
    with gzip.open(os.path.join(DL, 'tails_vec.jsonl.gz'), 'rt') as fh:
        for line in fh:
            m = slot_re.search(line[:400])
            if not m:
                continue
            if int(m.group(1)) > last_s + 5_000:
                break
            t = json.loads(line)
            r = cands.pop((t['lane'], t['m'], t['s'], t['lead_u'], t['lead_txi']), None)
            if r is None:
                continue
            S = T.Series(r, t)
            if S.hor != T.K1:
                continue                      # a short tail: the fixture keeps full 91-slot windows only
            exp, feats, ok = {}, set(), True
            for size in SIZES:
                per = {}
                for (label, fam, use_cond, cap) in ARMS:
                    x = T.replay(S, size, fam, False, None, None, cap, False, hooks=(hook if use_cond else None))
                    if x is None or x['unpriced']:
                        ok = False
                        break
                    per[label] = {'pnl': x['pnl'], 'sales': [list(s) for s in x['sales']], 'censored': x['censored'], 'n_def': x['n_def']}
                    if use_cond:
                        if x['n_def'] > 0:
                            feats.add(('defers', label))
                        if x['maxdef'] >= 2:
                            feats.add(('defers_twice_on_one_chunk', label))
                        if x['censored']:
                            feats.add(('censored_at_90', label))
                        if x['n_def'] == 0:
                            feats.add(('condition_never_true', label))
                    if any(k == T.K1 for k, _ in x['sales']) and not x['censored']:
                        feats.add(('sells_on_slot_90_uncensored', label))
                if not ok:
                    break
                exp[str(int(size))] = per
            if not ok:
                continue
            feats.add(('lane', r['lane']))
            joined.append({'row': r, 'tail': t, 'expected': exp, 'feats': feats, 'S': S})
            if not cands:
                break
    print(f'joined {len(joined)} ({time.time() - t0:.0f}s)', file=sys.stderr)
    # greedy cover
    want = set().union(*(j['feats'] for j in joined)) if joined else set()
    chosen, covered = [], set()
    while len(chosen) < keep and joined:
        best = max(joined, key=lambda j: len(j['feats'] - covered))
        if not (best['feats'] - covered):
            break
        chosen.append(best)
        covered |= best['feats']
        joined = [j for j in joined if j is not best]
    # then the busiest rows that are left (the most deferrals over all arms), lane C and lane W in turn, other coins
    def busy(j):
        return sum(a['n_def'] for per in j['expected'].values() for a in per.values())
    for lane in ('C', 'W') * keep:
        if len(chosen) >= keep:
            break
        seen = {j['row']['m'] for j in chosen}
        rest = [j for j in joined if j['row']['lane'] == lane and j['row']['m'] not in seen]
        if rest:
            best = max(rest, key=busy)
            chosen.append(best)
            joined = [j for j in joined if j is not best]
    rows = []
    for j in chosen:
        r, S = j['row'], j['S']
        rows.append({
            'lane': r['lane'], 'm': r['m'], 's': r['s'], 'lead_u': r['lead_u'], 'lead_txi': r['lead_txi'],
            'fill': {'vs': r['positions']['1']['vs'], 'vt': r['positions']['1']['vt']},
            'vs_end_k': list(S.vs), 'vt_end_k': list(S.vt),
            'covers': sorted(f'{a}:{b}' for a, b in j['feats']),
            'expected': j['expected'],
        })
    out = {
        'source': 'research/docs/study_final/results/06_tails_exit_replay/tails_replay.py replay(), run by bot/scripts/analysis/target_arms_reference.py '
                  'on rows of 00_data_layer/rows_vec.jsonl.gz joined to tails_vec.jsonl.gz; fill = positions["1"]; sizes 1 and 3 SOL; protect off',
        'condition': COND,
        'his_schedules': {k: [list(c) for c in v] for k, v in his.items()},
        'families': {f: [list(c) for c in T.FAM[f][0]] for f in ('late60', '40late', 'quick35_t1', 'twap', '20x5', '17x5_15', '35_30_30')},
        'arms': [a[0] for a in ARMS],
        'features_wanted': sorted(f'{a}:{b}' for a, b in want),
        'features_covered': sorted(f'{a}:{b}' for a, b in covered),
        'rows': rows,
    }
    with open(out_path, 'w') as fh:
        json.dump(out, fh, separators=(',', ':'))
        fh.write('\n')
    print(f'wrote {out_path}: {len(rows)} rows, {len(covered)} of {len(want)} features covered ({time.time() - t0:.0f}s)', file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())
