#!/usr/bin/env python3
"""Pre-confirmation coverage from a run's triggers file: per DISTINCT trigger signature, was the
pre-confirmation feed the first to deliver it?  (criterion precondition 2: sighted before the slot ends)
Usage: preconf_coverage.py <triggers_*.jsonl> [--by-hour]
"""
import json, sys, collections
path = sys.argv[1]
first = {}
rows_by_sig = collections.defaultdict(list)
for line in open(path):
    try:
        r = json.loads(line)
    except Exception:
        continue
    if r.get('ev') not in ('trigger', 'listed_sell'):
        continue
    sig = r.get('sig') or ''
    if not sig:
        continue
    rows_by_sig[sig].append((r.get('recv_unix_ns', 0), r.get('stream') or r.get('first_seen'), r.get('lane'), r.get('side'), r.get('slot')))
n = 0; cov = 0; by_lane = collections.Counter(); cov_lane = collections.Counter(); lat = []
both = 0
for sig, rows in rows_by_sig.items():
    rows.sort()
    n += 1
    fs = rows[0][1]
    lane = rows[0][2]
    by_lane[lane] += 1
    if fs == 'Preconf':
        cov += 1; cov_lane[lane] += 1
    feeds = {x[1] for x in rows}
    if 'Preconf' in feeds and 'Laser' in feeds:
        both += 1
        t_pre = min(x[0] for x in rows if x[1] == 'Preconf'); t_las = min(x[0] for x in rows if x[1] == 'Laser')
        lat.append((t_las - t_pre) / 1e6)
print(f"distinct triggers {n}: preconf-first {cov} ({cov / n * 100:.1f}%)" if n else "no triggers")
for l in by_lane:
    print(f"  lane {l}: {cov_lane[l]}/{by_lane[l]} = {cov_lane[l] / by_lane[l] * 100:.1f}%")
if lat:
    lat.sort()
    print(f"seen on both feeds: {both}; laser − preconf lead (ms) p50 {lat[len(lat)//2]:.0f}, p90 {lat[int(len(lat)*0.9)]:.0f}, min {lat[0]:.0f}")
