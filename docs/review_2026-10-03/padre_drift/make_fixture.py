#!/usr/bin/env python3
"""Build `bot/tests/fixtures/padre_route_fee_20261003.jsonl` (written HERE as fixture.jsonl; the
diff adds it to the tree): four REAL v1 Padre Route transactions of 2026-10-03, one per form, with
their recorded wire bytes (the WS `transaction[0]` base64, byte-exact) and the numbers the test
asserts against, all read from the same frame's meta (TradeEvent, fee-wallet balance, token balances).

    python3 make_fixture.py today_padre.jsonl bot_padre_rows_mapped.json > fixture.jsonl
"""
import base64, json, sys
from padre_lib import parse_tx, key_of, b58e, PADRE, WSOL, PADRE_ROUTE_DISC, padre_nonce, u64_at, bonding_curve, b58d

rows = [json.loads(l) for l in open(sys.argv[1]) if l.startswith('{"run"')]
ws = {}
for r in rows:
    if r['stream'] == 'ws' and r.get('err') is None:
        ws.setdefault(r['sig'], r)
mapped = json.load(open(sys.argv[2]))
discarded_sells = [m['sig'] for m in mapped if m['ev'] == 'discard' and m['stream'] == 'ws' and any('len 51, 36' in e for e in m['exits'])]

def route(tx):
    for i, (p, acc, d) in enumerate(tx['ixs']):
        if key_of(tx, p) == PADRE and d[:8] == PADRE_ROUTE_DISC:
            return i, acc, d
    raise SystemExit('no route')

def record(form, sig):
    r = ws[sig]
    wire = base64.b64decode(r['wire'])
    tx = parse_tx(wire)
    i, acc, d = route(tx)
    keys = [key_of(tx, a) for a in acc]
    n = len(acc)
    buy = len(d) == 60
    bps = int.from_bytes(d[len(d) - 5:len(d) - 3], 'little')
    evs = [e for e in r['events'] if e['ix'] == i]
    assert len(evs) == 1, (form, sig)
    e = evs[0]
    lta_i = 8 if buy else 13
    mint = keys[9] if buy else keys[11]
    # the lead's token account: verified from the frame's own token balances
    lta = keys[lta_i]
    tb = [t for t in (r.get('post_tok') or []) if t['accountIndex'] == acc[lta_i]]
    assert tb and tb[0]['mint'] == b58e(mint) and tb[0]['owner'] == b58e(keys[0]), (form, 'lta')
    assert bonding_curve(mint) == keys[11 if buy else 9], (form, 'pda')
    fee_wallet = keys[n - 4] if bps else None
    fee_lamports = (r['post'][acc[n - 4]] - r['pre'][acc[n - 4]]) if bps else 0
    declared = u64_at(d, 14 if buy else 30)
    if buy:
        assert declared - declared * bps // 10000 == e['sol'] + e['fee'] + e['creator_fee'], (form, 'size rule')
        assert fee_lamports == declared * bps // 10000, (form, 'fee credit')
    else:
        assert declared == e['tokens'], (form, 'sell size')
    src = [x for x in rows if x['sig'] == sig and x['stream'] == 'ws'][0]
    return dict(form=form, signature=sig, slot=r['slot'], recorded_in='bot/out_tiers_smoke/%s/frames (ws, kind 1)' % src['run'],
                envelope=tx['envelope'], route_ix=i, data_len=len(d), n_accounts=n, fee_bps=bps, declared=declared,
                nonce=padre_nonce(tx), lead_token_account=b58e(lta), fee_wallet=b58e(fee_wallet) if fee_wallet else None,
                fee_wallet_lamports=fee_lamports,
                trade_event=dict(mint=e['mint'], user=e['user'], is_buy=e['is_buy'], sol_amount=e['sol'], token_amount=e['tokens'],
                                 fee=e['fee'], creator_fee=e['creator_fee'], quote_mint=e['quote_mint']),
                wire_b64=r['wire'])

def first(pred):
    for sig, r in ws.items():
        tx = parse_tx(base64.b64decode(r['wire']))
        i, acc, d = route(tx) if any(key_of(tx, p) == PADRE and dd[:8] == PADRE_ROUTE_DISC for p, a, dd in tx['ixs']) else (None, None, None)
        if d is not None and pred(tx, acc, d) and len([e for e in r['events'] if e['ix'] == i]) == 1:
            return sig
    raise SystemExit('none')

picks = [
    ('buy_fee', '5mrwnUMyPBbMzMjpbqsBDmMVQ6BignviYP3bFiiMxokLzCF3eLVdi12NvZHv4xVgwMQEZG5AYqHBkaiH59FWXr4x'),
    ('sell_fee', next(s for s in discarded_sells if s in ws and len([e for e in ws[s]['events'] if e['ix'] == 1]) == 1)),
    ('buy_nofee_v1', first(lambda tx, acc, d: tx['envelope'] == 'v1' and len(d) == 60 and len(acc) == 36)),
    ('sell_nofee_v1', first(lambda tx, acc, d: tx['envelope'] == 'v1' and len(d) == 51 and len(acc) == 33)),
]
for form, sig in picks:
    print(json.dumps(record(form, sig)))
