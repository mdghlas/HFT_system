# Scorer changes for Phase 2 — the exact list, with anchors

Written 2026-09-19 from the sources named in `docs/archive/PHASE2_START_HERE.md:9-13` and `docs/DECISIONS.md:209-219`. Nothing
here was implemented; this is the work order. Tags: **[measured]** = read from code or data in this tree, **[doc]** = a
document in this tree, **[open]** = not established. Paths are relative to `/home/mdghlas/HFT_system/`; `decode.rs` etc.
mean `scorer/src/…`.

## 0. Summary

| # | change | file : function | source | checkpoint format | main risk |
|---|---|---|---|---|---|
| 1 | subscribe with `maxSupportedTransactionVersion: 1` | `ws.rs:228-250` `transaction_subscribe` | v1 frames arrive empty to a v0 subscriber [doc `TX_VERSION_1_BLINDNESS.md:22-29`] | none | none once 2 is in |
| 2 | parse the v1 envelope (first byte `0x81`) in the prefix | `decode.rs:1029-1061` `read_prefix` | the parser fails on v1 *before* its version check [measured §2] | none | hot path |
| 3 | v1 compiled instructions (headers / payloads split, signatures at the tail) | `decode.rs:1127-1190` `tx_message` | LaunchLab frames and the preconf audit parse the whole message (`decode.rs:1350-1354`) | none | `config_values` sizing |
| 4 | count empty-body frames | `decode.rs:863-865`, `pipeline.rs:149` | today `Parsed::Ignored` → debug log only [measured] | none | none |
| 5 | split the two GMGN ids | `route.rs:35-67` | DECISIONS 42 | **`RouteHist` row 12 → 13 wide** | a v9 checkpoint fails to load unless the reader tolerates width 12 |
| 6 | `preconf.rs` row for `GMgnVFR8` | `preconf.rs:240-379`, `decode.rs:1619-1632` | DECISIONS 42; the module is LaunchLab-anchored (§6) | none | one `tx_message` parse per GMGN pump frame |
| 7 | consistency gate | `score.rs:3686-3757` `wallet_gate` | RECOMMENDATIONS C.1 `:10-21`; step 18 `luck.py:50-59` | none (`WalletGate` is `#[serde(default)]`, `score.rs:3546-3547`) | ring cap 50 (`config.rs:76`) [open] |
| 8 | lower-bound tier; tiers seen / probation / listed / act now | `score.rs` `wallet_gate`; `registry.rs:1749-1803`, `:2015-2059` | RECOMMENDATIONS C.6 `:137-146`; `luck.py:58-59` | registry.json gains defaulted fields | the ranking key changes the top-500 cut |
| 9 | demotion / hysteresis | `registry.rs` entry state | C.6 `:143`: "design proposal — not measured" | `tier_since` field | must be declared before it is coded |
| 10 | restart from the read-only archive | `main.rs:439-518`, `config.rs:564-591` | PHASE2_START_HERE `:12-13` | — | resuming `scorer/out/` by accident |

Compile: `cargo test --jobs 2` in `scorer/`, one cargo at a time, never while `bot/` compiles (§11).

## 1. `ws.rs` — the subscribe request

**Today** [measured]: `transaction_subscribe` (`ws.rs:228-250`) builds the `transactionSubscribe` JSON-RPC with
`"encoding": "base64"`, `"transactionDetails": "full"`, `"showRewards": false`, `"maxSupportedTransactionVersion": 0`
(`:245`). Both feeds use it: pump.fun `subscribe_request` (`:254-257`), LaunchLab `launchlab_subscribe_request`
(`:262-266`), listed by `subscribe_requests` (`:270-276`). Tests pinning the `0`: `two_subscriptions` freezes the whole
pump.fun request text with `"maxSupportedTransactionVersion": 0` (`:864-876`, asserted byte-identical at `:880,882,887`)
and asserts `opts["maxSupportedTransactionVersion"] == 0` for LaunchLab (`:895`).

**New behaviour**: `:245` → `"maxSupportedTransactionVersion": 1`, the JSON **integer** 1, not a string
[doc `program/facts/runtime_rules.md:561-563`, quoting solana.com]. Nothing else in the request moves.

**Test**: flip the frozen block and `:895` to `1`; add to `endpoint_and_request` (`:846-857`)
`assert!(req.contains("\"maxSupportedTransactionVersion\":1"))` and `!contains(…:0)`.

**What the wire returns** [measured `TX_VERSION_1_BLINDNESS.md:18-29`]: base64 at version 0 → `transaction: {}` (no body,
no meta, no version) for every v1 transaction, 111 of 9,375 in 150 s; base64 at version 1 → an 824-byte body beginning
`81 01 …` with meta, inner instructions and logs. RPC side (the bot's backfill; the scorer makes no RPC calls — no
`getTransaction` outside test fixtures [measured, grep `scorer/src`]): `getTransaction` at version 0 fails on a v1
transaction with `-32015`, one v1 transaction fails a whole `getBlock`, `getSignaturesForAddress` lists v1 normally
[doc `runtime_rules.md:564-567`]; a version-1 JSON response carries `message.transactionConfig` and `meta.costUnits`:
`"transactionConfig":{"priorityFee":null,"computeUnitLimit":160000,"loadedAccountsDataSizeLimit":67108864,"heapSize":null}`,
`"costUnits":7281` [measured, `target_wallet/target_bodies/bodies.jsonl`, first `"version":1` line of 19,722].

**Risk**: ship 1 and 2 together. A v1 body reaching the current `read_prefix` is dropped with `payer_parsed = false`
(`decode.rs:1226-1230`) while its events still decode from `meta` — silently, with no fee payer, no key list, no route.

## 2. `decode.rs` — the v1 envelope in `read_prefix` / `tx_prefix`

**Today** [measured `decode.rs:1029-1061`]: `read_prefix` reads a shortvec **signature count first** (`:1030`), skips
`count × 64` (`:1031`), then the first message byte: high bit set → `version = byte & 0x7f`, `v != 0 → None`
(`:1033-1037`); legacy otherwise (`:1041-1045`); then the header, the static-key shortvec (cap 256, `:924`), the keys.
`TxPrefix { payer, static_keys, signatures, version: Option<u8> }` (`:928-934`); `tx_prefix` (`:1066-1068`) runs on every
frame (`:880-882`); `full_keys` (`:1207-1220`) appends `meta.loadedAddresses`. Module comment: "only 0 is supported" (`:33-34`).

**Why v1 fails before the version check** [measured]: a v1 body starts `81 01` [doc `TX_VERSION_1_BLINDNESS.md:25`].
`shortvec` (`:1006-1016`) reads `0x81` as "1, continue", `0x01` as the next 7 bits → count 129; `take(129 × 64)` fails
on an 824-byte body → `None`. `:1035` is never reached (`bot/facts/terminals.md:52-55` says the same).

**The v1 wire layout** [doc `program/facts/runtime_rules.md:522-538`, quoting solana.com/docs/core/transactions/versioned-transactions]:

| field | size | note |
|---|---|---|
| `0x81` | 1 | version prefix, first byte of the whole transaction |
| `header` | 3 | `[required signatures, readonly signed, readonly unsigned]` |
| `config_mask` | 4 | u32 LE bitmask of the config values present |
| `recent_blockhash` | 32 | |
| `num_instructions` | 1 | fixed-width u8, max 64 |
| `num_addresses` | 1 | fixed-width u8, max 64; **all inline, no lookup tables** |
| `addresses` | N × 32 | |
| `config_values` | 0–20 | one value per set bit, in bit order: bits 0–1 priority fee **u64 = total lamports** (both bits set together), bit 2 CU limit u32, bit 3 loaded-data limit u32, bit 4 heap u32; unknown bits rejected (`:540-545`) |
| `instruction_headers` | N × 4 | `program_id_index u8, num_accounts u8, data_len u16 LE` |
| `instruction_payloads` | variable | per instruction: account indices, then data |
| `signatures` | N × 64 | **at the tail, no length prefix**; count = `header[0]` |

Counts are fixed-width u8, not shortvec; instructions are a run of headers then a run of payloads (`:535-538`).
ComputeBudget instructions in v1 are no-ops (`:551-554`); JSON shows the budget as `message.transactionConfig` (`:568-570`).

**How the compute budget is read today**: it is not. Nothing under `scorer/src` references the ComputeBudget program,
`cu_limit`, `priority_fee` or `transactionConfig` [measured, grep]; `Meta` reads `err / innerInstructions / logMessages /
preBalances / loadedAddresses / preTokenBalances` only (`decode.rs:608-624`). The v1 config must be **walked past**;
nothing needs to read it. Optionally keep it on `TxMessage` as `config: Option<TxConfig>` for the recorder
(RECOMMENDATIONS C.2 item 1 wants rows to carry the transaction version, `RECOMMENDATIONS.md:39-40`).

**New behaviour**, `read_prefix`: peek the first byte **before** the shortvec. `0x81` → header (3), `config_mask` (4),
skip blockhash (32), `n_ix` (1), `n_addr` (1) with `n_addr == 0 || n_addr > 64 → None`, `n_addr` pubkeys; return
`TxPrefix { payer: addresses[0], static_keys: addresses, signatures: header[0], version: Some(1) }`, the header and the
mask (`tx_message` needs it), reader left at `config_values`. Any other first byte → the existing path. `full_keys`
needs no change (a v1 `loadedAddresses` is absent or empty). Update `:31-40` and the `version` doc (`:932-933`).

**Test** (beside `message()` at `:2113-2129`): add `message_v1(sigs, keys, mask, ixs)` serialising the table; then
`tx_prefix(v1)` → `payer == keys[0]`, `static_keys == keys`, `signatures == sigs`, `version == Some(1)`; **flip** the
assertion at `:2153-2155` (`v1[65] = 0x81 … "version 1 is unsupported"` — a v0 body with one byte overwritten, not a v1
layout) to `is_some()` on a real `message_v1`; defensive: `81 01` + 10 bytes, `num_addresses` 0 or 65, mask bit 5, a
body cut inside the addresses → all `None`, never a panic; the three v0 fixtures still read `Some(0)` (`:2142-2150`).
Real fixture [open]: no raw base64 v1 body exists in the tree (`bodies.jsonl` is JSON-encoded; `tx_version_1/
ws_version_test.py` saved nothing). One `getTransaction(encoding=base64, maxSupportedTransactionVersion=1)` on a
`"version":1` signature from `bodies.jsonl` would give `tests/fixtures/trade_v1.json`; its credit cost is not
established here — ask before spending.

**Risk**: hot path, same byte count as v0 up to the keys; the silent failure mode is `config_values` sizing (§3), which
the prefix does not reach. Add `prefix_v1` / `prefix_failed` counters (§4) so a regression is a number.

## 3. `decode.rs` — `tx_message` for v1

**Today** [measured `decode.rs:1127-1190`]: skip 32 (blockhash), shortvec `n_ix ≤ 64` (`:1077`), per instruction
`program_id_index u8`, shortvec accounts ≤ 256, shortvec data ≤ 1,232 (`:1137-1152`); **`if prefix.version.is_some()`**
read address-table lookups (`:1155-1174`) — with `Some(1)` it would read tables that do not exist; then "anything left
means the layout was misread" (`:1176-1178`) and the index range check (`:1179-1183`). Called once per LaunchLab frame,
never on the pump.fun hot path (`:1350-1354`), and by `preconf::leg` via `launchlab_preconf` (`:1619-1632`).

**New behaviour** for `version == Some(1)`: (a) `config_values`: bits 0–1 together → 8 bytes, bit 2 → 4, bit 3 → 4,
bit 4 → 4, any bit ≥ 5 → `None`; (b) `n_ix` 4-byte headers, then `n_ix` payloads of `num_accounts + data_len` bytes, into
the existing `CompiledIx`; (c) `lookups = Vec::new()`; (d) skip `header[0] × 64` signature bytes; (e) the existing
"nothing left" and range checks (against `n_addr`). Change `:1155` to `== Some(0)`. Do not skip the blockhash twice.

**Test**: `tx_message(message_v1(..))` with two instructions of different sizes → same order, `lookups.is_empty()`,
`version == Some(1)`; one trailing byte, a `data_len` past the end, an account index `≥ n_addr` → `None`; a mask with
bits 0–1 and 2 (12 config bytes) parses, the same body minus those 12 bytes → `None`. Keep
`the_hops_of_a_route_are_paired_with_their_account_blocks` (`preconf.rs:838`) green (v0 via `whole_message`, `decode.rs:3147`).

**Risk**: only LaunchLab frames and the preconf audit run this, so a mistake shows as `preconf_refused` /
`ll_key_index_out_of_range`, not as lost pump rows. GMgnVFR8 and GMGNreQc already emit v1 (2 and 6 of 450 bodies)
[doc `gmgn_verified.json`, via `bot/facts/terminals.md:57-58`].

## 4. Make an empty body visible

**Today** [measured]: a notification whose `transaction.meta` is `None` returns `Parsed::Ignored` (`decode.rs:863-865`);
the pipeline only `debug!`s it (`pipeline.rs:149`). That is the path every v1 frame took for the whole recording, which
is why `decode fail` and `unresolved` read 0 [doc `TX_VERSION_1_BLINDNESS.md:27-29`].

**New behaviour**: return `Parsed::NoBody { signature }`; count it into a new `Metrics.frames_no_body` (counters live at
`metrics.rs:21-109`), print it in the status line (`watchdog.rs:133`), warn when non-zero: with change 1 in it must stay
0, so any value means the subscription fell back to v0 or the frame changed. Add `prefix_v1` / `prefix_failed` beside
`decode_failures`. **Test**: a notification with `"transaction": {}` (copy `:2267`, drop `meta`) → the new variant.
**Risk**: none; the bot mirrors the counter.

## 5. `route.rs` — split the two GMGN ids

**Today** [measured `route.rs:35-67`]: `LABELS: [&str; 12]` ends with `"unknown"`, `UNKNOWN_BUCKET = LABELS.len() - 1`
(`:50`); `KNOWN_IDS` maps **both** `GMgnVFR8…` (`:63`) and `GMGNreQc…` (`:64`) to bucket 8 `"gmgn"`; `bucket_of`
(`:81-86`), `label_of` (`:94-100`). `RouteHist { known: [u32; LABELS.len()], other, other_id, other_votes }` (`:106-113`)
serialises as `RouteRow([u32; LABELS.len()], u32, Pubkey, u32)` (`:116`) — a **fixed-length array in every `WalletAcc`
/ `CreatorAcc` row of `state.json`** (`score.rs:2096`, `:2153`). Tests: `known_ids_map_to_their_labels` asserts
GMGNreQc → `"gmgn"` (`:315`); `histogram_is_bounded…` pins `size_of::<RouteHist>() == 4 × 12 + 4 + 32 + 4` (`:349`) and
the row text `[[1,4,0,0,0,0,0,0,0,0,0,1],5,"…` (`:352`).

**The two ids** [doc `DECISIONS.md:209-217`; `gmgn_verified.json:9,19-29`]: `GMgnVFR8…` = `gmgn-pump-fun`, a thin
pump.fun curve proxy, SOL only, 272/290 (93.8%) of the follow list's gmgn pump-curve trades; `GMGNreQc…` =
`gmgn-solana-dex-swap`, a multi-venue aggregator, 65.6% of its traffic never touching pump.fun.

**New behaviour**: keep bucket 8 `"gmgn"` for `GMgnVFR8…` (it is 93.8% of what the recorded bucket holds, so old
histograms keep their meaning); add `"gmgn-swap"` for `GMGNreQc…` **appended after `"unknown"`** as index 12; make
`UNKNOWN_BUCKET` a fixed `11` with a test `LABELS[11] == "unknown"`. Appending keeps every old row's positions valid.
Make the reader width-tolerant: `RouteRow`'s first field becomes `Vec<u32>`, `From<RouteRow>` copies into `[u32; 13]`
padding the tail with 0 and refusing a width above 13; writing stays 13-wide. No checkpoint version bump is needed
(migrations key on the version, `report.rs:1144`, `engine.rs:894-896`); a bump to 10 with the same padding is the
alternative.

**Test**: `label_of(GMgnVFR8) == "gmgn"`, `label_of(GMGNreQc) == "gmgn-swap"` (update `:315`); the `:349` size and
`:352` text at 13; a literal 12-wide row `[[1,4,0,0,0,0,0,0,0,0,0,1],5,"<key>",1]` reads back with `known[11] == 1`,
`known[12] == 0`; a 14-wide row is refused. Regression net: `wallet_rows_carry_the_gate_block…` (`score.rs:5639`) and
the ignored `a_real_v8_checkpoint_round_trips_through_v9` (`scorer/CLAUDE.md:153`).

**Risk**: the one format change here. Without the tolerant reader `load_checkpoint` rejects the archived v9 `state.json`
(serde will not read a 12-element array into `[u32; 13]`) and the run cannot resume. Rehearse on the copy (§10).

## 6. `preconf.rs` — a row for `GMgnVFR8`

**Today** [measured]: the module is the **LaunchLab** pre-confirmation contract (`preconf.rs:1-35`): `leg()` anchors on
`launchlab::program_id()` (`:443-447`), `q` = lowest index of the LaunchLab program in the account array (`:13-16`), the
only caller is `launchlab_preconf` from the LaunchLab event walk (`decode.rs:1530`, `:1619-1632`). `ROUTERS: [RouterRow;
14]` (`:240-379`) — `program, name, layout, gate, side, size` (`:227-235`) — has one GMGN row: `GMGNreQc…` `"gmgn"`,
`Router::Compact` (`(q+7, q+10, q+11)`, `:142-143,156`), `gate: Disc(f8c69e91e17587c8)` (`:384`), `side: GmgnMints`
(`ta[3] == base` buy, `ta[1] == base` sell, `:172-173`, `:628`), `size: DeclaredSellAt(8)` (`:276-284`) — an upper bound
only (`:184-186`, `:573-577`), as DECISIONS 42 `:219` says. `Router` offsets: Verbatim `(4,9,10)`, Wide `(5,10,11)`,
Compact `(7,10,11)`, Padre `(1,8,9)`, Embedded (`:137-161`). No `GMgnVFR8` row; it was never seen off the pump.fun curve
(`gmgn_verified.json:27`).

**What the row needs** [doc `DECISIONS.md:212-216`; `gmgn_verified.json:66-151`]: 24 data bytes, 18 accounts in pump's
IDL order — mint 2, bonding curve 3, user ATA 5, user = fee payer 6 (707/707); buy disc `66063d1201daebea`, `u64@8` =
SOL in, fee-inclusive (`max_sol_cost = @8 + 1`, 513/513), `u64@16` = min tokens out; sell disc `33e685a4017f83ad`,
`u64@8` = exact tokens (194/194, never clamped), `u64@16` = min SOL out. **Trap**: the buy discriminator is pump.fun's
own with the argument meaning reversed → route by program id first. 721/722 use no lookup tables; 0/450 transactions put
a pump instruction top-level.

**New behaviour** — stated plainly: a `GMgnVFR8` row in the *current* table would **never fire** (the table is consulted
on LaunchLab legs only, and `GMgnVFR8` never touches LaunchLab). Two ways to satisfy DECISIONS 42:
- **(a) recommended** — add `venue: Venue` to `RouterRow` (LaunchLab for the 14 rows), pass the anchor program into
  `leg()`, and add a pump-side caller in `decode_events` for a pump frame whose `route_of` (`decode.rs:766`) is
  `GMgnVFR8`: parse `tx_message` for that frame only (3.3% of hot buys [doc DECISIONS 41 `:206-207`]) and write
  `preconf_*` onto the row as LaunchLab rows do (`recorder.rs:1453-1456`). New `Router::PumpIdl` with absolute offsets
  (curve 3, mint 2, user 6); two rows gated `Disc(66063d…)` / `Disc(33e685…)`; side from the discriminator; buy size
  → new `SizeRule::ExactSolAt8` (**exact**, lamports, fee-inclusive), sell → `ExactAt8`, no bracket. This is what the
  row is for: measuring on live rows how often a bytes-only decoder has side and size right (`preconf.rs:5-9`).
- **(b)** leave `preconf.rs` LaunchLab-only, keep the layout in the bot's tier-2 (`bot/facts/terminals.md`), and log in
  `docs/DECISIONS.md` that 42's row is satisfied by the bot. Zero scorer cost, no live measurement.

**Test**: extend `the_router_table_parses_and_keeps_its_offsets` (`:724`); a synthetic GMgnVFR8 buy
(`66063d1201daebea ‖ u64 900_000_000 ‖ u64 4_680_124_192_919`, 18 keys, mint at 2, curve at 3 — the worked example at
`gmgn_verified.json:112`) → `Buy`, `Exact(900_000_000)`, `base_mint == keys[2]`, `pool == keys[3]`; the same bytes under
the pump.fun program id → unknown (the trap); a sell → `Exact(tokens)` with the `balance` closure never called; the 14
LaunchLab rows unchanged (`:746`). **Risk**: (a) adds one bounded, counted parse per GMGN pump frame.

## 7. `score.rs` — the consistency gate

**Today** [measured `score.rs:3686-3757`]: `wallet_gate(os, crowd, creation_buys)` runs over the ring **without** age-0
triggers (`:3934-3939`) and decides in order (`:3741-3755`): `creation_buys > 0 → CreationBuyer`; `dev_side_mints ≥ 3
&& share ≥ 0.5 → DevSide` (`:86-87`); `excess_mints < 5 → Thin` (`GATE_MIN_MINTS`, `:83`); `own_mints ≥ 3 && own20 ≤ 0
→ BuysTops` (`:85`); `excess ≤ 0 → CrowdRider`; `excess − 1.96·SE > 0 → Leader` else `Unseparated` (`GATE_Z`, `:90`).
`same_entity` is decided across wallets afterwards (`:3684-3685`). `WALLET_GATES_DEF` (`:95`) is the printed text;
`WalletVerdict` (`:3509-3521`), `is_listable` = Ungated | Leader | Unseparated (`:3540-3542`); `WalletGate`
(`:3548-3571`) is `#[serde(default)]`, so new fields default when an older `registry.json` is read.

**The record that lets the gate split a wallet's own history** [measured `WalletOutcome`, `:394-478`]: `slot` (`:395`)
to order, `mint` (`:396`) to average per coin, `t1` (`:400`) = the **position-1 flip at 1 SOL**, net of 1.25% per side
and the study tips (`EXIT_DEF`, `:127`: "flip = sell at the end of s + 1"), `age` (`:420`) and `ext.policy_gen` for
the context filter (`crowd_cell`, `:3587-3590`: `age == 0 || policy_gen < 2 || venue != PumpCurve → None`). The ring
holds the last **50** outcomes (`MAX_OUTCOMES`, `config.rs:76`); the all-time `History` (`:1282`) keeps sums, not halves.

**Definition as the study computed it** [measured `results/18_wallet_luck/luck.py:50-59`,
`05_consistency_gate/consistency.py:48-54`]: rows lane W, age ≥ 1, size ≥ 0.5 SOL, with a flip; ≥ 5 distinct coins;
triggers sorted by slot, split by **trigger count** at `h = (n + 1) / 2` (first half gets the odd one); per half the
mean over coins of the per-coin mean flip; **consistent ⇔ both half means > 0** (a coin may sit in both halves).
C.1 declares it (`RECOMMENDATIONS.md:18-21`): min 5 prior coins with context-bearing triggers; each half net positive at
the 1 SOL flip at position 1; "after the deployed gates". Held out: lane W +0.0670 ± 0.0022 (1,443 wallets, 84%
positive) vs −0.0095 ± 0.0009 (`:14-17`); step 18 G1 +0.0525 ± 0.0013 vs NOT consistent −0.0083 ± 0.0005 (`RESULT.md:30,39`).

**New behaviour**: in `wallet_gate`, after `CrowdRider`, before `Leader / Unseparated`: over the rows with
`crowd_cell(o).is_some()` (the set `Thin` counts), sort by `slot`, split at `(n + 1) / 2`, per-half per-coin means of
`t1`, `cons = e1 > 0 && e2 > 0`; store `cons_half1: Option<f64>`, `cons_half2`, `cons_triggers: u32`, `consistent:
bool` on `WalletGate`; new `WalletVerdict::Inconsistent` (not listable). Every other threshold stays. Write the sentence
into `WALLET_GATES_DEF`. Declare in `docs/DECISIONS.md` before the first run: the gate runs over the ring's ≤ 50
context-bearing triggers, and the SE convention of §8.

**Test** (beside `the_gates_fail_in_their_documented_order`, `:5690-5734`, with `gate_ring`): first half `t1 < 0`,
second `> 0` → `Inconsistent`; both positive → `Leader`; 9 triggers on 5 coins split 5/4 by trigger count (assert the
halves); age-0 rows excluded; the order test gains the new step; `wallet_rows_carry_the_gate_block…` (`:5639`) reads
an old `WalletGate` JSON without the fields.

**Risk** [open]: the study's prior history was every trigger before the median slot; the ring caps it at 50, so a busy
wallet is judged on its *last* 50. Not measured; count listed wallets with `acc.count > MAX_OUTCOMES` (`:3957`).

## 8. `score.rs` / `registry.rs` — the lower bound and the tiers

**Today** [measured]: `rank_key` (`registry.rs:689-694`): a gated `Leader | Unseparated` wallet ranks by `excess_lb`
(crowd-adjusted, z 1.96, `score.rs:3720`), everything else by `follow_score` (`score.rs:2527-2534`, def `:2507`).
`Group::of` (`registry.rs:1762-1779`) → `Leader` (≥ 30 coins, `GATE_MEASURED_MINTS` `:84`) / `LeaderProvisional` /
`Unseparated`, else `Stable / Confirmed / Provisional`; `tier()` 0–4 (`:1795-1803`). `follow_list` (`:2015-2059`)
drops excluded, rejected/ungated, dormant, negative-class, under-followers entries, sorts tier → role → `rank_key` →
address, cuts to `follow_top` (default 500, `config.rs:625-626`); `write_follow_list` (`:2247`) / `follow_csv`
(`:2728`) run every report round (`report.rs:811-815`; 15 min, `config.rs:300-302`). The class `hot / strict` is
`n ≥ 2 && mints ≥ 2 && f5_median ≥ 1.0 && hit ≥ 0.5` (`score.rs:3963-3971`, `HIT_PX 1.10` `:78`) — the rule the
recorder writes as the row's walk-forward `hot` flag (`recorder.rs:1096`). `per_mint_mean` (`:3665-3681`) uses the
**sample** SD (`k − 1`).

**Definition as computed** [measured `luck.py:55-59`]: `n` = distinct coins; `edge` = mean of per-coin mean flips;
`SE = pstdev(per-coin means) / sqrt(n)` (**population** SD); `lcb ⇔ n ≥ 10 && edge − 2·SE > 0`. Held out: G2
+0.0651 ± 0.0018 (553 wallets, 92% positive); G3 (consistency AND lower bound) +0.0656 ± 0.0018, 540 wallets
(`RESULT.md:33,36`); 493 without dev-side "fits the 500-address pre-confirmation cap" (`RECOMMENDATIONS.md:141`).

**The tiers, all thresholds declared in C.6** [doc `RECOMMENDATIONS.md:137-143`]:

| tier | rule | what decides it in the scorer |
|---|---|---|
| seen | < 5 coins with context-bearing buys | `Thin` — never listed |
| probation | ≥ 5 coins AND consistent AND passes the deployed gates | verdict ∈ {Leader, LeaderProvisional, Unseparated} after §7 |
| listed | probation AND ≥ 10 coins AND `edge − 2·SE > 0` | new `WalletGate { edge_coins, edge_mean, edge_se_pop, edge_lb2 }` |
| act now | listed (or probation) wallet HOT at the buy: ≥ 2 earlier buys in its ring, median next-5-slot net buying ≥ 1 SOL, price ≥ 1.10× after 5 slots on ≥ half | `class ∈ {hot, strict}` on the entry, refreshed each report round — the bot reads a ≤ 15-min-old flag, the study's was at trigger time [open] |
| demoted | LB over the recency-weighted ring ≤ 0, or consistency fails on the latest two halves → probation | **design proposal, not measured** → §9 |

C.6 `:143` says "the scorer's 48 h half-life": the ring's recency weight is **24 h** (`RECENCY_HALF_LIFE_SLOTS =
216_000` at 2.5 slots/s, `config.rs:73-74,111`); 48 h is the follow score's decay on hours since seen (`score.rs:2502`).
The C.6 lower bound is on unweighted per-coin means (`luck.py`); §9 must say which the demotion reads.

**New behaviour**: compute `edge_coins / edge_mean / edge_se_pop / edge_lb2` in `wallet_gate` over the §7 rows
(per-coin means of `t1`, population SD, fixed factor 2); add `Group::Listed` (tier 0) and `Group::Probation` (tier 2)
to `registry.rs:1749-1759`, `name()`, `tier()`; `Group::of` → `Listed` when every gate passed and `edge_lb2 > 0 &&
edge_coins ≥ 10`, else `Probation`; `rank_key` for both = `edge_lb2` ("rank by the lower bound, not the mean",
`RECOMMENDATIONS.md:145-146`); creators keep `follow_score`. Add `tier` to `FollowEntry` (`:1937`) and `follow_csv`;
`bot_hints` keeps its shape; `follow_top` stays 500 (CLAUDE.md §3.1). Keep `excess_lb` computed and reported (it is the
confirmed `crowd_rider / leader` gate, C.1 `:28-29`); it no longer ranks.

**Test**: 10 coins at +0.05 and one at −0.02 → `edge_coins 11`, `edge_lb2 > 0`; 9 coins → never `Listed`; SE equals
`pstdev/sqrt(n)` on a hand-computed 3-coin case; `follow_list` orders `Listed` before `Probation`, ranks two `Listed`
by `edge_lb2` not `follow_score`, counts gain `listed / probation`, `follow_top 2` cuts after ranking (`:3341-3354`).

**Risk**: the order changes, so the top-500 membership changes; the pre-confirmation list is rebuilt from this file each
round (PHASE2_START_HERE `:30-31`), so churn costs re-subscriptions. §9 damps it.

## 9. Demotion and hysteresis — declare, then code

C.1: "admission and demotion hysteresis declared before the next recording (not the DESIGN.md spec, which failed
review)" (`RECOMMENDATIONS.md:19-21`); C.6's demotion row is "design proposal — not measured" (`:143`); CLAUDE.md §3.1
forbids the DESIGN.md spec. So: write the rule into `docs/DECISIONS.md` with fixed numbers, then implement it verbatim.
Candidate from C.6: demote when the lower bound over the ring ≤ 0 or consistency fails on the latest two halves; back
to `probation`; returns only by passing every gate again. Minimal state `RegistryEntry { tier, tier_since_slot }`
(defaulted on read); minimal hysteresis to declare: admission to `listed` and demotion each need the rule on two
consecutive report rounds. No measured number stands behind any of this [open].

## 10. Restart from the archived checkpoint without touching it

**Facts** [measured]: `<out-dir>/state.json` resumes automatically (`main.rs:7-8`; `--resume` is a no-op,
`config.rs:570-573`); `--fresh` moves it aside (`:574-578`); `--import-checkpoint PATH` merges another file after the
resume and records `(saved_at, last_slot)` so a repeat is skipped (`:579-585`, `main.rs:525-538`); the registry is
`<out-dir>/registry.json` + `registry_archive.jsonl` (`registry.rs:2334-2337`), loaded before the checkpoint and merged
into the books (`main.rs:12-15`, `:367-368`, `:415-422`); `load_checkpoint` reads the version from the first 32 bytes,
accepts 3..=9, parses the whole file with `serde_json::from_reader` (`report.rs:1129-1143`), and on a migration
**copies `state.json.v<N>.bak` beside the source** — a failed copy is logged, never fatal (`:1144-1151`, `:1168-1186`).
The credit meter is carried (`metrics.carry`, `main.rs:468`); a carried meter at or above `--credit-budget` **refuses to
start** unless the budget is explicit (`main.rs:497-516`). The default out dir is `out` (`config.rs:565-566`) and
`scorer/out/state.json` still exists (468,024,134 B, same stamp as the archive) [measured `ls`].

**The archive** [measured]: `study_archive/state/` is `dr-xr-xr-x`, files `-r--r--r--`: `state.json` 468,024,134 B
(`{"version":9,"saved_at":"2026-09-16T17:52:16…","last_slot":447583931,"credits_used":6111337.86,…`), `registry.json`
8,039,435 B, `registry_archive.jsonl` 11,479,593 B; checksums in `study_archive/state.sha256`. Last live command
(`study_archive/logs/run_forever.log`, last start line): `target/release/pump-scorer --venue pump,launchlab
--quote-prices prices/latest.json --credit-budget 9000000 --dev-trigger-no-buy --record-custom-quote
--record-triggers out/rows --record-keep 168 --backfill-rows out/rows`.

**Procedure** (nothing writes under `study_archive/`):
1. `cd ~/HFT_system/scorer && mkdir out_v1` — a **new** out dir. Never run with the default `out`: it would resume and
   overwrite `scorer/out/state.json` at the first 10-min checkpoint (`config.rs:308-309`).
2. `cp ../study_archive/state/{state.json,registry.json,registry_archive.jsonl} out_v1/` then verify:
   `cd out_v1 && sha256sum -c <(grep -E 'state.json|registry' ../../study_archive/state.sha256)`. (Alternative:
   `--out-dir out_v1 --import-checkpoint ../study_archive/state/state.json` reads the read-only file, but a future
   migration would try to write `state.json.v9.bak` into the read-only directory — logged, not fatal — and the registry
   still needs copying.)
3. Rehearse the new reader on the copy **before** streaming: `PUMP_SCORER_V8_FIXTURE=out_v1/state.json cargo test
   --jobs 2 -- --ignored a_real_v8_checkpoint_round_trips_through_v9` (`scorer/CLAUDE.md:153`) or an equivalent ignored
   test for the 13-wide route rows (§5). Loading 468 MB of JSON holds the books in memory — the same books ran live on
   this box — so nothing else heavy at the same time (no bot compile; `memguard.sh` up, PHASE2_START_HERE `:35-36`).
4. Start: `target/release/pump-scorer --out-dir out_v1 --log-dir logs_v1 --venue pump,launchlab --quote-prices
   prices/latest.json --credit-budget <N> --dev-trigger-no-buy --record-custom-quote --record-triggers out_v1/rows
   --record-keep 168`, with `<N>` **explicit and above 6,111,338** (the carried meter; the pump,launchlab default is
   41,800,000, `config.rs:39`); `--follow-top` stays at its default 500. Drop `--backfill-rows` unless the books show
   unfilled `own20` / `creator` (idempotent, `backfill.rs:1-12`); if needed point it at `../study_archive/rows`
   (it only reads, through `gzip -dc`).
5. Expect `resumed checkpoint: wallets …, creators …, rings …, credits 6,111,337, last slot 447583931` (`main.rs:459-467`)
   and, for the first hours, a list driven by rings decayed by the ~3-day gap (24 h half-life → ~1/8 weight; entries
   idle, not dormant, until 168 h, `config.rs:605-609`).
6. The key stays in `scorer/.env`; never print or copy it.

## 11. Compile and test

`cd ~/HFT_system/scorer && cargo test --jobs 2` (writes `target/debug` only; `cargo check --jobs 2`, `cargo clippy
--all-targets --jobs 2 -- -D warnings` likewise) — **one cargo at a time on this box, never while `bot/` compiles**
(`scorer/CLAUDE.md:169`, PHASE2_START_HERE `:35-36`, pinned memory). `cargo build --release --jobs 2` only when green:
it replaces the live binary (`scorer/CLAUDE.md:169`). Order: §5 reader first (it gates the resume), then §2–§4, §7–§8,
then §6; `cargo test --jobs 2` after each.

## 12. The credit meter the bot mirrors

[measured] 20 credits per MB streamed (2 per 0.1 MB), 1 per connection (`config.rs:45-48`); `credits_this_run = bytes ×
20 / 1e6 + connections` (`metrics.rs:244-248`); `credits()` adds the carried micro-credits (`:250-253`); `carry` on
resume and per import (`:255-260`); `credits_per_hour` over uptime (`:267-275`). The watchdog stops the run at `credits
>= budget` with "credit budget reached (X of Y credits)" (`watchdog.rs:206-213`) and prints `credits N (per-hour, hours
left)` in the status line (`:55-58,133`); startup refuses an over-budget carried meter (`main.rs:497-516`). Defaults
8,500,000 pump-only, 41,800,000 with LaunchLab (`config.rs:33,39`). The bot's meter: the same shape (constants in one
place, a carried total, a hard stop, a per-hour figure), priced for its own streams (pre-confirmation 10 credits per
message, CLAUDE.md §3.2).

## 13. Open items

- Credit cost of one `getTransaction` for a real v1 base64 fixture (§2) — ask before spending.
- Effect of the 50-trigger ring cap on the consistency gate and the lower bound (§7, §8).
- Whether a report-round-old `class` stands in for the walk-forward `hot` flag in the "act now" tier (§8).
- Hysteresis numbers (§9) — declared in `docs/DECISIONS.md` before the first run, never fitted.
- Which lower bound the demotion reads: unweighted per-coin (the study's) or the 24 h recency-weighted ring (§8).

## 14. Required exports for the bot's per-lead rules (added 2026-09-30, step 3E; the bot reads them, the scorer must emit them)

The bot's priority-fee rule (step 3B, `bot/src/fee_rule.rs`) and per-lead guard rule (step 3E, `bot/src/guard_rule.rs`) key
on how contested a lead's slots usually are. That measure exists only in the study (`research/docs/study_final/results/
21_placement_levers/heldout_arrival_sight.py:155`: per lead, the share of its hot triggers with **≥ 2 non-affiliated rivals in
the trigger slot**, the target removed as a rival; first-half terciles low 0–0.62, mid 0.62–0.80, high 0.80–1.00,
`RESULT_heldout_arrival_sight.md`), not in `scorer/src` (`grep rivals scorer/src`: nothing, 2026-09-30). The bot parses the
two fields below out of `bot_hints` when present (`bot/src/list.rs` `RawHints`) and treats a lead without them as **unknown =
never widened, priced at the fee rule's `unknown_tercile`** — so until the scorer emits them, both rules are inert on every lead.
This is a `scorer/` change (`registry.rs` `bot_hints()`, its own repo, pushed only when the user asks); **not** made here.

| field | type | definition | who reads it |
|---|---|---|---|
| `bot_hints.contention_share` | number in 0..1 | the share of the entry's triggers (over the same trigger set `expected_g_sol_p50` uses) that had ≥ 2 non-affiliated buyers in the trigger slot, the target's own buys excluded | the guard rule's `tercile_bounds` fallback (`guard_rule::resolve_tercile`), recorded |
| `bot_hints.contention_tercile` | `"low"` / `"mid"` / `"high"` | the entry's tercile of `contention_share` **recomputed over the emitted list each report round** (a rank, not a fixed cut), so the terciles stay thirds of the list as it changes | the fee rule's premium (`landing.priority_fee_rule.contention_premium`) and the guard rule's `admit_strangers`, through `IntentPlan.contention` |

Already exported and now read: `bot_hints.expected_g_sol_p50` (SOL, `registry.rs` `units`) — the per-lead guard's size for the
one admitted stranger (`FollowEntry.expected_g_sol_lamports`), and `registry.csv` `side_sol_p50` (SOL) — the side-wallet
volume (`list::side_volumes_from_registry`, since 2026-09-22). A hint of the wrong type reads as absent for that lead; the list
still loads. Any other spelling of the tercile reads as unknown. When the scorer emits the share without the tercile, the bot's
engine bounds (`landing.guard_rule.tercile_bounds`, 0.62 / 0.80) stand in — a fixed cut, which drifts from the study's thirds as
the list changes; the scorer's own tercile is preferred and wins when both are present.

## 2026-10-03 — listing requirements (DECISIONS 92)

`score.rs` `listing_requirements` (after `wallet_gate`, only on a wallet the gates would list): `undecodable` (share of
attributed triggers through `route::BOT_DECODED_BUCKETS` = direct, axiom, padre, pump-mobile, gmgn, under
`--min-decodable-share`, default 0.5), `no_motion` (`motion` false), `not_leader` (`unseparated`). New `WalletVerdict`
variants appended at the end; `WalletGate.decodable_share` (serde default). Flags `--min-decodable-share`,
`--no-motion-gate`, `--allow-unseparated` restore the old rules. Tests: `listing_requirements_drop_undecodable_motionless_and_unseparated_wallets`,
`the_decodable_share_counts_the_routes_the_bot_reads`, config defaults and range; the demotion test runs under
`require_leader: false` and asserts the new default. Dry run on the 2026-09-21 state: `bot/facts/list_audit_2026-10-03/scorer_dry_run.log`.
When the bot's detector learns a new route, add its bucket to `BOT_DECODED_BUCKETS`.
