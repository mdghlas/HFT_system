# Other venues — stonk.fun / Raydium LaunchLab

Written 2026-09-19. [measured] = computed from data/code here; [doc] = stated by a doc here; [open] = not established.

**A naming correction this whole question depends on.** stonk.fun is not its own program. It is two
`PlatformConfig` PDAs inside **Raydium LaunchLab** `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` —
`6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt` (23,104 pools) and `4E876qZTE9FJ…gZL7` (6,232)
[`research/docs/launchlab/STONKFUN.md:14-31,39`]. In practice it *is* LaunchLab: 262 of 264 LaunchLab trade
instructions in a 150-block / 48 h census were StonkFun — 99.2%, CI 97.3–99.8 [`STONKFUN.md:27,462`]. There is
no StonkFun program id to subscribe to; the only on-chain markers are account index 3 of a trade and
`PoolState.platform_config` at byte 173.

**Four files here call that program "Meteora" and are wrong.** `research/docs/target_live/decode_v3.py:67`
reads `METEORA = "LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj"` and lines 328-332 tag those rows
`venue="meteora_LanMV9"` [measured, read this session]; the label propagates to `CENSUS_RESULT.md:147,198`,
`docs/TARGET_WALLET.md:102` and **CLAUDE.md §4** ("Meteora and Raydium CPMM sells (1,724 in 25 h)"). Not
cosmetic: the dossier reads as an exotic Meteora tail when he has a live, decoded stonk.fun lane worth an
eighth of his traffic. Correct them to "Raydium LaunchLab (StonkFun)". No edit was made here.

## 1. Is there a trigger or alarm that would tell us to start trading these? **No.**

Nothing in `bot/`, `program/` or `docs/` watches any venue's volume, and nothing converts a volume observation
into a decision to trade. Worse than "no alarm": **a stonk.fun transaction cannot enter the bot's process at
all today.** The only enabled trigger feed is Helius `transactionSubscribe` with `accountInclude` = the pump.fun program:
`bot/config.json` has `streams.ws.programs = ["pump"]`, `preconf.enabled = false`, `laserstream.enabled = false`
(default at `bot/src/config.rs:173-175`), and `config.rs:181-187` accepts only the names `"pump"` and `"pamm"` —
any other program name is a fatal config error, so LaunchLab cannot even be *configured* onto the feed without
a code change. Last 1-hour shadow run (`bot/out/shadow1h_20260919T114452Z/counters.json`): `frames_ws` 127,895,
`frames_preconf` 0, `not_listed` 126,931, `no_pump_ix` 25, `triggers` 216. [all measured, read this session]

If stonk.fun volume 10×'d tomorrow, **every counter in the bot would read exactly as it does today**.
`not_listed` counts only frames the pump-only subscription delivered. `discards`, `discards_by_terminal` and
`discards_by_hour` are keyed by *terminal* and fire only after tier 1 has confirmed a pump/PumpSwap
instruction — they watch layout drift inside pump traffic, so a stonk.fun surge produces zero discards.
`ignores_by_terminal`, `duplicates`, `xcheck_*`, `envelope_*` and the parse-fails are pump-internal or
frame-format health. The **one** counter that could ever see a non-pump venue is `no_pump_ix`
(`bot/src/detector/mod.rs:326`) — on the disabled pre-confirmation feed, a single undifferentiated `u64` with
no program id, no venue, no per-hour map, no threshold, and not even on the status line
(`bot/src/ingest.rs:750`). It would read "listed wallets are doing something that is not pump" as one rising
number, with no way to tell stonk.fun from Jupiter or a token transfer.

The bot has no volume metric at all: the only `volume` identifiers in `bot/src` are the pump `TradeEvent`'s own
`track_volume` / `current_sol_volume` accumulator fields (`bot/src/wire/events.rs:142,145`). The one LaunchLab
mention in the whole bot is `bot/src/wire/events.rs:8`, which exists to **filter it out** — dispatch is on the
emitting program id, "never on the discriminator alone: Raydium LaunchLab emits a `TradeEvent` with the same
eight bytes". That guard is correct and should stay. The one component that *can* see this venue is the scorer
(full LaunchLab decoder behind `--venue pump,launchlab`: `~/pump_scorer/src/main.rs:208,245-252`,
`src/launchlab.rs`, `src/curve.rs` `FillModel::LaunchLab`), and it has been stopped since 2026-09-16 17:52 UTC.
[all measured]

**And a volume threshold would already have been crossed, repeatedly.** LaunchLab was 16.3% of all 1,370,337
recorded rows over five days, and our own deployed follow list fired **7,883 LaunchLab triggers** against
19,451 pump-curve ones — 22.9% of our list's wallet triggers are already on a venue the bot cannot act on
[`scope_and_split.json:74-77`, `TERMINAL_ROUTES.md:400`]. Volume is not the missing signal; an edge is.

## 2. Does the target trade them? **Yes — 12.9% of everything he sends.**

Streamed his complete decode `decoded3.jsonl` (46,985 tx, 09-13 16:08 → 09-16 19:20 UTC, 75.2 h) [all measured]:

- **6,055 LaunchLab attempts = 12.89% of 46,985; 2,804 landed = 12.78% of his 21,947 landed transactions.**
- Split: 1,007 buy attempts / **511 landed**; 5,048 sell attempts / **2,293 landed**.
- Landed per day: 09-13 273, 09-14 990, 09-15 744, 09-16 797 — steady, roughly 900/day.
- **His LaunchLab buys are lane 16 on 884 of 1,007** (lane 1 on 118, lane 0 on 5) — lane 16 is his
  *wallet-copy* lane, so this is the same copy strategy as his pump book on a different venue.
- Two routes only: `direct_..._BuyExactIn` (`faea0d7bd59c13ec`) and his router opcode `0x0c`. In the 25 h
  census `0x0c` is his **third-largest sell venue** — 1,270 copies / 603 landed, ahead of PumpSwap (622) and
  Raydium CPMM (454) [`CENSUS_RESULT.md:198`].

**What we cannot say about him.** On all 6,055 LaunchLab rows the decoder populates only `fee`, `tip_total`
(and `keep`/`mint` on the 0x0c sells): `mint`, `size`, `quote_mint` and `min_out` are **null on all 1,007 of
his LaunchLab buys** (verified by field tally this session; the branch at `decode_v3.py:326-332` sets
route/venue/kind and nothing else). So his SOL volume there is not derivable from anything in this tree, and
his LaunchLab positions never form: `results/07_target_positions/positions_summary.json` reports 2,812
positions with `by_entry_venue = {pump_curve 2688, pump_amm 124}` and **zero LaunchLab**; 2,293 of that
file's 2,900 `sell_without_open` events are his orphaned LaunchLab sells. **The +8.1% bar in CLAUDE.md is a
pump.fun-only view of him**; whether his stonk.fun lane earns or subsidises is [open].

## 3. What is the edge of trading these tokens according to the study? **The study never measured it.**

Not a small edge, not an uncertain one — the question was never asked of the data. One line of code did it:
`results/00_data_layer/build_rows.py:91` reads
`in_scope = (venue == "pump_curve" and sol is True and hr is False and cr != ZERO)`. Every hypothesis step then filters on that flag (h1.py:111, h2.py:60, h3h5.py:52, consistency.py:25,
tails_replay.py:160, gated_hot_by_fill.py:20, 15_hot_by_size_and_fill:16; step 11 goes further and demands
`entry_venue == 'pump_curve'`). The recorder did its job — **223,871 LaunchLab rows are in the archive**
(206,393 non-SOL-quoted + 17,478 SOL-quoted, `results/00_data_layer/scope_and_split.json:74-75`) with full
outcome vectors — and **not one of them carries `in_scope = 1`** [measured].

`FINAL_MATH_ENGINE.md` and `.json` mention LaunchLab / stonk / LanMV9 **zero times** (grep -c = 0, verified
this session); the `.json`'s six classes are lane W and C only, with no venue key. The pre-registration said
so in advance: on LaunchLab the rule "has no derivation", those arms "cannot change the live engine"
[doc: `redteam_findings.md:452-464`]. The only LaunchLab material surviving into the results is a route census
with no profit column (`TERMINAL_ROUTES.md`: lane W n 206,096, lane C n 17,700, list wallets n 7,883).

**Any figure quoted for a stonk.fun edge today would be invented.** The pump.fun numbers — hot wallets
+0.1245 ± 0.0031 per SOL at fill 1 (n 10,212), good creators +0.100 ± 0.014 with hold5 (n 1,678)
[`FINAL_MATH_ENGINE.md` §1] — are **not transferable**: different fees, curve maths, quote asset, token tax.

**What it would take to get the number.** (1) Fix the mint extraction in `decode_v3.py` for
`direct_meteora_BuyExactIn` and rebuild his positions — 387 coins of *his* stonk.fun round trips, telling us
whether the bar decomposes favourably by venue; data on disk, read-only, no SOL. (2) Re-run the row builder
with the scope line relaxed to the 17,478 LaunchLab SOL-quoted rows, thresholds pre-registered before looking.
(3) Model the venue's own round-trip cost before comparing to +8.1%: no LaunchLab fee, tip or failure-rate
model exists, and his buy-failure rate there is 73 of 100, all `Custom(6004)` [`LAUNCHLAB_STONKFUN.md` §4.5].

## 4. What adding the venue would actually cost

1. **Stream** — add `LanMV9s…` to `accountInclude`: a new constant in `bot/src/wire/mod.rs` (PUMP and PAMM
   only today), a new accepted name in `config.rs:181-187`, and a credit re-measurement (decision 44 measured
   pump+PumpSwap at 47,875 credits / 10 min; LaunchLab's cost is [open]).
2. **Detector, both tiers** — `bot/SPEC.md:232-236` defines a trade as an instruction whose program is, or
   whose account list contains, PUMP or PAMM: a third tier-1 case plus pool-account recognition. Then tier-2
   layouts for `buy_exact_in` `faea0d7bd59c13ec` and `sell_exact_in` `9527de9bd37c981a` (15 accounts, args
   amount_in / minimum_amount_out / share_fee_rate), **and a re-decode of every terminal's LaunchLab route** —
   84% of LaunchLab trades are router-wrapped (Axiom 47%, Jupiter 15%, DFlow 8%, GMGN 5%, Padre 3%,
   `docs/ARCHITECTURE.md:53`), separate work from the pump routes already decoded.
3. **Pricing** — the bot prices strictly from the pump `TradeEvent`'s virtual reserves (`bot/src/book.rs:86-88`);
   LaunchLab's fee-before-curve arithmetic (ceil rounding, per-platform fee rate) exists in the *scorer*
   (`scorer/src/curve.rs:290-423`) and nowhere in the bot — it must be ported and re-fixtured.
4. **On-chain sell path** — `program/src/sell_keep.rs:78` hard-rejects any CPI target that is not pump (error
   221 `WrongPumpProgram`, verified this session); `sell_keep_amm` does the same for PAMM; `SPEC_CORE.md:23`
   lists "no Meteora/Raydium" as a non-goal. A **fourth instruction, a new audit and a second mainnet deploy
   through the cold key** — and the program is not deployed even once yet.
5. **Position book and exits** — `enum Venue { Curve, Amm }` (`bot/src/types.rs:24-27`) needs a third variant;
   every exit tick, `price_live` and keep-ladder computation needs a LaunchLab equivalent.
6. **Scorer and list** — the deployed `follow_list.json` has **no venue field** (28 entry keys: address, edge,
   edge_pos1, exit_edge, best_exit, follow_score …; verified this session on all 500 entries), and exactly one
   scoring path filters by venue (`score.rs:3588`, the `crowd_rider` cell) — `report.rs` and `registry.rs` do
   not. **So a published edge already pools pump SOL, pump custom-quote and stonk.fun results, and the bot
   spends it on pump entries with pump-only rules.** The study's own figures are clean (it recomputed from
   in-scope rows); the *list* is not, and the consistency gate will inherit the pooling unless given the same
   filter. A real defect to fix before the scorer restarts, whether or not we ever trade this venue.
7. **Tests** — the 30 host + 60 SVM tests run against real pump / fee / PumpSwap binaries; no LaunchLab fixture.

Plus three mechanical facts, two of them in direct tension with the study's own sizing result.
**The token tax:** 25 bps Raydium + 100 bps platform + 0 creator = 250 bps round trip on the quote leg, *and*
a Token-2022 transfer fee on the base leg hitting 82.7% of mints — 0 bps on 17.3%, 100 bps on 63.7%, 300 bps
on 19.0%, i.e. 0 / 200 / 600 bps round trip [`STONKFUN.md:22-26,48,73`, `LAUNCHLAB_STONKFUN.md` §7.3]. The
250 bps is roughly what the study already nets out on pump; the *incremental* cost is the tax, and only the
0-bps branch is arguable. **Exit depth:** the median bonded stock-quoted pool absorbs **1.13 SOL at 5%
slippage** (median pool 22.62 SOL, 41 asset×venue cells) [`LAUNCHLAB_STONKFUN.md:1395-1402`] — against the
study's finding that after the target's 4.5%-of-entry all-in landing cost, **only entries of ≥ 3 SOL clear
the bar** (CLAUDE.md §8). Those two numbers conflict and must be reconciled before a single position is
sized. **Quote inventory:** 92.2% of LaunchLab volume is not SOL-quoted and 54 / 71 / 89 / 103 distinct
assets are needed to cover 90 / 95 / 98 / 99% of legs; the target funds it with a standing book — ~140 SOL
converted across 11 assets in one 53-minute window on 2026-09-09 by treasury `9BhkaAyb…`, never converted
since [`price_coverage/VOLUME_RANKING.md:53-75`, `LAUNCHLAB_STONKFUN.md` §7.1]. A second wallet and an FX
book we do not have.

The one genuinely attractive measured fact, stated fairly: a **stock-quoted** StonkFun launch bonds **2.15%**
of the time (228 of 10,590) against **0.58%** for a SOL-quoted launch on the same launchpad, same curve
template, same creator pool (17 of 2,911) — 3.7×, and against 1.53% on pump Custom Pairs
[`LAUNCHLAB_STONKFUN.md:120-126`]. A **scoring** argument, not yet a trading one.

## 5. Recommendation

**Do not build a volume alarm.** Volume is not evidence of edge, and on pump.fun a busy-ness threshold was
tested and rejected — "Busy-share does not separate (−0.0077 ± 0.0033 between the extreme bands) … Do not add
a busy-ness threshold" [`RECOMMENDATIONS.md:28-29`]. An alarm today would fire into a rule that does not
exist, on a venue the executor cannot reach — and it would have fired already (22.9% / 16.3% / 12.9%).

The order the evidence supports, cheapest first: (1) **fix `decode_v3.py`'s mint extraction and measure what
the target earns on stonk.fun** — he is the bar and we are blind to ~13% of his landed trade count; read-only,
no SOL, no build. (2) **Restart the scorer with `--venue pump,launchlab`**, which the study already recommended
[`RECOMMENDATIONS.md:32`] — scoring only, the bot still does not act. (3) **Give the follow list a venue field
and the gates a venue filter** before the consistency gate is written in — needed regardless (§4.6). (4) **Only
if (1) clears +8.1% net of LaunchLab's own costs**, pre-register LaunchLab thresholds *before* looking and
re-derive on the 223,871 rows already owned. Then, and only then, is the Phase-5 work in §4 a conversation.

Inverting that order — building the trigger first, measuring later — is the exact drift
`docs/DECISIONS.md:17-21` (decision 5) was written to prevent: "Narrow first: pump.fun curve + PumpSwap,
SOL-quoted. Rejected: copying his full breadth … widen after proof." Same rule in CLAUDE.md §4,
`docs/archive/BUILD_PLAN.md:39-41` (widening is Phase 5, after the landing test) and `bot/SPEC.md:23` (a Phase-2
non-goal). The pump.fun bot has not yet passed its landing test; opening a second venue before it does is
not a widening, it is a substitution.

**Staleness caveat.** Every venue, pool and bond-rate figure above comes from one research pass dated
2026-09-11 over a 09-09/11 window; the freshest in-tree numbers are the recording's 16.3% row share (to 09-16
17:52) and the target's 12.9% (to 09-16 19:20). Whether stonk.fun volume has risen, held or collapsed since
09-16 is **[open]** — nothing here measures it and no chain query was made.
