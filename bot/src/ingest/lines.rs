//! The pipeline's data shapes: the kind-6 list record, one `triggers_<stamp>.jsonl` line, the
//! cross-check tallies and `counters.json`, plus the small helpers that build a decode kit's
//! contents (DECISIONS 49(a)).  Split out of `ingest/mod.rs` on 2026-09-20 so that file stays
//! inside the ~900-line rule; nothing moved and nothing changed shape.

use std::collections::BTreeMap;

use serde::Serialize;
use solana_pubkey::Pubkey;

use crate::detector::{CrossCheck, DiscardReason, LaunchArgs, Trigger};
use crate::envelope::TxView;
use crate::frame::{kind, ListSnapshotRecord, Record};
use crate::list::{ListSnapshot, Role2};
use crate::types::{EnvelopeKind, Lane, Side, StreamId, Venue};
use crate::wire::events::Event;
use crate::frame::Control;

/// The kind-6 record of a follow-list snapshot (SPEC §3.3: at start and on every reload).  It
/// carries the whole file, so the replay swaps the list at exactly the point the live run did —
/// which is why the reloader pushes this record instead of swapping the handle itself.
pub fn list_record_of(s: &ListSnapshot, recv_unix_ns: u64, recv_mono_ns: u64) -> Record {
    let payload = ListSnapshotRecord { path: s.path.display().to_string(), size: s.size, sha256: s.sha256_hex(), text: s.text.clone() };
    Record::new(kind::LIST, recv_unix_ns, recv_mono_ns, 0, serde_json::to_vec(&payload).unwrap_or_default())
}

/// One line of `triggers_<stamp>.jsonl` (field order = serialisation order, binding for the diff).
#[derive(Debug, Clone, Serialize)]
pub struct TriggerLine {
    pub seq: u64,
    pub ev: &'static str,
    pub stream: StreamId,
    pub slot: u64,
    pub txi: u32,
    pub recv_unix_ns: u64,
    pub sig: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envelope: Option<EnvelopeKind>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::types::pk58_opt")]
    pub lead: Option<Pubkey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<Role2>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane: Option<Lane>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub venue: Option<Venue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ix_index: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_lamports: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_exact: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens_out: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::types::pk58_opt")]
    pub mint: Option<Pubkey>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::types::pk58_opt")]
    pub curve_or_pool: Option<Pubkey>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::types::pk58_opt")]
    pub lead_token_account: Option<Pubkey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dedup_nonce: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch: Option<LaunchArgs>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discard: Option<DiscardReason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xcheck: Option<CrossCheck>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// `duplicate_feed` rows only (2026-09-30, step 3C): the feed whose copy of this signature
    /// was consumed first and decided, and this copy's `recv_mono_ns` minus that one's — how far
    /// behind the second feed was.  Negative = this copy was stamped earlier but consumed later
    /// (a merge reorder, `counters.merge_reordered`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_seen: Option<StreamId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feed_lead_ns: Option<i64>,
}

impl TriggerLine {
    pub fn new(seq: u64, ev: &'static str, stream: StreamId, rec: &Record) -> Self {
        Self {
            seq,
            ev,
            stream,
            slot: rec.slot_hint,
            txi: u32::MAX,
            recv_unix_ns: rec.recv_unix_ns,
            sig: String::new(),
            envelope: None,
            lead: None,
            role: None,
            lane: None,
            terminal: None,
            side: None,
            venue: None,
            ix_index: None,
            size_lamports: None,
            size_exact: None,
            tokens_out: None,
            mint: None,
            curve_or_pool: None,
            lead_token_account: None,
            dedup_nonce: None,
            launch: None,
            discard: None,
            xcheck: None,
            control: None,
            note: None,
            first_seen: None,
            feed_lead_ns: None,
        }
    }

    pub fn with_trigger(mut self, t: &Trigger, role: Option<Role2>) -> Self {
        self.slot = t.key.slot;
        self.txi = t.key.lead_txi;
        self.sig = bs58::encode(t.sig).into_string();
        self.envelope = Some(t.envelope);
        self.lead = Some(t.key.lead);
        self.role = role;
        self.lane = Some(t.key.lane);
        self.terminal = Some(t.terminal.label());
        self.side = Some(t.side);
        self.venue = Some(t.venue);
        self.ix_index = Some(t.ix_index);
        self.size_lamports = Some(t.size_lamports);
        self.size_exact = Some(t.size_exact);
        self.tokens_out = t.tokens_out;
        self.mint = Some(t.key.mint);
        self.curve_or_pool = Some(t.curve_or_pool);
        self.lead_token_account = t.lead_token_account;
        self.dedup_nonce = t.dedup.map(|d| d.1);
        self.launch = t.creator_launch.clone();
        self
    }
}

/// Cross-check tallies per terminal (SPEC §4.5, §11).
#[derive(Debug, Clone, Default, Serialize)]
pub struct XcheckCounts {
    pub n: u64,
    pub matched: u64,
    pub side_mismatch: u64,
    pub size_mismatch: u64,
    pub bound_violated: u64,
    pub no_event: u64,
    pub launch_match: u64,
    pub launch_mismatch: u64,
}

/// `counters.json`.
/// The ms bins of `FeedLead::hist` (upper edges, inclusive) and the overflow bin.
pub const FEED_LEAD_BINS: [(&str, u64); 9] = [
    ("le_0001ms", 1),
    ("le_0002ms", 2),
    ("le_0005ms", 5),
    ("le_0010ms", 10),
    ("le_0020ms", 20),
    ("le_0050ms", 50),
    ("le_0100ms", 100),
    ("le_0200ms", 200),
    ("le_0500ms", 500),
];
pub const FEED_LEAD_OVER: &str = "gt_0500ms";

/// How far behind the acted copy a second feed's copy of the same trigger arrived (2026-09-30).
#[derive(Debug, Clone, Default, Serialize)]
pub struct FeedLead {
    pub n: u64,
    pub sum_ms: f64,
    pub max_ms: f64,
    /// the second copy was STAMPED before the acted one (consumed later: a merge reorder) —
    /// counted here, not binned
    pub negative: u64,
    pub hist: BTreeMap<&'static str, u64>,
}

impl FeedLead {
    /// One lead, in ns: the later copy's stamp minus the earlier one's.
    pub fn note(&mut self, lead_ns: i64) {
        self.n += 1;
        if lead_ns < 0 {
            self.negative += 1;
            return;
        }
        let ms = lead_ns as f64 / 1e6;
        self.sum_ms += ms;
        self.max_ms = self.max_ms.max(ms);
        let bin = FEED_LEAD_BINS.iter().find(|(_, edge)| lead_ns as u64 <= edge * 1_000_000).map(|(name, _)| *name).unwrap_or(FEED_LEAD_OVER);
        *self.hist.entry(bin).or_insert(0) += 1;
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Counters {
    pub records: u64,
    pub records_by_kind: BTreeMap<u8, u64>,
    /// trigger rows the writer thread's queue refused (step 3D; dropped, counted — a run with
    /// a non-zero count is not replay-comparable)
    pub trigger_log_dropped: u64,
    pub frames_ws: u64,
    pub frames_preconf: u64,
    /// LaserStream records (kind 3), wired 2026-09-21
    pub frames_laser: u64,
    /// the shred tier (2026-10-03): transactions our deshredder handed over (kind 10) and
    /// `preprocessedSubscribe` frames (kind 11)
    pub frames_shred: u64,
    pub frames_preproc: u64,
    pub bytes_ws: u64,
    pub bytes_preconf: u64,
    pub bytes_laser: u64,
    pub bytes_shred: u64,
    pub bytes_preproc: u64,
    /// a kind-10 / kind-11 record whose prefix did not parse (a frame version this build does
    /// not read): each feed on its own line, like `preconf_parse_fail`
    pub shred_parse_fail: u64,
    pub preproc_parse_fail: u64,
    pub ws_replies: u64,
    pub ws_parse_fail: u64,
    pub ws_no_body: u64,
    pub ws_failed_tx: u64,
    pub envelope_fail: u64,
    pub envelope_legacy: u64,
    pub envelope_v0: u64,
    pub envelope_v1: u64,
    pub preconf_status_unexpected: u64,
    /// 2026-10-03: the pre-confirmation frames by their status byte — 1 success (acted on), 0
    /// failed, 2 unknown (a BAM frame carries no outcome).  With `include_bam` on, `unknown` is
    /// what the bot receives, pays for and does not act on.
    pub preconf_status_success: u64,
    pub preconf_status_failed: u64,
    pub preconf_status_unknown: u64,
    /// a pre-confirmation frame whose 18-byte prefix did not parse — its own counter, never
    /// `ws_parse_fail`: the frame format documents "always check the version byte first"
    /// (`streams.md`), so a version change on that feed must be visible on its own line
    pub preconf_parse_fail: u64,
    /// a kind-3 record that did not decode as a `SubscribeUpdate`
    pub laser_parse_fail: u64,
    /// kind-3 updates that are not transactions (pings, slot marks, block metas) — counted, not errors
    pub laser_non_tx: u64,
    /// transactions this feed delivered with `meta.err` set — never triggers, like `ws_failed_tx`
    pub laser_failed_tx: u64,
    /// live: `BlockMeta` updates (the blockhash lane's lifetime), nonce-account updates, and OUR
    /// transactions through the `own` filter (failed included)
    pub laser_meta: u64,
    pub laser_account: u64,
    pub laser_own_tx: u64,
    /// 2026-09-22: the same transaction on a second feed — its trigger decided once, its
    /// events applied once (`Pipeline::seen_triggers` / `seen_events`)
    pub dup_trigger_feed: u64,
    pub dup_events_feed: u64,
    /// 2026-09-30 (step 3C): per feed pair `"<acted feed>><second feed>"`, how far behind the
    /// acted copy the second feed's copy of the same trigger arrived (`duplicate_feed` rows) —
    /// the pre-confirmation lead over LaserStream measured per trigger, in the run's own counters
    pub feed_lead: BTreeMap<String, FeedLead>,
    /// 2026-09-30 (step 3C): the live merge emits a head at once (no settle hold); these say how
    /// often the emitted order differed from the stamp order the replay uses, and the worst gap
    /// (`streams::merge::MergeStats`; `bot/EXIT_CRITERION.md` replay-clean tolerance).  Replay: 0
    pub merge_reordered: u64,
    pub merge_reorder_max_ns: u64,
    pub merge_injector_waits: u64,
    /// 2026-09-22: boundaries run on the stall watchdog's clock while every feed was silent
    pub stall_ticks: u64,
    pub not_listed: u64,
    pub no_pump_ix: u64,
    pub triggers: u64,
    /// 2026-09-22: DISTINCT triggers by the feed that delivered them first — the pre-confirmation
    /// coverage the criterion gates on is `preconf / (preconf + laser + ws)`: a trigger the
    /// backbone delivered first is one the pre-confirmation feed missed or brought too late
    pub triggers_first_preconf: u64,
    pub triggers_first_laser: u64,
    pub triggers_first_ws: u64,
    /// 2026-10-03: … and by the shred tier.  `shred + preproc` over all five is the share of
    /// triggers the backbone would have shown first without it; `feed_lead["shred>laser"]` says
    /// by how many milliseconds it was earlier.
    pub triggers_first_shred: u64,
    pub triggers_first_preproc: u64,
    /// triggers decided on a trigger feed that the backbone never showed within
    /// `ingest::CONFIRM_SLOTS` — the lead's transaction failed, or its block did not stay — and
    /// the same per feed.  Over `triggers_first_<feed>` it is the rate at which a sighting
    /// without an outcome was a false one.
    pub triggers_unconfirmed: u64,
    pub unconfirmed_by_feed: BTreeMap<String, u64>,
    /// still waiting for the backbone when the run ended
    pub triggers_pending_confirm: u64,
    /// 2026-10-03, the outcome rule (DECISIONS 91(m)).  A trigger read from a shred carries no
    /// outcome.  `sightings_held`: such a first copy that was NOT decided (rows `ev: "sighting"`),
    /// by reason — `observe` (the tier is not allowed to act), `lead_pending` (the lead already
    /// has an acted trigger the backbone has not confirmed), `lead_suspended` (the lead had a
    /// trigger the backbone never confirmed) — and by feed.  `sightings_decided_later`: held
    /// sightings decided when a copy WITH an outcome arrived (their lead over that copy is in
    /// `feed_lead`).  `sightings_unconfirmed`: held sightings the backbone never showed — the
    /// false triggers the rule kept the bot from acting on.  `acted_without_outcome`: decided
    /// on the shred copy itself (only with `streams.act_without_outcome`).  `leads_suspended`:
    /// suspensions started.  (With the cells set one by one, review 2026-10-03, a sighting held
    /// by a cell that is off can be decided by a LATER copy with no outcome from a cell that is
    /// on: it is in `sightings_held` and `acted_without_outcome`, not in `sightings_decided_later`.)
    pub sightings_held: u64,
    pub sightings_held_by_reason: BTreeMap<String, u64>,
    pub sightings_first_shred: u64,
    pub sightings_first_preproc: u64,
    /// … and on the pre-confirmation feed with status "unknown" — BAM frames (DECISIONS 91(q))
    pub sightings_first_preconf: u64,
    pub sightings_decided_later: u64,
    pub sightings_unconfirmed: u64,
    pub acted_without_outcome: u64,
    pub leads_suspended: u64,
    /// Review 2026-10-03 — the outcome rule PER CELL (`outcome::OutcomeCell`; keys `bam/C`,
    /// `bam/W`, `shred/C`, `shred/W`: a BAM pre-confirmation or a shred copy, raw or decoded, of a
    /// listed creator's launch or of a listed wallet's buy).  BUYS and LAUNCHES only — what the
    /// bot acts on; a listed sell stays in the totals above.  A Padre intent counts once, on its
    /// first transaction.  These are what the shadow run measures before any cell is turned on
    /// (`docs/review_2026-10-03/A_streams/design_act_without_outcome.md` §5).
    ///
    /// `sightings_first_by_cell`: a copy with no outcome that was the trigger's FIRST copy, held or
    /// acted on, by that copy's cell.  Each ends in exactly one of the next three, or is still
    /// waiting at the end of the run.
    pub sightings_first_by_cell: BTreeMap<String, u64>,
    /// …CONFIRMED by the backbone: the histogram (the `feed_lead` bins) of first copy → the first
    /// copy WITH an outcome (a pre-confirmation success, or the backbone's copy) — what acting on
    /// the sighting would have gained.  `n` is the count confirmed.
    pub sighting_lead_ms_by_cell: BTreeMap<String, FeedLead>,
    /// …FALSE: never shown by the backbone within `CONFIRM_SLOTS` — it failed, or its block did
    /// not stay — while the backbone had no gap.
    pub sightings_false_by_cell: BTreeMap<String, u64>,
    /// …NOT JUDGED: never shown by the backbone, but a backbone gap overlapped the wait, so
    /// nothing is known.  Never in `sightings_false_by_cell`: one reconnect would otherwise read
    /// as a burst of false sightings.  (The totals above — `sightings_unconfirmed`,
    /// `triggers_unconfirmed` — and the mute's rate count these as before.)
    pub sightings_unjudged_by_cell: BTreeMap<String, u64>,
    /// decided with no outcome, by the cell of the copy that was acted on (a cell that is on)
    pub acted_without_outcome_by_cell: BTreeMap<String, u64>,
    /// …and never shown by the backbone within `CONFIRM_SLOTS`, the backbone whole: over
    /// `acted_without_outcome_by_cell` it is the rate at which acting in that cell was wrong
    pub triggers_unconfirmed_by_cell: BTreeMap<String, u64>,
    /// 2026-10-03 (DECISIONS 91(o)): listed addresses left out of the trigger feeds'
    /// subscriptions after `streams.mute_after_unconfirmed` failures in a row (rows
    /// `ev: "muted"`), and put back when their time was up (`ev: "unmuted"`)
    pub leads_muted: u64,
    pub leads_unmuted: u64,
    pub triggers_by_terminal: BTreeMap<String, u64>,
    pub buys_by_terminal: BTreeMap<String, u64>,
    pub sells_by_terminal: BTreeMap<String, u64>,
    pub launches: u64,
    pub bound_sizes: u64,
    pub discards: u64,
    pub discards_by_terminal: BTreeMap<String, BTreeMap<String, u64>>,
    pub discards_by_hour: BTreeMap<String, BTreeMap<String, u64>>,
    pub ignores_by_terminal: BTreeMap<String, u64>,
    pub duplicates: u64,
    pub xcheck_by_terminal: BTreeMap<String, XcheckCounts>,
    pub xcheck_mismatches: u64,
    /// launches where the parsed `is_holder_reward` could be compared against the mint's own
    /// `CreateEvent` (`holder_rewards.md` §4(2) item 2)
    pub holder_flag_checked: u64,
    /// …and disagreed: the `create_v2` argument layout moved.  Zero over a day of launches is
    /// what licenses the lane-C buy to trust the pre-confirmation parse.
    pub holder_flag_mismatch: u64,
    /// the instruction bytes did not decode as a Borsh bool (or a terminal wrapper's layout grew),
    /// so the parse produced `None` and the event had to supply the flag
    pub holder_flag_unparsed: u64,
    /// the lookup-table cache (DECISIONS 46): the two named miss counters, the 46(e) coin
    /// refusal, and the per-terminal comparison against `meta.loadedAddresses` — which is exactly
    /// which triggers a live pre-confirmation bot would have missed (46 refinement (iii))
    pub alt: crate::alt::AltStats,
    /// drift alarms raised (DECISIONS 49(a)) and decode kits written
    pub drift_alarms: u64,
    /// …of which the FLOOR's (review 2026-10-03, `drift.rs`): a terminal that decoded less than
    /// half of its trades over at least ten `layout_drift` / `unknown` discards — raised inside
    /// the hour, at level 3, once per terminal per hour
    pub drift_floor_alarms: u64,
    pub decode_kits: u64,
    /// kits an alarm asked for that `max_kits` refused (`drift.rs` `write_kit`): without it a run
    /// that hit the cap looks like a run with fewer alarms worth investigating
    pub decode_kits_suppressed: u64,
    /// DECISIONS 49(b), the paper arm: discarded triggers the backbone later showed to be BUYS,
    /// which is where a default-size late entry would have gone in
    pub late_default_buys: u64,
    /// …and the ones it showed to be SELLS — a default-size entry would have bought blind into
    /// the wallet's exit on these.  This counter IS decision 49's argument, measured on our own
    /// feed: "what is missing is the side, not the size".
    pub late_default_wrong_side: u64,
    /// a discard the backbone never explained (no event for the lead in the frame)
    pub late_default_unknown: u64,
    /// discards the arm REFUSED to value: structurally untradable classifications
    /// (`non_sol_quote`, `usdc_*`, `two_sided`, `percentage_sell`, `layout_drift`, …), which are
    /// the majority of Axiom's and Padre's discard rows and could never be entered at any fill
    /// (DECISIONS 50(b)).  Keeping them out of the arm keeps its denominator honest; keeping the
    /// count keeps it auditable (`ingest::late_default_applies`)
    pub late_default_untradable: u64,
    pub gaps: u64,
    /// 2026-10-03: gaps on a trigger feed (a pre-confirmation reconnect, a recorder drop on the
    /// shred file).  Logged, and they void nothing: the backbone carries the state.
    pub trigger_feed_gaps: u64,
    pub drops_reported: u64,
    pub controls: BTreeMap<String, u64>,
    pub list_reloads: u64,
    pub list_reload_failures: u64,
    pub clock_marks: u64,
    pub first_slot: u64,
    pub last_slot: u64,
    pub first_unix_ns: u64,
    pub last_unix_ns: u64,
    pub duration_s: f64,
    pub frames_per_s: f64,
    pub bytes_per_s: f64,
    pub list_len: usize,
    pub list_sha256: String,
    pub recorder_dropped: u64,
    pub max_rss_kb: u64,
    /// the shred source's own numbers (2026-10-03): packets, erasure sets, recoveries, what the
    /// follow-list filter handed over.  Absent when the feed is off, and on replay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shred: Option<crate::streams::shred::ShredReport>,
}

impl Counters {
    pub fn bump(map: &mut BTreeMap<String, u64>, k: String) {
        *map.entry(k).or_insert(0) += 1;
    }

    /// A `duplicate_feed` sighting: `lead_ns` = the second copy's stamp minus the acted copy's.
    pub fn note_feed_lead(&mut self, first: StreamId, second: StreamId, lead_ns: i64) {
        self.feed_lead.entry(format!("{}>{}", first.label(), second.label())).or_default().note(lead_ns);
    }

    pub fn finish(&mut self) {
        let ns = self.last_unix_ns.saturating_sub(self.first_unix_ns);
        self.duration_s = ns as f64 / 1e9;
        if ns > 0 {
            let s = self.duration_s;
            self.frames_per_s = (self.frames_ws + self.frames_preconf + self.frames_laser + self.frames_shred + self.frames_preproc) as f64 / s;
            self.bytes_per_s = (self.bytes_ws + self.bytes_preconf + self.bytes_laser + self.bytes_shred + self.bytes_preproc) as f64 / s;
        }
        self.max_rss_kb = max_rss_kb();
    }
}

/// `VmHWM` from `/proc/self/status` (kB), 0 when unreadable.
pub fn max_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok())))
        .unwrap_or(0)
}

/// The raw wire bytes, base64 — half of what a re-decode starts from (DECISIONS 49(a)).
pub fn base64_of(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// The account list AS THE BOT RESOLVED IT: the static keys, then the ALT-loaded addresses the
/// cache named, `?` where it could not.  This is the half that had to be reconstructed by hand for
/// Padre (DECISIONS 45, 49(a)).
pub fn resolved_accounts(view: &TxView) -> Vec<String> {
    view.keys
        .iter()
        .map(|k| k.to_string())
        .chain(view.loaded.iter().map(|k| match k {
            Some(k) => k.to_string(),
            None => "?".to_string(),
        }))
        .collect()
}

/// The backbone's own events for the transaction — the ground truth a re-derived layout is checked
/// against (decision 45 re-derived Axiom's hop ids exactly this way: "83 buys where declared SOL in
/// − (sol + fee + creator fee) ∈ {0, −1}, 491 of 491 sells where the declared bound ≥ the event's
/// token amount").  Written by hand rather than derived, so the kit carries the fields a
/// re-decode compares against and nothing else.
pub fn events_json(events: &[(u32, Event)]) -> Vec<serde_json::Value> {
    events
        .iter()
        .map(|(i, e)| match e {
            Event::Trade(t) => serde_json::json!({
                "ix": i, "event": "trade", "mint": t.mint.to_string(), "user": t.user.to_string(),
                "is_buy": t.is_buy, "sol_amount": t.sol_amount, "token_amount": t.token_amount,
                "fee": t.fee, "creator_fee": t.creator_fee, "buy_total": t.buy_total(),
                "virtual_sol_reserves": t.virtual_sol_reserves, "virtual_token_reserves": t.virtual_token_reserves,
            }),
            Event::Create(c) => serde_json::json!({
                "ix": i, "event": "create", "mint": c.mint.to_string(), "creator": c.creator.to_string(),
                "user": c.user.to_string(), "is_holder_reward": c.is_holder_reward,
            }),
            Event::Complete(c) => serde_json::json!({"ix": i, "event": "complete", "mint": c.mint.to_string()}),
        })
        .collect()
}
