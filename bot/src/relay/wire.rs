//! Lane construction from the config (2026-09-30, step 3A part 3; moved out of `main.rs`, which
//! built one lane per engine relay plus the service lane).  One `LaneCfg` per lane the run can
//! send through:
//!
//! 1. every engine relay (`landing.relays`: the sells, and the buys without the burst), one lane
//!    each under the relay's own name and default variant — Sender Max on a `helius_sender_*`
//!    relay, `sendTransaction` on a `jito_*` relay, QUIC on a `quic` relay, a plain send otherwise;
//! 2. with the burst, every lane its plan names that is not there yet (`burst::BurstPlan::lanes`):
//!    `<relay>/swqos` (the endpoint with `?swqos_only=true`), `<relay>/bundle` (the relay's
//!    `bundle_endpoint`, `sendBundle`), the regional `helius_sender_<region>` lanes;
//! 3. the service lane (`landing.service_relay`) for tipless RECLAIM / SWEEP sends, and the
//!    plain buy path, authenticated with the Helius key.
//!
//! Keys: node1's UUID from `NODE1_API_KEY` (required), Sender's optional `SENDER_API_KEY`,
//! Nozomi's `NOZOMI_API_KEY` (required, sent as `?c=`), bloXroute's `BLOXROUTE_AUTH_HEADER`
//! (required, the `Authorization` header), the Helius key on the plain lane; Jito none.  A
//! `nozomi_*` relay sends Nozomi's API v2 (`RpcWire::NozomiV2`), a `bloxroute_*` relay the
//! Trader API's plain-text submit (`RpcWire::BloxrouteText`) — both 2026-10-02.  Nothing here moves money: the fees are the
//! targets' (`burst.rs`, `landing.rs`); this is endpoints, methods and keys.

use super::{LaneCfg, Protocol, RpcWire, WarmCfg, LANE_IN_FLIGHT};
use crate::burst::{BurstPlan, Variant};
use crate::config::{load_named_key, ApiKey, Config, Envelope, RelayCfg};

/// What a lane sends as, and to which of the relay's endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LaneKind {
    SenderMax,
    SenderSwqos,
    Quic,
    /// Jito's transactions endpoint, `sendTransaction` (the sells' Jito lane)
    JitoTx,
    JitoBundle,
    /// Nozomi (Temporal) API v2: `<host>/api/sendTransaction2?c=<key>`, base64 text
    Nozomi,
    /// bloXroute Trader API plain-text submit on a `bloxroute_*` relay, `Authorization` header
    Bloxroute,
    Plain,
}

impl LaneKind {
    fn of_variant(v: Variant) -> LaneKind {
        match v {
            Variant::SenderMax => LaneKind::SenderMax,
            Variant::SenderSwqos => LaneKind::SenderSwqos,
            Variant::Quic => LaneKind::Quic,
            Variant::JitoBundle => LaneKind::JitoBundle,
            Variant::Nozomi => LaneKind::Nozomi,
            Variant::Bloxroute => LaneKind::Bloxroute,
            Variant::Plain => LaneKind::Plain,
        }
    }

    /// The relay's own lane: by protocol, then by the name's family (the 2026-09-21 rules).
    fn default_of(name: &str, r: &RelayCfg) -> Result<LaneKind, String> {
        match r.protocol.as_deref() {
            Some("quic") => Ok(LaneKind::Quic),
            Some("http_jsonrpc") if name.starts_with("helius_sender") => Ok(LaneKind::SenderMax),
            Some("http_jsonrpc") if name.starts_with("jito") => Ok(LaneKind::JitoTx),
            Some("http_jsonrpc") if name.starts_with("nozomi") => Ok(LaneKind::Nozomi),
            Some("http_jsonrpc") if name.starts_with("bloxroute") => Ok(LaneKind::Bloxroute),
            Some("http_jsonrpc") => Ok(LaneKind::Plain),
            _ => Err(format!("relays.{name}.protocol: must be http_jsonrpc or quic")),
        }
    }
}

/// Every lane of a live run, in the order above; an error names the key that is missing.
///
/// The v1 gate (2026-09-30 review): a lane that would carry a v1 copy — every engine relay when
/// `landing.sell_envelope` is v1 (the sells) or when `landing.envelope` is v1 without the burst
/// (the buys), every burst lane when `landing.envelope` is v1 with it — needs its relay's
/// `accepts_v1: true`; otherwise the run is refused here, by relay name, before any socket is
/// opened.  No relay's acceptance of a v1 transaction is recorded yet (BUILD_LOG 3B, left open).
pub fn lanes_from_config(cfg: &Config, engine_relays: &[String], burst: Option<&BurstPlan>, key: &ApiKey) -> Result<Vec<LaneCfg>, String> {
    lanes_from_config_with(cfg, engine_relays, burst, key, &load_named_key)
}

/// `lanes_from_config` with the relays' own credentials looked up through `named_key` instead of
/// the environment (2026-10-04): a run passes `config::load_named_key` — the function above —
/// and a test passes its own table, so no test depends on, or changes, the process's environment
/// (or opens a `.env` file) to build the lane list of a whole config.
pub fn lanes_from_config_with(cfg: &Config, engine_relays: &[String], burst: Option<&BurstPlan>, key: &ApiKey, named_key: &dyn Fn(&str) -> Option<ApiKey>) -> Result<Vec<LaneCfg>, String> {
    let buy_v1 = cfg.landing.envelope == Envelope::V1;
    let sell_v1 = cfg.landing.sell_envelope == Envelope::V1;
    let v1_gate = |lane_name: &str, relay: &str, r: &RelayCfg, which: &str| -> Result<(), String> {
        if r.accepts_v1 == Some(true) {
            return Ok(());
        }
        Err(format!("relays.{relay}.accepts_v1: {which} is v1 but the relay is not recorded as accepting a version-1 transaction (lane {lane_name}); record accepts_v1: true with accepts_v1_source from the box's per-lane probe, or set {which} = \"legacy\""))
    };
    let mut lanes: Vec<LaneCfg> = Vec::new();
    for name in engine_relays {
        let r = cfg.relays.get(name).ok_or_else(|| format!("relays.{name}: missing from the config"))?;
        if sell_v1 {
            v1_gate(name, name, r, "landing.sell_envelope")?;
        }
        if buy_v1 && burst.is_none() {
            v1_gate(name, name, r, "landing.envelope")?;
        }
        lanes.push(lane(name, name, r, LaneKind::default_of(name, r)?, key, named_key)?);
    }
    if let Some(b) = burst {
        for (lane_name, relay, variant) in b.lanes() {
            let r = cfg.relays.get(&relay).ok_or_else(|| format!("relays.{relay}: missing from the config (burst lane {lane_name})"))?;
            if buy_v1 {
                v1_gate(&lane_name, &relay, r, "landing.envelope")?;
            }
            if lanes.iter().any(|l| l.relay == lane_name) {
                continue;
            }
            lanes.push(lane(&lane_name, &relay, r, LaneKind::of_variant(variant), key, named_key)?);
        }
    }
    let service = &cfg.landing.service_relay;
    if !lanes.iter().any(|l| &l.relay == service) {
        let r = cfg.relays.get(service).ok_or_else(|| format!("relays.{service}: the service relay is missing from the config"))?;
        if r.protocol.as_deref() != Some("http_jsonrpc") {
            return Err(format!("relays.{service}: the service relay must be http_jsonrpc"));
        }
        lanes.push(lane(service, service, r, LaneKind::Plain, key, named_key)?);
    }
    Ok(lanes)
}

/// One lane: the endpoint the kind needs, the method, the key, the warm-up.
fn lane(lane_name: &str, relay: &str, r: &RelayCfg, kind: LaneKind, key: &ApiKey, named_key: &dyn Fn(&str) -> Option<ApiKey>) -> Result<LaneCfg, String> {
    let base = r.endpoint.clone().ok_or_else(|| format!("relays.{relay}.endpoint: required for a live run (lane {lane_name})"))?;
    let endpoint = match kind {
        LaneKind::JitoBundle => r.bundle_endpoint.clone().ok_or_else(|| format!("relays.{relay}.bundle_endpoint: required for the jito_bundle path (lane {lane_name})"))?,
        // Sender's own switch for the single-SWQoS tier (VENDOR_FACTS 4.3); the key, if any, joins with `&` (`http.rs`)
        LaneKind::SenderSwqos => format!("{base}{}swqos_only=true", if base.contains('?') { "&" } else { "?" }),
        // Nozomi: the config names the regional host; API v2 is a fixed path on it (2026-10-02)
        LaneKind::Nozomi => format!("{}/api/sendTransaction2", base.trim_end_matches('/')),
        // bloXroute: the fastest documented settings on the plain-text path (best-performance
        // page, 2026-10-02): no simulation, no front-running delay, the staked path, low protection.
        // Two names are spelled two ways on their own pages (the parameter table: `skipPreFlight`,
        // `useStakedRPCs`; the curl sample: `skipPreflight`, `useStakedRpcs`), so both spellings
        // are sent: a server that keys on either reads its own, one that refuses unknown keys
        // answers 400 on the box's first stale-nonce probe — loud, where the wrong spelling alone
        // would be a silent fall to the unstaked path (DECISIONS 88)
        LaneKind::Bloxroute => format!("{}/api/v2/submit-plain-text?skipPreFlight=true&skipPreflight=true&frontRunningProtection=false&useStakedRPCs=true&useStakedRpcs=true&submitProtection=low", base.trim_end_matches('/')),
        _ => base,
    };
    let protocol = if kind == LaneKind::Quic { Protocol::Quic } else { Protocol::HttpJsonRpc };
    if r.protocol.as_deref() != Some(if protocol == Protocol::Quic { "quic" } else { "http_jsonrpc" }) {
        return Err(format!("relays.{relay}.protocol: lane {lane_name} needs {}", if protocol == Protocol::Quic { "quic" } else { "http_jsonrpc" }));
    }
    let api_key = match kind {
        LaneKind::Quic => Some(named_key("NODE1_API_KEY").ok_or_else(|| format!("relays.{relay}: NODE1_API_KEY is not set (env or .env); node1 cannot authenticate"))?),
        LaneKind::SenderMax | LaneKind::SenderSwqos => named_key("SENDER_API_KEY"),
        LaneKind::Nozomi => Some(named_key("NOZOMI_API_KEY").ok_or_else(|| format!("relays.{relay}: NOZOMI_API_KEY is not set (env or .env); Nozomi takes the key as ?c= (lane {lane_name})"))?),
        LaneKind::Bloxroute => Some(named_key("BLOXROUTE_AUTH_HEADER").ok_or_else(|| format!("relays.{relay}: BLOXROUTE_AUTH_HEADER is not set (env or .env); bloXroute takes it as the Authorization header (lane {lane_name})"))?),
        LaneKind::Plain => Some(key.clone()),
        LaneKind::JitoTx | LaneKind::JitoBundle => None,
    };
    let warm = WarmCfg::from_relay(relay, r, &endpoint)?;
    Ok(LaneCfg {
        relay: lane_name.to_string(),
        endpoint,
        protocol,
        wire: match kind {
            LaneKind::JitoBundle => RpcWire::SendBundle,
            LaneKind::Nozomi => RpcWire::NozomiV2,
            LaneKind::Bloxroute => RpcWire::BloxrouteText,
            _ => RpcWire::SendTransaction,
        },
        rate_limit_tps: r.rate_limit_tps,
        rate_limit_group: r.rate_limit_group.clone(),
        rate_limit_per_minute: r.rate_limit_per_minute,
        api_key,
        // Helius requires it (Sender, and the plain RPC lane as the service lane always did);
        // Jito documents it nowhere; QUIC has no such flag
        skip_preflight: matches!(kind, LaneKind::SenderMax | LaneKind::SenderSwqos | LaneKind::Plain),
        cert_pin_sha256: if kind == LaneKind::Quic { r.cert_pin_sha256.clone() } else { None },
        in_flight: LANE_IN_FLIGHT,
        warm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(burst_buys: bool) -> Config {
        let text = crate::config::tests::valid_json().replace(
            r#""relays": { "helius_sender_fra": { "tip_accounts": [] }, "jito_fra": { "tip_accounts": [] } }"#,
            &format!(
                r#""landing": {{ "burst_buys": {burst_buys} }},
  "relays": {{
    "helius_sender_fra": {{ "endpoint": "http://fra-sender.helius-rpc.com/fast", "protocol": "http_jsonrpc", "ping_path": "/ping", "min_tip_lamports": 1000000, "min_tip_swqos_lamports": 5000, "min_priority_fee_lamports": 5000, "tip_accounts": ["{a}"] }},
    "helius_sender_tyo": {{ "endpoint": "http://tyo-sender.helius-rpc.com/fast", "protocol": "http_jsonrpc", "ping_path": "/ping", "min_tip_lamports": 1000000, "min_tip_swqos_lamports": 5000, "min_priority_fee_lamports": 5000, "tip_accounts": ["{a}"] }},
    "jito_fra": {{ "endpoint": "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/transactions", "bundle_endpoint": "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/bundles", "protocol": "http_jsonrpc", "min_tip_lamports": 1000, "rate_limit_tps": 1, "tip_accounts": ["{a}"] }},
    "node1_fra": {{ "endpoint": "fra.node1.me:16666", "protocol": "quic", "min_tip_lamports": 1000000, "rate_limit_tps": 2, "tip_accounts": ["{a}"] }},
    "helius_rpc": {{ "endpoint": "https://mainnet.helius-rpc.com", "protocol": "http_jsonrpc", "min_tip_lamports": 0, "tip_accounts": [] }}
  }}"#,
                a = solana_pubkey::Pubkey::new_from_array([7; 32])
            ),
        );
        Config::parse(&text).unwrap()
    }

    /// The burst's lanes beside the engine's: the SWQoS lane's endpoint carries the query, the
    /// bundle lane posts `sendBundle` to the bundle endpoint, the regional lane is its own, the
    /// service lane appears once, and every key is where the 2026-09-21 rules put it.
    #[test]
    fn lanes_from_config_names_every_lane_once_with_its_method_and_endpoint() {
        // NODE1_API_KEY may be absent on the laptop: the QUIC lane is required to fail closed then
        std::env::set_var("NODE1_API_KEY", "123e4567-e89b-12d3-a456-426614174000");
        let cfg = config(true);
        let engine = ["helius_sender_fra".to_string(), "jito_fra".to_string(), "node1_fra".to_string()];
        let table = crate::burst::BurstTable::parse(&serde_json::json!({
            "buy": [
                {"path": "node1_quic", "relay": "node1_fra", "variant": "quic", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0},
                {"path": "sender_max_leader", "relay": "helius_sender_fra", "variant": "sender_max", "region": "leader", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "sender_swqos", "relay": "helius_sender_fra", "variant": "sender_swqos", "region": "fra", "tip_lamports": 5000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "jito_bundle", "relay": "jito_fra", "variant": "jito_bundle", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 0.0},
                {"path": "plain_tipless", "relay": "helius_rpc", "variant": "plain", "region": "fra", "tip_lamports": 0, "priority_multiplier": 1.0}
            ],
            "max_bid_lamports": 10000000, "derivation": "test"
        }))
        .unwrap();
        let plan = BurstPlan::resolve(&table, 1_800_000, &cfg.relays, true).unwrap();
        let key = ApiKey::test_key("helius-key");
        let lanes = lanes_from_config(&cfg, &engine, Some(&plan), &key).unwrap();
        let names: Vec<&str> = lanes.iter().map(|l| l.relay.as_str()).collect();
        assert_eq!(names, vec!["helius_sender_fra", "jito_fra", "node1_fra", "helius_sender_fra/swqos", "jito_fra/bundle", "helius_rpc", "helius_sender_tyo"]);
        let by = |n: &str| lanes.iter().find(|l| l.relay == n).unwrap();
        assert_eq!(by("helius_sender_fra/swqos").endpoint, "http://fra-sender.helius-rpc.com/fast?swqos_only=true");
        assert_eq!(by("helius_sender_fra/swqos").warm.ping.as_ref().map(|p| p.url.as_str()), Some("http://fra-sender.helius-rpc.com/ping"), "the ping drops the query");
        assert!(by("helius_sender_fra/swqos").skip_preflight && by("helius_sender_fra/swqos").wire == RpcWire::SendTransaction);
        assert_eq!(by("jito_fra/bundle").endpoint, "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/bundles");
        assert!(by("jito_fra/bundle").wire == RpcWire::SendBundle && !by("jito_fra/bundle").skip_preflight && by("jito_fra/bundle").api_key.is_none());
        assert_eq!(by("jito_fra/bundle").rate_limit_tps, Some(1));
        assert!(by("jito_fra").wire == RpcWire::SendTransaction && !by("jito_fra").skip_preflight);
        assert_eq!(by("helius_sender_tyo").endpoint, "http://tyo-sender.helius-rpc.com/fast");
        assert!(by("helius_rpc").skip_preflight && by("helius_rpc").api_key.as_ref().map(|k| k.expose()) == Some("helius-key"));
        assert!(by("node1_fra").protocol == Protocol::Quic && by("node1_fra").api_key.is_some());
        // without the burst: the three engine lanes and the service lane, as before
        let plain = lanes_from_config(&config(false), &engine, None, &key).unwrap();
        let names: Vec<&str> = plain.iter().map(|l| l.relay.as_str()).collect();
        assert_eq!(names, vec!["helius_sender_fra", "jito_fra", "node1_fra", "helius_rpc"]);
        // a bundle path whose relay has no bundle endpoint fails closed by name
        let mut cfg2 = config(true);
        cfg2.relays.get_mut("jito_fra").unwrap().bundle_endpoint = None;
        let e = lanes_from_config(&cfg2, &engine, Some(&plan), &key).unwrap_err();
        assert!(e.contains("bundle_endpoint"), "{e}");
    }

    /// The v1 gate (2026-09-30 review): `landing.envelope = v1` is refused by relay name for
    /// every lane whose relay does not carry `accepts_v1: true` — the burst's lanes with the
    /// burst, the engine relays without it; `sell_envelope = v1` gates the engine relays; the
    /// default (legacy) needs no key; a config that records acceptance on every relay passes.
    #[test]
    fn a_v1_envelope_needs_every_lane_relay_to_record_accepts_v1() {
        std::env::set_var("NODE1_API_KEY", "123e4567-e89b-12d3-a456-426614174000");
        let key = ApiKey::test_key("helius-key");
        let engine = ["helius_sender_fra".to_string(), "jito_fra".to_string(), "node1_fra".to_string()];
        let mut cfg = config(false);
        assert_eq!(cfg.landing.envelope, Envelope::Legacy, "the default sends the trial's form");
        assert!(lanes_from_config(&cfg, &engine, None, &key).is_ok());
        cfg.landing.envelope = Envelope::V1;
        let e = lanes_from_config(&cfg, &engine, None, &key).unwrap_err();
        assert!(e.contains("relays.helius_sender_fra.accepts_v1") && e.contains("landing.envelope"), "{e}");
        // recorded on the first engine relay only: the next one is named
        cfg.relays.get_mut("helius_sender_fra").unwrap().accepts_v1 = Some(true);
        let e = lanes_from_config(&cfg, &engine, None, &key).unwrap_err();
        assert!(e.contains("relays.jito_fra.accepts_v1"), "{e}");
        // `false` is as good as absent
        cfg.relays.get_mut("jito_fra").unwrap().accepts_v1 = Some(false);
        assert!(lanes_from_config(&cfg, &engine, None, &key).unwrap_err().contains("relays.jito_fra.accepts_v1"));
        for r in cfg.relays.values_mut() {
            r.accepts_v1 = Some(true);
            r.accepts_v1_source = Some("box probe, stale-nonce copy, 2026-10-xx".into());
        }
        assert!(lanes_from_config(&cfg, &engine, None, &key).is_ok(), "every relay recorded: v1 buys may go");
        // the sells' envelope gates the engine relays on its own
        let mut cfg = config(false);
        cfg.landing.sell_envelope = Envelope::V1;
        assert!(lanes_from_config(&cfg, &engine, None, &key).unwrap_err().contains("landing.sell_envelope"));
        // with the burst: the burst lanes' relays are gated (the service relay carries the plain
        // buy path), the engine relays only for the sells
        let mut cfg = config(true);
        cfg.landing.envelope = Envelope::V1;
        let table = crate::burst::BurstTable::parse(&serde_json::json!({
            "buy": [
                {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "plain_tipless", "relay": "helius_rpc", "variant": "plain", "region": "fra", "tip_lamports": 0, "priority_multiplier": 1.0}
            ],
            "max_bid_lamports": 10000000, "derivation": "test"
        }))
        .unwrap();
        let plan = BurstPlan::resolve(&table, 1_800_000, &cfg.relays, true).unwrap();
        let e = lanes_from_config(&cfg, &engine, Some(&plan), &key).unwrap_err();
        assert!(e.contains("relays.helius_sender_fra.accepts_v1"), "{e}");
        cfg.relays.get_mut("helius_sender_fra").unwrap().accepts_v1 = Some(true);
        let e = lanes_from_config(&cfg, &engine, Some(&plan), &key).unwrap_err();
        assert!(e.contains("relays.helius_rpc.accepts_v1"), "the plain path's relay is a buy lane too: {e}");
        cfg.relays.get_mut("helius_rpc").unwrap().accepts_v1 = Some(true);
        assert!(lanes_from_config(&cfg, &engine, Some(&plan), &key).is_ok(), "jito_fra and node1_fra carry only legacy sells here");
    }

    /// Nozomi (2026-10-02, DECISIONS 85): a `nozomi_*` relay is its own lane kind — API v2 on the
    /// regional host, the key from `NOZOMI_API_KEY` as `?c=`, the `/ping` warm-up on the host,
    /// no preflight flag (there is no JSON to put it in); missing key = refused by name.
    #[test]
    fn a_nozomi_lane_posts_api_v2_with_its_key_param() {
        std::env::set_var("NODE1_API_KEY", "123e4567-e89b-12d3-a456-426614174000");
        std::env::set_var("NOZOMI_API_KEY", "nozomi-test-key");
        let a = solana_pubkey::Pubkey::new_from_array([7; 32]);
        let text = crate::config::tests::valid_json().replace(
            r#""relays": { "helius_sender_fra": { "tip_accounts": [] }, "jito_fra": { "tip_accounts": [] } }"#,
            &format!(
                r#""landing": {{ "burst_buys": true }},
  "relays": {{
    "helius_sender_fra": {{ "endpoint": "http://fra-sender.helius-rpc.com/fast", "protocol": "http_jsonrpc", "ping_path": "/ping", "min_tip_lamports": 1000000, "min_tip_swqos_lamports": 5000, "min_priority_fee_lamports": 5000, "tip_accounts": ["{a}"] }},
    "nozomi_fra": {{ "endpoint": "https://fra2.nozomi.temporal.xyz", "protocol": "http_jsonrpc", "ping_path": "/ping", "warm_after_ms": 30000, "min_tip_lamports": 1000000, "rate_limit_tps": 5, "tip_accounts": ["{a}"] }},
    "helius_rpc": {{ "endpoint": "https://mainnet.helius-rpc.com", "protocol": "http_jsonrpc", "min_tip_lamports": 0, "tip_accounts": [] }}
  }}"#
            ),
        );
        let cfg = Config::parse(&text).unwrap();
        let table = crate::burst::BurstTable::parse(&serde_json::json!({
            "buy": [
                {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "nozomi_fra", "relay": "nozomi_fra", "variant": "nozomi", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0}
            ],
            "max_bid_lamports": 10000000, "derivation": "test"
        }))
        .unwrap();
        let plan = BurstPlan::resolve(&table, 1_800_000, &cfg.relays, true).unwrap();
        let key = ApiKey::test_key("helius-key");
        let lanes = lanes_from_config(&cfg, &["helius_sender_fra".to_string()], Some(&plan), &key).unwrap();
        let n = lanes.iter().find(|l| l.relay == "nozomi_fra").expect("the nozomi lane");
        assert_eq!(n.endpoint, "https://fra2.nozomi.temporal.xyz/api/sendTransaction2");
        assert!(n.wire == RpcWire::NozomiV2 && !n.skip_preflight && n.protocol == Protocol::HttpJsonRpc);
        assert_eq!(n.api_key.as_ref().map(|k| k.expose()), Some("nozomi-test-key"));
        assert_eq!(n.rate_limit_tps, Some(5));
        assert_eq!(n.warm.ping.as_ref().map(|p| p.url.as_str()), Some("https://fra2.nozomi.temporal.xyz/ping"));
        let http = super::super::http::HttpLane::new(n);
        assert_eq!(http.url(), "https://fra2.nozomi.temporal.xyz/api/sendTransaction2?c=nozomi-test-key");
        // without the key the lane is refused by name — only checkable where no `.env` file on
        // this machine carries one (`load_named_key` reads the env, then `.env` / `scorer/.env`)
        std::env::remove_var("NOZOMI_API_KEY");
        if load_named_key("NOZOMI_API_KEY").is_none() {
            let e = lanes_from_config(&cfg, &["helius_sender_fra".to_string()], Some(&plan), &key).unwrap_err();
            assert!(e.contains("NOZOMI_API_KEY"), "{e}");
        }
    }

    /// bloXroute (2026-10-02, DECISIONS 86): a `bloxroute_*` relay posts the plain-text submit
    /// with the fastest documented options in the query, the account's authorization string in
    /// the header (never the URL), and a HEAD warm-up; missing header = refused by name.
    #[test]
    fn a_bloxroute_lane_posts_plain_text_with_the_authorization_header() {
        std::env::set_var("BLOXROUTE_AUTH_HEADER", "blxr-test-auth");
        let a = solana_pubkey::Pubkey::new_from_array([7; 32]);
        let text = crate::config::tests::valid_json().replace(
            r#""relays": { "helius_sender_fra": { "tip_accounts": [] }, "jito_fra": { "tip_accounts": [] } }"#,
            &format!(
                r#""landing": {{ "burst_buys": true }},
  "relays": {{
    "helius_sender_fra": {{ "endpoint": "http://fra-sender.helius-rpc.com/fast", "protocol": "http_jsonrpc", "ping_path": "/ping", "min_tip_lamports": 1000000, "min_tip_swqos_lamports": 5000, "min_priority_fee_lamports": 5000, "tip_accounts": ["{a}"] }},
    "bloxroute_germany": {{ "endpoint": "https://germany.solana.dex.blxrbdn.com", "protocol": "http_jsonrpc", "ping_path": "/", "ping_method": "HEAD", "warm_after_ms": 30000, "min_tip_lamports": 1000000, "rate_limit_group": "bloxroute", "rate_limit_per_minute": 60, "tip_accounts": ["{a}"] }},
    "helius_rpc": {{ "endpoint": "https://mainnet.helius-rpc.com", "protocol": "http_jsonrpc", "min_tip_lamports": 0, "tip_accounts": [] }}
  }}"#
            ),
        );
        let cfg = Config::parse(&text).unwrap();
        let table = crate::burst::BurstTable::parse(&serde_json::json!({
            "buy": [
                {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "bloxroute_germany", "relay": "bloxroute_germany", "variant": "bloxroute", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0}
            ],
            "max_bid_lamports": 10000000, "derivation": "test"
        }))
        .unwrap();
        let plan = BurstPlan::resolve(&table, 1_800_000, &cfg.relays, true).unwrap();
        let key = ApiKey::test_key("helius-key");
        let lanes = lanes_from_config(&cfg, &["helius_sender_fra".to_string()], Some(&plan), &key).unwrap();
        let b = lanes.iter().find(|l| l.relay == "bloxroute_germany").expect("the bloxroute lane");
        assert_eq!(b.endpoint, "https://germany.solana.dex.blxrbdn.com/api/v2/submit-plain-text?skipPreFlight=true&skipPreflight=true&frontRunningProtection=false&useStakedRPCs=true&useStakedRpcs=true&submitProtection=low", "both spellings of the two parameters their pages spell two ways");
        assert!(b.wire == RpcWire::BloxrouteText && !b.skip_preflight && b.protocol == Protocol::HttpJsonRpc);
        assert_eq!(b.api_key.as_ref().map(|k| k.expose()), Some("blxr-test-auth"));
        assert_eq!(b.warm.ping.as_ref().map(|p| p.url.as_str()), Some("https://germany.solana.dex.blxrbdn.com/"));
        let http = super::super::http::HttpLane::new(b);
        assert!(!http.url().contains("blxr-test-auth"), "the authorization string never enters the URL: {}", http.url());
        assert_eq!((b.rate_limit_group.as_deref(), b.rate_limit_per_minute, b.rate_limit_tps), (Some("bloxroute"), Some(60), None), "the account's per-minute budget, shared by every bloXroute relay");
        std::env::remove_var("BLOXROUTE_AUTH_HEADER");
        if load_named_key("BLOXROUTE_AUTH_HEADER").is_none() {
            let e = lanes_from_config(&cfg, &["helius_sender_fra".to_string()], Some(&plan), &key).unwrap_err();
            assert!(e.contains("BLOXROUTE_AUTH_HEADER"), "{e}");
        }
    }
}
