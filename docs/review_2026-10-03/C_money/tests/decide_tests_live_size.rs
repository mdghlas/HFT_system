// Review C (2026-10-03). Append inside `mod tests` of bot/src/decide.rs (uses its helpers `pk`,
// `list_of`, `curve`, `trigger`, `Fx`). Expected today: FAILS — the live config + live engine size
// a lane-W hot copy at 1 SOL (the engine's 1.0, capped at config.burst.json's 1.0), not the
// approved 0.01–0.05 SOL (docs/NEXT_SESSION.md:70, :273). Passes with patches/02_burst_position_cap_0.01.diff.
#[test]
fn review_c_live_config_sizes_at_the_approved_landing_test_size() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_L1.json")).expect("L1");
    let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("bot/config.burst.json")).expect("burst")).expect("json");
    let cfg_risk: crate::config::Risk = serde_json::from_value(cfg["risk"].clone()).expect("risk block");
    let f = Fx { engine, list: list_of(&[(pk(4), Role2::Wallet, "hot", None)]), curve: curve() };
    let mut ctx = f.ctx(false);
    // a learning-size hot key of 2 SOL and the burst's fixed cost (max bid 0.01 + rent + reserve)
    ctx.risk = RiskSnapshot {
        effective: Some(f.engine.risk.min_with(&cfg_risk)),
        hot_lamports: Some(2_000_000_000),
        fixed_cost_lamports: 18_005_000,
        max_loss_sol: cfg_risk.max_loss_sol,
        ..RiskSnapshot::default()
    };
    let d = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx);
    let Decision::Act(p) = d else { panic!("must act: {d:?}") };
    assert!(p.size_lamports <= 50_000_000, "the live config buys {} lamports per copy (approved: 0.01-0.05 SOL)", p.size_lamports);
}

/// "Size follows the float": with the position cap at 1.0 a 0.5 SOL hot key puts ~all of it into
/// one position (0.5 - fixed cost), which the loss stop (0.5) cannot bound before the buy.
#[test]
fn review_c_size_follows_the_float_up_to_the_whole_key() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_L1.json")).expect("L1");
    let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("bot/config.burst.json")).expect("burst")).expect("json");
    let cfg_risk: crate::config::Risk = serde_json::from_value(cfg["risk"].clone()).expect("risk block");
    let f = Fx { engine, list: list_of(&[(pk(4), Role2::Wallet, "hot", None)]), curve: curve() };
    let mut ctx = f.ctx(false);
    ctx.risk = RiskSnapshot { effective: Some(f.engine.risk.min_with(&cfg_risk)), hot_lamports: Some(500_000_000), fixed_cost_lamports: 18_005_000, ..RiskSnapshot::default() };
    let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!() };
    assert!(p.size_lamports <= 50_000_000, "{} lamports of a 0.5 SOL key in one position", p.size_lamports);
}
