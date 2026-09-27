# terminals.md — the detector's rules, tier 1 and tier 2 (Phase 2 fact sheet, written 2026-09-19)

Read-only sources, each cited as `path:lines`. Tags: **[measured]** counted from data or code in this tree;
**[doc]** stated by a document in this tree; **[helius]** Helius docs fetched 2026-09-19; **[design]** a decision
already taken (DECISIONS 40–42, ARCHITECTURE §3); **[open]** not established. Byte offsets are into the
instruction's `data`; account indices are into the instruction's own account list (`ta[i]`), 0-based.
Policy in one line [design, `docs/DECISIONS.md:201-208`]: **tier 1 says who and on which venue; tier 2 says side, size
and coin; a trigger tier 2 cannot decode is DISCARDED and counted per terminal — never entered late, never at a default size.**

## 0. What the detector receives

**The pre-confirmation frame** [helius, helius.dev/docs/pre-confirmations/preconf-subscribe, fetched 2026-09-19]
is a binary WebSocket frame: byte 0 `version` u8 (= 1) · bytes 1–8 `slot` u64 LE · 9–16 `tx_index` u64 LE (0 for
BAM) · 17 `status` u8 (0 failed, 1 success, 2 unknown) · 18.. the transaction **in Solana wire format**. There is
**no signature field, no logs, no inner instructions, no meta**. Filters (`accountInclude` ≤ 500, `accountExclude`,
`accountRequired`, `failed`, `includeBam`, `regionInclude`) match **ALT-resolved keys as well as static keys**; no
`maxSupportedTransactionVersion` parameter exists on this method. Helius pre-confirmations are emitted "the instant the
leader executes the transaction" and carry its execution status; BAM ones are emitted before execution and carry none
(status 2); "a preconfirmation is an early signal, not a guarantee" [helius, .../overview]. Our subscription is the
≤ 500-address follow list, not the terminal programs [doc `docs/archive/PHASE2_START_HERE.md:30-31`; cap and 10 credits per
message `research/docs/final_system/STREAM_LIMITS.md:10,22`]. Consequences [design, `docs/ARCHITECTURE.md:41-44`]:
the bot recognises a trade from the top-level instruction bytes alone; a frame with `status = 0` is a transaction that
did not execute on the leader (e.g. a failed multicast copy) and produces no trade; `status = 2` may still fail.

## 1. Envelopes: legacy, v0 and v1 — how instructions and account indices are read

**Legacy / v0, as the scorer reads them** [measured, `scorer/src/decode.rs`]: signatures shortvec (compact-u16,
`decode.rs:1006-1016`) then 64 bytes each (`1030-1031`); the first byte of the message with the high bit set is a
version byte (`byte & 0x7f`, only 0 accepted, `1033-1037`), else it is the first byte of the 3-byte header
`[required signatures, readonly signed, readonly unsigned]` (`1038-1045`); shortvec count of static keys × 32
(`1046-1053`); 32-byte blockhash (`1130`); shortvec of compiled instructions, each `program_id_index u8`,
`shortvec<u8>` account indices, `shortvec<u8>` data (`1131-1153`, caps 64 / 256 / 1,232 at `1077-1083`); v0 only:
shortvec of lookups, each `table 32 B`, `shortvec<u8>` writable indices, `shortvec<u8>` readonly indices
(`1154-1174`). **Every index is into the full key list = static keys ++ loaded writable ++ loaded readonly**
(`1196-1220`, the order `meta.preBalances` uses). In a raw frame the loaded addresses are **not present** — only the
table address and the indices are — so a v0 instruction whose account index ≥ `n_static` needs the table's contents
from a cache [design]; ALT keys can never be signers, and the runtime appends them after the static keys, writable
first [doc `program/facts/runtime_rules.md:507-514`]. Signers = `keys[0 .. header[0]]`; fee payer = `keys[0]`
(`decode.rs:1054-1055`).

**v1 wire layout** [doc `program/facts/runtime_rules.md:522-538`, quoting solana.com]: `0x81` (1) · `header` (3) ·
`config_mask` u32 LE (4) · `recent_blockhash` (32) · `num_instructions` u8 · `num_addresses` u8 (max 64 each) ·
`addresses` N × 32, all inline, **no lookup tables** · `config_values` 0–20 bytes, one per set mask bit in bit order
(bits 0–1 priority fee u64 = total lamports, 2 CU limit u32, 3 loaded-data limit u32, 4 heap u32; unknown bits
rejected, `540-545`) · `instruction_headers` N × 4: `program_id_index u8, num_accounts u8, data_len u16 LE` ·
`instruction_payloads`: per instruction the account indices then the data · `signatures` N × 64 **at the tail, no
length prefix** (count = `header[0]`). Counts are fixed-width u8, not shortvec, and the instructions are split into a
run of headers then a run of payloads. ComputeBudget instructions are no-ops in v1 (`551-554`); JSON responses show the
budget as `message.transactionConfig` (`568-570`). A measured v1 body begins `81 01 …`
[measured `research/docs/study_final/TX_VERSION_1_BLINDNESS.md:25`].

**Where the scorer's parser fails on v1** [measured]: `read_prefix` reads a shortvec signature count *first*
(`decode.rs:1030`), so `81 01` parses as count 129 and `take(129 × 64)` fails — the explicit `v != 0` rejection at
`1033-1037` is never reached. The bot must therefore **dispatch on the first transaction byte before anything else**:
`0x81` → v1 layout above; otherwise shortvec signatures, then message byte `0x80` → v0, `< 0x80` → legacy.
Every subscription and fetch must ask for version 1 (`TX_VERSION_1_BLINDNESS.md:67-72`); a version-0 subscriber gets an
empty frame (`:25-29`). GMgnVFR8 and GMGNreQc already emit v1 (2 and 6 of 450 bodies each,
`research/docs/verified/gmgn_verified.json:201,218`); the target sends 80% v1 (`TX_VERSION_1_BLINDNESS.md:44-45`).

## 2. Constants

| what | value | source |
|---|---|---|
| pump.fun bonding curve `PUMP` | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `research/docs/idls/pumpfunbondingcurve_idl:2` |
| PumpSwap AMM `PAMM` | `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` | `research/docs/idls/pumpfunammprogram_idl:2` |
| pump fee program | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | IDL `:1118` |
| Token / Token-2022 | `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` / `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | IDL `:2185,2324` |
| WSOL (what the scorer treats as SOL, with the zero key) | `So11111111111111111111111111111111111111112` | `scorer/src/decode.rs:77-82,178` |
| Axiom router | `FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9` | `research/docs/verified/axiom_verified.json:3` |
| Padre `terminal-proxy` | `term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3` | `padre_verified.json:3` |
| pump.fun mobile proxy | `6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB` | `pumpfun_mobile_verified.json:3` |
| GMGN pump proxy (`gmgn-pump-fun`) | `GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb` | `gmgn_verified.md:13` |
| GMGN aggregator (`gmgn-solana-dex-swap`) — DISCARD | `GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1` | `gmgn_verified.md:14` |
| Jupiter v6 / DFlow / bloom / OKX / Photon / Mayhem — DISCARD | `JUP6Lk…VTaV4` / `DF1ow4…27QBH` / `b1oomGGq…afWW1` / `proVF4p…CX3u` / `BSfD6SHZ…1mrRW` / `MAyhSm…MD4e` | `scorer/src/route.rs:54-67`, `scorer/src/preconf.rs:364` |

Anchor discriminators (`sha256("global:<name>")[..8]`, recomputed in `program/facts/pump_wire.md:93-97`; IDL byte
arrays converted at `pumpfunbondingcurve_idl:307,941,3751,2060,2235`; AMM `:504,935,3257`):

| instruction | disc | args after the 8-byte disc |
|---|---|---|
| PUMP `buy` | `66063d1201daebea` | `amount u64@8` (**tokens out**), `max_sol_cost u64@16`, `track_volume` trailing optional 1 byte |
| PUMP `buy_exact_sol_in` | `38fc74089edfcd5f` | `spendable_sol_in u64@8` (**SOL, fees deducted from it**), `min_tokens_out u64@16`, trailing optional byte |
| PUMP `sell` | `33e685a4017f83ad` | `amount u64@8` (tokens), `min_sol_output u64@16` — 24 bytes |
| PUMP `buy_exact_quote_in_v2` | `c2ab1c46684d5b2f` | `spendable_quote_in u64@8`, `min_tokens_out u64@16` (IDL `:508,901-907`) |
| PUMP `sell_v2` | `5df6823ce7e940b2` | `amount u64@8`, `min_sol_output u64@16` (IDL `:3911,4290-4296`) |
| PUMP `buy_v2` | `b817ee6167c5d33d` | USDC-quoted; out of scope (`axiom_verified.json:22`) |
| PUMP `create` | `181ec828051c0777` | `name` string, `symbol` string, `uri` string, `creator` pubkey (IDL `:2213-2229`) |
| PUMP `create_v2` | `d6904cec5f8b31b4` | same four, then `is_mayhem_mode` bool, `is_cashback_enabled` OptionBool (IDL `:2424-2451`) |
| PAMM `buy` | `66063d1201daebea` | `base_amount_out u64@8`, `max_quote_amount_in u64@16`, `track_volume` (AMM IDL `:900-910`) |
| PAMM `buy_exact_quote_in` | `c62e1552b4d9e870` | `spendable_quote_in u64@8`, `min_base_amount_out u64@16` (`:1331-1337`) |
| PAMM `sell` | `33e685a4017f83ad` | `base_amount_in u64@8`, `min_quote_amount_out u64@16` (`:3576-3582`) |

`OptionBool` is the IDL struct `{ bool }` — one trailing **optional** byte (`00`/`01`); absent = false. Measured data
lengths: `buy_exact_sol_in` 24 bytes on 1,488 of 1,488 of the target's landed buys (26 with `01 00` seen once);
`buy` 25 bytes with tail `00` (694) [measured `program/facts/pump_wire.md:212-220`]. Anchor does not require all bytes
to be consumed, so accept `data.len() ≥ 24` and read only the first 24.

Event discriminators, for the LaserStream path only (never in a frame): trade `bddb7fd34ee661ee`, create
`1b72a94ddeeb6376`, complete `5f72619cd42e9808`, event CPI tag `e445a52e51cb9a1d` (`scorer/src/decode.rs:69-75`).
Raydium LaunchLab emits a `TradeEvent` with the **same** eight bytes — dispatch on the emitting program, never on the
discriminator alone (`decode.rs:42-47`).

## 3. Tier 1 — layout-free: who, on which venue, (and which coin when it is cheap)

Rule [design `docs/ARCHITECTURE.md:46-50`, `docs/DECISIONS.md:192-195`], made concrete for a raw frame:

1. Parse the envelope (§1). Let `S = keys[0 .. header[0]]` (the signers) and `L` the follow list. If `S ∩ L = ∅`,
   the frame is not a trigger (the filter also matches listed wallets that are mere references or ALT entries). Take
   every top-level instruction `ix` in order.
2. `ix` is a **pump trade** when its program is `PUMP` or `PAMM` (**direct**), or when `PUMP` or `PAMM` appears in
   `ta` (**routed**) — with the account indices resolved against the static keys; an index ≥ `n_static` (v0 ALT) is
   unresolved unless the table is cached. The trigger wallet is the listed signer.
3. Direct instructions carry the coin at a fixed position: `PUMP` `buy` / `buy_exact_sol_in` / `sell`: **mint `ta[2]`,
   bonding curve `ta[3]`, user (signer) `ta[6]`** [doc IDL `:309-380,943-1014,3753-3824`; `pump_wire.md:17-34,71-86`];
   `PUMP` `buy_exact_quote_in_v2` / `sell_v2`: base mint `ta[1]`, quote mint `ta[2]`, curve `ta[10]`, user `ta[13]`
   [doc IDL `:511-676,3914-4079`]; `PAMM` `buy` / `buy_exact_quote_in` / `sell`: **pool `ta[0]`, user `ta[1]`, base
   mint `ta[3]`, quote mint `ta[4]`** [doc AMM IDL `:516-534,947-965,3269-3287`; measured `padre_verified.json:139,150`].
   For a routed instruction the curve position is **per terminal** (§4) — there is no layout-free position.
4. Validity check that also detects layout drift [doc `program/SPEC.md:595`, the builder's own rule]: the curve must
   equal `PDA(PUMP, ["bonding-curve", mint])`; a mismatch means the indices are wrong → DISCARD + count. For PumpSwap
   the pool is the canonical pool PDA of (base mint, WSOL) (`program/SPEC_CORE.md:197`); base mint == WSOL is an
   inverted pool → DISCARD (§7).
5. If the coin cannot be named from the frame (unknown router, unresolved ALT), tier 1 still counts the frame as a
   pump trade by that wallet, and the LaserStream trade event in the next slot names the coin and the terminal — for
   **attribution only, never for a late entry** [design `DECISIONS.md:201-204`].

**Creates** [design `ARCHITECTURE.md:50`]. A launch is a top-level `PUMP` instruction with disc `create_v2` (or the
older `create`) whose **`user` signer is a listed creator**: `create_v2` accounts — 0 mint (signer), 1 mint_authority,
2 bonding_curve, 3 associated_bonding_curve, 4 global, **5 user (signer)**, 6 system, 7 token_program =
**Token-2022 fixed**, 8 ATA program, 9 mayhem program, 10 global_params, 11 sol_vault, 12 mayhem_state,
13 mayhem_token_vault, 14 event_authority, 15 program [doc IDL `:2237-2421`]; `create` accounts — 0 mint (signer),
1 mint_authority, 2 bonding_curve, 3 associated_bonding_curve, 4 global, 5 mpl_token_metadata, 6 metadata,
**7 user (signer)**, 8 system, 9 token_program = **legacy Token fixed**, 10 ATA program, 11 rent, 12 event_authority,
13 program [doc IDL `:2062-2210`]. Args: three Borsh strings (`u32 LE length` + bytes each) then `creator` pubkey (32),
then for `create_v2` `is_mayhem_mode` (1) and an optional cashback byte — so the `creator` arg sits at a
**variable offset**, after the strings. The scorer keys a launch on the **`creator` arg, except on holder-reward
coins, where `creator` is a per-coin stand-in and the launcher is the signing `user`** [measured
`scorer/src/engine.rs:1520-1531`]; the bot therefore matches a listed creator against `user` first and against
`creator` second. Only `create_v2` was seen top-level in the 193-block census (14 DIRECT + 1, `pump_invoker_census.json:62,327`);
the pump mobile proxy launches through its own `7aba70893251ee63` (§4.5). Deployed-list creators launch with
no router on 100% of pump_curve launches [measured `research/docs/study_final/results/13_recommendations/TERMINAL_ROUTES.md:384-390`].

**Sells** by a listed wallet are exit signals for positions that copied it (`ARCHITECTURE.md:61-62`); the same
tier-1 / tier-2 path yields them, with side = sell.

## 4. Tier 2 — per terminal

Shares and baselines [doc `docs/DECISIONS.md:201-208`, "hot buys, coin age ≥ 1, session 4"; the per-route result
file behind those five figures was not located in `results/` — open]. Failure baselines are from the verified
samples. "Discard baseline" = the share of that terminal's pump-touching instructions whose form tier 2 does not
decode (expected discards in normal operation; a rise above it = the layout changed → alarm, terminal untraded).

| terminal | share of hot buys / edge | tx failure baseline | multicast / dedup | ALT use in frames | discard baseline |
|---|---|---|---|---|---|
| Axiom | 59.7% / +10.9% | 4.2% of txs (`pump_invoker_census.json:125`) | none recorded | [open] | 0 of 538 pump-routed (`axiom_verified.json:8,188`) |
| direct | 15.3% / +4.5% | 27.1% (`census:21`; 57.6% for the target) | the target ~20 copies per guarded intent (CLAUDE.md §4) | n/a | v2 / USDC forms only (§4.1) |
| Padre | 11.9% / +16.2% | 62.3% of signatures, ~19% of unique intents (`padre_verified.json:24-33`) | **yes: dedup on (fee payer, u16 nonce)** | [open] | 5 of 607 (exact-out forms, `:106-131`) |
| GMgnVFR8 | 3.3% / +11.5% (all `gmgn`) | 2.0% (`gmgn_verified.json:198`) | none (`:225`) | 721/722 use none (`:151`) | 0 of 722 (`:150`) |
| pump mobile | 2.4% / +13.1% | 3.9% (`pumpfun_mobile_verified.json:21`) | none observed (`:29`) | [open] | 6 of 332 (exact-quote-out + limit orders, `:104-118`) |
| Jupiter | 0.5% — DISCARD | 3.4% (`census:238`) | | | all |
| unlabelled routers | 0.3–0.9% each — DISCARD | | | | all |

Deployed-list wallets, all pump_curve trades over five days: axiom 49.2%, padre 17.9%, pump-mobile 12.1%, direct 10.1%, gmgn 4.9%, rest ≤ 0.8% each [measured `TERMINAL_ROUTES.md:423-450`].

### 4.1 direct — the instruction's program is `PUMP` (share 15.3%)

| disc | side | size field and meaning | floor | mint / curve / user |
|---|---|---|---|---|
| `38fc74089edfcd5f` `buy_exact_sol_in` | buy | `u64@8` = SOL in, **fee-inclusive, exact** ("Fees are deducted from spendable_sol_in", IDL docs `pump_wire.md:63`) | `u64@16` min tokens | 2 / 3 / 6 |
| `66063d1201daebea` `buy` | buy | `u64@8` = **tokens out, exact**; `u64@16` `max_sol_cost` = SOL **upper bound** (his router sets it equal to his size; Axiom/GMGN set p1+1: `pump_wire.md:234`, `axiom:81`, `gmgn:82`) | — | 2 / 3 / 6 |
| `33e685a4017f83ad` `sell` | sell | `u64@8` = tokens, exact (== TradeEvent.token_amount, `pump_wire.md:151`) | `u64@16` min SOL | 2 / 3 / 6 |
| `c2ab1c46684d5b2f` `buy_exact_quote_in_v2` | buy | `u64@8` = quote in, fee-inclusive (1.0125× on 207/207 via Padre, `padre:62`); **quote mint `ta[2]` must be WSOL**, else DISCARD (non-SOL quote out of scope) | `u64@16` | 1 / 10 / 13 |
| `5df6823ce7e940b2` `sell_v2` | sell | `u64@8` = tokens, exact (183/183 via Padre, `padre:74`; over-balance **fails**, no clamp) | `u64@16` | 1 / 10 / 13 |
| `b817ee6167c5d33d` `buy_v2`, anything else | — | DISCARD (USDC-quoted / unknown) | | |

Live account counts: buys 18 (16 IDL + `bonding_curve_v2` at 16 + a buyback fee recipient at 17), sells 16 (17 on
cashback coins) [measured `pump_wire.md:222-226`]; `sell` has `creator_vault` at 8 / `token_program` at 9, the buys the
reverse (`:90`). Census DIRECT mix per 193 blocks: 89 `buy`, 134 `buy_exact_sol_in`, 136 `sell`, 61 `sell_v2`, 34 `buy_v2`,
27 `buy_exact_quote_in_v2` (`pump_invoker_census.json:43-55`); a tx carrying both a buy and a sell of one coin (1,760
arb/MM txs, `:2235`) has no net side → DISCARD [design].

### 4.2 direct — the instruction's program is `PAMM` (migrated coins)

Pool `ta[0]`, user `ta[1]` (signer), base mint `ta[3]`, quote mint `ta[4]` [doc AMM IDL; measured 75/75 and 59/59
`padre_verified.json:139,150`]. `c62e1552b4d9e870` buy: `u64@8` = WSOL in, gross of LP 20 bp + protocol 5 bp +
creator fee (`axiom:105`), 24 bytes, `track_volume` omitted (`padre:136-137`); `33e685a4017f83ad` sell: `u64@8` = base tokens, exact
(`padre:149`); `66063d1201daebea` buy: `u64@8` = base out exact, `u64@16` = max quote in (bound). **55% of AMM trades
are on inverted pools (base = WSOL)** where `sell` is economically a buy [measured `pump_invoker_census.json:6`]: if
`ta[3] == WSOL` or `ta[4] != WSOL` → DISCARD (the program refuses these too: `program/SPEC_CORE.md` codes 225/226,
`SESSION_LOG.md:67-68`). When the Padre marker (§4.4) is present the trade is Padre's, else it is `direct`.

### 4.3 Axiom — program `FLASHX8…`, opcode `0x00` (share 59.7%)

[measured `axiom_verified.json`, 560 txs, 538 pump-routed] Data layout (`:36-47`): `data[0] = 0x00` (the 10-byte
`0x01` WSOL-wrap instruction with `u64@1 == p1` on buys is a sibling, skip it, `:52-60`) · **`p1 u64@1`** · **`p2 u64@9`** ·
**`is_sell u8@17`** (0 buy, 1 sell; 1,782/1,782 and 382/382 on LaunchLab, `preconf.rs:168-169`) · `n u8@18` ·
`route u8[n]@19` · two client-config bytes at `len-2, len-1` (not needed). Pump routes are exactly `21 + n` bytes
(22 / 23 / 24, 538/538). Dispatch on the **whole route slice**, never on `data[19]` alone (`:188,201`):

| route | side | pump CPI | p1 | p2 | ta: pump/AMM program | mint | curve/pool | user |
|---|---|---|---|---|---|---|---|---|
| `[21]` | buy | curve `buy` | SOL delivered to pump, **fee-inclusive, exact ±1** (p1 / sol_amount = 1.0125, 163/163; inner `max_sol_cost = p1+1`) | min tokens | [5, 19] | **10** (163/163) | 11 | 0, 1, 14 |
| `[1a]` | sell | curve `sell` | tokens requested, **upper bound** (clamped 2/145 to balance / curve-payable) | min SOL, 0 on 58/145 | [5, 19] | **10** (145/145) | 11 | 1, 14 |
| `[1f,00]` | buy | AMM `buy_exact_quote_in` | WSOL spent, gross (97/97) | min base | [5, 25] | **12** | pool 9 | 1, 10 |
| `[1f,00]` | sell | AMM `sell` | base tokens, upper bound (1/97 clamped) | min WSOL | [5, 25] | **12** | pool 9 | 1, 10 |
| `[0d,25,00]` / `[24,0d,00]` / `[1f,0d,00]` | buy / sell / sell | `buy_v2` / `sell_v2` / AMM `sell` via Raydium USDC hop | — | — | pump at [15,45] / [5,34]; AMM [5,25] | 20 / 10 / 12 | | |
| any other route | — | no pump CPI (`29 39`, `09 0d 00`, …; 22/560) | | | | | | |

Lines: `[21]` `:76-87`, `[1a]` `:89-100`, `[1f,00]` `:102-127`, USDC routes `:128-166` (DISCARD in Phase 2), edge cases
`:170-176`, procedure `:190-196`. `p1` reaches pump unchanged on buys (curve amount = p1 / 1.0125); `p2` is never forwarded
(inner floors are constants 0 / 256, `:174`), so LaserStream cannot cross-check it. Lookup-table use by Axiom: **[open]**.

### 4.4 Padre — program `term9YPb…` for curve trades; PumpSwap trades are **top-level `PAMM`** (share 11.9%)

[measured `padre_verified.json`, 607 landed txs] Every Padre tx carries **`ValidateNonce`** `de44ee3bb9b63f88`,
10 bytes, `u16 LE nonce @8`, accounts [nonce PDA, user] (607/607, `:37-42`). It is (a) the **dedup key `(fee payer,
nonce)`** — Padre multicasts byte-identical copies; 536 of 1,000 signatures are duplicates that fail with Padre error
6000, so a frame stream over-counts ~2.6× without it (`:24-33,175`) — and (b) the **only Padre marker** on a
top-level `PAMM` trade (`:133-134,167`). All trade instructions are exactly 24 bytes, one per tx (`:15,166`):

| disc | Padre name | side | `u64@8` | `u64@16` | mint | curve | user | count |
|---|---|---|---|---|---|---|---|---|
| `a0bbe397d2052255` | V2BuyExactInPumpFun | buy | SOL in, **fee-inclusive, exact** (1.0125×, 207/207; passed byte-identical to `buy_exact_quote_in_v2`) | min tokens | **2** | 0 (and 11) | 14 | 207 |
| `9ae782ee072e1373` | V2SellExactInPumpFun | sell | tokens, **exact** (183/183; over-balance fails 6023, no clamp) | min SOL | **3** | 0 (and 12) | 15 | 183 |
| `53f1e48623533e38` | …PumpFunWsol (USDC-settled buy) | buy | WSOL in, fee-inclusive (3/3) | min tokens | **5** | 4 | 2, 17 | 3 |
| `655906d18ef31406` | …PumpFunWsol (sell to USDC) | sell | tokens, exact (4/4) | min WSOL | **7** | 4 | 2, 19 | 4 |
| `def8e0a674678e2f` | V2SellExactOutPumpFun | sell | **target SOL out** — tokens NOT in the bytes | max tokens (upper bound) | 3 | | | 4 → DISCARD |
| `e9d3fe25d08181c5` | SellExactOutPumpSwapV3 | sell | target quote out | max base | 1 | | | 1 → DISCARD |
| `08076c73…`, `86ceda78…`, `3dc40d63…` | Raydium / Meteora via Padre | — | no pump CPI | | | | | ignore |

Lines `:58-131,163-168`. Account lists: `a0bb` = `[bonding_curve] ++ 27 buy_exact_quote_in_v2 accounts in IDL
order ++ [padre fee account]` (29; global 1, base mint 2, quote mint 3, user 14, program 27); `9ae7` =
`[bonding_curve, associated_base_bonding_curve] ++ 26 sell_v2 accounts ++ [fee]` (global 2, base mint 3, quote mint 4,
user 15, program 27) — i.e. the IDL order shifted by +1 / +2 (`:63,75`). Padre never places a curve instruction
top-level (0/607) and never emits two trade instructions in one tx (`:166`). USDC-quoted pump curves through Padre:
0 of 607 — USDC appears only as settlement in `RouteOpen` / `RouteClose` (`:158-161`).

### 4.5 pump.fun mobile — program `6Vo3245…` (share 2.4%)

[measured `pumpfun_mobile_verified.json`, 332 landed txs] Exactly one trade instruction per tx, usually index 5
(`:127`); no pump / PumpSwap trade is ever top-level (`:37`). **The trader is not necessarily the fee payer** —
relayer-signed in 95 of 322; trader = `ta[13]` (curve forms) / `ta[1]` (AMM forms), the CPI's `user` (`:36,131`) — so
tier 1's "listed wallet ∈ signers" must scan all signers, not `keys[0]`.

| disc | len | layout | side | size (`a1 u64@8`) | notes | mint / curve / user |
|---|---|---|---|---|---|---|
| `cfa2f612aa6dbf37` BondingCurveV3 | 26 | `a1@8, a2@16, is_buy@24, settle@25` | **`data[24]`: 1 buy, 0 sell** (25/168 are sells) | buy: quote budget **in settle-asset units — lamports iff `data[25] == 0`**, fee-inclusive (1.0125×, 143/143 when settle == venue quote); `data[25] == 1` → a1 is micro-USDC → DISCARD; sell: tokens, exact (25/25) | a2 = min out, passed through 268/268 | 1 / 10 (IDL order; not separately counted) / 13 |
| `af051981a0d8389d` PumpSwapV3 | 26 | same | `data[24]` | same rules on the pool; `data[25] == 1` → DISCARD | | 3 / pool 0 / 1 |
| `f4f8e72d8fd1dc8f` SellBondingCurvePercentage | 19 | `bps u16@8, min_price u64@10, settle u8@18` | sell | **balance × bps / 10000 — tokens not in the bytes** (32/32, all bps = 10000); size = the wallet's cached balance × bps, else DISCARD | | 1 / — / 13 |
| `f0f3774c5c21c072` SellPumpSwapPercentage | 19 | same | sell | same | | 3 / 0 / 1 |
| `7aba70893251ee63` CreateCoinAndBuyBondingCurveV3 | 147–157 | 3 strings, creator, `is_mayhem`, `a1`, `a2`, `00`, `settle`, `cashback` | create + buy | a1 = initial buy in settle units | a **launch** trigger (§3) via the proxy | new mint 1 / — / 13 |
| `1975bc198deed7f1`, `fd9cb9e4f069dca9` exact-quote-out; `34213c1e2f642816` ExecuteLimitOrder; `4ca1467a…` | 33 / 66–78 / 41 | | | tokens only in the inner CPI | DISCARD (6/332) | |

Lines `:31-37,40-70,72-92,93-103,104-120,126-133`. Venue quote is `ta[2]` (curve) / `ta[4]` (AMM); USDC-quoted
venues exist (37 + 17 of 332) — require the venue quote == WSOL / SOL, else DISCARD.

### 4.6 GMGN pump proxy — program `GMgnVFR8…` (share 3.3% with GMGNreQc; 93.8% of the list's gmgn curve trades)

[measured `gmgn_verified.json`, 722 instructions] Both instructions: **24 bytes, 18 accounts** (526/526, 196/196,
`:69-70,116-117`), pump's own discriminators, accounts 0..15 (buy) / 0..13 (sell) in pump's IDL order (`:108,145`):

| disc | side | `u64@8` | `u64@16` | verified |
|---|---|---|---|---|
| `66063d1201daebea` | buy | **SOL lamports into pump, fee-inclusive, exact** (inner `max_sol_cost = @8 + 1` 513/513; @8 = sol_amount + fee + creator_fee, 512/513 within 2 lamports) | min tokens (0 on 12/513) | `:71-96` |
| `33e685a4017f83ad` | sell | **tokens, exact** (194/194, no clamp; over-balance fails) | min SOL, forwarded verbatim (194/194) | `:118-134` |

**mint `ta[2]`, curve `ta[3]`, user token account `ta[5]`, user `ta[6]` == fee payer** (707/707, `:108,145,238`).
721/722 instructions resolve every account from the static keys, and the program id is never in a table (`:151`), so
the frame alone gives side, size, mint and wallet. GMGN's 1% service fee is a separate top-level system transfer; the
relay tip a second one (`:97`). Anything else from this program → unknown, DISCARD + alarm (`:150,236`). Never seen
on PumpSwap: after graduation GMGN users leave this program (`:150`, `gmgn_verified.md:127-128` [open]).

## 5. DISCARD — what is never acted on, and how a discard is attributed

DISCARD = tier 1 saw a pump trade by a listed wallet but tier 2 gave no exact (side, size, coin); the frame is
counted per terminal per hour and nothing is sent [design `DECISIONS.md:201-208`]. The list:

| program / form | why | evidence |
|---|---|---|
| Jupiter `JUP6Lk…` (`route` `e517cb97…` / `route_v2` `bb64facc31c4af14`) | aggregator; 0.5% of hot buys; side only by a terminal-hop test that inverts on circular routes; sell size a bracket | `preconf.rs:17-21,252-262,606-624`; `DECISIONS.md:206` |
| DFlow `DF1ow4…` (`f8c69e91e17587c8`) | generic `global:swap` disc shared with GMGN and its clone at different offsets; no side/size rule | `preconf.rs:263-274,381-384` |
| bloom `b1oomGGq…`, `DDDDUigG…`, `DJtncJgd…`, `3CSRQSom…` | embedded-CPI routers: the venue block travels inside the payload, account map not established, amount `0` sentinel patched at run time | `preconf.rs:22-25,344-378,638-658` |
| GMGNreQc `GMGNreQc…` `swap` `f8c69e91e17587c8` | route blob; `u64@8` is the route's input in the input token's units — an upper bound on single-leg sells (54/54), **not even a bound on buys** (59/100); accounts come from lookup tables (only 11/450 static); 65.6% of its traffic never touches pump | `gmgn_verified.json:154-188,241`; `DECISIONS.md:217` |
| OKX `proVF4p…`, Photon `BSfD6SHZ…`, BBRouter, Mayhem `MAyhSm…`, every unlabelled id | OKX's pump `user` is a program-owned account (the wallet is not the on-chain user); Mayhem is pump's own single-signer agent; unlabelled routers are 0.3–0.9% of hot buys each, one negative | `pump_invoker_census.json:508-509,179-181`; `DECISIONS.md:205` |
| any decoded terminal, unknown discriminator / length / route / `settle_asset = 1` / non-WSOL quote / inverted pool / exact-out form / percentage sell without a cached balance | tier 2 has no rule for it | §4 |
| undecodable envelope (bad shortvec, index out of range, ALT index with no cached table, v1 with an unknown config bit) | cannot be read | `decode.rs:1124-1126,1175-1183`; `runtime_rules.md:545` |

**Attribution** [design `DECISIONS.md:203-204`]: the LaserStream transaction for the same signature carries the top-level
programs and inner instructions; terminal = the top-level program whose CPI chain holds the pump / PumpSwap instruction —
the scorer's `route_of` (`decode.rs:746-775`), labels `scorer/src/route.rs:35-67` (split the two GMGN ids, `DECISIONS.md:218`).
The frame has no signature field: legacy/v0 — the 64 bytes after the shortvec count (`decode.rs:1030-1031`); v1 — the
first 64 of the `header[0] × 64` tail bytes (`runtime_rules.md:533`); the first signature is the transaction id (Solana
convention, not re-verified here). A frame that never lands (status 0 or dropped) is attributed by its program id alone.
Alarm: discards per terminal per hour above its recorded baseline (§4) = the layout changed → stop trading that terminal
until redecoded [design `DECISIONS.md:204-205`]; the numeric thresholds are **[open]** (from the shadow counters).

## 6. The mint: extension refusal list, and which token program to pass

**Token program = the mint account's `owner`**, never hard-coded: 6,629 of 6,629 landed pump `sell`s and 1,489 of
1,489 landed `buy_exact_sol_in`s pass a `token_program` equal to the mint's owner (6,574 / 1,475 Token-2022, 55 / 13
legacy) [measured `program/facts/pump_wire.md:156`; rule `program/SPEC.md:230,500-501`]. On a launch the program is
fixed by the instruction: `create_v2` → Token-2022, `create` → legacy Token (§3). A pump mint is 82 bytes when it has
no extensions; a longer Token-2022 mint has zero padding to byte 165, `AccountType` byte at **165 = 1 (Mint)**, then
TLV entries from **166**: `type u16 LE, length u16 LE, value`; type 0 ends the list [doc
`program/facts/token_layout.md:64-92,100-108`]. Pump mints normally carry only `MetadataPointer` (18) + `TokenMetadata`
(19) (`token_layout.md:123-124`).

**Refuse the coin (DISCARD every trigger on it) when the mint carries** [design `program/SPEC.md:569-571`,
`SPEC_CORE.md:371`; type ids `token_layout.md:87-92`]: `TransferFeeConfig` (1), `DefaultAccountState` (6) whose value
is Frozen, `NonTransferable` (9), `CpiGuard` (11), `PermanentDelegate` (12), `TransferHook` (14). Why: they force
account-side extensions (`TransferFeeAmount`, `NonTransferableAccount`, `TransferHookAccount`) onto our token account
and break `CloseAccount` or the transfer (`token_layout.md:95-98,187-188`). [open]: the `DefaultAccountState` value byte
(2 = Frozen) is not verified in this tree, and no archived pump mint was checked for these extensions (`token_layout.md:242-244`).
The mint's bytes are not in the frame: the detector reads them from the curve-state cache, never per frame on the hot path [design].

## 7. Traps — each one has cost a decoder before

1. **GMgnVFR8's buy disc equals pump's own `buy` with the arguments reversed**: pump `buy` = (`tokens out`, `max_sol_cost`);
   GMGN = (`sol_in`, `min_tokens_out`). Route by program id first, discriminator second — a disc-only decoder reads
   0.9 SOL as 900,000,000 tokens (`gmgn_verified.json:62,78`; `gmgn_verified.md:56-59`). The sells coincide.
2. **Axiom carries the program id twice** (pump at `ta[5]` and `ta[19]`, AMM at `ta[5]` and `ta[25]`, 14 / 20 apart;
   on LaunchLab 15 apart, 382/382): anchor every offset on the **lowest** index; taking the last is wrong by that gap
   (`axiom_verified.json:82,108`; `preconf.rs:13-16,386-389,481-488`). `ta[5]` is the *first hop's* program: Raydium
   on the USDC routes, with pump at 15 (`:134,194`).
3. **Padre offsets are shifted, per discriminator**: mint at 2 / 3 / 5 / 7, not `ta[1]` (which is `global`,
   `associated_base_bonding_curve` or the token program); quote at 3 / 4 / 8 (`padre_verified.json:173-174`).
   Padre's AMM sell is `33e685a4017f83ad`, not the `b712ed78…` a draft assumed (`:171`). `def8e0…` reverses the
   argument roles (a1 = SOL out, a2 = max tokens, `:106-110`).
4. **Padre multicasts**: without the `(fee payer, nonce)` key every copy is a trigger (`:26,172`). GMGN and pump mobile
   do not multicast (`gmgn:225`, `mobile:29`); the target does (CLAUDE.md §4).
5. **pump mobile `data[24]` is the side, not `track_volume`; `data[25]` is the settle asset** and decides a1's unit;
   both `cfa2…` and `af05…` carry both sides (25/168 and 26/101 are sells); the 19-byte percentage sells carry no
   amount; the trader is `ta[13]` / `ta[1]`, not the fee payer (`pumpfun_mobile_verified.json:135-140`).
6. **`f8c69e91e17587c8` identifies nothing**: DFlow, GMGNreQc and the GMGN clone share it with different layouts
   (`preconf.rs:197-203,381-384`).
7. **A decoded size of 0 is "unavailable", never zero** (`preconf.rs:22-25`); **a router-declared sell size is an upper
   bound** (Axiom clamps 3/251; Padre and GMGN fail instead), collapsed by `min(declared, cached balance)` (`preconf.rs:27-31,570-581`).
8. **Inverted PumpSwap pools** (base = WSOL, 55% of AMM trades): `sell` is a buy of the token (`census:6`).
9. **v1 first**: a parser that reads a shortvec signature count before testing for `0x81` misreads every v1 frame (§1);
   v1 has no lookup tables and ComputeBudget is a no-op (his 7-byte tail is still on 94% of his v1 txs, `TX_VERSION_1_BLINDNESS.md:73-76`).
10. **LaunchLab's `TradeEvent` shares pump's discriminator** on the LaserStream side (`decode.rs:42-47`); and the
    LaunchLab `preconf.rs` offset table (`Wide (q+5,q+10,q+11)`, `Compact (q+7,q+10,q+11)`, `Padre (q+1,q+8,q+9)`,
    `preconf.rs:137-161`) is **LaunchLab's**, verified on LaunchLab legs only — the pump.fun offsets are the ones in §4.
11. **`create_v2` references the Mayhem program at `ta[9]`**: an `accountExclude` on Mayhem drops every launch (`scorer/src/config.rs:657`).
12. **The v2 forms run on SOL curves too** (Padre, mobile, 61 + 27 DIRECT per census): check `ta[2]` == WSOL, never the discriminator.

## 8. Open questions (measure in shadow before any of them is assumed)

- Lookup-table use by Axiom, Padre and pump mobile in raw frames (only GMGN was counted), and whether the pump program id
  or the mint ever sits in a table. Until measured, an unresolved index is a DISCARD.
- The per-route result file behind DECISIONS 41's shares and edges (Axiom 59.7% +10.9% …) was not found under `results/`.
- Frame `status` policy: 0 = failed execution (skip); whether to act on 2 (BAM, pre-execution); the hit rate per status
  on listed wallets (`STREAM_LIMITS.md:57`).
- Whether any live pump mint carries a refused extension; the `DefaultAccountState` value byte encoding.
- Discard-rate alarm thresholds per terminal per hour; the size of the curve/mint cache tier 1 needs.
- The `quote_mint` key the v2 instructions carry for a native-SOL curve (events use WSOL or the zero key, `decode.rs:178`).
- GMgnVFR8 on graduated coins: never seen; refuses or re-routes (`gmgn_verified.md:127-128`).
