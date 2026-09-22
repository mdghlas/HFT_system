//! The address-lookup-table cache (`docs/DECISIONS.md` 46, sheet `bot/facts/lookup_tables.md`).
//!
//! **Where it sits.** BELOW both detector tiers: decision 46(c) measured that in 74 of 81
//! venue-blind cases the address the missing table hides is the pump.fun / PumpSwap program
//! itself, so tier 1 cannot even recognise the transaction as a pump trade
//! (`lookup_tables.md:60-61`).  Resolving inside tier 2 would therefore be too late.  Decision 46(f)
//! names `envelope.rs` as the home; the type lives here and is re-exported from `envelope` so that
//! file stays under the 900-line rule, and it is driven from `Detector::detect` before the
//! instruction loop.
//!
//! **Why a cache is safe at all** (decision 46(a), `lookup_tables.md:26-40`): an ALT's address list
//! is **append-only** — the program has no instruction that overwrites or removes an index, and a
//! closed table can never be re-created at the same address, because each table is initialised at
//! an address derived from a recent slot.  So a cached `(table, index) → address` pair can go
//! **MISSING, never WRONG**.  Addresses appended in slot X are also unusable until X+1, so a cache
//! read can only ever be one slot AHEAD of the runtime, never behind-and-wrong.
//!
//! **Therefore the miss rule** (decision 46(a), (f)): a miss is a **DISCARD**, never a blocking
//! fetch and never a guess, under two counters — `alt_unknown_table` (a table we have never
//! fetched; benign and self-healing, because the table key is in the wire bytes of every frame, so
//! discovery needs no RPC) and `alt_index_oob` (the table was extended since our last fetch).  The
//! fetch itself (`getMultipleAccounts`, ≤ 100 keys, ~1 credit) happens OFF the hot path and the
//! NEXT trigger on that table resolves.  **Both kinds queue a fetch** — an extended table is
//! re-fetched for the copy we already hold (`WantReason::Extended`), because a held table that is
//! never refreshed keeps its short copy for the rest of the run and every later frame citing a new
//! index discards forever.  Two things make that safe: the cooldown is the cached LENGTH we last
//! asked at, so a malformed index costs one request and not one per frame; and a key the bounded
//! want-channel could not take is NOT marked wanted, so the next frame offers it again.  A blind
//! periodic refresh of every held table (the "30 s refresh" 46(f) budgets at 2,880 credits/day) is
//! still not implemented: the demand-driven refresh above heals the same failure at a strictly
//! lower credit cost, one round of discards later.
//!
//! **The safety rule that makes a cached resolution un-dangerous** (decision 46(e)): resolve
//! **infrastructure only**.  Whenever a trigger's `mint` or its `curve`/`pool` came out of a table,
//! the trigger is discarded under its own counter.  It costs nothing today — 0 of the 83 addresses
//! ever ALT-loaded in the 10-minute window was a coin mint, and Padre keeps its mint in the static
//! keys 67 of 67 (`lookup_tables.md:64-70`) — and it means a cached resolution can never name the
//! wrong coin.
//!
//! **The free measurement** (decision 46 refinement (iii)): the Enhanced WebSocket and LaserStream
//! both hand us the true resolution in `meta.loadedAddresses`.  The bot resolves from the **cache
//! alone** — otherwise shadow would overstate what the live pre-confirmation lane can see, whose
//! payload carries no meta at all (`bot/facts/streams.md:12`) — and the truth is used **only** to
//! count the difference per terminal, which is exactly which triggers a live bot would have missed.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

use crate::envelope::TxView;

/// The ALT program (43 characters — `lookup_tables.md:23-25` records that
/// `research/docs/launchlab/LAUNCHLAB_STONKFUN.md:1066` writes it with three extra `1`s, which
/// would match nothing in a subscription filter).
pub const ALT_PROGRAM: Pubkey = Pubkey::from_str_const("AddressLookupTab1e1111111111111111111111111");

/// Bytes of header before the first address [doc: solana-sdk `address-lookup-table-interface`
/// `LOOKUP_TABLE_META_SIZE`; confirmed live — Padre's table is 7,096 B = 56 + 220×32,
/// `lookup_tables.md:21-25`].
pub const META_SIZE: usize = 56;
/// Addresses a table can hold [doc: `LOOKUP_TABLE_MAX_ADDRESSES`, same source].
pub const MAX_ADDRESSES: usize = 256;

/// How many tables the cache holds before the OLDEST-INSTALLED is evicted.  **Raised 64 → 4,096 on
/// 2026-09-21**: the leg-1 replay showed pump-mobile decoding at 77–93% for seven hours and then
/// 0% for the rest of the run — its one table (`Hyif6eWb…`, 99% of mobile's accounts) was evicted
/// by the 64-cap as newer tables arrived, and eviction is by installation age, not by use, so the
/// most-used table in the feed is exactly the one that goes.  A table is ≤ 56 + 256 × 32 bytes
/// ≈ 8 KB; 4,096 of them are ≤ 32 MB, against a run that saw 145–226 distinct tables in 24 h.
/// The cap is a leak guard now, not a working-set limit.
pub const TABLE_CAP: usize = 4_096;

/// How many not-yet-fetched table keys the work list remembers before it drops the oldest.
pub const WANT_CAP: usize = 256;

/// Per-terminal comparison of the cache against `meta.loadedAddresses` (decision 46 refinement
/// (iii)).  `wrong` must stay **0**: the append-only property (46(a)) says a cached pair can go
/// missing, never wrong, so a non-zero count refutes the premise of the whole cache.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltTruth {
    /// frames by a listed wallet that carried a lookup AND a `meta.loadedAddresses` to check it
    pub n: u64,
    /// the cache resolved every loaded address and every one equals the truth
    pub agree: u64,
    /// the cache was short where the truth was not — precisely a trigger a live
    /// pre-confirmation bot would have MISSED
    pub missing: u64,
    /// the cache named a different address than the chain did (must be 0)
    pub wrong: u64,
}

/// The cache's counters (`counters.json`, the §9.2 status line).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltStats {
    /// a lookup cited a table we have never fetched — benign and self-healing (decision 46(f))
    pub alt_unknown_table: u64,
    /// a cached table was shorter than the index asked of it: the table was extended (46(f))
    pub alt_index_oob: u64,
    /// the index is past `static + loaded`: a malformed message, not an ALT problem
    pub alt_index_past_message: u64,
    /// transactions whose loaded addresses were resolved in full from the cache
    pub alt_resolved_tx: u64,
    /// …and how many addresses that was
    pub alt_resolved_addrs: u64,
    /// transactions with a lookup that the cache could not fully resolve → DISCARD
    pub alt_short_tx: u64,
    /// decision 46(e): a trigger whose mint or curve/pool came out of a table → DISCARD
    pub alt_coin_from_table: u64,
    /// distinct tables held
    pub tables_cached: usize,
    /// distinct tables seen and not held (the fetcher's work list)
    pub tables_wanted: usize,
    /// tables the off-hot-path fetch installed
    pub tables_fetched: u64,
    /// a fetched table that was SHORTER than the copy we already held — impossible under the
    /// append-only rule (46(a)); the shorter answer is refused and this counts it
    pub table_shrank: u64,
    /// re-fetch requests raised for a table we ALREADY hold, because an index ran past our copy:
    /// the table was extended (46(f)).  Without these the short copy would be kept for the rest of
    /// the run and every later frame citing a new index would discard forever.
    pub alt_refresh_requested: u64,
    /// requests the bounded want-channel could not take.  **Not benign**: the key is only offered
    /// again when a later frame cites the same table, and until the fetcher drains, every such
    /// table stays dark — so a steady `alt_unknown_table` beside a non-zero count here is a stuck
    /// fetcher, not the self-healing case.
    pub want_dropped: u64,
    /// `getMultipleAccounts` calls that failed (the fetcher re-queues their keys)
    pub fetch_failures: u64,
    /// the `meta.loadedAddresses` comparison, per terminal
    pub truth: BTreeMap<String, AltTruth>,
}

/// What `resolve_into` did to one transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// the message cites no table (legacy, v1, or a v0 without lookups) — nothing to do.
    /// Decision 46(b): exposure is a v0 phenomenon, 0 of 18,970 v1 and 0 of 59,459 legacy frames
    /// in the window carried a table.
    None,
    /// every loaded address came out of the cache
    Complete,
    /// at least one loaded address is unresolved → the detector DISCARDS
    Short { unknown_table: bool, index_oob: bool },
}

impl Resolution {
    pub fn is_short(&self) -> bool {
        matches!(self, Resolution::Short { .. })
    }
}

/// `HashMap<Pubkey, Arc<Vec<Pubkey>>>` — table key → ordered addresses (decision 46(f)).
#[derive(Debug, Default)]
pub struct AltCache {
    tables: HashMap<Pubkey, Arc<Vec<Pubkey>>>,
    order: VecDeque<Pubkey>,
    want: HashSet<Pubkey>,
    want_order: VecDeque<Pubkey>,
    /// the cached LENGTH a held table was last re-fetched for (the `Extended` cooldown): we ask
    /// again only once per actual growth, so a genuinely malformed index costs one request, not a
    /// request per frame
    refresh_asked: HashMap<Pubkey, usize>,
    pub stats: AltStats,
    /// false → the cache never resolves anything and every ALT transaction is discarded exactly
    /// as it was before decision 46 (the pre-46 behaviour, kept so a run can be compared)
    pub enabled: bool,
    /// Newly-wanted table keys go to the OFF-HOT-PATH fetcher here.  `try_send` on a bounded
    /// channel, and a key the channel could not take is **left un-wanted** so the next frame on
    /// that table offers it again — the same discipline as the metrics ring, except that the ring
    /// may lose a message and this may not lose a table (decision 46(f)).  Sent only on a MISS.
    want_tx: Option<std::sync::mpsc::SyncSender<Pubkey>>,
    /// `getMultipleAccounts` failures, written by the fetcher THREAD (`main::spawn_alt_fetcher`)
    /// and copied into `stats` on every sync, so a fetcher that cannot reach the RPC is visible in
    /// `counters.json` instead of hiding behind a steady `alt_unknown_table`.
    pub fetch_failures: Arc<std::sync::atomic::AtomicU64>,
}

/// Why a table key is being offered to the fetcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WantReason {
    /// a table we have never held — ask once
    Unknown,
    /// a table we DO hold that was too short for an index: it was extended since our last fetch
    /// (46(a) makes this the only possible cause), so the held copy must be re-fetched or the
    /// short copy is kept for the rest of the run and every later frame on that table discards
    /// forever
    Extended,
}

impl AltCache {
    pub fn new(enabled: bool) -> AltCache {
        AltCache { enabled, ..Default::default() }
    }

    pub fn len(&self) -> usize {
        self.tables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    pub fn get(&self, table: &Pubkey) -> Option<&Arc<Vec<Pubkey>>> {
        self.tables.get(table)
    }

    /// Installs a table's ordered addresses (the off-hot-path fetch, a seed file, or a test).
    ///
    /// **Append-only enforcement** (decision 46(a)): a fetch that comes back SHORTER than the copy
    /// we hold contradicts the property the whole cache rests on — it is refused, counted, and the
    /// longer copy is kept, so the cache can still only ever be missing, never wrong.
    pub fn insert(&mut self, table: Pubkey, addrs: Vec<Pubkey>) -> bool {
        if let Some(old) = self.tables.get(&table) {
            if addrs.len() < old.len() {
                self.stats.table_shrank += 1;
                return false;
            }
        } else {
            self.order.push_back(table);
            while self.order.len() > TABLE_CAP {
                if let Some(o) = self.order.pop_front() {
                    self.tables.remove(&o);
                    self.refresh_asked.remove(&o);
                }
            }
        }
        self.tables.insert(table, Arc::new(addrs));
        self.want.remove(&table);
        self.want_order.retain(|k| k != &table);
        self.stats.tables_fetched += 1;
        self.sync_sizes();
        true
    }

    /// Parses a table account's raw data into its addresses: a 56-byte header then 32-byte keys
    /// [doc, §1 of the sheet].  A trailing partial key is ignored, never guessed.
    pub fn addresses_of(data: &[u8]) -> Vec<Pubkey> {
        if data.len() <= META_SIZE {
            return Vec::new();
        }
        let body = &data[META_SIZE..];
        let n = (body.len() / 32).min(MAX_ADDRESSES);
        (0..n).map(|i| Pubkey::new_from_array(<[u8; 32]>::try_from(&body[i * 32..i * 32 + 32]).unwrap_or([0u8; 32]))).collect()
    }

    /// The tables seen and not held, oldest first — the fetcher's work list.  `getMultipleAccounts`
    /// takes ≤ 100 keys for ~1 credit, so a whole round is one call (decision 46(f)).
    pub fn wanted(&self, max: usize) -> Vec<Pubkey> {
        self.want_order.iter().take(max).copied().collect()
    }

    /// Where newly-wanted table keys go (the fetcher thread's end of the channel).
    pub fn set_want_sender(&mut self, tx: std::sync::mpsc::SyncSender<Pubkey>) {
        self.want_tx = Some(tx);
    }

    /// Offers one table key to the off-hot-path fetcher.
    ///
    /// Two things this must get right, both of which it once got wrong:
    /// - a **held** table is still asked for when the reason is `Extended` (46(a): an index past
    ///   our copy can only mean the table grew).  The cooldown is the cached LENGTH we last asked
    ///   at, so a real growth asks once and a malformed index asks once in total, never per frame;
    /// - the key enters the sticky `want` set only after the channel has TAKEN it.  A key whose
    ///   `try_send` was dropped stays un-wanted, so the next frame on that table offers it again —
    ///   otherwise a single full channel blinds the bot to that table for the rest of the run.
    fn note_wanted(&mut self, table: Pubkey, reason: WantReason) {
        match reason {
            WantReason::Unknown => {
                if self.tables.contains_key(&table) || self.want.contains(&table) {
                    return;
                }
            }
            WantReason::Extended => {
                let held = self.tables.get(&table).map(|t| t.len()).unwrap_or(0);
                if self.refresh_asked.get(&table) == Some(&held) {
                    return;
                }
                self.refresh_asked.insert(table, held);
                self.stats.alt_refresh_requested += 1;
            }
        }
        if let Some(tx) = &self.want_tx {
            if tx.try_send(table).is_err() {
                self.stats.want_dropped += 1;
                return;
            }
        }
        if !self.want.insert(table) {
            return;
        }
        self.want_order.push_back(table);
        while self.want_order.len() > WANT_CAP {
            if let Some(o) = self.want_order.pop_front() {
                self.want.remove(&o);
            }
        }
    }

    fn sync_sizes(&mut self) {
        self.stats.tables_cached = self.tables.len();
        self.stats.tables_wanted = self.want.len();
    }

    /// Fills `view.loaded` from the cache.
    ///
    /// **Resolution order** [doc: `program/facts/runtime_rules.md:507-514`, quoted at
    /// `lookup_tables.md:104-106`]: the runtime resolves a v0 message's addresses before execution
    /// and appends them after the static keys — **every lookup's writable indices in lookup order,
    /// then every lookup's readonly indices**.  So account index `i` names
    /// `(static ++ loaded_writable ++ loaded_readonly)[i]`.
    ///
    /// Hot path: one hash lookup per distinct table and one `Vec` index per loaded address.  No
    /// network call, ever.  The one allocation is `view.loaded` itself, sized exactly `n_loaded`,
    /// and it happens only on a v0 message that cites a table **and** carries a listed signer (ALT
    /// addresses can never be signers [doc, §1 of the sheet], so the listed test is exact on the
    /// static keys alone and runs first).  Phase 4's borrowing parser removes even that
    /// (`bot/SPEC.md` §4.1).
    pub fn resolve_into(&mut self, view: &mut TxView) -> Resolution {
        if view.lookups.is_empty() {
            return Resolution::None;
        }
        if !self.enabled {
            self.stats.alt_unknown_table += view.n_loaded() as u64;
            self.stats.alt_short_tx += 1;
            return Resolution::Short { unknown_table: true, index_oob: false };
        }
        let mut loaded: Vec<Option<Pubkey>> = Vec::with_capacity(view.n_loaded());
        let mut unknown = 0u64;
        let mut oob = 0u64;
        // only ever pushed to on a MISS (the cold path).  **BOTH miss kinds go on it**: an
        // out-of-bounds index means the held table was EXTENDED (46(a)), and a table that is never
        // re-fetched keeps its short copy for the rest of the run, so every later frame citing a
        // new index discards forever — the opposite of the self-healing cache decision 46(f) and
        // `lookup_tables.md:108-112` describe ("the table key goes to the RPC side task and the
        // next trigger on that table resolves", of both kinds).
        let mut missing: Vec<(Pubkey, WantReason)> = Vec::new();
        {
            let tables = &self.tables;
            let mut one = |table: &Pubkey, idx: u8, missing: &mut Vec<(Pubkey, WantReason)>| match tables.get(table) {
                None => {
                    unknown += 1;
                    if !missing.iter().any(|(t, _)| t == table) {
                        missing.push((*table, WantReason::Unknown));
                    }
                    None
                }
                Some(addrs) => match addrs.get(idx as usize) {
                    Some(k) => Some(*k),
                    None => {
                        oob += 1;
                        if !missing.iter().any(|(t, _)| t == table) {
                            missing.push((*table, WantReason::Extended));
                        }
                        None
                    }
                },
            };
            for l in &view.lookups {
                for &i in &l.writable {
                    let k = one(&l.table, i, &mut missing);
                    loaded.push(k);
                }
            }
            for l in &view.lookups {
                for &i in &l.readonly {
                    let k = one(&l.table, i, &mut missing);
                    loaded.push(k);
                }
            }
        }
        for (t, why) in missing {
            self.note_wanted(t, why);
        }
        self.sync_sizes();
        self.stats.alt_unknown_table += unknown;
        self.stats.alt_index_oob += oob;
        let n = loaded.len() as u64;
        view.loaded = loaded;
        if unknown == 0 && oob == 0 {
            self.stats.alt_resolved_tx += 1;
            self.stats.alt_resolved_addrs += n;
            Resolution::Complete
        } else {
            self.stats.alt_short_tx += 1;
            Resolution::Short { unknown_table: unknown > 0, index_oob: oob > 0 }
        }
    }

    /// The free measurement (decision 46 refinement (iii)).  `w` / `r` are the frame's own
    /// `meta.loadedAddresses.writable` / `.readonly`, which the pre-confirmation lane never has.
    /// Nothing here feeds resolution — refinement (ii): the bot resolves from the cache alone or
    /// shadow overstates what the live lane can see.
    pub fn compare_truth(&mut self, view: &TxView, w: &[Pubkey], r: &[Pubkey], terminal: &str) {
        if view.lookups.is_empty() || (w.is_empty() && r.is_empty()) {
            return;
        }
        let e = self.stats.truth.entry(terminal.to_string()).or_default();
        e.n += 1;
        let mut short = false;
        let mut wrong = false;
        for (i, truth) in w.iter().chain(r.iter()).enumerate() {
            match view.loaded.get(i) {
                Some(Some(got)) if got == truth => {}
                Some(Some(_)) => wrong = true,
                _ => short = true,
            }
        }
        // the meta and our own count disagree on length: treat the surplus as missed
        if view.loaded.len() != w.len() + r.len() {
            short = true;
        }
        if wrong {
            e.wrong += 1;
        } else if short {
            e.missing += 1;
        } else {
            e.agree += 1;
        }
    }

    /// Decision 46(e): did this trigger's coin come out of a table?
    ///
    /// The check is `contains` over the resolved loaded addresses (≤ 40 entries, no allocation),
    /// which is deliberately conservative — if the address is ALT-loaded at all we refuse, whether
    /// or not the same key also sits in the static list.
    pub fn coin_from_table(view: &TxView, mint: &Pubkey, curve_or_pool: &Pubkey) -> bool {
        view.loaded.iter().flatten().any(|k| k == mint || k == curve_or_pool)
    }

    /// Counts one 46(e) refusal.
    pub fn note_coin_refusal(&mut self) {
        self.stats.alt_coin_from_table += 1;
    }
}

/// The tables in one recorded `getMultipleAccounts` pair (`streams::rpc::RpcPair`'s `params` and
/// `response`).
///
/// **Why the fetch is parsed out of the RECORD and not handed over in memory**: SPEC §3.6 and
/// decision 48 — everything that changes a decision enters the pipeline as a record, so a replay
/// of the run's frames installs the same tables at the same point and the §11 replay-clean
/// criterion still holds.  A cache filled by a side channel would make the run and its replay
/// disagree on exactly the frames this work exists to recover.
///
/// Only accounts actually owned by the ALT program are installed; anything else in the same batch
/// is ignored rather than guessed at.
pub fn tables_from_rpc(params: &serde_json::Value, response: &serde_json::Value) -> Vec<(Pubkey, Vec<Pubkey>)> {
    let keys = params.get(0).and_then(|v| v.as_array());
    // The recorded `response` is the WHOLE JSON-RPC reply (`streams/rpc.rs` `record` stores
    // `reply.clone()`), so the accounts sit at `result.value`, exactly as `runtime/mod.rs`
    // already reads `getAccountInfo`.  A bare `value` is accepted too.
    // **Bug fixed 2026-09-21** (`bot/out/analysis/decode_gap_mobile_and_alarm.md`): this read
    // `response["value"]` only, took the `else` branch on every real reply, and so the cache
    // never installed a single table in any run — 24 h shadow: tables_wanted 226, fetched 0,
    // `alt_unknown_table` 111,448; pump-mobile (99% of its accounts in one table) dark 100%.
    let values = response
        .get("result")
        .and_then(|r| r.get("value"))
        .or_else(|| response.get("value"))
        .and_then(|v| v.as_array());
    let (Some(keys), Some(values)) = (keys, values) else { return Vec::new() };
    let owner = ALT_PROGRAM.to_string();
    keys.iter()
        .zip(values.iter())
        .filter_map(|(k, v)| {
            let key: Pubkey = k.as_str()?.parse().ok()?;
            if v.get("owner").and_then(|o| o.as_str())? != owner {
                return None;
            }
            let data = v.get("data")?.as_array()?;
            if data.get(1).and_then(|e| e.as_str()) != Some("base64") {
                return None;
            }
            let bytes = {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD.decode(data.first()?.as_str()?).ok()?
            };
            Some((key, AltCache::addresses_of(&bytes)))
        })
        .filter(|(_, a)| !a.is_empty())
        .collect()
}

/// One table as a seed file / fetch result carries it: `{"table": "<b58>", "addresses": [...]}`.
/// A seed file is a JSON array of these.  It exists so an OFFLINE replay (and every test) has a
/// deterministic cache without a network call; a live run fills the cache by RPC instead.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableSeed {
    pub table: String,
    pub addresses: Vec<String>,
}

impl AltCache {
    /// Loads a seed file.  Returns how many tables were installed; a malformed entry is skipped,
    /// never guessed at.
    pub fn load_seed(&mut self, path: &std::path::Path) -> std::io::Result<usize> {
        let text = std::fs::read_to_string(path)?;
        let seeds: Vec<TableSeed> = serde_json::from_str(&text).map_err(std::io::Error::other)?;
        let mut n = 0;
        for s in seeds {
            let Ok(table) = s.table.parse::<Pubkey>() else { continue };
            let addrs: Vec<Pubkey> = s.addresses.iter().filter_map(|a| a.parse::<Pubkey>().ok()).collect();
            if addrs.len() == s.addresses.len() && self.insert(table, addrs) {
                n += 1;
            }
        }
        Ok(n)
    }

    /// The cache as a seed file would write it (the run's own `alt_tables.json`).
    pub fn to_seed(&self) -> Vec<TableSeed> {
        let mut out: Vec<TableSeed> =
            self.tables.iter().map(|(k, v)| TableSeed { table: k.to_string(), addresses: v.iter().map(|a| a.to_string()).collect() }).collect();
        out.sort_by(|a, b| a.table.cmp(&b.table));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::{Lookup, TxView};
    use crate::types::EnvelopeKind;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn view_with(lookups: Vec<Lookup>, n_static: usize) -> TxView {
        TxView {
            envelope: EnvelopeKind::V0,
            signature: [0u8; 64],
            n_signatures: 1,
            keys: (0..n_static).map(|i| pk(i as u8)).collect(),
            n_signers: 1,
            header: [1, 0, 0],
            lookups,
            ixs: Vec::new(),
            loaded: Vec::new(),
            v1_config: None,
        }
    }

    #[test]
    fn resolution_order_is_all_writable_then_all_readonly() {
        // two lookups, the order the runtime appends in [doc runtime_rules.md:507-514]
        let t1 = pk(0xA1);
        let t2 = pk(0xA2);
        let mut c = AltCache::new(true);
        c.insert(t1, vec![pk(0x10), pk(0x11), pk(0x12)]);
        c.insert(t2, vec![pk(0x20), pk(0x21), pk(0x22)]);
        let mut v = view_with(
            vec![
                Lookup { table: t1, writable: vec![0], readonly: vec![2] },
                Lookup { table: t2, writable: vec![1], readonly: vec![0] },
            ],
            2,
        );
        assert_eq!(c.resolve_into(&mut v), Resolution::Complete);
        // static[0..2] then w(t1), w(t2), r(t1), r(t2)
        assert_eq!(v.key(0), Some(&pk(0)));
        assert_eq!(v.key(2), Some(&pk(0x10)));
        assert_eq!(v.key(3), Some(&pk(0x21)));
        assert_eq!(v.key(4), Some(&pk(0x12)));
        assert_eq!(v.key(5), Some(&pk(0x20)));
        assert_eq!(v.key(6), None, "past static + loaded");
        assert_eq!(c.stats.alt_resolved_tx, 1);
        assert_eq!(c.stats.alt_resolved_addrs, 4);
    }

    #[test]
    fn unknown_table_and_index_oob_are_separate_counters() {
        let known = pk(0xB1);
        let stranger = pk(0xB2);
        let mut c = AltCache::new(true);
        c.insert(known, vec![pk(0x30), pk(0x31)]);
        // a table we have never fetched
        let mut v = view_with(vec![Lookup { table: stranger, writable: vec![0], readonly: vec![] }], 1);
        let r = c.resolve_into(&mut v);
        assert_eq!(r, Resolution::Short { unknown_table: true, index_oob: false });
        assert_eq!(c.stats.alt_unknown_table, 1);
        assert_eq!(c.stats.alt_index_oob, 0);
        assert_eq!(v.key(1), None);
        // and the table key went to the work list — discovery needs no RPC (46(f))
        assert_eq!(c.wanted(10), vec![stranger]);
        // a table we hold, asked for an index past its length: it was EXTENDED
        let mut v = view_with(vec![Lookup { table: known, writable: vec![0, 7], readonly: vec![] }], 1);
        let r = c.resolve_into(&mut v);
        assert_eq!(r, Resolution::Short { unknown_table: false, index_oob: true });
        assert_eq!(c.stats.alt_index_oob, 1);
        assert_eq!(c.stats.alt_unknown_table, 1, "an out-of-bounds index is not an unknown table");
        assert_eq!(v.key(1), Some(&pk(0x30)));
        assert_eq!(v.key(2), None);
        assert_eq!(c.stats.alt_short_tx, 2);
        assert_eq!(c.stats.alt_resolved_tx, 0);
    }

    #[test]
    fn a_refetch_may_only_grow_a_table() {
        // decision 46(a): append-only.  A shorter answer is refused, so a cached pair can go
        // missing, never wrong.
        let t = pk(0xC1);
        let mut c = AltCache::new(true);
        assert!(c.insert(t, vec![pk(1), pk(2), pk(3)]));
        assert!(!c.insert(t, vec![pk(1), pk(2)]));
        assert_eq!(c.stats.table_shrank, 1);
        assert_eq!(c.get(&t).map(|v| v.len()), Some(3));
        assert!(c.insert(t, vec![pk(1), pk(2), pk(3), pk(4)]));
        assert_eq!(c.get(&t).map(|v| v.len()), Some(4));
    }

    #[test]
    fn disabled_cache_discards_every_alt_transaction() {
        let mut c = AltCache::new(false);
        let mut v = view_with(vec![Lookup { table: pk(0xD1), writable: vec![0, 1], readonly: vec![] }], 1);
        assert!(c.resolve_into(&mut v).is_short());
        assert_eq!(c.stats.alt_unknown_table, 2);
        // a message with no table is untouched whatever the setting
        let mut v = view_with(Vec::new(), 3);
        assert_eq!(c.resolve_into(&mut v), Resolution::None);
    }

    #[test]
    fn truth_comparison_counts_missing_agree_and_wrong() {
        let t = pk(0xE1);
        let mut c = AltCache::new(true);
        c.insert(t, vec![pk(0x40), pk(0x41)]);
        let lk = vec![Lookup { table: t, writable: vec![0], readonly: vec![1] }];
        // agree
        let mut v = view_with(lk.clone(), 1);
        c.resolve_into(&mut v);
        c.compare_truth(&v, &[pk(0x40)], &[pk(0x41)], "padre");
        // missing: the same frame against an empty cache
        let mut c2 = AltCache::new(true);
        let mut v2 = view_with(lk.clone(), 1);
        c2.resolve_into(&mut v2);
        c2.compare_truth(&v2, &[pk(0x40)], &[pk(0x41)], "padre");
        // wrong: a cache that names another address (impossible on chain — this is the tripwire)
        let mut c3 = AltCache::new(true);
        c3.insert(t, vec![pk(0x99), pk(0x41)]);
        let mut v3 = view_with(lk, 1);
        c3.resolve_into(&mut v3);
        c3.compare_truth(&v3, &[pk(0x40)], &[pk(0x41)], "padre");
        assert_eq!(c.stats.truth["padre"], AltTruth { n: 1, agree: 1, missing: 0, wrong: 0 });
        assert_eq!(c2.stats.truth["padre"], AltTruth { n: 1, agree: 0, missing: 1, wrong: 0 });
        assert_eq!(c3.stats.truth["padre"], AltTruth { n: 1, agree: 0, missing: 0, wrong: 1 });
    }

    #[test]
    fn coin_from_table_is_detected() {
        let t = pk(0xF1);
        let mint = pk(0x77);
        let curve = pk(0x78);
        let mut c = AltCache::new(true);
        c.insert(t, vec![mint, pk(0x02)]);
        let mut v = view_with(vec![Lookup { table: t, writable: vec![0, 1], readonly: vec![] }], 1);
        c.resolve_into(&mut v);
        assert!(AltCache::coin_from_table(&v, &mint, &curve), "the mint came out of the table");
        assert!(!AltCache::coin_from_table(&v, &pk(0x66), &pk(0x67)));
    }

    #[test]
    fn table_account_data_parses_after_the_56_byte_header() {
        let mut data = vec![0u8; META_SIZE];
        data.extend_from_slice(&[7u8; 32]);
        data.extend_from_slice(&[8u8; 32]);
        // a trailing partial key is ignored, never guessed
        data.extend_from_slice(&[9u8; 5]);
        assert_eq!(AltCache::addresses_of(&data), vec![pk(7), pk(8)]);
        assert!(AltCache::addresses_of(&[0u8; META_SIZE]).is_empty());
        assert!(AltCache::addresses_of(&[]).is_empty());
    }

    #[test]
    fn the_table_cap_evicts_the_oldest() {
        let mut c = AltCache::new(true);
        for i in 0..(TABLE_CAP + 3) {
            // distinct keys: the low 16 bits of `i` in the first two bytes (the old `i % 251`
            // wrapped at 251 keys, which the 2026-09-21 cap of 4,096 can never reach)
            let mut k = [0u8; 32];
            k[0] = (i >> 8) as u8;
            k[1] = (i & 0xff) as u8;
            k[2] = 0xAA;
            c.insert(Pubkey::new_from_array(k), vec![pk(1)]);
        }
        assert_eq!(c.len(), TABLE_CAP);
        assert_eq!(c.stats.tables_cached, TABLE_CAP);
    }

    /// Regression for the 2026-09-21 fix: the recorded reply is the WHOLE JSON-RPC envelope, so
    /// the accounts live at `result.value`.  Before the fix this returned an empty Vec on every
    /// real reply, and the cache never installed a table in any run (24 h shadow: wanted 226,
    /// fetched 0).  The bare-`value` shape must keep working too, so an older seed replays.
    #[test]
    fn tables_from_rpc_reads_the_recorded_envelope_at_result_value() {
        use base64::Engine as _;
        let table = pk(0x42);
        let mut data = vec![0u8; META_SIZE];
        data.extend_from_slice(&[7u8; 32]);
        data.extend_from_slice(&[8u8; 32]);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
        let account = serde_json::json!({ "owner": ALT_PROGRAM.to_string(), "data": [b64, "base64"], "executable": false, "lamports": 1, "rentEpoch": 0 });
        let params = serde_json::json!([[table.to_string()], { "encoding": "base64" }]);

        // the shape `streams/rpc.rs` actually records: the full reply
        let envelope = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "result": { "context": { "slot": 1 }, "value": [account.clone()] } });
        let got = tables_from_rpc(&params, &envelope);
        assert_eq!(got, vec![(table, vec![pk(7), pk(8)])], "the envelope shape must parse — this is the bug that blinded pump-mobile");

        // the bare `result` shape (a seed or an older recording) still parses
        let bare = serde_json::json!({ "context": { "slot": 1 }, "value": [account] });
        assert_eq!(tables_from_rpc(&params, &bare), vec![(table, vec![pk(7), pk(8)])]);

        // and a reply with neither is an empty Vec, never a panic
        assert!(tables_from_rpc(&params, &serde_json::json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32000 } })).is_empty());
    }
}
