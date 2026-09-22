# Exit engine with the target's skip overlay (design, 2026-09-13)

## The idea

Every position has a **base exit** — the schedule its wallet or creator class calls for (flip,
hold 4-10, hold with the lead-sell exit, ladder...). On top of it runs one **skip overlay**, the
rule reverse-engineered from the target wallet: at each **scheduled** sale, if buying is still
coming in, the sale is skipped and re-checked a little later; once the buying fades, the schedule
resumes. The overlay only ever **delays** a scheduled sale. It never sells early, and it never
delays a protective exit.

The rule is **online**: every decision uses only what has already happened (this slot's flow, the
price now against the last sale). A position never needs to know slot 90 to decide at slot 6. What
needs a longer record is *evaluating* whether the overlay pays, because a deferred sale lands later;
with the recorder's 20-slot horizon that is why the study caps deferrals and clamps at slot 20.

## The rule, exactly (measured on the target, `math_engine_blueprint.json` → `momentum_hold_skip_rule`)

At a scheduled tick `k` (slots since our fill slot), **skip** the sale when either holds:

- **price**: `price_k ≥ 1.10 × reference`, where the reference is the market price (our own trades
  excluded) at the slot the previous chunk landed, or `price_{k-1}` for the first chunk
  (`PRE_REGISTRATION.md` §2.1);
- **flow**: net buy flow is positive — `flow > 0`.

Otherwise **fire** the sale. A skipped chunk is re-evaluated `step` slots later; later chunks are
scheduled from the slot the previous chunk actually landed (the target's chained clock).

Evidence: skipping rises to 57.7% of ticks at ≥ 1.1× the previous chunk (0% below 0.9×); median
net flow +1.63 SOL on skipped ticks against ≤ 0 on fired ones; the target has no stop-loss.

| Parameter | Default | Status |
|---|---|---|
| `price_ratio` | 1.10 | measured on the target |
| flow condition | net flow > 0 | measured on the target |
| flow arm | **all-wallet** net flow (buys − sells of every wallet but ours) | pre-registered primary (§1.2); non-affiliated flow is the secondary arm |
| flow window | this slot (`k`) | pre-registered for H2; "since the previous chunk" (the target's form) is an exploratory arm |
| `max_deferrals` per chunk | **1** | design, not measured (§1.1); 2 is a named secondary arm |
| `step_slots` | 1 for single-sale bases; the ladder's tick spacing for ladders | design |
| study clamp | fire slot ≤ H = 20 | pre-registered (§2.1) |

Our own trades never count as flow (the bot's own sell would otherwise read as "buying faded").

## Order of precedence, evaluated at the end of every slot

1. **Protective exits — never skipped:** the lead (creator on a launch, tracked wallet on a copy)
   or the creator sells ≥ 0.5 SOL → sell all; the creator's hard deadline (`hard_deadline_slots`)
   → sell all one slot before it; a stop the base policy carries (`hold_k_stop`'s 0.85 × peak);
   the hard timeout (90 slots creation, 150 cut-in, `LIVE_SYSTEM_DESIGN.md` §7).
2. **The base policy's scheduled sale at `k`**, passed through the overlay: fire, or defer by
   `step_slots` while deferrals remain.
3. Otherwise hold.

State-driven policies keep their own logic: `flow` already sells when flow turns ≤ 0, so the
overlay adds nothing to it and is off for it; `trail` and `hold_k_stop` keep their stops, and only
their time-based final sale can be deferred.

## Per-wallet configuration: one machine-readable spec per position

`follow_list.json` today describes each entry's exit in words (`bot_hints.exit.checkpoints`). The
engine needs a spec it can execute, derived from `bot_hints.exit.policy` and the entry's figures:

```json
{
  "base": {"kind": "hold", "k": 7},                 // flip = {"kind":"hold","k":1}; ladder = {"kind":"ladder","chunks":[[k,pct],...]}
  "overlay": {"enabled": false, "price_ratio": 1.10, "flow_arm": "all_wallet",
              "flow_window": "slot", "max_deferrals": 1, "step_slots": 1},
  "protect": {"lead_sell_sol": 0.5, "deadline_slot": 5, "timeout_slots": 150, "peak_stop": null}
}
```

The bot builds one `ExitSpec` per position at entry and never changes it mid-position.
`overrides.json` can pin a spec per address. The overlay's `enabled` is **off** until the study
decides (below); in the meantime the bot runs it in **shadow**: it executes the base schedule and
logs, per tick, what the overlay would have done, into `realized.jsonl`.

A caution on "each wallet's best exit": the scorer picks `best_exit` from twelve policies per wallet
only on ≥ 30 rows and a margin over the class default, and reports `n_within_1se` — how many
policies are statistically tied with it. A large tie count means the answer is the policy family,
not that particular k. Choosing the best of twelve on a few dozen rows is exactly the best-of-N
noise the study rules out, so most entries correctly fall back to their class default (flip on 351
of today's 500).

## Where the evidence stands, and the go / no-go

- For: the target's own 48 hours (strong), and a stated mechanism.
- Against: in our v3 data, exits that **react to flow** lost to fixed holds (`MATH_ENGINE_V3.md`
  §1.4) — flow behind the fill arrives in later slots. The overlay differs (it only delays), which
  is exactly what H2 tests.
- **Decision**: the five-day study's H1 (do flow > 0 and a +10% price move predict the next four
  slots?) and H2 (does one deferral beat the pure hold on the pre-registered cells: lane C good and
  unknown on `hold_6`, lane W hot × active ≥ 2 SOL on `hold_7`). If H1 holds and H2 passes §6, the
  overlay is enabled on the cells H2 passed and stays in shadow elsewhere. If not, it stays in
  shadow. Enabling it on flip or ladder bases needs its own test first.

## One implementation for the bot, the scorer and the study

The decision function is pure code in the scorer's crate (`exit_engine.rs`): given the spec, the
position state and one slot's observation, it returns hold / sell a fraction / sell all. The
scorer's replay runs it over the recorded rows (`--replay-exits`), the study aggregates that output,
and the bot calls the same function live, so paper, study and live numbers come from one code path
(`LIVE_SYSTEM_DESIGN.md` §3, "code shared, not copied"). Replaying the test-set rows before the run
ends would be an interim look (`PRE_REGISTRATION.md` §8.1), so the replay is tested on synthetic
outcomes until then.

## Built (2026-09-13): `src/exit_engine.rs` in the scorer sandbox, not yet live

308 tests pass and clippy is clean. With the overlay off, the replay equals the scorer's
`simulate_t1`, `simulate_hold` (k 4-10), `simulate_hold_lead` and `simulate_hold_stop` to the last
bit on 311 synthetic paths at 0.5-3 SOL. Three adversarial reviews raised 18 findings; all were
confirmed, 16 fixed in code with a test each, and 18 deliberate mutants were each caught.
Choices the documents left open, now pinned by tests:

- **Two prices per slot**: the overlay's price test reads the market price (`price_end`, our own
  trades excluded); `hold_k_stop`'s peak stop keeps reading the pool price with our position in it,
  as the scorer's simulator does.
- **Retry step**: by default a skipped chunk is re-checked one base tick later — 1 slot on a
  single-sale base (H2's +1), the gap to the next chunk on a ladder.
- **Protective exits** check lead and creator sells from right after our fill; when several fire in
  one slot the order is lead, creator, deadline, peak stop, timeout.
- **Specs are strict**: unknown or missing protection keys are refused (turning one off must be
  written `null`), and a zero timeout, clamp or deadline, a non-finite entry price, or ladder chunks
  that already sum to 100% before the last are rejected.
- **Next**: the scorer emits this spec in `follow_list.json` `bot_hints.exit` (day-5 build); the bot
  calls `PositionState::on_slot_end` live, in shadow until H1/H2 decide.
