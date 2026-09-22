#!/usr/bin/env python3
"""Count the byte-level relations between the top-level GMGN instruction and the
inner pump / PumpSwap CPI args, the TradeEvent and the balance deltas.

usage: relations.py rows_decoded_*.jsonl.gz ...
"""
import gzip, json, os, sys, collections

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
G2 = "GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
AMM = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"


def load(paths):
    out = []
    for p in paths:
        for line in gzip.open(p, "rt"):
            out.append(json.loads(line))
    return out


def trade(r):
    for e in r["events"]:
        if e["name"] in ("TradeEvent", "BuyEvent", "SellEvent"):
            return e
    return None


def pumpix(r):
    for i in r["inner"]:
        if i["program"] in (PUMP, AMM) and i.get("name") and not i["name"].endswith("Event"):
            return i
    return None


def main(paths):
    rows = load(paths)
    groups = collections.defaultdict(list)
    for r in rows:
        ix = pumpix(r)
        groups[(r["prog"], r["disc"], r["dlen"], ix["program"] if ix else None,
                ix["name"] if ix else None)].append(r)

    report = {}
    for k, rs in sorted(groups.items(), key=lambda kv: -len(kv[1])):
        prog, disc, dlen, iprog, iname = k
        key = "%s | disc %s | len %d | -> %s.%s" % (prog[:8], disc, dlen,
                                                    (iprog or "none")[:6], iname)
        n = len(rs)
        ent = {"n": n, "failed": sum(1 for r in rs if r["err"]),
               "naccts": dict(collections.Counter(r["naccts"] for r in rs).most_common())}

        # ---- offset -> inner-arg matches -------------------------------------
        offs = sorted({o for r in rs for o in r["u64_at"]}, key=int)
        argnames = sorted({a for r in rs if pumpix(r) for a in pumpix(r)["args"]})
        match = collections.Counter()
        near = collections.Counter()
        for r in rs:
            ix = pumpix(r)
            if not ix:
                continue
            for o, v in r["u64_at"].items():
                for a in ix["args"]:
                    av = ix["args"][a]
                    if not isinstance(av, int):
                        continue
                    if av == v:
                        match[(o, a)] += 1
                    elif av and v and abs(av - v) <= max(2, av // 2000):
                        near[(o, a, "within 0.05%")] += 1
        ent["offset_equals_inner_arg"] = {"%s==%s" % (o, a): c for (o, a), c in match.most_common(12)}
        ent["offset_near_inner_arg"] = {"%s~%s" % (o, a): c for (o, a, _), c in near.most_common(8)}

        # ---- offset -> TradeEvent field matches ------------------------------
        evm = collections.Counter()
        for r in rs:
            t = trade(r)
            if not t:
                continue
            for o, v in r["u64_at"].items():
                for f, fv in t["fields"].items():
                    if isinstance(fv, int) and fv == v:
                        evm[(o, f)] += 1
        ent["offset_equals_event_field"] = {"%s==%s" % (o, f): c for (o, f), c in evm.most_common(12)}

        # ---- constants -------------------------------------------------------
        for o in offs:
            vals = collections.Counter(r["u64_at"].get(o) for r in rs)
            if len(vals) <= 3:
                ent.setdefault("constant_offsets", {})[o] = dict(vals.most_common())

        # ---- inner arg vs event / delta --------------------------------------
        rel = collections.Counter()
        for r in rs:
            ix, t = pumpix(r), trade(r)
            if not ix or not t:
                continue
            f = t["fields"]
            a = ix["args"]
            if "amount" in a and f.get("token_amount") is not None:
                rel["inner.amount == TradeEvent.token_amount"] += (a["amount"] == f["token_amount"])
            if "max_sol_cost" in a and f.get("sol_amount") is not None:
                rel["inner.max_sol_cost >= TradeEvent.sol_amount"] += (a["max_sol_cost"] >= f["sol_amount"])
            if "spendable_sol_in" in a and f.get("sol_amount") is not None:
                rel["inner.spendable_sol_in >= TradeEvent.sol_amount"] += (a["spendable_sol_in"] >= f["sol_amount"])
            if "min_tokens_out" in a and f.get("token_amount") is not None:
                rel["inner.min_tokens_out <= TradeEvent.token_amount"] += (a["min_tokens_out"] <= f["token_amount"])
            if "min_sol_output" in a and f.get("sol_amount") is not None:
                rel["inner.min_sol_output <= TradeEvent.sol_amount"] += (a["min_sol_output"] <= f["sol_amount"])
            # token delta of payer on the traded mint
            m = f.get("mint")
            if m and m in r["tdelta"]:
                d = r["tdelta"][m]
                if f.get("is_buy") is True:
                    rel["payer token delta == TradeEvent.token_amount (buy)"] += (d == f["token_amount"])
                elif f.get("is_buy") is False:
                    rel["payer token delta == -TradeEvent.token_amount (sell)"] += (d == -f["token_amount"])
            rel["_denominator"] += 1
        ent["inner_vs_event"] = dict(rel)

        # ---- account map -----------------------------------------------------
        amap = collections.defaultdict(collections.Counter)
        for r in rs:
            ix, t = pumpix(r), trade(r)
            roles = {}
            if t:
                if t["fields"].get("mint"):
                    roles[t["fields"]["mint"]] = "mint"
                if t["fields"].get("user"):
                    roles.setdefault(t["fields"]["user"], "trade_user")
            if ix and ix.get("acct_names"):
                for nm, ad in zip(ix["acct_names"], ix["accts"]):
                    roles.setdefault(ad, "inner." + nm)
            roles.setdefault(r["payer"], "fee_payer")
            for i, ad in enumerate(r["accts"]):
                amap[i][roles.get(ad, "-")] += 1
        ent["account_roles"] = {str(i): dict(cc.most_common(3)) for i, cc in sorted(amap.items())
                                if any(x != "-" for x in cc)}
        ent["account_roles_dominant"] = {
            str(i): cc.most_common(1)[0] for i, cc in sorted(amap.items())
            if cc.most_common(1)[0][0] != "-"}
        report[key] = ent
    return report


if __name__ == "__main__":
    rep = main(sys.argv[1:] or [os.path.join(HERE, "rows_decoded_rows.jsonl.gz")])
    print(json.dumps(rep, indent=1))
