//! The paper copies of lane-W triggers skipped ONLY for the coin's age (review batch 10,
//! 2026-10-04; `paper.age_out`; `docs/review_2026-10-03/fixes/batch10_age_out.md`).
//!
//! Why: on the archive a listed hot wallet's buys on coins OLDER than the engine's window (age
//! 301–3000 slots, or age unknown because the coin was created before the recorder saw it) are
//! 15,347 triggers against 23,541 inside it, and at our arrival a copy there earns what a copy
//! inside earns (study 22 addendum I, DECISIONS 97(a)).  That is exploratory.  The confirmation
//! is these rows, on data not yet seen.  **The engine's window does not change, and nothing here
//! is read by a decision, a build or a send.**
//!
//! What a row is: the position an ACTED trigger opens — `PaperBook::open_trigger_key`, the same
//! fill (`R1`, right behind the lead's buy), the same two sizes, the same arms — written under
//! its own name (`ev = "paper_age_out"`) with the coin's age (`age_slots`, `null` when unknown)
//! and the skip its decision row carries (`skip`).  Which triggers: `decide::age_out`.

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

use crate::decide::AgeSkip;
use crate::detector::TriggerKey;
use crate::engine_json::ExitSpecPinned;
use crate::paper::PaperBook;

/// The two fields an age-out row adds to an acted position's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgeOutTag {
    /// the coin's age at the trigger, in slots; `None` = unknown (written as `null`)
    pub age_slots: Option<u64>,
    pub skip: AgeSkip,
}

impl PaperBook {
    /// Opens the acted trigger's paper positions on a trigger `decide` skipped only for the
    /// coin's age, and names them.  Returns how many positions opened (0, 1 or 2: one per paper
    /// size the reserves can fill; 0 with both arm families off).  **Paper only.**
    #[allow(clippy::too_many_arguments)]
    pub fn open_age_out(
        &mut self,
        key: &TriggerKey,
        creator: Pubkey,
        class: &str,
        engine_class: Option<&str>,
        class_ix: usize,
        r1: (u64, u64),
        spec: &ExitSpecPinned,
        tag: AgeOutTag,
    ) -> u64 {
        let before = self.open.len();
        // the acted path itself: whatever it opens is what an acted decision would have opened
        self.open_trigger_key(key, creator, class, engine_class, class_ix, r1, spec);
        for p in &mut self.open[before..] {
            p.age_out = Some(tag);
        }
        let n = (self.open.len() - before) as u64;
        self.opened_age_out += n;
        n
    }
}

#[cfg(test)]
#[path = "paper_age_out_tests.rs"]
mod tests;
