#!/usr/bin/env python3
"""GMgnVFR8 (the pump.fun bonding-curve proxy): exact byte layout, the relation
of each top-level u64 to the inner pump CPI args and the TradeEvent, and the
account map including the two accounts beyond pump's own sixteen."""
import gzip, json, os, sys, collections, fractions

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
BUY, SELL = "66063d1201daebea", "33e685a4017f83ad"
PUMP_BUY_ACCTS = ['global', 'fee_recipient', 'mint', 'bonding_curve', 'associated_bonding_curve',
                  'associated_user', 'user', 'system_program', 'token_program', 'creator_vault',
                  'event_authority', 'program', 'global_volume_accumulator',
                  'user_volume_accumulator', 'fee_config', 'fee_program']
PUMP_SELL_ACCTS = ['global', 'fee_recipient', 'mint', 'bonding_curve', 'associated_bonding_curve',
                   'associated_user', 'user', 'system_program', 'creator_vault', 'token_program',
                   'event_authority', 'program', 'fee_config', 'fee_program']

rows = []
for p in sys.argv[1:]:
    for l in gzip.open(p, "rt"):
        r = json.loads(l)
        if r["prog"] == G1:
            rows.append(r)

def pix(r):
    for i in r["inner"]:
        if i["program"] == PUMP and i.get("name") in ("buy", "sell"):
            return i
    return None

def ev(r):
    for e in r["events"]:
        if e["name"] == "TradeEvent":
            return e["fields"]
    return None

out = {}
for side, disc, names in (("buy", BUY, PUMP_BUY_ACCTS), ("sell", SELL, PUMP_SELL_ACCTS)):
    rs = [r for r in rows if r["disc"] == disc]
    ok = [r for r in rs if not r["err"] and pix(r)]
    ent = {"n_total": len(rs), "n_failed": sum(1 for r in rs if r["err"]),
           "n_decoded": len(ok), "dlen": dict(collections.Counter(r["dlen"] for r in rs)),
           "naccts": dict(collections.Counter(r["naccts"] for r in rs))}

    c = collections.Counter()
    ratios = []
    samples = []
    for r in ok:
        a1 = r["u64_at"]["8"]; a2 = r["u64_at"]["16"]
        ix = pix(r); a = ix["args"]; e = ev(r)
        c["_n"] += 1
        if side == "buy":
            c["a1 == inner.max_sol_cost"] += (a1 == a.get("max_sol_cost"))
            c["a1 >= inner.max_sol_cost"] += (a1 >= (a.get("max_sol_cost") or 0))
            c["a2 == inner.amount"] += (a2 == a.get("amount"))
            c["a2 <= inner.amount (min_out floor)"] += (a2 <= (a.get("amount") or 0))
            c["a2 == 0"] += (a2 == 0)
            if e:
                c["a1 >= TradeEvent.sol_amount"] += (a1 >= e["sol_amount"])
                c["inner.amount == TradeEvent.token_amount"] += (a.get("amount") == e["token_amount"])
                c["a2 <= TradeEvent.token_amount"] += (a2 <= e["token_amount"])
            if a.get("max_sol_cost"):
                ratios.append(a1 / a["max_sol_cost"])
        else:
            c["a1 == inner.amount"] += (a1 == a.get("amount"))
            c["a2 == inner.min_sol_output"] += (a2 == a.get("min_sol_output"))
            c["a2 == 0"] += (a2 == 0)
            c["inner.min_sol_output == 0"] += (a.get("min_sol_output") == 0)
            if e:
                c["a1 == TradeEvent.token_amount"] += (a1 == e["token_amount"])
                c["a2 <= TradeEvent.sol_amount"] += (a2 <= e["sol_amount"])
        if len(samples) < 6:
            samples.append({"sig": r["sig"], "a1": a1, "a2": a2, "inner": a,
                            "event": {k: e[k] for k in ("sol_amount", "token_amount", "is_buy",
                                                        "fee_basis_points")} if e else None,
                            "tail_hex": r["tail_hex"],
                            "lam_delta": r["lam_delta"]})
    ent["counts"] = dict(c)
    ent["samples"] = samples
    if ratios:
        ratios.sort()
        ent["a1_over_inner_max_sol_cost"] = {
            "min": ratios[0], "p50": ratios[len(ratios) // 2], "max": ratios[-1],
            "distinct_rounded_6dp": dict(collections.Counter(round(x, 6) for x in ratios).most_common(6))}

    # account map
    amap = collections.defaultdict(collections.Counter)
    for r in ok:
        ix = pix(r)
        roles = {}
        for nm, ad in zip(names, ix["accts"]):
            roles.setdefault(ad, nm)
        roles.setdefault(r["payer"], "fee_payer(=user)")
        for i, ad in enumerate(r["accts"]):
            amap[i][roles.get(ad, "OTHER:" + ad)] += 1
    ent["account_map"] = {str(i): dict(cc.most_common(3)) for i, cc in sorted(amap.items())}
    out[side] = ent

print(json.dumps(out, indent=1))
json.dump(out, open(os.path.join(HERE, "g1_layout.json"), "w"), indent=1)
