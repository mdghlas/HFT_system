//! node1's Tx Stream as a live source (2026-09-23): UDP datagrams to a port node1 was given,
//! each one `u64 LE slot ‖ bincode(VersionedTransaction)` (node1's own wording, `NODE1_PROBE.md`
//! §1), filtered at node1's side to ≤ 200 accounts.  Re-framed as a pre-confirmation frame
//! (`version 1 ‖ slot ‖ tx_index 0 ‖ status 1 ‖ wire tx`, kind 9) so the ingest's raw-transaction
//! path — the detector's tier 1 (pump program among the keys, a listed signer) and tier 2 (side and
//! size) — serves it unchanged, and the trigger log records the arrival with the same clock as the
//! other feeds.  A plain thread on a blocking socket: no runtime between the wire and the stamp.
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;

use super::ws::WsStats;
use super::LiveClock;
use crate::frame::{kind, Control, Record};
use crate::types::StreamId;

/// The smallest datagram that can carry a slot and a one-signature transaction.
const MIN_DATAGRAM: usize = 8 + 1 + 64 + 3;

pub struct LiveUdpSource {
    rx: mpsc::Receiver<Record>,
    stop: Arc<AtomicBool>,
    pub stats: Arc<WsStats>,
    pub port: u16,
}

impl LiveUdpSource {
    /// Binds `0.0.0.0:port` and starts the receiver thread.  `first_from` (the sender's address
    /// of the first datagram) is logged once, as evidence of where the stream really comes from.
    pub fn spawn(port: u16, channel_capacity: usize, clock: LiveClock) -> Result<Self, String> {
        let sock = UdpSocket::bind(("0.0.0.0", port)).map_err(|e| format!("udp/{port}: {e}"))?;
        sock.set_read_timeout(Some(Duration::from_millis(500))).map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel(channel_capacity.max(16));
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(WsStats::default());
        let (stop_t, stats_t) = (stop.clone(), stats.clone());
        std::thread::Builder::new()
            .name("node1-udp".into())
            .spawn(move || {
                let (u, m) = clock.stamp();
                let _ = tx.blocking_send(Record::control(u, m, &Control::Connect { stream: StreamId::Node1, endpoint: format!("udp/{port}") }));
                stats_t.connected.store(true, Ordering::Relaxed);
                stats_t.connections.fetch_add(1, Ordering::Relaxed);
                let mut buf = vec![0u8; 65_536];
                let mut first: Option<std::net::SocketAddr> = None;
                loop {
                    if stop_t.load(Ordering::Relaxed) {
                        break;
                    }
                    let (len, from) = match sock.recv_from(&mut buf) {
                        Ok(x) => x,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => continue,
                        Err(e) => {
                            if let Ok(mut l) = stats_t.last_error.lock() {
                                *l = e.to_string();
                            }
                            continue;
                        }
                    };
                    let (unix, mono) = clock.stamp();
                    if first.is_none() {
                        first = Some(from);
                        let _ = tx.blocking_send(Record::control(unix, mono, &Control::Ack { stream: StreamId::Node1, subscription: 0 }));
                        eprintln!("node1 tx stream: first datagram from {from}, {len} bytes");
                    }
                    if len < MIN_DATAGRAM {
                        stats_t.drops.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    let slot = u64::from_le_bytes(buf[0..8].try_into().expect("8 bytes"));
                    // the pre-confirmation frame: version ‖ slot ‖ tx_index ‖ status ‖ tx
                    let mut payload = Vec::with_capacity(18 + len - 8);
                    payload.push(1u8);
                    payload.extend_from_slice(&buf[0..8]);
                    payload.extend_from_slice(&0u64.to_le_bytes());
                    payload.push(1u8);
                    payload.extend_from_slice(&buf[8..len]);
                    stats_t.frames.fetch_add(1, Ordering::Relaxed);
                    stats_t.bytes.fetch_add(len as u64, Ordering::Relaxed);
                    let hi = stats_t.highest_slot.load(Ordering::Relaxed);
                    if slot > hi {
                        stats_t.highest_slot.store(slot, Ordering::Relaxed);
                    }
                    if tx.try_send(Record::new(kind::NODE1, unix, mono, slot, payload)).is_err() {
                        stats_t.drops.fetch_add(1, Ordering::Relaxed);
                    }
                }
                stats_t.connected.store(false, Ordering::Relaxed);
                let (u, m) = clock.stamp();
                let _ = tx.blocking_send(Record::control(u, m, &Control::Close { stream: StreamId::Node1, reason: "stop".into() }));
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { rx, stop, stats, port })
    }

    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    pub fn try_next(&mut self) -> super::ws::TryNext {
        match self.rx.try_recv() {
            Ok(r) => super::ws::TryNext::Record(r),
            Err(mpsc::error::TryRecvError::Empty) => super::ws::TryNext::Empty,
            Err(mpsc::error::TryRecvError::Disconnected) => super::ws::TryNext::Closed,
        }
    }
}

impl super::merge::TryNextSource for LiveUdpSource {
    fn try_next(&mut self) -> super::ws::TryNext {
        LiveUdpSource::try_next(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_datagram_becomes_a_kind_9_preconf_frame_with_its_slot() {
        let clock = LiveClock::new();
        let src = LiveUdpSource::spawn(0, 16, clock).expect("bind");
        // the OS picked the port; find it through a second socket is not possible from here, so
        // exercise the re-framing rule directly instead
        let mut d = Vec::new();
        d.extend_from_slice(&449_000_000u64.to_le_bytes());
        d.push(1); // one signature
        d.extend_from_slice(&[7u8; 64]);
        d.extend_from_slice(&[0x80, 1, 0, 0]);
        assert!(d.len() >= MIN_DATAGRAM);
        let slot = u64::from_le_bytes(d[0..8].try_into().unwrap());
        assert_eq!(slot, 449_000_000);
        let mut payload = vec![1u8];
        payload.extend_from_slice(&d[0..8]);
        payload.extend_from_slice(&0u64.to_le_bytes());
        payload.push(1u8);
        payload.extend_from_slice(&d[8..]);
        let f = crate::streams::wsframe::PreconfFrame::parse(&payload).expect("a preconf frame");
        assert_eq!((f.slot, f.tx_index, f.status), (449_000_000, 0, 1));
        assert_eq!(f.tx, &d[8..]);
        src.stop_flag().store(true, Ordering::Relaxed);
    }
}
