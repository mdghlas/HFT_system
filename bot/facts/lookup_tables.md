# Address lookup tables — fact sheet

Written 2026-09-19 (Phase 2, after the 10-minute live recording). Read-only survey; nothing here is a decision unless
tagged **[design]**. Tags: **[measured]** = re-derived in this file from data in this tree, with the command named ·
**[doc]** = quoted from a document (in-tree path or URL, fetch date) · **[helius]** = a live RPC read I made ·
**[open]** = not established. Paths relative to `/home/mdghlas/HFT_system/`.

What I ran for the numbers below (no cargo, no edits outside this file):
1. one streaming pass over `bot/out/rec10_20260919T084649Z/frames/ws_20260919T080000Z.hftf.gz` (Python gzip reader,
   HFTF layout from `bot/src/frame.rs:79-87` — `u32 LE len ‖ u8 kind ‖ 3×u64 ‖ payload`, the record occupies `4+len`),
   counting frames, non-empty `meta.loadedAddresses` and the 690 listed-wallet frames;
2. a v0/v1/legacy wire parse of those 690 frames against their own `meta.loadedAddresses`
   (`bot/scripts/analysis/verify_alt.py`, `verify_meta.py` — promoted out of the session scratchpad 2026-09-19 so this sheet stays reproducible). Self-check: for all 111 non-v1 frames the first wire signature
   base58-encodes to the frame's own `signature` field, 0 mismatches — the payloads are the recording's, unaltered;
3. two live `getAccountInfo` reads of the tables Padre and pump mobile use [helius];
4. `WebFetch` of `docs.anza.xyz/proposals/versioned-transactions` (2026-09-19) for the append-only rule.

## 1. What an ALT is, and the one property that decides everything

An ALT is an on-chain account owned by `AddressLookupTab1e1111111111111111111111111` (43 characters) holding up to
**256** addresses after a **56-byte** header [doc: solana-sdk `address-lookup-table-interface/src/state.rs`,
`LOOKUP_TABLE_MAX_ADDRESSES`, `LOOKUP_TABLE_META_SIZE`; confirmed live — Padre's table reads `Owner:
AddressLookupTab1e1111111111111111111111111`, `Data Size: 7096` = (7096−56)/32 = **220 addresses** [helius]].
A v0 message cites one by `(table key, writable_indexes, readonly_indexes)`; the runtime resolves them **before
execution** and appends them after the static keys, writable first, and they **can never be signers**
[doc, quoted in-tree at `program/facts/runtime_rules.md:499-518`]. Every account index in a v0 instruction is an index
into `static_keys ++ loaded_writable ++ loaded_readonly` (`bot/facts/terminals.md:34-37`).

**The property: a cached `(table, index) → address` pair can go MISSING, never WRONG.**

> "address lookup tables are append-only and may only be closed if it's no longer possible to create a new lookup
> table at the same derived address." … "Address lookup tables may not be recreated at the same address because each
> new lookup table must be initialized at an address derived from a recent slot." … "Newly appended addresses require
> one slot to warmup before being available to transactions for lookups."
> [doc: docs.anza.xyz/proposals/versioned-transactions, fetched 2026-09-19]

The program has no instruction that overwrites or removes an index (create / freeze / extend / deactivate / close).
So a stale cache is **short**, not wrong: an index below what we cached resolves to the same address forever; an index
past it is a miss. That is what makes a cache a safe fix — **provided a miss discards instead of guessing** [design].
A frozen table (authority `None`) can never change at all; whether Padre's tables are frozen is **[open]** (the
jsonParsed read returns the 220 addresses but the meta fields were truncated; one targeted read would settle it).

## 2. What we measured live (10 minutes, 204,640 frames, slots 448,357,640–448,359,915)

Feed-wide: **68,687 of 204,640 frames (33.56%) carry a non-empty `meta.loadedAddresses`** [measured, pass 1; a second
independent pass in `bot/out/analysis/scan_result.json` (script `bot/scripts/analysis/scan.py`) gives the same 68,687 and adds that **all 68,687 are envelope v0** —
0 of 18,970 v1 and 0 of 59,459 legacy]. Padre's program `term9YPb…` appears in 532 frames, **532 of 532 with a table**
[measured, pass 1].

The 690 transactions by listed wallets, by terminal (my parse of every frame's wire against its own meta):

| terminal | frames | envelope | with a table | venue program (PUMP/PAMM) reachable **only** through the table |
|---|---|---|---|---|
| axiom | 578 (83 buys, 495 sells) | **578 v1** | **0** | 0 |
| padre | 67 (all discarded `unknown`) | 67 v0 | **67** (94 refs, 2 tables) | **67/67** PUMP; 27 also PAMM |
| direct | 32 (28 triggers, 1 ignore, 3 discards) | 32 v0 | 32 | **0** — PUMP static in 28/28 triggers |
| pump mobile | 11 (all discarded) | 11 v0 | 11 | **11/11** (PUMP 7, PAMM 4) |
| gmgn | 1 sell | legacy | 0 | 0 |
| bbrouter | 1 (router discard) | v1 | 0 | 0 |

Totals: **74 of the 81 v0 discard/ignore frames have the venue program ALT-only**; PAMM-only in 31. The three `direct`
`alt_unresolved` frames keep the venue static and lose only the quote-mint slot [measured].

Two facts that bound the damage and the fix:
- **No top-level instruction's program id was ever ALT-loaded** — 0 of 690 frames [measured]. The terminal is still
  identified (that is why Padre's 67 are attributed at all); what hides is the venue program Padre **CPIs into**,
  which sits in its `Route` account list. Tier 1 is layout-free but **not resolution-free**.
- **The coin mint never sits in a table.** Only **83 distinct addresses** are ever ALT-loaded across the 81 frames and
  every one is infrastructure: the two token programs, ATA, WSOL, USDC, pump's global `4wTV1Ymi…`, `pfeeUxB6…`,
  `jitodontfront…`, fee recipients, DEX program ids [measured]. Padre's own table reads as an infrastructure list
  live — System, WSOL, USDC, PUMP, Raydium CLMM/CPMM, Whirlpool, PumpSwap, Meteora, token programs, ComputeBudget,
  ATA [helius]. And Padre keeps the pump-suffixed coin mint **in the static keys in 67 of 67** frames [measured].

## 3. What it costs us today

- **81 of 82 discards in the window are ALT-involved; 78 of 82 are venue-blind** (padre 67, pump mobile 11). The 82nd
  is a v1 `router:bbrouter` [measured; counters at `replay_fast/counters.json`].
- By side: 67 of the 78 are **buys** (padre 61 buys + 6 sells, pump mobile 5 + 3, direct 1 + 2)
  [measured in the sibling pass from the frames' `logMessages`; not re-derived here].
- Rate: 67 lost buy triggers / 600.42 s = **402 per hour**. Against the 111 buys the detector did produce, that is
  **37.6% of the buy-side events invisible**.
- Edge at risk: Padre 11.9% of hot buys at +16.2%, pump mobile 2.4% at +13.1% → **2.24 of the 9.82 share-weighted
  percentage points = 22.8% of the hot-buy edge, from 14.3% of the trades** [arithmetic on `docs/DECISIONS.md:201-208`,
  whose own per-route result file is **[open]** — `bot/facts/terminals.md:350`].
- Axiom, 66.3% of that weighted edge, has **zero** exposure while it stays v1. The exposure is a v0 phenomenon and
  shrinks as terminals migrate; Axiom's own v1 move removed its share without any work by us.
- The scorer never saw this: `program_unresolved = 0` over the whole five-day archive, because it rebuilds the key
  list from `meta.loadedAddresses` (`scorer/src/decode.rs:1196-1220`). The bot deliberately does not
  (`bot/src/envelope.rs:12-14`), which is **correct**: the production trigger feed is `preconfSubscribe`, whose payload
  is "`version u8 ‖ slot u64 LE ‖ tx_index u64 LE ‖ status u8 ‖ wire tx` — **no meta, no logs, no inner instructions**"
  [doc `bot/facts/streams.md:12`]. So the recording's discards are an honest rehearsal of the pre-confirmation lane.
- ~~Corollary for decision 45: re-decoding Padre's `Route` alone recovers nothing; the cache is a prerequisite.~~
  **WITHDRAWN 2026-09-19 by the Padre decode (DECISIONS 47).** True of *tier 1*, false of the trade: Padre's mint,
  bonding curve and user are all in the STATIC keys (the curve confirmed by deriving `PDA(["bonding-curve", mint])`
  and finding it at the curve index, 298/298), and the leg's venue byte `0x05` names the venue without the program
  key. A decoded `Route` is a complete trigger with no ALT resolution. The cache is still wanted for pump mobile and
  for the general case — it is no longer on Padre's critical path.
- Not to be forgotten: `no_pump_ix = 3` per 600 s (18/h) — listed-wallet frames where no pump instruction was found
  at all. It has no alarm today; it is the only counter that can see a terminal going dark this way [measured].

## 4. The minimal fix and what it costs

**BUILT 2026-09-20** (`bot/src/alt.rs`, driven from `Detector::detect`; `bot/BUILD_LOG.md` W-E). The design below is what shipped,
with two changes, both recorded there: the two miss counters are also two `DiscardReason`s so they show per terminal in `counters.json`;
and the §4 refusal is applied to SELL triggers as well as buys (a mis-read lead sell fires a spurious protect exit — DECISIONS 50(c)).

[design] **An ALT cache below both tiers, in `envelope.rs`, between `TxView` and tier 1** — not inside tier 2, because
the missing address is the venue program itself in 74 of 81 cases.

- **Shape:** `HashMap<Pubkey, Arc<Vec<Pubkey>>>`, table key → ordered addresses. Resolution order: static keys, then
  every lookup's writable indices in lookup order, then every lookup's readonly indices
  [doc `program/facts/runtime_rules.md:507-514`].
- **Hot path:** one hash lookup plus a `Vec` index. No allocation, no network, ever.
- **Miss** (unknown table, or index ≥ cached length) = **discard with its own counter**, never a blocking fetch and
  never a guess; the table key goes to the RPC side task and the next trigger on that table resolves. Two counters,
  not one: `alt_unknown_table` (new table, benign, self-healing) and `alt_index_oob` (the table was extended and we
  have not refetched) — their alarm thresholds are [open], as all per-terminal thresholds are (`terminals.md:355`).
  **Corrected 2026-09-20** (`bot/BUILD_LOG.md` "detector debt review"): as first built, only the *unknown* arm queued
  the key. An out-of-bounds index queued nothing and `note_wanted` early-returned for any table already held, so an
  extended table was **never** re-fetched — the short copy was kept for the rest of the run and every later frame
  citing a new index discarded forever, which is the opposite of what this line says. Both arms now queue, the
  held-table guard is bypassed for the `Extended` reason, and the cooldown is the cached LENGTH we last asked at
  (one request per actual growth; a malformed index costs one request in total, not one per frame). Counted as
  `alt_refresh_requested`. Two related losses fixed with it: a key whose `try_send` the bounded channel refused was
  marked wanted anyway and never offered again (now counted as `want_dropped` and left offerable), and a failed
  `getMultipleAccounts` dropped its whole drained batch (now re-queued, counted as `fetch_failures`).
- **Working set is tiny and it discovers itself.** Table keys are in the wire bytes of every frame, so no discovery
  RPC is needed. Ten distinct tables cover all 690 listed-wallet frames: `DSaHkhDp17Uexb…` (Padre 67/67, 220 addresses,
  7,096 B [helius]), `QkxGPJo59CCMx4…` (Padre 27/67), `Hyif6eWb8x88RVr…` (pump mobile 11/11 and direct 27/32,
  183 addresses, 5,912 B [helius]), plus seven tables `direct` used once each [measured].
- **Credits:** `getMultipleAccounts`, 1 credit, ≤100 accounts per call → every observed table in one call. A 30 s
  refresh is 2,880 credits/day = **0.3%** of the ~1M-credit 24-hour shadow budget (`docs/DECISIONS.md:230-237`);
  1 s would be 86,400/day = 8.6%. **Not built as a blind periodic refresh of every held table** [design, 2026-09-20]:
  the demand-driven refresh above heals the same failure — an extended table — at a strictly lower credit cost, one
  round of discards later. The blind refresh remains available at the budget 46(f) priced, and `cfg.alt.refresh_s`
  is the fetcher's batching interval today, not a refresh cadence.
- **Memory:** protocol cap 8,248 B of account data per table, so a 64-table budget is **≤528 KB** against the
  recorder's measured `max_rss_kb` 14,848 [measured `run_summary.json`].
- **What it recovers on its own:** 6 buys per 600 s = **36 buys/hour** (pump mobile 5, direct 1) — those layouts are
  already decoded. Padre's **366 buys/hour** need the cache **and** the `Route` layout decode; whether that 60-of-86
  byte payload even yields side and size is [open] (`bot/BUILD_LOG.md:109-114`; Jupiter's same-named `route` is
  "not established" for size at `research/docs/launchlab/ROUTING.md:400`).
- **The failure mode that remains, and the rule that neutralises it** [design]: resolve **infrastructure addresses
  only**. Refuse to act — discard, with its own counter — whenever the **mint** or the **curve/pool** index of a
  real-SOL buy is ALT-resolved. Today that rule costs exactly nothing (0 of 83 ever-loaded addresses was a coin mint;
  Padre keeps its mint static 67/67), and it means a cached resolution can never name the wrong coin, whatever
  happens to the tables. The counter is the tripwire for the day a terminal puts mints in its table.
- **Sequencing** [design]: a cached resolution should promote a discard to a *trigger* only; it should not feed a
  size decision until the cache has been observed against a longer window (§6).

## 5. Should our own transactions ever use an ALT? No.

[design, and the evidence is one-sided] Our templates are BUY ~1,164 B with the three guard accounts (1,100 without,
1,072 as v1), SELL 790 B, migrated SELL ~1,090–1,155 B — all inside the 1,232-byte legacy/v0 cap, so there is no size
pressure to relieve [measured `bot/facts/templates.md:209,254,267,288`]. Against that: **v1 has no lookup tables at
all** and gives 4,096-byte messages with 64 inline addresses [doc `program/facts/runtime_rules.md:474-485,816`], which
is the format the whole system is already required to speak; ALT accounts can never be signers, so the hot key and the
nonce authority stay static regardless; a table is one more on-chain account with an authority key, rent, a one-slot
activation delay and a second source of truth for the classifier's build-time index record (`bot/SPEC.md §6.4`); and
an ALT adds a flat **8,248-byte** charge to the transaction's loaded-accounts data size [doc: SIMD-0186, status
"Accepted"; whether it is feature-gated live on mainnet is [open]], which our v1 `loaded_accounts_data_size_limit`
would then have to budget — a field whose v1 default is **0** and must be set explicitly or the first account load
fails (`runtime_rules.md:546-549`). Verdict: if a template ever outgrows 1,232 bytes, the answer is v1, not an ALT.
The ALT question is a **decoding** problem for us, never a landing-cost one.

## 6. Residual risks, ranked, each with the signal that detects it

1. **A terminal moves the venue program into a table** (already happened: Padre, pump mobile). Effect: tier 1 blind,
   the trade is not even counted as a pump trade. Signal: the per-terminal discard counter — it caught Padre in ten
   minutes — plus `no_pump_ix`, which today has **no alarm**. Fix: alarm `no_pump_ix` per hour alongside
   `discards_by_terminal` (`bot/SPEC.md §11`) [design]. **DONE 2026-09-20** (`bot/src/drift.rs`): `no_pump_ix` fires above
   18 + 3·√18 = 30.7 per hour, and the per-terminal test runs on the CLOSED hour (a partial hour's share depends on the order
   the hour arrived in) — so the alarm is up to 60 minutes behind, not ten.
2. **Table churn we have not measured.** Two tables for Padre and one for pump mobile over ten minutes says nothing
   about a week: how often they extend, create or close is **[open]**, and it is the number that sets the refresh
   cadence and the miss rate. Signal: `alt_index_oob` per table per hour, measured over the 24-hour shadow run
   before any threshold is set. Note the append-only rule (§1) bounds the damage to misses.
3. **A mint or a curve moves into a table.** Effect: we must not act. Signal: the §4 refusal counter; it is zero today.
4. **Pre-confirmation timing.** A cached copy is as of our last refresh; an extension in the transaction's own slot is
   not resolvable even by the runtime until the next slot [doc, §1], so the cache can be one slot *ahead*, never
   behind-and-wrong. Still, whether the preconf lane's terminal mix matches this post-execution recording is [open]
   (`STREAM_LIMITS.md`: preconf coverage is not continuous). Signal: the preconf hit rate per terminal in shadow.
5. **A table is deactivated and closed.** Transactions citing it then fail to load at all
   (`AddressLookupTableNotFound`), so we simply stop seeing them; the cache entry becomes dead weight, never a wrong
   answer. Signal: a table's frames going to zero.
6. **The ALT program's migration to BPF** (solana-program/address-lookup-table issue #1) puts the SlotHashes-based
   create/close rules under review; the append-only guarantee is not at risk, but "cannot be re-created at the same
   address" rests on those rules. Signal: re-check before relying on cache entries across that migration. [open]
7. ~~Whether the bonding curve sits in Padre's table.~~ **CLOSED 2026-09-19 (DECISIONS 47): it does not** — the curve
   is in the static keys on 298 of 298 single-leg SOL Routes, verified by PDA derivation from the static mint.

**In-tree error to correct** (propagate-corrections rule): `research/docs/launchlab/LAUNCHLAB_STONKFUN.md:1066` writes
the ALT program id with three extra `1`s (46 characters against the canonical 43) [measured]. Under `research/`, not
edited here; if that string is ever copied into a subscription filter it matches nothing.
