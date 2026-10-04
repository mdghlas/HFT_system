//! The three JSONL line shapes the run writes (bot/SPEC.md §10.11, §11): `decisions_<stamp>.jsonl`,
//! `intents_<stamp>.jsonl` and the per-copy record inside an intent.
//!
//! Split out of `runtime/mod.rs` to keep every file under the 900-line rule; the FIELD ORDER of
//! each struct is the serialisation order, and the §11 replay-clean diff is a line diff — so a
//! field may be added at the end, never reordered.

use std::collections::BTreeMap;

use serde::Serialize;
use solana_pubkey::Pubkey;

use crate::types::{EnvelopeKind, Lane, Side};

/// One line of `decisions_<stamp>.jsonl` (field order = serialisation order, binding for the diff).
#[derive(Debug, Clone, Serialize)]
pub struct DecisionLine {
    pub seq: u64,
    pub ev: &'static str,
    pub lane: Lane,
    #[serde(with = "crate::types::pk58")]
    pub mint: Pubkey,
    pub slot: u64,
    #[serde(with = "crate::types::pk58")]
    pub lead: Pubkey,
    pub lead_txi: u32,
    pub sig: String,
    pub first_seen: crate::types::StreamId,
    pub terminal: String,
    pub side: Side,
    pub size_lamports: u64,
    pub size_exact: bool,
    pub class: String,
    pub engine_class: Option<String>,
    pub decision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intent_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_veto: Option<String>,
    // the §5 item 4 flags, written on EVERY row so the §11 join filters both sides identically
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age_slots: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curve_real_sol: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mayhem: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub self_buy: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curve_side_lamports: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r1: Option<(u64, u64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_floor_source: Option<String>,
    /// the side-wallet volume the buy quote projected behind the trigger (lamports; 0 = none)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side_sol_lamports: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provisional: Option<bool>,
    /// the frame carried a `transactionIndex`.  `lead_txi` above is the SCORER's spelling of the
    /// key (`types::join_txi`: unknown → 0, `scorer/src/decode.rs:873-874`), so this flag is the
    /// only place the unknown case is visible — the §11 join prints it as `missing_txi`.
    pub txi_known: bool,
    /// step 3E (2026-09-30): what the per-lead guard projected — written only while the
    /// config's `landing.guard_rule` is `per_lead`, so a `tight` run writes the same line as
    /// before.  The strangers' SOL projected behind the side wallets, how many the rule admitted
    /// for the lead's tercile, and that tercile (`unknown` when the lead carries no hint).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strangers_sol_lamports: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strangers_admitted: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard_tercile: Option<String>,
    /// review batch 8 (2026-10-04): the lead's contention third (`low` / `mid` / `high`, resolved
    /// as the fee and guard rules resolve it, `guard_rule::resolve_tercile`) and the scorer's
    /// `ev_arrival` for it — on EVERY row of a listed lead, act or skip, so the landing and arm
    /// reports can split by them.  Each is written only when the list carries it: a run on a
    /// list without the hints writes the same line as before (absent = the list carried none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contention_tercile: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ev_arrival: Option<f64>,
}

/// One line of `intents_<stamp>.jsonl` (SPEC §10.11; `accounts_at_slot` is step 4's sync-test
/// field and is written as an empty object here).
#[derive(Debug, Clone, Serialize)]
pub struct IntentLine {
    pub intent_id: u64,
    pub template: String,
    pub envelope: EnvelopeKind,
    pub slot: u64,
    #[serde(with = "crate::types::pk58")]
    pub mint: Pubkey,
    pub position_id: Option<u64>,
    pub signed_tx_base64: String,
    pub unsigned_hash: String,
    pub bytes_len: u16,
    pub index_map: Vec<(String, u8)>,
    pub expected_fill: u64,
    pub deadline_slot: u64,
    /// the engine's own size when the LIVE position cap clamped it (`decide::RiskSnapshot::clamp_size`,
    /// the landing test's fixed 0.01 SOL); absent when nothing clamped, so shadow lines are unchanged
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_clamped_from: Option<u64>,
    pub nonce: Option<String>,
    pub seed: String,
    pub copies: Vec<CopyLine>,
    pub provisional: bool,
    pub paper: bool,
    /// SPEC §10.11: what the harness seeds into LiteSVM to replay this intent — the bot's own
    /// cache at the trigger slot, `{pubkey: {owner, lamports, data_base64, source}}`.  `source`
    /// is `rpc` for an account this run actually read (`Global`, `FeeConfig`, the rent sysvar)
    /// and `synth` for one rebuilt from the cache's numbers (the bonding curve: the bot never
    /// reads that account — the whole decision runs off the subscription, DECISIONS 44 — so its
    /// bytes are assembled from the `CurveState` the events built, with the IDL as the layout
    /// source).  Empty on a template the sync test does not replay.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub accounts_at_slot: BTreeMap<String, AccountAtSlot>,
    /// step 3B (2026-09-30): how the BUY's priority was priced — written only while the engine's
    /// `landing.priority_fee_rule` is on, so a run with the rule off writes the same line as
    /// before.  `fee_source` = `estimate` / `flat_premium`; the estimate's µlamports per CU and
    /// its age at the trigger; the lead's contention tercile the premium used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate_micro_per_cu: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate_age_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contention_tercile: Option<String>,
}

/// One account of `IntentLine::accounts_at_slot` (SPEC §10.11, fixture-shaped like
/// `program/fixtures/*.json`).
#[derive(Debug, Clone, Serialize)]
pub struct AccountAtSlot {
    pub owner: String,
    pub lamports: u64,
    pub data_base64: String,
    /// `rpc` (read from chain this run) or `synth` (rebuilt from the cache)
    pub source: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct CopyLine {
    pub relay: String,
    pub sig: String,
    #[serde(with = "crate::types::pk58")]
    pub tip_account: Pubkey,
    pub tip_lamports: u64,
    pub tip_account_placeholder: bool,
    /// 2026-09-30 (step 3A part 3, `burst.rs`): the burst path this copy is (a sell's is its
    /// relay), the Sender region it went to (`""` when not chosen by region) and its own priority
    /// fee — appended, so lines written before this date differ only by their absence
    pub path: String,
    pub region: String,
    pub priority_fee_lamports: u64,
}

/// What the rows say about a lead beside its class (review batch 8, 2026-10-04), read off the
/// list entry ONCE, when the trigger is decided: its contention third, the scorer's
/// `ev_arrival`, and its side wallets by identity.  Report material — no decision reads it; a
/// BUY carries it to its landing (`SentBuy`), so the open row is judged on what the list said
/// at the time of the buy, whatever the scorer has rewritten since.  It borrows the entry:
/// nothing is copied unless a live BUY is sent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LeadTags<'a> {
    pub tercile: Option<crate::fee_rule::Tercile>,
    pub ev_arrival: Option<f64>,
    pub side_wallets: Option<&'a [Pubkey]>,
}

impl<'a> LeadTags<'a> {
    pub fn of(entry: Option<&'a crate::list::FollowEntry>, bounds: Option<&crate::guard_rule::TercileBounds>) -> LeadTags<'a> {
        let Some(e) = entry else { return LeadTags::default() };
        LeadTags { tercile: crate::guard_rule::resolve_tercile(e.contention_tercile, e.contention_share, bounds), ev_arrival: e.ev_arrival, side_wallets: e.side_wallets.as_deref() }
    }
}
