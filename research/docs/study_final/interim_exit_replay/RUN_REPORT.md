The only python3 process left is the scorer's own price sidecar (PID 3956, not ours). Nothing further is needed; every deliverable is on disk. Final report follows.

# Exit replay, full pass — v2 (findings verified and fixed)

**Deliverables** (all under `/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/exitreplay/`):
`RESULT.md` (295 KB), `RESULT_TABLES.md` (1.75 MB, every universe × lane × protection × flow arm × window × cap × size), `exit_replay.py` (v2), `scan.json`, `measure.json` + `measure.bin` (cells as raw doubles), `refcheck.json`, `invariant_check.json`, `se_check.py`, `run_full.sh`, `full.log`/`scan.log`/`measure.log`. The builder's v1 script and bounded outputs are preserved in `v1_bounded/`; the two-file v2 validation run is in `subset/`.

**Run facts.** Scan 54 s / 49 MB RSS; measure 365 s / **172 MB max RSS**, MemAvailable never below ~917 MB (floor 400 MB); report 1.4 s. Everything under `nice -n 19 ionice -c3`, one data pass at a time, no cargo, no network, `out/` and `src/` untouched.

## Plain-language summary

For every trade the follow list would have copied in the ~21 hours that have tails (a tracked wallet's buy, lane W; a tracked creator's launch, lane C), we buy 1/2/3 SOL right behind it through the pump.fun curve (fee 1.25% per side, study tips) and sell it two ways on the same recorded 91-slot price path: the target wallet's decoded exit schedules as fixed clocks (**base**), and the same clocks with his skip rule (**base + skip**: postpone a scheduled sale while price ≥ 1.10× the previous sale's price or net buying is positive; never sell early). The number reported is **(base + skip) − base in SOL of profit per SOL entered**, with its SE clustered two-way on wallet and coin.

**The honest answer: at this sample size the skip rule changes nothing separable in the positive direction on any of the target's schedules.** Of 648 family × arm cells (faithful base, 1 SOL, position 1, all-wallet flow; 639 ranked with ≥ 30 discordant trades), **5 separate above zero and 122 below**; the rest are ties with zero. Under no effect ~32 chance separations are expected. The five positive cells are all tiny hold-one-more-slot effects on our own reference holds (`flip` with one deferral: +0.0035 ± 0.0026 SOL/SOL on the circular deployed-W list, 704 discordant, 81% of changed trades positive; `hold7` cap 2: +0.0019 ± 0.0019) and **none repeats at 2 SE on the non-circular universes** (`flip` cap1: deployed_2h +0.0025 ± 0.0039, split +0.0030 ± 0.0031). Nothing on the target's own families (twap, 17×5+15, 20×5, 40late, quick, dump) is ever separated above zero on any universe, window or cap.

Where the rule separates, it is **negative**: lane C (dev launches) under the fully uncapped since-window on every family (hold5 −0.060 ± 0.029, flip −0.036 ± 0.022, quick40_t1 −0.038 ± 0.023, dump_twap −0.026 ± 0.019 …), the quick class on lane W under cap 1/cap 2 (−0.007 to −0.014), and `flip` uncapped on W (−0.014 ± 0.013). The sign is the same on deployed, deployed_2h and split, so this is not circularity.

## Key numbers (diff ± 2 two-way SE, n, discordant; faithful, 1 SOL, position 1, all-wallet flow)

| arm | lane | family | deployed (circular) | deployed_2h | split (out-of-sample list) |
|---|---|---|---|---|---|
| since · uncapped ("user's version") | W | twap | +0.0000 ± 0.0148 (1306, 1228) | −0.0101 ± 0.0184 (626, 577) | −0.0049 ± 0.0191 (3121, 2739) |
| | W | 17x5_15 | +0.0048 ± 0.0142 (1306, 1202) | −0.0066 ± 0.0185 | −0.0015 ± 0.0186 |
| | W | quick40_t1 | −0.0129 ± 0.0170 | −0.0264 ± 0.0206 | −0.0146 ± 0.0184 |
| | W | flip | −0.0138 ± 0.0129 sep0− | −0.0148 ± 0.0180 | −0.0098 ± 0.0139 |
| | C | twap | −0.0192 ± 0.0230 (364, 319) | −0.0067 ± 0.0362 (186, 160) | −0.0063 ± 0.0296 (223, 186) |
| | C | hold5 | −0.0603 ± 0.0290 sep0− | −0.0479 ± 0.0407 | −0.0304 ± 0.0353 |
| since · cap1 | W | twap | −0.0004 ± 0.0061 | −0.0040 ± 0.0077 | −0.0013 ± 0.0077 |
| | W | flip | +0.0035 ± 0.0026 sep0+ | +0.0025 ± 0.0039 | +0.0030 ± 0.0031 |
| | C | twap | −0.0144 ± 0.0101 sep0− | −0.0122 ± 0.0184 | −0.0094 ± 0.0157 |
| slot · uncapped ("buying fades" literal) | W | twap | +0.0002 ± 0.0099 (1306, 925) | −0.0063 ± 0.0121 | −0.0016 ± 0.0152 |
| | W | hold5 | +0.0015 ± 0.0057 (1306, 366) | +0.0063 ± 0.0116 | −0.0004 ± 0.0048 |
| | C | quick40_t1 | −0.0394 ± 0.0180 sep0− | −0.0312 ± 0.0346 | −0.0263 ± 0.0250 |
| slot · cap1 | W | twap | +0.0027 ± 0.0045 | −0.0014 ± 0.0055 | −0.0007 ± 0.0065 |
| | W | 17x5_15 | +0.0026 ± 0.0043 | −0.0005 ± 0.0058 | +0.0004 ± 0.0065 |

Distribution among discordant trades, deployed-W twap since-uncapped: p10/p50/p90 = −0.18 / −0.02 / +0.17, sd 0.21, share positive 0.41, **censored at slot 90: 1,090 of 1,306** (17x5_15 1,044; 20x5 919; 40late 791) — that arm is *hold-to-90 minus the ladder*. Under the slot window censoring falls to 532/1,306 and the diffs shrink toward zero with tighter SEs. Position 2 and 2/3 SOL move every figure by < 0.003. Base-level tie sets: all 18 families are one tie set on both deployed universes (means +0.079 … +0.099 W); on split-W the base tie set is {flip, hold5, hold6, hold7, quick40_t1} with means +0.014 … +0.027 — the out-of-sample list earns a fifth of the circular one.

## Data used

22 rows files (`triggers_20260913T141420Z` … `triggers_20260914T120809Z`), 21 tails files; 174,255 row lines → 68,116 in scope (excluded: 72,861 non-pump venue, 33,278 holder-reward) → **64,958 joinable (95.4%)**, 3,158 tail-less (13 in the hibernation window). 96,700 pump tails, 0 bad headers/vectors/duplicates; 1,056 tails with a completion slot. Median slot 446819264. Follow-list snapshot `generated_at` 2026-09-14T12:04:27Z (303 wallets / 197 creators). Split universe: 244 wallets / 18 creators (3,094 registry ∪ archive entries; 833 wallets and 48 creators fell below the 5-mint floor). **4,566 rows replayed**: deployed W 1,306 (609 mints, 220 wallets), C 364 (364, 63); deployed_2h W 626, C 186; split W 3,121 (695, 244), C 223 (223, 18). 87 universe rows never got a tail. 22 joined rows carry a completion slot (postc ≤ 12 per cell; `diff strict` shifts diffs by −0.001 to −0.008).

## Biases (all stated beside the figures in RESULT.md)

Tails cover ~21 h of the rows' ~5 days and a later slice; broken (~1%) and gap-voided tails are absent, the 01:24–02:54 UTC hibernation voided a block; the study is still running (stop 2026-09-16 17:52 UTC) and the follow list is rewritten during it; the deployed list is circular (deployed_2h and split are shown beside it); the since-window uncapped arm is mostly the slot-90 clamp; the all-wallet flow sits on the sol6 grid (the exact `net_lam_k` arm is reported beside it); post-completion sales are valued at the frozen completion price (reference convention) with the stranded-token convention printed as `diff strict`; schedules are blueprint p50 clocks, not the target's adaptive checkpoints. Exploratory; may not change the live engine.

## Findings: verdicts and what changed

All 14 verified against the cited sources; all confirmed (two as documentation-only, one as a design choice needing no change):

1. **Completion gate — confirmed, major, fixed.** `curve.rs:1660-1663` refuses a sale only when `live()` is `None`; `tail.rs:326-330` holds reserves at the final state; real tails show priceable completion reserves. Gate removed; strict convention carried as `diff strict` + `postc`.
2/13. **Refcheck single-sale only — confirmed, fixed.** Refcheck now reproduces the stored `ladder`: 18,000 comparisons (3,600 ladder, 513 with ≥ 2 sales), **0 mismatches**.
3. **sol6 grid — confirmed**, documented; exact arm reported beside it.
4. **Float price test — confirmed, fixed.** Integer form `10·vs_k·vt_ref ≥ 11·vs_ref·vt_k` (`price_end_k = vs/vt`, `curve.rs:259-265`, `:1432`, `tail.rs:242`); 200,000-draw agreement check.
5. **Chunk sizing — design choice**, no change.
6. **Protect from slot 1 — confirmed (citation).** Correct citation is `exit_engine.rs:786-797` `slot_obs` `after_fill` (+ `:641-643`); stated as the engine replay's convention.
7. **Dump checkpoint sold early — confirmed, major, fixed.** Verdict decided at T+5, never deferred; only the sale passes through the overlay; a passed check is not a chunk. `invariant_check.json`: reviewer's scenario clean; 129,600 randomized replays, 0 early sales, all sold by 90.
8. **No slot-window arm — confirmed, major, fixed.** `flow_window` axis (`since`/`slot`, `exit_engine.rs:236-244`, `:675-679`); summary states the censored shares.
9. **Mint-only clustering — confirmed, major, fixed.** Two-way CR1 (mint + wallet − pair) drives flags/tie sets; one-way SEs printed; `se_check.py` matches the direct formula to 1e-12.
10. **Different row sets — confirmed, fixed** (`deployed_2h`).
11. **Passed check re-anchors — confirmed, fixed.**
12. **Rounding — confirmed, fixed** (half up: 16/19/29/42; 23-vs-28 named).
14. **Cosmetics — confirmed, fixed** (no leader, `conf` tier, sd and share+).

Two items found by me: my first full-pass launch's glob skipped `triggers_20260913T145920Z.jsonl.gz` — stopped before output, relaunched with a name comparison; and the reader now falls back to the `.gz` name when the scorer rotates the live file between phases (0 truncated lines encountered).

## What this does not show

The rule's value on the target's own trades (his adaptive checkpoints are not replayed); momentum vs post-impact reversion; the tail-less rows; landing later than the fire slot, partial fills, or selling after migration; anything about the live engine — with 18 families × 12 arms × 2 protections × 3 sizes × 2 positions × 3 universes, only sign consistency across universes counts, and the consistent sign here is zero-to-negative.