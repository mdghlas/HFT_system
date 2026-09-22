#!/usr/bin/env python3
"""The four fixtures Phase 1 could not supply (DECISIONS 39 item 4), dumped read-only from mainnet:

    curve_cashback_<mint>.json   an OPEN curve with is_cashback_coin == 1 (the 17-account sell)
    amm_inverted_<pool>.json     a real INVERTED pool: base_mint == WSOL (sell_keep_amm code 225)
    amm_usdc_<pool>.json         a real USDC-quoted pool: quote_mint == USDC (code 226)
    amm_short_<pool>.json        a WSOL-quoted pool shorter than 300 bytes (the extend_account form, SPEC_CORE §7.3 ix2)
    curve_holder_<mint>.json     an OPEN SOL-quoted curve with is_holder_reward == 1 (T-B9h, SPEC.md:1151;
                                 DECISIONS 52; bot/facts/holder_rewards.md §4(2) item 4) — byte 124 of the
                                 151-byte BondingCurve (bot/facts/templates.md:246)

Reuses dump_fixtures.py (its key handling: the Helius key is never printed, logged or written).
Candidates come from getProgramAccounts with memcmp / dataSize filters and an empty dataSlice
(pubkeys only), then one getMultipleAccounts per fixture.  Routine RPC, ~10 calls in total.
Usage:  python3 dump_fixtures_extra.py
"""
import json
import sys
import time

import dump_fixtures as D

HERE = D.HERE


def b58_byte(v: int) -> str:
    return D.b58encode(bytes([v]))


def gpa(program: str, filters, limit=400):
    """Pubkeys only (dataSlice length 0).  Helius refuses plain getProgramAccounts on programs
    with > 10M accounts (pump.fun, PumpSwap) and points to getProgramAccountsV2, which pages
    with `limit` (≤ 10,000) and `paginationKey`; one page is enough for a candidate list."""
    res = D.rpc(
        "getProgramAccountsV2",
        [
            program,
            {
                "encoding": "base64",
                "commitment": "confirmed",
                "dataSlice": {"offset": 0, "length": 0},
                "filters": filters,
                "limit": min(limit, 10000),
            },
        ],
    )
    rows = res["accounts"] if isinstance(res, dict) else res
    return [r["pubkey"] for r in rows][:limit]


def pool_doc(pool: str, kind: str):
    """The same account set dump_amm_fixture writes, for a pool given by address."""
    _, recs = D.get_accounts([pool])
    st = D.parse_pool(D.acct_data(recs[pool]))
    if st is None:
        raise RuntimeError(f"{pool}: not a pool account")
    base_mint, quote_mint = st["base_mint"], st["quote_mint"]
    gc_key = D.find_pda([b"global_config"], D.PAMM)
    _, gc = D.get_accounts([gc_key])
    gcd = D.acct_data(gc[gc_key])
    protocol_recipients = [D.b58encode(gcd[57 + 32 * i : 89 + 32 * i]) for i in range(8)]
    protocol_recipients = [p for p in protocol_recipients if p != D.SYSTEM]
    buyback = [D.b58encode(gcd[643 + 32 * i : 675 + 32 * i]) for i in range(8)]
    _, mints = D.get_accounts([base_mint, quote_mint])
    base_tp = mints[base_mint]["owner"]
    quote_tp = mints[quote_mint]["owner"]
    cva = D.find_pda([b"creator_vault", D.b58decode(st["coin_creator"])], D.PAMM)
    keys = {
        "pool": pool,
        "global_config": gc_key,
        "base_mint": base_mint,
        "quote_mint": quote_mint,
        "pool_base_token_account": st["pool_base_token_account"],
        "pool_quote_token_account": st["pool_quote_token_account"],
        "amm_event_authority": D.find_pda([b"__event_authority"], D.PAMM),
        "amm_fee_config": D.find_pda([b"fee_config", D.b58decode(D.PAMM)], D.PFEE),
        "pool_v2": D.find_pda([b"pool-v2", D.b58decode(base_mint)], D.PAMM),
        "coin_creator_vault_authority": cva,
        "coin_creator_vault_ata": D.ata(cva, quote_mint, quote_tp),
        "amm_global_volume_accumulator": D.find_pda([b"global_volume_accumulator"], D.PAMM),
    }
    for i, p in enumerate(protocol_recipients):
        keys[f"protocol_fee_recipient_{i}"] = p
        keys[f"protocol_fee_recipient_token_account_{i}"] = D.ata(p, quote_mint, quote_tp)
    for i, b in enumerate(buyback):
        if b == D.SYSTEM:
            continue
        keys[f"buyback_fee_recipient_{i}"] = b
        keys[f"buyback_fee_recipient_token_account_{i}"] = D.ata(b, quote_mint, quote_tp)
    slot, accounts = D.get_accounts(list(dict.fromkeys(keys.values())))
    pb = D.parse_token_account(D.acct_data(accounts[st["pool_base_token_account"]]))
    pq = D.parse_token_account(D.acct_data(accounts[st["pool_quote_token_account"]]))
    return {
        "kind": kind,
        "slot": slot,
        "mint": base_mint,
        "base_token_program": base_tp,
        "quote_token_program": quote_tp,
        "pool_state": st,
        "pool_base_reserve": pb,
        "pool_quote_reserve": pq,
        "protocol_fee_recipients_from_config": protocol_recipients,
        "buyback_fee_recipients_from_config": buyback,
        "roles": keys,
        "accounts": {k: accounts[v] for k, v in keys.items()},
    }


def pick_pool(pubkeys, want, kind):
    """Fetch the candidates' pool accounts, keep those `want(state)` accepts, return the one
    whose quote reserve is deepest (a thin pool makes the SDK quote degenerate)."""
    if not pubkeys:
        print(f"  {kind}: no candidate from getProgramAccounts")
        return None
    _, recs = D.get_accounts(pubkeys[:100])
    ok = []
    for pk in pubkeys[:100]:
        st = D.parse_pool(D.acct_data(recs[pk]))
        if st and want(st):
            ok.append((pk, st))
    if not ok:
        print(f"  {kind}: {len(pubkeys)} candidates, none accepted")
        return None
    _, reserves = D.get_accounts([st["pool_quote_token_account"] for _, st in ok][:100])

    def depth(e):
        ta = D.parse_token_account(D.acct_data(reserves.get(e[1]["pool_quote_token_account"], {"data_base64": ""})))
        return ta["amount"] if ta else 0

    ok.sort(key=depth, reverse=True)
    pk, st = ok[0]
    print(f"  {kind}: {len(ok)} accepted of {len(pubkeys)}; picked {pk} len {st['data_len']} "
          f"base {st['base_mint'][:8]} quote {st['quote_mint'][:8]} depth {depth(ok[0])}")
    return pk


def curve_tail(data: bytes):
    """The BondingCurve fields past `quote_mint` that `dump_fixtures.parse_curve` stops before:
    creator_fee_bps u64 @115, can_edit_creator_fee bool @123, is_holder_reward bool @124, on-chain
    size 151 (`program/facts/spec_evidence.md:121`; `bot/facts/templates.md:246`)."""
    return {
        "creator_fee_bps": int.from_bytes(data[115:123], "little") if len(data) >= 123 else 0,
        "can_edit_creator_fee": data[123] if len(data) > 123 else 0,
        "is_holder_reward": data[124] if len(data) > 124 else 0,
        "data_len": len(data),
    }


def dump_open_curve(manifest, *, flag_offset, flag_name, kind, name_prefix, manifest_key):
    """One OPEN, SOL-quoted 151-byte BondingCurve whose flag byte at `flag_offset` is 1, dumped
    with the same account set every other curve fixture carries.  `creator_vault` is derived from
    the curve's OWN stored creator — on a holder-reward coin that creator is
    PDA(PUMP, ["holder-rewards", mint]) (`program/SPEC.md:598`), so the dumped vault is the
    doubly-derived one T-B9h pins (`program/SPEC.md:1151`)."""
    # BondingCurve: 151 bytes, the flag byte == 1, complete at 48 == 0.
    cands = gpa(
        D.PUMP,
        [
            {"dataSize": 151},
            {"memcmp": {"offset": flag_offset, "bytes": b58_byte(1)}},
            {"memcmp": {"offset": 48, "bytes": b58_byte(0)}},
        ],
    )
    print(f"  {kind} curves (open): {len(cands)} candidates")
    if not cands:
        return
    _, recs = D.get_accounts(cands[:100])
    best = None
    for pk in cands[:100]:
        raw = D.acct_data(recs[pk])
        st = D.parse_curve(raw)
        if st is None:
            continue
        st.update(curve_tail(raw))
        if st["quote_mint"] == D.SYSTEM and not st["complete"] and st[flag_name] == 1:
            if best is None or st["real_sol_reserves"] > best[1]["real_sol_reserves"]:
                best = (pk, st)
    if best is None:
        print(f"  no open SOL-quoted {kind} curve among the candidates")
        return
    curve, st = best
    # The mint is not stored in the curve; the ATA/PDA relation gives it back: find the mint by
    # scanning the curve's token accounts is expensive, so read it from the curve's associated
    # bonding-curve account via getTokenAccountsByOwner (one call).
    tas = D.rpc("getTokenAccountsByOwner", [curve, {"programId": D.TOKEN22}, {"encoding": "jsonParsed"}])["value"]
    if not tas:
        tas = D.rpc("getTokenAccountsByOwner", [curve, {"programId": D.TOKEN}, {"encoding": "jsonParsed"}])["value"]
    if not tas:
        print(f"  {curve}: no token account owned by the curve")
        return
    mint = tas[0]["account"]["data"]["parsed"]["info"]["mint"]
    token_program = tas[0]["account"]["owner"]
    assert D.find_pda([b"bonding-curve", D.b58decode(mint)], D.PUMP) == curve, "curve/mint mismatch"
    keys = {
        "mint": mint,
        "bonding_curve": curve,
        "associated_bonding_curve": D.ata(curve, mint, token_program),
        "bonding_curve_v2": D.find_pda([b"bonding-curve-v2", D.b58decode(mint)], D.PUMP),
        "creator_vault": D.find_pda([b"creator-vault", D.b58decode(st["creator"])], D.PUMP),
        "global": D.find_pda([b"global"], D.PUMP),
        "event_authority": D.find_pda([b"__event_authority"], D.PUMP),
        "global_volume_accumulator": D.find_pda([b"global_volume_accumulator"], D.PUMP),
        "fee_config": D.find_pda([b"fee_config", D.b58decode(D.PUMP)], D.PFEE),
    }
    for i, fr in enumerate(D.FEE_RECIPIENTS):
        keys[f"fee_recipient_{i}"] = fr
    for i, br in enumerate(D.BUYBACK_RECIPIENTS):
        keys[f"buyback_fee_recipient_{i}"] = br
    slot, accounts = D.get_accounts(list(dict.fromkeys(keys.values())))
    raw = D.acct_data(accounts[curve])
    fresh = D.parse_curve(raw)
    fresh.update(curve_tail(raw))
    doc = {
        "kind": kind,
        "slot": slot,
        "mint": mint,
        "token_program": token_program,
        "curve_state": fresh,
        "associated_bonding_curve_state": D.parse_token_account(D.acct_data(accounts[keys["associated_bonding_curve"]])),
        "roles": keys,
        "accounts": {k: accounts[v] for k, v in keys.items()},
    }
    name = f"{name_prefix}{mint}.json"
    (HERE / name).write_text(json.dumps(doc, indent=1))
    print(f"  wrote {name}  slot {slot}  real_sol {fresh['real_sol_reserves']/1e9:.3f}  "
          f"token_program {token_program[:8]}  {flag_name} {fresh[flag_name]}")
    manifest[manifest_key] = {
        "file": name, "mint": mint, "slot": slot, "token_program": token_program,
        "real_sol_reserves": fresh["real_sol_reserves"], flag_name: fresh[flag_name],
        "creator": fresh["creator"], "creator_vault": keys["creator_vault"],
    }


def dump_cashback_curve(manifest):
    """is_cashback_coin at byte 82 (`spec_evidence.md:121`) — the 17-account sell fixture."""
    dump_open_curve(
        manifest,
        flag_offset=82,
        flag_name="is_cashback_coin",
        kind="curve_cashback",
        name_prefix="curve_cashback_",
        manifest_key="curve_cashback_fixture",
    )


def dump_holder_reward_curve(manifest):
    """is_holder_reward at byte 124 (`bot/facts/templates.md:246`) — the T-B9h fixture
    (`program/SPEC.md:1151`; DECISIONS 52; `bot/facts/holder_rewards.md` §4(2) item 4)."""
    dump_open_curve(
        manifest,
        flag_offset=124,
        flag_name="is_holder_reward",
        kind="curve_holder_reward",
        name_prefix="curve_holder_",
        manifest_key="curve_holder_reward_fixture",
    )


def main():
    # `python3 dump_fixtures_extra.py [name …]` dumps only the named fixtures (default: all).
    # Each one is independent, so re-dumping one does not disturb the others' snapshot slots.
    want = set(sys.argv[1:]) or None
    manifest_path = HERE / "MANIFEST.json"
    manifest = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    manifest["extra_dumped_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    print("Extra fixtures:")

    if want is None or "cashback" in want:
        dump_cashback_curve(manifest)
    if want is None or "holder" in want:
        dump_holder_reward_curve(manifest)
    if want is not None and not (want & {"inverted", "usdc", "short"}):
        manifest_path.write_text(json.dumps(manifest, indent=1))
        print("MANIFEST.json updated")
        return

    inv = pick_pool(
        gpa(D.PAMM, [{"memcmp": {"offset": 43, "bytes": D.WSOL}}]),
        lambda st: st["base_mint"] == D.WSOL and st["quote_mint"] != D.WSOL,
        "inverted pool",
    )
    if inv:
        doc = pool_doc(inv, "amm_pool_inverted")
        name = f"amm_inverted_{inv}.json"
        (HERE / name).write_text(json.dumps(doc, indent=1))
        manifest["amm_inverted_fixture"] = {"file": name, "pool": inv, "slot": doc["slot"],
                                            "base_mint": doc["pool_state"]["base_mint"], "quote_mint": doc["pool_state"]["quote_mint"],
                                            "pool_data_len": doc["pool_state"]["data_len"]}
        print(f"  wrote {name}  slot {doc['slot']}")

    usdc = pick_pool(
        gpa(D.PAMM, [{"memcmp": {"offset": 75, "bytes": D.USDC}}]),
        lambda st: st["quote_mint"] == D.USDC and st["base_mint"] != D.WSOL,
        "usdc pool",
    )
    if usdc:
        doc = pool_doc(usdc, "amm_pool_usdc")
        name = f"amm_usdc_{usdc}.json"
        (HERE / name).write_text(json.dumps(doc, indent=1))
        manifest["amm_usdc_fixture"] = {"file": name, "pool": usdc, "slot": doc["slot"],
                                        "base_mint": doc["pool_state"]["base_mint"], "quote_mint": doc["pool_state"]["quote_mint"],
                                        "pool_data_len": doc["pool_state"]["data_len"]}
        print(f"  wrote {name}  slot {doc['slot']}")

    short = None
    for size in (243, 245, 246, 253, 261, 269, 277, 285, 293):
        cands = gpa(D.PAMM, [{"dataSize": size}, {"memcmp": {"offset": 75, "bytes": D.WSOL}}], limit=200)
        if cands:
            print(f"  pools of {size} bytes quoted in WSOL: {len(cands)}")
            short = pick_pool(cands, lambda st: st["data_len"] < 300 and st["quote_mint"] == D.WSOL and st["base_mint"] != D.WSOL, f"short pool ({size} B)")
            if short:
                break
    if short:
        doc = pool_doc(short, "amm_pool_short")
        name = f"amm_short_{short}.json"
        (HERE / name).write_text(json.dumps(doc, indent=1))
        manifest["amm_short_fixture"] = {"file": name, "pool": short, "slot": doc["slot"],
                                         "base_mint": doc["pool_state"]["base_mint"], "pool_data_len": doc["pool_state"]["data_len"]}
        print(f"  wrote {name}  slot {doc['slot']}  len {doc['pool_state']['data_len']}")
    else:
        print("  no WSOL-quoted pool under 300 bytes found at the sizes tried (recorded as absent)")
        manifest["amm_short_fixture"] = None

    manifest_path.write_text(json.dumps(manifest, indent=1))
    print("MANIFEST.json updated")


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:  # noqa: BLE001
        print("FAILED:", D.redact(str(exc))[:500], file=sys.stderr)
        raise SystemExit(1) from None
