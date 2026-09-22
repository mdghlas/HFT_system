# `pump_scorer` v3 implementation plan

Written 2026-09-10. Target crate: `/home/mdghlas/pump_scorer`. Source of truth for the
measurements: `docs/study_v3/SPEC.md` (amendments `[A1]`..`[A5]`), `study_v3.py`,
`rows_v3.jsonl.gz`, `study_v3.json`, `exit_variants.json`, `run_meta.json`, `STATUS.md`.

**This document is a plan. No crate file was edited and no cargo command was run while it was
written.** When the work is done, every cargo invocation on this machine takes `--jobs 2` and
only one runs at a time (`cargo build --release --jobs 2`, `cargo clippy --all-targets --jobs 2`,
`cargo test --jobs 2`), and never from inside a workflow agent.

Every line number below is quoted as `file.rs:LINE` and is pinned to the **committed** tree at
`1bf78ff` ("engine: side-wallet affiliation detector, scored exit policies, index-level
features") — `curve.rs` 1804 lines, `engine.rs` 1689, `score.rs` 3648, `config.rs` 463,
`main.rs` 533. Re-derive any number with `git show 1bf78ff:src/<file> | grep -n <symbol>`, not
against a dirty working tree: implementation work moves these within minutes (`curve.rs` was
already 2118 lines and `classify` at 327 while this correction pass ran). Where the earlier
survey was wrong, the correct number is used and the discrepancy is called out; a second pass on
2026-09-10 re-read every reference against `1bf78ff` and corrected seven of them (§0 and §5).

---

## 0. Verified code map

Confirmed against the tree (the survey's `config.rs` constant range was wrong: the memory
constants are at `config.rs:51-59`, not 181-187; everything else checked out).

### `src/curve.rs` (1804 lines)

| Symbol | Line |
|---|---|
| `FEE` / `TIP_BUY` / `TIP_SELL` / `BASE_FEE` / `LAMPORTS` | 57 / 59 / 61 / 63 / 64 |
| `COPY_SOL = 1.0` | 66 |
| `FLOW_MAX_K` / `FLOW_DRAWDOWN` / `FOLLOW_K` | 68 / 70 / 72 |
| `MAX_CANDIDATES = 8` | 74 |
| `BALANCE_TWIN_REL` / `_ABS_LAMPORTS` / `SIZE_TWIN_REL` / `LEAD_SELL_SLOTS` | 76 / 77 / 79 / 81 |
| `LADDER_*` constants | 83-94 |
| `TRAIL_*`, `HOLD_SHORT_K`, `HOLD_LONG_K`, `NEAR_TXI` | 96-102 |
| `struct Trade` | 105-133 |
| `price` / `copy_net_lamports` / `buy_tokens` / `sell_sol` | 147 / 156 / 162 / 172 |
| `struct AffiliationParams` | 185-195 |
| `struct Candidate` | 209-226 |
| `struct AffiliationCounts` | 227-235 |
| `balance_twin` / `size_twin` | 242 / 248 |
| `classify` | 256-311 (the sells-with-lead rule is **302-307**, the only look-ahead; 308 is `verdicts.push`) |
| `struct Outcome` | 318-373 |
| `struct Slot0Trade` / `struct LaterTrade` | 376-386 / 388-395 |
| `uniq_before` | 405-417 |
| `Outcome::build` | 434-670 |
| `g` / `f` / `g_others` / `f_others` / `g_reach` / `f_reach` | 672 / 677 / 682 / 687 / 693 / 698 |
| `reach_fill` / `px` / `reach_sol` / `dead` / `fill_at_position` | 703 / 708 / 717 / 722 / 730 |
| `struct Position` | 746-757 |
| `Position::open` / `sell` / `sell_all` / `sell_frac` / `pnl` / `px` | 759 / **784** / 804 / 809 / 813 / **819** |
| `simulate_t1` / `simulate_flow` / `simulate_ladder` / `simulate_trail` | 831 / 845 / 873 / 937 |
| `simulate_hold(o, .., k)` / `simulate_oracle` | 957 / 968 |
| `struct Exits` (7 fields) / `simulate_exits` | 980-990 / **992-1002** |
| module doc listing the policies and the detector | 1-54 |

Inside `Outcome::build`, the locals that are computed and **thrown away** today:
`sells_in_window` (481), `lead_sell_k` (482), `slot0` (477), `cands` (478), `flagged` (586),
`excluded` (602-609), `net_reach` (642). `after_buys0` (curve.rs:**331-333**, pushed at **518**) keeps
only `(vs, vt)`.

### `src/engine.rs` (1689 lines)

| Symbol | Line |
|---|---|
| `struct ReachSims` / `fn reach_sims` | 73 / 80-110 |
| `struct EngineParams` (`Clone, Copy`) / `from_cli` / `affiliation` / `max_span` | 112-129 / 131-149 / 151-163 / 165-167 |
| `struct CreateInfo` | 169-181 |
| `struct CreateSlotBuy` | 183-189 |
| `struct MintState` (`trades: VecDeque<Trade>`) / `push` / `trim` / `find` | 191-203 / 216 / 227 / 236 |
| `enum TriggerKind` / `struct Pending` / `struct Launch` | 247-251 / 253-259 / 261-268 |
| `struct EngineStats` | 271-298 (`add` at 300-326, with the "keep in step" test) |
| `struct Checkpoint` / `CheckpointHead` | 343-369 / 372-380 |
| version comment / `CHECKPOINT_VERSION = 7` / `MIN_CHECKPOINT_VERSION = 3` | 382-394 / **395** / 397 |
| `struct Engine` fields | 399-426 (`new` at 429) |
| `Engine::apply` | **466-494** (has `slot`, `txi`, `intra`; the event dispatch loop is 486-493, `on_create` called at 490) |
| `on_create` | 524-539 (**no `txi` / `intra` parameter today**) |
| `on_trade` | 551-643 (dev branch **609-622**, wallet branch **623-627**) |
| `create_slot_buy` / `buyer_past` | 645-661 / 663-672 |
| `evaluate_due` / `span_of` / `evaluate` | 674-688 / 689-694 / **696-745** |
| `txi_frac` | 746-750 |
| `record_wallet` / `inherit` / `record_creator` | 751-801 / 802-813 / 815-874 |
| `prune` | 875-894 |
| `checkpoint_head` / `restore` / `set_registry` / `now` / `merge_registry` / `refresh_protection` | 896 / 910 / 922 / 927 / 935 / 942 |
| `tests::params()` / `tests::scenario_engine()` | 968 / 1645 |
| version assertions in tests | 1636-1637 |

### `src/score.rs` (3648 lines)

| Symbol | Line |
|---|---|
| `EXIT_MIN_ROWS = 3` | 79 |
| `REACH_DEF` / `AFFILIATED_DEF` / `AFFILIATION_DEF` / `EXIT_DEF` / `INDEX_DEF` | 83 / 84 / 85 / **87** / 88 |
| `struct Ext` | 91-127 (doc 91-98) |
| `Ext::defaults` | 130-152 |
| `struct ExtRow` (17 elements, **derived `Deserialize`**) | 154-156 |
| `From<Ext> for ExtRow` / `From<ExtRow> for Ext` | 158-181 / 183-206 |
| `struct WalletOutcome` (doc listing the row) | 208-253 |
| `struct ReachCols` / `ReachCols::defaults` | 255-266 |
| `struct WalletRow` (26 elements) / `From<WalletOutcome>` | 268-274 / 276-306 |
| `reach_cols` / `ext_block` / `row_elem` | 343 / 360 / **545** |
| `impl Deserialize for WalletRow` (tolerant visitor, 16 / 25 / 26) | 365-426 |
| `struct CreatorOutcome` / `struct CreatorRow` (25 elements) | 428-476 / 477-478 |
| `impl Deserialize for CreatorRow` | ~520-600 |
| `struct Day` / `struct History` | 625 / 742 |
| `push_capped` (`MAX_OUTCOMES`) | 1572-1580 |
| `struct Book<T>` and eviction | 1583-1730 |
| `struct ScoreParams` (`Clone, Copy`) / `from_cli` | 2141-2156 / 2171-2181 |
| `landing_position` | 2189 |
| `enum ExitPolicy` / `ExitPolicy::ALL [6]` / `name` / custom `Deserialize` | 2279-2287 / **2291** / 2293-2303 / 2305-2311 |
| `struct PolicyFigures` / `PolicyFigures::of` | 2313-2322 / 2324-2336 |
| `policy_value` | 2339-2352 |
| `struct ExitAdvice` | 2353-2367 |
| `live_rows` | 2371-2373 |
| `exit_advice` (`EXIT_MIN_ROWS` gate at 2403) | 2379-2425 |
| `struct IndexStats` | 2428-… |
| size assertions | **2751-2758** (`Ext` 48, `WalletOutcome` 136, `CreatorOutcome` 160, `rows == 568_000_000`) |

### `src/config.rs` (463 lines)

`MAX_OUTCOMES = 50` at 51; `MAX_WALLET_OUTCOMES_TOTAL = 3_000_000` / `MAX_CREATOR_OUTCOMES_TOTAL
= 1_000_000` at **58-59** with the (already stale) budget comment at **51-57**;
`MINT_PRUNE_SLOTS = 300` at 68; `MINT_LOG_SLOTS = 40` at 70; `RUG_WINDOW_SLOTS = 30` at 72;
`CREATOR_POSITIONS = 6` at 76; `MAX_HORIZON = 38` at 78; `DEFAULT_DEV_BUNDLE_FLOOR = 1` /
`DEFAULT_WALLET_BUNDLE_FLOOR = 0` at 91-92; `MAX_BUNDLE_FLOOR = 200` at 94;
`DEFAULT_AFFILIATION_POINTS = 2` at 98; `DEFAULT_EXIT_MARGIN` at 101; `MINT_RING = 8` at 103;
`MAX_RINGS = 200_000` at 109; `SLOT_MAX_TXI_KEEP = 64` at 112.
`struct Cli` at 141; `--min-trigger-sol` 177, `--min-dev-buy-sol` 180, `--max-curve-sol` 183,
`--dev-bundle-floor` 190, `--wallet-bundle-floor` 195, `--affiliation-points` 201,
`--exit-margin` 206, `--horizon` 209, `--out-dir` 212, `--log-dir` 215, `--fresh` 224,
`--import-checkpoint` 231, `--max-wallets` 262, `--max-creators` 265.
`Cli::validate` 307-344; `Cli::retain_slots` 345-347 (`MINT_LOG_SLOTS.max(horizon + 2).max(RUG_WINDOW_SLOTS + 2)` = **40** at the defaults).

### `src/report.rs`, `src/registry.rs`, `src/import.rs`, `src/pipeline.rs`, `src/main.rs`

`report.rs`: `OutputLock` 69-73 / `lock_outputs` 75-79; `snapshot_and_update` 287-319;
`write_reports` 694; `archive_dormant` 836-863 (the append-style off-lock precedent);
`CheckpointArgs` 889 / `write_checkpoint` 896 / `write_checkpoint_to` 904;
`load_checkpoint` 1002; `checkpoint_path` 1026; `REACH_HEADER` **1090** (used at 1218 and 1275);
`write_atomic` 1320 / `write_atomic_with` 1334; CSV header assertion in a test at 1524.

`registry.rs`: `BOT_HINTS_DEF` 94; `QUICK_CHUNK_RULE` / `CHECKPOINTS` / `STOPS` **1370-1372**;
`registry_csv_header` **1832-1843**; `exit_csv` **1967-1996**; `follow_csv` header **2000-2002**;
header assertion in a test at 2493. `IMPACT_CAP_SOL` used at 695, 711.

`import.rs`: `struct Migration` 57-86; `Migration::describe` 88-127; `migrate` **139-201**
(the `< 6` arm at 167-180 is the template for the new `< 8` arm); `move_rings` 205-…;
version tests around 770-810.

`pipeline.rs`: `engine_task` 39-58 (the engine mutex is held inside `handle_frame` →
`eng.apply`, lines 80-88); `take_snapshot` 105-120 (`ScoreParams::from_cli` at **111**);
`write_reports_async` 143-169 and `write_registry_async` 175-200 (the `spawn_blocking` +
`lock_outputs` precedent); `Schedule` 217-…; `final_reports` ~330-354; test engine at **372**.

`main.rs`: banner text 149-160 (`reach` line at **157**); `Engine::new(EngineParams::from_cli(&cli))`
at **408**; `ScoreParams::from_cli` at **415**.

`Cargo.toml`: **no `flate2`, no `miniz_oxide`, no compression crate anywhere in `Cargo.lock`.**
`tracing-appender` 0.2 is present (`logging.rs:64-71` uses `RollingFileAppender` with
`Rotation::DAILY` and `max_log_files`) — a rotation precedent, but it does not compress.

Test inventory: 119 `#[test]` functions (curve 21, score 18, registry 16, import 13, engine 12,
report 12, decode 10, others 17). Fixtures in `tests/fixtures/{create,trade_buy,trade_sell,expected}.json`,
pulled in with `include_str!` at `decode.rs:940-943`.

---

## 1. The study recorder

**Goal.** Every evaluated trigger is written as one JSON row in the exact `rows_v3.jsonl.gz`
schema, so `docs/study_v3/study_v3.py <dir> --tables-only` and `exit_variants.py <dir>` run
unchanged on days of live stream data.

### 1.1 Where it attaches

`Engine::evaluate` (engine.rs:696-745) is the only place that simultaneously holds the trigger
`Trade` (line 737), the full `Outcome` (739), the mint's `creator` (738), the whole trade log
`m.trades`, the dev `Launch` (740-744 region), `uniq_before` (739) and `txi_frac`. Attach there,
in the window between `let txi_frac = self.txi_frac(&trigger);` and the
`if done { self.mints.remove(&pt.mint); }` at 741-743 — the mint must still be borrowed because
the pre-trigger features read `m.trades`.

New code:

```rust
// engine.rs, inside evaluate(), after txi_frac and before the `if done` removal
if let Some(rec) = self.recorder.as_ref() {
    let pre = curve::pre_features(m.trades.iter().take(idx).rev(), &trigger, m.create.as_ref().map(|c| c.slot));
    rec.offer(RecorderRow::build(pt.kind, pt.mint, &trigger, &o, creator, dev, txi_frac, uniq_before, &pre));
}
```

`self.recorder: Option<RecorderHandle>` is a new `Engine` field (engine.rs:399-426), installed by
`Engine::set_recorder(&mut self, handle: RecorderHandle)` from `main.rs` right after
`Engine::new(...)` at main.rs:408. It is **not** part of `EngineParams`, which stays `Clone, Copy`.

### 1.2 What it writes — the fixed row schema

The schema is `rows_v3.jsonl.gz` exactly as produced by `study_v3.py::common_row` (705-731),
`positions_and_sims` (649-704), `lane_c_trigger` (715-780) and `lane_w_trigger` (781-837).
Verified against a real row: **lane C** has 67 top-level keys, **lane W** 61, plus `positions`
and `sim`.

Common to both lanes (`common_row`): `lead_txi`, `txi_max`, `txi_frac`, `txi_bucket`, `n_buys0`,
`n_cands`, `run`, `side_n`, `side_sol`, `side_n_hind`, `side_same_tx`, `side_contiguous`,
`rules{payer,run,balance,route,sell}`, `verdicts[]`, `after_buys0[]`, `buys_k[21]`, `sells_k[21]`,
`buys_lam_k[21]`, `sells_lam_k[21]`, `net_lam_k[21]`, `buys_all_k[21]`, `sells_all_k[21]`,
`lead_sell_k[21]`, `creator_sell_k[21]`, `lead_sell_lam_k[21]`, `creator_sell_lam_k[21]`,
`price_end_k[21]`, `vs_end_k[21]`, `vt_end_k[21]`, `n_trades_20`, `complete_20`, `F5_all`,
`px5_all`, plus `lane`, `m`, `s`, `w`, `creator`, `lead_u`, `last_aff`, `last_aff_hind`.

Lane C adds: `has_dev_buy`, `dev_buy_sol`, `dev_bucket`, `create_txi`, `create_ixn`,
`ahead_of_lead`, `n_trades_mint`, `creator_class`, `prior_launches`, `prior_f5_median`,
`prior_rug_rate`, `prior_rug_n`, `prior_side_n_median`, `prior_dev_buy_median`, `rug_slot`,
`rug_sol`, `rug_sol_30`, `creator_sold_5`, `F5_class`, `G0`, `G0_lam`.

Lane W adds: `q`, `size_bucket`, `curve_sol`, `age`, `age_bucket`, `pre_uniq_same`,
`pre_uniq_prev`, `pre_uniq_5`, `pre_uniq_20`, `pre_uniq_100`, `pre_sol_5`, `pre_sol_20`,
`last_trade_gap`, `quiet`, `activity`, `hot`, `prior_triggers`, `prior_f5_median`, `prior_hit`,
`trigger_route`, `u_share`, `trigger_sold_k`.

`positions` = `{"0".."6"|"4", "late"} -> {vs, vt, before_fill, at_end, others_ahead, G, F5,
G_lam, F5_lam}`. `sim` = `{"1"|"2"|"3" -> position -> policy -> pnl_per_sol}` over the 17 study
policies.

Three of the study's fields cannot be answered by a live engine and must be written as `null`
with the reason recorded once in a `meta` line at the head of every file:

* `prior_*` / `creator_class` / `hot` / `prior_triggers` — the study's walk-forward classes are
  computed over the study's own window population. The live engine has the *better* answer in
  its accumulators (`CreatorAcc` / `WalletAcc` histories). **Write the engine's own class instead**
  and name it in `meta.definitions.creator_class = "engine accumulator class, not the study's
  walk-forward median"`. `study_v3.py` groups on the string, so any consistent labelling works.
* `pre_uniq_100` — needs 100 slots of mint log; `Cli::retain_slots()` (config.rs:345) yields 40.
  Written as `null` unless `--pre-window-slots` is raised (§1.4, and see the risk register).
* `txi_max` — `slot_max_txi` (engine.rs:421, `SLOT_MAX_TXI_KEEP = 64`) counts pump.fun
  transactions only, a lower bound of the block size, exactly as the engine's own `txi_frac`
  already documents. Same semantics as the study's, which is also pump.fun-only.

### 1.3 Producing the vectors and the widened fill-slot buy list without a second pass

`Outcome::build` (curve.rs:434-670) already walks the window once and already partitions into
`slot0` (477) and `later` (479), already knows `flagged` (586-598) and `excluded` (602-609). Every
missing figure is one accumulation inside that same walk. Changes to `struct Outcome`
(curve.rs:318-373):

1. **Widen `after_buys0`.** Replace `Vec<(u64, u64)>` (curve.rs:**331-333**) with

   ```rust
   #[derive(Clone, Copy, Debug)]
   pub struct AfterBuy { pub txi: u32, pub intra: u16, pub sol: u64, pub vs: u64, pub vt: u64, pub affiliated: bool }
   pub after_buys0: Vec<AfterBuy>,
   ```

   Pushed at curve.rs:**518** with `affiliated: false`, then filled in by the `flagged` loop at
   586-598 (`o.after_buys0[i].affiliated = flagged[i]`). `fill_at_position` (curve.rs:730-738)
   changes `Some(&(vs, vt))` to `Some(b) => (b.vs, b.vt)`. This is the row's `after_buys0`
   element `[txi - lead_txi, intra, sol, affiliated, vs_post, vt_post]` directly.

2. **Integer lamport vectors.** Add, all `Vec<u64>` / `Vec<i64>` of length `horizon + 1`:
   `buys_lam` and `sells_lam` (non-affiliated others — the `excluded`-filtered accumulation that
   today only produces the scalar `net_reach` at curve.rs:637-650), `net_lam: Vec<i64>`,
   `buys_all_lam`, `sells_all_lam`, `lead_sell_lam`, `creator_sell_lam`. Accumulate them in the
   same loops: the slot-0 loop at 630-640 and the `later` loop at 643-650 for the reach vectors,
   the main loop at 485-575 for the all-wallet and lead/creator vectors. `Trade.sol` is already
   `u64` lamports, so this is cheaper than the existing `f64` accumulation, not more expensive.
   The existing `buys` / `sells` / `csells` `Vec<f64>` stay (the scorer reads them); the row's
   float fields are `lam / 1e9` rounded to 6 places, exactly as `study_v3.py::r6`.

3. **The constant product per slot.** Add `pub k_prod: Vec<u128>` filled in the same forward-fill
   loop at curve.rs:652-666: `k_prod[k] = u128::from(st_end[k].0) * u128::from(st_end[k].1)`.
   The simulator needs it (§2.1) and the row does not carry it (it is derivable from
   `vs_end_k * vt_end_k`, which is why the study's rows are self-sufficient).

4. **A transient detail box, allocated only when recording.** Everything else the row needs and
   the scorer does not:

   ```rust
   pub struct OutcomeDetail {
       pub verdicts: Vec<bool>,           // per candidate, fill-time
       pub verdicts_hind: Vec<bool>,      // per candidate, with the sell rule (item 5)
       pub cand_txi: Vec<u32>,
       pub lead_sell_k: Option<u64>,
       pub n_events_mint: u32,
   }
   pub detail: Option<Box<OutcomeDetail>>,   // on Outcome
   ```

   `Outcome::build` takes a new `want_detail: bool` (or reads it off `AffiliationParams`, which is
   `Copy` — add `pub detail: bool` there, it is the smaller diff: `AffiliationParams` is built in
   one place, `EngineParams::affiliation` at engine.rs:151-163). When false, `detail` stays `None`
   and nothing is allocated, so the non-recording hot path is unchanged.

   `side_n`, `side_sol`, `side_same_tx`, `side_contiguous` and `rules{}` are then derived from
   `after_buys0` + `o.aff` + `detail` with no extra pass. `run` is `o.run_n`. `last_aff` is
   `o.reach_pos - 1` when the floor did not bind, so record `last_aff` explicitly as a new
   `Outcome` field (`pub last_aff: u8`, set at curve.rs:599) — the row must distinguish "the
   detector flagged nothing and the floor put us at 2" from "the detector flagged one".

5. **`positions` and `sim`.** Positions 0..6 (C) / 0..4 (W) and `late` are
   `fill_at_position(&trigger, last_aff + k)` for k >= 1, `(trigger.vs, trigger.vt)` for position 0
   and `st_end[0]` for `late` — the mapping is `study_v3.py::positions_and_sims` 649-704, which
   the crate already implements for `k >= 1`. `G` / `F5` per position need `reach_figures` at a
   *different* `before_fill` than `reach_pos`, i.e. the slot-0 loop re-run per position. That is 8
   passes over `slot0` (a few dozen entries) — cheap, but do it **in the writer task**, not under
   the lock: the row carries `slot0` in the detail box only if you choose that route. The cheaper
   and recommended route: compute the eight `(G_lam, F5_lam)` pairs inside `build`'s existing
   slot-0 loop by accumulating a prefix array `g_by_before[0..=n_buys0]` in one pass, then
   `G_lam(before) = g_total_behind(before)` is an O(1) lookup. Add
   `pub g_prefix: Vec<i64>` to `OutcomeDetail`.

6. **`sim` runs in the writer task, never in the engine.** 3 sizes x 8 positions x 17 policies =
   **408 simulations per lane-C trigger**, each walking up to 21 slots. That is ~8,500 slot steps
   per trigger — trivial CPU, but it must not happen under the engine mutex (`pipeline.rs:80-88`
   holds it for the whole `apply`). The `RecorderRow` sent to the writer carries the vectors and
   the eight fill states; the writer calls the same `curve::simulate_*` functions. Flag
   `--record-sim <off|writer>` (default `writer`); `off` writes `"sim": null` and leaves the
   simulation to `study_v3.py`, which can do it from the row alone (SPEC §4).

### 1.4 Pre-trigger features from the mint log

New function in `curve.rs`, next to `uniq_before` (405-417), which it subsumes:

```rust
pub struct PreFeatures {
    pub uniq_same: u16, pub uniq_prev: u16,
    pub uniq_5: u16, pub uniq_20: u16, pub uniq_100: Option<u16>,
    pub sol_5: i64, pub sol_20: i64,          // lamports, net
    pub last_trade_gap: Option<u16>,          // slots since the previous trade on the mint
    pub age: Option<u32>,                     // s - create slot
}
pub fn pre_features<'a>(before: impl Iterator<Item = &'a Trade>, trigger: &Trade, create_slot: Option<u64>, window: u64) -> PreFeatures
```

One backwards walk over `m.trades.iter().take(idx).rev()` (the same iterator `evaluate` already
builds at engine.rs:739), stopping at `trigger.slot - window`. Rules, matching
`study_v3.py::lane_w_trigger` 781-837: non-creator wallets other than the trigger wallet U;
`uniq_same` counts distinct such wallets in slot `s` **before** `(txi, intra)` (the iterator is
already positioned there); `uniq_prev` slot `s - 1`; `uniq_5/20/100` = `[s - N, s)` plus the
same-slot ones; `sol_5/20` their net lamports; `last_trade_gap = s - previous trade's slot`;
`age = s - create_slot`. **Skip `t.synthetic`** (item 4).

`uniq_100` returns `None` whenever `window > retain_slots`, because the log was trimmed
(`MintState::trim`, engine.rs:227-235, driven by `Cli::retain_slots()` = 40). New flag
`--pre-window-slots <N>` (default **40**, max 200) which is folded into `retain_slots`:

```rust
// config.rs:345
pub fn retain_slots(&self) -> u64 {
    MINT_LOG_SLOTS.max(self.horizon + 2).max(RUG_WINDOW_SLOTS + 2).max(self.pre_window_slots + 2)
}
```

Raising it to 102 multiplies the retained per-mint trade log by ~2.5x. See the risk register:
**do not raise this on a live run.**

`uniq_before` (curve.rs:405-417) becomes `pre.uniq_same + pre.uniq_prev` — it is the same
quantity, and `WalletOutcome::uniq_before` (score.rs:236) keeps its meaning, so the study's
main quiet definition (`pre_uniq_same + pre_uniq_prev == 0`) is already on every stored row.
Delete the old function or keep it as a thin wrapper; keep its 3 existing unit tests passing.

### 1.5 Keeping the writing off the engine mutex

`Engine::evaluate` runs under `Mutex<Engine>` held by `pipeline.rs::handle_frame` (80-88) for the
whole `apply`. Nothing that touches the filesystem may run there.

```rust
// new src/recorder.rs
pub struct RecorderHandle { tx: tokio::sync::mpsc::Sender<Box<RecorderRow>>, dropped: Arc<AtomicU64> }
impl RecorderHandle {
    pub fn offer(&self, row: Box<RecorderRow>) {          // &self: callable from Engine::evaluate
        if self.tx.try_send(row).is_err() { self.dropped.fetch_add(1, Relaxed); }
    }
}
pub async fn recorder_task(rx: Receiver<Box<RecorderRow>>, cfg: RecorderCfg, shutdown: Shutdown) -> Result<()>
```

`try_send` never blocks and never allocates on the channel; the only work under the lock is
building the `RecorderRow` (one ~4 KB allocation of `Vec`s per trigger). The task itself does the
simulation, the `serde_json` encoding, the file I/O and the rotation, on `spawn_blocking` in
chunks, exactly like `write_reports_async` (pipeline.rs:143-151) and `archive_dormant`
(report.rs:836-863). It does **not** take `report::OutputLock`: it writes only its own files, in
its own directory, and never renames over a report file.

Drops are visible: new `EngineStats` counters `recorder_rows` and `recorder_dropped`, added to
`EngineStats` (engine.rs:271-298) **and to `EngineStats::add` (engine.rs:300-326)** — the test
`stats_add_covers_every_field` fails otherwise — plus a `Metrics` gauge for the status line.

Volume, measured on the study's own output: 31,531 rows = 350,097,387 raw bytes =
**11.1 KB/row raw, 0.97 KB/row gzipped**, over 6 hours = ~5,255 rows/h. The live engine's
`--min-trigger-sol` default is 0.5 (config.rs:177) against the study's 1.0, so expect
**5-15k rows/h ≈ 55-165 MB/h raw ≈ 5-15 MB/h gzipped**. Budget disk accordingly and default
`--record-keep` to 48 files.

### 1.6 Rotation and gzip without a new dependency

`Cargo.lock` has no compression crate. Two routes:

**Preferred (no dependency).** The recorder task writes `<dir>/triggers_<YYYYmmddTHH>.jsonl`
through a `BufWriter<File>` and rolls at the UTC hour boundary (or at `--record-rotate`,
default `1h`). On roll it flushes, `sync_all`s, closes, and hands the finished path to a
`spawn_blocking` that runs `std::process::Command::new(gzip).arg("-f").arg(&path)` — `gzip -f`
replaces the file with `.gz` atomically enough (it writes `.gz` then unlinks). The command is
`--record-gzip <cmd|none>`, default `gzip`. If the spawn fails, log **once** at `warn` and keep
the plain `.jsonl` (which `study_v3.py` reads too — `load_window`/`compact_rows` accept both).
Old files are pruned to `--record-keep N` the same way `snapshot_keep` (config.rs, `--snapshot-keep`)
prunes snapshots. `tracing_appender::rolling` (logging.rs:64-71) is *not* reusable here: it is
wired to the tracing subscriber and does not compress.

**Fallback (cheapest dependency), if an in-process gzip is required** (e.g. a host with no
`gzip`): `flate2 = { version = "1", default-features = false, features = ["rust_backend"] }`.
That is pure Rust (`miniz_oxide` + `crc32fast` + `adler2`, three small crates, no C toolchain,
no `cc` build step) and gives `GzEncoder<BufWriter<File>>` for streaming writes, so the rotation
logic is unchanged and no temporary plain file ever exists. Do not use the `zlib` feature (C).

### 1.7 Flags and defaults

**This table is the canonical recorder CLI surface.** `MATH_ENGINE_V3.md`
§5.1 and §5.4 restate it; the earlier `--record-rows` / `--rows-dir` / `--rows-rotate` / `--rows-keep` /
`--rows-lanes` / `--rows-schema-version` names are superseded and must not be implemented. `--record-keep`
is the one retention default in both documents: **48** hourly files = 2 days ≈ 240-720 MB at 5-15 MB/h
gzipped (14 days would be `--record-keep 336` ≈ 1.7-5 GB). The schema version travels in the `meta` line
at the head of every file (`schema_version = 3`), not as a flag.

| Flag | Default | Meaning |
|---|---|---|
| `--record-triggers <DIR>` | none (off) | enable the recorder, write into DIR |
| `--record-lanes <c,w>` | `c,w` | which trigger kinds to record |
| `--record-sizes <1,2,3>` | **`1,2,3`** | copy sizes simulated into `sim`; must cover 1, 2 and 3 or test (f) fails |
| `--record-sim <off\|writer>` | `writer` | where `sim` is computed |
| `--record-rotate <dur>` | `1h` | file roll interval |
| `--record-gzip <cmd\|none>` | `gzip` | external compressor for closed files |
| `--record-keep <N>` | `48` | recorded files kept |
| `--record-queue <N>` | `4096` | channel capacity; overflow is counted, not blocked |
| `--pre-window-slots <N>` | `40` | pre-trigger feature window; raises `retain_slots` |

`Cli::validate` (config.rs:307-344) gains: `--record-keep >= 1`; `--record-queue >= 1`;
`--pre-window-slots` in `1..=200`; `--record-sizes` non-empty, each in `0.01..=10.0`, and it must contain 1, 2 and 3 whenever `--record-sim writer` is set — `study_v3.py` has `SIZES = (1.0, 2.0, 3.0)` (line 47) and indexes `sd = r["sim"][str(int(sz))]` (line 1022) inside the loop over `SIZES`, so a row whose `sim` holds only key `"1"` raises `KeyError: '2'` in `--tables-only`. `MATH_ENGINE_V3.md` §5.3.3/§5.4 call for the same `{1, 2, 3}`. Warn (do not fail) when `--record-sim off`, where `sim` is `null` and `study_v3.py` simulates from the row itself;
`--record-triggers` must be a creatable directory (checked in `main.rs`, like `--out-dir`).

### 1.8 Files touched, tests, migration and memory

**Files:** `src/recorder.rs` (new), `src/curve.rs` (Outcome fields, `AfterBuy`, `pre_features`,
`OutcomeDetail`), `src/engine.rs` (Engine field, `set_recorder`, the `evaluate` hook, two stats
counters + `add`), `src/config.rs` (nine flags + validation + `retain_slots`), `src/main.rs`
(construct the handle, spawn the task, banner line at 157), `src/pipeline.rs` (task supervision
next to `engine_task`), `src/metrics.rs` (two gauges), `README.md`, `CLAUDE.md`.

**Tests to add:** (a) `curve::tests` — `pre_features` on a hand-built log reproduces
`uniq_before` for the same window and returns `uniq_100 = None` when the log is short;
(b) `curve::tests` — `after_buys0` carries the affiliated flag of the detector for a bundle
scenario; (c) `recorder::tests` — a `RecorderRow` from the engine's scenario serialises to JSON
whose key set is exactly the study's (embed the study's key list as a `const [&str]` and assert
set equality, both lanes); (d) `recorder::tests` — the channel full path increments
`recorder_dropped` and never blocks; (e) `engine::tests` — with the recorder off, the scenario
engine's checkpoint is byte-identical to today's (no behaviour change); (f) an integration
check, run by hand and documented in `README.md`: copy a recorded hour to
`docs/study_v3/rows_v3.jsonl.gz` in a scratch directory and run
`python3 study_v3.py <dir> --tables-only` — it must build the tables with no `KeyError`.

**Migration:** none. Nothing the recorder needs is persisted.

**Memory:** all of it is transient (per-trigger `Outcome` + one queued row). The `Outcome`
vectors grow from 5 `Vec<f64>` of 21 to ~12 vectors of 21 = about **2 KB per live trigger**,
freed at the end of `evaluate`. The channel holds at most `--record-queue` rows x ~4 KB = 16 MB
at the default. The one non-transient cost is `--pre-window-slots`: at 102 the per-mint log grows
~2.5x, which at a few thousand tracked mints is hundreds of MB. **Leave it at 40.**

---

## 2. Exit policies

### 2.1 The pricing fix comes first (SPEC `[A4a]`)

`Position::sell` (curve.rs:784-802) prices against
`vt = vt_end - t_us + tok_sold`, which breaks the constant product whenever the market traded
between our fill and our sell, and `Position::px` (curve.rs:819-825) reads the raw market price
`o.pend[k]` with no own-impact at all. Both are wrong in the same direction and inflate the
larger sizes. Replace with the study's `live()` (`study_v3.py` 380-392):

```rust
fn live(&self, o: &Outcome, k: usize) -> Option<(u128, u128)> {
    let k = k.min(o.horizon);
    let vs = i128::from(o.st_end[k].0) + i128::from(self.s_net) - self.out_gross as i128;
    if vs <= 0 { return None; }
    let vs = vs as u128;
    let vt = o.k_prod[k] / vs;              // K = vs_end_k * vt_end_k, u128
    (vt > 0).then_some((vs, vt))
}
```

`sell` prices on `live(o, k)`; `px` returns `vs/vt` from `live(o, k)` and the running peak is
taken on that same live price (the peak must be recomputed on the live series, not the market
series). `p_entry` is unchanged (curve.rs:770-774). Every `simulate_*` (831-978) inherits the fix
because they all go through `Position`.

**This changes every stored `t1` / `flow` / `t1_reach` / `flow_reach` / `ext.*` number the live
scorer has ever produced.** Measured cost in the study: about 0.011 SOL per SOL at position 0.
Ship it with the recorder already running so the shift is measurable, and see the risk register.

### 2.2 The new variants

Four are added to the engine, chosen for what the study actually separated (`STATUS.md`,
`EXIT_VARIANTS.md`); the remaining thirteen study policies stay in `study_v3.py`, which can
re-simulate them from a recorded row at any time.

| Name | Definition (SPEC §3, `study_v3.py::simulate` 355-548) |
|---|---|
| `flowx` | at the end of the fill slot, `G = net non-affiliated lamports behind our fill`. `G >= max(S/2, 1 SOL)` → sell 40%. `G < 0.5 SOL` → sell all at `s + 1`. From `s + 1` sell all on the first `k` with `net <= 0`, `px <= 0.90 x peak`, `lead sell >= 0.5 SOL`, or `k = 10`. |
| `flowx_t1` | `flowx` with **every** decision executed one slot late (quick chunk at `s + 1`, no-flow exit at `s + 2`, slot-`k` exits at `k + 1`): what a tier-1-only engine gets. |
| `harvest_a50` | pure harvest: in the fill slot sell `0.5 x G` worth of tokens as whole percents of the original amount (floor 5%, nothing when `G <= 0`); **no** no-flow exit; then `0.5 x net` on each positive slot; hard exits `net <= 0`, `px <= 0.90 x peak`, `lead sell >= 0.5 SOL`, `k = 10`. |
| `costfirst_a50` | `flowx_harvest_a50` until `pnl() >= 0`; once covered the remaining bag exits only on `px <= 0.85 x peak`, `lead sell >= 0.5 SOL`, or `k = 15` — **no net-flow exit** (SPEC `[A4c]`). |

Every flow test reads the **integer lamport** vectors (SPEC `[A4f]`), which is why item 1's
`net_lam` / `lead_sell_lam` must land on `Outcome` before this item can ship. The harvest
sizing is `tokens = alpha * net_lam * vt_live / vs_live`, `pct = max(5, round(tokens / (t_us/100)))`,
sell `pct * (t_us/100)` — copy `study_v3.py::harvest_sell` (405-413) literally, including the
`unit <= 0` guard.

New constants in `curve.rs` next to the `LADDER_*` block (83-94):
`FLOWX_QUICK_SHARE = 0.40`, `FLOWX_QUICK_MIN_SOL = 1.0`, `FLOWX_EXIT_SOL = 0.5`,
`FLOWX_LEAD_SELL_LAMPORTS = 500_000_000`, `FLOWX_MAX_K = 10`, `COSTFIRST_DRAWDOWN = 0.85`,
`COSTFIRST_MAX_K = 15`, `HARVEST_FLOOR_PCT = 5`, `HARVEST_ALPHA_50 = 0.5`.

New functions: `simulate_flowx(o, fill_vs, fill_vt, copy_sol, g_lam, lag)`,
`simulate_harvest(o, .., alpha)`, `simulate_costfirst(o, .., g_lam, alpha)`. `g_lam` is
`o.net_lam[0]` measured behind the *fill* — which is exactly `o.g_reach()` in integer form, so
add `pub fn g_reach_lam(&self) -> i64` next to `g_reach` (curve.rs:693-696).

### 2.3 The per-slot lead-sell vector `Outcome` must gain

`Outcome` has `csells: Vec<f64>` (curve.rs:**324**, creator sells per slot) but nothing for the
**lead**, which for a wallet trigger is the trigger wallet U and for a creator trigger is the
creator. `build` (curve.rs:485-575) already tests `x.user == trigger.user` at 495 for
`lead_sell_k`. Add, filled in the same branch:

```rust
/// SOL sold by the lead (the trigger wallet) in each slot of the horizon.
pub lsells: Vec<f64>,
/// The same in integer lamports (every flow test reads this one).
pub lead_sell_lam: Vec<u64>,
```

`flowx`, `flowx_t1`, `harvest_a50` and `costfirst_a50` all read
`o.lead_sell_lam[k] >= FLOWX_LEAD_SELL_LAMPORTS`. `simulate_ladder` (curve.rs:873-935) keeps
reading `o.csells[k]` — the ladder's rule is a *creator* sell, not a lead sell, and that must
not be silently changed.

### 2.4 Every fixed-size structure and enumeration that must change

Adding four policies touches, in this exact order:

1. `curve.rs:980-990` **`struct Exits`** — four `f64` fields; `simulate_exits` (**992-1002**) four
   more calls. `Exits` is transient (`reach_sims` local at engine.rs:82), so no memory cost.
2. `score.rs:91-127` **`struct Ext`** — four `f32` (`flowx`, `flowx_t1`, `harvest_a50`,
   `costfirst_a50`) **plus one `u8` `policy_gen`** (see below). Doc comment at 91-98 lists the
   nested array; update it.
3. `score.rs:130-152` **`Ext::defaults(flip)`** — the four new policies default to `flip`,
   `policy_gen = 0`.
4. `score.rs:154-156` **`struct ExtRow`** — 17 → **22** elements, and **the derived
   `Deserialize` must be replaced by a hand-written `visit_seq` visitor**. This is the single
   most easily missed change in the whole plan: serde's derived tuple-struct impl accepts
   *exactly* its own arity, so a 22-element `ExtRow` rejects every existing version-7 file
   (`invalid length 17, expected tuple struct ExtRow with 22 elements`) and a 17-element one
   rejects the new files. The visitor reads elements 0..=16 as today, then
   `seq.next_element::<f32>()?.unwrap_or(f32::NAN)` four times and
   `seq.next_element::<u8>()?.unwrap_or(if exits_valid {1} else {0})`. `NAN` is the "absent"
   sentinel; the *row* visitors (score.rs:365-426 for wallets, the `CreatorRow` equivalent)
   already know the flip and rewrite it in a new helper `fix_ext(&mut Ext, flip: f32)` called
   right after `ext_block` (score.rs:360-362).
5. `score.rs:158-206` the two `From` impls.
6. `score.rs:2279-2287` **`enum ExitPolicy`** — four variants; `name()` (2293-2303) four arms;
   `ALL` (**2291**) `[ExitPolicy; 6]` → `[ExitPolicy; 10]`; the custom `Deserialize` at 2305-2311
   needs no change (it already falls back to `Flip` for an unknown name, which is what makes
   forward compatibility work).
7. `score.rs:2313-2336` **`struct PolicyFigures`** (four `f64`) and **`PolicyFigures::of`**
   (four arms). It is `#[serde(default)]`, so old report JSON still parses.
8. `score.rs:2339-2352` **`policy_value`** — four arms reading `o.ext()`.
9. `score.rs:2379-2425` **`exit_advice`** — four entries in `means` and in `wins`; and the
   `best_exit` loop (2402-2410) must only consider a policy the row actually carries.
10. `score.rs:2371-2373` **`live_rows`** → `live_rows(os, w, min_gen: u8)`, filtering
    `o.ext().policy_gen >= min_gen`. Called with `1` for the six old policies and the oracle,
    with `2` for the four new ones. Without this, every migrated version-7 row would contribute
    a *flip* value to `exit_means.flowx` and drag the new policies' means toward the flip.
11. `engine.rs:80-110` **`reach_sims`** — map the four new `Exits` fields into `Ext` and set
    `ext.policy_gen = 2`.
12. **CSV headers and definition strings** — every enumeration of the six:
    * `report.rs:1090` `REACH_HEADER` (`exit_flip,exit_flow,exit_ladder,exit_trail,exit_hold5,exit_hold10,exit_oracle`
      → insert `exit_flowx,exit_flowx_t1,exit_harvest_a50,exit_costfirst_a50` before `exit_oracle`);
      used at 1218 and 1275, and asserted by a test at 1524.
    * `registry.rs:1832-1843` `registry_csv_header` (the same seven names, inline in the big
      string literal).
    * `registry.rs:1967-1996` `exit_csv` — the format string gains four `{:.6}` slots and four
      arguments, in the same order as the header.
    * `registry.rs:2000-2002` `follow_csv` header and its `format!` at 2005-2010.
    * `registry.rs:2493` and `report.rs:1524` header assertions.
    * `score.rs:87` **`EXIT_DEF`** — add the four definitions verbatim from SPEC §3 and change
      "the policy with the highest mean among flip, flow, ladder, trail, hold5, hold10" to name
      all ten, and say that a policy is only a candidate on rows whose `policy_gen` carries it.
    * `curve.rs:47-54` the module doc ("Seven policies" → eleven, with the new definitions).
    * `config.rs:202-204` the `--exit-margin` help text ("(flow, ladder, trail, hold5, hold10)").
    * `main.rs:157` the banner `reach` line ("flip / flow / ladder / trail / hold5 / hold10").
    * `registry.rs:94` `BOT_HINTS_DEF` and `registry.rs:1370-1372` `QUICK_CHUNK_RULE` /
      `CHECKPOINTS` / `STOPS` — these describe the **ladder** specifically, so they change only
      if `best_exit` can now be `flowx`; add a `flowx`-shaped alternative string chosen by
      `best_exit` in `ExitHints` (registry.rs:1374-1382).
    * `README.md` (the exits table and the state.json row layout, lines ~405, ~730, ~860-865)
      and `CLAUDE.md` (the "Affiliation and exits" bullet, ~line 65).

**Tests to add:** (a) `curve::tests` — the constant-product property: build an `Outcome` where
the market buys between our fill and our sell and assert `vs_live * vt_live` equals `k_prod[k]`
to within one unit, and that the old formula would have differed by more than 1e-6 SOL;
(b) `curve::tests` — one golden row per new policy, hand-computed from `study_v3.py` on a real
recorded trigger, asserted to 1e-9 (this is the cross-language check that the Rust and Python
simulators agree); (c) `score::tests` — `exit_advice` with three version-7 rows and three
version-8 rows: `exit_means.flowx` is computed over the three v8 rows only, and `best_exit`
cannot be `flowx` until `EXIT_MIN_ROWS` v8 rows exist; (d) `score::tests` — an `ExtRow` of 17
elements round-trips into an `Ext` with `policy_gen = 1` and the four policies equal to the flip;
(e) the header assertions at report.rs:1524 and registry.rs:2493 extended.

**Migration:** forces the checkpoint bump — item 7.

**Memory:** see item 3.

---

## 3. Age, context dimensions, size-aware edges, and the byte budget

### 3.1 What goes on the outcome and what does not

The study's lane-W dimensions that a live score needs (`STATUS.md`: age is "the dimension that
was missing" — hot x >= 2 SOL is `+0.029 / 47%` at age 0 against `+0.124 / 63%` at age >= 1):

| Field | Type | Where it comes from |
|---|---|---|
| `age` | `u16` (`u16::MAX` = unknown) | `trigger.slot - m.create.slot`, saturating; `m.create` is `Option` (engine.rs:169-181) |
| `last_trade_gap` | `u16` (`u16::MAX` = none) | `pre_features` (§1.4) |
| `pre_uniq_5` | `u16` | `pre_features` |
| `pre_uniq_20` | `u16` | `pre_features` |

Added to **`WalletOutcome`** (score.rs:208-253), set in `record_wallet` (engine.rs:751-801),
which gains two parameters (`pre: &PreFeatures`) alongside the `uniq_before` it already takes.
The quiet flag itself needs no field: the study's main definition is
`pre_uniq_same + pre_uniq_prev == 0`, which is exactly the existing `uniq_before` (score.rs:236).

`age_bucket` (`0` / `1-300` / `>300` / `unknown`) is **derived at score time**, not stored — the
bucket edges are a policy choice and must be changeable without a checkpoint bump. Put
`pub fn age_bucket(age: u16) -> AgeBucket` in `score.rs` next to `landing_position` (2189) and
add four grouped figures to the wallet score (`edge_age0`, `edge_age_ge1`, `n_age0`, `n_age_ge1`)
computed in the same pass as `exit_advice`, plus an `age_ge1` gate in the listing rule so an
age-0-only wallet is not listed on lane-C economics.

**`CreatorOutcome`** (score.rs:428-476) gains, inside its 6 spare bytes:
`others_ahead: u8` (non-affiliated buys of the create slot ahead of the reachable fill),
`n_buys0: u8` (buys behind the lead in the create slot), `side_same_tx: u8`,
`dev_bucket: u8` (SPEC `[A4g]`: `0` = no dev buy at all, `dust` < 0.001, `<0.5`, `0.5-2`,
`2-10`, `>=10`). The `0` / `dust` split matters once item 4 lands.

### 3.2 The size dimension does **not** go on the outcome

`COPY_SOL = 1.0` is hard-wired (curve.rs:66) and used at engine.rs:82, 752, 756, 816, 824, 826.
Every `simulate_*` already takes `copy_sol`. Storing three sizes x ten policies per outcome would
add 120 bytes to every row — a 88% blow-up. Instead:

* Add `--copy-sol <f64>` (default `1.0`, validated `0.01..=IMPACT_CAP_SOL_MAX`), carried on
  `EngineParams` (engine.rs:112-129) as a plain `f64` — it stays `Copy`. Replace the six
  `COPY_SOL` uses with `p.copy_sol`; keep the constant as the default. `config.rs:64-66`
  `IMPACT_CAP_SOL` becomes "the configured `--copy-sol`", and `registry.rs:695` / `711`
  (`size_hint_sol`) read it from `ScoreParams`, which gains one `f64` (still `Copy`).
* The **size sweep lives only in the recorder rows** (`--record-sizes 1,2,3`, §1.7). That is
  exactly what `study_v3.py` and `exit_variants.py` consume, and it costs zero persistent bytes.

### 3.3 Byte cost per outcome, against the documented budget

Current layouts (asserted at score.rs:2751-2758), with the field sums that produce them:

| Struct | Field bytes | `size_of` | Slack |
|---|---|---|---|
| `Ext` | 6 (u8) + 20 (5 f32) + 1 (bool) + 4 (`Option<u16>`) + 1 (u8) + 8 (`Option<f32>`) + 2 (`Option<u8>`) + 4 (`Option<u16>`) = **46** | **48** | 2 |
| `WalletOutcome` | 16 (2 u64) + 56 (14 f32) + 8 (4 u16) + 3 (3 u8) + 2 (2 bool) + 48 (`Ext`) = **133** | **136** | 3 |
| `CreatorOutcome` | 16 + 56 (14 f32) + 24 (`[f32;6]`) + 6 (3 u16) + 3 (3 u8) + 1 (bool) + 48 = **154** | **160** | 6 |
| rows at the caps | 3,000,000 x 136 + 1,000,000 x 160 | **568,000,000** | — |

After items 2 and 3 (four `f32` policies + one `u8` `policy_gen` in `Ext`; four `u16` on
`WalletOutcome`; four `u8` on `CreatorOutcome`):

| Struct | Field bytes | `size_of` | Delta |
|---|---|---|---|
| `Ext` | 46 + 16 + 1 = **63** | **64** | **+16** |
| `WalletOutcome` | 133 − 48 + 64 + 8 = **157** | **160** | **+24** |
| `CreatorOutcome` | 154 − 48 + 64 + 4 = **174** | **176** | **+16** |

At the current caps that is 3,000,000 x 160 + 1,000,000 x 176 = **656,000,000** bytes,
**+88 MB (+15.5%)** over the documented 568 MB.

Two ways to land it; **take option A**:

* **Option A (recommended): hold the budget constant.** Set
  `MAX_WALLET_OUTCOMES_TOTAL = 2_450_000` (config.rs:58), leave
  `MAX_CREATOR_OUTCOMES_TOTAL = 1_000_000`. Then
  `2_450_000 x 160 + 1_000_000 x 176 = 392,000,000 + 176,000,000 = 568,000,000` — the assertion
  literal at score.rs:2758 does not change at all, only the two `size_of` literals at 2753-2755
  (48 → 64, 136 → 160, 160 → 176). Cost: an 18% shorter wallet-outcome tail before eviction bites,
  which at `MAX_OUTCOMES = 50` per entry (config.rs:51) means the global cap starts evicting at
  49,000 fully-loaded wallets instead of 60,000. The `Book` eviction (score.rs:1583-1730) and the
  registry protection shield are untouched, so nothing about the accumulator caps changes
  structurally.
* **Option B: accept +88 MB.** Bump `assert_eq!(rows, 656_000_000)` and rewrite the budget
  comment. Only if the host has the headroom.

Either way, **the comment at config.rs:51-57 is already wrong today** — it says "88 B and 112 B
each" and "roughly 264 MB + 112 MB", which describe the pre-`Ext` layout; the real figures are
136 B / 160 B and 408 MB + 160 MB. Fix that comment in the same commit, and the
`--checkpoint-interval` note at config.rs:146-152 ("about 140 (wallet) to 190 (creator) bytes
… roughly 660 MB"), which grows by the four extra JSON array elements per row (~28 bytes of
text, +4% on `state.json`).

`push_capped` (score.rs:1572-1580) and `MAX_OUTCOMES` are unaffected — the caps are counts, not
bytes, and `Book.max_retained` (score.rs:1588, set by `Book::named` at 1602) is fed from `EngineParams::max_wallet_outcomes`
(engine.rs:124-125) which reads the config constants, so option A propagates with no other edit.

**Tests to add:** the existing `outcome_sizes_match_the_documented_budget` (score.rs:2749-2759)
is the acceptance test — update its five literals and it either passes or tells you the real
layout. Add a second assertion that `MAX_WALLET_OUTCOMES_TOTAL * size_of::<WalletOutcome>() +
MAX_CREATOR_OUTCOMES_TOTAL * size_of::<CreatorOutcome>() <= 600_000_000` so a future field
cannot quietly blow the budget.

---

## 4. Creator triggers without a dev-buy gate

**The problem.** `Engine::evaluate` (engine.rs:696-745) resolves a `Pending` through
`m.find(pt.key)` (engine.rs:711, `MintState::find` at 236-238), i.e. it needs a real `Trade` in
the mint log. The dev trigger is scheduled in `on_trade`'s dev branch (engine.rs:609-622), gated
by `sol >= p.min_dev_buy_sol` (617). A launch with **no dev buy at all** never enters `on_trade`,
so there is nothing to hang a `Pending` on. The study's lane C has no such gate: its lead is
"W's first buy in the create slot when it exists (any size, including tiny); otherwise the
create itself" (SPEC §1). Over the study's valid population **7.1% of launches have no dev buy at all** (326 of 4,614; `run_meta.json:totals.creates_valid_rows` 4,614 against `creates_dev_buy` 4,288, and `study_v3.json:lane_C.dev_bucket_counts.0` = 326, `class_features.all.has_dev_buy` = 0.9293).

**The fix: a synthetic create trade.**

1. `Trade` (curve.rs:105-133) gains `pub synthetic: bool`. It lands in existing padding — add a
   `size_of::<Trade>()` assertion in `curve::tests` in the same commit so a future field is
   caught.
2. `Engine::on_create` (engine.rs:524-539) takes `txi: u32, intra: u16` (available at the call
   site, engine.rs:**486-493**, with the `on_create` arm at **490**) and, when the mint is not skipped, pushes

   ```rust
   let t = Trade {
       slot, txi, intra, is_buy: true, user: c.creator, sol: 0, tokens: 0,
       vs: c.virtual_sol_reserves, vt: c.virtual_token_reserves, rs: 0,
       route: c.route, ts: c.timestamp, payer: c.payer, pre_lamports: None,
       fresh: false, captive: false, synthetic: true,
   };
   m.push(t);
   ```

   `CreateEvent` carries `virtual_sol_reserves` / `virtual_token_reserves` / `route` /
   `timestamp` / `payer` (decode.rs:186-207), so the fill state at position 0 is the launch's
   own initial reserves — exactly the study's lane-C position 0. `rs = 0` at a create.
3. **Scheduling.** With `--dev-trigger-no-buy` on, `on_create` schedules
   `Pending { mint, kind: Dev, key: (slot, txi, intra) }` at
   `due = slot + p.max_span() + 1`, bumps `m.pending` and `stats.triggers_dev`, exactly as
   engine.rs:628-643 does.
4. **Not two triggers per launch.** When the dev buy then arrives, `on_trade`'s dev branch
   (609-622) records `dev_buy_key` as today but **does not schedule a second pending** while the
   flag is on. Instead `evaluate` resolves the key late:

   ```rust
   // engine.rs, inside evaluate(), replacing the `m.find(pt.key)` argument at 711
   let key = match pt.kind {
       TriggerKind::Dev => m.create.as_ref().and_then(|c| c.dev_buy_key).unwrap_or(pt.key),
       TriggerKind::Wallet => pt.key,
   };
   ```

   which reproduces SPEC §1's lead rule exactly: the dev buy when it exists, the create
   otherwise. `CreateInfo.dev_buy_key` is already recorded (engine.rs:178-180, set at 615).
   With the flag **off**, `dev_buy_key` is `Some` exactly when the old path scheduled, so the
   expression is a no-op and behaviour is byte-identical to today.
5. **Every consumer of the trade log must skip the synthetic entry.** Grep for
   `trades.iter()`:
   * `curve::uniq_before` (curve.rs:405-417) and the new `pre_features` (§1.4) — a synthetic
     create would otherwise count as a distinct buyer in slot `s - 1` for a wallet trigger in
     the slot after a launch.
   * `Engine::buyer_past` (engine.rs:663-672, the `self.mints.values().any(...)` at 670) — the
     synthetic trade is the creator's and `create_slot_buy` (645-661) already excludes the
     creator, so it cannot match today, but add `&& !t.synthetic` so a later refactor cannot
     break the `fresh` rule.
   * `Outcome::build` (curve.rs:434-670) — the synthetic entry always carries the earliest key
     in its slot, so it is never in the `after` iterator of a later trigger on the same mint;
     no change needed, but assert it in the test.
   * `Engine::prune` / `MintState::trim` (engine.rs:875-894, 227-235) — no change; the trigger
     evaluates at `create_slot + max(H, RUG) + 1 = +31` while `retain_slots` is 40.
6. `record_creator` (engine.rs:815-874) already falls back to the trigger's own `sol` and
   `tokens` when `dev` is `None` (engine.rs:829-833); with a synthetic trigger those are 0, so
   `dev_buy_sol = 0` and `rugged` is `false` (guarded by `dev.dev_buy_tokens > 0` at 833) —
   correct: a launch with no dev buy cannot rug its own dev bag. Record `dev_bucket = "0"`
   (§3.1) so the two populations never mix in a table.
7. `--dev-trigger-no-buy` (default **off**) in `config.rs` next to `--min-dev-buy-sol` (180),
   documented as "record every launch as a creator trigger, including launches with no dev buy;
   `--min-dev-buy-sol` then applies only to launches that have one".

**Files:** `curve.rs` (`Trade`), `engine.rs` (`on_create` signature and body, `apply` call site
497-500, `on_trade` dev branch, `evaluate` key resolution, `buyer_past`), `config.rs` (flag +
help), `README.md`, `CLAUDE.md`.

**Tests to add:** (a) `engine::tests` — a create with no dev buy yields exactly one `Dev`
outcome whose `reach_pos` fill is the launch's initial reserves and whose `dev_buy_sol` is 0;
(b) a create **with** a dev buy still yields exactly one, keyed at the dev buy (assert
`stats.triggers_dev == 1` and `evaluated_dev == 1`); (c) with the flag off, the whole scenario
engine's checkpoint is byte-identical to today's — this is the regression guard;
(d) `uniq_before` and `pre_features` return the same numbers with and without the synthetic
trade present.

**Migration:** none (the synthetic trade is per-mint transient state, which `Engine::restore`
starts empty by design, engine.rs:910-921).

**Memory and volume:** one extra `Trade` per tracked mint (already one `MintState` per create).
The real cost is trigger volume, and it is smaller than the earlier draft claimed. Do not mix
`create_records` (every create record in a window, mayhem, trade-less and decoder-broken included)
with `creates_dev_buy` (valid lane-C rows that had a dev buy) — those are different denominators.
On the comparable population: `--min-dev-buy-sol 0.3` admits **2,708** launches
(`study_v3.json:lane_C.position_decomposition["dev buy >= 0.3"]`); lifting the gate to 0.0 **and**
adding the 326 launches with no dev buy at all takes lane C to **4,614** rows — a **1.70x**
increase, not two to three times. Of the 1,906 launches the 0.3 gate excludes today, 326 have no
dev buy and **1,580** have one below 0.3 (the 549-row `dust` bucket plus the part of the `<0.5`
bucket under 0.3). So `stats.triggers_dev` grows by about 70%, and `MAX_CREATOR_OUTCOMES_TOTAL`
(1,000,000, config.rs:59) sees ~1.7x the creator-outcome inflow rather than 2-3x — real pressure
on the creators `Book` eviction, but a headroom question, not a re-sizing one. Flag default off
until a replay confirms the 1.7x on live volume — see the risk register.

---

## 5. The fill-time-only detector (SPEC `[A3]`)

`classify` (curve.rs:**256-311**) currently applies the sells-with-lead rule at **302-307**, which
reads up to `rug_window = 30` slots *after* the fill. A live engine cannot know that at fill
time, so it must not place the fill or build the exclusion set.

1. `AffiliationParams` (curve.rs:185-195) gains `pub use_sell_rule: bool` (stays `Copy`).
   `EngineParams::affiliation` (engine.rs:151-163) sets it `false`.
   `AffiliationParams::floor_only` (curve.rs:196-206, `#[cfg(test)]`) sets it `false` too.
2. `classify` gates **302-307** on `params.use_sell_rule` (gating 308-311 would gate the `verdicts.push`, the loop close and the return). `counts.sell` keeps being incremented
   only when the rule is on, so `aff_sell` in `INDEX_DEF` (score.rs:88) and `AFFILIATION_DEF`
   (score.rs:85) must be re-described as a hindsight figure.
3. `Outcome::build` (curve.rs:583) calls `classify` **twice**: once with `use_sell_rule: false`
   → drives `flagged` (586-598), `reach_pos` (601), `affiliated_n` (600), `excluded` (602-609)
   and every `_reach` figure; once with `use_sell_rule: true` → two new `Outcome` fields
   `pub affiliated_n_hind: u8` and `pub last_aff_hind: u8`, plus
   `detail.verdicts_hind` for the recorder (`side_n_hind`, `last_aff_hind` in the row schema).
   Cost: one extra pass over at most 8 candidates. Negligible.
4. **The run flag must stop at the 8 candidates.** The promotion loop at curve.rs:594-598 is
   `if i < run_n || i < params.floor { *f = true; }`, and `run_n` is counted over *every* slot-0
   buy (the `in_run` accumulation at 512-518 has no `MAX_CANDIDATES` limit), so a 30-buy
   contiguous run marks 30 buys affiliated while the detector only ever saw 8. SPEC `[A3]` and
   `study_v3.py::detector` (624-646) cap it. Fix: promote with `run_n.min(MAX_CANDIDATES)`;
   keep `o.run_n` as the full count (it is a reported figure) and say so in `REACH_DEF`
   (score.rs:83), which currently claims `reach_pos = max(last affiliated ordinal, run_n, floor) + 1`.
5. **Per-wallet exclusion is already correct** — verified: `excluded` (curve.rs:602-609) collects
   the *pubkeys* of the flagged buyers, and `is_excluded` is applied to every slot-0 trade
   (curve.rs:636) and every later trade (curve.rs:645) by wallet, not by ordinal. No change; add
   a unit test that pins it so a refactor cannot regress it.

**Files:** `curve.rs` (`AffiliationParams`, `classify`, `build`, `Outcome`), `engine.rs`
(`affiliation`), `score.rs` (`REACH_DEF` 83, `AFFILIATION_DEF` 85, `INDEX_DEF` 88),
`README.md`, `CLAUDE.md`, `main.rs:157` banner.

**Tests to add:** (a) a candidate that only sells with the lead is **not** flagged at fill time
but **is** counted in `affiliated_n_hind`; (b) a 12-buy contiguous run marks 8 affiliated, not
12, and `reach_pos == 9`; (c) two buys by the same wallet, one flagged, one not: **both** of that
wallet's later trades are excluded from `cum_reach`; (d) the recorded row's `side_n` and
`side_n_hind` differ on a real recorded trigger and both match `study_v3.py`.

**Migration:** none structurally, but this **changes `reach_pos` and every `_reach` figure** on
new rows. Combined with §2.1 it is a ranking-visible change; ship the two together.

**Memory:** none (one extra `Vec<bool>` of ≤8 per trigger, transient).

---

## 6. `--exclude-wallet`

**The flag.** `config.rs`, next to `--max-wallets` (262):

```rust
/// Never trigger on, score, list or follow this wallet or creator (repeatable).
#[arg(long, value_name = "PUBKEY")]
pub exclude_wallet: Vec<String>,
/// The same, one base58 key per line; `#` starts a comment. Re-read only at start.
#[arg(long, value_name = "PATH")]
pub exclude_wallet_file: Option<PathBuf>,
/// Additionally drop any excluded key's accumulator and registry entry at start (destructive).
#[arg(long)]
pub exclude_wallet_purge: bool,
```

**The non-`Copy` problem.** Both parameter carriers are `Copy`:
`EngineParams` (engine.rs:112-129, `#[derive(Clone, Copy, Debug)]`) and `ScoreParams`
(score.rs:2141-2156, `#[derive(Clone, Copy, Debug)]`). A `HashSet<Pubkey>` cannot live in either
without removing `Copy`, which would ripple through `EngineParams::from_cli` (engine.rs:131),
`ScoreParams::from_cli` (score.rs:2171), `ScoreParams::new` (2160), `engine::tests::params()`
(968) and every `let p = self.params;` (engine.rs:563, 697).

**Do not remove `Copy`.** The set lives on `Engine` itself, which is behind a `Mutex` and is not
`Copy`:

```rust
// engine.rs, in `struct Engine` (399-426)
excluded: std::collections::HashSet<Pubkey>,
// and
pub fn set_excluded(&mut self, keys: HashSet<Pubkey>) { self.excluded = keys; }
pub fn excluded(&self) -> &HashSet<Pubkey> { &self.excluded }
pub fn is_excluded(&self, k: &Pubkey) -> bool { !self.excluded.is_empty() && self.excluded.contains(k) }
```

Initialised `HashSet::new()` in `Engine::new` (429-448); installed from `main.rs` immediately
after line 408 (`let mut engine = Engine::new(...)`) and **before** `resume_checkpoint`
(main.rs:410), so the purge path can act on the loaded books. Parsing lives in `main.rs`
(`fn load_excluded(cli: &Cli) -> Result<HashSet<Pubkey>>`), because `config.rs` does not import
`decode::Pubkey`; a malformed key is a startup error naming the offending flag or file line.
`Cli::validate` (config.rs:307-344) checks only that `--exclude-wallet-file` exists.

**Every enforcement point** (all of them, in evaluation order):

1. **`on_trade` wallet branch, engine.rs:623-627** — `if self.is_excluded(&trade.user) { return; }`
   before the `schedule = Some((TriggerKind::Wallet, ...))`. Cheapest and most important: no
   trigger, no counter, no pending, no `Outcome`. Note the borrow: `m` is a `&mut` borrow of
   `self.mints` at 583, so read the set into a local `bool` before the `entry()` call, or hold
   the check just after `let sol = trade.sol_f();` (line 604) using a pre-computed flag.
2. **`on_trade` dev branch, engine.rs:609-622** — the same for the creator (`trade.user ==
   m.creator`), so an excluded launcher never becomes a creator trigger.
3. **`on_create`, engine.rs:524-539** — with item 4's synthetic trigger, exclude
   `c.creator` before scheduling.
4. **`record_wallet`, engine.rs:751** and **`record_creator`, engine.rs:815** — early return
   plus a `stats.excluded_skipped` counter. Defence in depth for triggers already queued in
   `self.pending` when the process restarted with a longer exclusion list.
5. **`Engine::restore`, engine.rs:910-921** — with `--exclude-wallet-purge`, drop excluded keys
   from `cp.wallets`, `cp.creators` and `cp.rings` **before** `Book::load`, and log the counts.
   Without the flag the accumulators stay (frozen: no new outcomes reach them) and are simply
   never scored.
6. **`report::snapshot_and_update`, report.rs:287-319** (and the `build_snapshot` it calls at
   288) — skip excluded keys when scoring, so they leave `wallets_latest.*`,
   `creators_latest.*`, the terminal tables and the registry observations at 291-296.
7. **`registry::follow_list`, called at report.rs:300 and main.rs:415** — the enforcement that
   actually matters, because the follow list is what the trading bot reads. An excluded key can
   already be in `registry.json` from an earlier run, so it must be filtered here even when the
   accumulator is gone.
8. **`Engine::merge_registry` / `refresh_protection`, engine.rs:935-948** — an excluded key must
   not be re-seeded into the books from the registry (`registry.merge_into`), and must not
   consume an eviction-protection slot.

Signature changes: `registry::follow_list(iter, p)` → `follow_list(iter, p, excluded: &HashSet<Pubkey>)`
and `report::build_snapshot(eng, p)` reads `eng.excluded()` directly (it already has `&Engine`).
`ScoreParams` is untouched.

**Tests to add:** (a) an excluded wallet's 5 SOL buy schedules no pending and leaves
`stats.triggers_wallet` at 0; (b) a resumed checkpoint holding an excluded accumulator scores
nothing and produces no follow-list entry; (c) `--exclude-wallet-purge` drops it from all three
books and logs the count; (d) without the purge the accumulator survives a checkpoint round-trip
untouched; (e) a malformed base58 key is a startup error.

**Migration:** none — the set is configuration, never persisted. (Deliberate: a stale exclusion
baked into `state.json` would be invisible.)

**Memory:** one `HashSet<Pubkey>`; expected size tens of keys, ~40 bytes each.

---

## 7. The checkpoint bump, 7 → 8

Items 2 and 3 add fields to `Ext`, `WalletOutcome` and `CreatorOutcome`, all of which are
serialised positionally into `state.json`. Every file below must change in one commit.

| File | Line | Change |
|---|---|---|
| `engine.rs` | 382-394 | the version comment: append "version 7 lacked the v3 exit policies (`flowx`, `flowx_t1`, `harvest_a50`, `costfirst_a50`) and the policy generation, and the lane-W context columns (`age`, `last_trade_gap`, `pre_uniq_5`, `pre_uniq_20`) / the creator context columns" |
| `engine.rs` | **395** | `CHECKPOINT_VERSION: u32 = 8` |
| `engine.rs` | 397 | `MIN_CHECKPOINT_VERSION` stays **3** (every step is additive) |
| `engine.rs` | 1636-1637 | `checkpoint_head(..).version == 8`, `CHECKPOINT_VERSION == 8` |
| `score.rs` | 91-98 | `Ext` doc: the nested array is now 22 elements; list them |
| `score.rs` | 99-127 | `Ext`: `+4 f32`, `+policy_gen: u8` |
| `score.rs` | 130-152 | `Ext::defaults`: new policies = `flip`, `policy_gen = 0` |
| `score.rs` | 154-156 | `ExtRow`: 22 elements, **hand-written tolerant `Deserialize`** (see §2.4 item 4) |
| `score.rs` | 158-206 | both `From` impls |
| `score.rs` | 208-253 | `WalletOutcome` doc + 4 `u16` fields |
| `score.rs` | 268-306 | `WalletRow`: 26 → 30 elements, `From<WalletOutcome>` |
| `score.rs` | 365-426 | `WalletRow` visitor: `expecting` becomes "16, 25, 26 or 30 elements"; add a `context_cols(&mut seq, defaults)` helper mirroring `reach_cols` (score.rs:343); call `fix_ext(&mut ext, r.7)` after `ext_block` |
| `score.rs` | 428-478 | `CreatorOutcome` doc + 4 `u8`; `CreatorRow` 25 → 29 elements |
| `score.rs` | ~520-600 | `CreatorRow` visitor: same treatment |
| `score.rs` | 2749-2759 | the five size literals (§3.3) |
| `config.rs` | 51-59 | the (already stale) budget comment; `MAX_WALLET_OUTCOMES_TOTAL` 3,000,000 → 2,450,000 |
| `config.rs` | 146-152 | the `--checkpoint-interval` size note |
| `import.rs` | 57-86 | `Migration` gains `pub v8_policies_defaulted: usize` and `pub v8_context_defaulted: usize` |
| `import.rs` | 88-127 | `describe`: a `if self.from < 8 { … }` clause naming what was defaulted |
| `import.rs` | **139-201** | the new arm, modelled on the `< 6` arm at 167-180 |
| `import.rs` | ~770-810 | the version-5 and version-6 tests: `"…version 5 to 7:"` → `"to 8"`, `Ext::defaults` assertions |
| `report.rs` | checkpoint tests (12 in the file) | any that pin the version string or the row arity |
| `pipeline.rs` | 388 | `load_checkpoint(...).is_ok()` still passes (no change expected; verify) |
| `README.md` | ~405, ~730, ~860-865 | version 7 → 8 and the row-layout listing |
| `CLAUDE.md` | ~65, ~72 | the exits bullet and the state.json bullet |

**The migration arm** (`import.rs`, after the `if cp.version < 7 { move_rings(...) }` at ~198):

```rust
if cp.version < 8 {
    for (_, acc) in &mut cp.wallets {
        for o in &mut acc.outcomes { m.v8_policies_defaulted += 1; m.v8_context_defaulted += 1; }
    }
    for (_, acc) in &mut cp.creators {
        for o in &mut acc.outcomes { m.v8_policies_defaulted += 1; m.v8_context_defaulted += 1; }
    }
}
```

Like the `< 6` arm, the *values* are already correct by the time `migrate` runs — the tolerant
row deserialisers did the defaulting. The arm only counts, so the log line tells an operator what
happened. The important part is not this arm; it is that **the deserialisers default correctly**:

* `Ext`: the four policies default to `f32::NAN`, then `fix_ext(&mut ext, flip)` rewrites them to
  the row's `t1_reach` and leaves `policy_gen` at 1 (a version-7 row *did* carry live values for
  the six older policies, so `exits_valid` must stay true and the older means must keep those
  rows). `policy_gen = 0` only for rows whose whole `ext` element was absent, i.e. version 5 and
  earlier, matching today's `Ext::defaults(flip)` with `exits_valid = false`.
* `WalletRow`: `age = u16::MAX` (unknown), `last_trade_gap = u16::MAX` (none),
  `pre_uniq_5 = pre_uniq_20 = 0`. **Zero is not "unknown" for the uniq counts**, so the score
  must gate on `policy_gen >= 2` before using them, exactly as for the policies — reuse the same
  bit rather than inventing a second one.
* `CreatorRow`: the four `u8` default to 0, gated the same way.

**Forward compatibility.** A version-8 file cannot be read by a version-7 binary (the loader at
report.rs:1002 refuses a higher version). That is existing behaviour and the reason `state.json.bak`
exists (`--fresh`, config.rs:224); say so in the release note.

**Tests to add:** `a_version_7_file_gains_the_v3_policies` in `import::tests` — hand-write a
version-7 `state.json` with a 26-element wallet row whose 26th element is a 17-element ext array,
migrate, and assert: `policy_gen == 1`, `flowx == t1_reach`, `exits_valid` still true,
`age == u16::MAX`, `exit_advice` reports `exit_means.ladder` from that row but
`exit_means.flowx` over zero rows, and `migrate` returns `None` on a second call.

---

## 8. Sequenced plan

Five releases. Each is independently shippable, each has one acceptance test that fails loudly
if the item is wrong, and the recorder ships first so that every later item can be checked
against real recorded rows rather than against an argument.

### Stage A — measure (no format change, no bump)

**A1. Item 1, the recorder.** Files: `recorder.rs` (new), `curve.rs`, `engine.rs`, `config.rs`,
`main.rs`, `pipeline.rs`, `metrics.rs`.
*Acceptance:* with `--record-triggers` unset, `cargo test --jobs 2` green and the scenario
engine's `state.json` byte-identical to the previous build's. With it set, run for an hour, then
`cp triggers_*.jsonl.gz scratch/rows_v3.jsonl.gz && python3 docs/study_v3/study_v3.py scratch
--tables-only` builds every table with no `KeyError` and `exit_variants.py scratch` runs clean.
*Verifiable against the rows:* by construction.

**A2. Items 5 and 2.1 — the detector and the pricing fix.** Files: `curve.rs`, `engine.rs`,
`score.rs` (definition strings), docs.
*Acceptance:* the constant-product unit test; and the cross-language check — for 200 recorded
rows, the engine's `t1_reach` / `flow_reach` equal `study_v3.py`'s `sim["1"]["<reach_pos>"]`
["flip"] / ["flow"] to 1e-9. This is only possible because A1 shipped first.
*Verifiable against the rows:* fully. `side_n` vs `side_n_hind` on the same rows shows exactly
how much the sell rule was moving the fill.
*Warning:* every stored edge shifts. Do not ship A2 in the same restart as B1 if you want to
attribute a ranking change to one of them.

### Stage B — the new figures (one bump)

**B1. Items 2.2-2.4, 3 and 7.** Files: `curve.rs`, `score.rs`, `engine.rs`, `config.rs`,
`report.rs`, `registry.rs`, `import.rs`, docs.
*Acceptance:* `outcome_sizes_match_the_documented_budget` passes with the new literals and the
`rows` total is still `568_000_000`; `a_version_7_file_gains_the_v3_policies` passes;
`exit_means.flowx` is computed over version-8 rows only; the CSV header assertions
(report.rs:1524, registry.rs:2493) name the four new columns.
*Verifiable against the rows:* fully — the engine's `ext.flowx` for a trigger must equal
`study_v3.py`'s `sim["1"][pos]["flowx"]` for the same recorded row, and likewise for
`harvest_a50` and `costfirst_a50`. Run that diff over a recorded hour before shipping.

**B2. Item 6, `--exclude-wallet`.** Files: `config.rs`, `main.rs`, `engine.rs`, `report.rs`,
`registry.rs`. No format change; can ride in the B1 release or go separately.
*Acceptance:* the five unit tests of §6, and a manual check that an excluded key vanishes from
`follow_list.csv` within one report round.
*Verifiable against the rows:* no — it changes which rows exist.

### Stage C — opt-in behaviour changes

**C1. Item 4, creator triggers without a dev-buy gate** (`--dev-trigger-no-buy`, default off).
Files: `curve.rs`, `engine.rs`, `config.rs`, docs.
*Acceptance:* with the flag off, the scenario engine's checkpoint is byte-identical to B1's —
this is the whole point of the default; with it on, the four scenario tests of §4.
*Verifiable against the rows:* partly. The recorded lane-C rows for no-dev-buy launches can be
compared with `study_v3.py`'s lane C on the same slots, but the population is new, so this is a
new measurement, not a reproduction.

**C2. `--copy-sol` and `--record-sizes 1,2,3`** (§3.2). Files: `curve.rs` (the constant becomes a
default), `engine.rs` (six call sites: 82, 752, 756, 816, 824, 826), `config.rs`, `score.rs`
(`ScoreParams.copy_sol`), `registry.rs:695, 711`.
*Acceptance:* with `--copy-sol 1.0` every figure is unchanged; with `--record-sizes 1,2,3` the
recorded `sim` object has three size keys and `exit_variants.py` reproduces its size table.
*Verifiable against the rows:* fully.

### Summary of what can be checked against the recorded rows

| Item | Checkable against `rows_v3.jsonl.gz`-shaped output? |
|---|---|
| 1 recorder | yes, by construction (`study_v3.py --tables-only` is the test) |
| 2 exit policies | **yes** — per-row equality with `study_v3.py::simulate` to 1e-9 |
| 2.1 pricing fix | **yes** — same |
| 3 age / context | **yes** — the row carries `age`, `last_trade_gap`, `pre_uniq_*` |
| 3 size sweep | **yes** — `--record-sizes` vs `exit_variants.py` |
| 4 no-dev-buy creators | partly — new population, not a reproduction |
| 5 fill-time detector | **yes** — `side_n` vs `side_n_hind` on the same rows |
| 6 `--exclude-wallet` | no — changes which rows exist |
| 7 checkpoint bump | no — file format, covered by unit tests |

---

## 9. Risk register — what not to do on a live scorer

| Risk | Item | Why | What to do instead |
|---|---|---|---|
| **`--pre-window-slots > 40`** | 1 | `Cli::retain_slots()` (config.rs:345) drives `MintState::trim` for every tracked mint. Going 40 → 102 grows the per-mint trade log ~2.5x across thousands of live mints. This is the single change that can OOM the process. | Leave at 40; write `pre_uniq_100` as `null`. Raise it only on a replay or a deliberately low-load window, with the resident-set watched. |
| **`--dev-trigger-no-buy` on** | 3 | Creator triggers rise **1.70x** (2,708 launches under `--min-dev-buy-sol 0.3` against 4,614 with the gate lifted and the 326 no-dev-buy launches added; 7.1% of valid launches have no dev buy at all), pressuring `MAX_CREATOR_OUTCOMES_TOTAL` (config.rs:59) and the creators `Book` eviction. | Default off. Turn it on only alongside a raised `--max-creators` and after watching `stats.evaluated_dev` on a replay. |
| **`--exclude-wallet-purge`** | 6 | Irreversibly drops accumulators and registry history for the named keys. | Default off. Exclusion without the purge already stops every trigger, score and follow-list entry; purge only when the history is known to be garbage. |
| **Shipping A2 and B1 in one restart** | 2, 5 | Both change every stored edge. Combined, a ranking change cannot be attributed. | Separate restarts, at least a recency half-life apart (`RECENCY_HALF_LIFE_SLOTS = 216_000`, config.rs:49, = 24 h). |
| **The mixed-arithmetic window** | 2.1, 5 | After A2 the accumulators hold up to `MAX_OUTCOMES = 50` rows per entry computed under the old pricing, mixed with new ones, for up to a half-life. `best_exit` and `edge_reach` are then averages of two arithmetics. | Either start `--fresh` (accepting the loss of history), or accept a 24 h window and say so in the log line at startup. Do **not** try to migrate the old rows — the inputs they were computed from are gone. |
| **Running `sim` in the engine** | 1 | 408 simulations per lane-C trigger under the engine mutex (`pipeline.rs:80-88` holds it for the whole `apply`). | `--record-sim writer` (the default). Never add a `--record-sim engine` mode. |
| **A derived `Deserialize` on the new `ExtRow`** | 7 | Silently refuses every existing `state.json`; the process starts with empty books and the operator sees only "resumed 0 wallets". | The hand-written visitor of §2.4 item 4, plus the version-7 migration test. |
| **Option B on the byte budget** | 3 | +88 MB of resident outcome rows with no cap change. | Option A: `MAX_WALLET_OUTCOMES_TOTAL = 2_450_000`, which holds the asserted 568,000,000 exactly. |
| **Recorder disk** | 1 | 5-15 MB/h gzipped, 55-165 MB/h raw if `gzip` is missing and the fallback path is taken. | `--record-keep 48` and a `warn` the first time the compressor fails; monitor the recorder's directory size in the status line. |
