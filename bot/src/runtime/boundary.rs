//! The slot boundary and everything it drives (SPEC §7.4, §8.2, §8.3, §9.4): the operator's
//! HALT, the `tokens_confirmed` promotion of §7.1, the exit evaluation of every open position,
//! and the settlement of the paper sales sent into the slot that just ended.
//!
//! Split out of `runtime/mod.rs` to keep every file under the 900-line rule; it is the same
//! `impl Runtime`.

use std::sync::atomic::Ordering;

use crate::exit_loop::{evaluate, PosState, Verdict};
use crate::metrics::Event as MetricsEvent;
use crate::templates::{price_sell, SellAllowance};

use super::{live_reserves, reason_name, PendingSale, Runtime};

impl Runtime {

    /// Paper P&L closed in the last `window_ns` before `unix_ns` (§9.2's "per hour/day").
    pub fn pnl_window_sol(&self, unix_ns: u64, window_ns: u64) -> f64 {
        self.pnl_hist.iter().filter(|(t, _)| unix_ns.saturating_sub(*t) <= window_ns).map(|(_, p)| *p).sum()
    }

    /// HALT is on (§9.4, §7.4 row "any --HALT file--> Paused (operator)"): every live position is
    /// paused and NOTHING else runs this boundary — no evaluation, no build, no send.
    fn enter_halt(&mut self) {
        if self.halted {
            return;
        }
        self.halted = true;
        let live: Vec<u64> = self
            .book
            .positions
            .iter()
            .filter(|p| matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm))
            .map(|p| p.id)
            .collect();
        for id in &live {
            if let Some(p) = self.book.position_mut(*id) {
                self.halted_ids.push((*id, p.state));
                p.state = PosState::Paused { why: crate::exit_loop::PauseReason::Operator };
            }
        }
        self.counters.positions_halted += live.len() as u64;
        let _ = self.metrics.push(MetricsEvent::Alarm {
            level: 2,
            code: "halt".into(),
            text: format!("HALT: {} positions paused, no sell of any kind while the file is there", live.len()),
            position: None,
        });
    }

    /// The HALT file is gone: exactly the positions HALT paused resume where they were.
    fn leave_halt(&mut self) {
        if !self.halted {
            return;
        }
        self.halted = false;
        let restore = std::mem::take(&mut self.halted_ids);
        let n = restore.len();
        let shadow = self.cfg.shadow;
        for (id, was) in restore {
            // review F2 (2026-10-03): the own-transaction feed keeps running under HALT, so a live
            // sell's verdict can be consumed DURING it (the paused position takes no change and
            // the intent is gone): restored `Selling` with no intent behind it, the position was
            // never sold again — the boundary sends nothing for a `Selling` one and nothing
            // re-arms it.  It resumes `Open` instead, and the next boundary sends again.
            let sell_listed = self.live.sent.iter().any(|s| matches!(&s.kind, super::SentKind::Sell { position_id, .. } if *position_id == id));
            if let Some(p) = self.book.position_mut(id) {
                if matches!(p.state, PosState::Paused { why: crate::exit_loop::PauseReason::Operator }) {
                    p.state = match was {
                        PosState::Selling | PosState::SellingAmm if !shadow && !p.paper && !sell_listed => PosState::Open,
                        other => other,
                    };
                }
            }
        }
        let _ = self.metrics.push(MetricsEvent::Alarm {
            level: 5,
            code: "halt_cleared".into(),
            text: format!("HALT cleared: {n} positions resumed"),
            position: None,
        });
    }

    /// §7.1: the BUY's `tokens` are confirmed when the entry slot has CLOSED without a `broken`
    /// flag.  (Live: the backbone `TradeEvent`'s `token_amount`, else `getAccountInfo(seeded)` —
    /// never a projection, `program/SPEC.md:939-940`.)
    fn confirm_tokens(&mut self, slot: u64) {
        let pend: Vec<u64> = self
            .book
            .positions
            .iter()
            .filter(|p| !p.tokens_confirmed && !matches!(p.state, PosState::Closed { .. }) && slot > p.entry_slot)
            .map(|p| p.id)
            .collect();
        for id in pend {
            let ok = match self.book.obs.get(&id) {
                Some(b) => b.closed().first().map(|o| o.k == 0 && !o.broken).unwrap_or(false),
                None => false,
            };
            if ok {
                if let Some(p) = self.book.position_mut(id) {
                    p.tokens_confirmed = true;
                }
            }
        }
    }

    /// One slot boundary on the backbone (SPEC §7.4, §8.2): close the accumulators through the
    /// slot that just ended, settle the sales that were sent into it, then evaluate every open
    /// position for the slot that is opening.
    /// The slow phase's bound (2026-09-22): at one send per `sell_retry_slow_interval_slots`
    /// (10 slots ≈ 4 s) this is ~7 minutes of trying before the operator is called.
    pub const SLOW_PHASE_MAX_SENDS: u32 = 100;

    /// The stall watchdog's boundary (2026-09-22): one slot past the last boundary, on the wall
    /// clock, while every feed is silent and a live position is open — so the exit loop still
    /// decides and the sell still goes out (on the last blockhash younger than
    /// `MAX_BLOCKHASH_AGE_SLOTS`, or a fresh one if the RPC answers).  Ticking slower than real
    /// slots keeps the synthetic count behind the chain, so real boundaries resume cleanly.
    pub fn tick_boundary(&mut self, unix_ns: u64) {
        if self.cfg.shadow {
            return;
        }
        let next = self.last_boundary_slot + 1;
        self.on_slot_boundary(next, unix_ns);
    }

    pub fn on_slot_boundary(&mut self, slot: u64, unix_ns: u64) {
        if slot <= self.last_boundary_slot {
            return;
        }
        self.last_boundary_slot = slot;
        // §9.4 / §7.4: `<out_dir>/HALT` is "also no sells; positions Paused".  The operator's
        // emergency brake must be read HERE, on the one path that evaluates, builds, signs and
        // sends SELL intents — `decide.rs` only blocks new BUYs (KILL).  HALT is checked before
        // the accumulators close, so a halted run makes no move of any kind.
        if self.kill.load(Ordering::Relaxed) >= crate::metrics::KILL_HALT {
            self.enter_halt();
            return;
        }
        self.leave_halt();
        self.book.close_slots_through(slot);
        // §8.3: the paper arms' accumulators close on the same boundary, and a position whose
        // horizon (k = 90) is complete is valued and written here
        self.paper.on_slot_boundary(slot);
        // (C) DECISIONS 49(b): a discarded trigger's late-default paper entry is priced on the END
        // of its own slot — the latest fill the measurement covers (−0.0037 per SOL at win 0.30)
        self.open_late_defaults(slot);
        // §7.1: `tokens_confirmed = true` when the entry slot closes without a `broken` flag.
        // It is what §7.4's "sends ≥ 2 and tokens_confirmed → Fallback" and §7.3 step 5's
        // 214(b) branch key on; without a writer both can never fire.
        self.confirm_tokens(slot);
        self.settle_pending(slot, unix_ns);
        let open: Vec<(u64, u64, usize)> = self
            .book
            .positions
            .iter()
            .filter(|p| matches!(p.state, PosState::Open | PosState::Selling))
            .map(|p| (p.id, p.entry_slot, p.class_ix))
            .collect();
        for (id, entry_slot, _) in open {
            if slot <= entry_slot {
                continue;
            }
            let k = (slot - entry_slot) as usize;
            let (spec, closed) = {
                let Some(p) = self.book.positions.iter().find(|p| p.id == id) else { continue };
                let Some(b) = self.book.obs.get(&id) else { continue };
                (p.exit.clone(), b.closed().to_vec())
            };
            let Some(st) = self.book.eval.get_mut(&id) else { continue };
            let verdict = evaluate(&spec, &closed, k, st);
            match verdict {
                Verdict::Stay { .. } => {}
                Verdict::Sell { tokens, reason } => {
                    // live (2026-09-21): a position whose sell is on the wire waits for the
                    // chain's verdict (`live.rs`); a failed or lost sell returns it to `Open`,
                    // and the next boundary lands here again — `sell_retry_max_attempts` bounds
                    // the sends, after which the position is paused for the operator (§7.4)
                    if !self.cfg.shadow {
                        let Some(p) = self.book.positions.iter().find(|p| p.id == id) else { continue };
                        if matches!(p.state, PosState::Selling | PosState::SellingAmm) {
                            continue;
                        }
                        // review F6 (2026-10-03): a coin the cache does not hold cannot be priced or
                        // built — `build_sell` returned `None` silently, every slot.  Counted; the
                        // position stays `Open` while the curve read it waits on (or the next orphan
                        // sweep's) brings the coin in, or says there is none (`recovery.rs`)
                        if self.cache.get(&p.mint).is_none() {
                            self.note_refusal("sell_no_curve");
                            continue;
                        }
                        // SPEC §5.2 (restored by the 2026-09-22 audit — the earlier "two sends
                        // then pause" stranded tokens): the FAST phase is one send per boundary
                        // for `sell_retry_max_attempts`; then the SLOW phase, one send every
                        // `sell_retry_slow_interval_slots` on a fresh blockhash with the widened
                        // allowance, bounded at `SLOW_PHASE_MAX_SENDS` before the operator is
                        // called — a persistent code (6005 complete, 215 frozen, 6053 dust) pauses
                        // at once in `live.rs`
                        let (sends, max, slow_every, next) = (p.sell.sends, p.keys.sell_retry_max_attempts, p.keys.sell_retry_slow_interval_slots, p.sell.next_send_slot);
                        if sends >= max + Self::SLOW_PHASE_MAX_SENDS {
                            if let Some(p) = self.book.position_mut(id) {
                                p.state = PosState::Paused { why: crate::exit_loop::PauseReason::Operator };
                            }
                            self.counters.positions_paused += 1;
                            let _ = self.metrics.push(crate::metrics::Event::Alarm { level: 4, code: "sell_retries_exhausted".into(), text: format!("position {id}: {sends} sends, none landed — paused for the operator"), position: Some(id) });
                            continue;
                        }
                        if sends >= max && slot < next {
                            continue; // slow phase: not this slot
                        }
                        if sends >= max {
                            if let Some(p) = self.book.position_mut(id) {
                                p.sell.phase = crate::exit_loop::Phase::Slow;
                                p.sell.next_send_slot = slot + slow_every.max(1);
                            }
                        }
                    }
                    if let Some(p) = self.book.position_mut(id) {
                        if matches!(p.state, PosState::Open) {
                            p.state = PosState::Selling;
                        }
                    }
                    let intent_id = self.build_sell(id, slot, tokens, k, reason_name(reason));
                    if self.cfg.shadow {
                        self.pending.push(PendingSale { position_id: id, slot, k, tokens, reason, intent_id: intent_id.unwrap_or(0) });
                    } else if intent_id.is_none() {
                        // nothing went out (no blockhash, a refusal): back to Open for the next slot
                        if let Some(p) = self.book.position_mut(id) {
                            p.state = PosState::Open;
                        }
                    }
                    *self.counters.loop_transitions.entry(format!("sell:{}", reason_name(reason))).or_insert(0) += 1;
                }
            }
        }
        // live: deadlines, close-outs, sell verdict windows
        self.live_boundary(slot);
    }

    /// A paper sale sent into slot `s` lands inside it and is priced on its END reserves (§7.1).
    fn settle_pending(&mut self, slot: u64, unix_ns: u64) {
        let ready: Vec<PendingSale> = self.pending.iter().copied().filter(|p| p.slot < slot).collect();
        self.pending.retain(|p| p.slot >= slot);
        for sale in ready {
            let Some(obs) = self.book.obs.get(&sale.position_id).and_then(|b| b.closed().iter().rev().find(|o| o.k <= sale.k).copied()) else {
                continue;
            };
            let Some(p) = self.book.positions.iter().find(|p| p.id == sale.position_id) else { continue };
            let (fee_bps, creator_bps, cashback_bps) = self.fee_bps_of(&p.mint, obs.vs_end, obs.vt_end);
            let allowance = SellAllowance { sell_slippage_bps: p.keys.sell_slippage_bps, widen_bps: p.keys.sell_slippage_widen_bps, cap_bps: p.keys.sell_slippage_cap_bps, n6003: 0 };
            let complete = self.cache.get(&p.mint).map(|c| c.complete).unwrap_or(false);
            // SPEC §8.3 (SPEC.md:550; `scorer/src/curve.rs:1644-1653`): the observed reserves are
            // the MARKET's — in shadow nothing of ours is on chain, so `vs_end_k/vt_end_k` never
            // contain our fill (`facts/exits.md:196`).  The sale is priced with our position put
            // back on the constant product: `vs_live = vs_end_k + s_net − out_gross`,
            // `vt_live = k_prod / vs_live`.  Without this the base swung with whether one
            // unrelated trade happened to follow our fill in its own slot.
            let (vs_live, vt_live) = live_reserves(obs.vs_end as u128, obs.vt_end as u128, p.s_net_lam, p.out_gross_lam);
            let censored = p.censored;
            let (sol_out, gross) = match price_sell((vs_live, vt_live), sale.tokens.min(u64::MAX as u128) as u64, fee_bps, creator_bps, cashback_bps, allowance) {
                Ok(q) => (q.net, q.gross),
                Err(_) => (0, 0),
            };
            if complete {
                // §8.3: the curve's frozen reserves still price `sol_replay`, but the live value
                // needs the PumpSwap pool, which Phase 2 does not model — the sale is flagged
                self.counters.sales_unpriced += 1;
            }
            let sol_in = p.sol_in;
            let id = p.id;
            let mint = p.mint;
            if let Some(p) = self.book.position_mut(id) {
                p.state = PosState::Closed { slot: sale.slot, sol_out };
                // every later chunk of the same position is priced on the curve THIS sale left
                p.out_gross_lam = p.out_gross_lam.saturating_add(gross);
            }
            self.book.closed += 1;
            self.counters.positions_closed += 1;
            *self.counters.sales_by_reason.entry(reason_name(sale.reason).to_string()).or_insert(0) += 1;
            // §8.3's P&L per position: proceeds − (size + the fixed costs of one round trip)
            let pnl = (sol_out as f64 - sol_in as f64) / 1e9 - 0.0011 - 0.000005 - 0.001005;
            // §3.4: a gap-voided window is NEVER priced into the run's figure.  It is reported
            // on its own line so the count is visible, never silently mixed in.
            if censored {
                self.counters.pnl_censored_sol += pnl;
            } else {
                self.counters.pnl_paper_sol += pnl;
                self.pnl_hist.push_back((unix_ns, pnl));
                while self.pnl_hist.front().map(|(t, _)| unix_ns.saturating_sub(*t) > 86_400_000_000_000).unwrap_or(false) {
                    self.pnl_hist.pop_front();
                }
            }
            self.book.obs.remove(&id);
            self.book.eval.remove(&id);
            let _ = self.metrics.push(MetricsEvent::Position {
                id,
                mint: mint.to_string(),
                state: "closed".into(),
                slot: sale.slot,
                tokens: sale.tokens.min(u64::MAX as u128) as u64,
                sol_in: sol_out,
                chunks_done: 1,
                paper: true,
            });
            let _ = sale.intent_id;
        }
    }
}
