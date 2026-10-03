# How the system works — the plain version

Written 2026-10-03 for you, the operator. The detailed engineering map is `docs/PROJECT_MAP.md`; this page is the
short version: what each part does, how one trade flows, what the bot and the scorer run with, and which config files
you still need.

## 1. The four parts

| part | where | what it does | runs |
|---|---|---|---|
| **Scorer** | `scorer/` (its own GitHub repo, `pump_scorer`) | Watches every pump.fun trade, works out which wallets and creators are worth copying, and writes `follow_list.json` (at most 500 entries) every report round | all the time, on the server, low priority |
| **Bot** | `bot/` | Watches the chain for buys by the wallets on that list (and launches by the listed creators), decides whether to copy, sends the copy, and sells by the study's rules | one run at a time, on the server, on its own CPU core |
| **Program** | `program/` (deployed on Solana) | A tiny on-chain helper our transactions call: a guard in front of each buy, and the sells | on chain; you only redeploy it with your cold key |
| **Monitor** | `tui/` | A screen to watch the bot | not built yet |

The bot never scores wallets; the scorer never trades. They talk through one file: `follow_list.json`.

## 2. One trade, start to finish

1. **The scorer** has listed wallet W: its buys are followed by other people's money (that is the edge we copy), it
   is profitable on its own, it is not just riding a crowd, and the bot can read its trades.
2. **W buys a coin.** Up to three feeds show it, each a few milliseconds apart:
   - a **pre-confirmation** — Helius sees the transaction at the leader (about half of all leaders);
   - a **shred** — the pieces of the block as the leader sends them, on every leader (Helius-decoded today; a raw
     Shred Delivery seat is optional);
   - **LaserStream** — the processed copy, a few milliseconds later, with the full result.
   Today the bot **decides on the first copy that says the buy succeeded**: a pre-confirmation that reports
   "success", or LaserStream. Earlier copies without a result (shreds, and BAM pre-confirmations if they report
   "unknown") are timed and logged. Letting them decide — faster, but sometimes copying a buy that failed — is an open
   decision of yours (`streams.act_without_outcome`, shadow only today).
3. **The bot decides** in about a millisecond: is W listed in an acting class, is the buy big enough, is the coin's
   age and curve inside the study's rules, are the risk limits fine. Every number here comes from the study's engine
   file (`bot/engine/*.json`), never from a hand-typed constant.
4. **The bot builds one buy** — our on-chain guard ("W still holds the coin, and we are not past the deadline") plus
   pump.fun's own buy — and sends it on **35 paths at once** (Helius Sender in 7 regions, node1, Jito, Nozomi,
   bloXroute). All copies share one durable nonce, so only one can ever land.
5. **The bot books the position from the chain** (never from the send), then **sells by time**: a wallet copy at the
   end of the next slot ("flip"), a creator launch after five slots ("hold 5").

What decides whether a trade pays is **position**: landing right behind W's buy, before the crowd that follows it.
In the trial the bot reacted in 1 ms, but its copies landed about 50 ms behind the crowd, most of that after the
send. That is what the 35 paths, the new server in Frankfurt, and the feeds work are for.

## 3. How you run things

### The bot

The bot runs as a systemd service (`deploy/systemd/hft-bot.service`) with **three options**, read from
`bot/.run.env`:

| setting in `bot/.run.env` | becomes | why |
|---|---|---|
| `HFT_BOT_CONFIG=bot/config.tiers.json` | `--config` | which config file — this decides shadow or live, the feeds, the relays, the risk limits |
| `HFT_BOT_DURATION_S=14400` | `--duration-s` | how long the run lasts (0 = until you stop it); every run is bounded |
| `HFT_BOT_OUT=bot/out_tiers/window_1` | `--out` | the folder for this run's logs, frames and reports |

Everything else — about a hundred settings — lives inside the config file, so one file fully describes a run.

The other `hft-bot` commands, for when you need them:

| command | what it is for |
|---|---|
| `hft-bot check-config <file>` | checks a config before you use it; prints what it would do; changes nothing |
| `hft-bot --config <file> run --out <dir>` | the run itself (what the service starts) |
| `hft-bot --config <file> replay --out <dir> <frames…>` | plays a recorded run back through the same code — to test a fix on real data |
| `hft-bot --config <file> feed-lead --feeds preproc,laser` | measures which feed shows transactions first, and by how much |
| `hft-bot --config <file> shred-probe` | tests the raw shred feed (only once a Shred Delivery seat exists) |
| `hft-bot --config <file> record --out <dir>` | records feeds only, no decisions (older tool) |

Tools beside it: `hft-amm-sell` (sell a coin by hand after it moves to PumpSwap), `hft-quic-pin` (pin node1's
certificate), `hft-replay-join` (join a run's logs into one table).

**Brakes**, in the config's `paths.out_dir` (for the live burst config, `bot/out_burst/`):
`touch KILL` = no new buys, sells continue · `touch HALT` = nothing moves at all.

### The scorer

The scorer service (`deploy/systemd/hft-scorer.service`) runs with these flags:

| flag | why it is there |
|---|---|
| `--out-dir out_v1` / `--log-dir logs_v1` | where the list, the reports, the saved state and the logs go |
| `--venue pump` | watch pump.fun only (the only venue the bot trades) |
| `--quote-prices prices/latest.json` | prices for coins quoted in another token (a file read, no credits) |
| `--credit-budget 12000000` | a hard stop on Helius credits over its life |
| `--dev-trigger-no-buy` | also score a creator's launches that have no dev buy — the target snipes those too |
| `--record-custom-quote` | keep rows for non-SOL-quoted trades for later study (never scored) |
| `--record-triggers out_v1/rows` / `--record-keep 168` | save every scored trigger as study data, keep 7 days of it |

Since 2026-10-03 (once rebuilt and restarted) it also refuses three kinds of wallet by default — no flag needed
(DECISIONS 92):
**undecodable** (most of its trades go through apps the bot cannot read), **no_motion** (no real inflow behind its
buys), **not_leader** (it only rides a crowd). `--min-decodable-share 0`, `--no-motion-gate` and
`--allow-unseparated` switch each one off again.

## 4. The config files: which ones you need

| file | what it is | keep? |
|---|---|---|
| `config.tiers.json` | **shadow**, the three feeds (pre-confirmations from every region, decoded shreds, LaserStream), the new filters | **yes** — the next shadow run on the server |
| `config.burst.json` | **live**, the 35-path send, but LaserStream only | **yes, but** it needs the new feeds merged in before the next live run |
| `config.json` | laptop shadow with the WebSocket feed | yes, for laptop tests |
| `config.example.json` | the template | yes |
| `config.replay.json` | replays the 2026-09-20/21 recordings | only for those replays |
| `config.feeds.json` | the 2026-09-21 feed test (replaced by `config.tiers.json`) | retire |
| `config.live.json`, `config.live_preconf.json` | the trial's live runs | retire |
| `config.probe.json`, `config.probe_L2.json`, `config.probe_preconf.json` | the trial's 0.01-SOL probes | retire |
| `config.preconf_ab.json` | the trial's A/B window | retire |

Engine files (`bot/engine/`): `FINAL_MATH_ENGINE_v2.json` (shadow) and `FINAL_MATH_ENGINE_L1.json` (live, with the
35-path table) are the ones in use; `_L1_guard`, `_L1_probe`, `_L2_probe` belong to the trial; `_L2` is the trial's
pre-declared higher-priority rung, worth keeping only as that option.

**Missing today:** one live config that has both the 35-path send and the three feeds. It should be made (and checked
with `check-config`) during the review, not at the last minute before a live run.

## 5. The on-chain program in one paragraph

Three instructions, each tiny. `guard` runs just before pump.fun's own buy in the same transaction and stops it if the
deadline slot has passed or the copied wallet no longer holds the coin — so a copy that comes too late, or of a buy
that failed, costs a small fee instead of a bad position. `sell_keep` and `sell_keep_amm` sell our position on the
bonding curve or on PumpSwap. The program holds no money and keeps no list; the hot key on the server signs
everything, and the upgrade key stays with you, offline.

## 6. What needs your go

Anything that spends SOL (funding the hot key, nonce accounts, every live run), any program deployment, keys, changes
to GitHub repositories, deleting research, and the step from shadow to live. Everything else — tests, shadow runs,
replays, measurements — can run without asking.
