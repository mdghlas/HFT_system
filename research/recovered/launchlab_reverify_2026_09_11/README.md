# LaunchLab re-verification, 2026-09-11 (window R)

Raw dataset and scripts behind revision 2 of `docs/launchlab/LAUNCHLAB_STONKFUN.md` and
`docs/launchlab/SCORER_V4_PLAN.md`. Regenerating this costs ~1,000 `getTransaction` calls plus a
live 45 s `transactionSubscribe`; the files here make that unnecessary.

## Data

| file | what |
|---|---|
| `census_sigs.json` | the 1,000 signatures from `getSignaturesForAddress(LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj, limit 1000)`, slots 446,093,827–446,094,616, 906 `err == null` |
| `census_tx.jsonl` | one line per fetched transaction: slot, whether it carried a trade, ALT tables, static-key count, signer, pre-token-balances, fee, CU |
| `census_legs.jsonl` | **902 LaunchLab trade legs**, one line each: discriminator, args, resolved 18-account list, pool/base/quote, the self-CPI `TradeEvent` body hex, and the **top-level instruction's program id, data and fully-resolved account array** — everything a bytes-only decoder needs, with ground truth attached |

`census_legs.jsonl` is the load-bearing file: every "window R" number in the two documents is a
one-line aggregation over it.

## Scripts (all read-only; the Helius key is read from `~/pump_scorer/.env` and never printed)

* `hx.py` — RPC helper, a from-scratch legacy+v0 message parser, base58, Anchor discriminator helper
* `census.py` — pulls the census (12 threads)
* `chk1..chk7.py` — the single-signature re-derivations: Jupiter circular route, `DDDDUigG` zero
  sentinel, the graduating trade + its `PoolState`/`GlobalConfig`/`PlatformConfig`, the Axiom clamp,
  the `buy_exact_out` transfer-fee trap, the target's templates
* `an1..an16.py` — the aggregations: router shares, `q` occurrences, per-router offsets, the
  vault-authority fallback, the literal §4.2 side/size decoder scored three ways, curve reproduction,
  DFlow discriminators, ALT statistics, the target's tip/CU census
* `wstest.py` — a dependency-free RFC6455 client that opens its own `transactionSubscribe` on
  `atlas-mainnet` and measures the `accountInclude` / ALT claim (244 frames, 207 ALT-only)

`tx/` in the scratch directory holds the per-signature JSON cache and was **not** copied (15 MB);
`chk*.py` will re-fetch what it needs.

## Headline results

* 902 trade legs, 159 top-level (**17.63%**), 20 distinct top-level programs, 138 pools, **57 quote
  mints**, wSOL 2.3%, xStocks 54.7%
* **902/902 legs reproduce the curve EXACTLY** with the fee rate solved from the event
* bytes-only decoder scored correct / unavailable / **silently wrong**: identity 875 / 26 / **1**,
  side 753 / 149 / **0**, size 463 / 436 / **3**
* the terminal clamp is **proven exact** on `7EeVJHfCC…`; the unclamped formula is 1,182,018 units high
