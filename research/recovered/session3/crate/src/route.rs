//! Route attribution: which program a wallet trades through.
//!
//! The decoder reads `meta.logMessages`: the n-th line of the exact form
//! `Program <id> invoke [1]` names top-level instruction n, and an inner-instruction group's
//! `index` is that instruction's position, so the group that carries a pump.fun event maps
//! to the program the transaction went through (pump.fun itself for a direct instruction, or
//! a router such as Axiom, Padre or DFlow). A truncated log (`Log truncated`) or an index
//! outside the list makes the route *unknown*.
//!
//! Known ids come from `docs/verified/pump_invoker_census.json` and the `*_verified.json`
//! files; every other id is labelled by its first eight base58 characters. Per wallet and
//! per creator a [`RouteHist`] keeps a fixed array of known-label counts plus one "other"
//! bucket for every unknown id, labelled with the most frequent unknown id (Boyer-Moore
//! majority vote, so the bucket needs one id and two counters, never a map).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::decode::Pubkey;

/// The top-level program of the instruction that emitted an event; `None` = unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Route(pub Option<Pubkey>);

impl Route {
    pub const UNKNOWN: Route = Route(None);

    pub fn known(program: Pubkey) -> Route {
        Route(Some(program))
    }
}

/// Labels of the fixed histogram buckets; the last one is "unknown" (no id).
pub const LABELS: [&str; 12] = [
    "direct",
    "axiom",
    "padre",
    "dflow",
    "pump-mobile",
    "jupiter",
    "mayhem",
    "target-router",
    "gmgn",
    "photon",
    "okx",
    "unknown",
];
/// Bucket of routes that could not be attributed.
pub const UNKNOWN_BUCKET: usize = LABELS.len() - 1;

/// Program id to bucket. Two GMGN programs share one label (the census lists the second,
/// `GMGNreQc...`, as a likely second GMGN program by its vanity prefix).
const KNOWN_IDS: [(&str, usize); 12] = [
    ("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P", 0),
    ("FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9", 1),
    ("term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3", 2),
    ("DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH", 3),
    ("6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB", 4),
    ("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4", 5),
    ("MAyhSmzXzV1pTf7LsNkrNwkWKTo4ougAJ1PPg47MD4e", 6),
    ("3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA", 7),
    ("GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb", 8),
    ("GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1", 8),
    ("BSfD6SHZigAfDWSjzD5Q41jw8LmKwtmjskPH9XW1mrRW", 9),
    ("proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u", 10),
];

/// The known ids decoded once.
fn known_table() -> &'static [(Pubkey, usize)] {
    static TABLE: OnceLock<Vec<(Pubkey, usize)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        KNOWN_IDS
            .iter()
            .filter_map(|(id, bucket)| Pubkey::from_base58(id).map(|pk| (pk, *bucket)))
            .collect()
    })
}

/// The bucket of a route: a known label, the unknown bucket, or `None` for an unlabelled id.
pub fn bucket_of(route: Route) -> Option<usize> {
    let Some(pk) = route.0 else {
        return Some(UNKNOWN_BUCKET);
    };
    known_table().iter().find(|(k, _)| *k == pk).map(|(_, b)| *b)
}

/// The label of an unknown id: its first eight base58 characters.
pub fn short_label(pk: Pubkey) -> String {
    pk.to_base58().chars().take(8).collect()
}

/// The label of one route (as the tables show it).
pub fn label_of(route: Route) -> String {
    match (bucket_of(route), route.0) {
        (Some(b), _) => LABELS[b].to_string(),
        (None, Some(pk)) => short_label(pk),
        (None, None) => LABELS[UNKNOWN_BUCKET].to_string(),
    }
}

/// Bounded route histogram of an accumulator. Checkpoint row ([`RouteRow`]):
/// `[[known counts], other_count, other_id, other_votes]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "RouteRow", into = "RouteRow")]
pub struct RouteHist {
    pub known: [u32; LABELS.len()],
    /// Routes through any unlabelled program.
    pub other: u32,
    /// Majority-vote candidate for the most frequent unlabelled program, and its votes.
    pub other_id: Pubkey,
    pub other_votes: u32,
}

#[derive(Serialize, Deserialize)]
pub struct RouteRow([u32; LABELS.len()], u32, Pubkey, u32);

impl From<RouteHist> for RouteRow {
    fn from(h: RouteHist) -> Self {
        RouteRow(h.known, h.other, h.other_id, h.other_votes)
    }
}

impl From<RouteRow> for RouteHist {
    fn from(r: RouteRow) -> Self {
        RouteHist {
            known: r.0,
            other: r.1,
            other_id: r.2,
            other_votes: r.3,
        }
    }
}

impl Default for RouteHist {
    fn default() -> Self {
        Self {
            known: [0; LABELS.len()],
            other: 0,
            other_id: Pubkey::ZERO,
            other_votes: 0,
        }
    }
}

impl RouteHist {
    pub fn add(&mut self, route: Route) {
        match (bucket_of(route), route.0) {
            (Some(b), _) => self.known[b] = self.known[b].saturating_add(1),
            (None, Some(pk)) => self.add_other(pk),
            (None, None) => self.known[UNKNOWN_BUCKET] = self.known[UNKNOWN_BUCKET].saturating_add(1),
        }
    }

    /// Boyer-Moore majority vote over the unlabelled ids: exact when one id holds the
    /// majority of the bucket, a plausible candidate otherwise, with constant memory.
    fn add_other(&mut self, pk: Pubkey) {
        self.other = self.other.saturating_add(1);
        if self.other_votes == 0 {
            self.other_id = pk;
            self.other_votes = 1;
        } else if self.other_id == pk {
            self.other_votes = self.other_votes.saturating_add(1);
        } else {
            self.other_votes -= 1;
        }
    }

    pub fn total(&self) -> u32 {
        self.known.iter().fold(self.other, |s, c| s.saturating_add(*c))
    }

    /// Adds the counts of `other` (the same key from another checkpoint). The "other"
    /// candidate follows the side with more votes; the votes of the loser are not
    /// subtracted, so the candidate stays the id that held a majority in one of them.
    pub fn merge(&mut self, other: &RouteHist) {
        for (a, b) in self.known.iter_mut().zip(&other.known) {
            *a = a.saturating_add(*b);
        }
        self.other = self.other.saturating_add(other.other);
        if other.other_id == self.other_id {
            self.other_votes = self.other_votes.saturating_add(other.other_votes);
        } else if other.other_votes > self.other_votes {
            self.other_id = other.other_id;
            self.other_votes = other.other_votes;
        }
    }

    /// Label of the "other" bucket: the most frequent unlabelled id, shortened.
    pub fn other_label(&self) -> String {
        short_label(self.other_id)
    }

    /// The dominant label and its share of all routes (`("-", 0.0)` when empty).
    pub fn dominant(&self) -> (String, f64) {
        let total = self.total();
        if total == 0 {
            return ("-".to_string(), 0.0);
        }
        let (mut best, mut best_count) = (None, self.other);
        for (i, &c) in self.known.iter().enumerate() {
            if c > best_count {
                best = Some(i);
                best_count = c;
            }
        }
        let label = match best {
            Some(i) => LABELS[i].to_string(),
            None => self.other_label(),
        };
        (label, f64::from(best_count) / f64::from(total))
    }

    /// `(label, count)` of every non-empty bucket, largest first.
    pub fn entries(&self) -> Vec<(String, u32)> {
        let mut v: Vec<(String, u32)> = self
            .known
            .iter()
            .enumerate()
            .filter(|(_, c)| **c > 0)
            .map(|(i, c)| (LABELS[i].to_string(), *c))
            .collect();
        if self.other > 0 {
            v.push((self.other_label(), self.other));
        }
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }
}

/// A histogram serialised as `{label: count}` for the report files.
#[derive(Clone, Copy, Debug)]
pub struct RouteMap(pub RouteHist);

impl Serialize for RouteMap {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let entries = self.0.entries();
        let mut m = s.serialize_map(Some(entries.len()))?;
        for (label, count) in &entries {
            m.serialize_entry(label, count)?;
        }
        m.end()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn pk(s: &str) -> Pubkey {
        Pubkey::from_base58(s).unwrap()
    }

    #[test]
    fn known_ids_map_to_their_labels() {
        assert_eq!(known_table().len(), KNOWN_IDS.len(), "every id decodes");
        assert_eq!(label_of(Route::known(pk("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"))), "direct");
        assert_eq!(label_of(Route::known(pk("FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"))), "axiom");
        assert_eq!(label_of(Route::known(pk("term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3"))), "padre");
        assert_eq!(label_of(Route::known(pk("DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH"))), "dflow");
        assert_eq!(label_of(Route::known(pk("6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB"))), "pump-mobile");
        assert_eq!(label_of(Route::known(pk("GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"))), "gmgn");
        assert_eq!(label_of(Route::known(pk("proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u"))), "okx");
        assert_eq!(label_of(Route::UNKNOWN), "unknown");
        assert_eq!(label_of(Route::known(pk("3s1rAymURnacreXreMy718GfqW6kygQsLNka1xDyW8pC"))), "3s1rAymU");
        assert_eq!(bucket_of(Route::known(Pubkey([7; 32]))), None);
    }

    #[test]
    fn histogram_is_bounded_and_votes_for_the_majority_unknown() {
        let mut h = RouteHist::default();
        assert_eq!(h.dominant(), ("-".to_string(), 0.0));
        let axiom = Route::known(pk("FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"));
        let direct = Route::known(pk("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"));
        for _ in 0..4 {
            h.add(axiom);
        }
        h.add(direct);
        h.add(Route::UNKNOWN);
        let (label, share) = h.dominant();
        assert_eq!(label, "axiom");
        assert!((share - 4.0 / 6.0).abs() < 1e-9);
        // unlabelled ids: 3 of A, 1 of B, 1 of C -> the bucket is labelled by A
        let (a, b, c) = (Pubkey([1; 32]), Pubkey([2; 32]), Pubkey([3; 32]));
        for r in [a, b, a, c, a] {
            h.add(Route::known(r));
        }
        assert_eq!(h.other, 5);
        assert_eq!(h.other_id, a);
        assert_eq!(h.total(), 11);
        let entries = h.entries();
        assert_eq!(entries[0], (short_label(a), 5));
        assert_eq!(entries[1], ("axiom".to_string(), 4));
        assert_eq!(entries.len(), 4);
        assert_eq!(h.dominant().0, short_label(a));
        assert_eq!(std::mem::size_of::<RouteHist>(), 4 * LABELS.len() + 4 + 32 + 4);
        // checkpoint row round trip
        let text = serde_json::to_string(&h).unwrap();
        assert!(text.starts_with("[[1,4,0,0,0,0,0,0,0,0,0,1],5,\""), "{text}");
        let back: RouteHist = serde_json::from_str(&text).unwrap();
        assert_eq!(back, h);
        let map = serde_json::to_value(RouteMap(h)).unwrap();
        assert_eq!(map["axiom"], 4);
        assert_eq!(map["unknown"], 1);
        assert_eq!(map[short_label(a)], 5);
    }
}
