#!/usr/bin/env python3
"""The reversed target wallet's OWN fill position on the coin he copies.

NOT the transaction-index gap across the block (`11_edge_by_position` `by_lane_and_same_slot_gap`,
`ENTRY_LATENCY.md` index p50 +362) — those count unrelated coins' transactions. This counts, for each of
his landed copy-lane (lane 16) buys, **how many other buyers of the SAME coin were included in the SAME
slot between the tracked wallet he copied and him**.

Definitions are taken verbatim from the study so his number and ours are the same measurement:

  * the recorder writes, per trigger row, `after_buys0` = one entry per buy of the trigger's slot behind
    the lead, `[txi_delta, intra, sol, affiliated, vs_post, vt_post]`, ascending
    (`bot/facts/streams.md:272`, `:276`; written by `study_v3.py:691`; verified in the validation block below);
  * `study_v3.py::positions_and_sims` (:649-687) keys our simulated fills on `last_aff`:
    position k >= 1 = "the reserves after the last affiliated buy and k - 1 further non-affiliated buys
    of the fill slot"; `others_ahead = min(before, n_buys0) - n_flagged` (:675).
    So our a1 = position "1", a2 = position "2", a_L = "late".

Two histograms are therefore reported, and they are NOT the same thing:

  A. RAW ("how many other buyers of the coin were between the trigger and him"), = his index in
     `after_buys0`. This is the plain-English quantity the landing-test criterion talks about, and its
     0-bucket is the headline.
  B. STUDY-KEYED ("which of our simulated fill positions did he actually take"), k = before + 1 - last_aff.
     k <= 0 = he landed at or ahead of the last buy the detector called a side wallet of the lead, i.e.
     ahead of the best fill our position-1 simulation ever claims; k = 1 <-> a1, k = 2 <-> a2, k >= 3 -> a_L.

Matching rule, declared before the counts were looked at (the 0-5 slot copy window is
`08_target_entries_sizing/entries.py:95` — `0 <= h[0] - s <= 5`):
  1. candidate rows = lane-W rows on his mint with his_slot - 5 <= s <= his_slot (rows_vec.jsonl.gz);
  2. the tracked set = guard wallets + the inferred extras of `entries.py:45-50` (per signal_id, a wallet
     leading the same-slot recorded trigger on >= 3 of his landed lane-16 copies);
  3. a candidate in HIS OWN slot with lead_txi < his txi -> the largest such lead_txi (the nearest trigger
     ahead of him in the slot); a guard `trigger_wallet` match wins over the nearest rule when both exist;
  4. no tracked trigger ahead of him in his own slot, but one behind him in it -> "he beat the trigger";
  5. no tracked trigger in his own slot but one in the previous 5 slots -> "landed in a later slot than the
     trigger" — his fill is outside the trigger's slot entirely, which in the criterion's terms is worse
     than a_L, not one of its three buckets;
  6. else -> "cannot tell", with the reason recorded.

Validation: the located entry's recorded SOL must equal his decoded `size` either exactly or times
0.98765 (the pump 1.25% fee that is taken before the curve sees the SOL). 518 of 524 SOL-quoted matches
land on 0.98765 and 6 on 1.0 to five decimals, which is what identifies the entry as his beyond doubt.

Inputs (all read-only): target_wallet/target_bodies/decoded3.jsonl (streamed),
research/docs/study_final/results/00_data_layer/rows_vec.jsonl.gz (streamed, prefix-filtered).
Output: bot/out/analysis/target_fill_position.md + .json
Clustering unit: mint (CR1, studylib.cr1_mean replicated inline).
"""
import gzip, json, os, re, sys, math, collections, time

HOME = "/home/mdghlas/HFT_system"
DEC = os.path.join(HOME, "target_wallet/target_bodies/decoded3.jsonl")
DL = os.path.join(HOME, "research/docs/study_final/results/00_data_layer")
VEC = os.path.join(DL, "rows_vec.jsonl.gz")
OUT = os.path.join(HOME, "bot/out/analysis")
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]; STOP = SP["window"]["to_slot"]
COPY_LANE = 16
TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
# He is himself a recorded lane-W trigger (the recorder writes a row for his own buy too: verified on
# mint DGSv3Uz7…, slot 446900098, lead_u == TARGET, lead_txi == his own txi). entries.py's inferred-tracked
# rule therefore enrolls HIM as one of "his" tracked wallets, and every such self-row looks like a trigger
# he landed exactly on. He is excluded from the tracked set and from the candidate leads.


def cr1_mean(x, g):
    """studylib.cr1_mean, verbatim: mean of x with the CR1 SE clustered on g."""
    n = len(x)
    if n == 0:
        return None, None, 0, 0
    m = sum(x) / n
    sums = collections.defaultdict(float)
    for xi, gi in zip(x, g):
        sums[gi] += xi - m
    G = len(sums)
    if G < 2 or n < 2:
        return m, None, n, G
    v = sum(u * u for u in sums.values()) / (n * n)
    v *= (G / (G - 1.0))
    return m, math.sqrt(v), n, G


def log(msg):
    sys.stderr.write(f"[{time.strftime('%H:%M:%S')}] {msg}\n"); sys.stderr.flush()


def memavail_mb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return 0


# ---------------------------------------------------------------- pass A: his transactions
def pass_a():
    buys = []; guard_wallets = set(); n_lines = 0
    with open(DEC) as fh:
        for line in fh:
            n_lines += 1
            try:
                r = json.loads(line)
            except Exception:
                continue
            if not r.get("ours") or not r.get("mint") or r.get("kind") != "buy":
                continue
            if r.get("trigger_wallet"):
                guard_wallets.add(r["trigger_wallet"])
            if not r.get("landed"):
                continue
            buys.append({"m": r["mint"], "s": r["slot"], "txi": r.get("txi"), "lane": r.get("lane"),
                         "size": r.get("size"), "quote": r.get("quote_mint"), "venue": r.get("venue"),
                         "route": r.get("route"), "sid": r.get("signal_id"),
                         "tw": r.get("trigger_wallet"), "sig": r["signature"][:12], "v": r.get("tx_version")})
    log(f"pass A: {n_lines:,} decoded lines, {len(buys):,} landed buys, {len(guard_wallets)} guard wallets")
    return buys, guard_wallets


# ---------------------------------------------------------------- pass B: the recorded rows
PRE = re.compile(rb'^\{"lane":"(\w)","m":"([^"]+)","s":(\d+)')
LAST_AFF = re.compile(rb'"last_aff":(-?\d+)')
HOT = re.compile(rb'"hot":(true|false|null)')
INSCOPE = re.compile(rb'"in_scope":(true|false)')


def pass_b(need_ms, need_mints):
    """Collect every lane-W row whose (mint, slot) he bought in; plus per-mint recording coverage and a
    context counter of last_aff over in-scope hot lane-W rows (what our own position 1 sits behind)."""
    rows = collections.defaultdict(list)
    cov = collections.defaultdict(lambda: {"n": 0, "smin": None, "smax": None})
    last_aff_hot = collections.Counter()
    n = 0; t0 = time.time()
    with gzip.open(VEC, "rb") as fh:
        for raw in fh:
            n += 1
            mt = PRE.match(raw)
            if not mt:
                continue
            lane = mt.group(1).decode(); m = mt.group(2).decode(); s = int(mt.group(3))
            if lane == "W":
                la = LAST_AFF.search(raw); ho = HOT.search(raw); isc = INSCOPE.search(raw)
                if la and ho and isc and ho.group(1) == b"true" and isc.group(1) == b"true":
                    last_aff_hot[int(la.group(1))] += 1
            if m in need_mints:
                c = cov[m]; c["n"] += 1
                if c["smin"] is None or s < c["smin"]: c["smin"] = s
                if c["smax"] is None or s > c["smax"]: c["smax"] = s
            if lane != "W" or (m, s) not in need_ms:
                continue
            r = json.loads(raw)
            rows[(m, s)].append({"s_row": s, "lead_u": r["lead_u"], "lead_txi": r.get("lead_txi"), "last_aff": r.get("last_aff"),
                                 "side_n": r.get("side_n"), "venue": r.get("venue"), "in_scope": r.get("in_scope"),
                                 "q": r.get("q"), "age": r.get("age"), "hot": r.get("hot"),
                                 "ab": r.get("after_buys0") or [], "pos": r.get("positions") or {}})
            if (n & 0x3FFFF) == 0:
                log(f"pass B: {n:,} vec rows, {sum(len(v) for v in rows.values()):,} kept, {time.time()-t0:.0f}s, mem {memavail_mb()} MB")
                if memavail_mb() < 350:
                    log("ABORT: memory"); sys.exit(3)
    log(f"pass B done: {n:,} vec rows scanned, {sum(len(v) for v in rows.values()):,} candidate rows on {len(rows):,} (mint,slot)")
    return rows, dict(cov), last_aff_hot


def main():
    os.makedirs(OUT, exist_ok=True)
    buys, guard_wallets = pass_a()
    # copy-lane landed buys inside the recording window
    copy = [b for b in buys if b["lane"] == COPY_LANE and WFROM <= b["s"] <= STOP]
    need_ms = {(b["m"], b["s"] - d) for b in copy for d in range(0, 6)}
    need_mints = {b["m"] for b in copy}
    log(f"lane {COPY_LANE} landed buys in window: {len(copy):,} on {len(need_mints):,} mints, {len(need_ms):,} (mint,slot)")
    rows, cov, last_aff_hot = pass_b(need_ms, need_mints)

    # ---- tracked set: guard wallets + inferred extras (entries.py:45-50), same rule
    sig_lead = collections.defaultdict(collections.Counter)
    for b in copy:                                     # entries.py:45-50 uses the SAME slot only
        for x in rows.get((b["m"], b["s"]), []):
            sig_lead[b["sid"]][x["lead_u"]] += 1
    inferred = {u for _sid, c in sig_lead.items() for u, k in c.items() if k >= 3}
    tracked = (guard_wallets | inferred) - {TARGET}
    self_rows = sum(1 for b in copy for x in rows.get((b["m"], b["s"]), []) if x["lead_u"] == TARGET)
    log(f"tracked wallets: guard {len(guard_wallets)}, inferred extra {len(inferred - guard_wallets)}, total {len(tracked)}")

    ev = []; reasons = collections.Counter(); val = collections.Counter()
    for b in copy:
        same = rows.get((b["m"], b["s"]), [])
        prev = [x for d in range(1, 6) for x in rows.get((b["m"], b["s"] - d), [])]
        rec = {"m": b["m"], "s": b["s"], "txi": b["txi"], "sid": b["sid"], "venue": b["venue"],
               "size": (b["size"] or 0) / 1e9 if b["quote"] in ("SOL", None) else None,
               "route": b["route"], "sig": b["sig"], "v": b["v"],
               "n_rows_same_slot": len(same), "n_rows_prev5": len(prev)}
        if b["txi"] is None:
            reasons["his transaction index not decoded"] += 1; rec["why"] = "no txi"; ev.append(rec); continue
        row = None; how = None
        ahead = [x for x in same if x["lead_u"] in tracked and x["lead_txi"] is not None and x["lead_txi"] < b["txi"]]
        # rule S (robustness, added AFTER rule N's size check failed — reported beside rule N, never instead
        # of it): the lead whose buy he mirrored in size. The row's q and after_buys0's sol are both net of
        # the 1.25% pump fee while his decoded `size` is the gross sol_in, so an exact size copy shows as
        # his_size / q == 1/0.98765 == 1.0125 to four decimals.
        mirror = [x for x in ahead if rec["size"] and x["q"] and abs(rec["size"] / x["q"] - 1.0125) < 5e-3]
        rec["n_tracked_ahead"] = len(ahead); rec["n_size_mirror_ahead"] = len(mirror)
        if b["tw"]:
            for x in ahead:
                if x["lead_u"] == b["tw"]: row = x; how = "guard trigger_wallet, same slot"; break
        if row is None and ahead:
            row = max(ahead, key=lambda x: x["lead_txi"]); how = "nearest tracked trigger ahead in the slot"
        # diagnostic M: EVERY tracked candidate in the 6-slot window whose size he mirrored exactly,
        # ahead of him or behind him. This is what tells us whether rule N picks the right wallet, and
        # whether the wallet he copies is ever ordered behind him in the block.
        if rec["size"]:
            mm = [x for d2 in range(0, 6) for x in rows.get((b["m"], b["s"] - d2), [])
                  if x["lead_u"] in tracked and x["q"] and abs(rec["size"] / x["q"] - 1.0125) < 5e-3]
            if mm:
                # the closest one: same slot first, then the smallest |txi gap|
                best = min(mm, key=lambda x: (b["s"] - x["s_row"], abs((x["lead_txi"] or 0) - b["txi"])))
                rec["M_slot_delay"] = b["s"] - best["s_row"]
                rec["M_txi_gap"] = (b["txi"] - best["lead_txi"]) if best["lead_txi"] is not None else None
                rec["M_same_lead_as_N"] = (best["lead_u"] == row["lead_u"]) if row else None
        # rule F: the EARLIEST tracked trigger ahead of him in the slot instead of the nearest. Rule N
        # minimises the buyers between him and "the" trigger, rule F maximises them, so the truth for any
        # per-buy choice of which tracked wallet he actually copied is bracketed by the two.
        if ahead:
            xf = min(ahead, key=lambda x: x["lead_txi"])
            df = b["txi"] - xf["lead_txi"]
            hf = [i for i, en in enumerate(xf["ab"]) if en[0] == df]
            if len(hf) == 1:
                rec["F_before"] = hf[0]; rec["F_k"] = hf[0] + 1 - (xf["last_aff"] or 0)
        if mirror:
            xm = max(mirror, key=lambda x: x["lead_txi"])
            dm = b["txi"] - xm["lead_txi"]
            hm = [i for i, en in enumerate(xm["ab"]) if en[0] == dm]
            if len(hm) == 1:
                lam = xm["last_aff"] or 0
                rec["S_before"] = hm[0]; rec["S_k"] = hm[0] + 1 - lam
                rec["S_same_lead_as_N"] = (xm["lead_u"] == row["lead_u"]) if row else None
        if row is None:
            if any(x["lead_u"] in tracked for x in same):
                reasons["he landed AHEAD of every tracked trigger of his slot"] += 1
                rec["why"] = "ahead of the trigger"
                t = min((x["lead_txi"] for x in same if x["lead_u"] in tracked and x["lead_txi"] is not None), default=None)
                rec["nearest_tracked_lead_txi"] = t
            elif any(x["lead_u"] in tracked for x in prev):
                reasons["the tracked trigger was in an earlier slot (he filled a slot or more late)"] += 1
                rec["why"] = "trigger in an earlier slot"
            elif same or prev:
                reasons["rows on the coin, but none led by a tracked wallet"] += 1; rec["why"] = "no tracked lead"
            else:
                reasons["no recorded trigger on that coin in those 6 slots"] += 1
                rec["why"] = "no row (mint recorded at all: %s)" % ("yes" if b["m"] in cov else "no")
            ev.append(rec); continue
        # ---- locate him in after_buys0 by transaction-index delta
        d = b["txi"] - row["lead_txi"]
        hits = [i for i, e in enumerate(row["ab"]) if e[0] == d]
        rec.update({"lead_u": row["lead_u"], "lead_txi": row["lead_txi"], "how": how, "last_aff": row["last_aff"],
                    "side_n": row["side_n"], "n_buys0": len(row["ab"]), "txi_gap": d,
                    "row_venue": row["venue"], "row_in_scope": row["in_scope"], "row_q": row["q"],
                    "row_age": row["age"], "row_hot": row["hot"]})
        if len(hits) != 1:
            reasons["his buy is not in the row's buy list (%s matches)" % ("0" if not hits else str(len(hits)))] += 1
            rec["why"] = "not located in after_buys0"; ev.append(rec); continue
        i = hits[0]
        e = row["ab"][i]
        # validation: the recorded buy's SOL size should equal his decoded size
        if rec["size"] is not None and rec["size"] > 0:
            val["size_checked"] += 1
            ratio = e[2] / rec["size"]
            val["fee_net_0.98765" if abs(ratio - 0.98765) < 2e-4 else
                "gross_1.0" if abs(ratio - 1.0) < 2e-4 else "UNEXPLAINED ratio"] += 1
            if not (abs(ratio - 0.98765) < 2e-4 or abs(ratio - 1.0) < 2e-4):
                rec["size_ratio"] = ratio
        before = i                      # buys of the slot strictly ahead of him, behind the lead
        nonaff_ahead = sum(1 for x in row["ab"][:i] if not x[3])
        aff_ahead = before - nonaff_ahead
        la = row["last_aff"] if row["last_aff"] is not None else 0
        rec.update({"before": before, "nonaff_ahead": nonaff_ahead, "aff_ahead": aff_ahead,
                    "he_flagged_affiliated": bool(e[3]), "sol_in_row": e[2], "k": before + 1 - la,
                    "why": None})
        ev.append(rec)

    matched = [e for e in ev if e.get("why") is None]
    log(f"matched {len(matched):,} of {len(copy):,}")

    def hist(key, buckets, evs):
        out = []
        for name, fn in buckets:
            sel = [e for e in evs if fn(e[key])]
            _, se, _, _ = cr1_mean([1.0 if fn(e[key]) else 0.0 for e in evs], [e["m"] for e in evs])
            out.append({"bucket": name, "n": len(sel), "share": len(sel) / len(evs) if evs else None,
                        "share_cr1_se": se, "mints": len({e["m"] for e in sel})})
        return out

    RAW = [("0 (nobody between him and the trigger)", lambda v: v == 0), ("1", lambda v: v == 1),
           ("2", lambda v: v == 2), ("3+", lambda v: v >= 3)]
    K = [("k <= 0 (at or ahead of the last side-wallet buy)", lambda v: v <= 0),
         ("k = 1  (our a1)", lambda v: v == 1), ("k = 2  (our a2)", lambda v: v == 2),
         ("k >= 3 (our a_L side)", lambda v: v >= 3)]
    NA = [("0", lambda v: v == 0), ("1", lambda v: v == 1), ("2", lambda v: v == 2), ("3+", lambda v: v >= 3)]

    # the study's a1/a2/a_L are measured on in-scope rows only (pump_curve + SOL quote + not a holder-reward
    # coin): that subset is the like-for-like comparison, the rest is reported beside it.
    insc = [e for e in matched if e["row_in_scope"]]
    res = {
        "definition": __doc__,
        "window": SP["window"],
        "n_landed_copy_lane_buys_in_window": len(copy),
        "n_matched": len(matched),
        "n_matched_in_scope_rows": len(insc),
        "mints_matched": len({e["m"] for e in matched}),
        "unmatched_reasons": dict(reasons),
        "size_validation": dict(val),
        "tracked_wallets": {"guard": len(guard_wallets), "inferred_extra": len(inferred - guard_wallets - {TARGET}),
                            "total": len(tracked), "his_own_wallet_excluded": TARGET in (guard_wallets | inferred),
                            "rows_in_his_slots_led_by_himself": self_rows},
        "match_route": dict(collections.Counter(e["how"] for e in matched)),
        "A_raw_buyers_between": hist("before", RAW, matched),
        "A_nonaffiliated_buyers_between": hist("nonaff_ahead", NA, matched),
        "B_study_keyed_fill_position": hist("k", K, matched),
        "A_raw_buyers_between_in_scope_rows": hist("before", RAW, insc),
        "B_study_keyed_fill_position_in_scope_rows": hist("k", K, insc),
        "S_rule_n": sum(1 for e in matched if "S_before" in e),
        "S_rule_agrees_with_N_on_the_lead": sum(1 for e in matched if e.get("S_same_lead_as_N")),
        "S_A_raw_buyers_between": hist("S_before", RAW, [e for e in matched if "S_before" in e]),
        "S_B_study_keyed_fill_position": hist("S_k", K, [e for e in matched if "S_before" in e]),
        "N_on_the_same_rows_as_S": hist("before", RAW, [e for e in matched if "S_before" in e]),
        "F_A_raw_buyers_between": hist("F_before", RAW, [e for e in matched if "F_before" in e]),
        "F_B_study_keyed_fill_position": hist("F_k", K, [e for e in matched if "F_before" in e]),
        "F_n": sum(1 for e in matched if "F_before" in e),
        # the unambiguous subset: exactly one tracked wallet triggered ahead of him in the slot, so rules
        # N and F cannot differ and no choice of lead was made.
        "U_n_tracked_ahead_counter": dict(collections.Counter(e["n_tracked_ahead"] for e in matched)),
        "U_A_raw_buyers_between": hist("before", RAW, [e for e in matched if e["n_tracked_ahead"] == 1]),
        "U_B_study_keyed_fill_position": hist("k", K, [e for e in matched if e["n_tracked_ahead"] == 1]),
        "U_A_in_scope_rows": hist("before", RAW, [e for e in insc if e["n_tracked_ahead"] == 1]),
        "F_equals_N": sum(1 for e in matched if e.get("F_before") == e.get("before")),
        "M_size_mirror_found": sum(1 for e in ev if "M_slot_delay" in e),
        "M_slot_delay": dict(collections.Counter(e["M_slot_delay"] for e in ev if "M_slot_delay" in e)),
        "M_same_slot_txi_gap_sign": dict(collections.Counter(
            ("he is behind it" if e["M_txi_gap"] > 0 else "he is AHEAD of it" if e["M_txi_gap"] < 0 else "same index")
            for e in ev if e.get("M_slot_delay") == 0 and e.get("M_txi_gap") is not None)),
        "M_agrees_with_N_on_the_lead": dict(collections.Counter(str(e.get("M_same_lead_as_N")) for e in ev if "M_slot_delay" in e)),
        "before_p50_p90": None, "by_venue": {}, "by_row_hot": {},
        "last_aff_distribution_hot_inscope_W_rows": {str(k): v for k, v in sorted(last_aff_hot.items())},
        "he_flagged_as_side_wallet": sum(1 for e in matched if e["he_flagged_affiliated"]),
        "coverage_mints": {"his_copy_mints": len(need_mints), "mints_with_any_recorded_row": len(cov)},
    }
    if matched:
        b = sorted(e["before"] for e in matched)
        res["before_p50_p90"] = [b[len(b) // 2], b[9 * len(b) // 10], b[-1]]
        rr = sorted(e["size"] / e["row_q"] for e in insc if e.get("size") and e.get("row_q"))
        if rr:
            res["N_his_size_over_lead_size_p10_p50_p90"] = [rr[len(rr) // 10], rr[len(rr) // 2], rr[9 * len(rr) // 10]]
            res["N_share_exact_size_mirror"] = sum(1 for x in rr if abs(x - 1.0125) < 5e-3) / len(rr)
        for lbl, sel in (("in-scope row (pump_curve, SOL quote)", insc),
                         ("out-of-scope row (%s)" % ",".join(sorted({e["row_venue"] for e in matched if not e["row_in_scope"]})),
                          [e for e in matched if not e["row_in_scope"]])):
            if sel:
                res["by_venue"][lbl] = {"n": len(sel), "share_0": sum(1 for e in sel if e["before"] == 0) / len(sel),
                                        "share_k1": sum(1 for e in sel if e["k"] == 1) / len(sel)}
        for lbl, sel in (("hot trigger", [e for e in matched if e["row_hot"] is True]),
                         ("cold trigger", [e for e in matched if e["row_hot"] is not True])):
            if sel:
                res["by_row_hot"][lbl] = {"n": len(sel), "share_0": sum(1 for e in sel if e["before"] == 0) / len(sel),
                                          "share_k1": sum(1 for e in sel if e["k"] == 1) / len(sel)}
    json.dump(res, open(os.path.join(OUT, "target_fill_position.json"), "w"), indent=1, default=str)
    json.dump([e for e in ev], open(os.path.join(OUT, "target_fill_position_rows.json"), "w"), default=str)
    log("written")
    return res


if __name__ == "__main__":
    main()
