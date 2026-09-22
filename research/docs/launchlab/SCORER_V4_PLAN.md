# `pump_scorer` v4 — the change plan for LaunchLab and non-SOL quotes

**Compiled 2026-09-11.** Specification only; no code in `~/pump_scorer` was touched by the passes
that produced it, and the live process was not stopped, signalled or restarted.

Companion: [`LAUNCHLAB_STONKFUN.md`](LAUNCHLAB_STONKFUN.md) (the decoding and trading
specification), [`launchlab_stonkfun.json`](launchlab_stonkfun.json) (machine-readable), and the six
evidence documents [`LAUNCHLAB_PROGRAM.md`](LAUNCHLAB_PROGRAM.md), [`STONKFUN.md`](STONKFUN.md),
[`ROUTING.md`](ROUTING.md), [`PRICING.md`](PRICING.md), [`LIFECYCLE.md`](LIFECYCLE.md),
[`SCORER_IMPACT.md`](SCORER_IMPACT.md).

---

## 0. The five facts this plan exists to handle

1. **pump.fun and Raydium LaunchLab share a `TradeEvent` discriminator.** Both are
   `sha256("event:TradeEvent")[..8] = bddb7fd34ee661ee`, both wrapped in the same Anchor event-CPI
   tag `e445a52e51cb9a1d`. `decode.rs:711-745` dispatches on the discriminator **alone**. Today the
   only thing preventing corruption is that the LaunchLab body is 139 bytes while `decode_trade`
   (`decode.rs:820-822`) requires `TRADE_PREFIX_LEN = 250` (`decode.rs:50`) — **an accident of two
   unrelated struct sizes, not an identity check.**
2. **The LaunchLab `TradeEvent` carries no mint, no user and no timestamp.** Only `pool_state` and
   thirteen `u64`s. Base mint, quote mint and buyer live in the **instruction account list**, which
   `decode.rs` never parses (`tx_prefix`, `decode.rs:644-678`, stops at the static keys). And the
   Helius notification carries no `blockTime` — measured `has_blockTime_field: 0` across 8,242 and
   3,599 notifications.
3. **Adding LaunchLab costs exactly the LaunchLab stream.** The two streams are disjoint: 0 "both" in
   8,242 notifications, 0 in 3,599, 0 of 318 block-census transactions. Helius sends one frame per
   transaction however many `accountInclude` entries match (8,242 notifications = 8,242 unique
   signatures), so there is nothing to de-duplicate and nothing double-billed.
4. **`FEE = 0.0125` (`curve.rs:84`) is accidentally right and structurally wrong.** On the reference
   trade `(300,717 + 1,202,867) / 120,286,675` = exactly **1.250000%** — but that is 25 bps
   `GlobalConfig.trade_fee_rate` + 100 bps `PlatformConfig.fee_rate` + a creator rate + a
   caller-supplied `share_fee_rate` **argument**, i.e. per-pool state that happens to equal the
   constant today and can be moved by `update_config` / `update_platform_config`.
5. **Exactly one site in the engine unavoidably needs a quote→SOL price:** `Position::pnl`
   (`curve.rs:1420-1422`), which adds quote proceeds to SOL relay tips. A second appears in
   `registry.rs:780-805 size_hint_sol`, because the size to send is our capital and therefore a SOL
   decision. Everything else is a pure ratio, a quote-raw integer, or a threshold better re-expressed
   as a fraction of the curve.

---

## 1. Ingestion and credits

### 1.1 Today

`transactionSubscribe`, `accountInclude = [6EF8rrec…]` (pump only), `processed`, `base64`,
`transactionDetails: full`, `failed: false`, `vote: false`, one subscription on one connection.
Billing is **by bytes**: 2 credits per 0.1 MB streamed = `CREDITS_PER_MB = 20.0` (`config.rs:21`),
reconciled against the live checkpoint (`bytes_streamed 87,766,369,227` vs
`credits_used 1,755,357`).

Baseline from the live process's own meters (`logs/scorer.log`, 8 h 33 m uptime): **26.1
notifications/s, 8.2 per slot, 1,378 MB/h, 27,561 credits/h, 19.8 M credits/30 d** against a default
`--credit-budget` of 8,500,000.

### 1.2 The measurement

My own `transactionSubscribe` on `accountInclude = [pump, LanMV9s…]`, per-transaction classified,
2026-09-11T08:31Z, 240.0 s, 760 slots:

| | notifications | bytes | per slot | bytes/notif | credits/h |
|---|---:|---:|---:|---:|---:|
| pump | 6,154 | 64,718,709 | 8.10 | 10,517 | 19,416 |
| **LaunchLab** | **2,088** | **35,166,088** | **2.75** | **16,842** | **10,550** |
| both | **0** | | | | |

Its pump half reproduces the live scorer's 8.2 notifications/slot over 8 h 33 m, which is the
validity check. Four further windows (LaunchLab-only 45 s and 60 s, pump-only control, a 100 s quiet
combined window) and a 25-slot full-block census bracket the LaunchLab/pump byte ratio between
**0.27 and 1.11**.

### 1.3 Planning numbers

| | central | ceiling |
|---|---:|---:|
| added credits/h | **15,000** | 30,000 |
| total credits/h | 42,500 | 58,000 |
| credits/30 d | **30.6 M** | 41.8 M |

Business (100 M/month) = **31–42% utilisation**. Developer (10 M/month) is impossible — pump alone is
19.8 M. **`--credit-budget` (`config.rs:241`) must be raised in the same change:** at 42,500/h the
8,500,000 default is hit in **159 h instead of 245 h**.

### 1.4 The chosen design

**OPT2 — two subscriptions on one connection.**

| option | conns | subs | filter | added credits/h | share of bill |
|---|---:|---:|---|---:|---:|
| OPT1 one subscription, two programs | 1 | 1 | `accountInclude: [pump, LanMV9s…]` | +15,000 (ceil +30,000) | +54% |
| **OPT2 two subscriptions, one connection** | **1** | **2** | same sets, kept apart | **+15,000** (ceil +30,000) | **+54%** |
| OPT3 two connections | 2 | 2 | same sets | +15,000 + 1 credit/conn | +54% |
| OPT4a StonkFun only | 1 | 2 | `accountInclude: [4E876qZ…]` | **+500** | **+1.8%** |
| OPT4b LaunchLab minus wSOL | 1 | 2 | `accountInclude: [LanMV9s…]`, `accountExclude: [So111…112]` | +1,090 | +4.0% |

**Why OPT2 over OPT1:** same bytes, same cost, but **the venue becomes a property of the transport
rather than of a payload whose discriminators collide** (fact 1). OPT1 is safe only after D1 lands;
OPT2 is safe by construction and is a defence in depth behind D1.

**Why not OPT3:** `Frame::Gap` (`ws.rs:50-53`) would become ambiguous — a LaunchLab gap currently
voids pump triggers too, because the engine voids by slot window, not by venue — and two of my own
handshakes were refused HTTP 429 while the live scorer held its connection.

**OPT4a ships as a flag, not a default.** `4E876qZ…` narrowing is ~20× cheaper and is justified —
`platform_config` is account index 3 of every trade, re-verified on `2WoZ…` — but it sees only one
of StonkFun's two configs and no other platform. **OPT4b is rejected:** `accountExclude` on wSOL
also drops every transaction that touches wSOL for another reason, which is exactly the SOL-funded
aggregator path; the bytes/notification drop from 16,842 to 11,885 *is* that missing router traffic.

**Keep unchanged:** `processed`, `base64`, `transactionDetails: full`, `failed: false`, `vote: false`.
`failed: false` is already suppressing **72.2%** of LaunchLab's transactions (which is what we want —
§3.3 of the specification shows most are arb spam). **`transactionDetails: full` is not optional:**
the LaunchLab event carries no mint and no buyer, so the instruction account list must arrive with
it.

**Code touched:** `ws.rs` (`Params`, `await_ack` must accept two acks at `ws.rs:300-320`,
`Frame::Gap` becomes per-subscription at `ws.rs:415-425`), `decode.rs:280-289` (`Params` must keep
`params.subscription`; `Parsed::Notification` carries the subscription id), `config.rs` (the second
`accountInclude` set, the `--venue` flag, `--credit-budget`). **Estimated 60 lines.**

**Not established:** whether Helius bills a second subscription on one connection identically. The
metering rule is per-byte on the connection and the two options stream the same bytes, so it should
be — but every measurement used a single subscription per connection. **Watch `credits_used` for the
first hour after the change.**

---

## 2. The decoders

Ordered. `D15`–`D24` fold in the `CS1`–`CS8` list from `docs/custom_pairs/CUSTOM_PAIRS.md` §5 so this
is one list rather than two.

### 2.1 Structural — must land before anything else

| id | files / functions | change | acceptance test | risk to the live process |
|---|---|---|---|---|
| **D1** | `decode.rs:453-458` (`InnerIx`), `decode.rs:711-745` (`decode_events`) | `InnerIx` gains `programIdIndex`. `decode_events` resolves it against the full key list and dispatches on **`(emitting program, event discriminator)`**, never on the discriminator alone. Every unmatched `(program, disc)` pair gets its own counter instead of the shared `decode_failures`. | Replay a captured LaunchLab transaction (`2WoZ…`) and a pump transaction through the parser in one batch: the LaunchLab self-CPI must be counted under `(LanMV9s…, bddb7fd3…)` and must **not** reach `decode_trade`; the pump one must decode unchanged. Unit test asserting the two discriminators are equal and that the dispatcher still separates them. | **None.** No new subscription, no schema change, no book change. It can only *reduce* what reaches `decode_trade`. Today's 50 unexplained `decode_failures` per 8 h 33 m should become named counters. |
| **D2** | `decode.rs:498-499`, `decode.rs:679-709` (`attach_accounts`) | Ordering: `decode_events` currently runs **before** `attach_accounts`, the only place the full key list (static ++ `meta.loadedAddresses.writable` ++ `.readonly`) is built. Build the key list first and pass it into `decode_events`. | Golden-file test: for a v0 transaction with an ALT, `decode_events` receives a key list whose length equals `static + writable + readonly`. | None — pure reordering inside one function's call graph. |
| **D3** | `decode.rs:635-678` (`tx_prefix`) | Continue past the static keys into the shortvec of compiled instructions: `program_id_index: u8`, `accounts: shortvec<u8>`, `data: shortvec<u8>`. Cap the walk the way `MAX_STATIC_KEYS` (`decode.rs:533`) caps the keys. | On `2WoZ…`, the parser must report instruction 5 with program `LanMV9s…`, 18 account indices, and 32 data bytes beginning `faea0d7bd59c13ec`. On a pump transaction, the existing prefix fields must be byte-identical to before. | Low. New parsing on the same bytes; a malformed message must return `None`, not panic. Fuzz the shortvec reader against truncated input before shipping. |

### 2.2 LaunchLab

| id | item | detail |
|---|---|---|
| **D4** | constants | `LAUNCHLAB_PROGRAM = LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`. `LL_TRADE_EVENT_DISC` is the **same eight bytes** as `TRADE_EVENT_DISC` and must be a **program-scoped** constant, never a global match arm. `LL_POOL_CREATE = 97d7e20976a173ae`, `LL_CLAIM_VESTED = 15c2725778d3e220`, `LL_CREATE_VESTING = 96980bb334d2bf7d` (all recomputed as `sha256("event:<Name>")[..8]`). |
| **D5** | `LaunchLabTradeEvent` | 139-byte body: `pool_state` pubkey @0; `u64` @32 `total_base_sell`, @40 `virtual_base`, @48 `virtual_quote`, @56 `real_base_before`, @64 `real_quote_before`, @72 `real_base_after`, @80 `real_quote_after`, @88 `amount_in`, @96 `amount_out`, @104 `protocol_fee`, @112 `platform_fee`, @120 `creator_fee`, @128 `share_fee`; `u8` @136 `trade_direction`, @137 `pool_status`, @138 `exact_in`. (Add 8 to every offset for the `Program data:` log form.) |
| **D6** | length branch | **Branch, do not assume.** 139 = current; **130 = the legacy build** (`t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4`, slot 359,600,900) with no `creator_fee` and no `exact_in`, emitted by self-CPI only. Anything else: **reject and count**, never best-effort. This is the opposite policy to `decode_trade_tail`. |
| **D7** | mint / buyer / quote | The event has none. From the trade account list (18 on chain, re-verified on `2WoZ…`): `0 payer` = the buyer, `3 platform_config` = the platform marker, `4 pool_state`, `9 base_token_mint`, `10 quote_token_mint`, `11/12` the two token programs, `16/17` the fee vaults. Bind the self-CPI in inner-group `i` to the top-level instruction at index `i` (the group index is already used for routes, `decode.rs:442-451`). |
| **D8** | direction | `trade_direction` (0 = quote in / base out = buy) replaces `is_buy`. **`amount_in` / `amount_out` swap roles with the direction** — unlike pump, where `sol_amount` and `token_amount` have fixed roles. `exact_in` says which of the four instruction variants produced the event. |
| **D9** | reserves | `vs := virtual_quote + real_quote_after`, `vt := virtual_base − real_base_after`, `rs := real_quote_after`. These drop straight into `Trade.vs` / `.vt` / `.rs` (`curve.rs:177-179`) with **no change to the constant-product arithmetic**. |
| **D10** | fill rounding | `curve.rs:234-241 buy_tokens` computes `vt − floor(vs·vt/(vs+s)) − 1`. LaunchLab computes `floor(net_in · base_reserve / (quote_reserve + net_in))`; the first form is **one unit too high** on the reference trade. A per-venue fill function is required. |
| **D10b** | 🔴 **terminal clamp** | The per-venue fill function needs a second branch. When `amount_out > total_base_sell − real_base_before` the program fills exactly the remainder and **re-derives** `net_in = ceil(quote_reserve·remainder/(base_reserve−remainder))`, `amount_in = ceil(net_in·1e6/(1e6−r))`. Proven exact on `7EeVJHfCCggzWnHAAkJSvrPYWGfxchMLfCNVXVfuuqjpynMcSVAweAgyhdtYsyGKvbSd3MbE4bdu73sBfC3V2za` (slot 446,088,161, pool `DZ5U98trJiEVeKBqDr3GFYVr8JGBkxwZtiMQuWRihZd3`, `r = 17500`): the unclamped formula gives `amount_out 793,100,001,182,018` against the chain's `793,100,000,000,000`. **This is the graduation trade** — the same event sets `pool_status := 1`. A simulator that cannot express this branch cannot size the single highest-value trade on the venue. |
| **D11** | fees | Four fields, not two: `protocol_fee` (`GlobalConfig.trade_fee_rate` @27, 2500 on all 509 configs), `platform_fee` (`PlatformConfig.fee_rate` @104, 10000 on StonkFun), `creator_fee` (`PlatformConfig.creator_fee_rate` @720, 0 **on StonkFun's config only**), `share_fee` (the **third `u64` argument**). Denominator 1,000,000. One total fee is taken first (ceil), then split floor, protocol absorbs the dust. **`total_fee_rate` is NOT 12500 universally**: platform config `FpKUW9vDSRPTByNu4MerR2SU4YPkJU9pLWQTnChGAW3h` (fetched, 944 B, disc `a04e8000f853e6a0`) carries `creator_fee_rate = 5000`, giving **17500**, and the graduating trade above runs on it. Window R saw three platform configs (`6BwHHDg3…` 889 legs, `4E876qZ…` 12, `3om3Berm…` 1). **The rate is per-pool state; cache it per `platform_config`, never hard-code it.** A cheap self-check that needs no account read: `total_fee_rate` is recoverable from the event itself as `protocol + platform + creator + share`. |
| **D12** | `PoolCreateEvent` | `pool_state` @8, `creator` @40, `config` @72, then `MintParams{decimals, name, symbol, uri}` — **borsh strings, no fixed offsets past 104** — then `CurveParams`, `VestingParams`, `amm_fee_on`. **It carries no base mint and no virtual reserves.** Consequence for `engine.rs:768-789`: the `--dev-trigger-no-buy` synthetic trade has **no reserves to carry** on LaunchLab until the first real trade. |
| **D13** | graduation | LaunchLab has **no `CompleteEvent`**. The curve ends when `pool_status` (@137 of the body) leaves 0, and/or when `migrate_to_cpswap` `885cc8671cda908c` / `migrate_to_amm` `cf52c091fecf91df` appears. `MintState::completed` / `complete_slot` (`engine.rs:313-315`) must be driven from those. **The bonding trade is identifiable from the event alone, one byte, no account read:** `pool_status` goes `0 → 1` on exactly the trade that takes the clamp branch of D10b, and on no other. Verified on `7EeVJHfCC…`; verified absent (`pool_status 0` after) on all 902 window-R legs. Note the completion test is on the **base** side: that pool's `PoolState.real_quote @61 = 99,999,999` against `total_quote_fund_raising @69 = 100,000,000` — **the raise target was missed by one unit and the curve graduated anyway.** |
| **D14** | keying | The engine keys on `mint: Pubkey` (`engine.rs self.mints`). On LaunchLab the market is the **pool**, `PDA["pool", base_mint, quote_mint]` — one base mint can carry several pools. **The key must become `(venue, pool)`.** |
| **D15** | Token-2022 | On `3K68Sy4…` the instruction `amount_in` is 319,726,978,670 against `TradeEvent.amount_in` 316,529,708,883 — a 1% transfer fee on the way in. **Always take the curve inputs from the event, never from the instruction arguments.** Also record the mint's `TransferFeeConfig` bps (§3). **This is the majority case, not an edge case: 510 of 902 window-R legs (56.5%) have `arg ≠ event`** (403 at 101 bps, 99 at 309 bps, 5 at 50, 2 at 300 on the exact-out side, 1 at 20). And on `buy_exact_out` the *argument* is the post-fee amount the user receives while the *curve* consumes the vault-side gross: on `211SWR2LrCPgNB9rcGgzZCp4Y8qERxvwRjPYyeowWFZQ6qu77oVe5JGM4FajtCZanPSbfii4aWL4q96jFWNh4i9Y` the argument is 1,485,715,179 and the event 1,531,665,133 (300 bps `TransferFeeConfig` on base `EwP9Eq6sbcBg366udgF1w6JoHw3yiBt38pKxdoQLJ2dQ`); feeding the argument gives `amount_in 2,815` against the chain's **2,902 — 3.0% low, silently**. |
| **D16b** | 🔴 **pre-confirmation identity/side/size** | The bytes-only decoder of `LAUNCHLAB_STONKFUN.md` §4.2, with the three guards that stop it lying: (a) `q` = the **lowest** index of `LanMV9s…` (Axiom and Jupiter carry a second at `q+15` on 100% of legs); (b) Jupiter `route_v2`'s side rule fires **only when `ta[3] != ta[4]`**, and the sell size rule fires **only on a rule-derived side**, never an inferred one; (c) **a decoded size of `0` is `unavailable`**, never zero. Router-declared sell sizes are **upper bounds**: emit `size_lo`/`size_hi`, and collapse with `min(declared, cached signer base balance)` — 4/4 on every clamped case found. Fallback for an unrecognised program: anchor on the vault authority `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` (LaunchLab account index 1, present on 902/902 legs), `pool = ta[a+3]` (879/902), base/quote at `(a+6,a+7)` or `(a+8,a+9)` chosen by the token-program probe, **refusing** otherwise. Measured as table+fallback: identity **875/902 = 97.01% correct, 1 wrong, 26 refused**. |
| **D16** | timestamp | `Trade.ts` (`curve.rs:184`) feeds the UTC day ring (`score.rs DayRow`, `HISTORY_DAYS = 30`, `config.rs:71`) and `last_seen_utc`. LaunchLab's event has no timestamp and the notification has no `blockTime`. Estimate from the slot against a periodically re-anchored slot/time pair, and **record which the row carries** (§5, field 8). |

**Acceptance test for D4–D16b as a group.** A replay harness fed **seven** captured transactions must
reproduce, to the unit, the numbers in [`LAUNCHLAB_STONKFUN.md`](LAUNCHLAB_STONKFUN.md) §2.6:

| signature | what it pins |
|---|---|
| `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo` | buy, 0-bps mint → `amount_out 164,394,373,385,755`, `protocol_fee 300,717`, `platform_fee 1,202,867` |
| `468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD` | sell via `GsaJ3Cw…` as an **inner** instruction |
| `3K68Sy4mojSABHy1ScJqVJBJ4tG864tEiUTYcmDmtv6GtVWEXXcB8SmjyMu9dNdngnEqX6viAvBawMHKECA96bhF` | 1% base tax: arg 319,726,978,670 ≠ event 316,529,708,883 |
| `t3GGVf6LMFkuX4ZAjZmLfVghq5tvLvc41yLrxZenrmvRTCAXZ1NhUbMbYSAarvUJMeifEAZznEek1UPKPZt8Gd4` | legacy 130-byte event → **rejected with a named counter**, not mis-decoded |
| 🔴 `7EeVJHfCCggzWnHAAkJSvrPYWGfxchMLfCNVXVfuuqjpynMcSVAweAgyhdtYsyGKvbSd3MbE4bdu73sBfC3V2za` | **the clamp (D10b) + `pool_status 0→1` (D13) + `total_fee_rate 17500` (D11)** — the unclamped formula must be *observed to fail* by 1,182,018 in the test, so the branch cannot be silently removed later |
| 🔴 `211SWR2LrCPgNB9rcGgzZCp4Y8qERxvwRjPYyeowWFZQ6qu77oVe5JGM4FajtCZanPSbfii4aWL4q96jFWNh4i9Y` | **`buy_exact_out` gross-vs-argument (D15)** — argument path must give 2,815 and be rejected; event path 2,902 and pass |
| 🔴 `3VD4t3MTukAwM7vbioGja5BNiEonA5rKZ94tMSuCYLREmPEiFNbu1BLmPmeNBnXaFVYGovBD19rYWi5iHmZAAy6B` | **the Jupiter circular route (D16b)** — the pre-confirmation decoder must emit `side = UNKNOWN` and **no size**, not `sell / 130,964,460` against a true `buy / 796,571` |
| 🔴 `47iykd9i1DH8naomTgZuL72XoBF6tzTQAMHexJ5mmZtUzxitpijjkpdWohFcE9XiWfpWPNsEUN7TQ3Z6dPGdUQeL` | **the `0` sentinel (D16b)** — embedded payload `amount_in = 0` must decode as `unavailable`, not as size 0 (true inner size 90,248) |
| 🔴 `512j9F9PNqUHCmP5PYdxXFy8LraYsQHWR7ktE7Yd8d1C1Fgp5aUqgVTp7H9kPULD3sUQsU5fZsxdRwwAErcPV7pm` | **the Axiom clamp (D16b)** — declared 21,549,636,686,049 must emit as a bracket whose upper bound is that and whose collapsed value under the balance `min` is the true 7,183,212,228,684 |

The three 🔴 pre-confirmation cases are the ones that encode *defects already found*: a test suite
that passes without them can regress into exactly the bug it was written after.

**Risk to the live process:** these only run on LaunchLab notifications, which only exist once §1
ships. With `--venue launchlab` off, they are dead code.

### 2.3 pump Custom Pairs — carried over from `CUSTOM_PAIRS.md` §5

| id | was | file:lines | change |
|---|---|---|---|
| **D17** | CS1 | `decode.rs:172-178`, `210-216` | `is_sol_quote()` returns **true** for `None`. Replace the bool with `{ Sol, Mint(Pubkey), Unknown }`; `Unknown` is **not** SOL. **Fail closed.** |
| **D18** | CS2 | `decode.rs:859-890` | `decode_trade_tail` is best-effort with no record of where it stopped. Record the reader offset at each early return; expose `bytes_unread`; metric when non-zero. |
| **D19** | CS3 | `decode.rs:892-923` | `decode_create` leaves **8 bytes unread on every create since 2026-09-09**. Read the trailing `u64`; alert only if non-zero. |
| **D20** | CS6 | `decode.rs:925-932` | `decode_complete` reads 104 of a 136-byte body; read the trailing `quote_mint` so a graduation can be attributed. |
| **D21** | CS7 | `decode.rs:44-48`, `172`, `210` | The SOL test is `q == ZERO \|\| q == WSOL`; all 93 allowlisted quote assets collapse into one bucket. Embed the allowlist **with decimals and token program** from `docs/custom_pairs/custom_pairs.json`. Decimals measured 6, 8 and 9 — never assume 9. |
| **D22** | CS4 | `engine.rs:824-826` | Keep the skip; also set `m.skip`; break `skipped_quote` out **per quote mint**. |
| **D23** | CS5 | `engine.rs:763-765` | Split the skip reason into `Mayhem \| NonSolQuote \| Unknown` on `MintState` (`engine.rs:319`, one `skip: bool` today). |
| **D24** | CS8 (**blocker**) | `engine.rs:1103-1104`, `818-821`; `recorder.rs:289-293` | `facts.skip` and `detail.broken` gate **only** `RecorderRow::admissible()`, i.e. the study rows. `record_wallet` / `record_creator` run **unconditionally**, so the books — the sniper's real inputs — take every evaluated trigger. Live state: `evaluated_wallet 514,611 + evaluated_dev 32,211 = 546,822` book entries against `recorder_rows 184,148`. Gate the books on both tests and retract pending triggers when `m.skip` is set retroactively, the way `vetoed_dust` already does at `engine.rs:919-929`. |

---

## 3. The unit model, per quote asset, and every constant that must change

### 3.1 The general result

**The engine's returns are already dimensionless and survive untouched; its thresholds are not.**
Every `t1*`, `flow*`, `exit_*`, `edge*`, `sharpe`, `win`, `capture` and every `sim` cell is *profit
per unit of position* — a ratio of two quantities in the same currency. Those pool across venues with
no conversion. What does not survive is (a) the absolute flow thresholds, (b) the `10^9` scale
factor, (c) the fee constant, and (d) the SOL costs inside the P&L.

Verdict key: **[Q]** becomes per-quote-asset (same integer, different unit and `10^decimals`);
**[P]** must be converted at a price; **[F]** must be re-derived, best as a fraction of the curve;
**[=]** dimensionless, unchanged; **[X]** loses its meaning and needs a new input.

### 3.2 The per-quote-asset record

| field | type | why it cannot be a constant |
|---|---|---|
| `mint` | pubkey | — |
| `decimals` | u8, from mint byte 44 | measured **6** (PUMP, xSOL), **8** (every xStock, WBTC, ZEC, DOGE), **9** (STONK, HYPE, TAO, OPENAI, ANTHROPIC); 5 and 11 also exist in the allowlist. **Never assume 9.** |
| `token_program` | pubkey | Token-2022 for every xStock and PUMP; classic SPL for WBTC, ZEC, HYPE, TAO, DOGE, STONK. LaunchLab passes base and quote token programs as **separate accounts** (indices 11 and 12). |
| `scaled_ui_multiplier` + `effective_ts` | f64, i64 | `ScaledUiAmountConfig` (Token-2022 ext type 25): SPYx 1.005714560286254, NVDAx 1.001701196801074, QQQx 1.0027250296551051, AAPLx 1.0032690125398187; TSLAx/MSTRx/HOODx/SPCXx exactly 1.0. **It ratchets on a schedule.** It is a display transform the scorer must **never** apply. |
| `sol_per_quote_unit` | rational `(num u128 lamports, den u128 raw units)` | derived from the price pool's own integer state — `sqrt_price_x64` + two decimals for CLMM/Orca, `(active_id, bin_step)` for Meteora DLMM. **Store the raw fields and the pool id, never a float.** |
| `price_pool`, `price_slot` | pubkey, u64 | so a row re-prices itself |
| `price_conf_bp` | u16 | max−min across the routes read at that slot — measured, not guessed |

### 3.3 Every constant, by file

**`curve.rs`**

| line | item | verdict |
|---|---|---|
| 84 | `FEE = 0.0125` | **[F]** per-pool: `(trade_fee_rate + platform_fee_rate + creator_fee_rate + share_fee_rate) / 1e6` |
| 86 / 88 / 90 | `TIP_BUY 0.0011`, `TIP_SELL 0.001`, `BASE_FEE 0.000005` | **[P]** real SOL whatever the quote |
| 91 | `LAMPORTS = 1e9` | **[Q]** → `10^decimals` |
| 93 | `COPY_SOL = 1.0` | **[P]** for the cap; **[F]** for the resulting edges |
| 102-104 | `BALANCE_TWIN_REL 0.01`, `BALANCE_TWIN_ABS_LAMPORTS 10_000_000` | **[X]** the input is `meta.preBalances`, the wallet's **SOL** balance. On a quote-asset curve the buyer spends token inventory and its SOL barely moves — the rule stays valid and becomes **powerless**. It needs a second leg over `pre/postTokenBalances`, which `decode.rs` does not parse at all. |
| 112 / 115 / 124 / 135 | `FLOWX_LEAD_SELL_LAMPORTS 500_000_000`, `ONE_SOL_LAMPORTS`, `LADDER_T5_F5_LAMPORTS`, `LADDER_CREATOR_SELL_LAMPORTS` | **[F]** → fractions of `virtual_quote + real_quote` |
| 117-140, 162 | `LADDER_*_PX`, `TRAIL_DRAWDOWN`, `PEAK_STOP 0.85` | **[=]** and provably safe: they compare the pool price to itself over ≤ 20 slots (~8 s), while the quote asset's FX drift is 35 bp/hour = **0.08 bp** over that window, against stops 450–1,500 bp wide |
| 169-205 | `Trade.sol` / `.vs` / `.rs` | **[Q]** quote raw units |
| 184 / 188 | `Trade.ts`, `Trade.pre_lamports` | **[X]** see D16 and lines 102-104 |
| 234-241 | `buy_tokens` | **[=]** arithmetic, **[F]** rounding (D10) |
| 418-553 | `Outcome.*_lam` integer vectors | **[Q]** rename to `*_q`, same integers — `MATH_ENGINE_V3` §4's "all flow tests read integer lamports" survives verbatim |
| **1420-1422** | **`Position::pnl`** | **[P] — the one mandatory price in the engine.** `sold_sol` and `copy_sol` are quote; `TIP_BUY + BASE_FEE + n_sells·(TIP_SELL + BASE_FEE)` are SOL. |

**`engine.rs`**: `93 DEFAULT_SIZES [1,2,3]` **[P]**/**[F]**; `191 min_trigger_sol 0.5` **[F]**;
`193 max_curve_sol 60.0` **[F]** ("at most twice the launch size" on a ~30-SOL-equivalent StonkFun
curve); `212 veto_dust_dev_buy` **[F]**; `763-765` create skip on `!is_sol_quote()` **[X]**;
`768-789` synthetic create trade **[X]** (D12); `824-826` trade skip **[X]**; `908-909` the whole
lane-W admission test **[F]**; `1293 dev_bucket` edges **[F]**.

**`score.rs`**: `82 CONF_MIN_F5_OTHERS 1.0` **[F]**; `95 DEFAULT_WALLET_TRIGGER_MIN_SOL 2.0` **[F]**
(the headline gate); `688-698 dev_bucket` edges `0.001/0.5/2.0/10.0` **[F]**;
`1246-1268` and `1400-1418` the `>= 1.0` all-time counters **[F]**;
`2256-2258 MOTION_MIN_G_OTHERS 0.5` **[F]**;
`2739-2754 class_default_policy(size_median >= 3.0)` **[F]**;
`3285-3293` wallet class `1.5 / 1.0 / 0.5` and `3436-3443` creator class `1.0 / 0.5 / 0.8`
**[F] and re-fit, not converted** — they were calibrated on pump SOL curves, and StonkFun's launch
cost fell 0.29 → 0.03 SOL on 2026-09-05/06, which changes the creator population outright;
`3311` headline `size_sol >= wallet_trigger_min_sol` **[F]**.

**`registry.rs`**: `80 SIZE_HINT_BIG 3.0`, `config.rs:80 IMPACT_CAP_SOL 1.0`,
`config.rs:126 MAX_SIZE_SOL 10.0` **[P]**; `780-805 size_hint_sol` **[P] — the second unavoidable
price**; `826` the SOL-balance guard string **[X]** (the target spends quote inventory, never SOL);
`1502 QUICK_CHUNK_RULE` and `1520 LEAD_RULE` prose **[F]**;
`2078/2085/2226` CSV headers **[Q]** — **a CSV column whose unit varies per row is a trap; add a
`quote` column beside them**.

**`recorder.rs`**: `80 SIZE_EDGES [2,3,5]` and `81 DEV_BUCKETS` **[F]**;
`707-710 sol6(lam) = round6(lam/LAMPORTS)` **[Q]** — one function through which every SOL field on
the row passes; `918-920 u_share` **[X]** (numerator quote, denominator SOL lamports — meaningless on
a quote-asset curve unless the denominator becomes the buyer's quote-token balance);
`config.rs:155 RECORD_SCHEMA_VERSION = 3` → **4**.

### 3.4 The cheap substitution that retires most of it

StonkFun sizes `virtual_quote` at a near-constant notional whatever the quote asset: measured median
across every live pool — SPYx **30.93 SOL**, NVDAx 30.07, QQQx 30.81, TSLAx 31.64, AAPLx 32.15,
SPCXx 30.85, WBTC 30.49, ZEC 28.62, PUMP 27.40, HYPE 29.07, OPENAI 33.17, ANTHROPIC 33.32,
DOGE 29.11, xSOL 28.04, TAO 28.62, STONK 42.45. **Fifteen of sixteen inside 27.4–33.3 SOL.**

So a converted SOL threshold lands within ~10% of the curve-fraction equivalent — but **the exact
test is the fraction itself, and the fraction is free**: both `virtual_quote` and `real_quote` are in
the `PoolState` the decoder already reads and in the `TradeEvent` itself. Every **[F]** above becomes
`x / (virtual_quote + real_quote)` and **needs no price at all**.

---

## 4. The book and data model

### 4.1 The three candidates

**A. Separate accumulators per (venue × quote asset). Rejected — arithmetically impossible.** The
live registry holds 60,800 wallets and 11,890 creators with `MAX_OUTCOMES = 50` (`config.rs:51`) and
about 8.5 outcomes per wallet per lifetime. Splitting by 3 venues × 16 quote assets = 48 buckets puts
the median wallet under **0.2 outcomes per bucket**, against `min_samples = 3` (`config.rs:244`),
`CONF_MIN_N = 5` (`score.rs:80`) and `DEFAULT_EXIT_MIN_ROWS = 30` (`score.rs:89`). Nothing would ever
be confirmed again. Memory is worse: ~39 kB per wallet → **11.7 GB at the 300,000-wallet cap** on a
3.7 GB box.

**B. One book, everything normalised into SOL at the row's price. Rejected on meaning.** The
conversion error is tolerable (3–30 bp against a 200 bp smallest edge). The problem is that it
**pretends two populations are one**: the good/bad and hot/cold gates were fitted on pump SOL curves,
and StonkFun is a different launchpad with a different creator population. Normalising makes
`f5_median >= 1.0` comparable in *units* while remaining incomparable in *meaning*. And a normalised
row cannot be un-normalised.

**C. Recommended. One book per (role, address); dimensionless accumulators stay single; the
unit-bearing gates move onto a curve fraction; venue and quote ride on the row as two bytes.**

### 4.2 Model C in detail

1. **Returns pool with no conversion at all.** `t1`, `t1_reach`, `flow`, `flow_reach`, the twelve
   `ext` exit means, `t1_s2/s3`, `t1_reach_s2/s3` are profit per unit of position. They already drive
   `edge_reach`, `std_reach`, `sharpe`, `t_stat`, `win_reach`, `conf`, `capture`, `exit_advice` and
   `follow_score`. **Nothing changes, and the sample size is preserved in full.** This is the whole
   reason C works.
2. **Unit-bearing figures get two representations on the outcome row.** The exact integer in the
   pool's own quote raw units (the re-simulation contract), and a **curve fraction**
   `x / (virtual_quote + real_quote)` — dimensionless, exact and free. The gates at
   `score.rs:1246-1268`, `:3285-3293`, `:3436-3443`, `:2256`, `engine.rs:909`,
   `curve.rs:112/115/124/135` move onto the fraction.
3. **Venue and quote become one byte each:** `venue: u8` over
   `{pump_curve, pump_curve_custom_quote, launchlab}` (leave room for `pumpswap`, `raydium_cpmm`) and
   `quote: u8` indexing the asset table. `score_wallet` already filters its own ring twice
   (`live_rows(os, &w, 2)` at `score.rs:3304`), so a `by_venue` cut is the same pattern.
4. **Venue mix uses the histogram the crate already has.** `route::RouteHist` (`route.rs:100-140`) is
   exactly the right shape — a fixed array of known labels plus one Boyer-Moore "other" bucket,
   88 bytes, constant memory, mergeable across checkpoints. Add a parallel `VenueHist` with 4 labels
   (72 B) rather than inventing anything.
5. **The price is stored on the row and used for exactly three things:** netting SOL tips out of
   `Position::pnl`, `size_hint_sol`, and cross-asset reporting. Stored as the exact rational
   `(num, den)` plus `price_pool`, `price_slot`, `price_conf_bp`, never as an `f64`.
6. **Classes are re-fitted per venue, not converted.** `WalletClass` / `CreatorClass`
   (`score.rs:2305-2367`) keep their shape; the numbers become a per-venue table seeded from the pump
   values and re-measured from the study week. Until a venue has enough rows its entries are
   `Neutral` — already how the crate treats `n < 2`.

### 4.3 The memory budget

A wallet outcome row is 184 B and a creator row 200 B (`config.rs:59-68`, asserted in
`score::tests::outcome_sizes_match_the_documented_budget`), capped at 2,000,000 + 1,000,000 rows =
the documented **568 MB**. Adding `venue: u8`, `quote: u8` and two `f32` curve fractions is **+10 B**
after padding: +5.4% / +5.0%, or **+30 MB**.

The crate has made this decision once and recorded it: when checkpoint v8 took the wallet row from
136 B to 184 B, the wallet cap was cut from 3,000,000 to 2,000,000 *"to hold the documented 568 MB
total constant rather than let the budget grow by 184 MB behind the reader's back"*
(`config.rs:64-68`). **Follow it: cut `MAX_WALLET_OUTCOMES_TOTAL` to 1,900,000 and
`MAX_CREATOR_OUTCOMES_TOTAL` to 950,000.** The cost is a shorter tail before global eviction — from
40,000 to 38,000 fully loaded wallets — far from binding at today's 60,800 wallets averaging 8.5
outcomes.

---

## 5. The rows schema additions needed BEFORE the study week

`recorder.rs` writes the `rows_v3` schema of `docs/study_v3/SPEC.md` §4 at
`RECORD_SCHEMA_VERSION = 3` (`config.rs:155`), and `docs/study_v3/study_v3.py --tables-only` rebuilds
every table of `MATH_ENGINE_V3.md` from it.

**Adding keys is free.** `compact_rows` (`study_v3.py:1013-1045`) reads a fixed list of keys by name
and ignores every other key on the line, so the 184,148 rows already on the live process and the
30 MB already recorded are unaffected. **Renaming a key is not free.** Add, never rename.

| # | field | type | irreversible? |
|---|---|---|---|
| 1 | `venue` | `{pump_curve, pump_curve_custom_quote, launchlab}` | **🔴 IRREVERSIBLE.** A row already on disk has no way to say where it came from; back-filling means assuming `pump_curve`, which is right today and wrong the first minute the scorer listens to two venues. |
| 2 | `pool` | base58 | back-fillable, but everything else depends on it. `m` (base mint) stops being unique once a mint can carry several pools (D14). |
| 3 | `quote_mint` / `quote_decimals` / `quote_is_sol` | base58\|null / u8 / bool | back-fillable from chain **only if `pool` exists** |
| 4 | `quote_price_num` / `quote_price_den` / `quote_price_pool` / `quote_price_slot` / `quote_price_conf_bp` | u128 / u128 / base58 / u64 / u16 | **🔴 IRREVERSIBLE, and the single most important addition.** It is a point-in-time observation of a moving pool. SPYx/SOL moves 35 bp per hour and 146 bp overnight, so a price fetched a week later is not the price that applied. |
| 5 | `fee_rate_bps` | u32 | **🔴 IRREVERSIBLE.** `study_v3.py:33 FEE = 0.0125` is a module constant; on LaunchLab the realised rate is read from two accounts plus an instruction argument, all movable by `update_config` / `update_platform_config`. Record what applied at the trigger. |
| 6 | `curve_quote_total` | u64 | `virtual_quote + real_quote` at the trigger. **One `u64` that retires four hard-coded SOL constants**, because every SOL threshold can then be re-expressed offline as a curve fraction with no price at all. |
| 7 | `buys_q_k`, `sells_q_k`, `net_q_k`, `lead_sell_q_k`, `creator_sell_q_k`, `G_q`, `F5_q`, `side_sol_q` | integer arrays / u64 | the quote-raw-unit twins of the existing `*_lam_*` fields. **For a SOL row they are identical integers**; keep both names so `exit_variants.py` and existing rows keep working. |
| 8 | `ts` + `ts_source` | i64 + `{chain_event, slot_estimate}` | LaunchLab's event has no timestamp and the notification has no `blockTime`. A row must say which it carries. |
| 9 | `base_token_program`, `quote_token_program`, `base_transfer_fee_bps`, `quote_transfer_fee_bps` | base58 ×2, u16 ×2 | **effectively irreversible** — a mint's `TransferFeeConfig` is mutable and `newer_epoch` rolls. Without them the row's own `sim` cannot be reproduced from the instruction side. Verified 1% on `3K68Sy4…`. |
| 10 | `scaled_ui_multiplier`, `scaled_ui_effective_ts` | f64, i64 | **🔴 IRREVERSIBLE.** SPYx's value became effective at unix 1781755200 with a new one already staged. The scorer must never apply it; a human reconciling a row against an equity quote needs it, and it is only knowable at the time. |

**Everything else** — base decimals, pool creator, platform config, curve params — is static and can
be back-filled from chain at leisure.

### 5.1 The invariant to protect

`MATH_ENGINE_V3` §4: *"All flow tests read integer lamports, never floats: that is what makes a
recorded row re-simulate bit-for-bit."* It survives **if and only if** the unit of account becomes
the quote mint's own raw integer units and the SOL conversion is carried as an exact rational that is
itself part of the row. For a SOL-quoted row `quote_is_sol = true`, `quote_decimals = 9`, and the
`*_q_*` field is **byte-identical** to today's lamports — so every existing row and the whole
historical study re-simulate unchanged, and `net_q_k == buys_q_k − sells_q_k` is preserved verbatim.

### 5.2 `study_v3.py`

For the existing tables on existing rows: **no change needed** — `compact_rows` ignores unknown keys
and the `sim` block is already dimensionless. For the new rows, four one-line changes, each
impossible without the fields above:

| `study_v3.py` | today | change |
|---|---|---|
| `:33 FEE = 0.0125`; `:37-39 TIP_BUY / TIP_SELL / BASE` | module constants | read `fee_rate_bps` off the row; divide the three SOL costs by the row's price before netting (`:352`, `:399`) |
| `:34-36 LAM / LAM_I / HALF_LAM` used as absolute thresholds at `:452,469,487,491,510,513,528,540` | 1 SOL, 0.5 SOL | scale by `quote_decimals`, or better compare against `curve_quote_total` fractions |
| `:75 LANE_W_MIN = 1.0`; `:586-587 SIZE_EDGES (2,3,5)` | SOL cuts | per-venue, or curve-fraction cuts |
| `:751` `cls = "good" if f5_med >= 1.0 …`; `:791 hot` | SOL medians | per-venue tables |

One structural change: add `venue` to the `base` dict `compact_rows` builds (`:1029-1031`) so every
table can be cut by venue. **Without it a mixed rows file silently averages two populations into
each cell — exactly the failure `SPEC.md [A5]` was written to prevent.**

### 5.3 🔴 The ordering constraint

**The venue tag and the price block must exist on the row before the first LaunchLab or custom-pair
notification is admitted.** If the stream is switched on first, that week's rows are unusable for
anything except pump, and the books are permanently mixed with no way to separate them.

---

## 6. The checkpoint migration

`out/state.json` is at **version 8** and holds the accumulators as **positional** rows: `WalletRow`
(`score.rs:365-374`, 33 elements) and `CreatorRow` (`score.rs:705-720`, 33 elements), with a
hand-written deserialiser that already accepts 16-, 25-, 26- or 33-element rows and defaults what is
missing (`score.rs:620-660`, `:870-905`). This is the migration the crate has already done three
times.

* **Append** the new elements — `venue: u8`, `quote: u8`, `g_reach_frac: f32`, `f5_reach_frac: f32` —
  **after** the existing 33, exactly as v8 appended the context and per-size columns after the nested
  extension block, and for the same reason (`score.rs:712-719`).
* A **v8 file read by a v9 binary** yields `venue = pump_curve`, `quote = SOL`, fractions `0.0` —
  which is **correct for every row in the book today**, because every one is a pump SOL curve.
  **No book is lost, no entry is re-scored, no `follow_list` entry moves.**
* **Gate every fraction-reading figure behind the existing generation mechanism.**
  `WalletOutcome.ext.policy_gen` (`score.rs:360`) already does this job for the per-size columns:
  `live_rows(os, &w, 2)` at `score.rs:3304` excludes rows written before the sweep existed, so the
  report never quotes a decay that was never measured. Bump it to `3` (or add a parallel `unit_gen`)
  and a fraction-based gate reads `0` only on rows that genuinely have none.
* `registry_archive.jsonl` is append-only, keyed by address, last line wins (`registry.rs:88
  ARCHIVE_DEF`). **Unaffected.**
* `EngineStats::add` (`engine.rs:435-…`) sums every counter field by field and is pinned by
  `stats_add_covers_every_field`. New counters (`skipped_quote_by_mint`, the per-`(program, disc)`
  decode counters of D1) **must** be added there in the same commit or the test fails — which is the
  intended behaviour.

**Acceptance test.** Copy the live `out/state.json` to a scratch path, load it with the v9 binary,
write it back, and assert: identical wallet and creator counts, identical `follow_list`, identical
`sharpe`/`edge_reach` on a sampled 100 entries, and `venue == pump_curve` on 100% of rows.

**Rollback.** A v9 file read by a v8 binary must be avoided — snapshot `out/state.json`,
`out/registry.json` and the latest `creators_*.json` **before** the first v9 start, and keep the v8
binary on disk.

---

## 7. The sequenced plan

Each step names what it ships, the checkpoint it needs, whether the books change, its acceptance test
and its risk to the live process. **Steps P0–P3 are what gets the week of rows started.**

### P0 — Program-gated event dispatch. **Ship first, today, on its own.**

* **Ships:** D1, D2, D3.
* **Files:** `decode.rs:453-458`, `:498-499`, `:635-678`, `:679-709`, `:711-745`.
* **Checkpoint:** unchanged (v8). **Books:** unchanged. **Schema:** unchanged.
* **Acceptance:** the D1/D2/D3 tests in §2.1; plus a 30-minute shadow run on a captured notification
  file showing pump decoding byte-identical to the current binary and the 50 unexplained
  `decode_failures` resolved into named `(program, discriminator)` counters.
* **Risk: none.** No new subscription, no schema change, no book change. It closes the discriminator
  collision — the highest-severity item in this plan — and can only reduce what reaches
  `decode_trade`.

### P1 — The quote-price feed. **Ship as a sidecar, not a crate change.**

* **Ships:** design B of [`PRICING.md`](PRICING.md) — one `getMultipleAccounts` over 34 pool accounts
  at 1 Hz, appending `{slot, mint, num, den, pool, conf_bp}` rows to a `prices.jsonl` the recorder
  reads (last line per mint wins). 86,400 calls/day = **2.59 M credits/month ≈ $13**, free inside a
  Business plan. Staleness ≈ 730 ms from this box.
* **Why a sidecar:** it satisfies the irreversibility constraint of §5 item 4 **without touching the
  running crate at all**, and it can be started before P0 lands. Fold it into the crate later if
  wanted.
* **Files:** a new standalone binary/script; **nothing in `~/pump_scorer/src`**; writes outside
  `out/` and `logs/`.
* **Checkpoint / books / schema:** unchanged.
* **Acceptance:** 24 h of rows with no gap longer than 5 s; the two deepest routes per asset agreeing
  within the measured 3–30 bp; the WBTC row agreeing with Chainlink WBTC/USD ÷ SOL/USD to within the
  measured median abs 5.2 bp.
* **Risk: none to the scorer.** It is a separate process on a separate credit line.

### P2 — `rows_v3` schema v4 + checkpoint v9. **🔴 Must precede P3.**

* **Ships:** the ten field groups of §5, `RECORD_SCHEMA_VERSION 3 → 4` (`config.rs:155`), the
  checkpoint append of §6, `MAX_WALLET_OUTCOMES_TOTAL → 1,900,000` and
  `MAX_CREATOR_OUTCOMES_TOTAL → 950,000` (`config.rs:59-68`), `VenueHist` (`route.rs`), the
  `venue`/`quote` bytes and two `f32` fractions on both outcome rows, and the `venue` key in
  `study_v3.py compact_rows` (`:1029-1031`).
* **Files:** `recorder.rs` (`:707-710`, `:820-833`, `:955-962`), `score.rs:365-374`, `:620-660`,
  `:705-720`, `:870-905`, `config.rs:59-68`, `:155`, `route.rs`, `docs/study_v3/SPEC.md`,
  `docs/study_v3/study_v3.py`.
* **Checkpoint:** **v8 → v9**, back-compatible. **Books:** unchanged in value.
* **Acceptance:** §6's round-trip test; plus `study_v3.py --tables-only` over a mixed file of old v3
  rows and new v4 rows reproducing **every** `MATH_ENGINE_V3` table bit-for-bit from the v3 subset;
  plus a v4 pump SOL row whose `*_q_*` integers are byte-identical to its `*_lam_*` ones.
* **Risk: medium — the only step that rewrites the checkpoint.** Snapshot `out/state.json`,
  `out/registry.json` and the latest `creators_*.json` first; keep the v8 binary. All new fields on a
  pump SOL row take their trivial values, so the live report's numbers must not move at all — if any
  do, stop.

### P3 — LaunchLab ingestion and decoding, **rows-only**. ← **the first day the study week can start**

* **Ships:** §1's OPT2 subscription behind `--venue launchlab` (default **off**), D4–D16, D14's
  `(venue, pool)` keying, and the raised `--credit-budget` (`config.rs:241`).
* **The critical design choice: rows yes, books no.** LaunchLab trades are decoded, evaluated and
  **written to `rows_v4` with `venue = launchlab`**, but `record_wallet` / `record_creator` are gated
  to `venue == pump_curve` until P6. That is the same gating mechanism D24 introduces, used here as a
  valve. **The books are provably untouched while the week of rows accumulates.**
* **Files:** `ws.rs:50-53`, `:180-205`, `:300-320`, `:415-425`; `decode.rs` (new LaunchLab module);
  `engine.rs:313-315`, `:763-789`, `:820-826`, `:847-855`, the `mints` map; `config.rs:21`, `:241`,
  the `--venue` flag; `curve.rs:177-179`, `:234-241` (per-venue fill).
* **Checkpoint:** v9, unchanged by the flag. **Books:** unchanged while gated.
* **Acceptance:** the replay-harness test of §2.2 reproducing `2WoZ…` to the unit; one hour live with
  the flag on showing `rows_v4` lines with `venue = launchlab`, a non-null `quote_price_num/den`,
  `fee_rate_bps = 12500`, and **zero** new entries in `evaluated_wallet` / `evaluated_dev`;
  `credits_used` growth within the 15,000–30,000/h band of §1.3.
* **Risk: medium.** The new subscription shares the connection, so a LaunchLab-side problem could
  trip `MAX_REJECTIONS_AFTER_SUBSCRIBED = 20` (`ws.rs:180-205`) and kill the process. Mitigate by
  making that counter per-subscription in the same change, and by turning the flag on **after** a
  clean hour at v9 with it off.

### P4 — pump Custom Pairs hygiene

* **Ships:** D17–D21. Pure decoding hygiene; it changes *which* trades are admitted only in the case
  that is currently failing **open**, which is the case nobody wants admitted.
* **Files:** `decode.rs:44-48`, `:172-178`, `:210-216`, `:859-890`, `:892-923`, `:925-932`.
* **Checkpoint / books:** unchanged. **Acceptance:** `bytes_unread == 0` on every current pump
  create/trade/complete; an `Unknown` quote classified as not-SOL.
* **Risk: low.**

### P5 — Gate the books

* **Ships:** D22, D23, D24.
* **Files:** `engine.rs:763-765`, `:818-821`, `:824-826`, `:919-929`, `:1103-1104`;
  `recorder.rs:289-293`.
* **Checkpoint:** unchanged. **Books: CHANGE.** This stops a live leak — `facts.skip` gates only the
  study rows today, so the books hold **546,822** entries against **184,148** rows.
* **Acceptance:** after the change, `evaluated_wallet + evaluated_dev` must track `recorder_rows`
  within the known admissibility delta; the `follow_list` diff must be explainable entry by entry.
* **Risk: high to the numbers, none to the process.** Snapshot `out/registry.json`,
  `out/state.json` and the latest `creators_*.json` before it lands, and **record the change in the
  report's `definitions`** — the numbers will move and a reader must be told why.

### P6 — The unit re-derivation, in shadow first

* **Ships:** §3's curve-fraction substitution for every **[F]** constant, the per-venue class tables,
  `Position::pnl` and `size_hint_sol` reading the row's rational price.
* **Files:** `curve.rs:84`, `:112`, `:115`, `:124`, `:135`, `:1420-1422`; `engine.rs:909`, `:1293`;
  `score.rs:1246-1268`, `:2256`, `:3285-3293`, `:3436-3443`; `registry.rs:780-805`.
* **Acceptance: run both gates on the same row and report the disagreement rate before either is made
  load-bearing.** Ship the fraction gate only when the shadow disagreement on pump SOL rows is under
  a pre-agreed threshold.
* **Risk: high — it moves every gate.** Behind a flag, last.

### P7 — Open the books to LaunchLab

* **Ships:** re-fitted `WalletClass` / `CreatorClass` cut points per venue from the study week, then
  removing P3's book valve.
* **Prerequisite:** a week of `venue = launchlab` rows and the P6 shadow comparison.
* **Risk: high to the numbers.** Same snapshot discipline as P5.

### 7.1 What to ship first, in one line

> **P0 today (no risk, closes the discriminator collision); P1 as a sidecar in parallel (no crate
> change); P2 next (the irreversible schema and the checkpoint bump); P3 immediately after with
> `--venue launchlab` on and the books valved shut. That is the day the week of rows starts.**

P4–P7 can follow at any pace without costing the study anything.

### 7.2 🔴 The two irreversible mistakes

1. **Admitting a non-pump outcome into the books before the venue tag exists.** There is no
   after-the-fact way to tell a LaunchLab outcome from a pump one inside an accumulator: the ring
   holds `WalletOutcome`s and `mint` is already a 64-bit truncation (`Pubkey::hash64`,
   `decode.rs:87-91`). **P2 must precede P3.**
2. **Recording a study week without the price block.** There is no cheap archival query that recovers
   the price that applied at a given slot, and the quote asset moves 35 bp/hour. **P1 must precede
   P3.**

---

## 8. What the math engine cannot say yet, and what the week of rows should settle

### 8.1 Cannot say yet

* **Nothing in `MATH_ENGINE_V3` has been measured on LaunchLab.** Every threshold in it is in SOL and
  every class cut point was fitted on pump SOL curves. **Zero LaunchLab rows exist.** The document is
  silent on this venue, not wrong about it.
* **The per-size edge.** The 1 / 2 / 3 SOL sweep cannot be ported: depth, fee stack and the trader
  population all differ. §6.5 of the specification says the pool runs out first — median 5% exit
  **1.13 SOL** — so the shape of the decay curve is probably different too, not just its level.
* **Whether the wallet and creator classes transfer.** The *behaviour* does: 45.8% of stock-quoted
  StonkFun creators sell inside 30 slots against 37.6% on the SOL control of the same launchpad. The
  *cut points* almost certainly do not: the launch cost fell 0.29 → 0.03 SOL on 2026-09-05/06, which
  changes who deploys.
* **Whether the buy signal survives.** Between **5% and 37%** of LaunchLab buys expose their
  quote-in amount pre-execution — the range is the top-level share of the buy tape, which varies
  7.7%–29.3% across four independent windows (37.4% of window R's `buy_exact_in` legs, ~5–8% in the
  quiet windows). **The previously quoted 15.0% is withdrawn**: it pooled a target-selected burst
  window with a quiet one and also counted 20 embedded-CPI buys whose payload `amount_in` is a **`0`
  sentinel** (`LAUNCHLAB_STONKFUN.md` §4.2/§4.3). The engine's lane-W admission test is a *trigger
  size* test. On the majority of routed buys it degrades to a bracket, and nothing in the current
  engine knows how to score a bracket. **Plan on the low end of the range.**
* **The realised fill rate.** The target's own is **27%** (73 of 100 `Custom(6004)`). Ours is
  unknown, and it sets the landing cost per landed round trip (§7.3 of the specification).
* **The CPMM trade fee** on `cpswap_config CRRS5ieQ…` — so every exit figure is an upper bound.
* **Whether a LaunchLab launch can have a position-0 fill state at all.** `PoolCreateEvent` carries no
  virtual reserves and their derivation from `CurveParams` is not established (D12), so lane C has no
  state until the first real trade.
* **The FX term.** The engine has never separated "the coin moved" from "the quote asset moved
  against SOL", because until now the quote *was* SOL.

### 8.2 What the week should settle

1. **The per-venue edge**, in curve fractions rather than SOL, at each size bucket — and whether
   LaunchLab's 2.15% bond rate (against 0.58% on the matched SOL control) shows up as a higher
   `t1_reach` or is eaten by the 250 bp fee stack.
2. **The token-tax fork as a feature.** 0 / 100 / 300 bps is a pre-trade observable on 100% of
   mints. The week should show whether the 0-bps branch (17.3% of mints) is the only tradeable one,
   as §7.3 of the specification predicts, or whether the 100-bps branch clears too.
3. **Per-venue class cut points** for `WalletClass` and `CreatorClass`, replacing the seeded pump
   values, with the affiliated-run detector's transfer to LaunchLab confirmed or refuted on rows
   rather than on the 63.3%/65.6% co-slot statistic.
4. **Whether the top-level lane is separable and better.** The top-level share is **7.7% / 9.2% /
   17.6% / 29.3%** across four independent windows and moves 4.6%–30.7% minute to minute inside one
   of them (design effect ≈ 4.2 against binomial). `trigger_route` already exists on the row; the
   week should say whether triggers we can fully decode pre-execution score differently from
   bracketed routed ones — **and it is the only sample large enough to settle the share itself**,
   which needs ≈ 3,000 legs per cell for ±3 pp.
5. **The lamport-gate vs curve-fraction-gate disagreement rate** on pump SOL rows (P6's shadow), which
   is what licenses moving every **[F]** constant.
6. **Whether `PoolState.status != 0` as a hard veto costs anything.** 95.1% of migrations land within
   2 slots, but the tail is 5,628 slots.
7. **The realised fee rate distribution.** `fee_rate_bps` on the row will show whether 12500 is
   actually universal or whether `update_platform_config` moves it inside a week.
8. **Whether the two venues' populations are as different as §5 of [`LIFECYCLE.md`](LIFECYCLE.md)
   says.** If pump Custom Pairs really has no run to beat and no flow behind it, the week's rows
   should show lane C firing on LaunchLab and almost never on pump custom pairs — a cheap,
   falsifiable prediction.

---

## 9. The week-long study

**Revision 2, 2026-09-11.** This section exists because everything above is a decoding plan and
nothing above is a *decision*. The week of rows is the only instrument that can settle whether we
trade this venue at all. It is worth writing down precisely what it must capture, what it will be
able to say, how much of it counts as an answer, and what the answer licenses — **before** it starts,
because the expensive failures here are all failures of omission.

### 9.1 What must be recording before the week starts, and why each is irreversible

An item is **irreversible** if, having not recorded it, there is no query, archival service or
re-derivation that recovers it afterwards. Everything else is back-fillable and therefore not a
launch blocker. Six items are irreversible; the rest are ordering constraints that protect them.

| # | must be live before the first LaunchLab / custom-pair notification is admitted | why it cannot be recovered |
|---|---|---|
| **W1** | **`venue` on every row** (§5 field 1) and **`(venue, pool)` as the engine key** (D14) | A row on disk carries no provenance. Back-filling means assuming `pump_curve` — correct for every row written so far and wrong from the first minute two venues share the process. The books are worse than the rows: `WalletOutcome` already truncates `mint` to 64 bits (`decode.rs:87-91`), so **a LaunchLab outcome inside an accumulator is indistinguishable from a pump one for ever.** This is why **P2 must precede P3**, and it is the single most expensive mistake available this week. |
| **W2** | **The quote-price block** — `quote_price_num/den/pool/slot/conf_bp` (§5 field 4) | A point-in-time observation of a moving pool. SPYx/SOL moves **35 bp/hour and 146 bp overnight**; there is no cheap archival query that returns the price that applied at a given slot. A row without it can be re-simulated in quote units for ever and converted to SOL never — which means **no P&L, no cross-venue comparison, and no answer to "is LaunchLab better than pump"**. **P1 must precede P3.** |
| **W3** | **`fee_rate_bps` at the trigger** (§5 field 5) | `total_fee_rate` is per-pool mutable state, movable by `update_config` / `update_platform_config`, and it is **already not universal**: the graduating pool of D10b runs at **17500**, not StonkFun's 12500, and window R saw three distinct platform configs. Reading it later reads *today's* value, not the one that applied. |
| **W4** | **`base_transfer_fee_bps` / `quote_transfer_fee_bps` and the two token programs** (§5 field 9) | A Token-2022 `TransferFeeConfig` is mutable with an epoch roll; the newer rate overwrites the older one in the account. **56.5% of window-R legs already have `arg ≠ event` because of it.** Without the bps on the row, the row's own `sim` cannot be reproduced from the instruction side at all. |
| **W5** | **`scaled_ui_multiplier` / `scaled_ui_effective_ts`** (§5 field 10) | A staged multiplier replaces the live one at a wall-clock instant. After the roll there is no record of which one applied to a row. Only a human reconciling a row against an equity quote needs it — but only the recorder can capture it. |
| **W6** | **`ts` + `ts_source`** (§5 field 8) | LaunchLab's `TradeEvent` has no timestamp and the Helius notification has no `blockTime` (`has_blockTime_field: 0` over 8,242 + 3,599 notifications). A slot→time estimate made a week later uses a different anchor pair than the one live at the time. A row must carry **which** it holds, or the whole 30-day ring is silently mixed. |

And four **decode-honesty counters**, which are not row fields but are equally irreversible, because a
week of rows with no failure accounting cannot be audited afterwards:

| # | counter | why |
|---|---|---|
| **W7** | `alt_unknown_table` / `alt_stale` / `alt_index_out_of_range`, each separate from `not_launchlab` | A cold or stale ALT cache produces **no pool, no mints, no side** — byte-for-byte the same observable as "this is not a LaunchLab transaction". Folded together, a silenced feed looks like a quiet venue. 336 distinct tables appeared in 316 seconds, so first-sight tables are the common case, not the rare one. |
| **W8** | `decode_refused{reason, route}` | 26 of 902 window-R legs (2.9%) match no rule and **must refuse**. If refusals are not counted per route, the arrival of a new router looks like a drop in volume. |
| **W9** | `size_bracketed` vs `size_exact`, and `side_unknown` | A router-declared sell size is an **upper bound** (§4.2). A week of rows that records brackets as points cannot be re-analysed into brackets afterwards, and every sizing conclusion drawn from it is contaminated by an unknown number of 1.33× and 3× errors. |
| **W10** | `trigger_route` (top-level program) and `trigger_stack_height` on every row | The top-level share is a random variable between 7.7% and 29.3% (§3). Without the route on the row there is no way to ask *afterwards* whether fully-decoded triggers score differently from bracketed ones — which is question 4 of §8.2 and the whole justification for the pre-confirmation work. |

**What is *not* a blocker.** Base decimals, pool creator, platform config identity, curve params,
mint metadata, the CPMM pool that a graduated pool migrated into: all static, all back-fillable from
chain at leisure. Do not delay the week for them.

### 9.2 What the week will be able to answer that we cannot answer now

Split by venue and by quote asset, because those are the two axes on which the current engine is
silent. **Today: zero LaunchLab rows exist and every threshold in `MATH_ENGINE_V3.md` was fitted on
pump SOL curves.**

**Per venue** — `pump_curve` (SOL), `pump_curve_custom_quote`, `launchlab`:

1. **The per-size edge, in curve fractions rather than SOL.** The 1 / 2 / 3 SOL sweep cannot be
   ported: depth, fee stack and trader population all differ, and §6.5 of the specification says the
   pool runs out first (median 5% exit **1.13 SOL**). With `curve_quote_total` on the row, every SOL
   threshold is re-expressible offline as a fraction of the curve **with no price at all** — so this
   question is answerable in quote units even if the price feed is imperfect.
2. **Whether the class cut points transfer.** The *behaviour* does (45.8% of stock-quoted StonkFun
   creators sell inside 30 slots against 37.6% on the matched SOL control). The *cut points* almost
   certainly do not — the launch cost fell 0.29 → 0.03 SOL on 2026-09-05/06, which changes who
   deploys.
3. **Whether the bonding advantage is real or is eaten by the fee stack.** LaunchLab's 2.15% bond
   rate against 0.58% on the matched SOL control, against a 250 bp round-trip fee load.
4. **Whether lane C can fire at all on LaunchLab.** `PoolCreateEvent` carries no virtual reserves and
   their derivation from `CurveParams` is not established (D12), so a LaunchLab launch has **no
   position-0 fill state** until its first real trade. The week says whether that costs the lane or
   merely delays it by one trade.
5. **Whether the decodable lane is separable and better** (W10): do top-level triggers, whose size we
   know exactly, score differently from routed triggers whose size is a bracket?
6. **The realised fill rate.** The target's is **27%** (73 of 100 `Custom(6004)`); ours is unknown and
   it sets the landing cost per landed round trip.
7. **Whether `pool_status != 0` as a hard veto costs anything.** 95.1% of migrations land within 2
   slots; the tail is 5,628 slots.

**Per quote asset** — the axis that does not exist at all today, because until now the quote *was*
SOL:

8. **The FX term, separated from the coin term.** Every LaunchLab return is currently "the coin moved
   × the quote asset moved against SOL" collapsed into one number. With W2 on the row, the week
   decomposes them — and that is the difference between a trading edge and an accidental long
   position in a tokenised equity.
9. **Whether an xStock-quoted curve behaves like a memecoin-quoted one.** Window R: **57 distinct
   quote mints over 138 pools in 316 seconds**, of which xStocks are **54.7%** of legs and **wSOL is
   2.3%**. A single "LaunchLab" cell averages two populations.
10. **Which quote assets are exitable at our size.** §6.5's exit figures are **upper bounds** because
    the CPMM trade fee on `cpswap_config CRRS5ieQ…` is not established; a week of realised exits in
    quote units bounds them from below.
11. **The token-tax fork as a tradeable feature.** 0 / 100 / 300 bps is a pre-trade observable on
    100% of mints (W4). Does the 0-bps branch (17.3% of mints) turn out to be the only tradeable one,
    as §7.3 of the specification predicts, or does the 100-bps branch clear too?
12. **Whether `fee_rate_bps` is stable.** 12500 is StonkFun's stack; 17500 already exists on chain
    (D11). The week shows whether `update_platform_config` moves it inside seven days.

### 9.3 The minimum sample per cell for an answer to count

**The variance is measured, not assumed.** Window R split into 100-slot buckets of ≥20 legs gives a
top-level share of 4.6 / 12.7 / 15.5 / 19.1 / 19.3 / 23.1 / 23.6 / 30.7 % — mean 18.6%, population
**sd 7.4 pp** against a binomial sd of 3.6 pp at the mean bucket size (113 legs). **Design effect
`DE = (7.4 / 3.6)² ≈ 4.2`.** The tape is over-dispersed by a factor of four against independent
sampling — slot-correlated, as one would expect from bursts and from single wallets firing repeatedly
— so **every textbook sample size in this study must be multiplied by ≈ 4.2.** Using
`n = DE · z²·p(1−p)/h²` and `n_arm = DE · (z_{α/2}√(2p̄q̄) + z_β√(p₁q₁+p₂q₂))² / Δ²`:

| quantity | target precision | n (naive) | **n required (× DE 4.2)** |
|---|---|---:|---:|
| a **share/rate** near 20% (e.g. the top-level share) | ±3 pp @ 95% | 646 | **≈ 2,700 legs** |
| a share near 20% | ±5 pp @ 95% | 233 | ≈ 980 legs |
| a **rare-event rate** near 2% (bond rate) | ±1 pp @ 95% | 808 | **≈ 3,400 launches** |
| a rare-event rate near 2% | ±0.5 pp @ 95% | 3,233 | ≈ 13,600 launches |
| a **50/50 fork** (the tax fork) | ±5 pp @ 95% | 384 | **≈ 1,600 mints** |
| **bond rate LaunchLab 2.15% vs pump-SOL 0.58%** | 80% power @ 95% | 856/arm | **≈ 3,600 launches per arm** |
| **creator-sell 45.8% vs 37.6%** | 80% power @ 95% | 566/arm | **≈ 2,400 launches per arm** |
| **fill rate 27% vs a hoped 40%** | 80% power @ 95% | 206/arm | **≈ 870 attempts per arm** |
| a **mean difference** of 0.25 sd (a small edge shift) | 80% power @ 95% | 253/arm | **≈ 530 rows per arm** |
| a mean difference of 0.5 sd | 80% power @ 95% | 63/arm | ≈ 130 rows per arm |

**The rule, stated as it should appear in the analysis script.** A cell reports a number only if it
holds **≥ 530 rows** for an edge/mean comparison, **≥ 2,700 legs** for a share, **≥ 3,400 launches**
for a rare-event rate, and **≥ 870 attempts** for a fill-rate comparison. Below that it reports
`insufficient (n=…)` — never a point estimate, never a cut point. **This is not conservatism; it is
the direct cause of the defect this revision fixed:** three of the six headline scalars in
`LAUNCHLAB_STONKFUN.md` were sub-1,000-sample point estimates and two of them failed to reproduce out
of sample by a factor of two.

**Is the week long enough?** Window R ran at **2.86 LaunchLab trade legs per second ≈ 247,000/day ≈
1.73 M/week**, so:

* **share questions** (≥ 2,700 legs) clear in **under 20 minutes** venue-wide, and clear **per quote
  asset for any asset holding ≥ 0.16% of flow** — comfortably including all ten of window R's top
  quote mints. **A week is far more than enough; the binding constraint is not volume.**
* **row-level edge questions** (≥ 530 rows per arm) depend on the *admission* rate, not the leg rate,
  and that is unknown until P3 runs. **Instrument it on day one**: if admitted LaunchLab rows run
  below ≈ 80/day per `(venue × quote-asset × size-bucket)` cell, the week cannot fill a 3-way cut and
  the analysis must collapse to 2-way (venue × size) with quote asset as a covariate.
* **launch-level questions** (≥ 3,400 launches per arm) are the genuinely binding ones. If StonkFun
  deploys fewer than ~490 new pools per day, **the bond-rate comparison does not resolve in one week
  and must be stated as such rather than reported at n = 800.** Count deployments from day one and
  publish the projected date the arm fills; do not discover this on day seven.

### 9.4 The decision the study is meant to settle, as a testable gate

**The decision:** *do we route real capital to LaunchLab / StonkFun, and if so on which quote assets
and at what size — or do we keep `pump_scorer` on pump and treat LaunchLab as observation only?*

Everything above is instrumentation for that one question. Stated as a gate that can be evaluated
mechanically at the end of the week, on the rows alone, with no judgement call:

> **GATE L.** Promote LaunchLab from observation to capital **iff all five hold**, each computed on
> cells meeting the §9.3 minimums, each on `venue = launchlab` rows and compared against the
> concurrent `venue = pump_curve` rows of the same week (never against the historical pump study,
> which is a different regime):
>
> **L1 — Decode integrity.** Over the week: `side_silently_wrong = 0` on the replay of §2.2's
> nine-signature suite; `identity_correct ≥ 97%`; `decode_refused + alt_unresolved ≤ 5%` of legs;
> and **every** refusal and bracket is counted (W7–W9). *A venue we cannot decode honestly is not a
> venue we can trade, and this clause is the one that fails fastest and cheapest.*
>
> **L2 — Edge exists in quote units.** The median realised `edge` on `launchlab` rows, in curve
> fractions, is **> 0 with a 95% CI excluding 0**, in at least one `(quote-asset × size-bucket)` cell
> holding ≥ 530 rows per arm — **after** the 250 bp round-trip fee load, the measured transfer-fee
> bps, and the realised landing cost per *landed* round trip at our measured fill rate.
>
> **L3 — The edge is the coin, not the FX.** With the W2 price block, decomposing each return into
> coin-move and quote-asset-move terms, the **coin term alone** satisfies L2. *If the edge is the FX
> term, we have discovered a long position in tokenised equities, not a trading strategy — and that
> is a different decision, taken by a human, not by this gate.*
>
> **L4 — It beats the alternative use of the same capital.** The `launchlab` cell's edge exceeds the
> same week's `pump_curve` cell edge by **≥ 0.25 sd with 80% power** (≈ 530 rows per arm, §9.3).
> Equal is not enough: LaunchLab costs a second stream, an ALT cache, a price sidecar and a
> per-quote-asset unit model.
>
> **L5 — It is exitable at our size.** Realised exits recorded in the week show that the target size
> clears at ≤ the slippage assumed in L2's cost stack, on the specific quote assets named in L2 —
> not on the venue in aggregate. §6.5's figures are upper bounds (the CPMM fee is not established),
> so this clause must be satisfied by **realised** exits, not modelled ones.
>
> **On failure:** any clause failing means LaunchLab stays at `--venue launchlab` rows-only with the
> books valved shut (P3's state), and the week's rows become the baseline for the next attempt. **The
> null result is a cheap, complete outcome — it costs one stream for one week and it retires a
> question that currently blocks the whole roadmap.** State which clause failed and at what n.

**Two things the gate deliberately does not test**, so that nobody reads a pass as broader than it
is: it says nothing about the **pump Custom Pairs** venue, which needs its own identical gate on its
own rows; and it says nothing about **copying the target specifically**, which depends on the
bracketed-size problem of §4.3 and needs the `trigger_route` cut of W10 before it can even be posed.
