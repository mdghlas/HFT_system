# VPS runbook

**Current box: TeraSwitch Frankfurt (AS20326) — AMD EPYC 9474F, 48 cores / 96 threads, 384 GB, 2 × 3.84 TB NVMe, hourly
billing. Not set up yet (2026-10-03).** Releasing an hourly box deletes its disk and the hot key on it: copy every run
off the box, and close the nonce accounts and sweep the hot key before releasing it. Everything below runs ON THE BOX
as `hft`, from `~/HFT_system` (every config path and unit assumes user `hft` at `/home/hft/HFT_system`). Nothing here
prints a private key. Rewritten 2026-10-03 by the whole-system review (`docs/REVIEW_2026-10-03.md`): sections A–C are
the new box; §10, §12 and §13 are kept and corrected; the 2026-09-22 trial's steps on the old netcup box are under
**History** at the end and are not to be followed. The step-by-step build guide is `docs/PROJECT_MAP.md` §6. Every
step that spends SOL or credits names who decides.

## A. Setting the box up (no SOL, no credits)

### A.1 User, tree, and the directories systemd needs before the first start
```
sudo adduser --disabled-password hft
sudo usermod -aG systemd-journal hft          # the cron guard and watch_live.sh read the bot's journal
# the tree at /home/hft/HFT_system, the scorer at /home/hft/HFT_system/scorer (docs/PROJECT_MAP.md §6 step 2)
sudo -u hft mkdir -p /home/hft/HFT_system/bot/out_burst /home/hft/HFT_system/bot/logs_burst \
    /home/hft/HFT_system/bot/out_live_tiers /home/hft/HFT_system/bot/logs_live_tiers \
    /home/hft/HFT_system/scorer/logs_v1 /home/hft/HFT_system/scorer/out_v1/rows /home/hft/HFT_system/scorer/prices \
    /home/hft/.config/hft/keys
```
Why: `bot/out*`, `bot/logs*`, `scorer/logs_v1`, `scorer/out_v1` and `scorer/prices` are gitignored, so a fresh clone has
none of them. `hft-leader-regions.service` lists `bot/out_burst` and `bot/logs_burst` in `ReadWritePaths=` (an absent path
fails the unit with 226/NAMESPACE) and appends its stdout there (209/STDOUT); `hft-scorer.service` appends to
`scorer/logs_v1/scorer.stdout.log` (209/STDOUT); `hft-bot.service` lists `~/.config/hft/keys` read-only, so the folder
must exist even for a shadow run. `config.live_tiers.json` reads the leader map at `bot/out_burst/leader_regions.json`.

### A.2 The isolated cores
Find the hot core's SMT sibling first (on this EPYC usually `core + 48`, but read it):
```
cat /sys/devices/system/cpu/cpu7/topology/thread_siblings_list      # e.g. "7,55"
lscpu -e | head -20; cat /sys/devices/system/cpu/smt/active
```
Kernel line (`/etc/default/grub`, `GRUB_CMDLINE_LINUX_DEFAULT`), with 7 = `ops.hot_core` and 55 its sibling:
```
isolcpus=managed_irq,domain,7,55 nohz_full=7,55 rcu_nocbs=7,55 irqaffinity=0-5,48-53
```
then `sudo update-grub && sudo reboot`, and check `cat /proc/cmdline`, `cat /sys/devices/system/cpu/isolated` (must
print `7,55`) and `cat /sys/devices/system/cpu/nohz_full`. The sibling is isolated and left idle: the hot thread SPINS
when pinned and a busy sibling shares its core. IRQs: `IRQBALANCE_BANNED_CPULIST=6-7,54-55` in
`/etc/default/irqbalance`, `sudo systemctl restart irqbalance`, and `grep -E 'CPU7|CPU55' /proc/interrupts` must stay
flat during a run. Since the 2026-10-03 review the bot reads `/sys/devices/system/cpu/isolated` itself: `check-config`
prints the core's isolation and its sibling, a LIVE run with `ops.require_pinning` refuses a hot core that is not
isolated, and two bots can never pin the same core (a per-core lock). If the raw shred seat is ever bought with
`busy_spin: true`, isolate `streams.shreds.core` (6) and its sibling the same way.

### A.3 Frequency, time, sysctl
```
sudo apt install -y linux-tools-common linux-tools-$(uname -r) chrony
sudo cpupower frequency-set -g performance           # make it persistent (cpufrequtils or a oneshot unit)
sudo cpupower idle-set -D 10                         # no deep C-states: relay and stream threads sleep and wake per frame
chronyc tracking                                     # 'System time' offset under ~1 ms
```
Receive buffers matter only for the raw shred seat (§13 B.2). The decoded-shred feed, pre-confirmations and LaserStream
are TCP and need nothing.

### A.4 Disk and logs
Frames run ≈ 1.85 GB/h; `record_keep` 400 hourly files per stream is up to ~16 days, ~0.75 TB — inside one disk; sync
every run off the box. Add `/etc/logrotate.d/hft` with `copytruncate` for `scorer/logs_v1/*.log` and `bot/guard.log`;
`SystemMaxUse=20G` in `/etc/systemd/journald.conf` (journald holds the bot's stderr).

### A.5 Units — what a reboot does
- `hft-bot.service` has no `[Install]` section: it cannot be enabled, so a reboot starts no run. A live run that
  crashes is NOT restarted (`Restart=no`); its open positions wait for the next start, which re-arms their sells; the
  cron guard notifies while the unit is down with a live position in the book. Starting the bot also starts the scorer
  (`Wants=hft-scorer.service`).
- `hft-scorer.service`, `hft-prices.service`: `enable` them when the scorer is meant to run all the time (CLAUDE.md §8 A);
  the scorer resumes from its checkpoint after a reboot. **The scorer unit needs the hot key's public key first**:
  `solana-keygen pubkey ~/.config/hft/keys/hot.json > ~/.config/hft/keys/hot.pubkey` (`--exclude-wallet-file`: our own
  fills must never count as a leader's inflow). **Before the first start of the 2026-10-04 build on a saved state: copy
  `scorer/out_v1/state.json` aside** — its checkpoint gains a field the previous build cannot read. The list's order
  and its arrival gate use `--arrival-gap` (113, the bar's arrival): once the bot's own landing gap is measured on the
  box (the landing report's median index gap behind the lead), set the flag to it in the unit and restart the scorer.
- `hft-leader-regions.timer`: enabled; runs 2 min after boot and daily.

### A.6 The guard (cron, every minute)
`deploy/scripts/guard.sh` reads the hot key and the out folders from the configs named in `bot/.guard.env`:
```
cat > bot/.guard.env <<'ENV'
GUARD_CONFIGS="bot/config.live_tiers.json bot/config.shadow_live_tiers.json"
MIN_BALANCE_SOL=0.2            # KILL below this (0 = off); set from the funded amount
MAX_CREDITS=3000000            # the Pro window's cap, counted from the arming
SCORER_SAME_KEY=0              # 1 only if scorer/.env carries the same Helius key
NTFY_TOPIC=                    # a long random ntfy.sh topic for phone pushes; empty = guard.log only
ENV
deploy/scripts/guard.sh --arm                                   # writes the credit baseline; re-arm at the start of the Pro window
(crontab -l 2>/dev/null; echo '* * * * * $HOME/HFT_system/deploy/scripts/guard.sh') | crontab -
tail -2 bot/guard.heartbeat                                     # one line a minute: balance, credits since arming, open positions
```
A breach writes `KILL` (with its reason) into every guarded LIVE config's `paths.out_dir`; it never overwrites an
existing KILL.

## B. Before every run

1. **The shadow seed** — every config ships a placeholder and nothing starts until it is replaced:
   `python3 -c "import secrets; print(secrets.token_hex(32))"` into `keys.shadow_seed` of each config used.
2. **Keys** — `.env` (0600) carries `HELIUS_API_KEY`, `NODE1_API_KEY`, `NOZOMI_API_KEY`, `BLOXROUTE_AUTH_HEADER` (typed by
   the user on the box); the hot key at `~/.config/hft/keys/hot.json` (0600), funded by the user with the test amount
   only; the nonce accounts: `deploy/scripts/create_nonces.sh 8` (dry) then `--yes` (≈ 0.0011 SOL each — the user's go),
   and the pubkeys from `~/.config/hft/keys/nonces/pool.json` into `keys.nonce_pool` of the live config (a live config
   needs at least as many nonce accounts as `risk.max_open_positions`: each buy in flight holds one). Funding: three
   0.05 SOL buys at once need 0.1727 SOL on the key; with the 0.25 SOL loss stop, about 0.45 SOL covers a run to its
   stop.
3. **No brake left behind** — every drain leaves `<paths.out_dir>/KILL` ("drain: …"). Since 2026-10-03 a LIVE run
   refuses to start while `KILL` or `HALT` exists there and prints the file's reason: read it, then remove it.
   The brakes live in the CONFIG's folder (`bot/out_live_tiers/` for the live config), not in `--out`.
4. **The scorer and the list** — `systemctl status hft-scorer`; `check-config` prints the list's `generated_at` and its
   age and warns when it is older than `list.max_age_s` (2 h): a bot started on a stale list refuses every new buy
   (the age is counted from the scorer's own write time since 2026-10-03). After a restart on an old checkpoint the
   scorer first writes an EMPTY list and refills it as wallets trade — wait for a list of adequate size
   (`docs/REVIEW_2026-10-03.md` §3.5).
5. **node1's certificate pins** — `bot/target/release/hft-quic-pin <host:port>` for each node1 host against
   `relays.node1_*.cert_pin_sha256`; node1 rotated its Frankfurt certificate once already (DECISIONS 83).
6. **`check-config`** — `bot/target/release/hft-bot check-config bot/config.live_tiers.json`: the relays, the 35-path
   plan with its bids, every send kind against each relay's published minimum, the list's age, the hot core's
   isolation, any brake file. It must end `OK`.
7. **The stale-nonce probe — every lane, before any live run** (no SOL: each probe copy carries a nonce value the
   account can never hold, so the leader rejects it before any fee; it needs the hot key and one nonce account):
   ```
   bot/target/release/hft-bot --config bot/config.live_tiers.json probe-lanes --mint <a live pump mint>                              # the plan and every safety check; sends nothing
   bot/target/release/hft-bot --config bot/config.live_tiers.json probe-lanes --mint <a live pump mint> --envelopes legacy,v1 --yes
   ```
   Details and how to read its rows: section C.
8. **The leader map** — `systemctl status hft-leader-regions.timer`; `check-config` prints the map's age (older than
   48 h is treated as absent).
9. **Shadow first** (CLAUDE.md §8 E) — `bot/config.shadow_live_tiers.json` is the live config's shadow twin (same engine,
   feeds, filters, risk and 35-copy build; no key, no send): run it for a window before the live config.

## C. The stale-nonce probe

`hft-bot probe-lanes` sends, through **every send lane of a live config**, a BUY that can never land, and records what
each relay answers. No live run before every lane has passed it. It costs no SOL. Built 2026-10-04
(`bot/src/relay/probe.rs`; tested offline only — it has never been run against a relay: the first round on the box is
its first [pending: the box]).

**What a "lane" is.** One way a copy of ours leaves the box: one relay endpoint with one method and one key — for
example `helius_sender_fra` (Helius Sender in Frankfurt), `helius_sender_fra/swqos` (the same host, SWQoS-only),
`jito_fra/bundle` (Jito's bundle endpoint), `node1_fra` (node1 over QUIC), `helius_rpc` (the plain RPC send). The
shipped live config has 35 [measured: `bot/config.live_tiers.json` on `bot/engine/FINAL_MATH_ENGINE_L1.json`].

**Why the copy cannot land.** Each of our buys names a *durable nonce*: a value stored in a small account of ours,
which the transaction carries in place of a recent blockhash. The chain takes the transaction only while the account
holds exactly that value. A probe copy names the real nonce account but carries a value the account does not hold and
can never hold (a hash made for the probe). The slot's leader therefore drops it at its first check, before any fee:
no SOL moves, the nonce does not advance, nothing enters a block. Two more layers sit behind that, in case the first
were ever wrong: the copy's guard deadline is 1,000 slots in the past (our program would revert it), and the buy asks
for more tokens than any curve holds (pump would refuse it). The size written in the copy is 0.001 SOL. [design; the
argument is in the header of `bot/src/relay/probe.rs`]

**What it shows, and what it does not.** It shows, per lane and per envelope (legacy and v1 — the two transaction
formats): that our bytes reach the relay, that the key is accepted, that the relay can read the format, and how long
the round trip takes on a new connection and on a reused one. It does **not** show that a copy lands, that a tip is
high enough for an auction, or that a relay does not drop the copy in silence — node1's tip floor (0.002 SOL on its
page against our 1.1M lamports) stays the user's question to node1 (`docs/RELAY_FACTS.md`). A probe copy is always a
BUY: on the one lane only sells use (`jito_fra`) it is a BUY carrying the sell's tip and priority — it proves the
lane, not the sell template.

### C.1 Before it

Sections A and B.1–B.6 are done: the binary built with `--features laserstream,live`, `.env` with the four keys
(`HELIUS_API_KEY`, `NODE1_API_KEY`, `NOZOMI_API_KEY`, `BLOXROUTE_AUTH_HEADER`), the hot key in place, the nonce
accounts created and their addresses in `keys.nonce_pool` of the live config, `check-config` ending `OK`. The hot key
needs no SOL for the probe. And:

- **No bot may be running on this config** — nor any other bot that uses the same hot key. The probe takes the run's
  own lock on `paths.out_dir` and refuses if a run holds it; it keeps the lock until it ends, so a run started
  meanwhile refuses too. (`sudo systemctl stop hft-bot` first; the scorer may keep running.)
- **A `KILL` or `HALT` file does not matter.** The probe is not a run: it prints the file and its reason and goes on.
  A LIVE run still refuses to start until the file is removed (B.3).
- **Pick a coin**: any pump.fun coin that is trading now and whose curve has not completed (the newest mint in the
  scorer's rows, or one from pump.fun's front page). It is read, never bought. A completed, mayhem or non-SOL coin is
  refused with exit 3 — pick another.
- The probe pins no core and takes no core lock; it can run on a box whose cores are not isolated yet.

### C.2 The dry run — sends nothing

```
bot/target/release/hft-bot --config bot/config.live_tiers.json probe-lanes --mint <a live pump mint>
```

It reads the chain (9 RPC credits), builds all 140 copies (35 lanes × 2 envelopes × 2 copies), checks each one, and
prints the result of every safety check and then the plan, one line per lane: the endpoint, the method, the path(s)
whose fees the copies carry, the tip account, the tip, the priority, the size in bytes, and the quiet time after each
copy. Its last two lines must be

```
DRY RUN: every check passed and nothing was sent. Add --yes to send the 140 copies.
probe-lanes: 9 RPC reads (one credit each); exit 0
```

and its exit code 0. Read the plan before going on: every lane you expect is there, and the tips and priorities are
the ones `check-config` printed for the burst.

The safety checks, in order — any failure is exit 3 and nothing is sent:

| check | what must hold | if it refuses |
|---|---|---|
| 1 | a live config (`mode.shadow: false`) that a live run would start on; the hot key; a build with `live` | fix what the line names (the nonce pool, the shadow seed, a relay key missing from `.env`, a send under a relay's minimum) — the same things `check-config` and a live start refuse |
| 2 | no bot on `paths.out_dir` (its lock is free, its socket refuses) | stop the bot; wait for it to end |
| 3 | the nonce account is in `keys.nonce_pool`, exists, is an initialised nonce account whose authority is the hot key, and holds the same value at processed, confirmed and finalized | *does not exist / not a nonce account / another authority*: the pool names the wrong account — re-run `deploy/scripts/create_nonces.sh` and copy the addresses again. *differs between the commitments*: it was advanced seconds ago — wait half a minute, run again |
| 4 | no probe value equals the account's value or the latest blockhash | cannot happen by construction; if it does, stop and report it |
| 5 | every built copy, re-read from its bytes: its own probe value, the nonce instruction first, signed by the hot key, the guard deadline in the past, 0.001 SOL for an impossible amount, the lane's tip and priority | a bug: stop and report the line |

### C.3 The round — `--yes`

```
bot/target/release/hft-bot --config bot/config.live_tiers.json probe-lanes --mint <a live pump mint> --envelopes legacy,v1 --yes
echo "exit $?"
```

- **Time**: about 75 s for the shipped config: the copies go out one at a time, and after each one nothing is sent
  for that lane's quiet time — 1.1 s after a Jito or bloXroute copy, 0.3 s after node1 and Nozomi, 0.05 s after
  Sender; the plan's last line prints the sum (72 s), the round trips come on top [design]. A node1 lane that cannot
  connect adds about 27 s (four 5 s handshake timeouts and the waits between them) [measured offline].
- **Cost**: no SOL. 11 RPC credits. 12 bloXroute credits (of the account's 60 a minute). Jito sees one request per
  1.1 s at most, whichever region.
- **What it prints**: the same checks and plan, then one line per copy —
  `jito_fra/bundle v1 #0 (a later copy): refused_after_parse — status 200, round trip 31.2 ms, … — body: …` — then
  check 6 and the totals.
- **Check 6**: three seconds after the last copy the nonce account is read again. `check 6 ok: … still holds … —
  nothing landed` is the expected line.

Useful narrower runs: `--lanes node1_fra,node1_ams` (only those lanes; the names are the plan's), `--envelopes legacy`
(one format), `--nonce-account <address>` (another account of the pool; none is used up), `--out <folder>`.

### C.4 The exit code

| exit | meaning | what to do |
|---|---|---|
| 0 | every copy was accepted or refused after parse (dry run: every check passed) | read the rows once anyway (C.6), then C.7 |
| 1 | at least one copy failed on at least one lane | the last lines name the lanes; read their rows (C.6); fix the key, the endpoint or the path; probe that lane again with `--lanes` |
| 2 | a flag or a file could not be read; nothing was sent. (Or, after a round, an output file could not be written: the rows are then in the printed lines) | fix the command (or the folder) |
| 3 | a safety check refused; nothing was sent | the table in C.2 |
| 4 | **ALARM**: the nonce account does not hold the value it held, or could not be read after the round | **do not run live.** C.8 |

### C.5 Where the rows land

In `bot/out_probe_lanes/` (or `--out`), nothing else is written anywhere — no book, no journal, no config:

- `probe_<stamp>.jsonl` — one JSON line per copy sent, written lane by lane as the round goes (a round that is
  interrupted keeps what it had). The evidence: copy it off the box with the run.
- `summary_<stamp>.json` — the round in one object: the config, the engine's hash, the nonce account and its value
  before and after, the slot, the counts, and per lane the outcomes, statuses and round trips.
- `accepts_v1.suggested.json` — per relay, the two config keys the round supports (C.7). Overwritten by each round;
  not written by a round that ended in exit 4.

No file and no printed line carries a key: every relay key and the Helius key are replaced by `<redacted>` wherever a
relay or an error echoes them [measured: the tests and the offline hand check].

### C.6 Reading a row

```
jq -r '[.lane, .envelope, .attempt, .outcome, .status, (.rtt_us/1000|floor), .error, .body] | @tsv' bot/out_probe_lanes/probe_<stamp>.jsonl | column -t -s$'\t' | less -S
jq -r 'select(.outcome=="failed") | [.lane, .envelope, .status, .error, .body] | @tsv' bot/out_probe_lanes/probe_<stamp>.jsonl
```

(`sudo apt install -y jq` once.) The fields that matter:

- `outcome` — one of three:
  - `accepted`: the relay took the copy the way it takes a live one (a JSON-RPC result, a `signature`, a 2xx, node1's
    200). `body` holds what it answered — the signature or the bundle id.
  - `refused_after_parse`: the relay answered with a refusal whose text names the **blockhash** or the **nonce**
    (typically `Blockhash not found`). That is the right refusal for this copy: the relay read the transaction,
    looked up its lifetime and found it stale. It proves the wire, the key and the format — as much as an accept. It
    proves nothing about the tip: the relay stopped before it looked at one. The same outcome is given to a relay
    that simulates the copy on a fresh blockhash of its own and so stops one layer later, at what the probe put there:
    `custom program error: 0xd3` (211, our guard: the deadline has passed) or `0x179a` (6042, pump: too few tokens).
  - `failed`: anything else. Read `status`, `error` and `body`.
- `status` — the HTTP status, or node1's status word. `0` = no answer at all (no connection, a timeout; `error` says
  which). `401` / `403` = the key. `404` / `405` = the path or the method. `429` = a rate limit (the probe paces
  itself under every limit, so a 429 is the relay counting something else — say which lane). `400` with a text about
  deserialising or an unsupported version = the relay cannot read the format.
- `cold` — true on the lane's first copy, which has to open the connection; the later copies find it open. Compare
  `rtt_us` of the first copy with the others: the difference is what a cold connection costs on that lane.
- `rtt_us` — from handing the bytes to the connection until the reply. `total_us` — the whole call; on node1 it also
  holds the QUIC connect and login, which `rtt_us` does not.
- `reconnected` (node1 only) — true when this copy had to make a connection. Expected on the lane's first copy only;
  true on a later one means node1 closed the connection between two copies (0.3 s apart).
- `path`, `fees_of`, `tip_account`, `tip_lamports`, `priority_fee_lamports`, `bytes_len`, `sig` — what the copy was.

**What each relay is expected to answer** — from the vendors' pages; none is measured yet, the first round is the
measurement [pending: the box]:

| relay (lanes) | expected for a stale-nonce copy | what `accepted` proves there | a failure looks like |
|---|---|---|---|
| Helius Sender (`helius_sender_<region>`, `…/swqos`) | `accepted` — it forwards without simulating and answers the signature | the endpoint, the format, and Sender's own rule that a tip and a priority fee are present | a JSON-RPC error about the tip or the priority fee; 429 above 50 a second |
| Helius RPC (`helius_rpc`, the plain path) | `accepted` — `skipPreflight`, it answers the signature | the key and the format | 401 / 403: the Helius key |
| Jito transactions (`jito_fra`) | `accepted` (the signature), or `refused_after_parse` if the block engine simulates | the endpoint and the format | 429: more than one request a second from this IP in that region |
| Jito bundles (`jito_<region>/bundle`) | `accepted` (a bundle id) or `refused_after_parse` (a simulation that stops at the blockhash) | the bundle wire. Not the tip: a bundle that fails simulation is never bid | 400 "bundle must …": the bundle's shape |
| node1 (`node1_<region>`, QUIC) | `accepted` — status 200 | the certificate pin, the login with the UUID, the framing. **Not** that node1 forwards the copy: a tip under its floor is dropped in silence | `status 0` with `handshake timeout` or `auth refused`: the pin (B.5) or `NODE1_API_KEY` |
| Nozomi (`nozomi_<region>`) | `accepted` — 200 with an empty body | the key (`?c=`) and that the bytes arrived. The least of all: the page says it parses nothing before answering, so it says little about v1 | 401 / 403: `NOZOMI_API_KEY`; 429 above 5 a second in that region |
| bloXroute (`bloxroute_<region>`) | `accepted` — `{"signature": …}` | the Authorization header and the plain-text form | 401: `BLOXROUTE_AUTH_HEADER`. **`bloxroute_global`**: the page says plain text is for regional endpoints only, so a refusal there is expected — then that path leaves the burst table (finding E-02). A 400 naming a query parameter: the lane sends both spellings of two parameters on purpose (DECISIONS 88) — report which one it refuses |

A lane passes when all four of its copies (two per envelope) are `accepted` or `refused_after_parse`. A lane that
fails only its v1 copies still passes for a legacy run — `landing.envelope` is `legacy` in the shipped config.

### C.7 `accepts_v1.suggested.json`

```
jq '.relays | to_entries[] | {relay: .key, accepts_v1: .value.accepts_v1, why: .value.accepts_v1_source}' bot/out_probe_lanes/accepts_v1.suggested.json
```

For each relay of the config it holds `accepts_v1` and `accepts_v1_source`. `true` means: **every lane of that relay**
took both copies in **both** envelopes (accepted, or refused after parse). `false` names the lane and the reason: a v1
copy failed; the legacy copy failed too (then the round says nothing about v1); or the lane was not in the round (a
`--lanes` subset, or `--envelopes` without both) — so a suggestion needs one full round with `legacy,v1`.

The probe never edits a config. To record a relay as accepting v1, copy its two keys by hand into `relays.<name>` of
the config, only where `accepts_v1` is `true`. That records the relay's front door, nothing more: a v1 copy has still
never landed through any lane [pending: the box], Nozomi's accept says the least (above), and `landing.envelope` stays
`legacy` until the user decides otherwise — the bot refuses a v1 run through a relay without the key, and recording
the key does not switch v1 on.

### C.8 Exit 4 — the nonce account moved

The round ends with `ALARM: the nonce account … MOVED / CHANGED / UNKNOWN`. A probe copy cannot advance the nonce, so
one of two things happened: something else used the account during the round (a bot on another config with the same
hot key, a `create_nonces.sh` or a RECLAIM by hand), or a probe copy landed — which would mean the construction is
wrong. Until it is known which: **no live run.**

```
solana transaction-history <the nonce account> --limit 5       # what touched it, and when
solana balance $(cat ~/.config/hft/keys/hot.pubkey)            # a landed copy would have cost a fee
jq -r .sig bot/out_probe_lanes/probe_<stamp>.jsonl             # the probe's own signatures, to compare
```

If a signature of the history is one of the probe's rows, stop and report it with the row: that is a bug in the probe,
and the money at risk per landed copy is its fee (the guard reverts the buy and the tip). If none is, find what else
ran, stop it, and run the probe again. `UNKNOWN` (the read failed three times) is treated the same way: read the
account by hand, then run again.

### C.9 When to run it again

Before the first live run on a box, and again after any change to: a relay's endpoint, key, certificate pin or tip
list; the engine's burst table or tips; the bot's send path or its transaction templates (a rebuild from another
commit); the box's IP. A lane that was added or changed alone can be probed alone with `--lanes`.

## 10. Known gaps

A curve that completes while we hold it pauses the position (the `curves` account filter sees `complete`, or a 6005)
— the bot's PumpSwap exit is not built; **the hand is `bot/target/release/hft-amm-sell <config> <position_id|mint>`**
(dry: prints the pool, the tier and the quote; `--yes` sends one copy through the RPC with preflight; ≈ 8 credits).
First used 03:09Z on position 73: 0.01 SOL in, 0.0285 SOL out through `sell_keep_amm` (sig `2n5BNKA4…`). A fill the stream missed and `getTransaction` recovered has no block index (`fill_index_unknown`, excluded from
the statistic). The side-wallet set is not in the follow list: `k` counts every other buyer, so σ is a lower bound
(conservative). (The "one slot late" boundary note of the trial is fixed: since 2026-10-03 only the
backbone moves the slot boundary, DECISIONS 91(c).) A landed buy whose fill the RPC cannot return after four tries is booked
from its seeded account's balance (`fill_source: seeded_balance`), also outside the statistic. A token account the bot did
not create (an airdrop) is recorded once (`orphans_ignored`) and never booked.


## 12. The buy burst and the leader map (2026-09-30; corrected 2026-10-03; not yet run on any box)

`bot/config.live_tiers.json` is the live config (the 35-path burst of DECISIONS 79–88 + the three feeds); `bot/config.burst.json` is the same
send with LaserStream alone. 35 paths per BUY under one nonce, the fees from the engine's `landing.burst` table (L1). Before its first run: (0) the nonce accounts — every live-shaped config ships with an empty
`keys.nonce_pool` since 2026-09-30 (the 2026-09-22 accounts are closed; a live run refuses an empty pool): on the new server,
with the new hot key, `deploy/scripts/create_nonces.sh 4` (dry) then `--yes`, and copy the pubkeys from
`~/.config/hft/keys/nonces/pool.json` into `keys.nonce_pool` of the config; (0b) the envelope stays `legacy` until the per-lane
v1 probe (a stale-nonce copy through every lane, no SOL) has filled `relays.<name>.accepts_v1` / `accepts_v1_source` — a v1
config through a lane without the key is refused at start by name; (1) `cp deploy/systemd/hft-leader-regions.{service,timer} /etc/systemd/system/`,
`systemctl enable --now hft-leader-regions.timer`, then `systemctl start hft-leader-regions.service` once and check
`bot/out_burst/leader_regions.json` exists and `bot/logs_burst/leader_regions.log` says how many identities were placed
(`IPINFO_TOKEN` in `scorer/.env` raises the free tier's lookup cap; without it the first days map fewer validators and the
leader copy falls back to fra more often — counted as `leader_region_fallback` in `counters.json`); (2) `hft-bot check-config
bot/config.live_tiers.json` prints the resolved plan (`burst: 35 paths at rung 1800000 …`) or names the missing relay, endpoint or
minimum (with an empty nonce pool it stops at `live mode needs keys.hot_keypair_path and 2..=8 keys.nonce_pool entries` — by design);
(3) a shadow run of `bot/config.shadow_live_tiers.json`, the live config's twin (flipping `mode.shadow` alone in a live config is refused:
`HotKeyInShadow`) — 35 copy lines per intent, one nonce, distinct signatures, `region` filled where the map placed the leader; (4) the SVM harness on a recorded intents line; (5) live only on
the user's go (CLAUDE.md §7). Jito's 1 request/s/IP is shared by the sells' lane and the bundle lane — one rate bucket per relay
in the bot since 2026-09-30, so a sell inside a burst's second is refused `rate_limited` in `relay_log` rather than 429'd.


## 13. The shred tier (2026-10-03, DECISIONS 91; never run on any box)

Design and evidence: `docs/SHRED_FEED.md`. Config: `bot/config.tiers.json` (shadow; pre-confirmations by signer, decoded
shreds on, raw shreds off, LaserStream backbone). Nothing in this section spends SOL.

**A. Decoded shreds — no purchase, any paid plan.** (First: the shadow seed in the config, section B step 1; LaserStream and
pre-confirmations need the Professional key; the follow list must exist — the scorer has to have run.)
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

**[2026-10-04, DECISIONS 98: the live config and its shadow twin act on the FIRST sight of every trigger
(`act_without_outcome` all four cells on); the sentence below describes `config.tiers.json`, the measurement config,
which keeps `false`. On the twin read `acted_without_outcome`, `triggers_unconfirmed`, `sightings_false_by_cell` and
`leads_suspended`: the false triggers the live run would pay a reverted buy for.]** The shadow window runs with
`streams.act_without_outcome: false` — a shred copy is a `sighting`, the decision is made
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
Setting `act_without_outcome: true` (since DECISIONS 98 the live config's own setting) shows what deciding on the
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

# History — the 2026-09-22 trial on the old netcup box (kept for the record; do not follow)

Box: netcup RS 2000, Nuremberg, `hft@159.195.66.100` (`ssh hft-vps`). The hot key `SWATm6pT…` was swept and the nonce
accounts closed on 2026-09-22; the box was replaced on 2026-09-27 and its disk is gone. `config.live.json`,
`config.probe*.json` and `config.feeds.json` named below are the trial's configs.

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

## 11. Isolated core — done

`isolcpus=7 nohz_full=7 rcu_nocbs=7` is in the kernel line (rebooted 2026-09-21 16:33Z); `ops.hot_core = 7`,
`ops.require_pinning = true` in every bot config: the bot refuses to start if the pin fails.
