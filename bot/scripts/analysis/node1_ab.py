#!/usr/bin/env python3
"""node1 Tx Stream against Helius's WebSocket (processed) on the same 200 accounts (2026-09-23, the 1-hour trial).
Reads the run's triggers_*.jsonl (the detector's rows: every listed-wallet pump trade, per feed, with the arrival
stamp) and counters.json.  Per distinct signature: first arrival per feed; the lead of node1 over the WebSocket;
coverage of each feed; and, from the frames, node1's datagram rate and how much of it was our wallets' pump trades.
Usage: node1_ab.py <run_out_dir>
"""
import sys, os, glob, json, collections

def pct(v, q):
    v = sorted(v)
    return v[min(len(v) - 1, int(q * len(v)))] if v else None

def main():
    run = sys.argv[1]
    rows = collections.defaultdict(dict)   # sig -> {stream: (recv_ns, slot, lane, side, ev)}
    for path in sorted(glob.glob(os.path.join(run, 'triggers_*.jsonl'))):
        for line in open(path):
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                continue
            if r.get('ev') not in ('trigger', 'listed_sell', 'duplicate_feed') or not r.get('sig'):  # duplicate_feed = the second feed's copy (bot, 2026-09-30)
                continue
            st = r.get('stream') or r.get('first_seen')
            t = r.get('recv_unix_ns', 0)
            cur = rows[r['sig']].get(st)
            if cur is None or t < cur[0]:
                rows[r['sig']][st] = (t, r.get('slot'), r.get('lane'), r.get('side'), r.get('ev'))
    n = len(rows)
    both = [(s, d['Node1'], d['Ws']) for s, d in rows.items() if 'Node1' in d and 'Ws' in d]
    node1_only = [s for s, d in rows.items() if 'Node1' in d and 'Ws' not in d]
    ws_only = [s for s, d in rows.items() if 'Ws' in d and 'Node1' not in d]
    print(f'distinct listed-wallet pump trades seen: {n}; on both feeds {len(both)}; node1 only {len(node1_only)}; websocket only {len(ws_only)}')
    if both:
        lead = [(w[0] - a[0]) / 1e6 for _, a, w in both]
        first = sum(1 for x in lead if x > 0)
        print(f'  websocket arrival − node1 arrival (ms): p10 {pct(lead, .1):.1f}  p50 {pct(lead, .5):.1f}  p90 {pct(lead, .9):.1f}  min {min(lead):.1f}  max {max(lead):.1f}; node1 first on {first}/{len(both)}')
        for lane in ('W', 'C'):
            l = [(w[0] - a[0]) / 1e6 for _, a, w in both if a[2] == lane]
            if l:
                print(f'    lane {lane}: n {len(l)}, p50 {pct(l, .5):.1f} ms, p90 {pct(l, .9):.1f} ms')
        buys = [(w[0] - a[0]) / 1e6 for _, a, w in both if str(a[3]).lower() == 'buy']
        if buys:
            print(f'    BUY triggers only: n {len(buys)}, p50 {pct(buys, .5):.1f} ms, p90 {pct(buys, .9):.1f} ms')
        same_slot = sum(1 for _, a, w in both if a[1] == w[1])
        print(f'  same slot on both feeds: {same_slot}/{len(both)}')
    cpath = os.path.join(run, 'counters.json')
    if os.path.exists(cpath):
        c = json.load(open(cpath))
        ing = c.get('ingest', c)
        print(f"  node1 datagrams {ing.get('frames_node1')} ({ing.get('bytes_node1', 0) / 1e6:.1f} MB); triggers first on node1 {ing.get('triggers_first_node1')}, on the websocket {ing.get('triggers_first_ws')}")
    # node1-only rows: the trades the websocket never delivered (or delivered after the window)
    if node1_only:
        print(f'  node1-only signatures (first 5): ' + ', '.join(s[:12] for s in node1_only[:5]))
    json.dump({'distinct': n, 'both': len(both), 'node1_only': len(node1_only), 'ws_only': len(ws_only),
               'lead_ms': [(w[0] - a[0]) / 1e6 for _, a, w in both]}, open(os.path.join(run, 'node1_ab.json'), 'w'))

if __name__ == '__main__':
    main()
