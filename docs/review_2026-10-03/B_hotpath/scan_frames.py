#!/usr/bin/env python3
"""Scan one .hftf.gz file (streaming, low memory): record counts and sizes by kind, the kind-5
(chain read) payload sizes and methods, and the burstiness of the market records: for each record,
how many records of the same file arrived within the previous 1 ms / 5 ms (recv_mono_ns), which
is the queue a single consumer would face if each record cost X us.  Usage: scan_frames.py FILE [X_us]"""
import gzip, struct, sys, collections, json, bisect
path = sys.argv[1]
cost_us = float(sys.argv[2]) if len(sys.argv) > 2 else 30.0
f = gzip.open(path, 'rb')
pre = f.read(7)
assert pre[:4] == b'HFTF', pre
by_kind = collections.Counter(); bytes_kind = collections.Counter()
k5 = []
monos = []
while True:
    h = f.read(4)
    if len(h) < 4: break
    (ln,) = struct.unpack('<I', h)
    fixed = f.read(25)
    kind = fixed[0]; unix, mono, slot = struct.unpack('<QQQ', fixed[1:25])
    payload = f.read(ln - 25)
    by_kind[kind] += 1; bytes_kind[kind] += len(payload)
    if kind == 5:
        meth = ''
        try:
            j = json.loads(payload)
            meth = (j.get('request') or {}).get('method') or j.get('method') or str(list(j.keys())[:4])
        except Exception:
            meth = '?'
        k5.append((len(payload), meth))
    if kind in (1, 3, 11, 2, 10):
        monos.append(mono)
print('records by kind', dict(by_kind))
print('mean bytes by kind', {k: bytes_kind[k] // max(1, by_kind[k]) for k in by_kind})
print('kind-5 (chain reads):', len(k5), 'max bytes', max([s for s, _ in k5] or [0]), collections.Counter(m for _, m in k5).most_common(8))
print('kind-5 sizes', sorted(s for s, _ in k5)[-10:])
monos.sort()
if len(monos) > 2:
    dur = (monos[-1] - monos[0]) / 1e9
    print('market records %d over %.0f s = %.1f/s' % (len(monos), dur, len(monos) / dur))
    # simulated single-consumer queue wait at cost_us per record (FIFO, service starts at arrival)
    free_at = 0; waits = []
    for m in monos:
        start = max(m, free_at)
        waits.append(start - m)
        free_at = start + cost_us * 1000
    waits.sort()
    q = lambda p: waits[int((len(waits) - 1) * p)] / 1000
    print('simulated queue wait at %.0f us/record: p50 %.1f us, p90 %.1f us, p99 %.1f us, max %.1f us, share waiting>0: %.3f' % (cost_us, q(.5), q(.9), q(.99), q(1), sum(1 for w in waits if w > 0) / len(waits)))
    gaps = [monos[i] - monos[i - 1] for i in range(1, len(monos))]
    gaps.sort()
    g = lambda p: gaps[int((len(gaps) - 1) * p)] / 1000
    print('inter-arrival us: p10 %.1f p50 %.1f p90 %.1f; share < 50 us: %.3f' % (g(.1), g(.5), g(.9), sum(1 for x in gaps if x < 50000) / len(gaps)))
