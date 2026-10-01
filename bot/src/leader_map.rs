//! The leader → Sender-region map (2026-09-30, step 3A part 3: `docs/NEXT_SESSION.md` step 3A
//! "choose the Sender region per slot from the leader schedule"; plan `bot/plan_2026-09-30/S2_send_path.md`
//! C5, simplified).  Two inputs, both deterministic on replay:
//!
//! * **identity → region** comes from a JSON file built daily by `bot/scripts/ops/leader_regions.py`
//!   (`getClusterNodes` TPU IPs geolocated to the nearest of the seven Sender cities, VENDOR_FACTS
//!   4.1 / 6.3 / 6.6).  `main` reads it at start and whenever its mtime moves and pushes it into
//!   the stream as a kind-4 `Control::LeaderRegions` record, so the run's frames carry the map
//!   and a replay resolves the same region for the same slot without the file.
//! * **slot → identity** comes from `getSlotLeaders(start, limit)` (VENDOR_FACTS 6.2), asked by
//!   the runtime every `landing.slot_leaders_refresh_s` for the next `landing.slot_leaders_limit`
//!   slots and answered as a kind-5 record like every other chain read.
//!
//! `SlotRegions` joins the two into one `Vec<Option<Region>>` indexed by slot; the hot path's
//! read is one bounds check and one index (`region_for`).  A slot outside the window, a leader
//! the map does not know, or no map at all give `None`, and the burst falls back to the path's
//! own relay (`burst::burst_targets`), counted.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

use crate::frame::Control;

/// The seven Helius Sender regions (`<code>-sender.helius-rpc.com`, VENDOR_FACTS 4.1).  The
/// index is the slot in `burst::BurstPlan::region_lanes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Region {
    Slc,
    Ewr,
    Lon,
    Fra,
    Ams,
    Sg,
    Tyo,
}

impl Region {
    pub const ALL: [Region; 7] = [Region::Slc, Region::Ewr, Region::Lon, Region::Fra, Region::Ams, Region::Sg, Region::Tyo];

    /// `slc` | `ewr` | `lon` | `fra` | `ams` | `sg` | `tyo`, as the Sender hosts spell them.
    pub fn parse(s: &str) -> Option<Region> {
        match s {
            "slc" => Some(Region::Slc),
            "ewr" => Some(Region::Ewr),
            "lon" => Some(Region::Lon),
            "fra" => Some(Region::Fra),
            "ams" => Some(Region::Ams),
            "sg" => Some(Region::Sg),
            "tyo" => Some(Region::Tyo),
            _ => None,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Region::Slc => "slc",
            Region::Ewr => "ewr",
            Region::Lon => "lon",
            Region::Fra => "fra",
            Region::Ams => "ams",
            Region::Sg => "sg",
            Region::Tyo => "tyo",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Region::Slc => 0,
            Region::Ewr => 1,
            Region::Lon => 2,
            Region::Fra => 3,
            Region::Ams => 4,
            Region::Sg => 5,
            Region::Tyo => 6,
        }
    }

    /// The config relay name of the Sender lane in this region: `helius_sender_<code>`.
    pub fn sender_relay(self) -> String {
        format!("helius_sender_{}", self.code())
    }

    /// The region a relay NAME ends in (`helius_sender_fra` → `Fra`); `None` for any other name.
    pub fn of_relay_name(name: &str) -> Option<Region> {
        name.strip_prefix("helius_sender_").and_then(Region::parse)
    }
}

/// Validator identity → region, as the map file carries it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LeaderMap {
    pub generated_at: String,
    pub regions: HashMap<Pubkey, Region>,
    /// entries of the file skipped (a key that is not a pubkey, a code that is not a region)
    pub skipped: u64,
}

/// The file's shape (`leader_regions.py`): the other keys it writes are ignored here.
#[derive(Debug, Deserialize)]
struct MapFile {
    #[serde(default)]
    generated_at: String,
    #[serde(default)]
    regions: HashMap<String, String>,
}

impl LeaderMap {
    pub fn from_json(text: &str) -> Result<LeaderMap, String> {
        let f: MapFile = serde_json::from_str(text).map_err(|e| format!("leader map: {e}"))?;
        let pairs: Vec<(String, String)> = f.regions.into_iter().collect();
        Ok(Self::from_pairs(&f.generated_at, &pairs))
    }

    pub fn load(path: &Path) -> Result<LeaderMap, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("leader map {}: {e}", path.display()))?;
        Self::from_json(&text)
    }

    /// From `(identity, code)` pairs — the file's entries, or a `Control::LeaderRegions` record's.
    pub fn from_pairs(generated_at: &str, pairs: &[(String, String)]) -> LeaderMap {
        let mut regions = HashMap::with_capacity(pairs.len());
        let mut skipped = 0;
        for (identity, code) in pairs {
            match (identity.parse::<Pubkey>(), Region::parse(code)) {
                (Ok(k), Some(r)) => {
                    regions.insert(k, r);
                }
                _ => skipped += 1,
            }
        }
        LeaderMap { generated_at: generated_at.to_string(), regions, skipped }
    }

    /// The kind-4 record that carries this map into the stream (sorted, so two loads of one file
    /// give one byte sequence).
    pub fn to_control(&self) -> Control {
        let mut regions: Vec<(String, String)> = self.regions.iter().map(|(k, r)| (k.to_string(), r.code().to_string())).collect();
        regions.sort();
        Control::LeaderRegions { generated_at: self.generated_at.clone(), regions }
    }

    pub fn len(&self) -> usize {
        self.regions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }
}

/// One `getSlotLeaders` reply: the identities of `start_slot`, `start_slot + 1`, ….
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotLeaders {
    pub start_slot: u64,
    pub leaders: Vec<Pubkey>,
}

impl SlotLeaders {
    /// From the recorded pair: `params[0]` is the start slot, `response.result` (or a bare array)
    /// the identities.  `None` when either is missing — a failed read is not a window.
    pub fn from_rpc(params: &serde_json::Value, response: &serde_json::Value) -> Option<SlotLeaders> {
        let start_slot = params.get(0)?.as_u64()?;
        let arr = response.get("result").and_then(|r| r.as_array()).or_else(|| response.as_array())?;
        let leaders: Vec<Pubkey> = arr.iter().filter_map(|v| v.as_str()?.parse().ok()).collect();
        if leaders.is_empty() {
            return None;
        }
        Some(SlotLeaders { start_slot, leaders })
    }
}

/// slot → region for one window of slots: the join of `SlotLeaders` and `LeaderMap`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SlotRegions {
    start_slot: u64,
    regions: Vec<Option<Region>>,
}

impl SlotRegions {
    pub fn build(leaders: &SlotLeaders, map: &LeaderMap) -> SlotRegions {
        SlotRegions { start_slot: leaders.start_slot, regions: leaders.leaders.iter().map(|k| map.regions.get(k).copied()).collect() }
    }

    /// The region of `slot`'s leader; `None` outside the window or for a leader the map does not
    /// place.  One subtraction, one bounds check, one index — the hot path's whole read.
    pub fn region_for(&self, slot: u64) -> Option<Region> {
        let i = slot.checked_sub(self.start_slot)?;
        *self.regions.get(usize::try_from(i).ok()?)?
    }

    pub fn covers(&self, slot: u64) -> bool {
        slot >= self.start_slot && slot < self.start_slot + self.regions.len() as u64
    }

    pub fn len(&self) -> usize {
        self.regions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    /// How many slots of the window have a region (the status line's coverage).
    pub fn known(&self) -> usize {
        self.regions.iter().filter(|r| r.is_some()).count()
    }
}

/// Polls the map file's mtime every `poll` and hands each changed, readable map to `push` (which
/// injects it into the stream as a kind-4 record); a file that fails to read or parse keeps the
/// last map and is counted by the caller through `push`'s absence.  The first load is `main`'s
/// own, at start, so this thread only ever reacts to a change.
pub fn spawn_reloader(path: std::path::PathBuf, poll: Duration, stops: Vec<Arc<AtomicBool>>, push: impl Fn(&LeaderMap) -> bool + Send + 'static) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let mut last_mtime = mtime(&path);
        loop {
            std::thread::sleep(poll);
            if stops.iter().all(|s| s.load(Ordering::Relaxed)) {
                break;
            }
            let now_mtime = mtime(&path);
            if now_mtime == last_mtime {
                continue;
            }
            last_mtime = now_mtime;
            match LeaderMap::load(&path) {
                Ok(map) => {
                    if !push(&map) {
                        break;
                    }
                }
                Err(e) => eprintln!("WARN leader map reload kept the last map: {e}"),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    #[test]
    fn regions_parse_and_name_their_lanes() {
        for r in Region::ALL {
            assert_eq!(Region::parse(r.code()), Some(r));
            assert_eq!(Region::ALL[r.index()], r);
            assert_eq!(Region::of_relay_name(&r.sender_relay()), Some(r));
        }
        assert_eq!(Region::parse("FRA"), None, "codes are lower case, as the hosts spell them");
        assert_eq!(Region::of_relay_name("jito_fra"), None);
        assert_eq!(Region::Fra.sender_relay(), "helius_sender_fra");
    }

    #[test]
    fn leader_map_parses_the_file_and_skips_what_it_cannot_place() {
        let text = format!(
            r#"{{"generated_at": "2026-09-30T00:00:00Z", "generated_unix": 1, "regions": {{"{}": "fra", "{}": "tyo", "{}": "mars", "not-a-key": "fra"}}}}"#,
            pk(1),
            pk(2),
            pk(3)
        );
        let m = LeaderMap::from_json(&text).unwrap();
        assert_eq!(m.generated_at, "2026-09-30T00:00:00Z");
        assert_eq!(m.len(), 2);
        assert_eq!(m.regions.get(&pk(1)), Some(&Region::Fra));
        assert_eq!(m.regions.get(&pk(2)), Some(&Region::Tyo));
        assert_eq!(m.skipped, 2, "an unknown code and a bad key are skipped, never guessed");
        // the control record round-trips through the stream's JSON and is sorted
        let c = m.to_control();
        let back = match &c {
            Control::LeaderRegions { generated_at, regions } => LeaderMap::from_pairs(generated_at, regions),
            other => panic!("{other:?}"),
        };
        assert_eq!((back.generated_at.as_str(), &back.regions), (m.generated_at.as_str(), &m.regions));
        assert_eq!(back.skipped, 0, "the record carries only the placed entries");
        let r = crate::frame::Record::control(1, 2, &c);
        assert_eq!(r.as_control(), Some(c));
        assert!(LeaderMap::from_json("{").is_err());
        assert!(LeaderMap::from_json("{}").unwrap().is_empty(), "no regions = an empty map, not an error");
    }

    #[test]
    fn slot_regions_index_by_slot_and_are_none_outside_the_window() {
        let map = LeaderMap::from_pairs("t", &[(pk(1).to_string(), "fra".into()), (pk(2).to_string(), "sg".into())]);
        // leaders hold four slots: 1,1,1,1,2,2,2,2,3(unknown)
        let params = serde_json::json!([1000, 9]);
        let response = serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": [pk(1).to_string(), pk(1).to_string(), pk(1).to_string(), pk(1).to_string(), pk(2).to_string(), pk(2).to_string(), pk(2).to_string(), pk(2).to_string(), pk(3).to_string()]});
        let leaders = SlotLeaders::from_rpc(&params, &response).expect("a window");
        assert_eq!((leaders.start_slot, leaders.leaders.len()), (1000, 9));
        let s = SlotRegions::build(&leaders, &map);
        assert_eq!(s.len(), 9);
        assert_eq!(s.known(), 8);
        assert_eq!(s.region_for(999), None, "before the window");
        assert_eq!(s.region_for(1000), Some(Region::Fra));
        assert_eq!(s.region_for(1003), Some(Region::Fra));
        assert_eq!(s.region_for(1004), Some(Region::Sg));
        assert_eq!(s.region_for(1008), None, "a leader the map does not place");
        assert_eq!(s.region_for(1009), None, "after the window");
        assert!(s.covers(1008) && !s.covers(1009));
        assert_eq!(SlotRegions::default().region_for(0), None, "no window at all");
        // a failed read is no window
        assert!(SlotLeaders::from_rpc(&params, &serde_json::json!({"error": {"code": -32000}})).is_none());
        assert!(SlotLeaders::from_rpc(&serde_json::json!([]), &response).is_none());
    }

    #[test]
    fn the_reloader_pushes_only_a_changed_readable_file() {
        let dir = std::env::temp_dir().join(format!("hft-leader-map-{}-{}", std::process::id(), crate::streams::unix_ns_now()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("leader_regions.json");
        std::fs::write(&path, format!(r#"{{"generated_at": "a", "regions": {{"{}": "fra"}}}}"#, pk(1))).unwrap();
        let pushed = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let p2 = pushed.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let h = spawn_reloader(path.clone(), Duration::from_millis(20), vec![stop.clone()], move |m| {
            p2.lock().unwrap().push(m.generated_at.clone());
            true
        });
        std::thread::sleep(Duration::from_millis(80));
        assert!(pushed.lock().unwrap().is_empty(), "an unchanged file is never re-pushed");
        // a rewrite with a new mtime (the poll is 20 ms; mtime resolution may be coarse, so wait)
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(&path, format!(r#"{{"generated_at": "b", "regions": {{"{}": "sg"}}}}"#, pk(1))).unwrap();
        let t0 = std::time::Instant::now();
        while pushed.lock().unwrap().is_empty() && t0.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(pushed.lock().unwrap().clone(), vec!["b".to_string()]);
        // a broken rewrite keeps the last map (nothing pushed)
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(&path, "{").unwrap();
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(pushed.lock().unwrap().len(), 1);
        stop.store(true, Ordering::Relaxed);
        h.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
