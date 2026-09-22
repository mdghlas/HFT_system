#!/usr/bin/env python3
"""Render sections 4 and 5 of RESULT.md from measure.json + scan.json.

Tie sets are built at 2 clustered SEs and reported as SETS, never as an argmax
(PRE_REGISTRATION.md:27, :278). Provisional cells (under 30 discordant rows or under 30 clusters)
are marked with a superscript p and enter no ranking (PRE_REGISTRATION.md:279).
"""
import json
import math
import os

D = os.path.dirname(os.path.abspath(__file__))
LANES = ("W", "C")
BANDS = ("rows", "rows_tailsub", "tails", "joined")
TRIGS = ("H1a_all_cum", "H1a_naff_cum", "H1a_all_w5", "H1b_price")
HS = ("5", "10", "20", "40", "to_end")
ARMS3 = ("split", "naive_late", "naive")
BAND_LABEL = {"rows": "k 0–20 (rows)", "rows_tailsub": "k 0–20 (tail-joined subset)",
              "tails": "k 21–90 (tails)", "joined": "k 0–90 (continuous join)"}
TRIG_LABEL = {"H1a_all_cum": "H1a all-wallet cum **[PRIMARY]**",
              "H1a_naff_cum": "H1a non-affil cum *[secondary]*",
              "H1a_all_w5": "H1a all-wallet trailing-5 *[exploratory]*",
              "H1b_price": "H1b price ≥1.10×"}


def cell(res, arm, lane, band, trig, h):
    return res.get(f"{arm}|{lane}|{band}|{trig}|{h}")


def f4(x):
    return "—" if x is None else f"{x:+.4f}"


def mu2se(c, key="mu_kdemeaned", sekey="se_kdemeaned"):
    """mu ± 2 clustered SE. '*' = the 2-SE interval excludes 0. 'p' = provisional."""
    if c is None:
        return "—"
    mu, se = c.get(key), c.get(sekey)
    if mu is None:
        return "—"
    if se is None:
        return f"{mu:+.4f} (SE n/a)ᵖ"
    s = f"{mu:+.4f} ± {2*se:.4f}"
    if not (mu - 2 * se <= 0 <= mu + 2 * se):
        s += "*"
    if c.get("provisional"):
        s += "ᵖ"
    return s


def separated(c, key="mu_kdemeaned", sekey="se_kdemeaned"):
    if c is None or c.get("provisional"):
        return False
    mu, se = c.get(key), c.get(sekey)
    if mu is None or se is None:
        return False
    return not (mu - 2 * se <= 0 <= mu + 2 * se)


def tie_set(cells):
    """cells: list of (label, c). Leader = largest |mu|. Tie set = every non-provisional cell whose
    estimate cannot be separated from the leader at 2 SEs of the difference."""
    live = [(lb, c) for lb, c in cells
            if c and not c.get("provisional") and c.get("mu_kdemeaned") is not None
            and c.get("se_kdemeaned") is not None]
    if not live:
        return None, []
    lead_lb, lead = max(live, key=lambda t: abs(t[1]["mu_kdemeaned"]))
    out = []
    for lb, c in live:
        d = abs(c["mu_kdemeaned"] - lead["mu_kdemeaned"])
        sd = 2 * math.sqrt(c["se_kdemeaned"] ** 2 + lead["se_kdemeaned"] ** 2)
        if d <= sd:
            out.append(lb)
    return lead_lb, out


def main():
    import sys
    mfile = sys.argv[1] if len(sys.argv) > 1 else "measure.json"
    rfile = sys.argv[2] if len(sys.argv) > 2 else os.path.join(D, "RESULT.md")
    m = json.load(open(mfile if os.path.isabs(mfile) else os.path.join(D, mfile)))
    res = m["results"]
    L = []
    A = L.append

    A("## 4. Results (full corpus)")
    A("")
    A(f"Run: {m['n_row_files']} row files, {m['n_tail_files']} tail files, "
      f"{m['counters'].get('rows_seen', 0):,} rows read, "
      f"{m['counters'].get('rows_in_arm', 0):,} in-arm rows, "
      f"{m['n_clusters_seen']:,} clusters, {m['acc_entries']:,} accumulator entries. "
      f"Peak RSS **{m['peak_rss_kb']/1024:.0f} MB**, MemAvailable floor "
      f"**{m['min_mem_available_kb']/1024:.0f} MB** (abort threshold 400 MB), "
      f"{m['elapsed_s']:.0f} s.")
    A("")
    A("`*` = the 2-clustered-SE interval excludes 0. `ᵖ` = provisional (under 30 discordant rows "
      "or under 30 clusters) and enters no ranking.")
    A("")

    # ---- 4.1 estimator disagreement
    A("### 4.1 The five estimators disagree — and that disagreement is the headline")
    A("")
    A("Same cells, five ways of computing \"the effect\". `mu_kdemeaned` is the headline; "
      "`mu_cluster` is the same figure with the k main effect left in, so **the gap between those "
      "two columns is the k confound**; `mu_rowpaired` is the build phase's discordant-rows-only "
      "estimator.")
    A("")
    A("| cell (split arm) | k-demeaned **[headline]** | not demeaned | pooled CR1 | row-paired | k-strat |")
    A("|---|---|---|---|---|---|")
    for lane in LANES:
        for band in ("rows", "tails", "joined"):
            for trig in TRIGS:
                for h in ("5", "to_end"):
                    c = cell(res, "split", lane, band, trig, h)
                    if not c or c.get("mu_kdemeaned") is None:
                        continue
                    A(f"| {lane}·{band}·{trig}·h={h} | {mu2se(c)} | "
                      f"{mu2se(c, 'mu_cluster', 'se_cluster')} | "
                      f"{mu2se(c, 'mu_pooled_cr1', 'se_pooled_cr1')} | "
                      f"{mu2se(c, 'mu_rowpaired', 'se_rowpaired')} | {f4(c.get('mu_kstrat'))} |")
    A("")

    # ---- 4.2 headline grid
    A("### 4.2 Headline grid — split arm (primary), k-demeaned, ±2 clustered SE")
    A("")
    for lane in LANES:
        A(f"**Lane {lane}** (cluster = {'mint' if lane == 'W' else 'creator'})")
        A("")
        A("| band | trigger | h=5 | h=10 | h=20 | h=40 | to_end | K | disc | cens |")
        A("|---|---|---|---|---|---|---|---|---|---|")
        for band in BANDS:
            for trig in TRIGS:
                cs = [cell(res, "split", lane, band, trig, h) for h in HS]
                if not any(c and c.get("mu_kdemeaned") is not None for c in cs):
                    continue
                ref = next((c for c in cs if c), None)
                K = max((c.get("K_kdemeaned") or 0) for c in cs if c)
                dd = max((c.get("n_discordant_rows") or 0) for c in cs if c)
                cens = ref.get("censored_share")
                A(f"| {BAND_LABEL[band]} | {TRIG_LABEL[trig]} | " +
                  " | ".join(mu2se(c) for c in cs) +
                  f" | {K} | {dd} | {'—' if cens is None else f'{100*cens:.0f}%'} |")
        A("")

    # ---- 4.3 arm contrast
    A("### 4.3 Split vs naive_late vs naive — membership effect separated from period effect")
    A("")
    A("`naive` is the deployed follow list on **all** rows (biased: scored on the rows that "
      "selected it). `naive_late` is that same list restricted to `s > median`. So "
      "**naive → naive_late is the period effect** and **naive_late → split is the membership "
      "effect**. The build phase reported only naive vs split, which confounded the two (F4).")
    A("")
    A("| lane·band·trigger·h | split | naive_late | naive |")
    A("|---|---|---|---|")
    for lane in LANES:
        for band in ("rows", "joined"):
            for trig in TRIGS:
                for h in ("5", "to_end"):
                    cs = [cell(res, a, lane, band, trig, h) for a in ARMS3]
                    if not any(c and c.get("mu_kdemeaned") is not None for c in cs):
                        continue
                    A(f"| {lane}·{band}·{trig}·h={h} | " + " | ".join(mu2se(c) for c in cs) + " |")
    A("")

    # ---- 4.4 tie sets
    A("### 4.4 Tie sets at 2 clustered SEs (never an argmax)")
    A("")
    A("Within each (lane, band, horizon), the triggers that **cannot be separated from the leader** "
      "at 2 SEs of the difference. A tie set containing every trigger means the data does not "
      "distinguish them.")
    A("")
    A("| lane · band · h | leader | tie set (cannot be separated from the leader) |")
    A("|---|---|---|")
    n_all_tied = n_sets = 0
    for lane in LANES:
        for band in BANDS:
            for h in HS:
                cells = [(t, cell(res, "split", lane, band, t, h)) for t in TRIGS]
                lead, ts = tie_set(cells)
                if lead is None:
                    continue
                n_sets += 1
                live = sum(1 for _t, c in cells
                           if c and not c.get("provisional") and c.get("se_kdemeaned") is not None)
                if len(ts) == live and live > 1:
                    n_all_tied += 1
                A(f"| {lane} · {band} · h={h} | {lead} | {', '.join(ts)}"
                  f"{'  ← **all tied**' if len(ts) == live and live > 1 else ''} |")
    A("")

    # ---- 4.5 separation count
    tot = sep = prov = 0
    for k, c in res.items():
        if c["arm"] != "split":
            continue
        if c.get("mu_kdemeaned") is None:
            continue
        tot += 1
        if c.get("provisional"):
            prov += 1
        if separated(c):
            sep += 1
    A("### 4.5 How much is actually separated")
    A("")
    A(f"- Split-arm cells with an estimate: **{tot}**")
    A(f"- Of those, provisional (under 30 discordant rows or under 30 clusters): **{prov}**")
    A(f"- Non-provisional cells whose 2-clustered-SE interval excludes 0: **{sep}**")
    A(f"- Tie sets computed: **{n_sets}**, of which **{n_all_tied}** contain every live trigger "
      f"(i.e. the triggers are not distinguishable there).")
    A("")

    # ---- 5 accounting
    j = m["join"]
    ct = m["counters"]
    A("## 5. Join, censoring and selection accounting")
    A("")
    A("| quantity | value |")
    A("|---|---|")
    A(f"| Tail slot range | {j['tail_s_min']:,} → {j['tail_s_max']:,} |")
    A(f"| In-arm rows retained for the join | {j['rows_retained']:,} |")
    A(f"| …inside the tails' own slot range | {j['rows_retained_in_tail_slot_range']:,} |")
    A(f"| …of which joined to a tail | {j['rows_in_range_with_a_tail']:,} "
      f"(**{100*(j['row_to_tail_rate_in_range'] or 0):.2f}%**) |")
    A(f"| **Rows in range with NO tail** (broken ~1%, gap-voided, or open at restart) | "
      f"**{j['rows_in_range_without_a_tail']:,}** |")
    A(f"| Tails read | {j['tails_seen']:,} |")
    A(f"| Tails not matching a retained row (out of scope/arm — *not* a defect rate) | "
      f"{j['tails_not_matched_to_a_retained_row']:,} |")
    A(f"| **Duplicate tail join keys** (F18) | **{j['tail_duplicate_join_keys']}** |")
    A(f"| **Row join-key collisions** (F18) | **{j['row_join_key_collisions']}** |")
    A(f"| Rows retained inside the hibernation gap | "
      f"{ct.get('rows_retained_inside_hibernation_gap', 0):,} |")
    A(f"| Joined rows whose curve had completed/migrated (`complete_slot`) | "
      f"{ct.get('joined_with_complete_slot', 0):,} |")
    A(f"| Tail records with a bad vector length (never padded) | "
      f"{ct.get('tail_bad_vector_len', 0):,} |")
    A(f"| Tail records with an unexpected schema version | {ct.get('tail_bad_schema', 0):,} |")
    A(f"| Rows with a null non-affiliated flow slot (F21) | "
      f"{ct.get('rows_with_null_naff_flow', 0):,} |")
    A(f"| Rows with a null all-wallet flow slot (F21) | "
      f"{ct.get('rows_with_null_all_flow', 0):,} |")
    A(f"| Null price slots (F21) | {ct.get('row_null_price_slots', 0):,} |")
    A(f"| Rows excluded for a non-SOL quote | {ct.get('excl_quote_not_sol', 0):,} |")
    A(f"| **…of which had no `venue` key** (F20 reachability) | "
      f"**{ct.get('excl_quote_not_sol_on_venueless_row', 0)}** |")
    A(f"| Malformed JSON lines (live file being appended during the run) | "
      f"{ct.get('bad_json_lines', 0):,} |")
    A(f"| Row vectors with an unexpected length | {ct.get('bad_row_vector_len', 0):,} |")
    A("")
    A("**Censoring (F16).** Reported per cell and per condition in `measure.json` as "
      "`n_eval_fire` / `n_censored_fire` / `n_eval_nofire` / `n_censored_nofire` and "
      "`censored_share`. In the `rows` band (k ≤ 20) the h=20 and h=40 horizons are **fully "
      "censored by construction** — with triggers starting at k ≥ 1 there is no slot with 20 or 40 "
      "further slots inside the band — which is why those columns are empty above rather than zero.")
    A("")

    body = "\n".join(L)
    p = rfile if os.path.isabs(rfile) else os.path.join(D, rfile)
    txt = open(p).read()
    if "<!-- RESULTS_PLACEHOLDER -->" not in txt:
        raise SystemExit(f"placeholder missing in {p}")
    open(p, "w").write(txt.replace("<!-- RESULTS_PLACEHOLDER -->", body))
    print(f"spliced {len(L)} lines into {p}")
    print(f"split cells={tot} provisional={prov} separated={sep} tie_sets={n_sets} "
          f"all_tied={n_all_tied}")


if __name__ == "__main__":
    main()
