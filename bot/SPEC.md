# bot/SPEC.md — the binding specification of the Phase-2 shadow bot

Written 2026-09-19 from `bot/PHASE2_PLAN.md`, the eight sheets in `bot/facts/`, `program/SPEC_CORE.md` §6–§8 and
`docs/PROGRAM_AND_BOT_DESIGN.md` §14. Every claim carries a tag: **[measured]** from code or data in this tree, **[doc]** from a
document in this tree, **[helius]** from Helius docs fetched 2026-09-19 (as cited by the sheet), **[design]** a decision made here
with its reason, **[open]** not established — deferred to shadow measurement (§13). Paths are relative to
`/home/mdghlas/HFT_system/`. Where this file and a fact sheet disagree, the sheet's primary source wins and this file is corrected.

The user's seven directives bind every section: (1) the simplest design that is correct for real SOL 24/7, every module justified;
(2) shadow sends nothing; (3) every rule that moves money comes from `FINAL_MATH_ENGINE.json`, fail-closed; (4) the detector
discards what it cannot decode (`docs/DECISIONS.md:201-208`); (5) the exit engine is layered per design §14 with the paper arms
paired on every paper position; (6) the program interface is `SPEC_CORE` §7, built exactly; (7) the list is the scorer's, ≤ 500,
and the bot never scores.

## 0. Scope, non-goals, the shadow contract

**Scope.** One Rust crate `hft-bot` (lib + bin) that: ingests the Enhanced WebSocket now and `preconfSubscribe` / LaserStream when
the plan allows (`docs/DECISIONS.md:183-185` [doc]); records every raw frame and replays it; decodes legacy / v0 / v1 envelopes;
detects triggers in two tiers; decides from the follow list × the engine JSON; builds and signs the six SPEC_CORE templates with a
throw-away key; runs the position book, exit loop, nonce close-out and orphan sweep on paper; runs the paired paper exit arms;
emits metrics on a lossy channel. It sends nothing (`docs/archive/BUILD_PLAN.md:21-22` [doc]).

**Non-goals (Phase 2)** [doc: `bot/PHASE2_PLAN.md:44-46`]: deploy, the landing test, the TUI, Meteora / Raydium / USDC breadth,
Jupiter / GMGNreQc / unlabelled-router decoding, chunked exits as acting rules, node1. Also not in this crate: the LiteSVM sync test
(it stays in `program/svm-tests`, `bot/facts/crate_deps.md:14-17` [doc]) and the scorer changes (`bot/facts/scorer_changes.md`).

**The shadow contract** [design, from `bot/facts/runtime_and_safety.md:18-37`]:

| shadow MAY | shadow MUST NOT |
|---|---|
| subscribe to the WS trigger feed, `preconfSubscribe`, LaserStream, JSON-RPC reads — **only** the variants of the closed `enum RpcMethod { GetAccountInfo, GetMultipleAccounts, GetSignatureStatuses, GetSignaturesForAddress, GetTransaction, GetTokenAccountsByOwner, GetBalance, GetLatestBlockhash, GetSlotLeaders, GetPriorityFeeEstimate }` (ten reads; no free-form method string exists in `streams/rpc.rs`) | send any transaction: no `sendTransaction`, `simulateTransaction` or `sendBundle` (the RPC client cannot POST anything but an `RpcMethod` variant), no relay socket; the `Sender` impl compiled into the shadow binary only records |
| decode every envelope, run both tiers, decide, build every template, sign with the throw-away key | hold a funded key: `keys.hot_keypair_path` non-empty while `mode.shadow = true` is a fatal config error (exit 2) |
| record frames, decisions, intents; replay them; run the paper book and arms | create on-chain state (nonces, accounts); write under `study_archive/` or `research/` |
| read `HELIUS_API_KEY` from the environment or the one line of `scorer/.env` | log, record or persist the key or any private key bytes |

Enforcement in code: the `live` cargo feature (off by default) is the only thing that compiles a relay client; `Sender` is a trait
with one shadow implementation in the default build; **`mode.shadow = false` in a build without the `live` feature is a fatal config
error (exit 2)**, so the default binary can never load a funded key or sign for one; a unit test asserts the default build contains no
relay hostname string, none of the strings `sendTransaction` / `simulateTransaction` / `sendBundle`, and opens no TCP connection when
an intent is "sent" (§6, §9.5, §10).

## 1. Crate layout

Dependency direction (left never depends on right): `wire → envelope → streams → detector → decide → templates/landing → book/exits → paper → metrics`; `main` wires them.
`config`, `clock`, `list`, `engine_json` are leaves read by many.

| file | responsibility (one line) | justification |
|---|---|---|
| `src/main.rs` | parse config, install the rustls ring provider, open dirs, start-up order §9.6, spawn threads, run | the only place that knows every module |
| `src/lib.rs` | `pub mod` list; `pub const BOT_VERSION`, `BUILD_UNIX` (build script; this directory is not a git repository, so no git hash) | testable library |
| `src/config.rs` | **one JSON config file** (`--config`, `serde_json`, the key set of `runtime_and_safety.md:212-250` transcribed to JSON; `clap` carries only `--config`, `--replay` and `--pace`), `validate()`, `prepare_dirs()`, `load_api_key()` (copied from `scorer/src/config.rs:931-957` [measured]) | one source, one validator; no `toml` crate in the manifest (`crate_deps.md:183-227`) |
| `src/clock.rs` | `SlotClock`: highest slot seen per stream, `now_slot()`, `now_mono_ns()` sourced from frames in replay | every decision reads one clock |
| `src/wire.rs` | constants (pubkeys, discriminators), PDA/ATA/seeded derivations, account layouts (`BondingCurve`, `Pool`, token account, nonce, `Global`, `GlobalConfig`), integer quotes | shared by templates, detector, book |
| `src/envelope.rs` | raw bytes → `TxView` via `wincode::deserialize::<VersionedTransaction>` (legacy / v0 / v1); LaserStream proto → `TxView` | one proven parser (`crate_deps.md:102-104`); the hand parser is Phase 4 |
| `src/frame.rs` | `Record` (the recorder's record), `Source` trait, `StreamId`, control events | one frame type for live and replay |
| `src/streams/ws.rs` | Enhanced WebSocket source (`transactionSubscribe`, v1) and `preconfSubscribe` source (same crate, binary frames) | the two feeds on the current and next plan |
| `src/streams/laser.rs` | LaserStream gRPC source (feature `laserstream`) | the backbone on Professional |
| `src/streams/rpc.rs` | JSON-RPC reads with the credit meter (feature `rpc`, default on) | mint / global / nonce / status reads, backfill |
| `src/streams/recorder.rs` | frame recorder (`.hftf`), decision log, intent log — all off the hot path | replay-clean test needs raw frames |
| `src/streams/replay.rs` | `Source` from `.hftf(.gz)` files, three pacing modes, multi-stream merge | the 24 h replay test |
| `src/detector.rs` | tier 1, tier 2 per terminal, creates, Padre dedup, discard counters | directive (4) |
| `src/list.rs` | `follow_list.json` loader, ≤ 500, indexed by pubkey, reload + snapshot swap | directive (7) |
| `src/engine_json.rs` | `FINAL_MATH_ENGINE.json` loader, complete-key check, `EngineConfig` | directive (3) |
| `src/decide.rs` | trigger × list × engine × curve state → `Decision` | the decision engine |
| `src/templates.rs` | the six builders, `IndexMap`, builder asserts, quotes for `min_tokens_out` / `min_sol_out` | directive (6) |
| `src/landing.rs` | `Sender` trait, `ShadowSender`, `Intent`, nonce pool, copy records | sending disabled by construction |
| `src/classify.rs` | `(Template, Role, code) → BotAction` table from SPEC_CORE §8 | `docs/DECISIONS.md:187-188` item 5 |
| `src/book.rs` | positions, intents, curve-state cache per mint, persistence (`book.json`, `nonces.json`) | system of record |
| `src/exit_loop.rs` | the **one** layered evaluator of design §14 (`ExitSpecPinned` → STAY / SELL) + the sell-loop state machine of `program/SPEC.md:902-962` | one loop per position; every paper arm runs this evaluator |
| `src/paper.rs` | `PaperPosition`, `SlotObs` builder, arm specs (one `ExitSpecPinned` each), replay/live-timed valuation, paired report — **no exit rule of its own** | directive (5); step 4 |
| `src/paper_arms.rs`, `src/paper_own.rs` | (2026-10-04, review batch 9; split out of `paper.rs`, which re-exports them) the reversed target's exits as arm VALUES and the arm families' switches; the window the arm set opens on our own landed buy in a live run (`paper_live_fill`) — no exit rule, nothing sent | §8.3's dated note |
| `src/paper_age_out.rs` | (2026-10-04, review batch 10) the paper copies of lane-W triggers skipped only for the coin's age (`paper_age_out` lines): the acted trigger's position under its own name, with `age_slots` and `skip`. Which triggers: `decide::age_out` (the gates of `decide`, the age passed) — paper only, nothing sent, no decision reads it | §8.3's dated note |
| `src/metrics.rs` | `Event`, bounded ring, Unix-socket writer, status line, credit meter, kill switch atomic | never blocks the hot thread |
| `src/bin/hft-replay-join.rs` | the archive decision-replay tool (§10.4) | exit criterion |

Threads: one **hot** thread (std, optionally pinned) consuming an SPSC ring of `Candidate`s; one **ingest** task per stream (tokio);
side tasks: recorder, list/engine reloader, RPC reader, book checkpoint, metrics writer, kill-switch poller — each supervised like
`scorer/src/supervisor.rs:14-50` [measured]. In shadow the hot thread runs unpinned on the laptop (`ops.hot_core = -1`).

## 2. Types

Field names are binding; four implementers must agree on them. `Pubkey` = `solana_pubkey::Pubkey`; lamports are `u64`; slots `u64`.

```rust
pub enum Lane { W, C }                       pub enum Side { Buy, Sell }         pub enum Venue { Curve, Amm }
pub enum StreamId { Ws, Preconf, Laser, Rpc, Replay }
pub enum Terminal { Direct, Axiom, Padre, PumpMobile, GmgnPump, Router(Pubkey) /* Jupiter, GMGNreQc, DFlow, bloom, OKX, Photon, BBRouter, Mayhem, unlabelled: one variant, counted per program id */ }
pub enum EnvelopeKind { Legacy, V0, V1 }

pub struct TriggerKey { pub lane: Lane, pub mint: Pubkey, pub slot: u64, pub lead: Pubkey, pub lead_txi: u32 } // = the row join key
pub struct Trigger {
    pub key: TriggerKey, pub sig: [u8; 64], pub first_seen: StreamId, pub recv_unix_ns: u64, pub recv_mono_ns: u64,
    pub preconf_status: Option<u8>,           // always 1 under §3.2's request (`failed:false`, `includeBam:false` exclude 0 and 2); None off the preconf feed
    pub envelope: EnvelopeKind, pub terminal: Terminal, pub side: Side, pub venue: Venue, pub ix_index: u8,
    pub size_lamports: u64,                   // buy: SOL in, fee-inclusive; sell: tokens
    pub size_exact: bool,                     // false = declared upper bound (pump/PAMM `buy` max_sol_cost, Axiom sells)
    pub tokens_out: Option<u64>,              // pump `buy` amount / PAMM `base_amount_out` (u64@8): R1 is projected from it when !size_exact
    pub curve_or_pool: Pubkey, pub token_program: Option<Pubkey>,
    pub lead_token_account: Option<Pubkey>,   // the lead's own token account from its instruction (§4.3); guard account 2
    pub dedup: Option<(Pubkey, u16)>,         // Padre (fee payer, ValidateNonce)
    pub creator_launch: Option<LaunchArgs>,   // lane C: { creator, token_program, is_mayhem, is_holder_reward: Option<bool>, non_sol_quote, dev_buy_lamports }
}
pub enum Decision { Act(IntentPlan), Skip(SkipReason), Discard { terminal: Terminal, why: DiscardReason } }
pub enum SkipReason { NotListed, ListedButSell, ClassNoAct, ClassUnmapped, AgeUnknown, AgeOutOfRange, SizeBelowFloor, SizeIsBound, CurveTooDeep,
    MayhemCoin, SelfBuy, HolderRewardLaunch, NonSolQuote, DustDevBuy, FillTooDeep, MintUnchecked, MintRefused, CurveComplete, CurveBroken,
    EngineKeysMissing, Gap, Duplicate, NoNonce, Kill, RiskCap(RiskKey) }
pub struct IntentPlan { pub class_ix: usize, pub size_lamports: u64, pub tracked_min: u64, pub tracked_ata_source: AtaSource /*Trigger|Derived*/,
    pub deadline_slot: u64, pub exit: ExitSpecPinned, pub keys: EngineKeysPinned, pub risk_veto: Option<RiskKey>,
    pub projected: (u64, u64) /* R1 vs, vt */, pub fee_recipient: Pubkey /* from Global, §6.1 */ }

pub enum Template { Buy, Sell, Fallback, AmmSell, Reclaim, Sweep }
pub enum Role { AdvanceNonce, CuLimit, CuPrice, Guard, CreateSeed, Init3, Buy, Tip, SellKeep, Close, ExtendAccount, CreateAta, SellKeepAmm, CloseWsol, PumpSell, AmmSellDirect }
pub struct IndexMap { pub template: Template, pub envelope: EnvelopeKind, pub roles: Vec<(Role, u8)> }   // build-time record
pub struct TemplateRecord { pub intent_id: u64, pub map: IndexMap, pub unsigned_hash: [u8; 32], pub bytes_len: u16, pub provisional: bool,
    pub accounts: Vec<(Pubkey, bool /*w*/, bool /*s*/)>, pub data_by_role: Vec<(Role, Vec<u8>)> }
pub struct NonceLease { pub account: Pubkey, pub value: [u8; 32], pub synthetic: bool }
pub struct Intent { pub id: u64 /* book.json next_intent_id, monotonic, checkpointed before the send */, pub template: Template, pub mint: Pubkey,
    pub plan: Option<IntentPlan>, pub built_slot: u64, pub nonce: Option<NonceLease>, pub record: TemplateRecord,
    pub seed: [u8; 12] /* 12 hex chars of sha256(signer_pubkey ‖ id ‖ run_id): deterministic, never reused */, pub copies: Vec<CopyRecord>, pub state: IntentState }
pub struct CopyRecord { pub relay: String, pub sig: [u8; 64], pub tip_account: Pubkey, pub tip_lamports: u64, pub sent_mono_ns: u64 }
pub enum IntentState { Built, Sent, Opened { slot: u64 }, Dead { why: String }, Reclaiming { since_slot: u64 } }

pub struct Position { pub id: u64, pub intent_id: u64, pub mint: Pubkey, pub venue: Venue, pub seeded: Pubkey, pub token_program: Pubkey,
    pub lead: Pubkey, pub creator: Pubkey, pub entry_slot: u64, pub entry_txi: u32, pub sol_in: u64, pub tokens: u64, pub tokens_confirmed: bool,
    pub entry_price: f64, pub exit: ExitSpecPinned, pub keys: EngineKeysPinned /* pinned at open, never reloaded */,
    pub state: PosState, pub sell: SellLoop, pub paper: bool }
pub enum PosState { Open, Selling, SellingAmm, Closed { slot: u64, sol_out: u64 }, Paused { why: PauseReason /* Operator, Frozen215, AmmPersistent, Dust6053 */ } }
pub struct SellLoop { pub n6003: u32, pub sends: u32, pub phase: Phase /*Fast|Slow*/, pub template: Template, pub next_send_slot: u64,
    pub allowance_bps: u32, pub close_dropped: bool }
pub struct ExitSpecPinned { pub base: Base /* Tick(k): 1 flip, 5 hold5, 6 hold6 | Ladder(&[(usize, u8)]) */, pub lead_sell_lam: u64, pub creator_sell_lam: u64,
    pub timeout_k: usize, pub overlay_flow: Option<(usize /*cap 10*/, f64 /*stop 0.90*/)>, pub overlay_green: Option<f64 /*1.10*/>, pub protect: bool }
    // the live spec: base Tick, overlays None, protect true; a paper arm = the same type with other values (§8.3)
pub struct EngineKeysPinned { pub deadline_offset_slots: u64, pub buy_slippage_bps: u32, pub sell_slippage_bps: u32,
    pub sell_slippage_widen_bps: u32, pub sell_slippage_cap_bps: u32, pub sell_retry_max_attempts: u32,
    pub sell_retry_slow_interval_slots: u64, pub cu_limit_buy: u32, pub cu_limit_sell: u32, pub cu_limit_amm_sell: u32,
    pub tips: Tips, pub priority_fee: (u64, u64) /* absolute lamports (buy, sell) */,
    pub provisional: bool /* true iff any §5.7 key was substituted; a real-SOL BUY asserts !provisional */ }

pub struct SlotObs { pub k: usize, pub price_end: f64, pub price_live: f64, pub buys_all_lam: u64, pub sells_all_lam: u64,
    pub lead_sold_lam: u64, pub creator_sold_lam: u64, pub vs_end: u64, pub vt_end: u64, pub n_trades: u32, pub broken: bool }
    // superset of scorer/src/exit_engine.rs:422-447 minus the study's non-affiliated flow (not computable live, §8.3)
pub struct PaperPosition { pub key: TriggerKey, pub class_ix: usize, pub size_lamports: u64, pub fill_position: u8 /* 0 live; 1 in the join */,
    pub fill_txi: u32, pub s_net: u64, pub t_us: u128, pub p_entry: f64, pub k_prod_at_fill: u128, pub slots: Vec<SlotObs>,
    pub complete_slot: Option<u64>, pub broken: bool, pub arms: Vec<Arm>, pub censored: bool }
pub struct Arm { pub id: &'static str, pub spec: ExitSpecPinned, pub sales: Vec<Sale>, pub remaining: u128, pub out_gross: u128, pub peak: f64,
    pub deferrals: u32, pub closed: bool, pub pnl_replay: f64, pub pnl_live: f64 }
pub struct Sale { pub k_decided: usize, pub reason: Reason, pub tokens: u128, pub sol_replay: f64,
    pub sol_live_first: f64, pub sol_live: f64 /* the bracket of §8.3; adoption on sol_live */, pub unpriced: bool }
pub enum Reason { Scheduled, Deferred, LeadSell, CreatorSell, Timeout, FlowStop, Complete, Censored }

pub struct FollowEntry { pub address: Pubkey, pub role: Role2 /*Wallet|Creator*/, pub class: String, pub group: String, pub status: String,
    pub consistent: Option<bool>, pub tier: Option<String>, pub hot_now: Option<bool> }   // the last three: proposed fields, None today
pub struct EngineConfig { pub sha256: [u8; 32], pub generated_at: String, pub classes: Vec<ClassRow>, pub landing: Landing, pub risk: Risk,
    pub keys_missing: Vec<String> /* empty = live BUY allowed */ }
pub struct ClassRow { pub lane: Lane, pub class: String, pub act: bool, pub size_sol: f64, pub max_fill_position: u32, pub coin_age_slots: (u64, u64),
    pub exit_base: String, pub overlay_enabled: bool, pub protect: ProtectRow, pub tracked_min: Option<u64>, pub min_trigger_lamports: Option<u64> }
pub struct Risk { pub max_open_positions: u32, pub max_sol_per_position: f64, pub max_sol_per_hour: f64 /* SOL of BUY copies landed err==null + tips, rolling hour */,
    pub failed_copy_fees_sol_per_hour: f64 /* base + priority fees of landed-failed copies, rolling hour = engine `landing.failed_copy_budget_sol_per_hour` */,
    pub credits_per_day: u64 }   // no serde defaults: an absent `risk` block or cap key is a fatal load error
```

`Event` (metrics channel) is the enum of `bot/facts/runtime_and_safety.md:140-161` [doc], `EVENT_SCHEMA = 1`, with `Position.paper`
and `Hello.shadow`. It is reproduced there field by field; this file does not restate it.

## 3. Streams

### 3.1 `Source` and `Record`
```rust
pub struct Record { pub kind: u8, pub recv_unix_ns: u64, pub recv_mono_ns: u64, pub slot_hint: u64, pub payload: Vec<u8> }
pub trait Source: Send { fn id(&self) -> StreamId; fn next(&mut self) -> Option<Record>; }   // None = closed
```
Kinds [design, `bot/facts/streams.md:306-311`]: 1 WS text frame (byte-exact JSON); 2 pre-confirmation binary frame (18-byte prefix
included); 3 LaserStream `SubscribeUpdate` (prost bytes as received); 4 control event JSON (`connect`, `subscribe_sent`,
`ack{subscription}`, `close{reason}`, `gap{feeds}`, `drop{count}`, `ping`, `pong`, `reconnect`); 5 RPC pair JSON; 6 follow-list
snapshot (whole file + sha256); 7 clock mark every second (`slot`, `unix_ns`, `mono_ns`, health); 8 a text frame on the
pre-confirmation socket (a JSON-RPC reply, never parsed as a notification); 9 **reserved** — node1's Tx Stream datagrams of the
2026-09-23 hour, retired 2026-09-30: the pipeline counts them under `records_by_kind` and skips them. Live sources emit records; the
same record goes to the recorder channel and to the parser. Replay reads records. One type, no conversion.

**The live merge** (`streams/merge.rs`, 2026-09-30, `docs/NEXT_SESSION.md` step 3C): one consumer thread reads every live source
and emits a head record the moment it exists — there is no settle hold any more (the 500 µs `MERGE_SETTLE`, which held every
LaserStream record while the sparse pre-confirmation feed showed no head, and the 1 ms idle sleep are gone), so a trigger is acted on
when its first copy arrives, from whichever feed. Two present heads go out in `recv_mono_ns` order, the replay's key; a live emission
stamped older than the last one is counted (`merge_reordered`, `merge_reorder_max_ns` in `counters.json`) and is the one tolerance
of the replay-clean criterion (`bot/EXIT_CRITERION.md`). The consumer spins on its pinned core (`IdleWait::Spin`, `ops.hot_core`) and
yields, then sleeps, without one. The only wait left is for a follow-list snapshot the reloader has armed (`Injector`). The decision
happens once per signature, on the copy consumed first; every later copy is a `duplicate_feed` row with `first_seen` and
`feed_lead_ns`, and `counters.feed_lead` bins those leads per feed pair.

### 3.2 The four live sources
Streams are Helius-only (the user's decision 73a, 2026-09-27). node1's Tx Stream — a fifth source measured for one hour on
2026-09-23 (`streams/udp.rs`, stream byte 5, record kind 9) — was removed on 2026-09-30 (step 3C): it arrived 3–9 ms before the
WebSocket and carried failed transactions with no status (`BUILD_LOG.md` 2026-09-23 01:04Z). node1 remains a **relay** (§6.6,
`relay/quic.rs`). Its config key `streams.node1_txstream` is refused by name; its old `node1_*.hftf` files are skipped by the replay.

| source | request | notes |
|---|---|---|
| WS (shadow's trigger + backbone) | `transactionSubscribe` with `accountInclude: [PUMP, PAMM]`, `vote:false`, `failed:false`, `commitment: processed`, `encoding: base64`, `transactionDetails: full`, **`maxSupportedTransactionVersion: 1`** (JSON integer) [measured: `bot/facts/streams.md:21-36`] | one frame serves both roles: the wire bytes go to the detector as if pre-confirmation (no meta read), the meta's inner instructions feed the book (§7). Ping every 30 s; silence warn 20 s / reconnect 60 s; backoff 1 s → 30 s (`streams.md:71-77`) |
| preconf | `preconfSubscribe { includeBam: false, failed: false, regionInclude: ["fra","ams"], accountInclude: <list ≤ 500> }` [helius: `streams.md:106-126`] | `includeBam: false` [design]: BAM bills twice and carries no status; measure Helius-only first. List change = second subscribe, then unsubscribe the old id (`streams.md:156-159`; whether one connection holds two is [open] — fall back to unsubscribe-then-subscribe on `-32602`). With `failed:false` and `includeBam:false` every frame has status 1 (`streams.md:120-121`: either `failed` value excludes unknown status); a frame with status ≠ 1 is counted `preconf_status_unexpected` and dropped. **Liveness**: the feed is not continuous, so data silence never triggers a reconnect or a `gap`; only a missing pong (ping 30 s, no pong in 60 s) does [design] |
| LaserStream (feature) | `SubscribeRequest { transactions: {"pump": {vote: false, failed: false, account_include: [PUMP, PAMM, nonce accounts...]}}, slots: {"clock": {filter_by_commitment: true}}, commitment: Processed }`; ping sent separately, never in the first request [helius: `streams.md:199-217`] | `yellowstone-grpc-client 13.5` [design, `bot/facts/crate_deps.md:133-138`: one tonic]; reconnect with `from_slot = last seen slot` within 24 h; `failed: true` second filter on `[hot]` when live [design: see our own failed copies] |
| RPC (always compiled) | the `RpcMethod` enum of §0, ten reads: `getAccountInfo`, `getMultipleAccounts` (base64), `getSignatureStatuses` (≤ 256), `getSignaturesForAddress`, `getTransaction(maxSupportedTransactionVersion: 1)`, `getTokenAccountsByOwner`, `getBalance` [helius: `streams.md:236-250`], `getLatestBlockhash` (the live sell lane's blockhash, `runtime/live.rs`, and the start-up reads in `main`), `getSlotLeaders` (`leader_map.rs`: the slot-leader window, asked from the ops tick every `landing.slot_leaders_refresh_s` while a burst path follows the leader, answered as a kind-5 record, never on the trigger path), `getPriorityFeeEstimate` (`fee_rule.rs`: asked from the ops tick every `landing.fee_estimate_poll_ms` while the engine's fee rule is on with the estimate source, kind-5, never on the trigger path) | never on the hot path; metered at 1 credit each (`streams.md:14`; `getTokenAccountsByOwner` / `getBalance` / `getPriorityFeeEstimate` pricing [open], 1 assumed — `streams/rpc.rs:143`, re-check before a live run); every call recorded as kind 5; every transport error passes `redact()` (§9.7) before any log or record |

### 3.3 Recorder file format
`frames/<stream>_<YYYYmmddTHHMMSS>Z.hftf`, plain while open, gzipped on the hourly rotation, swept to `record_keep` (48) per stream
[design, `streams.md:300-313`]. Header record first: magic `HFTF`, format u16 = 1, stream kind u8, run id (u64), `BOT_VERSION` + `BUILD_UNIX`, host,
endpoint with the key stripped, plan tier, the subscribe request **exactly as sent**, `maxSupportedTransactionVersion`, open time,
follow-list path + size + sha256, slot clock at open, shadow flag, shadow key pubkey. Record = `u32 LE len ‖ u8 kind ‖ u64 LE recv_unix_ns ‖
u64 LE recv_mono_ns ‖ u64 LE slot_hint ‖ payload`. Fed by a bounded `try_send` channel (capacity `streams.channel_capacity`); a full
channel drops the record, counts it, and writes a kind-4 `drop{count}` when space returns. The API key is stripped from every URL.

### 3.4 Reconnect and gap semantics
A lost session, a channel drop, or a forced reconnect emits a kind-4 `gap{feeds}` before the next data frame (the scorer's
`Frame::Gap`, `scorer/src/ws.rs:14-19` [measured]). Consequences: a trigger whose window `[slot, slot+90]` overlaps a gap is voided on
paper (`SlotObs.broken` for the gap slots; the paper position is flagged `censored`, never priced — the scorer's tail rule,
`bot/facts/exits.md:196-200`); an intent whose `[trigger_slot, deadline_slot + 1]` overlaps a gap runs the nonce procedure (§7.3)
before any book change; **every cached mint is `stale` after a gap until its next event on the backbone** (the mints touched during
the gap are exactly the unknown ones). Backfill after a gap: LaserStream `from_slot` within 24 h, else `getSignaturesForAddress(PUMP)`
is **not** attempted (too wide); open positions' mints are refreshed by `getMultipleAccounts` [design: bounded cost]. A live position
whose window overlapped the gap follows §7.4's `GapUnknown` transition: a protect event inside the gap is invisible and the bot never
pretends coverage (`runtime_and_safety.md:34`).

### 3.5 Credit accounting
Per stream, counted on every received byte or message [measured: `bot/facts/runtime_and_safety.md:93-101`]: preconf `messages × 10`;
WS `bytes × 20 / 1e6 + connections`; LaserStream `bytes × 20 / 1e6`; RPC `calls × 1` (`getTokenAccountsByOwner`, `getBalance` and
`getPriorityFeeEstimate` at their Helius price [open], 1 assumed — `streams/rpc.rs:143`; re-check before a live run). Lifetime totals carried across restarts
(`meter.json`) and a rolling 24 h ring per stream. One meter, two thresholds: `credit_budget` (config, lifetime, both modes: the
scorer's semantics, process exits after the book is written); `min(engine risk.credits_per_day, config)` vs the 24 h ring (live only)
unsubscribes the entry feeds and stops new intents, exits keep running, and the backbone is unsubscribed once no position is open
(`runtime_and_safety.md:113-122`) [design].

### 3.6 The slot clock
`SlotClock.now_slot()` = the highest slot carried by any data frame or LaserStream slot update; **slot boundary** for the exit
engine = the first data frame of a higher slot on the backbone (`scorer/src/engine.rs:1407-1415` [measured]), so shadow's per-slot
vectors are built exactly as the scorer's rows are (`exits.md:196-197`). In replay every clock value comes from the records
(kind 7 marks and frame slots); `Instant::now()` is never read for a decision [design: determinism].

## 4. Decoder and detector

### 4.1 Envelope parsing (`envelope.rs`)
Phase 2 parses every frame with **`wincode::deserialize::<VersionedTransaction>`** (WS: the base64 payload; preconf: `frame[18..]`),
which handles legacy, v0 and v1 and is the path the harness proved in LiteSVM with sigverify (`crate_deps.md:10-13, 102-104, 159-161`
[measured]); the live v1 wire layout is itself [open] (`crate_deps.md:332-333`), so no hand-written byte rules are written against it.
- Output `TxView { envelope (from the first byte: `0x81` v1, `0x80` v0, else legacy — `terminals.md:52-55`), signature, keys: Vec<Pubkey>
  (static; v1: all), n_signers = header[0], lookups: Vec<(Pubkey, w_idx, r_idx)>, ixs: Vec<CompiledIx { program: u8, accounts, data }> }`.
  An account index ≥ `keys.len()` names an **ALT-loaded** address. **SUPERSEDED by `docs/DECISIONS.md` 46, which made the cache
  required** (the older line read "no ALT cache in Phase 2"): `alt::AltCache` (`HashMap<Pubkey, Arc<Vec<Pubkey>>>`, table key → ordered
  addresses) fills `TxView.loaded` from the **cache alone**, below both tiers and after the listed-signer test, in the runtime's order —
  every lookup's writable indices in lookup order, then every lookup's readonly indices. One hash lookup per table, one `Vec` index per
  address, **never a network call**. A miss is a **`Discard`** under two named reasons — `AltUnknownTable` (never fetched; benign and
  self-healing, since the table key is in the wire bytes of every frame) and `AltIndexOob` (the table was extended; append-only means a
  miss, never a wrong address) — never a blocking fetch and never a guess. **46(e)**: a trigger whose **mint** or **curve/pool** came out
  of a table is `Discard(AltCoinFromTable)`, so a cached resolution can never name the wrong coin (stricter than 46(e) as written: a SELL
  trigger is refused too, because a mis-read lead sell fires a spurious protect exit — decision 50(c)). The fetch is
  `getMultipleAccounts` (≤100 keys, ~1 credit) on a side thread whose reply is **injected as a kind-5 record**, so a replay installs the
  same tables at the same point (§3.6, decision 48). `meta.loadedAddresses` is **ground truth only**, never a resolution source
  (46 refinement (ii)); `AltCache::compare_truth` counts agree / missing / wrong per terminal, and `missing` is exactly which triggers a
  live pre-confirmation bot would have lost (46 refinement (iii)). Config: `alt.{enabled, refresh_s, batch, seed_path}`.
  A deserialize error → `Discard(Envelope)`.
- LaserStream `Message` proto → the same `TxView` (keys = `account_keys ++ loaded_writable ++ loaded_readonly`, all resolved).
- The zero-allocation hand parser (borrowing `TxView`, fixed 64 + 256 key array) is **Phase 4** (the pinned-core hot path, CLAUDE.md
  §3.3); its acceptance test is frame-by-frame equality with `wincode` on every recorded frame kind. Shadow has no latency target (§6.5).

### 4.2 Tier 1 — who, on which venue (`detector.rs`)
[design, `docs/ARCHITECTURE.md:46-50` via `terminals.md:105-125`]
1. `S = keys[0..n_signers]`; `L` = the list snapshot. `S ∩ L = ∅` → not a trigger (counted `not_listed`). Otherwise `lead` = the first
   listed signer (Padre/mobile relayer-signed transactions have the trader among the signers, not at `keys[0]`, `terminals.md:241-243`).
2. Walk top-level instructions in order. An instruction is a **pump trade** when its program is `PUMP` or `PAMM` (direct), or `PUMP`/`PAMM`
   appears in its resolved account list (routed). The trigger's `ix_index` is the first such instruction; a transaction with a pump buy
   **and** a pump sell of one coin (arb / MM) → `Discard(TwoSided)` [design, `terminals.md:178-180`].
3. A **launch** is a top-level `PUMP` instruction with disc `create_v2` (`d6904cec5f8b31b4`) or `create` (`181ec828051c0777`) whose `user`
   signer (`ta[5]` / `ta[7]`) or `creator` arg (after the three Borsh strings) is a listed creator [measured: `terminals.md:127-141`].
   Lane C trigger = the launch itself (the recording ran `--dev-trigger-no-buy`, `bot/facts/list_and_engine.md:275-280` [measured]); the
   detector fills `LaunchArgs` from the instruction [doc: `program/SPEC.md:596-602`]: `creator` (the arg), `token_program` (`create` →
   `TOKEN`, `create_v2` → `TOKEN22`), `is_mayhem` (the byte after `creator`, `create_v2`), `is_holder_reward` (`create_v2` OptionBool),
   `non_sol_quote` (any remaining account on `create_v2`), and `dev_buy_lamports` from a dev buy in the same transaction when tier 2 decodes it.
4. Sells by a listed wallet → `side = Sell` triggers; they never open anything; the exit engine reads lead sells from the backbone, not
   from here (§8), so a listed sell is only logged (`ListedButSell`).

### 4.3 Tier 2 — side, size, coin, per terminal
Route by **program id first, discriminator second** (`terminals.md:318-320` trap 1). All offsets into the instruction's `data`; `ta[i]` into
its account list, resolved. A size of 0 → `Discard(SizeZero)` (`terminals.md:336`). Everything not in this table → `Discard(Unknown)`.
**`lead_token_account`** (guard account 2 = the account the lead's own instruction used, not a derived ATA — the target holds through
seeded accounts, `program/SPEC.md:167, 497-499`): direct legacy / GMGN `ta[5]` (`terminals.md:267`); direct v2 and mobile `cfa2` `ta[14]`
(IDL `buy_exact_quote_in_v2` `associated_base_user` = 14; mobile `[0..27)` is that list, `pumpfun_mobile_verified.json:45`); Padre `a0bb`
`ta[15]` (IDL + 1, `terminals.md:231-232`); Axiom `[21]` `ta[13]` (`axiom_verified.json:82`); otherwise `None` → the builder derives
`ATA(lead, token_program, mint)`, `tracked_ata_source = Derived` (a wrong account is `212` on every copy, `program/SPEC_CORE.md:96`).

| program | disc / form | side | size (`u64@8` unless stated) | mint / curve-or-pool / user | extra rule | source |
|---|---|---|---|---|---|---|
| `PUMP` direct | `38fc74089edfcd5f` buy_exact_sol_in | buy | SOL in, fee-inclusive, exact | `ta[2]` / `ta[3]` / `ta[6]` | `data.len() ≥ 24` | `terminals.md:165-175` |
| | `66063d1201daebea` buy | buy | `u64@16` max_sol_cost = **upper bound**; `tokens_out = u64@8` | same | `size_exact = false`; R1 from the tokens (§5 item 6) | same |
| | `33e685a4017f83ad` sell | sell | tokens exact | same | | same |
| | `c2ab1c46684d5b2f` buy_exact_quote_in_v2 | buy | quote in, fee-inclusive | `ta[1]` / `ta[10]` / `ta[13]` | `ta[2] == WSOL` else Discard | same |
| | `5df6823ce7e940b2` sell_v2 | sell | tokens exact | same | `ta[2] == WSOL` | same |
| | `b817ee6167c5d33d` (USDC-quoted) | — | Discard(UsdcQuote) | | | |
| | any other `PUMP` disc (create handled in §4.2; set_creator, collect_creator_fee, extend_account, …) | — | **`Ignore(NonTrade)`**: not a discard, its own counter | | | |
| `PAMM` direct | `c62e1552b4d9e870` buy_exact_quote_in | buy | WSOL in, gross | `ta[3]` / pool `ta[0]` / `ta[1]` | `ta[3] != WSOL && ta[4] == WSOL` else Discard(Inverted) | `terminals.md:182-190` |
| | `33e685a4017f83ad` sell | sell | base tokens exact | same | same | |
| | `66063d1201daebea` buy | buy | `u64@16` upper bound; `tokens_out = u64@8` | same | same; `size_exact = false` | |
| Axiom `FLASHX8…` | `data[0] == 0x00`, `len == 21 + n`, route `data[19..19+n]`; `data[0] ∈ {01/10, 03/2, 05/1, 06/9}` = a sibling → `Ignore(NonTrade)` | `data[17]` (0 buy, 1 sell) | `p1 = u64@1`; buy exact (±1), sell **upper bound** (a percentage sell over-states by 33–300%) | SOL-quoted block: mint `ta[p+5]`, curve `ta[p+6]`, user `ta[p+9]`, ata `ta[p+8]`; `[1f,00]`/`[2a,00]`: mint `ta[12]`/`ta[13]`, pool `ta[9]`/`ta[10]` | **CORRECTED by DECISIONS 50(c)(d)**: `p` = the LOWEST index of the pump program, never a fixed `ta[5]`/`ta[14]`; require exactly two occurrences, `p+14` apart; verify `curve == PDA(["bonding-curve", mint])`; ids `21`/`1a` AND `2c`/`2b` both live | `axiom_v3.md` §2, §5, §10, §11 |
| | a route CONTAINING `2d` (sell) or `2e` (buy) — the non-SOL-quoted block | `data[17]`, cross-checked against the hop id | a size only when the pump hop is `route[0]`, else `Discard(SizeUnknown)` | mint `ta[p+6]`, curve `ta[p+15]`, quote `ta[p+7]`, user `ta[p+18]`; gap 30 (sell) / 31 (buy) | quote read, never assumed: `!= WSOL` → **`Discard(NonWsolQuote)`**, the named counter the drift alarm watches (0 of 688 were WSOL) | `axiom_v3.md` §2–§7; DECISIONS 50(b)(e) |
| Padre `term9YPb…` | **`e517cb977ae3ad2a` `Route`, len 60, `data[36..39] == 05 18 01`** | buy (the leg's op byte) | SOL in, fee-inclusive, **exact**, `u64@14` (mirrored at 39) | mint `ta[9]` (== `ta[13]`), curve `ta[11]`, user `ta[0]` (== `ta[1]`), ata `ta[8]` | **dedup key** `(fee payer, u16@8 of the ValidateNonce ix)`: second sight → `Skip(Duplicate)`, NO key → `Discard(NoDedupKey)` (DECISIONS 47, mandatory before sizing); 36 accounts; `curve == PDA(["bonding-curve", mint])`; needs NO ALT resolution | `padre_route.md` §2, §3, §5, §8 |
| | `Route`, len 51, `data[27..30] == 05 17 01` | sell | exact tokens, `u64@30` | mint `ta[11]`, curve `ta[9]`, user `ta[0]`, ata `ta[13]` | 33 accounts; same PDA guard; every other length / op / venue → `Discard`, counted (0 SOL-quoted pump trades lost in 526 Routes) | `padre_route.md` §B |
| | `a0bbe397d2052255` / `9ae782ee072e1373` (the 2026-09-05 forms) | buy / sell | as below — **SUPERSEDED, 0 of 1,254 live instructions** (DECISIONS 45); kept so a return is decoded, not for traffic | mint `ta[2]`/`ta[3]`, curve `ta[0]`, user `ta[14]`/`ta[15]` | | `terminals.md:213-236` |
| | Padre marker + top-level `PAMM` | as PAMM direct, `terminal = Padre` | | | | |
| | `def8e0a674678e2f`, `e9d3fe25d08181c5`, `53f1…`, `6559…` | — | Discard(ExactOut / UsdcSettled) | | | |
| pump mobile `6Vo3245…` | `cfa2f612aa6dbf37` (26 B) | `data[24]` (1 buy, 0 sell) | buy: `a1` lamports iff `data[25] == 0` else Discard; sell: tokens exact | mint `ta[1]`, curve `ta[10]`, user `ta[13]` | venue quote `ta[2] == WSOL` | `terminals.md:238-255` |
| | `af051981a0d8389d` (26 B) | same | same on the pool | mint `ta[3]`, pool `ta[0]`, user `ta[1]` | `ta[4] == WSOL` | |
| | `f4f8…`, `f0f3…` percentage sells, `7aba…` create+buy, exact-out, limit orders | sell / launch | Discard (no balance cache) / launch trigger via `user ta[13]` | | | |
| GMGN `GMgnVFR8…` | `66063d1201daebea` | buy | **SOL in**, fee-inclusive, exact (reversed vs pump's buy) | `ta[2]` / `ta[3]` / `ta[6]` | 24 B, 18 accounts else Discard | `terminals.md:257-271` |
| | `33e685a4017f83ad` | sell | tokens exact | same | | |
| `Terminal::Router(program)` — Jupiter, GMGNreQc, DFlow, bloom, OKX, Photon, BBRouter, Mayhem, unlabelled | any | — | `Discard(Router)` counted per program id | | | `terminals.md:273-286` |

Validity check on every decoded curve trade [doc: `terminals.md:119-122`]: `curve == PDA(PUMP, ["bonding-curve", mint])`, else
`Discard(LayoutDrift)`; on the AMM the pool must equal the canonical pool PDA of (mint, WSOL). **Discard counters**: per
(terminal, reason, hour); the alarm rule is §11.

### 4.4 Mint-extension refusals
The mint bytes are not in any frame; the RPC side task fetches each mint **once** on first sight (a `CreateEvent`, or the first trade
on an unknown mint) and caches `{owner = token_program, refused: bool, checked_slot}` [design; layout `terminals.md:297-314`]:
refused when the Token-2022 TLV from byte 166 carries type 1 (TransferFeeConfig), 6 with value byte 2 (DefaultAccountState frozen —
the value encoding is [open], treated as refused when the byte ≠ 1), 9, 11, 12 or 14. A coin whose mint is not yet cached →
`Skip(MintUnchecked)` for a real-SOL BUY; in shadow the paper position opens and `mint_checked` is recorded (the miss rate is a §13
number). Launch mints need no fetch: `create_v2` → `TOKEN22`, `create` → `TOKEN` (`terminals.md:299-301`), refused = false (pump is the
mint authority; the backstop applies to older coins).

### 4.5 Tier-2 cross-check in shadow [design]
On the WS feed the same frame carries the `TradeEvent` in `meta.innerInstructions`. For every tier-2 decode the detector compares
`(side, mint, size)` with the event (`is_buy`, `mint @16`, buy: `sol_amount + fee + creator_fee` within ±2 lamports, sell:
`token_amount` exact) and counts `tier2_mismatch` per terminal; when `size_exact == false` the size test is `event ≤ bound` (a bound is
not a size), counted separately as `bound_violated`. This is the live proof of the layout tables before pre-confirmation frames, which
carry no event, are trusted.

## 5. Decision engine (`decide.rs`)

Inputs: `Trigger`; the list snapshot (`Arc<ListIndex>`); `Arc<EngineConfig>`; the curve-state cache entry for the mint
(`CurveState { vs, vt, real_sol, real_token, complete, creator, create_slot: Option<u64>, token_program: Option<Pubkey>, mint_checked,
refused, mayhem /* BondingCurve @81 */, cashback /* @82 */, fee_bps, creator_fee_bps, last_slot, last_txi, stale }`); `SlotClock`; risk
atomics; `kill_state`. **Lane C seeds the entry** [doc: `program/SPEC.md:605-608`]: no cache entry exists for a new mint, so a launch
trigger creates one from the cached `Global` (`vs, vt = initial_virtual_sol_reserves @81, initial_virtual_token_reserves @73`;
`real_token = initial_real_token_reserves`), `creator` and `token_program` from `LaunchArgs`, `mayhem = is_mayhem`, `create_slot =
trigger.slot`, fee bps from the live `FeeConfig` tier at `R1`'s market cap (`vs × token_total_supply / vt`) — never constants.

Order, first failure wins (each a counted `SkipReason`):
1. `kill_state ≥ 1` → `Kill`. Gap overlapping the trigger's slot → `Gap`.
2. Class match [design, resolving `list_and_engine.md:347-355`]: lane W, `role == wallet`: engine row `hot` ⇐ list `class ∈ {hot, strict}`
   (`WalletClass::is_hot`, `scorer/src/score.rs:2559-2561` [measured]; the study's flag is true on both); engine row
   `neutral|strict, consistent` ⇐ list `class ∈ {neutral, strict}` **and** `consistent == Some(true)` (the field the scorer will add,
   `scorer_changes.md:233-238`; `None` today → `ClassUnmapped`); `cold` → `ClassNoAct`. Lane C, `role == creator`: `good` ⇐ list
   `class ∈ {good, strong}` (`strong` is `good` with more, `list_and_engine.md:100-101`); `neutral` ⇐ engine `mid` (act false); `bad`
   never listed. `status == dormant|rejected` never appears; `idle` is accepted. `act == false` → `ClassNoAct`.
3. Coin age: `age = trigger.slot − create_slot`; `create_slot == None` → `AgeUnknown` (the study dropped unknown ages,
   `list_and_engine.md:256-260` [measured]); outside `coin_age_slots` → `AgeOutOfRange`. Lane C: age must be 0.
   (2026-10-04, review batch 10: a lane-W trigger skipped here for an unknown age or an OLDER coin, and for nothing
   else of steps 1–5, opens a PAPER copy — `paper.age_out`, §8.3's dated note. The skip and the window are unchanged.)
4. Population gates — the study's, so the paper arms sample the measured population [measured: `scorer/src/engine.rs:7-9, 1799-1805`]:
   lane W requires the **curve-side amount** `size_lamports·10000/10125` (the event's `sol_amount` excludes fees, `scorer/src/decode.rs:246`)
   `≥ min_trigger_lamports` from the class row, else `SizeBelowFloor`; a bound (`size_exact == false`) → `SizeIsBound`, recorded, not
   acted on. **The key is absent today**; the population was `q ≥ 0.5 SOL` (`scorer/src/config.rs:360-365`) → the key is fail-closed for
   live (§5.7); **shadow uses 500,000,000 lamports** and records `size_floor_source = "study_population"` [design]. `real_sol` before the
   trade `> 60e9` → `CurveTooDeep` (`--max-curve-sol` 60, `scorer/src/config.rs:437-439`); `mayhem` → `MayhemCoin`; `lead == creator` →
   `SelfBuy` (the study's wallet trigger is a non-creator). Lane C [doc: `program/SPEC.md:598-602`; `scorer/src/config.rs:388-395`]:
   `is_mayhem` → `MayhemCoin`; `is_holder_reward == None` → `HolderRewardLaunch` [**DECISIONS 52 supersedes** the original
   `Some(true)` → `HolderRewardLaunch`: the flag is parsed from the `create_v2` arguments (`tier2::create_tail`) and a DECODED
   `Some(true)` is traded at the same class rules with `creator = PDA(PUMP, ["holder-rewards", mint])`, pinned by T-B9h; only an
   undecodable flag is refused]; `non_sol_quote` → `NonSolQuote`; `0 <
   dev_buy_lamports < 1,000,000` → `DustDevBuy`. Every flag is written on the decision row so the §11 join filters both sides identically.
5. Curve: `complete` → `CurveComplete`; `vs == 0 || vt == 0` or `stale` → `CurveBroken` (a lane-C entry seeded from `Global` is never
   stale at its own trigger); `refused` → `MintRefused`; live only: `!mint_checked` → `MintUnchecked`.
6. Fill position: `max_fill_position = 1` on every row [measured: `list_and_engine.md:184`]. The bot cannot count buyers ahead before
   sending; the rule is applied as the **projection**: `R1` = reserves after the trigger's own buy (`templates.md:183-186` step 1: from the
   SOL for exact-SOL-in forms; **from `tokens_out`** — `R1 = (vs0 + ceil(a·vs0/(vt0−a)) + 1, vt0 − a)` — when `size_exact == false`,
   `templates.md:184-185`; lane C: `R0 = Global.initial_*` projected through the dev buy, `program/SPEC.md:606`) is the fill the BUY is
   priced on, and `min_tokens_out` (with the engine allowance) is what rejects a deeper fill on chain (`6042`, no chase,
   `templates.md:271`). The trigger's side wallets (position 1 in the study) are invisible pre-confirmation (`program/SPEC.md:525-527`),
   so the template is at position 0; the paper valuation re-anchors to position 1 in the join (§8.3). `FillTooDeep` is a post-hoc paper
   label, never a pre-send skip [design].
7. Size: `size_lamports = round(size_sol × 1e9)` from the row (1.0 SOL today); the paper book additionally values every arm at 3 SOL
   (decision 32, `docs/DECISIONS.md:125-128` [doc]) — two paper sizes, one decision.
8. Fail-closed key check (§5.7): `keys_missing` non-empty → `EngineKeysMissing` for a real-SOL BUY; in shadow the intent is still
   built with **provisional** values: `EngineKeysPinned.provisional = true` and `TemplateRecord.provisional = true` (allowance 0 bps is
   illegal, so shadow prices `min_tokens_out = t_quote` and `min_sol_out = net` exactly, `buy_slippage_bps = 0` recorded as such). The
   builder asserts `!(keys.provisional && !cfg.shadow)` (§6.3, a unit test), and `validate()` refuses `shadow = false` while
   `keys_missing` is non-empty (§9.5) — the check runs before any position can open (`program/SPEC.md:787-791`).
9. Risk caps: effective = `min(engine risk.*, config risk.*)` per key of `Risk` (§2, **all five**, including
   `failed_copy_fees_sol_per_hour`), `0` = closed [design, `runtime_and_safety.md:53-67`]. Live: a veto is `Skip(RiskCap(key))`; the
   failed-copy meter sums base + priority fees of every landed-failed copy (from the classifier's outcomes) over a rolling hour, and a
   breach also switches every sell loop to its slow phase (§7.4). **Shadow: the veto is recorded on the decision row (`risk_veto`) and the
   paper position opens** — the arms keep their full n and the caps' would-be effect is a count [design: simpler and more data].
10. Output `Act(IntentPlan)`: `tracked_min` from the row (absent today → shadow uses 1 for W, 0 for C, recorded `provisional`;
    `program/SPEC.md:796` [doc]); `deadline_slot = trigger.slot + deadline_offset_slots` (absent → 8 provisional, `program/SPEC.md:795`);
    `exit` = §8.1 mapping; `projected = R1`.

### 5.7 The fail-closed key set (live BUY refused while any is missing or out of constraint)
`landing.deadline_offset_slots` (1..=64); `classes[].tracked_min`; `classes[].min_trigger_lamports` (lane W); `landing.buy_slippage_bps`
(0 < v < 10,000); `landing.sell_slippage_bps` (0 < v < 10,000); `landing.sell_slippage_widen_bps` (> 0); `landing.sell_slippage_cap_bps`
(sell ≤ cap < 10,000); `landing.sell_retry_max_attempts` (≥ 2); `landing.sell_retry_slow_interval_slots` (≥ 1); `landing.cu_limit_buy` /
`cu_limit_sell` / `cu_limit_amm_sell` (> 0); `classes[].exit.protect.lead_sell_lamports` and `creator_sell_lamports` (> 0) — the last two
are added here [design]: the JSON says `lead_sell: true` without a threshold (`list_and_engine.md:191`), and 500,000,000 lamports
(`RECOMMENDATIONS.md:90-92`, `scorer/src/curve.rs:139`) is a money-moving number that must be in the file, not typed. Keys that exist
today are read as they are (`size_sol`, `max_fill_position`, `coin_age_slots`, `exit.base`, `exit.overlay_enabled`, `protect.timeout_slots`,
`landing.relays`, `tips_lamports`, `priority_fee_lamports`, `risk.*`) [measured: `program/SPEC.md:779-803`, `list_and_engine.md:230-250`].
Keys are read at load, pinned per position (`EngineKeysPinned`), and a reload that breaks one stops **new buys only**. Unknown keys are
ignored (the file carries study material); a class row with an unknown `exit.base` (not `flip` / `hold5`) is a fatal load error.

## 6. Landing engine, shadow (`templates.rs`, `landing.rs`)

### 6.1 Builders — exactly SPEC_CORE §7 [doc: `program/SPEC_CORE.md:235-288`; measured bytes `bot/facts/templates.md:56-176`]
| template | instructions (legacy envelope; v1 drops the two ComputeBudget ixs and shifts later indices by −2) | lane |
|---|---|---|
| BUY | `AdvanceNonce [nonce w, SysvarRecentBlockhashes r, hot s] 04000000` · `CuLimit 02‖u32` · `CuPrice 03‖u64` · `guard [] or [mint r, tracked r, lead_token_account r] 01‖deadline‖tracked_min` · `CreateAccountWithSeed [hot s w, seeded w] 03000000‖hot‖12u64‖seed[12]‖rent‖space‖token_program` · `Init3 [seeded w, mint r] 12‖hot` · `buy_exact_sol_in` 18 accounts `38fc74089edfcd5f‖sol_in‖min_tokens_out` (24 B, no trailing byte) · `Transfer [hot s w, tip w] 02000000‖u64` | nonce, mandatory |
| SELL | `CuLimit` · `CuPrice` · `sell_keep` 16/17 accounts `02‖keep‖min_sol_out` · `[CloseAccount [seeded w, hot w, hot s] 09` iff `keep == 0]` · tip | blockhash |
| FALLBACK | as SELL with `PUMP.sell 33e685a4017f83ad‖amount‖min_sol_output` at the same index; `amount` = a **confirmed** balance; close iff `amount == confirmed balance` | blockhash |
| MIGRATED SELL | `CuLimit` · `CuPrice` · `[PAMM.extend_account ea66c2cb96483ee5 iff pool.data_len < 300]` · `ATA.CreateIdempotent 01` (always) · `sell_keep_amm` 24/26 accounts `03‖keep‖min_quote_out` · `TOKEN.CloseAccount [wsol_ata]` · `[CloseAccount seeded iff keep == 0]` · tip | blockhash |
| RECLAIM | `AdvanceNonce` only, `recent_blockhash = N` (the intent's nonce value) | nonce (the intent's) |
| SWEEP | `CuLimit 50,000` · `CloseAccount [seeded w, hot w, hot s]` · tip | blockhash |

Account lists: BUY's 18 from `templates.md:81-103` (ours at 5 = `seeded`, 6 = `hot`, 13 = `PDA(PUMP, ["user_volume_accumulator", hot])`;
guard account 2 = `Trigger.lead_token_account` else the derived ATA, §4.3). **`fee_recipient` is never copied from the trigger's
instruction**: `ta[1]` is the fee recipient only on the legacy direct forms and GMGN (`terminals.md:260,267`) — on Axiom `[21]` it is the
user (`axiom_verified.json:82`), on Padre `a0bb` the global, on v2 / mobile the mint (`terminals.md:115,231,247`). It is the cached pump
`Global`'s `fee_recipients[7]` @162 rotated by `intent_id % 8` (index 0 = `fee_recipient` @41, `spec_evidence.md:238`); a mayhem coin
(`BondingCurve` @81 == 1) needs `reserved_fee_recipient(s)` @483/@516 (`program/facts/pump_docs_FEE_RECIPIENTS.md:11-12`) and is skipped
by §5 item 4 — the builder re-asserts it; `buyback_fee_recipient` = `buyback_fee_recipients[intent_id % 8]` @741 [design: spread]. SELL's
from the buy's list with the 8/9 swap, `[uva]` at 14 on a cashback coin (@82), then `bonding_curve_v2` (r), `buyback` (w)
(`templates.md:120-125`); AMM's 24/26 from `templates.md:154-161` with the pool assertions of `templates.md:294-296` before any build.
`creator_vault` = `PDA(PUMP, ["creator-vault", creator])`, `creator` from `BondingCurve` bytes 49..81 or `LaunchArgs.creator` on a lane-C
build (no curve yet). `space/owner` from the mint's owner (182/`TOKEN22`, 165/`TOKEN`); rent from the live `Rent` sysvar (cached, refreshed
hourly), **never a constant**. CU limits from the pinned keys (provisional 105,000 / 81,000 / 127,000 = SPEC_CORE §6 × 1.33 when absent).
`CuPrice` is micro-lamports per CU: `ceil(priority_fee_lamports × 1e6 / cu_limit)` from the engine's absolute value (0 today,
`list_and_engine.md:217`); v1 carries the absolute value itself in `TransactionConfig { cu_limit, priority_fee, loaded_accounts_data_size_limit }`
[measured: `templates.md:39-45`], the last **always set** — since 2026-09-30 (step 3B, DECISIONS 80) from the engine's
`landing.loaded_data_limit_buy` / `_sell` per token program, measured by `bot/scripts/analysis/loaded_data_size.py` on our landed
transactions (Token-2022 12,943,360 B, legacy Token 11,665,408), never a constant. **The envelope is a config choice**
(`landing.envelope`, default `v1`, for buys; `landing.sell_envelope`, default `legacy`, for curve sells; the AMM sell stays legacy):
a v1 run on an engine without the key is refused at start by name (`EngineConfig::check_envelopes`), and the builder refuses the
copy. The v1 second `TemplateRecord` for **every 50th intent** (recorded, never sent) is kept only when the sent form is legacy
[design: enough for the sync test to settle the v1 wire length, `crate_deps.md:69-73`, without doubling the build]. CU limits are
1.33 × the harness's measured use (105,000 / 81,000 / 127,000, `cu_limit_note` in the engine). The buy's priority is the engine's
rung, or — while `landing.priority_fee_rule` is on (off in every shipped file) — `clamp(rung, base × premium[tercile], cap)` with
the base from Helius's fee estimate for the pump program polled off the hot path as a kind-5 record (`fee_rule.rs`). **The buy's
slippage floor is set on a reference price the config chooses** (`landing.guard_rule`, step 3E, 2026-09-30, DECISIONS 81): `tight`
(the default, every shipped config) is the trigger alone — today's floor to the byte; `per_lead` is the engine's `landing.guard_rule`
block (`guard_rule.rs`, priced by `price_buy_with_reference`): the lead's side wallets from the registry's `side_sol_p50`, capped,
then — on the most-contested third of leads only — one stranger at the lead's `expected_g_sol_p50`, capped, projected on the
reserves before the quote and the floor. A `per_lead` config on an engine without the block is refused at start by name
(`EngineConfig::check_guard_mode`, run, replay and `check-config`); a lead without a contention hint is never widened; and
`per_lead` is not to be set on a run that spends SOL before the archive replay matches the study's P2 rows (`bot/BUILD_LOG.md`
2026-09-30). The decision line gains `strangers_sol_lamports`, `strangers_admitted`, `guard_tercile` only under `per_lead`.

### 6.2 Pricing (integer, `u128`) [measured: `templates.md:178-218`]
`min_tokens_out`: `R1` from the trigger's projected buy; `t_quote = buy_quote(spendable, vs1, vt1, protocol_bps, creator_bps)`
(net = `spendable·10000/(10000+total)`, fees = `ceil_bps(net,p)+ceil_bps(net,c)`, trim if over, `tokens = (net−1)·vt/(vs+net−1)`);
`min_tokens_out = floor(t_quote × (10000 − buy_slippage_bps)/10000)`, assert ≥ 1 and `t_quote < real_token_reserves`. `R2` = reserves after
ours. `min_sol_out`: `t` = confirmed tokens else `min_tokens_out`; reserves = last processed else `R2`; `gross = vs·t/(vt+t)`,
`net = gross − ceil_bps(gross, fee_bps) − ceil_bps(gross, creator_bps)` **− `ceil_bps(gross, cashback_bps)` when the coin is a cashback coin
(`BondingCurve` byte 82 == 1)** [measured 2026-09-19, W-B step 1a on the real pump binary and the `curve_cashback_Euor…` fixture: pump compares
`min_sol_output` against the payout net of the cashback as well — 27,817,306 lands, 27,817,307 fails `6003`; the cashback (30 bps today)
accrues in our `user_volume_accumulator`, it is not paid to `hot` in the sale; `cashback_bps` comes from the live `FeeConfig`/`Global`, never a
constant]; `min_sol_out = floor(net × (10000 − a)/10000)`, `a = min(sell_slippage_bps + n6003 × widen, cap)`, assert `0 < min_sol_out`,
`a < 10000`. AMM: `quote_out = (qr + virtual_quote)·b/(br + b)` minus lp/protocol/creator `ceil_bps` each, bps from the pool's last trade
event or a re-decoded fee tier — **never a hard-coded tier**. AMM account tail [measured, step 1a]: `pool_v2` is consumed by PumpSwap only
when `Pool.coin_creator` is set (the SDK rule); every canonical pump-graduated pool carries it, so the 24/26-list stands — a pool with a default
`coin_creator` is non-canonical and refused by §6.3 anyway. Fee bps for a curve: the last `TradeEvent`'s `fee_basis_points @169` /
`creator_fee_basis_points @217`, else the `FeeConfig` tier.

### 6.3 Builder asserts (refuse to sign; each is a unit test) [measured: `templates.md:319-334`]
`min_tokens_out ≥ 1` · `min_sol_out > 0`, `min_quote_out > 0`, `a < 10,000` · `bot_slot < deadline_slot ≤ bot_slot + 64` · one nonce value
and one seed per intent, a seed never reused (the exact `seeds_used` set in `book.json`; no bloom filter) · BUY `recent_blockhash` is a
nonce, never a blockhash · `t_quote < real_token_reserves` (lane C: `< initial_real_token_reserves − dev_buy_tokens`) · v1
`loaded_accounts_data_size_limit` set · token program == mint owner · `fee_recipient ∈ Global.fee_recipients` and the curve is not mayhem ·
MIGRATED: canonical pool == index 0, `Pool.base_mint == coin`, `Pool.quote_mint == WSOL`, `pool.data_len` re-read per build · FALLBACK
amount is confirmed · every transaction ≤ 1,232 B · `!(keys.provisional && !cfg.shadow)` — the complete key set for a real-SOL BUY (§5.7).

### 6.4 Index records and the classifier
Every build writes `IndexMap` (role → instruction index) into the `TemplateRecord`; the classifier (`classify.rs`) is the table of
`bot/facts/templates.md:262-286` keyed on `(Template, Role at that index, code)`, codes 201–226 ours (`program/src/error.rs:15-58`),
6000–6093 pump, 6000–6073 AMM. A code at an index whose role the map does not name → `Alarm(4, "unmapped index")`, position unchanged.

### 6.5 Signing and the throw-away key
The shadow key is **derived from a fixed 32-byte seed** `keys.shadow_seed` — required in the config, generated once per install by
`hft-bot --init-shadow-seed`, never a public default (anyone could fund a public one) [design: ed25519 signatures are deterministic, so
fast and paced replays of one install produce byte-identical logs including signatures, `runtime_and_safety.md:320-321`]. Its pubkey is
logged once with the banner `NEVER FUND`; a non-zero `getBalance` at start raises alarm 4 on every status line — not fatal: the default
build cannot spend it (§0) and a stranger's dust must not stop the bot [design].
Signing uses `solana_keypair` + `VersionedTransaction::try_new` (`crate_deps.md:56-68`), off the pinned thread in shadow (no latency
target on the laptop); the live build signs on the hot thread with pre-built templates (Phase 4).

### 6.6 The send interface
```rust
pub trait Sender: Send + Sync { fn send(&self, intent: &Intent, copy: &CopyRecord, bytes: &[u8]) -> SendOutcome; }
pub struct ShadowSender;   // records {intent_id, relay, sig, tip_account, tip_lamports, bytes_len, unsigned_hash, mono_ns}; returns Recorded
```
Relays and tips: `landing.relays` (`["helius_sender_fra", "jito_fra"]`) and `tips_lamports {buy 1,100,000, sell 1,000,000, jito_sell 110,000}`
from the engine [measured: `list_and_engine.md:216-218`]; one copy per relay per intent; the tip account per relay comes from the config
`relays` object (`tip_accounts: [...]`, rotated by `intent_id`), **empty in this tree** ([open], `templates.md:386`) — shadow uses a config
placeholder pubkey and records `tip_account_placeholder: true`. Sell copies: one per relay per send.

**The live sender and its log** (`src/relay/`, the `live` feature only; dispatch rebuilt 2026-09-30, step 3A part 1, DECISIONS 77).
`send` is one non-blocking push into the lane's tokio queue, callable from the pinned thread; the lane's worker gives every copy its
own task (at most `LaneCfg::in_flight` = 8 per lane on the wire at once — a copy beyond that is dropped and counted `in_flight_full`,
like a rate-limited one, never queued behind stuck sends), so the copies of one intent leave together instead of each waiting for the
previous copy's reply. The relay runs on its own thread and runtime (`relay-rt`), not on the runtime LaserStream decodes on. Every copy
writes one line to `relay_log_<stamp>.jsonl`: `accepted`, `status`, `error`, `retries`, `queue_wait_us`, `rtt_us`, the three moments
`queued` / `wire` / `reply` as `*_mono_ns` (the process's monotonic clock, the base every trigger's `recv_mono_ns` is on) and
`*_unix_ns` (UTC, for the vendor), plus the copy record's `trigger_recv_mono_ns` and `sent_mono_ns`. On HTTP the wire stamp is the
hand-off to reqwest, taken immediately before the POST (a cold connection's TCP/TLS handshake sits inside `rtt_us`); on QUIC it is the
moment before `write_all` on the stream. node1: one connection shared by the lane's tasks; a copy that finds it closed makes a fresh
one and re-sends once inside its own task (`retries: 1`); a failed connect fails the copy at once and shuts a gate (1 s doubling to
30 s, reset by a success) that later copies read without sleeping. `CopyRecord.sent_mono_ns` is the hot path's hand-off stamp and
`trigger_recv_mono_ns` the trigger's (`landing::SendStamps`, taken by the caller, never inside `landing`); neither is in the intents
line, so replays stay byte-identical.

**Warm lanes** (2026-09-30, step 3A part 2, `src/relay/warm.rs`, DECISIONS 78). Between jobs each lane's worker keeps its transport
warm, as its own task — never awaited in the loop, at most one in flight, never on the hot thread. An HTTP lane with
`relays.<name>.ping_path` (Helius Sender: `/ping`, its own guidance) requests it once at start, so the connection is open before the
first intent, and whenever the lane has been idle for `warm_after_ms` (default 5,000 — Helius: "gaps longer than 5 seconds"; a send
restarts the idle clock); the pooled connections are never dropped from our side (`pool_idle_timeout(None)`, `SO_KEEPALIVE` every
`tcp_keepalive_s`, HTTP/1.1 only), and a ping takes no token from the lane's rate bucket. Jito gets no application ping: every call
documented on the block-engine host counts against its 1 request/s/IP and a copy inside the second after a ping would be refused —
a lost copy against the 3–8 ms a cold handshake costs; the keys (`ping_method: HEAD`) exist for the day a probe shows otherwise.
node1's QUIC connection carries quinn's keep-alive (`quic_keep_alive_ms` 2,000 under `quic_idle_timeout_ms` 30,000; the config
refuses a keep-alive at or above half the idle timeout) and is made at start and re-made in the background whenever it is missing,
under the same gate the copies read. Every warm action that touched the network is a `kind: "ping"` line in `relay_log`
(`intent_id` 0, empty `sig`, `rtt_us` = the ping's round trip, or the connect + auth time on QUIC — a cold lane's first ping carries
the handshake, the rest are the path's round trip; lines written before 2026-09-30 have no `kind` and read as copies) and is counted
per lane: `pings`, `ping_failures`, `ping_skipped` (a warm action due while the previous was still out), `mean_ping_rtt_us`,
`last_ping_rtt_us`.

**The buy burst** (2026-09-30, step 3A part 3, `src/burst.rs`, `src/leader_map.rs`, `src/relay/wire.rs`, DECISIONS 79). With
`landing.burst_buys` on, a BUY is one signed copy per path of the engine's `landing.burst.buy` table — its relay, variant
(Sender Max, Sender SWQoS-only, node1 QUIC, a Jito bundle, the plain tipless RPC send), region (a Sender code, or `leader`),
tip and priority (`max(floor, rung × multiplier)`, the rung being `landing.priority_fee_lamports.buy`) — all under the intent's
one nonce, so at most one lands and the intent's cost is the largest single path's tip + priority, bounded by the table's
`max_bid_lamports` (0.01 SOL). The table is parsed with the engine (a malformed one is fatal), resolved against the config's
relays and the providers' published minimums at start (`BurstPlan::resolve`; a live run with the burst on and no table, a
missing relay, endpoint or minimum is refused before anything is sent), and turned into one `RelayTarget` per path per intent
(`burst_targets`, in the table's order = the send order). Copies now differ in their tip AND their `SetComputeUnitPrice`
(`templates::build_buy_copies`, per-copy `CopyFees`); a plain path's copy has no tip instruction at all, and `check_copy` accepts
its map — the intent's without `Role::Tip` — only for a `tipless` target, checks every copy's CU price against its target's
priority (`PriorityMismatch`), and keeps the tip check. Lanes are keyed by lane name: the relay's own, `<relay>/swqos` (the
endpoint with `?swqos_only=true`), `<relay>/bundle` (`bundle_endpoint`, `sendBundle` with `[[tx_b64], {"encoding": "base64"}]`),
and the regional `helius_sender_<region>` relays. The leader-region path goes to the lane of the region of the leader of
`trigger slot + landing.leader_slot_offset`: the identity → region map is `bot/scripts/ops/leader_regions.py`'s file
(`landing.leader_map_path`), read by `main` and pushed into the stream as a kind-4 `Control::LeaderRegions` record (installed
from the record, live and on replay); the slot → identity window is `getSlotLeaders` every `slot_leaders_refresh_s`
(a kind-5 record, shadow included); their join is one `Vec<Option<Region>>` indexed by slot. No lane for that region, no window
or no map: the copy falls back to its own relay, and is dropped when that is the lane the fixed fra copy already uses (one
signature otherwise); the three outcomes are counted. `CopyRecord`, `ShadowSendRecord` and the intents line's copies carry
`path`, `region`, `priority_fee_lamports` (appended; old lines parse). Sells are unchanged: one copy per `landing.relays` entry.
Step 3B (2026-09-30): a v1 copy's fee is checked against its message config (no `SetComputeUnitPrice` to read;
`PriorityMismatch` otherwise) and unset limits refuse the copy (`V1LimitsUnset`); with the fee rule on, the burst's paths are
re-priced at the rule's fee by their own multipliers and floors (`burst_targets(…, rung)`), and the intent line carries
`fee_source`, `estimate_micro_per_cu`, `estimate_age_ms`, `contention_tercile` (absent while the rule is off).

### 6.7 The nonce pool model
`nonces.json` holds `{ pubkey, value: [u8;32], state: Free | InFlight(intent_id) | Reclaiming(intent_id), synthetic: bool }`. Live: 2–8 real
accounts from `keys.nonce_pool`, values read from chain (bytes 40..72) and refreshed from LaserStream. Shadow: the pool is **synthetic**
— `pool_size` (config, default 4) pubkeys `create_with_seed(shadow_pubkey, "nonce{i}", System)` with values `sha256("nonce" ‖ i ‖ run_id ‖
use_count)`, advanced on every paper landing, so the BUY template's bytes and the close-out state machine run unchanged; `synthetic: true`
is in every record. A BUY with no `Free` nonce → `Skip(NoNonce)` counted (a live pool-size signal, §13).

## 7. Position book, exit loop, close-out, sweep — on paper

Sources of truth [doc: `program/SPEC.md:966-975`]: a position is **opened iff** a BUY copy is in a block with `err == null` (LaserStream,
`getSignatureStatuses`, or the orphan sweep); **an intent is dead iff the nonce account proves it**; a position is **closed iff** a sell of
ours landed leaving `balance ≤ keep`, or the 214(c) reconciliation finds the account absent. Stream silence proves nothing.

### 7.1 Paper landing rule [design]
Nothing of ours lands. The paper book simulates the chain's verdict deterministically from the backbone: a BUY intent **opens** at
`entry_slot = trigger.slot`, `entry_txi = trigger.lead_txi` (position 0 — directly behind the trigger), `tokens = t_quote` on `R1`,
`tokens_confirmed = true` when the slot closes without a `broken` flag (live: the backbone TradeEvent's `token_amount`, else a
`getAccountInfo(seeded)` read — never a projection, `program/SPEC.md:939-940`); it is **dead** when the slot's end reserves show the
curve completed before our projected fill, or `t_quote ≥ real_token_reserves`. A sell send **lands** in the slot it is sent in with
`sol_out = net` on that slot's end reserves — the same convention as `sol_live` for a time tick in §8.3 (`end(k)` for a tick at k, the
sale sent at the tick slot's first frame and landing inside it). The 6003 / 6005 / 214 / 223 paths are exercised by injected paper
outcomes in tests only (§10.5), never by the live paper book (it would be fiction).

### 7.2 Intent state machine (live semantics, run on paper with §7.1's verdicts)
```
Built --send copies--> Sent --copy in block err==null--> Opened{slot}      (book Position, start exit loop)
Sent  --copy in block err!=null (211/212/213/…/6042)--> Dead{code}          (nonce advanced; 212 → re-issue once as a NEW intent, only after the backbone confirms the lead's buy landed and while slot ≤ deadline−2, program/SPEC.md:831)
Sent  --clock > deadline_slot, no landing seen--> Reclaiming{since}         (§7.3 steps 2–4)
Reclaiming --nonce changed by RECLAIM sig--> Dead{"reclaimed"}              (nonce back to Free with its new value)
Reclaiming --nonce changed by a copy sig--> (getSignatureStatuses) Opened | Dead
Reclaiming --no change for reclaim_wait_slots--> re-send the same RECLAIM bytes (idempotent)
any --gap overlapping [trigger_slot, deadline+1]--> steps 2 and 5 of §7.3 before any transition
```
### 7.3 Nonce close-out (RECLAIM) [doc: `program/SPEC.md:857-880`; `templates.md:298-310`]
1 trigger: clock past `deadline_slot` or an early cancel; 2 read `nonce_now`: `≠ N` → step 5; 3 send RECLAIM (`recent_blockhash = N`);
4 wait for the nonce account to change (LaserStream / `getAccountInfo` per slot): changed by RECLAIM → dead, nonce Free; by a copy → 5;
nothing after `ops.reclaim_wait_slots` (default 8 [open, `runtime_and_safety.md:248`]) → re-send; 5 `getSignatureStatuses(all copy sigs,
searchTransactionHistory: true)`: at most one has a status; `err == null` → opened (fill from `getTransaction` v1 TradeEvent or
`getAccountInfo(seeded).data[64..72]`, entry slot = the status slot); `err != null` → dead; **zero statuses while the nonce moved** → the
intent stays `Reclaiming`, statuses re-polled every slot for `reclaim_wait_slots`, then alarm 4 and `getAccountInfo(seeded)` decides
(exists with tokens → opened, absent → dead) — never "dead" on silence; 6 a gap over `[trigger_slot, deadline_slot + 1]` forces steps 2 and 5. Shadow: steps 2–5 run against the synthetic nonce and the paper verdict; every RPC call that would be made is recorded
as a kind-5 record with `shadow_simulated: true` and **not sent**.

### 7.4 Exit loop state machine (per position) [doc: `program/SPEC.md:902-962`; `bot/facts/exits.md:51-80`]
```
Open(k < tick) --boundary, no interrupt--> Open(k+1)                                        STAY
Open(any k)    --interrupt: lead_sold_lam ≥ L | creator_sold_lam ≥ C | complete | k ≥ timeout--> Selling{reason}   SELL now (k = 0: sent at slot s+1's first frame, never in the buy's slot)
Open(k ≥ tick) --boundary, an enabled overlay says stay--> Open(k+1)                        STAY{overlay}   (none enabled in Phase 2)
Open(k ≥ tick) --boundary--> Selling{Scheduled}                                              SELL
Open           --gap overlapping [entry_slot, now]--> Selling{GapUnknown}                    unless, before the next boundary, getMultipleAccounts(lead's, creator's token accounts) read ≥ their last pre-gap balances → Open resumes
Selling        --send: fast phase one per boundary; sends ≥ max_attempts, or the failed-copy cap breached → Slow (one per interval, alarm 2)
Selling        --6003/6004 landed--> n6003 += 1, re-price with allowance a, keep sending (alarm 1 on two consecutive)
Selling        --6005 | BondingCurve.complete--> SellingAmm (wait for the canonical pool; MIGRATED SELL from then on)
Selling        --sends ≥ 2 and tokens_confirmed--> template = Fallback (send 3 on, program/SPEC.md:938-939) — the fallback is for NON-inclusion and for a non-Custom error at our index (CU limit / ProgramFailedToComplete: a program-level failure the program-free twin genuinely avoids), never for a template-bug code
Selling        --our code 201/202/203/204/213/221/222 landed at sell_keep--> Paused{TemplateBug(code)} + alarm 4, NO further automatic send of any form: program/SPEC_CORE.md:308 (binding) — "template bug: stop the lane, alarm, no further send of any kind"; the fallback carries the SAME account list, so it cannot succeed and only pays a fee per attempt; the operator repairs the template and resumes the position through the book (it never leaves the book; the orphan sweep keeps seeing it). Supersedes program/SPEC.md:914 [design, 2026-09-19, review of step 1b]
Selling*       --215 landed--> Paused{Frozen215} + alarm 4, NO further send (a frozen SPL account is unsellable by any template; program/src/error.rs:37-38)
SellingAmm     --225/226/204/213/221/222/224--> Paused{AmmPersistent} + alarm 4, NO further send of any form
SellingAmm     --6053 `BuybackFeeRecipientNotAuthorized` (AMM IDL 6053)--> the code alone is ambiguous: remainder (balance − keep) ≤ 1,000 base units (dust fails with EVERY recipient, cu.md:39-45, templates.md:162) → Paused{Dust6053}, no further send, the dust is written off; remainder > 1,000 → the on-chain `GlobalConfig.buyback_fee_recipients` moved (the builder checks the cached list): refresh `GlobalConfig` from chain, re-pick the recipient, OperatorCheck alarm 4, the position STAYS OPEN (classify.rs `AmmBuybackRejected` + `resolve_amm_buyback_rejected`)
Selling*       --our sell in a block, err == null, balance ≤ keep--> Closed{slot, sol_out}   (the only automatic end)
Selling*       --214--> reconcile: (a) our keep-0 sell landed → Closed; (b) buy unconfirmed → §7.3 decides; (c) confirmed, no sell landed → read account: balance > 0 → Fallback + alarm, absent → Closed + alarm
Selling*       --223--> keep 0: account empty → SWEEP; alarm if the book did not predict it
Selling*       --CloseAccount error (sell reverted)--> close_dropped = true, next send without the close; SWEEP later
any            --HALT file--> Paused (operator); KILL file: no new intents, sells continue
```
The timeout (`k ≥ timeout_k`, 90) is a SELL trigger, never a retry cutoff; on a running loop it only raises alarm 3 — the retry bleed is
bounded by `failed_copy_fees_sol_per_hour` (§5 step 9), the only automatic stop besides the `Paused` rows. The first SELL is sent **no
earlier than the first backbone frame of the tick slot** (`program/SPEC_CORE.md:267`); a k = 0 interrupt uses the same floor at slot s+1.

### 7.5 Orphan sweep [doc: `program/SPEC.md:886-900`]
At start-up and every `ops.orphan_sweep_interval_s` (60): `getTokenAccountsByOwner(hot, {programId})` for both token programs; known
account → amount must equal the book; unknown with amount > 0 → book it retroactively (entry slot = earliest `getSignaturesForAddress(seeded)`),
exit with FALLBACK — **only when the account is ours (the seeded account of one of our BUY intents) or its mint has a live pump
curve; anything else (an airdrop: anyone can create a token account for the hot key) is recorded once (`orphans_ignored`, a
level-3 alarm) and never booked or counted against `max_open_positions`** (2026-10-03, §15); unknown with amount 0 → SWEEP; every book position's seeded account must exist. Shadow: the sweep runs against
the shadow key (must find nothing; anything found raises alarm 4 like a funded shadow key, §6.5).

### 7.6 Persistence
`book.json` (positions, intents, `next_intent_id`, seeds used), `nonces.json`, `meter.json`, written atomically (temp + rename,
`scorer/src/report.rs:1514-1546` [measured]) at every `ops.book_checkpoint_interval`, at shutdown and at every live chain verdict;
re-read at start (§9.6). **An intent is on its way to the disk as `Built` with its nonce `InFlight` before the first copy is sent**,
so a crash between send and the next checkpoint can never free a nonce still in flight (§7.3 step 2 decides it at restart). **What this delivers, stated
exactly (2026-10-03, §15): the line is QUEUED to the writer thread before the send and reaches the disk (`write_all` + `sync_data`)
after it, behind any queued snapshot — a process death inside that window loses the line. The loss is bounded: the nonce's value
on chain decides the intent at restart, the seed carries the run id, and the start-up orphan sweep finds a landed buy's tokens.** A restart
never assumes continuity. **Since 2026-09-30 (step 3D, `runtime/journal.rs`)** that pre-send record is one line appended to
`<out_dir>/book_journal.jsonl` (`seq`, `run_id`, `next_intent_id`, the `BookIntent` with its seed, nonce and copy signatures, the
leased nonce slot) — written by the writer thread with `write_all` + `sync_data`, queued before the send — instead of a whole-book
snapshot serialised on the decision thread per send. Every checkpoint writes the full snapshot and then queues the journal's
truncation; the writer's FIFO puts the snapshot on the disk first. At start the snapshot is loaded, then every journal line whose
intent id is not below the snapshot's `next_intent_id` is folded onto it (the intent as `Built`, its seed used, the id advanced);
a torn last line is tolerated and counted (`journal_torn_tail`), a torn earlier line refuses the start like a `book.json` that
does not parse. The four newline-JSON logs (`triggers_*`, `decisions_*`, `intents_*`, `live_*`) are the writer thread's too; a
log line is dropped and counted when its queue is full (`log_lines_dropped`, `trigger_log_dropped`), money state never is.

## 8. Exit engine and the paper arms (`paper.rs`)

### 8.1 Engine JSON → `ExitSpecPinned` (the mapping owner is this file) [design]
`exit.base "flip"` → `base = Tick(1)`; `"hold5"` → `Tick(5)`; anything else → fatal at load. `protect.lead_sell: true` → `lead_sell_lam =
classes[].exit.protect.lead_sell_lamports` (§5.7; shadow provisional 500,000,000); same for the creator; `timeout_k = protect.timeout_slots`
(90). `overlay_enabled: false` on every row [measured: `list_and_engine.md:189`] → `overlay_flow = overlay_green = None`; the scorer's
`deadline_k` / `clamp_k` have no key and are not used (the live loop's horizon is the timeout).

### 8.2 The layered loop — the one evaluator (design §14, `docs/PROGRAM_AND_BOT_DESIGN.md:555-564` [doc])
`evaluate(spec: &ExitSpecPinned, obs: &[SlotObs], k) -> Stay | Sell(tokens, Reason)`, evaluated at every backbone slot boundary and
immediately on a protect event: 1 interrupts when `spec.protect` (lead ≥ L, creator ≥ C in the last completed slot; at k = 0 only trades
after our fill's `(txi, intra)`; curve complete; `k ≥ timeout_k`) → SELL all; 2 base `Tick(t)`: `k < t` → STAY; base `Ladder(chunks)`: sell
the chunk due at k (`t_us/100 × pct`, the last chunk sells the rest), else STAY; 3 walk the enabled overlays (`overlay_flow (cap, stop)`: STAY
iff `flow_all_lam > 0 && k < cap && price_live > stop × peak`, peak seeded at `p_entry`; `overlay_green(r)`: STAY once iff `price_end_k ≥ r ×
price_end_{k−1}` and unused) — none says stay → SELL; 4 live: SELL = the §7.4 loop; paper: a `Sale`. An overlay can only extend; nothing
but an interrupt sells before the tick (`:551-553`). **This is the only exit rule in the crate**; the paper arms are specs, not code.

### 8.3 Paper positions and arms — same fills, same slots
Fill [measured: `scorer/src/curve.rs:1612-1633` via `exits.md:93`]: `s_lam = size`; `s_net = s_lam·10000/10125`; `t_us = vt − vs·vt/(vs +
s_net) − 1`; `p_entry = (vs + s_net)/(vt − t_us)`; `k_prod = vs_end_k · vt_end_k`. **Which fill**: the live paper book fills at position 0
(`R1`, the only reserves visible pre-confirmation, §5 item 6); every engine figure, the consistency gate and `max_fill_position = 1` are at
**position 1** — behind the trigger *and its side wallets* (`list_and_engine.md:205-209, 285`; held-out p0 +0.1586 vs p1 +0.1367 per SOL).
So `hft-replay-join` **re-values every arm on the joined row's `positions["1"]` reserves** (carrying `side_n`) and runs the study comparison
and the adoption test there; position-0 figures are the reported upper bound; every figure states its position. Live reserves with our
position: `vs_live = vs_end_k + s_net − out_gross`, `vt_live = k_prod/vs_live` (`curve.rs:1644-1653`). A sale of `amt` at slot k: `gross =
vs_live − vs_live·vt_live/(vt_live + amt)`, `proceeds = gross × (1 − 0.0125)/1e9`. P&L = `sold − (size + 0.0011 + 0.000005 + n_sells ×
0.001005)` (`curve.rs:113-117` via `exits.md:97`), per SOL = `pnl/size`; then landing-cost scenarios A 0.00211 / B 0.006426 / C 0.12248 SOL
per position (`FINAL_MATH_ENGINE.json` `session3_exploratory.landing_cost_scenarios` via `exits.md:104`), each **REPLACING** the 0.00211 of tips and
base fees the P&L above already books — scenario A *is* that booking — so `after_scenario = per_SOL + (A − scenario)/size`, exactly as the study's
own code charges it (`19_exits_after_costs/costs.py:34-35`). Two paper sizes: 1 SOL and 3 SOL.

| arm (`ExitSpecPinned` values into §8.2) | spec | source |
|---|---|---|
| `flip`, `hold5` | `Tick(1)`, `Tick(5)`; overlays None | `exits.md:115-116` |
| `hold6` = `ladder_D` `[(6,100)]` | `Ladder([(6,100)])` — the plain hold6 baseline decision 32 requires beside the one-green-deferral (`docs/DECISIONS.md:126-127`); the one ladder kept (L40/L35/L30 dropped: chunked exits are not candidates, decision 37, `DECISIONS.md:175`) | `exits.md:152-155` |
| `flow_all` | `Tick(1)`, `overlay_flow = Some((10, 0.90))`; wallet set = `flow_all_lam` (`scorer/src/exit_engine.rs:454-465`) [design: the non-affiliated `net_lam` needs the fill-time affiliation detector the bot does not have (`exits.md:285-289`); the one flow the bot can compute live] | `exits.md:117` |
| `green1` | `Tick(6)`, `overlay_green = Some(1.10)` — the measured form with a recorded baseline (+0.0023 ± 0.0014); design §10's form is not run | `exits.md:118` |
| every arm × `protect ∈ {off, on}` | `protect = false / true` (L, C from §8.1); `timeout_k = 90` on every arm | `exits.md:122-123` |

Valuation conventions [design, `exits.md:214-232`]: every sale records `sol_replay` (end-of-slot reserves of `k_decided` — the study's
convention, comparable with every recorded figure) and a **live bracket that depends on when the rule can know its answer**: for
time ticks, ladder chunks and protect sales (decided before slot k opens, sent at its first frame, landing inside it — the bot's own rule,
§7.4, `program/SPEC.md:678-680`) `sol_live_first = end(k−1)`, `sol_live = end(k)`; for arms whose rule reads slot k's closed data
(`flow_all`, `green1`: `exits.md:219`) `sol_live_first = end(k)`, `sol_live = end(k+1)`. §7.1 and §11 adopt on `sol_live`. Completed
curve: the frozen reserves price later sales `sol_replay`; `sol_live` is flagged `unpriced` until the pool exists (Phase 2 does not model the
pool price [open]). Horizon k = 0..90; a sale due past 90 is `Censored` at 90. `vs_live ≤ 0 || vt_live == 0` → `unpriced`, no fee, no tip.
A `broken` slot (`vs == 0 || vt == 0` or tokens for no SOL) voids the position (`exits.md:198-200`).

`SlotObs` build (`exits.md:184-194`): per closed slot from the backbone's trade events on the mint ordered by `(txi, intra)`: `vs_end/vt_end`
= reserves after the last trade, forward-filled; `buys_all/sells_all` = Σ `sol_amount` (fees excluded) of every wallet (ours are not on chain
in shadow); `lead_sold`, `creator_sold` by `user`; `n_trades`. Shadow's `vs_end_k / vt_end_k` must equal the scorer's row and tail vectors
integer-for-integer on gap-free windows (§11).

**2026-10-04 — the arms that now exist (review batch 9, `docs/review_2026-10-03/fixes/batch9_arms.md`; the user's
"keep the shadow arms of the target wallet, all types of exit strategies, for the live test").** A paper position is
valued by up to **27 arms**: the ten of the table above, unchanged and FIRST on every line (a line's first ten arms are
the bytes they always were), then the reversed target's seventeen, every one protect OFF (his rule has no stop and no
interrupt) and every one an `ExitSpecPinned` value into §8.2:

| arm | what it is | value | the study's definition |
|---|---|---|---|
| `flip`, `hold5`, `hold6`, `flow_all`, `green1` × protect off / on | the ten above. `hold6` IS his schedule D; **`green1` IS his D with his hold capped at one deferral** (`his_D+cond_cap1` = `hold6+cond_cap1`: the same pair of prices, one deferral of one slot — pinned against the study's own replay by `green1_is_the_studys_hold6_cond_cap1_and_hold6_is_his_d`), so neither is added twice | as above | `10_his_rule_on_our_tails/RESULT.md:7` |
| `his_L40`, `his_L35`, `his_L30` | his three ladders as derived from his own positions: 40 % at slot 1, the rest at 7; 35 % at 1, the rest at 9; 30 / 18 / 16 / 17 / 18 % at 10 / 18 / 26 / 34 / 42, the rest at 50 | `Ladder` | `his_rule_result.json` `his_schedules`; `RESULT.md:8-10` |
| `his_L40+cond`, `his_L35+cond`, `his_L30+cond`, `hold6+cond` | the same schedule with HIS ONE CONDITIONAL ELEMENT, a hold: a chunk that comes due is not sold while the market's end-of-slot price is at least 1.10 × the price of the slot his previous chunk landed in (before any chunk: the slot before the first came due); it is looked at again one tick later (the gap to the next chunk; 1 slot for a single chunk), for as long as it holds; the chunks after it are chained from where it lands | `Chain { chunks, defer: 11/10, cap: None }` | `P1_price_ge_110_prev_chunk`, `his_rule.py:99, 115-117`; `tails_replay.py:90-125` |
| `his_L40+cond_cap1`, `his_L35+cond_cap1`, `his_L30+cond_cap1` | the same, at most one deferral per chunk | `Chain { …, cap: Some(1) }` | `his_rule.py:115` |
| `late60`, `40late`, `quick35_t1`, `twap`, `20x5`, `17x5_15`, `35_30_30` | the other ladder families the study's script replays (60 % at 11, the rest at 16; 40 / 20 / 20 % at 7 / 13 / 19, the rest at 28; 35 % at 1, the rest at 10; 30 / 17 × 4 at 10 / 19 / 28 / 39 / 49, the rest at 58; 20 % × 4 at 13 / 20 / 29 / 35, the rest at 42; 17 % × 5 at 18 / 27 / 35 / 43 / 51, the rest at 60; 35 % in the fill slot, 30 % at 19 and 29, the rest at 39) | `Ladder` | `tails_replay.py:27-32` |

The arm values are in `paper_arms.rs` (`target_arm_specs`, `arms_for`). `Base::Chain` and its state
(`exit_loop::ChainState`) are the one extension of the evaluator: the deferral against the
previous chunk's price and the chaining from the landed chunk could not be written as a `Ladder` (fixed slots) or as
`overlay_green` (one deferral, against the slot before). No engine row parses to it: it is a paper base. A chunk that
comes due on the horizon (`timeout_k`, 90) sells everything left; a hold on the horizon is censored there. **Live
bracket**: a plain ladder is a time tick (`end(k−1) .. end(k)`); a chain reads the closed price of the slot a chunk is
due in, so every one of its sales lands one slot after the study's (`end(k) .. end(k+1)`) — one slot for every chunk,
never adding up, the study's clock kept. A chunk due in the fill slot (`35_30_30`) is priced on the end of the fill
slot in both timings. **Verified** against the study's own function: `scripts/analysis/target_arms_reference.py` imports
`tails_replay.replay` unchanged and runs it on eight recorded rows with their tails (`tests/fixtures/
target_arms_reference.json`); `target_arms_reproduce_the_studys_replay` asserts every sale slot, every amount, the
censoring, the number of deferrals and the P&L bit for bit, 17 arms × 2 sizes × 8 rows. Not built: the study's
`+protect` / `+cond+protect` forms (our interrupt laid over his schedule), `hold7` and `flip+cond`.

**Three kinds of line** (a fourth since review batch 10 — the dated note below) in `paper_positions_<stamp>.jsonl` (the own-fill window is `paper_own.rs`), told apart by `ev`: `paper_position` — an acted trigger on
the study's fill (`fill_position` 0), 1 and 3 SOL, the arms the switches allow; `paper_late_default` — the late-default
copy, always the ten (`fill_position` 2); and, in a LIVE run, **`paper_live_fill`** (`fill_position` 3) — the same arm
set on OUR OWN landed buy: one window per live position booked from its own frame (`runtime/live.rs` `open_live`, one
bounded non-blocking push to the paper thread), at the position's real size (`size_lamports`, the P&L reference), with
`s_net` = the SOL that reached the curve, `t_us` = the tokens, `vs_fill / vt_fill` = the reserves our buy LEFT,
`position_id` = the live position's id, `fill_slot / fill_txi` = where it landed (`k` counts from there; `slot /
lead_txi` stay the trigger's, the decision row's key). Its vectors are the pool WITH our position in it: the chain's
reserves already carry it, so the valuation adds nothing back; our own later trades are no slot's flow, and once the
live exit has sold, the SOL it took out is put back under every later observation (`vs = vs_chain + out`, `vt =
vs_chain·vt_chain / vs`) — an arm that outlives the live exit is valued on the pool it would have been selling into.
A fill booked WITHOUT its frame (fetched, or from the seeded balance) opens none (`paper_live_fills_unframed`).
`hft-replay-join` leaves `paper_live_fill` lines out; `scripts/analysis/arms_report.py <run_dir>` reads all three
kinds and sets each arm beside the engine's own exit and, on own fills, beside what the live exit realised.

**Switches** (`config.paper`, each ON when the file does not say): `paper.arms.study` — the ten; `paper.arms.target`
— the seventeen (needs `study`: the arms are read against the engine's own exit, a study arm); `paper.late_default` —
the late-default copies (needs `study`). All three off = no paper position at all. `check-config` and the start line
print the state (`paper arms: …`).

**2026-10-04 — the age-out copies, `paper.age_out` (review batch 10, `docs/review_2026-10-03/fixes/batch10_age_out.md`;
study 22 addendum I, DECISIONS 97(a)).** *What it is:* a FOURTH kind of line, `ev = "paper_age_out"` — the paper
position an acted trigger opens (`open_trigger`'s path: `R1`, `fill_position` 0, 1 and 3 SOL, the arms the switches
allow), opened on a lane-W trigger the bot did NOT act on because of the coin's age alone, with two more fields:
`age_slots` (the coin's age at the trigger, `null` when unknown) and `skip` (`age_unknown` | `age_out_of_range`, the
decision row's reason). *Why:* on the archive a listed hot wallet's buys on coins older than the engine's window (age
301–3000 slots, or age unknown because the coin was created before the recorder saw it) are 15,347 triggers against
23,541 inside it, and at our arrival a copy there earns what a copy inside earns — exploratory, seen pooled before it
was declared; these rows are the confirmation, on data not yet seen. *When it opens:* the decision is
`Skip(AgeUnknown)`, or `Skip(AgeOutOfRange)` with the coin OLDER than the row's maximum age — never age 0, never a
trigger slot before the creation slot, never lane C, never without a cached curve — and the trigger clears every
other check of §5 that is not about our own state: steps 1–2, the population gates of step 4 (the trigger floor on
the curve-side amount, the exact size, the curve's depth, mayhem, the launcher's own buy) and the curve checks of
step 5 (complete, broken or stale, a mint the cache says we refuse). ONE copy of those gates: `decide` is `admit`
(steps 1–5) plus its own tail, and `decide::age_out` runs the same `admit` with the age passed. *Not applied* (it is
paper): the key check, the list-age stop, the nonce pool, the trigger's deadline, `mint_held`, the risk caps, and the
live-only mint check — the cached refusal is read; no fetch is ever started for a paper row (a coin of unknown age
has never had its mint checked: its creation was not seen). **It never acts:** the engine's window stays the row's
`coin_age_slots` (`[1, 300]` on lane W); the second evaluation runs only after `decide` has returned one of the two
age skips, allocates nothing, and its result goes to the paper thread in one non-blocking push (a full queue drops
that copy alone and counts it — `paper_age_out_dropped`; accepted: `paper_age_out_opened`; neither is written while
0); no decision, build, send, cap or meter reads anything it adds; the decision rows, the intents and every other
paper row are byte-identical with the switch on or off (replayed on the 2026-10-03 recordings). *Reading the rows:*
`scripts/analysis/arms_report.py` tables them apart, by age bucket (301–3000, over 3,000, unknown) and by the lead's
third; the figure to set against the archive is the flip (+0.090 ± 0.003 per SOL at age 301–3000 and +0.087 ± 0.003
at unknown age, against +0.108 inside the window, at position 1); the rows are filled right behind the lead's buy,
as the acted rows are, so compare them with this run's acted lane-W rows first. `hft-replay-join` leaves them out.
**The window is widened only by a decision taken after these rows.** Switch: `paper.age_out` (ON when the file does
not say; needs `paper.arms.study`, as `paper.late_default` does).

### 8.4 The paired comparison output
`paper_positions_<stamp>.jsonl`: one line per paper position (join key, class, size, fill, per-arm `pnl_replay`, `pnl_live`, per scenario,
`censored`, `unpriced`). `hft-replay-join --paired` computes, per (arm, protect, size, timing): mean of `arm − base` per SOL, **CR1 coin-clustered
SE** (`research/docs/study_final/results/studylib.py:75-84` `paired`, cluster = mint [measured]), n, discordant, both halves of the run by
time, and the same after scenario B. The adoption rules are §11.

## 9. Metrics, status, credits, kill switch, config, logging

1. **Metrics**: every stage `try_push`es a fixed-size `Event` into a bounded MPSC ring (`ops.metrics_ring` 8,192); one thread drains,
   serialises (`serde`, `#[serde(tag = "ev")]`, newline JSON) and writes to a non-blocking Unix socket `<out_dir>/hft-bot.sock`; `Hello`
   first on every connection; one client; drops counted in `Dropped{since_last}` and `Status.events_dropped` [design,
   `runtime_and_safety.md:133-138`]. The hot thread never serialises or logs.
2. **Status line** once per `ops.status_interval` (60 s), the shape of `runtime_and_safety.md:184-191`, with `SHADOW`, `KILL|HALT`,
   `CREDIT STOP` flags, per-stream rates/gaps/reconnects/silence, list size + reload age, triggers seen/acted/skipped by reason, discards per
   terminal, tier-2 mismatches, positions open/paper, intents built, credits (total, 24 h, per hour, per stream), P&L paper (replay / live) per
   hour/day, events dropped, last error. `hit` prints `-` on the WS-only plan. [added 2026-09-19, DECISIONS 52] `hr c/m/u` — the
   `is_holder_reward` parse checked against the mint's own `CreateEvent`, mismatched, and unparsed: a non-zero middle figure means
   the `create_v2` argument layout moved and no lane-C buy off the pre-confirmation feed may be trusted until it is re-read.
3. **Credit meter**: §3.5.
4. **Kill switch**: `<out_dir>/KILL` (no new intents; exits continue) and `<out_dir>/HALT` (also no sells; positions Paused); a side thread
   polls every 100 ms into an `AtomicU8`, one relaxed load per decision; `SIGINT`/`SIGTERM` → orderly shutdown (book, nonces, meter written;
   exit 0; fatal config exit 2); `SIGHUP` ignored when inherited ignored [design, `runtime_and_safety.md:39-51`].
5. **Config**: one JSON file (`--config`, default `bot/config.json`, the keys of `runtime_and_safety.md:212-250`), no merge, then
   `validate()` (each rule a named unit test): **`!cfg!(feature = "live") && !mode.shadow` → fatal, exit 2**
   (`non_shadow_config_refused_in_default_build`); `shadow = true` requires `hot_keypair_path == ""` and `nonce_pool == []`; `shadow = false`
   requires `engine.keys_missing` empty at load; `keys.shadow_seed` present; `streams.max_supported_transaction_version == 1`; every path
   creatable; `relays` names ⊆ `landing.relays` ∪ the engine's `landing.burst` relay names (`burst::BurstTable::relay_names`: each path's
   relay and the seven regional Sender names when a path follows the leader) ∪ `landing.service_relay` (`validate_relays_with`,
   `burst_relays_are_allowed_beside_the_engine_list_and_the_keys_are_bounded`, 2026-09-30); the `risk` block and every cap key present
   (no defaults). The API key only from `HELIUS_API_KEY` or `./.env` / `scorer/.env`. `config_effective.json` (key and seed redacted)
   written at start. Rule groups added 2026-09-30, each with its named test: the warm-up keys (`RelayCfg::validate_warm`: `ping_path`
   starts with `/`, `ping_method` GET | HEAD, `warm_after_ms` ≥ 1,000, `quic_keep_alive_ms` under half of `quic_idle_timeout_ms` —
   `relay_warm_keys_parse_default_and_are_bounded`); the burst keys (`leader_slot_offset` ≤ 64, `slot_leaders_refresh_s` ≥ 5,
   `slot_leaders_limit` 1..=5000, a non-empty `leader_map_path`, `fee_estimate_poll_ms` ≥ 500 —
   `burst_relays_are_allowed_beside_the_engine_list_and_the_keys_are_bounded`); the envelopes (`landing.envelope` / `sell_envelope` ∈
   {legacy, v1}, v0 unnameable, **legacy the default and the shipped value since the 2026-09-30 review**; a live run that selects v1
   needs `relays.<name>.accepts_v1: true` (with `accepts_v1_source`) on every lane's relay, refused by name in
   `relay::wire::lanes_from_config` otherwise — `a_v1_envelope_needs_every_lane_relay_to_record_accepts_v1`); the guard rule
   (`landing.guard_rule` ∈ {tight, per_lead}, tight the default; the deleted `side_volume_from_registry` / `side_volume_cap_sol` refused by
   name — `guard_rule_defaults_tight_and_the_old_side_volume_keys_are_refused`); the shipped configs (every `config*.json` under the crate
   parses, none selects v1, none carries a nonce pool — the pool is filled on the server after `create_nonces.sh`, the 2026-09-22
   accounts being closed — `config_with_node1_key_is_refused`); `keys._comment` is free text for the operator.
6. **Start-up order** [design, `runtime_and_safety.md:296-306`]: config → engine JSON (complete-key check → `keys_missing`) →
   `check_envelopes` / `check_guard_mode` / `BurstPlan::resolve` (2026-09-30, fatal by name: a v1 envelope on an engine without its
   loaded-data key, `per_lead` on an engine without its `guard_rule` block, a burst path whose relay, endpoint, minimum or tip list is
   missing) → the leader map file (`landing.leader_map_path`, pushed as a `Control::LeaderRegions` record; reloaded on change) → live only:
   `relay::wire::lanes_from_config` (every lane's endpoint, protocol and key; a v1 lane whose relay lacks `accepts_v1` refused by name) → follow list
   (> 500 entries: keep the top 500 by file order, warn; **a reload that fails to parse keeps the last good snapshot, alarm 4, counted;
   a snapshot older than `list.max_age_s` (default 2 h [design: two report rounds]) stops new BUYs until a good reload — fail-closed**) →
   `book.json`, `nonces.json`, `meter.json` → kill files → chain reconciliation of every open intent (§7.3) and the orphan sweep (§7.5) →
   `getMultipleAccounts` of every open position's seeded account → LaserStream first (`from_slot` = book's last slot) then the entry feed →
   exit loops resume (a tick already passed → SELL now) → the hot thread arms.
7. **Logging**: `tracing` with a terminal layer (INFO) and a non-blocking daily file layer (`<log_dir>/hft-bot.log.<date>`, keep 14),
   `RUST_LOG` narrows the file layer only; `tungstenite`, `tokio_tungstenite`, `rustls`, `tonic`, `h2`, `hyper` capped at INFO (a handshake
   TRACE prints the key, `scorer/src/logging.rs:7-11` [measured]). The target filter does not cover the bot's own `error!("{e}")` on a
   transport error whose `Display` carries the request URL (`reqwest::Error` — [open: verify on reqwest 0.12]; the key travels in the URL,
   `scorer/src/ws.rs:332-337`): every transport error therefore passes **one `redact(&dyn Display) -> String`** (replaces the key value and any
   `api-key=` query) before it is logged, recorded (kind 4/5) or put on the socket, and the client boundary calls `reqwest::Error::without_url()`.
   Never logged: the key, private bytes, the shadow seed. **Signed transaction bytes are written to disk (`intents_*.jsonl`, §10.11) only
   when the signer is the shadow key** — never for a key loaded from `hot_keypair_path`.

## 10. Tests

Every module has unit tests; named cases are binding. Fixtures under `bot/tests/fixtures/` are copied from read-only sources (never edited).

1. **`envelope`**: `legacy_roundtrip`, `v0_with_lookups`, `v1_two_instructions_roundtrip` (built with `solana_message::v1` +
   `wincode::serialize`, first byte `0x81`, decoded back to the same `TxView`), `v0_alt_index_unresolved_flagged`,
   `shortvec_count_129_is_not_v1` (the scorer's failure, `scorer_changes.md:60-62`), `garbage_is_discard_envelope`; the frame-by-frame
   equality property against the hand parser moves to Phase 4 with it (§4.1).
1b. **`alt`** (DECISIONS 46) — unit (`src/alt.rs`): `resolution_order_is_all_writable_then_all_readonly`,
   `unknown_table_and_index_oob_are_separate_counters`, `a_refetch_may_only_grow_a_table`,
   `disabled_cache_discards_every_alt_transaction`, `truth_comparison_counts_missing_agree_and_wrong`, `coin_from_table_is_detected`,
   `table_account_data_parses_after_the_56_byte_header`, `the_table_cap_evicts_the_oldest`; end to end through the detector
   (`tests/alt_cache.rs`): `an_unknown_table_discards_and_asks_for_the_table`, `a_cache_hit_turns_the_same_bytes_into_a_trigger`,
   `an_extended_table_is_out_of_bounds_and_discards_never_guesses`, `a_mint_that_came_out_of_a_table_is_refused`,
   `the_cache_can_be_turned_off_and_the_old_behaviour_returns`,
   `the_truth_comparison_measures_what_a_live_preconf_bot_would_have_missed`, `a_message_with_no_table_never_touches_the_cache`.
1c. **`drift`** (DECISIONS 49(a), 50(e)) — `threshold_arithmetic_is_spec_11`, `a_stable_terminal_at_its_baseline_never_fires`,
   `the_raw_discard_rate_can_never_fire_only_named_counters_can`, `a_synthetic_drift_fires_once_and_writes_the_decode_kit`,
   `no_pump_ix_has_an_alarm_now`, `the_kit_count_is_bounded_per_run`; and the (C) arm of 49(b):
   `paper::the_late_default_arm_is_written_apart_from_acted_positions`.
2. **`detector`**: one case per row of the §4.3 table built from the worked examples in `research/docs/verified/{axiom,padre,pumpfun_mobile,
   gmgn}_verified.json` (data hex + account order copied verbatim into fixtures): `axiom_21_buy_p1_exact`, `axiom_1a_sell_upper_bound`,
   `axiom_1f00_amm_buy`, `axiom_usdc_route_discarded`, `padre_a0bb_buy_mint_at_2`, `padre_9ae7_sell_mint_at_3`, `padre_duplicate_nonce_skipped`,
   `padre_exact_out_discarded`, `mobile_cfa2_side_byte_24_settle_25`, `mobile_settle_usdc_discarded`, `mobile_percentage_sell_discarded`,
   `gmgn_buy_is_sol_in_not_tokens` (900,000,000 lamports, not tokens; the same bytes under `PUMP` decode as pump's `buy` with `u64@16` as
   the bound), `direct_buy_exact_sol_in`, `direct_v2_non_wsol_quote_discarded`, `pamm_inverted_pool_discarded`, `jupiter_discarded_counted`,
   `two_sided_tx_discarded`, `curve_pda_mismatch_discarded`, `create_v2_by_listed_creator_is_lane_c` (with `LaunchArgs`: creator, mayhem,
   holder-reward, remaining account), `relayer_signed_mobile_lead_is_ta13`, `preconf_status_not_1_dropped`, `size_zero_discarded`,
   `pump_buy_projects_r1_from_tokens` (sibling of the GMGN case), `lead_token_account_per_terminal` (direct/GMGN 5, v2 14, mobile 14,
   Padre 15, Axiom 13; `None` → derived ATA), `non_trade_pump_ix_is_ignore_not_discard`, `bound_size_cross_check_is_le`.
   Added with the two router re-decodes (`tests/detector_route.rs`, real on-chain fixtures — DECISIONS 47, 50):
   `padre_route_60_buy_size_at_14_alt_free`, `padre_route_51_sell_size_at_30_exact_tokens`,
   `padre_route_multileg_forms_are_counted_discards`, `padre_route_intent_dedup_before_sizing`,
   `padre_route_without_nonce_is_refused`, `padre_route_wrong_coin_fails_the_pda_guard`,
   `axiom_sol_quoted_block_decodes_on_the_lowest_pump_anchor`, `axiom_new_block_is_named_non_wsol_quote`,
   `axiom_new_block_stale_offsets_would_read_the_wrong_coin`, `axiom_siblings_do_not_mask_the_swap_verdict`,
   `axiom_unmapped_length_and_hopless_route_are_counted_discards`; and in `book.rs`,
   `protect_reads_the_executed_event_not_a_declared_size` (a declared percentage sell may never fire a protect exit).
3. **`engine_json`**: `loads_the_real_file` (the file in `research/…/FINAL_MATH_ENGINE.json`, read-only): six rows, `keys_missing` names exactly
   the §5.7 set absent today; `complete_file_allows_buy` (fixture with every key); `slippage_out_of_range_refused`; `unknown_exit_base_fatal`;
   `pinned_keys_survive_reload_break` (a position keeps its keys, new buys stop); `risk_block_absent_is_fatal`; `failed_copy_cap_read`.
4. **`decide`**: `hot_and_strict_map_to_hot`, `neutral_without_consistent_unmapped`, `strong_creator_maps_to_good`, `age_unknown_skips`,
   `age_301_skips`, `size_floor_on_curve_side_amount` (1.0125 × floor − 1 lamport declared → skip), `bound_size_recorded_not_acted`,
   `curve_over_60_sol_skips`, `mayhem_skips`, `self_buy_skips`, `lane_c_seeds_from_global` (R0 = `initial_*`, R1 through the dev buy),
   `dust_dev_buy_vetoed`, `holder_reward_launch_refused`, `keys_missing_no_live_buy_but_paper_opens` (`provisional` set on both records),
   `risk_zero_veto_recorded_paper_opens`, `failed_copy_cap_vetoes_and_slows`, `kill_file_skips`, `gap_skips`, `complete_curve_skips`.
5. **`templates`**: **golden vectors** — `program/svm-tests` gains an ignored test `dump_template_vectors` that builds BUY (legacy and v1,
   guard with and without accounts), SELL (keep 0 + close; keep K), MIGRATED SELL (pool ≥ 300 B), FALLBACK, RECLAIM, SWEEP with `hot = [0xA0; 32]`,
   the fixture accounts (`program/fixtures/curve_DVL2…`, `curve_26qm…`, `amm_hb7Q…`, `curve_cashback_Euor…`), a fixed nonce value, seed
   `"000000000001"`, deadline, tips 1,100,000 / 1,000,000, CU 105,000 / 81,000 / 127,000, and writes `program/svm-tests/results/template_vectors.json`
   (`{name, unsigned_message_hex, index_map, expected_fill}`) — the bot's test `templates_equal_harness_vectors` asserts **byte equality of the
   unsigned message** per vector and equality of `IndexMap`. Plus: `asserts_refuse_min_tokens_out_0`, `asserts_refuse_deadline_65`,
   `asserts_refuse_seed_reuse`, `asserts_refuse_buy_on_blockhash`, `asserts_refuse_provisional_keys_outside_shadow`,
   `fee_recipient_from_global_never_trigger` (an Axiom trigger's `ta[1]` is the user; the built BUY carries `Global.fee_recipients[i]`),
   `cu_price_is_microlamports_per_cu`, `v1_sets_loaded_data_limit`, `cashback_sell_has_uva_at_14`,
   `amm_refuses_inverted_pool` (fixture `amm_inverted_14Hf…`), `amm_refuses_usdc_pool` (`amm_usdc_Comi…`), `amm_extend_account_when_short`
   (`amm_short_1sWP…`), `buy_quote_matches_fixture_fill` (2,262,561,876,534 on `curve_DVL2…`, `templates.md:189`), `amm_quote_matches_3236443770`.
6. **`landing`**: `shadow_sender_records_and_opens_no_socket` (no `TcpStream` in the default build: a `cfg` test asserts the `live` feature is
   off and greps the binary's strings for no relay host and none of `sendTransaction` / `simulateTransaction` / `sendBundle`),
   `rpc_method_enum_is_closed`, `one_nonce_one_seed_per_intent`, `intent_journaled_before_send` (renamed 2026-09-30 from
   `intent_checkpointed_before_send`: the pre-send record is one journal line, `runtime::tests`), `copies_one_per_relay`, `synthetic_nonce_advances`,
   `a_batch_with_two_copies_of_one_signature_is_refused` (2026-09-30 review: two copies of one signature are one transaction; refused before the send).
7. **`exit_loop`**: one test per §7.4 transition: `stay_before_tick`, `scheduled_sell_at_tick`, `lead_sell_interrupt_k0_after_fill_only`
   (sent at s+1's first frame), `creator_sell_interrupt`, `gap_over_open_position_sells_unless_balances_hold`, `timeout_is_a_sell_not_a_cutoff`,
   `n6003_widens_allowance_capped`, `fast_to_slow_after_max_attempts`, `failed_copy_cap_forces_slow`, `send3_confirmed_uses_fallback` (send 3,
   not 4), `6005_switches_to_amm`, `215_pauses_forever`, `225_pauses_forever`, `amm_6053_pauses_dust`, `214_reconcile_a_b_c`, `223_sweeps`,
   `close_error_drops_close`, `halt_pauses_kill_keeps_selling`, `reclaim_state_machine_all_paths` (incl. zero statuses), `gap_forces_nonce_read`;
   evaluator: `arm_specs_are_the_live_evaluator` (each §8.3 spec through `evaluate()` reproduces its rule on a hand-built `SlotObs` vector).
8. **`paper`** (step 4): `arms_reproduce_recorded_sims` — fixture = one archived row + its tail (copied from `study_archive/rows/`, read-only
   source, join key kept) with `sim["1"]["0"]` and `sim["1"]["1"]` values: the bot's `flip`, `hold5`, `flow` (on `net_lam` **for this test
   only**, since the row carries it) and `hold6` valuations at position 0 **and at position 1** must equal the row's stored sims to 1e-9 per SOL
   (the scorer's own parity claim, `exits.md:88-90`); `slotobs_from_events_matches_tail_vectors` (a recorded WS hour replayed →
   `vs_end/vt_end/buys_all/sells_all/lead_sell` equal the tail's integers on a gap-free window); `live_bracket_tick_is_end_k_flow_is_end_k_plus_1`;
   `censored_at_90`; `broken_slot_voids`; `paired_cr1_matches_studylib` (a hand-computed 3-cluster case).
9. **`streams`/`replay`**: `recorder_roundtrip_all_kinds`, `replay_fast_equals_paced` (decision + intent logs byte-identical on a 10-minute
   fixture), `gap_record_reemits_gap`, `list_snapshot_reloads_list`, `ws_request_has_v1_integer`, `preconf_frame_prefix_18`,
   `credit_meter_prices_per_stream`, `silence_watchdog_reconnects_at_60s` (mock clock).
10. **`metrics`/`ops`**: `ring_full_drops_and_counts`, `socket_eagain_never_blocks`, `kill_file_seen_within_100ms`, `status_line_grep_shape`,
    `api_key_never_in_logs_or_records` (a test run that **injects a failing request against a URL carrying the fixture key** — a refused
    local port — then greps every output file, log and socket capture for the key), `non_shadow_config_refused_in_default_build`,
    `funded_shadow_key_alarms_not_fatal`, `stale_list_stops_new_buys`.
11. **The sync test in `program/svm-tests`** (`tests/sync.rs`, feature `e2e`) [design, `crate_deps.md:317-323`, `templates.md:369-377`]: the bot
    writes `intents_<stamp>.jsonl` — per intent `{intent_id, template, envelope, slot, mint, signed_tx_base64, unsigned_hash, index_map,
    expected_fill, accounts_at_slot: {pubkey: {owner, lamports, data_base64, source}}}` (its cache at the trigger slot: mint, curve, ABC,
    creator_vault, the lead's token account when `tracked_min > 0`; fixture-shaped, `source` = `rpc` | `synth`). The **curve is written at the
    reserves the transaction is PRICED on** — §6.2's `R1` for a BUY, §8.3's market observation with our own position put back for a SELL — because
    that is the state it is built to land into and the state `expected_fill` / `min_sol_out` are computed on; the bare pre-trigger cache would make
    the harness measure a fill the bot never claimed (measured: 5,081,897,923,790 against a claimed 4,846,985,020,462). Its lamports carry the real
    SOL side, since pump pays a sale out of them. **`bcv2` is not written** (no event carries its bytes and pump tolerates it absent,
    `program/facts/pump_wire.md:172`), nor are the **fee/buyback recipients** — coin-independent mainnet accounts the bot never reads, seeded by the
    harness from `program/fixtures/curve_*.json`. The harness loads them into LiteSVM at
    that slot (`svm_at`, `seed_fixture`, live rent), funds the bot's shadow pubkey as `hot`, and: `wincode::deserialize` round-trips the bytes;
    first byte `0x81` on v1 and length = `message.size() + 64 × signers`; the BUY lands with TradeEvent `token_amount == expected_fill` to the
    unit; the SELL's payout equals `curve_net(curve_sell_gross(...))`; a second copy on the same nonce fails `BlockhashNotFound`; the
    `(index, Custom)` of a forced guard abort matches the classifier's map. It reads the bot's files; the bot never links LiteSVM.
12. **`hft-replay-join`** (the archive decision-replay tool): joins `decisions_*.jsonl` and `paper_positions_*.jsonl` to the scorer's rows/tails
    of the same hours on `(lane, m, s, lead_u, lead_txi)` and reports per field: recognised-as-trigger, class vs `hot`/`class`, `positions["0"].vs/vt`
    vs the bot's `R1`, exit tick, `act`, and the §11 integer vector equality; plus `--paired` (§8.4) and `--diff a b` (replay-clean).
13. **`bot/EXIT_CRITERION.md`**: the implementer writes it from §11 verbatim, before the first shadow run, with the run's start stamp.
14. **2026-09-30 — steps 3A–3E of `docs/NEXT_SESSION.md` and the review of that date** (binding from this date; the BUILD_LOG entries of the
    date carry the same names with what each asserts):
    - 3C, feeds (DECISIONS 75): `streams::merge::tests::{merged_live_emits_a_lone_head_without_waiting, merged_live_counts_a_reordered_head,
      merged_live_waits_only_for_an_armed_injector, merged_live_emits_in_recv_mono_order}`, `stream_id_indexes_are_dense_and_five`,
      `config::tests::config_with_node1_key_is_refused` (every `config*.json` by glob since the review), `replay_skips_a_retired_stream_file`,
      `a_sig_map_keeps_the_first_sighting_and_is_bounded`; `tests/detector.rs`: `kind_9_record_is_skipped_by_the_pipeline`,
      `second_sighting_writes_a_duplicate_feed_line_with_its_lead`.
    - 3D, the decision thread (76): `coin_addrs::{coin_addrs_equal_the_wire_derivations, a_moved_creator_recomputes_only_the_vault}`;
      `writer::{writer_log_jobs_keep_per_file_order, writer_append_then_snapshot_then_truncate_in_fifo_order,
      writer_reopens_the_journal_without_losing_lines, writer_keeps_the_journal_when_the_snapshot_before_the_truncation_failed (review: the
      crash rule survives a failed snapshot)}`; `paper_thread::{paper_thread_reproduces_the_inline_book, a_full_paper_channel_censors_and_never_blocks}`;
      `runtime::journal::{journal_folds_onto_the_snapshot_at_restart, a_torn_last_line_is_tolerated_a_torn_middle_line_refuses}`;
      `templates::buy::{copies_of_one_intent_equal_single_builds, stale_addrs_are_refused}`; `runtime::tests::{intent_journaled_before_send,
      no_snapshot_on_the_trigger_path, checkpoint_truncates_the_journal_after_the_snapshot, journal_recovers_a_sent_intent_at_restart,
      build_buy_derives_no_pda_with_cached_addrs}`.
    - 3A part 1, dispatch (77): `relay::tests::{send_is_non_blocking_and_names_its_failures, two_copies_on_one_lane_overlap_and_stamps_are_ordered,
      in_flight_bound_drops_the_extra_copy_at_once, rejected_and_transport_failures_are_told_apart, quic_send_retries_once_on_a_closed_connection,
      quic_retry_is_bounded_and_only_for_a_closed_connection, conn_gate_backs_off_without_sleeping, uuid_parses_canonical_and_bare_forms,
      bucket_drops_beyond_the_rate_and_refills}`; `landing::tests::send_copies_stamps_the_send_not_the_trigger`.
    - 3A part 2, warm connections (78): `relay::warm::tests::{ping_url_is_the_endpoint_host_plus_the_path, warm_cfg_from_the_config_defaults_derives_and_refuses}`;
      `relay::tests::{sender_lane_pings_at_start_and_after_idle_on_one_connection, a_ping_never_delays_a_job_and_pings_do_not_pile_up,
      a_busy_lane_does_not_ping, quic_warm_connects_only_without_a_connection_and_respects_the_gate}`; `config::tests::relay_warm_keys_parse_default_and_are_bounded`.
    - 3A part 3, the burst and the leader region (79): `leader_map::tests::{regions_parse_and_name_their_lanes,
      leader_map_parses_the_file_and_skips_what_it_cannot_place, slot_regions_index_by_slot_and_are_none_outside_the_window,
      the_reloader_pushes_only_a_changed_readable_file}`; `burst::tests::{table_parses_and_prices_every_path_against_the_rung, burst_bid_over_bar_is_refused,
      table_shape_rules_refuse_what_cannot_be_sent, plan_resolves_lanes_and_enforces_the_floors_live,
      burst_targets_one_per_path_with_its_own_fee_and_the_leader_region (identical regional tip lists since the review: the leader copy's own
      account, no two copies with one (tip account, tip, priority), dropped on a one-entry list)}`; `landing::tests::{six_burst_copies_share_the_nonce_and_seed_and_carry_their_own_fees,
      old_intent_lines_without_path_still_parse, a_batch_with_two_copies_of_one_signature_is_refused (review)}`;
      `engine_json::tests::engine_without_burst_loads_and_the_shipped_tables_hold_their_bar`; `config::tests::burst_relays_are_allowed_beside_the_engine_list_and_the_keys_are_bounded`;
      `relay::tests::{bundle_lane_posts_send_bundle_shape (one rate bucket per relay since the review: a sell on `jito_fra` inside the bundle's
      second is `rate_limited`, the bucket refills), swqos_lane_url_carries_query}`; `relay::wire::tests::{lanes_from_config_names_every_lane_once_with_its_method_and_endpoint,
      a_v1_envelope_needs_every_lane_relay_to_record_accepts_v1 (review)}`; `streams::rpc::rpc_method_enum_is_closed` (ten);
      `streams::recorder::recorder_roundtrip_all_kinds` (a `Control::LeaderRegions` record since the review);
      `runtime::tests::{the_leader_copy_follows_the_slot_leader_window_joined_with_the_map, a_refused_batch_returns_the_nonce_and_closes_the_intent}` (review).
    - 3B, the transaction (80): `fee_rule::tests::{fee_rule_off_is_the_rung_exactly, fee_rule_premium_by_tercile_and_unknown_is_low,
      fee_rule_reads_a_fresh_estimate_and_ignores_a_stale_one, fee_rule_clamps_to_the_rung_and_the_cap, fee_rule_parse_refuses_bad_keys}`;
      `engine_json::tests::{cu_limits_are_1_33_of_the_harness_measurement, loaded_data_limits_and_fee_rule_load_and_fail_closed}`;
      `templates::sell::tests::v1_sell_drops_the_budget_instructions_and_refuses_without_the_limit`; `templates::buy::tests::v1_sets_loaded_data_limit`;
      `landing::tests::v1_burst_copies_carry_their_own_priority_in_the_config`; `list::tests::bot_hints_contention_parsed_and_absent_is_none`;
      `runtime::tests::{a_v1_buy_builds_with_the_engine_limits_and_refuses_without_them, the_fee_rule_off_bids_the_rung_and_on_reads_the_estimate_record}`.
    - 3E, the per-lead guard (81): `guard_rule::tests::{absent_and_bare_blocks_are_the_tight_guard, tercile_from_share_by_bounds_and_the_explicit_hint_wins,
      reference_admits_one_stranger_only_on_high_and_caps_both_sides, parse_refuses_bad_keys}`; `templates::tests::{strangers_zero_is_price_buy_with_side,
      one_stranger_is_admitted_only_where_the_rule_says}`; `engine_json::tests::guard_rule_loads_in_every_file_and_absent_is_tight`;
      `config::tests::guard_rule_defaults_tight_and_the_old_side_volume_keys_are_refused`; `list::tests::bot_hints_expected_g_parsed_as_lamports`;
      `runtime::tests::{guard_rule_tight_builds_todays_bytes, guard_rule_per_lead_widens_only_high}`.

## 11. Exit criterion for Phase 2 (declared now, before any shadow run)

| criterion | measurement | pass rule |
|---|---|---|
| replay-clean | the 24 h shadow run's frames replayed `--pace fast` and `--pace slot`; `hft-replay-join --diff` against the live logs | **0** differing lines in `decisions_*` and `intents_*` (signatures included — the shadow key is deterministic) |
| decisions vs study replay | join to the scorer's rows (**precondition: the scorer, v1-capable, runs with `--record-triggers` on this box during the 24 h shadow — the user's go, CLAUDE.md §0**) for the same hours, gap-free windows only; both sides filtered by the §5 item 4 flags | every lane-W row whose `lead_u` is on the list snapshot at `s` has a decision line (recognition **100%**); class mismatch **0** where the snapshot is the row's; `R1` integer-equal to `positions["0"].vs/vt` on **100%** of joined direct / GMGN / Padre / mobile rows and within ±1 lamport / ±1 token unit on Axiom (its inner buy is the client's `buy(amount, p1+1)`, `terminals.md:194-198`); exit base per class equals the engine's (`flip` W, `hold5` C); every mismatch explained in `BUILD_LOG.md` or fixed |
| curve state vs rows | per paper position, `vs_end_k, vt_end_k, buys_all_k, sells_all_k, lead_sell_lam_k, creator_sell_lam_k` for k ≤ 90 against the row (k ≤ 20) and tail (21..90) | **0** integer mismatches on gap-free windows; gap-touched windows voided on both sides |
| tier-2 cross-check (§4.5) | per terminal: side mismatch count, exact buy size within ±2 lamports, exact sell size equal; bounds tested as `event ≤ bound` | side mismatches **0**; size mismatches ≤ **0.1%** and bound violations **0** per terminal with n ≥ 200, else the layout is wrong and is fixed before Phase 3 |
| detector discards | discards per (terminal, hour) vs the baselines **re-measured 2026-09-19 after the Padre / Axiom re-decodes** (replay of the 1-hour shadow window): Axiom `non_sol_quote` 203 + `unknown` 10 of 332 decoded instructions (the 10 are the `0a`/`08` extra-payload family, all non-SOL-quoted — DECISIONS 50, `axiom_v3.md` §10.5, §11.3), Padre `unknown` 82 of 379 (the token-quoted multi-leg forms), mobile 25/…, GMGN 0/…, direct v2/USDC only. **Alarm on the NAMED counters, never on total volume** (DECISIONS 50(e): the new-block share swung 22% → 70% → 16% inside half an hour). **Implemented in `drift.rs`**: the hour is CLOSED before it is judged (a partial hour's share depends on the order the hour arrived in — a burst at the top of an hour reads as 100% at `n = min_n` on a terminal that ends the hour at its baseline, which is the same cry-wolf failure in a different disguise), so the alarm is up to 60 minutes behind a layout change; `no_pump_ix` is judged per hour against `18 + 3·√18 = 30.7` (`lookup_tables.md:96-98` — until now it had no alarm at all, and it is the only counter that sees a terminal going dark by moving its venue program into a table). Baselines live in `config.drift.baselines`, never in code. On fire the bot writes a **decode kit** itself (DECISIONS 49(a)): one file per (terminal, hour) under `<out_dir>/decode_kits/`, carrying the undecodable transactions' signatures, their raw wire bytes (base64), the account list as the bot resolved it (`?` where the cache could not), the tables cited, and the backbone's own `TradeEvent`s — the input a re-decode needs, and exactly what had to be assembled by hand for Padre and Axiom. Bounded: `max_kits` per run, `max_kit_tx` per file, `max_kit_bytes` per file | alarm when the hourly share exceeds `baseline + 3·sqrt(baseline·(1−baseline)/n) + 1/n` at n ≥ 50; the run passes when every alarm is explained |
| ALT cache reach (DECISIONS 46 refinement (iii)) | `counters.alt.truth` per terminal (**including `no_pump_ix`**, the venue-blind case decision 46(c) measured at 74 of 81 — it has no terminal, and leaving it out measured the cache's reach only where the cache had already worked), plus `alt_unknown_table`, `alt_index_oob`, `alt_coin_from_table`, `alt_short_tx`, and the three fetcher counters `alt_refresh_requested` / `want_dropped` / `fetch_failures` (a steady `alt_unknown_table` beside a non-zero `want_dropped` or `fetch_failures` is a STUCK FETCHER, not the benign self-healing case) | **reported, not gated**, except `wrong` — which must be **0**, because append-only (46(a)) says a cached pair can go missing and never wrong, and a non-zero count refutes the premise of the cache itself. `alt_coin_from_table` is 0 today (0 of 83 ever-loaded addresses was a coin mint) and any non-zero count is investigated before Phase 3 |
| late-default paper arm (DECISIONS 49(b)) | `paper_late_default` lines (`fill_position = 2`, the end of the trigger's slot) on the discarded triggers **that are decoding OUTAGES** (`unknown`, `size_unknown`, the three ALT misses, `no_dedup_key` — `ingest::late_default_applies`), beside `late_default_wrong_side` — discards the backbone showed to be SELLS.  Structurally untradable classifications (`non_wsol_quote`, `usdc_*`, `two_sided`, `percentage_sell`, `layout_drift`, `router`, …) are EXCLUDED from both ends of that ratio and counted under `late_default_untradable`: DECISIONS 50(b) measured them as `sol_amount == 0` on 487/487 with the quote mint never WSOL, "None is a tradable trigger", and their `virtual_sol_reserves` are in the quote SPL token, so a 1 SOL paper fill off the curve cache is a P&L in the wrong unit | **reported, never acted**. The arm is adopted only if it clears the same bar as any other (§8.4) AND the side can be known in time, which it cannot: `late_default_wrong_side / (buys + wrong_side)` is the share of the time a default-size live entry would have bought into the wallet's exit |
| pre-confirmation hit rate | when the feed is on: `preconf_seen / triggers_on_backbone` by hour and lane (status is always 1 under §3.2's request); `recv_ns` delta distribution | **reported, not gated**; prints `-` on the WS-only plan |
| paired exit arms (adoption) | `hft-replay-join --paired` on `sol_live` (the bracket's later end: `end(k)` for ticks/protect, `end(k+1)` for flow/green, §8.3), **at position 1** (`positions["1"]` of the joined row), size 1 SOL and 3 SOL, scenario B | an arm is adopted into the engine JSON only if `arm − base ≥ +2 CR1 SE` on **≥ 2,000** paired lane-W-hot positions, positive in **both** time halves, and `≥ 0` after scenario B (decisions 32/37, `docs/DECISIONS.md:122-128`, `:170-177`); otherwise it stays paper. **`hold6`/ladders are reported, never adoption candidates** (decision 37). `sol_replay` for flip and hold5 at position 1 is reported beside the study's own figures on the same coins; position-0 figures beside them as the upper bound |
| engine keys shadow must fill | distributions of `1 − fill/t_quote` (BUY), `1 − realised_net/projected_net` (SELL tick, `sol_live` vs `sol_replay`), slot-to-slot net-payout drop on falling positions | reported with n and quantiles; the **engine owner** writes the keys after declaring the quantile |
| run health | 24 h continuous on the laptop in shadow; `events_dropped`, ingest drops, recorder drops; RSS | drops **0** outside recorded silences; RSS ≤ 512 MB; the run is extended, never shortened, until lane-W-hot paper positions ≥ 2,000 |

The whole phase passes when every gated row passes and every reported row is in `BUILD_LOG.md` with n and SE.

## 12. Build

**Manifest**: exactly `bot/facts/crate_deps.md:166-247` [design, versions from `program/svm-tests/Cargo.lock`, `crate_deps.md:21-52` measured]:
`=` pins on the Solana split crates (`solana-pubkey =4.2.1` `curve25519`; `solana-message =4.4.1` `wincode`; `solana-transaction =4.1.6`
`wincode`; `solana-keypair =3.1.2`; `solana-signer =3.0.1`; `solana-instruction =3.4.1`; `solana-hash =4.5.0`; `solana-signature =3.4.1`;
`solana-sdk-ids =3.1.0`; `solana-system-interface =3.2.0` `bincode`; `solana-compute-budget-interface =3.0.0` `borsh`;
`solana-transaction-error =3.3.2`; `solana-instruction-error =2.4.0`; `wincode =0.5.5`); `tokio 1` full; `tokio-tungstenite 0.24`
`rustls-tls-webpki-roots`; `rustls 0.23` ring; `futures-util`; `serde`, `serde_json` `float_roundtrip`; `bs58`; `base64`; `flate2`; `anyhow`;
`tracing`, `tracing-subscriber`, `tracing-appender`; `clap 4` derive; `sha2 0.10` (shadow key seed, seeded-address tests — the same version the
lock already carries); `reqwest 0.12` rustls, json (always on: RPC reads are needed in shadow, §4.4). No `toml` crate: the config is JSON.
Features — two only: `laserstream` = `yellowstone-grpc-client 13.5` + `yellowstone-grpc-proto 12.7` + `tonic 0.14` `tls-ring`; `live` =
nothing yet (Phase 4; gates the relay client and `mode.shadow = false`). `core_affinity` (pinning) joins in Phase 4 with the hand parser.
Excluded: `litesvm`, `mollusk-svm`, `solana-sdk`, `solana-program`, `solana-client`, `helius-laserstream`, `native-tls`, `openssl`,
`aws-lc-rs`, `ratatui`. Profiles: `debug = 0`, `incremental = false`, `[profile.dev.package."*"] opt-level = 1`, release `codegen-units = 4`, `lto = false`.

**Compile** (`crate_deps.md:264-285`; pinned memory: one cargo at a time, `--jobs 1` for this crate):
```bash
pgrep -f memguard.sh >/dev/null || (nohup /home/mdghlas/HFT_system/program/svm-tests/memguard.sh 250 >/dev/null 2>&1 &)
pgrep -x rustc >/dev/null && { echo "a compile is running"; exit 1; }
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; cd /home/mdghlas/HFT_system/bot && mkdir -p logs && cargo fetch 2>&1 | tee logs/fetch.log
/usr/bin/time -v nice -n 10 cargo build --jobs 1 2>&1 | tee logs/build_default.log            # then: cargo test --jobs 1 -- --test-threads=1
/usr/bin/time -v nice -n 10 cargo build --jobs 1 --features laserstream 2>&1 | tee logs/build_laserstream.log   # only after the above are green
nice -n 10 cargo clippy --jobs 1 --all-targets --all-features 2>&1 | tee logs/clippy.log
```
Never `--release` on the laptop except once to measure; never while the scorer or `program/svm-tests` compiles; a `memguard.log` line means
the build was killed — rerun, cargo resumes per crate.

**Order of implementation** — sequential steps, each ends in a green `cargo test --jobs 1` and a dated `bot/BUILD_LOG.md` entry
(`what was built, tests passing/total, /usr/bin/time -v "Maximum resident set size", wall time, what is next`). Named tests are listed
per step; one cargo tree compiles at a time (pinned memory):

| step | modules | done when |
|---|---|---|
| 1a | `program/svm-tests`: the `dump_template_vectors` test (§10.5) — its own BUILD_LOG line; a LiteSVM compile (3m43s, ~1.1 GB swap, `crate_deps.md:298`) that must finish before any bot cargo starts | `program/svm-tests/results/template_vectors.json` written (`--jobs 1 --features e2e`) |
| 1b | `Cargo.toml`, `lib`, `config`, `clock`, `wire`, `templates`, `classify`, `landing` (shadow sender, synthetic nonces) | §10.5 golden vectors equal the harness's; §10.6 green; §9.5's validate tests green; peak RSS logged |
| 2 | `frame`, `envelope`, `streams/{ws,recorder,replay,rpc}`, `detector`, `list` | §10.1, §10.2, §10.9 green; a 10-minute live WS recording on the laptop replays fast == paced; tier-2 mismatch counter reads 0 on it |
| 3 | `engine_json`, `decide`, `book`, `exit_loop`, `metrics`, `main` | §10.3, §10.4, §10.7, §10.10 green; a 1-hour shadow run produces decisions, intents, the book and a status line (no arms yet) |
| 4 | `paper` (§10.8), `hft-replay-join`, `program/svm-tests/tests/sync.rs`, `bot/EXIT_CRITERION.md`, `streams/laser` (feature, compile only) | §10.8, §10.11, §10.12 green on the 1-hour run's files; the criterion file written; the 24 h shadow run started (W-C) |

## 13. Open items (deferred to shadow measurement or to the user)

| item | who / when |
|---|---|
| Helius plan: `preconfSubscribe` + LaserStream need Professional (`docs/DECISIONS.md:183-185`); the shadow's first half runs WS-only | user |
| Frankfurt box order; the second half of shadow runs there (`runtime_and_safety.md:271-274`) | user |
| Program deploy (cold key, keypair generated at deploy time, decision 39 item 8) — needed by the sync test's "real program id" only as a constant | user |
| Relay tip-account lists per relay (`templates.md:386`) — config placeholders until then; `validate_relays` refuses a live config without them and `send_copies` refuses a placeholder tip outside shadow | user / Phase 3 |
| How pump initialises `BondingCurve` @82 (`is_cashback_coin`) at `create` / `create_v2` when `Global.is_cashback_enabled` = 1: `program/SPEC.md:601` says false (the argument is deprecated), the two open-curve fixtures carry 0 and `curve_cashback_EuorDTUi…` 1 — pin it with the T-C1 fresh-curve fixture and record it in `facts/templates.md` §6. Until then the lane-C seed is `false` and a SELL from a launch-seeded ctx is refused (`Refusal::SellOnLaunchCtx`): the lane-C sell is built from the real curve at s+5 | step 4 sync test |
| Pre-confirmation hit rate on our list per lane (status is always 1 under §3.2's request; statuses 0/2 need a second request form); whether one connection holds two subscriptions; `preprocessedSubscribe` as a stand-in (`streams.md:334-338`) | shadow (plan permitting) |
| The scorer must run (v1-capable, `--record-triggers`) beside the 24 h shadow for the §11 join — it is stopped by decision and never compiles while recording | user's go before W-C |
| The slot clock freezes with the streams (§3.6), so every slot-based timeout and deadline freezes with it; bounded only by the 60 s reconnect. A wall-clock estimate for live is undecided | Phase 3, before real SOL |
| ALT use by Axiom / Padre / mobile in raw frames (`terminals.md:349-350`) — `Discard(AltUnresolved)` share decides whether an ALT cache is built | shadow |
| Report-round `class` vs at-trigger `hot`: disagreement rate on live triggers (`list_and_engine.md:349`) — needs the scorer's `hot_now` field | shadow + scorer W-D |
| `MintUnchecked` skip rate (§4.4) and `DefaultAccountState` value encoding; `reclaim_wait_slots`, nonce-pool size (`NoNonce` count); post-completion valuation on the PumpSwap pool and time from `complete` to pool existence; `tracked_ata_source = Derived` rate | shadow |
| Slot-boundary lag vs the leader's clock; sub-slot protect reaction (`exits.md:297-298`); RPC pricing of `getTokenAccountsByOwner` / `getBalance`; `reqwest::Error` Display on 0.12 | shadow with LaserStream; step 1b |
| The engine keys of §5.7 (`buy_slippage_bps` … `min_trigger_lamports`, `lead_sell_lamports`) | engine owner, after the shadow distributions |
| v1 wire length 1,071 vs 1,072 (`crate_deps.md:330-331`); tonic `tls-webpki-roots` sufficiency; frame compression ratio and disk rate at live volume | step 4 sync test; step 4 compile; step 2 recording |
| **Pre-confirmation re-subscribe on a list change** is done by ending the session and subscribing again (`ws::DynamicInclude`), not by §3.2's "second subscribe, then unsubscribe the old id": after the ack every text frame on that socket is a data record, so a second reply would have to be re-parsed out of the data path. Cost: one honest `gap` on the preconf stream per list change (§3.4 voids the windows it overlaps). The in-session path, and the `-32602` fallback, are owed before the preconf feed carries a live entry | step 3 / before Phase 3 |
| **`LaunchArgs.is_holder_reward` is `None` on a pre-confirmation frame** (a raw frame carries no `CreateEvent`, `terminals.md:98`); it is filled from the frame's own event on the WS feed (`ingest::detect_and_log`). §5 item 4 refuses `Some(true)` as `HolderRewardLaunch`; the decision engine must **also refuse `None`** for a lane-C BUY (fail-closed: the curve creator of a holder-reward coin is `PDA(PUMP,["holder-rewards", mint])`, `program/SPEC.md:598`, so a wrong `creator_vault` would be derived). [deviation, §4.2: the `create_v2` trailing OptionBool is `is_cashback_enabled` in the IDL (`pumpfunbondingcurve_idl:2446-2451`), not the holder-reward flag; `LaunchArgs` carries both] | **SUPERSEDED by DECISIONS 52, 2026-09-19** — the premise was wrong: the flag IS in the `create_v2` argument list (`program/SPEC.md:1033`; the IDL's trailing args are `is_cashback_enabled` OptionBool, `creator_fee_bps` OptionU64, `is_holder_reward` OptionBool — `LaunchArgs` carries all three), so a pre-confirmation frame carries it and `tier2::create_tail` parses it, mapping exhausted bytes to `Some(false)`. `decide::decide` §5 item 4 now refuses `None` ALONE; `Some(true)` trades, with `creator = PDA(PUMP,["holder-rewards", mint])` (`LaunchArgs::curve_creator`, `wire::holder_rewards`), pinned on the real binary by **T-B9h** (`program/svm-tests/tests/holder_reward.rs`) and cross-checked live against the mint's own `CreateEvent` (counters `holder_flag_*`, alarm `holder_flag_mismatch`, `hr c/m/u` on the status line). Tests `only_an_undecoded_holder_reward_flag_is_refused`, `holder_reward_is_parsed_from_the_create_v2_arguments`, `holder_reward_parse_is_checked_against_the_create_event`, `holder_reward_fee_is_a_redirect` |
| **`list.max_age_s`** (a snapshot older than the age stops new BUYs, §9.6) is enforced by the decision engine: step 2's `record` reloads the list and counts failures (`run_summary.list.reload_failures`, `counters.list_reloads`), but nothing stops on a stale snapshot because nothing buys yet | **DONE** (step 3, `DecideCtx.list_stale` → `SkipReason::ListStale`, a reason of its own; test `stale_list_stops_new_buys`) |

## 14. Review log (2026-09-19, W-A adversarial review: 19 findings applied, 0 rejected; 24 minors: 23 applied, 1 folded)

Every finding was checked against its cited source before the edit; the source line is named in the section it changed.
- **Applied** fee_recipient never from the trigger's `ta[1]` (Axiom ta[1] = user, `axiom_verified.json:82`; Padre/v2/mobile differ) → `Global.fee_recipients` rotated, mayhem skipped + re-asserted (§5 item 4, §6.1, §6.3).
- **Applied** `sol_live` bracket split by arm type: ticks/ladder/protect `end(k−1)..end(k)`, flow/green `end(k)..end(k+1)` (`exits.md:218-228`, `program/SPEC.md:678-680`); §7.1 and §11 cite the same convention (§2 `Sale`, §8.3).
- **Applied** `Trigger.lead_token_account` per terminal row (direct/GMGN 5, v2 & mobile 14, Padre 15, Axiom 13; `program/SPEC.md:167`), ATA only as a recorded fallback (§2, §4.3, §6.1).
- **Applied** fill position: template at 0, every paper figure re-valued at `positions["1"]` in the join, adoption there (`list_and_engine.md:205-209, 285`) (§5 item 6, §8.3, §10.8, §11).
- **Applied** lane-W population gates: curve-side amount ≥ floor, `real_sol ≤ 60 SOL`, mayhem, self-buy (`scorer/src/engine.rs:7-9, 1799-1805`) (§2 `SkipReason`, §5 item 4).
- **Applied** lane C: `CurveState` seeded from `Global.initial_*` + `LaunchArgs`, `FeeConfig` tier, holder-reward / mayhem / non-SOL / dust-dev-buy refusals (`program/SPEC.md:598-608`, `config.rs:388-395`) (§4.2, §5, §6.1, §6.3).
- **Applied** `failed_copy_fees_sol_per_hour` in `Risk` and the cap min; counting basis of `max_sol_per_hour`; absent risk block fatal (`runtime_and_safety.md:55-62, 236`) (§2, §5 step 9, §7.4).
- **Applied** `provisional: bool` on `EngineKeysPinned` and `TemplateRecord`; builder assert `!(provisional && !shadow)`; `shadow = false` needs `keys_missing` empty (§2, §5 step 8, §6.3, §9.5).
- **Applied** closed `RpcMethod` enum (+ `getBalance`), string test for `sendTransaction`/`simulateTransaction`/`sendBundle` (§0, §3.2, §10.6).
- **Applied** `Open --gap--> Selling{GapUnknown}` unless lead/creator balances hold; "every cached mint is stale after a gap" (§3.4, §7.4, §10.7).
- **Applied** `Trigger.tokens_out`; R1 from the token amount when `size_exact == false` (`templates.md:184-185`); `SizeIsBound` (§2, §4.3, §5 items 4/6, §10.2).
- **Applied** 215 → `Paused{Frozen215}`, no further send (`program/src/error.rs:37-38`); the fallback path bounded by the failed-copy cap (§7.4).
- **Applied** one `redact()` for every transport error, `reqwest::Error::without_url()` [open on 0.12], leak test injects a failing request (§3.2, §9.7, §10.10).
- **Applied** `!cfg!(feature = "live") && !mode.shadow` → fatal; signed bytes on disk only from the shadow key; `getBalance` listed (§0, §3.2, §9.5, §9.7, §10.10).
- **Applied** config = one JSON file via `serde_json`; no `toml` crate (`crate_deps.md:183-227`), no clap/TOML merge (§1, §9.5, §12).
- **Applied** one exit evaluator: paper arms are `ExitSpecPinned` values into §8.2; `paper.rs` holds no rule; `Ladder` is the one extra base (§1, §2, §8.2, §8.3, §10.7).
- **Applied** one ladder (`hold6` = `ladder_D`), L40/L35/L30 dropped; ladders never adoption candidates (decision 37, `DECISIONS.md:175`) (§8.3, §11).
- **Applied** `wincode::deserialize` for every frame in Phase 2; the hand parser and its equality property deferred to Phase 4 (`crate_deps.md:102-104, 159-161`) (§1, §4.1, §10.1, §12).
- **Applied** step 1a (harness compile, own log line) split out; `paper` + §10.8 moved to step 4; tests listed per step (§12).
- **Minors applied**: preconf status always 1 under the request (`streams.md:120-121`) and no silence reconnect on that feed (§2, §3.2, §11, §13); fallback from send 3 = `sends ≥ 2` (`program/SPEC.md:938-939`); bound sizes cross-checked as `≤` (§4.5, §11); Axiom R1 within ±1 (§11); `SellingAmm` 215 / 6053 rows (§7.4); `CuPrice` µlamports/CU conversion (§6.1); k = 0 interrupt sent at s+1 (§7.4); 212 re-issue only after the lead's buy is confirmed (`program/SPEC.md:831`) (§7.2); reclaim zero-status path and live `tokens_confirmed` source (§7.1, §7.3); non-trade pump ixs `Ignore(NonTrade)` (§4.3); RPC pricing of two methods marked [open], backbone unsubscribed after a live credit stop (§3.2, §3.5); intent checkpointed before send, `id`/`seed` generation defined (§2, §7.6); shadow seed per install, not public, funded key = alarm not fatal (§6.5, §7.5); exact seed set, no bloom (§6.3); v1 record every 50th intent (§6.1); features reduced to `laserstream` + `live` (§12); `BUILD_UNIX` instead of a git hash (§1, §3.3); `Terminal::Router(Pubkey)` (§2, §4.3); `flow_others_lam` / `sol_live_early` removed (§2, §8.3); list reload failure and one meter / two thresholds (§3.5, §9.6); scorer-run precondition and slot-clock freeze declared (§11, §13).
- **Folded**: "§10.11 writes signed bytes vs §9.7" is the same fix as the default-build finding above (§9.7 now states the shadow-key-only rule).

## 15. Review log (2026-10-03, the whole-system review — `docs/REVIEW_2026-10-03.md`)

Rules this file states that the review changed or made true; the batch logs are `docs/review_2026-10-03/fixes/`, the
decision is `docs/DECISIONS.md` 94. Where a section above disagrees with a line here, this line is the newer.

- **§3.4 reconnect and gap.** LaserStream's reconnect delay resets after a healthy session (60 s of data); a record or a
  gap marker lost to a full channel owes a gap before the next record; after a backbone reconnect the gap carries the
  server's current slot (`through_slot`, one `getSlot`) and every trigger up to it is void — a replayed trigger is never
  bought; a failed read voids an estimated span. An unchanged address set never re-subscribes a trigger feed; an empty
  list is never subscribed (the last non-empty set is kept, alarm `follow_list_empty`).
- **§3.2 / §5 the outcome rule.** `streams.act_without_outcome` is a bool or four cells — `bam_preconf` / `shreds` × lane
  `C` / `W` (`outcome.rs`); a config that sends refused any cell that was on until 2026-10-04, when the user decided to
  act on the first sight of every trigger (DECISIONS 98; the live config sets all four); counters per cell (`sightings_first_by_cell`,
  `sighting_lead_ms_by_cell`, `sightings_false_by_cell`, `sightings_unjudged_by_cell` for windows that overlap a backbone gap).
- **§4.3 Padre.** `Route` with a platform fee (u16 at `len-5` = 100 bps): three more accounts (39 buy / 36 sell), buy size
  = `declared − ⌊declared·bps/10⁴⌋`; any other rate is `unknown` (`bot/facts/padre_route.md`, "The fee form"). The Padre ring
  answers `duplicate` only for another transaction of an intent already DECIDED; the decided transaction on a second feed is
  a `duplicate_feed` like any terminal's. The drift alarm has an absolute floor (`decode_floor`: ≥ 10 `layout_drift` /
  `unknown` discards and a decode share under 50%), which does not wait for the hour.
- **§5 decision.** The list's age counts from the file's `generated_at`; live skips `TriggerStale` at `now ≥ trigger slot +
  deadline_offset_slots` (the slot the build refuses); `risk.credits_per_day` reads the credit meter; the hourly cap is
  charged the size plus the costliest single copy (one nonce: one copy can pay); the shadow's would-be veto uses the
  clamped size; a creator whose list entry says `consistent: false` does not act.
- **§6.4 the classifier is wired** (`runtime/verdicts.rs`): live verdicts are read at their instruction index. A guard
  template-bug code on a buy writes KILL and raises a level-4 alarm; a sell's verdict is the most severe across its copies;
  215 pauses `Frozen215`; 201–204 / 213 / 221 / 222 / 224–226 and the CURVE's 6004 pause `TemplateBug(code)`; 6004 widens
  only on the AMM sell; `Custom(0)` at `InitializeAccount3` is not `seeded_in_use`.
- **§6.7 the nonce pool.** Observations are ordered by slot (a stale read never rolls a value back); a read's reply steps
  only the intent that asked; the lease takes the nonce freed longest ago; a BUY that resolves drops its RECLAIM, and an
  overdue RECLAIM re-reads its nonce before a re-send.
- **§7.2–§7.5 the live book.** A landed BUY's fill is fetched again once a slot and, after four failures, booked from the
  seeded account's balance (`fill_source: seeded_balance`); each own-transaction signature is applied once; `leave_halt`
  re-opens a `Selling` position that has no sell intent left; the first orphan sweep runs at start; a position booked
  without a fill takes its reserves from the cache or a curve read; a mint with no pump curve pauses `NoCurve`; one holder
  keeping `max_open_positions` for more than 150 slots while triggers are refused raises `cap_held` (level 4).
- **§9 operations.** A LIVE run refuses to start while `<paths.out_dir>/KILL` or `HALT` exists (every drain leaves a KILL),
  on a hot core that is not isolated, or on a core another bot holds; the stall watchdog's own KILL is lifted after 30 s of
  backbone frames (not after the third in a run); relay minimums are checked for every send kind; `--version` carries the
  commit; `hft-bot probe-lanes` is the stale-nonce probe (`relay/probe.rs`).
- **§5 step 9, §6.7, §7.2 more than one open position (2026-10-04, batch 8b — `docs/review_2026-10-03/fixes/batch8b_multi_position.md`).**
  A buy is sized and vetoed against the hot key's balance LESS what the BUYs in flight have committed (each one's size plus
  one buy's cost; the reserve is held once). The loss stop is `(start balance + the principal out when it was read) −
  (balance + open principal + the sizes of landed BUYs whose fill is still being fetched)`: a BUY that has not landed adds
  nothing back, and a BUY booked without its own frame (a fetched fill, the seeded balance) takes its delta (its size) off
  the balance when it is booked and the balance is read again. `risk.max_positions_per_mint` (config, default 1, 1..=`max_open_positions`): a trigger on a coin that already
  carries that many positions of ours — open, selling, or a BUY in flight — is `Skip(mint_held)`, live and shadow alike,
  ahead of the caps. `cap_held` (level 4) is raised once per holder that has kept its slot for more than 150 slots, at the
  boundary, whether or not the cap is full. A live config carries at least `risk.max_open_positions` nonce accounts
  (`NoncePoolBelowPositions`, at the start, in `check-config` and in `probe-lanes`), and the start refuses an installed
  pool below two or below the effective cap.
