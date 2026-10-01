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
| `../extract_terminal_frames.py` | the reusable extractor: one streaming pass over an `.hftf.gz` recording → a small JSONL per terminal, with the wire parsed and ALT keys resolved from `meta.loadedAddresses` | `bot/out/padre_frames.jsonl`, DECISIONS 45/46 |

**They are re-run when a terminal changes its layout** (the discard counter per terminal is the alarm) and to
re-verify a decision before it moves money. They are analysis tools, not part of the bot: nothing here runs in
production, and the bot never imports them.

**Machine rule they all obey** (`program/svm-tests/memguard_procs.sh` enforces it by killing anything over 900 MB):
stream the recording, never load it whole. One trap they encode: an inner instruction's `data` is **base58** in the
JSON-RPC's `json` encoding even when the transaction was requested as base64 — decoding it as base64 silently yields
zero trade events.
