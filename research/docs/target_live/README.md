# Target wallet — live transaction capture and decode

Wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`.

This directory preserves work produced in the session scratchpad, which is not durable.
**Current state: a full census — 11,663 of 11,663 recorded transactions fetched and decoded,
no sampling.** Written 2026-09-14.

`CENSUS_RESULT.md` is the report. Read that first.

## Why this exists

`record_sigs.py` polls `getSignaturesForAddress` every 60 s and appends one line per signature.

**Correction (2026-09-15): signatures are not perishable.** An earlier version of this file said
they could only be obtained while still in the node's index. Measured: Helius returns this
wallet's signatures **and** full transaction bodies at least **60 days** back (probes at 3, 7, 14,
30 and 60 days all succeeded, failed transactions included). So the whole history can be
backfilled after the fact. The poller's real value is that it keeps a current list cheaply and
without paging; it is not the only way to get the data.

`batch_fetch.sh` (in `~/target_wallet_live/target_bodies/`, next to the fetcher) fetches unfetched bodies every 20 minutes,
at most 300 per round, lowest priority, and skips a round when memory is short or the scorer
logged a stall in the last 10 minutes. It also keeps a durable copy of the signature list here as
`target_sigs.live_copy.jsonl`.

The point is the **failures**. Our offline dataset is successful transactions only, so it cannot
see the landing rate or the cost of losing an auction. **58.6% of this wallet's transactions fail**,
and that half was invisible to us until now.

## A correction that matters for how these numbers are read

An earlier phase decoded a 1.9% sample (200 bodies) and reported failure cost at **1.11 SOL/24 h**,
calling the gap with our existing decode "~70×". **That was wrong.** The census figure is
**12.63 SOL/24 h** — the sample understated it by about 18×, because failure cost concentrates in a
small number of expensive failed *buys* that a contiguous 1.9% sample under-represents. The real
gap with our decode is ~6×.

Both the sample report and the scripts that produced it are kept under `superseded/` rather than
deleted, because the failure mode is instructive: a confident point estimate from a small sample,
settled only by the census. This is the concrete case for the standing tie-set / standard-error
discipline.

## Files

| file | purpose |
|---|---|
| `CENSUS_RESULT.md` | **the report** — entries, exits, fees, tips, follow list, validation |
| `census_aggregates.json` | route / venue / tip / quote / error census |
| `census_analysis.json` | chunk arithmetic, ladders, slot gaps, skip windows, failure cost |
| `census_decoded.jsonl` | one decoded row per transaction (11,663) |
| `decode_v3.py` | corrected decoder — every headline number is computed here and re-runnable |
| `fetch_bodies_v3.py` | corrected fetcher — whole-corpus, SIGINT-safe, pre-flight credit cap |
| `census_credit_ledger.json` | 11,663 calls = 11,663 credits, counting every HTTP attempt |
| `record_sigs.py` | the live signature recorder |
| `superseded/` | the 200-body phase and its two defective scripts |

The 84 MB `bodies.jsonl` (raw bodies) was **not** copied here. It is regenerable from
`fetch_bodies_v3.py` plus the frozen signature list for ~11,663 credits and ~5 minutes.

## Established

- **Fee identity holds**: `fee = 5000 x signers + ceil(cu_price x cu_limit / 1e6)`, 11,277/11,277.
  Stated honestly: **3,223 rows actually exercise the priority term**; 8,054 reduce to `5000 == 5000`,
  and the signer multiplier is exercised by only 8 rows.
- **Keep semantics exact**: `post_balance == tokens_to_keep` on **2,647/2,647** landed chunks,
  including on both new venues. The grid form matches 1,969/2,647, the gap being ladders that began
  before the recording window.
- **Thirteen opcodes are live, not the 7 our decode records.** `0x0c` (Meteora) and `0x12` (Raydium
  CPMM) carry 1,724 sells. `0x0b`, `0x11`, `0x20` never land at all (196 transactions, 0 landed).
- **Cost ≈66.5 SOL/24 h**: 26.9 fees + 27.0 tips on landed, **12.6 burned on failures**. Tips on
  failed transactions revert and were never paid.
- **113.56 SOL of outbound transfers are internal treasury sweeps, not tips.** Counting them as tips
  overstates tip spend 5×.
- **USDC is 1.3% of quote-carrying rows** (121 of 9,352). There are 42 distinct quote mints with
  decimals from 5 to 12. Hardcoding the USDC mint or a 1e6 scale misprices 98.7% of them.

## Not established

- **SOL value of token-quoted entries** — exact in quote-token units, but needs a price per quote
  token, which was not fetched.
- **Whether the follow list is 8 wallets or 8 that merely fired in 25 hours.** Every `0x1c` row
  carries a wallet (694/694), so this is not a decode gap — but 25 hours is a short window.
- **The momentum-hold skip rule.** Downgraded from "confirmed" to **visible**. Of 409 gaps of
  ≥14 slots, 253 are empty, 91 contain other transactions, and **65 contain a real attempted sell of
  that same mint** — a tick that fired and failed, not a skipped one. Even the empty windows show
  only the symptom: the rule's predicate (price ≥1.1× the previous chunk, or net buy flow positive)
  was never fetched, and a dropped send or relay outage looks identical.
- **Meaning of `Custom(110)`** (812) and **`Custom(1120)`** (515, exclusively on `0x0c`).
- **Purpose of `0x0b` / `0x11` / `0x20`**, the 250,000-CU bucket (n=3,376), and the fractional
  ladder sequences.
- **Per-position PnL and entry→exit matching** — not attempted; requires prices.

## Bearing on our own system

Two things to carry into the day-5 analysis rather than discover during it:

1. **Venue mismatch.** Our scorer runs `--venue pump,launchlab`. He now sells 1,724 times on Meteora
   and Raydium CPMM and buys directly there too — venues we do not watch at all. His measured
   economics and ours are therefore **not like-for-like**.
2. **His guarded copy-buy essentially never lands: 4 of 694 (0.6%).** Whatever edge he has does not
   come from winning that race, which is the race our design assumed we would need to win.

## Live location (moved 2026-09-16 10:36 UTC)

The running poller and body fetcher, with all their data, were moved out of the session scratchpad in
`/tmp` to **`/home/mdghlas/target_wallet_live/`** (`target_watch/` = poller and signature list,
`target_bodies/` = fetcher, `batch_fetch.sh`, `bodies.jsonl`). Both were stopped between writes, moved by
rename, and restarted there. Stop the poller with `touch ~/target_wallet_live/target_watch/STOP`, the
fetcher with `touch ~/target_wallet_live/target_bodies/STOP_BATCH`.
