# `pump_scorer` v4 — work order for P0, P2, P4, P3a, P3b

**Prepared 2026-09-11 against `~/pump_scorer` HEAD `c72c5d9` ("engine v3: study-parity exits…"),
tree clean.** Authorities: `docs/launchlab/SCORER_V4_PLAN.md` (the plan) and
`docs/launchlab/LAUNCHLAB_STONKFUN.md` sections 2 and 4 (the decoding reference and the
pre-confirmation contract); machine-readable layouts in `launchlab_program.json` / `routing.json`;
pump custom-pair fixes in `docs/custom_pairs/CUSTOM_PAIRS.md` section 5; the row schema in
`docs/study_v3/SPEC.md` section 4 and `study_v3.py`. Where this order departs from the plan, the
departure and its reason are listed in section 8.

Nothing in `src/` was edited to prepare this order. Fixtures were captured with HTTPS
`getTransaction` only (plus one `getMultipleAccounts` to confirm a migrated pool); no websocket was
opened; the live scorer in tmux `pump_scorer` was not touched.

## Rules that bind every implementer of this order

* Every cargo command takes `--jobs 2`, and only one runs at a time (3.7 GB WSL box). Use
  `cargo check --jobs 2`, `cargo clippy --all-targets --jobs 2 -- -D warnings`, `cargo test --jobs 2`
  (debug, default target dir). **Never** `cargo build --release` into `~/pump_scorer/target` (it
  replaces the live binary). Release builds only in the Rehearse phase, with
  `CARGO_TARGET_DIR=/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/v4build`.
* Never stop, signal, restart or attach to the live process; never write into `out/` or `logs/`;
  never move `out/state.json`. Checkpoint rehearsals run on a `cp` of it in the scratchpad.
* Never open a websocket to Helius while the live scorer holds its connection (extra handshakes were
  refused with HTTP 429).
* House style: match the crate's doc-comment density and naming; no `unwrap`/`expect`/panic on
  stream data; every measured constant cites its document and section in a comment; every
  `definitions` string in a report states the rule in plain words.

## Words used below

* **Self-CPI event**: an Anchor program "emits" an event by calling itself with one account (its
  event authority) and data `e445a52e51cb9a1d` + 8-byte event discriminator + the event's bytes. It
  shows up in `meta.innerInstructions`.
* **Stack height**: how deep an instruction sits. 1 = a top-level instruction of the transaction,
  2 = called by a top-level one, 3 = called by a height-2 one. A self-CPI event always sits one level
  below the instruction that emitted it.
* **ALT / address lookup table**: a v0 transaction can name accounts by index into an on-chain
  table instead of listing them. The RPC resolves them into `meta.loadedAddresses` (writable, then
  readonly), so the full key list is `static keys ++ loaded writable ++ loaded readonly`.
* **Subscription**: one `transactionSubscribe` filter on the websocket; each has its own id, which
  every notification carries in `params.subscription`.
* **Rows / books**: rows are the study recorder's JSONL lines (`--record-triggers`); books are the
  wallet and creator accumulators behind the rankings, registry and follow list.
* **ppm**: parts per million. LaunchLab fee rates are ppm (12500 ppm = 1.25% = 125 bps).

---

## 1. The corrected line map

Every line the plan cites for P0, P2, P3 and P4, re-read at `c72c5d9`. "✓" = the plan is right.

| plan cite | what it names | at `c72c5d9` |
|---|---|---|
| `decode.rs:44-48` | `WSOL` | ✓ 44-48 |
| `decode.rs:50` | `TRADE_PREFIX_LEN = 250` | ✓ 50 |
| `decode.rs:87-91` | `Pubkey::hash64` | 85-90 |
| `decode.rs:172-178` / `210-216` | `is_sol_quote` (trade / create) | 169-177 / 209-216 |
| `decode.rs:280-289` | `Envelope` / `Params` (must keep `params.subscription`) | `Envelope` 282-291, **`Params` 293-297** |
| `decode.rs:442-451` | `route_of` | ✓ 441-451 |
| `decode.rs:453-458` | `InnerIx` | 453-457 |
| `decode.rs:498-499` | `decode_events` before `attach_accounts` | **502-503** in `parse_message`, and **528-529** in `decode_rpc_result` (both must change) |
| `decode.rs:533` | `MAX_STATIC_KEYS` | **539** |
| `decode.rs:635-678` / `644-678` | `tx_prefix` | 641-676 |
| `decode.rs:679-709` | `attach_accounts` | 678-707 |
| `decode.rs:711-745` | `decode_events` | 709-759 (the discriminator dispatch is 735-756) |
| `decode.rs:820-822` | `decode_trade` length gate | 822-825 |
| `decode.rs:859-890` | `decode_trade_tail` | 858-889 |
| `decode.rs:892-923` | `decode_create` | 891-922 |
| `decode.rs:925-932` | `decode_complete` | 924-933 |
| `ws.rs:50-53` | `Frame::Gap` | 47-54 |
| `ws.rs:180-205` | rejection handling (`MAX_REJECTIONS_AFTER_SUBSCRIBED`) | the branch is 193-209; the constant itself is **`config.rs:45`** |
| `ws.rs:300-320` | `await_ack` | **313-355** |
| `ws.rs:415-425` | "`Frame::Gap` becomes per-subscription" | **wrong: 415-425 is inside `tests::endpoint_and_request`**. The gap logic is `mark_gap` 358-362 and `forward` 366-393 |
| `config.rs:21` | `CREDITS_PER_MB` | ✓ 21 |
| `config.rs:51` | `MAX_OUTCOMES` | ✓ 51 |
| `config.rs:59-68` | outcome caps and their comment | comment 52-67, constants **68-69** |
| `config.rs:71` / `80` / `126` | `HISTORY_DAYS` / `IMPACT_CAP_SOL` / `MAX_SIZE_SOL` | ✓ |
| `config.rs:155` | `RECORD_SCHEMA_VERSION = 3` | ✓ 155 (pinned by `config::tests` at 835) |
| `config.rs:241` / `244` | `--credit-budget` / `--min-samples` | 240-242 / 243-245 |
| `engine.rs:313-315` | `MintState::completed` / `complete_slot` | 313-316 |
| `engine.rs:319` | `MintState::skip` | 319-320 |
| `engine.rs:435-…` | `EngineStats::add` | **448**; `stats_add_covers_every_field` is **`import.rs:1507`**, not in engine.rs |
| the `mints` map | `Engine::mints` | 554 |
| `engine.rs:763-789` | create skip + synthetic create trade | 763-765 and 766-790 |
| `engine.rs:818-821` / `820-826` / `824-826` | mayhem retro-skip / quote skip | 817-822 / 817-827 / 824-826 |
| `engine.rs:847-855` | `Trade` built from `TradeEvent` | ✓ 847-855 (whole literal 841-859) |
| `engine.rs:919-929` | the `vetoed_dust` retraction | 918-930 |
| `engine.rs:1103-1104` | `record_wallet` / `record_creator` | ✓ |
| — | `CHECKPOINT_VERSION = 8` | `engine.rs:548` (pinned at 2126) |
| `curve.rs:177-179` / `184` / `188` / `234-241` | `Trade.vs/vt/rs`, `ts`, `pre_lamports`, `buy_tokens` | ✓ |
| `recorder.rs:80` / `81` | `SIZE_EDGES` / `DEV_BUCKETS` | 79 / 80 |
| `recorder.rs:289-293` | `RecorderRow::admissible` | ✓ |
| `recorder.rs:707-710` | `sol6` | ✓ |
| `recorder.rs:820-833` | the flow-vector keys | ✓ |
| `recorder.rs:955-962` | the `positions` object | 952-964 |
| — | pinned row key lists `LANE_C_KEYS` (64) / `LANE_W_KEYS` (65) | `recorder.rs:1317` / `1322` |
| `score.rs:360` | `WalletOutcome.ext.policy_gen` | the field is `Ext::policy_gen` at **164**; 360 is the `From<ExtRow>` conversion |
| `score.rs:365-374` | `WalletRow` "33 elements" | `WalletOutcome` doc 365-376, struct 377; **`WalletRow` 464, 34 elements** |
| `score.rs:620-660` | wallet row deserialiser | **607-681** (accepts 16, 25, 26 or **34**) |
| `score.rs:705-720` | `CreatorRow` | `CreatorOutcome` doc 705-718; **`CreatorRow` 775, 33 elements** |
| `score.rs:870-905` | creator row deserialiser | **868-938** (accepts 14, 15, 24, 25 or 33) |
| `score.rs:3304` | `live_rows(os, &w, 2)` | **3306** (wallets), 3453 (creators) |
| — | `outcome_sizes_match_the_documented_budget` | `score.rs:3609` |
| `route.rs:100-140` | `RouteHist` | struct 105-114, impls to ~140 |
| `study_v3.py:1029-1031` | `compact_rows` `base` dict | ✓ (function 1013-1045; the copy in `~/pump_scorer/docs/study_v3/` is identical to `hft_system_decoded/docs/study_v3/`) |

## 2. Plan items judged wrong or incomplete, with evidence

Each is corrected in the group specifications below.

* **E1 — D10's "one unit too high" is not `curve.rs:234-241`.** The crate's
  `buy_tokens = vt − floor(vs·vt/(vs+s)) − 1` reproduces the chain's `amount_out` **exactly** on all
  five unclamped `buy_exact_in` fixtures (2WoZ, 4GFa, 3VD4, 47iy, xhjE: `crate_buy_tokens_form −
  amount_out = 0` in `tests/fixtures/launchlab/expected.json`). The form that is one unit high is the
  `k`-form *without* the `− 1` (`LAUNCHLAB_STONKFUN.md` §2.6 "Rounding matters"; `k_form −
  amount_out = 1` on the same five). Algebraically `floor(n·B/(Q+n)) = B − ceil(Q·B/(Q+n))`, so the
  crate's form differs from the program only when `(Q+n)` divides `Q·B` exactly (then it is one unit
  *low*). A per-venue fill function is still required, for three other reasons: the fee is
  `ceil(amount·rate/1e6)` per pool rather than `int(s/1.0125)` (`curve.rs:228-231`), the
  exact-division case, and the terminal clamp (D10b).
* **E2 — D7's binding rule is wrong for routed legs.** "Bind the self-CPI in inner-group `i` to the
  top-level instruction at index `i`" holds only when the event sits at stack height 2. In six of the
  eleven LaunchLab trade fixtures the event is at height 3 and its emitting instruction is an
  **inner** LaunchLab instruction at height 2 inside a router's group (4GFa and 3VD4 Jupiter,
  468v GsaJ3, 512j Axiom, 47iy DDDDUigG, xhjE J7pour); the top-level instruction at the group's index
  is the router, whose account list is not LaunchLab's. Rule: the parent is the nearest earlier
  instruction in the same inner group whose stack height is one less than the event's; at height 2
  it is the top-level instruction at the group's `index`.
* **E3 — §6's row sizes.** A wallet row is **34** elements (`score.rs:464`, deserialiser message "16,
  25, 26 or 34", `score.rs:617`); a creator row is 33 (`score.rs:875`). The plan says 33 for both.
* **E4 — P3's acceptance `fee_rate_bps = 12500` mixes units.** 12500 is ppm (`LAUNCHLAB_STONKFUN.md`
  §2.6: "Rate denominator is 1_000_000"), i.e. 125 bps. The row field is named `fee_rate_ppm` here
  (section 8, deviation 5).
* **E5 — D19 "alert only if non-zero" would fire on real data.** Of seven custom-pair `create_v2`
  transactions captured, two leave a non-zero trailing `u64`: `3VVuAEy4…` reads **100** (fixture
  `custom_pairs/pump_cp_create_v2_3VVu.json`) and `47Sy5Npv…` reads **80**. Record the value and
  alert only when more than those 8 bytes are left unread.
* **E6 — D1 has no rule for an unresolvable emitting program**, and two existing tests depend on one.
  `decode.rs::tests::notification_envelope_parses` (1255-1314) feeds the transaction `"AAAA"` (no key
  list at all) and `user_in_loaded_addresses_gets_its_pre_balance` (1172-1226) swaps in a 2-key
  synthetic message with 3 loaded addresses while the pump event's `programIdIndex` is **23**
  (fixture `pump_sol_trade_3iLA.json`). Both assert the trade still decodes. Section 3 gives the
  fallback.
* **E7 — D13 needs the instruction walk.** `migrate_to_cpswap` emits **no event at all**
  (`ll_migrate_cpswap_6rR2.json`: zero self-CPIs), so it is visible only through D3's compiled
  instruction list, and its account layout is not the trade layout: pool at **17**, base mint 1,
  quote mint 2, platform config 3 (`launchlab_program.json` `instructions[20]`). Verified on chain:
  `getMultipleAccounts` on that pool returns a 429-byte `PoolState` owned by LaunchLab with
  `status = 2` and the same two mints.
* **E8 — D12's offsets are log offsets.** "`pool_state @8, creator @40, config @72`" are
  `Program data:` offsets (8-byte discriminator first). In the self-CPI body that `decode_events`
  sees they are **@0, @32, @64**, decimals @96. D5 uses body offsets, D12 log offsets.
* **E9 — pool-creation account lists differ by instruction.** `initialize_with_token_2022`: pool 5,
  base mint 6, quote mint 7, token programs 10/11. `initialize` / `initialize_v2`: pool 5, base 6,
  quote 7, token programs **11/12** (a metadata account sits at 10). Source:
  `launchlab_program.json` instructions; checked on xhjE and 7EeV.
* **E10 — §4.3's "+10 B after padding".** The outcome structs hold `u64`s, so their size is a
  multiple of 8: 184 + 10 rounds to 192 or 200, not 194. The caps must be derived from the size the
  test measures, not typed as 1,900,000 / 950,000.
* **E11 — W7's ALT counters do not apply to the notification path.** Every notification arrives
  with `meta.loadedAddresses` already resolved by the node: all twelve LaunchLab fixtures resolve
  every key that way, including 3VD4 (16 static + 12 + 18 loaded). The cold-ALT-cache failure exists
  only in the bytes-only pre-confirmation decoder (D16b). For rows, count
  `ll_key_index_out_of_range` instead.
* **E12 — "Adding keys is free" is false inside the crate.** `study_v3.py` ignores unknown keys, but
  `recorder.rs` pins the exact key sets (`LANE_C_KEYS` 64 at 1317, `LANE_W_KEYS` 65 at 1322: "one
  extra key is a schema the study did not agree to"). P2 must extend them.
* **E13 — `study_v3.py` would crash or mix on a LaunchLab row.** `compact_rows` reads
  `r["sim"][str(int(sz))]` unconditionally (1022), so a row whose `sim` is null (no fresh price)
  raises `TypeError`, and a row with a sim silently joins the pump tables. Adding `venue` to `base`
  is not enough: `compact_rows` must filter by venue (P2).
* **E14 — `512j…`'s "true amount_in 7,183,212,228,684" is the inner instruction argument.** The
  event's `amount_in`, which the curve consumes, is **7,111,380,106,397** (1% base tax). The bracket
  test collapses to the argument-level figure; the curve test uses the event figure.
* **E15 — `5YjFX2bL…`**, cited in `CUSTOM_PAIRS.md` §5 as "SOL TradeEvent", is a **mayhem** trade
  (`mayhem_mode = true`). It is not a plan item, but do not use it as an ordinary control.

---

## 3. P0 — program-gated event dispatch (D1, D2, D3). Ships first, on its own.

**Goal.** Nothing but pump.fun events can reach `decode_trade`, whatever their discriminator. Pump
decoding stays byte-identical. No subscription, schema, book or checkpoint change.

### Files and functions

* `src/decode.rs`
  * `InnerIx` (453-457): add `#[serde(rename = "programIdIndex")] program_id_index: Option<u16>` and
    `#[serde(rename = "stackHeight")] stack_height: Option<u8>`. (`accounts` comes in P3b.)
  * **D2.** New `struct KeyList { keys: Vec<Pubkey>, n_static: usize }` and
    `fn full_keys(meta: &Meta<'_>, prefix: Option<&TxPrefix>) -> Option<KeyList>` (static ++
    `loadedAddresses.writable` ++ `.readonly`, the order `preBalances` uses, today inside
    `attach_accounts` 688-695). `parse_message` (502-503) and `decode_rpc_result` (528-529) parse
    the prefix once, build the key list, then call `decode_events(meta, keys.as_ref(), buf, tx)`,
    then `attach_accounts(meta, prefix, keys, tx)`. `attach_accounts` stops rebuilding the list.
  * **D1.** `decode_events` (709-759): per inner instruction, resolve
    `program = keys.get(program_id_index)`. Dispatch on **`(program, discriminator)`**:

    | program | discriminator | action |
    |---|---|---|
    | pump `6EF8…` | Trade / Create / Complete | today's `decode_trade` / `decode_create` / `decode_complete` (failures stay `decode_failures`) |
    | pump | anything else behind `EVENT_CPI_DISC` | `counts.pump_unknown_event += 1`, skip (e.g. `CloseUserVolumeAccumulatorEvent` `929fbdac925838f4`) |
    | LaunchLab `LanMV9s…` | any | `counts.launchlab_event += 1`, skip (P3b decodes it) |
    | any other program | Trade / Create / Complete discriminator | `counts.foreign_known_disc += 1`, skip, and a `debug!` line naming the program and the discriminator — this is the collision class and the likely source of the unexplained `decode_failures` |
    | any other program | anything else | ignored, not counted (Jupiter, Meteora and friends emit their own events on most routed trades; counting them would drown the signal) |
    | **unresolved** (no key list, index out of range, index missing) | pump discriminators | `counts.program_unresolved += 1`; **fallback: decode as pump only when the frame came from the pump subscription** (in P0 every frame does). A LaunchLab 139- or 130-byte body still fails the 250-byte prefix gate and counts as a `decode_failures`, exactly as today. |

    Bounded counters, not one counter per `(program, discriminator)` pair (section 8, deviation 10).
  * New `pub struct DecodeCounts { pump_unknown_event, launchlab_event, foreign_known_disc,
    program_unresolved: u32 }` on `DecodedTx`, next to `decode_failures`.
  * **D3.** New `pub fn tx_message(base64: &str) -> Option<TxMessage>`, which continues past
    `tx_prefix`'s static keys: the 32-byte blockhash, then `shortvec` instructions (`program_id_index:
    u8`, `accounts: shortvec<u8>`, `data: shortvec<u8>`), then for v0 the address-table lookups
    (table pubkey, writable indices, readonly indices). `pub struct CompiledIx { program_id_index: u8,
    accounts: Vec<u8>, data: Vec<u8> }`. Caps, each with a comment: `MAX_COMPILED_IXS = 64`,
    `MAX_IX_ACCOUNTS = 256`, `MAX_IX_DATA = 1232` (the protocol's 1,232-byte packet limit, so no
    field of a valid transaction can exceed it). Any overrun, short read or unsupported version →
    `None`, never a panic. `tx_prefix` keeps its exact behaviour and return value; `tx_message` reuses
    `Base64Prefix`. **P0 does not call `tx_message` on the pump hot path**; it ships tested, and P3b
    calls it for LaunchLab frames only.
* `src/metrics.rs`: four `AtomicU64`s for the counts. `src/pipeline.rs` (60-106): add them next to
  `decode_failures` (64-66) and include them in the status line's decode field.
* **Optional, default off:** `--dump-frames <DIR>` with `--dump-frames-max-mb` (default 200) writes
  raw notification frames as JSONL, outside `out/` and `logs/`. This is the only way to get the
  30-minute notification corpus the plan's P0 shadow run needs without opening a second websocket
  (section 9, item 1).

### Tests (in `decode::tests`, reading the fixtures with `include_str!`)

1. `launchlab_trade_event_never_reaches_decode_trade` — `2WoZ` notification: `events` empty,
   `counts.launchlab_event == 1`, `decode_failures == 0`. Assert `LL_TRADE_EVENT_DISC ==
   TRADE_EVENT_DISC` (the eight bytes are equal) and that the dispatcher still separates them.
2. `pump_decoding_is_unchanged` — `custom_pairs/pump_sol_trade_3iLA.json` through `parse_message`
   gives exactly one `TradeEvent`, equal (`assert_eq!`, the type is `PartialEq`) to the one
   `decode_rpc_result(trade_buy.json)` gives today, route `axiom`, payer and pre-balance as in
   `expected.json`.
3. `one_batch_both_venues` — parse 2WoZ, 3iLA, 3K68 and 4Ejb in sequence: pump events decoded, 0
   LaunchLab events decoded, the Meteora (`LBUZKhRx…`) and Jupiter events in 3K68 neither decoded nor
   counted, `decode_failures` summed = 0.
4. `unknown_pump_event_is_named` — `pump_cp_sell_v2_jup_truncated_5rzr.json`:
   `pump_unknown_event == 1`, the sell decodes with route `unknown` (truncated log),
   `decode_failures == 0`.
5. `key_list_is_built_before_events` (D2 golden) — for all 18 fixtures, `KeyList.keys.len() ==
   expected.n_keys` (= static + writable + readonly), and every event's resolved program equals
   `expected.events[i].program`.
6. `compiled_instructions_parse` (D3) — `tx_message(2WoZ)`: instruction 5 is `LanMV9s…` with 18
   account indices and 32 data bytes beginning `faea0d7bd59c13ec`. For every fixture, the number of
   top-level instructions and each `(program, n_accounts, data_len, first 8 bytes)` equal
   `expected.top_level`. The legacy messages (`ll_legacy_130_t3GG.json`) parse; the prefix fields of
   the three old fixtures are unchanged (`transaction_prefix_parses_versioned_and_legacy_messages`
   stays green).
7. `compiled_instructions_never_panic` — for every fixture, every truncation of the decoded message
   (each length 0..len, re-encoded to base64) gives `None` or a well-formed `Some`; a shortvec claiming
   300 instructions / 2,000 data bytes gives `None`.
8. The two existing tests of E6 stay green unchanged, plus one new assertion each:
   `counts.program_unresolved == 1`.

### Acceptance

`cargo clippy --all-targets --jobs 2 -- -D warnings` and `cargo test --jobs 2` green. Shadow run:
`PUMP_SCORER_NOTIFS=<frames.jsonl> cargo test --jobs 2 -- --ignored notifications_decode_identically`,
comparing the pump events of every frame with a frozen copy of today's discriminator-only dispatch
kept in the test module. It passes on the 18 fixtures now, and on a `--dump-frames` corpus once one
exists. `decode_failures` from the collision class become `foreign_known_disc` lines naming their
program.

### Checkpoint implications

None: v8 unchanged, books unchanged, rows unchanged. The new counters live in `Metrics` only, so
they are not persisted.

---

## 4. P2 — rows schema v4 + checkpoint v9. Must precede P3.

**Goal.** Every row and every outcome carries its venue and its unit, and pump SOL rows take trivial
values, so nothing the live report shows can move.

### Files and functions

* `src/config.rs`: `RECORD_SCHEMA_VERSION` 155 → **4** (assert at 835). Caps 68-69 (and their comment
  at 52-67): recompute from the **measured** `size_of::<WalletOutcome>()` /
  `size_of::<CreatorOutcome>()` after the change, so wallet caps × size = 368 MB and creator caps ×
  size = 200 MB (568 MB total, as the comment records). E10: expect 192 or 200 B, not 194.
* `src/engine.rs`: `CHECKPOINT_VERSION` 548 → **9** (assert at 2126). `EngineStats` gains the
  counters of P0 (persisted from here on), each with `#[serde(default)]`, and in
  `EngineStats::add` (448); `import.rs:1507 stats_add_covers_every_field` must pass.
* `src/score.rs`
  * New `#[repr(u8)] enum Venue { PumpCurve = 0, PumpCurveCustomQuote = 1, LaunchLab = 2 }` (values
    3 and 4 reserved for `pumpswap` / `raydium_cpmm`, plan §4.2 item 3) and `QuoteRef(u8)`: index
    into the embedded asset table of P4, **0 = SOL, 255 = unlisted** (the row carries the full mint
    either way).
  * `WalletOutcome` (377) and `CreatorOutcome` (~720) gain `venue: Venue`, `quote: QuoteRef`,
    `unit_gen: u8`, `g_reach_frac: f32`, `f5_reach_frac: f32`.
  * `WalletRow` (464): append those **5** elements after the 34 → **39**. `CreatorRow` (775): after
    the 33 → **38**. The deserialisers (607-681, 868-938) read the five as an optional trailing
    block, like the v8 columns: absent → `venue = PumpCurve`, `quote = 0`, `unit_gen = 0`,
    fractions `0.0`. The accepted lengths become 16/25/26/34/39 and 14/15/24/25/33/38; update both
    `expecting` messages.
  * `unit_gen`: 0 = the row predates v9 (no fraction measured), 1 = the fractions are measured. Every
    fraction-reading figure filters `unit_gen >= 1`, the way `live_rows(os, w, 2)` (3306, 3453)
    filters `policy_gen` (section 8, deviation 6).
  * `outcome_sizes_match_the_documented_budget` (3609): update to the measured sizes.
* `src/route.rs`: `VenueHist` beside `RouteHist` (105-140): `[u32; 4]` over `{pump_curve,
  pump_curve_custom_quote, launchlab, other}`, `#[serde(default)]` on the accumulators that carry
  it, merged like `RouteHist`.
* `src/recorder.rs` `to_json` (754-847): add these keys (row fields of plan §5, all **added, none
  renamed**):

  | key | type | pump SOL row value | meaning, in plain words |
  |---|---|---|---|
  | `venue` | string | `"pump_curve"` | which market the trigger traded on |
  | `pool` | base58 \| null | the bonding curve from the mint's `CreateEvent` when seen, else null | the market account; for LaunchLab the `PoolState` |
  | `quote_mint` | base58 \| null | null | the quote asset; null means SOL |
  | `quote_decimals` | u8 | 9 | decimals of the quote asset |
  | `quote_is_sol` | bool | true | |
  | `quote_price_num`, `quote_price_den` | string (u128) \| null | `"1"`, `"1"` | lamports per 1 raw quote unit = num/den; strings because u128 exceeds JSON's safe integers |
  | `quote_price_pool` | base58 \| null | null | the pool the price was read from |
  | `quote_price_slot` | u64 \| null | null | the slot of that read |
  | `quote_price_age_slots` | i64 \| null | null | trigger slot minus `quote_price_slot` |
  | `quote_price_conf_bp` | u16 \| null | null | spread across the routes read at that slot |
  | `quote_price_status` | string | `"identity"` | `identity` (SOL), `snapshot`, `stale`, `missing`, `no_file` |
  | `fee_rate_ppm` | u32 | `(fee_basis_points + creator_fee_basis_points + cashback_fee_basis_points + buyback_fee_basis_points) × 100` from the trigger's `TradeEvent` | the fee rate that applied, in millionths |
  | `curve_quote_total` | u64 | trigger `vs` (pump's virtual reserves already include the real ones) | the curve's total quote depth at the trigger; LaunchLab: `virtual_quote + real_quote_after` |
  | `buys_q_k`, `sells_q_k`, `net_q_k`, `lead_sell_q_k`, `creator_sell_q_k` | int arrays | identical to the `*_lam_k` arrays | the flows in the row's own quote raw units |
  | `positions[k].G_q`, `positions[k].F5_q`, `side_sol_q` | int | identical to `G_lam` / `F5_lam` / `side_sol_lam` | |
  | `ts`, `ts_source` | i64, string | `TradeEvent.timestamp`, `"chain_event"` | where the trigger's time came from; LaunchLab `"slot_estimate"` |
  | `base_token_program`, `quote_token_program` | base58 \| null | the create's `token_program` when seen / null | |
  | `base_transfer_fee_ppm`, `quote_transfer_fee_ppm` | u32 \| null | null / null | the Token-2022 transfer fee applied on that side (P3b says how each is filled) |
  | `scaled_ui_multiplier`, `scaled_ui_effective_ts` | f64 \| null, i64 \| null | null | display-only multiplier of the quote asset; the scorer never applies it |
  | `trigger_ix_stack_height` | u8 \| null | the event's stack height − 1 | 1 = the trigger's pump / LaunchLab instruction was top-level |

  Internally the `Outcome` vectors keep their names; only their doc comments change ("quote raw
  units; lamports on a SOL curve"). `sol6` (707-710) is unchanged and is used only for SOL rows. The
  sidecar `recorder_meta.json` (640-660) gets `schema_version: 4` and one `definitions` string per new
  key (the "meaning" column above). Extend `LANE_C_KEYS` / `LANE_W_KEYS` (1317 / 1322) with the new
  keys and add an assertion that the old 64 / 65 are a subset.
* `src/decode.rs`: `TradeEvent` / `CreateEvent` carry `ix_stack_height: Option<u8>` (from P0's
  `stack_height`) for `trigger_ix_stack_height`.
* `docs/study_v3/SPEC.md` §4: the new keys and their definitions. `docs/study_v3/study_v3.py`
  `compact_rows` (1013-1045): add `"venue": r.get("venue", "pump_curve")` to `base`, **and skip rows
  whose venue is not the selected one** (new `--venue` argument, default `pump_curve`). E13: without
  the filter a LaunchLab row crashes on `r["sim"]` or mixes into the pump tables.

### Tests

1. `recorder::tests::v4_pump_row_carries_trivial_unit_fields` — a recorded lane-W and lane-C pump
   row: `venue == "pump_curve"`, `quote_is_sol`, `quote_decimals == 9`, price `"1"/"1"` with
   status `identity`, and every `*_q_*` array **byte-identical** to its `*_lam_*` twin
   (`net_q_k == buys_q_k − sells_q_k` elementwise).
2. `a_recorded_row_resimulates_its_stored_sim` (1907) and `net_lam_k_equals_buys_minus_sells` stay
   green unchanged.
3. `score::tests::v8_rows_read_back_as_pump_sol` — a 34-element wallet row and a 33-element creator
   row read back with `venue = PumpCurve`, `quote = 0`, `unit_gen = 0`, fractions 0; a 39 / 38
   element row round-trips exactly.
4. `engine::tests` — a v8 checkpoint text (built from the existing v8 test fixture) loads, re-saves
   as v9, loads again: identical counts, identical scores.
5. Ignored rehearsal test `a_real_v8_checkpoint_round_trips_through_v9`, run with
   `PUMP_SCORER_V8_FIXTURE=<cp of out/state.json in scratch> cargo test --jobs 2 -- --ignored`:
   identical wallet and creator counts, identical `follow_list`, identical `sharpe` / `edge_reach` on
   100 sampled entries, `venue == PumpCurve` on 100% of rows. (Loading the ~660 MB file needs the box
   to itself: one cargo process, nothing else compiling.)

### Acceptance

The tests above. `python3 docs/study_v3/study_v3.py <dir> --tables-only` over (a) v3 rows only and
(b) the same rows plus freshly recorded v4 pump rows filtered by `--venue pump_curve`: every table
of (a) is reproduced from the v3 subset, and (b)'s extra rows change only their own cells.

### Checkpoint implications

**v8 → v9, back-compatible read; a v9 file cannot be read by the v8 binary.** Before the first v9
start (an operator step, never an agent's): `cp` (not `mv`) `out/state.json`, `out/registry.json`
and the latest `creators_*.json` aside, and keep the v8 binary. Books are unchanged in value: every
existing row reads back as pump SOL, which it is.

---

## 5. P4 — pump custom-pair decoder hygiene (D17–D21). Pulled forward before P3.

**Goal.** The quote classification fails closed, and every parse says how many bytes it left, so
P3b can admit custom-quote trades into rows on a decoder that cannot silently call them SOL.

### Files and functions (`src/decode.rs`)

* **D17 / D21.** `pub enum Quote { Sol, Mint(Pubkey), Unknown }`. `TradeEvent::quote()` replaces
  `is_sol_quote` (169-177): `Some(ZERO | WSOL) → Sol`, `Some(q) → Mint(q)`, `None → Unknown`.
  `CreateEvent::quote()` likewise (209-216). Keep `is_sol_quote()` as `matches!(self.quote(),
  Quote::Sol)` so `engine.rs:763` / `824` now **fail closed** on `Unknown`. That is the one behaviour
  change, and it only affects the case that is failing open today.
* **D21.** New `src/quote_assets.rs`: an embedded table `QUOTE_ASSETS: &[(Pubkey, decimals: u8,
  token_program: TokenProgram)]` generated once from `docs/custom_pairs/custom_pairs.json` (fall back
  to `quote_mints_onchain.json` for any field the first lacks), with the source cited in the module
  comment. Order is **append-only forever** (its index is the checkpoint's `quote` byte), pinned by
  a test that hashes the list. Index 0 is SOL. Decimals measured 5, 6, 8, 9 and 11: never assume 9.
* **D18.** `TradeTail` gains `stopped_at: TailStop` (`Complete`, `IxName`, `Mayhem`, `Fees`,
  `Shareholders`, `Quote`) and `bytes_unread: u32`. Record the reader offset at every early return
  of `decode_trade_tail` (858-889). `Reader` gets `fn remaining(&self) -> usize`.
* **D19.** `decode_create` (891-922): read the trailing `u64` into `extra_u64: Option<u64>`; set
  `bytes_unread`. **Alert (warn once, count always) only when more than those 8 bytes are left**,
  never on the value itself (E5).
* **D20.** `decode_complete` (924-933): read the trailing `quote_mint: Option<Pubkey>` (136-byte
  body) and `bytes_unread`.
* Counters (in `DecodeCounts`): `tail_bytes_unread_events`, `create_bytes_unread_events`,
  `complete_bytes_unread_events`, `quote_unknown`.

### Tests

1. `custom_pair_trades_parse_to_the_end` — 4Ejb (365 B), DDKk (351 B), 5rzr (385 B, one
   shareholder): `bytes_unread == 0`, `stopped_at == Complete`, `quote() == Mint(expected quote)`,
   `sol_amount == 0`, `quote_amount` / `virtual_quote_reserves` / `real_quote_reserves` equal
   `expected.json`.
2. `sol_trade_is_sol` — 3iLA: `quote() == Sol` (zero key), 0 unread; 3nDt: mayhem true, `quote() ==
   Sol`.
3. `create_extra_u64_is_read_not_alerted` — 3VVu: `extra_u64 == Some(100)`, `bytes_unread == 0`,
   no alert counter.
4. `complete_carries_its_quote_mint` — 3nDt: `CompleteEvent.quote_mint == Some(ZERO key)`,
   `bytes_unread == 0`.
5. `unknown_quote_fails_closed` — cut the 4Ejb tail just after `ix_name` (the desynchronising
   insertion of `CUSTOM_PAIRS.md` §5): `quote() == Unknown`, `is_sol_quote() == false`, `stopped_at
   == Mayhem` or `Shareholders`, `bytes_unread > 0`. The existing `truncated_tail_never_fails_a_trade`
   (1229-1253) asserts "unknown quote is treated as SOL" at 1250; **that assertion flips** to
   `!t.is_sol_quote()`, and the trade still decodes.
6. `quote_table_is_append_only` — hash of the embedded list; index 0 is SOL; every decimals value is
   in {5, 6, 8, 9, 11}.

### Acceptance

`bytes_unread == 0` on every current pump create / trade / complete fixture except the documented 8
create bytes; an `Unknown` quote classified as not-SOL; clippy and tests green.

### Checkpoint implications

None (v9 from P2 unchanged). Books: a mint whose tail no longer parses is now skipped. That is the
failing-open case, measured at 0 of 1,277 events in the `CUSTOM_PAIRS.md` census.

---

## 6. P3a — LaunchLab ingestion and transport (OPT2: two subscriptions, one connection)

### Files, functions and flags

* `src/config.rs`
  * `pub const LAUNCHLAB_PROGRAM: &str = "LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj";`
    (`LAUNCHLAB_STONKFUN.md` §2.1).
  * `--venue <LIST>`, comma-separated, **default `pump`**; `pump,launchlab` adds the second
    subscription. `launchlab` without `pump` is refused in `validate()` (508): the pump stream anchors
    the slot clock and the timestamps (D16).
  * `--launchlab-platform <PUBKEY>` (repeatable, default none) = OPT4a. When given, the LaunchLab
    subscription's `accountInclude` is the platform configs instead of the program id. Default off,
    as the plan says.
  * `--credit-budget` (240-242): **stays 8,500,000 by default.** `validate()` refuses `--venue
    …launchlab` unless `--credit-budget` was given explicitly, with a message quoting the plan's
    30.6 M / 41.8 M per 30 days (§1.3) (section 8, deviation 7).
* `src/ws.rs`
  * `subscribe_request` (56-81) → `subscribe_requests(cli) -> Vec<(u64, Venue, String)>`: id 1 pump
    (byte-identical to today), id 2 LaunchLab (`accountInclude: [LAUNCHLAB_PROGRAM]` or the platform
    configs, `accountExclude: []`, the same `processed` / `base64` / `full` / `failed: false` /
    `vote: false` / `maxSupportedTransactionVersion: 0`).
  * `await_ack` (313-355): collect one reply per request id. A result on id *n* maps the returned
    subscription id to that venue in a shared `SubscriptionMap` (`Arc<[AtomicU64; 2]>`). A JSON-RPC
    error on **id 1** is a rejection as today. An error on **id 2** is logged, counted
    (`ll_subscribe_rejected`) and the session continues pump-only. It never counts toward
    `MAX_REJECTIONS_*` (`config.rs:42-45`), so a LaunchLab problem cannot end the process (plan P3
    risk). Early notifications before both acks are forwarded as today (`MAX_FRAMES_BEFORE_ACK`).
  * `Frame::Gap` (47-54) → `Frame::Gap { venues: VenueSet }`. A lost session marks **both**. A frame
    dropped on a full channel marks the venue whose subscription id a bounded scan finds in the
    frame's first 256 bytes (`"subscription":<n>`), else both. `mark_gap` / `forward` (358-393)
    keep one pending flag per venue.
  * `Metrics`: `bytes_launchlab`, `notifications_launchlab` (the same scan), so the §1.3 credit band
    can be checked per venue.
* `src/decode.rs` `Params` (293-297): `subscription: Option<u64>`; `DecodedTx.subscription`.
* `src/pipeline.rs` `handle_frame` (60-106): look the subscription up in `SubscriptionMap`. Pump →
  today's path. LaunchLab → the P3b decoder. Unknown → counted `frame_unknown_subscription` and
  dropped.
* `src/engine.rs`: `gaps` (571) and `gap_open` become per venue; `note_gap(venues)` (668-672),
  `close_gap` (705-718) and `window_in_gap(venue, slot, span)` (721-724). A LaunchLab gap voids only
  LaunchLab and custom-quote triggers; a pump gap voids pump triggers.

### Tests

1. `ws::tests::two_subscriptions` — `--venue pump,launchlab` gives two requests, ids 1 and 2; id 1's
   text equals today's `subscribe_request`; id 2 includes `LanMV9s…`; with `--launchlab-platform X`
   it includes `X` and not the program.
2. `await_ack` over a scripted stream (the `Sink` / `Stream` generics already allow it): acks in
   either order; a notification between them is forwarded; an error on id 2 leaves the session up,
   increments `ll_subscribe_rejected` and not `rejections`.
3. `drops_mark_only_their_venue` — extend `drops_and_losses_produce_gap_markers` (439-465): a dropped
   frame with `"subscription":90002` precedes the next frame with `Gap{launchlab}`; a lost session
   gives `Gap{pump, launchlab}`.
4. `decode::tests` — every `tests/fixtures/launchlab/*.json` parses with `subscription ==
   Some(90002)`, every `custom_pairs/*.json` with `Some(90001)`.
5. `engine::tests::launchlab_gap_does_not_void_pump` — a pump trigger whose window overlaps a
   LaunchLab-only gap is evaluated (`voided == 0`), and the reverse.
6. `config::tests` — `--venue launchlab` alone refused; `--venue pump,launchlab` without an explicit
   `--credit-budget` refused; the `v3_defaults` test keeps `venue = pump`.

### Acceptance

Tests green. Live, in order (an operator step): one clean hour at v9 with `--venue pump`
(`credits_used` rate unchanged), then `--venue pump,launchlab` with `credits_used` growth inside
15,000–30,000 per hour above baseline (plan §1.3). **Watch the first hour** (plan §1.4: whether a
second subscription on one connection bills identically is not established).

### Checkpoint implications

None beyond v9. The new counters go into `EngineStats` with `#[serde(default)]` and into
`EngineStats::add`.

---

## 7. P3b — the LaunchLab decoder and the engine's rows-only path (plus pump custom-quote rows)

### 7.1 Decoder: new `src/launchlab.rs`

* **D4 constants**, each citing `LAUNCHLAB_STONKFUN.md` §2.3 / §2.7: `LL_TRADE_EVENT_DISC`
  (**program-scoped**, equal bytes to `TRADE_EVENT_DISC`, used only after the program matched),
  `LL_POOL_CREATE_DISC 97d7e20976a173ae`, `LL_CLAIM_VESTED_DISC`, `LL_CREATE_VESTING_DISC`; the
  instruction discriminators `buy_exact_in faea0d7bd59c13ec`, `sell_exact_in 9527de9bd37c981a`,
  `buy_exact_out 18d3742869039938`, `sell_exact_out 5fc8472208090ba6`, `initialize afaf6d1f0d989bed`,
  `initialize_v2 4399af27da102620`, `initialize_with_token_2022 25be7ede2c9aab11`,
  `migrate_to_cpswap 885cc8671cda908c`, `migrate_to_amm cf52c091fecf91df`; the vault authority
  `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` and the event authority
  `2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr`.
* **Types.**
  * `LlTradeEvent { pool_state, total_base_sell, virtual_base, virtual_quote, real_base_before,
    real_quote_before, real_base_after, real_quote_after, amount_in, amount_out, protocol_fee,
    platform_fee, creator_fee, share_fee, trade_direction, pool_status, exact_in }` — D5 body
    offsets.
  * `LlIx { BuyExactIn, SellExactIn, BuyExactOut, SellExactOut }`.
  * `LlIdentity { payer, platform_config, pool, base_mint, quote_mint, base_token_program,
    quote_token_program }`.
  * `LlTrade { event, ix: LlIx, ix_args: [u64; 3], identity, route: Route, ix_stack_height: u8,
    arith: LlArith }`.
  * `LlPoolCreate { pool_state, creator, config, decimals, name, symbol, base_mint, quote_mint,
    platform_config }` — body offsets 0/32/64/96, then borsh strings (E8); mints and platform from
    the parent `initialize*` instruction's accounts (E9).
  * `LlMigrate { kind: Cpswap | Amm, pool_state, base_mint, quote_mint }` from the compiled
    instruction (E7). `migrate_to_amm`'s positions come from `launchlab_program.json`
    `instructions[19]`; that layout is **not covered by a fixture**, so it stays behind a counter
    until one is captured.
  * `decode::Event` gains `LlTrade(Box<LlTrade>)`, `LlPoolCreate(Box<LlPoolCreate>)`,
    `LlMigrate(LlMigrate)`.
* **D6 length branch.** Body 139 → current. Body 130 → the legacy build: **reject**, count
  `ll_rejected_legacy130`. Anything else → reject, count `ll_rejected_len`. Never best-effort.
* **D7, corrected by E2.** `InnerIx` gains `accounts: Vec<u16>`. The parent of a self-CPI at stack
  height *h* is the nearest earlier instruction of the same group at height *h − 1*; at *h = 2* it is
  compiled top-level instruction `group.index` (from `tx_message`, P0). The parent must be
  `LanMV9s…` with a trade (or `initialize*`) discriminator, else `ll_parent_mismatch`. Identity comes
  from the parent's accounts at the §2.4 positions. The key index must be in range, else
  `ll_key_index_out_of_range` (E11).
* **D8 / D9.** Side from `trade_direction` (0 = buy). The engine's `Trade`:
  `sol = |real_quote_after − real_quote_before|`: `net_in` on a buy, `gross_out` on a sell, the
  quote that entered or left the curve, which is what pump's `sol_amount` means.
  `tokens = |real_base_after − real_base_before|`, `vs = virtual_quote + real_quote_after`,
  `vt = virtual_base − real_base_after`, `rs = real_quote_after`. Checked on 2WoZ:
  221,499,919 − 102,716,828 = 118,783,091 = `net_in`.
* **D11 / D15 arithmetic self-check (`LlArith`).** `total_fee = protocol + platform + creator +
  share`, the fee rate solved from the event on the 500-ppm grid, and the fill re-derived by §2.6
  per path (`buy_exact_in` with the clamp, `sell_exact_in`, `buy_exact_out`). A mismatch is counted
  (`ll_arith_mismatch`) and flagged on the row (`arith_ok = false`); it is never silently corrected.
  The curve always takes the **event** amounts, never the instruction arguments.
* **Observed transfer fee (W4, no account read).** When an instruction argument and the event
  amount on the same side differ, the gap is that side's Token-2022 fee:
  `(arg − event) × 1e6 / arg`. `sell_exact_in` / `buy_exact_out` measure the base side,
  `buy_exact_in` the quote side. On 3K68: (319,726,978,670 − 316,529,708,883) × 1e6 /
  319,726,978,670 = **10,000 ppm**. The engine keeps the latest observation per `(mint, side)`;
  the row carries it as `base_transfer_fee_ppm` / `quote_transfer_fee_ppm`, or null until one leg
  shows it (section 8, deviation 8).
* **D16b pre-confirmation decoder: new `src/preconf.rs`.** A pure function over `(TxMessage,
  KeyList, balance lookup)` returning `PreconfLeg { pool, base_mint, quote_mint, side: Buy | Sell |
  Unknown, size: Exact(u64) | Bracket { hi: u64 } | Unavailable, rule: &'static str }`, implementing
  the §4.2 table with its three guards: lowest-`q`; Jupiter `route_v2` only when `ta[3] != ta[4]`,
  and the sell size only on a rule-derived side; a decoded 0 is `Unavailable`. Router sell sizes are
  `Bracket`, collapsed by `min(declared, balance)` when a balance is cached. Fallback: the
  vault-authority anchor, else refuse. It runs on LaunchLab frames only, in the decode step, and
  writes **audit fields on the row** (`preconf_side`, `preconf_size_status`, `preconf_rule`), which
  answer plan §8.2 question 4 directly. Counters `decode_refused{reason}` (a fixed enum),
  `size_bracketed`, `size_exact`, `side_unknown` (W8, W9). The balance lookup in rows mode is
  `meta.preTokenBalances` (owner = signer, mint = base), which the notification carries.

### 7.2 Engine rows-only path

* **D14 keying.** `Engine::mints` (554): `HashMap<MarketKey, MintState>` with `MarketKey { venue,
  key }` (pump: the mint; LaunchLab: the `PoolState`). `Pending` carries the `MarketKey`.
  `MintState` (308-321) gains `venue: Venue` and `quote: QuoteInfo { mint: Option<Pubkey>, decimals:
  u8, index: QuoteRef }`.
* **LaunchLab events.** `on_ll_pool_create` records the create (slot, txi, creator = `PoolCreateEvent.creator`,
  platform config). No synthetic trade (D12: no reserves). `on_ll_trade` builds the `Trade` above.
  The creator's buy in the create slot (xhjE, 7EeV and vNpj all have one in the same transaction) is
  the lane-C trigger. `pool_status` leaving 0, or an `LlMigrate`, sets `completed` / `complete_slot`
  (313-316) (D13).
* **D16 timestamp.** `ts` = the latest pump `TradeEvent.timestamp` + (slot − its slot) /
  `SLOTS_PER_SECOND` (`config.rs:73`, 2.5), re-anchored on every pump trade. `ts_source =
  "slot_estimate"`.
* **Pump custom-quote trades** (`--record-custom-quote`, default **off**, requires
  `--record-triggers`). In `on_trade` (816-827) a `Quote::Mint(q)` trade is admitted as
  `Venue::PumpCurveCustomQuote` with `sol = quote_amount`, `vs = virtual_quote_reserves`,
  `vt = virtual_token_reserves`, `rs = real_quote_reserves` (all in the quote's raw units). Mayhem and
  `Quote::Unknown` are still skipped. With the flag off, today's `skipped_quote` path is
  byte-identical. A custom-quote `create_v2` opens `MintState` with the same venue; the synthetic
  create trade uses `virtual_quote_reserves`.
* **The admission gate for non-SOL venues.** `--min-trigger-sol` is a SOL number and cannot be
  applied to quote raw units. The rows-only wallet trigger admits when `trade.sol /
  curve_quote_total >= --rows-min-trigger-frac` (default **0.0167** = 0.5 SOL on the ~30-SOL-equivalent
  StonkFun curve, plan §3.4). The row carries `admission_rule: "curve_frac"` and the fraction, so the
  study can re-cut offline. No curve cap applies: the row carries `curve_quote_total` instead.
  Lane C has no size gate, as today.
* **The book valve (the D24 mechanism used as a valve).** In `evaluate` (998-1105), before
  `record_wallet` / `record_creator` (1102-1105): `if venue != Venue::PumpCurve {
  stats.rows_only_<venue> += 1; }` and skip both. The row is still offered. Walk-forward
  `PriorFacts` read the pump books as today. The row says so in `definitions`: "prior_* figures come
  from the pump.fun books; a LaunchLab wallet with no pump history reads as none".
* **Per-venue fill (D10 as corrected by E1, D10b).** `curve.rs`: `enum FillModel { PumpStudy,
  LaunchLab { fee_ppm: u32, base_left: u64 } }` and `fn fill_buy(model, vs, vt, amount_in) ->
  (tokens, net_in)`. `PumpStudy` = today's `copy_net_lamports` + `buy_tokens`, byte-identical.
  `LaunchLab` = ceil fee, `floor(net·B/(Q+net))`, and the clamp when the result exceeds `base_left`
  (`net_in` re-derived by ceil). Sells: `gross = floor(amount·Q/(B+amount))`, `fee = ceil(gross·r/1e6)`.
  `Outcome::build` is unchanged (constant product on quote raw units, D9).
* **The row's `sim` for non-SOL rows.** Sizes are SOL, so each size converts to quote raw units
  through the row's own price (`size_lamports × den / num`). The costs use the row's
  `fee_rate_ppm` and the `FillModel`. **When the price is not fresh, `sim` is null** with
  `sim_status: "no_price"`, never a guessed conversion. The integer flow vectors are still written,
  so the row can be re-simulated once a price is supplied offline.
* **Counters** (all in `EngineStats` + `add` + `import.rs:1507`, `#[serde(default)]`): `ll_trades`,
  `ll_pool_creates`, `ll_migrations`, `ll_graduations`, `ll_rejected_legacy130`, `ll_rejected_len`,
  `ll_parent_mismatch`, `ll_key_index_out_of_range`, `ll_arith_mismatch`, `rows_only_launchlab`,
  `rows_only_custom_quote`, `custom_quote_admitted`, `skipped_quote_unknown`.

### 7.3 Tests (every number from `tests/fixtures/*/expected.json`)

1. `reference_trade_to_the_unit` — 2WoZ: all 13 `u64`s and 3 flags; identity (payer `2CQgjc…`,
   platform `4E876q…`, pool `N6NY6G…`, base `33YWY5…`, quote `XsoCS1…`); `Trade { sol: 118,783,091,
   vs, vt, rs }` = `checks.trade_*`; `fee_rate_ppm == 12500`; `amount_out 164,394,373,385,755`,
   `protocol_fee 300,717`, `platform_fee 1,202,867`.
2. `inner_legs_bind_to_their_parent` — 4GFa, 3VD4, 47iy, 468v, 512j, xhjE: identity equals
   `expected.events[i].identity`. Negative control: the accounts of the top-level instruction at the
   group's index (the router) give a **different** pool, which proves the E2 rule is what makes the
   test pass.
3. `event_amounts_not_arguments` — 3K68: `Trade.tokens == 316,529,708,883`, argument 319,726,978,670,
   observed base fee 10,000 ppm; the Meteora and Jupiter events are ignored.
4. `exact_out_uses_the_event_gross` — 211S: the exact-out path from event `amount_out`
   1,531,665,133 gives `amount_in` **2,902** (chain); from the argument 1,485,715,179 it gives
   **2,815**. Assert both, so the argument path cannot quietly return.
5. `legacy_body_is_rejected_by_name` — t3GG: no event, `ll_rejected_legacy130 == 1`,
   `decode_failures == 0`.
6. `clamp_and_graduation` — 7EeV: the unclamped fill is **793,100,001,182,018** and the test
   asserts it **disagrees** with the chain by 1,182,018; the clamped fill is 793,100,000,000,000 with
   `net_in` 99,999,999 and `amount_in` 101,781,170; fee rate **17500**; `pool_status` 1 marks the
   market completed; the `initialize_v2` `PoolCreateEvent` gives base `82D6jv…`, quote `EPjFWd…`.
7. `pool_creation_token2022` — xhjE: pool `44cN2u…`, base `AMge1u…` (accounts[6]), creator
   `9RPfjw…`, decimals 6, name `faucat`. In the engine, the creator's J7pour-routed buy in the same
   slot schedules one lane-C trigger.
8. `migration_from_the_instruction` — 6rR2: no event; `LlMigrate { Cpswap, pool AQ88rQ…, base
   FHqhvv…, quote 3ZLekZ… }`.
9. `preconf_guards` — 3VD4: `side Unknown`, `size Unavailable` (the old rule: sell, 130,964,460).
   4GFa: `side Buy`, `size Unavailable`. 47iy: embedded block at payload offset 252 with
   `amount_in 0` → `Unavailable`, never `Exact(0)`. 512j: `Bracket { hi: 21,549,636,686,049 }`,
   collapsed by the signer's pre-balance to `Exact(7,183,212,228,684)`. The curve side of the same
   leg stays 7,111,380,106,397 (E14).
10. `rows_only_valve` — an engine fed LaunchLab trades that make a lane-W and a lane-C trigger
    writes two rows with `venue = "launchlab"` while `evaluated_wallet`, `evaluated_dev`,
    `wallets.len()` and `creators.len()` stay unchanged. A pump trigger in the same run still books.
11. `custom_quote_rows_only` — 4Ejb / DDKk / 3VVu: flag off → `skipped_quote` exactly as today;
    flag on → rows with `venue = "pump_curve_custom_quote"`, `quote_mint` from the tail,
    `quote_decimals` from the table, and books unchanged.
12. `fill_model_pump_is_byte_identical` — `FillModel::PumpStudy` equals today's `buy_tokens` /
    `copy_net_lamports` on the `curve::tests` cases; `definitions_match_the_study` stays green.

### 7.4 Acceptance

The replay tests above reproduce plan §2.2's nine signatures to the unit (all nine are fixtures, plus
4GFa, xhjE, 6rR2). Then one live hour with `--venue pump,launchlab` (an operator step):
`venue = launchlab` rows appear with a non-null `quote_price_num/den` whenever the sidecar is fresh,
`fee_rate_ppm = 12500` on StonkFun pools (17500 on `FpKUW9…`), **zero** new `evaluated_wallet` /
`evaluated_dev` from LaunchLab, and credits inside the §1.3 band. Instrument the admission rate on
day one (plan §9.3: under ~80 rows/day per venue × quote × size cell collapses the analysis).

### 7.5 Checkpoint implications

v9 unchanged. `MintState` is not persisted, so the new keying needs no migration. The new
`EngineStats` fields are additive with `#[serde(default)]`. Books unchanged while the valve holds;
removing it is P7.

---

## 8. The quote-price contract between the sidecar (P1) and the recorder

The sidecar is a separate process (plan P1; nothing in `src/`), polling with PRICING.md §2.2 design
B: one `getMultipleAccounts` over the price pools about once a second. It derives each quote asset's
price as an exact rational from the pool's integer state (PRICING.md §4.1), picks the deepest pool,
and takes `conf_bp` as the spread across the routes read in the same call.

**Files** (outside `out/` and `logs/`; add `/prices` to `.gitignore` in the P1 change):

* `/home/mdghlas/pump_scorer/prices/latest.json`, **atomically replaced** about once a second:
  write `latest.json.tmp` in the same directory, `fsync`, `rename` over `latest.json`. A reader
  therefore sees either the old file or the new one, never a torn one.
* `/home/mdghlas/pump_scorer/prices/history/prices_YYYYMMDD.jsonl` (UTC date), **appended**: one
  line per mint per tick, `{"slot", "mint", "num", "den", "pool", "conf_bp", "t_ms"}`. This keeps
  the irreversible record (plan W2) even if the recorder was down.

**`latest.json` schema, version 1:**

```json
{
  "v": 1,
  "written_ms": 1789100000123,
  "context_slot": 446100000,
  "prices": {
    "<quote mint base58>": {"slot": 446100000, "num": "<u128 decimal>", "den": "<u128 decimal>",
                            "pool": "<pool base58>", "conf_bp": 12}
  },
  "mints": {
    "<quote mint base58>": {"decimals": 8, "token_program": "<base58>", "transfer_fee_ppm": 0,
                            "scaled_ui_multiplier": 1.005714560286254, "scaled_ui_effective_ts": 1781755200,
                            "read_slot": 446099000}
  }
}
```

`num / den` = **lamports per one raw unit** of the quote mint. Both are decimal strings, because a
u128 exceeds JSON's exact-integer range. SOL (wSOL and the zero key) never appears: a SOL row's
price is the identity. `mints` is refreshed at most once a minute from the quote mints' own accounts
(Token-2022 `TransferFeeConfig`, extension type 1, and `ScaledUiAmountConfig`, type 25), which
covers W4's quote side and W5 without any account read in the scorer. The file stays under 1 MB.

**Recorder side** (`src/recorder.rs`, on its own task, never under the engine lock):

* `--quote-prices <PATH>`, default `prices/latest.json` resolved against the working directory. That
  is `/home/mdghlas/pump_scorer/prices/latest.json` under `run_forever.sh`. `--quote-prices none`
  disables it.
* **mtime-checked cache.** A 1-second ticker `stat`s the file. Only when the mtime changed does it
  read (bounded to 1 MB) and parse, then append each mint's entry to a per-mint ring of the last 180
  snapshots (3 minutes; about 60 mints × 180 × 64 B ≈ 0.7 MB). A read or parse error keeps the
  previous map and counts `quote_prices_errors`. A file older than 10 s logs a warning once per
  episode, and the status line shows the snapshot's age.
* **Which price a row gets.** The row is written about 21 slots after its trigger, so the *latest*
  snapshot is the wrong one. The recorder takes the ring entry with the greatest `slot <=
  trigger_slot`. It is **fresh** when `trigger_slot − slot <= --quote-price-max-age-slots` (default
  **25**, i.e. 10 s at `SLOTS_PER_SECOND` 2.5, `config.rs:73`; SPYx moves 35 bp/hour, PRICING.md §5,
  so 10 s is under 0.1 bp).
* **Row fields:** `quote_price_num`, `_den`, `_pool`, `_slot`, `_conf_bp` from that entry,
  `quote_price_age_slots = trigger_slot − slot`, and `quote_price_status`: `snapshot` when fresh,
  `stale` (entry too old: all five price fields **null**), `missing` (mint never priced: null),
  `no_file` (no snapshot yet: null), `identity` (SOL: `"1"` / `"1"`). **Never a fallback constant,
  never the latest price for an old trigger.** Also `scaled_ui_multiplier`,
  `scaled_ui_effective_ts` and `quote_transfer_fee_ppm` from `mints` when present, else null.
* **Definitions** (in `recorder_meta.json`): "quote_price_num / quote_price_den: lamports paid per one
  raw unit of the quote asset, read by the price sidecar at quote_price_slot from quote_price_pool;
  null when no reading was taken within 25 slots before the trigger. quote_price_age_slots: how many
  slots before the trigger that reading was taken."

---

## 9. Deviations from the plan, each with its reason

1. **P4 ships before P3** (the task). Custom-quote trades can then be admitted into rows during the
   study week on a decoder that fails closed.
2. **Fixtures: 12 LaunchLab + 6 pump**, more than the 7 required LaunchLab cases. Reason: the plan's
   §2.2 acceptance names nine signatures and all nine are now fixtures, so P3b's acceptance test can
   be written without another capture.
3. **The ordinary pump SOL trade is the 2026-09-07 transaction behind `trade_buy.json`**
   (`3iLAr1…`). Every other candidate found was a custom pair or mayhem, and finding a fresh
   signature needs `getSignaturesForAddress` (not used). Its 350-byte event has the same layout as
   the two post-upgrade SOL events captured (`3nDt…`, `5YjFX2bL…`).
4. **Price feed: a `latest.json` snapshot plus daily history** instead of P1's single `prices.jsonl`
   read "last line per mint". Reason: the task's contract. A reader of an append-only file must
   re-scan it or track offsets, while an atomic snapshot is O(1) to read and never torn.
5. **`fee_rate_ppm` instead of `fee_rate_bps`.** Reason: E4. The plan's own acceptance value 12500
   is in ppm, and a field named bps holding 12500 is the unit trap §3.3 warns about.
6. **Five appended checkpoint elements (`unit_gen` added), not four.** Reason: a fraction of `0.0`
   is a legal measurement, so the absent value needs its own marker. Reusing `policy_gen` would
   change which rows the exit figures read.
7. **`--credit-budget` is required explicitly with LaunchLab** rather than raising the default.
   Reason: a raised default would also silently lift the safety cap of pump-only runs.
8. **Transfer-fee rates: base side observed from the legs, quote side from the sidecar's `mints`**,
   instead of reading every mint's `TransferFeeConfig` from the scorer. Reason: the scorer has no RPC
   in steady state (`CLAUDE.md` §1). The observation is exact whenever argument and event differ.
   Not covered: a base mint whose fee is set but that no leg has shown yet.
9. **D7's binding rule replaced** (E2).
10. **D1's counters are a bounded set**, not one per `(program, discriminator)` pair. Reason:
    Jupiter and Meteora emit their own events on most routed trades; an open-ended set of counters
    is unbounded memory and noise.
11. **Outcome caps computed from the measured row size** (E10), not 1,900,000 / 950,000 as typed.
12. **`study_v3.py` filters by venue** (E13), beyond adding the key.
13. **D16b is wired into rows as audit fields.** Reason: a module used only by tests is dead code
    under `-D warnings`, and the audit fields answer plan §8.2 question 4.
14. **`--quote-prices` defaults to a working-directory-relative path**, like `--out-dir out`, rather
    than a hard-coded home directory. It resolves to the specified absolute path under
    `run_forever.sh`.

## 10. Not established, and how to close each

1. A **30-minute notification corpus** for P0's shadow run: it cannot be captured without a websocket
   while the live scorer holds the connection. Close it with `--dump-frames` on the next planned
   restart.
2. **`migrate_to_amm`'s account positions** on chain (no fixture): taken from the IDL until one is
   captured.
3. **Pump custom-pair `sell` (not `sell_v2`)**: no top-level custom-pair `sell` was captured (4ZuqX,
   NgB35 and 2C7X in the scratch set are Axiom / DFlow `sell` legs; their events are 351 bytes with
   0 unread).
4. **Whether a second subscription bills identically** (plan §1.4): watch `credits_used` for the
   first hour.
5. **`sell_exact_out`**: never observed; its formula stays unproven (`LAUNCHLAB_STONKFUN.md` §2.6).

## 11. Fixtures delivered

`~/pump_scorer/tests/fixtures/launchlab/` (12 notifications, `expected.json`, `README.md`) and
`~/pump_scorer/tests/fixtures/custom_pairs/` (6 notifications, `expected.json`, `README.md`). The
READMEs say how each file was converted from `getTransaction` and what each pins. The capture and
conversion scripts, the raw responses and `analysis.json` are in this scratch directory (`fetch.py`,
`analyze.py`, `convert.py`, `fixtures.txt`, `raw/`) and regenerate the fixtures byte for byte.
