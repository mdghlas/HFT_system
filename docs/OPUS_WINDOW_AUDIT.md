# Audit of the Opus 5 window — 2026-09-19 09:26Z to 2026-09-21 05:53Z

Requested by the user on 2026-09-21: *"do a search in depth for all the convos and edits we did for this
system from the moment i switched to opus5 … and see any things irrelevant for the system, or relevant
which we did wrong."*

Method: the session transcript (`d7c30540-…jsonl`, 7,503 lines) was mined by script for the window —
58 user messages, 21 workflows, 330 shell commands, 7 Edit-tool edits plus the appends made through the
shell — and cross-read against the 75 `bot/BUILD_LOG.md` entries and DECISIONS 43–64 written in it.
Written by the assistant about its own work; the user should treat the severity calls as claims.

---

## A. Irrelevant or premature — effort that did not move the system

| # | what | cost | why it was out of order |
|---|---|---|---|
| A1 | **node1 transport deep-dive** (DECISIONS 59 b–e: QUIC framing, UDP packet layout, nine regions, `fra2`) | ~1 h, one doc | Designed the wire protocol for a relay client that does not exist — `bot/Cargo.toml` has `live = []`. The user asked the question; the right answer was "QUIC, three lines, details when the client is written." |
| A2 | **stonk.fun / LaunchLab venue question** (DECISIONS 51, one workflow) | one workflow | The study's scope line already excluded the venue and no edge number existed. A two-line answer from the scope would have served; a workflow was spent to reach "no." |
| A3 | **Two overlapping planning workflows** (`remaining-work-inventory`, `phase-audit`) | two workflows | Produced `PHASE_AUDIT.md` and `ROAD_TO_LIVE.md`, both useful, but from one question. One workflow with two outputs would have done. |
| A4 | **Re-explaining the shadow run four times** (user messages at 09:22, 14:06, 15:26, 17:44 on 09-20) | ~4 turns | Not irrelevant to the system, but each repeat was caused by the previous explanation using project shorthand ("arms", "hot", "leg", "unresolved"). A plain explanation the first time saves three turns. |
| A5 | **"Padre — the biggest unexamined hole"** framing | urgency, not hours | The census that followed was needed (it priced the mobile/ALT prize), so the work was not wasted — but the framing manufactured urgency for a bucket that turned out to be 202/204 non-SOL and zero acts. |

Nothing in this window moved money, loosened a safety gate, or widened scope beyond pump.fun SOL.
The spend gates are intact, the program is undeployed, the bot has never sent.

---

## B. Relevant work done wrong

### Severe — would have reached a signed document or live code without the user's intervention

| # | error | where | how it was caught |
|---|---|---|---|
| B1 | **"Break-even needs only 5.4% of fills" quoted as the pass line, twice.** The gate is the lower bound, not the point estimate; with the document's own band it was 21.1% (now 12.0% after DECISIONS 63). A profitable run at 15% would have been recorded as a FAIL and the class retired. | `LANDING_TEST_CRITERION.md` §4, §4a, §5 | Pre-signature review (B3), 09-20 ~12:30Z |
| B2 | **The fill-category mapping was biased toward failure, and I wrote it.** `k ≥ 2 OR last buyer → a_L` swallowed the uncontested race (k = 0 AND last) into −0.005 when our own measurement of that population is +0.043. −0.048 per fill, on ~10% of triggers, over-represented among our fills, 55% of the decision band, all against a pass. | `LANDING_TEST_CRITERION.md` §4 | Pre-signature review (B1) — **not by me** |
| B3 | **§7 still failed a rung at the benchmark after §4 was changed to gate on profitability.** The user was told the pass rule was decided and was about to sign a document whose failure rule contradicted it. | `LANDING_TEST_CRITERION.md` §5, §7 | My own re-read while answering "what exactly do I sign" |
| B4 | **Defended "he does not react to creators; neither do we" until the user's definitional objection.** The finding (from 09-16, not this window) rested on a comparison never made, a lane that excludes creators by construction, and the target's own address inside his own tracked list. I repeated it as fact in a summary and only tested it when challenged. | `CLAUDE.md` §8, my summaries | The user: "the dev IS a wallet" (09-20 14:23Z) |
| B5 | **Reused a block-index gap (+102) as evidence he is slow, after the user had already corrected block-vs-coin position that same day.** Relayed an agent's number without checking which measure it was. | DECISIONS 61 first draft, `CLAUDE.md` | My own check, one turn later, prompted by the user's question |

### Moderate — cost time or credits, or misinformed a decision

| # | error | consequence |
|---|---|---|
| B6 | **"Fixing the decode gap could nearly double the act rate — the cheapest lever available."** Real figure: 2.5 acts/h of 71 (3.5%), ~1.4/h worth taking. Off by ~30×. | Framed two workflows; the work itself was justified (it found the ALT bug) but the expectation set for the user was wrong. |
| B7 | **Did not open the decode kits for six hours.** The drift alarm fired in hour 1 and wrote six evidence files; I reported trigger counts and left them unread. Same with `counters.json`, which had `tables_fetched: 0` all along. | The user found the gap from my own table and asked why I had not. |
| B8 | **"The bot sees all pump.fun traffic and filters locally."** False — `detector/mod.rs:271-280` requires a listed signer before a trigger row exists. | User caught it from arithmetic (900/h is too few for all of pump.fun). Led to the `not_listed` finding, which was real. |
| B9 | **Restarted the run without flagging three costs first**: the in-memory curve cache is lost (29% `age_unknown` for ~20 min), "24 h continuous" is broken, and the meter carries (so the raised ceiling covered less than it looked). | User asked twice whether leg 1's data was gone. It was not, but the framing invited the fear. |
| B10 | **Used 28.6k/h for the scorer in every credit projection for ~15 hours. Measured: 43.9k/h.** | Every estimate given to the user was optimistic by ~15k/h on that line. |
| B11 | **Did not watch the scorer's own credit budget.** Found "0h left" with 18 minutes to spare, and only because the laptop-sleep check happened to print the status line. | Would have removed the scorer from the shadow window, voiding EXIT_CRITERION row 28 for the remaining hours. |
| B12 | **Presented the error-band choice as formulas.** The user picked "strict," then said "what this call mean i dont get it at all." A locked pre-registration choice the signer could not restate. | Reversed the next turn (DECISIONS 63). |
| B13 | **Stamped BUILD_LOG entries with local time labelled UTC** — the exact slip the user had corrected earlier ("3.5 hours in" vs 39 minutes). | Fixed the same turn once noticed. |

### Minor — self-caught, no consequence beyond the turn

B14 a watch double-backgrounded so the harness could not report it, and whose own command line matched
the `pgrep` it ran · B15 a 350 MB memory alarm that fired with 5.6 GB of swap free · B16 "we'd *lose*
379 positions" for "we would not collect" · B17 a false alarm that `fill_position: 0` meant the buy key
could never be produced (the join step sets 1 by design) · B18 misreading the frames total as 3.3 G ·
B19 "no Padre alarm ever fired" — it had, after the earlier reports.

---

## C. What the window produced that stands

Listed for balance, not for credit.

- **The bot**: W-B complete — 234 tests, replay byte-identical, hot path decode→decide→sign; **two real
  bugs found by the shadow run itself** (lane-C `R1` ignored the dev buy; the synthetic nonce pool never
  returned) and fixed the same day.
- **The scorer** sees transaction version 1 (20,642 v1 envelopes, 0 empty bodies) and carries the
  consistency gate; it has been live and continuous, restarted twice from its own checkpoint without
  losing the list.
- **A 24-hour dataset** (with one 2h51m hole from a laptop sleep): 49,435 triggers, 1,712 acts, 1,108
  paired 1-SOL positions at the time of writing, 6+ GB of replayable frames.
- **Decisions that are evidence-backed and replicated**: 55 (position 1 is reachable — 86.5%), 57
  (the relaxation self-selects the tail band), 58 (27:1 abort-vs-fill; 25 bps prior), 61 (creator
  selection, three-way contamination of the old finding), 62/63 (deadline +1; paired SE + gate).
- **The adversarial pattern worked every time it was used**: it overturned "he lands behind the dev
  100%" (a population constant), "271/271 non-SOL" (three real buys in an unsampled hour), and my own
  interim reading of decision 57 — and it upheld the census (2,456/2,456 re-mined independently).
- **Five real defects found in the bot before any live send**: the lane-C `R1`, the nonce pool, the
  ALT parse at `alt.rs:447` (never installed a table in any run; ~7 acts/h; recoverable by replay), the
  live-mode mint check that refuses 100% of buys, and the `not_listed` misnomer.
- `LANDING_TEST_CRITERION.md` is now internally consistent: one SE formula, one deadline, the
  uncontested race credited correctly, the slippage dial pre-registered, P(fill) floored.

---

## D. The patterns behind the errors

1. **Confident numbers stated before verification.** B1, B6, B8, B10 are one failure four times: a
   figure said with certainty that had not been checked against the code or a second query. Each was
   later corrected; each had already been repeated to the user.
2. **Not reading what the system writes for me.** B7, B11, and `counters.json`. The instrumentation was
   built for exactly these questions and was ignored in favour of headline row counts.
3. **Acting before stating the cost.** B9. A restart with three known side-effects, none named in advance.
4. **Project shorthand where plain language was needed.** A4, B12. The user is the engine owner and
   makes the binding calls; a choice they cannot restate is not a decision.
5. **Repeating a documented conclusion without checking the step that licensed it.** B4. "[measured]"
   is not evidence that the measurement asked the right question.
6. **Repeating a correction already received.** B5, B13. Two of the errors were second occurrences of
   something the user had corrected within the same day.

---

## E. Net

The system is materially further along than it was at the switch: a working shadow bot, a v1-capable
scorer, a day of replayable data, a criterion that can be signed, and five defects found by shadow
rather than by SOL. That is the point of the phase and it was reached.

Against that, roughly a third of the turns in the window went to correcting my own errors or
re-explaining, and three of those errors (B1, B2, B3) would have reached a signed document without the
user's questions — and B4 would have shaped the engine. The user's interventions were net-positive
throughout and were most valuable when they were definitional rather than numerical.

What to carry forward is in section D. Memory files saved during the window cover D2, D4 and D5;
D1 and D3 are the two not yet turned into a standing rule.
