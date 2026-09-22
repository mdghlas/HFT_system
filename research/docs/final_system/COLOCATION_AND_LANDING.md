# Where to colocate, and how landing actually works (researched 2026-09-14)

Fills the gap the design admitted: `LIVE_SYSTEM_DESIGN.md` proposed Frankfurt, Amsterdam or Newark
but contained **no validator-geography evidence**. There is now evidence, and it points at Frankfurt.

## 1. Where block-producing stake sits (2026)

Leaders are chosen **stake-weighted**, so what matters is where the stake is, not where the machines
are. Those two diverge sharply.

- Europe holds about **72.9% of leader slots**; Germany about **36.1%**.
- **Frankfurt alone: about 35.3% of leader slots.**
- **Frankfurt plus Amsterdam: about 52% of block production and 53% of stake.**
- Counting machines misleads: the US has ~37% of validator *nodes* but only ~18% of *stake*
  (Helius, "Measuring Solana's Decentralization").
- Direction of travel: Frankfurt was ~25.9% of leader slots in July 2026 and ~35% by September.
- **Hosting concentration:** TeraSwitch and Latitude.sh are the two largest hosts of validator stake,
  together carrying roughly 43-46% of it. Useful mainly as a correlated-outage risk.
  **Correction (2026-09-14):** an earlier version of this bullet claimed that `fra.node1.me` being on
  AS20326 TeraSwitch corroborated node1's colocation. **That inference is withdrawn** - Helius's own
  `fra-sender.helius-rpc.com` and `beta.helius-rpc.com` are on the same ASN in the same city, so
  sitting on TeraSwitch distinguishes nothing between vendors. See `NODE1_PROBE.md` section 4.

**Confidence.** The direction (Europe dominant, Frankfurt consolidating) is cross-confirmed. The
exact 35% and the speed of the jump come from a single provider's report re-reported by several
outlets, so treat the number as provisional and re-measure it ourselves before committing capital.

## 2. Colocation

**Frankfurt primary, Amsterdam failover.** Leaders rotate every few slots, so the goal is not to sit
next to one validator but inside the densest cloud of leader stake. Frankfurt/Amsterdam is that cloud,
and Frankfurt's position is reinforced by DE-CIX, one of the largest internet exchanges in the world.

Indicative latency (vendor blog, not independent): bare metal in Falkenstein or Equinix FR5 reaches
Frankfurt Solana clusters in about 1.2 ms; AWS eu-central-1 about 1.5-2.5 ms. One cited measurement
puts Frankfurt about 72 ms from the median leader against about 140 ms from US-East.

Still to measure ourselves: round-trip time from the candidate box to each landing endpoint and to the
top-stake leaders' own sockets; whether a second Newark box earns its keep against the ~18-20% US
leader stake.

## 3. Tip accounts: the common misconception

**A tip account is not a validator and has no leader share.** Jito uses a fixed set of **8 tip
accounts**, which are on-chain accounts of its tip-payment program. Jito's own documentation says to
pick one at random; the only reason to rotate is to avoid several senders writing to the same account
in one block. Jito also states that tips do not prioritise transactions at validators that are not
running its client at all.

**What actually decides whether a transaction lands with the current leader:**

1. **The relay region you submit to.** Jito runs block engines in Amsterdam, Dublin, Frankfurt,
   London, New York, Salt Lake City, Singapore and Tokyo. Pick the one inside the leader cloud.
2. **Whether the current leader runs a compatible client.** If it does not, no tip of any size makes a
   bundle land there.

Reported reach varies by definition: roughly 94-95% of stake runs a Jito-compatible client and the
block engine is cited at ~98% of stake, while the newer BAM layer is only ~33%. Sources range from
54% to 98% depending on what is being counted, so treat "most but not all leaders" as the safe read.

**Why Helius Sender beats Jito alone.** Sender submits in parallel to Jito's auction **and** over
stake-weighted connections straight to validators, so it also covers the leaders that do not run
Jito. Regional endpoints include `fra-sender`, `ams-sender` and `ewr-sender`. Tip tiers: about
**0.001 SOL** for the full priority routing, and about **0.000005 SOL** for the stake-weighted-only
tier. This supersedes the unresolved 0.0002 vs 0.001 SOL conflict noted earlier: there are tiers.

## 4. Recommendation

- **Colocate in Frankfurt**, Amsterdam as failover.
- **Launch with two lanes:** Helius Sender `fra-sender` (dual-routing) as primary, and the Jito
  Frankfurt block engine for bundle control, rotating randomly across the 8 tip accounts purely to
  avoid contention.
- **Newark only if measured to pay for itself.**
- `node1` stays unavailable, and remains the biggest known gap against the target.

## 5. Changes coming that tighten the timing budget

**Correction (2026-09-14): the slot-time reduction is already live.** Slot time is **350 ms, not
400 ms** - SIMD-0525 activated at epoch 1020 on 2026-08-22, the first reduction since the network
launched. Further steps toward 200 ms are proposed. Separately, SIMD-0497 would cut a leader's run of
consecutive slots from 4 to 2; that one is still a proposal and its status must be confirmed at launch.
Both shorten the window a transaction has to arrive in, which raises the value of sitting in the dense
leader cloud and of a short path to the relay.
