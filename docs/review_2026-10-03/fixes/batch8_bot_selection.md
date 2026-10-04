# Batch 8 — the bot side of the 2026-10-04 selection work (2026-10-04)

Crate: `/home/mdghlas/HFT_system/bot`. Instruction: `batch8_prompt.md`. Evidence:
`research/docs/study_final/results/22_edge_only_selection/RESULT.md` (run 4, the bot's own population) and the scorer's
side, `batch7_scorer.md` with its two follow-ups (`pump_scorer/src/registry.rs` `ArrivalHints`, `score.rs`
`SideWallet`, `SIDE_WALLETS_TOP` = 8). Laptop rules: one `nice -n 10 cargo … --jobs 2` at a time; no network, no
`.env`, no key, nothing committed.

## 0. The three test builds first (the lead's uncompiled edits)

Run before any change of mine, one after another, from `bot/`:

| build | result |
|---|---|
| `cargo test --features laserstream,live --jobs 2` | **567 passed, 0 failed** (2 ignored) |
| `cargo test --features laserstream --jobs 2` | **521 passed, 0 failed** (2 ignored) |
| `cargo test --jobs 2` | **511 passed, 0 failed** (2 ignored) |

The same counts as the last verified state (567 / 521 / 511). **The lead's edits broke nothing and needed no fix**: the
five live-family engine files (the consistent-neutral row acts again), `FINAL_MATH_ENGINE_L1.json`
`risk.max_open_positions` 3, the `risk` blocks of `config.live_tiers.json` / `config.shadow_live_tiers.json` /
`config.burst.json` (3 open positions, 8.0 SOL an hour, 0.15 SOL of failed-copy fees an hour), the test
`every_shipped_engine_keeps_the_studys_three_acting_rows` and the edited assertion in `config_tests.rs` all compile and
pass as written.

Replay baseline taken with that binary before any change (for the byte-identity check at the end):
`hft-bot --config <scratch>/config.tiers.replay.json replay --pace fast --out <scratch>/before_N
bot/out_tiers_smoke/run_N/frames/*.hftf.gz` (the scratch config is `bot/config.tiers.json` with `list.max_age_s`
2,000,000 and a dummy `keys.shadow_seed`, as batches 3a–4 did): run_7 — triggers 17,547 / decisions 55 / intents 15 /
paper positions 14 rows; run_8 — 1,906 / 77 / 36 / 36 (batch 4's counts).

## Items 1, 2, 3, 5, 6 — the tests first, seen to fail

Six tests written before the change and run against stubs (the new fields present and empty, `LeadTags::of` returning
nothing, the engine files untouched): `cargo test --features laserstream,live --jobs 2 --lib -- <the six names>` →
**1 passed, 5 failed**:

| test | failure before |
|---|---|
| `list::tests::bot_hints_arrival_and_side_wallets_parsed_and_absent_is_none` | `left: (None, None, None)  right: (Some(0.0773), Some(0.25), Some(0.5833333333333334))` |
| `list::tests::the_hint_summary_counts_thirds_arrival_scores_and_side_wallets` | `left: HintCounts { wallets: 6, thirds: [1, 2, 1], ev_arrival: 0, side_wallets: 0 }  right: … ev_arrival: 3, side_wallets: 1 }` |
| `list::tests::the_list_on_disk_loads_unchanged_and_carries_no_arrival_hint` | passes before and after — it pins what must NOT change (`scorer/out_v1/follow_list.json`, 2026-09-21: 500 entries, 399 wallets, 101 creators, no new hint) |
| `runtime::tests::the_decision_row_carries_the_leads_third_and_arrival_score_only_when_the_list_does` | `left: Some(Mid)  right: None` (the row's tags carried no third while the plan's did) |
| `runtime::tests::the_open_row_counts_strangers_apart_from_the_leads_side_wallets` | `left: Some(High)  right: None` (the same, on the live path) |
| `engine_json::tests::the_guard_and_fee_rule_derivations_carry_the_2026_10_04_population_note` | `FINAL_MATH_ENGINE_v2 landing.guard_rule.derivation lacks "2026-10-04"` |

After the change: **6 passed, 0 failed**.

### Item 1 — the list contract (`bot/src/list.rs`) — built

- `FollowEntry` gains `ev_arrival`, `fill_share_arrival`, `side_share` (`:67-74`) and `side_wallets:
  Option<Vec<Pubkey>>` (`:80`). Every one optional; **no decision reads any of them** (`decide.rs` is untouched).
- `side_wallets` accepts the scorer's shape `[{"address": "<base58>", "count": n}, …]` (`score::SideWallet`):
  `None` when the entry has no such key or it is not an array (a creator; a list written before 2026-10-04),
  `Some(empty)` when the scorer names nobody. An item that is not an object with an address that parses, a repeated
  address and the lead itself are dropped; the first `SIDE_WALLETS_MAX` = 8 that remain are kept (the scorer's own
  `SIDE_WALLETS_TOP`, "the most frequent first, at most 8") (`side_wallets_of`, `:149`). The difference between
  `None` and `Some(empty)` is kept on purpose: it is what tells the open row whether the bot could tell a side wallet
  from a stranger at all (item 2).
- `ev_arrival` is any finite number (a negative score is a value: `--no-arrival-gate` lists such leads); the two shares
  are read only inside 0..=1 (`share_of`, `:141`); a wrong type or a `null` (a wallet under the scorer's depth) reads
  as absent for that lead and never drops the list.
- `contention_tercile` / `contention_share` are read as before.

### Item 2 — strangers ahead (`runtime/live.rs` `open_live`) — built

- `lines::LeadTags` (`runtime/lines.rs:170`): the lead's third, its `ev_arrival` and its side wallets, read off the
  list entry once, in `on_trigger` (`runtime/mod.rs:1084`), where the entry is already looked up for the row's class.
  It borrows the entry — nothing is copied on a skip or in shadow.
- `build_buy` takes the tags and copies them onto the `SentBuy` (`runtime/build.rs:421-423`; `live.rs:82-86`
  `contention`, `ev_arrival`, `side_wallets`). **The list is not looked up again at landing.** The three fields are
  `#[serde(default, skip_serializing_if = "Option::is_none")]` (the identities as base58, `types::pk58_vec_opt`): a
  journal line of a BUY on a list without the hints is the line it was, a line written before this batch reads back,
  and the tags survive a restart between the send and the landing (asserted in the test).
- `open_live` (`live.rs:1168-1187`): when the sent intent carries a side-wallet set (even an empty one),
  `side_ahead` = the buys ahead of our fill made by those wallets and `k_strangers` = `k_upper − side_ahead`.
  `k_upper` and `buyers_ahead` are what they were. A BUY built on a list without the identities writes neither key.
- Test: behind the lead — side wallet, stranger, second side wallet, the lead again, then our fill →
  `k_upper` 3, `k_strangers` 1, `side_ahead` 2; a lead whose entry names nobody → `k_upper` 2, `k_strangers` 2,
  `side_ahead` 0; a list without the key → `k_upper` 2 and no new key on the row.

### Item 3 — the lead's third and `ev_arrival` on the rows — built

- Decision row (`DecisionLine`, `runtime/lines.rs:82-84`): `contention_tercile` (`low` / `mid` / `high`) and
  `ev_arrival`, appended at the END of the line, on **every row of a listed lead — acts and skips** (a report can
  split refusals by third as well), each written only when the list carries it. The third is
  `guard_rule::resolve_tercile` on the entry (the scorer's own, else its share through the engine's
  `tercile_bounds`); on an act a `debug_assert` holds it equal to the plan's `contention`, the one the fee rule
  prices on.
- Live open row (`buy_landed`): the same two keys, from the sent intent (the time of the buy), each only when carried.
- Test: a hinted list → both keys on the act row and on the skip row, at the end of the line; a share alone →
  `high` through v2's bounds, no `ev_arrival` key; `null` hints and a list without hints write identical lines, each
  ending on `"txi_known":true}` as before; the hinted act row minus the two keys is the plain act row byte for byte.

### Item 5 — `check-config` and the start line — built

`ListSnapshot::hint_counts` / `HintCounts::summary` (`list.rs:366-401`), printed as `list hints: …` by `check-config`
(`main.rs:2024`) and at start (`main.rs:608`), over the WALLET entries, the third resolved as the rows resolve it.
On a list with the hints: `of 6 listed wallets: 4 carry a contention third (low 1 / mid 2 / high 1), 3 an arrival
score (ev_arrival), 1 name their side wallets`. On today's list: `the list carries no contention third, no arrival
score and no side wallets: the scorer that writes them has not run yet` (the real output is at the end of this log).

### Item 6 — the engine notes — built (no rule change)

One dated sentence appended to `landing.guard_rule.derivation` and to `landing.priority_fee_rule.derivation` in the
six `bot/engine/*.json` files, by exact text replacement (each file re-parsed before and after: nothing but the two
strings differs; +1,310 bytes a file). Guard rule: "2026-10-04 note (review batch 8; …/22_edge_only_selection): the
tercile bounds 0.62 / 0.80 and the stranger admission above come from 21_placement_levers, whose population included
creation-slot triggers the bot never acts on (coin age 0; the engine's lane-W rows take a coin 1 to 300 slots old on a
curve of at most 60 SOL); on the bot's own population the thirds' bounds are 0.70 / 0.88 (22_edge_only_selection run
3) and a side-inclusive floor gained nothing (run 4: -0.0001 +/- 0.0001 per send, 6 of 143 leads with side buys on
most of their triggers); this rule and the fee rule both stay OFF and must be re-derived on the bot's population
before either is switched on." The fee rule's says the same of the bounds that key its premium, and that the scorer's
`contention_tercile` is cut on 0.70 / 0.88. The test also pins that nothing else moved: fee rule off, `admit_strangers`
[0, 0, 1], bounds 0.62 / 0.80; `guard_rule_loads_in_every_file_and_absent_is_tight` and the fee-rule test pass
unchanged.

## Item 4 — the landing report by the lead's third (`bot/scripts/analysis/landing_report.py`) — built

- **Test first.** The script has a `--selftest`; it was extended before the change (new assertions on the old
  synthetic run, and a second synthetic run, `selftest_thirds`, whose decision rows carry thirds and whose open rows
  carry `k_strangers` / `side_ahead`). Failure before: `KeyError: 'leads_with_no_third'`. After: both pass, and the
  old self-test's printed figures are the ones the committed script prints (p_fill 0.75, f1 0.6667, C-hat 0.0042058,
  E-hat +0.098169, LB +0.031671 — compared against `git show HEAD:…/landing_report.py --selftest`).
- **Position 1 or 2, judged twice.** As before on every buyer ahead (`k` from `buyers_ahead`, same slot only), and
  now also on strangers: the open row's `k_strangers` when the row has it (0 → position 1, 1 → position 2), else the
  old judgement. Each block says on how many rows the side wallets could be told apart
  (`rows_with_k_strangers`) and how many buys ahead were theirs (`side_wallet_buys_ahead`).
- **The split.** A send's third comes from its decision row (`contention_tercile`), else from its open row. Printed
  in this order: (1) `pass_line_population_mid_and_high_thirds` — with the sentence that the pass line (position 1 or
  2 on at least 24% of sends) and the stop line (under 13% after 50 sends) are read HERE, why (study 22's +0.024 /
  +0.013 against +0.094 / +0.089, 41-44% of all position-1 fills), the two readings (`pass_line`), and `mid` and
  `high` each on its own; (2) `least_contested_third`; (3) `leads_with_no_third`; (4) `lane_C` (a creator carries
  no third), then `all_leads_lane_W` and the old all-leads keys, unchanged and still at the top level of the JSON.
- **Per block:** sends, landed, P(fill), leads, position 1 or 2 of sends (both judgements), f1 / f2 / fL / fN, distinct
  mints, the median landing gap in transactions behind the lead on same-slot fills (`arrival_gap_txi_p50`: the pass
  line's second half, and the number the scorer's `--arrival-gap` is to be replaced by), C-hat from the chain's
  deltas, failed-copy cost, realised gross per SOL, P&L.
- **Not split, on purpose:** the criterion's E-hat / LB / look verdict. They price every fill at one `a_k` for all
  leads (criterion section 4) while study 22 puts the position-1 flip at +0.092 / +0.140 / +0.194 per SOL by third; a
  per-third E-hat built on the all-lead `a_k` would overstate the low third and understate the high one. The block
  says so (`not_split`).
- **The lines' reading:** before 50 sends `in progress`; from 50 on `PASS line met` at 24% or more (noting that the
  pass also needs the median landing position at 113 or fewer behind the lead), `STOP` under 13%, `CONTINUE` between.
- **Old rows do not crash it:** run on a replay of `out_tiers_smoke/run_8` (no third anywhere, no live fill): every
  lane-W send is in `leads_with_no_third` (16 sends), `lane_C` 2 sends, the old keys as before.

Self-check output (`TMPDIR=<scratch>/py landing_report.py --selftest`, then the report itself on the synthetic folder
under the scratch dir; 12 lane-W sends: high 4 sends / 2 fills (one clean, one behind two side wallets), mid 3 / 1 (behind
a stranger and a side wallet), low 3 / 3 clean, no third 2 / 1 next slot; 1 lane-C send):

```
selftest ok: {'landed': 6, 'p_fill': 0.75, 'distinct_mints_M': 5, 'f1_sigma': 0.6666666666666666, 'c_hat_measured_sol': 0.004205833333333333, 'e_hat_per_sol_at_1sol': 0.09816916666666665, 'LB': 0.0316714169832724, 'verdict': 'in progress'}
selftest (thirds) ok: <scratch>/py/landing_report_thirds_…
```

The report's first blocks on that folder (figures abridged to the headline keys; the full JSON also carries `by_third`,
`not_split`, the notes and the old keys):

```json
{
 "pass_line_population_mid_and_high_thirds": {
  "read_here": "READ THE LANDING TEST'S LINES ON THIS BLOCK: the pass line (position 1 or 2 on at least 24% of sends) and the stop line (under 13% after 50 sends) are to be read on the leads of the middle and most-contested thirds, not on every lead. A position-1 fill behind a least-contested lead earns little (22_edge_only_selection run 4: +0.024 / +0.013 net per SOL filled at arrival 113 / 175, against +0.094 / +0.089 behind the most contested) and such fills are 41-44% of all position-1 fills, so a landing figure over every lead is flattering.",
  "population": "lane W, leads of the middle and most-contested thirds together",
  "sends": 7,
  "landed": 3,
  "p_fill": 0.42857142857142855,
  "leads": 2,
  "position_1_or_2": {
   "fills": 1,
   "position_1": 1,
   "position_2": 0,
   "share_of_sends": 0.14285714285714285
  },
  "position_1_or_2_strangers": {
   "fills": 3,
   "position_1": 2,
   "position_2": 1,
   "share_of_sends": 0.42857142857142855,
   "rows_with_k_strangers": 3,
   "side_wallet_buys_ahead": 3
  },
  "pass_line": {
   "sends": 7,
   "pass": "position 1 or 2 on at least 24% of sends",
   "stop": "under 13% after 50 sends",
   "judged_on_every_buyer_ahead": "in progress: 1 of 7 sends at position 1 or 2; the lines are read after 50 sends",
   "judged_on_strangers": "in progress: 3 of 7 sends at position 1 or 2; the lines are read after 50 sends"
  },
  "f1_sigma": 0.3333333333333333,
  "f2": 0.0,
  "fL": 0.6666666666666666,
  "fN": 0.0,
  "arrival_gap_txi_p50": 35,
  "c_hat_measured_sol": 0.004506666666666667,
  "failed_copy_cost_sol": 0.001805,
  "realised_gross_per_sol": 0.05000000000000001,
  "pnl_sol_total": 0.0015
 },
 "least_contested_third": {
  "population": "lane W, leads of the least-contested third",
  "sends": 3,
  "landed": 3,
  "p_fill": 1.0,
  "leads": 1,
  "position_1_or_2": {
   "fills": 3,
   "position_1": 3,
   "position_2": 0,
   "share_of_sends": 1.0
  },
  "position_1_or_2_strangers": {
   "fills": 3,
   "position_1": 3,
   "position_2": 0,
   "share_of_sends": 1.0,
   "rows_with_k_strangers": 3,
   "side_wallet_buys_ahead": 0
  },
  "f1_sigma": 1.0,
  "f2": 0.0,
  "fL": 0.0,
  "fN": 0.0,
  "arrival_gap_txi_p50": 35,
  "c_hat_measured_sol": 0.003905,
  "failed_copy_cost_sol": 0.0,
  "realised_gross_per_sol": 0.05000000000000001,
  "pnl_sol_total": 0.0015
 },
 "leads_with_no_third": {
  "population": "lane W, leads with no third",
  "sends": 2,
  "landed": 1,
  "p_fill": 0.5,
  "leads": 1,
  "position_1_or_2": {
   "fills": 0,
   "position_1": 0,
   "position_2": 0,
   "share_of_sends": 0.0
  },
  "position_1_or_2_strangers": {
   "fills": 0,
   "position_1": 0,
   "position_2": 0,
   "share_of_sends": 0.0,
   "rows_with_k_strangers": 0,
   "side_wallet_buys_ahead": 0
  },
  "f1_sigma": 0.0,
  "f2": 0.0,
  "fL": 0.0,
  "fN": 1.0,
  "arrival_gap_txi_p50": null,
  "c_hat_measured_sol": 0.003905,
  "failed_copy_cost_sol": 0.0,
  "realised_gross_per_sol": 0.05,
  "pnl_sol_total": 0.0005
 },
 "lane_C": {
  "sends": 1,
  "landed": 1
 },
 "all_leads": "the figures below are over EVERY lead, as this report printed them before 2026-10-04 - a figure over every lead is flattering: read the pass and stop lines on the first block",
 "all_leads_lane_W": {
  "population": "lane W, every lead (the three blocks above together)",
  "sends": 12,
  "landed": 7,
  "p_fill": 0.5833333333333334,
  "leads": 4,
  "position_1_or_2": {
   "fills": 4,
   "position_1": 4,
   "position_2": 0,
   "share_of_sends": 0.3333333333333333
  },
  "position_1_or_2_strangers": {
   "fills": 6,
   "position_1": 5,
   "position_2": 1,
   "share_of_sends": 0.5,
   "rows_with_k_strangers": 6,
   "side_wallet_buys_ahead": 3
  },
  "f1_sigma": 0.5714285714285714,
  "f2": 0.0,
  "fL": 0.2857142857142857,
  "fN": 0.14285714285714285,
  "arrival_gap_txi_p50": 35.0,
  "c_hat_measured_sol": 0.004162857142857143,
  "failed_copy_cost_sol": 0.001805,
  "realised_gross_per_sol": 0.05,
  "pnl_sol_total": 0.0035
 },
 "sends": 13,
 "landed": 8,
 "f1_sigma": 0.5714285714285714,
 "verdict": "in progress"
}
```

Read on this toy run: over every lane-W lead 4 of 12 sends (33%) are at position 1 — three of them behind the
least-contested lead; on the population the pass line is read on it is 1 of 7 (14%) judged on every buyer ahead and 3
of 7 (43%) judged on strangers, because two of those fills sat behind the lead's own side wallets.

## What assumed a single open position (read: `decide.rs`, `runtime/`, `book.rs`; reported, not changed)

The book, the exit loop, the sells, the close-out, the journal and the drain are keyed by position or intent id and
were run with up to four live positions in the trial (the v2 engine's cap is 4): nothing there breaks at 3. What does
lean on "one at a time", in the order of what it can cost:

1. **The balance floor does not reserve the buys in flight.** `RiskSnapshot::clamp_size` / `veto`
   (`decide.rs:248-275`) compare one buy's `size + fixed cost` with the hot key's chain balance
   (`runtime/mod.rs:1114`), and that balance moves only when a transaction of ours LANDS (`live.rs:557`) or on the
   periodic read. With one position allowed only one BUY could be in flight (a buy in flight counts against the cap),
   so the check was exact. With three, three BUYs can be approved against the same lamports; if the key holds less
   than 3 × (size + fixed cost) the last to land fails on chain for lack of lamports — a landed failure, its priority
   fee burned and counted by the failed-fee meter. At 0.05 SOL a position and a bid of up to 0.01 SOL the key must hold
   about 0.2 SOL above the reserve for the floor to be true. The fix is one subtraction (the sizes and fixed costs of
   the buys in flight off the balance the snapshot carries); it changes a money rule, so it is left for the lead.
2. **The loss stop adds the buys in flight back.** `realised_loss_sol = start − (balance + open principal + in-flight
   sizes)` (`runtime/mod.rs:1098-1104`). A BUY in flight has not left the balance yet, so each one makes the loss read
   its size smaller until it lands or dies (it is right only for a buy that landed and is not yet booked). The error
   was at most one size (0.05 SOL); it is now up to three (0.15 SOL) against `max_loss_sol` 0.25, for as long as the
   buys are in flight — usually a slot or two, the length of a close-out when a copy goes missing.
3. **Nothing refuses a second position on a coin already held.** `Book::position_of_mint` says "one per mint at a time
   in Phase 2" and nobody calls it; the cap of 1 enforced it. With 3, two listed leads buying one coin — or one lead
   buying it twice — give two positions on it. Each has its own seeded account, its own exit and its own sell, so
   nothing breaks (the open row already leaves our own key out of `k_upper`); but the second buy lands behind our
   first, and our own sell of one is market flow in the other's observation. Whether a held coin should refuse a
   second trigger is a rule to decide, not a bug.
4. **The stuck-cap alarm** (`runtime/recovery.rs` `note_cap_refusal`, `cap_held`). It is raised on a refusal for
   `max_open_positions`, about the OLDEST holder, and says "no buy until it resolves". With three slots a stuck
   holder keeps one of them and raises nothing while the other two keep turning over without a refusal; and when it
   does fire, buys resume as soon as either of the other two resolves. The module comment said "1 in
   `config.burst.json`" — corrected (a comment only).
5. **The nonce pool.** A BUY in flight holds a nonce until the chain rules; three at once need three. The config
   accepts 2 to 8 (`keys.nonce_pool`); with 2 the third trigger is a `no_nonce` skip. The plan's eight
   (`docs/NEXT_SESSION.md`) covers it.
6. **Shared relay buckets.** `jito_fra` is 1 request a second for the BUY's bundle and the SELL's copy alike
   (`config.live_tiers.json`); three positions that flip on one boundary send three sells and one of them gets a Jito
   copy (`rate_limited`), the other two go through Sender (50/s) and node1 (5/s) only. Not new in kind — a flip's sell
   already follows its own buy inside the same second — only more frequent.
7. Stale words only: the doc comments of two tests (`runtime/tests.rs:2014`, `:2389`) and the runbook's history line
   (`deploy/VPS_RUNBOOK.md:551`, "Guards in force: one open position") describe the cap of 1.

## Hand check — `check-config` with the built binary

`HELIUS_API_KEY=<a dummy> hft-bot check-config <scratch copy of config.shadow_live_tiers.json with a dummy
shadow_seed>` (the variable set so that no `.env` is opened; no network: `check-config` reads files only). The key
appears nowhere in the output.

- today's list (`scorer/out_v1/follow_list.json`): `list scorer/out_v1/follow_list.json: 500 entries, generated_at
  2026-09-21T15:28:15Z — 1077763 s old (list.max_age_s 7200)` / `WARN the follow list is already stale …` /
  **`list hints: the list carries no contention third, no arrival score and no side wallets: the scorer that writes
  them has not run yet`** — exit 0.
- the same list with the scorer's keys written onto its wallets by a script (scratch; 79 measured as in batch 7's dry
  run, 12 with a named side wallet, the rest with `null` keys): **`list hints: of 399 listed wallets: 79 carry a
  contention third (low 32 / mid 38 / high 9), 79 an arrival score (ev_arrival), 12 name their side wallets`** — exit 0.

The start line prints the same sentence through the same function (`main.rs:608`); a start opens the streams, so it
was not run here.

## The replay check (2026-10-03 recordings; their list carries no third)

`hft-bot --config <scratch>/config.tiers.replay.json replay --pace fast --out <scratch>/after_N
bot/out_tiers_smoke/run_N/frames/*.hftf.gz` with the final binary, against the same command run with the binary
built before any change of this batch (`before_N`), compared with `cmp`:

| file | run_7 | run_8 |
|---|---|---|
| `triggers_replay_fast.jsonl` | identical (17,547 lines) | identical (1,906 lines) |
| `decisions_replay_fast.jsonl` | identical (55 lines) | identical (77 lines) |
| `intents_replay_fast.jsonl` | identical (15 lines) | identical (36 lines) |
| `paper_positions_replay_fast.jsonl` | identical (14 lines) | identical (36 lines) |
| `live_replay_fast.jsonl`, `book_journal.jsonl` | identical (empty) | identical (empty) |
| `book.json`, `nonces.json` | identical | identical |
| `counters.json` | `max_rss_kb` only | `max_rss_kb` only |
| `run_summary.json` | the output folder's own path only | the same |

**Byte-identical**: a list without the hints writes the rows it wrote before (the six engine files' new derivation
text reaches no row).

## Final runs (laptop, one at a time, `nice -n 10 … --jobs 2`)

| command | result |
|---|---|
| `cargo test --features laserstream,live --jobs 2` | **573 passed, 0 failed**, 2 ignored (567 + 6) |
| `cargo test --features laserstream --jobs 2` | **527 passed, 0 failed**, 2 ignored (521 + 6) |
| `cargo test --jobs 2` | **517 passed, 0 failed**, 2 ignored (511 + 6) |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean |
| `cargo clippy --all-targets --jobs 2 -- -D warnings` | clean |
| `python3 bot/scripts/analysis/landing_report.py --selftest` | both self-tests pass |

Logs: `bot/logs/batch8_selection_{test_live,test_laser,test_default,clippy_live,clippy_default}_20261004.log`. No
existing test was changed. The six new tests: three in `list::tests`, two in `runtime::tests`, one in
`engine_json::tests`.

## Files touched

- `bot/src/list.rs` — the four entry fields, `SIDE_WALLETS_MAX`, `share_of`, `side_wallets_of`, `hint_counts`,
  `HintCounts`, three tests.
- `bot/src/types.rs` — `pk58_vec_opt` (base58 for an optional list of keys).
- `bot/src/runtime/lines.rs` — `DecisionLine::contention_tercile` / `::ev_arrival` (at the end), `LeadTags`.
- `bot/src/runtime/mod.rs` — the tags read in `on_trigger`, onto the decision row and into `build_buy`.
- `bot/src/runtime/build.rs` — `build_buy` takes the tags; the `SentBuy` carries them.
- `bot/src/runtime/live.rs` — `SentBuy::contention` / `::ev_arrival` / `::side_wallets`; `open_live` writes
  `k_strangers`, `side_ahead`, `contention_tercile`, `ev_arrival`.
- `bot/src/runtime/recovery.rs` — a module comment (the cap is no longer 1).
- `bot/src/runtime/tests.rs` — two tests and four helpers (`review_b8_*`).
- `bot/src/engine_json.rs` — one test.
- `bot/src/main.rs` — the `list hints:` line in `check-config` and at start.
- `bot/engine/*.json` (six) — the dated sentence in two derivations each.
- `bot/scripts/analysis/landing_report.py` — the blocks by third, the judgement on strangers, the lines' reading,
  the second self-test.
- Not touched: `decide.rs`, the exits, the price floor, any config, anything under `research/` or `scorer/`.

## For the lead

1. **`batch9_prompt.md` item 4 still says** "the engine's own exit for that position (flip or hold5 by the lead's
   third since batch 8)". Batch 8 builds no exit by third: its instruction, after the study's correction (run 4), is
   that the exit stays the flip on every lead. The arms report's reference exit is the engine row's own exit (lane W
   flip, lane C hold5), not one chosen by third.
2. **The two sets of bounds.** The bot's rows take the third the scorer sends; the engine's `tercile_bounds` (0.62 /
   0.80) are used only when the list sends a share without a third, which the scorer never does. The derivations now
   say that 0.70 / 0.88 are the bot's population's bounds; the engine's numbers were not moved (no rule change).
3. **What the report cannot do yet:** nothing writes a third for a creator, so lane C stands outside the blocks; the
   judgement on strangers exists only for fills whose list named the side wallets — the scorer has stored identities
   only since 2026-10-04 and names one after two sightings, so the first live runs will mostly show
   `rows_with_k_strangers` with `side_wallet_buys_ahead` 0.
4. **The single-position items above** (the balance floor and the loss stop with buys in flight; a second position on
   a held coin; the stuck-cap alarm) are reported, not changed: 1 and 2 are money rules.
5. `docs/` (HOW_IT_WORKS, SPEC, the runbook's "one open position" history line) were not edited by this batch.

Nothing committed. No network call, no `.env`, no key file, no SOL.
