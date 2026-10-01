//! `follow_list.json` loader (bot/SPEC.md §1 `list.rs`, §2 `FollowEntry`, §9.6): ≤ 500 entries,
//! indexed by pubkey, reload + snapshot swap.  Directive (7): the list is the scorer's and the
//! bot never scores.  Nothing here moves money: the list says WHOM to watch (`bot/facts/
//! list_and_engine.md:13`).
//!
//! File shape [measured: `study_archive/state/follow_list.json`, `list_and_engine.md:18-100`]:
//! `{ generated_at, slot, …, counts, entries: [ { rank, address, role: creator|wallet, group,
//! class, conf, stable, status, bot_hints, … } ] }`.  Only the fields `FollowEntry` names are
//! read; the rest (scores, exits, hints) is the scorer's report material.
//!
//! Rules (SPEC §9.6): > 500 entries → keep the top 500 by file order and warn; a reload that
//! fails to parse keeps the last good snapshot (counted); a snapshot older than `list.max_age_s`
//! stops new BUYs (the decision engine reads `age_s`, step 3).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solana_pubkey::Pubkey;

/// The pre-confirmation filter cap (SPEC §0, `streams.md:121`): the list never exceeds it.
pub const MAX_ENTRIES: usize = 500;

/// `role` of an entry (SPEC §2 `Role2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role2 {
    Wallet,
    Creator,
}

/// One entry (SPEC §2 `FollowEntry`); the last three are the scorer's proposed fields
/// (`scorer_changes.md:233-238`), `None` today.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FollowEntry {
    pub address: Pubkey,
    pub role: Role2,
    pub class: String,
    pub group: String,
    pub status: String,
    pub consistent: Option<bool>,
    pub tier: Option<String>,
    pub hot_now: Option<bool>,
    /// step 3B (2026-09-30): the scorer's `bot_hints.contention_tercile` (`low` / `mid` /
    /// `high`, the share of the lead's hot triggers with ≥ 2 rivals in the trigger slot,
    /// `RESULT_heldout_arrival_sight.md:11-13`) — the fee rule's premium key.  `None` until the
    /// scorer emits it (its own repo); the rule then prices the lead as `unknown_tercile`.
    pub contention_tercile: Option<crate::fee_rule::Tercile>,
    /// the share itself when carried: the guard rule's `tercile_bounds` turn it into a tercile
    /// when the scorer sends no `contention_tercile` (`guard_rule::resolve_tercile`)
    pub contention_share: Option<f64>,
    /// step 3E (2026-09-30): the scorer's `bot_hints.expected_g_sol_p50` (the median SOL of
    /// non-affiliated inflow behind the reachable fill in the trigger slot, `registry.rs`
    /// `BOT_HINTS_DEF`) in lamports — the per-lead guard's size for one admitted stranger.
    /// `None` when the hint is absent or not a finite non-negative number.
    pub expected_g_sol_lamports: Option<u64>,
}

/// The raw row as the file carries it (unknown keys ignored: the file is the scorer's report).
#[derive(Debug, Deserialize)]
struct RawEntry {
    address: String,
    role: Role2,
    #[serde(default)]
    class: String,
    #[serde(default)]
    group: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    consistent: Option<bool>,
    #[serde(default)]
    tier: Option<String>,
    #[serde(default)]
    hot_now: Option<bool>,
    /// only the three fields below are read out of the hints; the rest is report material
    #[serde(default)]
    bot_hints: Option<RawHints>,
}

/// Each hint is read as a loose JSON value and typed afterwards (`num_of`, `str_of`): a hint of
/// the wrong type reads as absent for that lead instead of refusing the whole list reload.
#[derive(Debug, Default, Deserialize)]
struct RawHints {
    #[serde(default)]
    contention_tercile: Option<serde_json::Value>,
    #[serde(default)]
    contention_share: Option<serde_json::Value>,
    /// SOL (`registry.rs` `units`: "expected_g_sol_p50, side_sol_p50, size_hint_sol: SOL")
    #[serde(default)]
    expected_g_sol_p50: Option<serde_json::Value>,
}

fn num_of(v: &Option<serde_json::Value>) -> Option<f64> {
    v.as_ref().and_then(|x| x.as_f64()).filter(|f| f.is_finite())
}

fn str_of(v: &Option<serde_json::Value>) -> Option<&str> {
    v.as_ref().and_then(|x| x.as_str())
}

#[derive(Debug, Deserialize)]
struct RawFile {
    #[serde(default)]
    generated_at: String,
    #[serde(default)]
    slot: u64,
    entries: Vec<RawEntry>,
}

/// One immutable snapshot of the list, swapped whole on reload.
#[derive(Debug)]
pub struct ListSnapshot {
    pub entries: Vec<FollowEntry>,
    /// address → entry indices: an address may be listed as a wallet AND as a creator
    /// (5 of 500 in the archive's list), one entry per role
    by_address: HashMap<Pubkey, Vec<usize>>,
    pub sha256: [u8; 32],
    pub size: u64,
    pub path: PathBuf,
    /// the scorer's `generated_at` and `slot` of the file
    pub generated_at: String,
    pub file_slot: u64,
    /// entries the file held beyond the cap (dropped, warned)
    pub cut: usize,
    /// rows the loader skipped (unparsable address, duplicate)
    pub skipped: usize,
    /// the bot's clock (unix ns from the caller: live `SystemTime`, replay the record) at load
    pub loaded_unix_ns: u64,
    /// the file's own text, for the kind-6 snapshot record
    pub text: String,
    /// address → the scorer's `side_sol_p50` in lamports (the SOL its side wallets typically buy
    /// beside it in the trigger slot), from `registry.csv` beside the list; empty when the file
    /// is absent.  The buy quote projects it behind the lead before the slippage floor (2026-09-22:
    /// the 300 bps guard had rejected every fill behind the lead's own side wallets — the study's
    /// position 1).
    pub side_sol_lamports: HashMap<Pubkey, u64>,
}

impl ListSnapshot {
    /// Parses the file's text.  `path` and `loaded_unix_ns` are recorded, not read.
    pub fn parse(text: String, path: &Path, loaded_unix_ns: u64) -> Result<Arc<ListSnapshot>, ListError> {
        let raw: RawFile = serde_json::from_str(&text).map_err(|e| ListError::Parse(e.to_string()))?;
        let sha256: [u8; 32] = Sha256::digest(text.as_bytes()).into();
        let mut entries: Vec<FollowEntry> = Vec::with_capacity(raw.entries.len().min(MAX_ENTRIES));
        let mut by_address = HashMap::with_capacity(raw.entries.len().min(MAX_ENTRIES));
        let mut skipped = 0usize;
        let mut cut = 0usize;
        for r in raw.entries {
            if entries.len() >= MAX_ENTRIES {
                cut += 1;
                continue;
            }
            let address = match r.address.parse::<Pubkey>() {
                Ok(a) => a,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };
            let slot: &mut Vec<usize> = by_address.entry(address).or_default();
            if slot.iter().any(|&i| entries[i].role == r.role) {
                skipped += 1;
                continue;
            }
            slot.push(entries.len());
            let hints = r.bot_hints.unwrap_or_default();
            entries.push(FollowEntry {
                address,
                role: r.role,
                class: r.class,
                group: r.group,
                status: r.status,
                consistent: r.consistent,
                tier: r.tier,
                hot_now: r.hot_now,
                // an unknown spelling is `None`, never a guess (the rule's `unknown_tercile` applies)
                contention_tercile: str_of(&hints.contention_tercile).and_then(crate::fee_rule::Tercile::parse),
                contention_share: num_of(&hints.contention_share),
                expected_g_sol_lamports: num_of(&hints.expected_g_sol_p50).filter(|g| *g >= 0.0).map(|g| (g * 1e9).round() as u64),
            });
        }
        Ok(Arc::new(ListSnapshot {
            entries,
            by_address,
            side_sol_lamports: HashMap::new(),
            sha256,
            size: text.len() as u64,
            path: path.to_path_buf(),
            generated_at: raw.generated_at,
            file_slot: raw.slot,
            cut,
            skipped,
            loaded_unix_ns,
            text,
        }))
    }

    /// Reads and parses `path`, plus the scorer's `registry.csv` beside it when present.
    pub fn load(path: &Path, loaded_unix_ns: u64) -> Result<Arc<ListSnapshot>, ListError> {
        let text = std::fs::read_to_string(path).map_err(|e| ListError::Io(e.to_string()))?;
        let mut snap = Self::parse(text, path, loaded_unix_ns)?;
        let registry = path.parent().unwrap_or(Path::new(".")).join("registry.csv");
        if let Ok(csv) = std::fs::read_to_string(&registry) {
            let side = side_volumes_from_registry(&csv);
            if let Some(s) = Arc::get_mut(&mut snap) {
                s.side_sol_lamports = side;
            }
        }
        Ok(snap)
    }

    /// The first entry of an address (file order: creators rank before wallets in a tier).
    pub fn get(&self, address: &Pubkey) -> Option<&FollowEntry> {
        self.by_address.get(address).and_then(|v| v.first()).map(|&i| &self.entries[i])
    }

    /// The entry of an address in one role.
    pub fn get_role(&self, address: &Pubkey, role: Role2) -> Option<&FollowEntry> {
        self.by_address.get(address).and_then(|v| v.iter().map(|&i| &self.entries[i]).find(|e| e.role == role))
    }

    pub fn has_role(&self, address: &Pubkey, role: Role2) -> bool {
        self.get_role(address, role).is_some()
    }

    pub fn contains(&self, address: &Pubkey) -> bool {
        self.by_address.contains_key(address)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn sha256_hex(&self) -> String {
        self.sha256.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Every distinct address, for the pre-confirmation `accountInclude` (≤ 500 by construction).
    pub fn addresses(&self) -> Vec<Pubkey> {
        let mut seen = std::collections::HashSet::with_capacity(self.entries.len());
        self.entries.iter().filter(|e| seen.insert(e.address)).map(|e| e.address).collect()
    }

    /// The addresses of one role only (2026-09-22: the pre-confirmation `accountInclude` can be
    /// restricted to wallets — a listed CREATOR's address rides in every trade of every coin
    /// they launched, so the feed streams strangers' trades at 10 credits each).
    pub fn addresses_of_role(&self, role: Role2) -> Vec<Pubkey> {
        self.addresses_filtered(Some(role), &[])
    }

    /// Addresses by role (or any) and by class name (empty = every class) — the pre-confirmation
    /// list of 2026-09-22: at 10 credits per message the subscription pays for every transaction
    /// of every listed address, so it is narrowed to the addresses whose triggers are acted on.
    pub fn addresses_filtered(&self, role: Option<Role2>, classes: &[String]) -> Vec<Pubkey> {
        let mut seen = std::collections::HashSet::with_capacity(self.entries.len());
        self.entries
            .iter()
            .filter(|e| role.is_none_or(|r| e.role == r) && (classes.is_empty() || classes.contains(&e.class)) && seen.insert(e.address))
            .map(|e| e.address)
            .collect()
    }

    pub fn n_wallets(&self) -> usize {
        self.entries.iter().filter(|e| e.role == Role2::Wallet).count()
    }

    pub fn n_creators(&self) -> usize {
        self.entries.iter().filter(|e| e.role == Role2::Creator).count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListError {
    Io(String),
    Parse(String),
}

impl std::fmt::Display for ListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ListError::Io(e) => write!(f, "follow list read: {e}"),
            ListError::Parse(e) => write!(f, "follow list parse: {e}"),
        }
    }
}

impl std::error::Error for ListError {}

/// The live handle: readers take `snapshot()` (one `Arc` clone), the reloader swaps.  A
/// failed reload keeps the last good snapshot and counts (SPEC §9.6).
#[derive(Debug)]
pub struct ListHandle {
    current: RwLock<Arc<ListSnapshot>>,
    pub reloads_ok: AtomicU64,
    pub reloads_failed: AtomicU64,
}

impl ListHandle {
    pub fn new(snapshot: Arc<ListSnapshot>) -> Self {
        Self { current: RwLock::new(snapshot), reloads_ok: AtomicU64::new(0), reloads_failed: AtomicU64::new(0) }
    }

    pub fn snapshot(&self) -> Arc<ListSnapshot> {
        match self.current.read() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        }
    }

    /// Swaps in a parsed snapshot (a kind-6 record on replay, a successful file reload live).
    pub fn swap(&self, snapshot: Arc<ListSnapshot>) {
        match self.current.write() {
            Ok(mut g) => *g = snapshot,
            Err(p) => *p.into_inner() = snapshot,
        }
        self.reloads_ok.fetch_add(1, Ordering::Relaxed);
    }

    /// Re-reads the file; on failure the last good snapshot stays and the failure is counted.
    pub fn reload_from_file(&self, now_unix_ns: u64) -> Result<(), ListError> {
        let path = self.snapshot().path.clone();
        match ListSnapshot::load(&path, now_unix_ns) {
            Ok(s) => {
                self.swap(s);
                Ok(())
            }
            Err(e) => {
                self.reloads_failed.fetch_add(1, Ordering::Relaxed);
                Err(e)
            }
        }
    }

    /// Parses `text` (a kind-6 record's payload) and swaps it in; failure keeps the current one.
    pub fn reload_from_text(&self, text: String, path: &Path, now_unix_ns: u64) -> Result<(), ListError> {
        match ListSnapshot::parse(text, path, now_unix_ns) {
            Ok(s) => {
                self.swap(s);
                Ok(())
            }
            Err(e) => {
                self.reloads_failed.fetch_add(1, Ordering::Relaxed);
                Err(e)
            }
        }
    }

    /// Age of the current snapshot in seconds against the caller's clock.
    pub fn age_s(&self, now_unix_ns: u64) -> u64 {
        now_unix_ns.saturating_sub(self.snapshot().loaded_unix_ns) / 1_000_000_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(i: u32, role: &str) -> String {
        let addr = Pubkey::new_from_array({
            let mut a = [0u8; 32];
            a[..4].copy_from_slice(&i.to_le_bytes());
            a[31] = 1;
            a
        });
        format!(r#"{{"rank":{i},"address":"{addr}","role":"{role}","group":"stable","class":"hot","conf":"confirmed","status":"active","extra":{{"x":1}}}}"#)
    }

    fn file(n: u32) -> String {
        let rows: Vec<String> = (0..n).map(|i| entry(i, if i % 2 == 0 { "wallet" } else { "creator" })).collect();
        format!(r#"{{"generated_at":"2026-09-16T17:52:15Z","slot":447583931,"entries":[{}]}}"#, rows.join(","))
    }

    #[test]
    fn loads_caps_and_indexes() {
        let s = ListSnapshot::parse(file(3), Path::new("x.json"), 5).expect("parse");
        assert_eq!(s.len(), 3);
        assert_eq!(s.n_wallets(), 2);
        assert_eq!(s.n_creators(), 1);
        assert_eq!(s.file_slot, 447583931);
        assert_eq!(s.entries[1].role, Role2::Creator);
        assert_eq!(s.entries[1].class, "hot");
        assert_eq!(s.entries[1].consistent, None);
        assert!(s.contains(&s.entries[2].address));
        assert_eq!(s.get(&s.entries[0].address).map(|e| e.role), Some(Role2::Wallet));
        assert!(!s.contains(&Pubkey::new_from_array([7; 32])));
        assert_eq!(s.sha256_hex().len(), 64);
        // > 500 entries: the top 500 by file order stay, the rest are counted
        let big = ListSnapshot::parse(file(503), Path::new("x.json"), 5).expect("parse");
        assert_eq!(big.len(), MAX_ENTRIES);
        assert_eq!(big.cut, 3);
        assert_eq!(big.addresses().len(), MAX_ENTRIES);
    }

    #[test]
    fn bad_rows_skipped_and_reload_failure_keeps_last_good() {
        let text = format!(r#"{{"entries":[{},{{"address":"not-a-key","role":"wallet"}},{},{}]}}"#, entry(1, "wallet"), entry(1, "wallet"), entry(1, "creator"));
        let s = ListSnapshot::parse(text, Path::new("x.json"), 0).expect("parse");
        assert_eq!(s.len(), 2, "the same address as a wallet and as a creator is two entries");
        assert_eq!(s.skipped, 2, "one bad address, one duplicate role");
        let a = s.entries[0].address;
        assert_eq!(s.get(&a).map(|e| e.role), Some(Role2::Wallet));
        assert_eq!(s.get_role(&a, Role2::Creator).map(|e| e.role), Some(Role2::Creator));
        assert!(s.has_role(&a, Role2::Creator) && s.has_role(&a, Role2::Wallet));
        assert_eq!(s.addresses().len(), 1);
        let h = ListHandle::new(s);
        assert!(h.reload_from_text("{not json".into(), Path::new("x.json"), 1).is_err());
        assert_eq!(h.reloads_failed.load(Ordering::Relaxed), 1);
        assert_eq!(h.snapshot().len(), 2, "the last good snapshot stays");
        h.reload_from_text(file(2), Path::new("y.json"), 10_000_000_000).expect("good");
        assert_eq!(h.snapshot().len(), 2);
        assert_eq!(h.reloads_ok.load(Ordering::Relaxed), 1);
        assert_eq!(h.age_s(12_000_000_000), 2);
        assert!(ListSnapshot::load(Path::new("/nonexistent/follow_list.json"), 0).is_err());
    }

    /// Step 3B: the contention hint is read when the scorer carries it, `None` when it does not
    /// (today's list) and `None` on a spelling the bot does not know — never a guess.
    #[test]
    fn bot_hints_contention_parsed_and_absent_is_none() {
        let with = entry(1, "wallet").replace(r#""extra":{"x":1}"#, r#""bot_hints":{"trigger":"x","contention_tercile":"high","contention_share":0.91}"#);
        let odd = entry(2, "wallet").replace(r#""extra":{"x":1}"#, r#""bot_hints":{"contention_tercile":"middle"}"#);
        let text = format!(r#"{{"entries":[{with},{odd},{}]}}"#, entry(3, "creator"));
        let s = ListSnapshot::parse(text, Path::new("<t>"), 0).expect("parse");
        let e = &s.entries;
        assert_eq!(e[0].contention_tercile, Some(crate::fee_rule::Tercile::High));
        assert_eq!(e[0].contention_share, Some(0.91));
        assert_eq!((e[1].contention_tercile, e[1].contention_share), (None, None), "an unknown spelling is None");
        assert_eq!((e[2].contention_tercile, e[2].contention_share), (None, None), "no hints at all");
        assert!(e.iter().all(|x| x.expected_g_sol_lamports.is_none()), "no size hint on any of the three");
    }

    /// Step 3E: `expected_g_sol_p50` (SOL) is read into lamports; absent, negative or not a
    /// number is `None` (the list still loads: one lead's bad hint never drops a reload); a
    /// real zero stays `Some(0)` (a measured no-inflow, not an absence).
    #[test]
    fn bot_hints_expected_g_parsed_as_lamports() {
        let rows = [
            entry(1, "wallet").replace(r#""extra":{"x":1}"#, r#""bot_hints":{"expected_g_sol_p50":4.661897659301758}"#),
            entry(2, "wallet").replace(r#""extra":{"x":1}"#, r#""bot_hints":{"expected_g_sol_p50":0.0}"#),
            entry(3, "wallet").replace(r#""extra":{"x":1}"#, r#""bot_hints":{"expected_g_sol_p50":-1.0}"#),
            entry(4, "wallet").replace(r#""extra":{"x":1}"#, r#""bot_hints":{"expected_g_sol_p50":"lots"}"#),
            entry(5, "wallet"),
        ];
        let text = format!(r#"{{"entries":[{}]}}"#, rows.join(","));
        let s = ListSnapshot::parse(text, Path::new("<t>"), 0).expect("parse");
        let got: Vec<Option<u64>> = s.entries.iter().map(|e| e.expected_g_sol_lamports).collect();
        assert_eq!(got, vec![Some(4_661_897_659), Some(0), None, None, None]);
    }

    #[test]
    fn the_archive_list_loads_with_500_entries() {
        // the copy in bot/data (the archive is read-only); skipped when absent
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/follow_list.json");
        if !p.is_file() {
            return;
        }
        let s = ListSnapshot::load(&p, 0).expect("load");
        assert_eq!(s.len(), 500);
        assert!(s.entries.iter().all(|e| e.contention_tercile.is_none()), "the scorer does not emit the hint yet");
        assert!(s.entries.iter().any(|e| e.expected_g_sol_lamports.is_some()), "the archive's hints carry expected_g_sol_p50");
        assert_eq!(s.cut, 0);
        assert_eq!(s.skipped, 0);
        assert_eq!(s.n_wallets() + s.n_creators(), 500);
        assert_eq!(s.addresses().len(), 495, "5 addresses are listed in both roles");
        assert_eq!(s.file_slot, 447583931);
    }
}

/// `registry.csv` (the scorer's per-address report): `address` and `side_sol_p50` (SOL) columns →
/// lamports per address.  Rows without a parsable value are skipped; a malformed file yields an
/// empty map (the guard then projects no side volume, as before).
pub fn side_volumes_from_registry(csv: &str) -> HashMap<Pubkey, u64> {
    let mut out = HashMap::new();
    let mut lines = csv.lines();
    let Some(header) = lines.next() else { return out };
    let cols: Vec<&str> = header.split(',').collect();
    let (Some(ia), Some(iv)) = (cols.iter().position(|c| *c == "address"), cols.iter().position(|c| *c == "side_sol_p50")) else { return out };
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() <= ia.max(iv) {
            continue;
        }
        let (Ok(addr), Ok(sol)) = (f[ia].parse::<Pubkey>(), f[iv].parse::<f64>()) else { continue };
        if sol.is_finite() && sol > 0.0 {
            out.insert(addr, (sol * 1e9) as u64);
        }
    }
    out
}

#[cfg(test)]
mod side_volume_tests {
    use super::*;

    #[test]
    fn registry_side_volumes_parse_by_column_name() {
        let csv = "rank,address,role,side_wallets_p50,side_sol_p50,status\n1,11111111111111111111111111111111,wallet,1.0,2.2313,ok\n2,bad,wallet,1.0,3.0,ok\n3,So11111111111111111111111111111111111111112,creator,2.0,0.0,ok\n";
        let m = side_volumes_from_registry(csv);
        assert_eq!(m.len(), 1, "{m:?}");
        assert_eq!(m[&Pubkey::default()], 2_231_300_000);
    }
}
