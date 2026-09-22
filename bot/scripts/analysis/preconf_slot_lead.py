#!/usr/bin/env python3
"""Is a pre-confirmation frame EARLY in slot terms?  For every preconf row, compare its slot with the highest
LaserStream slot the bot had already seen at that moment (rows are in arrival order).  Early = its slot is at or
above the backbone's current slot.  Usage: preconf_slot_lead.py <triggers_*.jsonl>"""
import json, sys, collections
hi = 0; n = 0; ahead = collections.Counter(); leads = []
for l in open(sys.argv[1]):
    try: r = json.loads(l)
    except Exception: continue
    s = r.get('slot') or 0; st = r.get('stream')
    if st == 'Laser' and s > hi: hi = s
    if st == 'Preconf' and r.get('ev') in ('trigger', 'listed_sell', 'discard'):
        n += 1; d = s - hi; leads.append(d)
        ahead['same slot as backbone head' if d == 0 else ('ahead by %d' % d if d > 0 else 'behind by %d' % -d)] += 1
leads.sort()
print(f"preconf rows {n}; slot minus backbone head: p10 {leads[len(leads)//10] if leads else '-'}, p50 {leads[len(leads)//2] if leads else '-'}, p90 {leads[int(len(leads)*0.9)] if leads else '-'}")
for k, v in ahead.most_common(8): print(f"  {v:4d} {k}")
