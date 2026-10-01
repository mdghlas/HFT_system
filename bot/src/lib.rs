//! hft-bot — the Phase-2 shadow bot (binding spec: `bot/SPEC.md`).
//!
//! Dependency direction (SPEC §1, left never depends on right):
//! `wire → envelope → streams → detector → decide → templates/landing → book/exits → paper → metrics`;
//! `config`, `clock`, `list`, `engine_json` are leaves read by many.
//!
//! Step 1b: `config`, `clock`, `wire`, `templates`, `classify`, `landing`, `types`.  Step 2:
//! `frame`, `envelope`, `streams/{ws,wsframe,recorder,replay,rpc}`, `detector`, `list`,
//! `ingest` (the record / replay pipeline).  Step 3: `engine_json`, `decide`, `book`,
//! `exit_loop`, `metrics` and the `run` mode of `main`.  `paper` and `hft-replay-join` come in
//! step 4 (SPEC §12).
//!
//! The shadow contract (SPEC §0): the default build sends nothing.  The only `Sender` in this
//! crate is `landing::ShadowSender`, which records and opens no socket; `mode.shadow = false`
//! without the `live` cargo feature is a fatal config error (`config::validate`).

pub mod alt;
pub mod book;
/// the buy burst: the engine's per-path fee table and its per-intent targets (step 3A part 3, 2026-09-30)
pub mod burst;
pub mod classify;
pub mod clock;
/// a coin's derived addresses, once per coin (step 3D, 2026-09-30)
pub mod coin_addrs;
pub mod config;
pub mod decide;
pub mod detector;
pub mod drift;
pub mod engine_json;
pub mod envelope;
pub mod exit_loop;
pub mod frame;
pub mod ingest;
pub mod landing;
/// the leader → Sender-region map and the slot-leader window (step 3A part 3, 2026-09-30)
pub mod leader_map;
/// the buy's priority-fee rule (step 3B, 2026-09-30): engine keys, off by default
pub mod fee_rule;
pub mod guard_rule;
pub mod list;
pub mod metrics;
pub mod paper;
/// the paper book on its own thread (step 3D, 2026-09-30)
pub mod paper_thread;
/// the relay client — the `live` feature's only network sender (2026-09-21)
#[cfg(feature = "live")]
pub mod relay;
pub mod runtime;
pub mod streams;
pub mod templates;
pub mod types;
pub mod wire;
pub mod writer;

/// The crate version (Cargo.toml).
pub const BOT_VERSION: &str = env!("CARGO_PKG_VERSION");

include!(concat!(env!("OUT_DIR"), "/build_unix.rs"));

/// `true` when this binary was compiled with the `live` feature (Phase 4).  The shadow
/// contract keys on it: SPEC §0, §9.5.
pub const fn live_feature() -> bool {
    cfg!(feature = "live")
}
