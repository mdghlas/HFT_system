//! Proposed integration tests for the operator console's data contract (review J, 2026-10-03).
//! Belongs in: bot/tests/console_status.rs (integration test; uses only the crate's public API).
//! Both tests FAIL on the tree as of commit bb6e7cb + the uncommitted 2026-10-03 work.
//!
//! Run (on the box, by the lead): cargo test --features laserstream --test console_status

use std::path::Path;
use std::sync::Arc;

use hft_bot::ingest::Pipeline;
use hft_bot::list::{ListHandle, ListSnapshot};
use hft_bot::types::StreamId;

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("hft-review-j-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

fn empty_list() -> ListHandle {
    let snap: Arc<ListSnapshot> = ListSnapshot::parse(r#"{"entries":[]}"#.to_string(), Path::new("<none>"), 0).expect("parse");
    ListHandle::new(snap)
}

/// The backbone must have its own row in the Status event (the console's Feeds panel and every
/// lead "over LaserStream" are measured against it).  Today `ingest/status.rs:105-147` pushes rows
/// for ws (always), preconf, shred and preproc only; `counters.frames_laser` is never reported.
#[test]
fn status_carries_a_laserstream_row() {
    let dir = tmp_dir("laser-row");
    let mut p = Pipeline::new(&dir, "t", empty_list()).expect("pipeline");
    p.counters.frames_laser = 6_000;
    p.counters.bytes_laser = 1_000_000;
    p.counters.first_unix_ns = 1_000_000_000_000;
    p.counters.last_unix_ns = 1_060_000_000_000;
    let st = p.status(1_060_000_000_000);
    assert!(
        st.streams.iter().any(|s| s.stream == StreamId::Laser && s.messages == 6_000),
        "no LaserStream row in Status.streams: {:?}",
        st.streams.iter().map(|s| (s.stream.label(), s.messages)).collect::<Vec<_>>()
    );
    // and a run whose only feed is LaserStream (config.burst.json: streams.ws.enabled = false)
    // must not show a "ws" row carrying the run's gaps and reconnects
    assert!(
        !st.streams.iter().any(|s| s.stream == StreamId::Ws && s.messages == 0),
        "a ws row with zero messages is reported for a run without the WebSocket feed"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The list's age must be the FILE's age, not the time since this process loaded it.
/// `main.rs:515` loads with `unix0` and `ingest/mod.rs:1121` measures `recv - loaded_unix_ns`, so a
/// list the scorer wrote 12 days ago (the laptop's `scorer/out_v1/follow_list.json`,
/// generated_at 2026-09-21T15:28:15Z) is "0 s old" when a run starts and buys for
/// `list.max_age_s` (7,200 s) on it.
#[test]
fn a_stale_list_file_is_stale_when_loaded() {
    let dir = tmp_dir("stale-list");
    let path = dir.join("follow_list.json");
    std::fs::write(&path, r#"{"generated_at":"2026-09-21T15:28:15Z","slot":449095528,"entries":[]}"#).expect("write");
    // the file's own time says the same as its generated_at (a fix may read either)
    let written = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_004_495);
    std::fs::OpenOptions::new().write(true).open(&path).and_then(|f| f.set_modified(written)).expect("set mtime");
    // 2026-10-03T00:00:00Z
    let now_ns: u64 = 1_790_985_600 * 1_000_000_000;
    let snap = ListSnapshot::load(&path, now_ns).expect("load");
    let handle = ListHandle::new(snap.clone());
    let age_s = handle.age_s(now_ns);
    assert!(age_s > 7_200, "a file generated 11.4 days earlier is reported {age_s} s old (loaded_unix_ns = {})", snap.loaded_unix_ns);
    let _ = std::fs::remove_dir_all(&dir);
}
