//! Warm lanes (2026-09-30, step 3A part 2: `docs/NEXT_SESSION.md` step 3A first bullet, plan
//! `bot/plan_2026-09-30/S2_send_path.md` C1 / C2, DECISIONS 78).  The trial's sends were 30 to
//! 80 s apart and every one of them could find a cold connection — a TCP (+TLS) handshake, one
//! to two extra round trips, inside the send.  This module holds what keeps a lane warm and how
//! it is derived from the config; the worker loop that fires it is in `mod.rs`, the transports'
//! own actions in `http.rs` (`ping`) and `quic.rs` (`warm`).
//!
//! **HTTP lanes (Helius Sender, Jito).**  A `GET <endpoint host>/ping` once at start and whenever
//! the lane has been idle for `after` — Helius's own guidance: "Use connection warming when your
//! application has gaps longer than 5 seconds between transactions", with an example that fetches
//! `${endpoint}/ping` every 5,000 ms (`docs/helius_support/VENDOR_FACTS_2026-09-29.md` 4.7, the
//! page re-read 2026-09-30).  The ping rides the lane's pooled connection (reqwest keys its pool
//! by scheme + host + port, and the ping URL is the endpoint's host with the path swapped), so
//! the connection a copy finds is the one the ping just used.  A ping is not a transaction:
//! it takes no token from the lane's rate bucket, and Sender's 50 TPS is stated for transactions.
//! Jito documents 1 request per second per IP per region and nothing cheap on the block-engine
//! host (its tip-floor GET is on `bundles.jito.wtf`, another host); every documented call there is
//! a JSON-RPC method under that limit, so a ping every 5 s would spend a fifth of the budget and a
//! copy inside the second after one would be refused with 429 — a LOST copy, against the 3–8 ms
//! a cold handshake costs.  Jito therefore gets no application ping by default; the keys exist
//! (`ping_path`, `ping_method: HEAD`) for the day a probe on the box shows a HEAD is not counted.
//! Every HTTP lane keeps its pooled connections: `pool_idle_timeout(None)`, `SO_KEEPALIVE` every
//! `tcp_keepalive`, HTTP/1.1 only (`http.rs`).
//!
//! **How many connections** (2026-10-02, DECISIONS 88).  One HTTP/1.1 connection carries one
//! request at a time, and hyper's pool hands an idle connection to the request that asks first;
//! a second request while the first is out gets a NEW connection — a TCP (+TLS) handshake inside
//! that copy's `rtt_us`.  The lane therefore keeps `connections` of them warm (`RelayCfg::
//! warm_connections`, default 2): each tick spawns that many pings at once, each holds its own
//! connection while in flight, and the pool is left with that many idle connections for the
//! copies.  One ping a tick would refresh only one of them (the pool is last-in-first-out) and
//! the relay would close the rest as idle.  A copy that finds all of them busy still gets a
//! fresh connection — later, with the handshake — never a refusal.
//!
//! **QUIC lanes (node1).**  quinn sends its own keep-alive every `quic_keep_alive` and closes a
//! connection idle for `quic_idle_timeout` (the effective idle timeout is the smaller of the two
//! peers'; the keep-alive must sit well under it — the config refuses a keep-alive at or above
//! half the idle timeout).  The warm action is a background connect: at start, so the first copy
//! finds an authenticated connection, and every `after` while the connection is missing (a copy's
//! failed send, the peer's close, an idle timeout on the peer's side) — the reconnect that the
//! 2026-09-21 worker did inside the job loop, off the job path now, under the same `ConnGate`.
//!
//! Every warm action that touched the network is one line of `relay_log_<stamp>.jsonl` with
//! `kind: "ping"` (`rtt_us` = the ping's round trip, or the connect + auth time on QUIC) and is
//! counted in the lane's stats (`pings`, `ping_failures`, `mean_ping_rtt_us`, `last_ping_rtt_us`):
//! a cold lane's first ping carries the handshake, a warm lane's pings are the path's round trip —
//! the before/after that step 2 of `docs/NEXT_SESSION.md` measures.

use std::time::Duration;

use crate::config::{RelayCfg, QUIC_IDLE_TIMEOUT_MS_DEFAULT, QUIC_KEEP_ALIVE_MS_DEFAULT, RELAY_TCP_KEEPALIVE_S_DEFAULT, RELAY_WARM_AFTER_MS_DEFAULT, RELAY_WARM_CONNECTIONS_DEFAULT};

/// The HTTP method of the warm request.  Helius's example is a plain `fetch` (GET).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingMethod {
    Get,
    Head,
}

impl PingMethod {
    /// `GET` | `HEAD`, as `relays.<name>.ping_method` spells them (`config::RelayCfg`).
    pub fn parse(s: &str) -> Option<PingMethod> {
        match s {
            "GET" => Some(PingMethod::Get),
            "HEAD" => Some(PingMethod::Head),
            _ => None,
        }
    }
}

/// The warm request of an HTTP lane: the method and the full URL (the endpoint's host + the
/// configured path, no query — the ping needs no key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ping {
    pub method: PingMethod,
    pub url: String,
}

/// One lane's warm-up settings, derived once from `config.relays[name]` (`from_relay`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarmCfg {
    /// HTTP lanes: the warm request; `None` = no application-level ping (Jito, the service lane)
    pub ping: Option<Ping>,
    /// the idle gap after which the lane warms itself (HTTP: a ping; QUIC: a connect if the
    /// connection is missing); the first warm action fires at start
    pub after: Duration,
    /// HTTP lanes: how many connections each tick warms (= pings in flight at once); QUIC lanes
    /// have one connection and ignore it
    pub connections: usize,
    /// HTTP lanes: `SO_KEEPALIVE` on the pooled sockets; `None` = the kernel default (off)
    pub tcp_keepalive: Option<Duration>,
    /// QUIC lanes: quinn's keep-alive interval; `None` = off
    pub quic_keep_alive: Option<Duration>,
    /// QUIC lanes: quinn's max idle timeout
    pub quic_idle_timeout: Duration,
}

impl WarmCfg {
    /// No ping, everything else at its default — the test lanes and a lane the config says
    /// nothing about.
    pub fn none() -> Self {
        Self {
            ping: None,
            after: Duration::from_millis(RELAY_WARM_AFTER_MS_DEFAULT),
            connections: 1,
            tcp_keepalive: Some(Duration::from_secs(RELAY_TCP_KEEPALIVE_S_DEFAULT)),
            quic_keep_alive: Some(Duration::from_millis(QUIC_KEEP_ALIVE_MS_DEFAULT)),
            quic_idle_timeout: Duration::from_millis(QUIC_IDLE_TIMEOUT_MS_DEFAULT),
        }
    }

    /// From `config.relays[name]` (the keys and their defaults: `config::RelayCfg`) and the lane's
    /// endpoint (the host the ping goes to).  The config's own rules ran in `Config::validate`;
    /// what is checked again here is what only the endpoint decides (a ping path on an endpoint
    /// with no `scheme://host`).
    pub fn from_relay(name: &str, r: &RelayCfg, endpoint: &str) -> Result<Self, String> {
        let ping = match r.ping_path.as_deref() {
            None => None,
            Some(path) => {
                let method = match r.ping_method.as_deref() {
                    None => PingMethod::Get,
                    Some(m) => PingMethod::parse(m).ok_or_else(|| format!("relays.{name}.ping_method: must be GET or HEAD"))?,
                };
                let url = ping_url(endpoint, path).ok_or_else(|| format!("relays.{name}.ping_path: the endpoint {endpoint:?} has no scheme://host to ping"))?;
                Some(Ping { method, url })
            }
        };
        let ms = |v: Option<u64>, d: u64| Duration::from_millis(v.unwrap_or(d));
        let keep_alive = r.quic_keep_alive_ms.unwrap_or(QUIC_KEEP_ALIVE_MS_DEFAULT);
        let tcp = r.tcp_keepalive_s.unwrap_or(RELAY_TCP_KEEPALIVE_S_DEFAULT);
        Ok(Self {
            ping,
            after: ms(r.warm_after_ms, RELAY_WARM_AFTER_MS_DEFAULT),
            connections: usize::from(r.warm_connections.unwrap_or(RELAY_WARM_CONNECTIONS_DEFAULT)),
            tcp_keepalive: (tcp > 0).then(|| Duration::from_secs(tcp)),
            quic_keep_alive: (keep_alive > 0).then(|| Duration::from_millis(keep_alive)),
            quic_idle_timeout: ms(r.quic_idle_timeout_ms, QUIC_IDLE_TIMEOUT_MS_DEFAULT),
        })
    }
}

/// `scheme://host[:port]` of `endpoint` + `path`: `http://fra-sender.helius-rpc.com/fast` with
/// `/ping` → `http://fra-sender.helius-rpc.com/ping`.  The endpoint's own path and query are
/// dropped (a `?api-key=` or `?swqos_only=true` is the send's business, not the ping's).  `None`
/// when the endpoint has no `://` (a `host:port` QUIC endpoint).
pub fn ping_url(endpoint: &str, path: &str) -> Option<String> {
    let scheme_end = endpoint.find("://")?;
    let rest = &endpoint[scheme_end + 3..];
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..host_end];
    if host.is_empty() {
        return None;
    }
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Some(format!("{}://{host}{path}", &endpoint[..scheme_end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_url_is_the_endpoint_host_plus_the_path() {
        assert_eq!(ping_url("http://fra-sender.helius-rpc.com/fast", "/ping").as_deref(), Some("http://fra-sender.helius-rpc.com/ping"));
        assert_eq!(ping_url("https://sender.helius-rpc.com/fast?swqos_only=true", "/ping").as_deref(), Some("https://sender.helius-rpc.com/ping"), "the query is the send's, not the ping's");
        assert_eq!(ping_url("http://127.0.0.1:8080/", "/ping").as_deref(), Some("http://127.0.0.1:8080/ping"), "the port is kept");
        assert_eq!(ping_url("http://host.example", "ping").as_deref(), Some("http://host.example/ping"), "a path without its slash gets one");
        assert_eq!(ping_url("fra.node1.me:16666", "/ping"), None, "a QUIC endpoint has no host to GET");
        assert_eq!(ping_url("http:///ping", "/ping"), None, "no host");
    }

    #[test]
    fn warm_cfg_from_the_config_defaults_derives_and_refuses() {
        let none = WarmCfg::from_relay("jito_fra", &RelayCfg::default(), "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/transactions").unwrap();
        assert_eq!(none, WarmCfg { connections: 2, ..WarmCfg::none() }, "no ping_path = no ping; every timer at its default; two warm connections (RELAY_WARM_CONNECTIONS_DEFAULT)");
        assert_eq!(none.after, Duration::from_secs(5), "Helius: gaps longer than 5 seconds (VENDOR_FACTS 4.7)");
        assert_eq!(none.tcp_keepalive, Some(Duration::from_secs(15)));
        assert_eq!((none.quic_keep_alive, none.quic_idle_timeout), (Some(Duration::from_secs(2)), Duration::from_secs(30)));
        let sender = RelayCfg { ping_path: Some("/ping".into()), ..RelayCfg::default() };
        let w = WarmCfg::from_relay("helius_sender_fra", &sender, "http://fra-sender.helius-rpc.com/fast").unwrap();
        assert_eq!(w.ping, Some(Ping { method: PingMethod::Get, url: "http://fra-sender.helius-rpc.com/ping".into() }), "GET is the default method (Helius's example is a plain fetch)");
        let head = RelayCfg { ping_path: Some("/api/v1/transactions".into()), ping_method: Some("HEAD".into()), warm_after_ms: Some(7_000), warm_connections: Some(3), tcp_keepalive_s: Some(0), quic_keep_alive_ms: Some(0), quic_idle_timeout_ms: Some(20_000), ..RelayCfg::default() };
        let w = WarmCfg::from_relay("jito_fra", &head, "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/transactions").unwrap();
        assert_eq!(w.ping.as_ref().map(|p| p.method), Some(PingMethod::Head));
        assert_eq!(w.ping.as_ref().map(|p| p.url.as_str()), Some("https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/transactions"));
        assert_eq!((w.after, w.tcp_keepalive, w.quic_keep_alive, w.quic_idle_timeout), (Duration::from_secs(7), None, None, Duration::from_secs(20)), "0 = off for the two keep-alives");
        assert_eq!(w.connections, 3, "warm_connections is the lane's count");
        let bad = RelayCfg { ping_path: Some("/ping".into()), ping_method: Some("PUT".into()), ..RelayCfg::default() };
        assert!(WarmCfg::from_relay("x", &bad, "http://h/").unwrap_err().contains("ping_method"));
        let quic = RelayCfg { ping_path: Some("/ping".into()), ..RelayCfg::default() };
        assert!(WarmCfg::from_relay("node1_fra", &quic, "fra.node1.me:16666").unwrap_err().contains("no scheme://host"));
    }
}
