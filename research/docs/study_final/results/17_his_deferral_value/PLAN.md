# 17 — does the target's own "hold while green" pay HIM? (descriptive, on his positions; plan written before running)

The user's question: he visibly skips a scheduled sell when there is buying on the 1-second candle; if that does
not pay on our data, why does he always do it? Step 09 established WHEN he holds; step 10 replayed the rule on
OUR triggers. Neither valued his own deferrals on his own coins. This step does, with no rule derived or chosen.

- Units: exactly step 09's scheduled ticks (ladder positions L40/L35/L30, in-scope, covered; tick = previous landed
  chunk's slot + the type's modal spacing 6/8/8; "held" = no sell attempt within ±2 slots; "fired" otherwise).
- The chunk that was due at the tick = his next landed chunk, T tokens (tok_pre − tok_post; closed account = all).
- **Held ticks:** SOL the chunk would have fetched at the scheduled tick (pool at the end of the slot before the
  tick) against SOL it fetched when he actually sold it (pool at the end of the slot before his sale). Return =
  ratio − 1. Fees and the tip are the same in both cases (one sell either way), so the pool value is the whole
  difference.
- **Fired ticks (the counterfactual):** had he deferred by one spacing instead: the pool one spacing later with
  his own sold tokens put back (constant product), against what he got. If his holding is skilled, deferral must
  pay more on the ticks he chose to hold than it would have on the ticks he chose to sell.
- Also the same fixed one-spacing horizon on held ticks, so held and fired are compared like for like.
- Cuts (fixed now): all; price ≥ 1.10 × previous chunk at the tick (true / false); his derive / confirm halves
  (entry slot 447,304,067). Mean ± SE clustered by coin, median, share positive, n.
