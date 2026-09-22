#!/usr/bin/env python3
"""Failure census, multicast check, top-level-pump check and the trailing
account block for both GMGN programs."""
import gzip, json, os, sys, collections
import idl

HERE = os.path.dirname(os.path.abspath(__file__))
G1 = "GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"
G2 = "GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"
PUMP, AMM = idl.PUMP, idl.AMM
SYS = "11111111111111111111111111111111"
CB = "ComputeBudget111111111111111111111111111111"
TOK = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
TOK22 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"
ATOK = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"


def keys_of(tx):
    msg = tx["transaction"]["message"]
    la = tx["meta"].get("loadedAddresses") or {}
    return list(msg["accountKeys"]) + la.get("writable", []) + la.get("readonly", [])


def census(tag, sigfile, bodyfile, prog):
    sigs = json.load(open(os.path.join(HERE, sigfile)))
    out = {"tag": tag, "program": prog, "signatures_scanned": len(sigs),
           "slot_range": [min(s["slot"] for s in sigs), max(s["slot"] for s in sigs)],
           "failed_signatures": sum(1 for s in sigs if s.get("err")),
           }
    out["failed_share"] = round(out["failed_signatures"] / len(sigs), 4)

    # multicast: same (slot, fee payer) more than once, and identical ix bytes
    bodies = [json.loads(l) for l in gzip.open(os.path.join(HERE, bodyfile), "rt")]
    per = collections.Counter()
    ixbytes = collections.Counter()
    errs = collections.Counter()
    errlogs = collections.Counter()
    toplevel_pump = 0
    toplevel_shapes = collections.Counter()
    sys_transfers = collections.Counter()
    versions = collections.Counter()
    tail_accounts = collections.defaultdict(collections.Counter)
    n = 0
    for b in bodies:
        tx = b["tx"]
        if not isinstance(tx, dict) or "meta" not in tx:
            errs["no_body"] += 1
            continue
        n += 1
        versions[str(tx.get("version"))] += 1
        keys = keys_of(tx)
        payer = keys[0]
        top = tx["transaction"]["message"]["instructions"]
        per[(b["slot"], payer)] += 1
        progs = [keys[i["programIdIndex"]] for i in top]
        toplevel_shapes[" ".join(
            {CB: "cb", SYS: "sys", TOK: "tok", TOK22: "tok22", ATOK: "atok",
             prog: "GMGN", PUMP: "PUMP", AMM: "AMM"}.get(p, "other") for p in progs)] += 1
        if PUMP in progs or AMM in progs:
            toplevel_pump += 1
        sys_transfers[sum(1 for p in progs if p == SYS)] += 1
        for i in top:
            if keys[i["programIdIndex"]] == prog:
                ixbytes[(payer, i["data"])] += 1
        if tx["meta"]["err"]:
            errs[json.dumps(tx["meta"]["err"])[:90]] += 1
            for l in reversed(tx["meta"].get("logMessages") or []):
                if "failed" in l or "Error" in l or "error" in l:
                    errlogs[l[:150]] += 1
                    break
    out["bodies_decoded"] = n
    out["versions"] = dict(versions)
    out["failed_bodies"] = sum(v for k, v in errs.items() if k != "no_body")
    out["failure_reasons"] = dict(errs.most_common(12))
    out["failure_logs"] = dict(errlogs.most_common(12))
    out["top_level_pump_or_amm_instruction_txs"] = toplevel_pump
    out["top_level_shapes"] = dict(toplevel_shapes.most_common(10))
    out["system_transfer_ix_count_per_tx"] = dict(sys_transfers.most_common())
    out["max_copies_of_one_(slot,payer)"] = max(per.values()) if per else 0
    out["(slot,payer)_seen_more_than_once"] = sum(1 for v in per.values() if v > 1)
    out["identical_(payer,ix bytes)_more_than_once"] = sum(1 for v in ixbytes.values() if v > 1)
    return out


if __name__ == "__main__":
    res = [census("GMgnVFR8", "sigs_g1.json", "bodies_g1.jsonl.gz", G1),
           census("GMGNreQc", "sigs_g2.json", "bodies_g2.jsonl.gz", G2)]
    print(json.dumps(res, indent=1))
    json.dump(res, open(os.path.join(HERE, "census.json"), "w"), indent=1)
