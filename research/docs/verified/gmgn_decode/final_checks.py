#!/usr/bin/env python3
"""Remaining measurements:
 - which GMGN program carries the follow list's gmgn-routed triggers, by venue
 - GMGNreQc: is u64@8 the sold base amount on sells?
 - GMgnVFR8: over-balance sell behaviour, clamping, v1 envelope share
"""
import gzip, json, os, collections
import idl

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
G2 = "GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"
PUMP, AMM = idl.PUMP, idl.AMM
out = {}

# ---- 1. attribution of the archive's gmgn triggers -------------------------
rows = [json.loads(l) for l in gzip.open(os.path.join(HERE, "rows_decoded_rows.jsonl.gz"), "rt")]
bod = {}
for l in gzip.open(os.path.join(HERE, "bodies_rows.jsonl.gz"), "rt"):
    b = json.loads(l)
    bod[b["sig"]] = b["row"]
att = collections.Counter()
for r in rows:
    venue = (bod.get(r["sig"]) or {}).get("venue")
    att[(venue, "GMgnVFR8" if r["prog"] == G1 else "GMGNreQc")] += 1
out["archive_gmgn_triggers_by_venue_and_program"] = {
    "%s / %s" % k: v for k, v in sorted(att.items(), key=lambda kv: -kv[1])}
out["archive_gmgn_triggers_sampled"] = len(rows)

# ---- 2. GMGNreQc sells ----------------------------------------------------
g2 = [json.loads(l) for l in gzip.open(os.path.join(HERE, "rows_decoded_g2.jsonl.gz"), "rt")]
g2 += [r for r in rows if r["prog"] == G2]
c = collections.Counter()
for r in g2:
    if r["err"]:
        continue
    legs = [i for i in r["inner"] if i["program"] in (PUMP, AMM) and i.get("name")]
    if not legs:
        continue
    sells = [i for i in legs if i["name"] in ("sell", "sell_v2")]
    buys = [i for i in legs if i["name"] not in ("sell", "sell_v2")]
    a = r["u64_at"].get("8")
    if sells and not buys:
        c["_sell_routes"] += 1
        f = sells[0]["args"]
        v = f.get("base_amount_in", f.get("amount"))
        c["u64@8 == sold base amount"] += (a == v)
        c["u64@8 >= sold base amount"] += (a >= v)
        c["single leg"] += (len(legs) == 1)
    elif buys and not sells:
        c["_buy_routes"] += 1
        f = buys[0]["args"]
        v = f.get("spendable_quote_in", f.get("spendable_sol_in", f.get("amount")))
        c["u64@8 == first buy leg input"] += (a == v)
out["gmgnreqc_size_at_offset_8"] = dict(c)

# ---- 3. GMgnVFR8 failures and clamping ------------------------------------
g1rows = [json.loads(l) for l in gzip.open(os.path.join(HERE, "rows_decoded_g1.jsonl.gz"), "rt")]
c2 = collections.Counter()
fails = []
for r in g1rows:
    c2["version_" + str(r["version"])] += 1
    if r["err"]:
        c2["failed_" + ("buy" if r["disc"] == "66063d1201daebea" else "sell")] += 1
        fails.append({"sig": r["sig"], "disc": r["disc"], "a1": r["u64_at"].get("8"),
                      "a2": r["u64_at"].get("16")})
out["gmgnvfr8_versions_and_failures"] = dict(c2)
out["gmgnvfr8_failed_examples"] = fails[:8]

print(json.dumps(out, indent=1))
json.dump(out, open(os.path.join(HERE, "final_checks.json"), "w"), indent=1)
