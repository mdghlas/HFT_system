#!/usr/bin/env python3
"""Batch 6 of the 2026-10-03 review: configs and engines (run from /home/mdghlas/HFT_system; no network, no keys).

1. bot/config.live_tiers.json  — the missing live config: config.burst.json's 35-path send + config.tiers.json's three
   feeds (HI_ops/config.live_tiers.json, reviewed), with the proposed spend gates.
2. bot/config.shadow_live_tiers.json — its shadow twin: the same decisions and the same 35-copy build, no key, no send.
3. bot/config.burst.json — the LaserStream-only live fallback: the approved size cap and spend gates, the three bloXroute
   relays that are in no burst path removed (HI-2: check-config refused the file), preconf classes hot+strict (G9).
4. executor_program_id = the deployed 3yNH6T… in every config except the replay of the 2026-09-20/21 recordings (D4).
5. Engines: protect.creator_sell_lamports 1 SOL -> the study's 0.5 SOL (C6); the L1 burst derivation's node1 quota
   wording (E-05).
Prints what it changed. Idempotent.
"""
import json, re, sys
from collections import OrderedDict

DEPLOYED = "3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii"
HARNESS = "GCkWCknJ46pyPNHC9DPjTxedvjLHYJUVioxe7X5o6xa4"

def load(p):
    return json.load(open(p), object_pairs_hook=OrderedDict)

def save(p, d):
    open(p, "w").write(json.dumps(d, indent=2, ensure_ascii=False) + "\n")

# the spend gates proposed for the user's approval (docs/REVIEW_2026-10-03.md §5); money numbers, never typed in a run
RISK = OrderedDict([
    ("max_open_positions", 1),
    ("max_sol_per_position", 0.05),
    ("max_sol_per_hour", 0.5),
    ("failed_copy_fees_sol_per_hour", 0.05),
    ("credits_per_day", 2000000),
    ("max_loss_sol", 0.25),
    ("min_balance_reserve_sol", 0.005),
])
CREDIT_BUDGET = 3000000   # lifetime per out_dir: the Pro window's cap (NEXT_SESSION, 2026-10-01)

changed = []

# ---- 1. the live config
live = load("docs/review_2026-10-03/HI_ops/config.live_tiers.json")
live["_comment"] = (
    "LIVE three-tier config (the 2026-10-03 review, docs/REVIEW_2026-10-03.md §3.4): config.burst.json's 35-path buy burst "
    "(engine FINAL_MATH_ENGINE_L1.json landing.burst) + config.tiers.json's three trigger feeds (pre-confirmations from "
    "every region with the signer and buy/launch marker filters and BAM; Helius-decoded shreds; LaserStream processed as "
    "the backbone). A trigger is decided on the first copy whose outcome is known (streams.act_without_outcome false; a "
    "config that sends refuses anything else, DECISIONS 91(m)). The risk block is the review's PROPOSAL for the user's "
    "approval (0.05 SOL a position: below ~0.039 SOL a landed position's fixed cost exceeds its best-case edge). Before any "
    "run: the nonce pool and the shadow seed filled on the box (runbook), every lane passed by `hft-bot probe-lanes`, "
    "node1's tip floor re-confirmed, no KILL/HALT in paths.out_dir, a fresh follow list. Its shadow twin is "
    "config.shadow_live_tiers.json.")
live["risk"] = OrderedDict(RISK)
live["streams"]["credit_budget"] = CREDIT_BUDGET
live["keys"]["executor_program_id"] = DEPLOYED
assert live["mode"]["shadow"] is False and live["streams"]["act_without_outcome"] is False
assert live["paths"]["out_dir"] == "bot/out_live_tiers"
for r in ("bloxroute_ny", "bloxroute_tokyo", "bloxroute_uk"):
    assert r not in live["relays"], r
save("bot/config.live_tiers.json", live); changed.append("bot/config.live_tiers.json (new)")

# ---- 2. its shadow twin
tw = load("bot/config.live_tiers.json")
tw["_comment"] = (
    "SHADOW twin of config.live_tiers.json (the 2026-10-03 review): the same engine (L1), feeds, filters, risk block and "
    "35-path burst plan, so the shadow window measures what the live run would do — the decisions, the trigger-to-hand-off "
    "time of the 35 signed copies, the feeds' leads and credits — but with no hot key, no nonce account and no send "
    "(mode.shadow true; copies are signed with the shadow seed's key). Differs from the live file only in mode, keys and "
    "paths. Fill keys.shadow_seed on the box.")
tw["mode"]["shadow"] = True
tw["keys"]["hot_keypair_path"] = ""
tw["keys"]["nonce_pool"] = []
tw["keys"]["_comment"] = "shadow: no hot key, no nonce accounts (a hot key in a shadow config is refused, HotKeyInShadow)"
tw["paths"]["out_dir"] = "bot/out_shadow_live_tiers"
tw["paths"]["log_dir"] = "bot/logs_shadow_live_tiers"
tw["paths"]["recorder_dir"] = "bot/out_shadow_live_tiers/frames"
save("bot/config.shadow_live_tiers.json", tw); changed.append("bot/config.shadow_live_tiers.json (new)")

# ---- 3. config.burst.json
b = load("bot/config.burst.json")
for r in ("bloxroute_ny", "bloxroute_tokyo", "bloxroute_uk"):
    if b["relays"].pop(r, None) is not None:
        changed.append(f"bot/config.burst.json: relays.{r} removed (in no burst path; check-config refused the file)")
if b["risk"] != RISK:
    b["risk"] = OrderedDict(RISK); changed.append("bot/config.burst.json: risk block = the proposed spend gates (0.05 SOL a position)")
if b["streams"]["preconf"].get("classes") == ["hot"]:
    b["streams"]["preconf"]["classes"] = ["hot", "strict"]; changed.append("bot/config.burst.json: preconf classes hot+strict")
if b["streams"].get("credit_budget") != CREDIT_BUDGET:
    b["streams"]["credit_budget"] = CREDIT_BUDGET; changed.append("bot/config.burst.json: credit_budget = the window's cap")
save("bot/config.burst.json", b)

# ---- 4. the deployed program id everywhere but the replay
for p in ["bot/config.tiers.json", "bot/config.json", "bot/config.feeds.json", "bot/config.preconf_ab.json", "bot/config.example.json"]:
    d = load(p)
    if d.get("keys", {}).get("executor_program_id") == HARNESS:
        d["keys"]["executor_program_id"] = DEPLOYED
        save(p, d); changed.append(f"{p}: executor_program_id -> the deployed {DEPLOYED[:8]}")

# ---- 5. engines
import glob
for p in sorted(glob.glob("bot/engine/FINAL_MATH_ENGINE_*.json")):
    txt = open(p).read()
    n = txt.count('"creator_sell_lamports": 1000000000')
    if n:
        txt = txt.replace('"creator_sell_lamports": 1000000000', '"creator_sell_lamports": 500000000')
        open(p, "w").write(txt); changed.append(f"{p}: creator_sell_lamports 1 SOL -> 0.5 SOL x{n} (the study's protect rule)")
    if "L1.json" in p:
        t2 = open(p).read()
        t3 = t2.replace("5 TPS per account = 1 per host", "5 TPS per region (the user, from node1, DECISIONS 89; node1's page states no scope)")
        if t3 != t2:
            open(p, "w").write(t3); changed.append(f"{p}: burst derivation's node1 quota wording")

print("\n".join(changed) if changed else "nothing to change")
