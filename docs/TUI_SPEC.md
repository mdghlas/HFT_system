# The operator console (TUI) — what it is, what it does, how it is built

2026-10-03, the user's specification, written down before the whole-system review. Status: **designed, not built**.
It is built in the code repository (bot, program, deploy, tui; the scorer stays in its own) once that split exists,
tested on recorded and shadow runs, and **used for live trading only after the live test has passed** — until then the
live test is run on the box by Claude from the command line, as the trial was.

## 1. One command

```
hft
```

`hft` opens the console inside a tmux session (`tmux new -A -s hft hft-tui`), so a dropped SSH connection never
closes it. Everything an operator does around a live run happens inside it; nothing needs typing in the terminal.
Every command the console runs is shown on screen and appended to `console.log`, so any step can be repeated by
hand. **Closing the console never stops the bot or the scorer**: they run as systemd services; the console starts,
watches and stops them.

The console has three screens, in the order of a run: **Before → Live → After**.

## 2. Before the run — questions, then checks

### 2.1 The questions (each answer is a choice, never a typed number)

| question | choices | what it sets |
|---|---|---|
| Which run? | the live config (one file, checked) · or a shadow run first (10 min / 1 h / 4 h) | `bot/.run.env` |
| How long? | 30 min · 1 h · 4 h · until I stop it | `--duration-s` |
| Position size and limits | the presets the engine file and the approved risk blocks define | the config's `risk` block (from a preset, never edited) |
| Feeds | pre-confirmations, decoded shreds, raw shreds (if a seat exists), LaserStream (always on) | `streams.*.enabled` |
| Act before a result is known? | no (default) · creator launches only · creator launches and wallet copies — shown with the shadow numbers that justify each | `streams.act_without_outcome` (per lane, once built) |
| Send paths | the engine file's burst table (all 35 paths) · a smaller tested subset | the config's relays |
| Shadow arms beside the live run | (a) the 10 alternative exits valued on every live position · (b) paper copies of triggers the detector refuses ("late default") · (c) a companion shadow bot with an experimental config (its own folder, its own credits, never on the live bot's core) | switches **to be added** for (a) and (b); (c) is a second `hft-bot run` in shadow |
| The scorer | keep running · restart with the current flags · show its list | `hft-scorer.service` |

Money numbers — size, tips, priority, caps, the loss stop — come only from the engine file and the approved presets.
The console never offers a field where a typo could change them.

### 2.2 The pre-live checks (what used to be typed on the VPS)

Run in this order; each shows pass / fail and the command behind it; **"GO LIVE" stays disabled until every check
passes**.

| # | check | how |
|---|---|---|
| 1 | the box: isolated core present, clock synchronised, receive buffer, free disk for frames (≈ 1.85 GB/h) | `/proc/cmdline`, `chronyc tracking`, `sysctl`, `df` |
| 2 | the binaries match the repository commit; the program bytes match the deployed program | `hft-bot --version`, `sha256sum` of `pump_copy_executor.so` against the on-chain program data |
| 3 | the keys file holds the four keys; the hot key exists with mode 600 (the public key only is shown) | `grep -c = .env`, `stat`, `solana-keygen pubkey` |
| 4 | the hot key's balance covers the run; the nonce accounts exist and belong to it | `solana balance`, `solana nonce-account` (creating them is an action with a typed confirmation: ~0.006 SOL) |
| 5 | the scorer is running, the list is younger than `list.max_age_s`, its size and verdict counts | `systemctl status hft-scorer`, `follow_list.json` |
| 6 | the config passes and prints its plan (paths, tips, minimums, feeds, arms) | `hft-bot check-config <file>` |
| 7 | each feed connects and delivers for 60 s; pre-confirmation status mix (BAM "unknown"?); credits per hour | `hft-bot feed-lead --with-list` |
| 8 | every send path accepts a stale-nonce copy that can never land; round trips per path | the stale-nonce probe **(to be built — no live run before it exists)** |
| 9 | the leader-region map is fresh | `systemctl status hft-leader-regions.timer`, the map file's age |
| 10 | the balance guard is armed: its cron entry exists, `bot/.guard.env` is set, and it watches THIS hot key and THIS run's folder (today `deploy/scripts/guard.sh` is still wired to the swept trial key and the trial's folders — to fix before any live run) | `crontab -l`, `bot/.guard.env`, the script's key and folders |
| 11 | credits left on the plan against this run's estimate | the bot's and the scorer's meters |
| 12 | the final screen: the whole run plan on one page; type `GO LIVE` | starts `hft-bot.service` |

## 3. During the run — the live monitor

Fed only by the bot's metrics socket (`<out_dir>/hft-bot.sock`): a bounded, lossy queue the bot never waits on.

| panel | shows |
|---|---|
| Header | live / shadow, uptime, slot, KILL / HALT state, credits left, hot-key balance |
| Feeds | per feed: messages per second, lead over LaserStream, gaps, reconnects; sightings that never landed; muted wallets |
| Triggers | the last triggers: wallet or creator, size, coin, which feed saw it first, decided / skipped and why |
| Sends | each intent: paths sent, which path landed, slots behind the lead, buyers ahead, milliseconds from trigger to landing |
| Positions | open positions: entry, live P&L, exit timer, the exit rule |
| Money | fees, tips, reverted copies, the failed-copy meter, P&L today, distance to the loss stop |
| Arms | the shadow arms' running results beside the live result |
| Alarms | drift alarms, errors, the last error line |

Keys: `K` stop buying (KILL) · `H` stop everything (HALT) · `D` drain and stop · `?` help. Each asks for confirmation.

## 4. After the run — closing

| option | what it does |
|---|---|
| Drain and stop | no new buys, wait for every open position to exit, then stop the bot |
| Stop now | HALT; positions left open are listed with the hand-sell command for each |
| Run report | the landing report, the run summary and the arms' comparison for this run |
| Copy the run off the box | the run folder to the laptop or storage (frames are large) |
| Move profits to the cold address | sweep to your cold treasury — typed confirmation, the amount shown first |
| Close nonce accounts | at the end of a trial: returns their rent — typed confirmation |
| The scorer | keep it running (default) or stop it |

## 5. Rules it must keep

- A separate process; never inside the bot, never on the bot's core, never able to slow it (CLAUDE.md §3.7).
- It reads the bot's own event types from the bot's crate (same workspace), never a re-typed copy, so a schema change
  is a compile error, not a silent misread.
- It never shows or stores a secret key; it shows public keys only.
- It adds no new way to trade: it starts the same `hft-bot` through the same service, with a config chosen from checked
  presets.
- Every action that spends SOL asks for a typed confirmation and shows the amount first.
- Out of scope: research and study tools, program deployment, building and testing code, the scorer's study outputs.

## 6. Work in the bot it needs (small)

A landing event on the socket (which path won, slots behind, buyers ahead) and the metrics channel passed to the relay
runtime (`docs/PROJECT_MAP.md` §7: ~100–200 lines); LaserStream figures and real slot age in the Status event; config
switches for the two paper arms (always on today); the stale-nonce probe tool; `act_without_outcome` per lane.

## 7. How it is tested before anyone relies on it

Render tests on recorded runs (ratatui's test backend), every check run in a dry mode that shows its command without
executing a spend, then a shadow window on the box driven entirely from the console. It is adopted for live runs only
after the live test has passed without it; changes after that go through a shadow run first.
