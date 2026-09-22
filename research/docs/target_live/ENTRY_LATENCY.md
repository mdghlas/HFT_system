# How fast the target enters, measured against our own recordings — 2026-09-16

Method: his 42,057 decoded transactions (2026-09-13 16:08 → 09-16 17:04, 73 h; **reproduced on the complete
46,985-row decode including version-1 transactions on 2026-09-16: same-slot 52% / next 33%, index gap
p10/p50/p90 44/356/1,073, lanes 84%/16% — no published figure moved**) joined to the scorer's
recorded triggers on the same coins (`~/study_archive/day5_2026-09-16/rows`). Scripts and raw output:
`~/target_wallet_live/analysis/`. Uses only join fields (mint, slot, index, age, lead wallet) — no outcome
data was read.

**Relation to `docs/final_system/VISIBILITY_LATENCY.md` (2026-09-14).** That note drew the right line:
*pre-execution* sight (a private tap before the leader executes) is **not** established, and
*pre-confirmation-class* sight (seeing a transaction as the leader packs it, before the block confirms)
**is** established. What was wrong was the assistant's own summary of it in conversation on 09-14 and
09-16 — "he sees the trade after it lands; a post-execution stream is enough" — which rested on his
*absolute* position in the block (median ~600) and on "4 of 694 guarded buys landed", a count of copies:
he sprays ~20 copies per intent, so by intent it is 4 of 36. This file quantifies the pre-confirmation-class
tier on 73 hours of his transactions, measured relative to the trigger:

## Two strategies, told apart by the lane byte in his compute-budget tail

| lane byte | landed entries | slots since the coin was created | what it is |
|---|---|---|---|
| 1 and 0 | 1,420 | **84% in the creation slot**, 16% the slot after | creation snipes |
| 16 | 1,062 | 1% creation slot; 56% more than 100 slots old | wallet-following (the guarded 0x1c is always 16) |

About half of everything he lands is a creation-slot snipe.

## Creation snipes (lane 1/0, n = 1,333 with the create in our rows)

- **Same slot as the earliest recorded buy in the creation slot: 89.5%** (1,193); next slot 10%; later 0.2%.
- His index minus the first recorded sniper's index, same slot: **p10 / p50 / p90 = 0 / 25 / 266.** In at
  least 10% of cases he *is* the first recorded buyer. Never meaningfully ahead of the create.
- Absolute index in the block p50 620.

## Wallet copies on older coins (guarded 0x1c/0x22, the wallet named in account 19; n = 1,881 copies)

- Coin age at the tracked wallet's buy: **always > 1 slot** (0 creation-slot cases) — these are real copies.
- Offset from the tracked wallet's buy: **52% same slot, 33% next slot**, 2% +2, 3% +3–5, 10% > 20.
- Same slot: his index minus theirs **p10 / p50 / p90 = 44 / 362 / 1,075; never ahead; never at +1**
  (so no backrun bundles now — the 2026-09-01 decode saw index +1 on a bundle lane; that is gone).
- The tracked wallets themselves land at index p50 ~200 in those slots and are never creation snipers.
- By intent: 35 intents, 694 copies (~20 per intent), **4 intents landed (11%)** — the on-chain balance
  guard and slippage abort most copies. His landings come overwhelmingly from direct and router buys
  (direct `buy_exact_sol_in`: 691 intents, 277 landed = 40%; router 0x0e: 173 intents, 172 landed).
- 694 of 739 guarded copies carry a **positive** snapshot of the tracked wallet's post-buy balance: he
  knew their buy size when he built the copy.

## Time scale

A slot is **350 ms** (SIMD-0525, live since 2026-08-22). Blocks in this window hold at least ~1,400
transactions (his own p90 index is 1,207; his tracked wallets' p90 is 1,136–1,308), so +25 transactions is
under 10 ms and +362 is under ~100 ms. Landing 89.5% of creation snipes in the creation slot, among the
first snipers, and half of wallet copies in the tracked wallet's own slot, is not reachable from a
post-execution RPC stream (processed or confirmed commitment through an RPC node), which delivers
100–400 ms after the leader executes. **He sees transactions at shred / pre-confirmation level and
submits straight to the leader** (node1-prefixed tip accounts for volume, Jito for value, per his tips;
whether those node1 accounts are node1.me's is not established — see `NODE1_PROBE.md` §2). That is the
design assumption for the live system.

## What this does and does not say about his edge

It establishes that speed is *necessary* for him: half his entries exist only because he is in the
creation slot. It does not establish that speed is *sufficient*. Whether a creation snipe at index ~25
pays, and whether a copy at +70–100 ms pays, is what the study measures per class; the consistency
finding (selection ~20× more valuable than depth) says which creators and wallets matter as much as
being fast. His edge is speed × selection × exits, and the study's job is to price each factor.

## Caveat

3,315 of his 45,468 fetched bodies (7%) came back empty from Helius because they were fetched before
being indexed, and the fetcher recorded them as done. They are concentrated in the last ~17 hours and
are refetchable; nothing above depends on them, but the fetcher must retry nulls (fix pending).
