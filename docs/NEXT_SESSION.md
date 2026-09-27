# Next session — queued 2026-09-27, to run when the Fable limit resets

Written for the session that picks this up. Read this page, then `docs/PLACEMENT_LEVERS.md` and `docs/DECISIONS.md`
72, 73 and 73a. Progress is logged in `research/docs/study_final/results/SESSION_LOG.md`.

## The goal, in the user's words

Optimize the sending lane like the target wallet's "with your full capability", so that no gap remains that comes from
the send path, and bring our on-chain program to parity with his.

## Rules the user set on 2026-09-27

- **Streams:** Helius only — LaserStream and pre-confirmations.
- **Sending:** any relay that closes the gap — node1, Jito, Helius Sender and the other relays the target pays.
- Standing rules from CLAUDE.md still hold: compile and test on the VPS; nothing that spends SOL without the user's
  approval; no mainnet deploy or program upgrade without the user and the cold key.

## Where the evidence is

| topic | files |
|---|---|
| his sending lane: lanes, bids, copies per intent, what wins on contested slots | `research/docs/study_final/results/21_placement_levers/RESULT_target_copies.md`, `research/docs/target_live/CENSUS_RESULT.md`, `research/docs/study_final/results/21_placement_levers/lever_review/` |
| his program: opcodes, account layouts, guards, error codes | `research/docs/verified/target_system.json`, `research/ANALYSIS_REPORT.md` |
| our program and its spec | `program/SPEC_CORE.md`, `program/src/`, `program/TEST_REPORT.md` |
| our send path today | `bot/src/relay.rs`, `bot/src/landing.rs`, `bot/src/runtime/build.rs`, `bot/src/templates/` |
| the ranked levers and the test plan | `docs/PLACEMENT_LEVERS.md` §5 and §6 |
| relay facts | Helius Sender: `docs/DECISIONS.md` 73; node1: decision 59 and the user's vendor facts; Jito: its public docs |

## Order of work

1. Turn the VPS on; its disk holds the only copy of the trial's run files. Commit the current tree once the user agrees.
2. Measure where the send path loses its time, per relay and per slot leader, before changing it
   (`docs/PLACEMENT_LEVERS.md` §6 step 1).
3. Design the send lane and the program changes against the target's measured pattern; review the design with the user.
4. Build and test in shadow mode and in the SVM harness; no SOL.
5. Live runs only on the user's approval, with pass lines declared before the first send.
