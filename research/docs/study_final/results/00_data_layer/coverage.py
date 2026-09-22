#!/usr/bin/env python3
"""Hourly coverage series from observed versus expected slots (DATA_QUALITY_FOR_ANALYSIS.md), never
from row counts. Inputs: status_ticks.tsv (the watchdog's slot clock every ~30 s), gap_events.tsv (the
engine's own voided slot ranges, pump feed), run_forever.log (restarts). Output: coverage_hourly.json/.md.
Expected slots in an hour = slots the clock advanced while the scorer was up (between consecutive ticks
< 300 s apart) + slots lost to downtime (a restart, or a tick gap > 300 s); observed = expected minus
gap slots inside the hour minus downtime slots. dropped = the delta of the dropped-notification counter."""
import csv, json, os, datetime, collections
D = os.path.dirname(os.path.abspath(__file__))
def ts(s): return datetime.datetime.strptime(s[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=datetime.timezone.utc)
ticks = []
for r in csv.DictReader(open(os.path.join(D, "status_ticks.tsv")), delimiter="\t"):
    ticks.append((ts(r["ts"]), int(r["slot"]), int(r["dropped"] or 0), int(r["reconnects"] or 0), int(r["voided"] or 0), int(r["gaps"] or 0)))
ticks.sort()
gaps = []
for r in csv.DictReader(open(os.path.join(D, "gap_events.tsv")), delimiter="\t"):
    if r["feed"] in ("pump", "both"):
        gaps.append((ts(r["ts"]), int(r["from_slot"]), int(r["to_slot"]), int(r["slots"])))
START = ts("2026-09-10T01:32:00"); END = ts("2026-09-16T17:52:30")
V1_FROM = ts("2026-09-15T06:00:00"); CLEAN_UNTIL = ts("2026-09-14T16:00:00"); WINDOW_FROM = ts("2026-09-11T17:52:00")
H = collections.OrderedDict()
def hour_of(t): return t.replace(minute=0, second=0, microsecond=0)
def bucket(t):
    h = hour_of(t)
    if h not in H:
        H[h] = {"expected": 0, "down": 0, "gap": 0, "dropped": 0, "reconnects": 0, "voided": 0, "ticks": 0, "slot_first": None, "slot_last": None}
    return H[h]
prev = None
for t, slot, dropped, rec, voided, ngap in ticks:
    if t < START or t > END: prev = (t, slot, dropped, rec, voided); continue
    b = bucket(t); b["ticks"] += 1; b["slot_last"] = slot
    if b["slot_first"] is None: b["slot_first"] = slot
    if prev is not None:
        pt, ps, pd, pr, pv = prev
        d = slot - ps
        if d > 0:
            # attribute the advance to the hour of t (30-s ticks: fine); a tick gap > 300 s is downtime
            if (t - pt).total_seconds() > 300 or d > 1200:
                b["down"] += d
            b["expected"] += d
        b["dropped"] += max(0, dropped - pd) if dropped >= pd else 0
        b["reconnects"] += max(0, rec - pr)
        b["voided"] += max(0, voided - pv)
    prev = (t, slot, dropped, rec, voided)
for t, f, to, n in gaps:
    if START <= t <= END:
        b = bucket(t); b["gap"] += n
rows = []
for h, b in sorted(H.items()):
    exp = b["expected"]; lost = min(exp, b["down"] + b["gap"]) if exp else 0
    cov = (exp - lost) / exp if exp else None
    flags = []
    if h < WINDOW_FROM: flags.append("before_window")
    if h >= CLEAN_UNTIL: flags.append("after_0914_1600")
    if h >= V1_FROM: flags.append("v1_blind")
    if b["dropped"] > 0: flags.append("dropped_notifications")
    if cov is not None and cov < 0.9: flags.append("coverage<0.9")
    rows.append({"hour": h.strftime("%Y-%m-%dT%H:00Z"), "slot_first": b["slot_first"], "slot_last": b["slot_last"], "expected_slots": exp,
                 "downtime_slots": b["down"], "gap_slots": b["gap"], "coverage": None if cov is None else round(cov, 4),
                 "dropped": b["dropped"], "reconnects": b["reconnects"], "voided": b["voided"], "flags": flags})
json.dump({"definition": __doc__, "hours": rows}, open(os.path.join(D, "coverage_hourly.json"), "w"), indent=1)
with open(os.path.join(D, "coverage_hourly.md"), "w") as fh:
    fh.write("# Hourly coverage (observed vs expected slots)\n\n| hour | expected | downtime | gap | coverage | dropped | reconn | voided | flags |\n|---|---|---|---|---|---|---|---|---|\n")
    for r in rows:
        fh.write(f"| {r['hour']} | {r['expected_slots']} | {r['downtime_slots']} | {r['gap_slots']} | {r['coverage']} | {r['dropped']} | {r['reconnects']} | {r['voided']} | {' '.join(r['flags'])} |\n")
bad = [r for r in rows if r["coverage"] is not None and r["coverage"] < 0.9]
print("hours", len(rows), "hours with coverage < 0.9:", [(r["hour"], r["coverage"]) for r in bad])
tot = sum(r["expected_slots"] for r in rows); lost = sum(min(r["expected_slots"], r["downtime_slots"] + r["gap_slots"]) for r in rows)
print(f"whole run: expected {tot:,} slots, lost {lost:,} ({100*lost/tot:.2f}%)")
for name, lo, hi in (("five-day window", WINDOW_FROM, END), ("clean period", WINDOW_FROM, CLEAN_UNTIL), ("pre-v1", WINDOW_FROM, V1_FROM)):
    sel = [r for r in rows if lo <= ts(r["hour"].replace("Z", ":00")) < hi]
    e = sum(r["expected_slots"] for r in sel); l = sum(min(r["expected_slots"], r["downtime_slots"] + r["gap_slots"]) for r in sel)
    print(f"{name}: {len(sel)} h, expected {e:,}, lost {l:,} ({100*l/max(e,1):.2f}%), dropped {sum(r['dropped'] for r in sel):,}")
