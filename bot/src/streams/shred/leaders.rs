//! slot → leader identity, for the shred feed's signature check (2026-10-03).
//!
//! A shred is authentic when its erasure set's Merkle root carries the signature of the slot's
//! leader (`wire::verify_root`).  The leaders come from `getSlotLeaders(start, 5000)` — the same
//! read the burst's leader path uses (`leader_map.rs`), asked here on the shred source's own
//! timer and held in a window the receive thread reads without a lock on its path: one
//! `snapshot()` per batch of datagrams.
//!
//! A window is 5,000 slots (about 22 minutes at the 267 ms slots mainnet runs since 2026-09-16)
//! and is refreshed every `leader_refresh_s`; a refresh that fails keeps the window it has.  A
//! slot outside the window has no known leader and its shreds are dropped, counted
//! (`no_leader`) — never taken unverified.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde_json::Value;

use crate::config::ApiKey;
use crate::streams::rpc::{CreditMeter, RpcClient, RpcMethod};
use crate::streams::LiveClock;

/// The RPC's cap on `getSlotLeaders` (VENDOR_FACTS 6.2).
pub const WINDOW_SLOTS: u16 = 5_000;
/// Slots before the node's current slot the window starts at: shreds of the last few slots are
/// still arriving when a refresh lands.
pub const WINDOW_BACK: u64 = 150;

/// The leaders of `start_slot`, `start_slot + 1`, ….
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeaderWindow {
    pub start_slot: u64,
    pub leaders: Vec<[u8; 32]>,
}

impl LeaderWindow {
    pub fn leader_of(&self, slot: u64) -> Option<[u8; 32]> {
        let i = slot.checked_sub(self.start_slot)?;
        self.leaders.get(usize::try_from(i).ok()?).copied()
    }

    /// One past the last slot the window names.
    pub fn end_slot(&self) -> u64 {
        self.start_slot + self.leaders.len() as u64
    }

    /// A `getSlotLeaders` result: an array of base58 identities.  `None` when any entry is not a
    /// key — a window with a hole would verify some slots against nothing.
    pub fn from_rpc(start_slot: u64, result: &Value) -> Option<LeaderWindow> {
        let arr = result.as_array()?;
        let mut leaders = Vec::with_capacity(arr.len());
        for v in arr {
            let bytes = bs58::decode(v.as_str()?).into_vec().ok()?;
            leaders.push(<[u8; 32]>::try_from(bytes).ok()?);
        }
        (!leaders.is_empty()).then_some(LeaderWindow { start_slot, leaders })
    }
}

/// The window the receive thread reads and the refresher swaps.
#[derive(Debug, Default)]
pub struct LeaderSchedule {
    cur: RwLock<Arc<LeaderWindow>>,
    pub updates: AtomicU64,
    pub failures: AtomicU64,
}

impl LeaderSchedule {
    pub fn new() -> Self {
        Self::default()
    }

    /// A schedule that already holds a window (tests, the self-test).
    pub fn with(window: LeaderWindow) -> Self {
        let s = Self::default();
        s.set(window);
        s
    }

    pub fn snapshot(&self) -> Arc<LeaderWindow> {
        match self.cur.read() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        }
    }

    pub fn set(&self, window: LeaderWindow) {
        let w = Arc::new(window);
        match self.cur.write() {
            Ok(mut g) => *g = w,
            Err(p) => *p.into_inner() = w,
        }
        self.updates.fetch_add(1, Ordering::Relaxed);
    }
}

/// One refresh: the node's slot, then the leaders from `WINDOW_BACK` slots before it.  Two
/// credits.  Returns the window's `(start, length)`.
pub async fn refresh_once(client: &RpcClient, meter: &CreditMeter, clock: &LiveClock, sched: &LeaderSchedule) -> Result<(u64, usize), String> {
    let slot = client.call(&RpcMethod::GetSlot, meter, clock.stamp()).await.map_err(|e| e.to_string())?.as_u64().ok_or("getSlot: not a number")?;
    let start = slot.saturating_sub(WINDOW_BACK);
    let result = client.call(&RpcMethod::GetSlotLeaders { start_slot: start, limit: WINDOW_SLOTS }, meter, clock.stamp()).await.map_err(|e| e.to_string())?;
    let window = LeaderWindow::from_rpc(start, &result).ok_or("getSlotLeaders: not a list of identities")?;
    let n = window.leaders.len();
    sched.set(window);
    Ok((start, n))
}

/// What the refresher needs.
pub struct RefreshArgs {
    /// the RPC endpoint without the key (`streams.backfill.url`)
    pub url: String,
    pub key: ApiKey,
    pub meter: Arc<CreditMeter>,
    pub clock: LiveClock,
    pub sched: Arc<LeaderSchedule>,
    pub stop: Arc<AtomicBool>,
    pub every: Duration,
}

/// Keeps the window fresh until `stop`: every `every`, and 5 s after a failure.
pub fn spawn_refresher(handle: &tokio::runtime::Handle, a: RefreshArgs) -> tokio::task::JoinHandle<()> {
    handle.spawn(async move {
        let client = match RpcClient::new(&a.url, a.key, None) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "shred leader window: no RPC client; shreds stay unverified and dropped");
                return;
            }
        };
        loop {
            let wait = match refresh_once(&client, &a.meter, &a.clock, &a.sched).await {
                Ok((start, n)) => {
                    tracing::debug!(start, n, "shred leader window refreshed");
                    a.every
                }
                Err(e) => {
                    a.sched.failures.fetch_add(1, Ordering::Relaxed);
                    tracing::warn!(error = %e, "shred leader window refresh failed; keeping the window in hand");
                    Duration::from_secs(5)
                }
            };
            let deadline = tokio::time::Instant::now() + wait;
            while tokio::time::Instant::now() < deadline {
                if a.stop.load(Ordering::Relaxed) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_names_its_slots_and_nothing_outside() {
        let a = bs58::encode([1u8; 32]).into_string();
        let b = bs58::encode([2u8; 32]).into_string();
        let w = LeaderWindow::from_rpc(1_000, &serde_json::json!([a, a, a, a, b, b, b, b])).expect("window");
        assert_eq!(w.leader_of(1_000), Some([1; 32]));
        assert_eq!(w.leader_of(1_003), Some([1; 32]));
        assert_eq!(w.leader_of(1_004), Some([2; 32]));
        assert_eq!(w.leader_of(1_007), Some([2; 32]));
        assert_eq!(w.leader_of(1_008), None, "past the window");
        assert_eq!(w.leader_of(999), None, "before the window");
        assert_eq!(w.end_slot(), 1_008);
        // an entry that is not a key voids the whole reply; so does an empty one, an error object
        assert!(LeaderWindow::from_rpc(1, &serde_json::json!([a, "not-a-key"])).is_none());
        assert!(LeaderWindow::from_rpc(1, &serde_json::json!([])).is_none());
        assert!(LeaderWindow::from_rpc(1, &serde_json::json!({"code": -32000})).is_none());
        // the schedule hands out what was set last, and an empty schedule names nobody
        let s = LeaderSchedule::new();
        assert_eq!(s.snapshot().leader_of(1_000), None);
        s.set(w.clone());
        assert_eq!(s.snapshot().leader_of(1_004), Some([2; 32]));
        assert_eq!(s.updates.load(Ordering::Relaxed), 1);
        assert_eq!(*LeaderSchedule::with(w.clone()).snapshot(), w);
    }
}
