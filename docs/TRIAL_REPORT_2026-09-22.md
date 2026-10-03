# The two-day Professional trial — final results (2026-09-21 23:51Z → 2026-09-22 13:30Z)

Every number below is computed from the run files on the box (`bot/out_probe/*`, `bot/out_live/run_1`, `bot/out_shadow/*`)
by the scripts in `bot/scripts/analysis/`; the session narrative with timestamps is `bot/BUILD_LOG.md`, the decisions are
`docs/DECISIONS.md` 67–71. Hot key `SWATm6pT…`: funded **2.700 SOL**, at the stop **1.699 SOL**.

## 1. Where the SOL went (−1.001 SOL)

| | SOL |
|---|---|
| deploy of the executor, four nonce accounts, rent, the volume accumulator | ≈ 0.135 |
| trade P&L of the 77 positions (what the coins themselves did) | **−0.163** (all of it in the six 1-SOL fills) |
| tips + priority + base fees on landed copies (77 buys, 77 sells) | 0.339 |
| copies that landed and reverted (177 of 254 sends) | 0.361 |
| position 73, sold by hand on PumpSwap (bought 0.010, sold 0.0285) | +0.019 |

The trading tax — fees on landed copies plus reverted copies — is **0.70 SOL**, the same in absolute terms at 0.01 SOL or at 1 SOL.
It is what racing costs: 0.0044 SOL per round trip that lands, 0.0018 SOL per copy that lands behind someone and reverts.

## 2. Run by run

| run | size | guard | feed | sends | fills | fill rate | trade P&L | fees+reverts |
|---|---|---|---|---|---|---|---|---|
| probes 01:38–03:31Z | 0.01 | none (3,000 bps, to measure position) | LaserStream | 83 | 60 | 72% | −0.001 | 0.350 |
| A/B 1 11:00–11:15Z | 0.01 | tight 300 bps | + preconfirmations | 35 | 0 | 0% | 0 | 0.061 |
| A/B 2 11:29–11:44Z | 0.01 | side-wallet allowance | + preconf | 20 | 2 | 10% | −0.000 | 0.041 |
| **1-SOL run 11:51–12:08Z** | **1.0** | side-wallet allowance | + preconf | 18 | 6 | 33% | **−0.163** | 0.047 |
| run 3 12:22–12:45Z | 0.01 | tight | + preconf, node1 pinned (login failed) | 38 | 5 | 13% | +0.0015 | 0.082 |
| run 4 13:00–13:30Z | 0.01 | tight | + preconf, node1 live | 60 | 4 | 7% | −0.001 | 0.119 |

## 3. What was measured

**Speed is not the limiter.** Trigger seen → copy sent: 1.0 ms median. A transaction is seen back on LaserStream 74 ms
(p50) after we send it. Our block-index gap behind the trigger in same-slot fills: p50 175 (the target's own: +362).

**Position is.** Without a guard, 60 fills: 10% directly behind the lead, the rest behind 2–7 buyers of the same coin
(the target wallet himself among them 8 times, first behind the lead 5 times). Those buyers pay a median 0.9M
µlamports/CU against our 12.9M — only 18% out-bid us; they are ahead by arrival. Hot lane-W triggers are the most
contested in the archive (only 15.6% have nobody behind the lead in its slot, 7.7% at age 0; `results/20_contention`).

**The guard works and the fills it admits pay.** With the tight 300 bps guard (position 1 or a fill better than it)
the fill rate is 7–13% of sends and the fills were: run 3 five fills +0.0015 SOL on 0.05 deployed (+2.9% after pump
fees; replayed at 1 SOL on their own curves +0.135 gross, +0.053 net of that run's fees and reverts); run 4 four fills
−0.0006 (at 1 SOL −0.066 gross, −0.185 net). Nine tight-guard fills together: ≈ +0.07 SOL gross at 1 SOL against
≈ 0.20 SOL of fees and reverts to obtain them. **Net negative at today's fill rate.**

**The side-wallet allowance is withdrawn.** Letting fills through behind the lead's projected side volume admitted the
target and other strangers (live intent 2 filled behind the target himself); the three 1-SOL fills behind three buyers
lost 3–10% each, the three at position ≤ 1 netted zero.

**Pre-confirmations** (all regions, BAM, pump required, the whole list): 0.6–0.9 msg/s ≈ 17k credits/h; sighted first
on 25–44% of listed buys (lane C ≈ 50%, lane W ≈ 20–40%), 9 ms p50 ahead of LaserStream on the same signature; the crowd
is first seen p50 25 ms after our sighting. In the guarded runs the feed did not change the fill rate measurably
(sends sighted first on preconf filled 3 of 43 in run 4 against 1 of 17 for LaserStream — small numbers). Helius's
"Preprocessed Transactions" gRPC is refused by both the Frankfurt and the EWR LaserStream endpoints for this key
("SubscribePreprocessed is not supported by Laserstream"), so a three-way latency comparison was not possible.

**node1**: certificate pinned (`70ca09e1…`), login fixed (the auth stream must be finished), 51 of 65 copies accepted
in run 4 (4–42 ms; the 2 TPS quota bit once); two of run 4's four fills landed through node1, two through Helius Sender;
the lane needs a reconnect-and-retry inside the send (every other send finds the connection closed). Jito never landed
a buy copy all day (Sender's copy of the same intent always won the nonce). His node1 tip accounts are four
undocumented ones (`node1CVxt…`, `node1L7Xat…`, `node1EoLoj…`, `node1VwH1…`), not the published six we tip.

**The target's bids.** Medians equal our L1 rung (tip 0.0011, priority 0.0018); means 30× larger (0.037 / 0.039; p90
0.097; creation snipes 0.153 + 0.125 on 1.7 SOL); Jito bundles carry 17.3 of his 28.1 SOL of tips. When he was ahead of
us today he paid 50M µlamports/CU twice, a Jito bundle twice, 0.38M once. He is not faster; he is in front, and on the
fills that matter he pays for it.

## 4. Verdict

Under the signed criterion (§9 C, the L1 rung), the pre-registered σ never reached the M=50 look; the best reading of
the day is σ ≈ 0.10 pre-registered, ≈ 0.3 with the lead's side wallets excluded, against a 0.24 pass line — and the
guarded runs, which are the honest production setting, made **+0.07 SOL gross for 0.20 SOL of costs at 1 SOL over 98
sends**. The edge on a clean position-1 fill exists (+13% on the study's arms and on run 3's five fills); the machine
reaches it on 7–13% of sends and pays 0.0018 SOL for every miss. **Not an edge to run for money as it stands.**

What would change it, in the order of evidence: fewer misses (the target's pre-execution sight of his tracked
wallets, or his bids on the fills that matter) and fewer contested sends (the follow list scores inflow, not
landability). Both are design questions for the study, not for another trial.

## 5. What was built and works (kept)

The live lifecycle (`bot/src/runtime/live.rs`): nonce-lane buys with the on-chain guard, blockhash-lane sells, verdicts
from the own-transaction stream and the status poll, close-outs, reclaims, sweeps, the loss stop, the failed-fee meter,
the drain; the bonding-curve account follower (creator migrations, completions); the PumpSwap hand sale (`hft-amm-sell`,
first mainnet use of `sell_keep_amm`); certificate pinning and the login for node1; the pre-confirmation client with
its filters; the analysis scripts (`landing_report`, `buyers_ahead_fees`, `reverted_position`, `preconf_ab`,
`fill_leaders`, `run_account`, `replay_1sol`). 233 tests. Every fix of the day is dated in `bot/BUILD_LOG.md`.

## 6. Corrections (appended 2026-09-27)

- **§3 / §4 "a private node1 lane (his four undocumented tip accounts are paid almost only by him)" is withdrawn.** The user
  asked node1 directly (2026-09-27): node1 runs **20 tip accounts and any customer may pay any of them**, including the four
  he uses. They are ordinary tip accounts that the public docs list only six of; they are not evidence of privileged access.
  What remains true is that his copies through node1 win 178 of his 728 placed copy-lane fills, with a priority fee p50 of
  44M µlamports/CU on top of the flat 1.1M-lamport tip (`research/docs/study_final/results/21_placement_levers/RESULT_target_copies.md`).
- **§4 "fewer contested sends (the follow list scores inflow, not landability)" is withdrawn as a lever.** On the archive the
  position-1 edge RISES with the number of rivals in the trigger's slot (hot wallets: +0.011 with none, +0.078 with 2–3,
  +0.155 with 4–7, +0.308 with 8+, both halves agree; `…/21_placement_levers/RESULT_crowd_timing.md` §1), and the target's own
  triggers were contested 81% of the time with him first on 82% of them (`RESULT_target_contention.md`). A list scored for
  low contention would have removed the edge. Held out (leads split by first-half contention, target removed, measured on the second half), the most-contested third
  pays +0.166 per SOL at position 1 against +0.038 for the least-contested third, which never clears the bar at any speed;
  with this report's position-1 guard and costs, the most-contested third reaches the bar at an index gap of 113 and pays
  +0.090 at the target's 64 against +0.073 at ours of 175 (`…/21_placement_levers/RESULT_heldout_arrival_sight.md`,
  `RESULT_arrival_by_tercile.md`). The lever is arrival on contested leads, not a different list. (An earlier version of
  this line compared his leads' fastest rival at gap 113 with 35 on our list; the 113 excluded him and the 35 counted him,
  so the comparison was invalid and is withdrawn.) Full synthesis: `docs/PLACEMENT_LEVERS.md`.
- **The run files are gone (2026-09-27).** The files this report was computed from (`bot/out_probe/*`, `bot/out_live/run_1`,
  `bot/out_shadow/*`, the recorded frames and relay logs) lived only on the old server, whose disk the user reports gone
  with its replacement. The numbers in this report, in `bot/BUILD_LOG.md` and in `docs/DECISIONS.md` 67–71 are what
  remains; they can no longer be recomputed. The send-path split planned from them is replaced by fresh probes
  (`docs/NEXT_SESSION.md` step 2).
- **(2026-10-03) A correction proposed and withdrawn the same day (DECISIONS 91(q), (t)).** It said the trial's bot never
  acted on BAM pre-confirmations because it acted only on status-1 frames. The trial's own A/B window measured every
  matched frame at status 1 with BAM on, so the bot did act on them and §3 stands as written. Helius's page now says
  BAM frames carry status 2; the bot handles both since 2026-10-03.
