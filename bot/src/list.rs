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
//! fails to parse keeps the last good snapshot (counted); a list older than `list.max_age_s`
//! stops new BUYs (the decision engine reads `age_s`, step 3) — counted from the scorer's own
//! `generated_at` (review G1 / J1, 2026-10-03), from the load only when the file carries none.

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
    /// 2026-10-04 (review batch 8; the scorer's `ArrivalHints`, `pump_scorer/src/registry.rs`):
    /// `bot_hints.ev_arrival` — SOL per send of 1 SOL when our guarded copy arrives the scorer's
    /// `arrival_gap` indexes behind this lead and flips; what the scorer orders and gates the
    /// list by (`22_edge_only_selection` run 4).  **For the rows and reports only: no decision
    /// reads it**, nor the two shares below.  `None` on a creator, on a wallet under the
    /// scorer's depth (the key is `null`) and on a list written before the scorer carried it.
    pub ev_arrival: Option<f64>,
    /// `bot_hints.fill_share_arrival`: the share of the lead's triggers a copy at that arrival
    /// fills on (0..=1; anything else reads as absent)
    pub fill_share_arrival: Option<f64>,
    /// `bot_hints.side_share`: the share of the lead's triggers with at least one of its own
    /// side wallets buying behind it (0..=1; anything else reads as absent)
    pub side_share: Option<f64>,
    /// `bot_hints.side_wallets`: the lead's side wallets BY IDENTITY, the most frequent first —
    /// a buy of theirs ahead of our fill is the lead's own bundle, not a stranger (the live
    /// open row's `k_strangers`, `runtime/live.rs`).  `None` = the entry carries no such key (a
    /// creator, or a list written before 2026-10-04: the bot then cannot tell a side wallet
    /// from a stranger); `Some(empty)` = the scorer named none.  Malformed items, a repeated
    /// address and the lead itself are dropped; at most [`SIDE_WALLETS_MAX`] are kept.
    pub side_wallets: Option<Vec<Pubkey>>,
}

/// The most side wallets kept per lead: the scorer's own maximum (`pump_scorer/src/score.rs`
/// `SIDE_WALLETS_TOP`, "the most frequent first, at most 8").
pub const SIDE_WALLETS_MAX: usize = 8;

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
    /// the arrival hints of 2026-10-04 (wallets only; each `null` under the scorer's depth)
    #[serde(default)]
    ev_arrival: Option<serde_json::Value>,
    #[serde(default)]
    fill_share_arrival: Option<serde_json::Value>,
    #[serde(default)]
    side_share: Option<serde_json::Value>,
    /// `[{"address": "<base58>", "count": n}, …]` (`score::SideWallet`)
    #[serde(default)]
    side_wallets: Option<serde_json::Value>,
}

fn num_of(v: &Option<serde_json::Value>) -> Option<f64> {
    v.as_ref().and_then(|x| x.as_f64()).filter(|f| f.is_finite())
}

fn str_of(v: &Option<serde_json::Value>) -> Option<&str> {
    v.as_ref().and_then(|x| x.as_str())
}

/// A share: a finite number in 0..=1, else absent.
fn share_of(v: &Option<serde_json::Value>) -> Option<f64> {
    num_of(v).filter(|s| (0.0..=1.0).contains(s))
}

/// The scorer's `side_wallets` (`[{"address", "count"}, …]`, the most frequent first) as
/// identities.  Not an array (or no key) → `None`; an item that is not an object with an
/// `address` that parses, a repeated address and the lead itself are dropped; the first
/// [`SIDE_WALLETS_MAX`] that remain are kept.
fn side_wallets_of(v: &Option<serde_json::Value>, lead: &Pubkey) -> Option<Vec<Pubkey>> {
    let items = v.as_ref()?.as_array()?;
    let mut out: Vec<Pubkey> = Vec::with_capacity(items.len().min(SIDE_WALLETS_MAX));
    for item in items {
        if out.len() >= SIDE_WALLETS_MAX {
            break;
        }
        let Some(key) = item.get("address").and_then(|a| a.as_str()).and_then(|a| a.parse::<Pubkey>().ok()) else { continue };
        if key != *lead && !out.contains(&key) {
            out.push(key);
        }
    }
    Some(out)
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
    /// `generated_at` as unix ns when it parses (RFC 3339, `unix_ns_of_rfc3339`) — what the
    /// list's age counts from (review G1 / J1, 2026-10-03)
    pub generated_unix_ns: Option<u64>,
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
                ev_arrival: num_of(&hints.ev_arrival),
                fill_share_arrival: share_of(&hints.fill_share_arrival),
                side_share: share_of(&hints.side_share),
                side_wallets: side_wallets_of(&hints.side_wallets, &address),
            });
        }
        Ok(Arc::new(ListSnapshot {
            entries,
            by_address,
            side_sol_lamports: HashMap::new(),
            sha256,
            size: text.len() as u64,
            path: path.to_path_buf(),
            generated_unix_ns: unix_ns_of_rfc3339(&raw.generated_at),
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

    /// The moment the list's age counts from (review G1 / J1, 2026-10-03): the scorer's own
    /// `generated_at` when the file carries one that parses, else this snapshot's load — and never
    /// later than the load, so a stamp in the future cannot make a list younger than the time since
    /// it was read.  The stop counted from the load alone: a bot started on the 12-day-old laptop
    /// list (generated_at 2026-09-21T15:28:15Z) traded it for `list.max_age_s` (2 h) after every
    /// start.  A caller that loads with 0 (a replay's `--list` seed) keeps 0, as before.
    pub fn age_from_unix_ns(&self) -> u64 {
        self.generated_unix_ns.map_or(self.loaded_unix_ns, |g| g.min(self.loaded_unix_ns))
    }

    /// The list's age in seconds against the caller's clock — live, the trigger record's receive
    /// stamp; in a replay the same record's, so the age (and `list_stale`) replays exactly.
    pub fn age_s(&self, now_unix_ns: u64) -> u64 {
        now_unix_ns.saturating_sub(self.age_from_unix_ns()) / 1_000_000_000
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

    /// What the list carries of the scorer's 2026-10-04 hints, over its WALLET entries (a
    /// creator carries none) — `check-config` and the start line print it (review batch 8).
    /// The third is resolved as every rule and row resolves it (`guard_rule::resolve_tercile`):
    /// the scorer's own, else its share through the engine's `bounds`.
    pub fn hint_counts(&self, bounds: Option<&crate::guard_rule::TercileBounds>) -> HintCounts {
        let mut c = HintCounts::default();
        for e in self.entries.iter().filter(|e| e.role == Role2::Wallet) {
            c.wallets += 1;
            if let Some(t) = crate::guard_rule::resolve_tercile(e.contention_tercile, e.contention_share, bounds) {
                c.thirds[t.index()] += 1;
            }
            c.ev_arrival += usize::from(e.ev_arrival.is_some());
            c.side_wallets += usize::from(e.side_wallets.as_ref().is_some_and(|s| !s.is_empty()));
        }
        c
    }
}

/// [`ListSnapshot::hint_counts`]: listed wallets, and how many of them carry a contention third
/// (`[low, mid, high]`), an `ev_arrival`, at least one side wallet by identity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HintCounts {
    pub wallets: usize,
    pub thirds: [usize; 3],
    pub ev_arrival: usize,
    pub side_wallets: usize,
}

impl HintCounts {
    /// One line for the operator.  A list that carries none of the three says so plainly: the
    /// rows then carry no third, the landing report cannot split by it, and every buyer ahead
    /// of a fill counts as a stranger.
    pub fn summary(&self) -> String {
        let third: usize = self.thirds.iter().sum();
        if third == 0 && self.ev_arrival == 0 && self.side_wallets == 0 {
            return "the list carries no contention third, no arrival score and no side wallets: the scorer that writes them has not run yet".into();
        }
        format!(
            "of {} listed wallets: {} carry a contention third (low {} / mid {} / high {}), {} an arrival score (ev_arrival), {} name their side wallets",
            self.wallets, third, self.thirds[0], self.thirds[1], self.thirds[2], self.ev_arrival, self.side_wallets
        )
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

    /// Age of the current list in seconds against the caller's clock (`ListSnapshot::age_s`: from
    /// the file's `generated_at`, review G1 / J1).
    pub fn age_s(&self, now_unix_ns: u64) -> u64 {
        self.snapshot().age_s(now_unix_ns)
    }
}

/// Unix ns of an RFC 3339 stamp as the scorer writes `generated_at` (chrono
/// `to_rfc3339_opts(Secs, true)`: `2026-09-21T15:28:15Z`, `scorer/src/registry.rs` `stamp`);
/// fractional seconds and a numeric offset (`+03:00`) are read too.  `None` when it does not parse
/// (an absent or hand-written stamp): the list's age then counts from the load.
pub fn unix_ns_of_rfc3339(s: &str) -> Option<u64> {
    let b = s.trim().as_bytes();
    let digits = |from: usize, n: usize| -> Option<i64> {
        let part = b.get(from..from + n)?;
        part.iter().all(u8::is_ascii_digit).then(|| part.iter().fold(0i64, |a, d| a * 10 + i64::from(d - b'0')))
    };
    let sep = |at: usize, want: &[u8]| b.get(at).is_some_and(|c| want.contains(c));
    if !(sep(4, b"-") && sep(7, b"-") && sep(10, b"Tt ") && sep(13, b":") && sep(16, b":")) {
        return None;
    }
    let (y, mo, d, h, mi, se) = (digits(0, 4)?, digits(5, 2)?, digits(8, 2)?, digits(11, 2)?, digits(14, 2)?, digits(17, 2)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut i = 19;
    let mut frac_ns: u64 = 0;
    if sep(i, b".") {
        let start = i + 1;
        i = start;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return None;
        }
        for (k, dg) in b[start..i].iter().take(9).enumerate() {
            frac_ns += u64::from(dg - b'0') * 10u64.pow(8 - k as u32);
        }
    }
    let offset_s = match b.get(i) {
        Some(b'Z' | b'z') if i + 1 == b.len() => 0,
        Some(sign @ (b'+' | b'-')) if i + 6 == b.len() && sep(i + 3, b":") => {
            let o = digits(i + 1, 2)? * 3_600 + digits(i + 4, 2)? * 60;
            if *sign == b'+' { o } else { -o }
        }
        _ => return None,
    };
    let secs = days_from_civil(y, mo, d) * 86_400 + h * 3_600 + mi * 60 + se - offset_s;
    u64::try_from(secs).ok()?.checked_mul(1_000_000_000)?.checked_add(frac_ns)
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's `days_from_civil`, the
/// inverse of `streams::civil_from_unix`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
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

    /// Review batch 8 (2026-10-04): the scorer's arrival hints (`pump_scorer/src/registry.rs`
    /// `ArrivalHints`, batch 7) are read in the shape the scorer writes them — the arrival
    /// score, the two shares and the side wallets BY IDENTITY — every one optional: a wallet
    /// under the scorer's depth carries the keys as `null` (and an empty identity list), a
    /// creator and a list written before 2026-10-04 carry none.  A value of the wrong type or
    /// out of range reads as absent for that lead; a malformed identity, a repeat and the lead
    /// itself are dropped; no more than the scorer's own maximum (8) is kept.
    #[test]
    fn bot_hints_arrival_and_side_wallets_parsed_and_absent_is_none() {
        let key = |b: u8| Pubkey::new_from_array([b; 32]);
        let addr_of = |i: u32| {
            let mut a = [0u8; 32];
            a[..4].copy_from_slice(&i.to_le_bytes());
            a[31] = 1;
            Pubkey::new_from_array(a)
        };
        let hints = |i: u32, role: &str, h: serde_json::Value| entry(i, role).replace(r#""extra":{"x":1}"#, &format!(r#""bot_hints":{h}"#));
        // the scorer's own shape (`registry::tests::bot_hints_carry_the_arrival_figures_and_the_side_wallets`)
        let full = hints(
            1,
            "wallet",
            serde_json::json!({"trigger": "x", "contention_share": 0.75, "contention_tercile": "mid", "ev_arrival": 0.0773, "fill_share_arrival": 0.25, "n_arrival": 12,
                "arrival_gap": 113, "side_share": 0.5833333333333334, "side_sol_p50_all": 1.0, "n_side": 12,
                "side_wallets": [{"address": key(0xA1).to_string(), "count": 3}, {"address": key(0xA2).to_string(), "count": 2}]}),
        );
        // under the scorer's depth: the keys are there, null, and nobody is named
        let thin = hints(
            2,
            "wallet",
            serde_json::json!({"contention_share": null, "contention_tercile": null, "ev_arrival": null, "fill_share_arrival": null, "n_arrival": 9, "arrival_gap": 113,
                "side_share": null, "side_sol_p50_all": null, "n_side": 9, "side_wallets": []}),
        );
        // malformed: wrong types, shares out of range; among the identities a bad address, a bare
        // string, an object without an address, a repeat, the lead itself — then twelve good ones
        let mut many = vec![
            serde_json::json!({"address": "not-a-key", "count": 2}),
            serde_json::json!("bare"),
            serde_json::json!({"count": 3}),
            serde_json::json!({"address": key(0xB0).to_string(), "count": 9}),
            serde_json::json!({"address": key(0xB0).to_string(), "count": 1}),
            serde_json::json!({"address": addr_of(3).to_string(), "count": 5}),
        ];
        many.extend((1..=12u8).map(|i| serde_json::json!({"address": key(0xB0 + i).to_string(), "count": 2})));
        let odd = hints(3, "wallet", serde_json::json!({"ev_arrival": "big", "fill_share_arrival": 1.5, "side_share": -0.1, "side_wallets": many}));
        let not_a_list = hints(4, "wallet", serde_json::json!({"ev_arrival": -0.0018, "fill_share_arrival": 0.0, "side_share": 1.0, "side_wallets": "x"}));
        let text = format!(r#"{{"entries":[{full},{thin},{odd},{not_a_list},{},{}]}}"#, entry(5, "creator"), entry(6, "wallet"));
        let s = ListSnapshot::parse(text, Path::new("<t>"), 0).expect("one lead's bad hint never drops the list");
        let e = &s.entries;
        assert_eq!(e.len(), 6);
        assert_eq!((e[0].ev_arrival, e[0].fill_share_arrival, e[0].side_share), (Some(0.0773), Some(0.25), Some(0.5833333333333334)));
        assert_eq!(e[0].side_wallets, Some(vec![key(0xA1), key(0xA2)]), "the scorer's order: the most frequent first");
        assert_eq!((e[0].contention_tercile, e[0].contention_share), (Some(crate::fee_rule::Tercile::Mid), Some(0.75)), "read as before");
        assert_eq!((e[1].ev_arrival, e[1].fill_share_arrival, e[1].side_share), (None, None, None), "null = not measured");
        assert_eq!(e[1].side_wallets, Some(Vec::new()), "the key is there and names nobody");
        assert_eq!((e[2].ev_arrival, e[2].fill_share_arrival, e[2].side_share), (None, None, None), "a wrong type or a share outside 0..=1 reads as absent");
        let kept = e[2].side_wallets.as_ref().expect("an array");
        assert_eq!(kept.len(), SIDE_WALLETS_MAX, "the scorer's own maximum");
        assert_eq!(kept[0], key(0xB0), "the first good identity, once");
        assert_eq!(&kept[1..], &(1..=7u8).map(|i| key(0xB0 + i)).collect::<Vec<_>>()[..], "file order; the bad ones, the repeat and the lead itself are dropped");
        assert_eq!((e[3].ev_arrival, e[3].fill_share_arrival, e[3].side_share), (Some(-0.0018), Some(0.0), Some(1.0)), "a negative score and the shares' ends are values");
        assert_eq!(e[3].side_wallets, None, "not an array: absent");
        for x in [&e[4], &e[5]] {
            assert_eq!((x.ev_arrival, x.fill_share_arrival, x.side_share, x.side_wallets.clone()), (None, None, None, None), "no hints at all: {:?}", x.role);
        }
        assert_eq!(SIDE_WALLETS_MAX, 8, "pump_scorer score.rs SIDE_WALLETS_TOP");
    }

    /// Review batch 8: what `check-config` and the start line say about the list's 2026-10-04
    /// hints — the wallets that carry a third (and the split), an arrival score, side-wallet
    /// identities; a list with none of them says so in plain words.  The third counts as the
    /// rows resolve it: the scorer's own, else its share through the engine's bounds.
    #[test]
    fn the_hint_summary_counts_thirds_arrival_scores_and_side_wallets() {
        let key = |b: u8| Pubkey::new_from_array([b; 32]);
        let hints = |i: u32, role: &str, h: serde_json::Value| entry(i, role).replace(r#""extra":{"x":1}"#, &format!(r#""bot_hints":{h}"#));
        let side = serde_json::json!([{"address": key(0xA1).to_string(), "count": 3}]);
        let rows = [
            hints(1, "wallet", serde_json::json!({"contention_tercile": "high", "contention_share": 0.9, "ev_arrival": 0.08, "side_wallets": side})),
            hints(2, "wallet", serde_json::json!({"contention_tercile": "mid", "contention_share": 0.75, "ev_arrival": 0.02, "side_wallets": []})),
            hints(3, "wallet", serde_json::json!({"contention_tercile": "mid", "contention_share": 0.71, "ev_arrival": null, "side_wallets": []})),
            hints(4, "wallet", serde_json::json!({"contention_tercile": "low", "contention_share": 0.2, "ev_arrival": 0.01})),
            hints(5, "wallet", serde_json::json!({"contention_share": 0.85})),
            entry(6, "wallet"),
            hints(7, "creator", serde_json::json!({"contention_tercile": "high", "ev_arrival": 0.5})),
        ];
        let s = ListSnapshot::parse(format!(r#"{{"entries":[{}]}}"#, rows.join(",")), Path::new("<t>"), 0).expect("parse");
        let c = s.hint_counts(None);
        assert_eq!(c, HintCounts { wallets: 6, thirds: [1, 2, 1], ev_arrival: 3, side_wallets: 1 }, "wallets only; a share without bounds is no third");
        assert_eq!(c.summary(), "of 6 listed wallets: 4 carry a contention third (low 1 / mid 2 / high 1), 3 an arrival score (ev_arrival), 1 name their side wallets");
        let bounds = crate::guard_rule::TercileBounds { mid_min: 0.62, high_min: 0.80 };
        assert_eq!(s.hint_counts(Some(&bounds)).thirds, [1, 2, 2], "the share alone resolves through the engine's bounds, as on the rows");
        // a list written before the scorer carried the hints
        let old = ListSnapshot::parse(file(4), Path::new("x.json"), 0).expect("parse");
        assert_eq!(old.hint_counts(Some(&bounds)), HintCounts { wallets: 2, ..HintCounts::default() });
        assert_eq!(old.hint_counts(None).summary(), "the list carries no contention third, no arrival score and no side wallets: the scorer that writes them has not run yet");
    }

    /// Review batch 8: the list on disk (`scorer/out_v1/follow_list.json`, 2026-09-21, written
    /// before the scorer carried the arrival hints) keeps loading unchanged and carries none of
    /// them.  Skipped where the scorer's folder is absent (the box before its first round).
    #[test]
    fn the_list_on_disk_loads_unchanged_and_carries_no_arrival_hint() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").join("scorer/out_v1/follow_list.json");
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        let s = ListSnapshot::parse(text, &p, 0).expect("the list on disk parses");
        if s.generated_at != "2026-09-21T15:28:15Z" {
            return; // a later scorer round rewrote it: this test pins the 2026-09-21 file only
        }
        assert_eq!((s.len(), s.n_wallets(), s.n_creators(), s.cut, s.skipped), (500, 399, 101, 0, 0));
        assert!(s.entries.iter().all(|e| e.ev_arrival.is_none() && e.fill_share_arrival.is_none() && e.side_share.is_none() && e.side_wallets.is_none()));
        assert!(s.entries.iter().all(|e| e.contention_tercile.is_none() && e.contention_share.is_none()));
        assert!(s.entries.iter().any(|e| e.expected_g_sol_lamports.is_some()), "the hints it does carry are still read");
        assert_eq!(s.hint_counts(None).summary(), "the list carries no contention third, no arrival score and no side wallets: the scorer that writes them has not run yet");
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

    /// Review G1 (`G_scorer/tests/bot_list_age_from_file.rs`): `list.max_age_s` counted from the
    /// BOT's load (`loaded_unix_ns`), never from the scorer's `generated_at`, so a follow list the
    /// scorer wrote 12 days ago was "fresh" for two hours after every bot start.
    #[test]
    fn a_twelve_day_old_list_is_stale_at_load() {
        // file() writes generated_at 2026-09-16T17:52:15Z; the bot starts 12 days later
        let start_2026_09_28_unix_ns: u64 = 1_790_553_600 * 1_000_000_000; // 2026-09-28T00:00:00Z
        let snap = ListSnapshot::parse(file(3), Path::new("x.json"), start_2026_09_28_unix_ns).expect("parse");
        let h = ListHandle::new(snap);
        let one_minute_later = start_2026_09_28_unix_ns + 60 * 1_000_000_000;
        // 2026-09-16T17:52:15Z = 1789581135 s; the file is ~11.3 days old one minute after start
        let file_age_s = one_minute_later / 1_000_000_000 - 1_789_581_135;
        assert!(file_age_s > 7_200, "the fixture is older than list.max_age_s");
        assert!(h.age_s(one_minute_later) > 7_200, "age_s = {} s: the 2-hour stop counts from the load, not from generated_at", h.age_s(one_minute_later));
    }

    /// Review J1 (`J_console/tests/console_status.rs`, the list-age test, as a unit test): the
    /// list's age is the FILE's age, not the time since this process loaded it — the laptop's
    /// `scorer/out_v1/follow_list.json` (generated_at 2026-09-21T15:28:15Z) read "0 s old" when a
    /// run started and was bought on for `list.max_age_s` (7,200 s).
    #[test]
    fn a_stale_list_file_is_stale_when_loaded() {
        let dir = std::env::temp_dir().join(format!("hft-review-j-stale-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("follow_list.json");
        std::fs::write(&path, r#"{"generated_at":"2026-09-21T15:28:15Z","slot":449095528,"entries":[]}"#).expect("write");
        // the file's own time says the same as its generated_at
        let written = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_004_495);
        std::fs::OpenOptions::new().write(true).open(&path).and_then(|f| f.set_modified(written)).expect("set mtime");
        // 2026-10-03T00:00:00Z
        let now_ns: u64 = 1_790_985_600 * 1_000_000_000;
        let snap = ListSnapshot::load(&path, now_ns).expect("load");
        let handle = ListHandle::new(snap.clone());
        let age_s = handle.age_s(now_ns);
        assert!(age_s > 7_200, "a file generated 11.4 days earlier is reported {age_s} s old (loaded_unix_ns = {})", snap.loaded_unix_ns);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `generated_at` reader (review G1 / J1): the scorer's form, fractions and offsets; any
    /// other text is `None` (the age then counts from the load); and every stamp the writer's
    /// inverse (`streams::civil_from_unix`) prints over four centuries reads back.
    #[test]
    fn generated_at_parses_as_rfc3339() {
        let ns = |s: u64| s * 1_000_000_000;
        assert_eq!(unix_ns_of_rfc3339("2026-09-21T15:28:15Z"), Some(ns(1_790_004_495)));
        assert_eq!(unix_ns_of_rfc3339("2026-09-16T17:52:15Z"), Some(ns(1_789_581_135)));
        assert_eq!(unix_ns_of_rfc3339("2026-09-21T18:28:15+03:00"), Some(ns(1_790_004_495)));
        assert_eq!(unix_ns_of_rfc3339("2026-09-21T15:28:15.25Z"), Some(ns(1_790_004_495) + 250_000_000));
        assert_eq!(unix_ns_of_rfc3339(" 1970-01-01T00:00:00Z "), Some(0));
        for bad in ["", "t", "2026-09-21", "2026-09-21T15:28:15", "2026-13-01T00:00:00Z", "2026-09-21T15:28:15+0300", "2026-09-21T15:28:15.Z", "x026-09-21T15:28:15Z", "1969-12-31T23:59:59Z"] {
            assert_eq!(unix_ns_of_rfc3339(bad), None, "{bad:?}");
        }
        for secs in (0..12_623_040_000u64).step_by(86_400 * 7 + 3_661) {
            let (y, m, d, hh, mm, ss) = crate::streams::civil_from_unix(secs);
            let s = format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z");
            assert_eq!(unix_ns_of_rfc3339(&s), Some(ns(secs)), "{s}");
        }
    }

    /// The age counts from `generated_at`; without a parseable stamp from the load (today's test
    /// lists, `"generated_at": "t"`); and a stamp in the future never makes a list younger than
    /// the time since it was read.
    #[test]
    fn the_age_counts_from_generated_at_never_less_than_since_the_load() {
        let at = |g: &str, loaded: u64| ListSnapshot::parse(format!(r#"{{"generated_at":"{g}","entries":[]}}"#), Path::new("x.json"), loaded).expect("parse");
        let load: u64 = 1_790_985_600 * 1_000_000_000; // 2026-10-03T00:00:00Z
        let hour: u64 = 3_600 * 1_000_000_000;
        assert_eq!(at("2026-10-02T23:00:00Z", load).age_s(load), 3_600, "the file's own age at load");
        assert_eq!(at("t", load).age_s(load + hour), 3_600, "no parseable stamp: from the load, as before");
        assert_eq!(at("2030-01-01T00:00:00Z", load).age_s(load + hour), 3_600, "a future stamp: from the load");
        let h = ListHandle::new(at("2026-10-02T23:00:00Z", load));
        assert_eq!(h.age_s(load + hour), 7_200, "the handle reads the snapshot's age");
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
