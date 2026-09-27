#!/usr/bin/env python3
"""Where in its slot did a feed deliver our triggers?  The like-for-like scale for feeds recorded at different hours.

Historical runs (LaserStream + pre-confirmations): the `meta` filter's block-meta record for slot S marks the END of
slot S as Helius's LaserStream saw it (all its transactions delivered).  For every listed-wallet trigger (the
detector's rows, per feed, with the arrival stamp): `arrival − t_end(S)` in ms (negative = before the slot's end)
and `arrival − t_end(S−1)` (≈ after the slot's start).

node1 runs (node1 + the WebSocket reference with `slotSubscribe`): the `slotNotification` for slot S+1 marks the
end of slot S at Helius's RPC node (the node moved on to S+1); the same two quantities are computed against it.
The two end-of-slot clocks are different Helius nodes in Frankfurt — state that beside the numbers.

Usage: slot_relative.py <run_out_dir> [--since <stamp>]
"""
import sys, os, glob, gzip, struct, json, collections
sys.path.insert(0, os.path.dirname(__file__))
from buyers_ahead_fees import fields, sub

def records(path):
    opener = gzip.open if path.endswith('.gz') else open
    with opener(path, 'rb') as fh:
        if fh.read(7)[:4] != b'HFTF':
            return
        while True:
            raw = fh.read(4)
            if len(raw) < 4:
                return
            (ln,) = struct.unpack('<I', raw)
            body = fh.read(ln)
            if len(body) < ln:
                return
            yield body[0], struct.unpack('<Q', body[1:9])[0], body[25:]

def pct(v, q):
    v = sorted(v)
    return v[min(len(v) - 1, int(q * len(v)))] if v else None

def main():
    run = sys.argv[1]
    since = sys.argv[sys.argv.index('--since') + 1] if '--since' in sys.argv else None
    # 1. the end-of-slot clock
    end = {}       # slot -> recv_unix_ns of "slot ended"
    src = None
    for fpath in sorted(glob.glob(os.path.join(run, 'frames', 'laser_*.hftf*'))):
        for kind, recv, payload in records(fpath):
            if kind != 3:
                continue
            # SubscribeUpdate.block_meta = field 7 (SubscribeUpdateBlockMeta { slot = 1, ... })
            bm = sub(payload, 7)
            if bm:
                slot = next((v for f, wt, v in fields(bm[0]) if f == 1 and wt == 0), None)
                if slot is not None and slot not in end:
                    end[slot] = recv
                    src = 'LaserStream block meta'
    if not end:
        for fpath in sorted(glob.glob(os.path.join(run, 'frames', 'ws_*.hftf*'))):
            for kind, recv, payload in records(fpath):
                if kind != 1:
                    continue
                if b'slotNotification' not in payload[:200]:
                    continue
                try:
                    j = json.loads(payload)
                    s = j['params']['result']['slot']
                except Exception:
                    continue
                if s - 1 not in end:
                    end[s - 1] = recv        # slot S began at the RPC node = slot S−1 ended there
                    src = 'RPC slotSubscribe (start of the next slot)'
    if not end:
        print('no slot clock in the frames (no block meta, no slotNotification)')
        return
    # 2. the triggers per feed
    per_feed = collections.defaultdict(list)     # stream -> [(arrival − end(S)) ms]
    per_feed_start = collections.defaultdict(list)
    seen = set()
    for path in sorted(glob.glob(os.path.join(run, 'triggers_*.jsonl'))):
        if since and os.path.basename(path) < f'triggers_{since}.jsonl':
            continue
        for line in open(path):
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                continue
            if r.get('ev') != 'trigger' or not r.get('sig') or str(r.get('side')).lower() != 'buy':
                continue
            st = r.get('stream') or r.get('first_seen')
            key = (r['sig'], st)
            if key in seen:
                continue
            seen.add(key)
            s = r.get('slot'); t = r.get('recv_unix_ns', 0)
            if s in end:
                per_feed[st].append((t - end[s]) / 1e6)
            if s - 1 in end:
                per_feed_start[st].append((t - end[s - 1]) / 1e6)
    print(f'slot clock: {src}; slots with an end mark: {len(end)}')
    print('feed        n     arrival − END of its slot (ms): p10 / p50 / p90 (negative = before the end)   | arrival − end of the PREVIOUS slot (≈ after the start): p50')
    for st, v in sorted(per_feed.items()):
        vs = per_feed_start.get(st, [])
        print(f'{st:10} {len(v):5}   {pct(v, .1):8.0f} / {pct(v, .5):6.0f} / {pct(v, .9):6.0f}                                  | {pct(vs, .5) if vs else float("nan"):6.0f}')

if __name__ == '__main__':
    main()
