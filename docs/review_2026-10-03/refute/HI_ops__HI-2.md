# HI-2 refutation attempt — partly (stands; severity medium)

Path checked:
- bot/config.burst.json relays (36): include bloxroute_uk, bloxroute_ny, bloxroute_tokyo; paths.engine_json = bot/engine/FINAL_MATH_ENGINE_L1.json; landing.service_relay = helius_rpc (the only exemption).
- Engine L1: landing.relays = [helius_sender_fra, jito_fra, node1_fra]; landing.burst.buy = 35 paths, 33 relays, bloXroute only germany/global/amsterdam; one path region "leader".
- burst.rs:278 relay_names = path relays + Region::ALL sender names (leader path) — no bloXroute added.
- config.rs:1446 validate_relays_with iterates BTreeMap (config.rs:189) -> bloxroute_amsterdam, _germany, _global pass, bloxroute_ny -> RelayNotInEngine.
- Called by check_config (main.rs:1587, via read_engine_burst_relays config.rs:1600) and start_run_mode (main.rs:240). Both fail closed.
- No log under bot/logs shows check-config passing after DECISIONS 87 added the six relays. git: config.burst.json committed unchanged (bb6e7cb).
- DECISIONS 87(b,c): all six relays share one bucket on purpose; only three are in the table — the config/validator mismatch is real.

Why medium, not high: fails closed at check-config (the runbook's first command, §12 / PROJECT_MAP step 12) with the relay named; no SOL, no silent wrong behaviour; fix is deleting three config entries (or allowing declared-but-unused relays). Blocks the start, not the money path.
