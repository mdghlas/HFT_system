//! The verdicts on our landed-and-failed copies (review D1 / D2 / D3, 2026-10-03) — split out of
//! `runtime/live.rs`, which was past the 900-line rule, as `recovery.rs` was in batch 1.  The same
//! `Runtime`: a child module may reach its parent's private state.
//!
//! Every failed copy is read at its `(instruction index, code)` through `classify.rs` and the
//! intent's build-time `IndexMap` (`SentIntent::index_map`), never by the code alone: the live
//! path used to key on the code string, so `Custom(0)` from `InitializeAccount3` read as the
//! create's `AccountAlreadyInUse`, pump's curve 6004 read as slippage, our program's persistent
//! codes re-armed the sell loop, and a template bug at our guard stopped nothing.

use solana_signer::Signer;

use super::live::{error_code, SentIntent, SentKind};
use super::Runtime;
use crate::classify::BotAction;
use crate::exit_loop::{PauseReason, PosState};
use crate::metrics::Event as MetricsEvent;
use crate::streams::rpc::RpcMethod;
use crate::templates::IndexMap;

impl Runtime {
    /// The verdict on a SELL intent every live copy of which failed on chain, with the errors
    /// the copies reported (the `own` stream, or the status poll — 2026-09-22: the poll used to
    /// treat all-failed as "no status yet" and re-arm).  Review D3 (2026-10-03): each copy is read
    /// at its (instruction index, code) through `classify.rs` and the intent's build-time map.
    /// Review D1: the MOST SEVERE verdict across the copies decides, not the last to arrive, and
    /// our program's persistent codes stop the position instead of re-sending it ~100 times.
    /// All 214 at `sell_keep` = the account is gone = an earlier sell of ours closed it; 6003 (and
    /// the AMM's 6004) widen; our template-bug codes and pump's curve 6004
    /// (`MintDoesNotMatchBondingCurve`) pause with `TemplateBug(code)`; 215 pauses `Frozen215`;
    /// 6005 = the curve completed (pause for the PumpSwap sell by hand); 2006 = the curve's
    /// creator moved (re-read it, then send again); anything else re-arms.
    pub(super) fn sell_failed_verdict(&mut self, sent: SentIntent, slot: u64) {
        let SentKind::Sell { position_id, .. } = sent.kind else { return };
        let verdicts: Vec<(BotAction, String)> = sent.failed_errors.iter().map(|e| (classify_copy(sent.index_map.as_ref(), e), error_code(e))).collect();
        let all_214 = !verdicts.is_empty() && verdicts.iter().all(|(a, _)| *a == BotAction::Reconcile214);
        if all_214 {
            if let Some(p) = self.book.position_mut(position_id) {
                p.state = PosState::Closed { slot, sol_out: 0 };
            }
            self.book.obs.remove(&position_id);
            self.book.eval.remove(&position_id);
            self.counters.live.closed_externally += 1;
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 3, code: "closed_externally".into(), text: format!("position {position_id}: every sell copy found the token account gone (214) — closed by an earlier sell of ours or by hand; proceeds not booked, balance re-read"), position: Some(position_id) });
            self.write_live_line(serde_json::json!({ "event": "closed_externally", "position_id": position_id, "slot": slot }));
            self.ask_chain(RpcMethod::GetBalance { pubkey: self.hot.pubkey() });
            self.queue_book_write();
            return;
        }
        // review D1: the verdict that decides is the most severe across the copies (on a tie the
        // later copy's code names it) — a pause on one copy is never undone by a slippage that
        // arrived after it
        let Some((action, code)) = verdicts.into_iter().max_by_key(|(a, _)| sell_severity(a)) else { return };
        let mut paused: Option<(PauseReason, String)> = None;
        let mut refresh = None;
        // only a position still waiting on THIS kind of verdict moves; a closed one (an
        // earlier sell landed) or a paused one is never reopened by a failed copy
        if let Some(p) = self.book.position_mut(position_id).filter(|p| matches!(p.state, PosState::Selling | PosState::SellingAmm)) {
            match &action {
                BotAction::RePriceWiden => {
                    p.sell.n6003 += 1;
                    p.sell.consecutive_6003 += 1;
                    p.state = PosState::Open; // the boundary evaluates and sends again, wider
                }
                // OUR codes (and pump's curve 6004): the transaction we built is wrong — stop
                // the lane, alarm, no further send of any kind (`program/SPEC_CORE.md` §8,
                // DECISIONS 43); the operator repairs the template and resumes it in the book
                BotAction::PauseTemplateBug { code: c, .. } => {
                    paused = Some((PauseReason::TemplateBug(*c), format!("template bug: our sell was refused with {c} at slot {slot} — no further send; repair the template, then resume")));
                }
                BotAction::PauseAmmPersistent => {
                    paused = Some((PauseReason::AmmPersistent, format!("a persistent code at sell_keep_amm ({code}): no further send")));
                }
                // nothing can sell a frozen account (`program/SPEC_CORE.md` §8)
                BotAction::PauseFrozen215 => {
                    paused = Some((PauseReason::Frozen215, "215 TokenAccountFrozen: unsellable by any template".into()));
                }
                // the curve completed under us: the curve sell can never land again and
                // the PumpSwap exit is not built (SPEC §4.2c) — PAUSED for the operator,
                // the tokens sit in the seeded account, the sweep keeps seeing them
                BotAction::SwitchToAmm => {
                    paused = Some((PauseReason::AmmPersistent, "curve complete (6005): sell on PumpSwap by hand".into()));
                }
                // `creator_vault` seeds: the curve's creator moved (fee sharing) — the position
                // stays `Selling` (no send) until the curve is re-read, `live_boundary` times it out
                BotAction::OperatorCheck { .. } if code == "2006" => {
                    refresh = Some(p.mint);
                }
                _ => p.state = PosState::Open,
            }
            if let Some((why, _)) = &paused {
                p.state = PosState::Paused { why: *why };
            }
        }
        if let Some(mint) = refresh {
            self.live.creator_refresh.insert(position_id, slot);
            self.ask_chain(RpcMethod::GetAccountInfo { pubkey: crate::wire::bonding_curve(&mint) });
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 2, code: "creator_moved".into(), text: format!("position {position_id}: sell reverted 2006 (creator_vault seeds) at slot {slot} — the curve is re-read before the next send"), position: Some(position_id) });
            return;
        }
        match paused {
            Some((_, why)) => {
                self.counters.positions_paused += 1;
                let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "sell_paused".into(), text: format!("position {position_id}: {why}"), position: Some(position_id) });
            }
            None => {
                let _ = self.metrics.push(MetricsEvent::Alarm { level: rearm_alarm_level(&action), code: "sell_failed".into(), text: format!("position {position_id}: sell reverted with {code} at slot {slot}"), position: Some(position_id) });
            }
        }
    }

    /// Review D2 / D3 (2026-10-03): a landed-failed BUY copy, read at its (instruction index,
    /// code) through `classify.rs` and the intent's build-time map — never the code alone.  A
    /// template bug at OUR guard (213 / 215 / 216 / 201–204) or `AccountAlreadyInUse` at the
    /// seeded account's creation stops the buy lane (`program/SPEC_CORE.md` §8): every further buy
    /// would fail the same way and pay base + priority, and the failed-fee meter (0.15 SOL/h) was
    /// the only bound.  The stop is the KILL file with its reason (KILL blocks new BUYs, sells
    /// continue; the 100 ms file poller would overwrite a bare flag, and the file tells the
    /// operator why — the 2026-09-22 audit) and one alarm at the table's level 4.  `Custom(0)`
    /// from `InitializeAccount3` (the Token program's `NotRentExempt`) is a not-opened alarm, no
    /// longer a false `seeded_in_use`.  The routine verdicts (211 / 212 at the guard, 6042 at the
    /// buy) stay silent; the rest alarm at the table's level.  The intent is already dead.
    pub(super) fn buy_failed_verdict(&mut self, intent_id: u64, map: Option<&IndexMap>, slot: u64, err: &str) {
        let code = error_code(err);
        let alarm = |level: u8, text: String| MetricsEvent::Alarm { level, code: "buy_failed".into(), text, position: None };
        match classify_copy(map, err) {
            BotAction::StopBuyLane { alarm: level, audit_signatures } => {
                let cur = self.kill.load(std::sync::atomic::Ordering::Relaxed);
                self.kill.store(cur.max(crate::metrics::KILL_KILL), std::sync::atomic::Ordering::Relaxed);
                let (name, file, text) = if audit_signatures {
                    // two copies on different nonces, or a reused seed: never routine (§5.1 row)
                    ("seeded_in_use", format!("seeded_in_use: intent {intent_id} at slot {slot}\n"), format!("intent {intent_id}: AccountAlreadyInUse at slot {slot} — buys stopped, audit the copies"))
                } else {
                    ("guard_template_bug", format!("guard_template_bug: code {code} on intent {intent_id} at slot {slot}\n"), format!("intent {intent_id}: our guard returned {code} at slot {slot} — buys stopped, repair the template"))
                };
                let _ = std::fs::write(self.cfg.out_dir.join("KILL"), file);
                let _ = self.metrics.push(MetricsEvent::Alarm { level, code: name.into(), text, position: None });
            }
            BotAction::IntentDead { .. } | BotAction::NoChase => {}
            BotAction::NotOpenedAlarm { why } => {
                let _ = self.metrics.push(alarm(3, format!("intent {intent_id}: {why} ({code} at slot {slot})")));
            }
            BotAction::MarkMigratedNotOpened => {
                let _ = self.metrics.push(alarm(3, format!("intent {intent_id}: 6005 at the buy — the curve completed (slot {slot})")));
            }
            BotAction::RaiseCuLimit => {
                let _ = self.metrics.push(alarm(4, format!("intent {intent_id}: ComputationalBudgetExceeded at slot {slot} — raise landing.cu_limit_buy from measurement")));
            }
            BotAction::Alarm { level, what } => {
                let _ = self.metrics.push(alarm(level, format!("intent {intent_id}: {what} ({code} at slot {slot})")));
            }
            // a failure is never `Opened` / `VerdictByNonce`, and the sell rows cannot come from
            // a BUY's map
            _ => {}
        }
    }
}

/// Review D3 (2026-10-03): one failed copy's verdict — `classify.rs` on the intent's build-time
/// map at the error's instruction index.  An intent without its map (none is built that way)
/// reads as an index the map does not name.
fn classify_copy(map: Option<&IndexMap>, err: &str) -> BotAction {
    match map {
        Some(m) => crate::classify::classify_failed(m, err),
        None => BotAction::Alarm { level: 4, what: "unmapped index" },
    }
}

/// Review D1 (2026-10-03): how far a failed sell copy's verdict goes — the most severe across an
/// intent's copies decides.  A pause outranks every re-send: a template bug (the transaction we
/// built is wrong), then a frozen account (no template can sell it), then a completed curve (the
/// PumpSwap sale is by hand); then the account-list check (2006: the creator moved), the
/// slippage widening, any other re-send; 214 (the account is gone) acts only when EVERY copy says
/// it (`sell_failed_verdict`).
fn sell_severity(a: &BotAction) -> u8 {
    match a {
        BotAction::PauseTemplateBug { .. } | BotAction::PauseAmmPersistent => 6,
        BotAction::PauseFrozen215 => 5,
        BotAction::SwitchToAmm => 4,
        BotAction::OperatorCheck { .. } => 3,
        BotAction::RePriceWiden => 2,
        BotAction::Reconcile214 => 0,
        _ => 1,
    }
}

/// The alarm level of a sell verdict that re-arms the position: the table's own level where its
/// row names one (`exit_loop::on_outcome`'s for the close / non-`Custom` rows), else 1 — a
/// slippage, or a code that is not our program's.
fn rearm_alarm_level(a: &BotAction) -> u8 {
    match a {
        BotAction::Alarm { level, .. } => *level,
        BotAction::OperatorCheck { alarm } | BotAction::RefreshAmmConfig { alarm } => *alarm,
        BotAction::FallbackAfterPoolCheck | BotAction::DropClose | BotAction::Sweep223 => 4,
        _ => 1,
    }
}
