#!/usr/bin/env python3
"""Round-trip probe for the box (review 2026-10-03, HI_ops question 3).

Measures, per endpoint the configs use: DNS resolution, TCP connect and (for https / wss / gRPC)
the TLS handshake, N times each, and prints min / p50 / p90 / max in milliseconds plus the
resolved address.  It sends NO request: no HTTP line, no JSON-RPC, no API key, no transaction —
so it costs no Helius credits, no relay quota (Jito's 1 request/s counts requests, not TCP
handshakes) and no SOL.  Stdlib only.

node1's lanes are QUIC (UDP 16666): a TCP connect says nothing about them.  With
--quic-pin-bin bot/target/release/hft-quic-pin the script times one QUIC handshake per host
through that tool (no auth, nothing but the handshake; the time includes the process start,
~1-3 ms, reported separately as `quic_wall_ms`).

Usage (on the box, as hft, from ~/HFT_system):
    python3 docs/review_2026-10-03/HI_ops/rtt_probe.py --n 20 --json /tmp/rtt.json
    python3 docs/review_2026-10-03/HI_ops/rtt_probe.py --config bot/config.live_tiers.json --n 20 \
        --quic-pin-bin bot/target/release/hft-quic-pin
With --config the endpoint list is read from the config (relays.*.endpoint / bundle_endpoint,
streams.*.url) and merged with the built-in list below; the built-in list alone covers every
endpoint of bot/config.burst.json and bot/config.tiers.json as of 2026-10-03.
"""
import argparse
import json
import socket
import ssl
import statistics
import subprocess
import sys
import time
from urllib.parse import urlparse

# name -> url.  http:// = TCP only (Helius Sender's regional hosts are plain HTTP by Helius's docs);
# https:// and wss:// = TCP + TLS; quic:// = node1 (UDP; timed only with --quic-pin-bin).
BUILTIN = {
    # Helius Sender, seven regions (config.burst.json relays.helius_sender_*)
    "sender_fra": "http://fra-sender.helius-rpc.com/fast",
    "sender_ams": "http://ams-sender.helius-rpc.com/fast",
    "sender_lon": "http://lon-sender.helius-rpc.com/fast",
    "sender_ewr": "http://ewr-sender.helius-rpc.com/fast",
    "sender_slc": "http://slc-sender.helius-rpc.com/fast",
    "sender_sg": "http://sg-sender.helius-rpc.com/fast",
    "sender_tyo": "http://tyo-sender.helius-rpc.com/fast",
    # Helius streams and RPC
    "laserstream_fra": "https://laserstream-mainnet-fra.helius-rpc.com",
    "beta_helius (preconf, preprocessed)": "wss://beta.helius-rpc.com",
    "mainnet_helius_rpc": "https://mainnet.helius-rpc.com",
    # Jito block engines, eight regions (bundles and transactions share the host)
    "jito_fra": "https://frankfurt.mainnet.block-engine.jito.wtf",
    "jito_ams": "https://amsterdam.mainnet.block-engine.jito.wtf",
    "jito_lon": "https://london.mainnet.block-engine.jito.wtf",
    "jito_dub": "https://dublin.mainnet.block-engine.jito.wtf",
    "jito_ny": "https://ny.mainnet.block-engine.jito.wtf",
    "jito_slc": "https://slc.mainnet.block-engine.jito.wtf",
    "jito_sg": "https://singapore.mainnet.block-engine.jito.wtf",
    "jito_tyo": "https://tokyo.mainnet.block-engine.jito.wtf",
    # node1 (QUIC)
    "node1_fra": "quic://fra.node1.me:16666",
    "node1_fra2": "quic://fra2.node1.me:16666",
    "node1_ams": "quic://ams.node1.me:16666",
    "node1_lon": "quic://lon.node1.me:16666",
    "node1_ny": "quic://ny.node1.me:16666",
    # Nozomi, nine regions
    "nozomi_fra": "https://fra2.nozomi.temporal.xyz",
    "nozomi_ams": "https://ams1.nozomi.temporal.xyz",
    "nozomi_lon": "https://lon1.nozomi.temporal.xyz",
    "nozomi_ewr": "https://ewr1.nozomi.temporal.xyz",
    "nozomi_pit": "https://pit1.nozomi.temporal.xyz",
    "nozomi_ash": "https://ash1.nozomi.temporal.xyz",
    "nozomi_lax": "https://lax1.nozomi.temporal.xyz",
    "nozomi_tyo": "https://tyo1.nozomi.temporal.xyz",
    "nozomi_sgp": "https://sgp1.nozomi.temporal.xyz",
    # bloXroute, six hosts
    "bloxroute_germany": "https://germany.solana.dex.blxrbdn.com",
    "bloxroute_global": "https://global.solana.dex.blxrbdn.com",
    "bloxroute_amsterdam": "https://amsterdam.solana.dex.blxrbdn.com",
    "bloxroute_uk": "https://uk.solana.dex.blxrbdn.com",
    "bloxroute_ny": "https://ny.solana.dex.blxrbdn.com",
    "bloxroute_tokyo": "https://tokyo.solana.dex.blxrbdn.com",
    # the public RPC the guard reads balances from (0 Helius credits)
    "solana_public_rpc": "https://api.mainnet-beta.solana.com",
}


def from_config(path):
    out = {}
    c = json.load(open(path))
    for name, r in (c.get("relays") or {}).items():
        ep = r.get("endpoint")
        if ep:
            if r.get("protocol") == "quic":
                out[name] = "quic://" + ep
            else:
                out[name] = ep
        if r.get("bundle_endpoint"):
            out[name + "_bundle"] = r["bundle_endpoint"]
    for k, v in (c.get("streams") or {}).items():
        if isinstance(v, dict) and v.get("url") and v.get("enabled", True):
            out["stream_" + k] = v["url"]
    return out


def split(url):
    u = urlparse(url)
    scheme = u.scheme
    port = u.port or {"http": 80, "https": 443, "wss": 443, "ws": 80}.get(scheme, 443)
    return scheme, u.hostname, port


def pct(xs, q):
    if not xs:
        return None
    xs = sorted(xs)
    i = min(len(xs) - 1, max(0, int(round(q * (len(xs) - 1)))))
    return round(xs[i], 3)


def one(host, port, tls, timeout, alpn):
    t0 = time.perf_counter()
    infos = socket.getaddrinfo(host, port, socket.AF_INET, socket.SOCK_STREAM)
    t1 = time.perf_counter()
    addr = infos[0][4]
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    s.settimeout(timeout)
    try:
        t2 = time.perf_counter()
        s.connect(addr)
        t3 = time.perf_counter()
        tls_ms = None
        if tls:
            ctx = ssl.create_default_context()
            if alpn:
                ctx.set_alpn_protocols(alpn)
            t4 = time.perf_counter()
            ss = ctx.wrap_socket(s, server_hostname=host)
            t5 = time.perf_counter()
            tls_ms = (t5 - t4) * 1e3
            ss.close()
        else:
            s.close()
        return {"ip": addr[0], "dns_ms": (t1 - t0) * 1e3, "tcp_ms": (t3 - t2) * 1e3, "tls_ms": tls_ms}
    finally:
        try:
            s.close()
        except OSError:
            pass


def quic(bin_path, host, port, timeout):
    t0 = time.perf_counter()
    try:
        p = subprocess.run([bin_path, f"{host}:{port}"], capture_output=True, text=True, timeout=timeout)
        ok = p.returncode == 0
    except subprocess.TimeoutExpired:
        ok = False
    return ok, (time.perf_counter() - t0) * 1e3


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=20, help="handshakes per endpoint")
    ap.add_argument("--gap-s", type=float, default=0.25, help="pause between handshakes to one host")
    ap.add_argument("--timeout", type=float, default=3.0)
    ap.add_argument("--config", action="append", default=[], help="also probe this config's endpoints")
    ap.add_argument("--only", default="", help="comma-separated name substrings to keep")
    ap.add_argument("--quic-pin-bin", default="", help="bot/target/release/hft-quic-pin, to time node1's QUIC handshake")
    ap.add_argument("--json", default="", help="write the full result here")
    a = ap.parse_args()

    eps = dict(BUILTIN)
    for c in a.config:
        for k, v in from_config(c).items():
            if v not in eps.values():
                eps[k] = v
    if a.only:
        keep = [x for x in a.only.split(",") if x]
        eps = {k: v for k, v in eps.items() if any(x in k for x in keep)}

    result = {"utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "host": socket.gethostname(), "n": a.n, "endpoints": {}}
    print(f"{'endpoint':38} {'ip':16} {'tcp p50':>8} {'tcp min':>8} {'tcp p90':>8} {'tls p50':>8} {'tls p90':>8} {'fail':>4}")
    for name, url in eps.items():
        scheme, host, port = split(url)
        rec = {"url": url, "scheme": scheme}
        if scheme == "quic":
            if not a.quic_pin_bin:
                rec["note"] = "QUIC: pass --quic-pin-bin to time the handshake"
                result["endpoints"][name] = rec
                print(f"{name:38} {'-':16} {'(quic: use --quic-pin-bin)':>40}")
                continue
            walls, fails = [], 0
            for _ in range(max(1, a.n // 4)):
                ok, ms = quic(a.quic_pin_bin, host, port, a.timeout + 2)
                if ok:
                    walls.append(ms)
                else:
                    fails += 1
                time.sleep(a.gap_s)
            rec.update({"quic_wall_ms": {"min": pct(walls, 0), "p50": pct(walls, 0.5), "p90": pct(walls, 0.9)}, "fail": fails})
            result["endpoints"][name] = rec
            print(f"{name:38} {'-':16} quic wall p50 {pct(walls, 0.5)} min {pct(walls, 0)} fail {fails}")
            continue
        tls = scheme in ("https", "wss")
        alpn = ["h2"] if "laserstream" in host else (["http/1.1"] if tls else None)
        tcp, tlsv, dns, ips, fails = [], [], [], set(), 0
        for _ in range(a.n):
            try:
                r = one(host, port, tls, a.timeout, alpn)
                tcp.append(r["tcp_ms"])
                dns.append(r["dns_ms"])
                ips.add(r["ip"])
                if r["tls_ms"] is not None:
                    tlsv.append(r["tls_ms"])
            except (OSError, ssl.SSLError, socket.timeout) as e:
                fails += 1
                rec.setdefault("errors", []).append(type(e).__name__ + ": " + str(e)[:120])
            time.sleep(a.gap_s)
        rec.update({
            "ips": sorted(ips),
            "dns_ms": {"p50": pct(dns, 0.5), "max": pct(dns, 1)},
            "tcp_ms": {"min": pct(tcp, 0), "p50": pct(tcp, 0.5), "p90": pct(tcp, 0.9), "max": pct(tcp, 1)},
            "tls_ms": {"min": pct(tlsv, 0), "p50": pct(tlsv, 0.5), "p90": pct(tlsv, 0.9)} if tls else None,
            "fail": fails,
        })
        result["endpoints"][name] = rec
        ip = ",".join(sorted(ips))[:16]
        tp = rec["tls_ms"] or {}
        print(f"{name:38} {ip:16} {str(pct(tcp, 0.5)):>8} {str(pct(tcp, 0)):>8} {str(pct(tcp, 0.9)):>8} {str(tp.get('p50', '-')):>8} {str(tp.get('p90', '-')):>8} {fails:>4}")
        sys.stdout.flush()
    if a.json:
        with open(a.json, "w") as f:
            json.dump(result, f, indent=1)
        print("wrote", a.json)
    print("TCP connect ~ one network round trip; a TLS 1.3 handshake ~ one more plus the server's crypto. "
          "A warm lane pays neither; a cold copy pays both (DECISIONS 78, 88).")


if __name__ == "__main__":
    main()
