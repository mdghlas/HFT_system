# Glossary — the terms used in this directory, in plain words

- **Slot** — Solana's unit of time and of blocks: one leader produces one block per slot; a slot is
  350 ms since 2026-08-22.
- **Leader** — the validator producing the current block. Leaders rotate by stake weight.
- **Index in the block (txi)** — the position of a transaction inside its block. Lower means earlier in
  the slot. The target's position *relative to the trigger* is what matters, never the absolute number.
- **Shred** — the small pieces a leader broadcasts a block in, as it builds it. Seeing shreds is seeing
  the block before it is confirmed.
- **Pre-confirmation** — a stream that delivers transactions as the leader packs them, before the block
  is confirmed. The tier the target uses.
- **Processed / confirmed / finalized** — commitment levels: the block was executed by one node / voted
  by a supermajority / locked in. RPC streams deliver at one of these, 100–400 ms after execution.
- **LaserStream / Geyser / Yellowstone** — Helius's gRPC firehose of chain events (Yellowstone is the
  protocol format). Post-execution, but faster than a websocket, with replay.
- **Relay** — a paid service that forwards a signed transaction straight to the current leader instead
  of through public gossip: Helius Sender, Jito, node1, Nozomi, bloom and others.
- **Tip** — a plain SOL transfer to a relay's account, included in the transaction, paying for the relay.
  Tips on transactions that fail are reverted (not paid).
- **Priority fee** — `compute unit price × compute unit limit`, paid to the leader whether the
  transaction succeeds or fails. The target's failed buys cost ~12.7M lamports each on average.
- **Bundle** — several transactions submitted to Jito to be executed atomically in order. A backrun bundle
  places yours right after someone else's.
- **Multicast** — sending copies of one transaction to several relays at once; the first to land wins
  and the rest fail on a guard.
- **Guard** — an on-chain check that aborts a transaction unless a condition holds: for the target, the
  tracked wallet still holds at least a snapshot balance.
- **Tokens to keep** — how the target's router expresses a sell: sell everything except this many tokens.
- **Bonding curve** — pump.fun's pricing for a new coin before it graduates: price rises with tokens
  bought, by a formula on virtual reserves.
- **PumpSwap (AMM)** — the pool a pump.fun coin moves to after it graduates from the curve.
- **Graduation / complete** — the moment a coin leaves the curve for the AMM.
- **Creation slot / creation snipe** — the slot the coin was created in; a buy landed in that same slot.
- **Trigger** — a listed wallet's buy (lane W) or a listed creator's launch (lane C) that the bot may
  copy.
- **Lane** — W = wallet-following, C = creator-following, in the scorer. The target's own lane byte:
  1/0 = creation snipes, 16 = wallet copies.
- **Follow list** — `scorer/out/follow_list.json`: up to 500 wallets and creators that passed every gate,
  each with its measured edge, class and hints.
- **Gate** — a rule that excludes a wallet from the list: creation buyer, dev side wallet, thin history,
  buys tops, crowd rider, unseparated from zero, same entity.
- **Consistency gate** — proposed rule: profitable in both halves of its own prior history. Measured to
  separate about 20× better than requiring more history.
- **Edge per SOL** — SOL of profit per 1 SOL of position, net of pump.fun's 1.25% fee per side and
  relay tips, at the fill a copy can actually get.
- **Reachable fill / position 1** — the place in the slot a copy can actually land behind the trigger;
  position 1 is right behind it.
- **Tie set** — the group of policies a result cannot separate from each other at two standard errors.
  Reported instead of a single "winner".
- **Rows / tails** — the study's recordings: one row per trigger with 21 slots of what followed; the tail
  extends it to slot 90.
- **Voided / dropped** — voided: trigger windows the scorer knows it missed; dropped: notifications
  discarded when its channel filled, affecting slots it never marked.
- **Durable nonce** — a way to keep a pre-signed transaction valid beyond the usual ~1–2 minute
  blockhash window.
- **Compute-budget tail** — extra bytes the target appends to the compute-budget instruction: his signal
  id, lane, attempt and class. It identified him; we do not write one.
- **Transaction version 1** — a transaction format live on mainnet since ~2026-09-15: a new envelope
  (first byte `0x81`) whose message may carry the compute budget in a `transactionConfig` field. A
  subscriber or fetcher that asks for version 0 does not get these transactions.
- **Pinocchio** — a minimal Solana program framework in Rust, used for the executor.
- **CPI / inner instruction** — a program calling another program. Only visible after execution, in the
  metadata; not in the transaction as submitted.
