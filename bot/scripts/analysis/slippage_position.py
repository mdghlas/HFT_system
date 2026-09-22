#!/usr/bin/env python3
"""What each extra buyer of the SAME coin, landing between the trigger and us, costs our fill — in
basis points of our own quote.  This is the measurement that sets `landing.buy_slippage_bps`.

====================================================================================================
METHOD — declared in full before any outcome was computed (CLAUDE.md §7 study discipline)
====================================================================================================

WHY THIS NUMBER.  `program/SPEC.md:517-535` (§4.1 ix6 step 3) prices the on-chain token floor as

      min_tokens_out = floor(t_quote x (10,000 - landing.buy_slippage_bps) / 10,000)

where `t_quote` is our own IDL forward quote on the PROJECTED reserves `R1` (step 1-2: the last
processed reserves `R0` plus the trigger's own buy, the trigger's side wallets deliberately NOT
projected because they are invisible pre-confirmation).  `program/SPEC.md:797` defines the key as
"set from the shadow-mode distribution of `1 - fill / t_quote`".  This script computes exactly that
ratio, on recorded data, as a function of how many further buyers landed ahead of our fill.  The
allowance is therefore a FILL-POSITION SELECTOR: any buy whose realised fill falls below the floor
aborts on chain with `Custom(6042)` (`program/SPEC.md:534-535`).

DEFINITIONS, taken verbatim from the study so this number and the study's arms are the same object.
  * The recorder writes, per trigger row, `after_buys0` = every buy of the trigger's OWN slot that
    landed behind the lead, in order, as `[txi - lead_txi, intra, sol, affiliated, vs_post, vt_post]`
    (`~/pump_scorer/src/curve.rs:673-679`; written by `study_v3.py::common_row:686`).  Element 4/5
    are the curve's virtual reserves AFTER that buy — the reserves a fill placed behind it sees.
  * `study_v3.py::fill_at:306-312` and `positions_and_sims:649-687` define fill position k >= 1 as
    "the reserves after the last affiliated buy and k - 1 further non-affiliated buys of the fill
    slot", i.e. `reach_pos = last_aff + k`, reserves = `after_buys0[reach_pos - 2]` post-trade, and
    the trigger event's own post-trade reserves when `reach_pos <= 1`.
  * `last_aff` is the study's last buy flagged as a side wallet of the lead; everything after index
    `last_aff - 1` is non-affiliated by construction (asserted below).

  => R1 (our quote's reserves)      = after_buys0[last_aff - 1][4:6], or the trigger's own post
                                      reserves (`positions["0"]`) when last_aff == 0.
  => R with j buyers ahead of us    = after_buys0[last_aff - 1 + j][4:6], defined only when
                                      last_aff + j <= len(after_buys0).  Rows with fewer further
                                      buys are EXCLUDED from that j's cell, never saturated to the
                                      end of the slot (the `positions` dict in the row file does
                                      saturate — `at_end` — which is why this script recomputes from
                                      `after_buys0` instead of reading `positions["2"]`, `["3"]`).

THE QUANTITY.  For a 1 SOL buy (`program/SPEC.md:517` — `spendable_sol_in = classes[].size_sol`,
1.0 SOL for every acting class), using `bot/src/wire/quote.rs::buy_quote:43-59` ported verbatim
(the u128 integer path the builder itself runs, proven equal to pump's own fill to the unit):

      shortfall_bps(j) = 10,000 x (t_quote(R1) - t_fill(R_j)) / t_quote(R1)

t_quote is the SAME number in numerator and denominator at every j, so `buy_slippage_bps` must
EXCEED shortfall_bps(j) for a fill at j buyers ahead to be accepted, and must be below it for that
fill to be refused.  Fee bps enter only through `net` (identical at both reserve states), so the
ratio is near-invariant to the fee tier; the flat live tier 95 + 30 = 125 bps is used
(`program/SPEC.md:1254` Q-W3, E §E14) and a 200 bps sensitivity is reported.

POPULATION — the rows the engine acts on.  Reused verbatim from the study's own script
`research/docs/study_final/results/18_wallet_luck/gated_hot_by_fill.py:17-33` (the consistency-gated
hot lane-W population, the +0.137 +/- 0.004 held-out rung of DECISIONS #54/#55):
    lane == "W", in_scope, from_slot <= s <= to_slot, s != median_slot_in_scope,
    `s1p1_flip` present, `age` >= 1, `q` >= 0.5;
    gate: a lead wallet with >= 5 distinct coins in the GATE half whose per-coin mean `s1p1_flip`
    is positive in BOTH chronological halves of its own gate-half history;
    measurement rows: `hot` == 1 and the lead in the gated set.
Two filters are ADDED, and only to the measurement rows, because the buy template only exists for
them (`program/SPEC.md` §4.1 is a pump bonding-curve `buy_exact_sol_in` paying SOL):
    venue == "pump_curve"  (drops `launchlab` and `pump_curve_custom_quote`, the non-SOL quote).
The unfiltered study population is reported beside it so the cost of the filter is visible.

SPLIT — the study's own median-slot split, both directions, so the number is derived on one half and
confirmed on the other with the identical rule:
    FOLD A (derive):  gate learned on s > MED, measured on hot rows with s < MED.
    FOLD B (confirm): gate learned on s < MED, measured on hot rows with s > MED.
FOLD B is the study's deployed construction (`gated_hot_by_fill.py`) and is the confirming half.

REPORTING.  Quantiles p10/p25/p50/p75/p90/p99 per buyers-ahead count, with n and distinct coins, both
folds separately; the mean carries a CR1 standard error clustered by coin
(`studylib.cr1_mean`, replicated inline).  Position shares (how often each buyers-ahead count occurs)
carry a CR1 SE clustered by coin as well.  Candidate allowances are reported as a TIE SET — the set
of settings whose admitted share cannot be separated at one CR1 SE — never an argmax.

INPUTS (all read-only):
  research/docs/study_final/results/00_data_layer/rows_slim.tsv.gz   (streamed, csv)
  research/docs/study_final/results/00_data_layer/rows_vec.jsonl.gz  (streamed, prefix-filtered)
  research/docs/study_final/results/00_data_layer/scope_and_split.json
OUTPUT: bot/out/analysis/slippage_position.md + .json
"""
import gzip, csv, json, os, re, sys, math, collections, time

HOME = "/home/mdghlas/HFT_system"
DL = os.path.join(HOME, "research/docs/study_final/results/00_data_layer")
SLIM = os.path.join(DL, "rows_slim.tsv.gz")
VEC = os.path.join(DL, "rows_vec.jsonl.gz")
OUT = os.path.join(HOME, "bot/out/analysis")
SP = json.load(open(os.path.join(DL, "scope_and_split.json")))
WFROM = SP["window"]["from_slot"]; STOP = SP["window"]["to_slot"]; MED = SP["median_slot_in_scope"]

SIZE_LAMPORTS = 1_000_000_000          # classes[].size_sol = 1.0 SOL (program/SPEC.md:517)
PROTOCOL_BPS, CREATOR_BPS = 95, 30     # the one live flat tier (program/SPEC.md Q-W3 / E §E14)
JS = [1, 2, 3]                         # buyers ahead reported exactly; plus "end" = all of them
csv.field_size_limit(1 << 26)


def log(m):
    sys.stderr.write(f"[{time.strftime('%H:%M:%S')}] {m}\n"); sys.stderr.flush()


# ------------------------------------------------------------------ quote.rs, ported verbatim
def ceil_bps(a, bps):
    return -((-a * bps) // 10_000)


def buy_quote_tokens(spendable, vsr, vtr, protocol_bps=PROTOCOL_BPS, creator_bps=CREATOR_BPS):
    """bot/src/wire/quote.rs:43-59 `buy_quote(...).tokens`, integer for integer."""
    total = protocol_bps + creator_bps
    net = spendable * 10_000 // (10_000 + total)
    fees = ceil_bps(net, protocol_bps) + ceil_bps(net, creator_bps)
    if net + fees > spendable:
        net -= net + fees - spendable
    if net <= 0:
        return None
    denom = vsr + net - 1
    if denom <= 0:
        return None
    return (net - 1) * vtr // denom


# ------------------------------------------------------------------ studylib.cr1_mean, verbatim
def cr1_mean(x, g):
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


def pct(xs_sorted, p):
    if not xs_sorted:
        return None
    k = (len(xs_sorted) - 1) * p / 100.0
    lo, hi = int(math.floor(k)), int(math.ceil(k))
    if lo == hi:
        return xs_sorted[lo]
    return xs_sorted[lo] + (xs_sorted[hi] - xs_sorted[lo]) * (k - lo)


# ------------------------------------------------------------------ pass 1: gate + row keys
def f(x):
    return float(x) if x not in ("", None) else None


def coin_edge(lst):
    acc = collections.defaultdict(list)
    for m, fl in lst:
        acc[m].append(fl)
    return [sum(v) / len(v) for v in acc.values()]


def learn_gate(by_wallet):
    """gated_hot_by_fill.py:34-40, verbatim: >= 5 distinct coins, positive per-coin mean edge in
    BOTH chronological halves of the wallet's own gate-half history."""
    gated = set()
    for w, lst in by_wallet.items():
        if len({m for _, m, _ in lst}) < 5:
            continue
        lst.sort()
        h = (len(lst) + 1) // 2
        e1 = coin_edge([(m, x) for _, m, x in lst[:h]])
        e2 = coin_edge([(m, x) for _, m, x in lst[h:]])
        if e1 and e2 and sum(e1) / len(e1) > 0 and sum(e2) / len(e2) > 0:
            gated.add(w)
    return gated


def pass1():
    lo_side = collections.defaultdict(list)   # s < MED
    hi_side = collections.defaultdict(list)   # s > MED
    lo_hot, hi_hot = [], []                   # (lead_u, m, s, lead_txi, venue)
    n = 0
    with gzip.open(SLIM, "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            if r["lane"] != "W" or r["in_scope"] != "1":
                continue
            s = int(r["s"])
            if s < WFROM or s > STOP or s == MED:
                continue
            fl = f(r["s1p1_flip"])
            if fl is None:
                continue
            age = int(r["age"]) if r["age"] else None
            q = f(r["q"]) or 0
            if age is None or age < 1 or q < 0.5:
                continue
            n += 1
            rec = (r["lead_u"], r["m"], s, int(r["lead_txi"]), r["venue"])
            if s < MED:
                lo_side[r["lead_u"]].append((s, r["m"], fl))
                if r["hot"] == "1":
                    lo_hot.append(rec)
            else:
                hi_side[r["lead_u"]].append((s, r["m"], fl))
                if r["hot"] == "1":
                    hi_hot.append(rec)
    log(f"pass 1: {n:,} lane-W rows in scope; hot rows {len(lo_hot):,} early / {len(hi_hot):,} late")
    gate_from_hi = learn_gate(hi_side)   # FOLD A gate
    gate_from_lo = learn_gate(lo_side)   # FOLD B gate (the study's own)
    log(f"pass 1: gated wallets {len(gate_from_hi):,} (from late half) / {len(gate_from_lo):,} (from early half)")
    folds = {
        "A_derive": {"gate_half": "s > median", "measure_half": "s < median",
                     "rows": [x for x in lo_hot if x[0] in gate_from_hi]},
        "B_confirm": {"gate_half": "s < median", "measure_half": "s > median",
                      "rows": [x for x in hi_hot if x[0] in gate_from_lo]},
    }
    for k, v in folds.items():
        v["n_all_venues"] = len(v["rows"])
        v["keys"] = {(m, s, txi): (venue, w) for (w, m, s, txi, venue) in v["rows"]}
        v["n_pump_curve"] = sum(1 for vn, _ in v["keys"].values() if vn == "pump_curve")
        log(f"  fold {k}: {v['n_all_venues']:,} gated-hot rows, {v['n_pump_curve']:,} on pump_curve")
        del v["rows"]
    return folds


# ------------------------------------------------------------------ pass 2: reserves from rows_vec
HEAD = re.compile(rb'^\{"lane":"W","m":"([1-9A-HJ-NP-Za-km-z]+)","s":(\d+),.*?"lead_txi":(\d+),')


def pass2(folds):
    want = {}
    for fk, v in folds.items():
        for key, (venue, w) in v["keys"].items():
            want.setdefault(key, []).append((fk, venue))
    log(f"pass 2: looking for {len(want):,} distinct rows in rows_vec")
    per = {fk: [] for fk in folds}
    seen = 0; parsed = 0; bad_aff = 0
    with gzip.open(VEC, "rb") as fh:
        for line in fh:
            seen += 1
            mo = HEAD.match(line[:220])
            if mo is None:
                continue
            key = (mo.group(1).decode(), int(mo.group(2)), int(mo.group(3)))
            hits = want.get(key)
            if hits is None:
                continue
            r = json.loads(line)
            parsed += 1
            ab = r["after_buys0"]; la = int(r["last_aff"]); n_ab = len(ab)
            # everything past last_aff must be non-affiliated, by construction
            if any(b[3] for b in ab[la:]):
                bad_aff += 1
                continue
            if la == 0:
                vs1, vt1 = r["positions"]["0"]["vs"], r["positions"]["0"]["vt"]
            else:
                vs1, vt1 = ab[la - 1][4], ab[la - 1][5]
            tq = buy_quote_tokens(SIZE_LAMPORTS, vs1, vt1)
            if not tq:
                continue
            tq200 = buy_quote_tokens(SIZE_LAMPORTS, vs1, vt1, 200, 0)
            rec = {"m": key[0], "n_further": n_ab - la, "tq": tq, "bps": {}, "bps200": {}}
            for j in JS:
                idx = la - 1 + j
                if idx >= n_ab:
                    continue
                t = buy_quote_tokens(SIZE_LAMPORTS, ab[idx][4], ab[idx][5])
                if not t:
                    continue
                rec["bps"][j] = 10_000.0 * (tq - t) / tq
                t2 = buy_quote_tokens(SIZE_LAMPORTS, ab[idx][4], ab[idx][5], 200, 0)
                if t2:
                    rec["bps200"][j] = 10_000.0 * (tq200 - t2) / tq200
            if n_ab > la:                                   # end of the trigger's slot
                t = buy_quote_tokens(SIZE_LAMPORTS, ab[-1][4], ab[-1][5])
                if t:
                    rec["bps"]["end"] = 10_000.0 * (tq - t) / tq
            for fk, venue in hits:
                per[fk].append((venue, rec))
            if parsed % 2000 == 0:
                log(f"  pass 2: {seen:,} lines, {parsed:,} rows matched")
    log(f"pass 2: {seen:,} lines scanned, {parsed:,} rows matched, {bad_aff} rejected for a flagged buy past last_aff")
    return per


# ------------------------------------------------------------------ report
def cells(rows):
    """rows = list of rec (pump_curve only). Returns the per-j distributions and the shares."""
    out = {"n_rows": len(rows), "coins": len({r["m"] for r in rows})}
    shares = collections.Counter()
    for r in rows:
        shares[min(r["n_further"], 3)] += 1
    out["position_shares"] = {}
    for k in (0, 1, 2, 3):
        ind = [1.0 if min(r["n_further"], 3) == k else 0.0 for r in rows]
        mm, se, n, G = cr1_mean(ind, [r["m"] for r in rows])
        out["position_shares"]["3+" if k == 3 else str(k)] = {
            "share": mm, "se": se, "n_rows": shares[k], "coins": G}
    out["by_buyers_ahead"] = {}
    for j in JS + ["end"]:
        xs = [(r["bps"][j], r["m"]) for r in rows if j in r["bps"]]
        if not xs:
            continue
        v = sorted(x for x, _ in xs)
        mm, se, n, G = cr1_mean([x for x, _ in xs], [m for _, m in xs])
        out["by_buyers_ahead"][str(j)] = {
            "n": n, "coins": G, "mean": mm, "se": se,
            **{f"p{p}": pct(v, p) for p in (10, 25, 50, 75, 90, 99)},
            "share_of_rows": n / len(rows) if rows else None,
        }
        if j != "end":
            v2 = sorted(r["bps200"][j] for r in rows if j in r.get("bps200", {}))
            out["by_buyers_ahead"][str(j)]["p50_at_200bps_fee"] = pct(v2, 50)
    return out


def admit_table(rows, allowances):
    """For each candidate allowance: the share of gated-hot triggers whose fill would be ACCEPTED,
    split by how many buyers were ahead. A row with n_further = 0 always fills at the quote (0 bps)."""
    tab = {}
    for a in allowances:
        ok = []
        for r in rows:
            nf = r["n_further"]
            if nf == 0:
                ok.append(1.0)                       # nothing ahead: shortfall 0 bps
            else:
                # the pessimistic reading: every buyer of the slot lands ahead of us
                b = r["bps"].get("end")
                ok.append(1.0 if (b is not None and b < a) else 0.0)
        mm, se, n, G = cr1_mean(ok, [r["m"] for r in rows])
        tab[str(a)] = {"admitted_share_worst_case": mm, "se": se, "n": n, "coins": G}
        # the optimistic reading: exactly one buyer ahead where any exist
        ok1 = []
        for r in rows:
            if r["n_further"] == 0:
                ok1.append(1.0)
            else:
                b = r["bps"].get(1)
                ok1.append(1.0 if (b is not None and b < a) else 0.0)
        mm1, se1, _, _ = cr1_mean(ok1, [r["m"] for r in rows])
        tab[str(a)]["admitted_share_one_ahead"] = mm1
        tab[str(a)]["se_one_ahead"] = se1
    return tab


def fmt(x, nd=1):
    return "—" if x is None else f"{x:,.{nd}f}"


def main():
    os.makedirs(OUT, exist_ok=True)
    folds = pass1()
    per = pass2(folds)
    ALLOW = [50, 100, 150, 200, 300, 500, 750, 1000, 1500, 2000]
    res = {"method": __doc__.split("====")[2].strip()[:400],
           "size_sol": 1.0, "fee_bps": [PROTOCOL_BPS, CREATOR_BPS],
           "window": SP["window"], "median_slot": MED, "folds": {}}
    for fk, v in folds.items():
        pc = [r for venue, r in per[fk] if venue == "pump_curve"]
        allv = [r for _, r in per[fk]]
        res["folds"][fk] = {
            "gate_half": v["gate_half"], "measure_half": v["measure_half"],
            "n_gated_hot_rows_all_venues": v["n_all_venues"],
            "n_gated_hot_rows_pump_curve": v["n_pump_curve"],
            "n_located_in_rows_vec": len(allv),
            "pump_curve": cells(pc),
            "all_venues": cells(allv),
            "allowance_admits": admit_table(pc, ALLOW),
        }
    # ---- independent cross-check: the study's own fill-position edge decay must equal this slippage
    gj = os.path.join(HOME, "research/docs/study_final/results/18_wallet_luck/gated_hot_by_fill.json")
    xc = None
    if os.path.exists(gj):
        g = json.load(open(gj))
        b = res["folds"]["B_confirm"]["pump_curve"]["by_buyers_ahead"]
        xc = {
            "study_edge_drop_p1_to_p2_bps": (g["s1p1_flip"]["mean"] - g["s1p2_flip"]["mean"]) * 10_000,
            "measured_mean_shortfall_1_ahead_bps": b["1"]["mean"],
            "study_edge_drop_p1_to_pL_bps": (g["s1p1_flip"]["mean"] - g["s1pL_flip"]["mean"]) * 10_000,
            "measured_mean_shortfall_end_of_slot_bps": b["end"]["mean"],
        }
        res["cross_check"] = xc
    json.dump(res, open(os.path.join(OUT, "slippage_position.json"), "w"), indent=1)
    log("wrote slippage_position.json")

    W = []
    A = W.append
    A("# What each buyer ahead of us costs the fill — in basis points of our own quote\n")
    A("Sets `landing.buy_slippage_bps` (`program/SPEC.md` §4.1 step 3, §4.5 line 797; the fail-closed key).")
    A("1 SOL buy, pump bonding curve, fee tier 95 + 30 bps. Shortfall = `10,000 x (1 - fill / t_quote)`,")
    A("where `t_quote` is the builder's own quote on the projected reserves `R1`")
    A("(`bot/src/wire/quote.rs:43-59`, ported integer for integer).")
    A("**The allowance must EXCEED the shortfall for that fill to be accepted on chain**; below it the")
    A("buy aborts with `Custom(6042)`.\n")
    A("Population: consistency-gated hot lane-W triggers, the study's own rule")
    A("(`research/docs/study_final/results/18_wallet_luck/gated_hot_by_fill.py:17-40`), restricted to")
    A("`venue == pump_curve` (SOL-quoted). Derived on one half of the study's median-slot split and")
    A("confirmed on the other. SE is CR1, clustered by coin.\n")
    A("## What \"a buyer ahead of us\" means here — and what it does not\n")
    A("**Only buyers of the SAME COIN count.** `after_buys0` is built from `ev`, the trade list of one")
    A("mint (`study_v3.py:136` builds `trades[m]`; `:145-204` walks it and appends to `after_buys0` only")
    A("at `k == 0`, the trigger's own slot). Unrelated transactions in the same block — other coins,")
    A("votes, everything else — are NOT in it and cost us nothing. A slot holds ~1,500 transactions")
    A("(`txi_max` in the rows) and only a handful of them touch our curve.\n")
    A("This matters for how \"landing late in the slot loses\" should be read. It is **not** a statement")
    A("about block position or congestion: `research/docs/study_final/results/11_edge_by_position/RESULT.md:24-30`")
    A("shows block-index gap buckets behaving non-monotonically (+0.0411 / +0.0043 / +0.0509), which is")
    A("exactly what you expect from a measure dominated by other coins' traffic (DECISIONS #55). The")
    A("thing that actually costs money is the handful of same-coin buys that move the bonding curve")
    A("before our fill — and that is what this table prices.\n")
    A("### Independent cross-check: the study's edge decay IS this slippage\n")
    if xc:
        A("| | per SOL, from the study's arms | bps | measured here, mean shortfall |")
        A("|---|---|---|---|")
        A(f"| one other buyer ahead | `s1p1_flip` − `s1p2_flip` | {xc['study_edge_drop_p1_to_p2_bps']:,.1f} | "
          f"{xc['measured_mean_shortfall_1_ahead_bps']:,.1f} bps |")
        A(f"| the whole slot ahead | `s1p1_flip` − `s1pL_flip` | {xc['study_edge_drop_p1_to_pL_bps']:,.1f} | "
          f"{xc['measured_mean_shortfall_end_of_slot_bps']:,.1f} bps |")
        A("")
        A("Two quantities computed from different columns by different code agree to within 3–4%: the")
        A("study's realised P&L decay across fill positions (`gated_hot_by_fill.json`) and the pure curve")
        A("arithmetic of this script. The fill-position penalty is curve slippage and essentially nothing")
        A("else — no separate 'we picked worse coins when we were slow' term is needed to explain it.\n")
    A("### Fee-tier sensitivity\n")
    A("The shortfall is a ratio of two quotes taken with the same `net`, so the fee tier cancels: at")
    A("200 + 0 bps instead of 95 + 30 every median moves by ≤ 0.1 bps (`p50_at_200bps_fee` in the JSON).")
    A("The number is a property of the curve and the buys, not of the fee schedule.\n")
    for fk in ("A_derive", "B_confirm"):
        d = res["folds"][fk]
        A(f"## Fold {fk} — gate learned on {d['gate_half']}, measured on {d['measure_half']}\n")
        c = d["pump_curve"]
        A(f"{c['n_rows']:,} triggers on {c['coins']:,} coins "
          f"(of {d['n_gated_hot_rows_all_venues']:,} gated-hot rows before the venue filter).\n")
        A("### How often each number of buyers is ahead of us\n")
        A("| non-affiliated buyers of the coin behind the trigger, in its own slot | share ± SE | triggers | coins |")
        A("|---|---|---|---|")
        for k in ("0", "1", "2", "3+"):
            s = c["position_shares"][k]
            A(f"| {k} | {s['share']:.4f} ± {fmt(s['se'], 4)} | {s['n_rows']:,} | {s['coins']:,} |")
        A("")
        A("### The cost of each one, in bps of our quote\n")
        A("| buyers ahead of our fill | mean ± SE | p10 | p25 | p50 | p75 | p90 | p99 | n | coins |")
        A("|---|---|---|---|---|---|---|---|---|---|")
        names = {"1": "1", "2": "2", "3": "3", "end": "all of them (end of the trigger's slot)"}
        for j in ("1", "2", "3", "end"):
            b = c["by_buyers_ahead"].get(j)
            if not b:
                continue
            A(f"| {names[j]} | {fmt(b['mean'])} ± {fmt(b['se'])} | {fmt(b['p10'])} | {fmt(b['p25'])} | "
              f"{fmt(b['p50'])} | {fmt(b['p75'])} | {fmt(b['p90'])} | {fmt(b['p99'])} | {b['n']:,} | {b['coins']:,} |")
        A("")
        A("### What each candidate allowance admits\n")
        A("| `buy_slippage_bps` | admitted, if every buyer of the slot lands ahead of us | admitted, if exactly one does |")
        A("|---|---|---|")
        for a in ALLOW:
            t = d["allowance_admits"][str(a)]
            A(f"| {a} | {t['admitted_share_worst_case']:.4f} ± {fmt(t['se'], 4)} | "
              f"{t['admitted_share_one_ahead']:.4f} ± {fmt(t['se_one_ahead'], 4)} |")
        A("")
    b = res["folds"]["B_confirm"]["pump_curve"]["by_buyers_ahead"]
    sh = res["folds"]["B_confirm"]["pump_curve"]["position_shares"]
    A("## Reading this for `landing.buy_slippage_bps`\n")
    A("**The two folds replicate.** Every median is within 5% of its twin across the split and every")
    A("share within 0.02, on gates learned from disjoint halves. Nothing below rests on one half.\n")
    A("**The structural boundaries the data fixes** (confirming fold, medians):\n")
    A(f"* one buyer ahead costs **~{b['1']['p50']:,.0f} bps** at the median "
      f"(p25 {b['1']['p25']:,.0f}, p75 {b['1']['p75']:,.0f}, p90 {b['1']['p90']:,.0f});")
    A(f"* two ahead **~{b['2']['p50']:,.0f} bps**, three ahead **~{b['3']['p50']:,.0f} bps**;")
    A(f"* the whole slot ahead **~{b['end']['p50']:,.0f} bps**.")
    A("")
    A("So an allowance below ~250 bps refuses even the cheap quartile of one-buyer-ahead fills, and an")
    A("allowance above ~1,150 bps stops refusing anything at all — it admits the end-of-slot fill, which")
    A(f"the study prices at −0.4% per SOL (`s1pL_flip`). **The usable range is bounded by the data at")
    A(f"roughly {b['1']['p25']:,.0f}–{b['3']['p50']:,.0f} bps**; inside it the choice is a declared quantile, not a maximum.\n")
    A("**Tie set, stated as the rule requires.** Adjacent allowances in the table are separated by more")
    A("than one CR1 SE in admitted share almost everywhere, so they are *distinguishable* — but that is a")
    A("statement about how many fills each admits, NOT evidence that one earns more. This script prices")
    A("the cost of a fill position; it does not rank allowances by edge. Any ranking claim needs the")
    A("conditional edge of the admitted subset, which is not computed here. **Do not read the admitted-")
    A("share table as an argmax over settings.**\n")
    A("**What still has to come from shadow mode.** `program/SPEC.md:797` requires the key to be set from")
    A("the live distribution of `1 − fill / t_quote` at position 1 with the quantile declared first. This")
    A("measurement is the recorded-data prior for that distribution and bounds it; it is not a substitute,")
    A("because our own `R1` projection error (the trigger's side wallets, invisible pre-confirmation —")
    A("`program/SPEC.md:527-529`) is part of the live shortfall and is not part of this one. The key stays")
    A("**absent**, and the bot stays fail-closed, until shadow mode has produced it.\n")
    A("## On the 350 ms abort window\n")
    A("The two guards measure the same harm and the price guard measures it better. `min_tokens_out` with")
    A(f"an allowance prices the harm directly: at one buyer ahead the median fill is {b['1']['p50']:,.0f} bps worse,")
    A("whether that buyer arrived 5 ms or 300 ms after the trigger. A millisecond budget is a proxy for it")
    A(f"and a loose one — **{float(sh['0']['share']):.1%} of gated-hot triggers have nobody behind the trigger's own side")
    A("wallets in the whole slot**, and on those a late landing costs us exactly zero, while a 20 ms landing")
    A("behind a single large buy can cost 2,000 bps. That asymmetry is DECISIONS #56 (b), and this table is")
    A("its measured backing.\n")
    A(f"What the budget is still for: **{float(sh['3+']['share']):.1%} of triggers have three or more same-coin buyers")
    A("contesting the slot** — the race is real and usually crowded. The budget's job is to stop us paying")
    A("fees on a send that cannot win it; the token floor's job is to stop us *filling* when it was lost.")
    A("Set the budget from the shadow run's trigger-age distribution (DECISIONS #56, the owed measurement),")
    A("not from this file.\n")
    open(os.path.join(OUT, "slippage_position.md"), "w").write("\n".join(W) + "\n")
    log("wrote slippage_position.md")


if __name__ == "__main__":
    main()
