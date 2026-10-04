#!/usr/bin/env python3
"""21g — his bid as a share of what a position-1 win is worth (batch 11 of the bot, 2026-10-04; the user's decision
"his method, capped", DECISIONS 101 in ~/SYSTEM_LIVE/docs/DECISIONS.md).

For each of his 728 placed copy-lane fills (the join of target_copies.py and
docs/review_2026-10-03/refute/E_relays__E-01_bidsplit.py: target_fill_position_rows.json rows with k set and no `why`,
matched to target_wallet/target_bodies/decoded3.jsonl on the signature's first 12 characters):

  bid   = tip_total + ceil(cu_price x cu_limit / 1e6)   lamports.  cu_limit = his REQUESTED compute-unit limit: Solana
          charges the priority fee on the requested limit, not on the units consumed; the row's own `prio_fee` (the
          chain's fee less the base fee) is checked to equal this on every row.
  win   = his fill's SOL x the position-1 edge per SOL of the fill's rival band, from study 22 §1
          (research/docs/study_final/results/22_edge_only_selection/RESULT.md): 0 / 1 / 2-3 / 4+ others in the
          trigger's slot -> 0.029 / 0.054 / 0.111 / 0.222.  These are OUR hot leads' figures (the bot's population,
          1 SOL, flip, no delay), applied to his fills; his own edge per band is not measured here.
  share = bid / win.

Fill SOL = the instruction's SOL in (the fill rows' `size`, else decoded3 `size` / 1e9 when the quote is SOL).  A fill
whose size is in another quote token (pump's quote-token curves, route direct_pump_buy_exact_quote_in_v2) has no SOL
size and is reported as excluded.  Relay class from the landed copy's tip label: jito -> Jito bundle, helius_sender ->
Helius Sender, node1 -> node1, none (no tip transfer at all) -> no-tip plain, every other label (nozomi, bloom and the
five unidentified 0.0011-SOL relays) -> cheap 0.0011-tip relays.  Band = n_buys0 - 1 others, as target_copies.py.

Quantiles: linear interpolation between order statistics (numpy's default).  SE of a p50: bootstrap over coins (the
cell's mints resampled with replacement, 2,000 draws, seed 20261004).  Stdlib only; read-only inputs.  Writes
bid_shares.json and RESULT_bid_shares.md below the declaration lines already at the top of that file (written before
this script first ran)."""
import collections
import json
import math
import os
import random
import sys

D = os.path.dirname(os.path.abspath(__file__))
SRC = '/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl'
FP = '/home/mdghlas/HFT_system/bot/out/analysis/target_fill_position_rows.json'
EDGE = {'0': 0.029, '1': 0.054, '2-3': 0.111, '4+': 0.222}
BANDS = ['0', '1', '2-3', '4+']
CLASSES = ['Jito bundle', 'Helius Sender', 'node1', 'no-tip plain', 'cheap 0.0011-tip relays']
SEED = 20261004
DRAWS = 2000


def q(v, p):
    v = sorted(v)
    if not v:
        return None
    x = (len(v) - 1) * p
    lo, hi = math.floor(x), math.ceil(x)
    return v[lo] + (v[hi] - v[lo]) * (x - lo)


def boot_se_p50(pairs, rng):
    """pairs = [(mint, share)]; the SE of the p50 by resampling coins."""
    by = collections.defaultdict(list)
    for m, s in pairs:
        by[m].append(s)
    mints = list(by)
    if len(mints) < 2:
        return None
    meds = []
    for _ in range(DRAWS):
        draw = []
        for _ in range(len(mints)):
            draw.extend(by[mints[rng.randrange(len(mints))]])
        meds.append(q(draw, 0.5))
    mu = sum(meds) / len(meds)
    return math.sqrt(sum((m - mu) ** 2 for m in meds) / (len(meds) - 1))


def klass(labels):
    if labels == ('jito',):
        return 'Jito bundle'
    if labels == ('helius_sender',):
        return 'Helius Sender'
    if labels == ('node1',):
        return 'node1'
    if labels == ('none',):
        return 'no-tip plain'
    return 'cheap 0.0011-tip relays'


def band_of(n_buys0):
    o = n_buys0 - 1
    return '0' if o <= 0 else '1' if o == 1 else '2-3' if o <= 3 else '4+'


def main():
    idx = {}
    with open(SRC) as fh:
        for line in fh:
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                continue
            if not r.get('ours') or r.get('kind') != 'buy' or not r.get('signature'):
                continue
            idx[r['signature'][:12]] = r
    rows = json.load(open(FP))
    placed = [r for r in rows if r.get('k') is not None and r.get('why') is None]
    out_rows, excluded = [], collections.Counter()
    prio_checked = prio_bad = 0
    for r in placed:
        d = idx.get(r['sig'][:12])
        if d is None:
            excluded['no decoded row'] += 1
            continue
        labels = tuple(sorted({t.get('label') or 'unlabeled' for t in (d.get('tips') or [])})) or ('none',)
        cu_price, cu_limit = d.get('cu_price') or 0, d.get('cu_limit') or 0
        prio = math.ceil(cu_price * cu_limit / 1e6) if cu_price else 0
        if d.get('prio_fee') is not None:
            prio_checked += 1
            prio_bad += int(prio != d['prio_fee'])
        if r.get('size') is not None:
            size = float(r['size'])
        elif d.get('quote_mint') == 'SOL' and d.get('size'):
            size = d['size'] / 1e9
        else:
            excluded[f"size not in SOL ({d.get('route')})"] += 1
            continue
        if size <= 0:
            excluded['size 0'] += 1
            continue
        band = band_of(r['n_buys0'])
        bid = (d.get('tip_total') or 0) + prio
        win = size * 1e9 * EDGE[band]
        out_rows.append({'mint': r['m'], 'band': band, 'class': klass(labels), 'labels': labels, 'size_sol': size, 'tip': d.get('tip_total') or 0,
                         'prio': prio, 'cu_price': cu_price, 'cu_limit': cu_limit, 'bid': bid, 'win': win, 'share': bid / win,
                         'in_scope': bool(r.get('row_in_scope')), 'attempt': d.get('attempt')})
    rng = random.Random(SEED)

    def cell(rs):
        sh = [x['share'] for x in rs]
        return {'n': len(rs), 'coins': len({x['mint'] for x in rs}), 'p25': q(sh, .25), 'p50': q(sh, .5), 'p75': q(sh, .75),
                'p50_se': boot_se_p50([(x['mint'], x['share']) for x in rs], rng) if rs else None,
                'bid_p50': q([x['bid'] for x in rs], .5), 'tip_p50': q([x['tip'] for x in rs], .5), 'prio_p50': q([x['prio'] for x in rs], .5),
                'size_p50': q([x['size_sol'] for x in rs], .5)}

    res = {'placed': len(placed), 'used': len(out_rows), 'excluded': dict(excluded), 'prio_checked': prio_checked, 'prio_mismatch': prio_bad,
           'edge_by_band': EDGE, 'by_class': {}, 'by_class_in_scope': {}, 'all_classes_by_band': {}}
    for c in CLASSES:
        rs = [x for x in out_rows if x['class'] == c]
        pooled = cell(rs)
        bands = {b: cell([x for x in rs if x['band'] == b]) for b in BANDS}
        ok = [b for b in BANDS if bands[b]['n'] >= 10]
        ratios = {b: bands[b]['p50'] / pooled['p50'] for b in ok} if pooled['p50'] else {}
        constant = bool(ratios) and all(0.5 <= v <= 2.0 for v in ratios.values())
        res['by_class'][c] = {'pooled': pooled, 'bands': bands, 'band_p50_over_pooled': ratios, 'about_constant': constant}
        res['by_class_in_scope'][c] = cell([x for x in rs if x['in_scope']])
    for b in BANDS:
        res['all_classes_by_band'][b] = cell([x for x in out_rows if x['band'] == b])
    res['all'] = cell(out_rows)
    json.dump(res, open(os.path.join(D, 'bid_shares.json'), 'w'), indent=1)

    path = os.path.join(D, 'RESULT_bid_shares.md')
    head = []
    if os.path.exists(path):
        for line in open(path):
            if not line.startswith('**Declared'):
                break
            head.append(line.rstrip('\n'))
    if len(head) != 2:
        sys.exit('RESULT_bid_shares.md must start with its two declaration lines (written before the numbers)')

    def f(x, nd=3):
        return '—' if x is None else f'{x:.{nd}f}'

    L = head + ['', '# 21g — his bid as a share of what a position-1 win is worth (2026-10-04)', '',
                f"Script `bid_shares.py`, numbers `bid_shares.json`. His placed copy-lane fills: {res['placed']}; used {res['used']} "
                f"(size in SOL); excluded: " + ', '.join(f'{k} {v}' for k, v in sorted(res['excluded'].items())) + '. '
                f"Priority fee = ⌈cu_price × cu_limit / 10⁶⌉ on his requested limit, equal to the chain's own fee less the base "
                f"fee on {res['prio_checked'] - res['prio_mismatch']} of {res['prio_checked']} rows. Win = fill SOL × "
                "0.029 / 0.054 / 0.111 / 0.222 by 0 / 1 / 2–3 / 4+ others (OUR hot leads' position-1 edge, study 22 §1, applied "
                "to his fills). Shares as fractions of the win (0.50 = half the win); SE = coin-clustered bootstrap of the p50.", '',
                '## 1. Per relay class, all bands pooled — "his proportions"', '',
                '| relay class (landed copy) | n (coins) | share p25 | share p50 ± SE | share p75 | bid p50 (lamports) | tip p50 | priority p50 | fill p50 (SOL) | about constant across bands? |',
                '|---|---|---|---|---|---|---|---|---|---|']
    for c in CLASSES:
        e = res['by_class'][c]
        p = e['pooled']
        L.append(f"| {c} | {p['n']} ({p['coins']}) | {f(p['p25'])} | {f(p['p50'])} ± {f(p['p50_se'])} | {f(p['p75'])} | {p['bid_p50']:,.0f} | {p['tip_p50']:,.0f} | {p['prio_p50']:,.0f} | {f(p['size_p50'], 2)} | {'yes' if e['about_constant'] else 'no'} |")
    a = res['all']
    L.append(f"| every class | {a['n']} ({a['coins']}) | {f(a['p25'])} | {f(a['p50'])} ± {f(a['p50_se'])} | {f(a['p75'])} | {a['bid_p50']:,.0f} | {a['tip_p50']:,.0f} | {a['prio_p50']:,.0f} | {f(a['size_p50'], 2)} | |")
    L += ['', '## 2. Per relay class and rival band', '',
          '| relay class | band (others) | n (coins) | share p25 | share p50 ± SE | share p75 | p50 ÷ pooled p50 | bid p50 (lamports) |', '|---|---|---|---|---|---|---|---|']
    for c in CLASSES:
        e = res['by_class'][c]
        for b in BANDS:
            x = e['bands'][b]
            if x['n'] == 0:
                L.append(f'| {c} | {b} | 0 | — | — | — | — | — |')
                continue
            r = e['band_p50_over_pooled'].get(b)
            L.append(f"| {c} | {b} | {x['n']} ({x['coins']}) | {f(x['p25'])} | {f(x['p50'])} ± {f(x['p50_se'])} | {f(x['p75'])} | {f(r, 2) if r is not None else 'n < 10'} | {x['bid_p50']:,.0f} |")
    L += ['', '## 3. Every class together, by band (does his bid follow the win?)', '',
          '| band (others) | edge per SOL | n | share p50 ± SE | bid p50 (lamports) | fill p50 (SOL) |', '|---|---|---|---|---|---|']
    for b in BANDS:
        x = res['all_classes_by_band'][b]
        L.append(f"| {b} | {EDGE[b]} | {x['n']} | {f(x['p50'])} ± {f(x['p50_se'])} | {x['bid_p50']:,.0f} | {f(x['size_p50'], 2)} |")
    L += ['', '## 4. The study\'s in-scope rows only (pump curve, SOL quote, not a holder-reward coin), pooled per class', '',
          '| relay class | n (coins) | share p25 | share p50 ± SE | share p75 |', '|---|---|---|---|---|']
    for c in CLASSES:
        x = res['by_class_in_scope'][c]
        L.append(f"| {c} | {x['n']} ({x['coins']}) | {f(x['p25'])} | {f(x['p50'])} ± {f(x['p50_se'])} | {f(x['p75'])} |")
    open(path, 'w').write('\n'.join(L) + '\n')
    print('\n'.join(L))


if __name__ == '__main__':
    main()
