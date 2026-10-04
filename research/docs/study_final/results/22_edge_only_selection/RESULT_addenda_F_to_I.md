# 22 — addenda F to I (2026-10-04): between a lead and its side wallets, the creation slot, older coins, the least size

Asked by the user on 2026-10-04. Declared in `DECLARATION.md` (third addendum F, G; H; I) before each script ran.
**All descriptive or exploratory: no rule is adopted from this page.** Tables: `RESULT_between_and_age0_tables.md`,
`RESULT_age0_fill_position.md`, `RESULT_older_coins.md`, `RESULT_breakeven_tables.md`; scripts `between_and_age0.py`,
`older_coins.py`, `breakeven.py`. All [measured] on `00_data_layer/rows_vec.jsonl.gz`, hot lane-W rows, curve ≤ 60 SOL,
1 SOL, SE clustered by coin. Position 0 = right behind the lead, before its side wallets; position 1 = after the last
side buy. Costs as run 4.

## F. Landing between the lead and its side wallets (coin age 1–300, 23,541 triggers)

- 18.5% of triggers carry a side buy in the lead's slot. On 77% of those the first side buy is the very next
  transaction — no room. The other 23% leave room: the first side buy is more than 5 transactions behind on 17%, more
  than 20 on 12%, more than 113 on 8%, more than 175 on 7%.
- Someone did land in between on 14% of the triggers with a side buy. The target was in the slot on 63 of them and in
  between on 6.
- It is worth a lot when it happens: on the same triggers a fill before the side wallets earns +0.215 per SOL against
  +0.097 after them (difference +0.118 ± 0.004).
- It is rare at our arrival: valuing a copy that arrives before every other buy at position 0 instead of position 1
  adds +0.0005 per send at arrival 113 (+0.0128 against +0.0123) and at 175, +0.0015 at arrival 20, +0.0038 at 5.
  Runs 1–4 and the scorer's `ev_arrival` value such a fill at position 1: conservative by that much.
- The bot needs no change for it: its price floor is set right behind the lead's buy, so a copy that lands before the
  side wallets fills (and one that lands after them is refused by today's tight floor).

## G. Wallet buys in the coin's creation slot (age 0; 14,059 triggers, 26% of all hot wallet triggers)

- 72% carry a side buy; 88% of those at the very next transaction and none further than 5: a bundle. Nobody lands in
  between (the target: in the slot on 201, in between once). Position 0 (+0.379) is not reachable.
- After the bundle (position 1): flip +0.061 ± 0.002, hold5 +0.090 ± 0.004 (first half +0.078, second +0.106). One
  stranger later: hold5 +0.050, flip +0.022. At the end of the creation slot: hold5 +0.018, flip −0.010.
- 13,201 of the 14,059 come from 1,660 wallets that buy more in creation slots than later: launchers' side wallets and
  creation snipers. The scorer's `creation_buyer` gate keeps every such wallet off the list (its forward check: +0.036
  per SOL afterwards against +0.069 for wallets without creation-slot history), so the bot does not see these triggers.
- With a guard that allows the bundle, at arrival 113: fill share 0.68, hold5 +0.044 ± 0.003 per send, net +0.064 per
  SOL filled (first half +0.048, second +0.085); the flip +0.022 per send. Exploratory: the exit was chosen on these
  rows and the halves disagree on the size.

## I. Wallet buys on coins older than 300 slots, or of unknown age (the engine's lane-W rows stop at 300)

| coins | triggers | position 1, no delay | arrival 113: fill share / per send / net per SOL filled | first half / second half, per send at 113 |
|---|---|---|---|---|
| age 1–300 (the window) | 23,541 | +0.108 ± 0.002 | 0.39 / +0.0123 ± 0.0007 / +0.032 | +0.0125 / +0.0121 |
| age 301–3000 | 6,656 | +0.090 ± 0.003 | 0.47 / +0.0157 ± 0.0012 / +0.033 | +0.0100 / +0.0203 |
| unknown age (created before the recording saw it) | 8,691 | +0.087 ± 0.003 | 0.45 / +0.0145 ± 0.0011 / +0.032 | +0.0155 / +0.0142 |

Older coins pay a little less at position 1 and are a little less contested, so at our arrival a send there earns what a
send inside the window earns. 15,347 triggers against 23,541 inside: the cap at 300 slots leaves out about 40% of the
hot wallet triggers that look as good. Coins older than 3,000 slots: 642 triggers, +0.043 ± 0.013. **Not adopted:** the
window is the study's; these buckets were seen pooled before this table was declared. The confirmation is a paper
family in the bot on triggers skipped for age only, read on data not yet seen (DECISIONS 97).

## H. The least position size that does not lose to fixed fees

Fixed costs at today's bids [measured, `docs/TRIAL_REPORT_2026-09-22.md`]: 0.0044 SOL per round trip that lands, 0.0018
SOL per copy that lands behind someone and reverts. The edge per SOL is the study's with its own tips taken back out,
extended below 1 SOL on the line through the 1 and 2 SOL figures (our own price impact shrinks with size: +0.005 per SOL
between 1 SOL and a small position).

| group (second half; thirds and score from the first) | every send fills at position 1: break-even size / net per SOL at 0.05 SOL | arrival 113: fill share / break-even size / net per SOL filled at 0.05 · 0.10 · 0.25 · 0.5 | arrival 175: fill share / break-even size |
|---|---|---|---|
| top third of leads by the arrival score | 0.024 / +0.098 | 0.36 / **0.080** / −0.057 · +0.018 · +0.063 · +0.077 | 0.31 / 0.103 |
| leads the arrival gate keeps | 0.026 / +0.081 | 0.30 / **0.105** / −0.089 · −0.004 · +0.047 · +0.063 | 0.25 / 0.137 |
| every eligible hot lead | — | 0.28 / **0.133** / −0.113 · −0.023 · +0.031 · +0.049 | 0.23 / 0.177 |
| most contested third | 0.021 / +0.118 | 0.21 / 0.103 | 0.16 / 0.129 |
| middle third | 0.029 / +0.065 | 0.25 / 0.123 | 0.20 / 0.156 |
| least contested third | 0.045 / +0.010 | 0.40 / 0.223 | 0.36 / 0.377 |
| every hot wallet trigger (both halves) | 0.038 / +0.027 | — | — |

- **A fill at position 1 does not lose to fees at 0.05 SOL**: it clears them from about 0.02–0.045 SOL up, and on the
  leads the gate keeps a 0.05 SOL fill with no delay nets +8.1% per SOL. The earlier line "at 0.05 SOL every trade loses
  to fees" (DECISIONS 96(b)) was wrong and is corrected there.
- **What sinks 0.05 SOL is the misses**: at the fill share the replay gives for the bar's arrival (0.30–0.36) each fill
  carries 0.0075–0.0086 SOL of fixed cost, and its edge is the edge of the less contested triggers (the contested ones
  are the ones a late copy misses): break-even 0.08–0.105 SOL; at the trial's arrival 0.10–0.14. A 0.05 SOL test costs
  about 0.10–0.16 SOL per 100 sends.
- By fill share, fills valued as the top third's at arrival 113: all sends fill → 0.047 SOL; 0.75 → 0.053; 0.50 →
  0.066; 0.36 → 0.081; 0.24 → 0.108; 0.13 → 0.176; 0.07 → 0.305. The trial's nine guarded fills earned about +0.008 per
  SOL gross, far under the replay's fills: at that fill quality no size breaks even.
- Reaching the bar (+0.081 net per SOL filled) at arrival 113 needs about 0.8 SOL a position on the top third; 0.25 SOL
  gives +0.063, 0.5 SOL +0.077.

## J. The position size with the target's bids (added 2026-10-04; DECISIONS 102 in ~/SYSTEM_LIVE)

Declared in `DECLARATION.md` J before the numbers; tables `RESULT_size_with_bids.md` (the declared rule: no size up to
1 SOL passes under the stress case, every miss landing an expensive priority copy), `RESULT_size_with_bids_sens.md`
(after the fact, misses bounded at 0.0046 SOL by the design: 0.75 SOL) and `RESULT_size_with_bids_built.md` (after the
fact, the ladder as built: 0.5 SOL passes the first part, but only at 0.75 SOL does the actual top bid on the
most-contested third, 0.042 SOL, reach the target's 0.039 median there). Chosen: 0.75 SOL a position. Replay figures.

## K. Our edge with the bids as built, by size and exit, beside the target (added 2026-10-04)

Declared in `DECLARATION.md` K; table `RESULT_realistic_table.md`, numbers `realistic_table.json`, script
`realistic_table.py`. Replay (the optimistic reading), second half, misses 0.0018 / 0.0046 SOL, per SOL FILLED (the
unit of the +0.081 bar). At 0.75 SOL, flip: kept hot wallets +0.038 to +0.047 (arrival 113) and +0.027 to +0.038 (175);
the top third by the arrival score +0.055 to +0.061 / +0.043 to +0.051; good creators with hold5 (lane C's exit) +0.061 /
+0.058. The target's exits on the same sends never beat ours: on wallets his ladder model and the five-slot hold sit
within noise of the flip or under it (top third, 113: ladder +0.046 against flip +0.055); on creators his ladder trails
the hold5 by about 0.012. Size: 3 SOL (his median copy size) adds only +0.006 to +0.016 per SOL filled over 0.75 SOL
(fixed costs spread, impact grows) but multiplies the SOL per send by about 5.5. If the live landing looks like the
trial's (about 10% of sends filled, fills at about +0.008 per SOL gross), every row turns negative: about −0.13 to −0.38
SOL per 100 sends at 0.75 SOL (arithmetic, not replayed). The target for comparison: +0.081 per SOL net over all his
lanes (real balance changes); his wallet-copy lane alone +0.032 ± 0.010 and his sniping lane −0.006 ± 0.006, both
market-priced lower bounds (`11_edge_by_position/RESULT.md`), at a median 3.0 / 1.8 SOL.
