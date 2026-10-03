# VPS runbook — the two-day Professional trial (criterion §9)

Box: netcup RS 2000, Nuremberg, `hft@159.195.66.100` (`ssh hft-vps`; one multiplexed connection — port 22 is
rate-limited). Everything below runs ON THE BOX as `hft`, from `~/HFT_system`. Every endpoint the bot uses is a
Frankfurt edge 3.6–3.9 ms away (measured 2026-09-21 22:40Z). Nothing here prints a private key.
Rewritten 2026-09-22 after the pre-flight audit; every step that spends SOL or credits names who decides.

## 0. What is where

| thing | path on the box | state |
|---|---|---|
| hot trading key | `~/.config/hft/keys/hot.json` (0600) → `SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG` | the user's own key; the user funds it (2.5 SOL) |
| program keypair | `~/.config/hft/keys/program.json` → `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii` | generated, **not deployed** |
| nonce keypairs | `~/.config/hft/keys/nonces/nonce0..3.json`; pubkeys in `nonces/pool.json` and in the live/probe configs | generated, **not created on chain** |
| cold key (upgrade authority) | never on the box | `tnt9zzuWTGSUKgEhUvWuh8GFTQLYHLsrfnE795m8YPt` (the user holds it) |
| keys file for the BOT | `~/HFT_system/.env` (0600): `HELIUS_API_KEY=` (Professional) and `NODE1_API_KEY=` (the node1 account UUID) | **missing — the user writes it, §2** |
| keys file for the SCORER | `~/HFT_system/scorer/.env` (0600) | the old key today; the Pro key goes here too (§2) |
| executor ELF | `program/target/deploy/pump_copy_executor.so` | 11,736 B, sha256 `06e7cd87…`, rebuilt on the box byte-identical |
| bot binary | `bot/target/release/hft-bot` (`--features laserstream,live`) | built on the box; 298/298 tests |
| scorer + prices | `systemctl status hft-scorer hft-prices` | running; pump-only, ceiling 12M, ~46k credits/h; sidecar 10 s |
| bot unit | `hft-bot.service` — one bounded run per `bot/.run.env` | installed, not enabled |
| configs | `bot/config.feeds.json` (shadow window, out `bot/out_shadow`) · `bot/config.probe.json` (0.01 SOL, out `bot/out_probe`) · `bot/config.live.json` (1 SOL, out `bot/out_live`) | all `check-config` OK; live/probe: WS off, preconf OFF (DECISIONS 70), LaserStream = pump txs + own txs + nonces + block meta + **bonding-curve accounts** (`curves`, DECISIONS 71) |
| the report | `bot/scripts/analysis/landing_report.py <out_dir>` | the criterion's numbers from the run's own files |

## 1. Funding (USER) — 2.5 SOL to the hot key

`SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG`. ≈ 0.3 for deploy + nonces + the volume-accumulator account + the 25
probes; 1.5 for the 1-SOL phase (loss stop after 0.5 SOL lost); the rest margin.
Check: `solana balance SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG --url https://api.mainnet-beta.solana.com`.

## 2. The keys file (USER, from the laptop terminal — never through the chat)

```
ssh hft-vps
umask 077; printf 'HELIUS_API_KEY=YOUR_PRO_KEY\nNODE1_API_KEY=YOUR_NODE1_ACCOUNT_UUID\n' > ~/HFT_system/.env
chmod 600 ~/HFT_system/.env; grep -c = ~/HFT_system/.env          # prints 2
sed -i 's/^HELIUS_API_KEY=.*/HELIUS_API_KEY=YOUR_PRO_KEY/' ~/HFT_system/scorer/.env   # the scorer moves to the same key
```
If the Professional plan is an UPGRADE of the same Helius account, the existing key in `scorer/.env` is already a
Pro key: skip the `sed` line and write the same key into `~/HFT_system/.env` beside the node1 UUID.
Then tell the assistant "done". The bot reads `~/HFT_system/.env` first; the scorer reads `scorer/.env`. The
assistant then resets the guard's `SCORER_BASE` to the scorer's meter at that moment (`bot/.guard.env`) and
restarts the scorer only if its key changed. **The scorer is never stopped before the bot**: its own ceiling is 12M
(≈ 85 h of pump-only streaming, beyond the trial), and the only thing that stops it early is the guard's 4.5M
combined line — which places KILL for the bot at the same moment. After the bot's last run the assistant stops it by hand.

## 3. Credits — 5,000,000 on the Professional key, hard stops

| consumer | credits/h | stop |
|---|---|---|
| scorer (pump only) | ≈ 46k | its ceiling 12M outlasts the trial; the guard's 4.5M combined line is the stop |
| price sidecar | ≈ 1.5k | its own ledger |
| bot: LaserStream | ≈ 47k | `streams.credit_budget` 0.6M (shadow) / 0.4M (probes) / 2.6M (live) |
| bot: pre-confirmations | 10 per message — **measured in the first hour** | the same budget |

Total ≈ 105–145k/h → 32–44 h. A budget stop DRAINS (KILL file, exits finish, then the streams close) — it never
cuts an open position. If the first hour's preconf rate makes the run shorter, the run is shorter; the budget is not raised.

**The guard** (`deploy/scripts/guard.sh`, cron every minute as `hft`, 0 credits): hot balance below `MIN_BALANCE_SOL`
→ KILL files; scorer-since-switch + bot meters above `MAX_CREDITS` (4.5M) → KILL files and the scorer stopped; any
level-4 alarm or the bot unit dying → a notification. Settings in `bot/.guard.env`; set `NTFY_TOPIC=<your topic>` to get
phone pushes from ntfy.sh (no account: pick a long random topic name, install the ntfy app, subscribe to it).
`MIN_BALANCE_SOL` is set at the 1-SOL phase to (balance at its start − 0.5), the loss stop's twin outside the bot.

## 4. Nonce accounts (needs 1; ~0.006 SOL)

```
deploy/scripts/create_nonces.sh 4          # dry: prints the plan
deploy/scripts/create_nonces.sh 4 --yes    # creates the four accounts, authority = hot
```

## 5. Deploy (USER's go; needs 1; ~0.13 SOL)

```
deploy/scripts/deploy_program.sh           # dry: verifies the ELF hash, prints the plan
deploy/scripts/deploy_program.sh --yes     # deploys, hands the upgrade authority to the cold key (retried), verifies
```
Exit 3 = the authority is NOT the cold key: stop everything and fix that first.
After: `solana program show 3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii` must print `Authority: tnt9zz…`.

## 6. The shadow window (needs 2; ≥ 4 h; criterion §9 E) — nothing is sent

```
printf 'HFT_BOT_CONFIG=bot/config.feeds.json\nHFT_BOT_DURATION_S=14400\nHFT_BOT_OUT=bot/out_shadow/window_1\n' > bot/.run.env
sudo systemctl start hft-bot          # journalctl -u hft-bot -f for the status lines
```
First 30 minutes: both never-exercised clients (pre-confirmation, LaserStream) must show messages flowing (`hit`
and `laser` on the status line). At the end, ONCE: coverage ≥ 0.50 of listed-wallet buy triggers sighted before their
slot ends (go/no-go), the slippage quantile (90th percentile of the position-1 shortfall over all lane-W triggers, cap
300 bps) written into the L1/L2 engine files, the send gate from the age histogram, the preconf message rate against
§3. Nonces (§4) and the deploy (§5) happen DURING the window.

## 7. The 25 probes at 0.01 SOL (USER's go for the first send; criterion §9 F)

```
printf 'HFT_BOT_CONFIG=bot/config.probe.json\nHFT_BOT_DURATION_S=7200\nHFT_BOT_OUT=bot/out_probe/probes_1\n' > bot/.run.env
sudo systemctl start hft-bot
```
The assistant watches this run live. It must show: buys landing (`buy_landed` lines with `k_upper`, `slots_behind`,
`shortfall_bps`), sells landing (`sell_landed`), failed copies read with their codes, no position left `Selling` or
`Paused`, the nonces returning to the pool, relay outcomes per lane. Stop it at ~25 landed buys (`systemctl stop
hft-bot` drains first). Report: `python3 bot/scripts/analysis/landing_report.py bot/out_probe/probes_1 --rung L1`
(`--since <stamp>` counts only the live/intent files from that run stamp on; the report reads every file of the directory).
**A plain stop leaves the drain's own brake file** (`bot/out_probe/KILL` = "drain: signal"): read it, and remove it before
the next start — only if it is the drain's (a guard's or a loss-stop's KILL names its reason and is a review, not a restart).

## 8. The 1-SOL phase (USER's go; criterion §9 G)

```
printf 'HFT_BOT_CONFIG=bot/config.live.json\nHFT_BOT_DURATION_S=150000\nHFT_BOT_OUT=bot/out_live/run_1\n' > bot/.run.env
sudo systemctl start hft-bot
```
Guards in force: one open position; size = min(1 SOL, balance − fixed costs); no hourly SOL cap; failed-copy fees
0.15 SOL/h; **loss stop at 0.5 SOL lost** (`risk.max_loss_sol`; new buys pause, positions exit, alarm level 4); the
0.1 SOL minimum live size; the KILL file on every self-protective stop. Brakes: `touch bot/out_live/KILL` (no new
buys, sells continue), `touch bot/out_live/HALT` (nothing moves), `sudo systemctl stop hft-bot` (drains, then stops).
Resuming after a loss-stop review: `rm bot/out_live/KILL` only if the review said "market, not machine". After a plain
`systemctl stop`, the drain's own `KILL` ("drain: signal") is removed before the next start (§7).

## 8a. State at the overnight stop (2026-09-22 03:31Z)

Bot stopped (drained), scorer + sidecar running, hot key 2.215 SOL, `bot/out_probe/KILL` = "drain: signal". To resume
the probes: `rm bot/out_probe/KILL` → `sudo systemctl start hft-bot` (the `.run.env` still names `config.probe.json`,
7200 s, `bot/out_probe/probes_1`; the report then needs `--since 20260922T015538Z`). For the L2 probes instead: write
`HFT_BOT_CONFIG=bot/config.probe_L2.json` and `HFT_BOT_OUT=bot/out_probe/probes_L2_1` into `bot/.run.env` first. The
guard's `MIN_BALANCE_SOL` is 2.2 — raise or lower it in `bot/.guard.env` before any run, or it KILLs at once.

## 9. What to read while it runs

```
journalctl -u hft-bot -n 3                                    # the status line: fills, sends, alarms, credits
tail -n 5 bot/out_live/run_1/live_*.jsonl                     # the last landings / sales / failed copies
python3 bot/scripts/analysis/landing_report.py bot/out_live/run_1 --rung L1   # the criterion's numbers, any time
solana balance SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG --url https://api.mainnet-beta.solana.com
```

## 10. Known gaps, deliberately left for the trial

A curve that completes while we hold it pauses the position (the `curves` account filter sees `complete`, or a 6005)
— the bot's PumpSwap exit is not built; **the hand is `bot/target/release/hft-amm-sell <config> <position_id|mint>`**
(dry: prints the pool, the tier and the quote; `--yes` sends one copy through the RPC with preflight; ≈ 8 credits).
First used 03:09Z on position 73: 0.01 SOL in, 0.0285 SOL out through `sell_keep_amm` (sig `2n5BNKA4…`). A fill the stream missed and `getTransaction` recovered has no block index (`fill_index_unknown`, excluded from
the statistic). The side-wallet set is not in the follow list: `k` counts every other buyer, so σ is a lower bound
(conservative). A pre-confirmation frame ahead of LaserStream opens a slot's boundary on partial observations of the
slot before (harmless for the flip; the protect rule can be a slot late).

## 12. The buy burst and the leader map (2026-09-30, not yet run on any box)

`bot/config.burst.json` is the live burst config (DECISIONS 79): six paths per BUY under one nonce, the fees from the engine's
`landing.burst` table (L1). Before its first run: (0) the nonce accounts — every live-shaped config ships with an empty
`keys.nonce_pool` since 2026-09-30 (the 2026-09-22 accounts are closed; a live run refuses an empty pool): on the new server,
with the new hot key, `deploy/scripts/create_nonces.sh 4` (dry) then `--yes`, and copy the pubkeys from
`~/.config/hft/keys/nonces/pool.json` into `keys.nonce_pool` of the config; (0b) the envelope stays `legacy` until the per-lane
v1 probe (a stale-nonce copy through every lane, no SOL) has filled `relays.<name>.accepts_v1` / `accepts_v1_source` — a v1
config through a lane without the key is refused at start by name; (1) `cp deploy/systemd/hft-leader-regions.{service,timer} /etc/systemd/system/`,
`systemctl enable --now hft-leader-regions.timer`, then `systemctl start hft-leader-regions.service` once and check
`bot/out_burst/leader_regions.json` exists and `bot/logs_burst/leader_regions.log` says how many identities were placed
(`IPINFO_TOKEN` in `scorer/.env` raises the free tier's lookup cap; without it the first days map fewer validators and the
leader copy falls back to fra more often — counted as `leader_region_fallback` in `counters.json`); (2) `hft-bot check-config
bot/config.burst.json` prints the resolved plan (`burst: 6 paths at rung 1800000 …`) or names the missing relay, endpoint or
minimum; (3) a shadow run of the same config with `mode.shadow: true` (six copy lines per intent, one nonce, distinct
signatures, `region` filled where the map placed the leader); (4) the SVM harness on a recorded intents line; (5) live only on
the user's go (CLAUDE.md §7). Jito's 1 request/s/IP is shared by the sells' lane and the bundle lane — one rate bucket per relay
in the bot since 2026-09-30, so a sell inside a burst's second is refused `rate_limited` in `relay_log` rather than 429'd.

## 11. Isolated core — done

`isolcpus=7 nohz_full=7 rcu_nocbs=7` is in the kernel line (rebooted 2026-09-21 16:33Z); `ops.hot_core = 7`,
`ops.require_pinning = true` in every bot config: the bot refuses to start if the pin fails.

## 13. The shred tier (2026-10-03, DECISIONS 91; never run on any box)

Design and evidence: `docs/SHRED_FEED.md`. Config: `bot/config.tiers.json` (shadow; pre-confirmations by signer, decoded
shreds on, raw shreds off, LaserStream backbone). Nothing in this section spends SOL.

**A. Decoded shreds — no purchase, any paid plan.**
```
bot/target/release/hft-bot check-config bot/config.tiers.json
# two at once, a few seconds apart: the lead against LaserStream, and how far two connections differ
bot/target/release/hft-bot --config bot/config.tiers.json feed-lead --feeds preproc,laser --with-list --seconds 120 --dump /tmp/fl_a.csv &
sleep 8; bot/target/release/hft-bot --config bot/config.tiers.json feed-lead --feeds preproc,laser --with-list --seconds 110 --dump /tmp/fl_b.csv
printf 'HFT_BOT_CONFIG=bot/config.tiers.json\nHFT_BOT_DURATION_S=14400\nHFT_BOT_OUT=bot/out_tiers/window_1\n' > bot/.run.env
sudo systemctl start hft-bot
```
`feed-lead --with-list` sends the subscription a run sends (the list + pump; 450–1,200 credits a minute on the decoded feed
at 0.1 a message, measured 2026-10-03; LaserStream's are its own). From the laptop one connection's lead differed from
another's by 4–5 ms, and the median lead ranged from −1.4 to +9.7 ms: read both processes' numbers, not one.

The shadow window runs with `streams.act_without_outcome: false` — a shred copy is a `sighting`, the decision is made
on the first copy with an outcome, and the bot's decisions are what they would be without the tier. Read
`counters.json`: `sightings_first_preproc`, `sightings_decided_later` (the tier showed a real trigger first),
`feed_lead["preproc>laser"]` (by how much), `sightings_unconfirmed`, `leads_suspended` (sightings the backbone never
showed: failed buys the bot did not act on), `triggers_first_preconf` / `_laser`, `trigger_feed_gaps`, and the credit
line (a listed bot whose transactions fail floods this feed: 65–165 messages a second on 2026-10-03).
`bot/scripts/analysis/feed_lead_from_frames.py <run>/frames` gives the lead on every transaction both feeds recorded.
The pre-confirmation feed is filtered to listed signers' pump buys and launches, minus five bot programs, from every
region (`streams.preconf.require_any` / `exclude`, `regions: []`, DECISIONS 91(n), (p)); check its message rate on the status line against the
trial's 13–19 a second, and `leads_muted` in `counters.json` (a listed wallet whose transactions keep failing is
muted on the trigger feeds for ten minutes). `bot/scripts/analysis/filter_markers_check.py <run>/frames` re-checks
that the filter keeps every buy (it needs a run whose decoded feed asked for the markers network-wide).
Setting `act_without_outcome: true` (a shadow config only — a config that sends is refused) shows what deciding on the
shred copy would do: `acted_without_outcome`, `triggers_unconfirmed`.

**B. Raw shreds — USER's spend: one seat, $1,000 a month ($800 on Professional), bound to this box's IP.**
1. Helius dashboard → Shreds tab → add a seat → enter `<box public IPv4>:20000` (Helius picks the region closest to
   the IP; each seat binds to one IP). Changing
   the IP later issues a new token for the seat; **ask Helius how the token is used** (not in the public pages) and
   which source IPs the datagrams come from.
2. The receive buffer — a busy slot is several megabytes of shreds in a quarter of a second:
   ```
   printf 'net.core.rmem_max=134217728\nnet.core.rmem_default=8388608\nnet.core.netdev_max_backlog=30000\n' | sudo tee /etc/sysctl.d/90-hft-shreds.conf
   sudo sysctl --system
   ```
   The bot prints the buffer it was granted at start and writes it to `counters.json` (`shred.rcvbuf_bytes`).
3. The port — UDP 20000 from Helius only, once the source IPs are known (until then the leader-signature check is the
   authentication; a stranger's datagram costs one parse):
   ```
   sudo ufw allow proto udp from <helius source ip> to any port 20000      # or the nftables equivalent
   ```
   and put the same addresses in `streams.shreds.allowed_sources`.
4. The feed alone, before the bot uses it:
   ```
   bot/target/release/hft-bot --config bot/config.tiers.json shred-probe --seconds 60 --check-blocks 5 --json bot/logs_tiers/shred_probe.json
   ```
   Pass: `sets verified` grows, `sig` / `root` / `no_leader` refusals stay at 0, `kernel drops` 0, and the five whole
   slots compared with `getBlock` are `Identical` (5 credits). Read `set_fill` (how long an erasure set takes to arrive)
   and set `streams.shreds.recover_after_us` from it: under 1 ms for most sets → leave 1000; several ms → 0. If the probe
   reports data shreds only (no `code`), recovery never runs and that is fine. `--capture <file>` keeps the datagrams
   for a replay (`--replay`).
5. The lead: `hft-bot --config bot/config.tiers.json feed-lead --feeds shred,preproc,laser --seconds 120`.
6. Then set `streams.shreds.enabled: true`, `streams.shreds.core` to a free core that is NOT `ops.hot_core` (the config
   check refuses the same core), and run the shadow window as in A. `counters.json` gains the `shred` block and
   `sightings_first_shred`.

Stop rule: `shred.socket_drops` or `shred.channel_drops` growing means the receive thread is behind — raise the buffer,
pin the core, or set `busy_spin: true` on an isolated core; a shred lost is repaired from the set's repair shreds, a
datagram the kernel dropped before the bot read it is counted only there.
