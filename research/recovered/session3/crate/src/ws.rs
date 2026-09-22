//! WebSocket task: connects to the Helius Enhanced WebSocket, subscribes with
//! `transactionSubscribe`, forwards raw notification frames to the engine over a bounded
//! channel (dropping and counting on overflow, never blocking the socket), pings every 30 s,
//! meters every received byte, and reconnects with exponential backoff (1 s to 30 s) on
//! close, error, silence (signalled by the watchdog) or the chaos test hook.
//!
//! Whenever notifications may have been missed (a lost session, or a frame dropped because
//! the engine channel was full) the next frame handed to the engine is preceded by a
//! [`Frame::Gap`] marker, so the engine can void the trigger outcomes that overlap the hole
//! instead of scoring them on partial data.
//!
//! The backoff goes back to its minimum only after a session that streamed for
//! `HEALTHY_SESSION`; a server that acknowledges and then closes at once keeps doubling it.
//!
//! A *rejection* (an HTTP 4xx answer to the handshake, e.g. 401 on a wrong key, or a
//! JSON-RPC error reply to `transactionSubscribe`, e.g. a plan without the method) is not
//! retried forever: `MAX_REJECTIONS_BEFORE_SUBSCRIBED` in a row before any subscription ever
//! worked, or `MAX_REJECTIONS_AFTER_SUBSCRIBED` afterwards, end the process as a
//! configuration error (fatal shutdown, exit 2). Refused connections, timeouts, 5xx and
//! lost sessions stay on the unbounded backoff loop.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use anyhow::{Result, anyhow};
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::{self, Message};
use tracing::{debug, error, info, warn};

use crate::config::{
    BACKOFF_MAX, BACKOFF_MIN, Cli, HEALTHY_SESSION, MAX_REJECTIONS_AFTER_SUBSCRIBED, MAX_REJECTIONS_BEFORE_SUBSCRIBED,
    MAYHEM_PROGRAM, PING_INTERVAL, PUMP_PROGRAM,
};
use crate::metrics::Metrics;
use crate::shutdown::Shutdown;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const ACK_TIMEOUT: Duration = Duration::from_secs(20);
/// Notifications tolerated before the subscription acknowledgement.
const MAX_FRAMES_BEFORE_ACK: usize = 32;

/// What the socket task hands to the engine.
#[derive(Debug)]
pub enum Frame {
    /// A raw JSON frame from the stream.
    Text(String),
    /// Notifications between the previous and the next frame may have been missed.
    Gap,
}

/// The `transactionSubscribe` request (id 1). The Mayhem program is excluded only on request:
/// `create_v2` transactions reference it, so excluding it drops every creation.
pub fn subscribe_request(cli: &Cli) -> String {
    let exclude: Vec<&str> = if cli.exclude_mayhem_program { vec![MAYHEM_PROGRAM] } else { Vec::new() };
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "transactionSubscribe",
        "params": [
            {
                "accountInclude": [PUMP_PROGRAM],
                "accountExclude": exclude,
                "vote": false,
                "failed": false
            },
            {
                "commitment": cli.commitment,
                "encoding": "base64",
                "transactionDetails": "full",
                "showRewards": false,
                "maxSupportedTransactionVersion": 0
            }
        ]
    })
    .to_string()
}

/// The shutdown reason after too many rejections in a row.
fn rejection_reason(last_error: &str, rejections: u32, subscribed: u64) -> String {
    let hint = if subscribed == 0 {
        "check HELIUS_API_KEY and the plan (transactionSubscribe needs Developer or higher)"
    } else {
        "the key or plan stopped working after a successful subscription (revoked key, exhausted credits?)"
    };
    format!("the endpoint rejected the key or the subscription {rejections} times in a row; {hint}; last error: {last_error}")
}

/// Appends the key to an endpoint (`?api-key=` or `&api-key=`).
pub fn endpoint_with_key(base: &str, key: &str) -> String {
    if base.contains('?') {
        format!("{base}&api-key={key}")
    } else {
        format!("{}/?api-key={key}", base.trim_end_matches('/'))
    }
}

/// Why a session ended.
enum Exit {
    Shutdown,
    /// The reason and how long the session streamed after its subscription was acknowledged.
    Lost { reason: String, streamed_for: Duration },
}

/// A session that never reached the acknowledged state.
struct Failure {
    error: anyhow::Error,
    /// The endpoint refused the key or the subscription: retrying will not fix it.
    rejected: bool,
}

impl Failure {
    fn transient(error: anyhow::Error) -> Self {
        Self { error, rejected: false }
    }

    fn rejected(error: anyhow::Error) -> Self {
        Self { error, rejected: true }
    }
}

/// An HTTP status that will not change on retry: 4xx except "request timeout" and
/// "too many requests" (both transient by definition).
fn is_rejecting_status(status: u16) -> bool {
    (400..500).contains(&status) && status != 408 && status != 429
}

pub struct WsTask {
    cli: Arc<Cli>,
    key: Arc<String>,
    metrics: Arc<Metrics>,
    tx: mpsc::Sender<Frame>,
    shutdown: Shutdown,
    /// A gap marker must precede the next forwarded frame.
    gap_pending: AtomicBool,
    /// At least one frame has been handed to the engine (before that, a loss is not a gap).
    streamed: AtomicBool,
}

impl WsTask {
    pub fn new(cli: Arc<Cli>, key: Arc<String>, metrics: Arc<Metrics>, tx: mpsc::Sender<Frame>, shutdown: Shutdown) -> Self {
        Self {
            cli,
            key,
            metrics,
            tx,
            shutdown,
            gap_pending: AtomicBool::new(false),
            streamed: AtomicBool::new(false),
        }
    }

    /// Connect / stream / backoff loop; returns on shutdown, or after triggering a fatal
    /// shutdown when the endpoint keeps rejecting the key or the subscription.
    pub async fn run(self) -> Result<()> {
        let mut backoff = BACKOFF_MIN;
        let mut attempt: u64 = 0;
        // Sessions acknowledged so far, and rejections since the last non-rejection.
        let mut subscribed: u64 = 0;
        let mut rejections: u32 = 0;
        let mut chaos_at: Option<Instant> = self
            .cli
            .chaos_disconnect_after_secs
            .map(|s| Instant::now() + Duration::from_secs(s));
        loop {
            if self.shutdown.is_triggered() {
                return Ok(());
            }
            let base = match (&self.cli.first_attempt_url, attempt) {
                (Some(u), 0) => u.clone(),
                _ => self.cli.ws_url.clone(),
            };
            let url = endpoint_with_key(&base, &self.key);
            attempt += 1;
            info!(attempt, endpoint = %base, "connecting");
            let result = self.session(&url, &mut chaos_at).await;
            self.metrics.connected.store(false, Relaxed);
            match result {
                Ok(Exit::Shutdown) => return Ok(()),
                Ok(Exit::Lost { reason, streamed_for }) => {
                    subscribed += 1;
                    rejections = 0;
                    if streamed_for >= HEALTHY_SESSION {
                        backoff = BACKOFF_MIN;
                    }
                    warn!(reason = %reason, streamed_secs = streamed_for.as_secs(), backoff_secs = backoff.as_secs(), "connection lost; reconnecting");
                    self.metrics.set_last_error(reason);
                }
                Err(f) => {
                    let msg = format!("{:#}", f.error);
                    self.metrics.set_last_error(msg.clone());
                    rejections = if f.rejected { rejections + 1 } else { 0 };
                    let limit = if subscribed == 0 {
                        MAX_REJECTIONS_BEFORE_SUBSCRIBED
                    } else {
                        MAX_REJECTIONS_AFTER_SUBSCRIBED
                    };
                    if rejections >= limit {
                        let reason = rejection_reason(&msg, rejections, subscribed);
                        error!(error = %msg, rejections, subscribed, "endpoint keeps rejecting the key or the subscription; stopping");
                        self.shutdown.trigger_fatal(reason);
                        return Ok(());
                    }
                    warn!(error = %msg, rejected = f.rejected, rejections, backoff_secs = backoff.as_secs(), "connection failed; reconnecting");
                }
            }
            self.mark_gap();
            self.metrics.reconnects.fetch_add(1, Relaxed);
            tokio::select! {
                _ = tokio::time::sleep(backoff) => {}
                _ = self.shutdown.wait() => return Ok(()),
            }
            backoff = (backoff * 2).min(BACKOFF_MAX);
        }
    }

    /// One connection: subscribe, then stream until something ends it. `Err` means the
    /// session never reached the acknowledged state.
    async fn session(&self, url: &str, chaos_at: &mut Option<Instant>) -> Result<Exit, Failure> {
        let connected = tokio::time::timeout(CONNECT_TIMEOUT, connect_async(url))
            .await
            .map_err(|_| Failure::transient(anyhow!("connect timed out")))?;
        let (ws, _resp) = match connected {
            Ok(c) => c,
            Err(tungstenite::Error::Http(resp)) => {
                let status = resp.status();
                let error = anyhow!("websocket connect: HTTP error: {status}");
                return Err(if is_rejecting_status(status.as_u16()) {
                    Failure::rejected(error)
                } else {
                    Failure::transient(error)
                });
            }
            Err(e) => return Err(Failure::transient(anyhow::Error::new(e).context("websocket connect"))),
        };
        self.metrics.connections.fetch_add(1, Relaxed);
        self.metrics.touch();
        let (mut sink, mut stream) = ws.split();
        if let Err(e) = sink.send(Message::Text(subscribe_request(&self.cli))).await {
            return Err(Failure::transient(anyhow::Error::new(e).context("sending subscription")));
        }
        if let Err(f) = self.await_ack(&mut sink, &mut stream).await {
            let _ = sink.close().await;
            return Err(f);
        }
        let acked_at = Instant::now();
        self.metrics.connected.store(true, Relaxed);
        self.metrics.touch();
        let mut ping = tokio::time::interval(PING_INTERVAL);
        ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ping.tick().await;
        let far = Instant::now() + Duration::from_secs(3_600 * 24 * 365);
        let mut data_frames: u64 = 0;
        // `Some(reason)` when the session is lost, `None` on shutdown.
        let lost: Option<String> = loop {
            let chaos_deadline = chaos_at.unwrap_or(far);
            tokio::select! {
                frame = stream.next() => match frame {
                    Some(Ok(Message::Text(t))) => {
                        data_frames += 1;
                        self.metrics.note_frame(t.len());
                        self.forward(t);
                    }
                    Some(Ok(Message::Binary(b))) => {
                        data_frames += 1;
                        self.metrics.note_frame(b.len());
                        match String::from_utf8(b) {
                            Ok(t) => self.forward(t),
                            Err(_) => debug!("dropping a non-UTF-8 binary frame"),
                        }
                    }
                    Some(Ok(Message::Ping(p))) => {
                        self.metrics.note_control_frame(p.len());
                        if let Err(e) = sink.send(Message::Pong(p)).await {
                            break Some(format!("pong failed: {e}"));
                        }
                    }
                    Some(Ok(Message::Pong(p))) => self.metrics.note_control_frame(p.len()),
                    Some(Ok(Message::Close(f))) => break Some(format!("server closed the socket: {f:?}")),
                    Some(Ok(Message::Frame(_))) => {}
                    Some(Err(e)) => break Some(format!("socket error: {e}")),
                    None => break Some("stream ended".to_string()),
                },
                _ = ping.tick() => {
                    if let Err(e) = sink.send(Message::Ping(Vec::new())).await {
                        break Some(format!("ping failed: {e}"));
                    }
                    debug!("ping sent");
                }
                _ = self.metrics.force_reconnect.notified() => break Some("forced by the watchdog (silence)".to_string()),
                _ = tokio::time::sleep_until(chaos_deadline), if chaos_at.is_some() => {
                    *chaos_at = None;
                    break Some("chaos: simulated disconnect".to_string());
                }
                _ = self.shutdown.wait() => break None,
            }
        };
        let _ = sink.close().await;
        Ok(match lost {
            None => Exit::Shutdown,
            Some(reason) => Exit::Lost {
                reason,
                // A session that never delivered data is not healthy however long it lasted.
                streamed_for: if data_frames > 0 { acked_at.elapsed() } else { Duration::ZERO },
            },
        })
    }

    /// Reads frames until the subscription is acknowledged. The acknowledgement normally
    /// comes first; a few early notifications are tolerated and forwarded. A JSON-RPC error
    /// reply is a rejection; everything else that ends the wait is transient.
    async fn await_ack<Si, St>(&self, sink: &mut Si, stream: &mut St) -> Result<(), Failure>
    where
        Si: Sink<Message> + Unpin,
        St: Stream<Item = Result<Message, tungstenite::Error>> + Unpin,
    {
        for _ in 0..MAX_FRAMES_BEFORE_ACK {
            let frame = tokio::time::timeout(ACK_TIMEOUT, stream.next())
                .await
                .map_err(|_| Failure::transient(anyhow!("no subscription reply within 20 s")))?;
            let text = match frame {
                Some(Ok(Message::Text(t))) => t,
                Some(Ok(Message::Ping(p))) => {
                    self.metrics.note_control_frame(p.len());
                    sink.send(Message::Pong(p)).await.ok();
                    continue;
                }
                Some(Ok(Message::Close(f))) => {
                    return Err(Failure::transient(anyhow!("closed before the subscription reply: {f:?}")));
                }
                Some(Ok(_)) => continue,
                Some(Err(e)) => {
                    return Err(Failure::transient(anyhow::Error::new(e).context("reading the subscription reply")));
                }
                None => return Err(Failure::transient(anyhow!("stream ended before the subscription reply"))),
            };
            self.metrics.note_frame(text.len());
            let v: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| Failure::transient(anyhow::Error::new(e).context("parsing the subscription reply")))?;
            if v.get("method").is_some() {
                self.forward(text);
                continue;
            }
            if let Some(err) = v.get("error") {
                return Err(Failure::rejected(anyhow!("subscription rejected: {err}")));
            }
            info!(subscription = %v.get("result").cloned().unwrap_or_default(), commitment = %self.cli.commitment, "subscribed to pump.fun transactions");
            return Ok(());
        }
        Err(Failure::transient(anyhow!("no subscription acknowledgement")))
    }

    /// Notes that notifications may have been missed since the last forwarded frame.
    fn mark_gap(&self) {
        if self.streamed.load(Relaxed) {
            self.gap_pending.store(true, Relaxed);
        }
    }

    /// Hands a frame to the engine without blocking; counts drops when the channel is full.
    /// A pending gap marker goes first, and a dropped frame makes the next one a gap.
    fn forward(&self, text: String) {
        self.streamed.store(true, Relaxed);
        if self.gap_pending.load(Relaxed) {
            match self.tx.try_send(Frame::Gap) {
                Ok(()) => self.gap_pending.store(false, Relaxed),
                Err(_) => {
                    self.count_drop();
                    return;
                }
            }
        }
        match self.tx.try_send(Frame::Text(text)) {
            Ok(()) => {
                let cap = self.cli.channel_capacity;
                self.metrics
                    .backlog
                    .store(cap.saturating_sub(self.tx.capacity()) as u64, Relaxed);
            }
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.gap_pending.store(true, Relaxed);
                self.count_drop();
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                self.gap_pending.store(true, Relaxed);
                warn!("engine channel closed; dropping a notification");
            }
        }
    }

    fn count_drop(&self) {
        let n = self.metrics.dropped.fetch_add(1, Relaxed) + 1;
        if n == 1 || n.is_power_of_two() {
            warn!(dropped = n, "engine channel full; dropping notifications (the affected slots will be voided)");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn endpoint_and_request() {
        assert_eq!(endpoint_with_key("wss://x.io", "K"), "wss://x.io/?api-key=K");
        assert_eq!(endpoint_with_key("wss://x.io/", "K"), "wss://x.io/?api-key=K");
        assert_eq!(endpoint_with_key("wss://x.io/?a=1", "K"), "wss://x.io/?a=1&api-key=K");
        let req = subscribe_request(&Cli::parse_from(["pump-scorer"]));
        assert!(req.contains("\"transactionSubscribe\""));
        assert!(req.contains(PUMP_PROGRAM));
        assert!(req.contains("\"accountExclude\":[]"), "creations reference the Mayhem program");
        assert!(req.contains("\"commitment\":\"processed\""));
        let req = subscribe_request(&Cli::parse_from(["pump-scorer", "--exclude-mayhem-program"]));
        assert!(req.contains(MAYHEM_PROGRAM));
    }

    #[test]
    fn rejections_are_client_errors_except_the_transient_ones() {
        assert!(is_rejecting_status(400));
        assert!(is_rejecting_status(401));
        assert!(is_rejecting_status(403));
        assert!(is_rejecting_status(404));
        assert!(!is_rejecting_status(408));
        assert!(!is_rejecting_status(429));
        assert!(!is_rejecting_status(500));
        assert!(!is_rejecting_status(502));
        assert!(!is_rejecting_status(101));
        let r = rejection_reason("HTTP error: 401 Unauthorized", 3, 0);
        assert!(r.contains("3 times") && r.contains("HELIUS_API_KEY") && r.ends_with("401 Unauthorized"));
        assert!(rejection_reason("x", 20, 4).contains("after a successful subscription"));
    }

    #[test]
    fn drops_and_losses_produce_gap_markers() {
        let (tx, mut rx) = mpsc::channel::<Frame>(2);
        let task = WsTask::new(
            Arc::new(Cli::parse_from(["pump-scorer", "--channel-capacity", "2"])),
            Arc::new(String::new()),
            Arc::new(Metrics::new()),
            tx,
            Shutdown::new(),
        );
        // a loss before any frame is not a gap
        task.mark_gap();
        task.forward("a".into());
        task.forward("b".into());
        task.forward("c".into()); // channel full: dropped, next frame is preceded by a gap
        assert_eq!(task.metrics.dropped.load(Relaxed), 1);
        assert!(matches!(rx.try_recv(), Ok(Frame::Text(t)) if t == "a"));
        assert!(matches!(rx.try_recv(), Ok(Frame::Text(t)) if t == "b"));
        task.forward("d".into());
        assert!(matches!(rx.try_recv(), Ok(Frame::Gap)));
        assert!(matches!(rx.try_recv(), Ok(Frame::Text(t)) if t == "d"));
        // a lost session after streaming is a gap too
        task.mark_gap();
        task.forward("e".into());
        assert!(matches!(rx.try_recv(), Ok(Frame::Gap)));
        assert!(matches!(rx.try_recv(), Ok(Frame::Text(t)) if t == "e"));
        assert!(rx.try_recv().is_err());
    }
}
