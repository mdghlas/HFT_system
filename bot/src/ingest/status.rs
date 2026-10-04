//! The §9.2 status line, the §7.6 checkpoint timer and the §7.5 sweep timer — the reporting half
//! of the pipeline, split out of `ingest/mod.rs` to keep every file under the 900-line rule.
//!
//! It is the same `impl Pipeline`: a child module reads its parent's private fields.

use std::sync::atomic::Ordering;

use super::Pipeline;
use crate::types::StreamId;

impl Pipeline {
    /// `ops.book_checkpoint_interval_s` (§7.6): serialise the book and hand it to the writer
    /// thread.  Its own timer — SPEC.md:522 says "every `ops.book_checkpoint_interval`", not
    /// "every status interval".
    pub(super) fn maybe_checkpoint(&mut self, unix_ns: u64) {
        if self.next_checkpoint_ns == 0 {
            self.next_checkpoint_ns = unix_ns + self.checkpoint_every_ns;
            return;
        }
        if unix_ns < self.next_checkpoint_ns {
            return;
        }
        self.next_checkpoint_ns = unix_ns + self.checkpoint_every_ns;
        if let Some(rt) = self.runtime.as_mut() {
            rt.checkpoint();
        }
    }

    /// `ops.orphan_sweep_interval_s` (§7.5, default 60).  The sweep stays on this thread on
    /// purpose [design]: in shadow it does no I/O — it builds the kind-5 records a live sweep
    /// would send and feeds them to the recorder IN STREAM ORDER, which SPEC §11's replay-clean
    /// row depends on.  When Phase 4 makes it a real RPC round trip it moves off this thread with
    /// the rest of the RPC client.
    pub(super) fn maybe_sweep(&mut self, unix_ns: u64) {
        if self.next_sweep_ns == 0 {
            // review F7 (2026-10-03): SPEC §7.5 — the live sweep runs AT START-UP, then every
            // interval; the first one went out a full interval in, so a BUY that landed unseen
            // before a restart sat unbooked for it.  It goes out on the first record after `main`
            // installs the chain reader (the start-up records are fed before it exists, and a
            // read asked then is dropped; a replay never has one, and asks nothing).  Shadow keeps
            // its first record-only sweep one interval in.
            match self.runtime.as_ref().map(|rt| (!rt.cfg.shadow, rt.chain_reads.is_some())) {
                Some((true, false)) => return,
                Some((true, true)) => {}
                _ => {
                    self.next_sweep_ns = unix_ns + self.sweep_every_ns;
                    return;
                }
            }
        } else if unix_ns < self.next_sweep_ns {
            return;
        }
        self.next_sweep_ns = unix_ns + self.sweep_every_ns;
        // live (2026-09-21): the two reads go out for real and their replies book / sweep
        // (`runtime/live.rs`); the shadow form below records what it would ask and sends nothing
        if let Some(rt) = self.runtime.as_mut() {
            if !rt.cfg.shadow {
                rt.live_orphan_sweep();
                rt.counters.orphan_sweeps += 1;
                return;
            }
        }
        let sweep = self.runtime.as_mut().map(|rt| rt.orphan_sweep(unix_ns, self.clock.now_mono_ns())).unwrap_or_default();
        for rec in sweep {
            // recorded, never sent (SPEC §7.5): the frames carry what a live sweep would ask
            self.record(rec);
        }
    }

    /// The §9.2 status line, assembled from the counters and the runtime.
    pub fn status_line(&self, unix_ns: u64) -> String {
        self.status(unix_ns).render()
    }

    /// The same content as a `metrics::Status`.
    pub fn status(&self, unix_ns: u64) -> crate::metrics::Status {
        let c = &self.counters;
        let snap = self.list.snapshot();
        let mut st = crate::metrics::Status {
            shadow: self.runtime.as_ref().map(|r| r.cfg.shadow).unwrap_or(true),
            kill_state: self.runtime.as_ref().map(|r| r.kill.load(Ordering::Relaxed)).unwrap_or(0),
            uptime_s: unix_ns.saturating_sub(if self.started_unix_ns == 0 { c.first_unix_ns } else { self.started_unix_ns }) / 1_000_000_000,
            slot: c.last_slot,
            slot_age_ms: 0,
            positions_open: self.runtime.as_ref().map(|r| r.book.open_positions() as u32).unwrap_or(0),
            positions_paper: self.runtime.as_ref().map(|r| r.book.opened.saturating_sub(r.book.closed) as u32).unwrap_or(0),
            intents_built: self.runtime.as_ref().map(|r| r.counters.intents_built).unwrap_or(0),
            events_dropped: self.runtime.as_ref().map(|r| r.metrics.dropped()).unwrap_or(0),
            // the pre-confirmation coverage (criterion precondition 2): distinct triggers the
            // pre-confirmation feed delivered FIRST over all distinct triggers, once the backbone
            // has delivered any (2026-09-22; was never set — "hit -" on every plan)
            preconf_hit: {
                // 2026-10-03: the shred tier's firsts are in the denominator — they are triggers
                // the pre-confirmation feed did not bring first
                let behind = c.triggers_first_laser + c.triggers_first_ws + c.triggers_first_shred + c.triggers_first_preproc;
                let total = c.triggers_first_preconf + behind;
                if c.frames_preconf > 0 && total > 0 && behind > 0 { Some(c.triggers_first_preconf as f64 / total as f64) } else { None }
            },
            ..crate::metrics::Status::default()
        };
        if let Some(m) = self.meter.as_ref() {
            let (_, last24) = m.last_24h(unix_ns);
            let up_h = (st.uptime_s.max(1) as f64) / 3600.0;
            let this_run = (m.lifetime_total() - self.credits_at_start).max(0.0);
            st.credits = crate::metrics::CreditStat {
                total: m.lifetime_total(),
                last_24h: last24,
                per_hour: this_run / up_h.max(1.0 / 3600.0),
                budget: self.credit_budget,
                stopped: self.credit_budget > 0 && m.over_budget(self.credit_budget),
            };
            st.credit_stop = st.credits.stopped;
        }
        let dur = c.duration_s.max((unix_ns.saturating_sub(c.first_unix_ns) / 1_000_000_000) as f64).max(1.0);
        // the silence clock and the last error come from the SOURCE's own stats (§9.2)
        let stats_of = |id: StreamId| self.stream_stats.iter().find(|(s, _)| *s == id).map(|(_, st)| st);
        st.streams.push(crate::metrics::StreamStat {
            stream: StreamId::Ws,
            messages: c.frames_ws,
            bytes: c.bytes_ws,
            per_s: c.frames_ws as f64 / dur,
            gaps: c.gaps,
            reconnects: *c.controls.get("reconnect").unwrap_or(&0),
            silent_ms: stats_of(StreamId::Ws).map(|s| s.silent_ms.load(Ordering::Relaxed)).unwrap_or(0),
            slot: c.last_slot,
        });
        if c.frames_preconf > 0 {
            st.streams.push(crate::metrics::StreamStat {
                stream: StreamId::Preconf,
                messages: c.frames_preconf,
                bytes: c.bytes_preconf,
                per_s: c.frames_preconf as f64 / dur,
                gaps: 0,
                reconnects: 0,
                silent_ms: stats_of(StreamId::Preconf).map(|s| s.silent_ms.load(Ordering::Relaxed)).unwrap_or(0),
                slot: c.last_slot,
            });
        }
        // the shred tier (2026-10-03): the same line shape, when the feed delivered anything
        for (stream, messages, bytes) in [(StreamId::Shred, c.frames_shred, c.bytes_shred), (StreamId::Preproc, c.frames_preproc, c.bytes_preproc)] {
            if messages > 0 {
                st.streams.push(crate::metrics::StreamStat {
                    stream,
                    messages,
                    bytes,
                    per_s: messages as f64 / dur,
                    gaps: 0,
                    reconnects: 0,
                    silent_ms: stats_of(stream).map(|s| s.silent_ms.load(Ordering::Relaxed)).unwrap_or(0),
                    slot: stats_of(stream).map(|s| s.highest_slot.load(Ordering::Relaxed)).filter(|s| *s > 0).unwrap_or(c.last_slot),
                });
            }
        }
        for (_, s) in self.stream_stats.iter() {
            let e = s.last_error();
            if !e.is_empty() {
                st.last_error = e;
            }
        }
        st.list = Some(crate::metrics::ListStat {
            entries: snap.len() as u32,
            wallets: snap.n_wallets() as u32,
            creators: snap.n_creators() as u32,
            // review G1 / J1 (2026-10-03): the list's AGE as the stop counts it — from the scorer's
            // `generated_at` (`ListSnapshot::age_s`; from this load only when the file carries
            // none).  The field keeps its socket name (`metrics::ListStat`), so a list the scorer
            // wrote days ago no longer reads "reloaded 0s ago" at start
            reloaded_s_ago: snap.age_s(unix_ns),
            // §9.6 step 6: a list older than `list.max_age_s` stops new BUYs — the same
            // comparison `decide` makes (`DecideCtx.list_stale`), so the flag on the line is the
            // one that is actually in force
            stale: self.runtime.as_ref().map(|r| snap.age_s(unix_ns) > r.cfg.list_max_age_s).unwrap_or(false),
        });
        // §9.2: discards per terminal and the tier-2 mismatch count belong on the minute line
        st.xcheck_mismatches = c.xcheck_mismatches;
        // the holder-reward parse check (`holder_rewards.md` §4(2) item 2): the operator must see
        // it move on the MINUTE line, because a non-zero mismatch invalidates every lane-C buy
        // built from a pre-confirmation frame until the layout is re-read
        st.holder_flag = (c.holder_flag_checked, c.holder_flag_mismatch, c.holder_flag_unparsed);
        for (term, by) in c.discards_by_terminal.iter() {
            st.discards_by_terminal.insert(term.clone(), by.values().sum());
        }
        if let Some(rt) = self.runtime.as_ref() {
            st.triggers.seen = rt.counters.decisions;
            st.triggers.acted = rt.counters.acted;
            st.triggers.skipped = rt.counters.skipped;
            st.triggers.discarded = c.discards;
            st.triggers.by_reason = rt.counters.by_reason.clone();
            // live: the trade P&L of the closed live positions and the SOL the landing cost
            // (2026-09-22: the line had shown the paper figures and zero costs in live mode)
            st.pnl.all_sol = if rt.cfg.shadow { rt.counters.pnl_paper_sol } else { rt.counters.pnl_live_sol };
            st.pnl.hour_sol = rt.pnl_window_sol(unix_ns, 3_600_000_000_000);
            st.pnl.day_sol = rt.pnl_window_sol(unix_ns, 86_400_000_000_000);
            if !rt.cfg.shadow {
                st.costs.fees_sol = rt.counters.live.landed_cost_lamports as f64 / 1e9;
                st.costs.failed_copy_fees_sol = rt.counters.live.failed_cost_lamports as f64 / 1e9;
            }
        } else {
            st.triggers.seen = c.triggers;
        }
        st
    }
}
