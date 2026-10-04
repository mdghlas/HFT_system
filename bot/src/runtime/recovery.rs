//! Recovery reads and the stuck-cap alarm (review F, fix batch 1, 2026-10-03;
//! `docs/review_2026-10-03/fixes/batch1_book.md`).  The same `impl Runtime` as `live.rs`, split
//! out because `live.rs` is past the ~900-line rule already.
//!
//! * **Bonding-curve reads the runtime waits on** (finding F6).  A held position whose coin the
//!   cache has never seen — re-armed at start, booked by the orphan sweep, booked from its seeded
//!   balance — cannot be priced, so it cannot be sold; nor can an orphan token account be booked
//!   before its mint shows a live pump curve.  The read was asked once and a failed or empty
//!   reply was never asked again.  Now it is asked until the chain answers, once a slot, bounded.
//! * **Orphan classification** (F6).  The sweep lists EVERY token account the hot key owns, and
//!   anyone can create one and send it tokens.  An account is booked only when it is ours (the
//!   seeded account of one of our BUY intents) or its mint has a live pump curve; anything else
//!   is recorded once and never counted against `max_open_positions`.
//! * **The stuck-holder alarm** (the reviewers' cross note; per holder since review batch 8b,
//!   2026-10-04).  `decide` counts open positions AND buys in flight against
//!   `max_open_positions`, so a holder that never resolves ends trading for the run without a
//!   word when the cap is 1 — and with three slots quietly keeps one of them while the other two
//!   turn over.  Every holder that has kept its slot for more than `CAP_HOLD_ALARM_SLOTS` raises
//!   one level-4 alarm, whether or not the cap is full (it used to follow the OLDEST holder only,
//!   and only on a refusal for the cap).

use solana_pubkey::Pubkey;
use solana_signer::Signer;

use super::live::{SentKind, READ_TIMEOUT_SLOTS};
use super::Runtime;
use crate::exit_loop::{PauseReason, PosState};
use crate::metrics::Event as MetricsEvent;
use crate::streams::rpc::RpcMethod;
use crate::templates::Template;

/// Asks of one bonding-curve read before the runtime gives up on an RPC that never answers; the
/// next orphan sweep queues a held position's read again (`on_sweep_reply`) [design].
pub const CURVE_READ_TRIES: u32 = 6;
/// "Absent" answers (no account at the curve's address, or not a pump curve) that settle a mint
/// as having no pump bonding curve — more than one, so one lagging node cannot pause a position
/// [design].
pub const CURVE_ABSENT_MAX: u32 = 3;
/// A holder — a live position, a BUY in flight — keeping its open-position slot for more than
/// this many slots raises one level-4 alarm — ≈ 60 s at 400 ms a slot [design]: a flip holds ~2
/// slots, a hold5 ~6, a BUY's close-out with a few RECLAIM re-sends ~30; a position in the slow
/// sell phase (~1,000 slots before it pauses) deserves the operator's eye long before it pauses.
pub const CAP_HOLD_ALARM_SLOTS: u64 = 150;

/// One bonding-curve read the runtime waits on, keyed by the curve's address in
/// `LiveState::curve_reads`.
#[derive(Debug, Clone, Default)]
pub struct CurveRead {
    pub mint: Pubkey,
    pub token_program: Pubkey,
    pub in_flight: bool,
    pub asked_slot: u64,
    /// asks made, and "absent" answers received
    pub tries: u32,
    pub absent: u32,
    /// orphan token accounts that wait on this curve to be booked: `(account, amount)`
    pub orphans: Vec<(Pubkey, u64)>,
}

/// What holds the open-position cap: a live position or a BUY in flight (its intent id).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapHolder {
    Position(u64),
    Buy(u64),
}

impl Runtime {
    /// The bonding-curve reads the runtime waits on (called at every live boundary): the queue
    /// (`rearm_reads`) joins the reads in flight once per coin the cache does not hold; a read
    /// nobody answered for `READ_TIMEOUT_SLOTS` is asked again; each is asked at most once a slot
    /// and `CURVE_READ_TRIES` times in all.
    pub(crate) fn drive_curve_reads(&mut self, slot: u64) {
        if self.chain_reads.is_none() {
            return;
        }
        if !self.rearm_reads.is_empty() {
            for (mint, token_program) in std::mem::take(&mut self.rearm_reads) {
                if self.cache.get(&mint).is_none() {
                    self.live.curve_reads.entry(crate::wire::bonding_curve(&mint)).or_insert_with(|| CurveRead { mint, token_program, ..CurveRead::default() });
                }
            }
        }
        if self.live.curve_reads.is_empty() {
            return;
        }
        let pdas: Vec<Pubkey> = self.live.curve_reads.keys().copied().collect();
        for pda in pdas {
            let Some(r) = self.live.curve_reads.get_mut(&pda) else { continue };
            if r.in_flight && slot > r.asked_slot.saturating_add(READ_TIMEOUT_SLOTS) {
                r.in_flight = false;
                self.counters.live.reads_timed_out += 1;
            }
            if r.in_flight {
                continue;
            }
            if r.tries >= CURVE_READ_TRIES {
                // the chain never answered: given up for now — a held position's read is queued
                // again by the next orphan sweep, an orphan is listed again by it
                let (mint, tries) = (r.mint, r.tries);
                self.live.curve_reads.remove(&pda);
                self.counters.live.curve_reads_given_up += 1;
                let _ = self.metrics.push(MetricsEvent::Alarm { level: 3, code: "curve_unreadable".into(), text: format!("{mint}: {tries} reads of its bonding curve went unanswered — the next orphan sweep asks again"), position: None });
                continue;
            }
            r.in_flight = true;
            r.asked_slot = slot;
            r.tries += 1;
            self.ask_chain(RpcMethod::GetAccountInfo { pubkey: pda });
        }
    }

    /// A reply to a bonding-curve read (`on_live_rpc_reply`): a read the runtime waits on, or the
    /// curve of a held position (a creator re-read).  A curve: the cache learns the coin, the held
    /// positions' empty observations take its reserves, the creator and the complete flag follow
    /// (`on_curve_account`), and the orphans waiting on it are booked — or, on a completed curve,
    /// recorded.  No curve (`CURVE_ABSENT_MAX` answers): the orphans are recorded once, a held
    /// position is paused (no template can sell it) and no longer counts as open.  No answer:
    /// asked again at the next boundary.
    pub(crate) fn on_curve_read(&mut self, pda: Pubkey, held: Option<(Pubkey, Pubkey)>, absent: bool, data: Option<&[u8]>, slot: u64) {
        let pending = self.live.curve_reads.remove(&pda);
        let Some((mint, token_program)) = pending.as_ref().map(|r| (r.mint, r.token_program)).or(held) else { return };
        let curve = data.and_then(|d| crate::wire::layout::BondingCurve::decode(d).ok().map(|bc| (d, bc)));
        if let Some((d, bc)) = curve {
            if self.cache.seed_from_account(mint, token_program, slot, d) {
                self.counters.live.curves_seeded += 1;
            }
            // a cached coin: the creator and the complete flag follow the account
            self.on_curve_account(pda, d, slot);
            self.seed_held_obs(&mint);
            for (account, amount) in pending.map(|r| r.orphans).unwrap_or_default() {
                if bc.complete {
                    self.ignore_orphan(account, mint, "its pump curve is complete — sell it on PumpSwap by hand");
                } else {
                    self.book_orphan_now(account, mint, token_program, amount);
                }
            }
            return;
        }
        // not a read the runtime waits on (a creator re-read that found nothing): the refresh's
        // own timeout re-arms the sell, as before
        let Some(mut r) = pending else { return };
        r.in_flight = false;
        if !absent && data.is_none() {
            // a reply that says nothing either way: asked again
            self.live.curve_reads.insert(pda, r);
            return;
        }
        r.absent += 1;
        if r.absent < CURVE_ABSENT_MAX {
            self.live.curve_reads.insert(pda, r);
            return;
        }
        for (account, _) in std::mem::take(&mut r.orphans) {
            self.ignore_orphan(account, mint, "its mint has no pump bonding curve");
        }
        self.pause_no_curve(mint);
    }

    /// Held live positions on a mint with no pump bonding curve: no template can sell them, so
    /// they are paused for the operator — kept in the book (the sweep keeps seeing them) and no
    /// longer counted against `max_open_positions`.  The way in: an airdropped token the old
    /// orphan rule booked, carried and re-armed at every restart.
    fn pause_no_curve(&mut self, mint: Pubkey) {
        let ids: Vec<u64> = self.book.positions.iter().filter(|p| !p.paper && p.mint == mint && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)).map(|p| p.id).collect();
        for id in &ids {
            if let Some(p) = self.book.position_mut(*id) {
                p.state = PosState::Paused { why: PauseReason::NoCurve };
            }
            self.counters.positions_paused += 1;
            self.counters.live.curves_absent += 1;
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "sell_paused".into(), text: format!("position {id}: {mint} has no pump bonding curve — no template can sell it; paused for the operator, no longer counted as open"), position: Some(*id) });
        }
        if !ids.is_empty() {
            self.queue_book_write();
        }
    }

    /// The coin's reserves (the cache, just seeded by a curve read) fill the open observation of
    /// every held live position on it that is still EMPTY — a position booked without a fill (an
    /// orphan, a carry-over, a balance) starts on zero reserves, its sale is priced on the
    /// observation, and on a coin no market trade moves again every sell was refused for ever.
    pub(crate) fn seed_held_obs(&mut self, mint: &Pubkey) {
        let Some((vs, vt)) = self.cache.get(mint).map(|c| (c.vs, c.vt)) else { return };
        for p in self.book.positions.iter().filter(|p| !p.paper && p.mint == *mint && !matches!(p.state, PosState::Closed { .. })) {
            if let Some(b) = self.book.obs.get_mut(&p.id) {
                b.seed_reserves(vs, vt);
            }
        }
    }

    /// An orphan token account of the hot key (unknown to the book, not in flight, with tokens):
    /// booked at once when it is ours; otherwise booked only on a live pump curve — its mint in
    /// the cache (fed by pump's own events) or a curve read — and recorded once when it is not.
    pub(crate) fn classify_orphan(&mut self, account: Pubkey, mint: Pubkey, token_program: Pubkey, amount: u64) {
        if self.orphan_is_ours(&account, &token_program) {
            self.book_orphan_now(account, mint, token_program, amount);
            return;
        }
        match self.cache.get(&mint).map(|c| c.complete) {
            Some(false) => self.book_orphan_now(account, mint, token_program, amount),
            Some(true) => self.ignore_orphan(account, mint, "its pump curve is complete — sell it on PumpSwap by hand"),
            None => {
                let r = self.live.curve_reads.entry(crate::wire::bonding_curve(&mint)).or_insert_with(|| CurveRead { mint, token_program, ..CurveRead::default() });
                if !r.orphans.iter().any(|(a, _)| *a == account) {
                    r.orphans.push((account, amount));
                }
            }
        }
    }

    /// The account is one of OUR seeded accounts: `create_with_seed(hot, seed, token_program)` of
    /// a BUY intent the book holds — journal-folded ones included.  Nobody else can create an
    /// account at that address (the base must sign).  Seeds are recorded in `book.intents` and
    /// `seeds_used` at the build, but the journal line reaches the disk only after the send (the
    /// writer thread's fsync) and the intent history is bounded (`BOOK_HISTORY`): an account of
    /// ours this misses is still booked when its mint shows a live pump curve.
    fn orphan_is_ours(&self, account: &Pubkey, token_program: &Pubkey) -> bool {
        let hot = self.hot.pubkey();
        self.book.intents.iter().filter(|b| b.template == Template::Buy).any(|b| crate::wire::seeded(&hot, &b.seed, token_program).map(|s| s == *account).unwrap_or(false))
    }

    /// Books an orphan with the FALLBACK exit (§5.1c), exactly as the sweep always did, and makes
    /// it sellable: the cache's reserves, or a curve read when the coin is not cached.
    pub(crate) fn book_orphan_now(&mut self, account: Pubkey, mint: Pubkey, token_program: Pubkey, amount: u64) {
        self.counters.live.orphans_booked += 1;
        let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "orphan_booked".into(), text: format!("{account} holds {amount} of {mint} unknown to the book — booked and exiting"), position: None });
        let last = self.book.last_slot;
        if self.book.book_orphan(account, mint, token_program, amount, last, self.engine.as_ref()).is_some() {
            self.queue_book_write();
            if self.cache.get(&mint).is_some() {
                self.seed_held_obs(&mint);
            } else {
                self.rearm_reads.push((mint, token_program));
            }
        }
    }

    /// A token account that is neither ours nor on a live pump curve: recorded ONCE (a counter
    /// and an alarm line), never booked, never counted against `max_open_positions` — one
    /// airdropped token used to stop every buy for the run and for every later run.
    pub(crate) fn ignore_orphan(&mut self, account: Pubkey, mint: Pubkey, why: &str) {
        if self.live.orphans_ignored.insert(account) {
            self.counters.live.orphans_ignored += 1;
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 3, code: "orphan_not_tradable".into(), text: format!("{account} holds tokens of {mint} unknown to the book and not ours: {why} — recorded, never booked"), position: None });
        }
    }

    /// The stuck-holder alarm, called at every live boundary (and on a trigger refused for
    /// `max_open_positions`, as before): every holder of an open-position slot — a live position
    /// that is open or selling, a BUY in flight — that has kept it for more than
    /// `CAP_HOLD_ALARM_SLOTS` raises ONE level-4 alarm naming it and its state, whether or not
    /// the cap is full.  Review batch 8b (2026-10-04): the alarm followed the oldest holder and
    /// fired only on a refusal for the cap, so with three slots a stuck position kept one of them
    /// for ever unseen while the other two turned over.  A position counts from its entry slot —
    /// from this run's first look when it was carried over a restart — and a BUY from the slot it
    /// was sent.  Nothing is allocated unless it alarms.
    pub(crate) fn note_stuck_holders(&mut self, now_slot: u64) {
        if self.live.cap_watch_from == 0 {
            self.live.cap_watch_from = now_slot;
        }
        let from = self.live.cap_watch_from;
        // a holder that resolved leaves the list (ids are never reused within a run)
        if !self.live.cap_alarmed.is_empty() {
            let (positions, sent) = (&self.book.positions, &self.live.sent);
            self.live.cap_alarmed.retain(|h| match h {
                CapHolder::Position(id) => positions.iter().any(|p| p.id == *id && !p.paper && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)),
                CapHolder::Buy(id) => sent.iter().any(|s| s.intent_id == *id && matches!(s.kind, SentKind::Buy(_))),
            });
        }
        loop {
            let alarmed = &self.live.cap_alarmed;
            let position = self
                .book
                .positions
                .iter()
                .filter(|p| !p.paper && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm))
                .map(|p| (CapHolder::Position(p.id), p.entry_slot.max(from)))
                .find(|(h, since)| now_slot.saturating_sub(*since) > CAP_HOLD_ALARM_SLOTS && !alarmed.contains(h));
            let buy = || self.live.sent.iter().filter(|s| matches!(s.kind, SentKind::Buy(_))).map(|s| (CapHolder::Buy(s.intent_id), s.sent_slot)).find(|(h, since)| now_slot.saturating_sub(*since) > CAP_HOLD_ALARM_SLOTS && !alarmed.contains(h));
            let Some((holder, since)) = position.or_else(buy) else { return };
            self.live.cap_alarmed.push(holder);
            self.counters.live.cap_held_alarms += 1;
            let (what, position) = match holder {
                CapHolder::Position(id) => (self.book.positions.iter().find(|p| p.id == id).map(|p| format!("position {id} ({:?}, {} sends, mint {})", p.state, p.sell.sends, p.mint)).unwrap_or_default(), Some(id)),
                CapHolder::Buy(id) => (
                    self.live
                        .sent
                        .iter()
                        .find(|s| s.intent_id == id)
                        .map(|s| {
                            let close = match &s.kind {
                                SentKind::Buy(b) => b.close,
                                _ => None,
                            };
                            format!("BUY intent {id} (sent at slot {}, deadline {}, close-out {close:?}, landed {:?}, read in flight {})", s.sent_slot, s.deadline_slot, s.landed_sig, s.read_in_flight)
                        })
                        .unwrap_or_default(),
                    None,
                ),
            };
            let cap = self.engine.risk.min_with(&self.cfg.config_risk).max_open_positions as usize;
            let held = self.book.positions.iter().filter(|p| !p.paper && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)).count() + self.live.sent.iter().filter(|s| matches!(s.kind, SentKind::Buy(_))).count();
            let rest = if held >= cap { "every slot is taken: no buy until one resolves".to_string() } else { format!("{held} of {cap} slots are held: buys go on in the others, this one is kept until it resolves") };
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "cap_held".into(), text: format!("{what} has held an open-position slot for {} slots — {rest}", now_slot.saturating_sub(since)), position });
        }
    }
}
