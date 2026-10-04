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
/// the hot core: the kernel's isolation state and the per-core lock (review J2 + HI-8, 2026-10-03)
pub mod cores;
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
/// the outcome rule's switch per source and lane (review 2026-10-03; `streams.act_without_outcome`)
pub mod outcome;
pub mod paper;
/// the reversed target's exits as paper-arm values, and the arm families' switches (review batch 9)
pub mod paper_arms;
/// the paper arms on our own landed fill (review batch 9; live runs)
pub mod paper_own;
/// the paper copies of lane-W triggers skipped only for the coin's age (review batch 10)
pub mod paper_age_out;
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
pub const PKG_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The git commit this binary was built from (`build.rs`, review J4, 2026-10-03): twelve hex
/// characters of HEAD; `-dirty` appended when the files the binary is compiled from (`src/`,
/// `build.rs`, `build_version.rs`, `Cargo.toml`, `Cargo.lock`) differed from that commit, or
/// could not be compared; `unknown` when the build had no git or no repository.
pub const GIT_COMMIT: &str = env!("HFT_GIT_COMMIT");

/// The cargo features this binary was built with: `default`, `laserstream`, `live` or
/// `laserstream,live` (`build.rs`).
pub const BUILD_FEATURES: &str = env!("HFT_BUILD_FEATURES");

/// The version string: `<crate version> (commit <GIT_COMMIT>, features <BUILD_FEATURES>)` — what
/// `hft-bot --version`, `check-config`, the start-up line, every frame file's header and the
/// metrics socket's `Hello` carry, so the console's "the binary matches the repository commit"
/// check has something to compare (`git rev-parse --short=12 HEAD`).  Until the 2026-10-03 review
/// it was the crate version alone, the same for every build.
pub const BOT_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (commit ", env!("HFT_GIT_COMMIT"), ", features ", env!("HFT_BUILD_FEATURES"), ")");

include!(concat!(env!("OUT_DIR"), "/build_unix.rs"));

/// `true` when this binary was compiled with the `live` feature (Phase 4).  The shadow
/// contract keys on it: SPEC §0, §9.5.
pub const fn live_feature() -> bool {
    cfg!(feature = "live")
}

/// The build script's rules (`build_version.rs`, which `build.rs` includes), mounted here so they
/// are unit-tested.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../build_version.rs"]
mod build_version;

#[cfg(test)]
mod version_tests {
    use super::build_version::{describe_commit, features_string, git_commit, git_head_files};

    /// Review J4 (2026-10-03): `--version` and the metrics `Hello` said `0.1.0` for every build,
    /// so the console's "the binary matches the repository commit" check could not pass.  The
    /// version string names the commit the binary was built from — with `-dirty` when its sources
    /// differ from that commit — and the features it was built with.
    #[test]
    fn the_version_names_the_commit_and_the_features() {
        let c = crate::GIT_COMMIT;
        let hash = c.strip_suffix("-dirty").unwrap_or(c);
        assert!(
            c == "unknown" || (hash.len() >= 12 && hash.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())),
            "the commit is twelve hex characters (plus -dirty), or `unknown` where there is no git: {c:?}"
        );
        let want = features_string(cfg!(feature = "laserstream"), cfg!(feature = "live"));
        assert_eq!(crate::BUILD_FEATURES, want, "the features this very test binary was built with");
        assert_eq!(crate::BOT_VERSION, format!("{} (commit {c}, features {want})", crate::PKG_VERSION));
        assert_eq!(crate::PKG_VERSION, env!("CARGO_PKG_VERSION"));
    }

    /// The build script's wording of a commit, and its answer where there is no git at all — the
    /// test runs no real git unless the machine has one, and passes either way.
    #[test]
    fn the_commit_is_worded_by_one_rule_and_unknown_without_git() {
        assert_eq!(describe_commit(Some("bb6e7cb5fd31\n"), Some(false)), "bb6e7cb5fd31");
        assert_eq!(describe_commit(Some("bb6e7cb5fd31"), Some(true)), "bb6e7cb5fd31-dirty");
        assert_eq!(describe_commit(Some("BB6E7CB5FD31"), Some(false)), "bb6e7cb5fd31");
        assert_eq!(describe_commit(Some("bb6e7cb5fd31"), None), "bb6e7cb5fd31-dirty", "a tree that could not be checked is not reported clean");
        assert_eq!(describe_commit(None, Some(false)), "unknown");
        assert_eq!(describe_commit(Some(""), None), "unknown");
        assert_eq!(describe_commit(Some("fatal: not a git repository"), None), "unknown", "only a hash is a hash");
        assert_eq!((features_string(false, false), features_string(true, false), features_string(false, true), features_string(true, true)), ("default", "laserstream", "live", "laserstream,live"));
        // git absent: a program that does not exist
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(git_commit("hft-no-such-git-program", here), "unknown");
        assert!(git_head_files("hft-no-such-git-program", here).is_empty());
        // not a repository (a directory outside any work tree): `unknown` whether or not the
        // machine has git
        let outside = std::env::temp_dir().join(format!("hft-version-{}", std::process::id()));
        std::fs::create_dir_all(&outside).expect("mkdir");
        let c = git_commit("git", &outside);
        let _ = std::fs::remove_dir_all(&outside);
        assert!(c == "unknown" || c.strip_suffix("-dirty").unwrap_or(&c).bytes().all(|b| b.is_ascii_hexdigit()), "{c:?}");
    }
}
