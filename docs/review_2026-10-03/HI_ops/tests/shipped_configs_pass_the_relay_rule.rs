// Proposed test (review 2026-10-03, HI_ops). Belongs in bot/src/config_tests.rs (module `config::tests`, which has
// `use super::*;`). Run: `cargo test --features laserstream,live --lib shipped_configs_pass_the_relay_rule`.
//
// What it shows: `check-config` (main.rs check_config) and `start_run_mode` (main.rs:240) both run
// `validate_relays_with(engine landing.relays, burst relay names)`; a config relay that is in neither — and is not
// `landing.service_relay` — is refused with RelayNotInEngine. No existing test runs this rule over the shipped
// configs (config_tests.rs `config_with_node1_key_is_refused` only parses them), and bot/config.burst.json carries
// three bloXroute relays (bloxroute_ny, bloxroute_tokyo, bloxroute_uk) that no burst path uses
// (engine FINAL_MATH_ENGINE_L1.json landing.burst.buy: 35 paths, bloXroute only germany/global/amsterdam).
// Expected TODAY: FAILS on config.burst.json with "relays.bloxroute_ny is not in the engine's landing.relays".
// After the fix (drop the three relays from config.burst.json, or give them burst paths): passes.

#[test]
fn shipped_configs_pass_the_relay_rule() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let tree = crate_dir.parent().expect("HFT_system");
    let mut names: Vec<String> = std::fs::read_dir(crate_dir)
        .expect("the crate directory")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("config") && n.ends_with(".json"))
        .collect();
    names.sort();
    let mut failures = Vec::new();
    for name in &names {
        let c = Config::load(&crate_dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        // config paths are relative to HFT_system (the service's WorkingDirectory)
        let engine = tree.join(&c.paths.engine_json);
        let Some(relays) = read_engine_relays(&engine) else {
            continue; // an engine outside the tree (research/…) on a machine without it: nothing to check
        };
        let burst = read_engine_burst_relays(&engine);
        if let Err(e) = c.validate_relays_with(&relays, &burst) {
            failures.push(format!("{name}: {e}"));
        }
    }
    assert!(failures.is_empty(), "shipped configs that check-config and the run refuse: {failures:?}");
}
