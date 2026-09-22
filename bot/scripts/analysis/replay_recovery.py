#!/usr/bin/env python3
"""What the fixed decoder recovered: the recorded run vs its replay through the fixed binary.

Usage: replay_recovery.py <run_dir> [replay_subdir=replay_fixed]

Compares, per terminal: triggers with a decoded side (the decode gap), ALT counters, acts.
Read-only. Bounded: streams the jsonl files line by line.
"""
import json, sys, collections, os, glob

run = sys.argv[1].rstrip('/')
sub = sys.argv[2] if len(sys.argv) > 2 else 'replay_fixed'
rep = os.path.join(run, sub)

def side_by_terminal(path):
    tot = collections.Counter(); noside = collections.Counter()
    for l in open(path):
        try: r = json.loads(l)
        except: continue
        t = r.get('terminal') or '?'
        tot[t] += 1
        if r.get('side') is None: noside[t] += 1
    return tot, noside

def acts(path):
    n = 0; by = collections.Counter()
    for l in open(path):
        try: r = json.loads(l)
        except: continue
        d = r.get('decision') or 'act'
        by[d] += 1
        if d == 'act': n += 1
    return n, by

def one(pattern):
    f = glob.glob(pattern)
    return f[0] if f else None

tr0 = one(os.path.join(run, 'triggers_*.jsonl')); tr1 = one(os.path.join(rep, 'triggers_*.jsonl'))
de0 = one(os.path.join(run, 'decisions_*.jsonl')); de1 = one(os.path.join(rep, 'decisions_*.jsonl'))
c0 = json.load(open(os.path.join(run, 'counters.json'))); c1 = json.load(open(os.path.join(rep, 'counters.json')))

print(f"RUN    {run}")
print(f"REPLAY {rep}\n")
print("ALT CACHE (the bug):")
for k in ('tables_wanted', 'tables_fetched', 'tables_cached', 'alt_unknown_table', 'alt_resolved_tx', 'alt_resolved_addrs', 'alt_coin_from_table'):
    print(f"  {k:22s} recorded {c0['alt'].get(k, 0):>9,}   replay {c1['alt'].get(k, 0):>9,}")

t0, n0 = side_by_terminal(tr0); t1, n1 = side_by_terminal(tr1)
print(f"\nTRIGGERS: recorded {sum(t0.values()):,}  replay {sum(t1.values()):,}")
print(f"{'terminal':44s} {'rec total':>9s} {'rec noside':>10s} {'rep total':>9s} {'rep noside':>10s}   change")
for t in sorted(set(t0) | set(t1), key=lambda x: -(t0[x] + t1[x]))[:12]:
    a, b, c, d = t0[t], n0[t], t1[t], n1[t]
    pa = b / a * 100 if a else 0; pc = d / c * 100 if c else 0
    print(f"{t[:44]:44s} {a:9,} {b:6,} {pa:3.0f}% {c:9,} {d:6,} {pc:3.0f}%   {'RECOVERED' if b and pc < pa - 5 else ('same' if abs(pc - pa) <= 5 else 'worse?')}")
tot0 = sum(n0.values()); tot1 = sum(n1.values())
print(f"\nDECODE GAP (no side): recorded {tot0:,} of {sum(t0.values()):,} ({tot0/max(sum(t0.values()),1)*100:.1f}%)  ->  replay {tot1:,} of {sum(t1.values()):,} ({tot1/max(sum(t1.values()),1)*100:.1f}%)")

a0, by0 = acts(de0); a1, by1 = acts(de1)
print(f"\nACTS: recorded {a0:,}  replay {a1:,}  ({a1-a0:+,})")
print("verdicts that changed:")
for k in sorted(set(by0) | set(by1)):
    if by0[k] != by1[k]: print(f"  {k:22s} {by0[k]:6,} -> {by1[k]:6,}  ({by1[k]-by0[k]:+,})")
