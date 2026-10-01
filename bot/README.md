# bot — the off-chain trading bot (Phase 2 in progress: steps 1b + 2 + 3 done, see BUILD_LOG.md)

Built in Phase 2 in shadow mode, enabled in Phase 4. Rust, tokio, one pinned hot thread.

Stages (from `../docs/ARCHITECTURE.md` §2–§8): ingest (pre-confirmation, LaserStream,
backfill — Helius-only since decision 73a; node1 is a relay, not a feed) → two-tier detector → decision engine → landing engine (multicast to relays) → position book
and curve state → exit engine (shared `ExitSpec` code with the scorer) → risk → metrics over a bounded,
lossy channel to a Unix socket.

Every trading number is read from `../research/docs/study_final/results/FINAL_MATH_ENGINE.json`. The
bot never scores wallets; it reads `../scorer/out/follow_list.json`. Compile on the laptop ONLY as `nice -n 10 cargo <cmd> --jobs 1`, one cargo at a time, with
`program/svm-tests/memguard.sh 250` running (bot/SPEC.md §12); it runs on the Frankfurt box only.

Step 1b (2026-09-19): crate, `config`, `clock`, `wire`, `templates`, `classify`, `landing`; the golden
vectors of `program/svm-tests/results/template_vectors.json` rebuild byte-equal (`tests/templates_golden.rs`).
Config: copy `config.example.json` to `config.json` and set `keys.shadow_seed` (64 hex, per install, never
fund the shadow key); `hft-bot check-config <file>` validates it.

Step 2 (2026-09-19): `frame`, `envelope` (wincode legacy / v0 / v1), `streams/{ws,wsframe,recorder,replay,rpc}`,
`detector` (tier 1 + tier 2 per terminal + the tier-2 cross-check + mint-extension inputs), `list`, `ingest`, and the
`record` / `replay` subcommands:

```bash
bot/scripts/record10.sh 600                     # live WS recording → bot/out/rec10_<stamp>/ (≈48k credits per 10 min today)
hft-bot replay --pace fast --out DIR FILES…     # the same pipeline from .hftf(.gz) files; --pace slot reproduces the timing
```
The trigger logs of a fast and a slot replay are byte-identical (SPEC §10.9); every clock a decision reads comes from the
records.  Findings of the first recording are in BUILD_LOG.md (Axiom's renumbered hop ids, Padre's `Route` form).

Step 3 (2026-09-19): `engine_json`, `decide`, `book`, `exit_loop`, `metrics`, `runtime` and `hft-bot run` — the
whole shadow pipeline.

```bash
bot/scripts/shadow1h.sh 3600                    # the 1-hour shadow run → bot/out/shadow1h_<stamp>/ (~24k credits/h, pump-only)
bot/scripts/replay_diff.sh bot/out/shadow1h_<stamp>   # SPEC §11 replay-clean: decisions + intents must be IDENTICAL
hft-bot run --duration-s N --out DIR            # the same thing by hand (0 = until SIGINT/SIGTERM)
```

What the run does, per trigger: decide (SPEC §5's ten steps, every threshold from the engine JSON), build and **sign**
the SPEC_CORE templates, hand them to `ShadowSender` — which records and opens no socket — open the paper position at
the trigger's own slot, and run the layered exit evaluator at every slot boundary.  It writes `decisions_<stamp>.jsonl`,
`intents_<stamp>.jsonl` (signed bytes, index map, expected fill), `book.json`, `nonces.json`, `book_journal.jsonl` (the
intents sent since the last checkpoint, SPEC §7.6), `meter.json`, `config_effective.json` (key and seed redacted), the frames,
and a `metrics` Unix socket at `<out_dir>/hft-bot.sock`.
`<out_dir>/KILL` stops new intents, `<out_dir>/HALT` also stops the sells.

Two facts worth knowing before reading the numbers: **the decision path makes no per-trigger RPC** — the curve-state
cache is built from the feed's own `CreateEvent` / `TradeEvent` / `CompleteEvent`, and a coin whose creation was not
seen is `AgeUnknown` and is never bought (decision 47; four credits at start-up cover `Global`, the rent sysvar,
`FeeConfig` and the shadow key's balance) — and **every intent is `provisional`**, because the 14 engine keys of
SPEC §5.7 are absent from `FINAL_MATH_ENGINE.json`: the shadow run is the measurement that fills them, and a
real-SOL BUY is refused until they are there.
