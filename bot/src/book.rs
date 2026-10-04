//! The position book (bot/SPEC.md §7): positions, intents, the per-mint curve-state cache, the
//! `SlotObs` accumulator, and the atomic persistence of `book.json` / `nonces.json`.
//!
//! Sources of truth (`program/SPEC.md:966-975`): a position is **opened iff** a BUY copy is in a
//! block with `err == null`; **an intent is dead iff the nonce account proves it**; a position is
//! **closed iff** a sell of ours landed leaving `balance ≤ keep`, or the 214 (c) reconciliation
//! finds the account absent.  Stream silence proves nothing — in shadow the same rules run against
//! the deterministic paper verdicts of §7.1.
//!
//! The curve cache is fed entirely by the pump.fun events on the trigger feed: `CreateEvent`
//! seeds a mint (and is the ONLY source of `create_slot`, so a coin whose create we did not see
//! is `AgeUnknown` and never bought), every `TradeEvent` updates the reserves and the live fee
//! basis points, `CompleteEvent` completes it [design: no RPC read per trigger — the whole
//! decision runs off the subscription the run already pays for, DECISIONS 44].

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

use crate::coin_addrs::CoinAddrs;
use crate::decide::CurveState;
use crate::detector::Trigger;
use crate::engine_json::{EngineKeysPinned, ExitSpecPinned};
use crate::exit_loop::{EvalState, PosState, SellLoop, SlotObs};
use crate::landing::NonceSlot;
use crate::types::{Lane, Venue};
use crate::wire::events::Event;

// ------------------------------------------------------------------ the curve-state cache

/// How many mints the cache keeps.  The decision engine only ever asks about coins younger than
/// `coin_age_slots.1` (300 slots ≈ 95 s), so a FIFO of this size is many times the working set;
/// an eviction is counted so the status line shows if the assumption ever breaks [design].
pub const CURVE_CACHE_CAP: usize = 50_000;

/// mint → `CurveState`, bounded, insertion-ordered.
#[derive(Debug, Default)]
pub struct CurveCache {
    map: HashMap<Pubkey, CurveState>,
    order: VecDeque<Pubkey>,
    pub evictions: u64,
    pub creates: u64,
    pub trades: u64,
    pub completes: u64,
    /// 2026-09-22: the buyers of each mint in the CURRENT slot, `(txi, user)` in arrival order —
    /// what the landing statistic's `k` (other buyers with a lower index than ours in our block)
    /// is counted from at the moment a live fill is booked.  Cleared when the slot moves on.
    slot_buyers: HashMap<Pubkey, Vec<(u32, Pubkey)>>,
    slot_buyers_slot: u64,
    /// the slot before it — a fill in S+1 counts the trigger slot's later buyers too
    slot_buyers_prev: HashMap<Pubkey, Vec<(u32, Pubkey)>>,
    slot_buyers_prev_slot: u64,
    /// bonding-curve PDA → mint for every cached coin: the `curves` account stream names the
    /// PDA, not the mint (2026-09-22, intent 178: a BUY failed 2006 because the creator moved
    /// between the launch and the trigger with no trade in between).  Read off `addrs`.
    pda_to_mint: HashMap<Pubkey, Pubkey>,
    /// the coin's derived addresses, ONE derivation set per coin at first sight (step 3D,
    /// `coin_addrs.rs`): the BUY builder reads them instead of running five PDA loops per copy
    /// on the decision thread; `creator_vault` follows the stored creator and is re-derived
    /// when it moves (`apply`, `follow_account`)
    addrs: HashMap<Pubkey, CoinAddrs>,
}

impl CurveCache {
    /// The mint whose bonding curve is `pda`, if the coin is cached.
    pub fn mint_of_curve(&self, pda: &Pubkey) -> Option<Pubkey> {
        self.pda_to_mint.get(pda).copied()
    }

    pub fn new() -> CurveCache {
        CurveCache::default()
    }

    pub fn get(&self, mint: &Pubkey) -> Option<&CurveState> {
        self.map.get(mint)
    }

    /// The coin's derived addresses, as current as its `CurveState` (the two move together).
    pub fn addrs(&self, mint: &Pubkey) -> Option<&CoinAddrs> {
        self.addrs.get(mint)
    }

    /// Re-derives what changed — the vault when the creator moved, the curve token account when
    /// the token program was learnt — and nothing when nothing changed (no PDA loop then).
    fn refresh_addrs(&mut self, mint: &Pubkey, creator: &Pubkey, token_program: Option<Pubkey>) {
        if let Some(a) = self.addrs.get_mut(mint) {
            let mut n = a.with_creator(creator);
            if let Some(tp) = token_program {
                n = n.with_token_program(tp);
            }
            *a = n;
        }
    }

    /// The creator and the complete flag as the bonding-curve ACCOUNT stores them (the `curves`
    /// filter / a read) — the account is the truth the events only echo; `MigrateBondingCurveCreator`
    /// moves the creator between two trades (2026-09-22).  Returns `(creator changed, complete)`.
    pub fn follow_account(&mut self, mint: &Pubkey, creator: Pubkey, complete: bool) -> (bool, bool) {
        match self.map.get_mut(mint) {
            Some(s) => {
                let moved = s.creator != creator;
                s.creator = creator;
                s.complete = s.complete || complete;
                let done = s.complete;
                if moved {
                    self.refresh_addrs(mint, &creator, None);
                }
                (moved, done)
            }
            None => (false, complete),
        }
    }

    /// The buyers of `mint` seen in `slot` with an index below `txi` — the raw material of `k`
    /// (the caller excludes the trigger wallet and its side wallets).  Empty when the slot is
    /// not the one being tracked.
    pub fn buyers_before(&self, mint: &Pubkey, slot: u64, txi: u32) -> Vec<(u32, Pubkey)> {
        let map = if slot == self.slot_buyers_slot { &self.slot_buyers } else if slot == self.slot_buyers_prev_slot { &self.slot_buyers_prev } else { return Vec::new() };
        map.get(mint).map(|v| v.iter().filter(|(i, _)| *i < txi).copied().collect()).unwrap_or_default()
    }

    /// The buyers of `mint` BETWEEN the trigger (`trigger_slot`, `lead_txi`) and our fill
    /// (`fill_slot`, `fill_txi`): in the trigger's slot after the lead, plus — for a fill in the
    /// next slot — everyone in the fill slot before us.  `(slot, txi, user)` in order.  Tracks two
    /// slots, so a fill more than one slot behind sees only its own slot (2026-09-22).
    pub fn buyers_between(&self, mint: &Pubkey, trigger_slot: u64, lead_txi: u32, fill_slot: u64, fill_txi: u32) -> Vec<(u64, u32, Pubkey)> {
        let mut out = Vec::new();
        let pick = |slot: u64| -> Option<&Vec<(u32, Pubkey)>> {
            if slot == self.slot_buyers_slot { self.slot_buyers.get(mint) } else if slot == self.slot_buyers_prev_slot { self.slot_buyers_prev.get(mint) } else { None }
        };
        if fill_slot == trigger_slot {
            if let Some(v) = pick(fill_slot) {
                out.extend(v.iter().filter(|(i, _)| *i > lead_txi && *i < fill_txi).map(|(i, u)| (fill_slot, *i, *u)));
            }
        } else {
            if let Some(v) = pick(trigger_slot) {
                out.extend(v.iter().filter(|(i, _)| *i > lead_txi).map(|(i, u)| (trigger_slot, *i, *u)));
            }
            if let Some(v) = pick(fill_slot) {
                out.extend(v.iter().filter(|(i, _)| *i < fill_txi).map(|(i, u)| (fill_slot, *i, *u)));
            }
        }
        out
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Live (2026-09-22): install a coin's state from its `BondingCurve` account read off the
    /// chain — for a position carried across a restart or booked by the sweep, whose mint the
    /// cache has never seen (no market trade may come for a long time on a dead coin, and the
    /// sell needs the reserves and the creator).  Never overwrites a state the stream already
    /// built; `create_slot` stays unknown (the age gate is a BUY concern, this coin is held).
    pub fn seed_from_account(&mut self, mint: Pubkey, token_program: Pubkey, slot: u64, data: &[u8]) -> bool {
        if self.map.contains_key(&mint) {
            return false;
        }
        let Ok(bc) = crate::wire::layout::BondingCurve::decode(data) else { return false };
        let state = CurveState {
            vs: bc.virtual_sol_reserves,
            vt: bc.virtual_token_reserves,
            real_sol: bc.real_sol_reserves,
            real_token: bc.real_token_reserves,
            complete: bc.complete,
            creator: bc.creator,
            launcher: bc.creator,
            create_slot: None,
            token_program: Some(token_program),
            mint_checked: false,
            refused: false,
            mayhem: bc.is_mayhem_mode,
            cashback: bc.is_cashback_coin,
            fee_bps: 0,
            creator_fee_bps: bc.creator_fee_bps,
            cashback_bps: 0,
            last_slot: slot,
            last_txi: 0,
            stale: false,
        };
        self.insert(mint, state);
        true
    }

    fn insert(&mut self, mint: Pubkey, state: CurveState) {
        let (creator, token_program) = (state.creator, state.token_program);
        if self.map.insert(mint, state).is_none() {
            // first sight: the one derivation set of this coin's life (step 3D)
            let a = CoinAddrs::derive(&mint, token_program, &creator);
            self.pda_to_mint.insert(a.bonding_curve, mint);
            self.addrs.insert(mint, a);
            self.order.push_back(mint);
            while self.order.len() > CURVE_CACHE_CAP {
                if let Some(old) = self.order.pop_front() {
                    self.map.remove(&old);
                    if let Some(a) = self.addrs.remove(&old) {
                        self.pda_to_mint.remove(&a.bonding_curve);
                    }
                    self.evictions += 1;
                }
            }
        } else {
            self.refresh_addrs(&mint, &creator, token_program);
        }
    }

    /// Applies one pump.fun event at `(slot, txi)`.  Order matters: the caller decides on the
    /// state BEFORE the transaction's own events and applies them afterwards, so a trigger is
    /// always priced on the reserves its own buy will move (SPEC §5, §6.2 `R0`).
    pub fn apply(&mut self, slot: u64, txi: u32, ev: &Event) {
        match ev {
            Event::Create(c) => {
                self.creates += 1;
                let state = CurveState {
                    vs: c.virtual_sol_reserves,
                    vt: c.virtual_token_reserves,
                    real_sol: 0,
                    real_token: c.real_token_reserves,
                    complete: false,
                    creator: c.creator,
                    // the human launcher, the scorer's rule (`engine.rs:1531`): `user` on a
                    // holder-reward launch, else the `creator` argument
                    launcher: if c.is_holder_reward == Some(true) { c.user } else { c.creator },
                    create_slot: Some(slot),
                    token_program: Some(c.token_program),
                    // SPEC §4.4: "Launch mints need no fetch … refused = false (pump is the mint
                    // authority)".  A witnessed `CreateEvent` IS the check.  **Wired 2026-09-21**:
                    // this had stayed `false` everywhere, so `decide.rs`'s live-mode gate
                    // (`!shadow && !mint_checked → Skip(MintUnchecked)`) refused 100% of live buys.
                    // Every buyable coin has a witnessed creation (an unseen one is `AgeUnknown`,
                    // DECISIONS 48), so this single line covers the live path; the RPC backstop for
                    // older coins is deliberately not wired — it would spend a credit per new mint
                    // to check coins the age rule never admits.
                    mint_checked: true,
                    refused: false,
                    mayhem: c.is_mayhem_mode.unwrap_or(false),
                    cashback: false,
                    // the create carries no fee tier: the first trade fills it, and a lane-C
                    // decision reads the tier from the cached `Global`/`FeeConfig` instead
                    fee_bps: 0,
                    creator_fee_bps: 0,
                    cashback_bps: 0,
                    last_slot: slot,
                    last_txi: txi,
                    stale: false,
                };
                self.insert(c.mint, state);
            }
            Event::Trade(t) => {
                self.trades += 1;
                if t.is_buy {
                    if slot != self.slot_buyers_slot {
                        self.slot_buyers_prev = std::mem::take(&mut self.slot_buyers);
                        self.slot_buyers_prev_slot = self.slot_buyers_slot;
                        self.slot_buyers_slot = slot;
                    }
                    let v = self.slot_buyers.entry(t.mint).or_default();
                    if v.len() < 512 {
                        v.push((txi, t.user));
                    }
                }
                match self.map.get_mut(&t.mint) {
                    Some(s) => {
                        s.vs = t.virtual_sol_reserves;
                        s.vt = t.virtual_token_reserves;
                        s.real_sol = t.real_sol_reserves;
                        s.real_token = t.real_token_reserves;
                        let moved = s.creator != t.creator;
                        s.creator = t.creator; // the stored creator; `launcher` is set at creation only
                        s.fee_bps = t.fee_basis_points;
                        s.creator_fee_bps = t.creator_fee_basis_points;
                        if let Some(m) = t.tail.mayhem_mode {
                            s.mayhem = m;
                        }
                        if let Some(b) = t.tail.cashback_fee_basis_points {
                            s.cashback_bps = b;
                            s.cashback = b > 0;
                        }
                        s.last_slot = slot;
                        s.last_txi = txi;
                        s.stale = false;
                        if moved {
                            self.refresh_addrs(&t.mint, &t.creator, None);
                        }
                    }
                    None => {
                        // a coin created before we subscribed: everything but `create_slot` is
                        // known, and an unknown age is fail-closed (§5 item 3)
                        let state = CurveState {
                            vs: t.virtual_sol_reserves,
                            vt: t.virtual_token_reserves,
                            real_sol: t.real_sol_reserves,
                            real_token: t.real_token_reserves,
                            complete: false,
                            creator: t.creator,
                            // creation unseen: the best key to hand.  Such a coin is `AgeUnknown`
                            // and never bought (DECISIONS 48), so protect never reads this
                            launcher: t.creator,
                            create_slot: None,
                            token_program: None,
                            mint_checked: false,
                            refused: false,
                            mayhem: t.tail.mayhem_mode.unwrap_or(false),
                            cashback: t.tail.cashback_fee_basis_points.unwrap_or(0) > 0,
                            fee_bps: t.fee_basis_points,
                            creator_fee_bps: t.creator_fee_basis_points,
                            cashback_bps: t.tail.cashback_fee_basis_points.unwrap_or(0),
                            last_slot: slot,
                            last_txi: txi,
                            stale: false,
                        };
                        self.insert(t.mint, state);
                    }
                }
            }
            Event::Complete(c) => {
                self.completes += 1;
                if let Some(s) = self.map.get_mut(&c.mint) {
                    s.complete = true;
                    s.last_slot = slot;
                    s.last_txi = txi;
                }
            }
        }
    }

    /// A gap voids every cached mint (SPEC §3.4: "every cached mint is stale after a gap").  The
    /// next trade on a mint clears its flag.
    pub fn mark_all_stale(&mut self) {
        for s in self.map.values_mut() {
            s.stale = true;
        }
    }
}

// ------------------------------------------------------------------ `SlotObs` accumulation

/// Builds one `SlotObs` per closed slot for one open mint (SPEC §8.3, `exits.md` §4).
///
/// A slot is closed when a trade of a HIGHER slot arrives on the program-wide feed, exactly as
/// the scorer's clock does it (`scorer/src/engine.rs:1412-1415`); an empty slot is carried
/// forward with `n_trades = 0` on the previous reserves.
#[derive(Debug, Clone)]
pub struct SlotObsBuilder {
    pub fill_slot: u64,
    /// our fill's `(txi, intra)`: at k = 0 only trades after it count (`exit_engine.rs:69-73`)
    pub fill_txi: u32,
    pub lead: Pubkey,
    pub creator: Pubkey,
    /// the price our own fill would leave (`R2`), the unit of `price_live`
    pub p_entry: f64,
    cur_slot: u64,
    cur: SlotObs,
    pub done: Vec<SlotObs>,
    /// a stream gap is open over this position (SPEC §3.4, SPEC.md:194-196): the slot it hit and
    /// every carried-forward slot after it are `broken` until the mint's next backbone event
    gap_broken: bool,
}

impl SlotObsBuilder {
    /// `vs, vt` are the MARKET reserves the trigger's own buy left (`R1`) — nothing of ours is on
    /// chain in shadow, so the observed reserves are exactly `vs_end_k / vt_end_k` and the same
    /// base must seed k = 0, whether or not a trade follows our fill (SPEC §8.3, SPEC.md:550;
    /// `facts/exits.md:196`).  `p_entry` is the price `R2` would leave and is only the UNIT of
    /// `price_live`.
    pub fn new(fill_slot: u64, fill_txi: u32, lead: Pubkey, creator: Pubkey, vs: u64, vt: u64, p_entry: f64) -> SlotObsBuilder {
        let mut cur = SlotObs::carried(0, vs, vt);
        // `SlotObs::carried` leaves `price_live` in the ABSOLUTE unit; every other producer of it
        // divides by `p_entry` (`on_trade`, `close_through`), so k = 0 must too
        cur.price_live = if p_entry > 0.0 { cur.price_end / p_entry } else { cur.price_end };
        SlotObsBuilder { fill_slot, fill_txi, lead, creator, p_entry, cur_slot: fill_slot, cur, done: Vec::new(), gap_broken: false }
    }

    /// A stream gap overlapped this position's window (SPEC §3.4): the slot that is open now and
    /// every slot carried forward until the next backbone event are `broken`, so the evaluator's
    /// vectors and the paper price can never be read as complete.
    pub fn mark_gap_broken(&mut self) {
        self.gap_broken = true;
        self.cur.broken = true;
    }

    /// One trade on our mint, in `(txi, intra)` order.
    pub fn on_trade(&mut self, slot: u64, txi: u32, t: &crate::wire::events::Trade) {
        self.close_through(slot);
        if slot == self.fill_slot && txi <= self.fill_txi {
            // k = 0 counts only what happened AFTER our fill
            return;
        }
        // the mint's next backbone event ends the gap's carry-forward (§3.4); the slots it
        // already marked keep their `broken` flag
        self.gap_broken = false;
        let c = &mut self.cur;
        if t.is_buy {
            c.buys_all_lam = c.buys_all_lam.saturating_add(t.sol_amount);
        } else {
            c.sells_all_lam = c.sells_all_lam.saturating_add(t.sol_amount);
            if t.user == self.lead {
                c.lead_sold_lam = c.lead_sold_lam.saturating_add(t.sol_amount);
            }
            if t.user == self.creator {
                c.creator_sold_lam = c.creator_sold_lam.saturating_add(t.sol_amount);
            }
        }
        c.n_trades += 1;
        c.vs_end = t.virtual_sol_reserves;
        c.vt_end = t.virtual_token_reserves;
        // the tail's hygiene: a trade with no reserves, or tokens for no SOL, voids the window
        if t.virtual_sol_reserves == 0 || t.virtual_token_reserves == 0 || (t.token_amount > 0 && t.sol_amount == 0) {
            c.broken = true;
        }
        c.price_end = if c.vt_end == 0 { 0.0 } else { c.vs_end as f64 / c.vt_end as f64 };
        c.price_live = if self.p_entry > 0.0 { c.price_end / self.p_entry } else { c.price_end };
    }

    /// Review F6 (2026-10-03): a position booked without a fill — an orphan, a position re-armed
    /// at restart, a fill booked from the seeded balance — starts on EMPTY reserves, and the live
    /// sale is priced on the observation: with no market trade to fill it (a dead coin) every sell
    /// was refused (`MinSolOutZero`) for ever.  The coin's reserves from the cache or a curve read
    /// fill the open slot while it is still empty; a trade's own reserves always win, and the
    /// slots already closed stay as they were.
    pub fn seed_reserves(&mut self, vs: u64, vt: u64) {
        if (self.cur.vs_end != 0 && self.cur.vt_end != 0) || vs == 0 || vt == 0 {
            return;
        }
        let c = &mut self.cur;
        c.vs_end = vs;
        c.vt_end = vt;
        c.price_end = vs as f64 / vt as f64;
        c.price_live = if self.p_entry > 0.0 { c.price_end / self.p_entry } else { c.price_end };
        // a carried slot was `broken` for the missing reserves alone; a gap still voids it
        c.broken = self.gap_broken;
    }

    /// Closes every slot up to (not including) `slot`, carrying empty ones forward.
    pub fn close_through(&mut self, slot: u64) {
        while slot > self.cur_slot {
            let closed = self.cur;
            self.done.push(closed);
            self.cur_slot += 1;
            let k = (self.cur_slot - self.fill_slot) as usize;
            let mut next = SlotObs::carried(k, closed.vs_end, closed.vt_end);
            next.price_live = if self.p_entry > 0.0 { next.price_end / self.p_entry } else { next.price_end };
            next.broken |= self.gap_broken;
            self.cur = next;
        }
    }

    /// The observations of every CLOSED slot so far.
    pub fn closed(&self) -> &[SlotObs] {
        &self.done
    }

    /// The slot currently open (partial), for a sub-slot protect reaction.
    pub fn partial(&self) -> &SlotObs {
        &self.cur
    }
}

// ------------------------------------------------------------------ positions and intents

/// One position (SPEC §2).  `paper = true` for everything Phase 2 opens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub id: u64,
    pub intent_id: u64,
    #[serde(with = "crate::types::pk58")]
    pub mint: Pubkey,
    pub venue: Venue,
    pub lane: Lane,
    #[serde(with = "crate::types::pk58")]
    pub seeded: Pubkey,
    #[serde(with = "crate::types::pk58")]
    pub token_program: Pubkey,
    #[serde(with = "crate::types::pk58")]
    pub lead: Pubkey,
    #[serde(with = "crate::types::pk58")]
    pub creator: Pubkey,
    pub entry_slot: u64,
    pub entry_txi: u32,
    pub sol_in: u64,
    pub tokens: u64,
    pub tokens_confirmed: bool,
    pub entry_price: f64,
    /// `s_net` of SPEC §8.3 (SPEC.md:550): the lamports our fill actually put on the curve,
    /// `size × 10000/10125` (`scorer/src/curve.rs:1612-1633`).  The live valuation adds it back:
    /// `vs_live = vs_end_k + s_net − out_gross`.
    #[serde(default)]
    pub s_net_lam: u64,
    /// gross lamports our own earlier sales of this position already took out of the curve
    /// (`out_gross` of SPEC.md:550); 0 while every exit is a single keep-0 sale
    #[serde(default)]
    pub out_gross_lam: u64,
    /// a stream gap overlapped `[entry_slot, now]` (SPEC §3.4, SPEC.md:194-196): the window is
    /// voided — the position is never priced into the run's paper P&L
    #[serde(default)]
    pub censored: bool,
    /// pinned at open, never reloaded (§5.7)
    pub exit: ExitSpecPinned,
    pub keys: EngineKeysPinned,
    pub state: PosState,
    pub sell: SellLoop,
    pub paper: bool,
    /// the class row this position was opened on
    pub class_ix: usize,
}

/// One intent in flight (SPEC §2, §7.2).  The book checkpoints it as `Built` with its nonce
/// `InFlight` **before** the first copy is sent, so a crash between send and checkpoint can never
/// free a nonce still in flight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookIntent {
    pub id: u64,
    pub template: crate::templates::Template,
    #[serde(with = "crate::types::pk58")]
    pub mint: Pubkey,
    pub built_slot: u64,
    pub deadline_slot: u64,
    pub seed: String,
    #[serde(with = "crate::types::pk58_opt")]
    pub nonce: Option<Pubkey>,
    pub copy_sigs: Vec<String>,
    pub phase: crate::exit_loop::IntentPhase,
    pub paper: bool,
}

/// `book.json` (SPEC §7.6).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BookFile {
    pub positions: Vec<Position>,
    pub intents: Vec<BookIntent>,
    pub next_intent_id: u64,
    pub next_position_id: u64,
    /// the EXACT set of seeds used, never a bloom filter (§6.3)
    pub seeds_used: Vec<String>,
    pub last_slot: u64,
    pub run_id: u64,
}

/// `nonces.json` (SPEC §6.7).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NonceFile {
    pub slots: Vec<NonceSlot>,
}

/// The in-memory book.
#[derive(Debug, Default)]
pub struct Book {
    pub positions: Vec<Position>,
    pub intents: Vec<BookIntent>,
    pub next_intent_id: u64,
    pub next_position_id: u64,
    pub seeds_used: BTreeSet<[u8; 12]>,
    pub last_slot: u64,
    pub run_id: u64,
    /// per open position: the accumulator and the evaluator's carried state
    pub obs: HashMap<u64, SlotObsBuilder>,
    pub eval: HashMap<u64, EvalState>,
    /// how many positions were opened / closed in this run
    pub opened: u64,
    pub closed: u64,
    pub paused: u64,
}

impl Book {
    pub fn new(run_id: u64) -> Book {
        Book { run_id, ..Book::default() }
    }

    /// The positions that hold a slot of `risk.max_open_positions`: open or selling.
    pub fn open_positions(&self) -> usize {
        self.positions.iter().filter(|p| matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)).count()
    }

    pub fn position_mut(&mut self, id: u64) -> Option<&mut Position> {
        self.positions.iter_mut().find(|p| p.id == id)
    }

    // Review batch 8b (2026-10-04): `position_of_mint` ("one per mint at a time") stood here and
    // nobody called it — the position cap of 1 enforced it.  The rule is now
    // `risk.max_positions_per_mint`; the positions on a coin are counted in the one pass
    // `Runtime::risk_snapshot` makes over the book, beside the BUYs in flight for it.

    /// SPEC §7.1, the paper landing rule.  The BUY opens at the trigger's own slot, directly
    /// behind it (position 0 — the only fill visible pre-confirmation), with `tokens = t_quote`
    /// on `R1`.  It is **dead** when the projected fill does not fit in the real reserves.
    #[allow(clippy::too_many_arguments)]
    pub fn paper_open(
        &mut self,
        t: &Trigger,
        curve: &CurveState,
        intent_id: u64,
        seeded: Pubkey,
        token_program: Pubkey,
        sol_in: u64,
        t_quote: u64,
        r1: (u128, u128),
        r2: (u128, u128),
        s_net: u64,
        exit: ExitSpecPinned,
        keys: EngineKeysPinned,
        class_ix: usize,
    ) -> Option<u64> {
        if curve.complete || t_quote == 0 || t_quote as u128 >= curve.real_token as u128 {
            return None;
        }
        // A position IS its opening intent [design]: exactly one BUY intent opens a position, the
        // intent id is already monotonic and persisted, and a separate counter was a second piece
        // of run state a replay had to be told about (SPEC §11, replay-clean).
        let id = intent_id;
        self.next_position_id = self.next_position_id.max(id + 1);
        let entry_price = if r2.1 == 0 { 0.0 } else { r2.0 as f64 / r2.1 as f64 };
        self.positions.push(Position {
            id,
            intent_id,
            mint: t.key.mint,
            venue: Venue::Curve,
            lane: t.key.lane,
            seeded,
            token_program,
            lead: t.key.lead,
            creator: curve.creator,
            entry_slot: t.key.slot,
            entry_txi: t.key.lead_txi,
            sol_in,
            tokens: t_quote,
            tokens_confirmed: false,
            entry_price,
            s_net_lam: s_net,
            out_gross_lam: 0,
            censored: false,
            exit,
            keys,
            state: PosState::Open,
            sell: SellLoop::start(t.key.slot),
            paper: true,
            class_ix,
        });
        // SPEC §8.3 (SPEC.md:550): the observation base is the MARKET's reserves (`R1` — what the
        // trigger's own buy left), never `R2`; our fill is added back per slot as `vs_live`
        self.obs.insert(
            id,
            SlotObsBuilder::new(t.key.slot, t.key.lead_txi, t.key.lead, curve.launcher, r1.0.min(u64::MAX as u128) as u64, r1.1.min(u64::MAX as u128) as u64, entry_price),
        );
        self.eval.insert(id, EvalState::new(t_quote as u128, entry_price));
        self.opened += 1;
        Some(id)
    }

    /// Live (2026-09-21, `runtime/live.rs`): the REAL fill opens the position.  Entry = the
    /// landed transaction's slot and index; tokens = the TradeEvent's `token_amount`
    /// (confirmed — it is on chain); the observation base = the reserves our trade LEFT, at our
    /// own index, so `SlotObsBuilder` skips our own event when it follows (`on_trade` ignores
    /// `txi <= fill_txi` in the fill slot) and nothing is put back later.  `s_net_lam` = what
    /// went into the curve (`sol_amount`), the P&L reference is `sol_in` (the size).
    ///
    /// Review F1 (2026-10-03): a fill booked from the seeded account's balance may not know the
    /// reserves (the coin not cached): the tokens are real, so it is booked with the entry price
    /// unknown (0, as an orphan) and a curve read fills the observation (`seed_reserves`).
    pub fn live_open(&mut self, intent_id: u64, buy: &crate::runtime::SentBuy, fill: &crate::runtime::Fill) -> Option<u64> {
        if !fill.is_buy || fill.token_amount == 0 {
            return None;
        }
        let id = intent_id;
        self.next_position_id = self.next_position_id.max(id + 1);
        let entry_price = if fill.vt == 0 { 0.0 } else { fill.vs as f64 / fill.vt as f64 };
        self.positions.push(Position {
            id,
            intent_id,
            mint: buy.mint,
            venue: Venue::Curve,
            lane: buy.lane,
            seeded: buy.seeded,
            token_program: buy.token_program,
            lead: buy.lead,
            creator: buy.creator,
            entry_slot: fill.slot,
            entry_txi: fill.txi,
            sol_in: buy.size_lamports,
            tokens: fill.token_amount,
            tokens_confirmed: true,
            entry_price,
            s_net_lam: fill.sol_amount,
            out_gross_lam: 0,
            censored: false,
            exit: buy.exit.clone(),
            keys: buy.keys,
            state: PosState::Open,
            sell: SellLoop::start(fill.slot),
            paper: false,
            class_ix: buy.class_ix,
        });
        self.obs.insert(id, SlotObsBuilder::new(fill.slot, fill.txi, buy.lead, buy.launcher, fill.vs, fill.vt, entry_price));
        self.eval.insert(id, EvalState::new(fill.token_amount as u128, entry_price));
        self.opened += 1;
        Some(id)
    }

    /// Live, §5.1c: a token account with a balance the book does not know — booked so the exit
    /// loop sells it at once (`Base::Tick(0)`: the first boundary is the tick; protect on).  Entry
    /// price and lead are unknown (zero): the evaluator's price path is meaningless for it and
    /// the tick rule alone decides, which is the FALLBACK of the spec.  A restart mid-intent is
    /// the ordinary way here.
    pub fn book_orphan(&mut self, seeded: Pubkey, mint: Pubkey, token_program: Pubkey, amount: u64, slot: u64, engine: &crate::engine_json::EngineConfig) -> Option<u64> {
        if amount == 0 || self.positions.iter().any(|p| p.seeded == seeded && !matches!(p.state, PosState::Closed { .. })) {
            return None;
        }
        let id = self.next_position_id.max(self.next_intent_id + 1_000_000);
        self.next_position_id = id + 1;
        let keys = engine.keys_pinned();
        let exit = ExitSpecPinned { base: crate::engine_json::Base::Tick(0), lead_sell_lam: u64::MAX, creator_sell_lam: u64::MAX, timeout_k: 0, overlay_flow: None, overlay_green: None, protect: false };
        self.positions.push(Position {
            id,
            intent_id: 0,
            mint,
            venue: Venue::Curve,
            lane: Lane::W,
            seeded,
            token_program,
            lead: Pubkey::default(),
            creator: Pubkey::default(),
            entry_slot: slot,
            entry_txi: 0,
            sol_in: 0,
            tokens: amount,
            tokens_confirmed: true,
            entry_price: 0.0,
            s_net_lam: 0,
            out_gross_lam: 0,
            censored: false,
            exit,
            keys,
            state: PosState::Open,
            sell: SellLoop::start(slot),
            paper: false,
            class_ix: 0,
        });
        self.obs.insert(id, SlotObsBuilder::new(slot, 0, Pubkey::default(), Pubkey::default(), 0, 0, 0.0));
        self.eval.insert(id, EvalState::new(amount as u128, 0.0));
        self.opened += 1;
        Some(id)
    }

    /// Feeds one trade on a coin we hold to that position's accumulator.
    pub fn on_trade(&mut self, mint: &Pubkey, slot: u64, txi: u32, trade: &crate::wire::events::Trade) {
        let ids: Vec<u64> = self.positions.iter().filter(|p| &p.mint == mint && !matches!(p.state, PosState::Closed { .. })).map(|p| p.id).collect();
        for id in ids {
            if let Some(b) = self.obs.get_mut(&id) {
                b.on_trade(slot, txi, trade);
            }
        }
    }

    /// Closes every open position's slot accumulator through `slot` (the boundary).
    pub fn close_slots_through(&mut self, slot: u64) {
        for b in self.obs.values_mut() {
            b.close_through(slot);
        }
        self.last_slot = self.last_slot.max(slot);
    }

    /// The curve completed on a coin we hold: the evaluator's interrupt.
    pub fn mark_complete(&mut self, mint: &Pubkey) {
        let ids: Vec<u64> = self.positions.iter().filter(|p| &p.mint == mint).map(|p| p.id).collect();
        for id in ids {
            if let Some(e) = self.eval.get_mut(&id) {
                e.complete = true;
            }
        }
    }

    /// A seed is used once and never again (§6.3): the exact set, in `book.json`.
    pub fn use_seed(&mut self, seed: [u8; 12]) -> bool {
        self.seeds_used.insert(seed)
    }

    pub fn to_file(&self) -> BookFile {
        BookFile {
            positions: self.positions.clone(),
            intents: self.intents.clone(),
            next_intent_id: self.next_intent_id,
            next_position_id: self.next_position_id,
            seeds_used: self.seeds_used.iter().map(|s| String::from_utf8_lossy(s).to_string()).collect(),
            last_slot: self.last_slot,
            run_id: self.run_id,
        }
    }

    /// Re-reads a checkpoint at start-up (§9.6 step 4).  A restart never assumes continuity: the
    /// exit loops resume from the slot clock and every open intent goes through §7.3.
    pub fn from_file(f: BookFile) -> Book {
        let mut b = Book {
            positions: f.positions,
            intents: f.intents,
            next_intent_id: f.next_intent_id,
            next_position_id: f.next_position_id,
            seeds_used: f
                .seeds_used
                .iter()
                .filter_map(|s| {
                    let bytes = s.as_bytes();
                    if bytes.len() == 12 {
                        let mut a = [0u8; 12];
                        a.copy_from_slice(bytes);
                        Some(a)
                    } else {
                        None
                    }
                })
                .collect(),
            last_slot: f.last_slot,
            run_id: f.run_id,
            ..Book::default()
        };
        // the accumulators are not persisted: a restart rebuilds them from the backbone replay
        b.obs.clear();
        b
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        write_atomic(&dir.join("book.json"), serde_json::to_vec_pretty(&self.to_file()).map_err(std::io::Error::other)?.as_slice())
    }

    pub fn load(dir: &Path) -> Option<Book> {
        let text = std::fs::read_to_string(dir.join("book.json")).ok()?;
        serde_json::from_str::<BookFile>(&text).ok().map(Book::from_file)
    }

    /// `Ok(None)` = there is no book; `Err` = there IS one and it did not parse.  The difference
    /// matters: a book that will not parse holds open positions, in-flight intents and the seeds
    /// that must never be reused, and treating it as "no book" silently drops all three (SPEC
    /// §7.6, §9.6 step 6).  The run refuses to start instead.
    pub fn load_checked(dir: &Path) -> std::io::Result<Option<Book>> {
        let path = dir.join("book.json");
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        match serde_json::from_str::<BookFile>(&text) {
            Ok(f) => Ok(Some(Book::from_file(f))),
            Err(e) => Err(std::io::Error::other(format!(
                "{} exists but does not parse ({e}): it carries open positions, in-flight intents and the used seeds — move it aside deliberately, never start on top of it",
                path.display()
            ))),
        }
    }
}

/// The scorer's atomic write (`scorer/src/report.rs:1514-1546`): a temp file in the SAME
/// directory, then a rename over the target — a reader never sees a half-written book.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "tmp".into());
    let tmp: PathBuf = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// `nonces.json`, written the same way.
pub fn save_nonces(dir: &Path, slots: &[NonceSlot]) -> std::io::Result<()> {
    let f = NonceFile { slots: slots.to_vec() };
    write_atomic(&dir.join("nonces.json"), serde_json::to_vec_pretty(&f).map_err(std::io::Error::other)?.as_slice())
}

pub fn load_nonces(dir: &Path) -> Option<NonceFile> {
    let text = std::fs::read_to_string(dir.join("nonces.json")).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::events::{Create, Trade, TradeTail};

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn create(mint: Pubkey, creator: Pubkey) -> Event {
        Event::Create(Create {
            name: "t".into(),
            symbol: "T".into(),
            mint,
            bonding_curve: crate::wire::bonding_curve(&mint),
            user: creator,
            creator,
            timestamp: 0,
            virtual_token_reserves: 1_073_000_000_000_000,
            virtual_sol_reserves: 30_000_000_000,
            real_token_reserves: 793_100_000_000_000,
            token_total_supply: 1_000_000_000_000_000,
            token_program: crate::wire::TOKEN,
            is_mayhem_mode: Some(false),
            is_cashback_enabled: Some(false),
            quote_mint: None,
            virtual_quote_reserves: None,
            extra_u64: None,
            is_holder_reward: Some(false),
            bytes_unread: 0,
        })
    }

    fn trade(mint: Pubkey, user: Pubkey, is_buy: bool, sol: u64, vs: u64, vt: u64) -> Trade {
        Trade {
            mint,
            sol_amount: sol,
            token_amount: 1_000,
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
            tail: TradeTail {
                ix_name: None,
                mayhem_mode: Some(false),
                cashback_fee_basis_points: None,
                cashback: None,
                buyback_fee_basis_points: None,
                buyback_fee: None,
                shareholders: None,
                quote_mint: None,
                quote_amount: None,
                virtual_quote_reserves: None,
                real_quote_reserves: None,
                holder_rewards_bps: None,
                holder_rewards: None,
                stopped_at: crate::wire::events::TailStop::Complete,
                bytes_unread: 0,
            },
        }
    }

    #[test]
    fn create_seeds_the_cache_and_trades_update_it() {
        let mut c = CurveCache::new();
        let mint = pk(1);
        c.apply(1_000, 3, &create(mint, pk(9)));
        let s = c.get(&mint).expect("seeded");
        assert_eq!(s.create_slot, Some(1_000));
        assert_eq!(s.vs, 30_000_000_000);
        assert_eq!(s.token_program, Some(crate::wire::TOKEN));
        c.apply(1_002, 5, &Event::Trade(trade(mint, pk(4), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)));
        let s = c.get(&mint).expect("updated");
        assert_eq!(s.vs, 31_000_000_000);
        assert_eq!(s.fee_bps, 95);
        assert_eq!(s.creator_fee_bps, 30);
        assert_eq!(s.create_slot, Some(1_000), "the create slot survives every trade");
        // a trade on a coin we never saw created: everything but the age
        let other = pk(2);
        c.apply(1_003, 1, &Event::Trade(trade(other, pk(4), true, 1, 30_000_000_000, 1_073_000_000_000_000)));
        assert_eq!(c.get(&other).expect("cached").create_slot, None);
        // a gap makes every entry stale
        c.mark_all_stale();
        assert!(c.get(&mint).expect("there").stale);
        c.apply(1_010, 1, &Event::Trade(trade(mint, pk(4), true, 1, 31_500_000_000, 1_030_000_000_000_000)));
        assert!(!c.get(&mint).expect("there").stale, "a fresh trade clears the flag");
    }

    /// DECISIONS 50(c), `bot/facts/axiom_v3.md` §5, §10.4: a terminal's DECLARED sell size can be
    /// a percentage sell that over-states what executed by 33–300% (2 of 362 Axiom `2b`, 15 of 96
    /// `2d`; pump mobile's percentage sells are discarded outright).  The protect interrupt must
    /// therefore read the lead's sell from the backbone `TradeEvent` and never from a declared
    /// size — a lead sell read 3× too large would dump a live position for nothing.
    ///
    /// This pins the property structurally: `lead_sold_lam` has exactly one writer,
    /// `SlotObsBuilder::on_trade`, whose input is `wire::events::Trade` (the executed event from
    /// `Runtime::apply_events`); `Trigger.size_lamports` reaches no field the evaluator reads.
    #[test]
    fn protect_reads_the_executed_event_not_a_declared_size() {
        let mint = pk(1);
        let lead = pk(4);
        let mut b = SlotObsBuilder::new(1_000, 0, lead, pk(9), 31_000_000_000, 1_040_000_000_000_000, 1.0);
        // the lead's sell EXECUTED for 0.15 SOL; its router declared 4× that (a 300% over-statement)
        let executed = 150_000_000u64;
        let declared = 600_000_000u64;
        b.on_trade(1_000, 9, &trade(mint, lead, false, executed, 30_800_000_000, 1_060_000_000_000_000));
        let o = *b.partial();
        assert_eq!(o.lead_sold_lam, executed, "the executed amount, never the declared one");
        assert!(o.lead_sold_lam < declared);
        // with a 0.5 SOL protect threshold the executed sell does not interrupt; the declared one
        // would have, which is exactly the spurious exit this rule prevents
        let spec = crate::engine_json::ExitSpecPinned {
            base: crate::engine_json::Base::Tick(5),
            lead_sell_lam: 500_000_000,
            creator_sell_lam: 500_000_000,
            timeout_k: 90,
            overlay_flow: None,
            overlay_green: None,
            protect: true,
        };
        let mut st = crate::exit_loop::EvalState::new(1_000, 1.0);
        assert_eq!(crate::exit_loop::evaluate(&spec, &[o], 0, &mut st), crate::exit_loop::Verdict::Stay { overlay: None });
        assert!(declared >= spec.lead_sell_lam, "the declared size WOULD have crossed the threshold");
    }

    #[test]
    fn cache_is_bounded() {
        let mut c = CurveCache::new();
        for i in 0..(CURVE_CACHE_CAP + 10) {
            let mut a = [0u8; 32];
            a[..8].copy_from_slice(&(i as u64).to_le_bytes());
            c.apply(1, 0, &Event::Trade(trade(Pubkey::new_from_array(a), pk(4), true, 1, 30_000_000_000, 1_073_000_000_000_000)));
        }
        assert_eq!(c.len(), CURVE_CACHE_CAP);
        assert_eq!(c.evictions, 10);
    }

    #[test]
    fn slot_obs_counts_only_after_our_fill_at_k0() {
        let mint = pk(1);
        let lead = pk(4);
        let creator = pk(9);
        let mut b = SlotObsBuilder::new(1_000, 7, lead, creator, 31_000_000_000, 1_040_000_000_000_000, 1.0);
        // a trade BEFORE our fill in the same slot is not ours to count
        b.on_trade(1_000, 3, &trade(mint, lead, false, 900_000_000, 30_000_000_000, 1_073_000_000_000_000));
        assert_eq!(b.partial().lead_sold_lam, 0);
        // one after it counts, and lands on the lead's counter
        b.on_trade(1_000, 9, &trade(mint, lead, false, 900_000_000, 30_500_000_000, 1_060_000_000_000_000));
        assert_eq!(b.partial().lead_sold_lam, 900_000_000);
        assert_eq!(b.partial().sells_all_lam, 900_000_000);
        // a trade in a later slot closes k = 0 and opens k = 1
        b.on_trade(1_001, 1, &trade(mint, pk(5), true, 500_000_000, 31_000_000_000, 1_050_000_000_000_000));
        assert_eq!(b.closed().len(), 1);
        assert_eq!(b.closed()[0].k, 0);
        assert_eq!(b.closed()[0].lead_sold_lam, 900_000_000);
        assert_eq!(b.partial().k, 1);
        assert_eq!(b.partial().buys_all_lam, 500_000_000);
        // empty slots are carried forward with n_trades = 0 on the previous reserves
        b.close_through(1_005);
        assert_eq!(b.closed().len(), 5);
        assert_eq!(b.closed()[4].k, 4);
        assert_eq!(b.closed()[4].n_trades, 0);
        assert_eq!(b.closed()[4].vs_end, 31_000_000_000);
    }

    #[test]
    fn book_round_trips_and_writes_atomically() {
        let dir = std::env::temp_dir().join(format!("hft-book-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut b = Book::new(42);
        b.next_intent_id = 7;
        assert!(b.use_seed(*b"00000000000a"));
        assert!(!b.use_seed(*b"00000000000a"), "a seed is never reused");
        b.save(&dir).expect("save");
        let back = Book::load(&dir).expect("load");
        assert_eq!(back.next_intent_id, 7);
        assert_eq!(back.run_id, 42);
        assert!(back.seeds_used.contains(b"00000000000a"));
        // no temp file is left behind
        let leftovers: Vec<_> = std::fs::read_dir(&dir).expect("dir").filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Regression for the 2026-09-21 fix: on a HOLDER-REWARD coin the curve's stored creator is
    /// a PDA and the human launcher is `CreateEvent.user`.  The cache must carry the launcher
    /// separately, and a sell by the launcher must land in `creator_sold_lam` — the 24 h shadow
    /// had 865 of 865 creator-sell differences against the scorer with the bot at 0, all of them
    /// this case (`bot/out/analysis/run24h/join.txt`).
    #[test]
    fn holder_reward_launcher_sell_is_a_creator_sell() {
        let mint = pk(1);
        let human = pk(4);
        let pda = crate::wire::holder_rewards(&mint);
        let mut cache = CurveCache::new();
        let mut ev = create(mint, pda);
        if let Event::Create(c) = &mut ev {
            c.user = human;
            c.creator = pda;
            c.is_holder_reward = Some(true);
        }
        cache.apply(1_000, 0, &ev);
        let st = cache.get(&mint).expect("seeded");
        assert_eq!(st.creator, pda, "the stored creator stays the PDA: the vault derives from it");
        assert_eq!(st.launcher, human, "the launcher is the human who signed");
        // the observation builder watches the LAUNCHER; the human's sell is a creator sell
        let mut b = SlotObsBuilder::new(1_000, 0, pk(5), st.launcher, 31_000_000_000, 1_040_000_000_000_000, 1.0);
        b.on_trade(1_003, 9, &trade(mint, human, false, 250_000_000, 30_800_000_000, 1_060_000_000_000_000));
        assert_eq!(b.partial().creator_sold_lam, 250_000_000, "the launcher's sale must be recorded");
        // and the OLD behaviour — watching the PDA — records nothing, which was the bug
        let mut old = SlotObsBuilder::new(1_000, 0, pk(5), st.creator, 31_000_000_000, 1_040_000_000_000_000, 1.0);
        old.on_trade(1_003, 9, &trade(mint, human, false, 250_000_000, 30_800_000_000, 1_060_000_000_000_000));
        assert_eq!(old.partial().creator_sold_lam, 0, "keying on the PDA sees no sale — the pre-fix behaviour");
        // a normal coin: launcher == creator, unchanged behaviour
        let mint2 = pk(2);
        cache.apply(1_000, 1, &create(mint2, pk(6)));
        let st2 = cache.get(&mint2).expect("seeded");
        assert_eq!((st2.creator, st2.launcher), (pk(6), pk(6)));
    }

    /// SPEC §4.4: a witnessed launch IS the mint check; a coin known only from a trade is not
    /// checked (and is `AgeUnknown`, so never bought anyway).  Wired 2026-09-21.
    #[test]
    fn witnessed_launch_is_mint_checked_trade_only_coin_is_not() {
        let mut cache = CurveCache::new();
        cache.apply(1_000, 0, &create(pk(1), pk(6)));
        assert!(cache.get(&pk(1)).expect("seeded").mint_checked, "a CreateEvent fixes the token program: no fetch");
        cache.apply(1_001, 3, &Event::Trade(trade(pk(2), pk(8), true, 500_000_000, 31_000_000_000, 1_040_000_000_000_000)));
        let st = cache.get(&pk(2)).expect("seeded from the trade");
        assert!(!st.mint_checked, "creation unseen: unchecked");
        assert!(st.create_slot.is_none(), "and AgeUnknown, which is what keeps it out of the live path");
    }
}
