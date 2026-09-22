# Final live system: feasibility (2026-09-13)

This folder answers the question "can we build the final copy-trading system (our own pinocchio router
plus the off-chain bot fed by the pump_scorer follow list) after the five-day study, and what does it
need". It was produced by a read-only workflow over the project's own documents (no network, no
compiles): five research readers, one synthesis, one red team.

- `feasibility_research.json`: the five research reports (router and landing, listening, math and
  capital, dynamic follow list, code size and infrastructure). Every claim carries its file and line,
  and a confidence of established, inferred or not established.
- `FEASIBILITY_ANSWERS_DRAFT.md`: the synthesis, answering the user's eleven questions.
- `feasibility_redteam.json`: the red team's corrections. **Where it disagrees with the draft, the red
  team wins.** The main corrections:
  - A "faithful copy" is not established: the target lands through node1 (59.6% of its landed direct
    buys) and an entry feed earlier than pre-confirmation, neither of which a Helius key provides.
  - Quote the reachable-fill edges, not only position 1: +0.006 to +0.017 per SOL for creators and
    +0.037 to +0.048 for hot wallets (LIVE_SYSTEM_DESIGN.md line 232), against a round-trip cost of
    about 2.5-2.7%.
  - Keys: a hot trading key on the VPS with learning-size funds only; the program upgrade authority
    on a cold key the user holds; a cold treasury key for sweeps.
  - The user approves every step that spends money (shadow, 0.01 SOL round trip, 0.05-0.10 SOL,
    at most 0.75 SOL), and sets the hard caps and the kill switch.
  - Listening: a program-level filter on the pre-confirmation tier costs about 27M credits a day,
    which rules it out; add PumpSwap to the exit stream.
  - node1's availability is unresolved (chain data shows several customers): ask its operator.
  - Missing risks: the pump.fun redeploy of 2026-09-09 postdates the landing datasets; copy-traders;
    the target's scale and private infrastructure.

Use this folder, `LIVE_SYSTEM_DESIGN.md` and the study's final results as the inputs for the final
system's CLAUDE.md.

## Follow-up research, 2026-09-14 (web-verified, sources cited in each file)

- `VISIBILITY_LATENCY.md` **(corrected 2026-09-14)**: what is faster than a pre-confirmation stream.
  Nothing buyable is both faster and before the leader executes. **The earlier claim that the target
  had a private pre-execution tap is RETRACTED**: the "558 front-runs" were failed guard aborts, the
  target lands *behind* the wallet on 98.2% of filled cut-ins and 1,192 of 1,192 creation snipes, and
  error 481 is the slippage guard (arrived late), not "too fast". Pre-confirmation-class sight is
  established; pre-execution sight is not. Contains the highest-value test: whether we can land in the
  same slot as the signal.
- `NODE1_PROBE.md` **(corrected 2026-09-14)**: node1.me is real and buyable - Tx Stream and Shredstream
  over UDP to a whitelisted IP, four regions with Frankfurt the default, 200 account filters, roughly
  1500 USDC/mo for Tx Stream in Frankfurt, with a free 1-hour trial. Shredstream is established as
  post-execution (Turbine-sourced); Tx Stream's upstream is not established. Also withdraws the earlier
  TeraSwitch inference, and records that **it is not established the target used node1.me at all**.
- `STREAM_LIMITS.md`: the pre-confirmation stream caps each address list at **500**, and the follow
  list already holds exactly 500. LaserStream holds 10M. Resolves part of the listening gate.
- `COLOCATION_AND_LANDING.md`: Frankfurt holds about 35% of leader slots (about 52% with Amsterdam),
  which is the validator-geography argument the design lacked. Also corrects the idea that one tip
  account lands better than another: coverage comes from the relay region and the leader's client.
