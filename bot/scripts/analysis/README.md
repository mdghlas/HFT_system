# bot/scripts/analysis — the scripts that produced the decisions

Every number cited by `docs/DECISIONS.md`, `bot/facts/*.md` or `bot/BUILD_LOG.md` must be re-runnable, so the
script that produced it lives here, not in a session scratchpad under `/tmp` (which is deleted with the session).
Results they wrote are in `bot/out/analysis/`.

| script | what it established | cited by |
|---|---|---|
| `decode_ax.py`, `decode_ax2.py` | Axiom renumbered its hop ids (`21`→`2c` curve buy, `1a`→`2b` curve sell, `1f 00`→`2a 00` AMM); the new ids verified against the recording's own TradeEvents — 83 buys with declared − (sol+fees) ∈ {0,−1}, 491/491 sells with declared ≥ token_amount | DECISIONS 45; `bot/BUILD_LOG.md` |
| `scan.py`, `verify_alt.py`, `verify_meta.py` | lookup-table usage: 68,687 of 204,640 frames carry a table and all are v0; per-terminal exposure; 74 of 81 v0 discards have the venue program ALT-only; the coin mint is never ALT-loaded | DECISIONS 46; `bot/facts/lookup_tables.md` |
| `scan_padre.py` | Padre's `Route` forms and data lengths | `bot/facts/padre_route.md` |
| `loaded_data_size.py` | how many bytes of account data one of our landed transactions loads (SIMD-0186 count from `getTransaction` + `getMultipleAccounts` with `dataSlice 0`, programdata per upgradeable program): Token-2022 buy 12,856,326 B → limit 12,943,360, legacy Token 11,665,408 by swap; sells the same — the engine's `landing.loaded_data_limit_{buy,sell}` (2026-09-30) | DECISIONS 80; `bot/plan_2026-09-30/loaded_data_size.{json,md}` |
| `target_arms_reference.py` | the study's own arithmetic for the target's exit arms on eight recorded rows with their tails: it imports `research/…/06_tails_exit_replay/tails_replay.py` `replay()` unchanged and writes `bot/tests/fixtures/target_arms_reference.json`, which `paper_tests.rs` `target_arms_reproduce_the_studys_replay` compares the bot's seventeen arms against, sale by sale and bit for bit (2026-10-04) | `bot/SPEC.md` §8.3; `docs/review_2026-10-03/fixes/batch9_arms.md` |
| `arms_report.py` | the paper arms of one run set beside the engine's own exit: per arm n, mean per SOL ± a coin-clustered SE, win share, the paired difference, the split by lane and by the lead's third, tie sets (never a bare winner), and on a live run the arms on our own fills beside what the live exit realised; since review batch 10 also the `paper_age_out` rows (triggers skipped only for the coin's age), apart: per arm by age bucket (301–3000 slots, over 3,000, unknown) and by the lead's third, the flip per bucket beside the archive's figure and beside this run's acted lane-W rows; `--selftest` (2026-10-04) | `bot/SPEC.md` §8.3; `docs/TUI_SPEC.md` §3; `docs/review_2026-10-03/fixes/batch10_age_out.md` |
| `../extract_terminal_frames.py` | the reusable extractor: one streaming pass over an `.hftf.gz` recording → a small JSONL per terminal, with the wire parsed and ALT keys resolved from `meta.loadedAddresses` | `bot/out/padre_frames.jsonl`, DECISIONS 45/46 |

**They are re-run when a terminal changes its layout** (the discard counter per terminal is the alarm) and to
re-verify a decision before it moves money. They are analysis tools, not part of the bot: nothing here runs in
production, and the bot never imports them.

**Machine rule they all obey** (`program/svm-tests/memguard_procs.sh` enforces it by killing anything over 900 MB):
stream the recording, never load it whole. One trap they encode: an inner instruction's `data` is **base58** in the
JSON-RPC's `json` encoding even when the transaction was requested as base64 — decoding it as base64 silently yields
zero trade events.
