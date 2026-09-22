# Price coverage for the five-day run — a pool per quote asset, verified from raw bytes

Companion to `PRICING.md` (which priced 16 assets) and `VOLUME_RANKING.md` (which ranked the
assets by traded legs). This file names the pool the sidecar should read for each of the 97
quote assets needed to cover 98% of LaunchLab legs and 99% of pump custom-pair legs, with the
evidence for each and a second pool for the two-route confidence.

Machine-readable: `pools.json`. Every number here is reproducible from the raw state it cites.

## 0. The answer in six lines

* 97 assets, 97 usable pools. Chosen pools: 56 quoted in SOL, 41 in USDC
  (crossed through the SOL/USDC pool read in the same `getMultipleAccounts` response).
* Coverage of LaunchLab legs rises from 46.7% (the sidecar today) to 98.3% **on the sample the book
  was built from, and to 85.9% on a fresh disjoint window** — the honest figure, because a fitted
  one is not predictive (§4). Reaching 98% depends on §6 shipping, which it has not. Pump
  custom-pair legs rise from 58.1% to 99.6% and that figure *does* reproduce out of sample (99.7%).
* 97.7% of LaunchLab legs are reachable with the four decoders the sidecar already has (Raydium CLMM, Orca Whirlpool, Meteora DLMM, PumpSwap).
  Only 6 assets are deepest on a venue it cannot decode, and every one of them has a
  fallback pool on a decoder that exists.
* 94 assets have a second pool, so `conf_bp` can be computed for them. Median two-route spread 29 bp, p90 167 bp — the second route is usually a much shallower pool, so this is a staleness alarm, not a price error bar. **It is not a safeguard either: `conf_bp` is written and never read**, so nothing suppresses a bad price at run time, and where both routes share a venue it reads healthy while the price is far wrong (OPENAI: 20 bp spread, +5,003 bp error). **The book is not shippable as it stands** — it needs a depth floor, a different-venue second route and a build-time cross-check first (§3).
* Jupiter Price v3 covers all 97 mints and is a usable fallback, but it lags the chain by a median 7 slots and must be recorded as a separate source.
* A quote asset that first appears mid-run can be resolved in about 6 s for 35 credits (§6).

## 1. What was verified, for every pool

No pool address is taken from a label, an aggregator or a name. Each of the 584 candidate pools
was read as raw bytes and had to pass all of:

* `owner` equals the venue program id;
* the 8-byte Anchor account discriminator equals `sha256("account:<Name>")[..8]` (Raydium AMM v4
  is not Anchor: it is checked by its fixed 752-byte length instead);
* the account length equals the layout length for that venue — **except PumpSwap**, whose `Pool`
  account is observed at both 300 and 301 bytes, so there is no single layout length to check;
  those 7 pools are checked by owner and discriminator plus a minimum length of 203 bytes (the
  last field read), and `pools.json` records `size_expected_ok: null` for each of them;
* both mint fields at their documented offsets, one of which is the asset and the other SOL or USDC;
* both vault accounts read in the same call, each holding exactly the mint the pool claims;
* where the pool stores its own copy of the mint decimals (Raydium CLMM @233/@234, CPMM @331/@332,
  AMM v4 @32/@40), those equal the decimals of the mint accounts themselves.

All 584 candidate pools passed. The scan behind them returned 6,285 pool accounts across nine
programs for 101 assets; the 584 deepest per asset were then read fresh, verified and priced.

Prices are exact rationals from the integer state, never floats from an API:

| venue | price from | offsets |
| --- | --- | --- |
| Raydium CLMM | `sqrt_price_x64^2 / 2^128` = raw mint1 per raw mint0 | mints @73/@105, vaults @137/@169, liquidity @237, sqrt_price_x64 @253 |
| Orca Whirlpool | `sqrt_price^2 / 2^128` | liquidity @49, sqrt_price @65, mint_a @101, vault_a @133, mint_b @181, vault_b @213 |
| Meteora DLMM | `(1 + bin_step/1e4)^active_id` | active_id @76, bin_step @80, mint_x @88, mint_y @120, reserves @152/@184 |
| Meteora DAMM v2 | `sqrt_price^2 / 2^128` | mints @168/@200, vaults @232/@264, liquidity @360 (Q64.64), sqrt_min @424, sqrt_max @440, sqrt_price @456 |
| PumpSwap | quote vault / base vault | mints @43/@75, vaults @139/@171 |
| Raydium CPMM | (vault − protocol − fund − creator fees) ratio | vaults @72/@104, mints @168/@200, fees @341/@349/@357/@365/@397/@405 |
| Raydium AMM v4 | (vault − need_take_pnl) ratio | pnl @192/@200, vaults @336/@368, mints @400/@432 |

## 2. Depth

`depth_1pct_sol` is the SOL that must be paid to move the pool price up 1%, or is received moving
it down 1%, whichever is smaller. It is not a vault total: a vault total flatters concentrated
pools whose liquidity sits far from the current price.

* Constant product (PumpSwap, CPMM, AMM v4): exactly `Y·(sqrt(1.01) − 1)`, i.e. 0.499% of the
  counterpart reserve.
* Concentrated (CLMM, Whirlpool, DAMM v2): from the active liquidity `L` at the current sqrt
  price. This assumes no initialized tick inside ±1%; where one exists the true depth is smaller.
* DLMM: summed from the actual bin reserves, reading each `BinArray` at its derived PDA
  (`["bin_array", lb_pair, index_i64_le]`), so it needs no assumption.

Meteora DAMM v2's `liquidity` is Q64.64, not a plain integer — a fact this study had to establish
and check, because reading it as an integer overstates depth by 18 orders of magnitude. The check:
rebuild both reserves from `L` and the pool range and compare to the vault balances. Median ratio
0.9999 (token A) and 0.966 (token B) across 21 pools.

## 3. The chosen pools

Selection rule: among pools passing every check and pricing within 3% of the depth-weighted
median of that asset, take the deepest SOL-quoted pool when its 1% depth is at least 25% of the
deepest pool overall; otherwise take the deepest pool and cross USDC through SOL/USDC. A USDC
route costs one extra pool read and the cross disagreement measured in `PRICING.md` (0.1 bp
median), which is far below the depth difference that motivates it.

**That rule, as executed, is not safe to ship, and the book below must not be used until it is
changed.** It has no minimum depth and no source outside the asset's own pools, so nothing can
notice when every pool it is choosing between is wrong together. Measured against the book it
produced: **34 of 97 assets have a 1% depth under 25 SOL** (12.8% of book volume), **3 assets have
no second route at all** (CASHAPP 0.08 SOL, OFFICIAL 0.43, UNI 7.41), and **18 of 97 chosen pools
sit more than 50 bp from Jupiter in every round** of a repeated same-instant capture. The worst by
volume is OPENAI (206 legs/24 h) at **+5,003 bp**, whose recorded two-route spread reads a healthy
20 bp *because both of its routes are Meteora DLMM and move together* — so `conf_bp` cannot see it.

Three changes are required before this book prices a single row: an absolute **depth floor**; a
requirement that the second route sit on a **different venue** wherever one exists, with the assets
that fail it marked not-publishable rather than shipped; and a **build-time cross-check** against an
independent source, since `conf_bp` is recorded but gates nothing at run time (`quote_prices.rs`
`lookup()` ignores it and `recorder.rs` only writes it).

98 pools were dropped as price outliers. **The claim that they are "almost all near-empty shells"
was wrong and is withdrawn.** All 98 were re-read from raw bytes and repriced: **15 of them hold
more than 25 SOL on the counterpart side**, up to 513 SOL (RAY), 335 (KNOTS), 193 (KALSHI), 131
(ANTHROPIC), 123 (OPENAI) and 80 (SILV). Three of the rejected pools track the market *better*
than the pool that was kept — ANTHROPIC's rejected pool sits +4.3 bp from Jupiter against +68 bp
for its chosen pool, and both LLY rejected pools are within 22 bp while its chosen pool is +189 bp.

The mechanism is circular: the threshold is 3% from the **depth-weighted** median, so the deepest
pool largely *defines* the median and cannot be outvoted by the pools that disagree with it. That
is how CASHAPP kept a 15.5 SOL pool sitting 5,280 bp away from every other source and rejected the
one that matches Jupiter to within 137 bp.

Chosen venue counts: raydium_clmm 35, meteora_dlmm 31, orca_whirlpool 22, raydium_amm_v4 6, pumpswap 3.

### Top 30 assets by traded legs

| # | asset | mint | legs LL / pump | venue | vs | 1% depth (SOL) | second route | spread bp |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | PUMP | `pumpCm…` | 107 / 641 | orca_whirlpool | SOL | 154.1 | pumpswap USDC | 6 |
| 2 | STONK | `6GmAFS…` | 632 / 0 | meteora_dlmm | SOL | 560.9 | orca_whirlpool SOL | 35 |
| 3 | GRND | `GRNDYD…` | 540 / 0 | raydium_clmm | USDC | 282.1 | orca_whirlpool USDC | 17 |
| 4 | WBTC | `3NZ9JM…` | 476 / 36 | orca_whirlpool | SOL | 664.6 | orca_whirlpool USDC | 4 |
| 5 | SPYx | `XsoCS1…` | 240 / 222 | raydium_clmm | USDC | 6,089.6 | raydium_clmm USDC | 6 |
| 6 | NVDAx | `Xsc9qv…` | 207 / 75 | raydium_clmm | USDC | 404.3 | raydium_clmm USDC | 2 |
| 7 | GLDx | `Xsv9hR…` | 254 / 20 | raydium_clmm | USDC | 264.0 | orca_whirlpool USDC | 9 |
| 8 | DJT | `DJTu7v…` | 116 / 132 | orca_whirlpool | USDC | 87.5 | raydium_clmm SOL | 36 |
| 9 | ANTHROPIC | `Pren1F…` | 236 / 0 | meteora_dlmm | SOL | 274.7 | meteora_dlmm USDC | 239 |
| 10 | SPCXx | `Xs3oZw…` | 213 / 0 | raydium_clmm | USDC | 340.8 | orca_whirlpool SOL | 71 |
| 11 | xSOL | `4sWNB8…` | 213 / 0 | orca_whirlpool | SOL | 128.1 | meteora_dlmm USDC | 72 |
| 12 | OPENAI | `PreweJ…` | 206 / 0 | meteora_dlmm | USDC | 28.0 | meteora_dlmm SOL | 20 |
| 13 | GMEx | `Xsf9mB…` | 127 / 65 | orca_whirlpool | USDC | 322.6 | raydium_clmm USDC | 41 |
| 14 | tOpenAI | `oPAiAi…` | 176 / 0 | meteora_dlmm | USDC | 157.6 | meteora_damm_v2 SOL | 26 |
| 15 | SILV | `SiLVFM…` | 174 / 0 | meteora_dlmm | SOL | 2.2 | orca_whirlpool USDC | 412 |
| 16 | DOGE | `DoGEV7…` | 158 / 15 | raydium_clmm | USDC | 197.9 | raydium_clmm SOL | 105 |
| 17 | hSOL | `he1ius…` | 154 / 0 | raydium_clmm | SOL | 3,105.6 | meteora_damm_v2 SOL | 85 |
| 18 | AAPLx | `XsbEhL…` | 85 / 67 | orca_whirlpool | SOL | 57.8 | raydium_clmm USDC | 74 |
| 19 | JUP | `JUPyiw…` | 144 / 0 | meteora_dlmm | SOL | 494.4 | orca_whirlpool SOL | 62 |
| 20 | USDC | `EPjFWd…` | 127 / 0 | orca_whirlpool | SOL | 7,381.8 | meteora_dlmm SOL | 4 |
| 21 | AMZNx | `Xs3eBt…` | 83 / 35 | raydium_clmm | USDC | 89.5 | raydium_clmm SOL | 19 |
| 22 | GOOGLx | `XsCPL9…` | 105 / 12 | raydium_clmm | USDC | 149.8 | meteora_dlmm SOL | 34 |
| 23 | MGM | `MGMuub…` | 19 / 91 | raydium_clmm | SOL | 9.4 | raydium_clmm USDC | 159 |
| 24 | SPCX | `SPCXxc…` | 0 / 108 | meteora_dlmm | USDC | 160.7 | raydium_clmm USDC | 26 |
| 25 | DNUT | `DNUTsC…` | 102 / 0 | raydium_clmm | USDC | 251.1 | raydium_clmm USDC | 0 |
| 26 | PLTRx | `XsoBhf…` | 37 / 64 | orca_whirlpool | USDC | 237.8 | meteora_dlmm USDC | 31 |
| 27 | MSFTx | `XspzcW…` | 64 / 34 | raydium_clmm | USDC | 282.4 | raydium_clmm USDC | 5 |
| 28 | POLYMARKET | `Pre8AR…` | 91 / 0 | meteora_dlmm | SOL | 93.6 | meteora_dlmm USDC | 304 |
| 29 | ZEC | `A7bdiY…` | 77 / 8 | meteora_dlmm | SOL | 423.0 | orca_whirlpool USDC | 0 |
| 30 | RDDT | `RDDTGb…` | 61 / 15 | raydium_clmm | SOL | 12.7 | raydium_clmm USDC | 16 |

The full 97 are in `pools.json`, each with its pool address, program, both mints and decimals,
the state fields with their byte offsets, the exact price at a stated slot, and the depth.

## 4. Coverage by leg count

| sample | sidecar today | with the four existing decoders | with all seven |
| --- | --- | --- | --- |
| LaunchLab legs, 24 h sample (7,100) | 46.7% | 97.7% | 98.3% |
| pump custom-pair legs, 24 h (1,867) | 58.1% | 99.6% | 99.6% |
| LaunchLab census, 902 legs | 27.9% | 88.7% | 88.7% |
| **LaunchLab, fresh disjoint window (1,600)** | **59.0%** | **85.8%** | **85.9%** |

**Read the last row, not the first.** The three upper rows are measured on the same sample the book
was *built* from, so they are fitted, not predictive. On 1,600 LaunchLab legs drawn from 16 bursts
strictly after that grid ended, the 97-asset book prices **85.9%**, not 98.3% — and the miss is not
random. Two assets the book had never seen carried 11.4% of that window between them
(`TTWofw…` 96 legs, `SKRbvo…` 87), and per-burst coverage ranges from **5.0% to 100%**: one burst
had 95 of its 100 legs on a single unseen asset. A fixed book loses about **one LaunchLab row in
seven**, concentrated on newly launched assets, and a price missed during the run can never be
recovered afterwards. The pump custom-pair figure does reproduce out of sample (99.7% measured
against 99.6% claimed, on 625 legs).

The 98% target is therefore **conditional on §6 actually shipping**. The book alone does not reach
it.

Per venue, by legs priced (24 h LaunchLab, all decoders): raydium_clmm 2,738, meteora_dlmm 2,171, orca_whirlpool 1,717, SOL(identity) 184, unpriced 120, raydium_amm_v4 118, pumpswap 52.

The census residue is not a missing pool: its 102 unpriced legs are 12 assets that never appear
in the 24-hour ranking at all (the largest, `4TyZGq…pump`, has 53 census legs and zero in the
day sample). They are exactly the case §6 exists for: the discovery rule was run on the 8 largest
of the 12, covering 98 of those 102 legs, and found a usable pool for all 8 (§6).

## 5. Pool types the sidecar cannot decode yet

Six assets are deepest on a venue the sidecar has no decoder for; all six have a usable fallback
on an existing decoder, so none of this is blocking. Adding Raydium AMM v4 is the only one that
changes coverage (+0.6 pp of LaunchLab legs).

| venue | assets deepest here | what the decoder needs |
| --- | --- | --- |
| Raydium AMM v4 | 6 | no discriminator: accept `owner == 675kPX9…` and length 752. Read `need_take_pnl_coin` u64 @192, `need_take_pnl_pc` u64 @200, vaults @336/@368, mints @400/@432, decimals u64 @32/@40. Price = (pc_vault − need_take_pnl_pc) / (coin_vault − need_take_pnl_coin). Two extra accounts per pool. |
| Meteora DAMM v2 | 0 | discriminator `account:Pool`, length 1112. Price from `sqrt_price` u128 @456 as `s²/2^128`, exactly like a Whirlpool; mints @168/@200. Needs no vault read. For depth only, `liquidity` @360 is **Q64.64** and the range is `sqrt_min_price` @424 / `sqrt_max_price` @440. |
| Raydium CPMM | 0 | discriminator `account:PoolState`, length 637. Price = (vault − protocol − fund − creator fees) on each side: fees at @341/@349 (protocol), @357/@365 (fund), @397/@405 (creator, live only when `enable_creator_fee` @390 is set). Vaults @72/@104, mints @168/@200, decimals @331/@332. |
| Meteora DAMM v1 | 0 | not needed, and not cheap: the `a_vault`/`b_vault` fields @104/@136 point at Meteora **dynamic-vault** accounts, not token accounts, so a token-account decode of them returns nonsense. Pricing one means reading the vault (`total_amount` u64 @11), its LP mint supply and the pool's LP holdings, i.e. four more accounts per pool for a share-price conversion. Skip it. |

## 6. A quote asset that first appears during the run

StonkFun's menu held 182 quote assets over 48 hours, and the census shows assets with real volume
that do not appear in a 24-hour ranking at all. A fixed price book will therefore miss legs — and
§4 measures how many: about one LaunchLab row in seven, out of sample.

> **SHIPPED 2026-09-11 and running since.** An earlier version of this section called the rule
> "implemented and measured" when it was not; a later correction called it "a specification, not a
> shipped mechanism". Both are now out of date. The resolver exists, runs on its own thread, and has
> adopted quote assets into the live book during the current recording. What follows is what was
> actually built — where it differs from the specification that stood here, the **built** behaviour
> is the truth.

As built (`sidecar/quote_prices.py`, class `Resolver`):

1. **No recorder change.** The `prices/wanted.jsonl` writer was considered and **rejected**: the
   resolver tails the scorer's own row files (`out/rows/*.jsonl`) by byte offset, looking for legs
   with `quote_price_status == "missing"`. Nothing in `src/` was touched, so there is no Rust
   dependency and no rebuild in the path.
2. **Its own thread and its own RPC connection**, for exactly the reason the old note gave: one
   resolve takes 5–8 s and the tick loop is synchronous, so on-thread it would black out *every*
   price for 13–20 slots against a `--quote-price-max-age-slots` default of 25.
3. **Search**: `getProgramAccountsV2` (1 credit) per venue per mint offset over **four** priceable
   venues — Raydium CLMM, Orca Whirlpool, Meteora DLMM and Meteora DAMM v2 — then a
   `getMultipleAccounts` over the candidate vaults to measure counterpart depth. Meteora DAMM v1 is
   skipped (§5). Raydium CPMM and AMM v4 are not implemented (~5 assets), both needing vault reads.
4. **Guard rails as built** (not as specified above): a mint must be seen on
   `RESOLVE_MIN_ROWS = 3` rows before it is resolved; at most `RESOLVE_MAX_PER_HOUR = 20` resolves
   per hour; a rejected mint is cached in `book.json`'s `_rejected` map with a **24 h** cooldown
   (`RESOLVE_COOLDOWN_S = 86_400`), which persists across restarts; the book is capped at
   `MAX_BOOK_POOLS = 320` pool routes; an existing asset is never dropped to make room.
5. **Depth floor**: a candidate is adopted only at `--resolve-min-depth-sol` (default 100 SOL) of
   counterpart-vault balance, with a second route accepted down to 10 SOL. **Read §2 on what this
   quantity is**: the gate measures the counterpart vault's whole balance, which is *not* the same
   as the 1% depth the flag's help text and `book.json`'s `_meta` call it. The floor is therefore
   looser than those names suggest.
6. **Output**: the choice is written straight into `sidecar/book.json` (the live book), not to a
   separate `discovered.jsonl`. `book.json` plus the rotated `pools_*.jsonl` are the audit trail.
4. **Backfill**: because the sidecar writes `pools_YYYYMMDD.jsonl` with the raw state of every pool
   it reads, a mint resolved at minute 3 still cannot price the legs from minute 0-3. Those rows
   keep their null price. This is the one irrecoverable gap and it is bounded by the resolve time.

**Measured cost.** Running the resolver on 8 previously unseen census mints: median 35 calls (35 credits, `getProgramAccountsV2` is 1 credit) and 6.3 s wall time per mint, worst 8.1 s. Every one of the 8 resolved to a real pool — the thinnest had 96 SOL on the counterpart side, the deepest 17,467 SOL.

That run also demonstrated the DAMM v1 trap of §5 the hard way: for 3 of the 8 mints the naive
"deepest pool" was a DAMM v1 pool reporting 1.1e11 SOL of reserves, because its vault fields point
at dynamic-vault accounts and a token-account decode of them returns garbage. **The resolver must
skip DAMM v1 hits**, which is what the numbers above do. A resolver that did not would hand the
sidecar a fabricated price — worse than no price at all.
At that rate the whole 182-asset StonkFun menu costs about 6,370 credits
once, and the steady-state cost of the rule is one resolve per genuinely new asset. Against the
sidecar's own 86,400 credits/day of price ticks, discovery is a rounding error.

## 7. Jupiter Price API as a fallback — usable, but never mixed in

Measured over a 500-request, 10-minute poll of all 97 mints (`lite-api.jup.ag/price/v3`, 50 ids
per request) plus an 18-round capture that queried Jupiter and read the chosen pools at the same
instant:

* **Coverage**: 97 of 97 mints, every request, including the Token-2022 xStocks. No 4xx/5xx.
* **Latency**: p50 395 ms, p90 452 ms, max 1450 ms — against 250-400 ms for the sidecar's own `getMultipleAccounts`.
* **Update frequency**: median 4.0 price changes per minute per mint (about one every 15 s). The quietest mints change once every few minutes.
* **Staleness**: its `blockId` trails the slot the pool was read at by a median 7 slots (~3 s), p90 34 slots. It is a few-second-old aggregate, not a same-slot price.

### Disagreement with the pool price, same instant

| asset | venue | vs | median diff (bp) | p90 abs | max abs | n |
| --- | --- | --- | --- | --- | --- | --- |
| STONK | meteora_dlmm | SOL | +48 | 99 | 105 | 18 |
| WBTC | orca_whirlpool | SOL | +68 | 83 | 86 | 18 |
| GLDx | raydium_clmm | USDC | -8 | 15 | 26 | 18 |
| SPYx | raydium_clmm | USDC | +49 | 65 | 91 | 18 |
| ANTHROPIC | meteora_dlmm | SOL | +222 | 235 | 240 | 18 |
| PUMP | orca_whirlpool | SOL | +9 | 67 | 83 | 18 |

The gap is tens of basis points, which is the same order as the edges the scorer is trying to
measure. So: **a Jupiter price is a different source, not a substitute.** If it is ever used, the
row must carry `price_source="jupiter"`, its own `blockId`, and its own confidence, and the study
must be able to exclude those rows entirely. Never let it fill a hole in a pool-priced series
silently.

## 8. Credits

| step | calls | credits |
| --- | --- | --- |
| pool discovery, 101 assets x 9 programs x SOL/USDC (reused from the earlier pass of this study) | 3,433 `getProgramAccountsV2` | 3,433 |
| vault + mint read over all 6,285 discovered pools | 124 `getMultipleAccounts` | 124 |
| fresh verified read of the 584 candidate pools, twice (the first pass found the DAMM v2 scale bug) | 52 `getMultipleAccounts` | 52 |
| same-instant pool vs Jupiter capture, 18 rounds | 18 `getMultipleAccounts` | 18 |
| new-asset resolver on 8 census mints | 283 (`getProgramAccountsV2` + `getMultipleAccounts`) | 283 |
| **total** | | **3,910** |

Of that, 477 credits were spent by this pass; the 3,433-credit discovery scan was already on disk
from the earlier pass and was reused rather than repeated. Helius bills `getProgramAccountsV2` at
1 credit (the unpaginated `getProgramAccounts` is 10). The 518 Jupiter requests are free and were
sent to `lite-api.jup.ag` with public mint addresses only. Budget was 20,000.

## 9. Not established

* The 1% depth of concentrated pools assumes no initialized tick within ±1%; the true figure can
  be smaller. Only DLMM depth is measured from actual reserves.
* Depth and price are one snapshot each. An asset deep at 17:00 can be thin at 03:00. **Nothing
  catches that during the run.** An earlier draft said the sidecar's two-route `conf_bp` did; it
  does not. `conf_bp` is recorded and never read — `quote_prices.rs` `lookup()` ignores it and
  `recorder.rs` only writes it — so no run-time mechanism suppresses a bad price. Worse, it can
  read healthy while the price is wrong: OPENAI's two routes are both Meteora DLMM and move
  together, giving a 20 bp spread beside a +5,003 bp error.
* The 3%-from-median outlier rule assumes the deep pools of an asset are right, and it is
  **depth-weighted**, so the deepest pool largely defines the median it is tested against. This is
  not confined to assets whose every pool is thin: it kept a 15.5 SOL pool for CASHAPP that is
  5,280 bp from every other source, and rejected 15 pools holding more than 25 SOL, three of which
  track the market better than the pool that was kept (§3).
* Coverage percentages in the three upper rows of §4 are leg counts from the same 24-hour sample
  the book was built from (`VOLUME_RANKING.md`), so they are fitted. The out-of-sample figure is
  85.9%. Neither is the five days the scorer will actually record.
* `VOLUME_RANKING.md` gives PUMP as 34% of custom-pair legs "over the day", correcting a 92% census
  figure. A fresh 625-leg window measures 68.8%. All three are real; the day figure is one draw, not
  a yardstick — which is this file's own thesis about one-window assets, applied to itself.
