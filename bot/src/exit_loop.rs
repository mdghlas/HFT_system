//! The **one** exit evaluator of design §14 (bot/SPEC.md §8.2) and the machinery around it: the
//! sell-loop state machine of §7.4 (`program/SPEC.md:902-962`), the intent state machine of §7.2,
//! and the nonce close-out of §7.3 (`program/SPEC.md:857-880`).
//!
//! There is exactly one exit rule in this crate: `evaluate`.  A paper arm (§8.3) is an
//! `ExitSpecPinned` VALUE fed into the same function — `paper.rs` holds no rule of its own.
//!
//! Two invariants from the design (`docs/PROGRAM_AND_BOT_DESIGN.md:551-553`): an overlay can only
//! **extend** a position past its tick; nothing but an interrupt sells before the tick.  And one
//! from `program/SPEC.md:920-929`: the timeout is a SELL trigger, **never a retry cutoff** — the
//! retry bleed is bounded by `failed_copy_fees_sol_per_hour`, not by a send count.

use serde::{Deserialize, Serialize};

use crate::classify::BotAction;
use crate::engine_json::{chain_gap, chain_tick, Base, EngineKeysPinned, ExitSpecPinned};
use crate::templates::Template;

// ------------------------------------------------------------------ §8.2 the evaluator

/// One closed slot of a position's life (SPEC §2; `exit_engine.rs:422-447` minus the study's
/// non-affiliated flow, which needs the fill-time affiliation detector the bot does not have).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlotObs {
    /// slots since our fill slot
    pub k: usize,
    /// market end-of-slot price `vs/vt`, our own trades excluded
    pub price_end: f64,
    /// the pool's price with our position in it, units of `p_entry`
    pub price_live: f64,
    /// lamports every wallet but ours bought / sold in the slot (`sol_amount`, fees excluded)
    pub buys_all_lam: u64,
    pub sells_all_lam: u64,
    /// lamports the lead / the creator sold in the slot; at k = 0 only after our fill's `(txi, intra)`
    pub lead_sold_lam: u64,
    pub creator_sold_lam: u64,
    pub vs_end: u64,
    pub vt_end: u64,
    pub n_trades: u32,
    /// `vs == 0 || vt == 0`, or tokens moved for no SOL: the window is void, not priced
    pub broken: bool,
}

/// `lam` rounded to the recorder's 1e-6 SOL grid, in lamports — `scorer/src/exit_engine.rs:462-465`
/// `on_micro_sol_grid`, itself `recorder::sol6`'s arithmetic (`round(lam / 1e9 × 1e6)` micro-SOL).
/// A row's `buys_all_k` and the lamports it was written from must land on the same step, or the
/// flow trigger reads a different sign from the study's (`exit_engine.rs:1514`).
fn on_micro_sol_grid(lam: u64) -> i128 {
    let micro = (lam as f64 / 1e9 * 1e6).round();
    (micro as i128).saturating_mul(1_000)
}

impl SlotObs {
    /// `flow_all_lam` — buys minus sells of every wallet but ours, **each side first put on the
    /// recorder's 1e-6 SOL grid** (`scorer/src/exit_engine.rs:454-465`), so a flow that rounds to
    /// 0 is 0 and the flow trigger reads it as `<= 0`.  The live book accumulates raw lamports
    /// (`book.rs:236-238`); the study's rows carry the rounded figures, and the two must decide
    /// alike (SPEC §8.3's "integer-for-integer" requirement, SPEC.md:559).
    pub fn flow_all_lam(&self) -> i128 {
        on_micro_sol_grid(self.buys_all_lam).saturating_sub(on_micro_sol_grid(self.sells_all_lam))
    }

    /// An empty (carried-forward) slot at `k` on the given reserves.
    pub fn carried(k: usize, vs_end: u64, vt_end: u64) -> SlotObs {
        let price = if vt_end == 0 { 0.0 } else { vs_end as f64 / vt_end as f64 };
        SlotObs {
            k,
            price_end: price,
            price_live: price,
            buys_all_lam: 0,
            sells_all_lam: 0,
            lead_sold_lam: 0,
            creator_sold_lam: 0,
            vs_end,
            vt_end,
            n_trades: 0,
            broken: vs_end == 0 || vt_end == 0,
        }
    }
}

/// Why the evaluator sold (SPEC §2; the shared code's `Reason`, `exit_engine.rs:470-483`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Scheduled,
    Deferred,
    LeadSell,
    CreatorSell,
    Timeout,
    FlowStop,
    Complete,
    Censored,
    /// §7.4's `Open --gap overlapping [entry_slot, now]--> Selling{GapUnknown}`: a live position
    /// whose window a gap crossed and whose lead/creator balances did not read back.  Shadow
    /// never reaches it — nothing of ours is on chain, so the window is `censored` instead
    /// (`Runtime::on_gap`).
    GapUnknown,
}

/// The evaluator's output at one slot boundary.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// keep the position; `overlay` names the overlay that extended it, `None` = before the tick
    Stay { overlay: Option<&'static str> },
    /// sell `tokens` of the position now, for `reason`
    Sell { tokens: u128, reason: Reason },
}

/// The little state the layered loop carries between boundaries (§8.2 step 3, `exit_engine.rs:536`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvalState {
    /// the whole position at the fill
    pub total: u128,
    /// what is still held
    pub remaining: u128,
    /// peak `price_live` since entry, seeded at `p_entry` and raised BEFORE the decision of the
    /// same slot (`exit_engine.rs:597-602`)
    pub peak: f64,
    /// one-green deferrals used (`overlay_green` allows one)
    pub deferrals: u32,
    /// the curve completed (a `CompleteEvent`, `BondingCurve.complete`, or a 6005 on our sell)
    pub complete: bool,
    /// where a `Base::Chain` stands (review batch 9); untouched by every other base
    pub chain: ChainState,
}

/// The state a `Base::Chain` carries between boundaries — the study's `ci, due, used, kref,
/// n_landed` (`tails_replay.py:77`).  All zero / `None` for every other base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChainState {
    /// the chunk that is due next
    pub ix: usize,
    /// the slot it is due at; `None` until the first look (= the first chunk's own slot)
    pub due: Option<usize>,
    /// deferrals THIS chunk has taken (the cap counts these)
    pub used: u32,
    /// the slot whose end price the condition compares against: the slot the previous chunk
    /// landed in, or — before any chunk landed — the slot before the first chunk first came due
    pub k_ref: Option<usize>,
    /// chunks that have landed
    pub landed: u32,
    /// deferrals over the whole position (the study's `n_def`)
    pub deferrals: u32,
}

impl EvalState {
    /// `peak` is compared against `SlotObs.price_live`, which is the pool price in UNITS of
    /// `p_entry` (`book.rs::SlotObsBuilder::on_trade`), so "seeded at `p_entry`" (SPEC §8.2,
    /// SPEC.md:539) is 1.0 in that unit — seeding it with the absolute price made `peak`
    /// unreachable and `overlay_flow`'s `price_live > stop × peak` always false.
    pub fn new(total: u128, p_entry: f64) -> EvalState {
        let peak = if p_entry > 0.0 { 1.0 } else { 0.0 };
        EvalState { total, remaining: total, peak, deferrals: 0, complete: false, chain: ChainState::default() }
    }
}

/// **The** exit rule (SPEC §8.2).  `obs[k]` is the last CLOSED slot; the call is made at that
/// boundary, and immediately on a protect event with the running slot's partial observation.
///
/// 1. interrupts (only when `spec.protect`): lead ≥ L, creator ≥ C in the last completed slot;
///    curve complete; `k ≥ timeout_k` — any one sells everything;
/// 2. the base: `Tick(t)` stays while `k < t`; `Ladder` sells the chunk due at `k`; `Chain`
///    (paper arms only) sells the chunk that is due unless its deferral holds it;
/// 3. at or after the tick, walk the enabled overlays — none says stay → SELL;
/// 4. the caller turns SELL into the §7.4 loop (live) or a `Sale` (paper).
pub fn evaluate(spec: &ExitSpecPinned, obs: &[SlotObs], k: usize, st: &mut EvalState) -> Verdict {
    // the LAST COMPLETED slot at or before `k`: the boundary that opens slot `k` carries the
    // observation of `k − 1` (the first SELL is sent at the first backbone frame of the tick
    // slot, `program/SPEC_CORE.md:267`), while a paper/protect call made inside `k` carries `k`
    let here = obs.iter().rev().find(|o| o.k <= k);
    // the peak is raised before this slot's decision
    if let Some(o) = here {
        if o.price_live > st.peak {
            st.peak = o.price_live;
        }
    }
    // ---- 1. interrupts
    if spec.protect {
        if let Some(o) = here {
            if o.lead_sold_lam >= spec.lead_sell_lam {
                return Verdict::Sell { tokens: st.remaining, reason: Reason::LeadSell };
            }
            if o.creator_sold_lam >= spec.creator_sell_lam {
                return Verdict::Sell { tokens: st.remaining, reason: Reason::CreatorSell };
            }
        }
        if st.complete {
            return Verdict::Sell { tokens: st.remaining, reason: Reason::Complete };
        }
        if k >= spec.timeout_k {
            return Verdict::Sell { tokens: st.remaining, reason: Reason::Timeout };
        }
    }
    // ---- 2. the base
    match &spec.base {
        Base::Tick(t) => {
            if k < *t {
                return Verdict::Stay { overlay: None };
            }
        }
        Base::Ladder(chunks) => {
            let Some(pos) = chunks.iter().position(|(ck, _)| *ck == k) else {
                return Verdict::Stay { overlay: None };
            };
            let last = pos + 1 == chunks.len();
            // `unit = t_us // 100; chunk = unit × pct`, the study's own form (`exits.md:99`,
            // `tails_replay.py:74, 122-123`): the unit is floored FIRST, then multiplied.  The
            // last chunk sells whatever is left, so nothing is stranded by the flooring.
            let tokens = if last { st.remaining } else { ((st.total / 100) * chunks[pos].1 as u128).min(st.remaining) };
            if tokens == 0 {
                return Verdict::Stay { overlay: None };
            }
            return Verdict::Sell { tokens, reason: Reason::Scheduled };
        }
        // Review batch 9 (2026-10-04) — the target's clock, `tails_replay.py:99-125` line for
        // line.  The rule reads the END price of the slot a chunk is due in, so it is decided
        // on the last CLOSED slot (`here`): in the study's replay that slot is `k` itself; at a
        // live boundary it is `k − 1`, and the sale lands one slot after the study's — the
        // closed-data bracket of SPEC §8.3, with no lag added from chunk to chunk.  The chain
        // advances on the verdict: a paper sale lands in the slot it is decided for.
        Base::Chain { chunks, defer } => {
            let n = chunks.len();
            let Some(o) = here else {
                return Verdict::Stay { overlay: None };
            };
            let kk = o.k;
            let ci = st.chain.ix;
            if ci >= n {
                return Verdict::Stay { overlay: None };
            }
            let due = st.chain.due.unwrap_or(chunks[0].0);
            if kk < due {
                return Verdict::Stay { overlay: None };
            }
            // "the price test anchors on the previous landed chunk (first chunk: the slot
            // before)" — set when the first chunk first comes due, never moved by its deferrals
            if st.chain.used == 0 && st.chain.landed == 0 {
                st.chain.k_ref = kk.checked_sub(1);
            }
            if defer.cap.is_none_or(|cap| st.chain.used < cap) {
                let held = st.chain.k_ref.and_then(|r| obs.iter().rev().find(|p| p.k == r)).is_some_and(|r| defer.holds(o.vs_end, o.vt_end, r.vs_end, r.vt_end));
                if held {
                    // on the horizon a hold has nowhere to go: no deferral is counted and the
                    // caller censors the position there (`tails_replay.py:116-120`: `to` is
                    // clamped to `hz`, `to > k` fails, `censored = 1`)
                    if kk >= spec.timeout_k {
                        return Verdict::Stay { overlay: Some("defer") };
                    }
                    // re-evaluated one tick later; a tick past the horizon is never reached,
                    // and the caller censors the position there (the study's `censored = 1`)
                    st.chain.used += 1;
                    st.chain.deferrals += 1;
                    st.chain.due = Some(kk + chain_tick(chunks, ci));
                    return Verdict::Stay { overlay: Some("defer") };
                }
            }
            let reason = if st.chain.used > 0 { Reason::Deferred } else { Reason::Scheduled };
            // the last chunk sells the rest, and so does any chunk that comes due at the
            // horizon (`if last or k >= hz`, the horizon being the spec's timeout)
            if ci + 1 == n || kk >= spec.timeout_k {
                st.chain.ix = n;
                return Verdict::Sell { tokens: st.remaining, reason };
            }
            let tokens = ((st.total / 100) * chunks[ci].1 as u128).min(st.remaining);
            st.chain.k_ref = Some(kk);
            st.chain.landed += 1;
            st.chain.ix = ci + 1;
            st.chain.used = 0;
            st.chain.due = Some(kk + chain_gap(chunks, ci + 1));
            if tokens == 0 {
                return Verdict::Stay { overlay: None };
            }
            return Verdict::Sell { tokens, reason };
        }
    }
    // ---- 3. the overlays, in order; an overlay can only EXTEND
    if let (Some((cap, stop)), Some(o)) = (spec.overlay_flow, here) {
        if o.flow_all_lam() > 0 && k < cap && o.price_live > stop * st.peak {
            return Verdict::Stay { overlay: Some("flow") };
        }
    }
    if let (Some(ratio), Some(o)) = (spec.overlay_green, here) {
        let prev = obs.iter().rev().find(|p| p.k < o.k).map(|p| p.price_end);
        if st.deferrals == 0 {
            if let Some(prev) = prev {
                if prev > 0.0 && o.price_end >= ratio * prev {
                    st.deferrals += 1;
                    return Verdict::Stay { overlay: Some("green") };
                }
            }
        }
    }
    // ---- 4. nothing extended it
    Verdict::Sell { tokens: st.remaining, reason: Reason::Scheduled }
}

// ------------------------------------------------------------------ §7.4 the sell loop

/// The sell loop's cadence (`program/SPEC.md:941-948`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// one send per slot boundary
    Fast,
    /// one send every `sell_retry_slow_interval_slots` — **the slow phase has no end**
    Slow,
}

/// Why a position is paused.  Every variant means: **no further automatic send of any form**;
/// the operator repairs the cause and resumes the position through the book (it never leaves it,
/// and the orphan sweep keeps seeing it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    /// the HALT file
    Operator,
    /// `215 TokenAccountFrozen`: a frozen SPL account is unsellable by any template
    Frozen215,
    /// a persistent code at `sell_keep_amm` (225 / 226 / 224 / 204 / 213 / 221 / 222)
    AmmPersistent,
    /// AMM `6053` with a remainder ≤ 1,000 base units: dust, written off
    Dust6053,
    /// OUR code at `sell_keep` (201 / 202 / 203 / 204 / 213 / 221 / 222): the transaction we
    /// built is wrong — `program/SPEC_CORE.md:308`, `docs/DECISIONS.md` 43
    TemplateBug(u32),
    /// the coin has no pump bonding curve (the chain answered "absent"): no template can sell it —
    /// an airdropped token the old orphan rule booked (review F6, 2026-10-03)
    NoCurve,
}

/// A position's state (SPEC §2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PosState {
    Open,
    Selling,
    SellingAmm,
    Closed { slot: u64, sol_out: u64 },
    Paused { why: PauseReason },
}

/// The per-position loop state (SPEC §2 `SellLoop`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SellLoop {
    /// landed `6003` (curve) / `6004` (AMM) count — the ONLY thing that widens the allowance
    pub n6003: u32,
    pub sends: u32,
    pub phase: Phase,
    pub template: Template,
    pub next_send_slot: u64,
    pub allowance_bps: u32,
    /// a `CloseAccount` error reverted the sell: the next send goes without the close
    pub close_dropped: bool,
    /// two consecutive 6003 raise alarm 1
    pub consecutive_6003: u32,
}

impl SellLoop {
    /// A loop that has decided to sell at `tick_slot`: the first SELL goes out no earlier than
    /// the first backbone frame of that slot (`program/SPEC_CORE.md:267`).
    pub fn start(tick_slot: u64) -> SellLoop {
        SellLoop {
            n6003: 0,
            sends: 0,
            phase: Phase::Fast,
            template: Template::Sell,
            next_send_slot: tick_slot,
            allowance_bps: 0,
            close_dropped: false,
            consecutive_6003: 0,
        }
    }

    /// The allowance of the next send: `a = min(sell + n6003 × widen, cap)` (§6.2).  `None`
    /// (provisional) prices the floor at the net exactly.
    pub fn allowance(&self, keys: &EngineKeysPinned) -> crate::templates::SellAllowance {
        crate::templates::SellAllowance {
            sell_slippage_bps: keys.sell_slippage_bps,
            widen_bps: keys.sell_slippage_widen_bps,
            cap_bps: keys.sell_slippage_cap_bps,
            n6003: self.n6003,
        }
    }
}

/// What the loop wants done after one event.  Several may be returned in order.
#[derive(Debug, Clone, PartialEq)]
pub enum LoopStep {
    /// build and multicast one copy of `template` at `slot`
    Send { template: Template, slot: u64 },
    /// the position ends here
    Close { slot: u64, sol_out: u64 },
    /// stop the lane: no further automatic send of any form
    Pause(PauseReason),
    /// §7.4 / §5.2 214: reconcile from the book, never from the code
    Reconcile214,
    /// the account is empty: recover the rent with a SWEEP
    Sweep,
    /// the venue moved to PumpSwap
    SwitchToAmm,
    /// refresh the AMM `GlobalConfig` and re-pick the buyback recipient; the position stays open
    RefreshAmmConfig,
    /// re-read the confirmed balance before the next send (FALLBACK 6023)
    RefreshAmount,
    Alarm { level: u8, what: &'static str },
    /// nothing to do
    Idle,
}

/// The kill-switch state the loop reads (§9.4): 0 running, 1 KILL (no new intents, sells
/// continue), 2 HALT (also no sells: positions are paused).
pub const KILL_NONE: u8 = 0;
pub const KILL_KILL: u8 = 1;
pub const KILL_HALT: u8 = 2;

/// One slot boundary while a sell loop is running: does it send now?
///
/// Fast phase — one send at every boundary while no sell of ours has landed.  Slow phase — one
/// send every `sell_retry_slow_interval_slots`.  HALT stops every sell; KILL does not.
pub fn on_boundary(loop_: &mut SellLoop, state: PosState, slot: u64, keys: &EngineKeysPinned, kill_state: u8, failed_cap_breached: bool) -> Vec<LoopStep> {
    let mut out = Vec::new();
    if !matches!(state, PosState::Selling | PosState::SellingAmm) {
        return out;
    }
    if kill_state >= KILL_HALT {
        out.push(LoopStep::Pause(PauseReason::Operator));
        return out;
    }
    if slot < loop_.next_send_slot {
        return out;
    }
    // the failed-copy budget is the ONE automatic brake besides the Paused rows (§5 step 9)
    if (loop_.sends >= keys.sell_retry_max_attempts || failed_cap_breached) && loop_.phase == Phase::Fast {
        loop_.phase = Phase::Slow;
        out.push(LoopStep::Alarm { level: 2, what: "sell loop: slow phase" });
    }
    let template = loop_.template;
    loop_.sends += 1;
    loop_.next_send_slot = match loop_.phase {
        Phase::Fast => slot + 1,
        Phase::Slow => slot + keys.sell_retry_slow_interval_slots.max(1),
    };
    if loop_.phase == Phase::Slow {
        out.push(LoopStep::Alarm { level: 2, what: "sell loop: slow send" });
    }
    out.push(LoopStep::Send { template, slot });
    out
}

/// One landed / not-included outcome of a sell copy → the loop's next move (SPEC §7.4).
///
/// `tokens_confirmed` is the book's confirmed balance (the TradeEvent's `token_amount`, else a
/// `getAccountInfo(seeded)` read — never a projection); `remainder` is `balance − keep`, which
/// the ambiguous AMM 6053 row needs.
pub fn on_outcome(loop_: &mut SellLoop, action: &BotAction, tokens_confirmed: bool, remainder: u64, slot: u64, sol_out: u64) -> Vec<LoopStep> {
    let mut out = Vec::new();
    match action {
        BotAction::SellLanded => {
            out.push(LoopStep::Close { slot, sol_out });
            return out;
        }
        BotAction::NextSend => {
            // non-inclusion: the allowance does NOT widen (nothing on chain said the price moved)
            loop_.consecutive_6003 = 0;
        }
        BotAction::RePriceWiden => {
            loop_.n6003 += 1;
            loop_.consecutive_6003 += 1;
            if loop_.consecutive_6003 >= 2 {
                out.push(LoopStep::Alarm { level: 1, what: "two consecutive 6003" });
            }
        }
        BotAction::PauseTemplateBug { code, alarm } => {
            out.push(LoopStep::Alarm { level: *alarm, what: "template bug at sell_keep: no further send" });
            out.push(LoopStep::Pause(PauseReason::TemplateBug(*code)));
            return out;
        }
        BotAction::PauseFrozen215 => {
            out.push(LoopStep::Alarm { level: 4, what: "215: the token account is frozen" });
            out.push(LoopStep::Pause(PauseReason::Frozen215));
            return out;
        }
        BotAction::PauseAmmPersistent => {
            out.push(LoopStep::Alarm { level: 4, what: "amm: a persistent code, no further send" });
            out.push(LoopStep::Pause(PauseReason::AmmPersistent));
            return out;
        }
        BotAction::PauseDust6053 => {
            out.push(LoopStep::Alarm { level: 4, what: "amm 6053: dust remainder written off" });
            out.push(LoopStep::Pause(PauseReason::Dust6053));
            return out;
        }
        BotAction::AmmBuybackRejected => {
            // the code alone is ambiguous: the resolver decides on the remainder
            let resolved = crate::classify::resolve_amm_buyback_rejected(remainder);
            return on_outcome(loop_, &resolved, tokens_confirmed, remainder, slot, sol_out);
        }
        BotAction::RefreshAmmConfig { alarm } => {
            out.push(LoopStep::RefreshAmmConfig);
            out.push(LoopStep::Alarm { level: *alarm, what: "amm 6053: buyback recipients moved" });
        }
        BotAction::SwitchToAmm => {
            loop_.template = Template::AmmSell;
            out.push(LoopStep::SwitchToAmm);
            out.push(LoopStep::Alarm { level: 5, what: "6005: the curve completed" });
            return out;
        }
        BotAction::Reconcile214 => {
            out.push(LoopStep::Reconcile214);
            return out;
        }
        BotAction::Sweep223 => {
            out.push(LoopStep::Sweep);
            out.push(LoopStep::Alarm { level: 4, what: "223: balance ≤ keep, sweeping" });
            return out;
        }
        BotAction::DropClose => {
            loop_.close_dropped = true;
            out.push(LoopStep::Alarm { level: 4, what: "close_account reverted the sell" });
        }
        BotAction::FallbackAfterPoolCheck => {
            loop_.template = Template::Fallback;
            out.push(LoopStep::Alarm { level: 4, what: "non-Custom error at our index: fallback" });
        }
        BotAction::OperatorCheck { alarm } => {
            out.push(LoopStep::Alarm { level: *alarm, what: "account-list code: operator check" });
        }
        BotAction::RefreshAmount => {
            out.push(LoopStep::RefreshAmount);
        }
        BotAction::Alarm { level, what } => {
            out.push(LoopStep::Alarm { level: *level, what });
        }
        other => {
            let _ = other;
            out.push(LoopStep::Alarm { level: 4, what: "unexpected action at a sell" });
        }
    }
    // sends 1 and 2 are `sell_keep`; from send 3 on the FALLBACK whenever the amount is
    // confirmed (`program/SPEC.md:938-939`) — never for a template-bug code, which paused above
    if loop_.sends >= 2 && tokens_confirmed && loop_.template == Template::Sell {
        loop_.template = Template::Fallback;
    }
    if out.is_empty() {
        out.push(LoopStep::Idle);
    }
    out
}

/// A gap overlapping `[entry_slot, now]` of an open position (§7.4): SELL unless, before the next
/// boundary, the lead's and the creator's token balances read back at or above their last
/// pre-gap values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapVerdict {
    /// the balances held: the position resumes
    Resume,
    /// sell now; the reason on the row is `GapUnknown`
    SellUnknown,
}

pub fn on_gap(lead_balance_now: Option<u64>, lead_balance_pre: u64, creator_balance_now: Option<u64>, creator_balance_pre: u64) -> GapVerdict {
    match (lead_balance_now, creator_balance_now) {
        (Some(l), Some(c)) if l >= lead_balance_pre && c >= creator_balance_pre => GapVerdict::Resume,
        _ => GapVerdict::SellUnknown,
    }
}

// ------------------------------------------------------------------ §7.2 / §7.3 the intent

/// The intent state machine of SPEC §7.2 (the nonce account is the ground truth).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentPhase {
    Built,
    Sent,
    Opened { slot: u64 },
    Dead { why: String },
    Reclaiming { since_slot: u64 },
}

/// What the close-out learnt about the nonce account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonceNow {
    /// still `N`: no copy of this intent was ever included
    Unchanged,
    /// changed by our RECLAIM signature
    ChangedByReclaim,
    /// changed by one of the intent's copy signatures
    ChangedByCopy,
    /// changed, but by a signature we do not recognise (a stream gap hid which)
    ChangedUnknown,
}

/// One copy's status from `getSignatureStatuses` (§7.3 step 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyStatus {
    Landed { slot: u64 },
    Failed,
}

/// What the close-out wants done next (§7.3).  Every RPC named here is, in shadow, RECORDED as a
/// kind-5 record with `shadow_simulated: true` and **not sent** (§7.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseStep {
    ReadNonce,
    SendReclaim,
    /// nothing changed for `reclaim_wait_slots`: re-send the SAME bytes (idempotent)
    ResendReclaim,
    PollStatuses,
    /// zero statuses while the nonce moved: never "dead" on silence — poll again
    PollStatusesAgain,
    /// the last resort after `reclaim_wait_slots` of zero statuses: the seeded account decides
    ReadSeeded,
    Opened { slot: u64 },
    Dead { why: &'static str },
    Alarm { level: u8, what: &'static str },
    Wait,
}

/// The nonce close-out (SPEC §7.3, `program/SPEC.md:857-880`).  It never concludes "dead" from
/// silence: only the nonce account, a signature status or the seeded account decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseOut {
    pub since_slot: u64,
    /// slots waited since the last RECLAIM send
    pub waited: u64,
    /// how many status polls returned nothing while the nonce had moved
    pub empty_polls: u64,
    pub reclaim_sent: bool,
    /// review F3 (2026-10-03): the read in flight is this close-out's own nonce read — only its
    /// reply steps the close-out (a read `nonce_back` asked for an intent since resolved never does)
    #[serde(default)]
    pub nonce_read: bool,
    /// review F1: an empty status poll is asked again at the NEXT boundary — one ask a slot, never
    /// inside its own reply at the RPC's pace
    #[serde(default)]
    pub poll_due: bool,
    /// review F1: fetches of the landed copy's fill that failed or came back empty; at
    /// `runtime::live::FILL_FETCH_MAX` the seeded account's balance books the position
    #[serde(default)]
    pub fetch_failures: u32,
    /// the slot a status (or the copy's own frame) says the copy landed in; 0 = not known
    #[serde(default)]
    pub landed_slot: u64,
}

impl CloseOut {
    pub fn new(since_slot: u64) -> CloseOut {
        CloseOut { since_slot, waited: 0, empty_polls: 0, reclaim_sent: false, nonce_read: false, poll_due: false, fetch_failures: 0, landed_slot: 0 }
    }

    /// Step 1 → 2: the clock passed the deadline (or the operator cancelled early).
    pub fn on_deadline(&mut self) -> CloseStep {
        CloseStep::ReadNonce
    }

    /// Steps 2 and 4: what the nonce account says.
    pub fn on_nonce(&mut self, now: NonceNow) -> CloseStep {
        match now {
            NonceNow::Unchanged => {
                if !self.reclaim_sent {
                    self.reclaim_sent = true;
                    self.waited = 0;
                    CloseStep::SendReclaim
                } else {
                    CloseStep::Wait
                }
            }
            NonceNow::ChangedByReclaim => CloseStep::Dead { why: "reclaimed" },
            NonceNow::ChangedByCopy | NonceNow::ChangedUnknown => CloseStep::PollStatuses,
        }
    }

    /// Step 4's timer: nothing changed for `reclaim_wait_slots` → re-send the same bytes.
    pub fn on_slot(&mut self, reclaim_wait_slots: u64) -> CloseStep {
        if !self.reclaim_sent {
            return CloseStep::Wait;
        }
        self.waited += 1;
        if self.waited >= reclaim_wait_slots {
            self.waited = 0;
            CloseStep::ResendReclaim
        } else {
            CloseStep::Wait
        }
    }

    /// Step 5: at most one copy has a status (the nonce admits one landing).  **Zero statuses
    /// while the nonce moved** keeps the intent `Reclaiming` and re-polls; after
    /// `reclaim_wait_slots` polls it alarms and the seeded account decides.
    pub fn on_statuses(&mut self, statuses: &[CopyStatus], reclaim_wait_slots: u64) -> CloseStep {
        if let Some(CopyStatus::Landed { slot }) = statuses.iter().find(|s| matches!(s, CopyStatus::Landed { .. })) {
            return CloseStep::Opened { slot: *slot };
        }
        if statuses.iter().any(|s| matches!(s, CopyStatus::Failed)) {
            return CloseStep::Dead { why: "copy failed" };
        }
        self.empty_polls += 1;
        if self.empty_polls >= reclaim_wait_slots {
            CloseStep::ReadSeeded
        } else {
            CloseStep::PollStatusesAgain
        }
    }

    /// The last resort: the seeded token account exists with tokens → opened; absent → dead.
    /// Exists EMPTY → dead too (review F1, 2026-10-03): the BUY landed and its tokens are gone —
    /// the runtime alarms for the operator; an alarm alone left the close-out waiting for ever,
    /// holding an open-position slot for the run.
    pub fn on_seeded(&mut self, balance: Option<u64>, slot: u64) -> CloseStep {
        match balance {
            Some(b) if b > 0 => CloseStep::Opened { slot },
            Some(_) => CloseStep::Dead { why: "seeded account empty" },
            None => CloseStep::Dead { why: "seeded account absent" },
        }
    }

    /// Step 6: a gap over `[trigger_slot, deadline_slot + 1]` is not evidence — steps 2 and 5 run
    /// before ANY transition.
    pub fn on_gap(&mut self) -> [CloseStep; 2] {
        [CloseStep::ReadNonce, CloseStep::PollStatuses]
    }
}

#[cfg(test)]
#[path = "exit_loop_tests.rs"]
mod tests;
