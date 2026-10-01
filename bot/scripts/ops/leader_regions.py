#!/usr/bin/env python3
"""Build the validator identity -> Helius Sender region map the bot reads (2026-09-30, step 3A
part 3; `bot/src/leader_map.rs`, `docs/NEXT_SESSION.md` step 2 item 2 and step 3A).

What it does, once a day (deploy/systemd/hft-leader-regions.timer):
  1. `getClusterNodes` on the Helius RPC (1 credit): every validator's identity and TPU address.
  2. Geolocates each TPU IP: the local cache first (an IP checked within `--cache-days`), then
     another cached IP of the same /24 (`source: prefix`), then a lookup on ipinfo.io when a
     token is available (`IPINFO_TOKEN` in the env file; without one the free tier is used for
     at most `--max-lookups` addresses).  Unknown stays unknown: the bot falls back to its
     own relay for such leaders, and the file says how many.
  3. Picks the nearest of the seven Sender cities by great-circle distance (slc, ewr, lon, fra,
     ams, sg, tyo — VENDOR_FACTS 4.1) and writes `<out>` atomically:
       {"generated_at", "generated_unix", "nodes", "mapped", "unknown_count", "by_region",
        "regions": {"<identity>": "<code>", ...}}
     plus `<out>.debug.csv` (identity, ip, lat, lon, source, region) for the box's analysis.

Keys are read from `--env` (scorer/.env by default: HELIUS_API_KEY, optional IPINFO_TOKEN) and
never printed.  `--self-test` runs the mapping on a fixture without any network.
"""
import argparse
import csv
import json
import math
import os
import sys
import time
import urllib.error
import urllib.request

# The seven Sender cities (VENDOR_FACTS 4.1): code -> (lat, lon)
SENDER_CITIES = {
    "slc": (40.7608, -111.8910),  # Salt Lake City
    "ewr": (40.6895, -74.1745),   # Newark
    "lon": (51.5074, -0.1278),    # London
    "fra": (50.1109, 8.6821),     # Frankfurt
    "ams": (52.3676, 4.9041),     # Amsterdam
    "sg": (1.3521, 103.8198),     # Singapore
    "tyo": (35.6762, 139.6503),   # Tokyo
}


def read_env(path):
    """KEY=VALUE lines; values are returned, never printed."""
    out = {}
    try:
        with open(path, encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if not line or line.startswith("#") or "=" not in line:
                    continue
                k, v = line.split("=", 1)
                out[k.strip()] = v.strip().strip('"').strip("'")
    except OSError:
        pass
    return out


def haversine_km(a, b):
    lat1, lon1 = map(math.radians, a)
    lat2, lon2 = map(math.radians, b)
    h = math.sin((lat2 - lat1) / 2) ** 2 + math.cos(lat1) * math.cos(lat2) * math.sin((lon2 - lon1) / 2) ** 2
    return 2 * 6371.0 * math.asin(math.sqrt(h))


def nearest_region(lat, lon):
    return min(SENDER_CITIES, key=lambda c: haversine_km((lat, lon), SENDER_CITIES[c]))


def tpu_ip(node):
    """The IP of the node's TPU (`tpu`, else `tpuQuic`, else `gossip`); None without one."""
    for k in ("tpu", "tpuQuic", "gossip"):
        addr = node.get(k)
        if addr and ":" in addr:
            return addr.rsplit(":", 1)[0]
    return None


def prefix24(ip):
    parts = ip.split(".")
    return ".".join(parts[:3]) if len(parts) == 4 else None


def rpc(url, method, params, key):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    req = urllib.request.Request(f"{url}?api-key={key}", data=body, headers={"content-type": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        v = json.loads(r.read().decode())
    if "error" in v:
        raise RuntimeError(f"{method}: {v['error']}")
    return v["result"]


def lookup_ipinfo(ip, token):
    """ipinfo.io: `loc` = "lat,lon".  None on any failure (rate limit, no loc, network)."""
    url = f"https://ipinfo.io/{ip}/json" + (f"?token={token}" if token else "")
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers={"accept": "application/json"}), timeout=15) as r:
            v = json.loads(r.read().decode())
        loc = v.get("loc", "")
        lat, lon = loc.split(",")
        return float(lat), float(lon)
    except (urllib.error.URLError, ValueError, KeyError, OSError):
        return None


def geolocate(ips, cache, token, max_lookups, cache_days, now):
    """ip -> (lat, lon, source) or None; fills `cache` in place."""
    out = {}
    lookups = 0
    fresh = now - cache_days * 86400
    for ip in sorted(set(ips)):
        c = cache.get(ip)
        if c and c.get("checked_unix", 0) >= fresh and "lat" in c:
            out[ip] = (c["lat"], c["lon"], "cache")
            continue
        p = prefix24(ip)
        sibling = None
        if p:
            for other, oc in cache.items():
                if other != ip and prefix24(other) == p and "lat" in oc:
                    sibling = oc
                    break
        if sibling is not None:
            out[ip] = (sibling["lat"], sibling["lon"], "prefix")
            continue
        if lookups < max_lookups:
            lookups += 1
            got = lookup_ipinfo(ip, token)
            if got is not None:
                cache[ip] = {"lat": got[0], "lon": got[1], "source": "ipinfo", "checked_unix": now}
                out[ip] = (got[0], got[1], "ipinfo")
                continue
        out[ip] = None
    return out, lookups


def build(nodes, located):
    """identity -> region code, plus the debug rows; a node without a located IP is unknown."""
    regions, rows, unknown = {}, [], 0
    for n in nodes:
        identity = n.get("pubkey")
        if not identity:
            continue
        ip = tpu_ip(n)
        loc = located.get(ip) if ip else None
        if loc is None:
            unknown += 1
            rows.append((identity, ip or "", "", "", "unknown", "?"))
            continue
        lat, lon, source = loc
        code = nearest_region(lat, lon)
        regions[identity] = code
        rows.append((identity, ip, lat, lon, source, code))
    return regions, rows, unknown


def write_atomic(path, text):
    tmp = f"{path}.{os.getpid()}.tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(text)
    os.replace(tmp, path)


def self_test():
    """Three identities, two IPs (one Frankfurt-ish, one Tokyo-ish, from a fixture cache), one
    node without a located IP -> fra, tyo, unknown; the /24 prefix rule; the nearest-city rule."""
    nodes = [
        {"pubkey": "11111111111111111111111111111111", "tpu": "203.0.113.10:8003"},
        {"pubkey": "So11111111111111111111111111111111111111112", "tpuQuic": "198.51.100.7:8009"},
        {"pubkey": "SysvarRent111111111111111111111111111111111", "gossip": "192.0.2.1:8001"},
        {"pubkey": "SysvarC1ock11111111111111111111111111111111", "tpu": "203.0.113.99:8003"},
    ]
    cache = {"203.0.113.10": {"lat": 50.11, "lon": 8.68, "source": "ipinfo", "checked_unix": 10 ** 10}, "198.51.100.7": {"lat": 35.68, "lon": 139.69, "source": "ipinfo", "checked_unix": 10 ** 10}}
    ips = [tpu_ip(n) for n in nodes]
    located, lookups = geolocate(ips, cache, None, 0, 30, 10 ** 10)
    assert lookups == 0
    regions, rows, unknown = build(nodes, located)
    assert regions["11111111111111111111111111111111"] == "fra", regions
    assert regions["So11111111111111111111111111111111111111112"] == "tyo", regions
    assert regions["SysvarC1ock11111111111111111111111111111111"] == "fra", "the /24 sibling of 203.0.113.10"
    assert "SysvarRent111111111111111111111111111111111" not in regions and unknown == 1
    assert [r[4] for r in rows] == ["cache", "cache", "unknown", "prefix"], rows
    assert nearest_region(52.37, 4.90) == "ams" and nearest_region(1.35, 103.82) == "sg" and nearest_region(40.7, -74.0) == "ewr" and nearest_region(40.76, -111.89) == "slc" and nearest_region(51.5, -0.12) == "lon"
    print("self-test ok: fra, tyo, prefix->fra, one unknown; nearest-city rule holds for the seven cities")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", default="bot/out/leader_regions.json")
    ap.add_argument("--cache", default="bot/out/leader_regions_cache.json")
    ap.add_argument("--env", default="scorer/.env", help="KEY=VALUE file with HELIUS_API_KEY and optionally IPINFO_TOKEN (never printed)")
    ap.add_argument("--rpc", default="https://mainnet.helius-rpc.com")
    ap.add_argument("--max-lookups", type=int, default=400, help="new IP lookups per run (ipinfo's free tier is small; the cache carries the rest)")
    ap.add_argument("--cache-days", type=int, default=30)
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        self_test()
        return 0
    env = read_env(a.env)
    key = os.environ.get("HELIUS_API_KEY") or env.get("HELIUS_API_KEY")
    if not key:
        print(f"FATAL HELIUS_API_KEY not in the environment or {a.env}", file=sys.stderr)
        return 2
    token = os.environ.get("IPINFO_TOKEN") or env.get("IPINFO_TOKEN")
    now = int(time.time())
    try:
        nodes = rpc(a.rpc, "getClusterNodes", [], key)
    except Exception as e:  # the key must never reach stderr: only the method and the class of error
        print(f"FATAL getClusterNodes failed: {type(e).__name__}", file=sys.stderr)
        return 2
    cache = {}
    try:
        with open(a.cache, encoding="utf-8") as f:
            cache = json.load(f)
    except (OSError, ValueError):
        cache = {}
    ips = [ip for ip in (tpu_ip(n) for n in nodes) if ip]
    located, lookups = geolocate(ips, cache, token, a.max_lookups, a.cache_days, now)
    regions, rows, unknown = build(nodes, located)
    by_region = {}
    for code in regions.values():
        by_region[code] = by_region.get(code, 0) + 1
    os.makedirs(os.path.dirname(a.out) or ".", exist_ok=True)
    write_atomic(a.cache, json.dumps(cache, indent=1, sort_keys=True))
    doc = {
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now)),
        "generated_unix": now,
        "source": "getClusterNodes tpu/tpuQuic/gossip IPs; ipinfo.io + a local cache; nearest of the seven Sender cities by great-circle distance",
        "nodes": len(nodes),
        "mapped": len(regions),
        "unknown_count": unknown,
        "lookups_this_run": lookups,
        "by_region": dict(sorted(by_region.items())),
        "regions": dict(sorted(regions.items())),
    }
    write_atomic(a.out, json.dumps(doc, indent=1))
    with open(a.out + ".debug.csv", "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["identity", "ip", "lat", "lon", "source", "region"])
        w.writerows(rows)
    print(f"leader regions: {len(regions)} of {len(nodes)} identities placed ({unknown} unknown, {lookups} lookups) -> {a.out}; by region {doc['by_region']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
