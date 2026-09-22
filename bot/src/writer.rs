//! The side writer thread (SPEC §9 item 1; `bot/facts/runtime_and_safety.md:81-83`).
//!
//! `facts/runtime_and_safety.md:81` lists "any `tracing` macro, `println!`, file write" and :83
//! lists "the orphan sweep, the credit meter, the socket writer, **checkpoints**" under "never on
//! the [decision/hot] thread".  The book checkpoint is a temp file + `write_all` + `fsync` +
//! `rename` (`book.rs::write_atomic`), i.e. two fsyncs a minute on the thread that decodes,
//! decides, signs and drives the exit loops.
//!
//! So the decision thread only SERIALISES (bytes in memory, microseconds) and hands the bytes to
//! this thread, which does the I/O.  The channel is FIFO with a single consumer, so the order of
//! writes to one path is the order the decision thread produced them — a later checkpoint can
//! never land before an earlier one.
//!
//! Errors are never discarded: a failed write bumps `failures` and records the message, which the
//! caller turns into a counter and an `Alarm` (§7.6 — a full disk or a read-only `out_dir` must
//! not lose the book silently).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// One unit of work for the writer thread.
enum Job {
    /// atomic file write (temp + fsync + rename), `book.rs::write_atomic`
    File { path: PathBuf, bytes: Vec<u8> },
    /// one line on stderr (the §9.2 status line)
    Line(String),
}

/// Shared error state: how many writes failed and what the last one said.
#[derive(Debug, Default)]
pub struct WriteErrors {
    pub failures: AtomicU64,
    pub last: Mutex<String>,
}

impl WriteErrors {
    fn note(&self, path: &Path, e: &std::io::Error) {
        self.failures.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.last.lock() {
            *g = format!("write {}: {e}", path.display());
        }
    }

    pub fn count(&self) -> u64 {
        self.failures.load(Ordering::Relaxed)
    }

    pub fn last_message(&self) -> String {
        self.last.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

/// The handle the decision thread holds.
#[derive(Debug)]
pub struct Writer {
    tx: Option<std::sync::mpsc::SyncSender<Job>>,
    handle: Option<std::thread::JoinHandle<()>>,
    pub errors: Arc<WriteErrors>,
}

/// Bounded so a stalled disk can never grow the queue without limit; a full queue drops the
/// checkpoint and counts it (the next one carries the same state — checkpoints are snapshots,
/// not increments) [design].
const QUEUE: usize = 64;

impl Default for Writer {
    fn default() -> Writer {
        Writer::start()
    }
}

impl Writer {
    pub fn start() -> Writer {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Job>(QUEUE);
        let errors = Arc::new(WriteErrors::default());
        let e2 = errors.clone();
        let handle = std::thread::Builder::new()
            .name("hft-writer".into())
            .spawn(move || {
                for job in rx {
                    match job {
                        Job::File { path, bytes } => {
                            if let Err(e) = crate::book::write_atomic(&path, &bytes) {
                                e2.note(&path, &e);
                            }
                        }
                        Job::Line(s) => {
                            eprintln!("{s}");
                        }
                    }
                }
            })
            .ok();
        Writer { tx: Some(tx), handle, errors }
    }

    /// Queues an atomic write.  Returns false when the queue was full (counted as a failure).
    pub fn file(&self, path: PathBuf, bytes: Vec<u8>) -> bool {
        let Some(tx) = self.tx.as_ref() else { return false };
        match tx.try_send(Job::File { path: path.clone(), bytes }) {
            Ok(()) => true,
            Err(_) => {
                self.errors.failures.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut g) = self.errors.last.lock() {
                    *g = format!("write queue full: {}", path.display());
                }
                false
            }
        }
    }

    /// Queues one stderr line; a full queue drops it (the line is a report, not state).
    pub fn line(&self, s: String) {
        if let Some(tx) = self.tx.as_ref() {
            let _ = tx.try_send(Job::Line(s));
        }
    }

    /// Closes the queue and waits for every queued write to hit the disk.  Called once, at
    /// shutdown, after the last checkpoint.
    pub fn finish(&mut self) {
        self.tx = None;
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_writes_then_joins() {
        let dir = std::env::temp_dir().join(format!("hft-writer-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("a.json");
        let mut w = Writer::start();
        assert!(w.file(p.clone(), b"{\"a\":1}".to_vec()));
        w.finish();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":1}");
        assert_eq!(w.errors.count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writer_counts_a_failing_path() {
        let mut w = Writer::start();
        // a path whose parent cannot be created: `create_dir_all` under a FILE
        let f = std::env::temp_dir().join(format!("hft-writer-file-{}", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        w.file(f.join("nope").join("book.json"), b"{}".to_vec());
        w.finish();
        assert!(w.errors.count() >= 1, "a failed write must be counted, never discarded");
        assert!(!w.errors.last_message().is_empty());
        let _ = std::fs::remove_file(&f);
    }
}
