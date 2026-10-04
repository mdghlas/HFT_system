//! One JSON config file + `clap` flags (bot/SPEC.md §1, §9.5; the key set of
//! `bot/facts/runtime_and_safety.md:212-250` transcribed to JSON), `validate()` (each rule a
//! named unit test), `prepare_dirs()`, `load_api_key()` (copied from
//! `scorer/src/config.rs:931-957`), `redact()` and `config_effective.json`.
//!
//! No value here moves money: sizes, floors, tips and CU limits come from the engine JSON
//! (step 3, `engine_json.rs`).  The config can only TIGHTEN the engine's risk caps (§5 step 9).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

pub use crate::outcome::{ActWithoutOutcome, LaneSwitch, OutcomeCell, OutcomeCells};
use crate::wire::{parse_pubkey, WireError};

// ------------------------------------------------------------------ the CLI (SPEC §1)

/// `clap` carries only `--config`, `--replay` and `--pace` (SPEC §1) plus the two commands of
/// step 1b; the run mode itself arrives with `main` in step 3.
#[derive(Debug, Parser)]
#[command(name = "hft-bot", version = crate::BOT_VERSION, about = "pump.fun copy-trading bot — Phase 2 shadow (sends nothing)")]
pub struct Cli {
    /// the one JSON config file
    #[arg(long, default_value = "bot/config.json")]
    pub config: PathBuf,
    /// replay these `.hftf(.gz)` frame files instead of live streams (step 2)
    #[arg(long)]
    pub replay: Vec<PathBuf>,
    /// replay pacing: fast | slot | wall (step 2)
    #[arg(long, default_value = "fast")]
    pub pace: String,
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// parse + validate a config file (exit 0 valid, 2 fatal); creates nothing
    CheckConfig { file: PathBuf },
    /// subscribe live (WS; `--preconf` adds the pre-confirmation feed), record every frame,
    /// run the detector, write `triggers_<stamp>.jsonl` + `counters.json` under `--out`
    Record {
        #[arg(long)]
        duration_s: u64,
        #[arg(long)]
        out: PathBuf,
        /// the follow list to watch (a copy; never the archive's file).  Default: `paths.follow_list`
        #[arg(long)]
        list: Option<PathBuf>,
        /// the Enhanced WebSocket endpoint WITHOUT the key.  Default: `streams.ws.url`
        #[arg(long)]
        ws_url: Option<String>,
        /// the pre-confirmation endpoint WITHOUT the key.  Default: `streams.preconf.url`
        #[arg(long)]
        preconf_url: Option<String>,
        /// also subscribe `preconfSubscribe` on the list (Professional plan; 10 credits per
        /// message); implied by `streams.preconf.enabled`
        #[arg(long)]
        preconf: bool,
        /// default: `streams.channel_capacity`
        #[arg(long)]
        channel_capacity: Option<usize>,
        /// frame files kept per stream (0 = all).  Default: `streams.record_keep` (48, §3.3)
        #[arg(long)]
        record_keep: Option<u32>,
    },
    /// the shadow run (SPEC §9.6): the full pipeline — streams, detector, decision engine,
    /// landing (recorded, never sent), position book, exit loops, metrics socket, status line.
    Run {
        /// stop after this many seconds (0 = until SIGINT / SIGTERM)
        #[arg(long, default_value_t = 0)]
        duration_s: u64,
        /// the run directory (frames, decisions, intents, counters, run_summary)
        #[arg(long)]
        out: PathBuf,
        /// the follow list to watch.  Default: `paths.follow_list`
        #[arg(long)]
        list: Option<PathBuf>,
        /// the Enhanced WebSocket endpoint WITHOUT the key.  Default: `streams.ws.url`
        #[arg(long)]
        ws_url: Option<String>,
        #[arg(long)]
        channel_capacity: Option<usize>,
        #[arg(long)]
        record_keep: Option<u32>,
    },
    /// replay `.hftf(.gz)` files through the same pipeline; `--pace fast | slot | slot=<N>ms`
    Replay {
        #[arg(long, default_value = "fast")]
        pace: String,
        #[arg(long)]
        out: PathBuf,
        /// the list to start from when the files carry no kind-6 snapshot
        #[arg(long)]
        list: Option<PathBuf>,
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// the shred feed on its own (2026-10-03): listen on the seat's UDP port (or replay a
    /// capture, or run the loopback self-test), deshred, report — and, with `--check-blocks`,
    /// compare what was read with `getBlock`.  No follow list, nothing sent, nothing decided.
    ShredProbe {
        /// the UDP address to listen on.  Default: `streams.shreds.bind`
        #[arg(long)]
        bind: Option<String>,
        /// how long to listen
        #[arg(long, default_value_t = 30)]
        seconds: u64,
        /// read datagrams from a capture file instead of the socket
        #[arg(long)]
        replay: Option<PathBuf>,
        /// write every datagram received to this file (a capture `--replay` reads back)
        #[arg(long)]
        capture: Option<PathBuf>,
        /// stop writing the capture at this size
        #[arg(long, default_value_t = 256)]
        capture_mb: u64,
        /// take shreds without the leader's signature (a capture without leaders; never a port
        /// that is open to the network)
        #[arg(long)]
        no_verify: bool,
        /// after the run, compare up to this many whole slots with `getBlock` (one credit each)
        #[arg(long, default_value_t = 0)]
        check_blocks: usize,
        /// send self-made shreds to the port over the loopback and check they are read back
        #[arg(long)]
        selftest: bool,
        /// time the deshredder alone, in memory, on self-made slots
        #[arg(long)]
        bench: bool,
        /// the layout of self-made shreds: `agave43`, `agave44` or `firedancer`
        #[arg(long, default_value = "agave43")]
        layout: String,
        /// write the report as JSON here as well
        #[arg(long)]
        json: Option<PathBuf>,
        /// write every signature read, per slot with its block index where known, to this file
        #[arg(long)]
        dump_sigs: Option<PathBuf>,
    },
    /// which feed shows a transaction first (2026-10-03): run feeds side by side on every
    /// transaction of a program and report, per pair, the share one led on and by how many
    /// milliseconds.  Decides nothing; reads the follow list only with `--with-list`.
    FeedLead {
        #[arg(long, default_value_t = 120)]
        seconds: u64,
        /// feeds to run, in report order; the last is the reference: `shred`, `preconf`,
        /// `preproc`, `laser`, `ws`
        #[arg(long, value_delimiter = ',', default_value = "preproc,ws")]
        feeds: Vec<String>,
        /// the program whose transactions are compared: `pump`, `pamm` or an address
        #[arg(long, default_value = "pump")]
        program: String,
        /// write the report as JSON here as well
        #[arg(long)]
        json: Option<PathBuf>,
        /// filter the pre-confirmation and decoded-shred feeds by the follow list
        /// (`paths.follow_list`) and the config's own `require_programs` / `require_any` /
        /// `exclude`, as a run does, instead of asking for the whole program — the subscription a
        /// run sends is the one whose lead matters
        #[arg(long)]
        with_list: bool,
        /// write one line per sighting — `feed,recv_unix_ns,signature` — to this file (to compare
        /// two processes' stamps of the same transaction)
        #[arg(long)]
        dump: Option<PathBuf>,
    },
    /// the stale-nonce lane probe: a BUY copy that can never land, through every send lane of a
    /// LIVE config (no SOL; needs a build with `--features live`)
    ///
    /// Every lane a live run of `--config` sends through gets two copies per envelope, built by
    /// the bot's own BUY builder with that lane's tip account, tip and priority, and sent through
    /// the lane's own client.  Each copy is a durable-nonce transaction whose nonce value is one
    /// the nonce account does not hold and can never hold, so the slot's leader rejects it before
    /// any fee (no SOL moves, nothing enters a block); its guard deadline is 1,000 slots in the
    /// past as a second layer.  The rows say, per lane and envelope, what the relay answered:
    /// accepted, refused_after_parse (a refusal that names what the probe made wrong with the
    /// copy — the blockhash or the nonce: the wire, the key and the format are proven), or failed.
    ///
    /// Without `--yes` it reads the chain (about 9 credits), builds and checks every copy, prints
    /// the plan and the result of every safety check, and sends nothing.  It needs the hot key,
    /// the relay keys, and one nonce account of `keys.nonce_pool`; the bot must not be running
    /// (a KILL or HALT file does not matter: the probe is not a run).
    ///
    /// Exit codes: 0 every lane accepted or refused after parse (dry run: every check passed);
    /// 1 at least one lane failed; 2 a bad flag or an unreadable file; 3 a safety check refused,
    /// nothing was sent; 4 ALARM, the nonce account moved during the probe.
    ///
    /// Example: hft-bot --config bot/config.live_tiers.json probe-lanes --mint <a live pump mint> --yes
    ProbeLanes {
        /// a live pump.fun coin whose curve has not completed: the copies are built for it (read,
        /// never bought)
        #[arg(long)]
        mint: String,
        /// the nonce account the copies name.  Default: the first of `keys.nonce_pool`
        #[arg(long)]
        nonce_account: Option<String>,
        /// probe only these lanes, by lane name (`node1_fra`, `helius_sender_fra/swqos`,
        /// `jito_fra/bundle`, …).  Default: every lane of the config
        #[arg(long, value_delimiter = ',')]
        lanes: Vec<String>,
        /// the envelopes to send: `legacy`, `v1`.  The v1 rows are the evidence
        /// `relays.<name>.accepts_v1` needs
        #[arg(long, value_delimiter = ',', default_value = "legacy,v1")]
        envelopes: Vec<String>,
        /// where the rows go: `probe_<stamp>.jsonl`, `summary_<stamp>.json`,
        /// `accepts_v1.suggested.json`
        #[arg(long, default_value = "bot/out_probe_lanes")]
        out: PathBuf,
        /// send.  Without it: the plan and every safety check, nothing sent
        #[arg(long)]
        yes: bool,
    },
}

// ------------------------------------------------------------------ the file

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// free text for the operator (`_comment`); ignored by the bot
    #[serde(default, rename = "_comment", skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    pub mode: Mode,
    pub paths: Paths,
    pub streams: Streams,
    /// no serde defaults: an absent block or cap key is a fatal load error (SPEC §2 `Risk`)
    pub risk: Risk,
    pub keys: Keys,
    /// per relay: the tip-account list (`tip_accounts`, rotated by `intent_id`); empty in this tree
    #[serde(default)]
    pub relays: BTreeMap<String, RelayCfg>,
    #[serde(default)]
    pub landing: LandingCfg,
    #[serde(default)]
    pub list: ListCfg,
    #[serde(default)]
    pub ops: Ops,
    /// the address-lookup-table cache (DECISIONS 46)
    #[serde(default)]
    pub alt: AltCfg,
    /// the drift alarm and its decode kit (DECISIONS 49(a), 50(e))
    #[serde(default)]
    pub drift: crate::drift::DriftCfg,
    /// which paper ("shadow") arms run beside the bot's own exit (review batch 9, 2026-10-04);
    /// every switch is on when the file does not say
    #[serde(default)]
    pub paper: PaperCfg,
}

/// The paper arms' switches (`docs/TUI_SPEC.md` §2.1, "Shadow arms beside the live run").
/// Nothing here can move money: a paper arm builds, signs and sends nothing.  The first three
/// default ON — what every run did while there was no switch; `age_out` (review batch 10)
/// defaults ON too and ADDS rows (`paper_age_out`), leaving every other row as it was.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PaperCfg {
    #[serde(default)]
    pub arms: PaperArms,
    /// the late-default paper copies: a default-size paper entry on a trigger the detector
    /// refused and the backbone later showed to be a buy (DECISIONS 49(b)); valued by the study
    /// arms, so it needs `arms.study`
    #[serde(default = "d_true")]
    pub late_default: bool,
    /// the age-out paper copies (review batch 10, 2026-10-04; DECISIONS 97(a)): a lane-W trigger
    /// `decide` skips ONLY for the coin's age — age unknown, or the coin older than the engine
    /// row's window — opens the paper position an acted trigger would (`paper_age_out` rows);
    /// valued by the study arms, so it needs `arms.study`.  The engine's window does not change
    #[serde(default = "d_true")]
    pub age_out: bool,
}

/// Which arm families value a paper position — on every acted trigger (the study's fill at 1
/// and 3 SOL) and, in a live run, on each of our own landed buys.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PaperArms {
    /// the study's ten (flip, hold5, hold6, flow_all, green1 × protect off / on; SPEC §8.3)
    #[serde(default = "d_true")]
    pub study: bool,
    /// the reversed target's schedules and his conditional hold (seventeen arms, protect off);
    /// read against the engine's own exit, which is a study arm, so it needs `study`
    #[serde(default = "d_true")]
    pub target: bool,
}

impl Default for PaperArms {
    fn default() -> Self {
        Self { study: true, target: true }
    }
}

impl Default for PaperCfg {
    fn default() -> Self {
        Self { arms: PaperArms::default(), late_default: true, age_out: true }
    }
}

impl PaperCfg {
    /// The switches as the paper book takes them.
    pub fn arm_switches(&self) -> crate::paper::ArmSwitches {
        crate::paper::ArmSwitches { study: self.arms.study, target: self.arms.target }
    }

    /// The line `check-config` and the start print: which families are on, and how many arms.
    pub fn summary(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        let n = crate::paper::arms_for(self.arm_switches(), 0, 0, crate::paper::HORIZON_K).len();
        format!(
            "study arms {} (paper.arms.study), the target's arms {} (paper.arms.target), late-default copies {} (paper.late_default), copies of lane-W triggers skipped only for the coin's age {} (paper.age_out) — {n} arms on every acted trigger{}",
            on(self.arms.study),
            on(self.arms.target),
            on(self.late_default),
            on(self.age_out),
            if n == 0 {
                ": no paper position is opened"
            } else if self.age_out {
                " at 1 and 3 SOL, on each age-out copy, and on each of our own landed buys in a live run"
            } else {
                " at 1 and 3 SOL, and on each of our own landed buys in a live run"
            }
        )
    }
}

/// The ALT cache's settings (DECISIONS 46).  Nothing here moves money; the one number that could
/// matter — the refresh cadence — is a credit cost, not a trading constant: `getMultipleAccounts`
/// is 1 credit for ≤ 100 keys, so 30 s is 2,880 credits/day = 0.3% of the shadow budget
/// (`bot/facts/lookup_tables.md:124-127`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AltCfg {
    /// false → every ALT-bearing transaction is discarded exactly as before decision 46
    #[serde(default = "d_alt_enabled")]
    pub enabled: bool,
    /// how often the off-hot-path fetcher asks for the tables on its work list
    #[serde(default = "d_alt_refresh_s")]
    pub refresh_s: u64,
    /// at most this many table keys per `getMultipleAccounts` (the RPC's own cap is 100)
    #[serde(default = "d_alt_batch")]
    pub batch: usize,
    /// a JSON array of `{"table", "addresses"}` loaded at start-up, so an OFFLINE replay and every
    /// test have a deterministic cache without a network call
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed_path: Option<PathBuf>,
}

fn d_alt_enabled() -> bool {
    true
}
fn d_alt_refresh_s() -> u64 {
    30
}
fn d_alt_batch() -> usize {
    100
}

impl Default for AltCfg {
    fn default() -> Self {
        Self { enabled: d_alt_enabled(), refresh_s: d_alt_refresh_s(), batch: d_alt_batch(), seed_path: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    /// false only in a `--features live` build (Phase 4), after the user's go at the gate
    pub shadow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Paths {
    pub follow_list: PathBuf,
    pub engine_json: PathBuf,
    /// book.json, nonces.json, meter.json, decisions_<stamp>.jsonl, hft-bot.sock, KILL/HALT, config_effective.json
    pub out_dir: PathBuf,
    pub log_dir: PathBuf,
    /// raw frames per stream, rotate 1 h, gzip, keep 48 (SPEC §3.3)
    pub recorder_dir: PathBuf,
}

/// The file under `paths.out_dir` a run holds an exclusive `flock` on for as long as it lives
/// (`main.rs` `lock_out_dir`: one process per out_dir).  The stale-nonce probe takes the same lock
/// for its round, so it never runs beside a bot on that folder and no bot starts under it
/// (`relay/probe`).
pub const OUT_DIR_LOCK_FILE: &str = ".hft-bot.lock";

/// The metrics socket under `paths.out_dir` (`metrics::SocketWriter`): bound while a run lives.
pub const METRICS_SOCKET_FILE: &str = "hft-bot.sock";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StreamEndpoint {
    pub enabled: bool,
    /// the endpoint WITHOUT the key: the key is appended at connect time and never written
    pub url: String,
    /// pre-confirmation only (2026-09-21): the Gatekeeper's `regionInclude` — empty = the field is
    /// OMITTED and every region streams ("transactions without region information are dropped
    /// when this is set", `bot/facts/streams.md:120`).  Was hard-coded to fra+ams; for the
    /// landing test every region counts, because the deadline is trigger_slot + 1 and a preconf
    /// from a far leader still lands in the next slot.  The region is where Helius took the
    /// transaction in (a Helius preconfirmation) or the BAM endpoint that emitted it; it is NOT
    /// in the message ("a subscription filter rather than a payload field", helius.dev, read
    /// 2026-10-03 — corrected: this comment used to say the region was recorded per message).
    /// The filter changes no message's speed, only which leaders' slots are seen early: on
    /// 2026-10-03 fra + ams held 49% of the covered stake, and the trial saw 12% of listed
    /// buys first with fra + ams against 25–44% with every region (DECISIONS 70, 91(p)).
    /// Leave it empty unless a region is measured to bring only late duplicates.
    #[serde(default)]
    pub regions: Vec<String>,
    /// pre-confirmation only: `includeBam` — BAM preconfirmations (Jito's block engine; ~34% of
    /// stake at launch) carry no execution status and bill separately; off by default, switched
    /// on for an A/B inside the shadow window when coverage is short.
    #[serde(default)]
    pub include_bam: bool,
    /// pre-confirmation only (2026-09-22): subscribe the list's WALLETS only — a creator's
    /// address is an account in every trade of every coin they launched, so including creators
    /// streams strangers' trades at 10 credits each (measured: 12 msg/s with BAM on).  Lane C
    /// triggers then arrive on the backbone only.
    #[serde(default)]
    pub wallets_only: bool,
    /// pre-confirmation only (2026-09-22): the list CLASSES to subscribe (`hot`, `neutral`,
    /// `strict`, `good`, `strong`); empty = every class.  Measured on the box: 500 addresses with
    /// BAM on = 13–19 messages/s ≈ 600k credits/h; the acting classes only cut it to what the
    /// trial's budget carries.
    #[serde(default)]
    pub classes: Vec<String>,
    /// pre-confirmation only (2026-09-22): `accountRequired` — the transaction must reference ALL
    /// of these (Helius: "must reference all of these accounts", ALT-loaded accounts matched
    /// server-side).  `["pump"]` restricts the feed to pump.fun trades of the listed wallets: measured
    /// on the box, only ~7% of the listed wallets' transactions touch pump.fun at all (token-2022 /
    /// system / other routers are the rest), each billed at 10 credits.
    #[serde(default)]
    pub require_programs: Vec<String>,
    /// pre-confirmation only (2026-10-03, DECISIONS 91): send the follow list as `signerInclude`
    /// ("the transaction must be signed by at least one of these accounts") instead of
    /// `accountInclude` ("must reference at least one").  The detector acts on a listed SIGNER,
    /// so with `false` the feed bills 10 credits for every transaction that merely names a listed
    /// address (a creator is named in every trade of its coins).  In the trial's window ~98% of
    /// the billed messages were not a listed wallet's pump trade (DECISIONS 70); `require_programs`
    /// removes the non-pump ones, this the merely-named ones.  The one trigger without a listed
    /// signer, a launch that names a listed creator in its instruction data, is matched by
    /// neither filter (the creator is not an account of that transaction); the shred tier and the
    /// backbone see it.  `false` keeps the request every earlier run sent.
    #[serde(default)]
    pub match_signer: bool,
    /// pre-confirmation only (2026-10-03, DECISIONS 91(n)): `accountInclude` — the transaction must
    /// ALSO reference at least one of these.  Usable only with `match_signer` (the list is then in
    /// `signerInclude` and `accountInclude` is free).  `["pump_buy", "pump_create"]` keeps a listed
    /// signer's pump BUYS and LAUNCHES and drops its sells and every other pump instruction — the
    /// two things the bot acts on (exits are by time, never on the lead's sell).
    #[serde(default)]
    pub require_any: Vec<String>,
    /// pre-confirmation only: `accountExclude` — drop a transaction that references any of these
    /// (a program the detector can never act on: its frames would be billed and discarded)
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// The pre-confirmation filters as keys: `(accountRequired, accountInclude, accountExclude)`.
pub type PreconfFilters = (Vec<Pubkey>, Vec<Pubkey>, Vec<Pubkey>);

impl StreamEndpoint {
    /// `require_programs`, `require_any`, `exclude` as keys, each checked by name.
    pub fn preconf_filters(&self) -> Result<PreconfFilters, ConfigError> {
        Ok((
            programs_of(&self.require_programs, "streams.preconf.require_programs")?,
            programs_of(&self.require_any, "streams.preconf.require_any")?,
            programs_of(&self.exclude, "streams.preconf.exclude")?,
        ))
    }
}

/// Helius Shred Delivery: raw shreds over UDP, deshredded by the bot (`streams/shred`,
/// 2026-10-03, DECISIONS 91).  The second trigger tier: it shows a listed wallet's transaction
/// on EVERY leader's slot, where the pre-confirmation feed covers about half of them, and it
/// shows it before LaserStream's `processed` copy.  It carries no outcome: a transaction read
/// out of a shred has been executed by the leader, and whether it succeeded is not in the shred.
///
/// The seat is bought per IP in the Helius dashboard ($1,000 a month, $800 on a Professional
/// plan) and sends to the `IP:PORT` entered there; `bind` is that port on this box.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ShredsCfg {
    #[serde(default)]
    pub enabled: bool,
    /// the UDP address to listen on: the port registered on the seat
    #[serde(default = "d_shred_bind")]
    pub bind: String,
    /// source IPs datagrams are accepted from; empty = any.  The leader's signature on every
    /// erasure set is the authentication either way — this only spares the checks for strangers.
    #[serde(default)]
    pub allowed_sources: Vec<String>,
    /// `leader`: an erasure set is taken only when its Merkle root carries the slot leader's
    /// signature (the leaders come from `getSlotLeaders` on `streams.backfill.url`).  `off`: no
    /// signature check — a capture file or a private link, never an open port.
    #[serde(default = "d_shred_verify")]
    pub verify: String,
    /// check the listed signer's own signature on a transaction before the bot sees it
    #[serde(default = "d_true")]
    pub verify_tx_signature: bool,
    /// a transaction is handed over only when it can touch one of these: `pump`, `pamm`, or an
    /// address (the pre-confirmation feed's `require_programs`, applied here)
    #[serde(default = "d_ws_programs")]
    pub require_programs: Vec<String>,
    /// the list's wallets only (as `streams.preconf.wallets_only`)
    #[serde(default)]
    pub wallets_only: bool,
    /// the list classes handed over; empty = every class
    #[serde(default)]
    pub classes: Vec<String>,
    /// pin the receive thread to this core; −1 = no pinning.  Never `ops.hot_core`.
    #[serde(default = "d_no_core")]
    pub core: i32,
    /// the socket's receive buffer.  The kernel grants at most `net.core.rmem_max`; the grant is
    /// printed at start and written to `counters.json` (`shred.rcvbuf_bytes`).
    #[serde(default = "d_shred_rcvbuf")]
    pub rcvbuf_bytes: usize,
    /// poll the socket in a spin loop instead of sleeping in the kernel (its own isolated core)
    #[serde(default)]
    pub busy_spin: bool,
    /// slots kept at once (a slot is ≈ 267 ms since 2026-09-16)
    #[serde(default = "d_shred_slots")]
    pub max_slots: usize,
    /// 0 = any; else shreds of another shred version are dropped (mainnet: 50093 on 2026-10-03)
    #[serde(default)]
    pub shred_version: u16,
    /// an erasure set that can be rebuilt and is still missing data shreds is rebuilt after this
    /// long (0 = at once).  Set it from `shred-probe`'s `set_fill`: when a set's shreds arrive
    /// within a millisecond of each other, waiting is cheaper than rebuilding; when they are
    /// spread over several, rebuilding early gives the late shreds' transactions sooner
    #[serde(default = "d_shred_recover_us")]
    pub recover_after_us: u64,
    /// how often the leader window is refreshed (2 credits a refresh)
    #[serde(default = "d_shred_leader_refresh_s")]
    pub leader_refresh_s: u64,
    /// programs whose transactions are dropped in the receive thread (DECISIONS 91(r)): the raw
    /// feed sends every transaction of every block and costs nothing per message, so this saves
    /// the decision thread's work, not credits.  Same names as `require_programs`.
    #[serde(default)]
    pub exclude: Vec<String>,
}

fn d_suspend_slots() -> u64 {
    2_250
}
fn d_mute_after() -> u32 {
    100
}
fn d_mute_window() -> u64 {
    225
}
fn d_shred_bind() -> String {
    "0.0.0.0:20000".into()
}
fn d_shred_verify() -> String {
    "leader".into()
}
fn d_true() -> bool {
    true
}
fn d_no_core() -> i32 {
    -1
}
fn d_shred_rcvbuf() -> usize {
    64 << 20
}
fn d_shred_slots() -> usize {
    16
}
fn d_shred_recover_us() -> u64 {
    1_000
}
fn d_shred_leader_refresh_s() -> u64 {
    120
}

impl Default for ShredsCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: d_shred_bind(),
            allowed_sources: Vec::new(),
            verify: d_shred_verify(),
            verify_tx_signature: true,
            require_programs: d_ws_programs(),
            wallets_only: false,
            classes: Vec::new(),
            core: d_no_core(),
            rcvbuf_bytes: d_shred_rcvbuf(),
            busy_spin: false,
            max_slots: d_shred_slots(),
            shred_version: 0,
            recover_after_us: d_shred_recover_us(),
            leader_refresh_s: d_shred_leader_refresh_s(),
            exclude: Vec::new(),
        }
    }
}

impl ShredsCfg {
    pub fn bind_addr(&self) -> Result<std::net::SocketAddr, ConfigError> {
        self.bind.parse().map_err(|_| ConfigError::Range { field: "streams.shreds.bind", rule: "must be IP:PORT (the address the Helius seat sends to)" })
    }

    pub fn sources(&self) -> Result<Vec<std::net::IpAddr>, ConfigError> {
        self.allowed_sources.iter().map(|a| a.parse().map_err(|_| ConfigError::Range { field: "streams.shreds.allowed_sources", rule: "every entry must be an IP address" })).collect()
    }

    pub fn verifies_leader(&self) -> Result<bool, ConfigError> {
        match self.verify.as_str() {
            "leader" => Ok(true),
            "off" => Ok(false),
            _ => Err(ConfigError::Range { field: "streams.shreds.verify", rule: "must be \"leader\" or \"off\"" }),
        }
    }

    pub fn programs(&self) -> Result<Vec<Pubkey>, ConfigError> {
        programs_of(&self.require_programs, "streams.shreds.require_programs")
    }

    pub fn excluded(&self) -> Result<Vec<Pubkey>, ConfigError> {
        programs_of(&self.exclude, "streams.shreds.exclude")
    }

    fn validate(&self) -> Result<(), ConfigError> {
        self.bind_addr()?;
        self.sources()?;
        self.verifies_leader()?;
        self.programs()?;
        self.excluded()?;
        if self.max_slots < 2 || self.max_slots > 512 {
            return Err(ConfigError::Range { field: "streams.shreds.max_slots", rule: "must be 2..=512" });
        }
        if self.rcvbuf_bytes < 1 << 20 {
            return Err(ConfigError::Range { field: "streams.shreds.rcvbuf_bytes", rule: "must be ≥ 1 MiB (a busy slot is several megabytes of shreds)" });
        }
        if self.leader_refresh_s < 10 || self.leader_refresh_s > 900 {
            return Err(ConfigError::Range { field: "streams.shreds.leader_refresh_s", rule: "must be 10..=900 s (the window is 5,000 slots, about 22 minutes)" });
        }
        if self.recover_after_us > 1_000_000 {
            return Err(ConfigError::Range { field: "streams.shreds.recover_after_us", rule: "must be ≤ 1,000,000 µs" });
        }
        Ok(())
    }
}

/// Helius `preprocessedSubscribe`: the same shreds decoded by Helius and delivered over a
/// WebSocket, filtered server-side (2026-10-03, DECISIONS 91).  The shred tier without a seat:
/// every paid plan, 0.1 credits a message, no deshredding here — and later than raw shreds by
/// Helius's decode and a WebSocket hop.  Either this or `shreds` fills the slots the
/// pre-confirmation feed does not cover; both may run for a comparison.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PreprocCfg {
    #[serde(default)]
    pub enabled: bool,
    /// the endpoint WITHOUT the key (the Gatekeeper serves this method)
    #[serde(default = "d_preproc_url")]
    pub url: String,
    /// `accountRequired`: the transaction must reference all of these (`pump`, `pamm`, or an
    /// address); at least one of this and the list must be non-empty ("there is no unfiltered
    /// full stream")
    #[serde(default = "d_ws_programs")]
    pub require_programs: Vec<String>,
    #[serde(default)]
    pub wallets_only: bool,
    #[serde(default)]
    pub classes: Vec<String>,
    /// `accountExclude` (2026-10-03, DECISIONS 91(n)): drop a transaction that references any of these
    #[serde(default)]
    pub exclude: Vec<String>,
}

fn d_preproc_url() -> String {
    "wss://beta.helius-rpc.com".into()
}

impl Default for PreprocCfg {
    fn default() -> Self {
        Self { enabled: false, url: d_preproc_url(), require_programs: d_ws_programs(), wallets_only: false, classes: Vec::new(), exclude: Vec::new() }
    }
}

impl PreprocCfg {
    pub fn programs(&self) -> Result<Vec<Pubkey>, ConfigError> {
        programs_of(&self.require_programs, "streams.preprocessed.require_programs")
    }

    pub fn excluded(&self) -> Result<Vec<Pubkey>, ConfigError> {
        programs_of(&self.exclude, "streams.preprocessed.exclude")
    }
}

/// `pump`, `pamm`, `pump_buy`, `pump_create` or a base58 address, in the config's order; an
/// unknown name is a fatal config error (it would silently narrow or widen a feed).
///
/// `pump_buy` is pump's `global_volume_accumulator`: an account of every bonding-curve BUY
/// (`buy`, `buy_exact_sol_in`, also inside a launch's dev buy) and of no sell.  `pump_create` is
/// pump's `mint_authority`: an account of every LAUNCH (`create`, `create_v2`) and of no trade.
/// A server-side filter cannot read an instruction, but it can require an account: these two
/// let a feed carry buys and launches and leave out sells (2026-10-03, DECISIONS 91(n)).
pub fn programs_of(names: &[String], field: &'static str) -> Result<Vec<Pubkey>, ConfigError> {
    let mut out = Vec::with_capacity(names.len());
    for p in names {
        let k = match p.as_str() {
            "pump" => crate::wire::PUMP,
            "pamm" => crate::wire::PAMM,
            "pump_buy" => crate::wire::PUMP_GLOBAL_VOLUME_ACCUMULATOR,
            "pump_create" => crate::wire::PUMP_MINT_AUTHORITY,
            other => other.parse::<Pubkey>().map_err(|_| ConfigError::BadPubkey { field: field.into(), value: p.clone() })?,
        };
        if !out.contains(&k) {
            out.push(k);
        }
    }
    Ok(out)
}

/// The Enhanced WebSocket endpoint: an endpoint plus the PROGRAM LIST it subscribes to
/// (`docs/DECISIONS.md` 44, measured in step 2: pump.fun + PumpSwap ran at 341 frames/s and
/// 47,875 credits per 10 minutes ≈ 6.9 M/day, PumpSwap ~5× pump.fun on this feed).  The shadow
/// bot therefore subscribes to **pump.fun only** by default; `"pamm"` is allowed only when the
/// operator adds it and pays for it.  A migrated position's pool state is read by RPC on demand
/// (1 credit) and the position is `unpriced` otherwise (SPEC §8.3).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WsEndpoint {
    pub enabled: bool,
    /// the endpoint WITHOUT the key: the key is appended at connect time and never written
    pub url: String,
    /// which programs `transactionSubscribe` includes: `"pump"` and/or `"pamm"` — or raw addresses
    #[serde(default = "d_ws_programs")]
    pub programs: Vec<String>,
    /// also `slotSubscribe` on the same socket (2026-09-23): the RPC node's slot clock, one small
    /// notification per slot, recorded for the feed measurements; off by default
    #[serde(default)]
    pub slot_clock: bool,
}

fn d_ws_programs() -> Vec<String> {
    vec!["pump".into()]
}

impl WsEndpoint {
    /// The `accountInclude` list of the subscription, in the config's order.  Unknown names are
    /// a fatal config error (they would silently narrow the feed).
    pub fn include(&self) -> Result<Vec<Pubkey>, ConfigError> {
        let mut out = Vec::with_capacity(self.programs.len());
        for p in &self.programs {
            // a program name, or any base58 address (2026-09-23: the WebSocket as a reference feed
            // on the follow list's own accounts, for the node1 Tx Stream measurement)
            let k = match p.as_str() {
                "pump" => crate::wire::PUMP,
                "pamm" => crate::wire::PAMM,
                other => other.parse::<Pubkey>().map_err(|_| ConfigError::BadPubkey { field: "streams.ws.programs".into(), value: p.clone() })?,
            };
            if !out.contains(&k) {
                out.push(k);
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Streams {
    pub ws: WsEndpoint,
    pub preconf: StreamEndpoint,
    pub laserstream: StreamEndpoint,
    pub backfill: StreamEndpoint,
    /// raw shreds over UDP (2026-10-03); absent = off
    #[serde(default)]
    pub shreds: ShredsCfg,
    /// Helius-decoded shreds over a WebSocket (2026-10-03); absent = off
    #[serde(default)]
    pub preprocessed: PreprocCfg,
    /// The outcome rule (2026-10-03, DECISIONS 91(m)).  A transaction read from a shred carries
    /// no outcome — it may have failed, and a failed buy is not a trigger the study measured.
    /// `false` (the default): the shred tier is measured and never decides; the decision is made
    /// on the first copy that carries an outcome (a pre-confirmation with status "success", or
    /// the backbone), exactly as before the tier existed.  `true`: the shred copy decides at
    /// once — one unconfirmed trigger per lead at a time, and a lead with a trigger the backbone
    /// never confirmed is held back for `unconfirmed_suspend_slots`.  Until 2026-10-04 a config
    /// that sent refused it (DECISIONS 91(m)); the user then decided to act on the first sight of
    /// every trigger, and the live config switches every cell on (DECISIONS 98).
    ///
    /// Review 2026-10-03: the bool (`true` = every cell) or the four cells by name —
    /// `{"bam_preconf": {"C": bool, "W": bool}, "shreds": {"C": bool, "W": bool}}`
    /// (`outcome::ActWithoutOutcome`): a BAM pre-confirmation is not a shred, and a false
    /// launch (lane C) costs a failed transaction's fee where a false wallet buy (lane W) buys a
    /// position.  Every config written before keeps loading and means what it meant.
    #[serde(default)]
    pub act_without_outcome: ActWithoutOutcome,
    /// how long a lead's shred-tier triggers are held after one the backbone never confirmed,
    /// and how long a muted lead stays muted, in slots (2,250 ≈ 10 minutes at 267 ms a slot)
    #[serde(default = "d_suspend_slots")]
    pub unconfirmed_suspend_slots: u64,
    /// The mute (2026-10-03, DECISIONS 91(o), (s)): a listed address with this many transactions
    /// seen on a trigger feed and never shown by the backbone — they failed — within
    /// `mute_window_slots` is left out of the trigger feeds' subscriptions for
    /// `unconfirmed_suspend_slots`.  It stays on the backbone (pump-wide), so its landed trades
    /// are still triggers.  A RATE, not a run of failures: the listed wallets that fail 90% of
    /// their transactions are the list's strongest leaders (+0.234 per SOL in the scorer, and
    /// +0.179 per SOL twelve days later), so a run of failures says nothing bad about a wallet;
    /// spam on a feed that bills failed transactions does (one listed wallet sent 6,854 failing
    /// buys in 120 s; BAM pre-confirmations carry no status, the decoded feed has no status
    /// filter).  0 = never.
    #[serde(default = "d_mute_after")]
    pub mute_after_unconfirmed: u32,
    /// the window of `mute_after_unconfirmed`, in backbone slots (225 ≈ one minute)
    #[serde(default = "d_mute_window")]
    pub mute_window_slots: u64,
    // `node1_txstream` (2026-09-23 → 2026-09-30) is gone: streams are Helius-only (DECISIONS 73a).
    // `deny_unknown_fields` refuses a config that still carries the key, naming it — the only such
    // file is `bot/archive/config.node1_ab.json`, kept as history.
    /// every subscription and fetch (CLAUDE.md §3.2): must be 1
    pub max_supported_transaction_version: u8,
    #[serde(default = "d_channel_capacity")]
    pub channel_capacity: usize,
    #[serde(default = "d_silence_warn_s")]
    pub silence_warn_s: u64,
    #[serde(default = "d_silence_reconnect_s")]
    pub silence_reconnect_s: u64,
    /// the lifetime credit stop (the scorer's semantics; §3.5)
    #[serde(default = "d_credit_budget")]
    pub credit_budget: u64,
    /// frame files kept per stream (§3.3)
    #[serde(default = "d_record_keep")]
    pub record_keep: u32,
}

fn d_channel_capacity() -> usize {
    16_384
}
fn d_silence_warn_s() -> u64 {
    20
}
fn d_silence_reconnect_s() -> u64 {
    60
}
fn d_credit_budget() -> u64 {
    8_500_000
}
fn d_record_keep() -> u32 {
    48
}

/// Min'd with the engine JSON `risk` block per key; 0 = that dimension is closed (§5 step 9).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Risk {
    pub max_open_positions: u32,
    pub max_sol_per_position: f64,
    pub max_sol_per_hour: f64,
    pub failed_copy_fees_sol_per_hour: f64,
    pub credits_per_day: u64,
    /// 2026-09-22: pause new buys once the run's realised delta (every landed transaction of ours,
    /// from the chain's own balance changes) is below −this; 0 = off.  Config only — not min'd
    /// with the engine, which knows nothing about the hot key.
    #[serde(default)]
    pub max_loss_sol: f64,
    /// 2026-09-22: never sign a buy the hot key cannot pay for — size + tips + priority + the
    /// seeded-account rent + this reserve; 0 = the reserve is the default 0.005 SOL.
    #[serde(default)]
    pub min_balance_reserve_sol: f64,
    /// Review batch 8b (2026-10-04): the most positions of ours on ONE coin — open, selling, or a
    /// BUY in flight; a trigger on a coin that already holds this many is skipped `mint_held`,
    /// live and shadow alike.  Default 1 (what every run had while one position was the cap);
    /// 1..=`max_open_positions`.  Config only, like the two keys above.
    #[serde(default = "d_max_positions_per_mint")]
    pub max_positions_per_mint: u32,
}

fn d_max_positions_per_mint() -> u32 {
    1
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Keys {
    /// free text for the operator (`_comment`); ignored by the bot
    #[serde(default, rename = "_comment", skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// must be empty while `shadow = true` (fatal otherwise); VPS only, mode 0600
    #[serde(default)]
    pub hot_keypair_path: String,
    /// pubkeys of the durable-nonce accounts (2–8 live); empty in shadow
    #[serde(default)]
    pub nonce_pool: Vec<String>,
    /// 64 hex chars = the 32-byte seed of the throw-away key (§6.5): generated once per
    /// install, never a public default; redacted in every output
    pub shadow_seed: String,
    /// the executor program id (base58).  The deploy decides the real one; until then the
    /// harness's placeholder `[0xE1; 32]` (SPEC §13) [design] — refused outside shadow
    pub executor_program_id: String,
}

/// `Debug` never prints the seed (SPEC §9.7 "never logged: … the shadow seed"): a `{cfg:?}`
/// anywhere would otherwise carry it in clear.
impl fmt::Debug for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keys")
            .field("hot_keypair_path", &self.hot_keypair_path)
            .field("nonce_pool", &self.nonce_pool)
            .field("shadow_seed", &"<redacted>")
            .field("executor_program_id", &self.executor_program_id)
            .finish()
    }
}

/// The executor placeholder the tree ships until the deploy (`config.example.json`,
/// `templates::test_support::executor`): `[0xE1; 32]`.  Not a deployed program.
pub fn executor_placeholder() -> Pubkey {
    Pubkey::new_from_array([0xE1; 32])
}

/// Warm lanes (2026-09-30, step 3A part 2, `relay/warm.rs`, DECISIONS 78) — the defaults of the
/// `relays.<name>` warm-up keys.  The idle gap is Helius Sender's own guidance: "Use connection
/// warming when your application has gaps longer than 5 seconds between transactions", with an
/// example that fetches `${endpoint}/ping` every 5,000 ms (`docs/helius_support/VENDOR_FACTS_2026-09-29.md`
/// 4.7, re-read 2026-09-30).  The other three are the plan's values (`bot/plan_2026-09-30/S2_send_path.md`
/// C1 / C2, [design]): `SO_KEEPALIVE` every 15 s on the pooled HTTP sockets; quinn keep-alive every
/// 2 s under a 30 s idle timeout.  Every one is a config key; nothing the vendor may change is
/// fixed in code.
pub const RELAY_WARM_AFTER_MS_DEFAULT: u64 = 5_000;
/// a lane that pings faster than once a second hammers the relay: the floor `validate` enforces
pub const RELAY_WARM_AFTER_MS_FLOOR: u64 = 1_000;
pub const RELAY_TCP_KEEPALIVE_S_DEFAULT: u64 = 15;
pub const QUIC_KEEP_ALIVE_MS_DEFAULT: u64 = 2_000;
pub const QUIC_IDLE_TIMEOUT_MS_DEFAULT: u64 = 30_000;
/// HTTP lanes (2026-10-02, DECISIONS 88): how many connections a lane keeps warm.  One HTTP/1.1
/// connection carries one request at a time, so the second copy a lane sends while its first is
/// still out — the leader second copy on the same regional Sender lane, or two intents inside one
/// relay round trip — needs a second connection, and a pool that holds one warm connection makes
/// that copy pay a TCP + TLS handshake inside the send (two round trips: 2–4 ms to Frankfurt,
/// hundreds to Tokyo).  Each warm tick fires this many pings at once, one per pooled connection.
pub const RELAY_WARM_CONNECTIONS_DEFAULT: u8 = 2;
/// more than this is sockets the relay keeps open for nothing
pub const RELAY_WARM_CONNECTIONS_MAX: u8 = 8;
/// `landing.relay_threads`: 1 = the one-thread `current_thread` relay runtime; on the box 2–4 put
/// the burst's copies on the wire from several cores at once.  Cap.
pub const RELAY_THREADS_MAX: u16 = 16;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct RelayCfg {
    #[serde(default)]
    pub tip_accounts: Vec<String>,
    /// where the relay client sends (2026-09-21, DECISIONS 53(d)/59): the provider's live
    /// endpoint, re-read at wiring time — `http(s)://…` for a JSON-RPC relay, `host:port` for
    /// node1's QUIC.  `None` = the relay is configured for tips only (shadow).
    #[serde(default)]
    pub endpoint: Option<String>,
    /// `http_jsonrpc` | `quic` — selects the client in the `live` feature
    #[serde(default)]
    pub protocol: Option<String>,
    /// the provider's published minimum tip, so the engine's tip can be checked against it at
    /// start-up instead of silently under-tipping (DECISIONS 53(c): a tip under the threshold
    /// buys the transfer, not the acceleration)
    #[serde(default)]
    pub min_tip_lamports: Option<u64>,
    /// the provider's rate limit, transactions per second — a multicast is a BURST, and Jito's
    /// 1/s and node1's 5/s (raised from 2/s for our account on 2026-10-01, the user's request to node1) are real constraints on it (DECISIONS 59(e))
    #[serde(default)]
    pub rate_limit_tps: Option<u32>,
    /// 2026-10-02 (DECISIONS 87): relays that share ONE provider budget name the same group, and
    /// the bot keeps one bucket per group instead of one per relay — bloXroute's credits are per
    /// account across all its regions. Absent = the relay's own bucket.
    #[serde(default)]
    pub rate_limit_group: Option<String>,
    /// 2026-10-02 (DECISIONS 87): a FIXED clock-minute budget — bloXroute's model ("the request
    /// submitted at 00:01:23 counts towards the 00:01:00 minute limit; once 00:02:00 starts the
    /// count resets", `docs.bloxroute.com/solana/trader-api/introduction/rate-limits`): at most this
    /// many copies in any calendar minute, the (group's) count reset at each minute boundary. When
    /// set it replaces the per-second bucket for the lane; the measured free tier is 60.
    #[serde(default)]
    pub rate_limit_per_minute: Option<u32>,
    /// QUIC lanes only (2026-09-22): the SHA-256 fingerprint (hex) of the endpoint's leaf certificate
    /// to PIN — the lane then trusts that certificate and no other, instead of the public root
    /// store (node1's certificate is signed by a private issuer, "UnknownIssuer" against the public
    /// roots).  `"print"` = connect, log the fingerprint the endpoint presents, and refuse — the
    /// operator copies it here.  Absent = the public root store, as before.
    #[serde(default)]
    pub cert_pin_sha256: Option<String>,
    /// HTTP lanes (2026-09-30, step 3A part 2): the path the lane requests on the endpoint's host
    /// to keep its connection warm — once at start and whenever the lane has been idle for
    /// `warm_after_ms`.  Helius Sender: `/ping` (its own guidance, VENDOR_FACTS 4.7).  Absent = no
    /// application-level ping: Jito documents nothing cheap on the block-engine host and every
    /// documented call counts against its 1 request/s/IP (DECISIONS 78); the service lane likewise.
    #[serde(default)]
    pub ping_path: Option<String>,
    /// `GET` (default; Helius's example is a plain fetch) or `HEAD`
    #[serde(default)]
    pub ping_method: Option<String>,
    /// the idle gap, ms, after which the lane warms itself (HTTP: the ping; QUIC: a background
    /// connect when the connection is missing); default `RELAY_WARM_AFTER_MS_DEFAULT` (5,000, Helius),
    /// floor `RELAY_WARM_AFTER_MS_FLOOR`
    #[serde(default)]
    pub warm_after_ms: Option<u64>,
    /// HTTP lanes (2026-10-02, DECISIONS 88): how many connections the lane keeps warm — every
    /// warm tick fires this many pings at once, one per pooled HTTP/1.1 connection, so a copy
    /// that goes out while another copy of the lane is still on the wire finds a warm connection
    /// too.  Default `RELAY_WARM_CONNECTIONS_DEFAULT` (2); 1..=`RELAY_WARM_CONNECTIONS_MAX`.  The
    /// fra Sender lane, which two paths of one intent share under a Frankfurt leader, carries 3.
    #[serde(default)]
    pub warm_connections: Option<u8>,
    /// HTTP lanes: `SO_KEEPALIVE` on the pooled sockets, seconds between probes; default 15; 0 = off
    #[serde(default)]
    pub tcp_keepalive_s: Option<u64>,
    /// QUIC lanes: quinn's keep-alive interval, ms; default 2,000; 0 = off.  Must be under half of
    /// `quic_idle_timeout_ms` (a keep-alive that arrives after the idle timeout keeps nothing alive)
    #[serde(default)]
    pub quic_keep_alive_ms: Option<u64>,
    /// QUIC lanes: quinn's max idle timeout, ms; default 30,000; floor 1,000
    #[serde(default)]
    pub quic_idle_timeout_ms: Option<u64>,
    /// Jito (2026-09-30, step 3A part 3, `burst.rs`): the block engine's bundle endpoint
    /// (`…/api/v1/bundles`) for the `jito_bundle` path — the copy goes as a one-transaction
    /// `sendBundle` whose tip is the copy's own tip transfer; required for that path in a live run
    #[serde(default)]
    pub bundle_endpoint: Option<String>,
    /// Helius Sender: the SWQoS-only tier's minimum tip (0.000005 SOL, VENDOR_FACTS 4.3), the
    /// floor of the `sender_swqos` path's tip; required for that path in a live run
    #[serde(default)]
    pub min_tip_swqos_lamports: Option<u64>,
    /// Helius Sender: the least priority fee Sender accepts (5,000 lamports, VENDOR_FACTS 4.6),
    /// the floor of every Sender path's priority; required for those paths in a live run
    #[serde(default)]
    pub min_priority_fee_lamports: Option<u64>,
    /// where the values above were read from, with the date — provider state goes stale
    #[serde(default, rename = "_source")]
    pub source: Option<String>,
    /// whether the provider is KNOWN to accept a version-1 transaction (2026-09-30 review): a
    /// live run with `landing.envelope` / `landing.sell_envelope` = `v1` through a lane of this
    /// relay is refused at start unless this is `true`, because no relay's acceptance of v1 is
    /// recorded anywhere yet.  Filled from the box's per-lane probe (a stale-nonce copy, no SOL)
    /// together with `accepts_v1_source` (where and when it was seen).
    #[serde(default)]
    pub accepts_v1: Option<bool>,
    #[serde(default)]
    pub accepts_v1_source: Option<String>,
}

impl RelayCfg {
    /// The warm-up keys' own rules (SPEC §9.5); the derivation into durations and the ping URL
    /// is `relay::warm::WarmCfg::from_relay` (`live` only).
    pub fn validate_warm(&self, relay: &str) -> Result<(), ConfigError> {
        let rule = |key: &'static str, rule: &'static str| ConfigError::RelayRule { relay: relay.to_string(), key, rule };
        if self.rate_limit_per_minute == Some(0) {
            return Err(rule("rate_limit_per_minute", "must be ≥ 1 (0 would drop every copy)"));
        }
        if self.rate_limit_group.as_deref().is_some_and(|g| g.trim().is_empty()) {
            return Err(rule("rate_limit_group", "must name a group when present"));
        }
        if self.ping_path.as_deref().is_some_and(|p| !p.starts_with('/')) {
            return Err(rule("ping_path", "must start with '/' (a path on the endpoint's host)"));
        }
        if self.ping_method.as_deref().is_some_and(|m| m != "GET" && m != "HEAD") {
            return Err(rule("ping_method", "must be GET or HEAD"));
        }
        if self.warm_after_ms.is_some_and(|v| v < RELAY_WARM_AFTER_MS_FLOOR) {
            return Err(rule("warm_after_ms", "must be ≥ 1000 ms (a lane that pings faster than once a second hammers the relay)"));
        }
        if self.warm_connections.is_some_and(|v| v == 0 || v > RELAY_WARM_CONNECTIONS_MAX) {
            return Err(rule("warm_connections", "must be 1..=8 (one HTTP/1.1 connection per copy the lane has on the wire at once)"));
        }
        let idle = self.quic_idle_timeout_ms.unwrap_or(QUIC_IDLE_TIMEOUT_MS_DEFAULT);
        if idle < 1_000 {
            return Err(rule("quic_idle_timeout_ms", "must be ≥ 1000 ms"));
        }
        let keep_alive = self.quic_keep_alive_ms.unwrap_or(QUIC_KEEP_ALIVE_MS_DEFAULT);
        if keep_alive > 0 && keep_alive * 2 >= idle {
            return Err(rule("quic_keep_alive_ms", "must be under half of quic_idle_timeout_ms (0 = off)"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LandingCfg {
    /// the placeholder tip account shadow uses while the relay lists are empty (§6.6)
    #[serde(default = "d_placeholder")]
    pub shadow_tip_placeholder: String,
    /// the SWEEP's CU limit (SPEC §6.1: 50,000)
    #[serde(default = "d_cu_limit_sweep")]
    pub cu_limit_sweep: u32,
    /// shadow's synthetic nonce pool size (§6.7, default 4)
    #[serde(default = "d_nonce_pool_size")]
    pub nonce_pool_size: u32,
    /// the v1 form is built as a second record for every Nth intent (§6.1: 50)
    #[serde(default = "d_v1_record_every")]
    pub v1_record_every: u64,
    /// live mode (2026-09-21): the relay a tipless SERVICE transaction (RECLAIM, SWEEP) goes
    /// through — a plain `sendTransaction` RPC lane, not a tip relay [design: a RECLAIM carries
    /// no tip by SPEC §6.1, and no tip relay forwards a tipless transaction]
    #[serde(default = "d_service_relay")]
    pub service_relay: String,
    /// live mode: slots after a sell's send with no landing seen before the bot asks
    /// `getSignatureStatuses` and re-sends on a fresh blockhash (SPEC §5.2; his ticks are ~8 slots
    /// apart, a blockhash lives ~150) — an operational cadence, not an engine rule
    #[serde(default = "d_sell_verdict_slots")]
    pub sell_verdict_slots: u64,
    /// live mode: slots past a BUY's deadline before the §5.1b close-out starts (the last copy
    /// can still land IN the deadline slot; one slot of grace for the stream to deliver it)
    #[serde(default = "d_reclaim_grace_slots")]
    pub reclaim_grace_slots: u64,
    /// step 3E (2026-09-30, `guard_rule.rs`): which reference price the buy's slippage floor is
    /// set on.  `tight` (the default, every shipped config) = today's floor behind the trigger
    /// alone.  `per_lead` = the engine's `landing.guard_rule` block: the lead's side-wallet
    /// volume (the scorer's `side_sol_p50` from `registry.csv`, capped) and, on the
    /// most-contested third of leads, one stranger ahead — refused at start when the engine
    /// carries no block, and NOT to be set live before the archive replay (BUILD_LOG 2026-09-30).
    /// Replaces `side_volume_from_registry` / `side_volume_cap_sol` (2026-09-22): a money rule
    /// that sat in the config; `deny_unknown_fields` refuses a config that still carries them,
    /// naming the key.  The caps now live in the engine block.
    #[serde(default)]
    pub guard_rule: crate::guard_rule::GuardMode,
    /// 2026-09-30 (step 3A part 3, `burst.rs`): buys go out as the engine's `landing.burst.buy`
    /// paths — one signed copy per path under the intent's one nonce, each with its own relay,
    /// variant, tip and priority — instead of one copy per `landing.relays` entry at the engine's
    /// one tip and priority.  Fails closed at start when the engine carries no table or a path's
    /// relay is not in `relays`.  Default false: the shipped configs send nothing more than before.
    #[serde(default)]
    pub burst_buys: bool,
    /// the validator identity → Sender-region map (`bot/scripts/ops/leader_regions.py`), read at
    /// start and re-read when it changes; absent = every leader-region path falls back to its own
    /// relay (counted `leader_region_fallback`)
    #[serde(default)]
    pub leader_map_path: Option<PathBuf>,
    /// the slot whose leader picks the Sender region: the trigger's slot + this (default 1, the
    /// first slot a copy can land in; ≤ 64)
    #[serde(default = "d_leader_slot_offset")]
    pub leader_slot_offset: u64,
    /// how often the bot asks `getSlotLeaders` (1 credit a call; default 30 s, floor 5) and for
    /// how many slots ahead (default 200 ≈ 80 s; the RPC's cap is 5,000)
    #[serde(default = "d_slot_leaders_refresh_s")]
    pub slot_leaders_refresh_s: u64,
    #[serde(default = "d_slot_leaders_limit")]
    pub slot_leaders_limit: u16,
    /// step 3B (2026-09-30): the envelope of every BUY copy — `legacy` (the default and the
    /// shipped value since the 2026-09-30 review: the trial's form, which every relay we send
    /// through accepted) or `v1` (the target sends ~80% v1 since 2026-09-16,
    /// `docs/TARGET_WALLET.md:169`; 1,072 B instead of 1,097 with the compute budget in the
    /// message config and the loaded-data limit set, so the same lamports buy more priority).
    /// A v1 run needs the engine's `landing.loaded_data_limit_buy` AND every lane's relay to
    /// carry `accepts_v1: true` (`relays.<name>.accepts_v1`, from the box's per-lane probe): no
    /// relay's acceptance of a v1 transaction is recorded yet, and Helius Sender's mandatory
    /// priority fee sits in a v1 message's config, not in a `SetComputeUnitPrice` instruction
    /// a relay may look for.  A live run that selects v1 through a lane without the key is
    /// refused at start by name (`relay::wire::lanes_from_config`).  `v0` cannot be chosen.
    #[serde(default)]
    pub envelope: Envelope,
    /// the same for the curve SELL (`loaded_data_limit_sell`); default `legacy` — the sell lane
    /// is not the contested one and its v1 limit is a swap estimate on legacy-Token coins.  The
    /// migrated (AMM) sell stays legacy: no landed AMM sell of ours was measured.
    #[serde(default = "d_sell_envelope")]
    pub sell_envelope: Envelope,
    /// step 3B: how often the priority-fee estimate is asked (`getPriorityFeeEstimate`, one
    /// credit a call, only while the engine's `landing.priority_fee_rule` is on with source
    /// `helius_estimate`); ms of record time, ≥ 500
    #[serde(default = "d_fee_estimate_poll_ms")]
    pub fee_estimate_poll_ms: u64,
    /// 2026-10-02 (DECISIONS 88): the relay runtime's worker threads.  1 (the default) = the
    /// one-thread `current_thread` runtime of 2026-09-30; on the box 2–4 put the burst's copies on
    /// the wire from several cores at once instead of one after another on one thread (the
    /// per-copy work is a few tens of microseconds; 35 copies on one thread leave over about a
    /// millisecond).  1..=`RELAY_THREADS_MAX`.
    #[serde(default = "d_relay_threads")]
    pub relay_threads: u16,
    /// 2026-10-02 (DECISIONS 88): with the burst, how many of the table's first paths are signed
    /// and handed to the sender before the rest are signed — the first copies leave ~30 µs × the
    /// copies behind them earlier (35 copies ≈ 1 ms).  Each batch is journaled before its send
    /// (SPEC §7.6 holds per batch).  0 (the default) = every copy in one batch, the 2026-09-30
    /// form; ≤ 64.
    #[serde(default)]
    pub burst_first_batch: u16,
}

/// A transaction envelope the config may select (step 3B): `v0` is not offered — the builder
/// refuses it (`templates::finish`, `Refusal::V0NotBuilt`) and no template needs a lookup table.
/// `legacy` is the default (2026-09-30 review): v1 is opt-in per config and gated per relay on
/// `accepts_v1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Envelope {
    #[default]
    Legacy,
    V1,
}

impl Envelope {
    pub fn kind(self) -> crate::types::EnvelopeKind {
        match self {
            Envelope::Legacy => crate::types::EnvelopeKind::Legacy,
            Envelope::V1 => crate::types::EnvelopeKind::V1,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Envelope::Legacy => "legacy",
            Envelope::V1 => "v1",
        }
    }
}

fn d_sell_envelope() -> Envelope {
    Envelope::Legacy
}
fn d_fee_estimate_poll_ms() -> u64 {
    2_000
}
fn d_relay_threads() -> u16 {
    1
}

fn d_leader_slot_offset() -> u64 {
    1
}
fn d_slot_leaders_refresh_s() -> u64 {
    30
}
fn d_slot_leaders_limit() -> u16 {
    200
}

fn d_service_relay() -> String {
    "helius_rpc".into()
}
fn d_sell_verdict_slots() -> u64 {
    12
}
fn d_reclaim_grace_slots() -> u64 {
    2
}

fn d_placeholder() -> String {
    // [0x7A; 32], the harness's vector tip account — a recognisable placeholder, never funded
    Pubkey::new_from_array([0x7A; 32]).to_string()
}
fn d_cu_limit_sweep() -> u32 {
    50_000
}
fn d_nonce_pool_size() -> u32 {
    4
}
fn d_v1_record_every() -> u64 {
    50
}

impl Default for LandingCfg {
    fn default() -> Self {
        Self {
            shadow_tip_placeholder: d_placeholder(),
            cu_limit_sweep: d_cu_limit_sweep(),
            nonce_pool_size: d_nonce_pool_size(),
            v1_record_every: d_v1_record_every(),
            service_relay: d_service_relay(),
            sell_verdict_slots: d_sell_verdict_slots(),
            reclaim_grace_slots: d_reclaim_grace_slots(),
            guard_rule: crate::guard_rule::GuardMode::Tight,
            burst_buys: false,
            leader_map_path: None,
            leader_slot_offset: d_leader_slot_offset(),
            slot_leaders_refresh_s: d_slot_leaders_refresh_s(),
            slot_leaders_limit: d_slot_leaders_limit(),
            envelope: Envelope::default(),
            sell_envelope: d_sell_envelope(),
            fee_estimate_poll_ms: d_fee_estimate_poll_ms(),
            relay_threads: d_relay_threads(),
            burst_first_batch: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ListCfg {
    /// a snapshot older than this stops new BUYs until a good reload (§9.6; 2 h = two report rounds)
    #[serde(default = "d_max_age_s")]
    pub max_age_s: u64,
    /// how often the follow-list file is re-read [design]: the scorer rewrites it every report
    /// round (900 s), so a minute bounds the staleness at a minute and costs one `stat` + one
    /// read of a ~1.5 MB file per minute off the hot path
    #[serde(default = "d_reload_poll_s")]
    pub reload_poll_s: u64,
}

fn d_max_age_s() -> u64 {
    7_200
}

fn d_reload_poll_s() -> u64 {
    60
}

impl Default for ListCfg {
    fn default() -> Self {
        Self { max_age_s: d_max_age_s(), reload_poll_s: d_reload_poll_s() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ops {
    #[serde(default = "d_status_interval_s")]
    pub status_interval_s: u64,
    #[serde(default = "d_metrics_ring")]
    pub metrics_ring: usize,
    /// -1 = no pinning (laptop); the isolated core index on the box
    #[serde(default = "d_hot_core")]
    pub hot_core: i32,
    #[serde(default)]
    pub require_pinning: bool,
    #[serde(default = "d_orphan_sweep_interval_s")]
    pub orphan_sweep_interval_s: u64,
    /// 2026-09-22: how long a stopping live run keeps its exits running before the streams are
    /// cut (the drain); shadow ignores it
    #[serde(default = "d_drain_s")]
    pub drain_s: u64,
    /// 2026-09-22: seconds of total feed silence with a live position open before the stall
    /// watchdog places KILL and drives the boundary itself
    #[serde(default = "d_stall_s")]
    pub stall_s: u64,
    #[serde(default = "d_reclaim_wait_slots")]
    pub reclaim_wait_slots: u64,
    #[serde(default = "d_book_checkpoint_interval_s")]
    pub book_checkpoint_interval_s: u64,
}

fn d_status_interval_s() -> u64 {
    60
}
fn d_metrics_ring() -> usize {
    8_192
}
fn d_hot_core() -> i32 {
    -1
}
fn d_orphan_sweep_interval_s() -> u64 {
    60
}
fn d_drain_s() -> u64 {
    120
}
fn d_stall_s() -> u64 {
    5
}
fn d_reclaim_wait_slots() -> u64 {
    8
}
fn d_book_checkpoint_interval_s() -> u64 {
    10
}

impl Default for Ops {
    fn default() -> Self {
        Self {
            status_interval_s: d_status_interval_s(),
            metrics_ring: d_metrics_ring(),
            hot_core: d_hot_core(),
            require_pinning: false,
            orphan_sweep_interval_s: d_orphan_sweep_interval_s(),
            reclaim_wait_slots: d_reclaim_wait_slots(),
            book_checkpoint_interval_s: d_book_checkpoint_interval_s(),
            drain_s: d_drain_s(),
            stall_s: d_stall_s(),
        }
    }
}

// ------------------------------------------------------------------ errors

/// A fatal config error (exit 2).  Each variant is one rule of SPEC §9.5.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    Io { path: PathBuf, why: String },
    Parse { path: PathBuf, why: String },
    /// `mode.shadow = false` in a build without the `live` feature
    NonShadowInDefaultBuild,
    /// `keys.hot_keypair_path` set while `shadow = true`
    HotKeyInShadow,
    /// `keys.nonce_pool` non-empty while `shadow = true`
    NoncePoolInShadow,
    /// live needs a hot key path and 2–8 nonce accounts
    LiveKeysIncomplete,
    /// live: fewer nonce accounts than `risk.max_open_positions` — each BUY in flight holds one
    /// until the chain rules on it (review batch 8b, 2026-10-04)
    NoncePoolBelowPositions { nonces: usize, positions: u32 },
    /// `keys.shadow_seed` absent or not 64 hex chars
    ShadowSeedInvalid,
    /// `keys.shadow_seed` is a public or degenerate seed (all 32 bytes equal — the harness's
    /// `a0a0…` whose pubkey is printed in the tree, `00…`, `ff…`): anyone could fund it
    ShadowSeedPublic,
    /// `streams.max_supported_transaction_version != 1`
    TxVersionNot1 { got: u8 },
    /// a relay named in `relays` that the engine's `landing.relays` does not list
    RelayNotInEngine { relay: String },
    /// live: an engine relay has no `tip_accounts` in the config (the shadow placeholder is
    /// nobody's key — a tip to it is burned or the copy rejected)
    TipAccountsMissing { relay: String },
    /// live: `keys.executor_program_id` is the tree's `[0xE1; 32]` placeholder, not a deployed
    /// program (every BUY copy would fail at the guard, fees charged per included copy)
    PlaceholderExecutorInLive,
    /// an output directory under `research/` or `study_archive/` (read-only by CLAUDE.md §7)
    ForbiddenPath { field: &'static str, path: PathBuf },
    BadPubkey { field: String, value: String },
    /// a numeric rule: `field` must satisfy `rule`
    Range { field: &'static str, rule: &'static str },
    /// a rule on `relays.<relay>.<key>` (the warm-up keys, 2026-09-30)
    RelayRule { relay: String, key: &'static str, rule: &'static str },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io { path, why } => write!(f, "config {}: {why}", path.display()),
            ConfigError::Parse { path, why } => write!(f, "config {}: {why}", path.display()),
            ConfigError::NonShadowInDefaultBuild => write!(f, "mode.shadow = false needs the `live` cargo feature (Phase 4); this build sends nothing"),
            ConfigError::HotKeyInShadow => write!(f, "keys.hot_keypair_path must be empty while mode.shadow = true"),
            ConfigError::NoncePoolInShadow => write!(f, "keys.nonce_pool must be empty while mode.shadow = true"),
            ConfigError::LiveKeysIncomplete => write!(f, "live mode needs keys.hot_keypair_path and 2..=8 keys.nonce_pool entries"),
            ConfigError::NoncePoolBelowPositions { nonces, positions } => write!(
                f,
                "live mode: keys.nonce_pool has {nonces} nonce accounts and risk.max_open_positions is {positions} — each buy in flight holds one nonce account until its verdict, so a live config needs at least {positions} (the pool takes 2..=8): add accounts (deploy/scripts/create_nonces.sh) or lower the cap"
            ),
            ConfigError::ShadowSeedInvalid => write!(f, "keys.shadow_seed must be 64 hex chars (generate it once per install; never a public default)"),
            ConfigError::ShadowSeedPublic => write!(f, "keys.shadow_seed is a public or degenerate seed (all bytes equal): generate a fresh one per install"),
            ConfigError::TxVersionNot1 { got } => write!(f, "streams.max_supported_transaction_version must be 1, got {got}"),
            ConfigError::RelayNotInEngine { relay } => write!(f, "relays.{relay} is not in the engine's landing.relays"),
            ConfigError::TipAccountsMissing { relay } => write!(f, "live mode: relays.{relay}.tip_accounts must list that relay's tip accounts (the shadow placeholder is nobody's key)"),
            ConfigError::PlaceholderExecutorInLive => write!(f, "live mode: keys.executor_program_id is the [0xE1; 32] placeholder, not a deployed program"),
            ConfigError::ForbiddenPath { field, path } => write!(f, "{field}: {} is under research/ or study_archive/ (read-only)", path.display()),
            ConfigError::BadPubkey { field, value } => write!(f, "{field}: not a base58 pubkey ({value})"),
            ConfigError::Range { field, rule } => write!(f, "{field}: {rule}"),
            ConfigError::RelayRule { relay, key, rule } => write!(f, "relays.{relay}.{key}: {rule}"),
        }
    }
}

impl std::error::Error for ConfigError {}

// ------------------------------------------------------------------ load and validate

impl Config {
    /// Reads and parses the one JSON file; unknown keys and absent `risk` caps are errors.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|e| ConfigError::Io { path: path.to_path_buf(), why: e.to_string() })?;
        Self::parse(&text).map_err(|why| ConfigError::Parse { path: path.to_path_buf(), why })
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str::<Self>(text).map_err(|e| e.to_string())
    }

    /// The single-file rules of SPEC §9.5 (the cross-file relay rule is `validate_relays`).
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !crate::live_feature() && !self.mode.shadow {
            return Err(ConfigError::NonShadowInDefaultBuild);
        }
        if self.mode.shadow {
            if !self.keys.hot_keypair_path.is_empty() {
                return Err(ConfigError::HotKeyInShadow);
            }
            if !self.keys.nonce_pool.is_empty() {
                return Err(ConfigError::NoncePoolInShadow);
            }
        } else {
            self.live_rules()?;
        }
        self.shadow_seed()?;
        if self.streams.max_supported_transaction_version != 1 {
            return Err(ConfigError::TxVersionNot1 { got: self.streams.max_supported_transaction_version });
        }
        // the shred tier (2026-10-03): checked whether or not it is on, so a config that turns it
        // on later does not fail on a typo made today
        self.streams.shreds.validate()?;
        self.streams.preprocessed.programs()?;
        self.streams.preprocessed.excluded()?;
        self.streams.preconf.preconf_filters()?;
        if !self.streams.preconf.require_any.is_empty() && !self.streams.preconf.match_signer {
            return Err(ConfigError::Range { field: "streams.preconf.require_any", rule: "needs match_signer = true: without it the follow list is the feed's accountInclude, and the two cannot share it" });
        }
        if self.streams.shreds.enabled && self.streams.shreds.core >= 0 && self.streams.shreds.core == self.ops.hot_core {
            return Err(ConfigError::Range { field: "streams.shreds.core", rule: "must not be ops.hot_core (the decision thread keeps its core to itself)" });
        }
        if self.streams.preprocessed.enabled && self.streams.preprocessed.url.trim().is_empty() {
            return Err(ConfigError::Range { field: "streams.preprocessed.url", rule: "must name the endpoint (wss://beta.helius-rpc.com)" });
        }
        if self.streams.mute_after_unconfirmed > 100_000 {
            return Err(ConfigError::Range { field: "streams.mute_after_unconfirmed", rule: "must be 0..=100,000 (0 = never)" });
        }
        if self.streams.mute_window_slots == 0 || self.streams.mute_window_slots > 100_000 {
            return Err(ConfigError::Range { field: "streams.mute_window_slots", rule: "must be 1..=100,000 slots" });
        }
        if self.streams.unconfirmed_suspend_slots == 0 || self.streams.unconfirmed_suspend_slots > 1_000_000 {
            return Err(ConfigError::Range { field: "streams.unconfirmed_suspend_slots", rule: "must be 1..=1,000,000 slots" });
        }
        self.executor_program_id()?;
        self.shadow_tip_placeholder()?;
        for (field, p) in [("paths.out_dir", &self.paths.out_dir), ("paths.log_dir", &self.paths.log_dir), ("paths.recorder_dir", &self.paths.recorder_dir)] {
            if is_forbidden_output_path(p) {
                return Err(ConfigError::ForbiddenPath { field, path: p.clone() });
            }
        }
        for (relay, cfg) in &self.relays {
            for a in &cfg.tip_accounts {
                parse_pubkey(a).map_err(|_| ConfigError::BadPubkey { field: format!("relays.{relay}.tip_accounts"), value: a.clone() })?;
            }
            cfg.validate_warm(relay)?;
        }
        for a in &self.keys.nonce_pool {
            parse_pubkey(a).map_err(|_| ConfigError::BadPubkey { field: "keys.nonce_pool".into(), value: a.clone() })?;
        }
        if self.landing.nonce_pool_size == 0 {
            return Err(ConfigError::Range { field: "landing.nonce_pool_size", rule: "must be ≥ 1" });
        }
        if self.landing.cu_limit_sweep == 0 {
            return Err(ConfigError::Range { field: "landing.cu_limit_sweep", rule: "must be > 0" });
        }
        if self.landing.v1_record_every == 0 {
            return Err(ConfigError::Range { field: "landing.v1_record_every", rule: "must be ≥ 1" });
        }
        if self.landing.leader_slot_offset > 64 {
            return Err(ConfigError::Range { field: "landing.leader_slot_offset", rule: "must be ≤ 64 (a copy lands within the deadline window)" });
        }
        if self.landing.slot_leaders_refresh_s < 5 {
            return Err(ConfigError::Range { field: "landing.slot_leaders_refresh_s", rule: "must be ≥ 5 s (one credit a call)" });
        }
        if self.landing.fee_estimate_poll_ms < 500 {
            return Err(ConfigError::Range { field: "landing.fee_estimate_poll_ms", rule: "must be ≥ 500 ms (one credit a call)" });
        }
        if self.landing.relay_threads == 0 || self.landing.relay_threads > RELAY_THREADS_MAX {
            return Err(ConfigError::Range { field: "landing.relay_threads", rule: "must be 1..=16 (relay runtime worker threads)" });
        }
        if self.landing.burst_first_batch > 64 {
            return Err(ConfigError::Range { field: "landing.burst_first_batch", rule: "must be ≤ 64 (0 = one batch)" });
        }
        if self.landing.slot_leaders_limit == 0 || self.landing.slot_leaders_limit > 5_000 {
            return Err(ConfigError::Range { field: "landing.slot_leaders_limit", rule: "must be 1..=5000 (the RPC's cap)" });
        }
        if let Some(p) = self.landing.leader_map_path.as_ref() {
            if p.as_os_str().is_empty() {
                return Err(ConfigError::Range { field: "landing.leader_map_path", rule: "must name a file when set" });
            }
        }
        if self.list.max_age_s == 0 {
            return Err(ConfigError::Range { field: "list.max_age_s", rule: "must be > 0" });
        }
        // review batch 8b (2026-10-04): at least one position a coin, never more than the cap
        // holds in all (beside a closed cap of 0 only the default 1 stands)
        if self.risk.max_positions_per_mint == 0 || self.risk.max_positions_per_mint > self.risk.max_open_positions.max(1) {
            return Err(ConfigError::Range { field: "risk.max_positions_per_mint", rule: "must be 1..=risk.max_open_positions (the most positions of ours on one coin — open, selling or a buy in flight; default 1)" });
        }
        // review batch 9 (2026-10-04): the target's arms and the late-default copies are both
        // read against the study arms — the engine's own exit is one of them — so neither runs
        // without them (all three off is a run with no paper arm at all, which is allowed)
        if self.paper.arms.target && !self.paper.arms.study {
            return Err(ConfigError::Range { field: "paper.arms.target", rule: "needs paper.arms.study: the target's arms are read against the engine's own exit (the flip on lane W, the five-slot hold on lane C), which is one of the study arms" });
        }
        if self.paper.late_default && !self.paper.arms.study {
            return Err(ConfigError::Range { field: "paper.late_default", rule: "needs paper.arms.study: a late-default paper copy is valued by the study arms" });
        }
        // review batch 10 (2026-10-04): the same rule for the age-out copies — their rows are
        // read on the flip, a study arm
        if self.paper.age_out && !self.paper.arms.study {
            return Err(ConfigError::Range { field: "paper.age_out", rule: "needs paper.arms.study: an age-out paper copy is valued by the study arms (its figure is the flip)" });
        }
        if self.streams.channel_capacity == 0 {
            return Err(ConfigError::Range { field: "streams.channel_capacity", rule: "must be > 0" });
        }
        if self.ops.metrics_ring == 0 {
            return Err(ConfigError::Range { field: "ops.metrics_ring", rule: "must be > 0" });
        }
        if self.streams.silence_reconnect_s < self.streams.silence_warn_s {
            return Err(ConfigError::Range { field: "streams.silence_reconnect_s", rule: "must be ≥ silence_warn_s" });
        }
        // the program list must resolve, and it must not be empty: an empty `accountInclude`
        // subscribes to the whole chain (DECISIONS 44 — the credit rule this key exists for)
        if self.streams.ws.include()?.is_empty() {
            return Err(ConfigError::Range { field: "streams.ws.programs", rule: "must list at least one program (\"pump\", optionally \"pamm\")" });
        }
        Ok(())
    }

    /// The rules a live (`mode.shadow = false`) config must satisfy on top of the shared ones:
    /// a hot key path, 2–8 nonce accounts — at least one for every position the cap allows —
    /// and a deployed executor — the tree's `[0xE1; 32]`
    /// placeholder is outside the §6.3 `provisional` assert (that covers the §5.7 engine keys
    /// only), so it is refused here [design].  Separate from `validate` so the default build,
    /// which refuses `!shadow` before anything else, can still test it.
    pub fn live_rules(&self) -> Result<(), ConfigError> {
        if self.keys.hot_keypair_path.is_empty() || !(2..=8).contains(&self.keys.nonce_pool.len()) {
            return Err(ConfigError::LiveKeysIncomplete);
        }
        // review batch 8b (2026-10-04): a BUY in flight holds its nonce account until the chain
        // rules on it, and `risk.max_open_positions` buys can be in flight at once.  While the
        // cap was 1 the pool's floor of two covered it; with 3, a pool of two made the third
        // trigger a `no_nonce` skip.  The config's own cap is compared (the engine can only
        // lower it), so the refusal names the two numbers the operator typed
        if self.keys.nonce_pool.len() < self.risk.max_open_positions as usize {
            return Err(ConfigError::NoncePoolBelowPositions { nonces: self.keys.nonce_pool.len(), positions: self.risk.max_open_positions });
        }
        if self.executor_program_id()? == executor_placeholder() {
            return Err(ConfigError::PlaceholderExecutorInLive);
        }
        // The outcome rule is no longer refused here: the user decided on 2026-10-04 to act on the
        // first sight of every trigger (DECISIONS 98; until then a config that sends refused every
        // cell that was on, 91(m)).  A sighting can only be a launch or a BUY instruction of pump
        // or a verified terminal signed by a listed address (`detector::detect`; a sell never opens
        // anything).  What bounds a false one: the guard on chain (lane W: the lead must hold the
        // coin, `tracked_min` 1; lane C: our buy finds no curve), one unconfirmed trigger per lead,
        // the lead held back after one the backbone never confirmed, the mute, the fee meter.
        Ok(())
    }

    /// `relays` names ⊆ the engine's `landing.relays` (SPEC §9.5) — checked once the engine
    /// JSON is loaded (step 3), or by `check-config` through `read_engine_relays`.  Live: every
    /// engine relay must also have a non-empty `tip_accounts` list (SPEC §6.6: the placeholder
    /// is shadow's only).
    pub fn validate_relays(&self, engine_relays: &[String]) -> Result<(), ConfigError> {
        self.validate_relays_with(engine_relays, &[])
    }

    /// `validate_relays` with the names the engine's `landing.burst` table may use beside
    /// `landing.relays` (`burst::BurstTable::relay_names`: each path's relay and the seven
    /// regional Sender names when a path follows the leader, 2026-09-30).  The burst's own
    /// tip-account rule runs in `burst::BurstPlan::resolve`.
    pub fn validate_relays_with(&self, engine_relays: &[String], also_allowed: &[String]) -> Result<(), ConfigError> {
        for relay in self.relays.keys() {
            // the service lane (`landing.service_relay`, 2026-09-21) is the one relay outside the
            // engine's list: it carries no copies, only tipless RECLAIM / SWEEP sends
            if relay == &self.landing.service_relay {
                continue;
            }
            if !engine_relays.iter().any(|r| r == relay) && !also_allowed.iter().any(|r| r == relay) {
                return Err(ConfigError::RelayNotInEngine { relay: relay.clone() });
            }
        }
        if !self.mode.shadow {
            for relay in engine_relays {
                let listed = self.relays.get(relay).map(|c| !c.tip_accounts.is_empty()).unwrap_or(false);
                if !listed {
                    return Err(ConfigError::TipAccountsMissing { relay: relay.clone() });
                }
            }
        }
        Ok(())
    }

    /// Review E-03 (2026-10-03): every send kind of this config on the engine's landing block —
    /// the burst's BUY paths (or one BUY per engine relay without the burst), the SELL copies, the
    /// tipless RECLAIM and SWEEP on `landing.service_relay` — against the published minimums the
    /// config's relays carry (`burst::check_send_minimums`).  One line per kind and relay under a
    /// minimum.  A config that sends is refused on the first at start; `check-config` prints them
    /// all — a shadow config's as warnings, since nothing of it is ever sent (the shadow configs on
    /// engine v2 carry a zero priority by design).
    pub fn send_minimum_violations(&self, landing: &crate::engine_json::Landing) -> Vec<String> {
        let fees = crate::burst::SendFees {
            engine_relays: &landing.relays,
            tips: &landing.tips,
            priority: landing.priority_fee,
            burst: if self.landing.burst_buys { landing.burst.as_ref() } else { None },
            service_relay: &self.landing.service_relay,
        };
        crate::burst::check_send_minimums(&fees, &self.relays, !self.mode.shadow)
    }

    /// The start-up rule over `send_minimum_violations`: a config that SENDS is refused on the
    /// first line (the error names the send kind and the relay, and says how many more there
    /// are); a shadow config starts and gets the lines back as warnings.
    pub fn send_minimums_at_start(&self, landing: &crate::engine_json::Landing) -> Result<Vec<String>, String> {
        let under = self.send_minimum_violations(landing);
        match under.first() {
            Some(first) if !self.mode.shadow => {
                let more = if under.len() > 1 { format!(" (and {} more: `hft-bot check-config` lists them)", under.len() - 1) } else { String::new() };
                Err(format!("send minimums: {first}{more}"))
            }
            _ => Ok(under),
        }
    }

    /// The 32-byte shadow seed (`keys.shadow_seed`, 64 hex chars, not all one byte).
    pub fn shadow_seed(&self) -> Result<[u8; 32], ConfigError> {
        let seed = parse_hex32(&self.keys.shadow_seed).ok_or(ConfigError::ShadowSeedInvalid)?;
        if seed.iter().all(|b| *b == seed[0]) {
            return Err(ConfigError::ShadowSeedPublic);
        }
        Ok(seed)
    }

    pub fn executor_program_id(&self) -> Result<Pubkey, ConfigError> {
        parse_pubkey(&self.keys.executor_program_id)
            .map_err(|_: WireError| ConfigError::BadPubkey { field: "keys.executor_program_id".into(), value: self.keys.executor_program_id.clone() })
    }

    pub fn shadow_tip_placeholder(&self) -> Result<Pubkey, ConfigError> {
        parse_pubkey(&self.landing.shadow_tip_placeholder).map_err(|_: WireError| ConfigError::BadPubkey {
            field: "landing.shadow_tip_placeholder".into(),
            value: self.landing.shadow_tip_placeholder.clone(),
        })
    }

    /// `keys.nonce_pool` as pubkeys (live mode; `live_rules` bounds the count to 2..=8).
    pub fn nonce_pool_pubkeys(&self) -> Result<Vec<Pubkey>, ConfigError> {
        self.keys
            .nonce_pool
            .iter()
            .map(|a| parse_pubkey(a).map_err(|_: WireError| ConfigError::BadPubkey { field: "keys.nonce_pool".into(), value: a.clone() }))
            .collect()
    }

    /// The hot keypair from `keys.hot_keypair_path` (a Solana CLI JSON array of 64 bytes).  Read
    /// once at start, never logged, never copied; the file must be mode 0600 and owned by us.
    pub fn hot_keypair(&self) -> Result<solana_keypair::Keypair, ConfigError> {
        use std::os::unix::fs::PermissionsExt;
        let path = std::path::Path::new(&self.keys.hot_keypair_path);
        let meta = std::fs::metadata(path).map_err(|e| ConfigError::Io { path: path.to_path_buf(), why: e.to_string() })?;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(ConfigError::Io { path: path.to_path_buf(), why: "the hot keypair file must be mode 0600".into() });
        }
        let text = std::fs::read_to_string(path).map_err(|e| ConfigError::Io { path: path.to_path_buf(), why: e.to_string() })?;
        let bytes: Vec<u8> = serde_json::from_str(&text).map_err(|_| ConfigError::Io { path: path.to_path_buf(), why: "not a JSON byte array".into() })?;
        let arr: [u8; 64] = bytes.as_slice().try_into().map_err(|_| ConfigError::Io { path: path.to_path_buf(), why: "a keypair is 64 bytes".into() })?;
        solana_keypair::Keypair::try_from(&arr[..]).map_err(|_| ConfigError::Io { path: path.to_path_buf(), why: "not a valid ed25519 keypair".into() })
    }

    /// The relays' tip-account lists as pubkeys (validated by `validate`).
    pub fn relay_tip_accounts(&self) -> BTreeMap<String, Vec<Pubkey>> {
        self.relays
            .iter()
            .map(|(name, cfg)| (name.clone(), cfg.tip_accounts.iter().filter_map(|a| parse_pubkey(a).ok()).collect()))
            .collect()
    }

    /// Creates the output, log and recorder directories at start so an unwritable path fails
    /// in the first second (the scorer's `prepare_dirs`).
    pub fn prepare_dirs(&self) -> Result<(), ConfigError> {
        for (field, p) in [("paths.out_dir", &self.paths.out_dir), ("paths.log_dir", &self.paths.log_dir), ("paths.recorder_dir", &self.paths.recorder_dir)] {
            if is_forbidden_output_path(p) {
                return Err(ConfigError::ForbiddenPath { field, path: p.clone() });
            }
            std::fs::create_dir_all(p).map_err(|e| ConfigError::Io { path: p.clone(), why: e.to_string() })?;
        }
        Ok(())
    }

    /// The config with the shadow seed redacted and every string passed through `redact`
    /// (a URL that carried a key could otherwise leak) — what `config_effective.json` holds.
    pub fn effective_json(&self, api_key: Option<&str>) -> Result<String, ConfigError> {
        let mut v = serde_json::to_value(self).map_err(|e| ConfigError::Parse { path: PathBuf::from("<effective>"), why: e.to_string() })?;
        if let Some(seed) = v.pointer_mut("/keys/shadow_seed") {
            *seed = serde_json::Value::String("<redacted>".into());
        }
        redact_json(&mut v, api_key);
        serde_json::to_string_pretty(&v).map_err(|e| ConfigError::Parse { path: PathBuf::from("<effective>"), why: e.to_string() })
    }

    /// Writes `<out_dir>/config_effective.json` atomically (temp file + rename).
    pub fn write_effective(&self, api_key: Option<&str>) -> Result<PathBuf, ConfigError> {
        let text = self.effective_json(api_key)?;
        let target = self.paths.out_dir.join("config_effective.json");
        let tmp = self.paths.out_dir.join(format!(".config_effective.{}.tmp", std::process::id()));
        std::fs::write(&tmp, text).map_err(|e| ConfigError::Io { path: tmp.clone(), why: e.to_string() })?;
        std::fs::rename(&tmp, &target).map_err(|e| ConfigError::Io { path: target.clone(), why: e.to_string() })?;
        Ok(target)
    }
}

fn redact_json(v: &mut serde_json::Value, api_key: Option<&str>) {
    match v {
        serde_json::Value::String(s) => *s = redact(s, api_key),
        serde_json::Value::Array(a) => a.iter_mut().for_each(|x| redact_json(x, api_key)),
        serde_json::Value::Object(o) => o.values_mut().for_each(|x| redact_json(x, api_key)),
        _ => {}
    }
}

/// An output directory may never sit under `research/` or `study_archive/` (CLAUDE.md §7:
/// read-only; the symlink `study_archive → ~/study_archive` resolves to a path with the same
/// component).  A lexical rule on the components, so it holds before the directory exists.
pub fn is_forbidden_output_path(p: &Path) -> bool {
    p.components().any(|c| {
        let c = c.as_os_str();
        c == "research" || c == "study_archive"
    })
}

fn parse_hex32(s: &str) -> Option<[u8; 32]> {
    let s = s.trim();
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in s.as_bytes().chunks(2).enumerate() {
        let hi = (chunk[0] as char).to_digit(16)?;
        let lo = (chunk[1] as char).to_digit(16)?;
        out[i] = (hi * 16 + lo) as u8;
    }
    Some(out)
}

/// A fresh 32-byte seed as 64 hex chars — from the OS RNG through `Keypair::new()` (no extra
/// dependency).  Used by the tests; the `--init-shadow-seed` flag older docs name was never
/// built (the runbook's one-liner makes the seed).
pub fn generate_shadow_seed_hex() -> String {
    let k = solana_keypair::Keypair::new();
    k.secret_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

/// Reads `landing.relays` from the engine JSON without loading the engine (that is step 3's
/// `engine_json.rs`); `None` when the file is absent or has no such key.
/// The relay names the engine's `landing.burst` table may use (`burst::BurstTable::relay_names`),
/// read without loading the engine — empty when the file has no table (or does not parse; the
/// start-up load reports that).
pub fn read_engine_burst_relays(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    match v.get("landing").and_then(|l| l.get("burst")) {
        Some(b) => crate::burst::BurstTable::parse(b).map(|t| t.relay_names()).unwrap_or_default(),
        None => Vec::new(),
    }
}

pub fn read_engine_relays(path: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let relays = v.get("landing")?.get("relays")?.as_array()?;
    Some(relays.iter().filter_map(|r| r.as_str().map(String::from)).collect())
}

// ------------------------------------------------------------------ the API key

/// The Helius key.  `Debug` / `Display` print `<redacted>`; the value is reachable only through
/// `expose()` at the one place a URL is assembled.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// A fixture key for tests (never a real one).
    #[cfg(test)]
    pub fn test_key(s: &str) -> Self {
        ApiKey(s.to_string())
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

impl fmt::Display for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// Reads `HELIUS_API_KEY` from the environment, then from the first of `./.env`,
/// `scorer/.env`, `../scorer/.env` that has it (`KEY=value` lines, optional `export` prefix
/// and quotes; every other line is ignored).  The value is never logged (copied from
/// `scorer/src/config.rs:931-957`).
pub fn load_api_key() -> Result<ApiKey, String> {
    if let Ok(k) = std::env::var("HELIUS_API_KEY") {
        let k = k.trim();
        if !k.is_empty() {
            return Ok(ApiKey(k.to_string()));
        }
    }
    for candidate in [".env", "scorer/.env", "../scorer/.env"] {
        if let Some(k) = key_from_env_file(Path::new(candidate)) {
            return Ok(ApiKey(k));
        }
    }
    Err("HELIUS_API_KEY is not set: export it or put HELIUS_API_KEY=<key> into ./.env or scorer/.env".to_string())
}

/// A relay's own credential (2026-09-21): `NODE1_API_KEY` (the account UUID) or `SENDER_API_KEY`,
/// from the environment first, then the same `.env` files `load_api_key` reads, under that NAME.
/// `None` when unset — the lane then runs unauthenticated (Sender, Jito) or refuses to connect
/// (node1, which needs the UUID).  Never printed.
pub fn load_named_key(name: &str) -> Option<ApiKey> {
    if let Ok(k) = std::env::var(name) {
        let k = k.trim();
        if !k.is_empty() {
            return Some(ApiKey(k.to_string()));
        }
    }
    for candidate in [".env", "scorer/.env", "../scorer/.env"] {
        if let Some(k) = named_key_from_env_file(Path::new(candidate), name) {
            return Some(ApiKey(k));
        }
    }
    None
}

fn named_key_from_env_file(path: &Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line);
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == name {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

fn key_from_env_file(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line);
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == "HELIUS_API_KEY" {
                let v = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// One redaction for every transport error, record and log line (SPEC §9.7): replaces the key
/// value (when known) and any `api-key=…` / `x-token=…` query value with `<redacted>`.
pub fn redact(text: &str, api_key: Option<&str>) -> String {
    let mut out = match api_key {
        Some(k) if !k.is_empty() => text.replace(k, "<redacted>"),
        _ => text.to_string(),
    };
    for marker in ["api-key=", "api_key=", "x-token=", "x_token="] {
        let mut from = 0;
        while let Some(pos) = out[from..].find(marker) {
            let start = from + pos + marker.len();
            let end = out[start..].find(['&', '"', '\'', ' ', '\n']).map(|e| start + e).unwrap_or(out.len());
            if &out[start..end] != "<redacted>" {
                out.replace_range(start..end, "<redacted>");
            }
            from = start + "<redacted>".len();
        }
    }
    out
}

/// Where a redacted transport error lands in logs: convenience over `redact`.
pub fn redact_err(e: &dyn fmt::Display, api_key: Option<&str>) -> String {
    redact(&e.to_string(), api_key)
}

#[cfg(test)]
#[path = "config_tests.rs"]
pub(crate) mod tests;
