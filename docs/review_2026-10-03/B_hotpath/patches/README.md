# Review B patches (unified diffs against the 2026-10-03 tree; none applied)

- P1_P2_ingest_order.diff — (P1) the recorder push after `handle`, by move (no clone, no recorder wake before the
  decision); (P2) a deciding copy's trigger row is emitted after `on_trigger`.
  CAVEAT for P1: `handle` -> `maybe_status` -> `maybe_sweep` records shadow orphan-sweep records itself
  (ingest/status.rs:52-56). With P1 those land in the recorder BEFORE the record whose handling produced them. Either
  move `self.maybe_status(rec.recv_unix_ns)` out of `handle` into `run` after the push (and into `feed`), or accept the
  order change; run `cargo test --test replay` (replay_fast_equals_paced) and a §11 replay diff of a smoke run after.
- P3_laser_stamp_first.diff — the LaserStream record is stamped before the ~10 KB `encode_to_vec`.
- P4_in_box_us_hist.diff — `RuntimeCounters.in_box_us_hist`: receive -> hand-off in 50 us buckets per batch (b1/b2),
  shadow and live; not on any line (replay-clean). Also owed (not in the diff): drain or stop filling
  `landing::ShadowSender.records` (never drained outside tests: an unbounded Vec in shadow).

Not written as diffs (larger, need the harness numbers first):
- P5 stream the first batch: journal the intent (id, seed, nonce, `Built`) ONCE before signing; then sign copy k and hand
  it off at once (`send_copies` per copy), appending copy signatures to the book record as they are made (journal the
  full list after the batch). The first copy (node1_quic, table index 0) leaves after ONE signature instead of seven.
  Needs SPEC §7.6's "every copy's signature before the first copy leaves" relaxed — today it is not delivered anyway
  (the journal line is a queue push; the fsync is later, on the writer thread).
- P6 sign off the pinned core: the second batch (28 copies) handed as (Arc<BuyCopyBuilder>, fees) to 2-4 signer threads
  (or to each lane task) — the pinned thread returns to the feeds ~0.6-1.1 ms earlier per BUY and the last copy leaves
  ~2-4x sooner.
- P7 compile once per intent: build the legacy message bytes once with the tip key placed LAST among writable
  non-signers (any order inside a category is valid), then per copy memcpy + patch three fields (tip key, tip lamports,
  CU price) + sign; drops the per-copy compile, the second message serialisation, the wincode pass and ~20 allocations.
- P8 book history out of the hot structures: closed positions moved to a separate history Vec not scanned by
  `on_trigger` (runtime/mod.rs:983-1004), `on_curve_account` (runtime/live.rs:321-327), the boundary
  (runtime/boundary.rs:145-151); book.json carries open positions + in-flight intents only (the logs are the evidence,
  runtime/mod.rs:1208-1211); the 10 s checkpoint then serialises KB, not MB.
- P9 periodic work: the drift hour roll deferred until after the record's decision, kit serialisation + write on the
  writer thread (`Job::File`); the list record built BEFORE `armed` is raised (only the stamp inside the window), and the
  list text parsed on the reloader thread (hand the parsed Arc beside the record).
