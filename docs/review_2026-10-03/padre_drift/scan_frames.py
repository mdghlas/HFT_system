#!/usr/bin/env python3
"""Extract every transaction carrying a top-level Padre (`term9YPb…`) instruction from one frames
file and write one JSON line per transaction:  run, stream, sig, slot, envelope, the raw wire bytes
(base64), and for WS frames the meta's err / TradeEvents.  Streams the file; keeps nothing else.

    python3 scan_frames.py <frames file> <run label> >> out.jsonl
"""
import base64, json, os, sys, time
from padre_lib import records, parse_tx, PADRE, b58e, trade_events, ParseError

path, label = sys.argv[1], sys.argv[2]
PADRE_B58 = b'term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3'
stream = 'preproc' if '/preproc_' in path else ('ws' if '/ws_' in path else 'other')
n_frames = n_hits = n_fail = 0
MAX_HITS = int(os.environ.get('MAX_HITS', '0'))       # 0 = no cap (the large 2026-09-20 files are sampled)
MAX_SECONDS = float(os.environ.get('MAX_SECONDS', '0'))
t0 = time.time()
for k, unix, mono, slot, pl in records(path, kinds={1, 11}):
    n_frames += 1
    if (MAX_HITS and n_hits >= MAX_HITS) or (MAX_SECONDS and time.time() - t0 > MAX_SECONDS):
        break
    if k == 11:
        if PADRE not in pl or len(pl) <= 73:
            continue
        wire = pl[73:]
        sig = b58e(pl[9:73]); fslot = int.from_bytes(pl[1:9], 'little'); meta = None
    else:
        if PADRE_B58 not in pl:
            continue
        try:
            o = json.loads(pl)
            r = o['params']['result']
            wire = base64.b64decode(r['transaction']['transaction'][0])
            sig = r['signature']; fslot = r.get('slot'); meta = r['transaction'].get('meta')
            txi = r.get('transactionIndex')
        except Exception as e:  # a reply or a frame without a body
            continue
    try:
        tx = parse_tx(wire)
    except ParseError as e:
        n_fail += 1
        print(json.dumps(dict(run=label, stream=stream, sig=sig, parse_error=str(e))))
        continue
    # only transactions with a top-level Padre instruction
    if not any(p < len(tx['keys']) and tx['keys'][p] == PADRE for (p, a, d) in tx['ixs']):
        continue
    n_hits += 1
    row = dict(run=label, stream=stream, sig=sig, slot=fslot, unix=unix, mono=mono, envelope=tx['envelope'],
               wire=base64.b64encode(wire).decode())
    if meta is not None:
        row['err'] = meta.get('err')
        row['txi'] = txi
        row['loaded'] = meta.get('loadedAddresses')
        row['events'] = [dict(ix=i, mint=b58e(t['mint']), is_buy=t['is_buy'], user=b58e(t['user']), sol=t['sol_amount'],
                              tokens=t['token_amount'], fee=t['fee'], creator_fee=t['creator_fee'],
                              quote_mint=b58e(t['quote_mint']) if 'quote_mint' in t else None,
                              quote_amount=t.get('quote_amount'), ix_name=t.get('ix_name'))
                         for i, t in trade_events(meta, tx['keys'])]
        row['pre'] = meta.get('preBalances'); row['post'] = meta.get('postBalances')
        row['inner'] = [dict(index=g.get('index'), ixs=[(ii.get('programIdIndex'), ii.get('accounts'), ii.get('data', '')[:120], ii.get('stackHeight'))
                                                      for ii in g.get('instructions', [])]) for g in meta.get('innerInstructions') or []]
        row['pre_tok'] = meta.get('preTokenBalances'); row['post_tok'] = meta.get('postTokenBalances')
        logs = meta.get('logMessages') or []
        row['padre_ix_names'] = [l.split('Instruction: ', 1)[1] for l in logs if 'Instruction: ' in l][:12]
    print(json.dumps(row))
print(json.dumps(dict(summary=True, path=path, frames=n_frames, padre_tx=n_hits, parse_fail=n_fail)), file=sys.stderr)
