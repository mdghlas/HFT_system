//! Live mode (2026-09-21): the position lifecycle driven by the CHAIN, never by the paper rule.
//!
//! In shadow the runtime opens a position the moment a BUY is "sent" and closes a sale on the
//! slot's end reserves (`build.rs`, `boundary.rs`).  Live, nothing is known until the chain
//! says so, and everything here exists to hear it:
//!
//! * a BUY leaves `build_buy` as a [`SentIntent`] — the deadline, the nonce value `N` every copy
//!   was signed against, and every copy's signature (the bot signed them all);
//! * the LaserStream `own` filter (`laser.rs`, `account_include: [hot]`, failed INCLUDED) delivers
//!   OUR transactions: a successful copy's `TradeEvent` with `user == hot` opens the position with
//!   the REAL fill; a failed copy is a dead intent (fee paid, nonce advanced, counted);
//! * a sent SELL closes the position (or its chunk) only when its own `TradeEvent` is seen;
//! * the deadline passing with nothing seen runs `program/SPEC.md` §5.1b exactly, through the
//!   `exit_loop::CloseOut` machine: read the nonce; unchanged → RECLAIM on the intent's own nonce
//!   and wait for the account to change; changed → `getSignatureStatuses`; a status → the fill
//!   (`getTransaction`) or a death; nothing → the seeded account decides.  The nonce account is
//!   the ground truth, the stream only the fast path to the same answer;
//! * the orphan sweep (§5.1c) lists every token account the hot key owns, books what the book
//!   does not know — when it is ours or its mint has a live pump curve (review F6, 2026-10-03;
//!   anything else is recorded once, `recovery.rs`) — and sweeps what is empty.
//!
//! Every chain read leaves as an [`RpcMethod`] on a channel (the `ChainReader` thread in `main`)
//! and comes back as a kind-5 record through `on_rpc_record`, so a live run's frames replay
//! through the same handlers (SPEC §11).  Nothing here runs on the shadow path: every entry
//! point returns at once when `cfg.shadow`.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

use super::recovery::{CapHolder, CurveRead};
use super::Runtime;
use crate::engine_json::{EngineKeysPinned, ExitSpecPinned};
use crate::exit_loop::{CloseOut, CloseStep, CopyStatus, IntentPhase, NonceNow, PosState};
use crate::landing::{nonce_value_from_account, send_copies, CopyRecord, Intent, NonceSeen, Observed, RelayTarget, SendStamps};
use crate::templates::{IndexMap, Template};
use crate::metrics::Event as MetricsEvent;
use crate::streams::rpc::{RpcMethod, TokenAccountFilter};
use crate::templates::{build_reclaim, build_sweep, Signing, Tip};
use crate::types::{Lane, Lifetime, NonceLease};
use crate::wire::events::Event as PumpEvent;

// ------------------------------------------------------------------ what was sent

/// Everything a real fill needs to become a `Position` — captured when the BUY is built.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentBuy {
    #[serde(with = "crate::types::pk58")]
    pub mint: Pubkey,
    pub lane: Lane,
    #[serde(with = "crate::types::pk58")]
    pub lead: Pubkey,
    pub lead_txi: u32,
    pub trigger_slot: u64,
    #[serde(with = "crate::types::pk58")]
    pub launcher: Pubkey,
    #[serde(with = "crate::types::pk58")]
    pub creator: Pubkey,
    #[serde(with = "crate::types::pk58")]
    pub seeded: Pubkey,
    #[serde(with = "crate::types::pk58")]
    pub token_program: Pubkey,
    pub size_lamports: u64,
    /// the quote at build time — what the paper rule would have booked; kept for the record
    pub t_quote: u64,
    /// the position-1 quote (no side volume projected) and the side volume the quote projected
    #[serde(default)]
    pub t_quote_p1: u64,
    #[serde(default)]
    pub side_sol_lamports: u64,
    /// step 3E: the strangers' SOL the per-lead guard projected behind the side wallets
    /// (0 under the config's `tight`)
    #[serde(default)]
    pub strangers_sol_lamports: u64,
    /// review batch 8 (2026-10-04): what the list said about the lead WHEN THE BUY WAS BUILT
    /// (`lines::LeadTags`) — its contention third, the scorer's `ev_arrival`, its side wallets
    /// by identity — for the open row; the list is not looked up again at landing.  Each is
    /// absent when the list carried none, and then not written (a journal line of a run on a
    /// list without the hints is the line it was).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contention: Option<crate::fee_rule::Tercile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ev_arrival: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::types::pk58_vec_opt")]
    pub side_wallets: Option<Vec<Pubkey>>,
    pub exit: ExitSpecPinned,
    pub keys: EngineKeysPinned,
    pub class_ix: usize,
    /// §5.1b in progress (the deadline passed with nothing seen)
    pub close: Option<CloseOut>,
    /// Review batch 8b (2026-10-04): this BUY's own landed frame has ALREADY moved the running
    /// balance while the intent is still listed (it landed without a TradeEvent of ours and its
    /// fill is being fetched).  The money rules read it: such a buy commits nothing more off the
    /// balance, and its size is added back in the loss — every other BUY in flight has taken
    /// nothing from the balance yet (`Runtime::risk_snapshot`).  Not written while false, so the
    /// line of a BUY in flight is the line it was.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub debited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SentKind {
    Buy(Box<SentBuy>),
    Sell { position_id: u64, tokens: u64, k: usize, reason: String },
    /// the RECLAIM of a BUY intent's nonce: the same bytes are re-sent while nothing changes
    Reclaim(Box<SentReclaim>),
    Sweep {
        #[serde(with = "crate::types::pk58")]
        account: Pubkey,
    },
}

/// A RECLAIM in flight: the intent, its one copy and the exact bytes, for the idempotent re-send.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentReclaim {
    pub buy_intent_id: u64,
    pub intent: Intent,
    pub copy: CopyRecord,
    pub wire: Vec<u8>,
    #[serde(default)]
    pub resends: u32,
    /// review F4 (2026-10-03): the read in flight is this RECLAIM's look at its nonce before a
    /// re-send — only that read's reply re-sends it, or hands the verdict to its BUY
    #[serde(default)]
    pub nonce_read: bool,
}

/// The most times one RECLAIM's bytes are re-sent before the intent is left to the operator.
pub const RECLAIM_RESEND_MAX: u32 = 40;
/// A blockhash older than this (in slots) is not signed against: the chain accepts ~150 slots,
/// and a stream stall must not turn every sell into `BlockhashNotFound` (2026-09-22).
pub const MAX_BLOCKHASH_AGE_SLOTS: u64 = 60;
/// A chain read answered by nothing (a transport failure the reader could not record) is asked
/// again after this many slots; the intent's `read_in_flight` never blocks it for longer.
pub const READ_TIMEOUT_SLOTS: u64 = 25;
/// A SELL / SWEEP whose copies have never shown a status is dropped after this many slots: a
/// blockhash-lane transaction cannot land once its blockhash has expired (~150 slots).
pub const SELL_INTENT_MAX_AGE_SLOTS: u64 = 200;
/// Review F1 (2026-10-03): fetches (`getTransaction`, `confirmed`) of the fill of a BUY that a
/// status or its own frame said LANDED, failed or empty, before the seeded account's balance books
/// it instead — one fetch a slot from the boundary, so ~4 slots: past the usual processed →
/// confirmed lag, while the exit waits [design].
pub const FILL_FETCH_MAX: u32 = 4;

/// One transaction of ours the chain has not yet ruled on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentIntent {
    pub intent_id: u64,
    pub kind: SentKind,
    pub sent_slot: u64,
    /// BUY: the guard's deadline; SELL / SWEEP: `sent_slot + sell_verdict_slots`; RECLAIM:
    /// `sent_slot + reclaim_wait_slots`
    pub deadline_slot: u64,
    /// BUY / RECLAIM: the nonce and the value `N` the copies were signed against
    pub nonce: Option<NonceLease>,
    /// every copy's signature (base58)
    pub sigs: Vec<String>,
    /// a status poll or a transaction fetch is in flight — one at a time per intent
    pub read_in_flight: bool,
    /// the slot the in-flight read was asked at; `READ_TIMEOUT_SLOTS` later it is asked again
    #[serde(default)]
    pub read_asked_slot: u64,
    /// the signature a status said landed, while its fill is being fetched
    pub landed_sig: Option<String>,
    /// SELL: copies that landed and failed, with their `meta.err` texts (the instruction index
    /// and the code, review D3) — the intent lives until all did
    #[serde(default)]
    pub failed_copies: u32,
    #[serde(default)]
    pub failed_errors: Vec<String>,
    /// review D3 (2026-10-03): the build-time role → instruction index of the intent's copies
    /// (the first copy's; a tipless copy only lacks the trailing tip) — a failed copy is read at
    /// its (index, code) through `classify.rs`, never by the code alone
    #[serde(default)]
    pub index_map: Option<IndexMap>,
}

impl SentIntent {
    /// Review F3 (2026-10-03): the read in flight is this intent's OWN nonce read — a BUY's
    /// close-out read, or a RECLAIM's read before a re-send.  Only such a read's reply steps it.
    fn asked_nonce_read(&self) -> bool {
        self.read_in_flight
            && match &self.kind {
                SentKind::Buy(b) => b.close.map(|c| c.nonce_read).unwrap_or(false),
                SentKind::Reclaim(r) => r.nonce_read,
                _ => false,
            }
    }
}

/// The fill of one landed transaction of ours: its `TradeEvent` (`user == hot`) and the hot
/// key's balance delta from the meta (fee, tip, rent and the trade, all in).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fill {
    pub slot: u64,
    pub txi: u32,
    pub is_buy: bool,
    pub sol_amount: u64,
    pub token_amount: u64,
    pub fee: u64,
    pub creator_fee: u64,
    pub cashback: u64,
    /// the virtual reserves AFTER our trade
    pub vs: u64,
    pub vt: u64,
    pub hot_delta_lamports: i64,
}

impl Fill {
    /// The first `TradeEvent` of `hot` among a transaction's events, with the meta's delta.
    pub fn from_events(hot: &Pubkey, slot: u64, txi: u32, events: &[(u32, PumpEvent)], hot_delta_lamports: i64) -> Option<Fill> {
        events.iter().find_map(|(_, e)| match e {
            PumpEvent::Trade(t) if t.user == *hot => Some(Fill {
                slot,
                txi,
                is_buy: t.is_buy,
                sol_amount: t.sol_amount,
                token_amount: t.token_amount,
                fee: t.fee,
                creator_fee: t.creator_fee,
                cashback: t.tail.cashback.unwrap_or(0),
                vs: t.virtual_sol_reserves,
                vt: t.virtual_token_reserves,
                hot_delta_lamports,
            }),
            _ => None,
        })
    }

    /// What the sale put in the hot key's pocket: the curve's payout net of both fees, plus any
    /// cashback (the meta delta says the same minus the transaction fee and the tip).
    pub fn sell_net(&self) -> u64 {
        self.sol_amount.saturating_sub(self.fee).saturating_sub(self.creator_fee).saturating_add(self.cashback)
    }
}

/// The live state the runtime carries beside the book.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct LiveState {
    /// the newest `(slot, blockhash)` the `meta` filter (or `getLatestBlockhash`) delivered
    pub blockhash: Option<(u64, [u8; 32])>,
    pub sent: Vec<SentIntent>,
    /// the reads asked and not yet answered, by method name (visibility, not control)
    pub reads_pending: BTreeMap<String, u64>,
    /// the slot a fresh blockhash was last asked for (one ask per slot)
    pub last_blockhash_ask_slot: u64,
    /// positions whose sell failed 2006 (`creator_vault` seeds — the curve's creator moved under
    /// us, pump's fee-sharing `MigrateBondingCurveCreator`) → the curve is re-read before the
    /// next send; position id → the slot the read was asked (2026-09-22, position 60)
    #[serde(default)]
    pub creator_refresh: BTreeMap<u64, u64>,
    /// review F5 (2026-10-03): the own-transaction signatures already applied, kept for the intents
    /// still listed (pruned at the boundary) — a frame the stream delivers twice is applied once
    #[serde(default)]
    pub applied_sigs: BTreeSet<String>,
    /// review F6: the bonding-curve reads the runtime waits on, by the curve's address
    /// (`recovery.rs`)
    #[serde(skip)]
    pub curve_reads: BTreeMap<Pubkey, CurveRead>,
    /// review F6: token accounts of the hot key found to be neither ours nor on a live pump curve
    /// this run — recorded once, never booked
    #[serde(skip)]
    pub orphans_ignored: BTreeSet<Pubkey>,
    /// the stuck-holder alarm (`recovery.rs` `note_stuck_holders`; per holder since review batch
    /// 8b): the slot this run first looked — a position carried over a restart counts from there,
    /// not from its entry in an earlier run — and the holders already alarmed, each once
    #[serde(skip)]
    pub cap_watch_from: u64,
    #[serde(skip)]
    pub cap_alarmed: Vec<CapHolder>,
}

/// What the run reports about the live lifecycle (nested in `RuntimeCounters`).
#[derive(Debug, Clone, Default, Serialize)]
pub struct LiveCounters {
    pub own_tx_seen: u64,
    pub own_tx_unmatched: u64,
    pub buys_landed: u64,
    pub buys_failed: u64,
    pub buys_reclaimed: u64,
    pub buys_dead_by_status: u64,
    pub sells_landed: u64,
    pub sells_failed: u64,
    pub sells_resent: u64,
    pub reclaims_sent: u64,
    pub reclaims_resent: u64,
    pub reclaims_stuck: u64,
    pub sells_late_verdict: u64,
    pub closed_externally: u64,
    pub sweeps_sent: u64,
    pub sweeps_landed: u64,
    pub orphans_booked: u64,
    pub status_polls: u64,
    pub tx_fetches: u64,
    pub nonce_changes_seen: u64,
    pub nonce_foreign_change: u64,
    pub blockhash_updates: u64,
    pub curves_seeded: u64,
    /// bonding-curve account updates of held coins applied (the `curves` filter)
    pub curve_updates: u64,
    /// a held coin's creator changed on chain (fee sharing) — the cache followed
    pub creator_moves: u64,
    /// a held coin completed on chain — paused before a 6005 could burn a copy
    pub completed_while_held: u64,
    pub reads_timed_out: u64,
    pub reads_failed: u64,
    pub sell_intents_expired: u64,
    /// fills read through `getTransaction` carry no block index: their position is UNKNOWN and
    /// they are excluded from the landing statistic (2026-09-22)
    pub fills_index_unknown: u64,
    pub no_blockhash_refusals: u64,
    pub fills_unreadable: u64,
    pub reads_dropped: u64,
    /// realised, from the hot key's own balance deltas: every landed transaction of ours
    pub realised_delta_lamports: i64,
    /// tips + priority + base fees paid on LANDED copies (buys and sells), from the chain's own deltas
    pub landed_cost_lamports: u64,
    /// priority + base fees burned on landed-but-failed copies
    pub failed_cost_lamports: u64,
    pub by_error: BTreeMap<String, u64>,
    /// review F5 (2026-10-03): own-transaction frames delivered again (a reconnect's replay) and
    /// ignored before any meter, balance or verdict
    pub own_tx_duplicate: u64,
    /// review F3: nonce observations older than the value the pool holds, ignored
    pub nonce_stale_seen: u64,
    /// review F1: fill fetches of a landed BUY that failed or came back empty, and the landed BUYs
    /// booked from their seeded account's balance instead; seeded accounts found EMPTY
    pub fill_fetch_failures: u64,
    pub fills_from_seeded: u64,
    pub seeded_empty: u64,
    /// review F4: RECLAIMs whose look before a re-send found the nonce moved (the BUY's statuses
    /// decide; nothing was re-sent)
    pub reclaims_overtaken: u64,
    /// review F6: orphan accounts recorded as not tradable, held positions paused for a mint
    /// with no pump curve, curve reads given up on (asked again by the next sweep)
    pub orphans_ignored: u64,
    pub curves_absent: u64,
    pub curve_reads_given_up: u64,
    /// the reviewers' cross note: level-4 alarms for a holder — a position, a BUY in flight —
    /// that kept an open-position slot for more than `CAP_HOLD_ALARM_SLOTS`, one per holder
    /// (review batch 8b: whether or not the cap was full)
    pub cap_held_alarms: u64,
}

// ------------------------------------------------------------------ the runtime's live side

impl Runtime {
    /// The blockhash lane's lifetime, if the `meta` feed has delivered one (live only) and it is
    /// not older than `MAX_BLOCKHASH_AGE_SLOTS` against the book's own slot clock: a stale one
    /// (a LaserStream stall) would make every sell `BlockhashNotFound`.  When it is stale the
    /// caller gets `None` and a `getLatestBlockhash` is asked (at most once per slot).
    pub fn live_blockhash(&self) -> Option<[u8; 32]> {
        let (slot, h) = self.live.blockhash?;
        if self.book.last_slot.saturating_sub(slot) > MAX_BLOCKHASH_AGE_SLOTS {
            return None;
        }
        Some(h)
    }

    /// Asks for a fresh blockhash when the stream's is missing or stale (called at the boundary).
    pub fn refresh_blockhash_if_stale(&mut self, slot: u64) {
        if self.live_blockhash().is_none() && self.live.last_blockhash_ask_slot != slot && self.live.reads_pending.get("getLatestBlockhash").copied().unwrap_or(0) == 0 {
            self.live.last_blockhash_ask_slot = slot;
            self.ask_chain(RpcMethod::GetLatestBlockhash);
        }
    }

    /// `BlockMeta` from the stream, or `getLatestBlockhash`'s reply: keep the newest slot's.
    pub fn on_blockhash(&mut self, slot: u64, hash: [u8; 32]) {
        if self.cfg.shadow {
            return;
        }
        if self.live.blockhash.map(|(s, _)| slot > s).unwrap_or(true) {
            self.live.blockhash = Some((slot, hash));
            self.counters.live.blockhash_updates += 1;
        }
    }

    /// Hands a chain read to the reader thread (off the hot path).  A full channel drops the
    /// read and counts it: the boundary asks again next slot.
    pub fn ask_chain(&mut self, method: RpcMethod) {
        let name = method.name().to_string();
        match self.chain_reads.as_ref() {
            Some(tx) if tx.try_send(method).is_ok() => {
                *self.live.reads_pending.entry(name).or_insert(0) += 1;
            }
            _ => self.counters.live.reads_dropped += 1,
        }
    }

    /// The copies of intent `ix` a relay actually took — a refused copy (`Sender::is_refused`)
    /// can never land, so it never counts toward "every copy failed".  At least 1, so an intent
    /// whose copies were all refused still resolves on its first on-chain verdict.
    fn live_copies(&self, ix: usize) -> usize {
        let sigs = &self.live.sent[ix].sigs;
        let refused = self.live_sender.as_ref().map(|s| sigs.iter().filter(|x| s.is_refused(x)).count()).unwrap_or(0);
        sigs.len().saturating_sub(refused).max(1)
    }

    /// A bonding-curve account update (the `curves` filter, owner = pump, or a `getAccountInfo`
    /// reply) for a coin a live position holds: the cache follows the CREATOR the curve stores —
    /// pump's fee-sharing `MigrateBondingCurveCreator` moves it after launch (position 60,
    /// 2026-09-22: buy at S with `creator_vault(human)`, migration at S+2, every sell 2006 until
    /// the next TradeEvent carried the new creator) — and the COMPLETE flag, which pauses the
    /// position before a curve sell can burn a 6005.  Coins nobody holds are ignored.
    pub fn on_curve_account(&mut self, account: Pubkey, data: &[u8], slot: u64) {
        // every CACHED coin follows (intent 178, 2026-09-22: a BUY failed 2006 because the creator
        // moved between the launch and the trigger with no trade in between); held positions
        // additionally pause on completion
        let held: Vec<(u64, Pubkey)> = self
            .book
            .positions
            .iter()
            .filter(|p| !p.paper && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm))
            .map(|p| (p.id, p.mint))
            .collect();
        let mint = match self.cache.mint_of_curve(&account) {
            Some(m) => m,
            None => match held.iter().find(|(_, m)| crate::wire::bonding_curve(m) == account) {
                Some((_, m)) => *m,
                None => return,
            },
        };
        let Ok(bc) = crate::wire::layout::BondingCurve::decode(data) else { return };
        self.counters.live.curve_updates += 1;
        let (moved, complete) = self.cache.follow_account(&mint, bc.creator, bc.complete);
        if moved {
            self.counters.live.creator_moves += 1;
            self.write_live_line(serde_json::json!({ "event": "creator_moved", "mint": mint.to_string(), "creator": bc.creator.to_string(), "slot": slot }));
        }
        // 2026-10-02 (DECISIONS 90): the book is written only when a HELD position changed.  The
        // `curves` filter delivers every pump bonding-curve update and the cache follows every
        // coin it has seen, but the curve cache is not part of `book.json` (`Book::to_file`); a
        // whole-book serialisation plus two queued fsync'd writes on the pinned thread for every
        // price move of any cached coin was latency on the trigger path for nothing
        let mut book_changed = false;
        for (id, m) in held {
            if m != mint {
                continue;
            }
            // a sell waiting on this very refresh may go out again
            if self.live.creator_refresh.remove(&id).is_some() {
                if let Some(p) = self.book.position_mut(id) {
                    if matches!(p.state, PosState::Selling) {
                        p.state = PosState::Open;
                        book_changed = true;
                    }
                }
            }
            if complete {
                if let Some(p) = self.book.position_mut(id) {
                    if matches!(p.state, PosState::Open | PosState::Selling) {
                        p.state = PosState::Paused { why: crate::exit_loop::PauseReason::AmmPersistent };
                        book_changed = true;
                        self.counters.positions_paused += 1;
                        self.counters.live.completed_while_held += 1;
                        let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "sell_paused".into(), text: format!("position {id}: the curve completed at slot {slot} — sell on PumpSwap by hand"), position: Some(id) });
                        self.write_live_line(serde_json::json!({ "event": "completed_while_held", "position_id": id, "mint": mint.to_string(), "slot": slot }));
                    }
                }
            }
        }
        if book_changed {
            self.queue_book_write();
        }
    }

    /// A nonce account's state on the `nonces` filter (the STREAM): the pool learns the value; a
    /// change on a nonce an intent is signed against is that intent's verdict-in-waiting (§5.1b
    /// step 4 — the signature that changed it says which).  A `getAccountInfo` reply goes to
    /// `nonce_seen` directly (`on_live_rpc_reply`).
    pub fn on_nonce_account(&mut self, account: Pubkey, data: &[u8], slot: u64, sig: Option<&str>) {
        if self.cfg.shadow {
            return;
        }
        let Some(value) = nonce_value_from_account(data) else {
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "nonce_state".into(), text: format!("{account}: not an initialised nonce ({} bytes)", data.len()), position: None });
            return;
        };
        self.nonce_seen(account, value, slot, sig, NonceSeen::Stream);
    }

    /// A nonce value seen at `slot` — the stream's update, or a read's context slot.  Review F3
    /// (2026-10-03): the pool keeps the slot of the value it holds and ignores anything older (a
    /// read served by a node behind the stream rolled the pool back to the spent `N`).  Review
    /// F8: only the STREAM steps a holder here; a read steps the intent that asked it, once, in
    /// `on_live_rpc_reply` (one nonce read used to poll the statuses twice).
    fn nonce_seen(&mut self, account: Pubkey, value: [u8; 32], slot: u64, sig: Option<&str>, seen: NonceSeen) {
        let old = match self.landing.nonces.observe(&account, value, slot, seen) {
            Observed::Changed(old) => old,
            Observed::Stale => {
                self.counters.live.nonce_stale_seen += 1;
                return;
            }
            Observed::Same | Observed::Unknown => return,
        };
        self.counters.live.nonce_changes_seen += 1;
        // which intent was signed against the old value?  A BUY and its RECLAIM share the nonce
        // AND the value (§5.1b step 3) — the signature that changed the account says which one
        // landed; without a recognised signature, any holder takes the "changed by unknown" path
        let holds = |s: &SentIntent| s.nonce.map(|n| n.account == account && n.value == old).unwrap_or(false);
        let holder = sig
            .and_then(|sig| self.live.sent.iter().position(|s| holds(s) && s.sigs.iter().any(|x| x == sig)))
            .or_else(|| self.live.sent.iter().position(holds));
        let Some(ix) = holder else {
            match self.landing.nonces.slot_of(&account).map(|s| s.state) {
                // the verdict came first (the copy's own transaction), the chain now shows the
                // advance: the slot is free again with the value it will be signed against next
                Some(crate::landing::NonceState::InFlight(_)) | Some(crate::landing::NonceState::Reclaiming(_)) => {
                    self.landing.nonces.advance(&account, Some(value));
                    self.counters.nonces_advanced += 1;
                }
                // nothing of ours was in flight on it — a change we did not cause is an alarm:
                // only the hot key is its authority
                Some(crate::landing::NonceState::Free) => {
                    self.counters.live.nonce_foreign_change += 1;
                    let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "nonce_foreign_advance".into(), text: format!("{account} advanced at slot {slot} by {} while free", sig.unwrap_or("?")), position: None });
                }
                None => {}
            }
            return;
        };
        if seen == NonceSeen::Read {
            return;
        }
        let by_ours = sig.map(|s| self.live.sent[ix].sigs.iter().any(|x| x == s)).unwrap_or(false);
        let is_reclaim = matches!(self.live.sent[ix].kind, SentKind::Reclaim(_));
        if by_ours {
            // the transaction itself arrives on the `own` filter (a RECLAIM touches no pump
            // program, so it comes ONLY here): a RECLAIM's landing is its verdict now
            if is_reclaim {
                self.settle_reclaim(ix, slot, true);
            }
            // a copy's landing: `on_own_tx` books the fill; if the stream loses that message the
            // boundary's close-out polls the status
        } else {
            // changed by a signature we did not recognise (a gap hid it, or a stale stream):
            // §5.1b step 5 — the statuses decide, never silence
            let now = NonceNow::ChangedUnknown;
            self.close_out_step(ix, now, slot);
        }
    }

    /// One of OUR transactions on the stream (`own` filter), failed or not.  `hot_delta` is the
    /// hot key's lamport change from the meta.
    pub fn on_own_tx(&mut self, sig: &str, slot: u64, txi: u32, err: Option<&str>, events: &[(u32, PumpEvent)], hot_delta: i64) {
        if self.cfg.shadow {
            return;
        }
        self.counters.live.own_tx_seen += 1;
        let Some(ix) = self.live.sent.iter().position(|s| s.sigs.iter().any(|x| x == sig)) else {
            self.counters.live.own_tx_unmatched += 1;
            return;
        };
        // review F5 (2026-10-03): a frame delivered twice — LaserStream resumes from the highest
        // slot it delivered after a reconnect — is applied ONCE, before any meter, balance or
        // verdict: a failed sell copy seen twice read as "every copy failed" while the other
        // lane's copy could still land, and the fee was metered twice
        if !self.live.applied_sigs.insert(sig.to_string()) {
            self.counters.live.own_tx_duplicate += 1;
            return;
        }
        self.counters.live.realised_delta_lamports += hot_delta;
        // the running balance moves with every landed transaction of ours (the periodic read
        // corrects any drift, e.g. rent refunds the meta attributes elsewhere)
        self.move_hot_balance(hot_delta);
        let hot = self.hot.pubkey();
        match err {
            Some(e) => {
                let code = error_code(e);
                *self.counters.live.by_error.entry(code.clone()).or_insert(0) += 1;
                // a landed-but-failed copy paid base + priority: the fifth cap's meter
                if hot_delta < 0 {
                    let now = self.cfg.live_clock.stamp().0;
                    self.note_failed_fee(now, (-hot_delta) as u64);
                    self.counters.live.failed_cost_lamports += (-hot_delta) as u64;
                }
                self.on_own_failed(ix, slot, e, &code, hot_delta);
            }
            None => match Fill::from_events(&hot, slot, txi, events, hot_delta) {
                Some(fill) => self.on_own_landed(ix, sig, fill, true),
                None => {
                    // a RECLAIM or a SWEEP carries no TradeEvent; a BUY/SELL without one is a
                    // template bug — alarm and treat as landed-unreadable
                    match self.live.sent[ix].kind {
                        SentKind::Reclaim(_) => self.settle_reclaim(ix, slot, true),
                        SentKind::Sweep { account } => {
                            self.counters.live.sweeps_landed += 1;
                            let _ = account;
                            self.live.sent.remove(ix);
                        }
                        _ => {
                            self.counters.live.fills_unreadable += 1;
                            let _ = self.metrics.push(MetricsEvent::Alarm { level: 3, code: "fill_unreadable".into(), text: format!("intent {} landed as {sig} with no TradeEvent of ours", self.live.sent[ix].intent_id), position: None });
                            self.live.sent[ix].landed_sig = Some(sig.to_string());
                            // a BUY keeps its landing slot and its fetch count in its close-out
                            // (review F1: the fetch is asked again until it reads, bounded); the
                            // balance above already carries its debit (review batch 8b)
                            if let SentKind::Buy(b) = &mut self.live.sent[ix].kind {
                                b.close.get_or_insert_with(|| CloseOut::new(slot)).landed_slot = slot;
                                b.debited = true;
                            }
                            self.mark_read(ix, false);
                            self.ask_chain(RpcMethod::GetTransaction { signature: sig.to_string() });
                        }
                    }
                }
            },
        }
    }

    /// The running balance (`hot_lamports`) moved by one landed transaction's delta.
    fn move_hot_balance(&mut self, delta: i64) {
        if let Some(b) = self.hot_lamports.as_mut() {
            *b = (*b as i64 + delta).max(0) as u64;
        }
    }

    /// Review batch 8b (2026-10-04): a BUY is being booked WITHOUT its own frame — from a fetched
    /// fill (`getTransaction`) or from its seeded account's balance — because the frame was lost.
    /// Only a frame or a balance read ever moved the running balance, so the position's size was
    /// added back (`risk_snapshot`) to a balance it had never left: the loss stop read (size +
    /// landing cost) low and the balance floor counted lamports the chain no longer held, until
    /// the next periodic read — per buy, and a reconnect loses the frames of all three at once.
    /// `delta` (the fetch's own balance change, or minus the size when nothing better is known)
    /// is applied here, once — never for a BUY whose frame already did (`SentBuy::debited`) — and
    /// the balance is read again: a periodic read that fell between the landing and this booking
    /// would otherwise count the debit twice until the next one.
    fn debit_unframed_buy(&mut self, debited: bool, delta: i64) {
        if debited {
            return;
        }
        self.move_hot_balance(delta);
        self.ask_chain(RpcMethod::GetBalance { pubkey: self.hot.pubkey() });
    }

    /// `framed`: the fill is the transaction's OWN frame, in stream order (review batch 9) — as
    /// against one fetched later, with the trades since then never shown to a new window.
    fn on_own_landed(&mut self, ix: usize, sig: &str, fill: Fill, framed: bool) {
        let sent = self.live.sent.remove(ix);
        match sent.kind {
            SentKind::Buy(buy) => {
                self.counters.live.buys_landed += 1;
                self.drop_reclaims_of(sent.intent_id);
                if let Some(n) = sent.nonce {
                    self.nonce_back(&n);
                }
                self.open_live(sent.intent_id, &buy, &fill, sig, None, framed);
            }
            SentKind::Sell { position_id, tokens, reason, .. } => {
                self.counters.live.sells_landed += 1;
                self.close_live(position_id, &fill, tokens, &reason);
            }
            SentKind::Reclaim(_) => {
                // a RECLAIM with a TradeEvent cannot exist; settle it as landed anyway
                self.live.sent.insert(ix, sent);
                self.settle_reclaim(ix, fill.slot, true);
            }
            SentKind::Sweep { .. } => self.counters.live.sweeps_landed += 1,
        }
    }

    /// One landed-and-failed copy of ours: `err` is the chain's `meta.err` text (the instruction
    /// index with the code — review D3), `code` its `error_code`.
    fn on_own_failed(&mut self, ix: usize, slot: u64, err: &str, code: &str, hot_delta: i64) {
        let kind_is_sell = matches!(self.live.sent[ix].kind, SentKind::Sell { .. });
        // every landed-but-failed copy is a cost line for the report (Ĉ is measured, not imported)
        let kind_name = match &self.live.sent[ix].kind { SentKind::Buy(_) => "buy", SentKind::Sell { .. } => "sell", SentKind::Reclaim(_) => "reclaim", SentKind::Sweep { .. } => "sweep" };
        self.write_live_line(serde_json::json!({ "event": "copy_failed", "kind": kind_name, "intent_id": self.live.sent[ix].intent_id, "slot": slot, "code": code, "hot_delta_lamports": hot_delta }));
        if kind_is_sell {
            // A SELL rides the blockhash lane, so several of its copies can be INCLUDED: the first
            // sells and closes the account, the next fails 214 (`TokenAccountAbsent`).  The first
            // live run (2026-09-22) re-armed the position on the Jito copy's 214 while the Sender
            // copy had already sold — 26 more sells into a closed account.  Now a failed copy only
            // counts; the intent stays until EVERY copy has failed (then the loop re-arms), or a
            // sibling's landing closes the position, or the verdict poll decides.  All copies 214
            // = the account is gone = closed by an earlier sell of ours: the position is closed
            // externally, alarmed, and the balance re-read.
            self.counters.live.sells_failed += 1;
            self.live.sent[ix].failed_copies += 1;
            self.live.sent[ix].failed_errors.push(err.to_string());
            // only the copies a relay TOOK can still land (2026-09-22: the dead node1 lane's copy
            // kept every sell intent alive; the poll then re-armed a completed curve 50 times)
            let all_failed = self.live.sent[ix].failed_copies as usize >= self.live_copies(ix);
            if !all_failed {
                return; // a sibling may still land (or already has: its event is on the way)
            }
            let sent = self.live.sent.remove(ix);
            self.sell_failed_verdict(sent, slot);
            return;
        }
        // a BUY copy that landed and reverted: the intent is dead, its nonce advanced (the
        // account update carries the new value), the fee is paid
        let sent = self.live.sent.remove(ix);
        match sent.kind {
            SentKind::Buy(_) => {
                self.counters.live.buys_failed += 1;
                self.drop_reclaims_of(sent.intent_id);
                if let Some(n) = sent.nonce {
                    self.nonce_back(&n);
                }
                self.mark_intent(sent.intent_id, IntentPhase::Dead { why: format!("copy failed {code}") });
                self.buy_failed_verdict(sent.intent_id, sent.index_map.as_ref(), slot, err);
            }
            SentKind::Reclaim(_) => {
                // a RECLAIM that landed and failed still advanced the nonce
                self.live.sent.insert(ix, sent);
                self.settle_reclaim(ix, slot, true);
            }
            SentKind::Sweep { .. } => {}
            SentKind::Sell { .. } => unreachable!("handled above"),
        }
    }

    /// The live slot boundary: deadlines → §5.1b; sells and sweeps past their verdict window →
    /// a status poll and a re-send.  Called from `on_slot_boundary` after the exit evaluation.
    /// Open live positions + buys in flight — what the drain waits on (2026-09-22).
    pub fn publish_exposure(&self) {
        let open = self.book.positions.iter().filter(|p| !p.paper && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)).count();
        let in_flight = self.live.sent.iter().filter(|s| matches!(s.kind, SentKind::Buy(_))).count();
        self.live_exposure.store((open + in_flight) as u64, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn live_boundary(&mut self, slot: u64) {
        if self.cfg.shadow {
            return;
        }
        self.publish_exposure();
        // review batch 8b: a holder that has kept its open-position slot too long is named, per
        // holder, whether or not a trigger was ever refused for the cap (`recovery.rs`)
        self.note_stuck_holders(slot);
        // positions re-armed at start / booked by the sweep / booked from a seeded balance, and
        // orphans waiting on their mint's curve: the curve is read until the chain answers (review
        // F6, `recovery.rs`; it was asked once, and a failed or empty reply never again)
        self.drive_curve_reads(slot);
        self.refresh_blockhash_if_stale(slot);
        // a curve re-read nobody answered: the position sells again on what the cache has
        let stale: Vec<u64> = self.live.creator_refresh.iter().filter(|(_, asked)| slot > asked.saturating_add(READ_TIMEOUT_SLOTS)).map(|(id, _)| *id).collect();
        for id in stale {
            self.live.creator_refresh.remove(&id);
            self.counters.live.reads_timed_out += 1;
            if let Some(p) = self.book.position_mut(id) {
                if matches!(p.state, PosState::Selling) {
                    p.state = PosState::Open;
                }
            }
        }
        // review F5: the applied own-tx signatures are kept for the intents still listed only (a
        // frame of a resolved intent is unmatched anyway)
        if !self.live.applied_sigs.is_empty() {
            let sent = &self.live.sent;
            self.live.applied_sigs.retain(|x| sent.iter().any(|s| s.sigs.iter().any(|y| y == x)));
        }
        let grace = self.cfg.reclaim_grace_slots;
        let wait = self.cfg.reclaim_wait_slots;
        // by intent id: a step below may remove other intents (a BUY's RECLAIM, review F4), so a
        // position in the list is never trusted across one
        let ids: Vec<u64> = self.live.sent.iter().map(|s| s.intent_id).collect();
        for id in ids {
            let Some(i) = self.live.sent.iter().position(|s| s.intent_id == id) else { continue };
            // a read nobody answered (a transport failure) is asked again, never waited on forever
            if self.live.sent[i].read_in_flight && slot > self.live.sent[i].read_asked_slot.saturating_add(READ_TIMEOUT_SLOTS) {
                self.live.sent[i].read_in_flight = false;
                self.clear_nonce_read(i);
                self.counters.live.reads_timed_out += 1;
                let (landed, in_close) = match &self.live.sent[i].kind {
                    SentKind::Buy(b) => (self.live.sent[i].landed_sig.is_some(), b.close.is_some()),
                    _ => (false, false),
                };
                if landed {
                    // a landed BUY's fill fetch that never came back counts as a failed fetch;
                    // the boundary below asks again (review F1)
                    self.note_fill_fetch_failed(i);
                } else if in_close {
                    // a BUY in close-out whose nonce read died: ask again (§5.1b step 2 never
                    // waits on a reply that will not come)
                    self.run_close_step(i, CloseStep::ReadNonce, slot);
                }
            }
            // a SELL / SWEEP whose blockhash has long expired can never land: dropped, and the
            // position (if still Selling on it) re-armed — a late verdict for it is impossible
            if matches!(self.live.sent[i].kind, SentKind::Sell { .. } | SentKind::Sweep { .. }) && slot > self.live.sent[i].sent_slot.saturating_add(SELL_INTENT_MAX_AGE_SLOTS) {
                let sent = self.live.sent.remove(i);
                self.counters.live.sell_intents_expired += 1;
                if let SentKind::Sell { position_id, .. } = sent.kind {
                    if let Some(p) = self.book.position_mut(position_id) {
                        if matches!(p.state, PosState::Selling | PosState::SellingAmm) {
                            p.state = PosState::Open;
                        }
                    }
                }
                continue;
            }
            let s = &self.live.sent[i];
            let overdue = slot > s.deadline_slot.saturating_add(grace);
            match &s.kind {
                SentKind::Buy(b) => {
                    let (landed, in_flight, close) = (s.landed_sig.is_some(), s.read_in_flight, b.close);
                    if landed {
                        // review F1 (2026-10-03): a status (or the copy's own frame) named the
                        // landed copy and its fill fetch failed or came back empty (`confirmed`
                        // lags the `processed` status): fetched again, one ask a slot, and after
                        // `FILL_FETCH_MAX` the seeded account's balance books it — the timeout
                        // used to re-ask only a BUY with no landed signature, so this one was
                        // never booked, never sold, invisible to the sweep, and held the slot
                        if !in_flight {
                            self.refetch_fill(i, slot);
                        }
                    } else if !in_flight && close.map(|c| c.poll_due).unwrap_or(false) {
                        // review F1: the empty poll's repeat, one a slot — also for a close-out the
                        // stream started before the deadline (the nonce moved by an unknown hand)
                        self.run_close_step(i, CloseStep::PollStatuses, slot);
                    } else if overdue && !in_flight {
                        match close {
                            None => {
                                let mut c = CloseOut::new(slot);
                                let step = c.on_deadline();
                                if let SentKind::Buy(b) = &mut self.live.sent[i].kind {
                                    b.close = Some(c);
                                }
                                self.run_close_step(i, step, slot);
                            }
                            Some(_) => {
                                let step = match &mut self.live.sent[i].kind {
                                    SentKind::Buy(b) => b.close.as_mut().map(|c| c.on_slot(wait)).unwrap_or(CloseStep::Wait),
                                    _ => CloseStep::Wait,
                                };
                                self.run_close_step(i, step, slot);
                            }
                        }
                    }
                }
                SentKind::Sell { .. } | SentKind::Sweep { .. } => {
                    if overdue && !s.read_in_flight {
                        self.counters.live.status_polls += 1;
                        let sigs = s.sigs.clone();
                        self.mark_read(i, false);
                        self.ask_chain(RpcMethod::GetSignatureStatuses { signatures: sigs });
                    }
                }
                SentKind::Reclaim(_) => {
                    // nothing changed for `reclaim_wait_slots`.  Review F4 (2026-10-03): the
                    // account is READ before the same bytes go out again (`on_live_rpc_reply`):
                    // still `N` → re-sent; moved → the RECLAIM is over and its BUY's statuses
                    // decide.  Re-sent blind, a RECLAIM against a nonce that had already moved
                    // went out for ever and held the nonce `Reclaiming` for the run.
                    if overdue && !s.read_in_flight {
                        if let Some(n) = s.nonce {
                            self.mark_read(i, true);
                            self.ask_chain(RpcMethod::GetAccountInfo { pubkey: n.account });
                        }
                    }
                }
            }
        }
    }

    /// The slot clock the read timeouts run on: the last boundary (a reply's context slot may lag
    /// or lead it, and the slot of a landed status is in the past).
    fn clock_slot(&self) -> u64 {
        self.last_boundary_slot.max(self.book.last_slot)
    }

    /// One read leaves for intent `ix`: in flight from the CURRENT slot — `read_asked_slot` used
    /// to take a landed status's slot, or 0 after an empty poll, so the timeout fired at the next
    /// boundary — and whether it is the intent's own nonce read (review F3: only that read's reply
    /// steps the intent).
    fn mark_read(&mut self, ix: usize, nonce_read: bool) {
        let now = self.clock_slot();
        let s = &mut self.live.sent[ix];
        s.read_in_flight = true;
        s.read_asked_slot = now;
        match &mut s.kind {
            SentKind::Buy(b) => {
                if let Some(c) = b.close.as_mut() {
                    c.nonce_read = nonce_read;
                }
            }
            SentKind::Reclaim(r) => r.nonce_read = nonce_read,
            _ => {}
        }
    }

    fn clear_nonce_read(&mut self, ix: usize) {
        match &mut self.live.sent[ix].kind {
            SentKind::Buy(b) => {
                if let Some(c) = b.close.as_mut() {
                    c.nonce_read = false;
                }
            }
            SentKind::Reclaim(r) => r.nonce_read = false,
            _ => {}
        }
    }

    fn set_poll_due(&mut self, ix: usize, due: bool) {
        if let SentKind::Buy(b) = &mut self.live.sent[ix].kind {
            if let Some(c) = b.close.as_mut() {
                c.poll_due = due;
            }
        }
    }

    /// Review F1 (2026-10-03): a landed BUY's fill, asked again — from the boundary, one ask a
    /// slot; after `FILL_FETCH_MAX` failed or empty fetches the seeded account decides
    /// (`on_seeded`: its balance books the position).
    fn refetch_fill(&mut self, ix: usize, slot: u64) {
        let failures = match &self.live.sent[ix].kind {
            SentKind::Buy(b) => b.close.map(|c| c.fetch_failures).unwrap_or(0),
            _ => return,
        };
        if failures >= FILL_FETCH_MAX {
            self.run_close_step(ix, CloseStep::ReadSeeded, slot);
            return;
        }
        let Some(sig) = self.live.sent[ix].landed_sig.clone() else { return };
        self.counters.live.tx_fetches += 1;
        self.mark_read(ix, false);
        self.ask_chain(RpcMethod::GetTransaction { signature: sig });
    }

    /// A landed BUY's fill fetch failed (an error reply, a `null` or unreadable one, a timeout).
    fn note_fill_fetch_failed(&mut self, ix: usize) {
        self.counters.live.fill_fetch_failures += 1;
        let now = self.clock_slot();
        if let SentKind::Buy(b) = &mut self.live.sent[ix].kind {
            b.close.get_or_insert_with(|| CloseOut::new(now)).fetch_failures += 1;
        }
    }

    fn run_close_step(&mut self, ix: usize, step: CloseStep, slot: u64) {
        match step {
            CloseStep::ReadNonce => {
                if let Some(n) = self.live.sent[ix].nonce {
                    self.mark_read(ix, true);
                    self.ask_chain(RpcMethod::GetAccountInfo { pubkey: n.account });
                }
            }
            CloseStep::SendReclaim => self.send_reclaim(ix, slot),
            CloseStep::ResendReclaim => {
                // the RECLAIM lives as its own SentIntent; its own deadline re-sends it (after a
                // look at the nonce, review F4)
            }
            CloseStep::PollStatuses => {
                self.counters.live.status_polls += 1;
                let sigs = self.live.sent[ix].sigs.clone();
                self.set_poll_due(ix, false);
                self.mark_read(ix, false);
                self.ask_chain(RpcMethod::GetSignatureStatuses { signatures: sigs });
            }
            // review F1 (2026-10-03): zero statuses while the nonce moved — polled again at the NEXT
            // boundary, one ask a slot.  Asked again inside its own reply, the `reclaim_wait_slots`
            // polls meant to span that many slots ran out within one RPC round trip each.
            CloseStep::PollStatusesAgain => self.set_poll_due(ix, true),
            CloseStep::ReadSeeded => {
                if let SentKind::Buy(b) = &self.live.sent[ix].kind {
                    let seeded = b.seeded;
                    self.mark_read(ix, false);
                    self.ask_chain(RpcMethod::GetAccountInfo { pubkey: seeded });
                }
            }
            CloseStep::Opened { slot: landed } => {
                // a status said landed: the fill is read from the transaction
                if let SentKind::Buy(b) = &mut self.live.sent[ix].kind {
                    if let Some(c) = b.close.as_mut() {
                        c.landed_slot = landed;
                    }
                }
                if let Some(sig) = self.live.sent[ix].landed_sig.clone() {
                    self.counters.live.tx_fetches += 1;
                    self.mark_read(ix, false);
                    self.ask_chain(RpcMethod::GetTransaction { signature: sig });
                }
            }
            CloseStep::Dead { why } => {
                let sent = self.live.sent.remove(ix);
                self.counters.live.buys_dead_by_status += 1;
                self.drop_reclaims_of(sent.intent_id);
                if let Some(n) = sent.nonce {
                    self.nonce_back(&n);
                }
                self.mark_intent(sent.intent_id, IntentPhase::Dead { why: why.to_string() });
            }
            CloseStep::Alarm { level, what } => {
                let _ = self.metrics.push(MetricsEvent::Alarm { level, code: "close_out".into(), text: format!("intent {}: {what}", self.live.sent[ix].intent_id), position: None });
            }
            CloseStep::Wait => {}
        }
    }

    fn close_out_step(&mut self, ix: usize, now: NonceNow, slot: u64) {
        let step = match &mut self.live.sent[ix].kind {
            SentKind::Buy(b) => {
                let c = b.close.get_or_insert_with(|| CloseOut::new(slot));
                c.on_nonce(now)
            }
            _ => CloseStep::Wait,
        };
        self.run_close_step(ix, step, slot);
    }

    /// §5.1b step 3: one `AdvanceNonceAccount` signed against the intent's own `N`, through the
    /// service lane (tipless, SPEC §6.1).  The RECLAIM becomes its own `SentIntent` whose landing
    /// (the `nonces` filter carries its signature) is the BUY's death.
    fn send_reclaim(&mut self, ix: usize, slot: u64) {
        let Some(n) = self.live.sent[ix].nonce else { return };
        let buy_intent_id = self.live.sent[ix].intent_id;
        let provisional = match &self.live.sent[ix].kind {
            SentKind::Buy(b) => b.keys.provisional,
            _ => false,
        };
        let alloc = match self.landing.allocate_reclaim(n) {
            Ok(a) => a,
            Err(e) => {
                self.note_refusal(&format!("allocate_reclaim:{e:?}"));
                return;
            }
        };
        let sig = Signing { hot: &self.hot, executor: self.cfg.executor, intent_id: alloc.id, provisional, shadow: false };
        let built = match build_reclaim(&sig, &Lifetime::Nonce(n)) {
            Ok(b) => b,
            Err(e) => {
                self.landing.abort(&alloc);
                self.note_refusal(&format!("build_reclaim:{e:?}"));
                return;
            }
        };
        let mint = match &self.live.sent[ix].kind {
            SentKind::Buy(b) => b.mint,
            _ => Pubkey::default(),
        };
        let mut intent = self.landing.intent(&alloc, Template::Reclaim, mint, slot, &built);
        if self.landing.commit(&alloc).is_err() {
            self.note_refusal("seed_reuse");
            return;
        }
        self.book.use_seed(alloc.seed);
        self.book.next_intent_id = self.landing.next_intent_id;
        let target = RelayTarget { relay: self.cfg.service_relay.clone(), path: self.cfg.service_relay.clone(), region: String::new(), tip_account: Pubkey::default(), tip_lamports: 0, priority_fee_lamports: 0, placeholder: false, tipless: false };
        let copies = vec![(target, built.clone())];
        if let Err(e) = send_copies(&mut intent, &copies, self.active_sender(), SendStamps::at(self.cfg.live_clock.mono_ns()), false) {
            self.note_refusal(&format!("send_reclaim:{e:?}"));
            return;
        }
        self.counters.live.reclaims_sent += 1;
        self.counters.intents_built += 1;
        *self.counters.intents_by_template.entry("reclaim".into()).or_insert(0) += 1;
        let sigs: Vec<String> = intent.copies.iter().map(|c| bs58::encode(c.sig).into_string()).collect();
        let copy = intent.copies[0].clone();
        let index_map = Some(intent.record.map.clone());
        self.mark_intent(buy_intent_id, IntentPhase::Reclaiming { since_slot: slot });
        self.live.sent.push(SentIntent {
            intent_id: alloc.id,
            kind: SentKind::Reclaim(Box::new(SentReclaim { buy_intent_id, intent, copy, wire: built.wire.clone(), resends: 0, nonce_read: false })),
            sent_slot: slot,
            deadline_slot: slot + self.cfg.reclaim_wait_slots,
            nonce: Some(n),
            sigs,
            read_in_flight: false,
            read_asked_slot: 0,
            landed_sig: None,
            failed_copies: 0,
            failed_errors: Vec::new(),
            index_map,
        });
    }

    fn resend_reclaim(&mut self, mut sent: SentIntent, slot: u64) {
        if let SentKind::Reclaim(r) = &mut sent.kind {
            // bounded: a RECLAIM that cannot change the nonce in RECLAIM_RESEND_MAX tries (the lane
            // is down, or the nonce is not what we think) is left for the operator with an alarm,
            // not re-sent forever — the BUY it covers stays neither dead nor opened (§5.1b)
            // bounded cadence, not a dead end: after RECLAIM_RESEND_MAX tries the alarm sounds once
            // and the same bytes go out at a tenth of the pace — the nonce is never abandoned
            // in flight (the audit: four stuck reclaims would have emptied the pool for good)
            let slow = r.resends >= RECLAIM_RESEND_MAX;
            if r.resends == RECLAIM_RESEND_MAX {
                let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "reclaim_stuck".into(), text: format!("intent {}: RECLAIM re-sent {} times, nonce unchanged — slowing to one send per {} slots", r.buy_intent_id, r.resends, self.cfg.reclaim_wait_slots * 10), position: None });
                self.counters.live.reclaims_stuck += 1;
            }
            r.resends += 1;
            let outcome = self.active_sender().send(&r.intent, &r.copy, &r.wire);
            let _ = outcome;
            self.counters.live.reclaims_resent += 1;
            sent.sent_slot = slot;
            sent.deadline_slot = slot + self.cfg.reclaim_wait_slots * if slow { 10 } else { 1 };
            self.live.sent.push(sent);
            return;
        }
        sent.sent_slot = slot;
        sent.deadline_slot = slot + self.cfg.reclaim_wait_slots;
        self.live.sent.push(sent);
    }

    /// Review F4 (2026-10-03): the RECLAIM's look before a re-send found the nonce MOVED off its
    /// `N` — the RECLAIM itself or a late copy of its BUY consumed it, and the stream did not say
    /// which.  Nothing is re-sent (it can never land now); the RECLAIM is over and the BUY's
    /// statuses decide (§5.1b step 5): a copy that landed opens it, a copy that failed is its
    /// death, no status is the RECLAIM's landing and the seeded account confirms it.  A RECLAIM
    /// whose BUY is gone frees its nonce.
    fn reclaim_overtaken(&mut self, sent: SentIntent, slot: u64) {
        self.counters.live.reclaims_overtaken += 1;
        let SentKind::Reclaim(r) = &sent.kind else { return };
        match self.live.sent.iter().position(|s| s.intent_id == r.buy_intent_id) {
            Some(b) => self.close_out_step(b, NonceNow::ChangedUnknown, slot),
            None => {
                if let Some(n) = sent.nonce {
                    self.nonce_back(&n);
                }
            }
        }
    }

    /// Review F4 (2026-10-03): a BUY resolved by ANY path — its copy's frame, a failed copy, the
    /// statuses, the seeded account — ends the RECLAIM that covered it.  Once the nonce moved the
    /// RECLAIM's bytes can never land, and left listed it was re-sent for ever and kept the nonce
    /// `Reclaiming` for the run: the read that learnt the advance took it as the holder of the old
    /// value, so the slot was never freed.  The nonce goes back through `nonce_back`.
    fn drop_reclaims_of(&mut self, buy_intent_id: u64) {
        self.live.sent.retain(|s| !matches!(&s.kind, SentKind::Reclaim(r) if r.buy_intent_id == buy_intent_id));
    }

    /// A RECLAIM's landing (or its status): the BUY it covered was never included → dead; the
    /// nonce returns to the pool.
    fn settle_reclaim(&mut self, ix: usize, slot: u64, landed: bool) {
        let sent = self.live.sent.remove(ix);
        let SentKind::Reclaim(r) = sent.kind else { return };
        let buy_intent_id = r.buy_intent_id;
        if landed {
            self.counters.live.buys_reclaimed += 1;
            if let Some(b) = self.live.sent.iter().position(|s| s.intent_id == buy_intent_id) {
                self.live.sent.remove(b);
            }
            self.mark_intent(buy_intent_id, IntentPhase::Dead { why: "reclaimed".into() });
            self.mark_intent(sent.intent_id, IntentPhase::Opened { slot });
            if let Some(n) = sent.nonce {
                self.nonce_back(&n);
            }
        }
    }

    /// After a verdict on the intent that held `lease`: the slot goes back to `Free` with the
    /// value the chain reported, if the pool has already seen it move past the leased `N`;
    /// otherwise the account is read and the slot stays in flight until the `nonces` filter or
    /// the read delivers the new value (`on_nonce_account`'s no-holder branch frees it).  Never
    /// freed on the leased value itself: a copy signed against a spent `N` is dropped at
    /// validation, and a RECLAIM against it would prove nothing.
    fn nonce_back(&mut self, lease: &NonceLease) {
        match self.landing.nonces.slot_of(&lease.account).map(|s| s.value) {
            Some(v) if v != lease.value => {
                self.landing.nonces.advance(&lease.account, Some(v));
                self.counters.nonces_advanced += 1;
            }
            Some(_) => self.ask_chain(RpcMethod::GetAccountInfo { pubkey: lease.account }),
            None => {}
        }
    }

    fn mark_intent(&mut self, id: u64, phase: IntentPhase) {
        if let Some(b) = self.book.intents.iter_mut().find(|b| b.id == id) {
            b.phase = phase;
        }
        self.queue_book_write();
    }

    /// The real fill opens the position: entry = the fill's slot / index / tokens, the
    /// observation base = the reserves our own trade LEFT (`SlotObsBuilder` ignores trades at or
    /// before its base index, so our own event, which follows this call, is not double-counted).
    /// `source` names a fill that is not the transaction's own TradeEvent (review F1:
    /// `seeded_balance`); the row carries it.
    fn open_live(&mut self, intent_id: u64, buy: &SentBuy, fill: &Fill, sig: &str, source: Option<&str>, framed: bool) {
        let Some(id) = self.book.live_open(intent_id, buy, fill) else {
            self.counters.live.fills_unreadable += 1;
            return;
        };
        self.open_paper_on_own_fill(id, buy, fill, framed);
        self.counters.positions_opened += 1;
        self.mark_intent(intent_id, IntentPhase::Opened { slot: fill.slot });
        let _ = self.metrics.push(MetricsEvent::Position { id, mint: buy.mint.to_string(), state: "opened".into(), slot: fill.slot, tokens: fill.token_amount, sol_in: buy.size_lamports, chunks_done: 0, paper: false });
        // what the landing cost beyond the trade: the delta minus the SOL that went into the curve, its fees and the rent
        let buy_cost = (-fill.hot_delta_lamports - fill.sol_amount as i64 - fill.fee as i64 - fill.creator_fee as i64 - crate::runtime::SEEDED_RENT_LAMPORTS as i64).max(0) as u64;
        self.counters.live.landed_cost_lamports += buy_cost;
        // the landing statistic's raw material (criterion §4): every buyer of this mint in OUR
        // block with a lower index than ours, by index and wallet — the report excludes the
        // trigger wallet and its side-wallet group from the list snapshot; `k` here counts
        // everyone but the trigger wallet (an upper bound on the report's k)
        // every buyer between the trigger and us: the trigger slot's later buyers plus, for a
        // fill in the next slot, the fill slot's earlier ones (the first probes showed a 25%
        // shortfall with "nobody ahead" in our own slot — the buyers were in the trigger's slot)
        let ahead = self.cache.buyers_between(&buy.mint, buy.trigger_slot, buy.lead_txi, fill.slot, fill.txi);
        let k_upper = ahead.iter().filter(|(_, _, u)| *u != buy.lead && *u != self.hot.pubkey()).count();
        let buyers_ahead: Vec<serde_json::Value> = ahead.iter().map(|(s, i, u)| serde_json::json!([s, i, u.to_string()])).collect();
        let mut landed = serde_json::json!({
            "event": "buy_landed", "intent_id": intent_id, "position_id": id, "sig": sig, "mint": buy.mint.to_string(),
            "lane": format!("{:?}", buy.lane), "lead": buy.lead.to_string(), "lead_txi": buy.lead_txi,
            "trigger_slot": buy.trigger_slot, "fill_slot": fill.slot, "fill_txi": fill.txi, "slots_behind": fill.slot.saturating_sub(buy.trigger_slot),
            "k_upper": k_upper, "buyers_ahead": buyers_ahead,
            "size_lamports": buy.size_lamports, "sol_amount": fill.sol_amount, "token_amount": fill.token_amount, "t_quote": buy.t_quote,
            "shortfall_bps": if buy.t_quote > 0 { 10_000i64 - (fill.token_amount as i128 * 10_000 / buy.t_quote as i128) as i64 } else { 0 },
            // against the position-1 quote (no side volume): the report's shortfall of record
            "shortfall_p1_bps": if buy.t_quote_p1 > 0 { 10_000i64 - (fill.token_amount as i128 * 10_000 / buy.t_quote_p1 as i128) as i64 } else { 0 },
            "side_sol_lamports": buy.side_sol_lamports,
            "fee": fill.fee, "creator_fee": fill.creator_fee, "hot_delta_lamports": fill.hot_delta_lamports,
        });
        // step 3E: only when the per-lead guard projected strangers, so a `tight` run's line
        // is unchanged
        if buy.strangers_sol_lamports > 0 {
            landed["strangers_sol_lamports"] = serde_json::json!(buy.strangers_sol_lamports);
        }
        // review batch 8 (2026-10-04; `22_edge_only_selection`): the study counts a fill right
        // behind the lead's own side wallets as position 1, and `k_upper` cannot tell a side
        // wallet from a stranger.  When the list named the lead's side wallets AT THE TIME OF THE
        // BUY (carried on the sent intent; an empty set is a statement too), `side_ahead` = how
        // many of the buys ahead were theirs and `k_strangers` = `k_upper` without them.  A list
        // without the identities writes neither; `k_upper` is what it always was.  Then the
        // lead's third and the scorer's arrival score from that same moment, each when carried
        if let Some(side) = buy.side_wallets.as_ref() {
            let side_ahead = ahead.iter().filter(|(_, _, u)| *u != buy.lead && *u != self.hot.pubkey() && side.contains(u)).count();
            landed["k_strangers"] = serde_json::json!(k_upper - side_ahead);
            landed["side_ahead"] = serde_json::json!(side_ahead);
        }
        if let Some(t) = buy.contention {
            landed["contention_tercile"] = serde_json::json!(t.as_str());
        }
        if let Some(ev) = buy.ev_arrival {
            landed["ev_arrival"] = serde_json::json!(ev);
        }
        if let Some(source) = source {
            landed["fill_source"] = serde_json::json!(source);
        }
        self.write_live_line(landed);
    }

    /// Review batch 9 (2026-10-04): the paper arms on OUR OWN fill.  The arm set was valued only
    /// on the study's fill of every acted trigger (right behind the lead, 1 and 3 SOL) — never
    /// on what the bot bought.  A live position booked from its own frame also opens the arm set
    /// on that fill (its real size, entry and the reserves it left), written as `paper_live_fill`
    /// rows with the position's id, so each arm can be set beside what the live exit realised on
    /// the same position (`scripts/analysis/arms_report.py`).  It costs this thread one bounded,
    /// non-blocking push; the arms run on the paper thread and send nothing.  A fill booked
    /// WITHOUT its frame (fetched, or from the seeded balance) opens none: the trades between
    /// the landing and the booking were never shown to a new window.
    fn open_paper_on_own_fill(&mut self, position_id: u64, buy: &SentBuy, fill: &Fill, framed: bool) {
        if !self.cfg.paper.arm_switches().any() {
            return;
        }
        if !framed || fill.vs == 0 || fill.vt == 0 {
            self.counters.paper_live_fills_unframed += 1;
            return;
        }
        let class = self.engine.classes.get(buy.class_ix).map(|c| c.class.clone()).unwrap_or_default();
        self.paper.open_live_fill(crate::paper::OwnFillIn {
            position_id,
            key: crate::detector::TriggerKey { lane: buy.lane, mint: buy.mint, slot: buy.trigger_slot, lead: buy.lead, lead_txi: buy.lead_txi },
            creator: buy.creator,
            launcher: buy.launcher,
            engine_class: Some(class.clone()),
            class,
            class_ix: buy.class_ix,
            hot: self.hot.pubkey(),
            fill_slot: fill.slot,
            fill_txi: fill.txi,
            size_lamports: buy.size_lamports,
            sol_amount: fill.sol_amount,
            token_amount: fill.token_amount,
            vs: fill.vs,
            vt: fill.vt,
            spec: buy.exit.clone(),
        });
        self.counters.paper_live_fills += 1;
    }

    /// Review F1 (2026-10-03): a landed BUY whose fill the chain never handed over — the own-tx
    /// frame lost, `getTransaction` failing or `null` past `FILL_FETCH_MAX`, or no status naming
    /// the copy at all — is booked from what the chain HOLDS: the seeded account's balance.  The
    /// tokens are real and the exit must sell them; left in flight, the intent was never booked,
    /// never sold, invisible to the orphan sweep, and held an open-position slot for the run.
    /// What the balance cannot say — the SOL the curve took, the fees, the block index — stays
    /// unknown: the row says `fill_source: seeded_balance`, the landing statistic excludes it
    /// (`fill_index_unknown`), the reserves are the cache's (a curve read's when not cached).
    fn open_from_seeded(&mut self, ix: usize, tokens: u64, slot: u64) {
        let sent = self.live.sent.remove(ix);
        let SentKind::Buy(buy) = &sent.kind else { return };
        self.counters.live.buys_landed += 1;
        self.counters.live.fills_from_seeded += 1;
        self.counters.live.fills_index_unknown += 1;
        self.drop_reclaims_of(sent.intent_id);
        if let Some(n) = sent.nonce {
            self.nonce_back(&n);
        }
        // review batch 8b: what the landing cost is unknown here; the size it took is certain and
        // comes off the running balance (the re-read then says the rest)
        self.debit_unframed_buy(buy.debited, -(buy.size_lamports as i64));
        let entry_slot = buy.close.map(|c| c.landed_slot).filter(|s| *s > 0).unwrap_or(slot);
        let (vs, vt) = self.cache.get(&buy.mint).map(|c| (c.vs, c.vt)).unwrap_or((0, 0));
        let sig = sent.landed_sig.clone().unwrap_or_default();
        self.write_live_line(serde_json::json!({ "event": "fill_index_unknown", "sig": sig, "intent_id": sent.intent_id, "fill_source": "seeded_balance" }));
        let fill = Fill { slot: entry_slot, txi: 0, is_buy: true, sol_amount: 0, token_amount: tokens, fee: 0, creator_fee: 0, cashback: 0, vs, vt, hot_delta_lamports: 0 };
        self.open_live(sent.intent_id, buy, &fill, &sig, Some("seeded_balance"), false);
        if vt == 0 {
            self.rearm_reads.push((buy.mint, buy.token_program));
        }
    }

    /// A landed sale: the position closes (`keep == 0`, the only form the engine uses) with what
    /// the curve paid net of fees; the P&L line is the hot key's own delta over both legs.
    fn close_live(&mut self, position_id: u64, fill: &Fill, tokens: u64, reason: &str) {
        let net = fill.sell_net();
        let Some(p) = self.book.position_mut(position_id) else { return };
        if matches!(p.state, PosState::Closed { .. }) {
            // a second sell of the same position cannot sell twice on chain (the tokens are
            // gone); a late verdict for an earlier copy is noted, not booked
            self.counters.live.sells_late_verdict += 1;
            return;
        }
        let sol_in = p.sol_in;
        let mint = p.mint;
        p.state = PosState::Closed { slot: fill.slot, sol_out: net };
        p.out_gross_lam = p.out_gross_lam.saturating_add(fill.sol_amount);
        p.tokens = p.tokens.saturating_sub(fill.token_amount);
        self.book.closed += 1;
        self.counters.positions_closed += 1;
        *self.counters.sales_by_reason.entry(reason.to_string()).or_insert(0) += 1;
        self.book.obs.remove(&position_id);
        self.book.eval.remove(&position_id);
        let pnl = (net as f64 - sol_in as f64) / 1e9;
        self.counters.pnl_live_sol += pnl;
        let now = self.cfg.live_clock.stamp().0;
        self.pnl_hist.push_back((now, pnl));
        // what the sale cost beyond the trade itself: net + the seeded rent came back, the rest left
        let sell_cost = (net as i64 + crate::runtime::SEEDED_RENT_LAMPORTS as i64 - fill.hot_delta_lamports).max(0) as u64;
        self.counters.live.landed_cost_lamports += sell_cost;
        let _ = self.metrics.push(MetricsEvent::Position { id: position_id, mint: mint.to_string(), state: "closed".into(), slot: fill.slot, tokens, sol_in: net, chunks_done: 1, paper: false });
        self.write_live_line(serde_json::json!({
            "event": "sell_landed", "position_id": position_id, "mint": mint.to_string(), "fill_slot": fill.slot, "fill_txi": fill.txi,
            "tokens": tokens, "token_amount": fill.token_amount, "sol_amount": fill.sol_amount, "net": net, "sol_in": sol_in,
            "pnl_sol": pnl, "hot_delta_lamports": fill.hot_delta_lamports, "reason": reason,
        }));
        self.queue_book_write();
    }

    /// Replies to the reads this module asked (kind-5 records, live or replayed).
    pub fn on_live_rpc_reply(&mut self, method: &str, params: &serde_json::Value, response: &serde_json::Value) {
        if self.cfg.shadow {
            return;
        }
        if let Some(n) = self.live.reads_pending.get_mut(method) {
            *n = n.saturating_sub(1);
        }
        let result = response.get("result").unwrap_or(response);
        // a reply with no object in it (a body that was not JSON, recorded as text) is as failed
        // as an `error` one: it is not an empty answer
        if !response.is_object() || (response.get("error").is_some() && response.get("result").is_none()) {
            // the reader recorded a transport / RPC failure: nothing to read; every intent
            // waiting on this method is re-armed by the boundary's timeout — except where the
            // asker is known and waiting costs: a landed BUY's fill (review F1), asked again at
            // the next boundary, and a bonding-curve read (review F6), likewise
            self.counters.live.reads_failed += 1;
            let asked = params.get(0).and_then(|p| p.as_str()).unwrap_or("");
            match method {
                "getTransaction" => {
                    if let Some(ix) = self.live.sent.iter().position(|s| s.landed_sig.as_deref() == Some(asked)) {
                        self.live.sent[ix].read_in_flight = false;
                        if matches!(self.live.sent[ix].kind, SentKind::Buy(_)) {
                            self.note_fill_fetch_failed(ix);
                        }
                    }
                }
                "getAccountInfo" => {
                    if let Some(r) = asked.parse::<Pubkey>().ok().and_then(|pda| self.live.curve_reads.get_mut(&pda)) {
                        r.in_flight = false;
                    }
                }
                _ => {}
            }
            return;
        }
        match method {
            "getLatestBlockhash" => {
                let slot = result.get("context").and_then(|c| c.get("slot")).and_then(|s| s.as_u64()).unwrap_or(0);
                let hash = result.get("value").and_then(|v| v.get("blockhash")).and_then(|h| h.as_str()).and_then(|h| bs58::decode(h).into_vec().ok()).and_then(|v| <[u8; 32]>::try_from(v).ok());
                if let Some(h) = hash {
                    self.on_blockhash(slot, h);
                }
            }
            "getAccountInfo" => {
                let who = params.get(0).and_then(|p| p.as_str()).and_then(|s| s.parse::<Pubkey>().ok());
                let Some(who) = who else { return };
                let slot = result.get("context").and_then(|c| c.get("slot")).and_then(|s| s.as_u64()).unwrap_or(0);
                let value = result.get("value");
                let data = value.and_then(|v| v.get("data")).and_then(|d| d.get(0)).and_then(|d| d.as_str()).and_then(|d| {
                    use base64::Engine as _;
                    base64::engine::general_purpose::STANDARD.decode(d).ok()
                });
                // a nonce we hold?
                if self.landing.nonces.slot_of(&who).is_some() {
                    let Some(d) = data.as_deref() else { return };
                    let Some(value) = crate::landing::nonce_value_from_account(d) else {
                        let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "nonce_state".into(), text: format!("{who}: not an initialised nonce ({} bytes)", d.len()), position: None });
                        return;
                    };
                    self.nonce_seen(who, value, slot, None, NonceSeen::Read);
                    // review F3 / F8 (2026-10-03): the reply steps the ONE intent that asked it — a
                    // BUY's close-out read, or a RECLAIM's look before a re-send — once, on the
                    // pool's NEWEST value.  It used to step whichever BUY held the account now (a
                    // read `nonce_back` asked for a resolved intent RECLAIMed a fresh BUY inside its
                    // deadline), and to decide on the read's own value (a node behind the stream
                    // said "unchanged" against a spent N).  "Unchanged" means the account still
                    // holds the value the copies were signed against (the intent's own N) — not
                    // "the pool's value did not move" (the audit's finding: that read RECLAIM
                    // against a spent N)
                    let Some(ix) = self.live.sent.iter().position(|s| s.nonce.map(|n| n.account == who).unwrap_or(false) && s.asked_nonce_read()) else { return };
                    self.live.sent[ix].read_in_flight = false;
                    self.clear_nonce_read(ix);
                    let now = self.landing.nonces.slot_of(&who).map(|s| s.value);
                    let unchanged = now.is_some() && now == self.live.sent[ix].nonce.map(|n| n.value);
                    if matches!(self.live.sent[ix].kind, SentKind::Reclaim(_)) {
                        let sent = self.live.sent.remove(ix);
                        if unchanged {
                            self.resend_reclaim(sent, slot);
                        } else {
                            self.reclaim_overtaken(sent, slot);
                        }
                    } else {
                        self.close_out_step(ix, if unchanged { NonceNow::Unchanged } else { NonceNow::ChangedUnknown }, slot);
                    }
                    return;
                }
                // a bonding curve the runtime waits on (review F6, `recovery.rs`), or the curve of
                // a position we hold (a creator re-read): the cache learns the coin so the sell can
                // be priced
                let held = self.book.positions.iter().find(|p| !p.paper && crate::wire::bonding_curve(&p.mint) == who).map(|p| (p.mint, p.token_program));
                if held.is_some() || self.live.curve_reads.contains_key(&who) {
                    let absent = value.map(|v| v.is_null()).unwrap_or(false);
                    self.on_curve_read(who, held, absent, data.as_deref(), slot);
                    return;
                }
                // a seeded account (§5.1b's last resort): present with tokens → opened
                if let Some(ix) = self.live.sent.iter().position(|s| matches!(&s.kind, SentKind::Buy(b) if b.seeded == who)) {
                    self.live.sent[ix].read_in_flight = false;
                    let balance = data.as_deref().filter(|d| d.len() >= 72).map(|d| u64::from_le_bytes(d[64..72].try_into().unwrap_or([0; 8])));
                    let step = match &mut self.live.sent[ix].kind {
                        SentKind::Buy(b) => b.close.get_or_insert_with(|| CloseOut::new(slot)).on_seeded(balance, slot),
                        _ => CloseStep::Wait,
                    };
                    match step {
                        // review F1 (2026-10-03): the account holds the BUY's tokens — booked from
                        // that balance, the chain's own number, at once.  Polling the statuses
                        // again bounced between the two reads at the RPC's pace, for ever when no
                        // status ever named the copy
                        CloseStep::Opened { .. } => self.open_from_seeded(ix, balance.unwrap_or(0), slot),
                        CloseStep::Dead { why } => {
                            let id = self.live.sent[ix].intent_id;
                            if balance == Some(0) {
                                self.counters.live.seeded_empty += 1;
                                let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "close_out".into(), text: format!("intent {id}: its seeded account {who} exists with 0 tokens — the BUY landed and its tokens are gone; the close-out ends (audit the account)"), position: None });
                            } else if let Some(sig) = self.live.sent[ix].landed_sig.clone() {
                                let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "close_out".into(), text: format!("intent {id}: {sig} landed by its status, yet neither its fill nor its seeded account reads back — closed; the orphan sweep books any tokens"), position: None });
                            }
                            self.run_close_step(ix, CloseStep::Dead { why }, slot);
                        }
                        other => self.run_close_step(ix, other, slot),
                    }
                }
            }
            "getSignatureStatuses" => {
                let asked: Vec<String> = params.get(0).and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
                let values = result.get("value").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let Some(ix) = self.live.sent.iter().position(|s| s.sigs.iter().any(|x| asked.contains(x))) else { return };
                self.live.sent[ix].read_in_flight = false;
                let mut statuses = Vec::new();
                let mut landed: Option<(String, u64)> = None;
                // (signature, `meta.err` text — the index with the code, review D3 —, slot)
                let mut failed_errors: Vec<(String, String, u64)> = Vec::new();
                for (sig, v) in asked.iter().zip(values.iter()) {
                    if v.is_null() {
                        continue;
                    }
                    let slot = v.get("slot").and_then(|s| s.as_u64()).unwrap_or(0);
                    if v.get("err").map(|e| !e.is_null()).unwrap_or(false) {
                        statuses.push(CopyStatus::Failed);
                        failed_errors.push((sig.clone(), v["err"].to_string(), slot));
                    } else {
                        statuses.push(CopyStatus::Landed { slot });
                        landed = Some((sig.clone(), slot));
                    }
                }
                let is_buy = matches!(self.live.sent[ix].kind, SentKind::Buy(_));
                if !is_buy && landed.is_none() && matches!(self.live.sent[ix].kind, SentKind::Sell { .. }) {
                    // every copy a relay took has a FAILED status → the code-aware verdict, not a
                    // re-arm (2026-09-22: all-failed was read as "no status yet" and re-sent)
                    let live = self.live_copies(ix);
                    if !failed_errors.is_empty() && failed_errors.len() >= live {
                        let mut sent = self.live.sent.remove(ix);
                        let slot = failed_errors.iter().map(|(_, _, s)| *s).max().unwrap_or(self.book.last_slot);
                        for (_, err, s) in &failed_errors {
                            if !sent.failed_errors.contains(err) || sent.failed_errors.len() < failed_errors.len() {
                                sent.failed_errors.push(err.clone());
                            }
                            self.counters.live.sells_failed += 1;
                            self.write_live_line(serde_json::json!({ "event": "copy_failed", "kind": "sell", "intent_id": sent.intent_id, "slot": s, "code": error_code(err), "via": "poll" }));
                        }
                        self.sell_failed_verdict(sent, slot);
                        return;
                    }
                }
                if is_buy {
                    if let Some((sig, _)) = &landed {
                        self.live.sent[ix].landed_sig = Some(sig.clone());
                    }
                    let wait = self.cfg.reclaim_wait_slots;
                    let slot = landed.map(|(_, s)| s).unwrap_or(0);
                    let step = match &mut self.live.sent[ix].kind {
                        SentKind::Buy(b) => b.close.get_or_insert_with(|| CloseOut::new(slot)).on_statuses(&statuses, wait),
                        _ => CloseStep::Wait,
                    };
                    // review D2 (2026-10-03): a BUY the poll finds failed (its own frame was lost)
                    // gets the verdict its frame would have had — a guard template bug stops the
                    // lane on this path too.  One nonce, one landing: at most one failed copy
                    let verdict = match (&step, failed_errors.first()) {
                        (CloseStep::Dead { .. }, Some((_, err, s))) => Some((self.live.sent[ix].intent_id, self.live.sent[ix].index_map.clone(), err.clone(), *s)),
                        _ => None,
                    };
                    self.run_close_step(ix, step, slot);
                    if let Some((id, map, err, s)) = verdict {
                        self.buy_failed_verdict(id, map.as_ref(), s, &err);
                    }
                } else {
                    // a SELL / SWEEP / RECLAIM: landed → fetch the fill (sell) or settle; failed
                    // or nothing → re-send on a fresh blockhash
                    match landed {
                        Some((sig, slot)) => match self.live.sent[ix].kind {
                            SentKind::Sell { .. } => {
                                self.counters.live.tx_fetches += 1;
                                self.live.sent[ix].landed_sig = Some(sig.clone());
                                self.mark_read(ix, false);
                                self.ask_chain(RpcMethod::GetTransaction { signature: sig });
                            }
                            SentKind::Reclaim(_) => self.settle_reclaim(ix, slot, true),
                            SentKind::Sweep { .. } => {
                                self.counters.live.sweeps_landed += 1;
                                self.live.sent.remove(ix);
                            }
                            SentKind::Buy(_) => {}
                        },
                        None => {
                            // no status yet: the old copies STAY on the list (a late landing must
                            // still match — `close_live` ignores a second close), the position is
                            // re-armed for a fresh send, and this intent is polled again later
                            let slot = self.book.last_slot;
                            self.live.sent[ix].deadline_slot = slot + self.cfg.sell_verdict_slots;
                            match self.live.sent[ix].kind {
                                SentKind::Sell { position_id, .. } => {
                                    self.counters.live.sells_resent += 1;
                                    if let Some(p) = self.book.position_mut(position_id) {
                                        if matches!(p.state, PosState::Selling | PosState::SellingAmm) {
                                            p.state = PosState::Open;
                                        }
                                    }
                                }
                                SentKind::Reclaim(_) => {
                                    let sent = self.live.sent.remove(ix);
                                    self.resend_reclaim(sent, slot);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            "getTransaction" => {
                let sig = params.get(0).and_then(|p| p.as_str()).unwrap_or("").to_string();
                let Some(ix) = self.live.sent.iter().position(|s| s.landed_sig.as_deref() == Some(sig.as_str())) else { return };
                self.live.sent[ix].read_in_flight = false;
                let hot = self.hot.pubkey();
                match fill_from_get_transaction(&hot, result) {
                    Some((fill, err)) => match err {
                        Some(err) => self.on_own_failed(ix, fill.slot, &err, &error_code(&err), fill.hot_delta_lamports),
                        None => {
                            // no block index on this path: the fill is booked (the tokens are
                            // real) but its landing position is UNKNOWN — marked for the report
                            self.counters.live.fills_index_unknown += 1;
                            self.write_live_line(serde_json::json!({ "event": "fill_index_unknown", "sig": sig, "intent_id": self.live.sent[ix].intent_id }));
                            // review batch 8b: a BUY whose frame never arrived takes the fetch's
                            // own delta off the running balance before its size is added back
                            if let SentKind::Buy(b) = &self.live.sent[ix].kind {
                                let debited = b.debited;
                                self.debit_unframed_buy(debited, fill.hot_delta_lamports);
                            }
                            self.on_own_landed(ix, &sig, fill, false)
                        }
                    },
                    None => {
                        self.counters.live.fills_unreadable += 1;
                        let _ = self.metrics.push(MetricsEvent::Alarm { level: 3, code: "fill_unreadable".into(), text: format!("{sig}: getTransaction gave no readable fill"), position: None });
                        // review F1 (2026-10-03): a landed BUY's fill is asked again at the next
                        // boundary (`confirmed` lags the `processed` status that named the copy),
                        // and after `FILL_FETCH_MAX` its seeded account's balance books it
                        if matches!(self.live.sent[ix].kind, SentKind::Buy(_)) {
                            self.note_fill_fetch_failed(ix);
                        }
                    }
                }
            }
            "getTokenAccountsByOwner" => self.on_sweep_reply(params, result),
            _ => {}
        }
    }

    // ------------------------------------------------------------------ §5.1c the orphan sweep

    /// Live: the two reads go out; the replies come back through `on_sweep_reply`.
    pub fn live_orphan_sweep(&mut self) {
        if self.cfg.shadow {
            return;
        }
        let hot = self.hot.pubkey();
        for program in [crate::wire::TOKEN, crate::wire::TOKEN22] {
            self.ask_chain(RpcMethod::GetTokenAccountsByOwner { owner: hot, filter: TokenAccountFilter::Program(program) });
        }
        // the balance floor's periodic truth (1 credit per sweep interval): corrects the running
        // balance for anything the per-transaction deltas do not carry
        self.ask_chain(RpcMethod::GetBalance { pubkey: hot });
        // pump's Global (fee recipients) and FeeConfig (tiers) were read once at start-up; a
        // recipient rotation mid-run would fail every buy — re-read on the same cadence
        // (2 credits per interval; the shadow-era handler in `on_rpc_record` decodes them)
        self.ask_chain(RpcMethod::GetAccountInfo { pubkey: crate::wire::PUMP_GLOBAL });
        self.ask_chain(RpcMethod::GetAccountInfo { pubkey: crate::wire::PUMP_FEE_CONFIG });
    }

    fn on_sweep_reply(&mut self, params: &serde_json::Value, result: &serde_json::Value) {
        let program = params.get(1).and_then(|f| f.get("programId")).and_then(|p| p.as_str()).and_then(|p| p.parse::<Pubkey>().ok());
        let Some(program) = program else { return };
        let accounts = result.get("value").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for a in accounts {
            let pubkey = a.get("pubkey").and_then(|p| p.as_str()).and_then(|p| p.parse::<Pubkey>().ok());
            let info = a.get("account").and_then(|x| x.get("data")).and_then(|d| d.get("parsed")).and_then(|p| p.get("info"));
            let (Some(pubkey), Some(info)) = (pubkey, info) else { continue };
            let mint = info.get("mint").and_then(|m| m.as_str()).and_then(|m| m.parse::<Pubkey>().ok()).unwrap_or_default();
            let amount: u64 = info.get("tokenAmount").and_then(|t| t.get("amount")).and_then(|x| x.as_str()).and_then(|x| x.parse().ok()).unwrap_or(0);
            let known = self.book.positions.iter().any(|p| p.seeded == pubkey && !matches!(p.state, PosState::Closed { .. }));
            let in_flight = self.live.sent.iter().any(|s| match &s.kind {
                SentKind::Buy(b) => b.seeded == pubkey,
                SentKind::Sweep { account } => *account == pubkey,
                _ => false,
            });
            if known || in_flight {
                if let Some(p) = self.book.positions.iter().find(|p| p.seeded == pubkey) {
                    if p.tokens != amount && !matches!(p.state, PosState::Selling | PosState::SellingAmm) {
                        let _ = self.metrics.push(MetricsEvent::Alarm { level: 2, code: "balance_mismatch".into(), text: format!("position {}: book {} chain {amount}", p.id, p.tokens), position: Some(p.id) });
                    }
                    // review F6 (2026-10-03): a held live position whose coin the cache still does
                    // not hold (its curve read gave up, or the coin was evicted) is read again —
                    // once a sweep, the bounded retry
                    if !p.paper && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm) && self.cache.get(&p.mint).is_none() {
                        self.rearm_reads.push((p.mint, p.token_program));
                    }
                }
                continue;
            }
            // review F6: an account found untradable this run is recorded once, never re-booked
            if self.live.orphans_ignored.contains(&pubkey) {
                continue;
            }
            if amount > 0 {
                // an orphan with tokens (§5.1c), a position the book had lost — the ordinary way
                // here is a restart mid-intent.  Review F6 (2026-10-03): booked (the FALLBACK,
                // exited at once) only when it is ours or its mint shows a live pump curve: this
                // lists EVERY token account of the hot key, anyone can create one and send it
                // tokens, and one airdrop booked here held an open-position slot for ever
                self.classify_orphan(pubkey, mint, program, amount);
            } else {
                self.send_sweep(pubkey, program);
            }
        }
    }

    /// SWEEP = `CuLimit · CloseAccount · tip(0 → hot)` on the blockhash lane through the service
    /// relay: recovers the seeded account's rent (§5.1c).
    fn send_sweep(&mut self, account: Pubkey, token_program: Pubkey) {
        let Some(blockhash) = self.live_blockhash() else {
            self.counters.live.no_blockhash_refusals += 1;
            return;
        };
        let alloc = match self.landing.allocate(Template::Sweep) {
            Ok(a) => a,
            Err(e) => {
                self.note_refusal(&format!("allocate_sweep:{e:?}"));
                return;
            }
        };
        let hot = self.hot.pubkey();
        let sig = Signing { hot: &self.hot, executor: self.cfg.executor, intent_id: alloc.id, provisional: false, shadow: false };
        let built = match build_sweep(&sig, &Lifetime::Blockhash(blockhash), token_program, account, self.cfg.cu_limit_sweep, Tip { account: hot, lamports: 0 }) {
            Ok(b) => b,
            Err(e) => {
                self.landing.abort(&alloc);
                self.note_refusal(&format!("build_sweep:{e:?}"));
                return;
            }
        };
        let mut intent = self.landing.intent(&alloc, Template::Sweep, Pubkey::default(), self.book.last_slot, &built);
        if self.landing.commit(&alloc).is_err() {
            return;
        }
        self.book.use_seed(alloc.seed);
        self.book.next_intent_id = self.landing.next_intent_id;
        let target = RelayTarget { relay: self.cfg.service_relay.clone(), path: self.cfg.service_relay.clone(), region: String::new(), tip_account: hot, tip_lamports: 0, priority_fee_lamports: 0, placeholder: false, tipless: false };
        if let Err(e) = send_copies(&mut intent, &[(target, built)], self.active_sender(), SendStamps::at(self.cfg.live_clock.mono_ns()), false) {
            self.note_refusal(&format!("send_sweep:{e:?}"));
            return;
        }
        self.counters.live.sweeps_sent += 1;
        let sigs: Vec<String> = intent.copies.iter().map(|c| bs58::encode(c.sig).into_string()).collect();
        let slot = self.book.last_slot;
        self.live.sent.push(SentIntent {
            intent_id: alloc.id,
            kind: SentKind::Sweep { account },
            sent_slot: slot,
            deadline_slot: slot + self.cfg.sell_verdict_slots,
            nonce: None,
            sigs,
            read_in_flight: false,
            read_asked_slot: 0,
            landed_sig: None,
            failed_copies: 0,
            failed_errors: Vec::new(),
            index_map: Some(intent.record.map.clone()),
        });
    }

    /// One line per live event into `live_<stamp>.jsonl` (the evidence file of the landing test),
    /// written like the decision lines: serialised here, written by the writer thread (step 3D).
    pub(crate) fn write_live_line(&mut self, v: serde_json::Value) {
        if let Ok(s) = serde_json::to_string(&v) {
            self.writer.log(crate::writer::LogId::Live, s);
        }
    }
}

/// `"6003"` from `custom program error: 0x1773` / `{"InstructionError":[3,{"Custom":6003}]}`,
/// the instruction error's name otherwise, the whole string as a last resort (bounded).
pub fn error_code(err: &str) -> String {
    if let Some(i) = err.find("\"Custom\":") {
        let rest = &err[i + 9..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return digits;
        }
    }
    if let Some(i) = err.find("0x") {
        let hex: String = err[i + 2..].chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        if let Ok(v) = u64::from_str_radix(&hex, 16) {
            return v.to_string();
        }
    }
    for name in ["InsufficientFundsForFee", "BlockhashNotFound", "AlreadyProcessed", "AccountInUse", "AccountNotFound", "InvalidAccountData", "ProgramFailedToComplete", "ComputationalBudgetExceeded"] {
        if err.contains(name) {
            return name.to_string();
        }
    }
    err.chars().take(48).collect()
}

/// The fill from a `getTransaction` reply (base64 transaction + JSON meta): the hot key's
/// balance delta from `preBalances[0]`/`postBalances[0]`, the TradeEvent from the inner
/// instructions' base58 data, `meta.err` as its JSON text — the instruction index with the code,
/// which the verdict reads (review D3, 2026-10-03; `error_code` reduces it to the code).  `None`
/// when the reply holds no transaction (not yet visible).
pub fn fill_from_get_transaction(hot: &Pubkey, result: &serde_json::Value) -> Option<(Fill, Option<String>)> {
    let meta = result.get("meta")?;
    let slot = result.get("slot").and_then(|s| s.as_u64()).unwrap_or(0);
    let pre = meta.get("preBalances").and_then(|p| p.get(0)).and_then(|x| x.as_u64()).unwrap_or(0) as i64;
    let post = meta.get("postBalances").and_then(|p| p.get(0)).and_then(|x| x.as_u64()).unwrap_or(0) as i64;
    let err = meta.get("err").filter(|e| !e.is_null()).map(|e| e.to_string());
    let mut fill = Fill { slot, txi: 0, is_buy: false, sol_amount: 0, token_amount: 0, fee: 0, creator_fee: 0, cashback: 0, vs: 0, vt: 0, hot_delta_lamports: post - pre };
    let mut found = false;
    if let Some(inner) = meta.get("innerInstructions").and_then(|i| i.as_array()) {
        'outer: for group in inner {
            for ix in group.get("instructions").and_then(|i| i.as_array()).into_iter().flatten() {
                let data = ix.get("data").and_then(|d| d.as_str()).and_then(|d| bs58::decode(d).into_vec().ok());
                let Some(data) = data else { continue };
                if let Some(t) = crate::wire::layout::TradeEvent::decode(&data) {
                    if t.user == *hot {
                        fill.is_buy = t.is_buy;
                        fill.sol_amount = t.sol_amount;
                        fill.token_amount = t.token_amount;
                        fill.fee = t.fee;
                        fill.creator_fee = t.creator_fee;
                        fill.cashback = t.cashback.map(|(_, c)| c).unwrap_or(0);
                        fill.vs = t.virtual_sol_reserves;
                        fill.vt = t.virtual_token_reserves;
                        found = true;
                        break 'outer;
                    }
                }
            }
        }
    }
    if !found && err.is_none() {
        return None;
    }
    Some((fill, err))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_read_from_every_shape_the_chain_uses() {
        assert_eq!(error_code(r#"{"InstructionError":[3,{"Custom":6003}]}"#), "6003");
        assert_eq!(error_code("custom program error: 0x1773"), "6003");
        assert_eq!(error_code(r#"{"InstructionError":[4,{"Custom":0}]}"#), "0");
        assert_eq!(error_code("BlockhashNotFound"), "BlockhashNotFound");
        assert_eq!(error_code(r#"{"InstructionError":[1,"InvalidAccountData"]}"#), "InvalidAccountData");
    }

    #[test]
    fn a_get_transaction_reply_yields_the_fill_and_the_delta() {
        let hot = Pubkey::new_from_array([7; 32]);
        // a TradeEvent of ours as an inner instruction (base58 of the 16-byte tag + 233 bytes)
        let mut ev = Vec::new();
        ev.extend_from_slice(&crate::wire::EVENT_CPI_TAG);
        ev.extend_from_slice(&crate::wire::TRADE_EVENT_DISC);
        let mut body = vec![0u8; 233];
        body[0..32].copy_from_slice(&[1; 32]); // mint
        body[32..40].copy_from_slice(&1_000_000u64.to_le_bytes()); // sol_amount
        body[40..48].copy_from_slice(&5_000u64.to_le_bytes()); // token_amount
        body[48] = 0; // is_buy = false
        body[49..81].copy_from_slice(hot.as_ref()); // user
        ev.extend_from_slice(&body);
        let data = bs58::encode(&ev).into_string();
        let reply = serde_json::json!({
            "slot": 449_000_000u64,
            "meta": {"err": null, "preBalances": [10_000_000u64], "postBalances": [10_990_000u64], "innerInstructions": [{"index": 2, "instructions": [{"programIdIndex": 5, "accounts": [], "data": data}]}]},
            "transaction": ["", "base64"],
        });
        let (fill, err) = fill_from_get_transaction(&hot, &reply).expect("a fill");
        assert!(err.is_none());
        assert_eq!(fill.hot_delta_lamports, 990_000);
        assert_eq!(fill.sol_amount, 1_000_000);
        assert_eq!(fill.token_amount, 5_000);
        assert!(!fill.is_buy);
        assert_eq!(fill.slot, 449_000_000);
        // a failed one: `meta.err` as its text, no event needed.  Review D3 (2026-10-03): the text
        // keeps the instruction index the verdict reads (this asserted the bare code "6003", the
        // code-alone reading); `error_code` still reduces it to the code
        let failed = serde_json::json!({"slot": 1u64, "meta": {"err": {"InstructionError": [3, {"Custom": 6003}]}, "preBalances": [5u64], "postBalances": [0u64]}});
        let (f, e) = fill_from_get_transaction(&hot, &failed).unwrap();
        assert_eq!(e.as_deref(), Some(r#"{"InstructionError":[3,{"Custom":6003}]}"#));
        assert_eq!(error_code(e.as_deref().unwrap_or("")), "6003");
        assert_eq!(f.hot_delta_lamports, -5);
        // no meta at all (not yet visible) → None
        assert!(fill_from_get_transaction(&hot, &serde_json::json!({"slot": 1u64})).is_none());
    }
}
