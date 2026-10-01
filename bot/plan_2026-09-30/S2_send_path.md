# S2 — step 3A, the send path: change list for the implementer (survey of 2026-09-30, read-only)

Scope: `docs/NEXT_SESSION.md` step 3A only — warm connections, one-shot dispatch, four to six paths per intent under one
nonce, Sender region per slot. Line numbers are today's. Tags: [measured] = read in the tree; [design] = proposed here;
[pending] = unknown until step 2 measures it. Nothing here spends SOL; every fee value comes from the engine JSON.

## 0. What the send path does today (the answers the plan asked for)

- **One copy per engine relay, all identical but the tip account.** `landing.rs:383-408` `relay_targets` maps
  `landing.relays` (3 names, engine JSON line 3104) to one `RelayTarget` each; `build.rs:128` sets ONE `Budget { cu_limit,
  priority_fee_lamports: plan.keys.priority_fee.0 }` and `build.rs:132-172` builds every copy with it, only `tip` differing.
  `check_copy` (`landing.rs:568-615`) enforces exactly that: `if *role == Role::Tip { continue; }` — any other role's data
  (so `Role::CuPrice`) must equal the intent's record or the batch is `DataMismatch`. Fee diversity is refused by design today.
- **Two hand-offs and a serial lane.** `relay.rs:249-272` `send` does `lane.tx.try_send(job)` into a std `sync_channel(64)`;
  `relay.rs:358-368` a std thread `relay-<name>-q` re-forwards every job into a tokio `mpsc`; `relay.rs:369-425` the worker
  is one `while let Some(job) = arx.recv().await` loop that awaits `h.send(&job.bytes).await` — **yes, a lane sends one
  copy at a time and waits for the relay's reply (4–42 ms in the trial) before the next.** Two copies on one lane serialize.
- **HTTP lanes go cold.** `relay.rs:448-453`: `reqwest::Client::builder().pool_idle_timeout(Duration::from_secs(90))
  .tcp_nodelay(true).timeout(5 s)`; no warm-up at start, no `/ping`, no TCP keepalive. The first send after >90 s idle pays
  a TCP (+TLS for Jito) handshake; Sender's own rule is a ping after 5 s idle (VENDOR_FACTS 4.7).
- **node1 QUIC connects lazily, sleeps in the loop, never retries.** `relay.rs:585-589` starts with `conn: None`;
  `relay.rs:643-651` connects inside the first `send`, and on a failed connect `tokio::time::sleep(b).await` (1→30 s)
  **inside the worker**; `relay.rs:673-677` a send error sets `self.conn = None` and returns — the copy is lost and the
  NEXT send reconnects. That is the "every other node1 copy lost" pattern of the trial. No `keep_alive_interval` is set.
- **Stamps.** `CopyRecord.sent_mono_ns` is filled with `t.recv_mono_ns` (`build.rs:218`, the trigger's receive time, and
  `0` for sells at `build.rs:637`), not the send time. `RelayOutcome.sent_unix_ns` is taken at queue time
  (`relay.rs:254`); nothing stamps the moment the bytes hit the socket. `latency_ms` mixes queue wait and round trip.
- **Wiring.** `main.rs:290-321` builds one `LaneCfg` per engine relay from `config.relays[name]` (`endpoint`, `protocol`,
  `rate_limit_tps`, `cert_pin_sha256`; `RelayCfg` at `config.rs:388-419` is `deny_unknown_fields`) plus the service lane;
  `skip_preflight: name.starts_with("helius_sender")` (line 306). The tokio runtime has 2 worker threads (`main.rs:514`),
  shared with LaserStream. The buy template's roles are AdvanceNonce, CuLimit, CuPrice, Guard, CreateSeed
  (create_account_with_seed), Init3 (initialize_account3), Buy, Tip (`templates/buy.rs:243-275`).

## 1. Change list

### C1 — warm HTTP lanes (Sender regions, Jito) — `relay.rs:434-488`
After: (a) `HttpLane::new` sets `.pool_idle_timeout(None)`, `.tcp_keepalive(Duration::from_secs(15))`, keeps `tcp_nodelay`
and the 5 s timeout; (b) `LaneCfg` gains `ping_url: Option<String>` (Sender lanes: the endpoint with `/fast` → `/ping`,
VENDOR_FACTS 4.7; Jito: none — a Jito keepalive would spend its 1 req/s budget, TCP keepalive is the warm-up there) and
`warm_after: Duration` (5 s); (c) the worker loop becomes `tokio::select!` over the job receiver and
`sleep_until(last_send + warm_after)` → a `GET ping_url` that is counted, timed and logged as a `RelayOutcome` with
`kind: "ping"`; (d) at spawn every lane fires one ping (or, for Jito, one `getTipAccounts` call) so the first real send finds
an open socket. New `LaneStats`: `pings`, `ping_failures`, `ping_latency_us_sum`.
Tests (`relay/tests.rs`): `sender_lane_pings_after_idle` (a local `hyper` stub counts `GET /ping`; with `warm_after = 50 ms`
and no jobs for 200 ms the stub saw ≥ 3 pings and no `POST`); `ping_never_delays_a_job` (a job queued while a ping is in
flight is sent within 5 ms); `jito_lane_has_no_ping_url` (a lane whose relay is not a Sender variant gets `ping_url: None`).

### C2 — node1 QUIC: connect at start, keep alive, reconnect-and-retry inside the send — `relay.rs:584-680`
After: (a) `client_config` sets `TransportConfig { keep_alive_interval: Some(2 s), max_idle_timeout: 30 s }`; (b) the worker
connects at spawn (and logs `reconnects` = 1 on success); (c) on a send error the lane drops the connection, reconnects once
**immediately** (no sleep) and re-sends the same bytes once — bounded by one retry and a 200 ms deadline for the whole
attempt, after which the copy is `transport` and refused; (d) the backoff sleep moves out of the job loop into a
background reconnect task so a dead node1 never stalls the lane's queue. New stat: `retries`.
Tests: `quic_send_retries_once_on_a_closed_connection` (a local `quinn` echo server that closes after the auth stream; the
send reports `accepted` on the retry and `retries == 1`, `reconnects == 2`); `quic_connect_failure_never_sleeps_in_the_loop`
(unreachable endpoint: two jobs are both refused within 300 ms total).
Risk: quota — node1's default is 2 TPS (config `rate_limit_tps: 2`); a retry consumes a token; the raised quota is the
user's ask to node1 (plan 3A) and is a config value, not code.

### C3 — dispatch every copy at once — `relay.rs:166-272, 350-368`, `landing.rs:617-657`
After: (a) delete the `relay-<name>-q` forwarder thread and the std `sync_channel`; the lane holds a `tokio::sync::mpsc`
`Sender` and the hot path calls its `try_send` directly (non-blocking, callable from a non-async thread: one hand-off);
(b) the worker no longer awaits the transport in its loop — each job becomes `tokio::spawn(send_one(job))` with the
transport shared (`reqwest::Client` is `Clone` and pooled; `quinn::Connection` is `Clone`, one `open_bi` per copy), so two
copies on one lane are in flight together; the rate bucket is taken synchronously before the spawn as today; (c) `send_copies`
keeps its per-copy `sender.send` calls (microseconds apart once (a) is in), but orders the copies fastest-first: QUIC, Sender
region, Sender SWQoS, Jito bundle, plain; (d) stamps: `RelayOutcome` gains `queued_unix_ns` (today's `sent_unix_ns` meaning),
`wire_unix_ns` (taken immediately before the `POST` / `write_all`), `reply_unix_ns`; `latency_ms` is replaced by
`queue_wait_us` and `rtt_us`; `CopyRecord.sent_mono_ns` becomes the real monotonic stamp taken in `send_copies` (add a
`trigger_recv_mono_ns` field so the trigger→send age is still on the record). This is step 2 item 1 and it is free here.
Tests: `send_is_non_blocking_and_names_its_failures` (exists, `relay.rs:724`; keep, retarget to the tokio queue);
`two_copies_on_one_lane_overlap` (stub relay that answers after 100 ms; two jobs' `wire_unix_ns` differ by < 5 ms and
both replies arrive within 130 ms); `outcome_stamps_are_ordered` (`queued ≤ wire ≤ reply` on every line);
`send_copies_stamps_the_send_not_the_trigger` (`sent_mono_ns > trigger_recv_mono_ns`).
Risk — hot path: `bytes.to_vec()` per copy stays (one ~1.2 KB allocation per copy, six per intent); `tokio::spawn` per job
runs on the worker side, not the hot thread. The 2-thread runtime is shared with LaserStream: give the relay its own
`current_thread` runtime on a dedicated thread (`LiveSender::spawn` already takes a `Handle`; pass a separate one).

### C4 — four to six paths per intent, one nonce, fee diversity from the engine — `landing.rs:353-408, 568-657`, `build.rs:128-172`, `engine_json.rs:203-228, 399-430`, `config.rs:388-419`, `main.rs:290-321`
Today `Tips::for_copy` (`landing.rs:362-372`) and one `Budget` give every copy the same tip and priority; `check_copy`
refuses a differing `CuPrice`. After — the **path** is the unit, not the relay:
- Engine JSON, new block `landing.burst` (read by `engine_json.rs` next to `tips_lamports`; absent → today's behaviour, so
  the current engine file still loads; `keys_missing` gains `landing.burst` when `mode.shadow = false` and the block is
  absent). Shape, all lamports, all per SOL of position size with floors so the rule scales from 0.01 to 3 SOL:
  ```
  "burst": { "buy": [
    {"path":"sender_max_leader","relay":"helius_sender","variant":"sender_max","region":"leader",
     "tip_per_sol":…, "tip_floor":1000000, "priority_per_sol":…, "priority_floor":10000},
    {"path":"sender_swqos","relay":"helius_sender","variant":"sender_swqos","region":"fra",
     "tip_per_sol":0, "tip_floor":5000, "priority_per_sol":…, "priority_floor":10000},
    {"path":"node1_quic","relay":"node1","variant":"quic","region":"fra", "tip_floor":1000000, …},
    {"path":"jito_bundle","relay":"jito","variant":"bundle","region":"fra", "tip_per_sol":…, "priority_floor":0},
    {"path":"sender_max_fra","relay":"helius_sender","variant":"sender_max","region":"fra", …},
    {"path":"plain_tipless","relay":"helius_rpc","variant":"plain","region":"fra","tip_floor":0, "priority_per_sol":…}
   ],
   "contention_multiplier": {"0":1.0, "1":…, "2-3":…, "4+":…}, "max_bid_per_sol": 10000000,
   "derivation": "…" }
  ```
  `tip = max(tip_floor, tip_per_sol × size_sol)`, same for priority; `contention_multiplier` scales the priority of every
  path by the scorer's expected-rival hint (the `bot_hints` first-rival gap → the row); the start-up check refuses a path
  whose tip is under `relays.<relay>.min_tip_lamports` or whose priority is under 5,000 on a Sender variant (4.6), and refuses
  a table whose largest single-path `tip + priority` per SOL exceeds `max_bid_per_sol` (the PLACEMENT_LEVERS §5 row 10 bar:
  about 0.01 SOL per 1 SOL fill). Only one copy can land (one nonce), so the risk is the max over paths, not the sum;
  a losing Sender / node1 / plain copy is never included and pays nothing; a losing bundle is dropped by Jito.
- **Derivation to write into `"derivation"`** (from `RESULT_target_copies.md` lines 1-80, all [measured] on his fills):
  his landed copy by relay — node1 178 fills, cu_price p50 43.96M µlam/CU, tip 1.1M; "none" (tipless) 165, cu_price p50
  564M; jito 114, cu_price 0, tip p50 103M; helius_sender 78, cu_price p50 0 (p90 9.3M), tip p50 31.24M — and by contention
  (0 / 1 / 2–3 / 4+ others): landed cu_price p50 1.30M / 10.38M / 21.92M / 47.36M with the tip flat at 1.1M, so the ladder is
  a priority multiplier of about 1 / 8 / 17 / 36 on the base row, never a tip change. Per-SOL values must be computed by a
  script that joins each fill's tip and cu_price × CU limit with that fill's own SOL size and reports the median ratio, n
  and SE per relay [pending]; **do not** divide these medians by his 2.74 SOL mean size — that number is a mean over a
  different set. His Sender copies show cu_price 0, which Sender no longer accepts (4.6): the floor wins there.
- Code: `RelayTarget` gains `path: String`, `region: Option<String>`, `priority_fee_lamports: u64`, `lane: u16` (resolved
  once at start, so the hot path indexes `LiveSender.lanes: Vec<Lane>` and never formats a key); `relay_targets` takes the
  burst table, the size and the contention row instead of `Tips` (sells keep `Tips` and one copy per relay: a sell is on the
  blockhash lane where every copy could land, so a sell burst is out of scope); `build.rs:128-172` builds one `Budget` per
  target; `check_copy` skips `Role::CuPrice` like `Role::Tip` and then checks the copy's cu_price ix equals
  `ceil(target.priority × 1e6 / cu_limit)` the way it checks the tip (`landing.rs:593-607`); `CopyRecord` and
  `ShadowSendRecord` gain `path`, `region`, `priority_fee_lamports` with `#[serde(default)]`.
- Jito as a bundle: `HttpLane` gets `variant`; `bundle` posts to `relays.jito.bundle_endpoint`
  (`https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/bundles`) `sendBundle`, `params: [[tx_b64], {"encoding":"base64"}]`;
  the tip transfer already inside our buy (Role::Tip, to a Jito tip account) is the bundle's tip; `accepted` = a `result`
  (the bundle id, logged in `error`-free `note`); the 1 req/s bucket stays. `sender_swqos` appends `?swqos_only=true`.
- The `plain_tipless` path (his 23% "none" wins) needs a buy template variant **without** `Role::Tip` → the `IndexMap`
  differs → `MapMismatch` today. Make it the sixth, optional path behind a feature check: `check_copy` accepts a map that
  differs from the intent's only by the absent Tip role. Ships after the other five are green.
- `RelayCfg` (deny_unknown_fields) gains `regions: BTreeMap<String, String>` (region → endpoint, Sender only),
  `bundle_endpoint: Option<String>`, `ping_path: Option<String>`; config relay names become `helius_sender`, `jito`,
  `node1`, `helius_rpc` and `validate_relays` (`config.rs:758-778`) checks the burst's relays instead of `landing.relays`
  (keep the key for the reader). Lane construction leaves `main.rs` (1,367 lines) for a new `relay/wire.rs`
  `lanes_from_config(cfg, engine) -> Result<Vec<LaneCfg>>`; `skip_preflight` = variant is a Sender or plain lane.
Tests: `relay_targets_one_per_path_with_its_own_fee` (six targets, distinct `(tip, priority)` pairs, floors applied at
0.01 SOL, per-SOL values at 3 SOL); `contention_row_scales_priority_not_tip`; `burst_bid_over_bar_is_refused`;
`copies_share_intent_nonce_and_seed` (exists, `landing_tests.rs:262`; extend to six copies — six distinct signatures, one
nonce value, one seed); `check_copy_accepts_differing_cu_price_matching_its_target` and
`check_copy_refuses_cu_price_not_matching_its_target`; `bundle_lane_posts_send_bundle_shape` (stub asserts the JSON-RPC
body); `swqos_lane_url_carries_query`; `engine_without_burst_loads_and_marks_key_missing_for_live`;
`old_intent_lines_without_path_still_parse` (an `intents_*.jsonl` line from the trial deserializes).

### C5 — the Sender region per slot from a leader→region map — new `bot/src/leader_map.rs` (< 200 lines), new `deploy/scripts/leader_map.py` + `deploy/systemd/hft-leader-map.{service,timer}`
Simplest correct form [design]: an **external script** on the box, run by a systemd timer every 10 minutes and at boot,
that (1) calls `getEpochInfo`, `getLeaderSchedule` for the current epoch and, once it exists, the next (one call each,
identity → slot indices, VENDOR_FACTS 6.1), (2) calls `getClusterNodes` once for identity → `tpu` IP (6.3), (3) geolocates
each new IP through a local city database (the source is the user's choice — a GeoLite2 mmdb or a lookup API; [pending])
into a daily cache `deploy/leader_regions_cache.json` `{ip: {lat, lon, source, checked_unix}}`, (4) picks the nearest of the
seven Sender cities (slc, ewr, lon, fra, ams, sg, tyo) by great-circle distance, `?` when unknown, and (5) writes
atomically `<out_dir>/leader_map.json`: `{"generated_unix", "epochs": [{"epoch", "first_slot", "slots": 432000,
"regions": "<one ASCII letter per slot>"}, {…next}]}` (~430 KB per epoch) plus `leader_map_debug.csv` (slot-in-epoch
ranges, identity, ip, region) for step 2's analysis. Cost: about 4 credits a run. Bot side: `LeaderMap::load(path)` parses
the string into `Vec<u8>` per epoch; the ops thread re-reads it when the file's mtime changes and swaps an
`Arc<LeaderMap>` behind an `RwLock` (one uncontended read per intent, no allocation); the hot path calls
`map.region_for(t.key.slot + landing.leader_slot_offset)` (config, default 1 as the plan says; leaders hold four slots, so
the choice differs from slot T only at a rotation boundary — step 2 decides the offset) and `relay_targets` resolves the
`region: "leader"` paths to that region's lane, falling back to `fra` when the map is missing, stale (the slot is outside
both epochs) or `?`; the fallback is counted (`region_unknown`, `map_stale`) and the resolved region is on the copy record.
Whether Sender already routes by leader is 4.12/6.5 [unknown]: the fixed-region path `sender_max_fra` stays in the burst so
step 2 and the live run compare the two inside one intent.
Tests: `leader_map_parses_two_epochs_and_indexes_by_slot`; `leader_map_slot_outside_epochs_is_none`;
`relay_targets_resolves_leader_region_and_falls_back_to_fra`; script: `leader_map.py --self-test` on a fixture
(three identities, two IPs, one unknown → `f`, `a`, `?` at the right slot ranges).

## 2. Cross-cutting risks

- **Shadow contract (SPEC §6.6).** `ShadowSender` records one line per copy; the burst makes six lines per buy with the new
  fields; the replay-clean criterion (SPEC §11, `hft-replay-join --diff`) still holds between two runs of the new build, but
  the archived 24 h shadow baseline is no longer byte-identical — record a new baseline in `bot/BUILD_LOG.md` after the
  change, as the file-split step did. Shadow still opens no socket: every new lane type lives in `relay.rs` under `live`.
- **Replay compatibility.** Old `intents_*.jsonl` and `relay_log_*.jsonl` lines lack `path`, `region`,
  `priority_fee_lamports`, `wire_unix_ns`: every new field is `#[serde(default)]`; `landing_report.py` and
  `tail_landing.py` must read `queue_wait_us + rtt_us` where they read `latency_ms`.
- **Hot-path allocation.** New per-copy work on the decision thread: one `Budget` (Copy), one `String` clone each for
  `path` and `region` (as `relay` is cloned today), the `to_vec` of the wire bytes. No `format!`, no map lookup by string:
  the lane index is resolved when the burst is loaded. The leader-map read is one `RwLock` read.
- **The ~900-line rule** (`bot/BUILD_LOG.md:67, 398`: every file under `bot/src` ≤ 900 lines after a split). `relay.rs` is
  768 and grows by ping, bundle, retry and stamps: split first into `relay/mod.rs` (LiveSender, lanes, log), `relay/http.rs`,
  `relay/quic.rs` (with the pin code), `relay/wire.rs`, `relay/tests.rs`. `landing.rs` 657 and `build.rs` 726 absorb their
  parts. `config.rs` (1,047), `main.rs` (1,367), `engine_json.rs` (759) are at or over the rule already: add the new
  `RelayCfg` fields but no new logic to `config.rs`; the burst parser goes in `engine_json.rs` only if it stays ≤ 900,
  else `engine_json/burst.rs`.
- **Rate limits.** Sender 50 TPS (all variants and regions share it), Jito 1 req/s per IP (a second intent inside a
  second loses its bundle, as today), node1 2 TPS until raised: the bucket per lane stays and is the reason the burst
  never queues a copy. Re-read every minimum before a run that spends SOL (CLAUDE.md §3.5).
- **Money rules stay in the engine.** No tip, priority, multiplier or bar in code; the config carries endpoints, regions,
  minimums and the map path only. A live run with `landing.burst` absent is refused like any missing key.
- **Out of scope here, noted for 3B:** every buy is built legacy with `loaded_accounts_data_size_limit: None`
  (`build.rs:157`); the CU limit is the engine's 140,000.

## 3. Order of work

C3 (queue + stamps) → C1 → C2 → C4 without the tipless path → C5 → C4's tipless path. Each step: unit tests green
(`cargo test --features laserstream --lib`, on the box), a one-hour shadow run whose `intents_*` show six copies with
distinct signatures and one nonce, then the stale-nonce probe of PLACEMENT_LEVERS §6 step 1 for C1/C2 (no SOL).
