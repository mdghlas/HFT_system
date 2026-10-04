//! The landing engine, shadow (bot/SPEC.md §6.5–§6.7): the `Sender` trait and its one
//! shadow implementation, `Intent` / `CopyRecord`, the throw-away key, per-intent seeds, the
//! synthetic nonce pool.  Sending is disabled by construction: `ShadowSender` records and opens
//! no socket, and no other `Sender` exists in the default build (the `live` feature, Phase 4,
//! is the only thing that may add one).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;

use crate::templates::{Built, Role, Template, TemplateRecord};
use crate::types::NonceLease;
use crate::wire::{self, WireError};

// ------------------------------------------------------------------ §6.6 the send interface

/// What a `Sender` did with one copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendOutcome {
    /// shadow: recorded, nothing left the process
    Recorded,
    /// live (Phase 4): handed to the relay
    Sent,
    Failed(String),
}

/// SPEC §6.6.  `bytes` = the signed wire bytes of this copy.
///
/// Sealed: only this crate can implement it (`sealed::Sealed` is private), so "no other
/// `Sender` exists in the default build" is a property of the type system, not a convention —
/// a live sender (Phase 4) is added here under the `live` feature and nowhere else.
pub trait Sender: sealed::Sealed + Send + Sync {
    fn send(&self, intent: &Intent, copy: &CopyRecord, bytes: &[u8]) -> SendOutcome;
    /// A copy no relay took (rate-limited, transport failure, or the relay rejected it) can never
    /// land: the verdict must not wait for it.  The shadow sender refuses nothing (2026-09-22:
    /// the dead node1 lane's copy kept every sell intent alive, and the poll re-armed a
    /// curve-complete position 50 times at 0.0005 SOL a copy).
    fn is_refused(&self, _sig: &str) -> bool {
        false
    }
}

pub(crate) mod sealed {
    pub trait Sealed {}
    impl Sealed for super::ShadowSender {}
    // `relay::LiveSender` implements it too, under the `live` feature — the ONLY other sender
}

/// serde for a 64-byte signature as base58 text — lives in `types` (shared with the detector).
pub use crate::types::sig64;

/// One record per shadow "send" (SPEC §6.6): what a relay client would have received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadowSendRecord {
    pub intent_id: u64,
    pub relay: String,
    #[serde(with = "sig64")]
    pub sig: [u8; 64],
    pub tip_account: Pubkey,
    pub tip_lamports: u64,
    pub tip_account_placeholder: bool,
    pub bytes_len: u16,
    pub unsigned_hash: [u8; 32],
    pub mono_ns: u64,
    /// the burst path, its region and its own priority (2026-09-30, `burst.rs`); absent in
    /// records written before that date
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub priority_fee_lamports: u64,
}

/// The shadow sender: records `{intent_id, relay, sig, tip_account, tip_lamports, bytes_len,
/// unsigned_hash, mono_ns}` and returns `Recorded`.  It holds no socket, no client, no URL.
///
/// Review B2 (2026-10-03): the records went into a `Vec` that nothing in a run drains — a shadow
/// run's memory grew by one record per copy (35 per intent with the burst) for as long as it ran.
/// The sender keeps the newest `KEEP` records now (a ring: what a test or a report reads back)
/// and counts every copy it was handed.  The run's own evidence is elsewhere and unchanged: the
/// copies are on the intent line, the in-box timing in the runtime's counters
/// (`RuntimeCounters::in_box_first_us_hist` / `in_box_last_us_hist`).
#[derive(Debug, Default)]
pub struct ShadowSender {
    records: Mutex<std::collections::VecDeque<ShadowSendRecord>>,
    sent: std::sync::atomic::AtomicU64,
}

impl ShadowSender {
    /// How many records the sender keeps — the newest; ≥ 14 intents of the 35-path burst.
    pub const KEEP: usize = 512;

    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the kept records, oldest first (the send order).
    pub fn drain(&self) -> Vec<ShadowSendRecord> {
        match self.records.lock() {
            Ok(mut g) => std::mem::take(&mut *g).into(),
            Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()).into(),
        }
    }

    pub fn len(&self) -> usize {
        self.records.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every copy this sender was handed since it was made, kept or not.
    pub fn sent_total(&self) -> u64 {
        self.sent.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl Sender for ShadowSender {
    fn send(&self, intent: &Intent, copy: &CopyRecord, bytes: &[u8]) -> SendOutcome {
        let rec = ShadowSendRecord {
            intent_id: intent.id,
            relay: copy.relay.clone(),
            sig: copy.sig,
            tip_account: copy.tip_account,
            tip_lamports: copy.tip_lamports,
            tip_account_placeholder: copy.tip_account_placeholder,
            bytes_len: bytes.len() as u16,
            unsigned_hash: copy.unsigned_hash,
            mono_ns: copy.sent_mono_ns,
            path: copy.path.clone(),
            region: copy.region.clone(),
            priority_fee_lamports: copy.priority_fee_lamports,
        };
        self.sent.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // a poisoned lock (a panic while pushing) still holds a valid ring: recover it like `drain`
        let mut g = match self.records.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if g.len() >= Self::KEEP {
            g.pop_front();
        }
        g.push_back(rec);
        SendOutcome::Recorded
    }
}

// ------------------------------------------------------------------ §2 intent types

/// One copy of an intent: the relay it went to and what it carried (SPEC §2).
/// [design] `unsigned_hash`, `bytes_len` and `tip_account_placeholder` are per copy because each
/// relay's copy is a distinct transaction (its own tip account → its own signature).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyRecord {
    pub relay: String,
    #[serde(with = "sig64")]
    pub sig: [u8; 64],
    pub tip_account: Pubkey,
    pub tip_lamports: u64,
    /// the hot path's send stamp — the moment `send_copies` handed the copies to the sender — on
    /// the process's monotonic clock (`streams::LiveClock`, the base `Trigger.recv_mono_ns` is
    /// stamped on).  Until 2026-09-30 this field held the trigger's receive stamp (0 for a sell);
    /// that moved to `trigger_recv_mono_ns`, so `sent_mono_ns − trigger_recv_mono_ns` is the
    /// in-box path from receive to send (`docs/NEXT_SESSION.md` step 2 item 1)
    pub sent_mono_ns: u64,
    /// the trigger's receive stamp on the same clock; 0 for a sell, RECLAIM or SWEEP (no
    /// trigger); absent in records written before 2026-09-30
    #[serde(default)]
    pub trigger_recv_mono_ns: u64,
    pub unsigned_hash: [u8; 32],
    pub bytes_len: u16,
    pub tip_account_placeholder: bool,
    /// 2026-09-30 (step 3A part 3, `burst.rs`): the burst path this copy is — a sell's or a
    /// service copy's is its relay — the Sender region it went to (`""` when not chosen by
    /// region) and the priority fee it carries (its own `SetComputeUnitPrice`, no longer the
    /// intent's one value).  Absent in records written before that date.
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub priority_fee_lamports: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntentState {
    Built,
    Sent,
    Opened { slot: u64 },
    Dead { why: String },
    Reclaiming { since_slot: u64 },
}

/// SPEC §2 `Intent`.  `plan: Option<IntentPlan>` joins in step 3 with `decide.rs` [design:
/// the type does not exist yet; the field is added with its module].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intent {
    /// `book.json next_intent_id`, monotonic, checkpointed before the send
    pub id: u64,
    pub template: Template,
    pub mint: Pubkey,
    pub built_slot: u64,
    /// one nonce per intent (BUY, RECLAIM); `None` on the blockhash lane
    pub nonce: Option<NonceLease>,
    /// the record of the first copy built (the `IndexMap` is identical across copies)
    pub record: TemplateRecord,
    /// 12 hex chars of `sha256(signer_pubkey ‖ id ‖ run_id)`: deterministic, never reused
    pub seed: [u8; 12],
    pub copies: Vec<CopyRecord>,
    pub state: IntentState,
}

// ------------------------------------------------------------------ §6.5 the throw-away key

/// The shadow key, derived from the config's fixed 32-byte seed (`keys.shadow_seed`): ed25519
/// signatures are deterministic, so replays of one install produce byte-identical logs.  Its
/// pubkey is logged once with the banner `NEVER FUND`.  The same derivation
/// (`Keypair::new_from_array`) is what the harness used for the golden vectors' `hot`.
pub fn shadow_keypair(seed: &[u8; 32]) -> Keypair {
    Keypair::new_from_array(*seed)
}

pub const NEVER_FUND_BANNER: &str = "NEVER FUND: shadow key (throw-away, derived from keys.shadow_seed)";

/// `Intent.seed` (SPEC §2): the first 12 hex characters of `sha256(signer_pubkey ‖ id LE ‖ run_id LE)`.
pub fn seed_for(signer: &Pubkey, intent_id: u64, run_id: u64) -> [u8; 12] {
    let mut h = Sha256::new();
    h.update(signer.as_ref());
    h.update(intent_id.to_le_bytes());
    h.update(run_id.to_le_bytes());
    let digest = h.finalize();
    let mut out = [0u8; 12];
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for (i, byte) in digest.iter().take(6).enumerate() {
        out[2 * i] = HEX[(byte >> 4) as usize];
        out[2 * i + 1] = HEX[(byte & 0x0f) as usize];
    }
    out
}

// ------------------------------------------------------------------ §6.7 the nonce pool

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NonceState {
    Free,
    InFlight(u64),
    Reclaiming(u64),
}

/// A real durable-nonce account's stored value: bytes 40..72 of its 80-byte state
/// (`NonceVersions::Current(State::Initialized(Data { authority, durable_nonce, fee_calculator }))`;
/// `program/SPEC.md` §5.1b, E §E17).  `None` for anything that is not an initialised
/// current-version nonce — an uninitialised or legacy account must never be signed against.
pub fn nonce_value_from_account(data: &[u8]) -> Option<[u8; 32]> {
    if data.len() < 80 {
        return None;
    }
    let version = u32::from_le_bytes(data[0..4].try_into().ok()?);
    let state = u32::from_le_bytes(data[4..8].try_into().ok()?);
    if version != 1 || state != 1 {
        return None;
    }
    data[40..72].try_into().ok()
}

/// The authority of an initialised nonce account (bytes 8..40).
pub fn nonce_authority_from_account(data: &[u8]) -> Option<Pubkey> {
    nonce_value_from_account(data)?;
    Some(Pubkey::new_from_array(data[8..40].try_into().ok()?))
}

/// One entry of `nonces.json` (SPEC §6.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonceSlot {
    pub pubkey: Pubkey,
    pub value: [u8; 32],
    pub state: NonceState,
    pub synthetic: bool,
    /// the `i` of `nonce{i}` (synthetic) — 0 for a live account
    pub index: u32,
    /// how many paper landings advanced it (synthetic)
    pub use_count: u64,
    /// review F3 (2026-10-03): the slot `value` was last seen at (the stream's update slot, a
    /// read's context slot) — an older observation is stale and never applied
    #[serde(default)]
    pub seen_slot: u64,
    /// review F3: the order the live slots came back to the pool in (`advance`): a lease takes
    /// the free slot that came back LONGEST ago (0 = never leased, or synthetic)
    #[serde(default)]
    pub freed_seq: u64,
}

/// Where a nonce value was seen (review F3, 2026-10-03).  The stream's account update IS the
/// write; a `getAccountInfo` is served by a node that may not have replayed that slot's write
/// yet, so a read never displaces a value already seen at its own slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonceSeen {
    Stream,
    Read,
}

/// What one observation did to the pool (`NoncePool::observe`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observed {
    /// the value moved: the slot's previous value
    Changed([u8; 32]),
    /// the pool already holds this value
    Same,
    /// older than what the pool holds (a node behind the stream): ignored
    Stale,
    /// not a live slot of the pool
    Unknown,
}

/// The pool.  Shadow: synthetic (`create_with_seed(shadow_pubkey, "nonce{i}", System)`, values
/// `sha256("nonce" ‖ i ‖ run_id ‖ use_count)`, advanced on every paper landing).  Live (Phase 4):
/// 2–8 real accounts, values read from chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoncePool {
    pub run_id: u64,
    pub slots: Vec<NonceSlot>,
}

impl NoncePool {
    /// `size` synthetic nonces for `base` (the shadow pubkey).  [design] the hash input is
    /// `b"nonce" ‖ i as u32 LE ‖ run_id u64 LE ‖ use_count u64 LE`.
    pub fn synthetic(base: &Pubkey, size: u32, run_id: u64) -> Result<Self, WireError> {
        let mut slots = Vec::with_capacity(size as usize);
        for i in 0..size {
            slots.push(NonceSlot {
                pubkey: wire::nonce_address(base, i)?,
                value: synthetic_value(i, run_id, 0),
                state: NonceState::Free,
                synthetic: true,
                index: i,
                use_count: 0,
                seen_slot: 0,
                freed_seq: 0,
            });
        }
        Ok(Self { run_id, slots })
    }

    /// The LIVE pool (2026-09-21): the config's `keys.nonce_pool` accounts with the values read
    /// from chain at start-up (`getMultipleAccounts`, `nonce_value_from_account`).  A value
    /// arrives later on the LaserStream `accounts` filter and after every verdict
    /// (`program/SPEC.md` §5.1b); `advance(account, Some(value))` is the only way it moves.
    pub fn live(accounts: Vec<(Pubkey, [u8; 32])>, run_id: u64) -> Self {
        let slots = accounts
            .into_iter()
            .map(|(pubkey, value)| NonceSlot { pubkey, value, state: NonceState::Free, synthetic: false, index: 0, use_count: 0, seen_slot: 0, freed_seq: 0 })
            .collect();
        Self { run_id, slots }
    }

    /// A stored value the chain reports at `slot` (stream or read) that differs from the pool's:
    /// the nonce was advanced by SOMETHING — a copy, a RECLAIM — and the pool learns the new value
    /// without changing the slot's state (the verdict logic owns the state).
    ///
    /// Review F3 (2026-10-03): ordered by slot.  A read answered by a node behind the stream used
    /// to roll the value BACK to the spent `N` (the next BUY leased there signed against it and
    /// every copy was dropped) and raise a false `nonce_foreign_advance`; an observation older
    /// than the one the pool holds is now `Stale`, and a read at the slot of the value held is
    /// stale too (`NonceSeen`).
    pub fn observe(&mut self, account: &Pubkey, value: [u8; 32], slot: u64, seen: NonceSeen) -> Observed {
        let Some(s) = self.slots.iter_mut().find(|s| s.pubkey == *account && !s.synthetic) else { return Observed::Unknown };
        if s.value == value {
            s.seen_slot = s.seen_slot.max(slot);
            return Observed::Same;
        }
        let stale = match seen {
            NonceSeen::Stream => slot < s.seen_slot,
            NonceSeen::Read => slot <= s.seen_slot,
        };
        if stale {
            return Observed::Stale;
        }
        let old = s.value;
        s.value = value;
        s.seen_slot = slot;
        Observed::Changed(old)
    }

    /// The slot holding `account`, if any.
    pub fn slot_of(&self, account: &Pubkey) -> Option<&NonceSlot> {
        self.slots.iter().find(|s| s.pubkey == *account)
    }

    /// Leases a `Free` nonce to `intent_id`; `None` = `Skip(NoNonce)` (counted, §13).  Review F3
    /// (2026-10-03): the one that came back to the pool LONGEST ago — never the nonce just freed,
    /// whose late read may still be on its way (ties, and every synthetic slot, take the first
    /// free one, as before).
    pub fn lease(&mut self, intent_id: u64) -> Option<NonceLease> {
        let slot = self.slots.iter_mut().filter(|s| s.state == NonceState::Free).min_by_key(|s| s.freed_seq)?;
        slot.state = NonceState::InFlight(intent_id);
        Some(NonceLease { account: slot.pubkey, value: slot.value, synthetic: slot.synthetic })
    }

    /// The nonce moved on chain (a copy or the RECLAIM landed): a synthetic pool derives the
    /// next value, a live pool takes it from `new_value`; the slot returns to `Free` (a live slot
    /// at the back of the lease order).
    pub fn advance(&mut self, account: &Pubkey, new_value: Option<[u8; 32]>) -> Option<[u8; 32]> {
        let run_id = self.run_id;
        let next_seq = self.slots.iter().map(|s| s.freed_seq).max().unwrap_or(0) + 1;
        let slot = self.slots.iter_mut().find(|s| s.pubkey == *account)?;
        let next = match (slot.synthetic, new_value) {
            (true, _) => synthetic_value(slot.index, run_id, slot.use_count + 1),
            (false, Some(v)) => v,
            (false, None) => return None,
        };
        slot.use_count += 1;
        slot.value = next;
        slot.state = NonceState::Free;
        if !slot.synthetic {
            slot.freed_seq = next_seq;
        }
        Some(slot.value)
    }

    pub fn set_state(&mut self, account: &Pubkey, state: NonceState) -> bool {
        match self.slots.iter_mut().find(|s| s.pubkey == *account) {
            Some(s) => {
                s.state = state;
                true
            }
            None => false,
        }
    }

    pub fn free_count(&self) -> usize {
        self.slots.iter().filter(|s| s.state == NonceState::Free).count()
    }

    pub fn get(&self, account: &Pubkey) -> Option<&NonceSlot> {
        self.slots.iter().find(|s| s.pubkey == *account)
    }
}

fn synthetic_value(i: u32, run_id: u64, use_count: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"nonce");
    h.update(i.to_le_bytes());
    h.update(run_id.to_le_bytes());
    h.update(use_count.to_le_bytes());
    h.finalize().into()
}

// ------------------------------------------------------------------ relays and tips

/// The engine's `landing.tips_lamports` (SPEC §6.6), read from the JSON, never typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tips {
    pub buy: u64,
    pub sell: u64,
    pub jito_sell: u64,
}

impl Tips {
    /// buy → `buy`; a sell on a Jito relay → `jito_sell`; any other sell → `sell`
    /// (`list_and_engine.md:216-218`).  RECLAIM carries no tip (§6.1); SWEEP tips like a sell.
    pub fn for_copy(&self, relay: &str, template: Template) -> u64 {
        match template {
            Template::Buy => self.buy,
            Template::Reclaim => 0,
            _ if relay.starts_with("jito") => self.jito_sell,
            _ => self.sell,
        }
    }
}

/// One copy's target: the lane it goes through (`relay`, the `LiveSender` key), the tip account
/// (rotated by `intent_id` over the config's list, or the shadow placeholder when the list is
/// empty — `tip_account_placeholder: true`) and amount, and — since 2026-09-30 (`burst.rs`) —
/// the path it is, its region and its own priority fee.  A `tipless` target carries no tip
/// transfer at all (the plain path); its `tip_account` is `Pubkey::default()` and never a
/// placeholder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayTarget {
    pub relay: String,
    pub path: String,
    pub region: String,
    pub tip_account: Pubkey,
    pub tip_lamports: u64,
    pub priority_fee_lamports: u64,
    pub placeholder: bool,
    pub tipless: bool,
}

/// One target per relay of `relays` (the engine's `landing.relays`), in order (SPEC §6.6): the
/// sells, RECLAIM / SWEEP and a buy without the burst.  Every copy carries the same
/// `priority_fee_lamports` (the engine's rung for the template) and the relay's tip.
pub fn relay_targets(
    relays: &[String],
    tip_accounts: &BTreeMap<String, Vec<Pubkey>>,
    placeholder: Pubkey,
    tips: &Tips,
    template: Template,
    intent_id: u64,
    priority_fee_lamports: u64,
) -> Vec<RelayTarget> {
    relays
        .iter()
        .map(|relay| {
            let list = tip_accounts.get(relay).map(|v| v.as_slice()).unwrap_or(&[]);
            let (tip_account, is_placeholder) = if list.is_empty() {
                (placeholder, true)
            } else {
                (list[(intent_id % list.len() as u64) as usize], false)
            };
            RelayTarget {
                relay: relay.clone(),
                path: relay.clone(),
                region: String::new(),
                tip_account,
                tip_lamports: tips.for_copy(relay, template),
                priority_fee_lamports,
                placeholder: is_placeholder,
                tipless: false,
            }
        })
        .collect()
}

// ------------------------------------------------------------------ the intent factory

/// What `allocate` hands the builder: the id, the seed and (BUY / RECLAIM) the nonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allocation {
    pub id: u64,
    pub seed: [u8; 12],
    pub nonce: Option<NonceLease>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllocError {
    /// no `Free` nonce → `Skip(NoNonce)`
    NoNonce,
    /// the derived seed is already in `seeds_used` — never reuse, even after a close
    SeedReused,
    /// `allocate(Template::Reclaim)`: a RECLAIM rides the BUY intent's own nonce — use
    /// `allocate_reclaim(nonce)`
    ReclaimNeedsNonce,
    /// `allocate_reclaim`: the nonce is not `InFlight` in the pool (nothing to reclaim)
    NonceNotInFlight,
}

/// Owns the monotonic intent id, the exact `seeds_used` set (no bloom filter) and the pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Landing {
    pub signer: Pubkey,
    pub run_id: u64,
    pub next_intent_id: u64,
    pub seeds_used: BTreeSet<[u8; 12]>,
    pub nonces: NoncePool,
}

impl Landing {
    pub fn new(signer: Pubkey, run_id: u64, next_intent_id: u64, seeds_used: BTreeSet<[u8; 12]>, nonces: NoncePool) -> Self {
        Self { signer, run_id, next_intent_id, seeds_used, nonces }
    }

    /// One id, one seed, one nonce per intent (SPEC §6.3).  The id advances only on success,
    /// so a `NoNonce` skip burns nothing.
    ///
    /// The seed is derived and checked here but NOT inserted into `seeds_used`: the builder
    /// asserts `!seeds_used.contains(seed)` itself (`build_buy`, SPEC §6.3), so the set must
    /// not hold the seed until the build succeeded — `commit` inserts it, `abort` returns the
    /// nonce on a refusal.  One owner of the invariant, two steps.
    pub fn allocate(&mut self, template: Template) -> Result<Allocation, AllocError> {
        let id = self.next_intent_id;
        let seed = seed_for(&self.signer, id, self.run_id);
        if self.seeds_used.contains(&seed) {
            return Err(AllocError::SeedReused);
        }
        let nonce = match template {
            Template::Buy => Some(self.nonces.lease(id).ok_or(AllocError::NoNonce)?),
            Template::Reclaim => return Err(AllocError::ReclaimNeedsNonce),
            _ => None,
        };
        self.next_intent_id += 1;
        Ok(Allocation { id, seed, nonce })
    }

    /// A RECLAIM intent for the BUY intent that holds `nonce` (SPEC §6.1: `recent_blockhash
    /// = N`, the intent's own nonce value; §6.7 `Reclaiming(intent_id)` — [design] the id kept
    /// there is the BUY's, the slot's owner, not the RECLAIM's).  The slot must be `InFlight`;
    /// it moves to `Reclaiming` and returns to `InFlight` on `abort`.
    pub fn allocate_reclaim(&mut self, nonce: NonceLease) -> Result<Allocation, AllocError> {
        let owner = match self.nonces.get(&nonce.account).map(|s| s.state) {
            Some(NonceState::InFlight(owner)) => owner,
            _ => return Err(AllocError::NonceNotInFlight),
        };
        let id = self.next_intent_id;
        let seed = seed_for(&self.signer, id, self.run_id);
        if self.seeds_used.contains(&seed) {
            return Err(AllocError::SeedReused);
        }
        self.nonces.set_state(&nonce.account, NonceState::Reclaiming(owner));
        self.next_intent_id += 1;
        Ok(Allocation { id, seed, nonce: Some(nonce) })
    }

    /// The build succeeded: the seed is now used, for ever (even after a close).  `Err` means
    /// a second commit of the same allocation — a caller bug, and the seed stays used.
    pub fn commit(&mut self, alloc: &Allocation) -> Result<(), AllocError> {
        if self.seeds_used.insert(alloc.seed) {
            Ok(())
        } else {
            Err(AllocError::SeedReused)
        }
    }

    /// The build was refused: the nonce goes back (`InFlight(id)` → `Free`; a RECLAIM's
    /// `Reclaiming(owner)` → `InFlight(owner)`), the seed was never used and stays out of the
    /// set; the id is not reused (monotonic).
    pub fn abort(&mut self, alloc: &Allocation) {
        if let Some(n) = alloc.nonce {
            let back = match self.nonces.get(&n.account).map(|s| s.state) {
                Some(NonceState::InFlight(id)) if id == alloc.id => NonceState::Free,
                Some(NonceState::Reclaiming(owner)) => NonceState::InFlight(owner),
                _ => return,
            };
            self.nonces.set_state(&n.account, back);
        }
    }

    /// The `Intent` of a first build (state `Built`).
    pub fn intent(&self, alloc: &Allocation, template: Template, mint: Pubkey, built_slot: u64, first: &Built) -> Intent {
        Intent {
            id: alloc.id,
            template,
            mint,
            built_slot,
            nonce: alloc.nonce,
            record: first.record.clone(),
            seed: alloc.seed,
            copies: Vec::new(),
            state: IntentState::Built,
        }
    }
}

/// Why `send_copies` refused a batch (nothing was sent or recorded).  SPEC §6.3: one nonce
/// value and one seed per intent; `templates.md:330`: every copy signed against that nonce — a
/// second nonce is a live double-fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyMismatch {
    NoCopies,
    /// the copy's `IndexMap` differs from the intent's record
    MapMismatch { relay: String },
    /// the intent has a nonce and the copy's `recent_blockhash` is not its value
    NonceMismatch { relay: String },
    /// the copy's `CreateAccountWithSeed` carries a seed other than `intent.seed`
    SeedMismatch { relay: String },
    /// instruction data differs from the intent's record on a role other than `Tip`
    DataMismatch { relay: String, role: Role },
    /// the copy's tip transfer is not the target's `(tip_account, tip_lamports)` — the
    /// `CopyRecord` would lie about where the tip went [design: not in SPEC §6.3's list; the
    /// record is what the audit of §7.3 reads, so it must be what was signed]
    TipMismatch { relay: String },
    /// the copy's `SetComputeUnitPrice` is not `ceil(target.priority_fee_lamports × 1e6 /
    /// cu_limit)` — the record would lie about the fee the copy bids (2026-09-30, `burst.rs`)
    PriorityMismatch { relay: String },
    /// a v1 copy whose message config leaves the CU limit or the loaded-data limit unset — on
    /// chain that is 0 and the copy fails as `MaxLoadedAccountsDataSizeExceeded` (step 3B)
    V1LimitsUnset { relay: String },
    /// a placeholder tip account (empty relay list, §6.6) outside shadow: it is nobody's key
    PlaceholderTipOutsideShadow { relay: String },
    /// two copies of the batch carry one signature — the same bytes under two lane names
    /// (2026-09-30 review): the chain lands one transaction, the landing report could not say
    /// which lane landed it, and a refusal of either lane would mark both refused
    /// (`live_copies`).  `burst::burst_targets` gives the leader copy its own tip account; this
    /// enforces it.  Two shadow placeholder copies are exempt (they are never sent).  `relay`
    /// names the second lane.
    DuplicateSignature { relay: String },
}

impl std::fmt::Display for CopyMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "copies refused: {self:?}")
    }
}

/// `CreateAccountWithSeed` bincode (`solana_system_interface`, buy.rs ix4: 104 B): `03000000
/// ‖ base[32] ‖ u64 seed_len ‖ seed[seed_len] ‖ lamports ‖ space ‖ owner` — the 12-byte seed
/// sits at 44..56.
fn create_seed_bytes(data: &[u8]) -> Option<&[u8]> {
    const SEED_LEN_AT: usize = 4 + 32;
    const SEED_AT: usize = SEED_LEN_AT + 8;
    if data.len() < SEED_AT || data[0..4] != [3, 0, 0, 0] {
        return None;
    }
    let mut n = [0u8; 8];
    n.copy_from_slice(&data[SEED_LEN_AT..SEED_AT]);
    let len = usize::try_from(u64::from_le_bytes(n)).ok()?;
    data.get(SEED_AT..SEED_AT.checked_add(len)?)
}

/// The intent's `IndexMap` with its `Tip` role removed: what a tipless copy's map must be (the
/// tip is the last instruction of every template that has one, so no other index moves).
fn map_without_tip(map: &crate::templates::IndexMap) -> crate::templates::IndexMap {
    crate::templates::IndexMap { template: map.template, envelope: map.envelope, roles: map.roles.iter().copied().filter(|(r, _)| *r != Role::Tip).collect() }
}

/// `SetComputeUnitLimit` = `02 ‖ u32 LE`; `SetComputeUnitPrice` = `03 ‖ u64 LE` (`templates/mod.rs`).
fn cu_limit_of(record: &TemplateRecord) -> Option<u32> {
    let (_, d) = record.data_by_role.iter().find(|(r, _)| *r == Role::CuLimit)?;
    (d.len() == 5 && d[0] == 2).then(|| u32::from_le_bytes([d[1], d[2], d[3], d[4]]))
}

fn cu_price_of(record: &TemplateRecord) -> Option<u64> {
    let (_, d) = record.data_by_role.iter().find(|(r, _)| *r == Role::CuPrice)?;
    if d.len() != 9 || d[0] != 3 {
        return None;
    }
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[1..9]);
    Some(u64::from_le_bytes(b))
}

/// Every copy must be the intent's transaction with only its tip and its priority changed
/// (SPEC §6.3; since 2026-09-30 a copy's `SetComputeUnitPrice` is its target's own and a tipless
/// target's copy has no tip instruction at all — `burst.rs`).
fn check_copy(intent: &Intent, target: &RelayTarget, built: &Built, shadow: bool) -> Result<(), CopyMismatch> {
    let relay = || target.relay.clone();
    if target.placeholder && !shadow {
        return Err(CopyMismatch::PlaceholderTipOutsideShadow { relay: relay() });
    }
    // the map: the intent's exactly, or — a tipless target — the intent's without its Tip role
    let map_ok = built.record.map == intent.record.map || (target.tipless && built.record.map == map_without_tip(&intent.record.map));
    if !map_ok {
        return Err(CopyMismatch::MapMismatch { relay: relay() });
    }
    if let Some(n) = intent.nonce {
        if *built.tx.message.recent_blockhash() != solana_hash::Hash::new_from_array(n.value) {
            return Err(CopyMismatch::NonceMismatch { relay: relay() });
        }
    }
    for (role, data) in &built.record.data_by_role {
        if *role == Role::CreateSeed && create_seed_bytes(data) != Some(&intent.seed[..]) {
            return Err(CopyMismatch::SeedMismatch { relay: relay() });
        }
        if *role == Role::Tip || *role == Role::CuPrice {
            continue;
        }
        let same = intent.record.data_by_role.iter().any(|(r, d)| r == role && d == data);
        if !same {
            return Err(CopyMismatch::DataMismatch { relay: relay(), role: *role });
        }
    }
    // the priority: the copy's `SetComputeUnitPrice` must be the target's fee over the copy's
    // own CU limit (`Budget::cu_price_micro_lamports`); a v1 envelope carries neither
    // instruction — its budget sits in the message config, checked below (step 3B: v1 copies
    // are SENT since 2026-09-30, `landing.envelope`)
    if let Some(price) = cu_price_of(&built.record) {
        let cu_limit = cu_limit_of(&built.record).unwrap_or(0);
        let want = crate::templates::Budget { cu_limit, priority_fee_lamports: target.priority_fee_lamports }.cu_price_micro_lamports();
        if price != want {
            return Err(CopyMismatch::PriorityMismatch { relay: relay() });
        }
    }
    if let Some(config) = built.v1_config() {
        // the fee is the absolute value itself; the limits must be set (an unset loaded-data
        // limit is 0 on chain → `MaxLoadedAccountsDataSizeExceeded`, `cu.md:115`)
        if config.priority_fee != Some(target.priority_fee_lamports) {
            return Err(CopyMismatch::PriorityMismatch { relay: relay() });
        }
        if config.compute_unit_limit.unwrap_or(0) == 0 || config.loaded_accounts_data_size_limit.unwrap_or(0) == 0 {
            return Err(CopyMismatch::V1LimitsUnset { relay: relay() });
        }
    }
    // the tip: `System.Transfer [hot, to] 02000000 ‖ u64` (`templates/mod.rs` `tip_ix`) must be
    // the target's account and amount (RECLAIM carries none: `Tips::for_copy` gives 0, §6.1);
    // a tipless target's copy must carry none
    match built.record.map.index_of(Role::Tip) {
        Some(_) if target.tipless => return Err(CopyMismatch::TipMismatch { relay: relay() }),
        Some(i) => {
            let keys = built.tx.message.static_account_keys();
            let ix = built.tx.message.instructions().get(i as usize);
            let to = ix.and_then(|ix| ix.accounts.get(1)).and_then(|k| keys.get(*k as usize));
            let lamports = ix.filter(|ix| ix.data.len() == 12).map(|ix| {
                let mut b = [0u8; 8];
                b.copy_from_slice(&ix.data[4..12]);
                u64::from_le_bytes(b)
            });
            if to != Some(&target.tip_account) || lamports != Some(target.tip_lamports) {
                return Err(CopyMismatch::TipMismatch { relay: relay() });
            }
        }
        None => {}
    }
    Ok(())
}

/// The two moments every `CopyRecord` of a batch carries (2026-09-30, step 3A): the trigger's
/// receive stamp and the moment the caller hands the copies to the sender, both on the
/// process's monotonic clock (`streams::LiveClock`).  The send stamp is taken by the caller
/// immediately before `send_copies`, never inside it: this module reads no clock, so a replay
/// stays deterministic and the stamp is the caller's one wall-time read on the send path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SendStamps {
    /// `Trigger.recv_mono_ns`; 0 when the intent has no trigger (sell, RECLAIM, SWEEP)
    pub trigger_recv_mono_ns: u64,
    /// the caller's stamp at the hand-off
    pub send_mono_ns: u64,
}

impl SendStamps {
    /// A batch with no trigger stamp (sells, RECLAIM, SWEEP; tests).
    pub fn at(send_mono_ns: u64) -> Self {
        Self { trigger_recv_mono_ns: 0, send_mono_ns }
    }
}

/// "Sends" one built copy per target through `sender` and records each `CopyRecord`.
/// Every copy is checked against the intent FIRST (`check_copy`): one refused copy refuses the
/// whole batch and nothing is sent or recorded.  The intent moves to `Sent` only if at least
/// one copy was not `Failed`.  An intent's copies may come in more than one batch (2026-10-02,
/// `landing.burst_first_batch`): a later batch is checked against the copies already sent too,
/// and joins them in order.  The caller builds `copies` — one per target (a relay, or a burst
/// path), the same nonce and seed, that target's tip and priority — and has checkpointed the
/// intent's id before calling (SPEC §2).
/// `shadow` = `mode.shadow`: a placeholder tip account is refused outside it (SPEC §6.6).
///
/// The hot-path contract (2026-09-30, `docs/NEXT_SESSION.md` step 3A "dispatch all copies of an
/// intent at once"): this loop hands every copy to `sender.send` back to back, and a `Sender`'s
/// `send` never waits — the shadow sender pushes a record, the live sender does one non-blocking
/// queue push per copy (`relay::LiveSender`).  No socket is touched before the last copy is
/// queued; `relay::tests::two_copies_on_one_lane_overlap` holds the live sender to it.
pub fn send_copies(
    intent: &mut Intent,
    copies: &[(RelayTarget, Built)],
    sender: &dyn Sender,
    stamps: SendStamps,
    shadow: bool,
) -> Result<Vec<SendOutcome>, CopyMismatch> {
    if copies.is_empty() {
        return Err(CopyMismatch::NoCopies);
    }
    for (target, built) in copies {
        check_copy(intent, target, built, shadow)?;
    }
    // one signature per copy, shadow and live alike, so a shadow run with real tip lists finds
    // a table that would collapse two lanes into one transaction.  Two PLACEHOLDER copies are
    // exempt: shadow's one placeholder account (§6.6) makes every tipped copy of a relay-per-copy
    // intent the same bytes by construction, and no such copy is ever sent
    // (`PlaceholderTipOutsideShadow` above refuses it outside shadow).
    for (i, (target, built)) in copies.iter().enumerate() {
        let sig = built.tx.signatures.first();
        if copies[..i].iter().any(|(t, b)| b.tx.signatures.first() == sig && !(t.placeholder && target.placeholder)) {
            return Err(CopyMismatch::DuplicateSignature { relay: target.relay.clone() });
        }
        // and against the intent's copies an earlier batch already sent (2026-10-02, DECISIONS
        // 88: the runtime signs and hands off the table's first paths before it signs the rest)
        let bytes = sig.map(|s| s.as_ref());
        if intent.copies.iter().any(|c| Some(&c.sig[..]) == bytes && !(c.tip_account_placeholder && target.placeholder)) {
            return Err(CopyMismatch::DuplicateSignature { relay: target.relay.clone() });
        }
    }
    let mut outcomes = Vec::with_capacity(copies.len());
    for (target, built) in copies {
        let mut sig = [0u8; 64];
        if let Some(s) = built.tx.signatures.first() {
            sig.copy_from_slice(s.as_ref());
        }
        let copy = CopyRecord {
            relay: target.relay.clone(),
            sig,
            tip_account: target.tip_account,
            tip_lamports: target.tip_lamports,
            sent_mono_ns: stamps.send_mono_ns,
            trigger_recv_mono_ns: stamps.trigger_recv_mono_ns,
            unsigned_hash: built.record.unsigned_hash,
            bytes_len: built.record.bytes_len,
            tip_account_placeholder: target.placeholder,
            path: target.path.clone(),
            region: target.region.clone(),
            priority_fee_lamports: target.priority_fee_lamports,
        };
        outcomes.push(sender.send(intent, &copy, &built.wire));
        intent.copies.push(copy);
    }
    if outcomes.iter().any(|o| !matches!(o, SendOutcome::Failed(_))) {
        intent.state = IntentState::Sent;
    }
    Ok(outcomes)
}

#[cfg(test)]
#[path = "landing_tests.rs"]
mod tests;
