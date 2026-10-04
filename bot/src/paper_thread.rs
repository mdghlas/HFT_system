//! The paper book on its own thread (step 3D of `docs/NEXT_SESSION.md`; plan
//! `bot/plan_2026-09-30/S1_feeds_and_decision_thread.md` D3).
//!
//! Before this the paper arms ran ON the decision thread: `paper.open_trigger` built two
//! positions and ten `ArmSpec`s between the decision and the send, `paper.on_trade` ran for every
//! backbone trade (~37k an hour), and at every slot boundary `paper.on_slot_boundary` valued and
//! wrote every position whose horizon was complete (ten arms × up to 91 slots + serde + a file
//! write) BEFORE the live exit evaluation, so a SELL decision queued behind paper valuation.
//!
//! Now the decision thread pushes one small `PaperMsg` per event with `try_send` on a bounded
//! channel and this thread owns the `PaperBook` and its file.  One producer pushes in program
//! order, so the book sees exactly the sequence it used to see inline — `Boundary(s)` after the
//! trades of slot `s` — and the written lines are identical (`paper_thread_reproduces_the_inline_book`).
//!
//! A full channel never blocks the decision thread: the message is dropped and counted
//! (`dropped`), and because a dropped trade leaves every open window's accumulator incomplete,
//! the thread applies the stream-gap verdict (`PaperBook::on_gap`, SPEC §3.4: the window is
//! broken, censored, never priced) at the next message it sees.  The capacity holds more than an
//! hour of today's backbone rate, so this is a disk-or-CPU-starved case, reported, not expected.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::Arc;

use solana_pubkey::Pubkey;

use crate::detector::{Trigger, TriggerKey};
use crate::engine_json::ExitSpecPinned;
use crate::paper::{AgeOutTag, OwnFillIn, PaperBook};
use crate::wire::events::Trade;

/// Bounded queue: ~37k backbone trades an hour today (`bot/BUILD_LOG.md`, the 24 h shadow), so
/// this is well over an hour of backlog before a message is dropped [design].
pub const PAPER_QUEUE: usize = 65_536;

/// What the decision thread tells the paper thread — every argument of the `PaperBook` calls it
/// used to make inline, by value.
pub enum PaperMsg {
    OpenTrigger { key: TriggerKey, creator: Pubkey, class: String, engine_class: Option<String>, class_ix: usize, r1: (u64, u64), spec: ExitSpecPinned },
    OpenLateDefault {
        mint: Pubkey,
        lead: Pubkey,
        slot: u64,
        txi: u32,
        creator: Pubkey,
        class: String,
        engine_class: Option<String>,
        class_ix: usize,
        r_end: (u64, u64),
        size_lamports: u64,
        spec: ExitSpecPinned,
        terminal: String,
    },
    /// review batch 9: a live position was booked from its own frame — the arm set opens on it
    OpenLiveFill(Box<OwnFillIn>),
    /// review batch 10 (`paper.age_out`): `OpenTrigger`'s arguments for a trigger `decide`
    /// skipped only for the coin's age, and the two fields its rows add
    OpenAgeOut { key: TriggerKey, creator: Pubkey, class: String, engine_class: Option<String>, class_ix: usize, r1: (u64, u64), spec: ExitSpecPinned, tag: AgeOutTag },
    Trade { mint: Pubkey, slot: u64, txi: u32, trade: Box<Trade> },
    Complete { mint: Pubkey, slot: u64 },
    Gap,
    Boundary(u64),
    /// test only: the thread signals `arrived` (so the test knows the queue is drained up to
    /// here) and then waits on `release`, so a test can fill the queue behind it
    #[cfg(test)]
    Park { arrived: Arc<std::sync::Barrier>, release: Arc<std::sync::Barrier> },
}

/// The decision thread's handle: the sender, the drop counter and the thread to join.
pub struct PaperHandle {
    tx: Option<SyncSender<PaperMsg>>,
    handle: Option<std::thread::JoinHandle<PaperBook>>,
    dropped: Arc<AtomicU64>,
    /// `paper_positions_<stamp>.jsonl`
    pub path: PathBuf,
}

impl std::fmt::Debug for PaperHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaperHandle").field("path", &self.path).field("dropped", &self.dropped()).finish()
    }
}

impl PaperHandle {
    /// Moves `book` onto its own thread.
    pub fn spawn(book: PaperBook) -> PaperHandle {
        Self::spawn_with_capacity(book, PAPER_QUEUE)
    }

    pub fn spawn_with_capacity(mut book: PaperBook, capacity: usize) -> PaperHandle {
        let (tx, rx) = std::sync::mpsc::sync_channel::<PaperMsg>(capacity.max(1));
        let dropped = Arc::new(AtomicU64::new(0));
        let d2 = dropped.clone();
        let path = book.path.clone();
        let handle = std::thread::Builder::new()
            .name("hft-paper".into())
            .spawn(move || {
                let mut seen_dropped = 0u64;
                for m in rx {
                    // a message was lost since the last one: every open window is incomplete,
                    // the same verdict as a stream gap (SPEC §3.4)
                    let d = d2.load(Ordering::Relaxed);
                    if d != seen_dropped {
                        seen_dropped = d;
                        book.on_gap();
                    }
                    apply(&mut book, m);
                }
                if d2.load(Ordering::Relaxed) != seen_dropped {
                    book.on_gap();
                }
                // the run ends: every open position is finalised on what it observed (§8.4)
                book.finish();
                book
            })
            .ok();
        PaperHandle { tx: Some(tx), handle, dropped, path }
    }

    fn push(&self, m: PaperMsg) {
        let Some(tx) = self.tx.as_ref() else { return };
        match tx.try_send(m) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Messages the queue refused (never blocks; see the module note).
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// `PaperBook::open_trigger` — the same arguments; only the trigger's key is carried.
    #[allow(clippy::too_many_arguments)]
    pub fn open_trigger(&self, t: &Trigger, creator: Pubkey, class: &str, engine_class: Option<&str>, class_ix: usize, r1: (u64, u64), spec: &ExitSpecPinned) {
        self.push(PaperMsg::OpenTrigger {
            key: t.key.clone(),
            creator,
            class: class.to_string(),
            engine_class: engine_class.map(String::from),
            class_ix,
            r1,
            spec: spec.clone(),
        });
    }

    /// `PaperBook::open_late_default` — returns what the book would: false when the study's fill
    /// arithmetic yields no fill at those reserves (nothing is sent then).
    #[allow(clippy::too_many_arguments)]
    pub fn open_late_default(
        &self,
        mint: &Pubkey,
        lead: &Pubkey,
        slot: u64,
        txi: u32,
        creator: Pubkey,
        class: &str,
        engine_class: Option<&str>,
        class_ix: usize,
        r_end: (u64, u64),
        size_lamports: u64,
        spec: &ExitSpecPinned,
        terminal: &str,
    ) -> bool {
        if crate::paper::fill(r_end.0, r_end.1, size_lamports).is_none() {
            return false;
        }
        self.push(PaperMsg::OpenLateDefault {
            mint: *mint,
            lead: *lead,
            slot,
            txi,
            creator,
            class: class.to_string(),
            engine_class: engine_class.map(String::from),
            class_ix,
            r_end,
            size_lamports,
            spec: spec.clone(),
            terminal: terminal.to_string(),
        });
        true
    }

    /// `PaperBook::open_live_fill` (review batch 9): one bounded, non-blocking push — a full
    /// queue drops it and counts, exactly as every other message.
    pub fn open_live_fill(&self, f: OwnFillIn) {
        self.push(PaperMsg::OpenLiveFill(Box::new(f)));
    }

    /// `PaperBook::open_age_out` (review batch 10): `open_trigger`'s message under its own name —
    /// one bounded, non-blocking push.  `false` = the queue refused it: that copy is lost and the
    /// CALLER counts it (`paper_age_out_dropped`).  Unlike every other message it is not counted
    /// in `dropped`, so a refused age-out copy never censors the windows that are open: it
    /// carried nothing they need (a refused trade does, and is counted there as ever).
    #[allow(clippy::too_many_arguments)]
    pub fn open_age_out(&self, t: &Trigger, creator: Pubkey, class: &str, engine_class: Option<&str>, class_ix: usize, r1: (u64, u64), spec: &ExitSpecPinned, tag: AgeOutTag) -> bool {
        let Some(tx) = self.tx.as_ref() else { return false };
        tx.try_send(PaperMsg::OpenAgeOut { key: t.key.clone(), creator, class: class.to_string(), engine_class: engine_class.map(String::from), class_ix, r1, spec: spec.clone(), tag }).is_ok()
    }

    pub fn on_trade(&self, mint: &Pubkey, slot: u64, txi: u32, trade: &Trade) {
        self.push(PaperMsg::Trade { mint: *mint, slot, txi, trade: Box::new(trade.clone()) });
    }

    pub fn on_complete(&self, mint: &Pubkey, slot: u64) {
        self.push(PaperMsg::Complete { mint: *mint, slot });
    }

    pub fn on_gap(&self) {
        self.push(PaperMsg::Gap);
    }

    pub fn on_slot_boundary(&self, slot: u64) {
        self.push(PaperMsg::Boundary(slot));
    }

    /// Closes the queue, waits for the thread to drain it and finalise the book, and returns the
    /// book (its `written / broken / censored / unpriced` become the run's counters).  `None` the
    /// second time.
    pub fn finish(&mut self) -> Option<PaperBook> {
        self.tx = None;
        self.handle.take().and_then(|h| h.join().ok())
    }
}

impl Drop for PaperHandle {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

/// One message onto the book — the inline call it replaces.
fn apply(book: &mut PaperBook, m: PaperMsg) {
    match m {
        PaperMsg::OpenTrigger { key, creator, class, engine_class, class_ix, r1, spec } => {
            book.open_trigger_key(&key, creator, &class, engine_class.as_deref(), class_ix, r1, &spec);
        }
        PaperMsg::OpenLateDefault { mint, lead, slot, txi, creator, class, engine_class, class_ix, r_end, size_lamports, spec, terminal } => {
            book.open_late_default(&mint, &lead, slot, txi, creator, &class, engine_class.as_deref(), class_ix, r_end, size_lamports, &spec, &terminal);
        }
        PaperMsg::OpenLiveFill(f) => {
            book.open_live_fill(*f);
        }
        PaperMsg::OpenAgeOut { key, creator, class, engine_class, class_ix, r1, spec, tag } => {
            book.open_age_out(&key, creator, &class, engine_class.as_deref(), class_ix, r1, &spec, tag);
        }
        PaperMsg::Trade { mint, slot, txi, trade } => book.on_trade(&mint, slot, txi, &trade),
        PaperMsg::Complete { mint, slot } => book.on_complete(&mint, slot),
        PaperMsg::Gap => book.on_gap(),
        PaperMsg::Boundary(slot) => book.on_slot_boundary(slot),
        #[cfg(test)]
        PaperMsg::Park { arrived, release } => {
            arrived.wait();
            release.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detector::Terminal;
    use crate::engine_json::Base;
    use crate::types::{EnvelopeKind, Lane, Side, StreamId, Venue};
    use crate::wire::{self, events::TradeTail};

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn spec() -> ExitSpecPinned {
        ExitSpecPinned { base: Base::Tick(1), lead_sell_lam: u64::MAX, creator_sell_lam: u64::MAX, timeout_k: 0, overlay_flow: None, overlay_green: None, protect: false }
    }

    fn trigger(mint: Pubkey, lead: Pubkey, slot: u64) -> Trigger {
        Trigger {
            key: TriggerKey { lane: Lane::W, mint, slot, lead, lead_txi: 5 },
            sig: [9u8; 64],
            first_seen: StreamId::Ws,
            recv_unix_ns: 1,
            recv_mono_ns: 1,
            preconf_status: None,
            envelope: EnvelopeKind::V0,
            terminal: Terminal::Direct,
            side: Side::Buy,
            venue: Venue::Curve,
            ix_index: 2,
            size_lamports: 2_000_000_000,
            size_exact: true,
            tokens_out: None,
            curve_or_pool: wire::bonding_curve(&mint),
            token_program: Some(wire::TOKEN),
            lead_token_account: Some(pk(6)),
            dedup: None,
            creator_launch: None,
        }
    }

    fn trade(mint: Pubkey, user: Pubkey, is_buy: bool, sol: u64, vs: u64, vt: u64) -> Trade {
        Trade {
            mint,
            sol_amount: sol,
            token_amount: 1_000_000,
            is_buy,
            user,
            timestamp: 0,
            virtual_sol_reserves: vs,
            virtual_token_reserves: vt,
            real_sol_reserves: vs.saturating_sub(30_000_000_000),
            real_token_reserves: 700_000_000_000_000,
            fee_recipient: pk(7),
            fee_basis_points: 95,
            fee: 0,
            creator: pk(9),
            creator_fee_basis_points: 30,
            creator_fee: 0,
            track_volume: false,
            total_unclaimed_tokens: 0,
            total_claimed_tokens: 0,
            current_sol_volume: 0,
            last_update_timestamp: 0,
            tail: TradeTail::default(),
        }
    }

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hft-paper-thread-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The same sequence — two acted triggers, a late-default entry, trades over the whole
    /// horizon, a completion, a boundary per slot — inline and through the thread: the two
    /// files are byte-identical and the counters agree.
    #[test]
    fn paper_thread_reproduces_the_inline_book() {
        let d = dir("same");
        let scenarios = vec![("target".to_string(), 0.0011), ("none".to_string(), 0.0)];
        let (mint, mint2, lead) = (pk(1), pk(2), pk(4));
        let r1 = (33_000_000_000u64, 1_000_000_000_000_000u64);
        // the sequence, replayed twice
        let feed = |inline: Option<&mut PaperBook>, threaded: Option<&PaperHandle>| {
            let t1 = trigger(mint, lead, 1_000);
            let t2 = trigger(mint2, lead, 1_003);
            let mut inline = inline;
            macro_rules! both {
                ($book:ident => $e_inline:expr, $h:ident => $e_thread:expr) => {
                    if let Some($book) = inline.as_deref_mut() {
                        $e_inline;
                    }
                    if let Some($h) = threaded {
                        $e_thread;
                    }
                };
            }
            both!(b => b.open_trigger(&t1, pk(9), "hot", Some("hot"), 0, r1, &spec()), h => h.open_trigger(&t1, pk(9), "hot", Some("hot"), 0, r1, &spec()));
            for k in 0..=95u64 {
                let slot = 1_000 + k;
                let vs = 33_000_000_000 + k * 100_000_000;
                let vt = 1_000_000_000_000_000 - k * 1_000_000_000_000;
                let tr = trade(mint, pk(7), k % 3 != 2, 100_000_000, vs, vt);
                both!(b => b.on_trade(&mint, slot, 10, &tr), h => h.on_trade(&mint, slot, 10, &tr));
                if slot == 1_003 {
                    both!(b => b.open_trigger(&t2, pk(9), "hot", Some("hot"), 0, r1, &spec()), h => h.open_trigger(&t2, pk(9), "hot", Some("hot"), 0, r1, &spec()));
                    both!(
                        b => b.open_late_default(&mint2, &lead, 1_002, 3, pk(9), "warm", Some("warm"), 1, r1, 1_000_000_000, &spec(), "axiom"),
                        h => h.open_late_default(&mint2, &lead, 1_002, 3, pk(9), "warm", Some("warm"), 1, r1, 1_000_000_000, &spec(), "axiom")
                    );
                }
                if slot >= 1_003 {
                    let tr2 = trade(mint2, pk(8), true, 50_000_000, vs + 7, vt - 7);
                    both!(b => b.on_trade(&mint2, slot, 11, &tr2), h => h.on_trade(&mint2, slot, 11, &tr2));
                }
                if slot == 1_040 {
                    both!(b => b.on_complete(&mint2, slot), h => h.on_complete(&mint2, slot));
                }
                both!(b => b.on_slot_boundary(slot + 1), h => h.on_slot_boundary(slot + 1));
            }
        };
        let mut inline = PaperBook::new(&d, "inline", scenarios.clone()).unwrap();
        feed(Some(&mut inline), None);
        inline.finish();
        let mut h = PaperHandle::spawn(PaperBook::new(&d, "thread", scenarios).unwrap());
        feed(None, Some(&h));
        let book = h.finish().expect("the thread returns the book");
        assert_eq!(h.dropped(), 0);
        let a = std::fs::read_to_string(d.join("paper_positions_inline.jsonl")).unwrap();
        let b = std::fs::read_to_string(d.join("paper_positions_thread.jsonl")).unwrap();
        assert!(a.lines().count() >= 5, "positions were written: {}", a.lines().count());
        assert_eq!(a, b, "the threaded book writes the inline book's lines, byte for byte");
        assert_eq!((inline.written, inline.broken, inline.censored, inline.unpriced), (book.written, book.broken, book.censored, book.unpriced));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Capacity 2 and a parked thread: five pushes return at once, three are dropped, and the
    /// window that was open is censored (the gap verdict) once the thread runs again.
    #[test]
    fn a_full_paper_channel_censors_and_never_blocks() {
        let d = dir("full");
        let (mint, lead) = (pk(1), pk(4));
        let mut h = PaperHandle::spawn_with_capacity(PaperBook::new(&d, "full", Vec::new()).unwrap(), 2);
        let t = trigger(mint, lead, 1_000);
        h.open_trigger(&t, pk(9), "hot", Some("hot"), 0, (33_000_000_000, 1_000_000_000_000_000), &spec());
        // park the thread once it has taken the open: `arrived` returns here only after the
        // thread dequeued the Park, so the queue is empty and the thread blocked on `release`
        let arrived = Arc::new(std::sync::Barrier::new(2));
        let release = Arc::new(std::sync::Barrier::new(2));
        h.push(PaperMsg::Park { arrived: arrived.clone(), release: release.clone() });
        arrived.wait();
        assert_eq!(h.dropped(), 0);
        let before = std::time::Instant::now();
        for k in 0..5u64 {
            let tr = trade(mint, pk(7), true, 100_000_000, 33_100_000_000 + k, 999_000_000_000_000 - k);
            h.on_trade(&mint, 1_000 + k, 10, &tr);
        }
        assert!(before.elapsed() < std::time::Duration::from_secs(1), "a full channel must not block the caller");
        assert_eq!(h.dropped(), 3, "capacity 2: two trades fit, three were dropped");
        release.wait();
        h.on_slot_boundary(1_092);
        let book = h.finish().unwrap();
        assert_eq!(book.censored, 2, "both paper sizes of the open trigger were censored by the drop");
        assert_eq!(book.written, 2, "and written (censored, never priced) at the end");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Review batch 9 (2026-10-04): the arm set on our own landed buy goes to the paper thread as
    /// ONE message — the threaded book writes the inline book's `paper_live_fill` line byte for
    /// byte — and a full queue never holds the decision thread: the push returns at once, the
    /// message is dropped and counted.
    #[test]
    fn an_own_fill_is_one_message_and_never_blocks() {
        let d = dir("own");
        let (mint, lead, hot) = (pk(1), pk(4), pk(0x5A));
        let own = || crate::paper::OwnFillIn {
            position_id: 9,
            key: TriggerKey { lane: Lane::W, mint, slot: 1_000, lead, lead_txi: 5 },
            creator: pk(9),
            launcher: pk(9),
            class: "hot".into(),
            engine_class: Some("hot".into()),
            class_ix: 0,
            hot,
            fill_slot: 1_001,
            fill_txi: 3,
            size_lamports: 50_000_000,
            sol_amount: 49_382_716,
            token_amount: 1_400_000_000_000,
            vs: 33_050_000_000,
            vt: 998_500_000_000_000,
            spec: spec(),
        };
        let feed = |inline: Option<&mut PaperBook>, threaded: Option<&PaperHandle>| {
            let mut inline = inline;
            if let Some(b) = inline.as_deref_mut() {
                assert!(b.open_live_fill(own()));
            }
            if let Some(h) = threaded {
                h.open_live_fill(own());
            }
            for k in 0..=95u64 {
                let slot = 1_001 + k;
                // a stranger every slot; our own sale in the second slot of the window
                let mut trades = vec![trade(mint, pk(7), k % 3 != 2, 100_000_000, 33_050_000_000 + k * 90_000_000, 998_500_000_000_000 - k * 900_000_000_000)];
                if k == 1 {
                    trades.push(trade(mint, hot, false, 50_100_000, 33_089_900_000, 999_000_000_000_000));
                }
                for (i, tr) in trades.iter().enumerate() {
                    if let Some(b) = inline.as_deref_mut() {
                        b.on_trade(&mint, slot, 10 + i as u32, tr);
                    }
                    if let Some(h) = threaded {
                        h.on_trade(&mint, slot, 10 + i as u32, tr);
                    }
                }
                if let Some(b) = inline.as_deref_mut() {
                    b.on_slot_boundary(slot + 1);
                }
                if let Some(h) = threaded {
                    h.on_slot_boundary(slot + 1);
                }
            }
        };
        let mut inline = PaperBook::new(&d, "inline", Vec::new()).unwrap();
        feed(Some(&mut inline), None);
        inline.finish();
        let mut h = PaperHandle::spawn(PaperBook::new(&d, "thread", Vec::new()).unwrap());
        feed(None, Some(&h));
        let book = h.finish().expect("the thread returns the book");
        assert_eq!((h.dropped(), book.opened_own, book.written), (0, 1, 1));
        let a = std::fs::read_to_string(d.join("paper_positions_inline.jsonl")).unwrap();
        let b = std::fs::read_to_string(d.join("paper_positions_thread.jsonl")).unwrap();
        assert!(a.starts_with("{\"ev\":\"paper_live_fill\"") && a.contains("\"position_id\":9,\"fill_slot\":1001,"), "{}", &a[..a.len().min(400)]);
        assert_eq!(a, b, "the threaded book writes the inline book's line, byte for byte");
        // a parked thread and a queue of one: the second push is refused at once
        let mut h = PaperHandle::spawn_with_capacity(PaperBook::new(&d, "full", Vec::new()).unwrap(), 1);
        let arrived = Arc::new(std::sync::Barrier::new(2));
        let release = Arc::new(std::sync::Barrier::new(2));
        h.push(PaperMsg::Park { arrived: arrived.clone(), release: release.clone() });
        arrived.wait();
        let before = std::time::Instant::now();
        h.open_live_fill(own());
        h.open_live_fill(own());
        assert!(before.elapsed() < std::time::Duration::from_secs(1), "a full channel must not block the caller");
        assert_eq!(h.dropped(), 1, "capacity 1: the first fits, the second is dropped and counted");
        release.wait();
        let book = h.finish().unwrap();
        assert_eq!(book.opened_own, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Review batch 10 (2026-10-04, `paper.age_out`): the copy of a trigger skipped only for the
    /// coin's age goes to the paper thread as ONE message — the threaded book writes the inline
    /// book's `paper_age_out` lines byte for byte.  A full queue never holds the decision
    /// thread: the push returns `false` at once and that copy is lost — and ONLY that copy: the
    /// refusal is not counted in `dropped`, so the windows that are open are not censored (a
    /// refused trade still is, and still censors them).
    #[test]
    fn an_age_out_copy_is_one_message_and_a_refused_one_censors_nothing() {
        use crate::decide::AgeSkip;
        let d = dir("age-out");
        let (mint, old_mint, lead) = (pk(1), pk(2), pk(4));
        let r1 = (33_000_000_000u64, 1_000_000_000_000_000u64);
        let tag = AgeOutTag { age_slots: Some(459), skip: AgeSkip::AgeOutOfRange };
        let t_old = trigger(old_mint, lead, 1_000);
        let feed = |inline: Option<&mut PaperBook>, threaded: Option<&PaperHandle>| {
            let mut inline = inline;
            if let Some(b) = inline.as_deref_mut() {
                assert_eq!(b.open_age_out(&t_old.key, pk(9), "strict", Some("hot"), 0, r1, &spec(), tag), 2);
            }
            if let Some(h) = threaded {
                assert!(h.open_age_out(&t_old, pk(9), "strict", Some("hot"), 0, r1, &spec(), tag), "room in the queue: accepted");
            }
            for k in 0..=95u64 {
                let slot = 1_000 + k;
                let tr = trade(old_mint, pk(7), k % 3 != 2, 100_000_000, 33_000_000_000 + k * 100_000_000, 1_000_000_000_000_000 - k * 1_000_000_000_000);
                if let Some(b) = inline.as_deref_mut() {
                    b.on_trade(&old_mint, slot, 10, &tr);
                    b.on_slot_boundary(slot + 1);
                }
                if let Some(h) = threaded {
                    h.on_trade(&old_mint, slot, 10, &tr);
                    h.on_slot_boundary(slot + 1);
                }
            }
        };
        let mut inline = PaperBook::new(&d, "inline", Vec::new()).unwrap();
        feed(Some(&mut inline), None);
        inline.finish();
        let mut h = PaperHandle::spawn(PaperBook::new(&d, "thread", Vec::new()).unwrap());
        feed(None, Some(&h));
        let book = h.finish().expect("the thread returns the book");
        assert_eq!((h.dropped(), book.opened_age_out, book.written), (0, 2, 2));
        let a = std::fs::read_to_string(d.join("paper_positions_inline.jsonl")).unwrap();
        let b = std::fs::read_to_string(d.join("paper_positions_thread.jsonl")).unwrap();
        assert!(a.starts_with("{\"ev\":\"paper_age_out\"") && a.contains(",\"age_slots\":459,\"skip\":\"age_out_of_range\","), "{}", &a[..a.len().min(400)]);
        assert_eq!(a, b, "the threaded book writes the inline book's lines, byte for byte");

        // a parked thread and a full queue of two: an acted trigger's windows are open
        let mut h = PaperHandle::spawn_with_capacity(PaperBook::new(&d, "full", Vec::new()).unwrap(), 2);
        h.open_trigger(&trigger(mint, lead, 1_000), pk(9), "hot", Some("hot"), 0, r1, &spec());
        let arrived = Arc::new(std::sync::Barrier::new(2));
        let release = Arc::new(std::sync::Barrier::new(2));
        h.push(PaperMsg::Park { arrived: arrived.clone(), release: release.clone() });
        arrived.wait();
        for k in 0..2u64 {
            h.on_trade(&mint, 1_000 + k, 10, &trade(mint, pk(7), true, 100_000_000, 33_100_000_000 + k, 999_000_000_000_000 - k));
        }
        assert_eq!(h.dropped(), 0, "setup: the two trades filled the queue, nothing refused yet");
        let before = std::time::Instant::now();
        assert!(!h.open_age_out(&t_old, pk(9), "strict", Some("hot"), 0, r1, &spec(), tag), "a full queue refuses the copy");
        assert!(before.elapsed() < std::time::Duration::from_secs(1), "and never holds the caller");
        assert_eq!(h.dropped(), 0, "the refused copy is the caller's to count: it is not a dropped market message");
        release.wait();
        let book = h.finish().unwrap();
        assert_eq!((book.opened_age_out, book.censored, book.written), (0, 0, 2), "the copy is lost alone: the acted trigger's two windows are written, not censored");
        // a handle whose thread is gone refuses too, without a panic
        assert!(!h.open_age_out(&t_old, pk(9), "strict", Some("hot"), 0, r1, &spec(), tag));
        let _ = std::fs::remove_dir_all(&d);
    }
}
