//! Unit tests of `config.rs` (bot/SPEC.md §9.5): one named test per validation rule.

use super::*;

/// A test-only seed with varied bytes (the harness's `a0a0…` is public and now refused).
pub(crate) const SEED_HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const SEED_BYTES: [u8; 32] = [
    0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89,
    0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
];

pub(crate) fn valid_json() -> String {
    format!(
        r#"{{
  "mode": {{ "shadow": true }},
  "paths": {{ "follow_list": "study_archive/state/follow_list.json", "engine_json": "research/docs/study_final/results/FINAL_MATH_ENGINE.json",
         "out_dir": "bot/out", "log_dir": "bot/logs", "recorder_dir": "bot/out/frames" }},
  "streams": {{ "ws": {{ "enabled": true, "url": "wss://mainnet.helius-rpc.com" }},
           "preconf": {{ "enabled": false, "url": "wss://beta.helius-rpc.com" }},
           "laserstream": {{ "enabled": false, "url": "https://laserstream-mainnet-fra.helius-rpc.com" }},
           "backfill": {{ "enabled": true, "url": "https://mainnet.helius-rpc.com" }},
           "max_supported_transaction_version": 1 }},
  "risk": {{ "max_open_positions": 0, "max_sol_per_position": 0.0, "max_sol_per_hour": 0.0, "failed_copy_fees_sol_per_hour": 0.0, "credits_per_day": 0 }},
  "keys": {{ "hot_keypair_path": "", "nonce_pool": [], "shadow_seed": "{SEED_HEX}", "executor_program_id": "{}" }},
  "relays": {{ "helius_sender_fra": {{ "tip_accounts": [] }}, "jito_fra": {{ "tip_accounts": [] }} }}
}}"#,
        Pubkey::new_from_array([0xE1; 32])
    )
}

fn valid() -> Config {
    Config::parse(&valid_json()).unwrap()
}

#[test]
fn valid_config_passes_and_defaults_fill() {
    let c = valid();
    assert_eq!(c.validate(), Ok(()));
    assert_eq!(c.landing.cu_limit_sweep, 50_000);
    assert_eq!(c.landing.nonce_pool_size, 4);
    assert_eq!(c.list.max_age_s, 7_200);
    assert_eq!(c.ops.hot_core, -1);
    assert_eq!(c.streams.channel_capacity, 16_384);
    assert_eq!(c.shadow_seed().unwrap(), SEED_BYTES);
    assert_eq!(c.executor_program_id().unwrap(), Pubkey::new_from_array([0xE1; 32]));
    assert_eq!(c.validate_relays(&["helius_sender_fra".into(), "jito_fra".into()]), Ok(()));
}

/// A live-shaped config: hot key path, two nonce accounts, `shadow = false`.
fn live_shaped() -> Config {
    let mut c = valid();
    c.mode.shadow = false;
    c.keys.hot_keypair_path = "/vps/hot.json".into();
    c.keys.nonce_pool = vec![Pubkey::new_from_array([1; 32]).to_string(), Pubkey::new_from_array([2; 32]).to_string()];
    c
}

#[test]
fn live_config_refuses_placeholder_executor() {
    let c = live_shaped();
    assert_eq!(c.executor_program_id().unwrap(), executor_placeholder());
    assert_eq!(c.live_rules(), Err(ConfigError::PlaceholderExecutorInLive));
    if crate::live_feature() {
        assert_eq!(c.validate(), Err(ConfigError::PlaceholderExecutorInLive));
    } else {
        assert_eq!(c.validate(), Err(ConfigError::NonShadowInDefaultBuild), "the feature rule comes first");
    }
    // a deployed id passes the live rules; the placeholder stays fine in shadow
    let mut deployed = live_shaped();
    deployed.keys.executor_program_id = Pubkey::new_from_array([0x55; 32]).to_string();
    assert_eq!(deployed.live_rules(), Ok(()));
    assert_eq!(valid().validate(), Ok(()));
    let mut incomplete = live_shaped();
    incomplete.keys.nonce_pool.clear();
    assert_eq!(incomplete.live_rules(), Err(ConfigError::LiveKeysIncomplete));
}

#[test]
fn live_config_requires_tip_accounts_per_relay() {
    let engine = ["helius_sender_fra".to_string(), "jito_fra".to_string()];
    // shadow: empty lists are the documented state of this tree
    assert_eq!(valid().validate_relays(&engine), Ok(()));
    // live: every engine relay needs a list; an absent relay block counts as empty
    let c = live_shaped();
    assert_eq!(c.validate_relays(&engine), Err(ConfigError::TipAccountsMissing { relay: "helius_sender_fra".into() }));
    let mut c = live_shaped();
    c.relays.get_mut("helius_sender_fra").unwrap().tip_accounts = vec![Pubkey::new_from_array([9; 32]).to_string()];
    assert_eq!(c.validate_relays(&engine), Err(ConfigError::TipAccountsMissing { relay: "jito_fra".into() }));
    c.relays.get_mut("jito_fra").unwrap().tip_accounts = vec![Pubkey::new_from_array([8; 32]).to_string()];
    assert_eq!(c.validate_relays(&engine), Ok(()));
    c.relays.remove("jito_fra");
    assert_eq!(c.validate_relays(&engine), Err(ConfigError::TipAccountsMissing { relay: "jito_fra".into() }));
}

/// The service lane (tipless RECLAIM / SWEEP, 2026-09-21) is the one relay allowed outside the
/// engine's list — and only under the name `landing.service_relay`; any other stray name is
/// still refused.
#[test]
fn the_service_relay_is_the_one_relay_outside_the_engine_list() {
    let engine = ["helius_sender_fra".to_string(), "jito_fra".to_string()];
    let mut c = valid();
    let mut svc = c.relays["helius_sender_fra"].clone();
    svc.tip_accounts = Vec::new();
    c.relays.insert("helius_rpc".into(), svc.clone());
    assert_eq!(c.landing.service_relay, "helius_rpc", "the default name");
    assert_eq!(c.validate_relays(&engine), Ok(()));
    c.relays.insert("stray".into(), svc);
    assert_eq!(c.validate_relays(&engine), Err(ConfigError::RelayNotInEngine { relay: "stray".into() }));
}

/// The burst's relays (2026-09-30): a regional Sender lane or a bundle relay the engine's
/// `landing.burst` may use passes `validate_relays_with`, and the new keys parse, default and
/// are bounded (`landing.burst_buys` is off unless set; `slot_leaders_limit` inside the RPC's cap).
#[test]
fn burst_relays_are_allowed_beside_the_engine_list_and_the_keys_are_bounded() {
    let engine = ["helius_sender_fra".to_string(), "jito_fra".to_string()];
    let mut c = valid();
    let mut tyo = c.relays["helius_sender_fra"].clone();
    tyo.tip_accounts = Vec::new();
    c.relays.insert("helius_sender_tyo".into(), tyo);
    assert_eq!(c.validate_relays(&engine), Err(ConfigError::RelayNotInEngine { relay: "helius_sender_tyo".into() }));
    assert_eq!(c.validate_relays_with(&engine, &["helius_sender_tyo".into(), "node1_fra".into()]), Ok(()));
    assert!(!c.landing.burst_buys, "off unless set");
    assert_eq!((c.landing.leader_slot_offset, c.landing.slot_leaders_refresh_s, c.landing.slot_leaders_limit), (1, 30, 200));
    assert!(c.landing.leader_map_path.is_none());
    // step 3B, corrected by the 2026-09-30 review: buys AND sells legacy by default (v1 is
    // opt-in, gated per relay on `accepts_v1`), the estimate poll at 2 s; v0 cannot be named
    assert_eq!((c.landing.envelope, c.landing.sell_envelope, c.landing.fee_estimate_poll_ms), (Envelope::Legacy, Envelope::Legacy, 2_000));
    assert_eq!(c.landing.envelope.kind(), crate::types::EnvelopeKind::Legacy);
    assert!(c.relays.values().all(|r| r.accepts_v1.is_none() && r.accepts_v1_source.is_none()), "no relay's v1 acceptance is recorded until the box's probe");
    let recorded = valid_json().replace(r#""jito_fra": { "tip_accounts": [] }"#, r#""jito_fra": { "tip_accounts": [], "accepts_v1": true, "accepts_v1_source": "probe" }"#);
    let cr = Config::parse(&recorded).expect("the keys parse");
    assert_eq!((cr.relays["jito_fra"].accepts_v1, cr.relays["jito_fra"].accepts_v1_source.as_deref()), (Some(true), Some("probe")));
    let v0 = valid_json().replace("\"relays\":", "\"landing\": { \"envelope\": \"v0\" },\n  \"relays\":");
    assert!(Config::parse(&v0).is_err(), "v0 is not an envelope the config can select");
    let legacy = valid_json().replace("\"relays\":", "\"landing\": { \"envelope\": \"legacy\", \"sell_envelope\": \"v1\", \"fee_estimate_poll_ms\": 499 },\n  \"relays\":");
    assert!(matches!(Config::parse(&legacy).expect("parses").validate(), Err(ConfigError::Range { field: "landing.fee_estimate_poll_ms", .. })));
    let legacy = valid_json().replace("\"relays\":", "\"landing\": { \"envelope\": \"legacy\", \"sell_envelope\": \"v1\", \"fee_estimate_poll_ms\": 500 },\n  \"relays\":");
    let c2 = Config::parse(&legacy).expect("parses");
    assert_eq!((c2.landing.envelope, c2.landing.sell_envelope), (Envelope::Legacy, Envelope::V1));
    let mut text = valid_json();
    text = text.replace("\"relays\":", "\"landing\": { \"burst_buys\": true, \"leader_map_path\": \"bot/out/leader_regions.json\", \"leader_slot_offset\": 2, \"slot_leaders_refresh_s\": 20, \"slot_leaders_limit\": 400 },\n  \"relays\":");
    let c = Config::parse(&text).unwrap();
    assert_eq!(c.validate(), Ok(()));
    assert!(c.landing.burst_buys);
    assert_eq!(c.landing.leader_map_path.as_deref(), Some(std::path::Path::new("bot/out/leader_regions.json")));
    assert_eq!((c.landing.leader_slot_offset, c.landing.slot_leaders_refresh_s, c.landing.slot_leaders_limit), (2, 20, 400));
    let mut bad = c.clone();
    bad.landing.slot_leaders_limit = 5_001;
    assert_eq!(bad.validate(), Err(ConfigError::Range { field: "landing.slot_leaders_limit", rule: "must be 1..=5000 (the RPC's cap)" }));
    let mut bad = c.clone();
    bad.landing.slot_leaders_refresh_s = 4;
    assert!(matches!(bad.validate(), Err(ConfigError::Range { field: "landing.slot_leaders_refresh_s", .. })));
    let mut bad = c.clone();
    bad.landing.leader_slot_offset = 65;
    assert!(matches!(bad.validate(), Err(ConfigError::Range { field: "landing.leader_slot_offset", .. })));
    // the relay keys of the burst parse (and stay unknown-field-strict around them)
    let r: RelayCfg = serde_json::from_str(r#"{"endpoint": "https://j/api/v1/transactions", "protocol": "http_jsonrpc", "bundle_endpoint": "https://j/api/v1/bundles", "min_tip_swqos_lamports": 5000, "min_priority_fee_lamports": 5000}"#).unwrap();
    assert_eq!((r.bundle_endpoint.as_deref(), r.min_tip_swqos_lamports, r.min_priority_fee_lamports), (Some("https://j/api/v1/bundles"), Some(5_000), Some(5_000)));
    assert!(serde_json::from_str::<RelayCfg>(r#"{"bundle_url": "x"}"#).is_err(), "deny_unknown_fields still holds");
}

/// Step 3E: `landing.guard_rule` defaults to `tight`, `per_lead` parses, any other spelling is
/// refused, and the two config keys it replaces (`side_volume_from_registry`,
/// `side_volume_cap_sol`, a money rule that sat in the config) are refused by name.
#[test]
fn guard_rule_defaults_tight_and_the_old_side_volume_keys_are_refused() {
    use crate::guard_rule::GuardMode;
    let c = valid();
    assert_eq!(c.landing.guard_rule, GuardMode::Tight, "off unless set");
    assert_eq!(c.validate(), Ok(()));
    let per_lead = valid_json().replace("\"relays\":", "\"landing\": { \"guard_rule\": \"per_lead\" },\n  \"relays\":");
    let c2 = Config::parse(&per_lead).expect("parses");
    assert_eq!(c2.landing.guard_rule, GuardMode::PerLead);
    assert_eq!(c2.validate(), Ok(()), "the engine check is main's, at start");
    let tight = valid_json().replace("\"relays\":", "\"landing\": { \"guard_rule\": \"tight\" },\n  \"relays\":");
    assert_eq!(Config::parse(&tight).expect("parses").landing.guard_rule, GuardMode::Tight);
    for bad in ["\"loose\"", "\"side_only\"", "true", "1"] {
        let text = valid_json().replace("\"relays\":", &format!("\"landing\": {{ \"guard_rule\": {bad} }},\n  \"relays\":"));
        assert!(Config::parse(&text).is_err(), "{bad} is not a guard mode");
    }
    for old in ["\"side_volume_from_registry\": true", "\"side_volume_cap_sol\": 5.0"] {
        let text = valid_json().replace("\"relays\":", &format!("\"landing\": {{ {old} }},\n  \"relays\":"));
        let err = Config::parse(&text).expect_err("the old key is refused").to_string();
        assert!(err.contains("side_volume"), "{err}");
    }
}

#[test]
fn public_or_degenerate_shadow_seed_refused() {
    for bad in ["a0".repeat(32), "00".repeat(32), "ff".repeat(32)] {
        let mut c = valid();
        c.keys.shadow_seed = bad;
        assert_eq!(c.validate(), Err(ConfigError::ShadowSeedPublic));
    }
    let mut c = valid();
    c.keys.shadow_seed = generate_shadow_seed_hex();
    assert_eq!(c.validate(), Ok(()));
}

#[test]
fn output_dirs_never_under_research_or_archive() {
    for (field, path) in [
        ("paths.out_dir", "research/docs/out"),
        ("paths.log_dir", "/home/x/HFT_system/study_archive/logs"),
        ("paths.recorder_dir", "study_archive/frames"),
    ] {
        let mut c = valid();
        match field {
            "paths.out_dir" => c.paths.out_dir = path.into(),
            "paths.log_dir" => c.paths.log_dir = path.into(),
            _ => c.paths.recorder_dir = path.into(),
        }
        assert_eq!(c.validate(), Err(ConfigError::ForbiddenPath { field, path: path.into() }));
        assert_eq!(c.prepare_dirs(), Err(ConfigError::ForbiddenPath { field, path: path.into() }));
    }
    assert!(!is_forbidden_output_path(Path::new("bot/out/frames")));
    assert!(!is_forbidden_output_path(Path::new("/tmp/hft-bot/researcher")));
}

#[test]
fn keys_debug_redacts_the_seed() {
    let c = valid();
    let dbg = format!("{:?}", c.keys);
    assert!(dbg.contains("<redacted>"));
    assert!(!dbg.contains(SEED_HEX));
    let whole = format!("{c:?}");
    assert!(!whole.contains(SEED_HEX));
}

#[test]
fn non_shadow_config_refused_in_default_build() {
    let mut c = live_shaped();
    c.keys.executor_program_id = Pubkey::new_from_array([0x55; 32]).to_string();
    if crate::live_feature() {
        assert_eq!(c.validate(), Ok(()));
    } else {
        assert_eq!(c.validate(), Err(ConfigError::NonShadowInDefaultBuild));
    }
}

#[test]
fn shadow_requires_empty_hot_key_and_nonce_pool() {
    let mut c = valid();
    c.keys.hot_keypair_path = "/some/key.json".into();
    assert_eq!(c.validate(), Err(ConfigError::HotKeyInShadow));
    let mut c = valid();
    c.keys.nonce_pool = vec![Pubkey::new_from_array([1; 32]).to_string()];
    assert_eq!(c.validate(), Err(ConfigError::NoncePoolInShadow));
}

#[test]
fn tx_version_must_be_1() {
    let mut c = valid();
    c.streams.max_supported_transaction_version = 0;
    assert_eq!(c.validate(), Err(ConfigError::TxVersionNot1 { got: 0 }));
}

#[test]
fn shadow_seed_required() {
    let mut c = valid();
    c.keys.shadow_seed = String::new();
    assert_eq!(c.validate(), Err(ConfigError::ShadowSeedInvalid));
    c.keys.shadow_seed = "zz".repeat(32);
    assert_eq!(c.validate(), Err(ConfigError::ShadowSeedInvalid));
    let s = generate_shadow_seed_hex();
    assert_eq!(s.len(), 64);
    assert!(parse_hex32(&s).is_some());
    assert_ne!(generate_shadow_seed_hex(), s);
}

#[test]
fn relays_must_be_in_engine_list() {
    let mut c = valid();
    c.relays.insert("node1".into(), RelayCfg::default());
    assert_eq!(
        c.validate_relays(&["helius_sender_fra".into(), "jito_fra".into()]),
        Err(ConfigError::RelayNotInEngine { relay: "node1".into() })
    );
    let mut c = valid();
    c.relays.get_mut("jito_fra").unwrap().tip_accounts = vec!["not-a-key".into()];
    assert!(matches!(c.validate(), Err(ConfigError::BadPubkey { .. })));
}

#[test]
fn risk_block_absent_is_fatal_and_unknown_keys_refused() {
    let text = valid_json().replace(r#""risk": {"#, r#""risk_": {"#);
    assert!(Config::parse(&text).is_err(), "unknown key + missing risk");
    let text = valid_json().replace(r#""credits_per_day": 0"#, r#""credits_per_day": 0, "extra": 1"#);
    assert!(Config::parse(&text).is_err(), "unknown key in risk");
    let text = valid_json().replace(r#", "credits_per_day": 0"#, "");
    assert!(Config::parse(&text).is_err(), "a missing cap key has no default");
}

#[test]
fn effective_json_redacts_seed_and_keys() {
    let mut c = valid();
    c.streams.ws.url = "wss://mainnet.helius-rpc.com/?api-key=SECRETKEY123".into();
    let j = c.effective_json(Some("SECRETKEY123")).unwrap();
    assert!(!j.contains(SEED_HEX));
    assert!(!j.contains("SECRETKEY123"));
    assert!(j.contains("api-key=<redacted>"));
    assert!(j.contains(r#""shadow_seed": "<redacted>""#));
}

#[test]
fn redact_covers_query_and_value() {
    assert_eq!(redact("wss://h/?api-key=abc123&x=1", None), "wss://h/?api-key=<redacted>&x=1");
    assert_eq!(redact("error: key abc123 refused", Some("abc123")), "error: key <redacted> refused");
    assert_eq!(redact("x-token=tok end", None), "x-token=<redacted> end");
    assert_eq!(redact("nothing here", Some("")), "nothing here");
    assert_eq!(redact("api-key=<redacted>", None), "api-key=<redacted>");
}

#[test]
fn env_file_parser_reads_only_the_key() {
    let dir = std::env::temp_dir().join(format!("hft-bot-config-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(".env");
    std::fs::write(&p, "# comment\nRUST_LOG=info\nexport HELIUS_API_KEY=\"k-1234\"\n").unwrap();
    assert_eq!(key_from_env_file(&p), Some("k-1234".into()));
    std::fs::write(&p, "RUST_LOG=info\n").unwrap();
    assert_eq!(key_from_env_file(&p), None);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(format!("{:?}", ApiKey("s".into())), "ApiKey(<redacted>)");
    assert_eq!(ApiKey("s".into()).to_string(), "<redacted>");
}

#[test]
fn ranges() {
    let mut c = valid();
    c.landing.nonce_pool_size = 0;
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "landing.nonce_pool_size", .. })));
    let mut c = valid();
    c.streams.silence_reconnect_s = 1;
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "streams.silence_reconnect_s", .. })));
}

#[test]
fn config_with_node1_key_is_refused() {
    // node1's Tx Stream left the bot on 2026-09-30 (streams are Helius-only, DECISIONS 73a): its
    // config key is not accepted-and-ignored, it is refused by name, so a config reused from the
    // 2026-09-23 hour (`bot/archive/config.node1_ab.json`) cannot start a run that silently lacks
    // a feed the operator thought was on
    let text = valid_json().replace(r#""max_supported_transaction_version": 1"#, r#""max_supported_transaction_version": 1, "node1_txstream": { "enabled": true, "bind_port": 16999 }"#);
    let err = Config::parse(&text).expect_err("the retired key must be refused");
    assert!(err.to_string().contains("node1_txstream"), "the refusal names the field: {err}");
    // every shipped config still loads without it — every `config*.json` under the crate, so
    // a new file (2026-09-30: `config.burst.json`) or a renamed field cannot slip past this
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("the crate directory")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("config") && n.ends_with(".json"))
        .collect();
    names.sort();
    assert!(names.len() >= 11, "eleven shipped configs as of 2026-09-30, found {names:?}");
    assert!(names.contains(&"config.burst.json".to_string()));
    for name in &names {
        let p = dir.join(name);
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        assert!(!text.contains("node1_txstream"), "{name} still carries the retired key");
        let c = Config::parse(&text).unwrap_or_else(|e| panic!("{name} no longer parses: {e}"));
        // 2026-09-30 review: no shipped config selects v1 (no relay's acceptance is recorded) and
        // none carries the nonce accounts closed on 2026-09-22
        assert_eq!((c.landing.envelope, c.landing.sell_envelope), (Envelope::Legacy, Envelope::Legacy), "{name} selects v1 without a recorded relay acceptance");
        assert!(c.keys.nonce_pool.is_empty(), "{name}: the nonce pool is filled on the server after create_nonces.sh (the 2026-09-22 accounts are closed)");
    }
}

/// The warm-up keys (2026-09-30, `relay/warm.rs`): the config accepts them, leaves the defaults to
/// the lane (5 s idle, 15 s TCP keep-alive, 2 s / 30 s quinn), and refuses the values that would
/// hammer a relay or make quinn's keep-alive useless.
#[test]
fn relay_warm_keys_parse_default_and_are_bounded() {
    let mut c = valid();
    let r = c.relays.get_mut("helius_sender_fra").unwrap();
    assert!(r.ping_path.is_none() && r.ping_method.is_none() && r.warm_after_ms.is_none() && r.tcp_keepalive_s.is_none() && r.quic_keep_alive_ms.is_none() && r.quic_idle_timeout_ms.is_none());
    r.ping_path = Some("/ping".into());
    r.warm_after_ms = Some(5_000);
    assert_eq!(c.validate(), Ok(()));
    c.relays.get_mut("helius_sender_fra").unwrap().warm_after_ms = Some(999);
    assert!(matches!(c.validate(), Err(ConfigError::RelayRule { key: "warm_after_ms", .. })), "under the 1 s floor");
    let mut c = valid();
    c.relays.get_mut("jito_fra").unwrap().ping_method = Some("PUT".into());
    assert!(matches!(c.validate(), Err(ConfigError::RelayRule { key: "ping_method", .. })));
    let mut c = valid();
    c.relays.get_mut("jito_fra").unwrap().ping_path = Some("ping".into());
    assert!(matches!(c.validate(), Err(ConfigError::RelayRule { key: "ping_path", .. })), "a path starts with '/'");
    let mut c = valid();
    let r = c.relays.get_mut("jito_fra").unwrap();
    r.quic_keep_alive_ms = Some(15_000);
    r.quic_idle_timeout_ms = Some(30_000);
    assert!(matches!(c.validate(), Err(ConfigError::RelayRule { key: "quic_keep_alive_ms", .. })), "a keep-alive at half the idle timeout is refused");
    c.relays.get_mut("jito_fra").unwrap().quic_keep_alive_ms = Some(0);
    assert_eq!(c.validate(), Ok(()), "0 = off");
    c.relays.get_mut("jito_fra").unwrap().quic_idle_timeout_ms = Some(500);
    assert!(matches!(c.validate(), Err(ConfigError::RelayRule { key: "quic_idle_timeout_ms", .. })));
    // the keys parse from JSON (`deny_unknown_fields`) and the error names the relay and the key
    let text = valid_json().replace(r#""helius_sender_fra": { "tip_accounts": [] }"#, r#""helius_sender_fra": { "tip_accounts": [], "ping_path": "/ping", "ping_method": "GET", "warm_after_ms": 5000, "tcp_keepalive_s": 15, "quic_keep_alive_ms": 2000, "quic_idle_timeout_ms": 30000, "warm_connections": 3 }"#);
    assert!(text.contains("ping_path"), "the fixture's relays block was found");
    let c = Config::parse(&text).unwrap();
    assert_eq!((c.relays["helius_sender_fra"].ping_path.as_deref(), c.relays["helius_sender_fra"].warm_after_ms), (Some("/ping"), Some(5_000)));
    assert_eq!(c.relays["helius_sender_fra"].warm_connections, Some(3));
    assert_eq!(c.validate(), Ok(()));
    // 2026-10-02 (DECISIONS 88): the warm connection count and the relay threads are bounded
    let mut c = valid();
    assert!(c.relays["helius_sender_fra"].warm_connections.is_none() && c.landing.relay_threads == 1, "defaults: the lane's RELAY_WARM_CONNECTIONS_DEFAULT, one relay thread");
    c.relays.get_mut("helius_sender_fra").unwrap().warm_connections = Some(0);
    assert!(matches!(c.validate(), Err(ConfigError::RelayRule { key: "warm_connections", .. })), "0 connections warms nothing");
    c.relays.get_mut("helius_sender_fra").unwrap().warm_connections = Some(9);
    assert!(matches!(c.validate(), Err(ConfigError::RelayRule { key: "warm_connections", .. })), "over the cap of 8");
    c.relays.get_mut("helius_sender_fra").unwrap().warm_connections = Some(3);
    assert_eq!(c.validate(), Ok(()));
    c.landing.relay_threads = 0;
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "landing.relay_threads", .. })));
    c.landing.relay_threads = 17;
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "landing.relay_threads", .. })));
    c.landing.relay_threads = 4;
    assert_eq!(c.validate(), Ok(()));
    let e = ConfigError::RelayRule { relay: "x".into(), key: "warm_after_ms", rule: "r" };
    assert_eq!(e.to_string(), "relays.x.warm_after_ms: r");
}

/// The shred tier (2026-10-03, DECISIONS 91): a config written before it loads with both blocks
/// off, the shipped defaults are the safe ones (leader verification on, signer check on, pump
/// only), and every value that would open the port without a check or starve the socket is refused.
#[test]
fn shred_tier_keys_default_off_and_are_bounded() {
    let c = valid();
    let s = &c.streams.shreds;
    assert!(!s.enabled && !c.streams.preprocessed.enabled, "a config without the blocks runs without the tier");
    assert!(!c.streams.preconf.match_signer, "the pre-confirmation request is the one every earlier run sent");
    assert_eq!((s.bind.as_str(), s.verify.as_str(), s.verify_tx_signature, s.core, s.max_slots, s.recover_after_us, s.leader_refresh_s), ("0.0.0.0:20000", "leader", true, -1, 16, 1_000, 120));
    assert_eq!(s.rcvbuf_bytes, 64 << 20);
    assert_eq!(s.programs().unwrap(), vec![crate::wire::PUMP]);
    assert_eq!(c.streams.preprocessed.programs().unwrap(), vec![crate::wire::PUMP]);
    assert_eq!(c.streams.preprocessed.url, "wss://beta.helius-rpc.com");
    assert_eq!(s.verifies_leader(), Ok(true));

    // the blocks parse from JSON, unknown keys are refused, and the values are read back
    let text = valid_json().replace(
        r#""max_supported_transaction_version": 1"#,
        r#""shreds": { "enabled": true, "bind": "0.0.0.0:21000", "allowed_sources": ["64.130.50.1"], "verify": "leader", "require_programs": ["pump", "pamm", "pump"], "wallets_only": true, "core": 3, "recover_after_us": 0, "shred_version": 50093 },
           "preprocessed": { "enabled": true, "require_programs": ["pump"], "classes": ["hot"] },
           "max_supported_transaction_version": 1"#,
    );
    assert!(text.contains("21000"), "the fixture's streams block was found");
    let c = Config::parse(&text).unwrap();
    assert_eq!(c.validate(), Ok(()));
    let s = &c.streams.shreds;
    assert_eq!(s.bind_addr().unwrap(), "0.0.0.0:21000".parse().unwrap());
    assert_eq!(s.sources().unwrap(), vec!["64.130.50.1".parse::<std::net::IpAddr>().unwrap()]);
    assert_eq!(s.programs().unwrap(), vec![crate::wire::PUMP, crate::wire::PAMM], "a repeated program is kept once, in the config's order");
    assert!(s.wallets_only && s.core == 3 && s.recover_after_us == 0 && s.shred_version == 50_093);
    assert!(c.streams.preprocessed.enabled && c.streams.preprocessed.classes == vec!["hot".to_string()]);
    assert!(Config::parse(&text.replace(r#""wallets_only": true"#, r#""wallets_only": true, "decode": "helius""#)).is_err(), "an unknown key in the block is refused");
    let text = valid_json().replace(r#""preconf": { "enabled": false, "#, r#""preconf": { "enabled": false, "match_signer": true, "#);
    assert!(Config::parse(&text).unwrap().streams.preconf.match_signer);

    // the bounds — checked even while the tier is off, so turning it on later cannot surprise
    let bad = |f: &dyn Fn(&mut Config), field: &'static str| {
        let mut c = valid();
        f(&mut c);
        match c.validate() {
            Err(ConfigError::Range { field: got, .. }) => assert_eq!(got, field),
            other => panic!("{field}: expected a range error, got {other:?}"),
        }
    };
    bad(&|c| c.streams.shreds.bind = "20000".into(), "streams.shreds.bind");
    bad(&|c| c.streams.shreds.allowed_sources = vec!["helius.dev".into()], "streams.shreds.allowed_sources");
    bad(&|c| c.streams.shreds.verify = "none".into(), "streams.shreds.verify");
    bad(&|c| c.streams.shreds.max_slots = 1, "streams.shreds.max_slots");
    bad(&|c| c.streams.shreds.max_slots = 513, "streams.shreds.max_slots");
    bad(&|c| c.streams.shreds.rcvbuf_bytes = 65_536, "streams.shreds.rcvbuf_bytes");
    bad(&|c| c.streams.shreds.leader_refresh_s = 5, "streams.shreds.leader_refresh_s");
    bad(&|c| c.streams.shreds.leader_refresh_s = 901, "streams.shreds.leader_refresh_s");
    bad(&|c| c.streams.shreds.recover_after_us = 1_000_001, "streams.shreds.recover_after_us");
    bad(
        &|c| {
            c.streams.preprocessed.enabled = true;
            c.streams.preprocessed.url = " ".into();
        },
        "streams.preprocessed.url",
    );
    // the receive thread never shares the decision thread's core
    bad(
        &|c| {
            c.ops.hot_core = 3;
            c.streams.shreds.enabled = true;
            c.streams.shreds.core = 3;
        },
        "streams.shreds.core",
    );
    let mut c = valid();
    c.ops.hot_core = 3;
    c.streams.shreds.enabled = true;
    c.streams.shreds.core = 2;
    assert_eq!(c.validate(), Ok(()));
    // the outcome rule: off by default, bounded, and never on a config that sends
    let c = valid();
    assert!(!c.streams.act_without_outcome && c.streams.unconfirmed_suspend_slots == 2_250);
    let mut c = valid();
    c.streams.act_without_outcome = true;
    assert_eq!(c.validate(), Ok(()), "a shadow run may measure it");
    bad(&|c| c.streams.unconfirmed_suspend_slots = 0, "streams.unconfirmed_suspend_slots");
    let mut c = live_shaped();
    c.keys.executor_program_id = Pubkey::new_from_array([0x55; 32]).to_string();
    assert_eq!(c.live_rules(), Ok(()));
    c.streams.act_without_outcome = true;
    assert!(matches!(c.live_rules(), Err(ConfigError::Range { field: "streams.act_without_outcome", .. })), "{:?}", c.live_rules());
    if crate::live_feature() {
        assert!(matches!(c.validate(), Err(ConfigError::Range { field: "streams.act_without_outcome", .. })), "{:?}", c.validate());
    }
    let text = valid_json().replace(r#""max_supported_transaction_version": 1"#, r#""act_without_outcome": true, "unconfirmed_suspend_slots": 500, "max_supported_transaction_version": 1"#);
    let c = Config::parse(&text).unwrap();
    assert!(c.streams.act_without_outcome && c.streams.unconfirmed_suspend_slots == 500);
    // DECISIONS 91(n): the trigger feeds carry only what the bot acts on — the buy and launch
    // markers by name, an exclude list, and the any-of list only beside the signer filter
    let c = valid();
    assert!(c.streams.preconf.require_any.is_empty() && c.streams.preconf.exclude.is_empty() && c.streams.preprocessed.exclude.is_empty(), "off unless asked");
    assert_eq!((c.streams.mute_after_unconfirmed, c.streams.mute_window_slots), (100, 225), "a rate: spam, not a run of failures");
    let mut c = valid();
    c.streams.preconf.match_signer = true;
    c.streams.preconf.require_programs = vec!["pump".into()];
    c.streams.preconf.require_any = vec!["pump_buy".into(), "pump_create".into()];
    c.streams.preconf.exclude = vec!["DhpyNWkdxFh3DRPsBrwRwrK3TYC5t7Q4arnSvf3t84HY".into()];
    assert_eq!(c.validate(), Ok(()));
    let (req, any, exc) = c.streams.preconf.preconf_filters().unwrap();
    assert_eq!(req, vec![crate::wire::PUMP]);
    assert_eq!(any, vec![crate::wire::PUMP_GLOBAL_VOLUME_ACCUMULATOR, crate::wire::PUMP_MINT_AUTHORITY]);
    assert_eq!(exc[0].to_string(), "DhpyNWkdxFh3DRPsBrwRwrK3TYC5t7Q4arnSvf3t84HY");
    c.streams.preconf.match_signer = false;
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "streams.preconf.require_any", .. })), "the list would take accountInclude");
    let mut c = valid();
    c.streams.preconf.exclude = vec!["routers".into()];
    assert!(matches!(c.validate(), Err(ConfigError::BadPubkey { .. })), "an unknown name is refused, never dropped");
    let mut c = valid();
    c.streams.preconf.require_programs = vec!["pumpfun".into()];
    assert!(matches!(c.validate(), Err(ConfigError::BadPubkey { .. })), "the old reader dropped it silently and widened the feed");
    let mut c = valid();
    c.streams.preprocessed.exclude = vec!["nope".into()];
    assert!(matches!(c.validate(), Err(ConfigError::BadPubkey { .. })));
    let mut c = valid();
    c.streams.shreds.exclude = vec!["DhpyNWkdxFh3DRPsBrwRwrK3TYC5t7Q4arnSvf3t84HY".into()];
    assert_eq!(c.validate(), Ok(()));
    assert_eq!(c.streams.shreds.excluded().unwrap()[0].to_string(), "DhpyNWkdxFh3DRPsBrwRwrK3TYC5t7Q4arnSvf3t84HY");
    c.streams.shreds.exclude = vec!["bots".into()];
    assert!(matches!(c.validate(), Err(ConfigError::BadPubkey { .. })), "checked even while the raw feed is off");
    bad(&|c| c.streams.mute_after_unconfirmed = 100_001, "streams.mute_after_unconfirmed");
    bad(&|c| c.streams.mute_window_slots = 0, "streams.mute_window_slots");
    let text = valid_json().replace(r#""preconf": { "enabled": false, "#, r#""preconf": { "enabled": false, "match_signer": true, "require_any": ["pump_buy", "pump_create"], "exclude": ["fbA4qhy6Wsc8fXdGA7LBio4KHtPQyzsCDoCW9QcNaty"], "#);
    let c = Config::parse(&text).unwrap();
    assert_eq!((c.streams.preconf.require_any.len(), c.streams.preconf.exclude.len()), (2, 1));
    assert_eq!(c.validate(), Ok(()));
    // an unknown program name would silently narrow or widen a feed
    let mut c = valid();
    c.streams.shreds.require_programs = vec!["raydium".into()];
    assert!(matches!(c.validate(), Err(ConfigError::BadPubkey { .. })));
    let mut c = valid();
    c.streams.preprocessed.require_programs = vec!["not-a-key".into()];
    assert!(matches!(c.validate(), Err(ConfigError::BadPubkey { .. })));
}
