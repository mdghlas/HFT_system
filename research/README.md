# hft_system_decoded — research archive

The reverse-engineering and signal-study work that produced the `pump-scorer` program.
**The program itself now lives in `~/pump_scorer`** (private GitHub repository
`mdghlas/pump_scorer`); edit and run it there, not here.

| Path | What it is |
|---|---|
| `ANALYSIS_REPORT.md` | Reverse engineering of the target wallet `2CQgjcdN…`: entry, landing and exit engines, the custom router, the stream architecture |
| `math_engine_blueprint.json` | Machine-readable constants of that target system |
| `SIGNAL_STUDY_AND_EXECUTION.md`, `math_engine_v2.json` | The unbiased six-hour signal study and the engine design derived from it; the scorer implements these (it carries its own snapshot of both) |
| `MATH_ENGINE_V2.md` | Design rationale for the copycat engine |
| `LIVE_SYSTEM_DESIGN.md` | The live system (`pump_sniper`): architecture, scorer-to-bot contract, streams, landing, exits, the on-chain router, roadmap with gates |
| `docs/` | Terminal router decodings, the pump.fun IDLs, the study result files |
| `docs/custom_pairs/` | pump.fun **Custom Pairs** (2026-09-09): the on-chain diff for non-SOL-quoted bonding curves — the new `QuoteControl` PDA and its 93 allowlisted quote mints, the new instructions/events, what of our baseline is now wrong, and the scorer/sniper verdict. `CUSTOM_PAIRS.md` + `custom_pairs.json` |
| `docs/custom_pairs/TARGET_CUSTOM_PAIRS.md` | The target wallet **on** Custom Pairs (2026-09-09/10, 26 h): settles the "buys with SOL through `buy_exact_sol_in`" claim from the bytes (**refuted** — pump rejects a SOL-in instruction on a non-SOL curve with `UnsupportedQuoteMint`; the wallet spends a pre-held quote balance and the SOL→quote hop lives one wallet upstream), then the census, the account-by-account buy and sell templates, the round-trip economics against the SOL lane, and the copy verdict. `TARGET_CUSTOM_PAIRS.md` + `target_custom_pairs.json`; supporting passes in `target_census.md`, `BUY_PATH_D1.md`, `target_sell_path.md`, `D3_ROUTER_LAUNCHLAB_INVENTORY.md` |
| `docs/launchlab/` | **Raydium LaunchLab / StonkFun** (2026-09-11): the venue 83% of the target's last-census profit came from and the scorer does not decode at all. `LAUNCHLAB_STONKFUN.md` + `launchlab_stonkfun.json` are the decoding and trading specification — what StonkFun is (two `PlatformConfig` PDAs, not a program) and the volume comparison against pump Custom Pairs (**1.5x pump on non-SOL flow**); the full instruction/account/event/curve reference with its unit-exact numeric proof; the measured **15.6% top-level / 84.4% routed** split and the per-route pre-confirmation contract; the pricing answer (**no oracle exists for any tokenized equity** — poll 34 pools at 1 Hz, ~$13/month); the life cycle, the Token-2022 transfer-fee fork and the **1.13 SOL median 5% exit**; and how to trade it on inventory at a 15 SOL bankroll, with the equity-exposure decision stated. `SCORER_V4_PLAN.md` is the sequenced change plan — the pump/LaunchLab **`TradeEvent` discriminator collision**, the OPT2 subscription and its measured credit cost, the unit model, the **irreversible `rows_v4` schema additions**, the checkpoint v9 migration, and what to ship first so the study week starts within a day. Evidence passes: `LAUNCHLAB_PROGRAM.md`, `STONKFUN.md`, `ROUTING.md`, `PRICING.md`, `LIFECYCLE.md`, `SCORER_IMPACT.md`, each with a `.json` twin |
| `recovered/` | Session data, scripts and datasets: the six-hour trade pull, the per-trigger rows, and a snapshot of the crate under `session3/crate/` |

Nothing here is needed to build or run the scorer.
