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
