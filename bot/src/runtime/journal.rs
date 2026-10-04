//! The intent journal — the small append that replaced the whole-book snapshot queued before
//! every send (step 3D of `docs/NEXT_SESSION.md`; plan `bot/plan_2026-09-30/S1_feeds_and_decision_thread.md`
//! D1).  Methods of `Runtime`; split out so `runtime/mod.rs` does not grow.
//!
//! **The crash rule is unchanged** (SPEC §7.6, `runtime/tests.rs::intent_journaled_before_send`):
//! an intent is on its way to the disk as `Built`, with its seed, its nonce and every copy's
//! signature, BEFORE the first copy leaves.  Stated exactly (review 2026-10-03, B5): the line is
//! QUEUED to the writer thread before the send and written (`write_all` + `sync_data`) after it,
//! behind any queued snapshot, so a process death inside that window loses the line; a restart
//! recovers every intent whose line was written.  The loss is bounded — the nonce's value on
//! chain decides the intent, the seed carries the run id, and the start-up orphan sweep finds a
//! landed buy's tokens (SPEC §7.6).
//! What changed is the cost on the decision thread: `queue_book_write` cloned and serialised the
//! whole book (up to `BOOK_HISTORY` = 2,000 positions and intents plus every seed ever used —
//! hundreds of KB once a run is a few hours old) per send; the journal line is one `BookIntent`
//! and three integers, well under a kilobyte, and the writer thread appends it with `write_all`
//! + `sync_data` (`writer.rs`, `Job::Append`).
//!
//! **Files.** `<out_dir>/book_journal.jsonl`, one `JournalLine` per line.  The periodic
//! `checkpoint()` (`ops.book_checkpoint_interval_s`) and the shutdown still write the full
//! `book.json` / `nonces.json`, and queue the journal's truncation AFTER them: the writer's FIFO
//! puts the snapshot on the disk first, so at every instant the disk holds either the intent in
//! the snapshot, or in the journal, or both — never in neither.
//!
//! **Restart** (`Runtime::new`): the snapshot is loaded (`Book::load_checked`), then every
//! journal line whose intent id is not below the snapshot's `next_intent_id` is folded onto it —
//! the intent is pushed with the phase the line recorded (`Built`), its seed joins `seeds_used`,
//! and `next_intent_id` advances past it.  A line the snapshot already covers (a crash between
//! the snapshot's rename and the truncation) is skipped by that rule.  The ids are monotonic and
//! never reused (`landing.rs`), which is what makes the rule exact.  A torn LAST line — the
//! process died inside the append — is tolerated and counted; a torn EARLIER line means the file
//! was damaged, and the run refuses to start exactly as it does on a `book.json` that will not
//! parse (`book.rs::load_checked`).
//!
//! **What the fold does not do.** It does not put the nonce slot back `InFlight`: the pool is
//! rebuilt at start (synthetic in shadow, read from the chain live, `install_live_nonces`), and
//! the chain's value of the account — unchanged, or advanced by the copy that landed — is what
//! decides whether that copy can still be included.  The line carries the slot as the pool held
//! it at the send, for the record a restart reads.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Runtime;
use crate::book::{Book, BookIntent};
use crate::landing::NonceSlot;

/// `<out_dir>/book_journal.jsonl`.
pub const JOURNAL_FILE: &str = "book_journal.jsonl";

/// One line: the intent as the book holds it before the send.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JournalLine {
    /// 1, 2, … within the run that wrote it (for the eye; the fold keys on the intent id)
    pub seq: u64,
    pub run_id: u64,
    /// the book's `next_intent_id` after this intent was allocated
    pub next_intent_id: u64,
    pub intent: BookIntent,
    /// the leased nonce slot as the pool held it at the send (`InFlight(id)`); `None` on a SELL
    #[serde(default)]
    pub nonce_slot: Option<NonceSlot>,
}

/// What a fold found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fold {
    /// lines read (a torn tail is not counted here)
    pub lines: usize,
    /// intents the snapshot did not have, now in the book
    pub folded: usize,
    /// lines the snapshot already covered
    pub already_in_snapshot: usize,
    /// the last line did not parse (the process died inside the append) — tolerated
    pub torn_tail: bool,
}

/// Folds `<dir>/book_journal.jsonl` onto `book`.  No file = nothing to do.  `Err` = a line other
/// than the last does not parse: the run must not start on top of it.
pub fn fold(dir: &Path, book: &mut Book) -> std::io::Result<Fold> {
    let path = dir.join(JOURNAL_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Fold::default()),
        Err(e) => return Err(e),
    };
    fold_text(&text, book).map_err(|bad| {
        std::io::Error::other(format!(
            "{} line {bad} does not parse: the journal carries intents sent after the last checkpoint — move it aside deliberately, never start on top of it",
            path.display()
        ))
    })
}

/// The fold on the file's text.  `Err(n)` names the 1-based line that does not parse.
pub fn fold_text(text: &str, book: &mut Book) -> Result<Fold, usize> {
    let lines: Vec<&str> = text.split('\n').filter(|l| !l.trim().is_empty()).collect();
    let mut out = Fold::default();
    for (i, raw) in lines.iter().enumerate() {
        let line: JournalLine = match serde_json::from_str(raw) {
            Ok(l) => l,
            Err(_) if i + 1 == lines.len() => {
                out.torn_tail = true;
                break;
            }
            Err(_) => return Err(i + 1),
        };
        out.lines += 1;
        // the snapshot's `next_intent_id` is the first id it does NOT hold (ids are monotonic
        // and never reused): everything at or past it was sent after the snapshot
        if line.intent.id < book.next_intent_id || book.intents.iter().any(|b| b.id == line.intent.id) {
            out.already_in_snapshot += 1;
            continue;
        }
        let seed = line.intent.seed.as_bytes();
        if seed.len() == 12 {
            let mut a = [0u8; 12];
            a.copy_from_slice(seed);
            book.seeds_used.insert(a);
        }
        book.next_intent_id = book.next_intent_id.max(line.next_intent_id).max(line.intent.id + 1);
        book.intents.push(line.intent);
        out.folded += 1;
    }
    Ok(out)
}

impl Runtime {
    /// Queues the journal line of `self.book.intents[ix]` — called where the whole-book
    /// snapshot used to be queued, after the intent is pushed as `Built` and before the first
    /// copy is sent (`runtime/build.rs`).  Money state: the writer never drops it.
    pub(crate) fn journal_intent(&mut self, ix: usize) {
        let Some(intent) = self.book.intents.get(ix) else { return };
        self.journal_seq += 1;
        let nonce_slot = intent.nonce.and_then(|acct| self.landing.nonces.slot_of(&acct).copied());
        let line = JournalLine { seq: self.journal_seq, run_id: self.cfg.run_id, next_intent_id: self.book.next_intent_id, intent: intent.clone(), nonce_slot };
        match serde_json::to_string(&line) {
            Ok(s) => {
                if self.writer.append(s) {
                    self.counters.journal_appends += 1;
                } else {
                    let text = self.writer.errors.last_message();
                    self.note_write_failure(&format!("journal append: {text}"));
                }
            }
            Err(e) => self.note_write_failure(&format!("serialise the journal line: {e}")),
        }
        self.sync_writer_failures();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exit_loop::IntentPhase;
    use crate::templates::Template;
    use solana_pubkey::Pubkey;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn line(seq: u64, id: u64, seed: &str) -> String {
        let l = JournalLine {
            seq,
            run_id: 7,
            next_intent_id: id + 1,
            intent: BookIntent {
                id,
                template: Template::Buy,
                mint: pk(1),
                built_slot: 100,
                deadline_slot: 108,
                seed: seed.to_string(),
                nonce: Some(pk(3)),
                copy_sigs: vec!["a".repeat(88), "b".repeat(88)],
                phase: IntentPhase::Built,
                paper: true,
            },
            nonce_slot: None,
        };
        serde_json::to_string(&l).unwrap()
    }

    /// Snapshot `next_intent_id = 5`; the journal holds 4 (already in it), 5 and 6 (sent after
    /// it): the loaded book has both, both seeds are used, `next_intent_id` is 7.
    #[test]
    fn journal_folds_onto_the_snapshot_at_restart() {
        let mut book = Book::new(7);
        book.next_intent_id = 5;
        let text = format!("{}\n{}\n{}\n", line(1, 4, "000000000004"), line(2, 5, "000000000005"), line(3, 6, "000000000006"));
        let f = fold_text(&text, &mut book).unwrap();
        assert_eq!(f, Fold { lines: 3, folded: 2, already_in_snapshot: 1, torn_tail: false });
        assert_eq!(book.intents.iter().map(|b| b.id).collect::<Vec<_>>(), vec![5, 6]);
        assert!(book.intents.iter().all(|b| b.phase == IntentPhase::Built));
        assert!(book.seeds_used.contains(b"000000000005") && book.seeds_used.contains(b"000000000006"));
        assert!(!book.seeds_used.contains(b"000000000004"), "the snapshot's own seed set is the snapshot's business");
        assert_eq!(book.next_intent_id, 7);
        // a book with no snapshot at all (a crash before the first checkpoint) folds everything
        let mut fresh = Book::new(8);
        let f = fold_text(&text, &mut fresh).unwrap();
        assert_eq!((f.folded, fresh.next_intent_id), (3, 7));
    }

    /// The process died inside the last append: tolerated, counted, the whole lines are folded.
    /// A damaged EARLIER line refuses the start, naming the line.
    #[test]
    fn a_torn_last_line_is_tolerated_a_torn_middle_line_refuses() {
        let mut book = Book::new(7);
        let torn_tail = format!("{}\n{}", line(1, 0, "000000000000"), &line(2, 1, "000000000001")[..40]);
        let f = fold_text(&torn_tail, &mut book).unwrap();
        assert_eq!((f.lines, f.folded, f.torn_tail), (1, 1, true));
        assert_eq!(book.next_intent_id, 1);
        let mut book = Book::new(7);
        let torn_middle = format!("{}\n{}\n{}\n", line(1, 0, "000000000000"), &line(2, 1, "000000000001")[..40], line(3, 2, "000000000002"));
        assert_eq!(fold_text(&torn_middle, &mut book), Err(2));
        // and through the file path, with the refusal's wording
        let dir = std::env::temp_dir().join(format!("hft-journal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(JOURNAL_FILE), torn_middle).unwrap();
        let e = fold(&dir, &mut Book::new(7)).unwrap_err();
        assert!(e.to_string().contains("line 2 does not parse"), "{e}");
        // no file: nothing to do
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(fold(&dir, &mut Book::new(7)).unwrap(), Fold::default());
    }
}
