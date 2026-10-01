#!/usr/bin/env python3
"""Which leaders did the 2026-09-22 trial's buy copies land on, and how did we do by the leader's
region?  Reads the chain-example caches (docs/helius_support/chain_examples_txcache.json: our 252
buy copies with slot and outcome; examples_2026-09-29.json: the 22 copies paired with their trigger
and index gap), fetches each slot's leader from the block's fee reward (getBlock, rewards only, 1
credit a slot), the leaders' TPU addresses from getClusterNodes, geolocates the leaders' IPs (ipinfo,
cached; the /24 prefix of a located IP as the fallback), and maps each to the nearest Helius Sender
city with the functions of bot/scripts/ops/leader_regions.py.  Writes trial_slot_leaders.json and
trial_slot_leaders.md under docs/helius_support/.  The Helius key is parsed from scorer/.env and
never printed.  One block at a time; nothing large is held.
"""
import json, os, sys, time, collections, urllib.request
sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..', 'ops'))
from leader_regions import read_env, nearest_region, tpu_ip, prefix24, rpc  # noqa: E402


def lookup_full(ip, token):
    """ipinfo.io with city/country/org; {'lat': None} on failure."""
    url = f'https://ipinfo.io/{ip}/json' + (f'?token={token}' if token else '')
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers={'accept': 'application/json'}), timeout=15) as r:
            v = json.loads(r.read().decode())
        lat, lon = v.get('loc', ',').split(',')
        return {'lat': float(lat), 'lon': float(lon), 'city': v.get('city'), 'country': v.get('country'), 'org': v.get('org')}
    except Exception:
        return {'lat': None, 'lon': None}


ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
HS = os.path.join(ROOT, 'docs', 'helius_support')
OUT_JSON = os.path.join(HS, 'trial_slot_leaders.json')
OUT_MD = os.path.join(HS, 'trial_slot_leaders.md')
LEADER_CACHE = os.path.join(HS, 'leader_map', 'slot_leader_cache.json')
IP_CACHE = os.path.join(HS, 'leader_map', 'ip_cache.json')
LOG = os.path.join(ROOT, 'bot', 'logs', 'trial_slot_leaders.log')

def log(s):
    with open(LOG, 'a') as f:
        f.write(time.strftime('%H:%M:%S ') + s + '\n')

def load(p, default):
    try:
        return json.load(open(p))
    except Exception:
        return default

def main():
    env = read_env(os.path.join(ROOT, 'scorer', '.env'))
    key = env.get('HELIUS_API_KEY')
    if not key:
        sys.exit('no HELIUS_API_KEY')
    url = 'https://mainnet.helius-rpc.com'
    tx = json.load(open(os.path.join(HS, 'chain_examples_txcache.json')))
    buys = {s: v for s, v in tx.items() if v.get('kind') == 'buy' and v.get('slot')}
    ex = json.load(open(os.path.join(HS, 'examples_2026-09-29.json')))
    gaps = {e['our_signature']: e for e in ex['examples']}
    slots = sorted({v['slot'] for v in buys.values()})
    log(f'buy copies {len(buys)}, unique slots {len(slots)}')
    leaders = load(LEADER_CACHE, {})
    n_calls = 0
    for s in slots:
        if str(s) in leaders:
            continue
        try:
            r = rpc(url, 'getBlock', [s, {"encoding": "json", "transactionDetails": "none", "rewards": True, "maxSupportedTransactionVersion": 1}], key)
            n_calls += 1
            fee = [x for x in (r or {}).get('rewards', []) if x.get('rewardType') == 'Fee']
            leaders[str(s)] = fee[0]['pubkey'] if fee else None
        except Exception as e:
            leaders[str(s)] = None
            log(f'slot {s}: {type(e).__name__}')
        if n_calls % 25 == 0:
            json.dump(leaders, open(LEADER_CACHE, 'w'))
    json.dump(leaders, open(LEADER_CACHE, 'w'))
    log(f'leaders fetched: {n_calls} calls, {sum(1 for v in leaders.values() if v)} known')
    nodes = rpc(url, 'getClusterNodes', [], key)
    ip_of = {}
    for n in nodes or []:
        ip = tpu_ip(n)
        if ip:
            ip_of[n.get('pubkey')] = ip
    log(f'cluster nodes {len(nodes or [])}, with tpu {len(ip_of)}')
    want = sorted({ip_of[l] for l in set(leaders.values()) if l and l in ip_of})
    cache = load(IP_CACHE, {})
    now = time.time()
    looked = 0
    for ip in want:
        if ip in cache:
            continue
        pre = prefix24(ip)
        same = [c for i, c in cache.items() if prefix24(i) == pre and c.get('lat') is not None]
        if same:
            cache[ip] = dict(same[0], source='prefix')
            continue
        if looked >= 200:
            continue
        try:
            got = lookup_full(ip, env.get('IPINFO_TOKEN'))
            looked += 1
            cache[ip] = dict(got, source='ipinfo' if got.get('lat') is not None else 'none')
            if got.get('lat') is None:
                time.sleep(2)
        except Exception as e:
            log(f'ipinfo {ip}: {type(e).__name__}')
            time.sleep(1)
        if looked % 20 == 0:
            json.dump(cache, open(IP_CACHE, 'w'))
    json.dump(cache, open(IP_CACHE, 'w'))
    log(f'ips wanted {len(want)}, located {sum(1 for i in want if cache.get(i, {}).get("lat") is not None)}, lookups {looked}')

    def region_of(slot):
        l = leaders.get(str(slot))
        ip = ip_of.get(l) if l else None
        c = cache.get(ip) if ip else None
        if not c or c.get('lat') is None:
            return 'unknown', (c or {}).get('city') or (c or {}).get('country')
        return nearest_region(c['lat'], c['lon']), f"{c.get('city','')},{c.get('country','')}"

    rows = []
    for sig, v in buys.items():
        reg, place = region_of(v['slot'])
        e = gaps.get(sig)
        t = e.get('trigger') if e else None
        gap = e['index_gap_ours_minus_trigger'] if t and e['our_slot'] == t.get('slot') else None
        rows.append({'signature': sig, 'slot': v['slot'], 'outcome': v.get('outcome'), 'leader': leaders.get(str(v['slot'])), 'region': reg, 'place': place, 'index_gap': gap,
                     'rivals_between': e['rivals_between_count'] if e else None})
    by = collections.defaultdict(lambda: collections.Counter())
    for r in rows:
        by[r['region']]['copies'] += 1
        by[r['region']][r['outcome'] or 'none'] += 1
    gap_by = collections.defaultdict(list)
    for r in rows:
        if r['index_gap'] is not None:
            gap_by[r['region']].append(r['index_gap'])
    place_count = collections.Counter(r['place'] for r in rows)
    out = {'written': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()), 'buy_copies': len(rows), 'unique_slots': len(slots), 'leaders_known': sum(1 for s in slots if leaders.get(str(s))),
           'by_region': {k: dict(v) for k, v in by.items()}, 'index_gap_by_region': {k: sorted(v) for k, v in gap_by.items()}, 'places': place_count.most_common(40), 'rows': rows}
    json.dump(out, open(OUT_JSON, 'w'), indent=1)
    md = ['# Where the trial\'s buy copies landed: the slot leader\'s region (2026-10-01)', '',
          f'Buy copies {len(rows)} in {len(slots)} slots; leaders known for {out["leaders_known"]} slots (block fee reward); region = nearest Helius Sender city to the leader\'s TPU address (getClusterNodes + ipinfo, cached). Outcome codes: success = executed; 6042 = landed and reverted on pump\'s slippage check; 211 = our deadline; 2006 = creator moved.', '',
          '| leader region | copies | executed | 6042 | other | same-slot index gap (median, n) |', '|---|---|---|---|---|---|']
    for k, v in sorted(by.items(), key=lambda kv: -kv[1]['copies']):
        g = gap_by.get(k, [])
        med = g[len(g) // 2] if g else None
        other = v['copies'] - v.get('success', 0) - v.get('6042', 0)
        md.append(f"| {k} | {v['copies']} | {v.get('success', 0)} | {v.get('6042', 0)} | {other} | {med if med is not None else '—'} ({len(g)}) |")
    md += ['', '## Leader places (city,country) by copy count', ''] + [f'- {p}: {c}' for p, c in place_count.most_common(25)]
    open(OUT_MD, 'w').write('\n'.join(md) + '\n')
    log('done')
    print('\n'.join(md))

if __name__ == '__main__':
    main()
