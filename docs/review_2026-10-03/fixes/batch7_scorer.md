# Batch 7 — the scorer: EV per send at our arrival (2026-10-04)

Crate: `/home/mdghlas/pump_scorer` (symlinked as `HFT_system/scorer`). Instruction: `batch7_scorer_prompt.md`.
Evidence: `research/docs/study_final/results/22_edge_only_selection/` (DECLARATION.md, RESULT_tables.md, select.py).
Nothing here was committed, the scorer was not started, no network connection was opened, no `.env` was read.

Baseline before any change: `nice -n 10 cargo test --jobs 2` → **364 passed, 0 failed, 8 ignored**.
The one earlier uncommitted change of this review (`src/registry.rs`: a creator that fails the consistency gate
leaves the list, test `a_creator_that_fails_the_consistency_gate_leaves_the_list`) is kept untouched.

## What was read first, and what it settled

- **The outcome set.** A wallet's headline edge (`edge_headline`, `n_headline`, `score.rs` `score_wallet_with`) is
  measured over the retained triggers that could have fired the bot: `size_sol >= --wallet-trigger-min-sol` (2.0) on a
  mint at least `--wallet-min-age-slots` (1) old, an unknown age passing; with the gates on the creation-slot triggers
  are already out. The arrival figures use exactly those rows, then leave out (and count) the rows that cannot be
  valued: no live exit policies (`policy_gen < 2` or `exits_valid == false`) or no stranger count (below).
- **The per-outcome count of non-affiliated buys in the trigger's slot.** No stored field is exactly it:
  `followers_g` counts DISTINCT wallets and includes the affiliated ones (`curve.rs`: `buyers_g` takes every
  `is_other` buy of slot 0); `near_followers` (`followers_within_3txi`) is distinct non-affiliated wallets within 3
  indexes only; `affiliated_n` is the flagged count (with the floor); `gap_txi` is the distance to the FIRST
  non-affiliated buy; a wallet row has no `n_buys0` (only creator rows do). The study counts `after_buys0` entries
  whose affiliated flag is false (buys, not wallets). So a new stored field was added: `Ext::strangers0`.
- **The study's formulas** (`select.py` pass 1): `ge2 = len([b for b in after_buys0 if not b[3]]) >= 2`;
  `j = sum(1 for b in after_buys0 if not b[3] and b[0] < X)`; value `= e - C_FILL_EXTRA if j == 0 else -C_MISS` with
  `e = sim["1"]["1"]["flip"]` (or `hold5` on the low third); side list `= sum(b[2] for b in after_buys0 if b[3])`,
  `has_side = any(b[3])`. In the scorer: `j == 0` ⇔ `ext.gap_txi` is `None` or `>= X`; `e` = `t1_reach` /
  `ext.hold5`; the side SOL = `affiliated_sol`.

## Item 1 — the flags

- **Test (first):** `config::tests::the_arrival_flags` (`src/config.rs:1261`): the seven defaults (113, 0.0018, 0.0023,
  10, gate on, 0.62, 0.80), their way into `ScoreParams::from_cli`, an own value for each, the validation (a count of
  0, a negative cost, bounds out of order or above 1 are refused; `--arrival-gap 0` is the study's X = 0 and passes),
  and that `--help` says "113 is the bar's arrival ... to be replaced by the bot's own measured landing gap".
- **Failure before:** did not compile — `error[E0609]: no field arrival_gap on type config::Cli` (and the same for the
  other six flags and the seven `ScoreParams` fields; 21 errors).
- **Change:** `src/config.rs:443-481` the flags `--arrival-gap`, `--arrival-miss-cost`, `--arrival-fill-cost`,
  `--arrival-min-triggers`, `--no-arrival-gate`, `--contention-mid-min`, `--contention-high-min` with their help;
  `src/config.rs:797-812` the validation; `src/score.rs:133-151` the defaults as named constants with their source;
  `src/score.rs:2903-2914` the `ScoreParams` fields, `:2935-2941` their defaults, `:2963-2969` `from_cli`.
- **Pass after:** `test config::tests::the_arrival_flags ... ok`.

## Item 2a — the stored stranger count (`Ext::strangers0`), with checkpoint compatibility

- **Tests (first):**
  - `curve::tests::strangers_are_the_non_affiliated_buys_of_the_trigger_slot` (`src/curve.rs:2367`): a constructed
    slot — two run buys (affiliated), one wallet buying twice (two strangers), a sell, a next-slot buy — gives
    `strangers0 == 2`, equal to the count of `after_buys0` entries with the flag false, while `followers_g == 3`;
    an empty slot gives 0; the floor's flags leave the count as the row's flag does.
  - `engine::tests::the_stranger_count_matches_the_recorded_row` (`src/engine.rs:2880`): the reading checked against a
    study row written by the real evaluation path (`recorded()`): for the same trigger the row's `after_buys0` has
    non-affiliated offsets `[10, 120, 121]`, the stored outcome has `ext.strangers() == Some(3)` and
    `ext.gap_txi == Some(10)`, `followers_g == 2`; the study's `j` at X = 113 is 1.
  - `score::tests::the_stranger_count_reads_back_unknown_from_every_older_row` (`src/score.rs:5088`): the 24-element
    extension block (version 8/9), the 17-element one (version 6/7), no block at all, and whole wallet rows of 16, 25,
    26, 34, 39 and 41 elements plus a creator row all read back `strangers() == None`; an older row is written back
    byte for byte as it was read (an unknown count is not written); a known count (0, 2, 254) is the 25th element and
    round-trips.
- **Failure before:** did not compile — `no field strangers0 on type curve::Outcome`, `no method named strangers found
  for struct score::Ext`, `cannot find value STRANGERS_UNKNOWN` (16 errors).
- **Change:** `src/curve.rs:738-745` the field on `curve::Outcome`, `:1030-1032` `STRANGERS_MAX` (254, so 255 stays
  free for "unknown"), `:1329-1330` the count, taken from the same flags that mark `after_buys0`;
  `src/engine.rs:185` copied into the outcome's extension for both roles; `src/score.rs:229-246` `Ext::strangers0`
  (one byte with the sentinel `STRANGERS_UNKNOWN = 255`, read through `Ext::strangers()` — the block had exactly one
  byte of padding, so `Ext` stays 72 B and the wallet row 208 B: the outcome budget does not move), `:296-339` a
  hand-written `Serialize` for `ExtRow` (24 elements, a 25th only when the count is known), `:381-383` the visitor
  reads the optional 25th, `:476-477` unknown when absent. The checkpoint version does not move (the element is
  optional, like the gate block before it).
- **Pass after:** the three tests `ok`; whole suite 368 passed (364 + 4), `outcome_sizes_match_the_documented_budget`
  and the two exact-text serialisation tests unchanged and passing.

## Item 2b — the arrival figures per wallet (`score::arrival_stats`)

Decisions taken here (each is in `ARRIVAL_DEF`, the README and the tests):
- one outcome set for the contention share, the EV and the fill share: the headline triggers that carry live v3 exits
  AND the stranger count (`n_arrival`); the headline triggers left out are counted (`n_arrival_left_out`). The study
  measures the share and the EV on the same rows of a lead.
- **a figure exists only when it is measured**: below `--arrival-min-triggers` (10, the study's lead depth) the share,
  the third, the EV and the fill share are `null`, the assigned exit is the engine's `flip`, and neither the order nor
  the gate reads them. A share over three triggers would otherwise set the bot's fee premium (`fee_rule::Tercile`).
- unweighted means (the study's), not the 24-hour recency weights of the other edges.
- the side figures (`side_share`, `side_sol_p50_all`) are over the headline triggers with live v3 exits (`n_side`;
  they do not need the stranger count), `null` under the same depth; a trigger "carried side buys" when its
  `affiliated_sol > 0` (the flagged COUNT is floored, the SOL is not).

- **Tests (first):** `score::tests::the_arrival_figures_mirror_the_study` (twelve constructed triggers; the EV and the
  fill share against the study's arithmetic written out independently in the test, at X = 113, 175 and 0, and with
  other costs; a gap of exactly 113 fills, 112 does not), `the_low_third_is_valued_under_hold5` (share 0.417 → low →
  `hold5`; the flip EV is negative, the hold5 EV positive, the figure is the hold5 one; the bounds 0.62 / 0.80 exactly
  and as flags), `arrival_figures_need_the_depth_and_count_what_they_leave_out` (9 triggers → nothing measured; rows
  without live exits, with a version-6/7 block or without the count are left out and counted; `{}` reads back
  unmeasured), `the_score_takes_the_arrival_figures_over_the_headline_triggers` (1-SOL and creation-slot triggers are
  out; no recency weight; the JSON carries `arrival.*`).
- **Failure before:** seen against a stub that returned the default — `the_arrival_figures_mirror_the_study`:
  `left: (0, 0, 0) right: (12, 0, 113)`; `the_low_third_is_valued_under_hold5`: `left: (None, Flip) right: (Some(Low),
  Hold5)`; the other two likewise (4 failed).
- **Change:** `src/score.rs:3653-3790` — `ARRIVAL_DEF`, `Contention` (`of`, `name`, `exit`), `ArrivalStats`,
  `arrival_stats`; `WalletScore::arrival`; `score_wallet_with` calls it on the headline rows it already builds.
- **Pass after:** the four tests `ok`.

## Item 3 — the arrival gate (`no_edge_at_arrival`)

- **Tests (first):** `score::tests::the_arrival_gate_refuses_a_measured_wallet_without_an_edge_at_arrival`
  (`src/score.rs:6524`: `ev_arrival <= 0` on at least `--arrival-min-triggers` triggers → `no_edge_at_arrival`,
  break-even included; fewer triggers or no figure → not judged; a wallet refused earlier keeps its verdict; an
  ungated one is not judged; `--no-arrival-gate` and a higher `--arrival-min-triggers` restore the listing; the
  verdict is not listable, is written `no_edge_at_arrival`, and `WALLET_GATES_DEF` names it) and
  `a_leader_whose_copies_never_fill_at_our_arrival_is_not_listed` (`:6562`, through `score_wallet_with` with every
  other gate passed: a stranger 5 indexes behind each of twelve 2-SOL triggers → fill share 0, EV −0.0018 →
  `no_edge_at_arrival`, not listed; nobody ahead → `leader`, listed; `--arrival-gap 5`, `--no-arrival-gate`, nine
  triggers, gates off → not refused).
- **Failure before:** seen against a no-op stub — `left: Leader right: NoEdgeAtArrival` ("breaking even is not an
  edge") and `left: (Leader, true) right: (NoEdgeAtArrival, false)` (2 failed).
- **Change:** `src/score.rs:3822-3827` the verdict `WalletVerdict::NoEdgeAtArrival` (last, so the order of the others
  does not move; name `no_edge_at_arrival`; not listable); `:4217-4236` `arrival_requirement`; `:4497` called after
  `listing_requirements` in `score_wallet_with`; `WALLET_GATES_DEF` (`:110`) gains the gate with its declared source
  and the held-out figures of `RESULT_tables.md` E2 (87 refused leads +0.0026 ± 0.0023 per send at 113, 276 kept
  +0.0317 ± 0.0021). Creators are not touched (the function reads a wallet gate only). A refused wallet takes the
  path every gate rejection takes: `status: rejected`, off the list, archived, back only by passing every gate.
- **Pass after:** both tests `ok`.

## Item 5a — the lead's side wallets by identity (the bounded store), and our own keys are no strangers

- **Tests (first):**
  - `curve::tests::side_wallets_are_named_and_our_own_fill_is_no_stranger` (`src/curve.rs:2427`): the flagged buyers of
    a trigger are named once each, never the lead itself, never a buy only the bundle floor promoted, never an
    `--exclude-wallet` key; with a key of ours named, its unflagged buy leaves the stranger count and does not set the
    gap (strangers 2 → 1, gap 5 → 7), while the recorded row's flags do not move.
  - `score::tests::the_side_book_counts_identities_per_trigger`, `..._is_bounded_and_evicts_the_least_frequent`,
    `..._survives_the_checkpoint_and_an_older_accumulator_reads_back_empty` (`src/score.rs:6658`, `:6683`, `:6722`): one
    count per trigger; named only from 2 triggers, most frequent first, at most 8; at most 12 identities a lead (36 B
    each), a newcomer evicts the least frequent / least recently seen, an established side wallet survives 100 one-off
    buyers; the store is written under the accumulator's `s`, an older accumulator (no `s`) reads back empty, an
    empty store is not written, a list over the cap is cut on load; two stores merge by identity.
  - `engine::tests::the_engine_records_a_leads_side_wallets_by_identity` (`src/engine.rs:2912`): through the engine, D
    flagged behind two of W's triggers is `{D, 2}` on W's accumulator, a stranger is not there, a creation-slot
    trigger feeds nothing, and the store round-trips with the accumulator.
- **Failure before:** seen against stubs — `left: [] right: [5PjD…]` (curve), `left: [] right: [SideWallet { …, count:
  2 }]` (engine), `left: 0 right: 3`, `left: 0 right: 12`, and the missing `"s":` text (score); 5 failed.
- **Change:** `src/curve.rs:745-752` `Outcome::side_wallets`, `:1322-1332` filled from the candidates the fill-time
  rules flagged (run promotion included) BEFORE the floor, minus the lead and the `--exclude-wallet` keys;
  `:1394-1440` the stranger count and the first-competitor gap now skip a key of ours (the doc of `Outcome::build`
  says why: a copy of ours that landed first behind a lead would otherwise read as a stranger ahead of us and turn
  the arrival figures against exactly the leads we copy well). `src/score.rs:2185-2310` `SIDE_WALLETS_CAP` (12),
  `SIDE_WALLETS_TOP` (8), `SIDE_WALLETS_MIN_COUNT` (2), `SideWallet`, `SideSeen`, `SideBook` (`note`, `merge`, `top`,
  a bounded `Deserialize`); `:2326-2330` `WalletAcc::side` (`"s"`, defaulted, skipped when empty);
  `src/engine.rs:2241-2253` the engine feeds it per recorded wallet trigger (not for a creation-slot trigger);
  `src/import.rs:443` `--import-checkpoint` merges it.
- **Memory:** 24 B (an empty vector) per tracked wallet, plus 36 B per identity, at most 432 B a lead; the absolute
  ceiling at `--max-wallets 300000` is 137 MB if every tracked wallet filled its store.
- **Pass after:** the five tests `ok`; whole suite 379 passed.

## Item 4 — the follow list's order inside a tier

- **Test (first):** `registry::tests::inside_a_tier_wallets_are_ordered_by_the_ev_at_our_arrival`
  (`src/registry.rs:3353`): five listed-tier wallets — N (EV +0.308, bound 0.14), S (+0.198, 0.20), C (the best edge,
  0.50, but a stranger ahead on 9 of 12 triggers: EV +0.123), H and L (1.5-SOL triggers only: no EV; bounds 0.45,
  0.25) — one probation wallet P (EV +0.898) and a stable creator K. Wanted order `K N S C H L P`.
- **Failure before:** `left: "KCHLSNP" right: "KNSCHLP"` (the old order, by the lower bound).
- **Change:** `src/registry.rs:2287-2313` `follow_list`: after the tier and the role, wallets with a measured
  `ev_arrival` (at least `--arrival-min-triggers` triggers) come first, by it, descending; the rest keep the old key
  (`rank_key`, the listing lower bound) behind them; creators and the tier structure are not touched; with
  `--no-wallet-gates` the old order stands (creators and wallets are not ordered apart there). `FOLLOW_RANKING` says
  it: "the wallets our copies earn the most on per send at our arrival come first".
- **Pass after:** `ok`; `--follow-top 3` cuts after the new order (`KNS`); with a depth nobody reaches the old order
  is back (`KCHLSNP`).

## Item 5b — `bot_hints`

- **Test (first):** `registry::tests::bot_hints_carry_the_arrival_figures_and_the_side_wallets`
  (`src/registry.rs:3411`): for a wallet the hints carry `contention_share` 0.75, `contention_tercile` `"mid"`,
  `exit_arrival` `"flip"`, `ev_arrival`, `fill_share_arrival` 0.25, `n_arrival` 12, `arrival_gap` 113, `side_share`
  7/12, `side_sol_p50_all` 1.0 (the median over all twelve triggers, five zeros included, while the old
  `side_sol_p50` is 0.0), `n_side` 12 and `side_wallets` `[{address, count: 3}, {address, count: 2}]` (the identity
  seen once is not named); a wallet under the depth has the keys with `null` (and `exit_arrival` `"flip"`,
  `side_wallets` `[]`); a creator has none of the keys; `BOT_HINTS_DEF` names every key; `follow_list.csv` carries
  eleven new columns in front of the gate columns and every line has the header's column count; the registry entry
  keeps both through its JSON and an entry written before them reads back unmeasured with no identity.
- **Failure before:** `called Option::unwrap() on a None value` (the stub carried no arrival hints).
- **Change:** `src/score.rs:2963` `WalletScore::side_wallets` (`:4702` from `acc.side.top()`); `src/registry.rs:328-336`
  `WalletDetail::arrival` and `::side_wallets` (both defaulted, so an older `registry.json` and archive line load);
  `:2131-2154` `ArrivalHints`, flattened into `BotHints` for wallets only (`:1055`); `BOT_HINTS_DEF` (`:139`) and the
  new `arrival_definition` of `follow_list.json` and `wallets_latest.json` (`score::ARRIVAL_DEF`); `:3102-3122`
  `arrival_csv`, the CSV header and row.
- **Pass after:** `ok`.

## The report round's counts (what the dry run prints from)

- **Test (first):** `report::tests::a_round_counts_the_arrival_figures` (`src/report.rs:2146`): eight scored wallets →
  `counts.arrival` = measured 7, positive 6, low 5 / mid 1 / high 1, side reference above zero 1, with a named side
  wallet 1; `wallet_verdicts.no_edge_at_arrival` 1; with `--no-arrival-gate` nobody is refused and the figures stay.
- **Failure before:** `left: (0, 0) right: (7, 6)` (an empty counts block).
- **Change:** `src/report.rs:151-166` `ArrivalCounts`, `:238-251` filled over every scored wallet in `build_snapshot`.
- **Pass after:** `ok`. Whole suite: 382 passed.

## The back-fill of the stranger count (`--backfill-rows`), so the saved state can be judged at all

Every outcome in the saved state predates the count. The recorded rows carry it (`after_buys0`, the flag of every buy
behind the lead), and `--backfill-rows` already reads those rows for the wallet gates, so the same pass now fills the
count; without it the dry run would have shown no third and no EV for any wallet.

- **Test (first):** `backfill::tests::the_stranger_count_is_back_filled_from_the_rows_after_buys`
  (`src/backfill.rs:384`): rows with 6-element and 4-element `after_buys0` entries, an empty list (a count of 0), no
  key at all and an entry without a flag (both unknown, the row still fills the own entry); a count an outcome
  already carries is not overwritten; a second pass changes nothing.
- **Failure before:** `left: (6, 0) right: (6, 3)` (matched 6, filled 0).
- **Change:** `src/backfill.rs:86` the row's `after_buys0` read loosely, `:141` `strangers_of`, the mark tuple gains
  the count, `Applied::strangers_filled`, the log line. The two existing back-fill tests were adapted mechanically to
  the three-element mark and the new counter (their assertions did not change).
- **Pass after:** the three back-fill tests `ok`.
- **Not possible:** the side wallets' identities — a row has the flag of each buy, not who made it.

## The banner

`config::tests::the_arrival_flags` gained the assertion first (failed: the banner had no `arrival` line), then
`src/main.rs:225` the `arrival` line: the gap (and that 113 is the study's, to be replaced by the bot's own), the two
costs, the bounds, the depth, and whether the gate lists or refuses.

## Item 6 — the gate dry run on a COPY of the saved state

Copy: `/tmp/claude-1000/batch7_dryrun/` (`state.json` 548,771,248 B, `registry.json`, `registry_archive.jsonl`,
copied from `out_v1/`; sha256 of the three originals taken before and compared after: unchanged). Command, as the
test's doc comment gives it:

```
PUMP_STATE_PROBE=/tmp/claude-1000/batch7_dryrun/state.json PUMP_ROWS_PROBE=out_v1/rows \
  nice -n 10 cargo test --release --jobs 2 -- --ignored --nocapture a_real_checkpoint_dry_runs_the_wallet_gates
```

`test tests::a_real_checkpoint_dry_runs_the_wallet_gates ... ok` (27 s). The test (`src/main.rs`) now also prints the
arrival figures, the comparison line and the first 15 wallets of the new order. Output:

- **Compatibility:** `registry: 1,259 wallets, 255 creators loaded ...; archive: 3,153 records read, 2,647 indexed, 0
  corrupt`; `resumed checkpoint: wallets 144,050, creators 42,176, rings 29,787, credits 7,595,331, last slot
  449095528`. The saved checkpoint, registry and archive load unchanged.
- **Back-fill:** `40 files (0 not read to the end), 398407 lines (0 unparsed), 250803 rows of tracked wallets ->
  matched 171190, strangers_filled 171190`. The rows directory holds 40 hourly files, so about a fifth of the retained
  outcomes got a count.
- **Verdicts over every scored wallet:** thin 102,572, creation_buyer 19,016, buys_tops 10,035, crowd_rider 4,822,
  dev_side 2,223, no_motion 1,623, not_leader 895, inconsistent 892, leader 819, same_entity 771, undecodable 375,
  **no_edge_at_arrival 7**. In the registry: 4 of the 751 entries the gates exclude are `no_edge_at_arrival`.
- **Arrival figures (gap 113, miss 0.0018, fill 0.0023, depth 10):** **296 of 144,050 scored wallets carry an
  `ev_arrival`, 117 of them positive**, over 16,531 headline triggers; 60,289 headline triggers were left out (no
  live exits or no stranger count — mostly the count, which only the 40 hours of rows could give).
- **Contention thirds of those 296:** low 223 (exit hold5), mid 46, high 27 (exit flip).
- **Side wallets:** `side_sol_p50_all > 0` on 2 of the 1,126 leads it is measured on; a named identity on **0** leads
  — expected: the identities are stored from this build on, the saved state has none, and the rows cannot give them.
- **The new order, dormancy ignored:** 773 registered wallets pass every gate, **27 of them with an `ev_arrival`**;
  771 remain after the class and flag filters (listed tier 557, probation 214). The written list itself is empty
  (`excluded_dormant 1171`), as expected of a state 12 days old. The first 15:

| rank | address | group | class | ev_arrival | fill_share | n | third | exit | lower_bound |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 9LXWa7V3AE15VfBupcx5gDts2ix3Y9NzbcKZKjkkq6hV | listed | strict | +0.1997 | 0.479 | 48 | mid | flip | +0.4077 |
| 2 | 8DgVVtnNZQRKu4Cx6xeAMTukUHMTE3f2Cqb1wMzJ9beU | listed | strict | +0.1131 | 0.545 | 11 | low | hold5 | +0.1446 |
| 3 | D4pycXUXjs7FEWES39RMwfrs2E5LsbxGm5asCX6Tthqu | listed | neutral | +0.0978 | 0.800 | 15 | low | hold5 | +0.0575 |
| 4 | 4vw54BmAogeRV3vPKWyFet5yf8DTLcREzdSzx4rw9Ud9 | listed | strict | +0.0839 | 0.308 | 39 | high | flip | +0.3599 |
| 5 | 3VUNtVtjjx5ckUojT7UocJ5fbuAJRsNUXNfTBnPte9vC | listed | hot | +0.0831 | 0.500 | 24 | mid | flip | +0.1042 |
| 6 | ardinRsN1mNYVeoJWTBsWeYeXvuR9UUDGMsCDKpb6AT | listed | strict | +0.0596 | 0.364 | 33 | mid | flip | +0.2300 |
| 7 | AuPp4YTMTyqxYXQnHc5KUc6pUuCSsHQpBJhgnD45yqrf | listed | strict | +0.0486 | 0.455 | 11 | high | flip | +0.2226 |
| 8 | 8deJ9xeUvXSJwicYptA9mHsU2rN2pDx37KWzkDkEXhU6 | listed | hot | +0.0472 | 0.556 | 45 | high | flip | +0.0765 |
| 9 | 6qudAN2kV8mtCcYJxb5QQ6Vr15itdHHdeVbYm99NKMhy | listed | strict | +0.0461 | 0.457 | 35 | low | hold5 | +0.1219 |
| 10 | CpsbrLtFBJjqLfvwwEBxz48SkjqJox2XLNzxcVxeBDT1 | listed | neutral | +0.0411 | 0.600 | 10 | low | hold5 | +0.0752 |
| 11 | BY58Z7N5Adarkx5ed78AzKvR7Kxrq795aa1boZsYyVBT | listed | strict | +0.0396 | 0.636 | 11 | mid | flip | +0.1944 |
| 12 | 3LUfv2u5yzsDtUzPdsSJ7ygPBuqwfycMkjpNreRR2Yww | listed | neutral | +0.0340 | 0.462 | 26 | high | flip | +0.0683 |
| 13 | 3HcgRfyULnLs4CbuWiPmxjQTgoVtWChw26gJ1ogWxBjj | listed | strict | +0.0249 | 0.417 | 12 | low | hold5 | +0.1023 |
| 14 | 4PNVXXCS2XizZUa6hN3Z9ezyu28FYzFEifGoiyMyJX7p | listed | strict | +0.0215 | 0.500 | 10 | mid | flip | +0.0705 |
| 15 | a16ZRRPYzkCgED9ECcFd9vdrFzW775Z2DqmAEsSZDGE | listed | strict | +0.0213 | 0.250 | 12 | high | flip | +0.0882 |

- **For comparison only (printed by the test, not what the scorer publishes):** the same figures over every trigger
  from 0.5 SOL instead of the headline ones from 2 SOL: 4,648 wallets would carry an `ev_arrival` (1,422 positive,
  3,226 at or under zero), thirds low 4,068 / mid 398 / high 182, over 171,190 triggers; of the 773 registered wallets
  that pass every gate, 225 would carry one (against 27).

## Final runs

- `nice -n 10 cargo test --jobs 2` → **383 passed, 0 failed, 8 ignored** (364 before + 19 new; no existing test's
  assertion was changed — two back-fill tests were adapted to the three-element mark, see above).
- `nice -n 10 cargo clippy --all-targets --jobs 2 -- -D warnings` → clean (two findings on the way — two test-only
  methods and one type alias — fixed).
- The dry run above, on the final code.

## Where things are now (line numbers at the end of the batch, before the follow-up below, which moved the lines of `score.rs`, `config.rs` and `main.rs` by a few; the per-item entries above cite the lines as of their step)

- `src/config.rs`: flags `:443-481`, validation `:798-813`, test `:1262`.
- `src/curve.rs`: `Outcome::strangers0` `:747`, `::side_wallets` `:754`, `STRANGERS_MAX` `:1041`, the identities
  `:1324-1334`, the stranger count and the own-key rule `:1396-1442`, tests `:2399`, `:2429`.
- `src/engine.rs`: `:185` (the count into the extension), `:2241-2253` (the store is fed), tests `:2885`, `:2912`.
- `src/score.rs`: `WALLET_GATES_DEF` `:110`, defaults `:133-151`, `Ext::strangers0` `:237`, `STRANGERS_UNKNOWN`
  `:241`, `ExtRow` serialise / read `:305`, `:384`, the side store `:2186-2310`, `WalletAcc::side` `:2333`,
  `WalletScore::arrival` / `::side_wallets` `:2963`, `:2966`, `ScoreParams` `:3106-3116`, `ARRIVAL_DEF` `:3790`,
  `Contention` `:3796`, `ArrivalStats` `:3840`, `arrival_stats` `:3869`, the verdict `:3953`, `arrival_requirement`
  `:4355`, called `:4597`, `:4623`, tests `:5386`, `:6523-6625`, `:6658-6722`, `:6749`, `:6787`.
- `src/registry.rs`: `FOLLOW_RANKING` `:129`, `BOT_HINTS_DEF` `:139`, `WalletDetail` `:332`, the hints `:1055`,
  `ArrivalHints` `:2140`, the order `:2287-2313`, `arrival_definition` `:2542`, `arrival_csv` `:3104`, tests `:3353`,
  `:3411`.
- `src/report.rs`: `ArrivalCounts` `:153`, the counting `:244-260`, `arrival_definition` `:807`, test `:2154`.
- `src/backfill.rs`: `:86`, `:141`, test `:384`. `src/import.rs:443`. `src/main.rs`: banner `:225`, dry run `:836-928`.
- `README.md`: the flag table `:161-167`, "Arrival figures and the arrival gate" `:762-805` with the verdict rows
  `:731-732`, the registry fields `:843-848`, "The order inside a tier" `:994`, the hints row `:1021`, Outputs (banner,
  the CSV columns, `state.json`, the `arrival` / `side_wallets` columns, the counts) and the memory note.

## What the reader should know before this runs

1. **The outcome set is the headline triggers, as instructed — and that is narrower than the study's and the bot's.**
   A headline trigger is at least `--wallet-trigger-min-sol` (2 SOL); the study's hot rows and the bot's own trigger
   floor (`min_trigger_lamports` 500,000,000, "study_population") start at 0.5 SOL. On the saved state that leaves
   27 of the 773 gate-passing registered wallets with a measured `ev_arrival` (225 over the 0.5-SOL set), so the
   order and the gate touch few wallets until either the rings fill with counted outcomes or the set is widened.
   Widening it is one filter in `score_wallet_with`; it is a decision, not a routine matter, so it was not taken here.
2. **The thirds are the study's thirds of HOT leads.** A stored outcome does not say whether its row was hot when it
   was written, so a wallet's share is over all its headline triggers. On the saved state 223 of 296 measured wallets
   fall in the low third (and 4,068 of 4,648 over the wider set): most wallets are less contested than the study's
   hot leads, so most are assigned `hold5`. The study's non-hot bounds were 0.32 / 0.53 and its non-hot section is
   labelled exploratory. `--contention-mid-min` / `--contention-high-min` are flags for that reason.
3. **113 is not our gap.** It is the bar's arrival in the study; the help, the banner, the README and `ARRIVAL_DEF`
   all say it is to be replaced by the bot's own measured landing gap.
4. **Our own keys.** A buy by an `--exclude-wallet` key is no longer a stranger and no longer sets `gap_txi` /
   `followers_within_3txi` (it was counted before this batch). Without that, every lead we copy well would read as a
   lead with a stranger ahead of us and the gate would delist it. The recorded rows' flags do not move; a count
   back-filled from a row cannot know the buyer, so rows written while our key traded would count it.
5. **The bot does not read the new hints yet** except `contention_tercile` / `contention_share` (`bot/src/list.rs`),
   which now arrive and will set the fee premium by third. `exit_arrival`, `side_sol_p50_all` and `side_wallets` are
   exported for it to use; nothing in the bot was changed here.
6. **A checkpoint written by this build cannot be read by the build before it** (a 25-element extension block, the
   `s` store), as with every earlier optional block; copy `state.json` aside before the first start.
7. **Creators** carry no arrival figure, are not judged by the gate and keep their order. The side-wallet store is on
   wallet accumulators only.

# Follow-up (2026-10-04, from the lead)

Same rules as the batch (one `nice -n 10 cargo ... --jobs 2` at a time, no scorer start, no network, no commit).

## (A) The arrival figures over the triggers the bot acts on (`--arrival-trigger-min-sol`, default 0.5)

Decided by the lead: the study (22_edge_only_selection) used the recorder's lane-W rows, which start at 0.5 SOL, and
the bot's engine acts from `classes[].min_trigger_lamports` = 0.5 SOL, so the arrival statistics are taken over a
wallet's outcomes of at least `--arrival-trigger-min-sol` (mint age at least `--wallet-min-age-slots`; live v3 exits
and a known stranger count still required) — not over the 2-SOL headline set. The headline edge and every existing
gate keep their own sets.

- **Tests (first):** `score::tests::the_score_takes_the_arrival_figures_over_the_triggers_the_bot_acts_on` (replaces
  the headline-set test of item 2b): twelve 2-SOL triggers plus five of 0.6 SOL, one of 0.4 SOL and one in a creation
  slot → `n_headline` stays 12 while `n_arrival` and `n_side` are 17; the contention share is 10/17 (low, `hold5`)
  where the 2-SOL triggers alone said 10/12 (high, `flip`); `--arrival-trigger-min-sol 2` gives the headline set's
  figures back; the gates on change nothing. `config::tests::the_arrival_flags` gained the default 0.5, its way into
  `ScoreParams`, an own value, a negative value refused, the help text ("the bot's own trigger floor, engine
  classes[].min_trigger_lamports") and the banner ("triggers of at least 0.5 SOL").
- **Failure before** (the flag parsed, the score not yet reading it): `left: ArrivalStats { n_arrival: 12, ...
  contention_tercile: Some(High), exit_arrival: Flip ... } right: ArrivalStats { n_arrival: 17, ...
  contention_tercile: Some(Low), exit_arrival: Hold5 ... }`; the banner assertion failed too.
- **Change:** `src/config.rs:467-473` the flag `--arrival-trigger-min-sol` (default
  `score::DEFAULT_ARRIVAL_TRIGGER_MIN_SOL` = 0.5, `src/score.rs:153`) and `:813` its validation; `src/score.rs:3124`
  `ScoreParams::arrival_trigger_min_sol`, `:3884` `arrival_rows` (at least that size, mint age at least
  `--wallet-min-age-slots`, an unknown age passing, a creation-slot trigger never), and `:4622` `score_wallet_with`
  now calls `arrival_stats(&arrival_rows(os, &p), &p)`; `src/main.rs:893` the dry run's registered-wallet lines and
  `:951` its `PUMP_WALLETS_PROBE` output; the headline rows, `edge_headline` and
  every gate's own set are untouched. `ARRIVAL_DEF`, `WALLET_GATES_DEF`, `BOT_HINTS_DEF`, `FOLLOW_RANKING`, the
  banner, the help texts, the report counts' docs and the README (flag row, the figure table, the order paragraph,
  the counts) no longer say "headline" for these figures.
- **Pass after:** both tests `ok`; whole suite 383 passed (the count is unchanged: one test replaced one).

### The dry run again (same copy, `--arrival-trigger-min-sol 0.5`)

Same command, plus `PUMP_WALLETS_PROBE=/tmp/claude-1000/batch7_dryrun/probe_wallets.txt` for (B). `test ... ok`, 24 s.
Checkpoint, registry, archive and back-fill lines as before (171,190 stranger counts filled).

- Over every scored wallet (for the record): 4,648 of 144,050 carry an `ev_arrival` (1,422 positive), over 171,190
  triggers, 614,874 triggers of that size left out; thirds low 4,068 / mid 398 / high 182; `no_edge_at_arrival` 132;
  `side_sol_p50_all > 0` on 208 of 15,921 leads measured; named identities 0 (the old state has none).
- **The registered wallets that pass every gate, dormancy ignored** (what was asked):
  - **739 pass every gate** (475 of class hot or strict);
  - **182 of them carry an `ev_arrival`** (102 hot or strict);
  - **the arrival gate refuses 56 more** that every earlier gate passed (18 hot or strict);
  - **thirds low / mid / high:** of the 182: **81 / 66 / 35**; of their 102 hot or strict ones: **26 / 47 / 29**; of
    the 56 refused: 29 / 12 / 15; of the 18 refused hot or strict ones: 1 / 6 / 11;
  - **`side_sol_p50_all` > 0 on 3** of the 579 it is measured on (`side_share` > 0 on 508);
  - 738 remain after the class and flag filters (listed tier 525, probation 213). The top 15 of the new order:

| rank | address | group | class | ev_arrival | fill_share | n | third | exit | lower_bound |
|---|---|---|---|---|---|---|---|---|---|
| 1 | EVqxB3F6iUBeWsTpBFQqWwxpqUS8s4NrzgxBvQ2VRbTq | listed | strict | +0.2455 | 0.667 | 39 | low | hold5 | +0.2965 |
| 2 | 9LXWa7V3AE15VfBupcx5gDts2ix3Y9NzbcKZKjkkq6hV | listed | strict | +0.2007 | 0.480 | 50 | mid | flip | +0.4077 |
| 3 | D4pycXUXjs7FEWES39RMwfrs2E5LsbxGm5asCX6Tthqu | listed | neutral | +0.0978 | 0.800 | 15 | low | hold5 | +0.0575 |
| 4 | FdSShBiR1nBtxQzhwNMszyRdcvMVLiAeVraJLvERERZL | listed | strict | +0.0957 | 0.531 | 49 | mid | flip | +0.1661 |
| 5 | 8DgVVtnNZQRKu4Cx6xeAMTukUHMTE3f2Cqb1wMzJ9beU | listed | strict | +0.0957 | 0.467 | 15 | mid | flip | +0.1446 |
| 6 | BY58Z7N5Adarkx5ed78AzKvR7Kxrq795aa1boZsYyVBT | listed | strict | +0.0921 | 0.600 | 20 | mid | flip | +0.1944 |
| 7 | SLoWPaXdRLHMu1hbRKU5ephmKC6dJZNWPCzU2zewJyf | listed | strict | +0.0889 | 0.353 | 17 | mid | flip | +0.1721 |
| 8 | 5FnE3q4tcDkEjRGuHgcxoBLXoZjWXDE5xEpJyneHDc9g | listed | strict | +0.0874 | 0.643 | 14 | low | hold5 | +0.1075 |
| 9 | DPHgMJPRP6iUtdTwvjUJm6b5MaWqWQHPH9P5gLsTYUkm | listed | strict | +0.0857 | 0.200 | 15 | mid | flip | +0.1383 |
| 10 | 3VUNtVtjjx5ckUojT7UocJ5fbuAJRsNUXNfTBnPte9vC | listed | hot | +0.0851 | 0.483 | 29 | mid | flip | +0.1042 |
| 11 | 4vw54BmAogeRV3vPKWyFet5yf8DTLcREzdSzx4rw9Ud9 | listed | strict | +0.0834 | 0.280 | 50 | high | flip | +0.3599 |
| 12 | 6QRdkwTSk9Kop6VdqSkSPah7a3HfqKHU5DD4BqMFCUQP | listed | strict | +0.0832 | 0.300 | 10 | low | hold5 | +0.1328 |
| 13 | 4PNVXXCS2XizZUa6hN3Z9ezyu28FYzFEifGoiyMyJX7p | listed | strict | +0.0771 | 0.727 | 22 | mid | flip | +0.0705 |
| 14 | ardinRsN1mNYVeoJWTBsWeYeXvuR9UUDGMsCDKpb6AT | listed | strict | +0.0724 | 0.340 | 50 | mid | flip | +0.2300 |
| 15 | 4ofU9AjZ5zVVWNzxvgf79FMXj9V2ZQxwRsQPX7Qnfnb5 | listed | strict | +0.0681 | 0.143 | 14 | mid | flip | +0.0680 |

Against the headline set of the first dry run: 27 → 182 passing wallets with an `ev_arrival`; 4 → 56 registered
wallets refused by the gate; passing wallets 773 → 739. Over every scored wallet leader + same_entity +
no_edge_at_arrival is 1,597 in both runs (819 + 771 + 7 before, 786 + 679 + 132 now): the same-entity pass runs
after the arrival gate, so a wallet the gate refuses is neither folded as `same_entity` nor kept as a group's
representative, and some wallets that were folded before now stand for their group. Item 1 of "What the reader
should know" above is settled by this change.

## (B) Why `side_sol_p50_all > 0` was 2 of 1,126 when the study says 108 of 363 — **population, not a defect**

Scripts (kept beside this log): `batch7_side_check.py` (one streaming pass over `rows_vec.jsonl.gz`, 48 s; lane W, in
scope, the five-day window, `select.py`'s row filter) and `batch7_side_compare.py` (the rows against the stored
outcomes the dry run wrote to `wallets.dry_run.jsonl` for the twenty probed wallets).

**1. The stored figures are the rows' figures.** For the twenty probed wallets, 416 triggers are present both in the
study rows and in the saved state's rings (matched by wallet and slot): the stored `affiliated_sol` equals the row's
sum of affiliated `after_buys0` SOL on **416 of 416**, and `affiliated_n` equals the row's affiliated count on **416
of 416**. No unit error, no floor in place of the detector (the wallet floor is 0), nothing lost in the checkpoint;
the back-fill does not touch `affiliated_sol` and does not need to.

**2. The study's side buys sit in creation slots.** Share of triggers with at least one affiliated buy, from the rows:

| rows (lane W, window) | n | with a side buy | share |
|---|---|---|---|
| hot, all | 53,589 | 17,158 | 0.320 |
| hot, mint age 0 (the mint's creation slot) | 14,059 | 10,175 | **0.724** |
| hot, mint age ≥ 1 | 39,530 | 6,983 | **0.177** |
| hot, mint age ≥ 1 and trigger ≥ 2 SOL | 5,356 | 659 | 0.123 |
| non-hot, all | 200,916 | 15,559 | 0.077 |
| non-hot, mint age ≥ 1 | 194,783 | 14,401 | 0.074 |
| non-hot, mint age ≥ 1 and trigger ≥ 2 SOL | 31,953 | 1,884 | 0.059 |

`select.py`'s figure is reproduced: 363 eligible hot leads, first-half median side SOL > 0 on **108**. Over the whole
window it is 90 of 363 — and **76 of those 90 have more than half of their hot triggers in a creation slot** (the
median such lead: 99.3% of its hot triggers at age 0). Counting only the hot triggers at mint age ≥ 1: **12 of the
286** leads with at least ten of them have a median above zero; at age ≥ 1 and at least 2 SOL (the first dry run's
set): **0 of 41**. So the scorer's 2 of 1,126 was the study's own number for the population the scorer measured.

**3. The ten hot leads with the highest side share are creation-slot bundle wallets.** All ten have a side buy on
100% of their hot triggers and every one of those triggers is at mint age 0 (trigger sizes 1.1 to 21 SOL, median side
volume 1.2 to 51 SOL): `4RaVJJody3…`, `6QQ69Xi5Mao…`, `8MgEGPpC64…`, `AJ4gVBscVJ…`, `An9sREpLnA…`, `Au9ZiT6FjaD…`,
`BTDbDTSho5…`, `C9Efxy4pJt…`, `CNyshtjmnF…`, `CUHXeExxXk…`. In the saved state: 20 to 50 ring outcomes each, 20 to 50
of them in a creation slot, lifetime creation-slot buys 20 to 164, none registered — they are `creation_buyer` (a
launcher's bundle seen from the other side), no arrival trigger, `n_side` 0. Their stored outcomes carry the same
side volume as the rows (e.g. `4RaVJ…`: study median 13.3188 SOL over 36 matched triggers, stored median 13.3188).
The scorer leaves a creation-slot trigger out of every figure by design, and the list never holds such a wallet.

**4. The ten with the highest side share among the 231 hot leads with no age-0 trigger agree as well.** Study share
of hot triggers with a side buy 0.455–0.632, median side SOL 0–0.79; the stored outcomes of the same triggers give
the same share and the same median wallet by wallet (e.g. `2Z71Uhb…` 0.632 / 0.6608 in both over 19 triggers). Over
each wallet's whole ring (which also holds triggers before and after the window, and non-hot ones) the saved state
gives `side_share` 0.26–0.77 and `side_sol_p50_all` 0–1.28. Seven of these ten trade the same coins in the same slots
at about 0.65 SOL (each other's "side wallets"); two are registered and rejected (`same_entity`, `not_leader`), the
others never registered.

**Verdict:** the two agree for the same wallet and period, trigger by trigger. The gap between "108 of 363" and "2 of
1,126" is the population: the study's hot lane-W rows include creation-slot triggers (26% of them), which carry most
of the side buys and which the scorer's gates exclude; the first dry run also used the 2-SOL floor. With (A) in
place the saved state shows `side_sol_p50_all > 0` on 208 of 15,921 scored leads and on 3 of the 579 gate-passing
registered wallets it is measured on — in line with the study's 12 of 286 on age ≥ 1 hot triggers.

**What this says about the study, for whoever reads 22_edge_only_selection next (not changed here):** its hot
population keeps age-0 rows (14,059 of 53,589 hot rows; 132 of the 363 eligible leads have at least one). C1's
"32–40% of hot triggers carry side buys" and "108 of 363 leads" are mostly those rows, and the C3 / E1 side-floor
result (a floor moved by the lead's median side volume) was measured on leads whose side volume is mostly
creation-slot bundles. On the wallets the scorer can list, the side reference is zero for almost all of them, so the
`side_sol_p50_all` hint will rarely move a guard.

## Final runs after the follow-up

- `nice -n 10 cargo test --jobs 2` → **383 passed, 0 failed, 8 ignored**.
- `nice -n 10 cargo clippy --all-targets --jobs 2 -- -D warnings` → clean.
- The dry run above ran on the final sources (no source file is newer than its log); the three originals under
  `out_v1/` have the same sha256 as before the first copy.

# Follow-up 2 (2026-10-04, from the lead)

The cross-check (B) changed the study: runs 1–2 of `22_edge_only_selection` kept creation-slot rows. It was rerun on
the bot's own population (coin age 1–300 slots, curve at most 60 SOL; `DECLARATION.md` "Correction" and "Second
addendum", `RESULT_tables.md` run 4: 143 hot leads, thirds' bounds 0.70 / 0.88). Held out now: no exit separates
from the flip on any third (hold5 − flip on the low third's fills +0.009 ± 0.007); the side-inclusive floor gains
nothing (SIDE − TIGHT −0.0001 ± 0.0001 per send; 6 of 143 leads with side buys on most triggers); the ranking by the
lead's own flip EV per send at our arrival is still the best of the four (top third +0.0300 ± 0.0037 per send at
113, net +0.082 per SOL filled; +0.0215, net +0.070 at 175; every lead +0.0156 / +0.0106); the 40 leads whose flip
score is at or under zero earn +0.0045 ± 0.0019 per send at 113 and +0.0023 ± 0.0018 at 175 (net +0.019 / +0.012 per
SOL filled) against +0.0210 ± 0.0021 and +0.0146 ± 0.0019 (net +0.070 / +0.059) for the 103 kept (table E5).

Same rules as before (one `nice -n 10 cargo ... --jobs 2` at a time, no scorer start, no network, no commit).

## 1. The assigned exit goes: `ev_arrival` is the flip's for every wallet

- **Tests (first):** `score::tests::every_third_is_valued_under_the_flip` (replaces
  `the_low_third_is_valued_under_hold5`): a low-third wallet whose flip earns nothing and whose 5-slot hold would
  earn — the figure is the flip's (negative), not the hold's; the serialised block has no `exit_arrival`.
  `the_score_takes_the_arrival_figures_over_the_triggers_the_bot_acts_on`, `arrival_figures_need_the_depth_…` and
  `registry::tests::bot_hints_carry_the_arrival_figures_and_the_side_wallets` now assert that the key is absent from
  the score, the hints and the CSV (ten arrival columns, no `exit_arrival`), that `BOT_HINTS_DEF` no longer names it,
  and that a block written by the build that still had it reads back (the key is ignored).
- **Failure before:** `no exit is assigned by the arrival figures any more` (registry), `assertion failed:
  json["arrival"].get("exit_arrival").is_none()` (score).
- **Change:** `src/score.rs` — `Contention::exit` removed, `ArrivalStats::exit_arrival` removed, `arrival_stats`
  (`:3890`) values a fill at `t1_reach` whatever the third; `src/registry.rs` — `ArrivalHints::exit_arrival`, its CSV
  column and its definition text removed (`:2139`, `:3102`, `BOT_HINTS_DEF`); `src/main.rs` the banner and the dry
  run's table. `contention_share` / `contention_tercile` stay.
- **Pass after:** `ok`.

## 2. The thirds' default bounds: 0.70 / 0.88

- **Tests (first):** `config::tests::the_arrival_flags` (defaults 0.70 / 0.88, the help says "the thirds of the
  study's hot leads on the bot's population, 22_edge_only_selection run 3"), `every_third_is_valued_under_the_flip`
  (0.6999 low, 0.70 mid, 0.8799 mid, 0.88 high; 35 of 50 and 44 of 50 exactly on the bounds),
  `the_arrival_figures_mirror_the_study` (0.833 is mid now).
- **Failure before:** `left: (0.62, 0.8) right: (0.7, 0.88)`; `left: Some(High) right: Some(Mid)`.
- **Change:** `src/score.rs:159-160` the two defaults with their source; `src/config.rs` the help of both flags.
- **Pass after:** `ok`.

## 3. The gate stays on; the text says what the study found

- **Test (first):** `score::tests::the_arrival_gate_refuses_…` gained: `WALLET_GATES_DEF` must say "run 4", "coin
  age 1-300 slots", "143 leads", "+0.0045 +/- 0.0019", "+0.0023 +/- 0.0018", "about break-even", and must not carry
  the run-2 figure or "hold5 on the low third"; `config::tests::the_arrival_flags`: the help carries "run 4" and
  "+0.0045" and not the run-2 figures; `registry` test: `FOLLOW_RANKING` no longer says +0.058.
- **Failure before:** `WALLET_GATES_DEF must say "run 4"`.
- **Change:** `WALLET_GATES_DEF` (`src/score.rs:110`), `ARRIVAL_DEF` (`:3812`), the doc of `arrival_requirement`
  (`:4387`), `FOLLOW_RANKING` and `BOT_HINTS_DEF` (`src/registry.rs`), the help of `--no-arrival-gate`
  (`src/config.rs`), the README: the gate is the user's rule and on by default; by the study's own declared test
  (run 4, table E5; coin age 1–300 slots, curve at most 60 SOL, 143 leads) the 40 leads it refuses still earn
  +0.0045 ± 0.0019 per send at 113 (net +0.019 per SOL filled) and +0.0023 ± 0.0018 at 175 (net +0.012), against
  +0.0210 ± 0.0021 / +0.0146 ± 0.0019 (net +0.070 / +0.059) for the 103 kept — it drops leads at about break-even at
  our measured arrival, and `--no-arrival-gate` re-admits them. The ranking's figures are run 4's too (top third
  +0.0300 ± 0.0037 per send at 113, against +0.0232 by edge and +0.0156 for every lead). The side reference is now
  described as reported only (the side-inclusive floor gained nothing: −0.0001 ± 0.0001 per send, 6 of 143 leads).
- **Pass after:** `ok`.

## 4. The arrival outcome set against the study's corrected population

Checked against `select.py` (`age is None or age < 1 or age > 300 or (curve_sol is not None and curve_sol > 60)` →
out). What the stored outcome carries: `age` (`u16::MAX` = unknown), `curve_sol` (real SOL in the curve before the
buy — the same quantity as the row's `curve_sol`, `recorder.rs:1367`), `size_sol`. What differed before this step: an
unknown age passed, and there was no upper age bound. The curve bound was already met by every outcome recorded under
the default `--max-curve-sol 60` (the engine does not open a wallet trigger on a deeper curve).

- **Test (first):** `score::tests::the_arrival_set_is_the_population_the_bot_acts_on` (`src/score.rs:6629`): the
  twelve triggers plus one at age 300 and one on a 60 SOL curve are in (14); age 301, a 60.5 SOL curve, a creation
  slot and a 0.4 SOL buy are not the bot's and count nowhere; two triggers of unknown age are left out **and
  counted** (`n_arrival_left_out == 2`); none of the outside rows moves the share, the EV or the side share; both
  bounds are flags.
- **Failure before:** `left: (20, 0, 20) right: (14, 2, 14)`.
- **Change:** one flag added, because the upper age bound was not one: `--arrival-max-age-slots` (default 300 =
  `score::AGE_CORE_MAX`, `src/config.rs:483`, at least 1). The curve bound is the existing `--max-curve-sol` (its
  default now the named constant `config::DEFAULT_MAX_CURVE_SOL`, `:157`), carried into `ScoreParams::max_curve_sol`.
  `arrival_stats` takes the wallet's ring and applies the population itself (size, known age in
  `[--wallet-min-age-slots, --arrival-max-age-slots]`, curve); `arrival_rows` is gone. `n_arrival_left_out` now counts
  the unknown-age triggers of that size and curve as well as the ones without live exits or without the count.
- **Fixture:** my own test helper `registry::tests::arrival_row` got `curve_sol: 5.0` — the shared `wo()` derives the
  curve depth from the mint number (up to 705 SOL), which is outside the bot's population.
- **Pass after:** `ok`; whole suite 384 passed.

## 5. The dry run again (same copy)

`test tests::a_real_checkpoint_dry_runs_the_wallet_gates ... ok` (24 s); checkpoint, registry, archive and back-fill
lines unchanged (171,190 stranger counts filled).

- Over every scored wallet: 2,137 of 144,050 carry an `ev_arrival` (607 positive), over 79,796 triggers of the bot's
  population; 484,664 left out (an unknown coin age, no live exits or no stranger count); thirds (0.70 / 0.88) low
  1,872 / mid 210 / high 55; `no_edge_at_arrival` 71; `side_sol_p50_all > 0` on 179 of 7,827 measured.
- **Registered wallets that pass every gate, dormancy ignored:**
  - **759 pass every gate** (480 hot or strict);
  - **79 carry an `ev_arrival`** (48 hot or strict);
  - **the gate refuses 31** more that every earlier gate passed (**11 hot or strict**);
  - **thirds low / mid / high:** of the 79: **32 / 38 / 9**; of their 48 hot or strict: **15 / 26 / 7**; of the 31
    refused: 15 / 10 / 6; of the 11 refused hot or strict: 3 / 4 / 4;
  - side reference measured on 345 of the 759, above zero on 4;
  - 757 remain after the class and flag filters (listed tier 544, probation 213). The top 15:

| rank | wallet | class | ev_arrival | fill share | n | third | lower_bound |
|---|---|---|---|---|---|---|---|
| 1 | 6QRdkwTSk9Kop6VdqSkSPah7a3HfqKHU5DD4BqMFCUQP | strict | +0.1078 | 0.300 | 10 | low | +0.1328 |
| 2 | FdSShBiR1nBtxQzhwNMszyRdcvMVLiAeVraJLvERERZL | strict | +0.0909 | 0.516 | 31 | low | +0.1661 |
| 3 | 4vw54BmAogeRV3vPKWyFet5yf8DTLcREzdSzx4rw9Ud9 | strict | +0.0773 | 0.220 | 41 | high | +0.3599 |
| 4 | 8DgVVtnNZQRKu4Cx6xeAMTukUHMTE3f2Cqb1wMzJ9beU | strict | +0.0757 | 0.400 | 10 | mid | +0.1446 |
| 5 | 9wwwJTp3m84w53yyqGqnSoFzNEzPQsH4NJbTaJi4k6yU | neutral | +0.0750 | 0.467 | 15 | mid | +0.0392 |
| 6 | 4ofU9AjZ5zVVWNzxvgf79FMXj9V2ZQxwRsQPX7Qnfnb5 | strict | +0.0681 | 0.143 | 14 | mid | +0.0680 |
| 7 | ardinRsN1mNYVeoJWTBsWeYeXvuR9UUDGMsCDKpb6AT | strict | +0.0672 | 0.250 | 28 | low | +0.2300 |
| 8 | Hw5UKBU5k3YudnGwaykj5E8cYUidNMPuEewRRar5Xoc7 | strict | +0.0658 | 0.273 | 11 | low | +0.2301 |
| 9 | AuPp4YTMTyqxYXQnHc5KUc6pUuCSsHQpBJhgnD45yqrf | strict | +0.0559 | 0.400 | 10 | mid | +0.2226 |
| 10 | AE3ULcKzETEv7q4rmuEKJLrwrdFNYxPgMCBsdadL2hFR | neutral | +0.0427 | 0.609 | 23 | mid | +0.0327 |
| 11 | 6yVb4pxNwDfr6rovwNnBg3SyKSvDcHGD4WdFPN1JJBqm | strict | +0.0409 | 0.250 | 16 | mid | +0.3207 |
| 12 | 5hAgYC8TJCcEZV7LTXAzkTrm7YL29YXyQQJPCNrG84zM | strict | +0.0398 | 0.621 | 29 | low | +0.1119 |
| 13 | a16ZRRPYzkCgED9ECcFd9vdrFzW775Z2DqmAEsSZDGE | strict | +0.0381 | 0.200 | 10 | high | +0.0882 |
| 14 | 9Q5NinjE7uK84aUpcUqfU1gMKWg5Jx2jfHzyDPpQonqL | neutral | +0.0352 | 0.200 | 10 | high | +0.0469 |
| 15 | EN99z91jxRDqrDEgXN61XkWEaVB4p9yugy8ZKvz92kb5 | neutral | +0.0350 | 0.650 | 20 | low | +0.0763 |

Against Follow-up 1 (every trigger from 0.5 SOL, any age ≥ 1 or unknown): passing wallets with an `ev_arrival`
182 → 79, refused 56 → 31, valued triggers 171,190 → 79,796. The difference is the age band: of the triggers that
carry a stranger count, more than half are on coins older than 300 slots or of unknown age, which the bot does not
act on.

## Final runs after Follow-up 2

- `nice -n 10 cargo test --jobs 2` → **384 passed, 0 failed, 8 ignored** (383 + the population test; the hold5 test
  was replaced by the flip test).
- `nice -n 10 cargo clippy --all-targets --jobs 2 -- -D warnings` → clean.
- The dry run above ran on the final sources (no source file is newer than its log); the three originals under
  `out_v1/` still have the sha256 taken before the first copy.

## Left for the lead (not the scorer's to change)

- The bot's engine files carry `landing.guard_rule.tercile_bounds` with `mid_min` 0.62 (`bot/engine/FINAL_MATH_ENGINE_
  v2.json:3173`, `…_L2.json:3173`) and `bot/src/fee_rule.rs` documents the thirds as 0.62–0.80 / 0.80–1.00. The bot
  uses those bounds only when the list carries a share without a third; the scorer always sends both or neither, so
  the scorer's 0.70 / 0.88 decide today — but the two sets of bounds now disagree on paper.
- The README's dry-run paragraph and the definition strings were updated; the per-item entries of the first pass
  above (items 2b, 3, 5b, "What the reader should know" 1–2) describe the run-2 design and are superseded by
  Follow-up 1 and 2 where they differ.
