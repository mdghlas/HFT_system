# B. Hot path review notes (2026-10-03)

## Declared hypotheses (before deep reading)
H1. Work that does not feed the decision runs BEFORE it on every trigger: the Record clone + recorder push
    (`ingest/mod.rs` run loop) and the trigger row's JSON + writer push (`detect_and_log` emits before `on_trigger`).
H2. The live config's LaserStream backbone carries every pump/PumpSwap transaction plus every bonding-curve account
    update (live `curves` filter); each is prost-decoded and handled on the one hot thread, so a trigger can queue
    behind backbone records (head-of-line), and nothing measures that queue wait.
H3. The first batch (7) is not "first" in cost: before its hand-off come per-copy base58 sigs, the journal JSON and a
    writer push; the second batch (28 copies) occupies the hot thread ~1 ms per BUY.
H4. Periodic work on the hot thread (book checkpoint every 10 s serialising the whole book incl. a never-pruned
    seeds_used set; status lines; orphan sweep) lands in front of triggers.
H5. The merge loop (spin then yield) and its fairness: a frame's queue wait is unbounded while the thread works.
H6. The drift/decode-kit bookkeeping and ALT truth check run before the decision on every listed-signer frame.
H7. On the LaserStream-only live config the slot-boundary work (exit loop, sweep) runs BEFORE the trigger that opens
    a slot.
H8. The in-box measurement the go/no-go uses (trigger_recv_mono_ns -> sent_mono_ns) is not where the brief/docs
    say it is, and does not cover the queue wait before the record is dequeued.

## H8 checked — HELD (measurement gap)
- Shadow: `Runtime::active_sender` -> `self.sender` = `landing::ShadowSender` (runtime/mod.rs:380-385). Its records
  (with `mono_ns` = sent stamp) go into `Mutex<Vec>` (landing.rs:108-129) and `ShadowSender::drain` is called by no
  non-test code (grep `.drain()` / `sender.` -> only runtime/mod.rs:383). So a shadow run writes NO per-copy send stamp:
  intents_*.jsonl CopyLine has no mono fields (checked out_tiers_smoke/run_*/intents_*.jsonl: copies carry relay, sig,
  tip, path, region, priority only). The only in-box figure in shadow is `trigger_age_ms_hist` (integer ms buckets,
  build.rs:270-271, 873+) -> sub-ms invisible. The Vec also grows without bound in shadow (35 records/intent).
- LaserStream source stamps AFTER `update.encode_to_vec()` (streams/laser.rs:367-368): the re-encode of a ~10 KB
  update is outside trigger_recv -> sent.

## The path, frame dequeued -> last copy handed off (live config: LaserStream is the only feed)
1. streams/merge.rs:322-352 MergedLive::next: fill() = try_recv on each source (merge.rs:258-275), min recv_mono_ns.
2. ingest/mod.rs:274-277 Pipeline::run: `self.record(rec.clone())` -> recorder sync_channel try_send (streams/recorder.rs:139-150)
   BEFORE handle: ~10 KB malloc+memcpy, a futex wake when the recorder thread sleeps.
3. ingest/mod.rs:327-335 handle: counters (BTreeMap entry), clock.tick.
4. ingest/mod.rs:770-781 on_laser: laser::decode_record = full prost decode of the SubscribeUpdate (the source thread
   already decoded it once and re-encoded it, streams/laser.rs:367) -> every Vec/String of meta/logs allocated.
5. ingest/mod.rs:838-845 clock.observe; on a new slot: rt.on_slot_boundary (runtime/boundary.rs:119-151: positions scan,
   paper, late defaults, exit loop) + sweep_unconfirmed — BEFORE this record's detect.
6. ingest/mod.rs:852-858 tx_view, pump_events, signature_b58 (bs58, every tx, listed or not), truth (2 Vec).
7. ingest/mod.rs:908 list.snapshot() (RwLock read + Arc clone); :909 detector.detect -> NotListed exits early (detector/mod.rs:277-284).
8. Listed: ingest/mod.rs:954-955 sig String clone, `hour` = stamp_utc() String + to_string; :957-971 terminal label String;
   :976 ALT compare_truth (cheap, one String key); :985 drift.note_decoded (String keys; on an HOUR ROLL: close_hour ->
   write_kit = serde_json pretty of up to 50 samples + trim loop + create_dir_all + fs::write, drift.rs:287-298, 416-461);
   :987-1031 counters bumps with String keys, cross_check; :1037 list.get_role; :1062 TriggerLine build;
   :1099 self.emit = serde_json::to_string + writer try_send (wake) — BEFORE the decision.
9. runtime/mod.rs:958 cache.get().cloned(); :983-1004 two O(n) scans of book.positions (up to 2,000 closed kept,
   BOOK_HISTORY) + live.sent scans; :1017 decide (cheap).
10. runtime/build.rs: :52 landing.allocate (nonce lease: pool of 4, no wait); :93 price; :156-165 burst_targets
   (35 RelayTargets, 3 Strings each, burst.rs:511-588); :171-175 CoinAddrs; :209-215 fees Vec; :221 BuyCopyBuilder::new;
   :233 build(first 7): per copy prefix.clone (~15 allocs), Legacy compile (BTreeMap), sign (ed25519 over ~1.1 KB),
   message serialised again (templates/mod.rs:363) + wincode (:364) + sha256 (:375) + accounts/data clones (:378-379);
   :248-252 landing.intent + commit + use_seed; :261 copy_sigs = 7 x bs58; :266 live_clock stamp;
   :280-291 book.intents.push; :294 journal_intent = JournalLine clone + serde_json + writer try_send (wake);
   :299-300 stamp + send_copies (landing.rs:765-819: check_copy x7, dup-sig scan, CopyRecord with 3 String clones,
   LiveSender::send = lanes HashMap<String> get + bytes.to_vec + tokio mpsc try_send -> task wake, relay/mod.rs:527-555)
   == FIRST HAND-OFF ==
   :318-334 second batch: 28 more copies signed on the SAME pinned thread, copy_sigs extend (28 bs58), journal again
   (35 sigs), send_copies (28 hand-offs) == LAST HAND-OFF ==
11. After: intent line JSON (build.rs:347), v1 record build every 50th intent (a 36th signature, :352-385), live.sent
   push, decision row JSON (runtime/mod.rs:1134), paper.open_trigger, metrics push (format!/to_string), trigger row.
12. ingest/mod.rs:362 maybe_status AFTER every record: checkpoint every 10 s (runtime/mod.rs:1216-1268: book.to_file
   deep clone + serde_json::to_vec_pretty of the whole book), orphan sweep, slot-leader / fee asks, status line.

## H1 — HELD (small, cheap fix). Recorder clone+wake and the trigger row JSON+wake both run before the decision.
## H2 — HELD as a code path (double decode, decode before the listed check); magnitude PENDING.
   Queue simulation on recorded WS frames (scan_frames.py, rec10 341 rec/s pump+PAMM): at 30 us/record queue wait
   p50 0, p90 0.9 us, p99 49 us, max 384 us; at 60 us/record p90 44 us, p99 216 us, max 1.17 ms.
## H3 — HELD. First batch = 7 signatures before ANY copy leaves; 28 more on the hot thread after.
   ed25519 proxy: OpenSSL Ed25519 sign of 1,097 B on this laptop (i3-1305U, python) = 33.7 us/sign.
## H4 — HELD. Checkpoint every 10 s serialises the whole book on the hot thread; out/book.json (24 h shadow) = 4.69 MB,
   2,000 positions (1,813 B each) + 2,000 intents; Python json.dumps(indent=2) of it = 74 ms (Rust serde: [pending]).
   Live intents add 35 base58 sigs each (~3.3 KB). seeds_used never pruned (4,134 after the shadow day).
## H5 — DID NOT HOLD. Spin 200 us then yield_now per round (no sleep on the pinned path); FIFO by recv_mono_ns across
   feeds = fair. Only stall: the injector `armed` window (list reload: list_record_of serialises the ~2 MB list inside it,
   ingest/lines.rs:22-25, main.rs:1453) during which NO head is emitted (merge.rs:335-344).
## H6 — PARTLY. ALT truth check cheap (alt.rs:395-421). Drift hour roll writes decode kits synchronously on the hot
   thread before the decision of the first listed frame of the hour: shadow_ext wrote 21 kits over ~19 h, 168-333 KB each
   (measured file sizes); with LaserStream the sample's wire_b64 is the whole proto record.
## H7 — DID NOT HOLD materially (one positions scan per slot; a due sell is built before a buy trigger in the same
   record, but max_open_positions = 1 vetoes that buy anyway).
## H8 — HELD (see above).

## Extra, off-surface (cross_surface lines)
- list.rs:203-214 vs 343-353: `ListSnapshot::load` fills `side_sol_lamports` from registry.csv, `parse` (used by
  `reload_from_text`, i.e. every injected list reload and every replay) leaves it empty -> under guard_rule per_lead the
  side-wallet reference is 0 after the first reload (15 min) and always 0 in replay. `tight` (live config) unaffected.
- config.burst.json: preconf and shreds off -> LaserStream processed is the only trigger feed of the live config.
- writer.rs: the journal "before the send" is a queue push; the fsync runs later on the writer thread (F).
