#!/usr/bin/env python3
"""Scope and split from rows_slim.tsv.gz, by SLOT (the v3-era rows carry no timestamp): counts by era, venue,
lane and scope; the in-scope median slot on the five-day window (trap 2); per-lane medians; the slot bounds of
the clean period, the pre-v1 period, the tails era, the holder-reward quarantine window. Writes scope_and_split.json."""
import gzip, csv, json, os, collections, datetime
D = os.path.dirname(os.path.abspath(__file__))
csv.field_size_limit(1 << 26)
M = json.load(open(os.path.join(D, "slot_marks.json")))
WFROM = M["window_from"]["slot"]; STOP = M["stop"]["slot"]; CLEAN = M["clean_until"]["slot"]; V1 = M["v1_from"]["slot"]; TAILS = M["tails_from"]["slot"]
HR_START = M["hr_start"]["slot"]; HR_FIX = M["hr_fix"]["slot"]
cnt = collections.Counter(); slots_in = {"W": [], "C": []}; hourly = collections.Counter(); hrsrc = collections.Counter()
with gzip.open(os.path.join(D, "rows_slim.tsv.gz"), "rt") as fh:
    for r in csv.DictReader(fh, delimiter="\t"):
        lane = r["lane"]; s = int(r["s"])
        cnt[("rows", r["era"], lane)] += 1
        cnt[("venue", r["venue"], "sol" if r["sol"] == "1" else "quoted")] += 1
        in_window = WFROM <= s <= STOP + 10
        if r["venue"] == "pump_curve" and r["sol"] == "1" and in_window:
            hrsrc[(r["hrsrc"], r["hr"])] += 1
            if r["hrwin"] == "1": cnt[("hr_quarantine_window_rows", lane, "hr=" + r["hr"])] += 1
        if r["in_scope"] != "1": continue
        cnt[("in_scope", "all_archive", lane)] += 1
        if not in_window: cnt[("in_scope", "before_window", lane)] += 1; continue
        cnt[("in_scope", "window", lane)] += 1
        slots_in[lane].append(s)
        ts = int(r["ts"]) if r["ts"] else None
        if ts: hourly[datetime.datetime.fromtimestamp(ts, datetime.timezone.utc).strftime("%Y-%m-%dT%H")] += 1
        if s < CLEAN: cnt[("in_scope", "clean", lane)] += 1
        if s < V1: cnt[("in_scope", "pre_v1", lane)] += 1
        if s >= TAILS: cnt[("in_scope", "tails_era", lane)] += 1
        if r["age"] == "0": cnt[("in_scope", "window_age0", lane)] += 1
allslots = sorted(slots_in["W"] + slots_in["C"])
median = allslots[len(allslots) // 2]
per_lane = {ln: (sorted(v)[len(v) // 2] if v else None) for ln, v in slots_in.items()}
# slot -> utc via the marks' linear rate (3.159 slots/s from the window start)
def utc_of(slot):
    t0 = datetime.datetime(2026, 9, 11, 17, 52, tzinfo=datetime.timezone.utc)
    return (t0 + datetime.timedelta(seconds=(slot - WFROM) / 3.159)).strftime("%Y-%m-%dT%H:%M:%SZ")
out = {"window": {"from_utc": M["window_from"]["utc"], "to_utc": M["stop"]["utc"], "from_slot": WFROM, "to_slot": STOP},
       "median_slot_in_scope": median, "median_utc_approx": utc_of(median), "per_lane_median_slot": per_lane,
       "clean_until": M["clean_until"], "v1_blind_from": M["v1_from"], "tails_from": M["tails_from"],
       "hr_quarantine_window": {"from": M["hr_start"], "to": M["hr_fix"]},
       "n_in_scope_window": len(allslots), "n_first_half": sum(1 for s in allslots if s < median),
       "n_second_half": sum(1 for s in allslots if s > median), "n_at_median": sum(1 for s in allslots if s == median),
       "first_half_hours": (median - WFROM) / 3.159 / 3600, "second_half_hours": (STOP - median) / 3.159 / 3600,
       "hr_label_source_pump_sol_window": {f"{a}|hr={b}": v for (a, b), v in sorted(hrsrc.items())},
       "counts": {"|".join(map(str, k)): v for k, v in sorted(cnt.items(), key=lambda kv: str(kv[0]))},
       "hourly_in_scope_rows_info_only": dict(sorted(hourly.items()))}
json.dump(out, open(os.path.join(D, "scope_and_split.json"), "w"), indent=1)
print(json.dumps({k: v for k, v in out.items() if k not in ("hourly_in_scope_rows_info_only", "counts")}, indent=1))
print("counts:"); [print("  ", k, v) for k, v in out["counts"].items()]
