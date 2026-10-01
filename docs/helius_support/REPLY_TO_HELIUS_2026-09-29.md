# Reply to Helius support (2026-09-29) — final, verified

**NOT PART OF THE MESSAGE.** Written for Helius support and solutions engineers. Every figure was checked against its
source in this tree (`VERIFICATION_2026-09-29.md`); the full example set with every rival's fee and tip is
`examples_2026-09-29.md`, which the letter offers as an attachment (it names no competitor). Fill the bracketed placeholders (project name, N days, name, role, company) before sending, and attach
`examples_2026-09-29_for_helius.md` (the copy of the example file that does not name the target). The message to send starts at "Hi,".

---

Hi,

Thanks for offering to dig into this. One thing first: the timestamps from our own server that you asked for were lost with
that server's disk when it was replaced on 2026-09-27. The ten matched pairs in section 4 therefore carry chain data
(both signatures, slot, block index, block time) rather than our own stamps. Fresh pairs with stamps will follow from
the new server. Below: what we run, what we measured, our answer to your point about scheduling, the ten pairs, and
the specific things we would like you to check.

## 1. What we do and what we run on Helius

We copy the buys of a fixed list of about 500 pump.fun wallets and creators. When a listed wallet's buy on a bonding
curve, or a listed creator's own launch buy, is seen (that buy is the *trigger* below; a *fill* is a copy of ours that executed rather than reverted), we send
one buy of the same coin within about a millisecond. Our transaction is built from pre-signed templates on a durable
nonce: `AdvanceNonce`, compute budget, a small on-chain guard (our program
`3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii`: abort if the slot is past a deadline, or if the wallet we are copying
does not yet hold the coin; that wallet is an account of the instruction, which is how the triggers in section 4 were
read back from the chain), then pump.fun's own `buy_exact_sol_in`. About 78,000 CU used, about 1,160 bytes. The nonce
lets us send several distinct copies of one intent through different relays: only one can execute, the others fail
the nonce check before execution and pay nothing.

Setup during the 2026-09-22 trial. Account: the one this ticket is filed under, project/key `[project name as shown in
the Helius dashboard]` (the key itself is not in this message). It was on the Professional plan for the trial and has
been on Developer since 2026-09-22. Server 159.195.66.100 in Nuremberg, 3.6 ms round trip to `fra-sender` and 3.8 ms to
`laserstream-mainnet-fra`; `beta.helius-rpc.com` and `mainnet.helius-rpc.com` are your global hosts and
we do not know which point of presence served us.

| role | what we used |
|---|---|
| trigger feed and backbone | LaserStream gRPC, `laserstream-mainnet-fra`, processed commitment, `transactions` filter on the pump.fun program (`vote: false`, `failed: false`) |
| optional trigger feed | `preconfSubscribe` on `beta.helius-rpc.com`: our 500 addresses in `accountInclude`, `accountRequired: [pump.fun program]`, `failed: false`, all regions, `includeBam: true` |
| sending | Helius Sender: `POST http://fra-sender.helius-rpc.com/fast`, JSON-RPC `sendTransaction`, base64, `skipPreflight: true`, `maxRetries: 0`, default tier (no `swqos_only`, no `mev-protect`), 0.0011 SOL tip to one of your tip accounts; Jito Frankfurt block engine; node1 Frankfurt. One copy per relay, each a distinct transaction on the same nonce. Our node1 connection only worked in the last run (13:00–13:30 UTC); every earlier fill went through Sender |
| reads | Helius RPC `mainnet.helius-rpc.com` |
| fee on every copy | compute-unit price 12,857,143 micro-lamports on a 140,000 CU limit, 1,800,001 lamports of priority fee (the runtime rounds 1,800,000.02 up) |

Hot key `SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG`. Windows, all UTC on 2026-09-22: 01:38–03:31, 83 small test sends
of 0.01 SOL on LaserStream only (the pre-confirmation subscription was off during these sends; we had run it in shadow
earlier that night, 00:24–00:44 and about 01:27–01:35 UTC, without sending); 10:21–13:30, the pre-confirmation subscription
on (a 30-minute A/B of the two feeds without sending, then 171 sends with a stricter guard, including one run at 1 SOL a
copy). 254 buy sends in all; 77 executed; of the rest, the chain shows 160 that landed and reverted on pump.fun's
slippage check (someone had already moved the price), 5 that reverted on our own deadline guard, 10 on other errors,
and 2 we could not find on chain.

## 2. The problem, in numbers

- **We react fast enough.** Trigger seen on your stream → copy handed to the relay client: 1.0 ms median over the
  trial's sends. That hand-off is the stamp we have; the moment the bytes left the box was not stamped.
- **We land late.** In the trial's per-send log, when our copy executed in the trigger's slot it sat a median 175
  transactions behind the trigger in the block (the ten examples in section 4 were picked to show the buyers between us and
  the trigger where there were any, which is why their gaps run larger, 65–1,165 on the same-slot rows). On our list's triggers in the five-day recording we studied before
  the trial, the fastest rival sits a median 35 behind. A competitor whose on-chain record we studied sits a median 64
  block positions behind the trigger on his own fills, and among buyers of the same coin he is the very next one behind
  the trigger on 86.5% of them.
- **The buyers ahead of us pay less, not more.** Across the 20 copies we could pair with their trigger from the chain
  (the ten in section 4 are half of them; the full set is in the attached file), 57 other buyers of the same coin sat
  between the trigger and us; 39 of them paid less priority fee per requested compute unit than we did. Their median
  was 1.33M micro-lamports per CU against our 12.86M. In the test sends between 02:09 and 02:57 UTC, read from the recorded stream frames rather than the
  chain (130 buyers ahead of us), only 18% out-bid us; their median was 0.9M micro-lamports per CU.
- **Round trip.** A copy we send is seen back on LaserStream a median 74 ms later. Taking at least about 8 ms off for
  the feed's own lag (the pre-confirmation frame's lead over the processed copy of the same signature; the frame's own
  transit from the leader comes on top), our copy executes at most roughly 66 ms after the hand-off.
- **The other copiers of the same wallets ("the crowd" below) execute about 50 ms before us.** On triggers we saw first
  on pre-confirmations, the crowd's copies of the same coin were first seen on LaserStream p10 5 / p50 25 / p90 68 ms
  after our sighting, so with the same 8 ms of feed lag taken off they executed roughly 17 ms after we saw the trigger.
  Ours executed about 67 ms after we saw it (1 ms to send, about 66 ms from send to execution). Either they see the
  trigger earlier than we do, or their path from send to execution is about 50 ms shorter, or both. Nothing on our
  side splits those two.
- **Pre-confirmations did not change the outcome.** Among copies that landed in the first guarded run (11:00–11:15 UTC), each send attributed to the feed
  that showed us its trigger first, same-slot landings were 9 of 18 for pre-confirmation-sighted sends against 9 of 14
  for LaserStream-sighted. In the last run
  (13:00–13:30 UTC), pre-confirmation-sighted sends executed 3 of 43 times against 1 of 17 for LaserStream-sighted
  (small numbers).

## 3. Your point about scheduling: yes, and what follows from it

You are right that the 50–70 ms we reported starts after the leader's scheduler has taken the trigger. It follows
from where each feed is emitted rather than from anything we can measure: a BAM pre-confirmation at commit-to-execute,
yours at execution, decoded shreds and processed commitment later. So the pre-confirmation stream does not show us the
trigger before the leader has it; it shows it before the shreds do. Everything we measure on our own path (about 66 ms
from hand-off to execution, section 2) is downstream of that point.

That is also why our fee does not help. Once a batch has been handed to a worker, nothing that arrives later passes
it, whatever it pays; on a jito-solana leader a later bundle with a higher tip can still take the accounts first
through the bundle stage, and on a BAM leader the order inside each scheduled batch is set by the BAM node rather
than by compute-unit price. Our bid was about ten times the rivals' median per CU and we still landed behind them. So
either they were already dispatched when our copy arrived, or they came through a path where the ordering signal is
the tip rather than the price per CU. Our per-CU comparison cannot tell those apart, which is why we ask about
pathways below.

What we can and cannot measure from one side:

| stage | our measurement | status |
|---|---|---|
| leader executes the trigger → the frame reaches our socket | unknown in absolute terms; the pre-confirmation copy arrives 7–9 ms before the LaserStream copy (p50), p90 14–27 ms across our windows, single pairs up to 38 ms, sometimes after it | only a stamp at your edge splits this (items 1 and 2 in section 5) |
| frame → copy handed to the relay client | 1.0 ms median | measured |
| our box → Frankfurt relay edge | 3.6–3.9 ms round trip | measured |
| relay edge → the slot's leader → scheduled → executed | at most about 60 ms by subtraction | unmeasured; the term we need split |
| execution → seen back on LaserStream | at least about 8 ms: the pre-confirmation frame's lead over the processed copy of the same signature; the frame's own transit from the leader comes on top | lower bound, measured on same-signature pairs |

The up-to-60 ms between the relay edge and execution is the whole question. It could be the path from the relay to a
leader outside Frankfurt, the leader's queue at that moment, a feed lag larger than the 8 ms we subtract (the ~50 ms
gap to the crowd does not depend on that lag, since both sides are read off the same feed), or cold connections on
our side: our sends were 30–80 s apart and we never called Sender's `/ping`. We will fix that on the new server,
together with a burst of several distinct copies per intent, a CU limit sized to the ~78k we use, and a Sender region
chosen from the leader schedule.

## 4. Matched examples

Ten pairs from the trial, read back from the chain. "Trigger" is the buy we copied. In rows 1, 3, 5, 7, 8, 9 and 10 the
trigger wallet is the one named as an account in our own guard instruction; rows 2, 4 and 6 are creator launches,
where the trigger is the listed creator's own first buy of the coin. Rows 1–3 fall in the window when the pre-confirmation subscription was off; rows 4–10 had it on. "Buyers between" are the other successful buys of the same
coin between the trigger's block index and ours. "Cheaper per CU" compares priority fee per requested compute unit;
transfers to Jito, BAM or relay tip accounts are not included in it (of the 57 buyers between across the 20 pairs, 44
carried a transfer to an account we could not label, 5 a Sender tip, 2 a Jito tip, 2 a node1 tip, 4 none; every
transfer is listed per buyer in the attached file).

| # | our copy (signature) | UTC (block time) | our slot / index | result | landed via (tip account paid) | trigger (signature) | trigger slot / index | buyers between | of them cheaper per CU | their median µlamports/CU | index gap |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | `3p5CcULoWQa9fskunuvdgQXPxAAktYw8aSyamEGWY4w9czVRyTPNbZN83jndruTYBy6kZrnB7UqVvQSa1qvCBu2V` | 2026-09-22 02:03:34 | 449238204 / 1194 | executed | Helius Sender | `3z1Qdur8zVfeSFdoUjVHyG2zEbAE3r9DvqfxwMhZwf8zXuhPn8USgSexjtaof3ipoxvALMUxiy2rttdNEguEVGzE` | 449238204 / 29 | 2 | 1 of 2 | 37,547,826 | 1165 |
| 2 | `4ig4ZDRZMm8poxxZB749cQ4F1hch9uvqGEcab4ZC8hH9PYhYo5zK8NyNXhHNkdYA3RWG6voHvp3328Eb6gR2uTkx` | 2026-09-22 02:12:02 | 449240111 / 1113 | executed | Helius Sender | `5KM6WsaCJQSsqS7WZksH2swfnJuK7924aFwZGZmAFdxHMHDoPXcN1u34QogYe6Uzi6zDb73RK9mUb8dt5QeUctXD` | 449240111 / 286 | 6 | 6 of 6 | 1,239,721 | 827 |
| 3 | `35hcGuDdBzchStvWZ8o1HZ1dvHE1FaMuuqKe3YYYscXLKPEKRiK2aqMxLccVqqKuAPrcz4CD4r4cTmYUL9UuPsJN` | 2026-09-22 02:45:08 | 449247506 / 555 | executed | Helius Sender | `2DvVwHgqsnygQu2gAikDoUv4ep3AKQFPMqCHbDK5tXxSsW4fTHdZqszzZHgmEzYYH2CcpxRdGd6JxUNaqZ8ixBh9` | 449247506 / 169 | 5 | 5 of 5 | 333,940 | 386 |
| 4 | `43ChYMvfq6KH8vaTkMBtheKrNMD6iNaPr3ys6oBvp8pn1Wm9UNEG7GySsLunp5cQ2WzR6wJ2VchRdHbGo3VaoA3M` | 2026-09-22 11:54:05 | 449371166 / 589 | executed | Helius Sender | `2rADpCF5fk6HNd6iuvb1pFDovixccgJehuCyAhK6PWheuQjUD765cbJ15Uhx34CixUwch4qZSDJmWG8MiphD1VTp` | 449371165 / 711 | 3 | 2 of 3 | 11,523,811 | trigger in slot 449371165 at index 711; ours at index 589 of the next slot |
| 5 | `48i8g16gRcijct3vghB3aZKAHSR9fHCykyPWYsBKKJTjHLhnPrpvBeVRBin72y8f7eGyXMuisQKPvxFq7ddNqEuP` | 2026-09-22 11:55:51 | 449371568 / 51 | executed | Helius Sender | `2BaRT21cE61vNwzaGxHb6SQvgm8ctqGCXBcCAmKWMdyfw95txeJmsLyUN4YFwfvbvdHyJCnYzbGdp4Uo5eijYpEZ` | 449371567 / 510 | 0 | 0 of 0 | — | trigger in slot 449371567 at index 510; ours at index 51 of the next slot |
| 6 | `3txTHisMXCQzfsVywCwPKi2KCBnBpJ1HFzMmFZxGJ2qAFbNseEA72ULLvTv5rUamU6wtbCeMh8UDrPtVPoUpp96Q` | 2026-09-22 12:25:04 | 449378162 / 718 | landed, reverted on pump.fun's slippage check (its error 6042) | Helius Sender | `LwJnZr5EgYaeMGjtGH9rYa5srMxxAksKDkkmeyBfrJbuYF7bNgvdSFaDvFidyewWDL3hGhDHPDpPSbY8XyD7Acb` | 449378162 / 486 | 6 | 4 of 6 | 4,066,666 | 232 |
| 7 | `5HX9mgi1KXtJDftwJ9dVX2fJbd4N5VER8uDF4fX7RZ4yFHH2wryESutQtqcMqW2rvcuZfGDhhx6zc5K773xsNdxv` | 2026-09-22 12:26:34 | 449378506 / 159 | executed | Helius Sender | `hoeQL2B2ScDuEejCQJR5RtKjrZ2sjdLG62bhyEbAXPaKnjCsoFDBpiibXSVJwJ67K2aQcnZU4kJ77Z67zvPzVsN` | 449378506 / 94 | 0 | 0 of 0 | — | 65 |
| 8 | `4Ma82w7ihMewKFN1ofqeYXfHEugxFkxDyk8mNmAv6tdoHjbCHyHQQxMQreJo9RYMwCjdFhKqbaQ1JFbH4hpW3qUg` | 2026-09-22 13:04:40 | 449387089 / 344 | landed, reverted on pump.fun's slippage check (its error 6042) | Jito | `aWKjJfiza8jSJFqE9kJMB75y4GCDTjDpaymzgHh8YxokFjEBNZhr2dCvRYkXf7RnxjLLQZYikjppK79pAaJbh8H` | 449387089 / 21 | 6 | 1 of 6 | 89,298,245 | 323 |
| 9 | `5DBcWQyhCf3v1zAxftCH6QddhFcpRELZJxWhs7E1xP911MSGcLDzSirhYmqaVMcUVxVotMAR3a9givKdGpxgG83s` | 2026-09-22 13:07:55 | 449387816 / 933 | executed | Helius Sender | `5dYupiuL9jrqBqgHocb3Rmg4ukxjpy33H1xqJU6eL7vsq5UHLQ1FtZf21KvrsnTm72Dt6MzQFqwefsps181VBNmK` | 449387816 / 111 | 2 | 2 of 2 | 1,456,140 | 822 |
| 10 | `549ACFSrCv8zsugzM8KkWfiDgmjPCYJVZsUiz633C3di2E7KvgJAgm5ajN4GP2GCjUuAFAF6WVnkAsz6UdSNKp68` | 2026-09-22 13:14:14 | 449389231 / 1174 | executed | node1 | `4caFoikZJwy6wvU5jWxAEoeezvxeypcTCGUBgomErEiR3iYd5hbZCue6WwjzaMxUQt1YdH8A3mPw8ijGYtLLykX` | 449389231 / 107 | 2 | 2 of 2 | 113,267 | 1067 |

For the copies: rows 1–7 and 9 landed through `fra-sender`, so the signature shown is the one Sender received. Rows 8
and 10 landed through Jito and node1; the copy we sent to `fra-sender` in the same millisecond was a sibling
transaction (same nonce, different tip instruction, hence a different signature) that we no longer have. For those two,
please search by fee payer `SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG` and source IP 159.195.66.100 within the two seconds
before the block time shown (block times are whole seconds). The trigger signatures should let you look up when your stream emitted each trigger.

We will set up the new server (Frankfurt planned, expected within [N] days; that run needs this key back on a plan
that serves LaserStream and pre-confirmations, which we will sort out before it) and then send you ten fresh pairs
carrying, for each: the trigger's receive time on LaserStream and on pre-confirmations (with the message's own
`created_at`), the send time of every copy, and each relay's HTTP reply time, all in UTC from an NTP-disciplined
clock whose measured offset we will state.

## 5. What we would like you to check

**A. Look-ups in your logs, for the signatures in section 4.** If Sender or pre-confirmation logs from 2026-09-22
are no longer retained, please say so and we will rely on the fresh pairs from the new server.

1. **Emission times.** For the trigger signatures: when your pre-confirmation frame (if any; rows 4–10 only) left the
   Gatekeeper edge that served us on `beta.helius-rpc.com`, which source and region it came from, and when your
   LaserStream processed message for that signature left `laserstream-mainnet-fra`. That splits the first row of the
   table in section 3. Also, for the fresh pairs from the new server: is the `created_at` on each LaserStream
   `SubscribeUpdate` set at the geyser plugin or at the edge that serves us? We intend to use it against our own
   receive time.
2. **Sender handling.** For the copies we submitted to `fra-sender` (rows 1–7 and 9 by signature; rows 8 and 10, whose Sender
   copies did not land, by fee payer and source IP): the time between Sender's receipt and its forward, which pathways it was forwarded on,
   and which leader (identity or slot) it was targeted at. Our own send stamps for these are gone, so we are not asking
   you to split the cold-connection cost on this data; that comes with the fresh pairs.

**B. Product questions you can likely answer without logs.**

Sender:

3. **Leader targeting.** Does Sender forward to the current leader only, or also to the next ones? From which region
   does the forward leave when the leader is outside Europe, and is there any benefit in our choosing the Sender
   endpoint per slot from the leader schedule, or does Sender already do that?
4. **The tip buffer.** Does the Sender Max "priority tip buffer" hold a transaction for any time (a timer, a per-slot
   flush) before forwarding, and is `swqos_only` faster per hop because it skips it?
5. **Bursts and bundles.** We plan several distinct copies per intent, one nonce, sent within the same millisecond. Is
   the 50 TPS default per connection or per source IP, and can it be raised for our account? On bundles: we read
   Sender's `sendBundle` as up to 4 transactions routed across every pathway, and the RPC-proxied Jito `sendBundle` on
   `mainnet.helius-rpc.com` as up to 5, Jito only. Is that right, and how is a Sender bundle kept atomic on a pathway
   with no bundle auction, such as a staked connection?
6. **Plain `sendTransaction` on Helius RPC.** Your SWQoS post says paid plans ride staked connections when the fee is
   at or above the recommended value. Is that still so today, with no tip, and does a tipless, high-priority-fee
   `sendTransaction` on a paid plan reach the leader by a materially different route or time than a Sender
   submission? (We see tipless, high-fee buys from other wallets landing ahead of ours on chain, which is why we ask.)

Pre-confirmations:

7. **Coverage and lead.** With `includeBam: false` we saw 10.6% of our listed wallets' buys first on pre-confirmations
   (all regions); 44–69% with BAM on; 12% with `regionInclude: [fra, ams]` (BAM on; that window ran on a 384-address list). Is that in line with
   the forwarding stake today, and is there a way to know per slot whether the leader is covered? On lead: in our
   30-minute A/B window (BAM on) every frame we received carried status 1, a Helius execution frame, and it led the
   LaserStream processed copy of the same signature by a median 9 ms (p90 27 ms). Your blog puts pre-confirmations
   5–50 ms ahead of shreds and your docs put decoded shreds about 8 ms ahead of processed, so against the processed copy
   we expected at least about 13 ms; our 9 ms is below that, roughly the decoded-shred lead alone, and we would like to
   understand where the rest goes and which region served us. One thing we cannot reconcile: that window ran with
   `includeBam: true`, and BAM is what lifts our coverage from 10.6% to 44–69%, yet no frame in it carried status 2. Is a
   status-2 frame not expected when `accountRequired` is set, or should we re-check how we read the status byte?
8. **`tx_index`.** It was 0 on most frames we received, including status-1 Helius frames, where your docs say it
   carries the index within the slot and is 0 only for BAM frames. We take the block index from LaserStream instead;
   if a zero on a Helius frame is not expected on your side, it may be worth a look.
9. **Anything earlier.** To confirm our reading: nothing Helius offers exposes a transaction before a scheduler has
   taken it, and the BAM commit frame is the earliest signal Helius distributes. If there is anything earlier, even in
   beta, we would like to know.

Preprocessed Transactions:

10. On 2026-09-22 both `laserstream-mainnet-fra` and `-ewr` refused `SubscribePreprocessed` for our Professional key
    ("SubscribePreprocessed is not supported by Laserstream"). Which endpoint and plan serve it now (your page says the
    gRPC form will be deprecated), and is the WebSocket `preprocessedSubscribe` served from a Frankfurt point of
    presence or only from `beta.helius-rpc.com`?

## 6. Two notes on the pre-confirmation feed, in case they help

- Before we set `accountRequired: [pump.fun program]`, about 98% of billed messages for our 500 addresses were
  transactions that merely referenced a listed address (token, system and ATA traffic), and 55–72% were duplicates of
  the same signature. With the filter and all regions the feed cost about 17k credits an hour for the whole list.
  Duplicates only fell, to about 6%, when we also set `regionInclude: [fra, ams]`: they looked like one copy per
  ingest region rather than one per source (Helius and BAM), which is the case the docs describe. That cut coverage to
  12%. If it is useful, we are happy to share the per-window counts.
- We missed Sender's `/ping` guidance (gaps over 5 s) until after the trial; a line on how much a cold connection
  costs in milliseconds would have made us act on it.

Thanks again. The full example file (all 20 pairs, every rival's fee and tip) is attached. We can describe the
analysis method in detail and, once the new server runs, share the raw frames.

[your name], [role]
[company / project name]
