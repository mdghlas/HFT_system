#!/usr/bin/env python3
"""Collect full decoded sample records (with account lists, inner CPIs, events) per category from norm.jsonl (streaming).
Output: re_samples.json (target custom-program txs per (prog, opcode, ok, err)), direct_samples.json (target direct pump/amm txs per (ix, ok, err)),
        f7_gsaj3_samples.json (other fee payers), misc_samples.json (CB|CB, sweeps, OKX, standalone close, etc.)
Usage: make_samples.py norm.jsonl"""
import json, sys, collections

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
PER_KEY = 3

def main():
    re_s = collections.defaultdict(list)
    direct_s = collections.defaultdict(list)
    other = collections.defaultdict(list)
    misc = collections.defaultdict(list)
    counts = collections.Counter()
    for line in open(sys.argv[1]):
        r = json.loads(line)
        ok = r['err'] is None
        errs = json.dumps(r['err'])
        if r['fee_payer'] != TARGET:
            k = f"{r['fee_payer'][:8]}|{r['shape']}|{errs}"
            counts[k] += 1
            if len(other[k]) < PER_KEY:
                other[k].append(r)
            continue
        if r.get('custom'):
            c = r['custom']
            k = f"{c['prog']}|{c['opcode']:#04x}|len{c['data_len']}|{'OK' if ok else errs}|{r['shape']}"
            counts[k] += 1
            if len(re_s[k]) < PER_KEY:
                re_s[k].append(r)
        elif r.get('direct'):
            k = f"{r['direct'].get('prog')}|{r['direct'].get('ix')}|{'OK' if ok else errs}|{r['shape']}"
            counts[k] += 1
            if len(direct_s[k]) < PER_KEY:
                direct_s[k].append(r)
        else:
            k = f"{r['shape']}|{'OK' if ok else errs}"
            counts[k] += 1
            if len(misc[k]) < PER_KEY:
                misc[k].append(r)
    json.dump({"counts": {k: v for k, v in counts.items() if k in re_s}, "samples": re_s}, open("re_samples.json", "w"))
    json.dump({"counts": {k: v for k, v in counts.items() if k in direct_s}, "samples": direct_s}, open("direct_samples.json", "w"))
    json.dump({"counts": {k: v for k, v in counts.items() if k in other}, "samples": other}, open("f7_gsaj3_samples.json", "w"))
    json.dump({"counts": {k: v for k, v in counts.items() if k in misc}, "samples": misc}, open("misc_samples.json", "w"))
    for k, v in sorted(counts.items(), key=lambda kv: -kv[1]):
        print(v, k)

main()
