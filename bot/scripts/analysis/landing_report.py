#!/usr/bin/env python3
"""The landing test's report (docs/LANDING_TEST_CRITERION.md §4, §4a, §5, §9): from one live run's files to the
numbers the criterion gates on.  Read-only; stdlib only; streams the jsonl files.

Usage:  landing_report.py <run_out_dir> [--list follow_list.json] [--rung L1|L2|L0] [--z 2.241] [--selftest]

Inputs (all written by the bot):
  live_<stamp>.jsonl      buy_landed / sell_landed / copy_failed / fill_index_unknown lines
  counters.json           counters.live (sends, verdicts), the credit meter
  <list>                  the follow list snapshot (for the trigger wallet's `group` = its side-wallet set)

Per landed buy:  k = buyers of the mint in OUR block with a lower index than ours, excluding the trigger wallet and
                 every wallet in its `group`;  next-slot fills are their own class (a_N).
Outputs:         f1/f2/fL/fN, σ = f1 (same-slot, k = 0), M = distinct mints with a fill, P(fill), Ĉ measured from the
                 chain's own deltas, Ê = Σ f_k a_k − Ĉ(at 1 SOL), the multinomial SE, LB at z, the look schedule's
                 verdict, the realised-gross consistency check (amendment §9 D), per-relay landing shares, and the
                 1-SOL phase's realised P&L per class.
"""
import json, math, os, sys, glob, collections

A1, A2, AL, AN = 0.13373, 0.08013, -0.00501, -0.0008      # criterion §4 values (hold5, 1 SOL, STUDY added back)
SE_SYST = 0.005
C_HAT_PRIOR = {'L0': 0.00243, 'L1': 0.00643, 'L2': 0.01883}
SEEDED_RENT = 1_600_000          # lamports, refunded at close (approximate; the exact figure is in the intent line)
LOOKS = [50, 100, 200, 300]
PROBE_MAX_LAMPORTS = 50_000_000  # rows below this size are probes (0.01 SOL), not the 1-SOL phase


def read_jsonl(path):
    if not path or not os.path.exists(path):
        return
    with open(path) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                yield json.loads(line)
            except json.JSONDecodeError:
                continue


def one(pattern):
    m = sorted(glob.glob(pattern))
    return m[-1] if m else None


def groups_of(list_path):
    """wallet → set of wallets in the same `group` (the side-wallet set frozen with the snapshot)."""
    if not list_path or not os.path.exists(list_path):
        return {}
    data = json.load(open(list_path))
    entries = data.get('ranking') or data.get('entries') or (data if isinstance(data, list) else [])
    # The scorer's list carries `group` = listed | stable (a scoring tier), NOT the same-entity
    # membership the criterion's side-wallet exclusion asks for; only an explicit `same_entity`
    # / `entity` field is used.  Without it every other buyer counts toward k — k is then an
    # UPPER bound and σ a LOWER bound: the conservative direction for a pre-registered pass.
    by_group = collections.defaultdict(set)
    addr_group = {}
    for e in entries:
        a = e.get('address') or e.get('wallet') or e.get('pubkey')
        g = e.get('same_entity') or e.get('entity')
        if a and g:
            by_group[g].add(a)
            addr_group[a] = g
    return {a: by_group[g] for a, g in addr_group.items()}


def analyse(run, list_path=None, rung='L1', z=2.241, since=None):
    # EVERY live file of the run directory (a run is restarted after a fix; the ids stay unique
    # because the book carries them); `since` = the stamp of the first file to count
    lives = [p for p in sorted(glob.glob(os.path.join(run, 'live_*.jsonl'))) if since is None or os.path.basename(p) >= f'live_{since}.jsonl']
    intents = [p for p in sorted(glob.glob(os.path.join(run, 'intents_*.jsonl'))) if since is None or os.path.basename(p) >= f'intents_{since}.jsonl']
    groups = groups_of(list_path)
    buys, sells, failed = [], [], []
    unknown_index = set()
    seen_buy = set()
    for live in lives:
        for r in read_jsonl(live):
            ev = r.get('event')
            if ev == 'buy_landed':
                if r.get('intent_id') in seen_buy:
                    continue                      # a restart re-books nothing, but be safe
                seen_buy.add(r.get('intent_id'))
                buys.append(r)
            elif ev == 'sell_landed':
                sells.append(r)
            elif ev == 'copy_failed':
                failed.append(r)
            elif ev == 'fill_index_unknown':
                unknown_index.add(r.get('intent_id'))
    sell_by_pos = {s['position_id']: s for s in sells}
    # sends = distinct BUY intents that went out (one intent line per built buy; a sell line names its position)
    buy_intents = set()
    for path in intents:
        for r in read_jsonl(path):
            if r.get('template') == 'buy':
                buy_intents.add(r.get('intent_id'))
    # the class of every acted trigger (`decision` lines carry `class` and `intent_id`): the criterion's σ is
    # counted on lane W hot; every other class is reported on its own line
    class_of = {}
    decisions = [p for p in sorted(glob.glob(os.path.join(run, 'decisions_*.jsonl'))) if since is None or os.path.basename(p) >= f'decisions_{since}.jsonl']
    for path in decisions:
        for r in read_jsonl(path):
            if r.get('ev') == 'decision' and r.get('intent_id') is not None:
                class_of[r['intent_id']] = (r.get('lane'), r.get('class'))

    rows = []
    for b in buys:
        lead = b.get('lead')
        side = groups.get(lead, set()) | {lead}
        # `buyers_ahead`: [slot, txi, user] (from 02:09Z on) or the older [txi, user] (our slot only).  The
        # criterion's k counts the buyers of the mint in OUR block below us (§4); the two-slot count
        # (`k_both`: the trigger slot's later buyers too, for a next-slot fill) is reported beside it.
        ahead_all = [x for x in b.get('buyers_ahead', []) if x[-1] not in side]
        ahead = [(x[-2], x[-1]) for x in ahead_all if len(x) == 2 or x[0] == b.get('fill_slot')]
        k = len(ahead)
        k_both = len(ahead_all)
        same_slot = b.get('slots_behind', 0) == 0
        if b.get('intent_id') in unknown_index:
            cls = 'unknown'
        elif not same_slot:
            cls = 'N'
        elif k == 0:
            cls = '1'
        elif k == 1:
            cls = '2'
        else:
            cls = 'L'
        s = sell_by_pos.get(b['position_id'])
        size = b.get('size_lamports') or (s or {}).get('sol_in') or 0
        gross = None
        if s and size:
            gross = (s['net'] - size) / size            # sale proceeds vs entry, pump fees inside, BEFORE landing costs
        # landing cost of this round trip from the chain's deltas: what left the key beyond the trade itself
        buy_cost = -b.get('hot_delta_lamports', 0) - b.get('sol_amount', 0) - b.get('fee', 0) - b.get('creator_fee', 0) - SEEDED_RENT
        sell_cost = (s['net'] + SEEDED_RENT - s.get('hot_delta_lamports', 0)) if s else 0
        lane_cls = class_of.get(b['intent_id'], (b.get('lane'), None))
        rows.append({'intent_id': b['intent_id'], 'mint': b['mint'], 'lane': b.get('lane'), 'wallet_class': lane_cls[1], 'class': cls, 'k': k, 'slots_behind': b.get('slots_behind', 0),
                     'k_both': k_both, 'trigger_slot': b.get('trigger_slot'), 'fill_slot': b.get('fill_slot'), 'fill_txi': b.get('fill_txi'), 'lead_txi': b.get('lead_txi'),
                     'size': size, 'probe': size < PROBE_MAX_LAMPORTS, 'gross': gross, 'closed': s is not None,
                     'shortfall_bps': b.get('shortfall_bps'), 'cost_lamports': max(buy_cost, 0) + max(sell_cost, 0),
                     'pnl_sol': s.get('pnl_sol') if s else None})
    failed_cost = sum(max(-f.get('hot_delta_lamports', 0), 0) for f in failed)

    sends = len(buy_intents)
    landed = len(rows)
    p_fill = landed / sends if sends else None

    # the statistic: lane W HOT rows (§3 arms lane W hot; §9 F "their fill positions count toward σ for lane W hot"),
    # probes and 1-SOL rows alike (a landing does not depend on size).  Rows whose class is unknown to the decisions
    # file (an older run) count too, so that a missing join never silently shrinks the sample.
    # §9 F/G: the probes run on every lane-W class and "their fill positions count toward σ" (a landing does not
    # depend on the class or the size); the 1-SOL phase counts every fill.  So σ pools every LANE-W fill; lane C is
    # excluded by name (§7); the armed class alone (lane W hot) is reported beside it with its own M.
    stat = [r for r in rows if r['class'] != 'unknown' and r['lane'] == 'W']
    by_class = collections.defaultdict(collections.Counter)
    for r in rows:
        by_class[f"{r['lane']}|{r.get('wallet_class')}"][r['class']] += 1
    hot = [r for r in stat if r.get('wallet_class') == 'hot']
    hot_only = {'n': len(hot), 'M': len({r['mint'] for r in hot}), 'f1_sigma': (sum(1 for r in hot if r['class'] == '1') / len(hot)) if hot else None}
    M = len({r['mint'] for r in stat})
    n = len(stat)
    f = {c: sum(1 for r in stat if r['class'] == c) / n if n else 0.0 for c in ('1', '2', 'L', 'N')}
    sigma = f['1']
    total_cost = sum(r['cost_lamports'] for r in rows) + failed_cost
    c_hat = (total_cost / landed / 1e9) if landed else C_HAT_PRIOR.get(rung, 0.0)
    e_hat = f['1'] * A1 + f['2'] * A2 + f['L'] * AL + f['N'] * AN - c_hat
    se_sample = 0.13874 * math.sqrt(sigma * (1 - sigma) / M) if M else float('nan')
    se = math.sqrt(se_sample ** 2 + SE_SYST ** 2) if M else float('nan')
    lb = e_hat - z * se if M else float('nan')

    # the look schedule (amendment §9 C): pass when LB > 0 at the look; futility when the upper bound of f1 < the
    # final pass line (a Wilson bound on M mints)
    def wilson_upper(p, m, zz):
        if m == 0:
            return 1.0
        d = 1 + zz * zz / m
        c = p + zz * zz / (2 * m)
        h = zz * math.sqrt(p * (1 - p) / m + zz * zz / (4 * m * m))
        return (c + h) / d
    final_line = {'L0': 0.146, 'L1': 0.177, 'L2': 0.244}.get(rung, 0.177)
    look = next((L for L in LOOKS if M < L), None)
    reached = [L for L in LOOKS if M >= L]
    verdict = 'in progress'
    if reached:
        if lb > 0:
            verdict = f'PASS at look M≥{reached[-1]} (LB {lb:+.4f} > 0)'
        elif wilson_upper(sigma, M, z) < final_line:
            verdict = f'FAIL (futility): upper bound of f1 {wilson_upper(sigma, M, z):.3f} < final pass line {final_line}'
        else:
            verdict = f'CONTINUE (LB {lb:+.4f} ≤ 0 at M {M})'

    # the consistency gate (amendment §9 D): realised GROSS per SOL vs Σ f_k a_k, one-sided at 1.645 × SE of the
    # difference, which includes the realised per-coin term 0.2122/√M
    closed = [r for r in stat if r['gross'] is not None]
    predicted = f['1'] * A1 + f['2'] * A2 + f['L'] * AL + f['N'] * AN
    realised = sum(r['gross'] for r in closed) / len(closed) if closed else None
    se_diff = math.sqrt((0.2122 ** 2) / max(len(closed), 1) + se ** 2) if closed and M else float('nan')
    consistency = None
    if realised is not None:
        consistency = 'consistent' if (predicted - realised) <= 1.645 * se_diff else f'INCONSISTENT: predicted {predicted:+.4f} vs realised {realised:+.4f} (tol {1.645 * se_diff:.4f})'

    # per class P&L of the real (1 SOL) rows
    real = [r for r in rows if not r['probe'] and r['pnl_sol'] is not None]
    by_lane = collections.defaultdict(lambda: [0, 0.0])
    for r in real:
        by_lane[r['lane']][0] += 1
        by_lane[r['lane']][1] += r['pnl_sol']
    probes = [r for r in rows if r['probe']]
    # Side-wallet rule S1 (declared 2026-09-22 02:57Z, BUILD_LOG; applied mechanically from then on and, labelled, to
    # the earlier fills): a buyer of the coin in the trigger's slot AFTER the lead whose compute-budget configuration
    # (priority value and envelope version) equals the lead's is the lead's side wallet — the criterion's k excludes
    # the trigger's side-wallet set, which the follow list does not carry.  Needs `buyers_ahead_fees.json` (the
    # frames' fees, `buyers_ahead_fees.py`).  Reported BESIDE the pre-registered σ, never in its place.
    s1 = None
    fees_path = os.path.join(run, 'buyers_ahead_fees.json')
    if os.path.exists(fees_path):
        fees = {o['intent_id']: o for o in json.load(open(fees_path))}
        def side_of(o):
            lead = o.get('lead') or {}
            key = (lead.get('cu_price'), bool(lead.get('v1')))
            if lead.get('cu_price') is None:
                return set()
            return {(a['slot'], a['txi']) for a in o.get('ahead', []) if (a.get('cu_price'), bool(a.get('v1'))) == key}
        rows_s1 = []
        for r in stat:
            o = fees.get(r['intent_id'])
            if not o:
                continue
            side = side_of(o)
            b = next((x for x in buys if x['intent_id'] == r['intent_id']), None)
            ahead_all = [x for x in (b or {}).get('buyers_ahead', []) if x[-1] not in groups.get((b or {}).get('lead'), set())]
            k_s1 = len([x for x in ahead_all if (len(x) == 2 or x[0] == r['fill_slot']) and ((x[0], x[1]) if len(x) == 3 else (r['fill_slot'], x[0])) not in side])
            cls = 'N' if r['slots_behind'] != 0 else '1' if k_s1 == 0 else '2' if k_s1 == 1 else 'L'
            rows_s1.append(cls)
        if rows_s1:
            n1 = len(rows_s1)
            f_s1 = {c: rows_s1.count(c) / n1 for c in ('1', '2', 'L', 'N')}
            e_s1 = f_s1['1'] * A1 + f_s1['2'] * A2 + f_s1['L'] * AL + f_s1['N'] * AN - c_hat
            s1 = {'rule': 'S1: same compute-budget configuration as the lead, in the trigger slot after it', 'n': n1, 'f1_sigma': f_s1['1'], 'f2': f_s1['2'], 'fL': f_s1['L'], 'fN': f_s1['N'], 'e_hat_per_sol_at_1sol': e_s1,
                  'LB': e_s1 - z * math.sqrt((0.13874 ** 2) * f_s1['1'] * (1 - f_s1['1']) / max(M, 1) + SE_SYST ** 2), 'note': 'post-hoc for fills before 02:57Z; pre-declared after'}
    # §9 E note (2026-09-22): the 1-SOL phase's `buy_slippage_bps` = the 90th percentile of `shortfall_bps` over the
    # probes' landed buys at position 1 (the criterion's k = 0: nobody of the mint below us in OUR block), capped at
    # 300.  The stricter reading (k_both = 0, nobody between the trigger and us in either slot) is shown beside it.
    def p90(vals):
        vals = sorted(vals)
        return vals[min(len(vals) - 1, int(math.ceil(0.9 * len(vals)) - 1))] if vals else None
    p1 = [r['shortfall_bps'] for r in probes if r['k'] == 0 and r['shortfall_bps'] is not None]
    p1_both = [r['shortfall_bps'] for r in probes if r.get('k_both') == 0 and r['shortfall_bps'] is not None]
    slippage = None
    if p1:
        q = p90(p1)
        slippage = {'n_position1': len(p1), 'p90_shortfall_bps': q, 'buy_slippage_bps': max(1, min(300, q)), 'values': sorted(p1),
                    'stricter_k_both0': {'n': len(p1_both), 'p90': p90(p1_both), 'values': sorted(p1_both)}}

    return {
        'run': run, 'rung': rung, 'z': z,
        'sends': sends, 'landed': landed, 'p_fill': p_fill, 'distinct_mints_M': M, 'rows_in_statistic': n, 'statistic_population': 'lane W, every class acted (§9 F/G); lane C excluded (§7)',
        'lane_W_hot_only': hot_only,
        'fill_classes_by_wallet_class': {k: dict(v) for k, v in by_class.items()},
        'f1_sigma': f['1'], 'f2': f['2'], 'fL': f['L'], 'fN': f['N'], 'fills_index_unknown': len(unknown_index),
        'c_hat_measured_sol': c_hat, 'c_hat_prior_sol': C_HAT_PRIOR.get(rung), 'failed_copy_cost_sol': failed_cost / 1e9,
        'e_hat_per_sol_at_1sol': e_hat, 'se_sample': se_sample, 'se_combined': se, 'LB': lb,
        'pass_line_final_sigma': final_line, 'next_look_M': look, 'verdict': verdict,
        'consistency_gate': consistency, 'predicted_gross_per_sol': predicted, 'realised_gross_per_sol': realised, 'closed_rows': len(closed),
        'probes': {'n': len(probes), 'landed_share_by_class': collections.Counter(r['class'] for r in probes), 'k_hist': collections.Counter(r['k'] for r in probes), 'k_both_hist': collections.Counter(r.get('k_both') for r in probes), 'slots_behind_hist': collections.Counter(r['slots_behind'] for r in probes)},
        'slippage_rule_9E': slippage,
        'sigma_with_side_wallet_rule_S1': s1,
        'real_1sol_phase': {'n': len(real), 'pnl_sol_total': sum(r['pnl_sol'] for r in real), 'by_lane': {k: {'n': v[0], 'pnl_sol': v[1]} for k, v in by_lane.items()},
                             'shortfall_bps_p50': sorted(r['shortfall_bps'] for r in real if r['shortfall_bps'] is not None)[len(real) // 2] if real else None},
        'rows': rows,
    }


def selftest():
    import tempfile
    d = tempfile.mkdtemp(prefix='landing_report_')
    lines = []
    # 6 buys on 5 mints: 3 at k=0 same slot, 1 with a side wallet ahead (excluded → k=0), 1 with a stranger ahead (k=1), 1 next slot
    mk = lambda i, mint, lead, ahead, behind, size=10_000_000: {'event': 'buy_landed', 'intent_id': i, 'position_id': i, 'sig': f's{i}', 'mint': mint, 'lane': 'W', 'lead': lead,
                                                              'trigger_slot': 1000, 'fill_slot': 1000 + behind, 'fill_txi': 50, 'slots_behind': behind, 'buyers_ahead': ahead,
                                                              'size_lamports': size, 'sol_amount': size, 'token_amount': 900, 't_quote': 1000, 'shortfall_bps': 1000,
                                                              'fee': size // 100, 'creator_fee': 0, 'hot_delta_lamports': -(size + size // 100 + SEEDED_RENT + 2_900_000)}
    lines += [mk(1, 'm1', 'lead', [], 0), mk(2, 'm2', 'lead', [], 0), mk(3, 'm3', 'lead', [[10, 'side']], 0), mk(4, 'm4', 'lead', [[10, 'stranger']], 0), mk(5, 'm5', 'lead', [], 1), mk(6, 'm1', 'lead', [], 0)]
    for i in range(1, 7):
        lines.append({'event': 'sell_landed', 'position_id': i, 'mint': f'm{i}', 'fill_slot': 1002, 'fill_txi': 3, 'tokens': 900, 'token_amount': 900, 'sol_amount': 10_600_000, 'net': 10_500_000, 'sol_in': 10_000_000, 'pnl_sol': 0.0005, 'hot_delta_lamports': 10_500_000 + SEEDED_RENT - 1_005_000, 'reason': 'tick'})
    lines.append({'event': 'copy_failed', 'kind': 'buy', 'intent_id': 9, 'slot': 1001, 'code': '211', 'hot_delta_lamports': -1_805_000})
    with open(os.path.join(d, 'live_t.jsonl'), 'w') as f:
        for l in lines:
            f.write(json.dumps(l) + '\n')
    with open(os.path.join(d, 'intents_t.jsonl'), 'w') as f:
        for i in range(1, 9):                      # 8 buy intents went out: 6 landed, 1 failed, 1 reclaimed
            f.write(json.dumps({'intent_id': i, 'template': 'buy', 'slot': 1000}) + '\n')
        f.write(json.dumps({'intent_id': 20, 'template': 'sell', 'slot': 1002, 'position_id': 1}) + '\n')
    json.dump({'ranking': [{'address': 'lead', 'same_entity': 'g1'}, {'address': 'side', 'same_entity': 'g1'}]}, open(os.path.join(d, 'list.json'), 'w'))
    r = analyse(d, os.path.join(d, 'list.json'), 'L1')
    assert r['landed'] == 6 and r['sends'] == 8 and abs(r['p_fill'] - 0.75) < 1e-9, r
    assert r['distinct_mints_M'] == 5
    assert abs(r['f1_sigma'] - 4 / 6) < 1e-9, r['f1_sigma']       # 1,2,3(side excluded),6 → k=0 same slot
    assert abs(r['f2'] - 1 / 6) < 1e-9 and abs(r['fN'] - 1 / 6) < 1e-9
    assert r['c_hat_measured_sol'] > 0.003, r['c_hat_measured_sol']  # 2.9M buy + 1.005M sell per trip + the failed copy
    assert r['consistency_gate'] is not None and r['closed_rows'] == 6
    assert r['probes']['n'] == 6 and r['real_1sol_phase']['n'] == 0
    print('selftest ok:', {k: r[k] for k in ('landed', 'p_fill', 'distinct_mints_M', 'f1_sigma', 'c_hat_measured_sol', 'e_hat_per_sol_at_1sol', 'LB', 'verdict')})


def main():
    args = sys.argv[1:]
    if '--selftest' in args:
        return selftest()
    if not args:
        print(__doc__)
        return 2
    run = args[0]
    lst = args[args.index('--list') + 1] if '--list' in args else one(os.path.join(run, 'follow_list_at_join.json'))
    rung = args[args.index('--rung') + 1] if '--rung' in args else 'L1'
    since = args[args.index('--since') + 1] if '--since' in args else None
    z = float(args[args.index('--z') + 1]) if '--z' in args else 2.241
    r = analyse(run, lst, rung, z, since)
    rows = r.pop('rows')
    print(json.dumps(r, indent=2, default=str))
    out = os.path.join(run, 'landing_report.json')
    json.dump({**r, 'rows': rows}, open(out, 'w'), indent=1, default=str)
    print(f'\nwritten {out} ({len(rows)} rows)')


if __name__ == '__main__':
    sys.exit(main() or 0)
