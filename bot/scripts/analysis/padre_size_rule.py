#!/usr/bin/env python3
"""Independent check of Padre's `Route` size/side rule against the executed trade events.

Input: bot/out/padre_frames.jsonl (from bot/scripts/extract_terminal_frames.py).
For every Padre transaction that carries a pump.fun TradeEvent, this scans EVERY u64 offset of the
Route instruction data and asks which offset, if any, holds a quantity that stands in a fixed
relation to what actually executed:

  buy : declared == ceil/floor(sol_amount * 1.0125)  (fee-inclusive SOL in, pump's own
        `buy_exact_sol_in` semantics — the relation GMGN's u64@8 also satisfies), or == sol_amount
  sell: declared == token_amount (exact), or declared >= token_amount (an upper bound only)

A rule that can only UNDER-state our size is safe to ship; one that can over-state it makes us buy
bigger than the wallet we copy, which the study's edge is not measured at.  Reports per (data_len,
side) so a rule is never generalised across forms it was not seen on.

Usage: python3 padre_size_rule.py [path/to/padre_frames.jsonl]
"""
import collections
import json
import sys

ROUTE_DISC = "e517cb977ae3ad2a"
PATH = sys.argv[1] if len(sys.argv) > 1 else "bot/out/padre_frames.jsonl"


def u64s(data: bytes):
    return [(o, int.from_bytes(data[o:o + 8], "little")) for o in range(0, len(data) - 7)]


def main():
    rows = [json.loads(line) for line in open(PATH)]
    # offset -> (data_len, side) -> counts
    hit = collections.defaultdict(lambda: collections.Counter())
    tot = collections.Counter()
    multi_event = 0
    for r in rows:
        evs = r.get("trade_events") or []
        if len(evs) != 1:
            if len(evs) > 1:
                multi_event += 1
            continue
        ev = evs[0]
        routes = [i for i in r["instructions"] if i["data_hex"][:16] == ROUTE_DISC]
        if len(routes) != 1:
            continue
        d = bytes.fromhex(routes[0]["data_hex"])
        side = "buy" if ev["is_buy"] else "sell"
        key = (routes[0]["data_len"], side)
        tot[key] += 1
        sol, tok = ev["sol_amount"], ev["token_amount"]
        fee_incl_floor = (sol * 10125) // 10000
        fee_incl_ceil = -((-sol * 10125) // 10000)
        for off, v in u64s(d):
            if v == 0:
                continue   # a zero u64 window matches any zero quantity: never evidence
            if side == "buy":
                # the declared field, divided back by the 1.25% fee, must reproduce sol_amount
                if v and (v * 10000) // 10125 == sol:
                    hit[off][(key, "fee_inclusive")] += 1
                if v == sol:
                    hit[off][(key, "exact_sol")] += 1
                if v in (fee_incl_floor, fee_incl_ceil):
                    hit[off][(key, "fee_incl_direct")] += 1
            else:
                if v == tok:
                    hit[off][(key, "exact_tokens")] += 1
                elif tok and v > tok and v < tok * 4:
                    hit[off][(key, "upper_bound")] += 1
    print(f"{len(rows)} Padre transactions, {sum(tot.values())} usable "
          f"(exactly one Route + exactly one TradeEvent); {multi_event} skipped for multiple events")
    print("by (data_len, side):", dict(sorted(tot.items())))
    print("\noffset  relation          (data_len, side)  matched / total")
    for off in sorted(hit):
        for (key, rel), n in sorted(hit[off].items(), key=lambda kv: -kv[1]):
            if n >= max(3, int(tot[key] * 0.9)):   # only offsets that explain ~every transaction of a form
                print(f"{off:>5}  {rel:<17} {str(key):<18} {n} / {tot[key]}")


if __name__ == "__main__":
    main()
