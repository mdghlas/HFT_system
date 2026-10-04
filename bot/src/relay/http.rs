//! The HTTP JSON-RPC lane (Helius Sender, Jito): one pooled `reqwest::Client` per lane, shared by
//! every copy in flight (the client is `Clone`-by-`Arc` and pools connections; two concurrent
//! posts use two connections).  Warm since 2026-09-30 (step 3A part 2, `warm.rs`, DECISIONS 78):
//! the pool never drops an idle connection from our side (`pool_idle_timeout(None)`), the kernel
//! probes it (`SO_KEEPALIVE`, `WarmCfg::tcp_keepalive`), HTTP/1.1 only — one connection reused by
//! pings and sends alike — and `ping` is the warm request the worker fires at start and after an
//! idle gap.  A connection the relay closed is noticed by the pool and replaced at the next
//! request (that request pays the handshake, inside its `rtt_us`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::warm::{Ping, PingMethod};
use super::{Attempt, LaneCfg, RpcWire, Stamp};
use crate::streams::LiveClock;

/// The whole-request timeout (connect + send + reply).  2 s since 2026-10-02 (the 2026-09-21
/// client's 5 s before): a reply after two seconds — five slots — decides nothing, and a request
/// that hangs holds one of the lane's warm connections and one in-flight permit for as long as
/// this lasts, so the next copy on that lane finds one warm connection fewer.  Bounds a task,
/// never the lane; the box's measured round trips (plan C2) may tighten it further.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) struct HttpLane {
    client: reqwest::Client,
    url: String,
    skip_preflight: bool,
    wire: RpcWire,
    ping: Option<Ping>,
    next_id: AtomicU64,
    /// bloXroute: the authorization string goes in a header, not the URL
    auth_header: Option<crate::config::ApiKey>,
}

impl HttpLane {
    pub(crate) fn new(cfg: &LaneCfg) -> Self {
        let mut url = cfg.endpoint.clone();
        let mut auth_header = None;
        if let Some(k) = cfg.api_key.as_ref() {
            if cfg.wire == RpcWire::BloxrouteText {
                // bloXroute: `Authorization: <header>` (docs.bloxroute.com, 2026-10-02)
                auth_header = Some(k.clone());
            } else {
                // Helius Sender's documented higher-tier form: `?api-key=…`; Nozomi's is `?c=…`
                // (`use.temporal.xyz/nozomi/endpoints`, 2026-10-02).  Redacted everywhere else.
                let param = if cfg.wire == RpcWire::NozomiV2 { "c" } else { "api-key" };
                url = format!("{url}{}{param}={}", if url.contains('?') { "&" } else { "?" }, k.expose());
            }
        }
        let mut builder = reqwest::Client::builder()
            // never drop an idle pooled connection from our side (reqwest's default is 90 s): the
            // ping keeps it warm, and one the relay closed is replaced at the next request
            .pool_idle_timeout(None)
            // HTTP/1.1 and its implicit keep-alive; nothing here negotiates h2
            .http1_only()
            .tcp_nodelay(true)
            .timeout(REQUEST_TIMEOUT);
        if let Some(every) = cfg.warm.tcp_keepalive {
            builder = builder.tcp_keepalive(every);
        }
        let client = builder.build().expect("reqwest client");
        Self { client, url, skip_preflight: cfg.skip_preflight, wire: cfg.wire, ping: cfg.warm.ping.clone(), next_id: AtomicU64::new(1), auth_header }
    }

    /// The URL the lane posts to (tests: the SWQoS query and the key's `&`).
    #[cfg(test)]
    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    /// Whether this lane has a warm request at all (the worker arms its idle timer only then).
    pub(crate) fn has_ping(&self) -> bool {
        self.ping.is_some()
    }

    /// The warm request (`warm.rs`): the configured method on the endpoint's host, over the lane's
    /// pooled connection.  Accepted = a 2xx.  The wire stamp is taken immediately before the
    /// request, so `rtt_us` is the ping's round trip — with the handshake inside it when the
    /// connection was cold, which is what a lane's first ping shows.
    pub(crate) async fn ping(&self, clock: &LiveClock) -> Attempt {
        let Some(p) = self.ping.as_ref() else { return Attempt::failed("ping: none configured".into(), None, 0) };
        let mut request = match p.method {
            PingMethod::Get => self.client.get(&p.url),
            PingMethod::Head => self.client.head(&p.url),
        };
        if let Some(a) = self.auth_header.as_ref() {
            request = request.header(reqwest::header::AUTHORIZATION, a.expose());
        }
        let wire = Stamp::now(clock);
        match request.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                // read the body to its end so the connection goes back to the pool
                let _ = resp.bytes().await;
                let accepted = (200..300).contains(&status);
                Attempt { accepted, status, error: if accepted { String::new() } else { format!("ping http {status}") }, wire: Some(wire), retries: 0 }
            }
            Err(e) => Attempt::failed(format!("ping transport: {e}"), Some(wire), 0),
        }
    }

    /// Accepted = 2xx AND a JSON-RPC `result`.  The wire stamp is taken immediately before the
    /// POST: reqwest gives no hook at the socket write, so on a cold connection the TCP (+TLS)
    /// handshake is inside `rtt_us` — the cost the warm lane removes, and the before/after
    /// comparison the stamp exists for.  A `SendBundle` lane posts the copy as a one-transaction
    /// Jito bundle (`docs.jito.wtf` `sendBundle`: `[[tx_b64], {"encoding": "base64"}]`, the tip
    /// inside the transaction); its `result` is the bundle id.
    pub(crate) async fn send(&self, bytes: &[u8], clock: &LiveClock) -> Attempt {
        self.send_with_body(bytes, clock).await.0
    }

    /// `send`, handing back the relay's reply body beside the attempt (2026-10-04, the stale-nonce
    /// probe, `probe.rs`: its rows record what a relay answered when it ACCEPTED too — the
    /// signature, the bundle id).  The live path calls `send` and drops the text, as it always
    /// did; nothing about the request changes.  The body is the relay's own text, unredacted: the
    /// caller redacts it before it is printed or written.  Empty when the transport failed.
    pub(crate) async fn send_with_body(&self, bytes: &[u8], clock: &LiveClock) -> (Attempt, String) {
        use base64::Engine as _;
        let tx_b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if self.wire == RpcWire::BloxrouteText {
            // plain-text submit: the base64 bytes as text/plain under the Authorization header;
            // accepted = 2xx with a `signature` in the JSON reply
            let request = self
                .client
                .post(&self.url)
                .header(reqwest::header::CONTENT_TYPE, "text/plain")
                .header(reqwest::header::AUTHORIZATION, self.auth_header.as_ref().map(|a| a.expose().to_string()).unwrap_or_default())
                .body(tx_b64);
            let wire = Stamp::now(clock);
            let (accepted, status, error, text) = match request.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let text = resp.text().await.unwrap_or_default();
                    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
                    if (200..300).contains(&status) && v.get("signature").is_some() {
                        (true, status, String::new(), text)
                    } else {
                        (false, status, format!("http {status}: {}", text.chars().take(160).collect::<String>()), text)
                    }
                }
                Err(e) => (false, 0, format!("transport: {e}"), String::new()),
            };
            return (Attempt { accepted, status, error, wire: Some(wire), retries: 0 }, text);
        }
        if self.wire == RpcWire::NozomiV2 {
            // API v2: the base64 bytes as text/plain; a 2xx with an empty body is the accept
            let request = self.client.post(&self.url).header(reqwest::header::CONTENT_TYPE, "text/plain").body(tx_b64);
            let wire = Stamp::now(clock);
            let (accepted, status, error, text) = match request.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let text = resp.text().await.unwrap_or_default();
                    if (200..300).contains(&status) {
                        (true, status, String::new(), text)
                    } else {
                        (false, status, format!("http {status}: {}", text.chars().take(160).collect::<String>()), text)
                    }
                }
                Err(e) => (false, 0, format!("transport: {e}"), String::new()),
            };
            return (Attempt { accepted, status, error, wire: Some(wire), retries: 0 }, text);
        }
        // the JSON-RPC envelope written straight into one string (2026-10-02): base64 needs no
        // JSON escaping, so no `serde_json::Value` tree and no second serialisation on the send
        // path — one allocation, the body
        let body = match self.wire {
            RpcWire::SendTransaction => {
                let opts = if self.skip_preflight { r#"{"encoding":"base64","skipPreflight":true,"maxRetries":0}"# } else { r#"{"encoding":"base64"}"# };
                format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"sendTransaction","params":["{tx_b64}",{opts}]}}"#)
            }
            RpcWire::SendBundle => format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"sendBundle","params":[["{tx_b64}"],{{"encoding":"base64"}}]}}"#),
            RpcWire::NozomiV2 | RpcWire::BloxrouteText => unreachable!("handled above"),
        };
        let request = self.client.post(&self.url).header(reqwest::header::CONTENT_TYPE, "application/json").body(body);
        let wire = Stamp::now(clock);
        let (accepted, status, error, text) = match request.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let text = resp.text().await.unwrap_or_default();
                let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
                if let Some(e) = v.get("error") {
                    (false, status, format!("rpc: {}", e.get("message").and_then(|m| m.as_str()).unwrap_or("?")), text)
                } else if v.get("result").is_some() && (200..300).contains(&status) {
                    (true, status, String::new(), text)
                } else {
                    (false, status, format!("http {status}: {}", text.chars().take(160).collect::<String>()), text)
                }
            }
            Err(e) => (false, 0, format!("transport: {e}"), String::new()),
        };
        (Attempt { accepted, status, error, wire: Some(wire), retries: 0 }, text)
    }
}
