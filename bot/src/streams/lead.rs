//! Which feed shows a transaction first, and by how much (2026-10-03, DECISIONS 91).
//!
//! `hft-bot feed-lead` runs two or more feeds side by side on the SAME filter (every
//! transaction that touches a program, pump.fun by default), keys each record on its
//! transaction signature, and reports for every pair of feeds: how many signatures both
//! showed, how often the first one was earlier, and the distribution of the gap.  It is the
//! measurement behind "how much does the shred tier cover": on the box, raw shreds against
//! LaserStream; on any paid plan, Helius-decoded shreds against the processed WebSocket.
//!
//! This is a measurement tool: it decides nothing, sends nothing, and reads no follow list.

use std::collections::{BTreeMap, HashMap, VecDeque};

use serde::Serialize;

use crate::frame::{kind, Record};
use crate::streams::shred::txscan::{scan_tx, Scan};
use crate::streams::wsframe::{PreconfFrame, PreprocFrame, ShredFrame, PREPROC_PREFIX_LEN};
use crate::types::StreamId;

/// Signatures remembered at once (a pump.fun firehose is about 100 a second: an hour).
pub const DEFAULT_CAP: usize = 400_000;
const UNSEEN: u64 = u64::MAX;

/// The transaction signature a record carries, by its kind; `None` for a record that is not a
/// transaction (a control event, a clock mark, a reply) or does not parse.
pub fn signature_of(rec: &Record) -> Option<[u8; 64]> {
    match rec.kind {
        kind::PREPROC => rec.payload.get(9..PREPROC_PREFIX_LEN).and_then(|s| s.try_into().ok()).filter(|_| PreprocFrame::parse(&rec.payload).is_ok()),
        kind::SHRED_TX => ShredFrame::parse(&rec.payload).ok().and_then(|f| first_signature(f.tx)),
        kind::PRECONF => PreconfFrame::parse(&rec.payload).ok().and_then(|f| first_signature(f.tx)),
        kind::WS_TEXT => ws_signature(&rec.payload),
        #[cfg(feature = "laserstream")]
        kind::LASER => laser_signature(&rec.payload),
        _ => None,
    }
}

fn first_signature(tx: &[u8]) -> Option<[u8; 64]> {
    match scan_tx(tx) {
        Scan::Tx(m) => m.signature(tx).and_then(|s| s.try_into().ok()),
        _ => None,
    }
}

/// `"signature":"<base58>"` in the head of a `transactionNotification` (the field is the first
/// of `result`; the scan is bounded so a frame's megabyte of logs is never searched).
fn ws_signature(payload: &[u8]) -> Option<[u8; 64]> {
    const KEY: &[u8] = b"\"signature\":\"";
    let head = &payload[..payload.len().min(512)];
    let at = head.windows(KEY.len()).position(|w| w == KEY)? + KEY.len();
    let end = at + head[at..].iter().position(|b| *b == b'"')?;
    let bytes = bs58::decode(&head[at..end]).into_vec().ok()?;
    bytes.try_into().ok()
}

#[cfg(feature = "laserstream")]
fn laser_signature(payload: &[u8]) -> Option<[u8; 64]> {
    use yellowstone_grpc_proto::prelude::subscribe_update::UpdateOneof;
    let update = crate::streams::laser::decode_record(payload).ok()?;
    match update.update_oneof {
        Some(UpdateOneof::Transaction(t)) => t.transaction.and_then(|info| info.signature.try_into().ok()),
        _ => None,
    }
}

/// One pair of feeds, `first` against `second`, over the signatures both showed.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PairLead {
    /// signatures both feeds showed
    pub both: u64,
    /// … on which `first` was the earlier one
    pub first_earlier: u64,
    pub first_earlier_share: f64,
    /// `second`'s arrival minus `first`'s, in milliseconds: positive = `first` led
    pub lead_ms_p10: f64,
    pub lead_ms_p50: f64,
    pub lead_ms_p90: f64,
    pub lead_ms_mean: f64,
    /// the same gaps in bins
    pub hist: BTreeMap<&'static str, u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct LeadReport {
    /// distinct signatures per feed
    pub seen: BTreeMap<&'static str, u64>,
    /// `"<first>><second>"` for every ordered pair in the order the feeds were named
    pub pairs: BTreeMap<String, PairLead>,
    /// of the signatures the LAST-named feed showed (the reference: the feed that carries
    /// outcomes), which feed showed each one first
    pub first_by_feed: BTreeMap<&'static str, u64>,
    /// of the reference feed's signatures, the share each other feed showed at all
    pub coverage_of_reference: BTreeMap<&'static str, f64>,
    pub reference: &'static str,
    /// signatures forgotten because the table was full
    pub evicted: u64,
}

const BINS: [(&str, i64); 9] = [("later", -1), ("0-1ms", 1), ("1-3ms", 3), ("3-5ms", 5), ("5-10ms", 10), ("10-20ms", 20), ("20-50ms", 50), ("50-100ms", 100), (">100ms", i64::MAX)];

fn bin_of(lead_ns: i64) -> &'static str {
    if lead_ns < 0 {
        return BINS[0].0;
    }
    let ms = lead_ns / 1_000_000;
    BINS[1..].iter().find(|(_, edge)| ms < *edge).map(|(name, _)| *name).unwrap_or(BINS[8].0)
}

/// First arrival per feed, per signature.
pub struct LeadMatcher {
    feeds: Vec<StreamId>,
    seen: HashMap<[u8; 64], Vec<u64>>,
    order: VecDeque<[u8; 64]>,
    cap: usize,
    evicted: u64,
}

impl LeadMatcher {
    /// `feeds` in report order; the last one is the reference.
    pub fn new(feeds: &[StreamId], cap: usize) -> Self {
        Self { feeds: feeds.to_vec(), seen: HashMap::new(), order: VecDeque::new(), cap: cap.max(16), evicted: 0 }
    }

    /// A record's signature on its feed: only the FIRST arrival per feed counts.
    pub fn note(&mut self, feed: StreamId, sig: [u8; 64], mono_ns: u64) {
        let Some(i) = self.feeds.iter().position(|f| *f == feed) else { return };
        let n = self.feeds.len();
        let slot = self.seen.entry(sig).or_insert_with(|| {
            self.order.push_back(sig);
            vec![UNSEEN; n]
        });
        if slot[i] == UNSEEN {
            slot[i] = mono_ns;
        }
        while self.order.len() > self.cap {
            if let Some(old) = self.order.pop_front() {
                self.seen.remove(&old);
                self.evicted += 1;
            }
        }
    }

    /// Feeds a record; `false` when it carried no signature.
    pub fn note_record(&mut self, rec: &Record) -> bool {
        match signature_of(rec) {
            Some(sig) => {
                self.note(rec.stream(), sig, rec.recv_mono_ns);
                true
            }
            None => false,
        }
    }

    pub fn report(&self) -> LeadReport {
        let n = self.feeds.len();
        let mut r = LeadReport { evicted: self.evicted, reference: self.feeds.last().map(|f| f.label()).unwrap_or(""), ..LeadReport::default() };
        for (i, f) in self.feeds.iter().enumerate() {
            r.seen.insert(f.label(), self.seen.values().filter(|t| t[i] != UNSEEN).count() as u64);
        }
        for a in 0..n {
            for b in a + 1..n {
                let mut gaps: Vec<i64> = self.seen.values().filter(|t| t[a] != UNSEEN && t[b] != UNSEEN).map(|t| t[b] as i64 - t[a] as i64).collect();
                gaps.sort_unstable();
                let mut p = PairLead { both: gaps.len() as u64, ..PairLead::default() };
                if !gaps.is_empty() {
                    let q = |f: f64| gaps[((gaps.len() - 1) as f64 * f).round() as usize] as f64 / 1e6;
                    p.first_earlier = gaps.iter().filter(|g| **g > 0).count() as u64;
                    p.first_earlier_share = p.first_earlier as f64 / gaps.len() as f64;
                    p.lead_ms_p10 = q(0.10);
                    p.lead_ms_p50 = q(0.50);
                    p.lead_ms_p90 = q(0.90);
                    p.lead_ms_mean = gaps.iter().map(|g| *g as f64).sum::<f64>() / gaps.len() as f64 / 1e6;
                    for g in &gaps {
                        *p.hist.entry(bin_of(*g)).or_insert(0) += 1;
                    }
                }
                r.pairs.insert(format!("{}>{}", self.feeds[a].label(), self.feeds[b].label()), p);
            }
        }
        if n > 0 {
            let last = n - 1;
            let on_ref: Vec<&Vec<u64>> = self.seen.values().filter(|t| t[last] != UNSEEN).collect();
            for t in &on_ref {
                let first = (0..n).filter(|i| t[*i] != UNSEEN).min_by_key(|i| t[*i]).unwrap_or(last);
                *r.first_by_feed.entry(self.feeds[first].label()).or_insert(0) += 1;
            }
            for i in 0..last {
                let share = if on_ref.is_empty() { 0.0 } else { on_ref.iter().filter(|t| t[i] != UNSEEN).count() as f64 / on_ref.len() as f64 };
                r.coverage_of_reference.insert(self.feeds[i].label(), share);
            }
        }
        r
    }
}

impl LeadReport {
    /// The report as lines a person reads.
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("signatures seen: {:?}\n", self.seen));
        for (name, p) in &self.pairs {
            out.push_str(&format!(
                "{name}: {} shared · first earlier on {:.1}% · lead p10 {:.2} / p50 {:.2} / p90 {:.2} ms (mean {:.2}) · {:?}\n",
                p.both,
                100.0 * p.first_earlier_share,
                p.lead_ms_p10,
                p.lead_ms_p50,
                p.lead_ms_p90,
                p.lead_ms_mean,
                p.hist
            ));
        }
        out.push_str(&format!("of the {} feed's transactions, shown first by: {:?}\n", self.reference, self.first_by_feed));
        out.push_str(&format!("share of the {} feed's transactions each other feed showed at all: {:?}\n", self.reference, self.coverage_of_reference));
        if self.evicted > 0 {
            out.push_str(&format!("({} signatures were forgotten: the table was full)\n", self.evicted));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::test_support::*;
    use solana_pubkey::Pubkey;
    use solana_signer::Signer;

    fn sig(b: u8) -> [u8; 64] {
        [b; 64]
    }

    #[test]
    fn leads_are_measured_per_pair_on_the_signatures_both_feeds_showed() {
        let mut m = LeadMatcher::new(&[StreamId::Shred, StreamId::Preproc, StreamId::Ws], 1_000);
        // five transactions: the shred feed 9 ms and the preprocessed feed 6 ms ahead of the
        // WebSocket; a sixth only the WebSocket showed; a seventh the WebSocket never showed
        for i in 0..5u8 {
            let t0 = 1_000_000_000 + u64::from(i) * 50_000_000;
            m.note(StreamId::Shred, sig(i), t0);
            m.note(StreamId::Preproc, sig(i), t0 + 3_000_000);
            m.note(StreamId::Ws, sig(i), t0 + 9_000_000);
            // a second copy on a feed does not move its first arrival
            m.note(StreamId::Ws, sig(i), t0 + 500_000_000);
        }
        m.note(StreamId::Ws, sig(100), 5);
        m.note(StreamId::Shred, sig(101), 6);
        // a feed that was not named is ignored
        m.note(StreamId::Laser, sig(0), 1);
        let r = m.report();
        assert_eq!(r.seen["shred"], 6);
        assert_eq!(r.seen["preproc"], 5);
        assert_eq!(r.seen["ws"], 6);
        let p = &r.pairs["shred>ws"];
        assert_eq!((p.both, p.first_earlier), (5, 5));
        assert_eq!((p.lead_ms_p10, p.lead_ms_p50, p.lead_ms_p90, p.lead_ms_mean), (9.0, 9.0, 9.0, 9.0));
        assert_eq!(p.hist["5-10ms"], 5);
        assert_eq!(r.pairs["preproc>ws"].lead_ms_p50, 6.0);
        assert_eq!(r.pairs["shred>preproc"].lead_ms_p50, 3.0);
        // of the WebSocket's six: five were first on the shred feed, one only it showed
        assert_eq!(r.reference, "ws");
        assert_eq!(r.first_by_feed["shred"], 5);
        assert_eq!(r.first_by_feed["ws"], 1);
        assert!((r.coverage_of_reference["shred"] - 5.0 / 6.0).abs() < 1e-9);
        assert!(r.render().contains("shred>ws: 5 shared"));
        // a feed that is later shows as a negative lead and in the `later` bin
        let mut m = LeadMatcher::new(&[StreamId::Preproc, StreamId::Ws], 16);
        m.note(StreamId::Ws, sig(1), 1_000_000);
        m.note(StreamId::Preproc, sig(1), 3_000_000);
        let p = &m.report().pairs["preproc>ws"];
        assert_eq!((p.first_earlier, p.lead_ms_p50), (0, -2.0));
        assert_eq!(p.hist["later"], 1);
        // the table is bounded
        let mut m = LeadMatcher::new(&[StreamId::Ws], 16);
        for i in 0..40u8 {
            m.note(StreamId::Ws, sig(i), 1);
        }
        assert_eq!(m.report().evicted, 24);
    }

    #[test]
    fn the_signature_is_read_from_each_feeds_own_frame() {
        let payer = kp(9);
        let tx = legacy_tx(&payer, &[], &[ix(Pubkey::new_from_array([0x50; 32]), &[(payer.pubkey(), true, true)], vec![1, 2])]);
        let want: [u8; 64] = tx.signatures[0].as_ref().try_into().unwrap();
        let bytes = wire(&tx);
        let v1 = v1_tx(&payer, &[], &[ix(Pubkey::new_from_array([0x50; 32]), &[(payer.pubkey(), true, true)], vec![1, 2])]);
        let want_v1: [u8; 64] = v1.signatures[0].as_ref().try_into().unwrap();
        // our own shred frame, a pre-confirmation frame, a preprocessed frame
        let shred = Record::new(kind::SHRED_TX, 1, 2, 3, ShredFrame::encode(3, Some(4), 0, &bytes));
        assert_eq!(signature_of(&shred), Some(want));
        let v1_shred = Record::new(kind::SHRED_TX, 1, 2, 3, ShredFrame::encode(3, None, 0, &wire(&v1)));
        assert_eq!(signature_of(&v1_shred), Some(want_v1), "a v1 transaction's signature is at its end");
        let pre = Record::new(kind::PRECONF, 1, 2, 3, PreconfFrame::encode(3, 0, 1, &bytes));
        assert_eq!(signature_of(&pre), Some(want));
        let pp = Record::new(kind::PREPROC, 1, 2, 3, PreprocFrame::encode(3, &want, &bytes));
        assert_eq!(signature_of(&pp), Some(want));
        // the WebSocket notification names it in base58
        let json = format!(r#"{{"jsonrpc":"2.0","method":"transactionNotification","params":{{"subscription":1,"result":{{"signature":"{}","slot":3,"transaction":{{}}}}}}}}"#, bs58::encode(want).into_string());
        let ws = Record::new(kind::WS_TEXT, 1, 2, 3, json.into_bytes());
        assert_eq!(signature_of(&ws), Some(want));
        // what is not a transaction has none
        assert_eq!(signature_of(&Record::new(kind::WS_TEXT, 1, 2, 0, br#"{"jsonrpc":"2.0","result":77,"id":1}"#.to_vec())), None);
        assert_eq!(signature_of(&Record::new(kind::CLOCK, 1, 2, 0, b"{}".to_vec())), None);
        assert_eq!(signature_of(&Record::new(kind::PREPROC, 1, 2, 0, vec![1; 40])), None);
        // and the matcher takes the stream from the record's kind
        let mut m = LeadMatcher::new(&[StreamId::Preproc, StreamId::Ws], 16);
        assert!(m.note_record(&pp));
        assert!(m.note_record(&ws));
        assert!(!m.note_record(&Record::new(kind::CLOCK, 1, 2, 0, b"{}".to_vec())));
        assert_eq!(m.report().pairs["preproc>ws"].both, 1);
    }
}
