#!/usr/bin/env python3
"""Test the hypothesis that entries are wallet-following: the u32 'trigger id' in the ComputeBudget tail of the entry buy
identifies a tracked wallet (creator/dev or whale) whose activity triggered the entry.
For each position: tid, creator (create_slots), pre-entry buyers (token_ctx, window [entry-1, entry] before target txi, and whole pre-history in file).
Per tid with >=2 tokens: same creator across tokens? common pre-entry buyer across tokens? Also 0x1c trigger wallets (accounts[19]) vs tid.
Usage: trigger_id_analysis.py positions.json create_slots.json token_ctx norm.jsonl out.json"""
import json, sys, os, collections, struct

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"

def main():
    pos = json.load(open(sys.argv[1])); cs = json.load(open(sys.argv[2])); ctx_dir = sys.argv[3]; norm = sys.argv[4]; out_path = sys.argv[5]
    # 0x1c trigger wallets per tid from norm.jsonl (custom accounts[19]) - stream
    tid_w = collections.defaultdict(collections.Counter)
    for line in open(norm):
        if '"opcode": 28' not in line and '"opcode": 34' not in line:
            continue
        r = json.loads(line)
        if r['fee_payer'] != TARGET or not r.get('custom') or r['custom'].get('opcode') not in (28, 34) or not r.get('cb_tail_hex'):
            continue
        tid = struct.unpack_from('<I', bytes.fromhex(r['cb_tail_hex']), 0)[0]
        accs = r['custom']['accounts']
        w = accs[19] if r['custom']['opcode'] == 28 and len(accs) > 19 else (accs[27] if len(accs) > 27 else None)
        if w: tid_w[tid][w] += 1
    rows = []
    for m, p in pos.items():
        if not p['buys']: continue
        b0 = sorted(p['buys'], key=lambda b: (b['slot'], b['txi'] or 0))[0]
        tail = b0.get('cb_tail_hex')
        tid = struct.unpack_from('<I', bytes.fromhex(tail), 0)[0] if tail and len(tail) >= 8 else None
        c = cs.get(m) or {}
        creator = c.get('creator') or c.get('dev_user') or c.get('signer')
        row = {"mint": m, "tid": tid, "creator": creator, "create_slot": c.get('create_slot'), "entry_slot": b0['slot'], "route": b0['route'], "opcode": b0.get('opcode'), "pump_ix": b0.get('pump_ix'), "pre_buyers": [], "pre_buyers_all": [], "dev_is_pre_buyer": None}
        path = os.path.join(ctx_dir, m + '.json')
        if os.path.exists(path):
            cx = json.load(open(path))
            et = b0['txi'] or 0; es = b0['slot']
            pre = collections.Counter(); pre_all = collections.Counter()
            for t in cx['txs']:
                if t.get('err') is not None or t.get('missing'): continue
                for e in t.get('events', []):
                    if 'sol_amount' not in e or e.get('mint') != m or not e.get('is_buy') or e.get('user') == TARGET: continue
                    before = (t['slot'] < es) or (t['slot'] == es and (t.get('txi') or 0) < et)
                    if not before: continue
                    pre_all[e['user']] += e['sol_amount']
                    if t['slot'] >= es - 1: pre[e['user']] += e['sol_amount']
            row['pre_buyers'] = [u for u, _ in pre.most_common()]
            row['pre_buyers_all'] = [u for u, _ in pre_all.most_common()]
            row['pre_buyer_sol'] = {u: v for u, v in pre.most_common(5)}
            row['dev_is_pre_buyer'] = creator in pre_all if creator else None
        rows.append(row)
    by_tid = collections.defaultdict(list)
    for r in rows:
        if r['tid'] is not None: by_tid[r['tid']].append(r)
    out = {"n_positions": len(rows), "n_tids": len(by_tid), "tokens_per_tid_hist": dict(collections.Counter(min(len(v), 8) for v in by_tid.values()))}
    same_creator = 0; multi = 0; common_prebuyer = 0; common_prebuyer_all = 0; details = []
    creator_tids = collections.defaultdict(set)
    for tid, lst in by_tid.items():
        if len(lst) < 2: continue
        multi += 1
        creators = set(r['creator'] for r in lst if r['creator'])
        if len(creators) == 1 and len([r for r in lst if r['creator']]) == len(lst): same_creator += 1
        sets = [set(r['pre_buyers']) for r in lst if r['pre_buyers']]
        sets_all = [set(r['pre_buyers_all']) for r in lst if r['pre_buyers_all']]
        inter = set.intersection(*sets) if len(sets) == len(lst) and sets else set()
        inter_all = set.intersection(*sets_all) if len(sets_all) == len(lst) and sets_all else set()
        if inter: common_prebuyer += 1
        if inter_all: common_prebuyer_all += 1
        details.append({"tid": tid, "n_tokens": len(lst), "creators": list(creators)[:5], "same_creator": len(creators) == 1, "common_pre_buyers_400ms": list(inter)[:3], "common_pre_buyers_all": list(inter_all)[:3], "x1c_wallets": dict(tid_w[tid].most_common(3)), "routes": dict(collections.Counter(f"{r['route']}|{r['pump_ix']}|{r['opcode']}" for r in lst)), "slot0_share": sum(1 for r in lst if r['create_slot'] == r['entry_slot']) / len(lst)})
    for r in rows:
        if r['creator'] and r['tid'] is not None: creator_tids[r['creator']].add(r['tid'])
    out['multi_token_tids'] = multi; out['same_creator_share'] = same_creator / multi if multi else None
    out['common_pre_buyer_400ms_share'] = common_prebuyer / multi if multi else None; out['common_pre_buyer_anytime_share'] = common_prebuyer_all / multi if multi else None
    out['creators_with_multiple_tids'] = sum(1 for v in creator_tids.values() if len(v) > 1)
    out['creators_total'] = len(creator_tids)
    out['creator_repeat_hist'] = dict(collections.Counter(min(len([r for r in rows if r['creator'] == c]), 6) for c in creator_tids))
    # dev pre-buyer share & 0x1c wallet appears as pre-buyer of direct positions with same tid
    out['dev_is_pre_buyer_share'] = sum(1 for r in rows if r['dev_is_pre_buyer']) / max(1, sum(1 for r in rows if r['dev_is_pre_buyer'] is not None))
    hit = 0; tot = 0
    for tid, lst in by_tid.items():
        ws = set(tid_w[tid])
        if not ws: continue
        for r in lst:
            if r['route'] == 'DIRECT' or r['opcode'] == 14:
                tot += 1
                if ws & set(r['pre_buyers_all']): hit += 1
    out['direct_positions_with_x1c_wallet_of_same_tid_as_pre_buyer'] = {"hit": hit, "of": tot}
    # top tids
    out['top_tids'] = sorted(details, key=lambda d: -d['n_tokens'])[:25]
    # global: most frequent pre-entry buyers across all positions (whale list candidates)
    pb = collections.Counter(); pb_all = collections.Counter()
    for r in rows:
        for u in set(r['pre_buyers']): pb[u] += 1
        for u in set(r['pre_buyers_all']): pb_all[u] += 1
    out['top_pre_buyers_400ms'] = pb.most_common(40)
    out['top_pre_buyers_anytime'] = pb_all.most_common(40)
    out['positions_with_any_top50_prebuyer_400ms'] = sum(1 for r in rows if set(r['pre_buyers']) & set(u for u, _ in pb.most_common(50))) / max(1, sum(1 for r in rows if r['pre_buyers'] is not None))
    out['x1c_trigger_wallets'] = {str(t): dict(c.most_common(2)) for t, c in list(tid_w.items())[:100]}
    json.dump(out, open(out_path, 'w'), indent=1)
    print(json.dumps({k: v for k, v in out.items() if k not in ('top_tids', 'x1c_trigger_wallets', 'top_pre_buyers_anytime')}, indent=1)[:5000])
    print("TOP TIDS:", json.dumps(out['top_tids'][:8], indent=1)[:4000])

main()
