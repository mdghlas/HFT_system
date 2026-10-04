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
    // the outcome rule: off by default, bounded, and allowed on a config that sends since
    // 2026-10-04 (DECISIONS 98; it was refused there under 91(m))
    let c = valid();
    assert!(!c.streams.act_without_outcome.any() && c.streams.unconfirmed_suspend_slots == 2_250);
    let mut c = valid();
    c.streams.act_without_outcome = true.into();
    assert_eq!(c.validate(), Ok(()), "a shadow run may measure it");
    bad(&|c| c.streams.unconfirmed_suspend_slots = 0, "streams.unconfirmed_suspend_slots");
    let mut c = live_shaped();
    c.keys.executor_program_id = Pubkey::new_from_array([0x55; 32]).to_string();
    assert_eq!(c.live_rules(), Ok(()));
    c.streams.act_without_outcome = true.into();
    assert_eq!(c.live_rules(), Ok(()), "DECISIONS 98: every cell may act on a config that sends");
    let text = valid_json().replace(r#""max_supported_transaction_version": 1"#, r#""act_without_outcome": true, "unconfirmed_suspend_slots": 500, "max_supported_transaction_version": 1"#);
    let c = Config::parse(&text).unwrap();
    assert!(c.streams.act_without_outcome == ActWithoutOutcome::All(true) && c.streams.unconfirmed_suspend_slots == 500, "the bool of every config written so far loads as it did");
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

/// Every shipped config passes the relay rule `check-config` and a run apply (2026-10-03 review,
/// HI-2): `config.burst.json` carried three bloXroute relays that no burst path of its engine
/// uses, and was refused at start by name — found only by running the rule over the files.
#[test]
fn shipped_configs_pass_the_relay_rule() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let tree = crate_dir.parent().expect("the tree above the crate");
    let mut names: Vec<String> = std::fs::read_dir(crate_dir)
        .expect("the crate directory")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("config") && n.ends_with(".json"))
        .collect();
    names.sort();
    let mut failures = Vec::new();
    for name in &names {
        let text = std::fs::read_to_string(crate_dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let c = Config::parse(&text).unwrap_or_else(|e| panic!("{name} no longer parses: {e}"));
        // config paths are relative to the tree (the service's WorkingDirectory)
        let engine = tree.join(&c.paths.engine_json);
        let Some(relays) = read_engine_relays(&engine) else {
            continue; // an engine outside the crate (`research/…`): nothing to check here
        };
        if let Err(e) = c.validate_relays_with(&relays, &read_engine_burst_relays(&engine)) {
            failures.push(format!("{name}: {e}"));
        }
    }
    assert!(failures.is_empty(), "shipped configs that check-config and a run refuse: {failures:?}");
}

/// Review E-03 (2026-10-03) over the shipped files: no config that SENDS is under a published
/// minimum on any send kind (it would be refused at start, `Config::send_minimum_violations`), and
/// the shadow configs on engine v2 — a zero priority by design, never sent — are told so, by kind
/// and relay, instead of passing in silence (the 90 Sender copies with priority 0 of the
/// 2026-10-03 smoke runs' intents).
#[test]
fn shipped_configs_meet_the_relay_minimums_on_every_send_kind() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let tree = crate_dir.parent().expect("the tree above the crate");
    let mut names: Vec<String> = std::fs::read_dir(crate_dir)
        .expect("the crate directory")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("config") && n.ends_with(".json"))
        .collect();
    names.sort();
    let mut live_seen = 0;
    for name in &names {
        let text = std::fs::read_to_string(crate_dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let c = Config::parse(&text).unwrap_or_else(|e| panic!("{name} no longer parses: {e}"));
        let engine = crate::engine_json::EngineConfig::load(&tree.join(&c.paths.engine_json)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let v = c.send_minimum_violations(&engine.landing);
        if !c.mode.shadow {
            live_seen += 1;
            assert!(v.is_empty(), "{name} sends and would be refused at start: {v:?}");
        } else if engine.landing.priority_fee.1 == 0 && c.relays.get("helius_sender_fra").is_some_and(|r| r.min_priority_fee_lamports.is_some()) {
            // engine v2 on a config that declares Sender's minimum: `config.json`, `config.tiers.json`, …
            assert!(v.iter().any(|m| m.starts_with("SELL") && m.contains("helius_sender_fra") && m.contains("min_priority_fee_lamports")), "{name}: the zero sell priority on Sender must be said: {v:?}");
        }
    }
    assert!(live_seen >= 2, "config.live_tiers.json and config.burst.json at least: {names:?}");
    let v2 = crate::engine_json::EngineConfig::load(&tree.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
    for name in ["config.json", "config.tiers.json"] {
        let c = Config::parse(&std::fs::read_to_string(crate_dir.join(name)).unwrap()).unwrap();
        let engine = crate::engine_json::EngineConfig::load(&tree.join(&c.paths.engine_json)).unwrap();
        assert!(c.mode.shadow && !c.send_minimum_violations(&engine.landing).is_empty(), "{name}: a shadow config on engine v2 carries a zero sell priority");
        // the start-up rule: a shadow run starts and is told
        let warned = c.send_minimums_at_start(&engine.landing).unwrap_or_else(|e| panic!("{name}: a shadow config is never refused on a minimum: {e}"));
        assert!(!warned.is_empty(), "{name}");
    }
    // the start-up rule on a config that sends: the live file starts on its own engine, and the
    // same file on engine v2 (sell priority 0) is refused, naming the send kind and the relay
    let live = Config::parse(&std::fs::read_to_string(crate_dir.join("config.live_tiers.json")).unwrap()).unwrap();
    let own = crate::engine_json::EngineConfig::load(&tree.join(&live.paths.engine_json)).unwrap();
    assert_eq!(live.send_minimums_at_start(&own.landing), Ok(Vec::new()));
    let e = live.send_minimums_at_start(&v2.landing).expect_err("a live config on a zero sell priority");
    assert!(e.starts_with("send minimums: SELL on helius_sender_fra") && e.contains("min_priority_fee_lamports"), "{e}");
    // the service sends on a tip relay: refused too, RECLAIM named first and the SWEEP counted
    let mut on_sender = live.clone();
    on_sender.landing.service_relay = "helius_sender_fra".into();
    let e = on_sender.send_minimums_at_start(&own.landing).expect_err("a tipless RECLAIM through Sender");
    assert!(e.contains("RECLAIM on helius_sender_fra") && e.contains("and 1 more"), "{e}");
}

/// The two configs of the next live run and its shadow twin (2026-10-03 review, C1, HI-13): the
/// position cap inside the approved 0.01–0.05 SOL, the deployed program, a known outcome before
/// any decision, and a twin that differs from the live file in mode, keys and paths only.
#[test]
fn the_next_live_configs_carry_the_approved_size_and_a_true_shadow_twin() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let load = |name: &str| -> serde_json::Value {
        let text = std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        Config::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        serde_json::from_str(&text).unwrap()
    };
    for name in ["config.live_tiers.json", "config.burst.json"] {
        let v = load(name);
        assert_eq!(v["mode"]["shadow"], false, "{name}");
        let cap = v["risk"]["max_sol_per_position"].as_f64().unwrap();
        assert!((0.01..=0.05).contains(&cap), "{name}: {cap} SOL a position is outside the approved 0.01–0.05");
        // more than one position live since 2026-10-04 (the user, DECISIONS 96): at most 3 × the cap at risk
        assert_eq!(v["risk"]["max_open_positions"], 3, "{name}");
        assert_eq!(v["keys"]["executor_program_id"], "3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii", "{name}: the deployed program");
    }
    // DECISIONS 98 (the user, 2026-10-04): the live config acts on the first sight of every
    // trigger — all four cells by name, so the file says which; its shadow twin the same (the
    // twin check below compares everything but mode, keys and paths)
    for name in ["config.live_tiers.json", "config.shadow_live_tiers.json"] {
        let v = load(name);
        assert_eq!(
            v["streams"]["act_without_outcome"],
            serde_json::json!({"bam_preconf": {"C": true, "W": true}, "shreds": {"C": true, "W": true}}),
            "{name}: every trigger acts on its first sight"
        );
        let text = std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(Config::parse(&text).unwrap().streams.act_without_outcome.cells_on(), OutcomeCell::ALL.to_vec(), "{name}");
    }
    let (mut live, mut twin) = (load("config.live_tiers.json"), load("config.shadow_live_tiers.json"));
    assert_eq!(twin["mode"]["shadow"], true);
    assert_eq!(twin["keys"]["hot_keypair_path"], "");
    for v in [&mut live, &mut twin] {
        let o = v.as_object_mut().unwrap();
        for k in ["_comment", "mode", "paths"] {
            o.remove(k);
        }
        let keys = o["keys"].as_object_mut().unwrap();
        for k in ["_comment", "hot_keypair_path", "nonce_pool"] {
            keys.remove(k);
        }
    }
    // the engine is under `paths`: compare it apart
    assert_eq!(load("config.live_tiers.json")["paths"]["engine_json"], load("config.shadow_live_tiers.json")["paths"]["engine_json"]);
    assert_eq!(live, twin, "the shadow twin must run the live file's feeds, filters, risk, relays and landing");
}

/// Review 2026-10-03 (surface A, question 8): `streams.act_without_outcome` is a bool or the four
/// cells by name.  Every config written so far keeps loading; a shadow config may turn any cell
/// on; a config that SENDS refuses each cell that is on, naming it (DECISIONS 91(m) — the user
/// decides a cell on its shadow numbers).
#[test]
fn the_outcome_switch_loads_per_cell_and_a_config_that_sends_refuses_each_cell_by_name() {
    let with = |value: &str| valid_json().replace(r#""max_supported_transaction_version": 1"#, &format!(r#""act_without_outcome": {value}, "max_supported_transaction_version": 1"#));
    // the old forms
    assert_eq!(valid().streams.act_without_outcome, ActWithoutOutcome::All(false), "absent = off");
    assert_eq!(Config::parse(&with("false")).unwrap().streams.act_without_outcome, ActWithoutOutcome::All(false));
    assert_eq!(Config::parse(&with("true")).unwrap().streams.act_without_outcome, ActWithoutOutcome::All(true));
    // the cells by name
    let c = Config::parse(&with(r#"{"bam_preconf": {"C": false, "W": false}, "shreds": {"C": true, "W": false}}"#)).unwrap();
    assert_eq!(c.streams.act_without_outcome.cells_on(), vec![OutcomeCell::ShredC]);
    assert_eq!(c.validate(), Ok(()), "a shadow run may measure a cell");
    let c = Config::parse(&with(r#"{"bam_preconf": {"W": true}}"#)).unwrap();
    assert_eq!(c.streams.act_without_outcome.cells_on(), vec![OutcomeCell::BamW], "a cell left out is off");
    // a mistyped cell is refused, naming it — never read as "off"
    let e = Config::parse(&with(r#"{"shred": {"C": true}}"#)).unwrap_err();
    assert!(e.contains("shred"), "{e}");
    assert!(Config::parse(&with(r#"{"shreds": {"c": true}}"#)).is_err());
    // it is written back as it was read (`config_effective.json`)
    let v = serde_json::to_value(Config::parse(&with("true")).unwrap()).unwrap();
    assert_eq!(v["streams"]["act_without_outcome"], true);
    let v = serde_json::to_value(valid()).unwrap();
    assert_eq!(v["streams"]["act_without_outcome"], false);
    let v = serde_json::to_value(&c).unwrap();
    assert_eq!(v["streams"]["act_without_outcome"], serde_json::json!({"bam_preconf": {"C": false, "W": true}, "shreds": {"C": false, "W": false}}));
    // a config that sends: since DECISIONS 98 every cell is accepted, one by one and all at once
    let mut live = live_shaped();
    live.keys.executor_program_id = Pubkey::new_from_array([0x55; 32]).to_string();
    live.streams.act_without_outcome = ActWithoutOutcome::Cells(OutcomeCells::default());
    assert_eq!(live.live_rules(), Ok(()), "the cells by name, all off");
    for cell in OutcomeCell::ALL {
        let mut cells = OutcomeCells::default();
        match cell {
            OutcomeCell::BamC => cells.bam_preconf.c = true,
            OutcomeCell::BamW => cells.bam_preconf.w = true,
            OutcomeCell::ShredC => cells.shreds.c = true,
            OutcomeCell::ShredW => cells.shreds.w = true,
        }
        live.streams.act_without_outcome = ActWithoutOutcome::Cells(cells);
        assert_eq!(live.live_rules(), Ok(()), "{}: a config that sends may act without an outcome", cell.key());
    }
    assert_eq!(OutcomeCell::ShredC.field(), "streams.act_without_outcome.shreds.C");
    live.streams.act_without_outcome = ActWithoutOutcome::Cells(OutcomeCells { bam_preconf: LaneSwitch { c: true, w: true }, shreds: LaneSwitch { c: true, w: true } });
    assert_eq!(live.live_rules(), Ok(()), "all four");
}

/// Review J4 (2026-10-03): `hft-bot --version` printed `hft-bot 0.1.0` for every build.  It prints
/// the crate's version string, which names the commit and the features (`lib.rs` `BOT_VERSION`).
#[test]
fn the_cli_version_carries_the_commit_and_the_features() {
    use clap::CommandFactory;
    let v = Cli::command().render_version();
    assert_eq!(v.trim_end(), format!("hft-bot {}", crate::BOT_VERSION));
    assert!(v.contains("(commit ") && v.contains(crate::GIT_COMMIT) && v.contains("features "), "{v:?}");
    assert!(!crate::GIT_COMMIT.is_empty() && !crate::BUILD_FEATURES.is_empty());
}

/// 2026-10-04: `hft-bot probe-lanes` — the stale-nonce lane probe (`relay/probe.rs`).  The
/// subcommand is on the command line of every build (a build without `live` answers that it
/// cannot send), its flags parse as the runbook writes them, `--yes` is off unless given, and
/// `--help` says what it does, that it costs no SOL, and what each exit code means.
#[test]
fn the_cli_carries_probe_lanes_with_its_flags_and_help() {
    use clap::CommandFactory;
    let cli = Cli::try_parse_from(["hft-bot", "--config", "bot/config.live_tiers.json", "probe-lanes", "--mint", "DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump"]).unwrap();
    assert_eq!(cli.config, PathBuf::from("bot/config.live_tiers.json"));
    match cli.cmd {
        Some(Cmd::ProbeLanes { mint, nonce_account, lanes, envelopes, out, yes }) => {
            assert_eq!(mint, "DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump");
            assert_eq!((nonce_account, lanes.len(), yes), (None, 0, false), "a dry run of every lane unless told otherwise");
            assert_eq!(envelopes, vec!["legacy".to_string(), "v1".to_string()], "both envelopes by default");
            assert_eq!(out, PathBuf::from("bot/out_probe_lanes"));
        }
        other => panic!("{other:?}"),
    }
    let cli = Cli::try_parse_from(["hft-bot", "probe-lanes", "--mint", "M", "--nonce-account", "N", "--lanes", "node1_fra,jito_fra/bundle", "--envelopes", "v1", "--out", "/tmp/p", "--yes"]).unwrap();
    match cli.cmd {
        Some(Cmd::ProbeLanes { nonce_account, lanes, envelopes, out, yes, .. }) => {
            assert_eq!(nonce_account.as_deref(), Some("N"));
            assert_eq!(lanes, vec!["node1_fra".to_string(), "jito_fra/bundle".to_string()]);
            assert_eq!((envelopes, out, yes), (vec!["v1".to_string()], PathBuf::from("/tmp/p"), true));
        }
        other => panic!("{other:?}"),
    }
    assert!(Cli::try_parse_from(["hft-bot", "probe-lanes"]).is_err(), "--mint is required");
    // `hft-bot --help` lists it with what it is; `hft-bot probe-lanes --help` is the usage text
    let top = Cli::command().render_long_help().to_string();
    assert!(top.contains("probe-lanes") && top.contains("stale-nonce lane probe") && top.contains("no SOL"), "{top}");
    let mut cmd = Cli::command();
    let sub = cmd.find_subcommand_mut("probe-lanes").expect("the subcommand").render_long_help().to_string();
    for word in ["--mint", "--nonce-account", "--lanes", "--envelopes", "--out", "--yes", "Exit codes", "refused_after_parse", "nothing sent", "can never hold", "accepts_v1", "KILL"] {
        assert!(sub.contains(word), "the help does not say {word:?}:\n{sub}");
    }
    for code in ["0 every lane", "1 at least one lane failed", "3 a safety check refused", "4 ALARM"] {
        assert!(sub.contains(code), "the help does not explain exit {code:?}:\n{sub}");
    }
}

// ================================================================== review batch 8b (2026-10-04): more than one open position

/// Item 5: each BUY in flight holds a nonce account until the chain rules on it, and
/// `risk.max_open_positions` buys can be in flight at once — so a live config carries at least
/// that many nonce accounts.  With the cap at 1 the pool's own floor of two covered it; with 3 a
/// pool of two made the third trigger a `no_nonce` skip.  Refused where every live rule is (the
/// start, `check-config`, the lane probe), naming both numbers.
#[test]
fn a_live_config_needs_a_nonce_account_for_every_open_position() {
    let third = Pubkey::new_from_array([3; 32]).to_string();
    let mut c = live_shaped(); // two nonce accounts
    c.keys.executor_program_id = Pubkey::new_from_array([0x55; 32]).to_string();
    c.risk.max_open_positions = 2;
    assert_eq!(c.live_rules(), Ok(()), "two accounts for two positions");
    c.risk.max_open_positions = 3;
    assert_eq!(c.live_rules(), Err(ConfigError::NoncePoolBelowPositions { nonces: 2, positions: 3 }));
    let text = c.live_rules().unwrap_err().to_string();
    assert!(text.contains("2 nonce accounts") && text.contains("risk.max_open_positions is 3"), "the refusal names both numbers: {text}");
    if crate::live_feature() {
        assert_eq!(c.validate(), Err(ConfigError::NoncePoolBelowPositions { nonces: 2, positions: 3 }), "what the start and check-config run");
    }
    c.keys.nonce_pool.push(third.clone());
    assert_eq!(c.live_rules(), Ok(()), "three accounts for three positions");
    // the shipped three-position configs, filled on the box as the runbook says: two accounts
    // are refused, three pass
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in ["config.live_tiers.json", "config.burst.json"] {
        let mut live = Config::parse(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap();
        assert_eq!(live.risk.max_open_positions, 3, "{name}");
        live.keys.nonce_pool = vec![Pubkey::new_from_array([1; 32]).to_string(), Pubkey::new_from_array([2; 32]).to_string()];
        assert_eq!(live.live_rules(), Err(ConfigError::NoncePoolBelowPositions { nonces: 2, positions: 3 }), "{name}");
        live.keys.nonce_pool.push(third.clone());
        assert_eq!(live.live_rules(), Ok(()), "{name}");
    }
    // a shadow config has no pool and no such rule
    let mut shadow = valid();
    shadow.risk.max_open_positions = 4;
    assert_eq!(shadow.validate(), Ok(()));
}

/// Item 3: `risk.max_positions_per_mint` — the most positions of ours on one coin (open, selling
/// or a BUY in flight) — is a number in the risk block: 1 when the file does not say, within
/// 1..=`max_open_positions`, and written out in the three-position configs.
#[test]
fn positions_per_mint_defaults_to_one_and_stays_within_the_position_cap() {
    let c = valid();
    assert_eq!(c.risk.max_positions_per_mint, 1, "a file without the key: one position per coin");
    assert_eq!(c.validate(), Ok(()), "the default stands beside a closed position cap (0)");
    let text = valid_json().replace(r#""credits_per_day": 0 }"#, r#""credits_per_day": 0, "max_positions_per_mint": 2 }"#);
    let mut c = Config::parse(&text).expect("the key is read from the risk block");
    assert_eq!(c.risk.max_positions_per_mint, 2);
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "risk.max_positions_per_mint", .. })), "2 a coin against a position cap of 0: {:?}", c.validate());
    c.risk.max_open_positions = 3;
    for ok in 1..=3 {
        c.risk.max_positions_per_mint = ok;
        assert_eq!(c.validate(), Ok(()), "{ok} of 3");
    }
    for bad in [0, 4] {
        c.risk.max_positions_per_mint = bad;
        assert!(matches!(c.validate(), Err(ConfigError::Range { field: "risk.max_positions_per_mint", .. })), "{bad} of 3: {:?}", c.validate());
    }
    // every shipped config runs one position per coin; the three-position ones say so in the file
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for e in std::fs::read_dir(dir).expect("the crate directory").filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("config") && name.ends_with(".json")) {
            continue;
        }
        let c = Config::parse(&std::fs::read_to_string(e.path()).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(c.risk.max_positions_per_mint, 1, "{name}");
    }
    for name in ["config.live_tiers.json", "config.shadow_live_tiers.json", "config.burst.json"] {
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap();
        assert_eq!((raw["risk"]["max_open_positions"].as_u64(), raw["risk"]["max_positions_per_mint"].as_u64()), (Some(3), Some(1)), "{name}: three positions, one a coin, both written in the risk block");
    }
}

// ---------------------------------------------------------------- review batch 9 (2026-10-04)
//
// `docs/review_2026-10-03/fixes/batch9_arms.md`: a switch per paper-arm family, each ON when the
// file does not say (`docs/TUI_SPEC.md` §2.1, "Shadow arms beside the live run").

/// `paper.arms.study` (the ten of SPEC §8.3), `paper.arms.target` (the reversed target's
/// seventeen) and `paper.late_default` (the paper copies of refused triggers): all on by
/// default, read from the file, refused under a mistyped key.  The target's arms and the
/// late-default copies are both read against the study arms, so neither runs without them; all
/// three off is a run with no paper arm, which is allowed.  Every shipped config keeps loading,
/// with every switch on.
#[test]
fn paper_switches_default_on_and_the_two_dependent_ones_need_the_study_arms() {
    let c = valid();
    assert_eq!(c.paper, PaperCfg { arms: PaperArms { study: true, target: true }, late_default: true, age_out: true }, "a file without the block: everything on");
    assert_eq!(c.paper, PaperCfg::default());
    assert_eq!(c.validate(), Ok(()));
    assert_eq!(c.paper.arm_switches(), crate::paper::ArmSwitches { study: true, target: true });
    assert!(c.paper.summary().contains("27 arms"), "{}", c.paper.summary());
    let with = |block: &str| valid_json().replace(r#""mode": { "shadow": true },"#, &format!(r#""mode": {{ "shadow": true }}, "paper": {block},"#));
    // each key alone, the others keep their default
    let c = Config::parse(&with(r#"{ "arms": { "target": false } }"#)).expect("one key");
    assert_eq!(c.paper, PaperCfg { arms: PaperArms { study: true, target: false }, late_default: true, age_out: true });
    assert_eq!(c.validate(), Ok(()));
    assert!(c.paper.summary().contains("10 arms") && c.paper.summary().contains("the target's arms off"), "{}", c.paper.summary());
    let c = Config::parse(&with(r#"{ "late_default": false }"#)).expect("one key");
    assert_eq!(c.paper, PaperCfg { arms: PaperArms { study: true, target: true }, late_default: false, age_out: true });
    assert_eq!(c.validate(), Ok(()));
    // everything off: no paper arm at all — allowed (review batch 10: `age_out` is the fourth
    // switch that needs the study arms, so "everything off" names it too)
    let c = Config::parse(&with(r#"{ "arms": { "study": false, "target": false }, "late_default": false, "age_out": false }"#)).expect("all four");
    assert_eq!(c.validate(), Ok(()));
    assert!(!c.paper.arm_switches().any());
    assert!(c.paper.summary().contains("no paper position is opened"), "{}", c.paper.summary());
    // the target's arms without the study arms: refused, naming the key
    let c = Config::parse(&with(r#"{ "arms": { "study": false }, "late_default": false }"#)).expect("parses");
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "paper.arms.target", .. })), "{:?}", c.validate());
    assert!(c.validate().unwrap_err().to_string().contains("paper.arms.study"));
    // the late-default copies without the study arms: refused, naming the key
    let c = Config::parse(&with(r#"{ "arms": { "study": false, "target": false } }"#)).expect("parses");
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "paper.late_default", .. })), "{:?}", c.validate());
    // a mistyped key is an error, not a silent default
    for bad in [r#"{ "arms": { "his": false } }"#, r#"{ "late": false }"#, r#"{ "arms": { "target": "no" } }"#] {
        assert!(Config::parse(&with(bad)).is_err(), "{bad}");
    }
    // every shipped config loads and runs every paper arm; none of them writes the block
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seen = 0;
    for e in std::fs::read_dir(dir).expect("the crate directory").filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("config") && name.ends_with(".json")) {
            continue;
        }
        let c = Config::parse(&std::fs::read_to_string(e.path()).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(c.paper, PaperCfg::default(), "{name}");
        seen += 1;
    }
    assert!(seen >= 11, "the shipped configs: {seen}");
}

// ---------------------------------------------------------------- review batch 10 (2026-10-04)
//
// `docs/review_2026-10-03/fixes/batch10_age_out.md`: `paper.age_out`, the paper copies of
// lane-W triggers skipped only for the coin's age (study 22 addendum I, DECISIONS 97(a)).

/// `paper.age_out` is ON when the file does not say, read from the file, refused under a
/// mistyped key, and — the rule of `paper.late_default` — needs `paper.arms.study` (its rows
/// are read on the flip, a study arm).  The summary line `check-config` and the start print
/// names it either way.  Every shipped config keeps loading, with the switch on.
#[test]
fn paper_age_out_defaults_on_needs_the_study_arms_and_is_named() {
    let c = valid();
    assert!(c.paper.age_out, "a file without the block: on");
    assert_eq!(c.validate(), Ok(()));
    let s = c.paper.summary();
    assert!(s.contains("copies of lane-W triggers skipped only for the coin's age on (paper.age_out)"), "{s}");
    assert!(s.contains("27 arms on every acted trigger at 1 and 3 SOL, on each age-out copy, and on each of our own landed buys in a live run"), "{s}");
    let with = |block: &str| valid_json().replace(r#""mode": { "shadow": true },"#, &format!(r#""mode": {{ "shadow": true }}, "paper": {block},"#));
    // the key alone: the other three keep their default
    let c = Config::parse(&with(r#"{ "age_out": false }"#)).expect("one key");
    assert_eq!(c.paper, PaperCfg { arms: PaperArms { study: true, target: true }, late_default: true, age_out: false });
    assert_eq!(c.validate(), Ok(()));
    let s = c.paper.summary();
    assert!(s.contains("skipped only for the coin's age off (paper.age_out)") && !s.contains("age-out copy"), "{s}");
    assert!(s.contains("27 arms on every acted trigger at 1 and 3 SOL, and on each of our own landed buys in a live run"), "{s}");
    // with the target's arms off it stays on: the ten value its rows
    let c = Config::parse(&with(r#"{ "arms": { "target": false } }"#)).expect("parses");
    assert!(c.paper.age_out && c.validate() == Ok(()));
    assert!(c.paper.summary().contains("10 arms") && c.paper.summary().contains("age on (paper.age_out)"), "{}", c.paper.summary());
    // without the study arms: refused, naming the key and what it needs
    let c = Config::parse(&with(r#"{ "arms": { "study": false, "target": false }, "late_default": false }"#)).expect("parses");
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "paper.age_out", .. })), "{:?}", c.validate());
    assert!(c.validate().unwrap_err().to_string().contains("paper.arms.study"));
    let c = Config::parse(&with(r#"{ "arms": { "study": false, "target": false }, "late_default": false, "age_out": true }"#)).expect("parses");
    assert!(matches!(c.validate(), Err(ConfigError::Range { field: "paper.age_out", .. })), "{:?}", c.validate());
    // every paper family off: allowed, and the line says so
    let c = Config::parse(&with(r#"{ "arms": { "study": false, "target": false }, "late_default": false, "age_out": false }"#)).expect("all four");
    assert_eq!(c.validate(), Ok(()));
    let s = c.paper.summary();
    assert!(s.contains("no paper position is opened") && s.contains("age off (paper.age_out)"), "{s}");
    // a mistyped key is an error, not a silent default
    for bad in [r#"{ "ageout": false }"#, r#"{ "age_out": "no" }"#, r#"{ "arms": { "age_out": false } }"#] {
        assert!(Config::parse(&with(bad)).is_err(), "{bad}");
    }
    // every shipped config loads with the switch on; none of them writes the block
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seen = 0;
    for e in std::fs::read_dir(dir).expect("the crate directory").filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("config") && name.ends_with(".json")) {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).unwrap();
        let c = Config::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(c.paper.age_out && c.paper == PaperCfg::default(), "{name}");
        assert!(serde_json::from_str::<serde_json::Value>(&text).unwrap().get("paper").is_none(), "{name}: no shipped config writes the block");
        seen += 1;
    }
    assert!(seen >= 11, "the shipped configs: {seen}");
}
