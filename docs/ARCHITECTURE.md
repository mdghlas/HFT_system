# Architecture

Four processes, three crates, one machine in Frankfurt. Tags as in `CLAUDE.md`: [measured], [design],
[pending: study].

## 1. Processes

| process | crate | role | may it block the hot path? |
|---|---|---|---|
| `pump-scorer` | `scorer/` (exists) | scores wallets and creators; rewrites `out/follow_list.json` every report round | never touches it — separate process, own cgroup |
| `hft-bot` | `bot/` | streams → detect → decide → land → manage positions → exit | **is** the hot path |
| `hft-tui` | `tui/` | renders the bot's event stream | never — separate process over a lossy socket |
| the program | `program/` | on-chain executor | n/a |

## 2. Data flow in the bot

```
                 ┌──────────────── ingest threads (one per stream) ────────────────┐
 preconf ws ────►│ parse frame → bincode tx → tier-1 detect → enqueue Candidate     │──► SPSC ring ──► HOT THREAD (pinned core)
 laserstream ───►│ trade / create events → PositionBook + CurveState + confirmations│         decide(Candidate) → build from template
 backfill ──────►│ fills gaps after any stream gap                                 │         → sign → fan out to N relays
                 └─────────────────────────────────────────────────────────────────┘                    │
                                                                                                        ▼
 metrics: every stage pushes to a bounded broadcast channel (drop on full) ──────────────► unix socket ──► hft-tui
```

**Hot thread** [design]: no allocation per message (arena + pre-built transaction templates with the
blockhash refreshed by a side thread), no logging (metrics only), no locks shared with ingest (single
producer / single consumer rings), no syscalls other than the sends. Target: Candidate-in to bytes-on-
the-wire under 1 ms; the remaining budget is network.

**Dedup** [design]: the same trigger can arrive from pre-confirmation, node1 and LaserStream. Key on
signature; act on the first arrival; use later arrivals only to confirm or to fill missing fields.

**Confirmation** [design]: an entry is *open* only when LaserStream reports our buy landed. Copies that
failed are counted (they cost fees) but never open a position. Until confirmation, the position is
*pending* with a timeout of a few slots.

## 3. The detector: two tiers [design]

Pre-confirmation-class feeds deliver the transaction as submitted — top-level instructions and account
keys, **no logs, no events, no inner instructions** [measured: `NODE1_PROBE.md` payload format;
pre-confirmation payload shape must be confirmed on the trial]. So the bot must recognise a trade from
the instruction itself.

- **Tier 1 — layout-free, never wrong about "who and which coin":** a top-level instruction whose
  account list contains the pump.fun program (`6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`) or PumpSwap
  (`pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`), a bonding-curve or pool account, and a **listed
  wallet as a signer**, is a pump trade by that wallet on that coin, whatever router wrapped it. A
  creator launch is the pump.fun `create` instruction with a listed creator as signer.
- **Tier 2 — layout, gives side and size:** decode the top-level instruction with the verified layouts
  (`research/docs/verified/axiom_verified.json`, `padre_verified.json`, `pumpfun_mobile_verified.json`,
  the pump.fun IDLs in `research/docs/idls/`; 84% of LaunchLab trades are router-wrapped — Axiom 47%,
  Jupiter 15%, DFlow 8%, GMGN 5%, Padre 3% [measured: `research/recovered/RESUME_STATE.md`]).
- **When tier 2 fails:** either wait for the LaserStream trade event (lands next slot, exact side and
  size) or enter with the class's default size [pending: study]. Count unknown layouts; alarm when the
  rate rises; that is how a terminal update is noticed within minutes, not days.
- **Transaction versions:** legacy, v0 and **v1** (mainnet since ~2026-09-15; envelope byte `0x81`;
  compute budget possibly in `transactionConfig`). Every subscription requests version 1; a parser that
  stops at v0 silently loses the newest senders [measured: `TX_VERSION_1_BLINDNESS.md`].
- **Sells matter too:** a listed wallet's sell is an exit signal for positions that copied it
  (`lead_sell` in the study's rows).

Address-list capacity: pre-confirmation 500 per list, LaserStream 10M [measured: `STREAM_LIMITS.md`].
The follow list is capped at 500 for that reason.

## 4. The program [design; layouts copied from `research/docs/verified/target_system.json`]

Pinocchio, no framework, no state accounts of our own. Two instructions:

```
buy_guarded  { deadline_slot: u64, sol_in: u64, min_tokens_out: u64, tracked_balance_min: u64 }
             accounts: payer, mint, bonding curve (or PumpSwap pool), our token account, pump program,
                       tracked_wallet (read-only), tracked wallet's token account (read-only), system, token
             aborts: Clock.slot > deadline_slot; tracked token balance < tracked_balance_min;
                     tokens received < min_tokens_out
sell_keep    { tokens_to_keep: u64, min_sol_out: u64 }
             sells (balance − tokens_to_keep); aborts if SOL out < min_sol_out
```

The tip is a system transfer instruction in the same transaction, one per relay copy. Copies of one
intent are identical except for the tip destination; the first to land makes the rest abort on the guard
or on `min_tokens_out` (his Custom(0) / Custom(170) pattern). **No list logic, no config accounts, no
upgrade without the cold key.**

## 5. Landing engine [design, copied from his measured practice]

- One intent → N copies → N relays in parallel: Helius Sender `fra-sender` (dual routing: Jito auction +
  stake-weighted direct; tip tiers 0.001 SOL / 0.000005 SOL), Jito Frankfurt block engine (8 tip
  accounts, pick at random), and the relays the target uses by volume (Nozomi, bloom), kept or dropped
  from live landing counts [measured: `COLOCATION_AND_LANDING.md`, `CENSUS_RESULT.md`].
- Flat tips per relay and side, as constants in the results file, starting from his: 1,100,000 lamports
  on buys, 1,000,000 on sells for node1-class relays, 110,000 on Jito sells.
- Priority fee per class from the study; his median failed buy cost 12.7M lamports — the failure budget
  is a first-class number in risk.
- Durable nonces for pre-signed templates are optional; measure whether they beat blockhash refresh.

## 6. Exit engine [shared implementation exists: `scorer/src/exit_engine.rs`]

`ExitSpec { base: BaseExit, overlay: SkipOverlay { enabled, price_ratio: 1.10, flow_arm, flow_window,
max_deferrals: 1, step_slots }, protect: Protect }`, evaluated at the end of every slot, with the
precedence in `research/docs/EXIT_ENGINE_SKIP_OVERLAY.md`. The bot, the scorer and the study run the same
code so a confirmed rule cannot drift between them. Which `base` per class and whether `overlay.enabled`
is true is [pending: study]. Protective exits (lead sold, creator sold, timeout) are part of `protect`.

## 7. Position book and curve state [design]

From LaserStream trade events: for every coin we hold, the virtual reserves after each trade
(`price_end_k`, `vs_end_k`, `vt_end_k` in the study's rows are the same quantities), net flow per slot,
and whether the lead or the creator sold. This is what the exit engine reads. It is also what the tails
recorded for 90 slots — the live book and the study's tails must compute identical numbers.

## 8. Risk and control [design; the user sets every number]

Hard caps: open positions, SOL per position, SOL per hour, failed-copy fees per hour, credits per day.
A kill switch (file or signal) that stops sending within one slot and lets open positions exit by rule.
Spend gates: shadow → 0.01 SOL round trip → 0.05–0.10 SOL → ≤0.75 SOL per position → the study's size.

## 9. The monitor [design]

`hft-tui` (ratatui + crossterm) connects to the bot's Unix socket and renders a lossy event stream. If it
disconnects, the bot notices nothing. Panels: streams (slot age, msgs/s, gaps, reconnects, per feed), the
list (size, last reload, top entries), triggers (seen / acted / skipped + reason, last 50), positions
(coin, entry slot, entry price, size, chunks done, held, unrealised, next tick), landing (per relay:
sent / landed / failed, index in block, ms trigger→landed), costs (fees, tips, failed-copy fees, credits),
P&L (hour, day, since start), errors (last 20). Attach on the VPS with `hft-tui` inside tmux; it costs
the bot nothing.

## 10. Crates and libraries [design, to confirm at build time]

`tokio`, `yellowstone-grpc-client` (LaserStream), `tokio-tungstenite` (pre-confirmation ws),
`solana-sdk` / `solana-client` (or a slimmer RPC layer), `bincode`, `borsh`, `ed25519-dalek` for
signing in the hot thread, `pinocchio` for the program, `ratatui` + `crossterm` for the TUI,
`core_affinity` for pinning. The SDK and any bincode decoder must support **transaction version 1**. The workspace is three crates with separate targets: the program builds
with `cargo build-sbf`, never in the same `cargo build` as the bot.

---

**Status note, 2026-09-27** (appended at the end so no cited line number moves). Parts of this document are stale. The pre-confirmation-first trigger assumed a lead of 100–400 ms over processed; the measured lead is 7–9 ms (`docs/DECISIONS.md` 70). Streams are Helius only, and node1 is a transaction relay, not a stream (decision 73a). The trial's box was a Nuremberg VPS, not Frankfurt. `buy_guarded` was superseded by `program/SPEC_CORE.md` (the guard plus pump's own buy). Current state: `CLAUDE.md`, `docs/NEXT_SESSION.md`, `docs/PLACEMENT_LEVERS.md`.
