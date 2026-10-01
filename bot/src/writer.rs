//! The side writer thread (SPEC §9 item 1; `bot/facts/runtime_and_safety.md:81-83`).
//!
//! `facts/runtime_and_safety.md:81` lists "any `tracing` macro, `println!`, file write" and :83
//! lists "the orphan sweep, the credit meter, the socket writer, **checkpoints**" under "never on
//! the [decision/hot] thread".  The book checkpoint is a temp file + `write_all` + `fsync` +
//! `rename` (`book.rs::write_atomic`), i.e. two fsyncs a minute on the thread that decodes,
//! decides, signs and drives the exit loops.
//!
//! So the decision thread only SERIALISES (bytes in memory, microseconds) and hands the bytes to
//! this thread, which does the I/O.  Since step 3D (2026-09-30, `docs/NEXT_SESSION.md`) that
//! covers everything the decision thread used to write itself: the four newline-JSON logs
//! (`triggers_*`, `decisions_*`, `intents_*`, `live_*` — `Job::Log`, buffered here), the intent
//! journal (`Job::Append`, `runtime/journal.rs`) and the snapshots (`Job::File`).  The channel is
//! FIFO with a single consumer, so the order of writes to one path is the order the decision
//! thread produced them — a later checkpoint can never land before an earlier one, and the
//! journal truncation queued after a snapshot can never run before that snapshot is on disk.
//! And the truncation runs ONLY when the last `book.json` write succeeded (2026-09-30 review,
//! `snapshot_ok`): on a full disk or a read-only `out_dir` the temp-file + rename fails while
//! `set_len(0)` on the open journal would still succeed, and the intents whose only durable
//! copy is the journal (SPEC §7.6, `intent_journaled_before_send`) would be gone from the disk.
//! A skipped truncation is counted (`truncate_skipped`) and the next successful snapshot's
//! truncation empties the file.
//!
//! Two classes of job, two rules when the queue is full [design, step 3D]:
//! * **money state** (`File`, `Append`, `Truncate`) is never dropped: the caller waits for a
//!   slot (counted in `waits`) — a full queue means the disk is not keeping up, and losing the
//!   intent that was just sent (SPEC §7.6's crash rule) is worse than a late decision;
//! * **logs** (`Log`, `Line`) are dropped and counted (`log_dropped`) — a log line is evidence,
//!   not state; a run whose `log_lines_dropped` is not 0 is not replay-comparable
//!   (`bot/EXIT_CRITERION.md`).
//!
//! Errors are never discarded: a failed write bumps `failures` and records the message, which the
//! caller turns into a counter and an `Alarm` (§7.6 — a full disk or a read-only `out_dir` must
//! not lose the book silently).

use std::fs::File;
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The newline-JSON logs the writer keeps open, one buffered file each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogId {
    /// `triggers_<stamp>.jsonl` (the pipeline's trigger rows)
    Triggers = 0,
    /// `decisions_<stamp>.jsonl`
    Decisions = 1,
    /// `intents_<stamp>.jsonl`
    Intents = 2,
    /// `live_<stamp>.jsonl`
    Live = 3,
}

const LOG_COUNT: usize = 4;

/// One unit of work for the writer thread.
enum Job {
    /// atomic file write (temp + fsync + rename), `book.rs::write_atomic`
    File { path: PathBuf, bytes: Vec<u8> },
    /// a log file opened by the caller (at start-up, off the hot path), handed over
    AttachLog { id: LogId, path: PathBuf, file: File },
    /// one line of a log; buffered, flushed on `Flush` / `Sync` / at the end
    Log { id: LogId, line: String },
    /// the intent journal, opened for append by the caller
    AttachJournal { path: PathBuf, file: File },
    /// one journal line: `write_all` + `sync_data`, never buffered
    Append { line: String },
    /// the journal is emptied (after the snapshot queued before it has landed)
    TruncateJournal,
    /// flush every log buffer
    Flush,
    /// flush every log buffer, then answer — the caller waits
    Sync(std::sync::mpsc::SyncSender<()>),
    /// one line on stderr (the §9.2 status line)
    Line(String),
}

/// Shared error state: how many writes failed and what the last one said, plus the two
/// queue counters.
#[derive(Debug, Default)]
pub struct WriteErrors {
    pub failures: AtomicU64,
    pub last: Mutex<String>,
    /// log lines dropped on a full queue (never state)
    pub log_dropped: AtomicU64,
    /// state jobs that found the queue full and waited for a slot
    pub waits: AtomicU64,
    /// journal truncations skipped because the `book.json` write before them failed (the
    /// journal keeps its lines; a failure is also counted in `failures`)
    pub truncate_skipped: AtomicU64,
}

impl WriteErrors {
    fn note(&self, path: &Path, e: &std::io::Error) {
        self.failures.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.last.lock() {
            *g = format!("write {}: {e}", path.display());
        }
    }

    fn note_text(&self, text: String) {
        self.failures.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.last.lock() {
            *g = text;
        }
    }

    pub fn count(&self) -> u64 {
        self.failures.load(Ordering::Relaxed)
    }

    pub fn last_message(&self) -> String {
        self.last.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn log_dropped(&self) -> u64 {
        self.log_dropped.load(Ordering::Relaxed)
    }

    pub fn waits(&self) -> u64 {
        self.waits.load(Ordering::Relaxed)
    }

    pub fn truncate_skipped(&self) -> u64 {
        self.truncate_skipped.load(Ordering::Relaxed)
    }
}

/// The handle the decision thread holds.
#[derive(Debug)]
pub struct Writer {
    tx: Option<std::sync::mpsc::SyncSender<Job>>,
    handle: Option<std::thread::JoinHandle<()>>,
    pub errors: Arc<WriteErrors>,
}

/// Bounded so a stalled disk can never grow the queue without limit.  The logs write a few
/// lines a second at most (one per listed-signer frame, decision, intent or live event), so
/// this holds many minutes of a stalled disk before a log line is dropped [design, step 3D].
pub const QUEUE: usize = 8_192;

/// The per-log buffer, as the decision thread's own `BufWriter`s had it.
const LOG_BUF: usize = 1 << 16;

impl Default for Writer {
    fn default() -> Writer {
        Writer::start()
    }
}

/// What the writer thread owns.
struct Files {
    logs: Vec<Option<(PathBuf, BufWriter<File>)>>,
    journal: Option<(PathBuf, File)>,
    /// whether the most recent `book.json` write landed: the journal may be emptied only
    /// behind a snapshot that holds its lines (false until the first one lands)
    snapshot_ok: bool,
}

impl Files {
    fn flush_logs(&mut self, errors: &WriteErrors) {
        for entry in self.logs.iter_mut().flatten() {
            if let Err(e) = entry.1.flush() {
                errors.note(&entry.0, &e);
            }
        }
    }

    fn run(&mut self, job: Job, errors: &WriteErrors) {
        match job {
            Job::File { path, bytes } => {
                let result = crate::book::write_atomic(&path, &bytes);
                if path.file_name().and_then(|n| n.to_str()) == Some("book.json") {
                    self.snapshot_ok = result.is_ok();
                }
                if let Err(e) = result {
                    errors.note(&path, &e);
                }
            }
            Job::AttachLog { id, path, file } => {
                let slot = &mut self.logs[id as usize];
                if let Some(old) = slot.as_mut() {
                    let _ = old.1.flush();
                }
                *slot = Some((path, BufWriter::with_capacity(LOG_BUF, file)));
            }
            Job::Log { id, line } => match self.logs[id as usize].as_mut() {
                Some((path, w)) => {
                    if let Err(e) = w.write_all(line.as_bytes()).and_then(|_| w.write_all(b"\n")) {
                        errors.note(path, &e);
                    }
                }
                None => errors.note_text(format!("log {id:?}: no file attached")),
            },
            Job::AttachJournal { path, file } => self.journal = Some((path, file)),
            Job::Append { line } => match self.journal.as_mut() {
                Some((path, f)) => {
                    // the line is on the disk before the next job runs: a crash after the send
                    // finds it (SPEC §7.6)
                    if let Err(e) = f.write_all(line.as_bytes()).and_then(|_| f.write_all(b"\n")).and_then(|_| f.sync_data()) {
                        errors.note(path, &e);
                    }
                }
                None => errors.note_text("journal append: no file attached".into()),
            },
            Job::TruncateJournal => {
                if let Some((path, f)) = self.journal.as_mut() {
                    if !self.snapshot_ok {
                        // the snapshot before this job did not land: the journal is the only
                        // durable copy of what it holds, so it stays (SPEC §7.6)
                        errors.truncate_skipped.fetch_add(1, Ordering::Relaxed);
                        errors.note_text(format!("journal truncate skipped: the book.json write before it failed, {} keeps its lines", path.display()));
                        return;
                    }
                    if let Err(e) = f.set_len(0).and_then(|_| f.seek(std::io::SeekFrom::Start(0)).map(|_| ())).and_then(|_| f.sync_data()) {
                        errors.note(path, &e);
                    }
                }
            }
            Job::Flush => self.flush_logs(errors),
            Job::Sync(reply) => {
                self.flush_logs(errors);
                let _ = reply.send(());
            }
            Job::Line(s) => {
                eprintln!("{s}");
            }
        }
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
                let mut files = Files { logs: (0..LOG_COUNT).map(|_| None).collect(), journal: None, snapshot_ok: false };
                for job in rx {
                    files.run(job, &e2);
                }
                // the queue closed: every buffered line reaches the disk before the thread ends
                files.flush_logs(&e2);
            })
            .ok();
        Writer { tx: Some(tx), handle, errors }
    }

    /// A money-state job: never dropped.  A full queue makes the caller wait for a slot (counted);
    /// a closed queue is a failure (counted, the last message says so).
    fn send_state(&self, job: Job, what: &str) -> bool {
        let Some(tx) = self.tx.as_ref() else {
            self.errors.note_text(format!("{what}: the writer is closed"));
            return false;
        };
        match tx.try_send(job) {
            Ok(()) => true,
            Err(std::sync::mpsc::TrySendError::Full(job)) => {
                self.errors.waits.fetch_add(1, Ordering::Relaxed);
                match tx.send(job) {
                    Ok(()) => true,
                    Err(_) => {
                        self.errors.note_text(format!("{what}: the writer thread is gone"));
                        false
                    }
                }
            }
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                self.errors.note_text(format!("{what}: the writer thread is gone"));
                false
            }
        }
    }

    /// A log job: dropped and counted when the queue is full.
    fn send_log(&self, job: Job) {
        if let Some(tx) = self.tx.as_ref() {
            if tx.try_send(job).is_err() {
                self.errors.log_dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Queues an atomic write.  Returns false when it could not be queued (counted as a failure).
    pub fn file(&self, path: PathBuf, bytes: Vec<u8>) -> bool {
        let what = format!("write {}", path.display());
        self.send_state(Job::File { path, bytes }, &what)
    }

    /// Creates (truncates) the log file on the CALLER's thread — start-up, never the hot path —
    /// and hands it to the writer.
    pub fn attach_log(&self, id: LogId, path: &Path) -> std::io::Result<()> {
        let file = File::create(path)?;
        if !self.send_state(Job::AttachLog { id, path: path.to_path_buf(), file }, "attach log") {
            return Err(std::io::Error::other(self.errors.last_message()));
        }
        Ok(())
    }

    /// One line of a log (already serialised).  Dropped and counted when the queue is full.
    pub fn log(&self, id: LogId, line: String) {
        self.send_log(Job::Log { id, line });
    }

    /// Opens the journal for append (created when missing) on the caller's thread and hands it
    /// over.  What the file already holds was folded onto the book by `journal::fold` before
    /// this is called; the first checkpoint truncates it.
    pub fn attach_journal(&self, path: &Path) -> std::io::Result<()> {
        let file = std::fs::OpenOptions::new().append(true).create(true).open(path)?;
        if !self.send_state(Job::AttachJournal { path: path.to_path_buf(), file }, "attach journal") {
            return Err(std::io::Error::other(self.errors.last_message()));
        }
        Ok(())
    }

    /// One journal line: money state, never dropped.
    pub fn append(&self, line: String) -> bool {
        self.send_state(Job::Append { line }, "journal append")
    }

    /// Empties the journal — queued AFTER the snapshot that carries its lines, so FIFO puts the
    /// snapshot on the disk first; the writer skips it when that snapshot failed.
    pub fn truncate_journal(&self) -> bool {
        self.send_state(Job::TruncateJournal, "journal truncate")
    }

    /// Flushes every log buffer (a job; the caller does not wait).
    pub fn flush(&self) {
        let _ = self.send_state(Job::Flush, "flush");
    }

    /// Flushes every log buffer and WAITS until it is done — the end of a run, and tests that
    /// read a log back.
    pub fn sync(&self) {
        let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel::<()>(1);
        if self.send_state(Job::Sync(reply_tx), "sync") {
            let _ = reply_rx.recv();
        }
    }

    /// Queues one stderr line; a full queue drops it (the line is a report, not state).
    pub fn line(&self, s: String) {
        self.send_log(Job::Line(s));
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

    fn tmp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hft-writer-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn writer_writes_then_joins() {
        let dir = tmp("file");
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
        // a path whose parent cannot be created: `create_dir_all` under a FILE.  Named so no
        // `tmp(tag)` directory of a sibling test can share it (2026-09-30: `tmp("file")` did,
        // and the test failed with IsADirectory whenever it ran second)
        let f = std::env::temp_dir().join(format!("hft-writer-notdir-{}", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        w.file(f.join("nope").join("book.json"), b"{}".to_vec());
        w.finish();
        assert!(w.errors.count() >= 1, "a failed write must be counted, never discarded");
        assert!(!w.errors.last_message().is_empty());
        let _ = std::fs::remove_file(&f);
    }

    /// Lines of two logs interleaved on the queue come out in order within each file, and
    /// `sync` makes them readable before the writer is finished.
    #[test]
    fn writer_log_jobs_keep_per_file_order() {
        let dir = tmp("logs");
        let (a, b) = (dir.join("a.jsonl"), dir.join("b.jsonl"));
        let mut w = Writer::start();
        w.attach_log(LogId::Decisions, &a).unwrap();
        w.attach_log(LogId::Intents, &b).unwrap();
        for i in 0..100 {
            w.log(LogId::Decisions, format!("{{\"a\":{i}}}"));
            w.log(LogId::Intents, format!("{{\"b\":{i}}}"));
        }
        w.sync();
        let ta = std::fs::read_to_string(&a).unwrap();
        let tb = std::fs::read_to_string(&b).unwrap();
        let want_a: Vec<String> = (0..100).map(|i| format!("{{\"a\":{i}}}")).collect();
        let want_b: Vec<String> = (0..100).map(|i| format!("{{\"b\":{i}}}")).collect();
        assert_eq!(ta.lines().collect::<Vec<_>>(), want_a);
        assert_eq!(tb.lines().collect::<Vec<_>>(), want_b);
        w.finish();
        assert_eq!(w.errors.count(), 0);
        assert_eq!(w.errors.log_dropped(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// FIFO: an append, a snapshot and the truncation queued in that order leave the snapshot on
    /// the disk and the journal empty; an append after the truncation is the file's only line.
    #[test]
    fn writer_append_then_snapshot_then_truncate_in_fifo_order() {
        let dir = tmp("journal");
        let j = dir.join("book_journal.jsonl");
        let snap = dir.join("book.json");
        let mut w = Writer::start();
        w.attach_journal(&j).unwrap();
        assert!(w.append("{\"seq\":1}".into()));
        assert!(w.append("{\"seq\":2}".into()));
        w.sync();
        assert_eq!(std::fs::read_to_string(&j).unwrap(), "{\"seq\":1}\n{\"seq\":2}\n");
        assert!(w.file(snap.clone(), b"{\"snapshot\":true}".to_vec()));
        assert!(w.truncate_journal());
        assert!(w.append("{\"seq\":3}".into()));
        w.finish();
        assert_eq!(std::fs::read_to_string(&snap).unwrap(), "{\"snapshot\":true}");
        assert_eq!(std::fs::read_to_string(&j).unwrap(), "{\"seq\":3}\n", "truncated after the snapshot, then the new line");
        assert_eq!(w.errors.count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The crash rule survives a failed snapshot (2026-09-30 review): a `book.json` write that
    /// fails (its parent is a FILE) followed by the truncation leaves every journal line in
    /// place and counts the skip; a snapshot that then lands lets the next truncation run.
    #[test]
    fn writer_keeps_the_journal_when_the_snapshot_before_the_truncation_failed() {
        let dir = tmp("keepjournal");
        let j = dir.join("book_journal.jsonl");
        let not_a_dir = dir.join("notdir");
        std::fs::write(&not_a_dir, b"x").unwrap();
        let mut w = Writer::start();
        w.attach_journal(&j).unwrap();
        assert!(w.append("{\"seq\":1}".into()));
        assert!(w.append("{\"seq\":2}".into()));
        // the snapshot cannot be written: `create_dir_all` under a file fails
        assert!(w.file(not_a_dir.join("nope").join("book.json"), b"{}".to_vec()));
        assert!(w.truncate_journal());
        w.sync();
        assert_eq!(std::fs::read_to_string(&j).unwrap(), "{\"seq\":1}\n{\"seq\":2}\n", "the journal keeps its lines: they are the only durable copy");
        assert_eq!(w.errors.truncate_skipped(), 1);
        assert!(w.errors.count() >= 2, "the failed write and the skipped truncation are both counted");
        assert!(w.errors.last_message().contains("truncate skipped"), "{}", w.errors.last_message());
        // a good snapshot, then the truncation runs; a nonces.json write never decides it
        assert!(w.file(dir.join("book.json"), b"{\"snapshot\":true}".to_vec()));
        assert!(w.file(dir.join("nonces.json"), b"{}".to_vec()));
        assert!(w.truncate_journal());
        w.finish();
        assert_eq!(std::fs::read_to_string(&j).unwrap(), "", "emptied behind the snapshot that landed");
        assert_eq!(w.errors.truncate_skipped(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A journal reopened for append keeps what an earlier writer left (the crash case a
    /// restart folds), and a new writer appends behind it.
    #[test]
    fn writer_reopens_the_journal_without_losing_lines() {
        let dir = tmp("reopen");
        let j = dir.join("book_journal.jsonl");
        {
            let mut w = Writer::start();
            w.attach_journal(&j).unwrap();
            w.append("{\"seq\":1}".into());
            w.finish();
        }
        let mut w = Writer::start();
        w.attach_journal(&j).unwrap();
        w.append("{\"seq\":2}".into());
        w.finish();
        assert_eq!(std::fs::read_to_string(&j).unwrap(), "{\"seq\":1}\n{\"seq\":2}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
