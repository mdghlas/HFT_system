//! The statistics engine: replays every mint's bonding curve from decoded events, detects
//! triggers, evaluates each trigger once its outcome window has closed, and feeds the
//! wallet and creator accumulators.
//!
//! * Per mint: creation info, an ordered trade log covering the last 40 slots (or the
//!   horizon plus the rug window), completion and pending-trigger bookkeeping.
//! * Triggers: the creator's first buy in the creation slot (dev trigger), and any buy of at
//!   least `--min-trigger-sol` by a non-creator on a curve holding at most `--max-curve-sol`
//!   real SOL before the trade (wallet trigger). Mayhem-mode and non-SOL curves are skipped.
//! * A trigger at slot `s` is evaluated when the stream reaches slot `s + H + 1` (the window
//!   through `s + H` is complete); dev triggers wait for the 30-slot rug window as well.
//! * Stream gaps (a lost connection, a dropped notification) are recorded as the slot range
//!   `[last slot seen before, first slot seen after]`; a trigger whose window overlaps a gap
//!   is voided rather than scored on partial data.
//! * Mints are dropped 300 slots after their last trade or on `CompleteEvent` (once their
//!   pending triggers are evaluated). The step per notification is linear in its events.
//! * The engine owns the registry (`registry.rs`): at start it is merged into the books
//!   (`merge_registry`, with the eviction protection in place first), and after every
//!   report round the registry's active and idle entries are handed to the books as the
//!   set shielded from eviction. A new accumulator for a registered key inherits the
//!   entry's all-time history (`record_wallet` / `record_creator`; `stats.reseeded`), and
//!   one for an archived key inherits the archive index record's sums
//!   (`stats.reattached_from_archive`), so an eviction, a dormant entry the merge left
//!   alone or an archived entry never shortens the permanent record.
//! * `max_slot` is floored by the slots of the files a run restores (checkpoint, registry)
//!   so that nothing is aged against slot 0; `streaming` says whether a notification has
//!   arrived yet (ages are measured in slots only then, on the wall clock before).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::config::{
    CREATOR_POSITIONS, Cli, MAX_CREATOR_OUTCOMES_TOTAL, MAX_WALLET_OUTCOMES_TOTAL, MINT_PRUNE_SLOTS, RUG_SHARE,
    RUG_WINDOW_SLOTS,
};
use crate::curve::{self, COPY_SOL, FOLLOW_K, LAMPORTS, Outcome, Trade};
use crate::decode::{CompleteEvent, CreateEvent, DecodedTx, Event, Pubkey, TradeEvent};
use crate::registry::{self, Merge, Now, Registry, Role};
use crate::route::Route;
use crate::score::{Book, CreatorAcc, CreatorOutcome, History, WalletAcc, WalletOutcome};

/// How often (in slots) the mint map is swept for stale entries.
const PRUNE_EVERY_SLOTS: u64 = 50;

/// The engine shared between the pipeline, reporter and checkpoint writer.
pub type SharedEngine = Arc<Mutex<Engine>>;

/// Locks the engine, recovering from a poisoned lock (a panic in another task).
pub fn lock_engine(engine: &Mutex<Engine>) -> MutexGuard<'_, Engine> {
    engine.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Copy, Debug)]
pub struct EngineParams {
    pub horizon: usize,
    pub rug_window: usize,
    pub retain_slots: u64,
    pub min_trigger_sol: f64,
    pub min_dev_buy_sol: f64,
    pub max_curve_sol: f64,
    pub max_wallets: usize,
    pub max_creators: usize,
    pub max_wallet_outcomes: usize,
    pub max_creator_outcomes: usize,
}

impl EngineParams {
    pub fn from_cli(cli: &Cli) -> Self {
        Self {
            horizon: cli.horizon as usize,
            rug_window: RUG_WINDOW_SLOTS as usize,
            retain_slots: cli.retain_slots(),
            min_trigger_sol: cli.min_trigger_sol,
            min_dev_buy_sol: cli.min_dev_buy_sol,
            max_curve_sol: cli.max_curve_sol,
            max_wallets: cli.max_wallets,
            max_creators: cli.max_creators,
            max_wallet_outcomes: MAX_WALLET_OUTCOMES_TOTAL,
            max_creator_outcomes: MAX_CREATOR_OUTCOMES_TOTAL,
        }
    }

    /// Longest outcome window of any trigger kind, in slots after the trigger.
    fn max_span(&self) -> u64 {
        self.horizon.max(self.rug_window) as u64
    }
}

#[derive(Clone, Debug)]
struct CreateInfo {
    slot: u64,
    dev_buy_sol: f64,
    dev_buy_tokens: u64,
    dev_buy_recorded: bool,
    /// Program the launch transaction went through.
    route: Route,
}

#[derive(Clone, Debug)]
struct MintState {
    creator: Pubkey,
    create: Option<CreateInfo>,
    trades: VecDeque<Trade>,
    last_trade_slot: u64,
    completed: bool,
    /// Triggers scheduled on this mint and not yet evaluated.
    pending: u32,
    /// Mayhem-mode or non-SOL curve: ignored entirely.
    skip: bool,
}

impl MintState {
    fn new(creator: Pubkey, slot: u64) -> Self {
        Self {
            creator,
            create: None,
            trades: VecDeque::new(),
            last_trade_slot: slot,
            completed: false,
            pending: 0,
            skip: false,
        }
    }

    /// Inserts in `(slot, txi, intra)` order; returns true if the trade arrived out of order.
    fn push(&mut self, t: Trade) -> bool {
        match self.trades.back() {
            Some(last) if last.key() > t.key() => {
                let pos = self.trades.partition_point(|x| x.key() <= t.key());
                self.trades.insert(pos, t);
                true
            }
            _ => {
                self.trades.push_back(t);
                false
            }
        }
    }

    fn trim(&mut self, max_slot: u64, retain: u64) {
        while let Some(f) = self.trades.front() {
            if f.slot.saturating_add(retain) < max_slot {
                self.trades.pop_front();
            } else {
                break;
            }
        }
    }

    fn find(&self, key: (u64, u32, u16)) -> Option<usize> {
        self.trades.binary_search_by_key(&key, |t| t.key()).ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TriggerKind {
    Dev,
    Wallet,
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    mint: Pubkey,
    kind: TriggerKind,
    key: (u64, u32, u16),
}

/// What the creator outcome needs from the launch: the dev buy and the launch route.
#[derive(Clone, Copy, Debug)]
struct Launch {
    dev_buy_sol: f64,
    dev_buy_tokens: u64,
    route: Route,
}

/// Counters exposed in the status line and the checkpoint.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineStats {
    pub trades: u64,
    pub creates: u64,
    pub completes: u64,
    pub skipped_mayhem: u64,
    pub skipped_quote: u64,
    pub skipped_completed: u64,
    pub out_of_order: u64,
    pub missing_txi: u64,
    pub triggers_wallet: u64,
    pub triggers_dev: u64,
    pub evaluated_wallet: u64,
    pub evaluated_dev: u64,
    /// Triggers whose mint or trade was gone when the window closed.
    pub lost: u64,
    /// Triggers voided because their window overlapped a stream gap.
    pub voided: u64,
    /// Stream gaps recorded (reconnects and dropped notifications).
    pub gaps: u64,
    pub sim_impossible: u64,
    pub mints_pruned: u64,
    /// New accumulators that inherited a registry entry's history (evicted or dormant).
    pub reseeded: u64,
    /// New accumulators that inherited an archive index record's all-time sums.
    pub reattached_from_archive: u64,
}

impl EngineStats {
    /// Adds every counter of `other` (the stats of an imported checkpoint: both runs
    /// really saw those transactions). Keep in step with the fields; the unit test
    /// `stats_add_covers_every_field` fails when one is forgotten.
    pub fn add(&mut self, other: &EngineStats) {
        self.trades += other.trades;
        self.creates += other.creates;
        self.completes += other.completes;
        self.skipped_mayhem += other.skipped_mayhem;
        self.skipped_quote += other.skipped_quote;
        self.skipped_completed += other.skipped_completed;
        self.out_of_order += other.out_of_order;
        self.missing_txi += other.missing_txi;
        self.triggers_wallet += other.triggers_wallet;
        self.triggers_dev += other.triggers_dev;
        self.evaluated_wallet += other.evaluated_wallet;
        self.evaluated_dev += other.evaluated_dev;
        self.lost += other.lost;
        self.voided += other.voided;
        self.gaps += other.gaps;
        self.sim_impossible += other.sim_impossible;
        self.mints_pruned += other.mints_pruned;
        self.reseeded += other.reseeded;
        self.reattached_from_archive += other.reattached_from_archive;
    }
}

/// The identity of a checkpoint file (`saved_at` and `last_slot` of its header): the
/// checkpoint keeps one per file merged into it by `--import-checkpoint`, so the same
/// file is never merged twice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportMark {
    pub saved_at: String,
    pub last_slot: u64,
}

/// Compact checkpoint of the accumulators (`out/state.json`), as loaded by `--resume`.
/// `report::write_checkpoint` streams it from the live maps (header first, then the two
/// books as `[[key, accumulator], ...]`); the outcomes inside are positional rows.
#[derive(Serialize, Deserialize)]
pub struct Checkpoint {
    pub version: u32,
    pub saved_at: String,
    pub last_slot: u64,
    pub credits_used: f64,
    pub bytes_streamed: u64,
    #[serde(default)]
    pub stats: EngineStats,
    /// Checkpoints already merged into this one (absent in files written before the flag).
    #[serde(default)]
    pub imports: Vec<ImportMark>,
    pub wallets: Vec<(Pubkey, WalletAcc)>,
    pub creators: Vec<(Pubkey, CreatorAcc)>,
}

impl Checkpoint {
    pub fn identity(&self) -> ImportMark {
        ImportMark {
            saved_at: self.saved_at.clone(),
            last_slot: self.last_slot,
        }
    }
}

/// The checkpoint header (everything but the two books), written first.
#[derive(Serialize)]
pub struct CheckpointHead {
    pub version: u32,
    pub saved_at: String,
    pub last_slot: u64,
    pub credits_used: f64,
    pub bytes_streamed: u64,
    pub stats: EngineStats,
    pub imports: Vec<ImportMark>,
}

/// Bumped when the file layout changes: version 1 had named outcome fields, version 2
/// lacked the follower / route fields of the rows, version 3 lacked the all-time history
/// block `h` of the accumulators and the creator row's `g_others`. Files from
/// [`MIN_CHECKPOINT_VERSION`] up are migrated in memory at load (`import::migrate`: the
/// histories are derived from the retained outcomes, so a resumed version-3 file keeps a
/// real all-time record); older ones are refused with a message naming `--fresh`.
pub const CHECKPOINT_VERSION: u32 = 4;
/// The oldest checkpoint layout the loader migrates.
pub const MIN_CHECKPOINT_VERSION: u32 = 3;

pub struct Engine {
    pub params: EngineParams,
    mints: HashMap<Pubkey, MintState>,
    pending: BTreeMap<u64, Vec<Pending>>,
    pub wallets: Book<WalletAcc>,
    pub creators: Book<CreatorAcc>,
    /// The permanent record of every entry ever listed (see `registry.rs`).
    pub registry: Registry,
    /// The newest slot seen, floored by the slots of the restored files.
    pub max_slot: u64,
    /// Whether a notification has been applied in this run (`max_slot` is live).
    pub streaming: bool,
    last_prune_slot: u64,
    /// Last slot seen before a gap that has not closed yet (no notification since).
    gap_open: Option<u64>,
    /// Closed gaps as inclusive slot ranges, oldest first; pruned once no window can reach them.
    gaps: Vec<(u64, u64)>,
    pub stats: EngineStats,
    /// Identities of the checkpoints merged in by `--import-checkpoint` (persisted, so a
    /// repeated import is skipped).
    pub imports: Vec<ImportMark>,
}

impl Engine {
    pub fn new(params: EngineParams) -> Self {
        Self {
            params,
            mints: HashMap::new(),
            pending: BTreeMap::new(),
            wallets: Book::named("wallets", params.max_wallets, params.max_wallet_outcomes),
            creators: Book::named("creators", params.max_creators, params.max_creator_outcomes),
            registry: Registry::new(),
            max_slot: 0,
            streaming: false,
            last_prune_slot: 0,
            gap_open: None,
            gaps: Vec::new(),
            stats: EngineStats::default(),
            imports: Vec::new(),
        }
    }

    pub fn mints_tracked(&self) -> usize {
        self.mints.len()
    }

    pub fn pending_triggers(&self) -> usize {
        self.pending.values().map(Vec::len).sum()
    }

    /// Notes that notifications may have been missed after the last applied transaction.
    /// The gap closes with the next transaction, which marks its other end.
    pub fn note_gap(&mut self) {
        if self.gap_open.is_none() {
            self.gap_open = Some(self.max_slot);
        }
    }

    /// Applies one decoded transaction; the events are processed in instruction order.
    pub fn apply(&mut self, tx: &DecodedTx) {
        self.streaming = true;
        if let Some(from) = self.gap_open.take() {
            self.close_gap(from, tx.slot);
        }
        if tx.slot > self.max_slot {
            self.max_slot = tx.slot;
            self.on_new_slot();
        }
        if !tx.has_transaction_index {
            self.stats.missing_txi += 1;
        }
        let txi = u32::try_from(tx.transaction_index).unwrap_or(u32::MAX);
        for (i, ev) in tx.events.iter().enumerate() {
            let intra = u16::try_from(i).unwrap_or(u16::MAX);
            match ev {
                Event::Trade(t) => self.on_trade(tx.slot, txi, intra, t),
                Event::Create(c) => self.on_create(tx.slot, c),
                Event::Complete(c) => self.on_complete(c),
            }
        }
    }

    fn close_gap(&mut self, from: u64, to: u64) {
        let to = to.max(from);
        self.stats.gaps += 1;
        if from > 0 {
            info!(
                from_slot = from,
                to_slot = to,
                slots = to - from,
                pending = self.pending_triggers(),
                "stream gap: slots {from}..{to} were not fully observed; overlapping trigger windows will be voided"
            );
        }
        self.gaps.push((from, to));
    }

    /// True if the window `[slot, slot + span]` touches a recorded gap.
    fn window_in_gap(&self, slot: u64, span: u64) -> bool {
        let end = slot.saturating_add(span);
        self.gaps.iter().any(|&(a, b)| a <= end && b >= slot)
    }

    fn on_new_slot(&mut self) {
        self.evaluate_due();
        if self.max_slot.saturating_sub(self.last_prune_slot) >= PRUNE_EVERY_SLOTS {
            self.prune();
        }
    }

    fn on_create(&mut self, slot: u64, c: &CreateEvent) {
        self.stats.creates += 1;
        let m = self.mints.entry(c.mint).or_insert_with(|| MintState::new(c.creator, slot));
        m.creator = c.creator;
        m.create = Some(CreateInfo {
            slot,
            dev_buy_sol: 0.0,
            dev_buy_tokens: 0,
            dev_buy_recorded: false,
            route: c.route,
        });
        if c.is_mayhem_mode == Some(true) || !c.is_sol_quote() {
            m.skip = true;
        }
    }

    fn on_complete(&mut self, c: &CompleteEvent) {
        self.stats.completes += 1;
        if let Some(m) = self.mints.get_mut(&c.mint) {
            m.completed = true;
            if m.pending == 0 {
                self.mints.remove(&c.mint);
            }
        }
    }

    fn on_trade(&mut self, slot: u64, txi: u32, intra: u16, t: &TradeEvent) {
        if t.is_mayhem() {
            self.stats.skipped_mayhem += 1;
            if let Some(m) = self.mints.get_mut(&t.mint) {
                m.skip = true;
            }
            return;
        }
        if !t.is_sol_quote() {
            self.stats.skipped_quote += 1;
            return;
        }
        let p = self.params;
        let m = self.mints.entry(t.mint).or_insert_with(|| MintState::new(t.creator, slot));
        if m.skip || m.completed {
            self.stats.skipped_completed += 1;
            return;
        }
        self.stats.trades += 1;
        let trade = Trade {
            slot,
            txi,
            intra,
            is_buy: t.is_buy,
            user: t.user,
            sol: t.sol_amount,
            tokens: t.token_amount,
            vs: t.virtual_sol_reserves,
            vt: t.virtual_token_reserves,
            rs: t.real_sol_reserves,
            route: t.route,
            ts: t.timestamp,
        };
        if m.push(trade) {
            self.stats.out_of_order += 1;
        }
        m.last_trade_slot = m.last_trade_slot.max(slot);
        m.trim(self.max_slot, p.retain_slots);
        if !trade.is_buy {
            return;
        }
        let sol = trade.sol_f();
        let mut schedule: Option<(TriggerKind, u64)> = None;
        if trade.user == m.creator {
            if let Some(c) = &mut m.create
                && c.slot == slot
                && !c.dev_buy_recorded
            {
                c.dev_buy_recorded = true;
                c.dev_buy_sol = sol;
                c.dev_buy_tokens = trade.tokens;
                if sol >= p.min_dev_buy_sol {
                    let due = slot + p.horizon.max(p.rug_window) as u64 + 1;
                    schedule = Some((TriggerKind::Dev, due));
                }
            }
        } else {
            let curve_before = trade.rs.saturating_sub(trade.sol) as f64 / LAMPORTS;
            if sol >= p.min_trigger_sol && curve_before <= p.max_curve_sol {
                schedule = Some((TriggerKind::Wallet, slot + p.horizon as u64 + 1));
            }
        }
        if let Some((kind, due)) = schedule {
            m.pending += 1;
            match kind {
                TriggerKind::Dev => self.stats.triggers_dev += 1,
                TriggerKind::Wallet => self.stats.triggers_wallet += 1,
            }
            self.pending.entry(due).or_default().push(Pending {
                mint: t.mint,
                kind,
                key: trade.key(),
            });
        }
    }

    /// Evaluates every trigger whose window has closed.
    fn evaluate_due(&mut self) {
        while let Some((&due, _)) = self.pending.first_key_value() {
            if due > self.max_slot {
                break;
            }
            let Some((_, list)) = self.pending.pop_first() else {
                break;
            };
            for pt in list {
                self.evaluate(pt);
            }
        }
    }

    /// Slots after the trigger that this kind of trigger's outcome window covers.
    fn span_of(&self, kind: TriggerKind) -> u64 {
        match kind {
            TriggerKind::Dev => self.params.max_span(),
            TriggerKind::Wallet => self.params.horizon as u64,
        }
    }

    fn evaluate(&mut self, pt: Pending) {
        let p = self.params;
        let voided = self.window_in_gap(pt.key.0, self.span_of(pt.kind));
        let Some(m) = self.mints.get_mut(&pt.mint) else {
            self.stats.lost += 1;
            return;
        };
        m.pending = m.pending.saturating_sub(1);
        let done = m.completed && m.pending == 0;
        if voided {
            self.stats.voided += 1;
            if done {
                self.mints.remove(&pt.mint);
            }
            return;
        }
        let Some(idx) = m.find(pt.key) else {
            self.stats.lost += 1;
            if done {
                self.mints.remove(&pt.mint);
            }
            return;
        };
        let trigger = m.trades[idx];
        let creator = m.creator;
        let o = Outcome::build(m.trades.iter().skip(idx + 1), &trigger, creator, p.horizon, p.rug_window);
        let uniq_before = curve::uniq_before(m.trades.iter().take(idx).rev(), &trigger);
        let dev = m.create.as_ref().map(|c| Launch {
            dev_buy_sol: c.dev_buy_sol,
            dev_buy_tokens: c.dev_buy_tokens,
            route: c.route,
        });
        if done {
            self.mints.remove(&pt.mint);
        }
        match pt.kind {
            TriggerKind::Wallet => self.record_wallet(pt.mint, &trigger, &o, uniq_before),
            TriggerKind::Dev => self.record_creator(pt.mint, &trigger, &o, creator, dev),
        }
    }

    fn record_wallet(&mut self, mint: Pubkey, trigger: &Trade, o: &Outcome, uniq_before: u16) {
        let Some(t1) = curve::simulate_t1(o, trigger.vs, trigger.vt, COPY_SOL) else {
            self.stats.sim_impossible += 1;
            return;
        };
        let flow = curve::simulate_flow(o, trigger.vs, trigger.vt, COPY_SOL).unwrap_or(t1);
        self.stats.evaluated_wallet += 1;
        let outcome = WalletOutcome {
            slot: trigger.slot,
            mint: mint.hash64(),
            f5: o.f(FOLLOW_K) as f32,
            g: o.g() as f32,
            px5: o.px(5) as f32,
            t1: t1 as f32,
            flow: flow as f32,
            curve_sol: (trigger.rs.saturating_sub(trigger.sol) as f64 / LAMPORTS) as f32,
            size_sol: trigger.sol_f() as f32,
            creator_sold: o.creator_sold_sol > 0.0,
            dead: o.dead(),
            g_others: o.g_others() as f32,
            f5_others: o.f_others(FOLLOW_K) as f32,
            followers_g: o.followers_g,
            followers_5: o.followers_5,
            uniq_before,
        };
        let (route, ts) = (trigger.route, trigger.ts);
        let inherited = self.inherit(trigger.user, Role::Wallet, self.wallets.map.contains_key(&trigger.user));
        self.wallets.update(trigger.user, |acc| {
            if let Some((history, last_seen)) = inherited {
                acc.history = history;
                acc.last_seen = last_seen;
            }
            acc.record(outcome, route, ts);
        });
    }

    /// The registry history a new accumulator for `key` inherits (`None` when the
    /// accumulator exists or the key is neither registered nor archived); counted in
    /// `stats.reseeded` (from an entry) or `stats.reattached_from_archive` (from the
    /// archive index).
    fn inherit(&mut self, key: Pubkey, role: Role, exists: bool) -> Option<(History, u64)> {
        if exists {
            return None;
        }
        let inherited = registry::inherit(&self.registry, &key, role)?;
        if inherited.from_archive {
            self.stats.reattached_from_archive += 1;
        } else {
            self.stats.reseeded += 1;
        }
        Some((inherited.history, inherited.last_seen))
    }

    fn record_creator(&mut self, mint: Pubkey, trigger: &Trade, o: &Outcome, creator: Pubkey, dev: Option<Launch>) {
        let Some(pos1) = curve::simulate_t1(o, trigger.vs, trigger.vt, COPY_SOL) else {
            self.stats.sim_impossible += 1;
            return;
        };
        let mut t1 = [0.0f32; CREATOR_POSITIONS];
        t1[0] = pos1 as f32;
        for (k, slot) in t1.iter_mut().enumerate().skip(1) {
            let (vs, vt) = o.fill_at_position(trigger, k + 1);
            *slot = curve::simulate_t1(o, vs, vt, COPY_SOL).unwrap_or(pos1) as f32;
        }
        let flow = curve::simulate_flow(o, trigger.vs, trigger.vt, COPY_SOL).unwrap_or(pos1);
        let dev = dev.unwrap_or(Launch {
            dev_buy_sol: trigger.sol_f(),
            dev_buy_tokens: trigger.tokens,
            route: trigger.route,
        });
        let rugged = dev.dev_buy_tokens > 0 && o.creator_sold_tokens as f64 >= RUG_SHARE * dev.dev_buy_tokens as f64;
        self.stats.evaluated_dev += 1;
        let outcome = CreatorOutcome {
            slot: trigger.slot,
            mint: mint.hash64(),
            dev_buy_sol: dev.dev_buy_sol as f32,
            f5: o.f(FOLLOW_K) as f32,
            g: o.g() as f32,
            px5: o.px(5) as f32,
            reach_sol: o.reach_sol(10) as f32,
            rugged,
            creator_sold_sol: o.creator_sold_sol as f32,
            t1,
            flow: flow as f32,
            f5_others: o.f_others(FOLLOW_K) as f32,
            followers_g: o.followers_g,
            followers_5: o.followers_5,
            g_others: o.g_others() as f32,
        };
        let ts = trigger.ts;
        let inherited = self.inherit(creator, Role::Creator, self.creators.map.contains_key(&creator));
        self.creators.update(creator, |acc| {
            if let Some((history, last_launch)) = inherited {
                acc.history = history;
                acc.last_launch = last_launch;
            }
            acc.record(outcome, dev.route, ts);
        });
    }

    /// Drops stale and completed mints, trims the logs of the rest and forgets gaps that no
    /// pending window can reach any more.
    fn prune(&mut self) {
        self.last_prune_slot = self.max_slot;
        let max_slot = self.max_slot;
        let retain = self.params.retain_slots;
        let before = self.mints.len();
        self.mints.retain(|_, m| {
            if m.pending == 0 && (m.completed || m.last_trade_slot.saturating_add(MINT_PRUNE_SLOTS) < max_slot) {
                return false;
            }
            m.trim(max_slot, retain);
            true
        });
        self.stats.mints_pruned += (before - self.mints.len()) as u64;
        // A pending trigger starts after `max_slot - span - 1`, so older gaps are unreachable.
        let reach = self.params.max_span().saturating_mul(2);
        self.gaps.retain(|&(_, b)| b.saturating_add(reach) >= max_slot);
    }

    /// The checkpoint header at this instant (a small clone; the books are streamed separately).
    pub fn checkpoint_head(&self, credits_used: f64, bytes_streamed: u64) -> CheckpointHead {
        CheckpointHead {
            version: CHECKPOINT_VERSION,
            saved_at: chrono::Utc::now().to_rfc3339(),
            last_slot: self.max_slot,
            credits_used,
            bytes_streamed,
            stats: self.stats.clone(),
            imports: self.imports.clone(),
        }
    }

    /// Reloads the accumulators; per-mint state is transient and starts empty.
    pub fn restore(&mut self, cp: Checkpoint) {
        self.wallets.load(cp.wallets);
        self.creators.load(cp.creators);
        self.stats = cp.stats;
        self.imports = cp.imports;
        self.max_slot = self.max_slot.max(cp.last_slot);
    }

    /// Installs the loaded registry; `max_slot` is floored by the slot its file was
    /// written at, so nothing is aged against slot 0 before the stream delivers a slot.
    pub fn set_registry(&mut self, registry: Registry) {
        self.max_slot = self.max_slot.max(registry.loaded_slot);
        self.registry = registry;
    }

    /// The instant of a report round: the engine's slot and whether it is live.
    pub fn now(&self) -> Now {
        Now::current(self.max_slot, self.streaming)
    }

    /// Merges the registry into the books (after the checkpoint, if any, was restored):
    /// the eviction protection is put in place first (ageing the registry), then the
    /// registry wins for the all-time aggregates wherever it holds more outcomes, and
    /// active or idle entries without an accumulator seed one.
    pub fn merge_registry(&mut self) -> Merge {
        self.refresh_protection();
        self.registry.merge_into(&mut self.wallets, &mut self.creators)
    }

    /// Ages the registry to the current instant and hands its active and idle entries to
    /// the books as the keys shielded from eviction.
    pub fn refresh_protection(&mut self) {
        let now = self.now();
        self.registry.refresh(&now);
        self.wallets.set_protected(self.registry.protected(Role::Wallet));
        self.creators.set_protected(self.registry.protected(Role::Creator));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;
    use crate::decode::TradeTail;

    const CREATOR: &str = "CzbN6T1gKkKutvuPXcxNmV8FLqzjsDWebWmg9o8e2ZbU";
    const MINT: &str = "2kno9Uk98M5yDGQU1byzmfZ3QPbNi9rGyp4R1vFypump";
    const OTHER_MINT: &str = "B1hvVaP9heRqsx4QUgAJHrtKu64RY6bAMHrTtaY3pump";

    fn pk(s: &str) -> Pubkey {
        Pubkey::from_base58(s).unwrap()
    }

    fn who(c: u8) -> Pubkey {
        Pubkey([c; 32])
    }

    pub(crate) fn params() -> EngineParams {
        EngineParams {
            horizon: 20,
            rug_window: 30,
            retain_slots: 40,
            min_trigger_sol: 0.5,
            min_dev_buy_sol: 0.3,
            max_curve_sol: 60.0,
            max_wallets: 10_000,
            max_creators: 10_000,
            max_wallet_outcomes: 1_000_000,
            max_creator_outcomes: 1_000_000,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trade_event(mint: Pubkey, user: Pubkey, is_buy: bool, sol: u64, tokens: u64, vs: u64, vt: u64, rs: u64) -> Event {
        Event::Trade(Box::new(TradeEvent {
            mint,
            sol_amount: sol,
            token_amount: tokens,
            is_buy,
            user,
            timestamp: 0,
            virtual_sol_reserves: vs,
            virtual_token_reserves: vt,
            real_sol_reserves: rs,
            real_token_reserves: 0,
            fee_recipient: Pubkey::ZERO,
            fee_basis_points: 0,
            fee: 0,
            creator: pk(CREATOR),
            creator_fee_basis_points: 0,
            creator_fee: 0,
            track_volume: false,
            total_unclaimed_tokens: 0,
            total_claimed_tokens: 0,
            current_sol_volume: 0,
            last_update_timestamp: 0,
            tail: TradeTail {
                mayhem_mode: Some(false),
                quote_mint: Some(Pubkey::ZERO),
                ..TradeTail::default()
            },
            route: Route::UNKNOWN,
        }))
    }

    /// The same event routed through `program`.
    fn via(mut ev: Event, program: &str) -> Event {
        let route = Route::known(pk(program));
        match &mut ev {
            Event::Trade(t) => t.route = route,
            Event::Create(c) => c.route = route,
            Event::Complete(_) => {}
        }
        ev
    }

    fn create_event(mint: Pubkey, creator: Pubkey) -> Event {
        Event::Create(Box::new(CreateEvent {
            name: "t".into(),
            symbol: "T".into(),
            mint,
            bonding_curve: Pubkey::ZERO,
            user: creator,
            creator,
            timestamp: 0,
            virtual_token_reserves: 1_073_000_000_000_000,
            virtual_sol_reserves: 30_000_000_000,
            real_token_reserves: 793_100_000_000_000,
            token_total_supply: 1_000_000_000_000_000,
            token_program: Pubkey::ZERO,
            is_mayhem_mode: Some(false),
            is_cashback_enabled: Some(false),
            quote_mint: Some(Pubkey::ZERO),
            virtual_quote_reserves: Some(30_000_000_000),
            route: Route::UNKNOWN,
        }))
    }

    fn tx(slot: u64, txi: u64, events: Vec<Event>) -> DecodedTx {
        DecodedTx {
            slot,
            transaction_index: txi,
            has_transaction_index: true,
            signature: String::new(),
            events,
            decode_failures: 0,
        }
    }

    const AXIOM: &str = "FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9";
    const PUMP: &str = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P";

    /// The scenario of `scenario.py`, evaluated with the reference Python functions. The
    /// launch is a direct pump.fun transaction; W's trigger goes through Axiom.
    fn scenario() -> Vec<DecodedTx> {
        let m = pk(MINT);
        let (cr, a, b, c, d, w) = (pk(CREATOR), who(b'A'), who(b'B'), who(b'C'), who(b'D'), who(b'W'));
        vec![
            tx(100, 103, vec![via(create_event(m, cr), PUMP), via(trade_event(m, cr, true, 2_500_000_000, 82_538_461_538_462, 32_500_000_000, 990_461_538_461_538, 2_500_000_000), PUMP)]),
            tx(100, 105, vec![trade_event(m, a, true, 1_000_000_000, 29_566_016_073_479, 33_500_000_000, 960_895_522_388_059, 3_500_000_000)]),
            tx(100, 110, vec![trade_event(m, b, true, 500_000_000, 14_130_816_505_707, 34_000_000_000, 946_764_705_882_352, 4_000_000_000)]),
            tx(101, 5, vec![trade_event(m, c, true, 2_000_000_000, 52_598_039_215_687, 36_000_000_000, 894_166_666_666_665, 6_000_000_000)]),
            tx(101, 50, vec![trade_event(m, a, false, 1_152_256_057, 29_566_016_073_479, 34_847_743_943, 923_732_682_740_144, 4_847_743_943)]),
            tx(103, 7, vec![trade_event(m, cr, false, 1_773_190_127, 49_523_076_923_077, 33_074_553_816, 973_255_759_663_221, 3_074_553_816)]),
            tx(105, 9, vec![trade_event(m, d, true, 700_000_000, 20_171_370_300_724, 33_774_553_816, 953_084_389_362_497, 3_774_553_816)]),
            tx(108, 12, vec![trade_event(m, b, true, 200_000_000, 5_610_577_813_762, 33_974_553_816, 947_473_811_548_735, 3_974_553_816)]),
            tx(200, 30, vec![via(trade_event(m, w, true, 1_500_000_000, 40_062_821_500_016, 35_474_553_816, 907_410_990_048_719, 5_474_553_816), AXIOM)]),
            tx(200, 31, vec![trade_event(m, d, true, 800_000_000, 20_012_066_743_018, 36_274_553_816, 887_398_923_305_701, 6_274_553_816)]),
            tx(201, 3, vec![trade_event(m, a, true, 300_000_000, 7_278_822_274_389, 36_574_553_816, 880_120_101_031_312, 6_574_553_816)]),
            tx(202, 4, vec![trade_event(m, c, false, 1_061_181_176, 26_299_019_607_843, 35_513_372_640, 906_419_120_639_155, 5_513_372_640)]),
            tx(203, 8, vec![trade_event(m, b, true, 1_200_000_000, 29_626_887_059_184, 36_713_372_640, 876_792_233_579_971, 6_713_372_640)]),
            tx(206, 2, vec![trade_event(m, w, false, 1_604_224_449, 40_062_821_500_016, 35_109_148_191, 916_855_055_079_987, 5_109_148_191)]),
        ]
    }

    fn tick(slot: u64) -> DecodedTx {
        // an unrelated trade that only advances the stream's slot
        tx(slot, 1, vec![trade_event(pk(OTHER_MINT), who(b'Z'), true, 10_000_000, 1, 31_000_000_000, 1_040_000_000_000_000, 1_000_000_000)])
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6 * b.abs().max(1.0)
    }

    #[test]
    fn dev_trigger_reproduces_the_reference() {
        let mut e = Engine::new(params());
        // the launch and its first 8 slots only (the scenario continues at slot 200)
        for t in scenario().into_iter().take(8) {
            e.apply(&t);
        }
        assert_eq!(e.stats.triggers_dev, 1);
        assert_eq!(e.stats.triggers_wallet, 4, "A 1.0, B 0.5, C 2.0, D 0.7 (B 0.2 is below 0.5)");
        assert!(e.creators.is_empty(), "not evaluated before the window closes");
        e.apply(&tick(130));
        assert!(e.creators.is_empty(), "dev window closes at 100 + 30 + 1");
        e.apply(&tick(131));
        assert_eq!(e.stats.evaluated_dev, 1);
        let acc = e.creators.map.get(&pk(CREATOR)).unwrap();
        assert_eq!(acc.launches, 1);
        let o = acc.outcomes[0];
        assert!(close(f64::from(o.g), 1.5), "G {}", o.g);
        assert!(close(f64::from(o.f5), 1.274_553_816), "F5 {}", o.f5);
        assert!(close(f64::from(o.px5), 1.079_972_057), "px5 {}", o.px5);
        assert!(close(f64::from(o.creator_sold_sol), 1.773_190_127));
        assert!(close(f64::from(o.reach_sol), 3.974_553_816));
        assert!(o.rugged, "creator sold 60% of the dev tokens within 30 slots");
        assert!(close(f64::from(o.dev_buy_sol), 2.5));
        // positions: 1 = right behind the dev buy (reference T1), 2 = behind one further buy
        // (reference T1_pos1), 3+ = behind two further buys or the end of the slot
        assert!(close(f64::from(o.t1[0]), 0.116_969_359_487), "pos1 {}", o.t1[0]);
        assert!(close(f64::from(o.t1[1]), 0.052_083_929_050), "pos2 {}", o.t1[1]);
        assert!(close(f64::from(o.t1[2]), 0.021_737_397_362), "pos3 {}", o.t1[2]);
        assert!(close(f64::from(o.t1[5]), 0.021_737_397_362), "pos6 {}", o.t1[5]);
        assert!(close(f64::from(o.flow), 0.116_969_359_487), "flow {}", o.flow);
        // followers: A and B behind the dev buy in slot 100; A, B, C and D through slot 105;
        // F5 without the creator's own sell of 1.773 SOL
        assert_eq!(o.followers_g, 2);
        assert_eq!(o.followers_5, 4);
        assert!(close(f64::from(o.f5_others), 3.047_743_943), "f5_others {}", o.f5_others);
        assert!(close(f64::from(o.g_others), 1.5), "the creator did not trade again in slot 100");
        assert_eq!(acc.routes.dominant().0, "direct", "the launch route");
        // the all-time history took the launch (timestamp 0: dated by the wall clock)
        assert_eq!(acc.history.n_total, 1);
        assert_eq!(acc.history.first_seen, 100);
        assert_eq!(acc.history.days.len(), 1);
    }

    #[test]
    fn wallet_trigger_reproduces_the_reference() {
        let mut e = Engine::new(params());
        for t in scenario() {
            e.apply(&t);
        }
        e.apply(&tick(221));
        let acc = e.wallets.map.get(&who(b'W')).unwrap();
        assert_eq!(acc.count, 1);
        let o = acc.outcomes[0];
        assert!(close(f64::from(o.g), 0.8), "G {}", o.g);
        assert!(close(f64::from(o.f5), 1.238_818_824), "F5 {}", o.f5);
        assert!(close(f64::from(o.px5), 1.071_062_172), "px5 {}", o.px5);
        assert!(close(f64::from(o.t1), 0.033_776_841_337), "T1 {}", o.t1);
        assert!(close(f64::from(o.flow), -0.024_694_624_525), "flow {}", o.flow);
        assert!(close(f64::from(o.curve_sol), 3.974_553_816));
        assert!(close(f64::from(o.size_sol), 1.5));
        assert!(!o.creator_sold);
        assert!(!o.dead);
        // noise filters: D behind W in slot 200; D, A and B through 205; W's own sell at
        // 206 is outside the 5-slot window, so f5_others equals F5; nothing traded in
        // slots 199..200 before W
        assert_eq!(o.followers_g, 1);
        assert_eq!(o.followers_5, 3);
        assert!(close(f64::from(o.g_others), 0.8));
        assert!(close(f64::from(o.f5_others), 1.238_818_824), "f5_others {}", o.f5_others);
        assert_eq!(o.uniq_before, 0);
        assert_eq!(acc.routes.dominant(), ("axiom".to_string(), 1.0));
        assert_eq!(acc.history.n_total, 1);
        assert!(close(acc.history.sum_t1, 0.033_776_841_337));
        assert_eq!(acc.history.n_g_ge1, 0);
        assert_eq!(acc.history.n_f5_others_ge1, 1);
        assert_eq!(acc.history.n_followers_ge2, 1);
        // D's second trigger (slot 200, txi 31) had W buying just ahead of it
        let d = e.wallets.map.get(&who(b'D')).unwrap();
        assert_eq!(d.outcomes[1].uniq_before, 1, "W bought in slot 200 before D");
        assert_eq!(d.outcomes[1].followers_g, 0);
        assert_eq!(d.routes.dominant().0, "unknown");
        // every wallet trigger of the scenario has been evaluated by slot 224
        e.apply(&tick(230));
        assert_eq!(e.stats.evaluated_wallet, 7);
        assert_eq!(e.stats.lost, 0);
        assert_eq!(e.stats.voided, 0);
        assert_eq!(e.pending_triggers(), 0);
        assert_eq!(e.wallets.map.get(&who(b'D')).unwrap().count, 2);
        assert_eq!(e.wallets.retained, 7);
    }

    #[test]
    fn triggers_overlapping_a_stream_gap_are_voided() {
        let mut e = Engine::new(params());
        let all = scenario();
        // the launch block: dev trigger at 100 (window through 130) and 4 wallet triggers
        // at 100, 100, 101 and 105 (windows through 120, 120, 121 and 125)
        for t in all.iter().take(8) {
            e.apply(t);
        }
        e.apply(&tick(122));
        assert_eq!(e.stats.evaluated_wallet, 3, "A, B and C closed before the gap");
        // the connection drops at slot 122 and comes back at slot 126
        e.note_gap();
        e.note_gap(); // idempotent while the gap is open
        e.apply(&tick(126));
        assert_eq!(e.stats.gaps, 1);
        e.apply(&tick(140));
        assert_eq!(e.stats.evaluated_wallet, 3, "D's window (105..125) touched the gap");
        assert_eq!(e.stats.evaluated_dev, 0, "the dev window (100..130) touched the gap");
        assert_eq!(e.stats.voided, 2);
        assert!(e.creators.is_empty());
        assert!(!e.wallets.map.contains_key(&who(b'D')));
        // the wallet block at 200 lies after the gap and is scored normally
        for t in all.iter().skip(8) {
            e.apply(t);
        }
        e.apply(&tick(230));
        assert_eq!(e.stats.evaluated_wallet, 6);
        assert_eq!(e.stats.voided, 2);
        assert_eq!(e.stats.lost, 0);
        assert_eq!(e.pending_triggers(), 0);
        // the gap is forgotten once no window can reach it
        e.apply(&tick(400));
        assert!(e.gaps.is_empty());
    }

    #[test]
    fn mayhem_and_completed_mints_are_ignored_and_pruned() {
        let mut e = Engine::new(params());
        let m = pk(MINT);
        let mut ev = trade_event(m, who(b'Q'), true, 1_000_000_000, 1, 33_500_000_000, 960_895_522_388_059, 3_500_000_000);
        if let Event::Trade(t) = &mut ev {
            t.tail.mayhem_mode = Some(true);
        }
        e.apply(&tx(10, 1, vec![ev]));
        assert_eq!(e.stats.skipped_mayhem, 1);
        assert_eq!(e.stats.triggers_wallet, 0);
        // a normal trade then a CompleteEvent drops the mint
        e.apply(&tx(11, 1, vec![trade_event(m, who(b'Q'), true, 100_000_000, 1, 33_600_000_000, 960_000_000_000_000, 3_600_000_000)]));
        assert_eq!(e.mints_tracked(), 1);
        e.apply(&tx(12, 1, vec![Event::Complete(CompleteEvent { user: who(b'Q'), mint: m, bonding_curve: Pubkey::ZERO, timestamp: 0 })]));
        assert_eq!(e.mints_tracked(), 0);
        // a stale mint is pruned 300 slots after its last trade
        e.apply(&tick(20));
        assert_eq!(e.mints_tracked(), 1);
        e.apply(&tick(400));
        assert_eq!(e.mints_tracked(), 1, "the tick itself is a fresh trade");
        e.apply(&tx(800, 1, vec![create_event(m, pk(CREATOR))]));
        assert_eq!(e.mints_tracked(), 1, "OTHER_MINT pruned, MINT re-created");
        assert!(e.stats.mints_pruned >= 1);
    }

    #[test]
    fn out_of_order_trades_are_sorted() {
        let mut e = Engine::new(params());
        let m = pk(MINT);
        e.apply(&tx(50, 9, vec![trade_event(m, who(b'X'), true, 100_000_000, 1, 33_600_000_000, 960_000_000_000_000, 3_600_000_000)]));
        e.apply(&tx(50, 3, vec![trade_event(m, who(b'Y'), true, 100_000_000, 1, 33_500_000_000, 961_000_000_000_000, 3_500_000_000)]));
        assert_eq!(e.stats.out_of_order, 1);
        let st = e.mints.get(&m).unwrap();
        assert_eq!(st.trades[0].txi, 3);
        assert_eq!(st.trades[1].txi, 9);
    }

    /// Finding: a registered wallet (or creator) whose accumulator is gone, evicted at
    /// runtime or dormant and left alone by the merge, gets its all-time record back the
    /// moment it triggers again; the registry's slot floors the engine's slot.
    #[test]
    fn new_accumulators_inherit_their_registry_history() {
        use crate::registry::tests::{creator_acc_at, wallet_acc_at};
        use crate::score::{ScoreParams, score_creator, score_wallet};
        let p = ScoreParams::new(3);
        let (w, cr) = (who(b'W'), pk(CREATOR));
        let mut reg = Registry::new();
        // untimed histories: the entries keep their stored (dormant) age at the start
        let mut wacc = wallet_acc_at(10, 6, 3);
        wacc.history.last_ts = 0;
        let mut cacc = creator_acc_at(10, 6);
        cacc.history.last_ts = 0;
        reg.observe_wallet(&score_wallet(w, &wacc, 70, p), &Now::current(70, true));
        reg.observe_creator(&score_creator(cr, &cacc, 70, p), &Now::current(70, true));
        assert_eq!(reg.len(), 2);
        reg.refresh(&Now::current(70 + 9_000 * 200, true));
        assert_eq!(reg.counts(0).dormant, 2);
        reg.loaded_slot = 90;
        let mut e = Engine::new(params());
        e.set_registry(reg);
        assert_eq!(e.max_slot, 90, "floored by the registry file's slot");
        assert!(!e.now().streaming);
        let m = e.merge_registry();
        assert_eq!(m, Merge { seeded: 0, refreshed: 0, kept: 0, skipped_dormant: 2, refreshed_from_archive: 0 });
        assert!(e.wallets.is_empty() && e.creators.is_empty(), "dormant entries are not seeded");
        for t in scenario() {
            e.apply(&t);
        }
        e.apply(&tick(240));
        assert!(e.now().streaming);
        let acc = e.wallets.map.get(&w).unwrap();
        assert_eq!(acc.count, 1, "the ring restarted");
        assert_eq!(acc.history.n_total, 7, "the all-time record continued");
        assert_eq!(acc.history.first_seen, 10);
        assert!(acc.history.days_active() >= 3, "the three inherited days (plus the wall-clock day of the untimed trigger unless it is one of them)");
        let c = e.creators.map.get(&cr).unwrap();
        assert_eq!(c.launches, 1);
        assert_eq!(c.history.n_total, 7);
        assert_eq!(e.stats.reseeded, 2);
        assert_eq!(e.wallets.map.get(&who(b'D')).unwrap().history.n_total, 2, "an unregistered wallet starts fresh");
        // the report round sees the longer record and refuses nothing
        let snap = crate::report::snapshot_and_update(&mut e, ScoreParams::new(1));
        assert_eq!(e.registry.get(&w, Role::Wallet).unwrap().all_time.n_total, 7);
        assert_eq!(e.registry.get(&cr, Role::Creator).unwrap().all_time.n_total, 7);
        assert_eq!(e.registry.shrink_refused, 0);
        assert!(snap.now.streaming);
        assert_eq!(snap.slot, 240);
    }

    /// A key in the archive index (its entry went dormant and was moved out of memory)
    /// gets its all-time sums back when it triggers again, counted apart from the entry
    /// re-attachments, and the report round keeps the index record current while the key
    /// is below the bar.
    #[test]
    fn archived_keys_are_reattached_from_the_index() {
        use crate::registry::tests::wallet_acc_at;
        use crate::score::{ScoreParams, score_wallet};
        let p = ScoreParams::new(3);
        let w = who(b'W');
        let mut reg = Registry::new();
        let mut wacc = wallet_acc_at(10, 6, 3);
        wacc.history.last_ts = 0;
        reg.observe_wallet(&score_wallet(w, &wacc, 70, p), &Now::current(70, true));
        let late = Now::current(70 + 9_000 * 200, true);
        reg.refresh(&late);
        let keys = reg.dormant_keys();
        assert_eq!(keys.len(), 1);
        let mut buf = Vec::new();
        assert!(reg.write_archive_line(&keys[0], &late, &mut buf).unwrap());
        assert_eq!(reg.finish_archive(&keys, late.slot), 1);
        assert!(reg.is_empty() && reg.archive_len() == 1);
        let mut e = Engine::new(params());
        e.set_registry(reg);
        assert_eq!(e.merge_registry(), Merge::default(), "nothing in the map, nothing to refresh");
        for t in scenario() {
            e.apply(&t);
        }
        e.apply(&tick(240));
        let acc = e.wallets.map.get(&w).unwrap();
        assert_eq!(acc.count, 1, "the ring restarted");
        assert_eq!(acc.history.n_total, 7, "the archived sums continued");
        assert_eq!(acc.history.first_seen, 10);
        assert_eq!(acc.history.days_active_total, 4, "three archived days plus the comeback's day");
        assert_eq!(acc.history.days.len(), 1);
        assert_eq!(e.stats.reattached_from_archive, 1);
        assert_eq!(e.stats.reseeded, 0);
        // the report round: one ring outcome is below the bar, so no entry; the index
        // record follows the accumulator's record and the counts carry it
        let snap = crate::report::snapshot_and_update(&mut e, p);
        assert!(!e.registry.contains(&w, Role::Wallet));
        let r = e.registry.archived(&w, Role::Wallet).unwrap();
        assert_eq!((r.sums.n_total, r.last_seen_slot), (7, 200));
        assert_eq!(snap.counts.registry_archive_index, 1);
        assert_eq!(snap.counts.engine.reattached_from_archive, 1);
        assert_eq!(snap.counts.registry_reactivated, 0);
        // the counter survives the checkpoint
        let text = serde_json::to_string(&e.stats).unwrap();
        assert!(text.contains("\"reattached_from_archive\":1"), "{text}");
    }

    /// The engine after the whole scenario, for the checkpoint tests of `report`.
    pub(crate) fn scenario_engine() -> Engine {
        let mut e = Engine::new(params());
        for t in scenario() {
            e.apply(&t);
        }
        e.apply(&tick(240));
        e
    }

    #[test]
    fn checkpoint_restores_the_books() {
        let e = scenario_engine();
        let text = serde_json::to_string(&Checkpoint {
            version: CHECKPOINT_VERSION,
            saved_at: String::new(),
            last_slot: e.max_slot,
            credits_used: 123.5,
            bytes_streamed: 10_000,
            stats: e.stats.clone(),
            imports: Vec::new(),
            wallets: e.wallets.map.iter().map(|(k, v)| (*k, v.clone())).collect(),
            creators: e.creators.map.iter().map(|(k, v)| (*k, v.clone())).collect(),
        })
        .unwrap();
        let back: Checkpoint = serde_json::from_str(&text).unwrap();
        assert_eq!(back.wallets.len(), e.wallets.len());
        assert!((back.credits_used - 123.5).abs() < 1e-9);
        let mut e2 = Engine::new(params());
        e2.restore(back);
        assert_eq!(e2.wallets.len(), e.wallets.len());
        assert_eq!(e2.wallets.retained, e.wallets.retained);
        assert_eq!(e2.creators.len(), 1);
        assert_eq!(e2.max_slot, 240);
        assert_eq!(e2.stats.evaluated_wallet, e.stats.evaluated_wallet);
        let w = e2.wallets.map.get(&who(b'W')).unwrap();
        assert_eq!(w.outcomes.capacity(), w.outcomes.len(), "compacted on load");
        // a checkpoint written before the gap counters existed still loads
        let old = text.replace("\"voided\":0,", "").replace("\"gaps\":0,", "");
        assert!(serde_json::from_str::<Checkpoint>(&old).is_ok());
    }
}
