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
