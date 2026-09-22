#!/usr/bin/env python3
"""Fee / tip / multicast first pass over norm_slim.jsonl (TARGET-paid only, streaming into a compact list).
Usage: analyze_fees2.py norm_slim.jsonl fees.json"""
import json, sys, collections, struct, statistics

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"

def u64(h, o):
    return struct.unpack_from('<Q', bytes.fromhex(h), o)[0]

def pct(xs, p):
    if not xs:
        return None
    xs = sorted(xs)
    k = (len(xs) - 1) * p
    f = int(k); c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

HELIUS = {"4ACfpUFoaSD9bfPdeu6DBt89gB6ENTeHBXCAi87NhDEE", "D2L6yPZ2FmmmTKPgzaMKdhu6EWZcTpLy1Vhx8uvZe7NZ", "9bnz4RShgq1hAnLnZbP8kbgBg1kEmcJBYQq3gQbmnSta", "5VY91ws6B2hMmBFRsXkoAAdsPHBJwRfBht4DXox3xkwn", "2nyhqdwKcJZR2vcqCyrYsaPVdAnFoJjiksCXJ7hfEYgD", "2q5pghRs6arqVjRvT5gfgWfWcHWmw1ZuCzphgd5KfWGJ", "wyvPkWjVZz1M8fHQnMMCDTQDbkManefNNhweYk5WkcF", "3KCKozbAaF75qEU33jtzozcJ29yJuaLJTy2jFdzUY8bT", "4vieeGHPYPG2MmyPRcYjdiDmmhN3ww7hsFNap8pVN3Ey", "4TQLFNWK8AovT1gFvda5jfw2oJeRMKEmw7aH6MGBJ3or"}
JITO = {"96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5", "HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe", "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY", "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49", "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh", "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt", "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL", "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT"}
TREASURY = {"9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns", "GBXnrHXZENJZrpCHjSX177XR78e9Pmjmawp2ZukiJcv6", "3UEJbmddD8zWDKUKZQieGQwTEXrHhyy3MXbsNk6pZFnq"}

def relay_of(a):
    if a.startswith("node1"): return "node1"
    if a in HELIUS: return "helius_sender"
    if a in JITO: return "jito"
    if a in TREASURY: return "treasury"
    al = a.lower()
    if a.startswith("TEMPaMe") or a.startswith("noz"): return "nozomi"
    if a.startswith("LandXXx"): return "LandXXx"
    if a.startswith("J4cL8c22"): return "J4cL8c22"
    if al.startswith("b1oom"): return "bloom"
    if a.startswith("Sp1x"): return "Sp1x"
    if al.startswith("ste11"): return "ste11"
    if al.startswith("astr"): return "astralane"
    if al.startswith("bna"): return "BNA"
    if a.startswith("DiTm"): return "DiTm"
    return "other:" + a[:6]

def main():
    recs = []
    for line in open(sys.argv[1]):
        r = json.loads(line)
        if r['fee_payer'] != TARGET:
            continue
        c = r.get('custom'); d = r.get('direct')
        recs.append({"sig": r['sig'], "slot": r['slot'], "txi": r.get('txi'), "err": r['err'], "fee": r['fee'], "cu": r['cu'], "n_signers": r['n_signers'], "shape": r['shape'],
                     "cu_limit": r.get('cu_limit'), "cu_price": r.get('cu_price'), "cb_tail_hex": r.get('cb_tail_hex'), "nonce": r.get('nonce'), "tips": r.get('tips') or [],
                     "seeded": r.get('seeded'), "side": r.get('side'), "route": r['route'], "pump_ix": r.get('pump_ix'), "mint": r.get('mint') or (c or {}).get('mint_acct2'),
                     "lighthouse": r.get('lighthouse'), "custom": ({"opcode": c['opcode'], "data_hex": c['data_hex'], "data_len": c['data_len'], "prog": c['prog']} if c else None),
                     "direct": ({"ix": d.get('ix'), "args_hex": d.get('args_hex')} if d else None), "custom_logs": r.get('custom_logs')[:3], "close": r.get('close_account') is not None})
    recs.sort(key=lambda r: (r['slot'], r['txi'] or 0))
    out = {"n_target_txs": len(recs)}
    intents = collections.defaultdict(list)
    for r in recs:
        if not r.get('side') and not (r['custom'] and r['custom']['opcode'] in (7, 9, 31)):
            continue
        side = r['side'] or 'SELL'
        if r['custom']:
            core = ("CUSTOM", r['custom']['opcode'], r['custom']['data_hex'])
        elif r['direct']:
            core = ("DIRECT", r['direct'].get('ix'), r['direct'].get('args_hex'))
        else:
            continue
        intents[(r['mint'], side, core)].append(r)
    copies_hist = collections.Counter(); landed_relay = collections.Counter(); landed_relay_by_side = collections.defaultdict(collections.Counter)
    copies_by_side = collections.defaultdict(list); relay_mix = collections.Counter(); per_intent = []
    for k, lst in intents.items():
        n = len(lst); ok = [r for r in lst if r['err'] is None]; side = k[1]
        copies_hist[min(n, 40)] += 1; copies_by_side[side].append(n)
        relays = tuple(sorted(set(relay_of(t['to']) for r in lst for t in r['tips'])))
        relay_mix[(side, relays)] += 1
        for r in ok:
            for t in r['tips']:
                landed_relay[relay_of(t['to'])] += 1; landed_relay_by_side[side][relay_of(t['to'])] += 1
            if not r['tips']:
                landed_relay['no_tip'] += 1; landed_relay_by_side[side]['no_tip'] += 1
        slots = sorted(r['slot'] for r in lst)
        per_intent.append({"side": side, "route": k[2][0], "op": k[2][1], "copies": n, "ok": len(ok), "slot_span": slots[-1] - slots[0]})
    out['intents_total'] = len(intents)
    out['copies_hist'] = dict(copies_hist)
    out['copies_by_side_stats'] = {s: {"n": len(v), "mean": statistics.mean(v), "p50": pct(v, .5), "p90": pct(v, .9), "max": max(v)} for s, v in copies_by_side.items()}
    out['landed_relay'] = dict(landed_relay)
    out['landed_relay_by_side'] = {s: dict(c) for s, c in landed_relay_by_side.items()}
    out['relay_mix_per_intent_top'] = [(list(k), v) for k, v in relay_mix.most_common(25)]
    out['intent_multi_ok'] = sum(1 for i in per_intent if i['ok'] > 1)
    out['intent_slot_span_hist'] = dict(collections.Counter(min(i['slot_span'], 20) for i in per_intent))
    tip_by_relay = collections.defaultdict(list); tip_by_relay_side = collections.defaultdict(list)
    for r in recs:
        for t in r['tips']:
            tip_by_relay[relay_of(t['to'])].append(t['lamports'])
            tip_by_relay_side[(relay_of(t['to']), r.get('side'), r['route'])].append(t['lamports'])
    out['tip_by_relay'] = {k: {"n": len(v), "min": min(v), "p50": pct(v, .5), "p90": pct(v, .9), "max": max(v), "distinct": len(set(v)), "top": collections.Counter(v).most_common(6)} for k, v in tip_by_relay.items()}
    out['tip_by_relay_side_route'] = {"|".join(map(str, k)): {"n": len(v), "p50": pct(v, .5), "p90": pct(v, .9), "max": max(v), "top": collections.Counter(v).most_common(5)} for k, v in tip_by_relay_side.items()}
    out['tips_per_tx_hist'] = dict(collections.Counter(len(r['tips']) for r in recs if r.get('side')))
    pf = collections.defaultdict(list)
    for r in recs:
        if not r.get('side'):
            continue
        prio = (r['fee'] or 0) - 5000 * r['n_signers']
        pf[(r['side'], r['route'], (r.get('pump_ix') or ''), 'OK' if r['err'] is None else 'FAIL')].append(prio)
    out['priority_fee_lamports'] = {"|".join(map(str, k)): {"n": len(v), "zero_share": sum(1 for x in v if x <= 1) / len(v), "p50": pct(v, .5), "p75": pct(v, .75), "p90": pct(v, .9), "p99": pct(v, .99), "max": max(v)} for k, v in pf.items()}
    cu = collections.defaultdict(list)
    for r in recs:
        if r.get('side'):
            cu[(r['side'], r['route'], r.get('pump_ix') or '', r['err'] is None)].append((r['cu_limit'], r['cu_price'], r['cu']))
    out['cu_by_kind'] = {}
    for k, v in cu.items():
        lim = [x[0] for x in v if x[0]]; pr = [x[1] for x in v if x[1]]; used = [x[2] for x in v if x[2]]; ratio = [x[0] / x[2] for x in v if x[0] and x[2]]
        out['cu_by_kind']["|".join(map(str, k))] = {"n": len(v), "limit_top": collections.Counter(lim).most_common(8), "limit_distinct": len(set(lim)), "price_p50": pct(pr, .5), "price_p90": pct(pr, .9), "price_max": max(pr) if pr else None, "price_share": len(pr) / len(v), "used_p50": pct(used, .5), "used_max": max(used) if used else None, "limit_over_used_p50": pct(ratio, .5), "limit_over_used_min": min(ratio) if ratio else None}
    dl = collections.defaultdict(list)
    for r in recs:
        if r['lighthouse']:
            dl[('lighthouse', r['route'])].append(r['lighthouse'] - r['slot'])
        c = r['custom']
        if c and c['opcode'] in (14, 28, 34) and c['data_len'] >= 9:
            dl[('custom', c['opcode'])].append(u64(c['data_hex'], 1) - r['slot'])
    out['deadline_minus_landing_hist'] = {"|".join(map(str, k)): dict(collections.Counter(v).most_common(12)) for k, v in dl.items()}
    dlf = collections.defaultdict(list)
    for k, lst in intents.items():
        first = min(r['slot'] for r in lst); r0 = lst[0]
        if r0['lighthouse']:
            dlf['lighthouse'].append(r0['lighthouse'] - first)
        c = r0['custom']
        if c and c['opcode'] in (14, 28, 34) and c['data_len'] >= 9:
            dlf[f'custom_{c["opcode"]}'].append(u64(c['data_hex'], 1) - first)
    out['deadline_minus_first_landing_hist'] = {k: dict(collections.Counter(v).most_common(12)) for k, v in dlf.items()}
    out['nonce_accounts'] = dict(collections.Counter(r['nonce'] for r in recs if r['nonce']))
    nonce_per_intent = collections.Counter()
    for k, lst in intents.items():
        ns = set(r['nonce'] for r in lst if r['nonce'])
        if ns: nonce_per_intent[len(ns)] += 1
    out['distinct_nonces_per_intent_hist'] = dict(nonce_per_intent)
    out['nonce_use_by_shape'] = {"|".join(map(str, k)): v for k, v in collections.Counter((r['side'], r['route'], r['nonce'] is not None, r['lighthouse'] is not None) for r in recs if r.get('side')).items()}
    out['cb_tail_examples'] = collections.Counter(r['cb_tail_hex'] for r in recs if r.get('cb_tail_hex')).most_common(10)
    out['cb_tail_len_hist'] = dict(collections.Counter(len(r['cb_tail_hex']) // 2 for r in recs if r.get('cb_tail_hex')))
    out['errors_by_shape'] = [(k[0], k[1], v) for k, v in collections.Counter((r['shape'], json.dumps(r['err'])) for r in recs).most_common(40)]
    out['custom_logs_by_err'] = [(k[0], list(k[1]), v) for k, v in collections.Counter((json.dumps(r['err']), tuple(r['custom_logs'][:3])) for r in recs if r['custom'] or r['lighthouse']).most_common(30)]
    out['seed_space_owner'] = {"|".join(map(str, k)): v for k, v in collections.Counter((r['seeded']['space'], r['seeded']['owner'][:5], r['seeded']['lamports']) for r in recs if r['seeded']).items()}
    out['seed_len_hist'] = dict(collections.Counter(len(r['seeded']['seed']) for r in recs if r['seeded']))
    # totals
    out['totals_lamports'] = {"fees": sum(r['fee'] or 0 for r in recs), "tips_all": sum(t['lamports'] for r in recs for t in r['tips'] if relay_of(t['to']) != 'treasury'),
                              "treasury_sweeps": sum(t['lamports'] for r in recs for t in r['tips'] if relay_of(t['to']) == 'treasury'),
                              "tips_landed_txs": sum(t['lamports'] for r in recs if r['err'] is None for t in r['tips'] if relay_of(t['to']) != 'treasury'),
                              "fees_failed_txs": sum(r['fee'] or 0 for r in recs if r['err'] is not None)}
    json.dump(out, open(sys.argv[2], 'w'), indent=1, default=str)
    print(json.dumps(out, indent=1, default=str)[:15000])

main()
