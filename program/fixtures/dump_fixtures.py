#!/usr/bin/env python3
"""Dump the mainnet fixtures the SVM tests need — SPEC_CORE.md §9.

Re-runnable.  Reads the Helius key from ~/pump_scorer/.env and NEVER prints, logs or
writes it: every URL that leaves this process through a log line is redacted by
`redact()`, and the key is only ever held in `_URL`.

Writes, under this directory:

    elf/pump.so  elf/pfee.so  elf/pamm.so  elf/token.so  elf/token2022.so  elf/ata.so
    curve_<mint>.json     one open bonding-curve coin, every account at ONE slot
    curve_completed.json  a coin whose curve completed (the 6005 fixture)
    amm_<mint>.json       one graduated coin's canonical PumpSwap pool, at ONE slot
    misc.json             USDC mint, WSOL mint, the coin-independent pump accounts
    MANIFEST.json         what was written, which slot, and the selection reasons

Each account is {pubkey, owner, lamports, data_base64, executable, rent_epoch}; an
account that does not exist on chain is recorded with "absent": true so the harness can
seed it as `Account::default()` (0 lamports / 0 data), which is what the program's
classifier calls `Absent`.

Usage:  python3 dump_fixtures.py [--elf] [--accounts] [--all]
"""

import base64
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import requests

HERE = Path(__file__).resolve().parent
ELF_DIR = HERE / "elf"
ROWS = Path("/home/mdghlas/HFT_system/study_archive/rows")
ENV = Path("/home/mdghlas/pump_scorer/.env")

# ---------------------------------------------------------------- program ids

PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PAMM = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
PFEE = "pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ"
TOKEN = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
TOKEN22 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"
ATA_PROG = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"
SYSTEM = "11111111111111111111111111111111"
WSOL = "So11111111111111111111111111111111111111112"
USDC = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"

# pump.fun fee recipients (facts/pump_docs_FEE_RECIPIENTS.md)
FEE_RECIPIENTS = [
    "62qc2CNXwrYqQScmEdiZFFAnJR262PxWEuNQtxfafNgV",
    "7VtfL8fvgNfhz17qKRMjzQEXgbdpnHHHQRh54R9jP2RJ",
    "7hTckgnGnLQR6sdH7YkqFTAA7VwTfYFaZ6EhEsU3saCX",
    "9rPYyANsfQZw3DnDmKE3YCQF5E8oD89UXoHn9JFEhJUz",
    "AVmoTthdrX6tKt4nDjco2D775W2YK3sDhxPcMmzUAmTY",
    "CebN5WGQ4jvEPvsVU4EoHEpgzq1VV7AbicfhtW4xC9iM",
    "FWsW1xNtWscwNmKv6wVsU1iTzRN6wmmk3MjxRP5tT7hz",
    "G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP",
]
BUYBACK_RECIPIENTS = [
    "5YxQFdt3Tr9zJLvkFccqXVUwhdTWJQc1fFg2YPbxvxeD",
    "9M4giFFMxmFGXtc3feFzRai56WbBqehoSeRE5GK7gf7",
    "GXPFM2caqTtQYC2cJ5yJRi9VDkpsYZXzYdwYpGnLmtDL",
    "3BpXnfJaUTiwXnJNe7Ej1rcbzqTTQUvLShZaWazebsVR",
    "5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6",
    "EHAAiTxcdDwQ3U4bU6YcMsQGaekdzLS3B5SmYo46kJtL",
    "5eHhjP8JaYkz83CWwvGU2uMUXefd3AazWGx4gpcuEEYD",
    "A7hAgCzFw14fejgCp387JUJRMNyz4j89JKnhtKU8piqW",
]

# ---------------------------------------------------------------- base58

_B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def b58decode(s: str) -> bytes:
    n = 0
    for ch in s:
        n = n * 58 + _B58.index(ch)
    body = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    pad = len(s) - len(s.lstrip("1"))
    return b"\0" * pad + body


def b58encode(b: bytes) -> str:
    n = int.from_bytes(b, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = _B58[r] + out
    pad = len(b) - len(b.lstrip(b"\0"))
    return "1" * pad + out


# ---------------------------------------------------------------- ed25519 on-curve

_P = 2**255 - 19
_D = (-121665 * pow(121666, _P - 2, _P)) % _P
_SQRTM1 = pow(2, (_P - 1) // 4, _P)


def _on_curve(b: bytes) -> bool:
    """curve25519-dalek `CompressedEdwardsY::decompress().is_some()`."""
    y = int.from_bytes(b, "little")
    sign = (y >> 255) & 1
    y &= (1 << 255) - 1
    u = (y * y - 1) % _P
    v = (_D * y * y + 1) % _P
    v3 = (v * v % _P) * v % _P
    v7 = (v3 * v3 % _P) * v % _P
    x = (u * v3 % _P) * pow(u * v7 % _P, (_P - 5) // 8, _P) % _P
    vxx = (v * x % _P) * x % _P
    if vxx == u % _P:
        pass
    elif vxx == (-u) % _P:
        x = x * _SQRTM1 % _P
    else:
        return False
    if x == 0 and sign == 1:
        return False
    return True


def find_pda(seeds, program: str) -> str:
    pid = b58decode(program)
    for bump in range(255, -1, -1):
        h = hashlib.sha256()
        for s in seeds:
            h.update(s)
        h.update(bytes([bump]))
        h.update(pid)
        h.update(b"ProgramDerivedAddress")
        cand = h.digest()
        if not _on_curve(cand):
            return b58encode(cand)
    raise RuntimeError("no off-curve bump")


def ata(owner: str, mint: str, token_program: str = TOKEN) -> str:
    return find_pda(
        [b58decode(owner), b58decode(token_program), b58decode(mint)], ATA_PROG
    )


# ---------------------------------------------------------------- RPC


def _load_key() -> str:
    for line in ENV.read_text().splitlines():
        line = line.strip()
        if line.startswith("HELIUS_API_KEY"):
            return line.split("=", 1)[1].strip().strip("'\"")
    raise SystemExit("HELIUS_API_KEY not found in .env")


_KEY = _load_key()
_URL = f"https://mainnet.helius-rpc.com/?api-key={_KEY}"


def redact(text: str) -> str:
    return text.replace(_KEY, "<REDACTED>")


_SESSION = requests.Session()


def rpc(method: str, params, retries: int = 4):
    body = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}
    last = None
    for attempt in range(retries):
        try:
            r = _SESSION.post(_URL, json=body, timeout=180)
            j = r.json()
            if "error" in j:
                last = RuntimeError(redact(json.dumps(j["error"])[:300]))
                time.sleep(1.5 * (attempt + 1))
                continue
            return j["result"]
        except Exception as exc:  # noqa: BLE001
            last = RuntimeError(redact(str(exc))[:300])
            time.sleep(1.5 * (attempt + 1))
    raise last  # type: ignore[misc]


def get_accounts(keys, commitment="confirmed"):
    """One getMultipleAccounts per <=100 keys.  Returns (slot, {pubkey: record})."""
    out = {}
    slot = None
    for i in range(0, len(keys), 100):
        chunk = keys[i : i + 100]
        res = rpc(
            "getMultipleAccounts",
            [chunk, {"encoding": "base64", "commitment": commitment}],
        )
        if slot is None:
            slot = res["context"]["slot"]
        for key, val in zip(chunk, res["value"]):
            out[key] = _record(key, val)
    return slot, out


def _record(pubkey: str, val):
    if val is None:
        return {
            "pubkey": pubkey,
            "owner": SYSTEM,
            "lamports": 0,
            "data_base64": "",
            "executable": False,
            "rent_epoch": 0,
            "absent": True,
        }
    return {
        "pubkey": pubkey,
        "owner": val["owner"],
        "lamports": val["lamports"],
        "data_base64": val["data"][0],
        "executable": val["executable"],
        "rent_epoch": min(int(val.get("rentEpoch", 0)), 2**63 - 1),
        "absent": False,
    }


def acct_data(rec) -> bytes:
    return base64.b64decode(rec["data_base64"]) if rec["data_base64"] else b""


# ---------------------------------------------------------------- ELF dumps


def dump_elf(program_id: str, name: str):
    """Write the program's executable bytes exactly as `solana program dump` would."""
    ELF_DIR.mkdir(parents=True, exist_ok=True)
    path = ELF_DIR / name
    res = rpc("getAccountInfo", [program_id, {"encoding": "base64"}])
    val = res["value"]
    if val is None:
        raise RuntimeError(f"{program_id} does not exist")
    data = base64.b64decode(val["data"][0])
    owner = val["owner"]
    if owner == "BPFLoaderUpgradeab1e11111111111111111111111":
        # UpgradeableLoaderState::Program = 4-byte enum + 32-byte programdata address
        if len(data) != 36 or int.from_bytes(data[0:4], "little") != 2:
            raise RuntimeError(f"{program_id}: unexpected Program account ({len(data)} B)")
        programdata = b58encode(data[4:36])
        res2 = rpc("getAccountInfo", [programdata, {"encoding": "base64"}])
        pd = base64.b64decode(res2["value"]["data"][0])
        # size_of_programdata_metadata() = 4 enum + 8 slot + 1+32 Option<authority> = 45
        elf = pd[45:]
        meta = {"loader": "v3", "programdata": programdata}
    else:
        elf = data
        meta = {"loader": owner}
    path.write_bytes(elf)
    trimmed = len(elf.rstrip(b"\0"))
    print(f"  {name}: {len(elf)} bytes (non-zero prefix {trimmed}) owner {owner}")
    return {
        "name": name,
        "program_id": program_id,
        "bytes": len(elf),
        "nonzero_prefix": trimmed,
        "sha256": hashlib.sha256(elf).hexdigest(),
        **meta,
    }


# ---------------------------------------------------------------- curve parsing

CURVE_DISC = bytes.fromhex("17b7f83760d8ac60")
POOL_DISC = bytes.fromhex("f19a6d0411b16dbc")


def parse_curve(data: bytes):
    if len(data) < 115 or data[0:8] != CURVE_DISC:
        return None
    u = lambda o: int.from_bytes(data[o : o + 8], "little")  # noqa: E731
    return {
        "virtual_token_reserves": u(8),
        "virtual_sol_reserves": u(16),
        "real_token_reserves": u(24),
        "real_sol_reserves": u(32),
        "token_total_supply": u(40),
        "complete": data[48] == 1,
        "creator": b58encode(data[49:81]),
        "is_mayhem_mode": data[81],
        "is_cashback_coin": data[82],
        "quote_mint": b58encode(data[83:115]),
    }


def parse_pool(data: bytes):
    if len(data) < 245 or data[0:8] != POOL_DISC:
        return None
    return {
        "pool_bump": data[8],
        "index": int.from_bytes(data[9:11], "little"),
        "creator": b58encode(data[11:43]),
        "base_mint": b58encode(data[43:75]),
        "quote_mint": b58encode(data[75:107]),
        "lp_mint": b58encode(data[107:139]),
        "pool_base_token_account": b58encode(data[139:171]),
        "pool_quote_token_account": b58encode(data[171:203]),
        "lp_supply": int.from_bytes(data[203:211], "little"),
        "coin_creator": b58encode(data[211:243]),
        "is_mayhem_mode": data[243],
        "is_cashback_coin": data[244],
        "data_len": len(data),
    }


def parse_token_account(data: bytes):
    if len(data) < 165:
        return None
    return {
        "mint": b58encode(data[0:32]),
        "owner": b58encode(data[32:64]),
        "amount": int.from_bytes(data[64:72], "little"),
        "state": data[108],
    }


# ---------------------------------------------------------------- mint harvest


def recent_mints(limit_lines=None, n_files=None):
    """Mints from the tail of the newest rows file(s).  `FIXTURE_ROWS_LINES` /
    `FIXTURE_ROWS_FILES` widen the scan when a rarer coin (a legacy-Token one) is
    wanted; the defaults are the 300 lines / 1 file the test plan names."""
    limit_lines = limit_lines or int(os.environ.get("FIXTURE_ROWS_LINES", "300"))
    n_files = n_files or int(os.environ.get("FIXTURE_ROWS_FILES", "1"))
    files = sorted(ROWS.glob("triggers_*.jsonl.gz"))
    if not files:
        raise SystemExit(f"no rows files under {ROWS}")
    picked = files[-n_files:]
    newest = picked[-1]
    out = ""
    for f in picked:
        out += subprocess.run(
            f"zcat {f} | tail -n {limit_lines}",
            shell=True,
            capture_output=True,
            text=True,
            check=True,
        ).stdout
    mints, seen = [], set()
    for line in out.splitlines():
        try:
            row = json.loads(line)
        except Exception:  # noqa: BLE001
            continue
        m = row.get("m")
        if isinstance(m, str) and 32 <= len(m) <= 44 and m not in seen:
            seen.add(m)
            mints.append(m)
    return newest.name, mints


# ---------------------------------------------------------------- the dumps


def dump_curve_fixtures(manifest):
    src, mints = recent_mints()
    print(f"  {len(mints)} distinct mints from {src}")
    curves = {m: find_pda([b"bonding-curve", b58decode(m)], PUMP) for m in mints}
    _, curve_accounts = get_accounts(list(curves.values()))
    _, mint_accounts = get_accounts(mints)

    open_coins, done_coins = [], []
    for m in mints:
        rec = curve_accounts[curves[m]]
        if rec["absent"]:
            continue
        st = parse_curve(acct_data(rec))
        if st is None or st["quote_mint"] != SYSTEM:
            continue  # non-SOL-quoted curve: out of scope (SPEC_CORE §1)
        mrec = mint_accounts.get(m)
        if mrec is None or mrec["absent"]:
            continue
        entry = (m, st, mrec["owner"], curves[m])
        (done_coins if st["complete"] else open_coins).append(entry)

    print(f"  {len(open_coins)} open curves, {len(done_coins)} completed")
    open_coins.sort(key=lambda e: -e[1]["real_sol_reserves"])
    live = [e for e in open_coins if e[1]["real_sol_reserves"] > 2_000_000_000]
    if not live:
        raise SystemExit("no open curve with > 2 SOL real reserves in this slice")

    # One per token program if both are available; the first is the primary.
    chosen, seen_programs = [], set()
    for entry in live:
        if entry[2] not in seen_programs:
            seen_programs.add(entry[2])
            chosen.append(entry)
    print(f"  chosen curve coins: {[(c[0], c[2][:8]) for c in chosen]}")

    written = []
    for mint, state, token_program, curve in chosen:
        keys = {
            "mint": mint,
            "bonding_curve": curve,
            "associated_bonding_curve": ata(curve, mint, token_program),
            "bonding_curve_v2": find_pda([b"bonding-curve-v2", b58decode(mint)], PUMP),
            "creator_vault": find_pda(
                [b"creator-vault", b58decode(state["creator"])], PUMP
            ),
            "global": find_pda([b"global"], PUMP),
            "event_authority": find_pda([b"__event_authority"], PUMP),
            "global_volume_accumulator": find_pda(
                [b"global_volume_accumulator"], PUMP
            ),
            "fee_config": find_pda([b"fee_config", b58decode(PUMP)], PFEE),
        }
        for i, fr in enumerate(FEE_RECIPIENTS):
            keys[f"fee_recipient_{i}"] = fr
        for i, br in enumerate(BUYBACK_RECIPIENTS):
            keys[f"buyback_fee_recipient_{i}"] = br

        slot, accounts = get_accounts(list(dict.fromkeys(keys.values())))
        fresh = parse_curve(acct_data(accounts[curve]))
        abc = parse_token_account(acct_data(accounts[keys["associated_bonding_curve"]]))
        doc = {
            "kind": "curve",
            "slot": slot,
            "mint": mint,
            "token_program": token_program,
            "curve_state": fresh,
            "associated_bonding_curve_state": abc,
            "roles": keys,
            "accounts": {k: accounts[v] for k, v in keys.items()},
            "source_rows_file": src,
        }
        name = f"curve_{mint}.json"
        (HERE / name).write_text(json.dumps(doc, indent=1))
        print(
            f"  wrote {name}  slot {slot}  real_sol "
            f"{fresh['real_sol_reserves']/1e9:.3f}  token_program {token_program[:8]}  "
            f"cashback {fresh['is_cashback_coin']}  bcv2 "
            f"{'absent' if accounts[keys['bonding_curve_v2']]['absent'] else 'present'}"
        )
        written.append(
            {
                "file": name,
                "mint": mint,
                "slot": slot,
                "token_program": token_program,
                "real_sol_reserves": fresh["real_sol_reserves"],
                "is_cashback_coin": fresh["is_cashback_coin"],
                "bonding_curve_v2_absent": accounts[keys["bonding_curve_v2"]]["absent"],
            }
        )

    # A completed curve: the 6005 fixture.
    if done_coins:
        mint, state, token_program, curve = done_coins[0]
        keys = {
            "mint": mint,
            "bonding_curve": curve,
            "associated_bonding_curve": ata(curve, mint, token_program),
        }
        slot, accounts = get_accounts(list(keys.values()))
        doc = {
            "kind": "curve_completed",
            "slot": slot,
            "mint": mint,
            "token_program": token_program,
            "curve_state": parse_curve(acct_data(accounts[curve])),
            "roles": keys,
            "accounts": {k: accounts[v] for k, v in keys.items()},
        }
        (HERE / "curve_completed.json").write_text(json.dumps(doc, indent=1))
        print(f"  wrote curve_completed.json  mint {mint}  slot {slot}")
        written.append({"file": "curve_completed.json", "mint": mint, "slot": slot})

    manifest["curve_fixtures"] = written
    manifest["graduated_candidates"] = [e[0] for e in done_coins]
    return [e[0] for e in done_coins]


def dump_amm_fixture(manifest, graduated):
    if not graduated:
        print("  no graduated coin in the slice — skipping the AMM fixture")
        return
    pools = {}
    for mint in graduated:
        authority = find_pda([b"pool-authority", b58decode(mint)], PUMP)
        pools[mint] = find_pda(
            [
                b"pool",
                (0).to_bytes(2, "little"),
                b58decode(authority),
                b58decode(mint),
                b58decode(WSOL),
            ],
            PAMM,
        )
    _, pool_accounts = get_accounts(list(pools.values()))

    candidates = []
    for mint, pool in pools.items():
        rec = pool_accounts[pool]
        if rec["absent"]:
            continue
        st = parse_pool(acct_data(rec))
        if st is None:
            continue
        if st["base_mint"] != mint or st["quote_mint"] != WSOL:
            print(
                f"  {mint}: pool orientation rejected "
                f"({st['base_mint'][:8]}/{st['quote_mint'][:8]})"
            )
            continue
        candidates.append((mint, pool, st))
    print(
        f"  {len(candidates)} canonical WSOL-quoted pools; "
        f"lens {sorted({c[2]['data_len'] for c in candidates})}; "
        f"cashback {sum(c[2]['is_cashback_coin'] for c in candidates)}"
    )
    # Deepest pool first: a thin pool makes the SDK quote arithmetic degenerate.
    reserve_keys = [c[2]["pool_quote_token_account"] for c in candidates]
    _, reserves = get_accounts(reserve_keys)
    def _quote(c):
        ta = parse_token_account(acct_data(reserves[c[2]["pool_quote_token_account"]]))
        return ta["amount"] if ta else 0
    candidates.sort(key=_quote, reverse=True)
    picked = candidates[0] if candidates else None
    if picked is None:
        print("  no canonical WSOL-quoted pool among the graduated candidates")
        return
    mint, pool, state = picked

    # The AMM GlobalConfig names the live protocol fee recipients.
    gc_key = find_pda([b"global_config"], PAMM)
    _, gc = get_accounts([gc_key])
    gcd = acct_data(gc[gc_key])
    protocol_recipients = [b58encode(gcd[57 + 32 * i : 89 + 32 * i]) for i in range(8)]
    protocol_recipients = [p for p in protocol_recipients if p != SYSTEM]
    buyback_from_config = [b58encode(gcd[643 + 32 * i : 675 + 32 * i]) for i in range(8)]

    _, mint_acc = get_accounts([mint])
    base_token_program = mint_acc[mint]["owner"]
    creator_vault_authority = find_pda(
        [b"creator_vault", b58decode(state["coin_creator"])], PAMM
    )

    keys = {
        "pool": pool,
        "global_config": gc_key,
        "base_mint": mint,
        "quote_mint": WSOL,
        "pool_base_token_account": state["pool_base_token_account"],
        "pool_quote_token_account": state["pool_quote_token_account"],
        "amm_event_authority": find_pda([b"__event_authority"], PAMM),
        "amm_fee_config": find_pda([b"fee_config", b58decode(PAMM)], PFEE),
        "pool_v2": find_pda([b"pool-v2", b58decode(mint)], PAMM),
        "coin_creator_vault_authority": creator_vault_authority,
        "coin_creator_vault_ata": ata(creator_vault_authority, WSOL, TOKEN),
        "amm_global_volume_accumulator": find_pda(
            [b"global_volume_accumulator"], PAMM
        ),
    }
    for i, p in enumerate(protocol_recipients):
        keys[f"protocol_fee_recipient_{i}"] = p
        keys[f"protocol_fee_recipient_token_account_{i}"] = ata(p, WSOL, TOKEN)
    for i, b in enumerate(buyback_from_config):
        if b == SYSTEM:
            continue
        keys[f"buyback_fee_recipient_{i}"] = b
        keys[f"buyback_fee_recipient_token_account_{i}"] = ata(b, WSOL, TOKEN)

    slot, accounts = get_accounts(list(dict.fromkeys(keys.values())))
    pb = parse_token_account(acct_data(accounts[state["pool_base_token_account"]]))
    pq = parse_token_account(acct_data(accounts[state["pool_quote_token_account"]]))
    doc = {
        "kind": "amm_pool",
        "slot": slot,
        "mint": mint,
        "base_token_program": base_token_program,
        "quote_token_program": TOKEN,
        "pool_state": state,
        "pool_base_reserve": pb,
        "pool_quote_reserve": pq,
        "protocol_fee_recipients_from_config": protocol_recipients,
        "buyback_fee_recipients_from_config": buyback_from_config,
        "roles": keys,
        "accounts": {k: accounts[v] for k, v in keys.items()},
    }
    name = f"amm_{mint}.json"
    (HERE / name).write_text(json.dumps(doc, indent=1))
    print(
        f"  wrote {name}  slot {slot}  pool {pool}  base_reserve "
        f"{pb['amount'] if pb else '?'}  quote_reserve {pq['amount'] if pq else '?'}  "
        f"cashback {state['is_cashback_coin']}  pool_len {state['data_len']}"
    )
    manifest["amm_fixture"] = {
        "file": name,
        "mint": mint,
        "pool": pool,
        "slot": slot,
        "is_cashback_coin": state["is_cashback_coin"],
        "pool_data_len": state["data_len"],
    }


def dump_misc(manifest):
    keys = {"usdc_mint": USDC, "wsol_mint": WSOL}
    slot, accounts = get_accounts(list(keys.values()))
    (HERE / "misc.json").write_text(
        json.dumps(
            {"kind": "misc", "slot": slot, "roles": keys,
             "accounts": {k: accounts[v] for k, v in keys.items()}},
            indent=1,
        )
    )
    print(f"  wrote misc.json  slot {slot}")
    manifest["misc"] = {"file": "misc.json", "slot": slot}


def main():
    args = set(sys.argv[1:]) or {"--all"}
    do_all = "--all" in args
    manifest_path = HERE / "MANIFEST.json"
    manifest = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    manifest["dumped_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())

    if do_all or "--elf" in args:
        print("ELFs:")
        manifest["elfs"] = [
            dump_elf(PUMP, "pump.so"),
            dump_elf(PFEE, "pfee.so"),
            dump_elf(PAMM, "pamm.so"),
            dump_elf(TOKEN, "token.so"),
            dump_elf(TOKEN22, "token2022.so"),
            dump_elf(ATA_PROG, "ata.so"),
        ]
    if do_all or "--accounts" in args:
        print("Accounts:")
        graduated = dump_curve_fixtures(manifest)
        dump_amm_fixture(manifest, graduated)
        dump_misc(manifest)

    manifest_path.write_text(json.dumps(manifest, indent=1))
    print(f"MANIFEST.json written ({manifest_path})")


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:  # noqa: BLE001
        print("FAILED:", redact(str(exc))[:500], file=sys.stderr)
        raise SystemExit(1) from None
