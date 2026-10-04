//! The outcome rule's bookkeeping (2026-10-03, DECISIONS 91(m); review 2026-10-03 A1 and the
//! per-cell switch): what a copy with no outcome may do, what waits for the backbone, and what
//! became of it — split out of `ingest/mod.rs`, which is far past the ~900-line rule.
//!
//! It is the same `impl Pipeline`: a child module reads its parent's private fields.
//!
//! * `hold_reason` — may a copy with no outcome decide?  Its CELL must be on
//!   (`outcome::ActWithoutOutcome`: a BAM pre-confirmation or a shred copy × lane C or W), and the
//!   per-lead limits must allow it (one unconfirmed trigger per lead; a lead held back after one
//!   the backbone never showed).
//! * `await_confirmation` / `confirm` / `sweep_unconfirmed` — a signature seen on a trigger feed
//!   waits `CONFIRM_SLOTS` for the backbone's copy; the sweep counts what never came, per feed and
//!   per cell, and feeds the mute's rate.
//! * the Padre intent (review A1) — Padre multicasts 2–3 transactions per intent under one
//!   `(fee payer, nonce)`.  ONE of them waits (`padre_waiting`); the others are `duplicate` rows;
//!   whichever the backbone shows confirms the intent.
//!
//! Everything here runs from records alone, so a replay writes the same rows and counters.

use solana_pubkey::Pubkey;

use super::{Counters, Pipeline, Sighting, TriggerLine};
use crate::detector::Trigger;
use crate::frame::Record;
use crate::outcome::OutcomeCell;
use crate::types::{Lane, Side, StreamId};

/// Slots behind a trigger's own slot after which the backbone is taken to have had its chance to
/// show the transaction (about 4 s at 267 ms a slot; a `processed` copy arrives within one).
pub const CONFIRM_SLOTS: u64 = 16;
/// Triggers waiting for their backbone copy at once (a bound, never reached: a minute holds a few).
pub const UNCONFIRMED_CAP: usize = 4_096;

/// A signature seen on a trigger feed, waiting for the backbone's copy.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unconfirmed {
    pub sig: [u8; 64],
    pub slot: u64,
    pub stream: StreamId,
    pub side: Side,
}

/// What was done with a signature that waits for the backbone: a copy with no outcome that was
/// only logged, one that was decided with no outcome, or a pre-confirmation "success".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Waiting {
    Held,
    ActedBlind,
    Acted,
}

/// One signature waiting for the backbone (`Pipeline::unconfirmed_sigs`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Pending {
    pub lead: Pubkey,
    pub how: Waiting,
    /// the cell of the intent's FIRST copy when that copy carried no outcome and was a buy or a
    /// launch: where its sighting, its lead and its false / not-judged verdict are counted
    pub cell: Option<OutcomeCell>,
    /// the cell of the copy that was decided with no outcome (it can differ from `cell`: a BAM
    /// frame held, then a shred copy acted on)
    pub acted_cell: Option<OutcomeCell>,
    /// the first copy's receive stamp
    pub first_mono_ns: u64,
    /// first copy → the first copy WITH an outcome; counted per cell once the backbone confirms
    pub outcome_lead_ns: Option<i64>,
    /// `counters.gaps` when it was queued: a different value at the sweep means a backbone gap
    /// overlapped its window, and "the backbone never showed it" is then no evidence of anything
    pub gaps_at: u64,
    /// the Padre intent it is a transaction of
    pub padre: Option<(Pubkey, u16)>,
}

impl Pipeline {
    /// Why a copy with no outcome may not decide; `None` = it may.  The copy's CELL — the feed
    /// class that showed it (a BAM pre-confirmation, or the shred tier) × the lane — must be on
    /// in `streams.act_without_outcome`, and then today's per-lead limits apply, whatever the
    /// cell.  A copy that carries an outcome is never held.
    pub(super) fn hold_reason(&self, lead: &Pubkey, stream: StreamId, preconf_status: Option<u8>, lane: Lane) -> Option<&'static str> {
        let cell = OutcomeCell::of(stream, preconf_status, lane)?;
        if !self.rule.allows(cell) {
            return Some("observe");
        }
        if self.lead_suspended_until.get(lead).is_some_and(|until| self.clock.backbone_slot() < *until) {
            return Some("lead_suspended");
        }
        if self.lead_pending.get(lead).is_some_and(|n| *n > 0) {
            return Some("lead_pending");
        }
        if self.unconfirmed.len() >= UNCONFIRMED_CAP {
            // it could not be tracked to its confirmation, so it is not acted on
            return Some("unconfirmed_full");
        }
        None
    }

    /// Queues a signature seen on a trigger feed until the backbone shows it (`confirm`) or
    /// `CONFIRM_SLOTS` pass (`sweep_unconfirmed`).  A signature already waiting only changes what
    /// it waits as.  `cell` is the first copy's cell (see `Pending::cell`).
    pub(super) fn await_confirmation(&mut self, sig: [u8; 64], t: &Trigger, stream: StreamId, how: Waiting, first_mono_ns: u64, cell: Option<OutcomeCell>) {
        if let Some(p) = self.unconfirmed_sigs.get_mut(&sig) {
            p.how = how;
            return;
        }
        if self.unconfirmed.len() >= UNCONFIRMED_CAP {
            return;
        }
        let padre = if t.terminal == crate::detector::Terminal::Padre { t.dedup } else { None };
        self.unconfirmed_sigs.insert(sig, Pending { lead: t.key.lead, how, cell, acted_cell: None, first_mono_ns, outcome_lead_ns: None, gaps_at: self.counters.gaps, padre });
        self.unconfirmed.push_back(Unconfirmed { sig, slot: t.key.slot, stream, side: t.side });
        if let Some(key) = padre {
            self.padre_waiting.insert(key, sig);
        }
    }

    /// A copy WITH an outcome of a signature that waits: the first one times the sighting (first
    /// copy → first copy with an outcome).  Counted per cell when the backbone confirms.
    pub(super) fn note_outcome_copy(&mut self, sig: &[u8; 64], mono_ns: u64) {
        if let Some(p) = self.unconfirmed_sigs.get_mut(sig) {
            if p.cell.is_some() && p.outcome_lead_ns.is_none() {
                // both stamps are the run clock's ns since start: they fit an i64
                p.outcome_lead_ns = Some(mono_ns as i64 - p.first_mono_ns as i64);
            }
        }
    }

    /// The backbone showed the signature — or, for a Padre intent, another transaction of it: it
    /// landed and succeeded.
    pub(super) fn confirm(&mut self, sig: &[u8; 64]) {
        let Some(p) = self.unconfirmed_sigs.remove(sig) else { return };
        self.forget_waiting(sig, &p);
        if p.how == Waiting::ActedBlind {
            if let Some(n) = self.lead_pending.get_mut(&p.lead) {
                *n = n.saturating_sub(1);
            }
        }
        if let (Some(cell), Some(lead_ns)) = (p.cell, p.outcome_lead_ns) {
            self.counters.sighting_lead_ms_by_cell.entry(cell.key().to_string()).or_default().note(lead_ns);
        }
    }

    /// The Padre intent's waiting copy, when it is ANOTHER transaction than `sig`'s own entry
    /// would be: `(its signature, its sighting)`.
    pub(super) fn padre_sibling(&self, key: &(Pubkey, u16)) -> Option<([u8; 64], Sighting)> {
        let w = self.padre_waiting.get(key)?;
        self.seen_triggers.get(w).map(|s| (*w, *s))
    }

    /// A Padre intent whose waiting copy was `from` is decided on another of its transactions,
    /// `to`: what waits for the backbone is `to` from here on, with the first copy's stamp, cell
    /// and lead.
    pub(super) fn requeue_as(&mut self, from: &[u8; 64], to: [u8; 64], t: &Trigger, stream: StreamId) {
        let Some(p) = self.unconfirmed_sigs.remove(from) else { return };
        self.unconfirmed_sigs.insert(to, p);
        self.unconfirmed.push_back(Unconfirmed { sig: to, slot: t.key.slot, stream, side: t.side });
        if let Some(key) = p.padre {
            self.padre_waiting.insert(key, to);
        }
    }

    fn forget_waiting(&mut self, sig: &[u8; 64], p: &Pending) {
        if let Some(key) = p.padre {
            if self.padre_waiting.get(&key) == Some(sig) {
                self.padre_waiting.remove(&key);
            }
        }
    }

    /// Signatures seen on a trigger feed that the backbone has not shown `CONFIRM_SLOTS` after
    /// their slot: counted and written as `unconfirmed` rows, and the lead is held back from
    /// acting without an outcome for `suspend_slots`.  Runs on the backbone's slot boundary,
    /// from records alone, so a replay writes the same rows.
    pub(super) fn sweep_unconfirmed(&mut self, backbone_slot: u64, rec: &Record) {
        if !self.muted_until.is_empty() {
            let mut due: Vec<Pubkey> = self.muted_until.iter().filter(|(_, until)| backbone_slot >= **until).map(|(k, _)| *k).collect();
            due.sort();
            for lead in due {
                self.muted_until.remove(&lead);
                self.lead_failed_run.remove(&lead);
                for d in &self.trigger_feeds {
                    d.unmute(&lead);
                }
                self.counters.leads_unmuted += 1;
                let seq = self.next_seq();
                let mut line = TriggerLine::new(seq, "unmuted", StreamId::Preproc, rec);
                line.slot = backbone_slot;
                line.lead = Some(lead);
                line.note = Some("back in the trigger feeds' subscriptions".into());
                self.emit(&line);
            }
        }
        while self.unconfirmed.front().is_some_and(|u| u.slot + CONFIRM_SLOTS < backbone_slot) {
            let Some(u) = self.unconfirmed.pop_front() else { break };
            let Some(p) = self.unconfirmed_sigs.remove(&u.sig) else {
                continue; // the backbone showed it
            };
            self.forget_waiting(&u.sig, &p);
            let (lead, how) = (p.lead, p.how);
            // The per-cell verdict (review 2026-10-03).  "The backbone never showed it" is evidence
            // that the transaction failed only while the backbone was whole: a window that a
            // backbone gap overlapped is NOT judged — counted apart, or one reconnect would read
            // as a burst of false sightings.
            let judged = p.gaps_at == self.counters.gaps;
            if let Some(cell) = p.cell {
                let c = &mut self.counters;
                Counters::bump(if judged { &mut c.sightings_false_by_cell } else { &mut c.sightings_unjudged_by_cell }, cell.key().to_string());
            }
            let acted = match how {
                Waiting::Held => {
                    self.counters.sightings_unconfirmed += 1;
                    false
                }
                Waiting::ActedBlind => {
                    if let Some(n) = self.lead_pending.get_mut(&lead) {
                        *n = n.saturating_sub(1);
                    }
                    self.counters.triggers_unconfirmed += 1;
                    if let (Some(cell), true) = (p.acted_cell, judged) {
                        Counters::bump(&mut self.counters.triggers_unconfirmed_by_cell, cell.key().to_string());
                    }
                    true
                }
                Waiting::Acted => {
                    self.counters.triggers_unconfirmed += 1;
                    true
                }
            };
            Counters::bump(&mut self.counters.unconfirmed_by_feed, u.stream.label().to_string());
            // the lead's never-landed sightings inside the window: a RATE, not a run — a wallet that
            // fails most of its buys at a human pace is often the best leader on the list (DECISIONS
            // 91(s)); a wallet that sends thousands a minute is spam on a billed feed
            let run = {
                let r = self.lead_failed_run.entry(lead).or_default();
                r.push_back(backbone_slot);
                while r.front().is_some_and(|s| *s + self.mute_window < backbone_slot) {
                    r.pop_front();
                }
                u32::try_from(r.len()).unwrap_or(u32::MAX)
            };
            // a shred copy that came to nothing: this lead's next ones wait for their outcome
            if how != Waiting::Acted {
                if self.lead_suspended_until.get(&lead).is_none_or(|until| backbone_slot >= *until) {
                    self.counters.leads_suspended += 1;
                }
                self.lead_suspended_until.insert(lead, backbone_slot + self.suspend_slots);
            }
            let seq = self.next_seq();
            let mut line = TriggerLine::new(seq, "unconfirmed", u.stream, rec);
            line.slot = u.slot;
            line.sig = bs58::encode(u.sig).into_string();
            line.side = Some(u.side);
            line.lead = Some(lead);
            line.note = Some(format!(
                "first seen on {} at slot {}; the backbone had not shown it {} slots later (failed, or its block did not stay); {}",
                u.stream.label(),
                u.slot,
                CONFIRM_SLOTS,
                if acted { "it had been decided" } else { "it had not been decided" }
            ));
            self.emit(&line);
            if self.mute_after > 0 && run >= self.mute_after && !self.muted_until.contains_key(&lead) {
                // every feed is asked; the row is written whether a live subscription changed or
                // not (replay has none), so a replay writes the same rows
                // every feed, never short-circuited: each one must drop the lead
                let mut changed = false;
                for d in &self.trigger_feeds {
                    changed |= d.mute(lead);
                }
                self.muted_until.insert(lead, backbone_slot + self.suspend_slots);
                self.counters.leads_muted += 1;
                let seq = self.next_seq();
                let mut line = TriggerLine::new(seq, "muted", u.stream, rec);
                line.slot = backbone_slot;
                line.lead = Some(lead);
                line.note = Some(format!(
                    "{run} transactions within {} slots seen on a trigger feed and never shown by the backbone; left out of the trigger feeds' subscriptions for {} slots{}",
                    self.mute_window,
                    self.suspend_slots,
                    if changed || self.trigger_feeds.is_empty() { "" } else { " (no live subscription carried it)" }
                ));
                self.emit(&line);
            }
        }
    }
}
