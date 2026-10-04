//! The BUY / SELL builders of the run-mode stage (bot/SPEC.md §6.1, §6.3, §7.1) — split out of
//! `runtime/mod.rs` to keep both files under the 900-line rule.  They are methods of the same
//! `Runtime`: a child module may reach its parent's private state, and the three entry points are
//! `pub(crate)` so `mod.rs` can call them.

use std::collections::{BTreeMap, BTreeSet};

use solana_pubkey::Pubkey;

use super::{ata, hex32, shadow_blockhash, AccountAtSlot, CopyLine, IntentLine, Runtime, V1_RECORD_LOADED_DATA_FALLBACK};
use crate::fee_rule::FeeDecision;
use crate::coin_addrs::CoinAddrs;
use crate::decide::CurveState;
use crate::detector::Trigger;
use crate::burst::burst_targets;
use crate::landing::{relay_targets, send_copies, SendStamps};
use crate::metrics::Event as MetricsEvent;
use crate::templates::{
    build_buy, build_sell, price_buy_with_reference, price_sell, Budget, BuyCopyBuilder, BuyParams, CopyFees, CurveCtx, GuardArgs, Recipients, SellAllowance,
    SellKind, SellParams, Signing, Template, Tip, TrackedAccounts, V1Config,
};
use crate::types::{EnvelopeKind, Lane, Lifetime};
use crate::wire::layout::Fees;
use crate::wire::{self};

/// What `accounts_at_slot` must synthesise for ONE intent (SPEC §10.11).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SynthAccounts {
    /// the reserves the transaction is priced on: `R1` on a BUY, `None` (the cache as it stands)
    /// on a SELL
    pub reserves: Option<(u64, u64)>,
    /// the guard's `(token_account, tracked_wallet, balance)` when `tracked_min > 0`
    pub tracked: Option<(Pubkey, Pubkey, u64)>,
}

impl Runtime {
    /// Builds, signs and "sends" one BUY, then opens the paper position (§6.1, §6.3, §7.1).
    pub(crate) fn build_buy(&mut self, t: &Trigger, curve: &CurveState, plan: &crate::decide::IntentPlan, now_slot: u64, reference: crate::guard_rule::GuardReference, tags: crate::runtime::LeadTags<'_>) -> Option<u64> {
        let side_sol_lamports = reference.side_sol_lamports;
        let Some(global) = self.global.clone() else {
            self.note_refusal("no_global");
            return None;
        };
        let Some(rent) = self.rent else {
            self.note_refusal("no_rent");
            return None;
        };
        let Some(token_program) = curve.token_program.or(t.token_program) else {
            self.note_refusal("no_token_program");
            return None;
        };
        let alloc = match self.landing.allocate(Template::Buy) {
            Ok(a) => a,
            Err(e) => {
                self.note_refusal(&format!("allocate:{e:?}"));
                return None;
            }
        };
        // The curve's OWN fee pair, which `on_trigger` has already filled from the live `FeeConfig`
        // tier when the entry came from a `CreateEvent` alone (`Runtime::with_fee_tier`) — so a
        // first-ever buy is never priced at zero fees, and `decide::project_r1` below reads the
        // same pair the price does (SPEC §5 item 6, §6.2).  `lp_bps` is 0 on the curve: the LP fee
        // is a PumpSwap term only (`wire/quote.rs`).
        let clamped_from = (plan.size_requested_lamports != plan.size_lamports).then_some(plan.size_requested_lamports);
        let fees = Fees { lp_bps: 0, protocol_bps: curve.fee_bps, creator_bps: curve.creator_fee_bps };
        // FAIL-CLOSED, added 2026-09-20.  Both fields zero means the tier is UNKNOWN, not free:
        // pump's own tiers are never both zero (the flat tier is 95/30, `wire/layout.rs` `FeeConfig`),
        // and `with_fee_tier` leaves them at zero only while the live `FeeConfig` is not cached.
        // Pricing a buy at zero fees makes `min_tokens_out` ~125 bps OPTIMISTIC, so the buy fails on
        // chain with `6042` and burns the priority fee — and the `min_tokens_out >= 1` assert that
        // `fees.rs` names as the backstop does NOT catch it, because the quote comes out too HIGH
        // rather than zero.  A SELL is deliberately not guarded this way: there the same error only
        // raises the floor, which `6003` and the allowance ladder already absorb, and refusing to
        // sell would strand a position (SPEC §7.4: the exit loop never ends while tokens remain).
        if curve.fee_bps == 0 && curve.creator_fee_bps == 0 {
            self.landing.abort(&alloc);
            self.note_refusal("fee_tier_unknown");
            return None;
        }
        // the SAME projection the decision row recorded (`decide::trigger_projection`)
        let trigger_buy = crate::decide::trigger_projection(t);
        // lane C: the dev buy has already taken its tokens out of the real reserves, so the
        // builder's `t_quote < real_token_reserves` assert must see what is LEFT
        // (`CurveCtx::for_launch`, `program/SPEC.md:606`)
        let r1 = crate::decide::project_r1(t, curve);
        let dev_buy_tokens = curve.r0().1.saturating_sub(r1.1).min(curve.real_token as u128) as u64;
        let real_token_reserves = if t.key.lane == Lane::C { curve.real_token.saturating_sub(dev_buy_tokens) } else { curve.real_token };
        let ctx = CurveCtx {
            mint: t.key.mint,
            mint_owner: token_program,
            creator: curve.creator,
            is_mayhem: curve.mayhem,
            is_cashback: curve.cashback,
            real_token_reserves,
            complete: curve.complete,
            // the reserves and the creator come from the coin's own `TradeEvent`s, which ARE the
            // curve's state after each trade — not from a launch seed [design]
            from_launch: t.key.lane == Lane::C,
        };
        // the lead's typical side-wallet volume is projected behind the trigger before the floor:
        // a fill behind the lead and its side wallets (the study's position 1) passes; a larger
        // crowd still reverts (2026-09-22, the A/B probes: the plain floor rejected all of them).
        // Step 3E: then the strangers the per-lead rule admits (`guard_rule.rs`); both are 0
        // under the config's `tight`, which is `price_buy` to the byte.
        let (pricing, t_quote_p1) = match price_buy_with_reference(curve.r0(), trigger_buy, side_sol_lamports, reference.strangers_sol_lamports, plan.size_lamports, fees, plan.keys.buy_slippage_bps) {
            Ok(p) => p,
            Err(e) => {
                self.landing.abort(&alloc);
                self.note_refusal(&format!("price_buy:{e:?}"));
                return None;
            }
        };
        let guard = GuardArgs {
            tracked_min: plan.tracked_min,
            tracked: if plan.tracked_min > 0 {
                Some(TrackedAccounts {
                    wallet: t.key.lead,
                    token_account: t.lead_token_account.unwrap_or_else(|| ata(&t.key.lead, &t.key.mint, &token_program)),
                })
            } else {
                None
            },
        };
        // SPEC §10.11: what `accounts_at_slot` must carry for the guard's own check (SPEC_CORE §3
        // G6/G9) — the tracked account, its owner, and the tokens the TRIGGER's own buy just
        // bought (`r0.vt − r1.vt`, the projection this decision already made).  The bot reads no
        // balance in shadow; this is the one figure it can state, and the record says `synth`.
        let synth = SynthAccounts {
            reserves: Some((pricing.r1.0.min(u128::from(u64::MAX)) as u64, pricing.r1.1.min(u128::from(u64::MAX)) as u64)),
            tracked: guard.tracked.map(|g| (g.token_account, g.wallet, curve.r0().1.saturating_sub(r1.1).min(u128::from(u64::MAX)) as u64)),
        };
        let recipients = Recipients::rotate(&global, alloc.id);
        let rent_lamports = rent.exempt_minimum(wire::seeded_space(&token_program));
        // step 3B (2026-09-30): the envelope (`landing.envelope`) and, for v1, the engine's
        // loaded-data limit for the coin's token program — a v1 copy without the key is refused
        // here (and by the builder), never sent at the 64 MiB default it exists to replace
        let envelope = self.cfg.buy_envelope;
        let loaded_limit = plan.keys.loaded_data_limit_buy.and_then(|l| l.for_program(&token_program));
        if envelope == EnvelopeKind::V1 && loaded_limit.is_none() {
            self.landing.abort(&alloc);
            self.note_refusal("v1_loaded_data_limit_missing");
            return None;
        }
        // step 3B: the priority — the engine's rung, or the fee rule's output while the rule is
        // on (`fee_rule.rs`: the last estimate record aged at the trigger's record stamp, the
        // lead's contention hint; the rung is its floor, the engine's cap its ceiling)
        let rung = plan.keys.priority_fee.0;
        let rule_on = self.engine.landing.priority_fee_rule.as_ref().filter(|r| r.enabled);
        let fee = match rule_on {
            Some(rule) => {
                let estimate = self.fee_estimate.map(|e| (e, e.age_ms(t.recv_unix_ns)));
                self.counters.fee_rule_applied += 1;
                rule.buy_fee(rung, plan.keys.cu_limit_buy, estimate, plan.contention)
            }
            None => FeeDecision::rung(rung),
        };
        let rule_rung = rule_on.map(|_| fee.lamports);
        let budget = Budget { cu_limit: plan.keys.cu_limit_buy, priority_fee_lamports: fee.lamports };
        // step 3A part 3 (2026-09-30, `burst.rs`): with the burst, one target per engine path —
        // its own lane, tip and priority, the Sender region of the slot's leader where the path
        // says so; without it, one copy per engine relay at the rung, as before
        let mut targets = match self.cfg.burst.as_ref() {
            Some(burst) => {
                let leader = self.leader_region_for(t.key.slot);
                let b = burst_targets(burst, &self.cfg.tip_accounts, self.cfg.tip_placeholder, alloc.id, leader, rule_rung);
                self.counters.leader_region_used += u64::from(b.leader_used);
                self.counters.leader_region_fallback += u64::from(b.leader_fallback);
                self.counters.leader_region_dropped += u64::from(b.leader_dropped);
                b.targets
            }
            None => relay_targets(&self.cfg.relays, &self.cfg.tip_accounts, self.cfg.tip_placeholder, &plan.keys.tips, Template::Buy, alloc.id, fee.lamports),
        };
        // step 3D: the coin's addresses were derived when it entered the cache; a lane-C launch
        // has no entry yet (its `CreateEvent` is applied after this decision), so its set is
        // derived here once for every copy; a set the cache holds for another creator or token
        // program is refreshed (counted by `wire::pda_derivations`, never per copy)
        let addrs = match self.cache.addrs(&t.key.mint) {
            Some(a) if a.matches(&t.key.mint, &curve.creator, &token_program) => *a,
            Some(a) => a.with_creator(&curve.creator).with_token_program(token_program),
            None => CoinAddrs::derive(&t.key.mint, Some(token_program), &curve.creator),
        };
        let params = BuyParams {
            sig: Signing {
                hot: &self.hot,
                executor: self.cfg.executor,
                intent_id: alloc.id,
                provisional: plan.keys.provisional,
                shadow: self.cfg.shadow,
            },
            envelope,
            lifetime: Lifetime::Nonce(alloc.nonce.expect("a BUY leases a nonce")),
            seed: alloc.seed,
            seeds_used: &self.landing.seeds_used,
            bot_slot: now_slot.max(t.key.slot),
            deadline_slot: plan.deadline_slot,
            guard,
            curve: &ctx,
            global: &global,
            recipients,
            sol_in: plan.size_lamports,
            t_quote: pricing.t_quote,
            min_tokens_out: pricing.min_tokens_out,
            rent_lamports,
            budget,
            // not read by `build_buy_many`: one tip per relay target below
            tip: Tip { account: self.cfg.tip_placeholder, lamports: 0 },
            v1: V1Config { loaded_accounts_data_size_limit: loaded_limit },
            addrs: &addrs,
            uva: self.hot_addrs.user_volume_accumulator,
        };
        // one intent, one shared instruction list, one signed copy per target — each with its
        // own priority and its tip (none on a tipless path)
        let fees: Vec<CopyFees> = targets
            .iter()
            .map(|target| CopyFees { priority_fee_lamports: target.priority_fee_lamports, tip: (!target.tipless).then_some(Tip { account: target.tip_account, lamports: target.tip_lamports }) })
            .collect();
        // 2026-10-02 (DECISIONS 88): the shared part once, then the copies in up to two batches —
        // the table's first `first_batch` paths are signed and handed to the sender before the
        // rest are signed, so the first copies do not wait ~30 µs for every copy behind them
        // (35 copies ≈ 1 ms); 0 = one batch, the 2026-09-30 form.  The builder borrows nothing of
        // `self`, so the nonce commit and the journal below are free to take `&mut self`.
        let builder = match BuyCopyBuilder::new(&params) {
            Ok(b) => b,
            Err(e) => {
                self.landing.abort(&alloc);
                self.note_refusal(&format!("build_buy:{e:?}"));
                return None;
            }
        };
        let first_batch = match self.cfg.burst.as_ref().map(|b| b.first_batch).unwrap_or(0) {
            0 => targets.len(),
            n => n.min(targets.len()),
        };
        let built = match builder.build(&self.hot, &fees[..first_batch]) {
            Ok(b) => b,
            Err(e) => {
                self.landing.abort(&alloc);
                self.note_refusal(&format!("build_buy:{e:?}"));
                return None;
            }
        };
        let seeded = built.first().map(|b| b.seeded).unwrap_or_default();
        let rest_targets = targets.split_off(first_batch);
        let copies: Vec<(crate::landing::RelayTarget, crate::templates::Built)> = targets.into_iter().zip(built.into_iter().map(|b| b.built)).collect();
        let Some((_, first)) = copies.first() else {
            self.landing.abort(&alloc);
            self.note_refusal("no_relay");
            return None;
        };
        let mut intent = self.landing.intent(&alloc, Template::Buy, t.key.mint, t.key.slot, first);
        if self.landing.commit(&alloc).is_err() {
            self.note_refusal("seed_reuse");
            return None;
        }
        self.book.use_seed(alloc.seed);
        self.book.next_intent_id = self.landing.next_intent_id;
        // SPEC §7.6 (SPEC.md:522-524) and §10.6 `intent_journaled_before_send`: **the intent is
        // in the book as `Built`, with its nonce `InFlight`, BEFORE the first copy is sent**, so a
        // crash between the send and the next checkpoint can never free a nonce still in flight
        // (§7.3 step 2 decides it at restart).  The copy signatures are known from the built
        // bytes, so the record is complete before the send; only the phase moves afterwards.
        // Fixed 2026-09-30 (step 3D): this read `intent.copies`, which `send_copies` fills only
        // AFTER the send, so the pre-send record carried no signatures at all; they come from the
        // signed copies themselves now.
        let copy_sigs: Vec<String> = copies.iter().map(|(_, b)| copy_signature(b)).collect();
        // DECISIONS 56(a): the off-chain millisecond budget — measured on every act, gated live.
        // A wall-time read on the send path, taken before the intent enters the book so a
        // refusal leaves nothing behind; the decision above is untouched by it (replay-safe).
        // The only other one is the send stamp below, also after the decision.
        let age_ms = self.cfg.live_clock.stamp().1.saturating_sub(t.recv_mono_ns) / 1_000_000;
        *self.counters.trigger_age_ms_hist.entry(super::timing::age_bucket(age_ms)).or_insert(0) += 1;
        if !self.cfg.shadow {
            if let Some(max) = plan.keys.max_trigger_age_ms {
                if age_ms > max {
                    self.counters.trigger_too_old += 1;
                    self.landing.abort(&alloc);
                    self.note_refusal("trigger_too_old");
                    return None;
                }
            }
        }
        let bix = self.book.intents.len();
        self.book.intents.push(crate::book::BookIntent {
            id: alloc.id,
            template: Template::Buy,
            mint: t.key.mint,
            built_slot: t.key.slot,
            deadline_slot: plan.deadline_slot,
            seed: String::from_utf8_lossy(&alloc.seed).to_string(),
            nonce: alloc.nonce.map(|n| n.account),
            copy_sigs,
            phase: crate::exit_loop::IntentPhase::Built,
            paper: true,
        });
        // step 3D: one journal line instead of the whole-book snapshot (`runtime/journal.rs`);
        // queued before the send, exactly as the snapshot was
        self.journal_intent(bix);
        // step 3A (2026-09-30): the copy record carries the trigger's receive stamp AND the
        // hand-off stamp, both on the live clock, so receive→send is on the record; the relay
        // log adds the wire and reply stamps per copy (`relay.rs`).  Not read by any decision
        // and not in the intents line, so a replay stays byte-identical.
        let stamps = SendStamps { trigger_recv_mono_ns: t.recv_mono_ns, send_mono_ns: self.cfg.live_clock.mono_ns() };
        let sent = send_copies(&mut intent, &copies, self.active_sender(), stamps, self.cfg.shadow);
        if let Err(e) = sent {
            // nothing was sent or recorded (`send_copies`): the nonce lease goes back to the pool
            // and the journaled `built` intent is closed as dead, journaled again so a restart
            // folds the final phase — found 2026-09-30 when `DuplicateSignature` made this path
            // reachable: before, the lease stayed in flight and four refusals emptied the pool
            self.note_refusal(&format!("send_copies:{e:?}"));
            self.landing.abort(&alloc);
            if let Some(b) = self.book.intents.get_mut(bix) {
                b.phase = crate::exit_loop::IntentPhase::Dead { why: format!("refused before the send: {e:?}") };
            }
            self.journal_intent(bix);
            return None;
        }
        // review B2 (2026-10-03): when the last copy handed off so far was with the sender — read
        // after the first batch left, and again after the second (one clock read each, ~25 ns)
        let mut last_handoff_ns = self.cfg.live_clock.mono_ns();
        // the second batch (2026-10-02, DECISIONS 88): signed only now, with the first batch
        // already with the sender; its signatures join the book record and the journal BEFORE its
        // send (SPEC §7.6 holds per batch).  A refusal here leaves the first batch out and the
        // intent `Sent`; it is counted by name, never undone.
        if !rest_targets.is_empty() {
            match builder.build(&self.hot, &fees[first_batch..]) {
                Ok(b2) => {
                    let copies2: Vec<(crate::landing::RelayTarget, crate::templates::Built)> = rest_targets.into_iter().zip(b2.into_iter().map(|b| b.built)).collect();
                    if let Some(b) = self.book.intents.get_mut(bix) {
                        b.copy_sigs.extend(copies2.iter().map(|(_, b)| copy_signature(b)));
                    }
                    self.journal_intent(bix);
                    let stamps2 = SendStamps { trigger_recv_mono_ns: t.recv_mono_ns, send_mono_ns: self.cfg.live_clock.mono_ns() };
                    match send_copies(&mut intent, &copies2, self.active_sender(), stamps2, self.cfg.shadow) {
                        Ok(_) => {
                            last_handoff_ns = self.cfg.live_clock.mono_ns();
                            self.counters.burst_second_batches += 1;
                        }
                        Err(e) => self.note_refusal(&format!("send_copies_batch2:{e:?}")),
                    }
                }
                Err(e) => self.note_refusal(&format!("build_buy_batch2:{e:?}")),
            }
        }
        // review B2: receive → first hand-off and receive → last hand-off, 50 µs buckets, shadow
        // and live — after the last copy left, and in the counters only (`timing.rs`)
        self.note_in_box(t.recv_mono_ns, stamps.send_mono_ns, last_handoff_ns);
        self.counters.intents_built += 1;
        *self.counters.intents_by_template.entry("buy".into()).or_insert(0) += 1;
        self.counters.buys_v1 += u64::from(envelope == EnvelopeKind::V1);
        if let Some(b) = self.book.intents.get_mut(bix) {
            // §7.1: the paper verdict opens the position in the trigger's own slot; live, the
            // phase is `Sent` until the chain rules (below)
            b.phase = if self.cfg.shadow { crate::exit_loop::IntentPhase::Opened { slot: t.key.slot } } else { crate::exit_loop::IntentPhase::Sent };
        }
        self.counters.copies_recorded += intent.copies.len() as u64;
        let signatures = copies[0].1.tx.signatures.len() as u64; // one landing's base fees: every copy, the same signers
        self.write_intent_line(&intent, &copies[0].1, t.key.slot, plan.deadline_slot, pricing.t_quote, None, plan.keys.provisional, &synth, clamped_from, Some(&fee));
        // §6.1: the v1 form as a SECOND `TemplateRecord` for every Nth intent — recorded, never
        // sent, so the step-4 sync test can settle the v1 wire length without doubling the build.
        // Only when the sent form is legacy (step 3B: a v1 run's intents are v1 already); its
        // limit is the engine's key, or the harness's 64 MiB for a record that prices nothing.
        if self.cfg.v1_record_every > 0 && envelope == EnvelopeKind::Legacy && alloc.id.is_multiple_of(self.cfg.v1_record_every) {
            let (target, _) = &copies[0];
            let params = BuyParams {
                sig: Signing { hot: &self.hot, executor: self.cfg.executor, intent_id: alloc.id, provisional: plan.keys.provisional, shadow: self.cfg.shadow },
                envelope: EnvelopeKind::V1,
                lifetime: Lifetime::Nonce(alloc.nonce.expect("a BUY leases a nonce")),
                seed: alloc.seed,
                seeds_used: &BTreeSet::new(),
                bot_slot: now_slot.max(t.key.slot),
                deadline_slot: plan.deadline_slot,
                guard,
                curve: &ctx,
                global: &global,
                recipients,
                sol_in: plan.size_lamports,
                t_quote: pricing.t_quote,
                min_tokens_out: pricing.min_tokens_out,
                rent_lamports,
                budget,
                tip: Tip { account: target.tip_account, lamports: target.tip_lamports },
                v1: V1Config { loaded_accounts_data_size_limit: Some(loaded_limit.unwrap_or(V1_RECORD_LOADED_DATA_FALLBACK)) },
                addrs: &addrs,
                uva: self.hot_addrs.user_volume_accumulator,
            };
            match build_buy(&params) {
                Ok(b) => {
                    self.counters.v1_records += 1;
                    let mut v1_intent = intent.clone();
                    v1_intent.record = b.built.record.clone();
                    self.write_intent_line(&v1_intent, &b.built, t.key.slot, plan.deadline_slot, pricing.t_quote, None, plan.keys.provisional, &synth, clamped_from, Some(&fee));
                }
                Err(e) => self.note_refusal(&format!("build_buy_v1:{e:?}")),
            }
        }
        // live (2026-09-21): nothing is booked until the chain says so — the intent waits in
        // `live.sent` with its deadline, its nonce value and every copy's signature; the nonce
        // stays `InFlight` until a verdict frees it with the value the chain reports
        if !self.cfg.shadow {
            let sigs: Vec<String> = intent.copies.iter().map(|c| bs58::encode(c.sig).into_string()).collect();
            // review L2: the size and ONE copy — one nonce, one landing (both batches are in `intent.copies`)
            let charge = hour_charge_lamports(plan.size_lamports, &intent.copies, signatures);
            self.sol_hour.push_back((t.recv_unix_ns, charge as f64 / 1e9));
            self.live.sent.push(crate::runtime::SentIntent {
                intent_id: alloc.id,
                kind: crate::runtime::SentKind::Buy(Box::new(crate::runtime::SentBuy {
                    mint: t.key.mint,
                    lane: t.key.lane,
                    lead: t.key.lead,
                    lead_txi: t.key.lead_txi,
                    trigger_slot: t.key.slot,
                    launcher: curve.launcher,
                    creator: curve.creator,
                    seeded,
                    token_program,
                    size_lamports: plan.size_lamports,
                    t_quote: pricing.t_quote,
                    t_quote_p1,
                    side_sol_lamports,
                    strangers_sol_lamports: reference.strangers_sol_lamports,
                    contention: tags.tercile,
                    ev_arrival: tags.ev_arrival,
                    side_wallets: tags.side_wallets.map(<[Pubkey]>::to_vec),
                    exit: plan.exit.clone(),
                    keys: plan.keys,
                    class_ix: plan.class_ix,
                    close: None,
                    debited: false,
                })),
                sent_slot: t.key.slot,
                deadline_slot: plan.deadline_slot,
                nonce: alloc.nonce,
                sigs,
                read_in_flight: false,
                read_asked_slot: 0,
                landed_sig: None,
                failed_copies: 0,
                failed_errors: Vec::new(),
                index_map: Some(intent.record.map.clone()),
            });
            if let Some(b) = self.book.intents.get_mut(bix) {
                b.phase = crate::exit_loop::IntentPhase::Sent;
                b.paper = false;
            }
            return Some(alloc.id);
        }
        // §6.7: the paper landing ADVANCES the synthetic nonce, exactly as a landed copy advances
        // a real one — every included transaction rewrites the nonce value, whether it succeeded
        // or failed (`program/SPEC.md:840-850`).  Without this the pool of 4 is exhausted after 4
        // BUYs and every later trigger is `Skip(NoNonce)`.
        if let Some(n) = alloc.nonce {
            self.landing.nonces.advance(&n.account, None);
            self.counters.nonces_advanced += 1;
        }
        // the paper landing rule (§7.1)
        let pos = self.book.paper_open(
            t,
            curve,
            alloc.id,
            seeded,
            token_program,
            plan.size_lamports,
            pricing.t_quote,
            // `R1` = what the trigger's own buy left, the MARKET base every later slot is read on
            // (§8.3, SPEC.md:550); `R2` only fixes `p_entry`; `net_in` is §8.3's `s_net`
            pricing.r1,
            pricing.r2,
            pricing.net_in,
            plan.exit.clone(),
            plan.keys,
            plan.class_ix,
        );
        if let Some(id) = pos {
            self.counters.positions_opened += 1;
            // review L2 + C4: charged what LIVE would have been — the clamped size (as `decide`'s
            // would-be veto reads it) and one copy; the paper position keeps the engine's 1 SOL
            let live_size = crate::decide::RiskSnapshot { effective: Some(self.engine.risk.min_with(&self.cfg.config_risk)), ..crate::decide::RiskSnapshot::default() }.clamp_size(plan.size_lamports);
            let charge = hour_charge_lamports(live_size, &intent.copies, signatures);
            self.sol_hour.push_back((t.recv_unix_ns, charge as f64 / 1e9));
            let _ = self.metrics.push(MetricsEvent::Position {
                id,
                mint: t.key.mint.to_string(),
                state: "opened".into(),
                slot: t.key.slot,
                tokens: pricing.t_quote,
                sol_in: plan.size_lamports,
                chunks_done: 0,
                paper: true,
            });
        }
        Some(alloc.id)
    }

    /// SPEC §10.11: the accounts the harness needs to replay this intent in LiteSVM — "its cache
    /// at the trigger slot: mint, curve, ABC, creator_vault, bcv2, fee/buyback recipients, the
    /// lead's token account when `tracked_min > 0`".
    ///
    /// Two sources, and the record says which: **`rpc`** — `Global`, `FeeConfig` and the rent
    /// sysvar, the only accounts a shadow run reads from chain (§4.4), kept verbatim as they came
    /// back; **`synth`** — everything the coin needs, assembled from the `CurveState` the pump
    /// events built, because the bot reads none of those accounts (DECISIONS 44: the whole
    /// decision runs off the subscription the run already pays for).  A synthesised account is
    /// enough to seed the harness and is marked so no test can mistake it for a mainnet dump.
    ///
    /// Not written, and why (the harness prints them as the remainder of §10.11's list):
    /// * **bcv2** `PDA(PUMP, ["bonding-curve-v2", mint])` — no event carries its bytes, and pump
    ///   tolerates it absent (`program/facts/pump_wire.md:172`, `SPEC_CORE.md:110`), so leaving it
    ///   out reproduces the live "absent" case rather than inventing one;
    /// * the **fee and buyback recipients** — coin-INDEPENDENT mainnet accounts (the same eight of
    ///   `Global`, `program/fixtures/curve_*.json` dumps them), so the harness seeds them from its
    ///   own fixture instead of the bot re-encoding accounts it never read.
    ///
    /// `synth.tracked` is the guard's `(token_account, wallet, balance)` when `tracked_min > 0`
    /// (§3, G6: the classifier checks the account's mint AND its owner against the two accounts the
    /// guard was passed, so the synthesised account must be owned by the tracked wallet): the
    /// balance is what the TRIGGER's own buy just bought (`r0.vt − r1.vt`, the projection the
    /// decision already made) — the bot reads no balance in shadow, so this is the one figure it
    /// can state, and it is `synth` like the rest.
    ///
    /// `synth.reserves` is **`R1`** on a BUY (SPEC §6.2: the cache at the trigger slot WITH the
    /// trigger's own buy projected) — the state this transaction is built to land into, and the
    /// state `expected_fill` is the quote on.  Seeding the cache's pre-trigger `R0` instead would
    /// make the harness measure a fill the bot never claimed (on the step-4 log: 5,081,897,923,790
    /// against a claimed 4,846,985,020,462).  A SELL passes `None` and gets the cache as it stands.
    fn accounts_at_slot(&self, intent: &crate::landing::Intent, synth: &SynthAccounts) -> BTreeMap<String, AccountAtSlot> {
        use base64::Engine as _;
        let (tracked, want_reserves) = (synth.tracked, synth.reserves);
        let b64 = |d: &[u8]| base64::engine::general_purpose::STANDARD.encode(d);
        let mut out: BTreeMap<String, AccountAtSlot> = BTreeMap::new();
        for (k, (owner, lamports, data)) in &self.raw_accounts {
            out.insert(k.clone(), AccountAtSlot { owner: owner.clone(), lamports: *lamports, data_base64: b64(data), source: "rpc" });
        }
        let exempt = |n: u64| self.rent.map(|r| r.exempt_minimum(n)).unwrap_or(0);
        let put = |out: &mut BTreeMap<String, AccountAtSlot>, key: Pubkey, owner: Pubkey, data: Vec<u8>| {
            out.insert(
                key.to_string(),
                AccountAtSlot { owner: owner.to_string(), lamports: exempt(data.len() as u64), data_base64: b64(&data), source: "synth" },
            );
        };
        let (Some(curve), Some(global)) = (self.cache.get(&intent.mint), self.global.as_ref()) else {
            return out;
        };
        // the mint: `supply` is the curve's own `token_total_supply`, 6 decimals (`layout.rs`)
        let token_program = curve.token_program.unwrap_or(wire::TOKEN);
        // step 3D: the coin's addresses from the cache (derived once at first sight); derived
        // here only when the cache's set is for another creator or token program
        let addrs = match self.cache.addrs(&intent.mint) {
            Some(a) if a.matches(&intent.mint, &curve.creator, &token_program) => *a,
            Some(a) => a.with_creator(&curve.creator).with_token_program(token_program),
            None => CoinAddrs::derive(&intent.mint, Some(token_program), &curve.creator),
        };
        // the curve is rent-exempt at its own size; the exact lamports are not known to the bot
        // (it never reads the account), so the live rent is used and the source says synth
        let curve_pda = addrs.bonding_curve;
        let mut state = curve.clone();
        if let Some((vs1, vt1)) = want_reserves {
            // the virtual and the real reserves move by the SAME deltas on pump (the two differ by
            // fixed offsets), so the projection is carried onto both, signed: a BUY raises the SOL
            // side and lowers the token side, a SELL the other way round
            let adj = |v: u64, d: i128| (v as i128 + d).clamp(0, u64::MAX as i128) as u64;
            state.real_sol = adj(state.real_sol, i128::from(vs1) - i128::from(state.vs));
            state.real_token = adj(state.real_token, i128::from(vt1) - i128::from(state.vt));
            state.vs = vs1;
            state.vt = vt1;
        }
        let curve = &state;
        let curve_bytes = encode_bonding_curve(curve, global.token_total_supply);
        // the curve account HOLDS the real SOL side: pump pays a sale out of its own lamports, so
        // a rent-exempt-only balance would make every replayed sell fail for want of lamports
        out.insert(
            curve_pda.to_string(),
            AccountAtSlot {
                owner: wire::PUMP.to_string(),
                lamports: exempt(curve_bytes.len() as u64).saturating_add(curve.real_sol),
                data_base64: b64(&curve_bytes),
                source: "synth",
            },
        );
        put(
            &mut out,
            intent.mint,
            token_program,
            crate::wire::layout::encode_mint(global.token_total_supply, crate::wire::layout::PUMP_MINT_DECIMALS),
        );
        // the ABC holds the curve's `real_token_reserves` (that IS the curve's token side)
        let space = wire::seeded_space(&token_program) as usize;
        let abc = addrs.associated_bonding_curve.unwrap_or_else(|| wire::ata(&curve_pda, &token_program, &intent.mint));
        put(&mut out, abc, token_program, crate::wire::layout::TokenAccount::encode(&intent.mint, &curve_pda, curve.real_token, space));
        // the creator vault: a system-owned PDA that only RECEIVES the creator fee — its balance
        // is not known to the bot and does not enter any quote, so it is seeded rent-exempt empty
        let vault = addrs.creator_vault;
        out.insert(
            vault.to_string(),
            AccountAtSlot { owner: wire::SYSTEM.to_string(), lamports: exempt(0), data_base64: String::new(), source: "synth" },
        );
        if let Some((ta, wallet, balance)) = tracked {
            put(&mut out, ta, token_program, crate::wire::layout::TokenAccount::encode(&intent.mint, &wallet, balance, space));
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_intent_line(
        &mut self,
        intent: &crate::landing::Intent,
        built: &crate::templates::Built,
        slot: u64,
        deadline_slot: u64,
        expected_fill: u64,
        position_id: Option<u64>,
        provisional: bool,
        synth: &SynthAccounts,
        size_clamped_from: Option<u64>,
        fee: Option<&FeeDecision>,
    ) {
        use base64::Engine as _;
        let accounts_at_slot = self.accounts_at_slot(intent, synth);
        // step 3B: the fee fields appear only while the rule is on (`source != "rung"`)
        let fee = fee.filter(|d| d.source != "rung");
        let line = IntentLine {
            intent_id: intent.id,
            template: format!("{:?}", intent.template).to_lowercase(),
            envelope: built.record.map.envelope,
            slot,
            mint: intent.mint,
            position_id,
            signed_tx_base64: base64::engine::general_purpose::STANDARD.encode(&built.wire),
            unsigned_hash: hex32(&built.record.unsigned_hash),
            bytes_len: built.record.bytes_len,
            index_map: built.record.map.roles.iter().map(|(r, i)| (format!("{r:?}"), *i)).collect(),
            expected_fill,
            deadline_slot,
            size_clamped_from,
            nonce: intent.nonce.map(|n| n.account.to_string()),
            seed: String::from_utf8_lossy(&intent.seed).to_string(),
            copies: intent
                .copies
                .iter()
                .map(|c| CopyLine {
                    relay: c.relay.clone(),
                    sig: bs58::encode(c.sig).into_string(),
                    tip_account: c.tip_account,
                    tip_lamports: c.tip_lamports,
                    tip_account_placeholder: c.tip_account_placeholder,
                    path: c.path.clone(),
                    region: c.region.clone(),
                    priority_fee_lamports: c.priority_fee_lamports,
                })
                .collect(),
            provisional,
            paper: true,
            fee_source: fee.map(|d| d.source.to_string()),
            estimate_micro_per_cu: fee.and_then(|d| d.estimate_micro_per_cu),
            estimate_age_ms: fee.and_then(|d| d.estimate_age_ms),
            contention_tercile: fee.and_then(|d| d.tercile).map(|t| t.as_str().to_string()),
            accounts_at_slot,
        };
        self.emit_intent(&line);
        let _ = self.metrics.push(MetricsEvent::Intent {
            intent_id: intent.id,
            mint: intent.mint.to_string(),
            template: line.template.clone(),
            copies: line.copies.len().min(255) as u8,
            unsigned_hash: line.unsigned_hash.clone(),
            deadline_slot,
            nonce: line.nonce.clone(),
        });
    }

    /// Builds, signs and records one SELL copy per relay (§6.1).  In shadow it is recorded and
    /// never sent; the paper verdict of §7.1 decides what it did.
    pub(crate) fn build_sell(&mut self, position_id: u64, slot: u64, tokens: u128, k: usize, reason: &str) -> Option<u64> {
        let Some(global) = self.global.clone() else {
            self.note_refusal("no_global");
            return None;
        };
        let p = self.book.positions.iter().find(|p| p.id == position_id)?.clone();
        let curve = self.cache.get(&p.mint).cloned()?;
        let obs_now = self.book.obs.get(&position_id).map(|b| *b.partial());
        // the floor is priced on the reserves the sale actually faces: the MARKET's observation
        // with our own position put back (SPEC §8.3, SPEC.md:550 — `templates::price_sell`'s
        // "reserves = last processed else `R2`"; at k = 0 with no trade yet the transform of `R1`
        // IS `R2`).  Without it the floor moved with whether an unrelated trade had followed.
        // A LIVE position's fill is on chain and already inside the observation: nothing is put
        // back (`live.rs` `open_live`).
        let (vs, vt) = match obs_now {
            Some(o) if p.paper => crate::runtime::live_reserves(o.vs_end as u128, o.vt_end as u128, p.s_net_lam, p.out_gross_lam),
            Some(o) => (o.vs_end as u128, o.vt_end as u128),
            None => curve.r0(),
        };
        // live: the blockhash lane needs a real, recent blockhash (the `meta` feed); none yet →
        // no send this slot, counted, the boundary tries again
        let live_blockhash = if self.cfg.shadow {
            None
        } else {
            match self.live_blockhash() {
                Some(h) => Some(h),
                None => {
                    self.counters.live.no_blockhash_refusals += 1;
                    self.note_refusal("no_blockhash");
                    return None;
                }
            }
        };
        let allowance = SellAllowance {
            sell_slippage_bps: p.keys.sell_slippage_bps,
            widen_bps: p.keys.sell_slippage_widen_bps,
            cap_bps: p.keys.sell_slippage_cap_bps,
            n6003: p.sell.n6003,
        };
        let (fee_bps, creator_bps, cashback_bps) = self.fee_bps_of(&p.mint, vs.min(u64::MAX as u128) as u64, vt.min(u64::MAX as u128) as u64);
        let pricing = match price_sell((vs, vt), tokens.min(u64::MAX as u128) as u64, fee_bps, creator_bps, cashback_bps, allowance) {
            Ok(q) => q,
            Err(e) => {
                self.note_refusal(&format!("price_sell:{e:?}"));
                return None;
            }
        };
        // SPEC §10.11: the harness must see the coin as the SELL was PRICED — the market's
        // observation with our own position put back (above), not the bare cache
        let synth = SynthAccounts {
            reserves: Some((vs.min(u128::from(u64::MAX)) as u64, vt.min(u128::from(u64::MAX)) as u64)),
            tracked: None,
        };
        let alloc = match self.landing.allocate(Template::Sell) {
            Ok(a) => a,
            Err(e) => {
                self.note_refusal(&format!("allocate_sell:{e:?}"));
                return None;
            }
        };
        let ctx = CurveCtx {
            mint: p.mint,
            mint_owner: p.token_program,
            creator: curve.creator,
            is_mayhem: curve.mayhem,
            is_cashback: curve.cashback,
            real_token_reserves: curve.real_token,
            complete: curve.complete,
            from_launch: false,
        };
        let recipients = Recipients::rotate(&global, alloc.id);
        let budget = Budget { cu_limit: p.keys.cu_limit_sell, priority_fee_lamports: p.keys.priority_fee.1 };
        // step 3B: the sell's envelope (`landing.sell_envelope`, legacy by default) and, for v1,
        // the engine's `loaded_data_limit_sell` for the coin's token program — refused without it
        let sell_envelope = self.cfg.sell_envelope;
        let sell_loaded_limit = p.keys.loaded_data_limit_sell.and_then(|l| l.for_program(&p.token_program));
        if sell_envelope == EnvelopeKind::V1 && sell_loaded_limit.is_none() {
            self.landing.abort(&alloc);
            self.note_refusal("v1_loaded_data_limit_missing_sell");
            return None;
        }
        let blockhash = live_blockhash.unwrap_or_else(|| shadow_blockhash(self.cfg.run_id, slot, alloc.id));
        let targets = relay_targets(&self.cfg.relays, &self.cfg.tip_accounts, self.cfg.tip_placeholder, &p.keys.tips, Template::Sell, alloc.id, p.keys.priority_fee.1);
        let mut copies = Vec::with_capacity(targets.len());
        for target in targets {
            let params = SellParams {
                sig: Signing { hot: &self.hot, executor: self.cfg.executor, intent_id: alloc.id, provisional: p.keys.provisional, shadow: self.cfg.shadow },
                lifetime: Lifetime::Blockhash(blockhash),
                curve: &ctx,
                global: &global,
                recipients,
                seeded: p.seeded,
                kind: SellKind::Program { keep: 0 },
                min_sol_out: pricing.min_sol_out,
                budget,
                tip: crate::templates::Tip { account: target.tip_account, lamports: target.tip_lamports },
                envelope: sell_envelope,
                v1: V1Config { loaded_accounts_data_size_limit: sell_loaded_limit },
            };
            match build_sell(&params) {
                Ok(b) => copies.push((target, b)),
                Err(e) => {
                    self.landing.abort(&alloc);
                    self.note_refusal(&format!("build_sell:{e:?}"));
                    return None;
                }
            }
        }
        let (_, first) = copies.first()?;
        let mut intent = self.landing.intent(&alloc, Template::Sell, p.mint, slot, first);
        if self.landing.commit(&alloc).is_err() {
            self.note_refusal("seed_reuse");
            return None;
        }
        self.book.use_seed(alloc.seed);
        self.book.next_intent_id = self.landing.next_intent_id;
        // §7.6: in the book before the send, exactly as the BUY (the SELL leases no nonce, so the
        // seed is what a restart must not reuse); the signatures from the signed copies (2026-09-30)
        let copy_sigs: Vec<String> = copies.iter().map(|(_, b)| copy_signature(b)).collect();
        let bix = self.book.intents.len();
        self.book.intents.push(crate::book::BookIntent {
            id: alloc.id,
            template: Template::Sell,
            mint: p.mint,
            built_slot: slot,
            deadline_slot: 0,
            seed: String::from_utf8_lossy(&alloc.seed).to_string(),
            nonce: None,
            copy_sigs: copy_sigs.clone(),
            phase: crate::exit_loop::IntentPhase::Built,
            paper: self.cfg.shadow,
        });
        // step 3D: the journal line, queued before the send (`runtime/journal.rs`)
        self.journal_intent(bix);
        // a sell has no trigger stamp; the hand-off stamp is the live clock's (step 3A)
        let stamps = SendStamps::at(self.cfg.live_clock.mono_ns());
        if let Err(e) = send_copies(&mut intent, &copies, self.active_sender(), stamps, self.cfg.shadow) {
            self.note_refusal(&format!("send_copies:{e:?}"));
            return None;
        }
        self.counters.intents_built += 1;
        *self.counters.intents_by_template.entry("sell".into()).or_insert(0) += 1;
        if let Some(b) = self.book.intents.get_mut(bix) {
            b.phase = crate::exit_loop::IntentPhase::Sent;
        }
        self.counters.copies_recorded += intent.copies.len() as u64;
        if let Some(p) = self.book.position_mut(position_id) {
            p.sell.sends += 1;
        }
        let built = copies[0].1.clone();
        self.write_intent_line(&intent, &built, slot, 0, tokens.min(u64::MAX as u128) as u64, Some(position_id), p.keys.provisional, &synth, None, None);
        // live: the sale is on the wire; the chain rules on it (`live.rs`)
        if !self.cfg.shadow {
            let sigs: Vec<String> = intent.copies.iter().map(|c| bs58::encode(c.sig).into_string()).collect();
            self.live.sent.push(crate::runtime::SentIntent {
                intent_id: alloc.id,
                kind: crate::runtime::SentKind::Sell { position_id, tokens: tokens.min(u64::MAX as u128) as u64, k, reason: reason.to_string() },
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
        Some(alloc.id)
    }
}

/// The `BondingCurve` account as pump lays it out, from the state the events built (SPEC §10.11).
///
/// Layout [measured: `program/facts/pump_idl_sdk_2.0.0.json` `BondingCurve`, and the real account
/// read in `program/facts/pump_wire.md:172` — discriminator `17b7f83760d8ac60`, **151 bytes** on
/// chain with a zero tail past the struct]: disc(8), `virtual_token_reserves` u64,
/// `virtual_quote_reserves` u64, `real_token_reserves` u64, `real_quote_reserves` u64,
/// `token_total_supply` u64, `complete` bool, `creator` pubkey, `is_mayhem_mode` bool,
/// `is_cashback_coin` bool, `quote_mint` pubkey (default = SOL), `creator_fee_bps` u64,
/// `can_edit_creator_fee` bool, `is_holder_reward` bool.
///
/// `can_edit_creator_fee` and `is_holder_reward` are **not in `CurveState`** and are written
/// `false`; the record's `source: "synth"` says the account is assembled, never dumped.  Byte 124
/// being false on a holder-reward coin's synthetic account is inert [design, 2026-09-19]: nothing
/// derives from it — `creator_vault` follows `creator` at bytes 49..81, which the launch seed sets
/// to `PDA(PUMP, ["holder-rewards", mint])` when the flag is true (`LaunchArgs::curve_creator`,
/// DECISIONS 52).  (The flag itself is no longer unavailable: `create_v2` carries it and so does
/// the `CreateEvent`.)
pub fn encode_bonding_curve(c: &CurveState, token_total_supply: u64) -> Vec<u8> {
    /// `sha256("account:BondingCurve")[..8]` (`pump_wire.md:169`)
    const DISC: [u8; 8] = [0x17, 0xb7, 0xf8, 0x37, 0x60, 0xd8, 0xac, 0x60];
    /// the on-chain size of the account (`pump_wire.md:172`)
    const LEN: usize = 151;
    let mut d = vec![0u8; LEN];
    d[0..8].copy_from_slice(&DISC);
    d[8..16].copy_from_slice(&c.vt.to_le_bytes());
    d[16..24].copy_from_slice(&c.vs.to_le_bytes());
    d[24..32].copy_from_slice(&c.real_token.to_le_bytes());
    d[32..40].copy_from_slice(&c.real_sol.to_le_bytes());
    d[40..48].copy_from_slice(&token_total_supply.to_le_bytes());
    d[48] = u8::from(c.complete);
    d[49..81].copy_from_slice(c.creator.as_ref());
    d[81] = u8::from(c.mayhem);
    d[82] = u8::from(c.cashback);
    // `quote_mint` = the default pubkey on a SOL curve (`pump_wire.md:172`)
    d[83..115].copy_from_slice(&[0u8; 32]);
    d[115..123].copy_from_slice(&c.creator_fee_bps.to_le_bytes());
    d[123] = 0;
    d[124] = 0;
    d
}

/// Review L2 (2026-10-03): what one BUY intent charges to `max_sol_per_hour` — its size plus its
/// costliest SINGLE copy (tip + priority + the base fee per signature).  Every copy spends the same
/// durable nonce, so at most one lands; the rest cost nothing (`program/SPEC_CORE.md` §8).  Every
/// copy's tip (35 × 1.1 M ≈ 0.0385 SOL an intent) stopped a 0.5 SOL/h cap at ~5 sends an hour.
fn hour_charge_lamports(size_lamports: u64, copies: &[crate::landing::CopyRecord], signatures: u64) -> u64 {
    let one_copy = copies.iter().map(|c| c.tip_lamports.saturating_add(c.priority_fee_lamports)).max().unwrap_or(0);
    size_lamports.saturating_add(one_copy).saturating_add(signatures.saturating_mul(super::LAMPORTS_PER_SIGNATURE))
}

/// The base58 signature of a signed copy — what the relay and the chain will call it.
fn copy_signature(b: &crate::templates::Built) -> String {
    b.tx.signatures.first().map(|s| bs58::encode(s.as_ref()).into_string()).unwrap_or_default()
}
