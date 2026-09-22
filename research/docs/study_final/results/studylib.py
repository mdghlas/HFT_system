#!/usr/bin/env python3
"""Shared statistics and pricing for the day-5 study (pure stdlib).

Statistics (PRE_REGISTRATION.md section 0):
  cr1_mean(x, g)            mean and CR1 standard error clustered on g (one way)
  cr1_mean_2way(x, g1, g2)  mean and Cameron-Gelbach-Miller two-way CR1 SE (V1 + V2 - V12)
  paired(a, b, g)           mean difference a-b with its clustered SE, n and discordant count
  signflip_maxt(arms, g)    family-wise sign-flip permutation over arms (1,000 draws, max paired t)
  tie_set(...)              the arms not separated from the leader at 2 clustered SEs
  cluster_bootstrap_mean    resample clusters with replacement for a statistic of per-entity means
Pricing (study_v3.py, exit_measure.py: the engine's definitions):
  buy_tokens, sell_sol, Position (our own fill priced on the constant product), hold/ladder replays.
"""
import math, random, collections

FEE = 0.0125
LAM = 1_000_000_000
TIP_BUY = 0.0011
TIP_SELL = 0.001
BASE = 0.000005
HALF_LAM = 500_000_000


def mean(xs):
    return sum(xs) / len(xs) if xs else None


def cr1_mean(x, g):
    """Mean of x with the CR1 cluster-robust SE (intercept-only regression) clustered on g."""
    n = len(x)
    if n == 0:
        return None, None, 0, 0
    m = sum(x) / n
    sums = collections.defaultdict(float)
    for xi, gi in zip(x, g):
        sums[gi] += xi - m
    G = len(sums)
    if G < 2 or n < 2:
        return m, None, n, G
    v = sum(u * u for u in sums.values()) / (n * n)
    v *= (G / (G - 1.0)) * ((n - 1.0) / (n - 1.0))
    return m, math.sqrt(v), n, G


def _cluster_var(x, m, g):
    n = len(x)
    sums = collections.defaultdict(float)
    for xi, gi in zip(x, g):
        sums[gi] += xi - m
    G = len(sums)
    if G < 2:
        return None, G
    v = sum(u * u for u in sums.values()) / (n * n)
    return v * (G / (G - 1.0)), G


def cr1_mean_2way(x, g1, g2):
    """Two-way clustered SE (Cameron, Gelbach, Miller 2011): V = V(g1) + V(g2) - V(g1 x g2)."""
    n = len(x)
    if n == 0:
        return None, None, 0, (0, 0)
    m = sum(x) / n
    v1, G1 = _cluster_var(x, m, g1)
    v2, G2 = _cluster_var(x, m, g2)
    v12, _ = _cluster_var(x, m, [(a, b) for a, b in zip(g1, g2)])
    if v1 is None or v2 is None:
        se = math.sqrt(v1 if v1 is not None else (v2 if v2 is not None else 0)) if (v1 or v2) else None
        return m, se, n, (G1, G2)
    v = v1 + v2 - (v12 or 0.0)
    if v <= 0:
        v = max(v1, v2)
    return m, math.sqrt(v), n, (G1, G2)


def paired(a, b, g, g2=None):
    """Mean of a-b with clustered SE; n; discordant = rows where a != b."""
    d = [ai - bi for ai, bi in zip(a, b)]
    disc = sum(1 for x in d if x != 0.0)
    if g2 is None:
        m, se, n, G = cr1_mean(d, g)
    else:
        m, se, n, G = cr1_mean_2way(d, g, g2)
    return {"mean": m, "se": se, "n": n, "clusters": G, "discordant": disc,
            "t": (m / se if (se and se > 0) else None)}


def signflip_maxt(arms, g, draws=1000, seed=1):
    """arms: {name: list of paired differences (same rows, same order)}; g: cluster ids per row.
    Statistic: max over arms of the paired t (clustered). Returns the observed t per arm, the observed max,
    and the family-wise p per arm = share of draws whose max t >= that arm's observed t."""
    names = list(arms)
    if not names:
        return {}
    n = len(g)
    clusters = sorted(set(g))
    idx_of = {c: i for i, c in enumerate(clusters)}
    ci = [idx_of[x] for x in g]
    G = len(clusters)

    def t_of(d):
        m = sum(d) / n
        sums = [0.0] * G
        for x, c in zip(d, ci):
            sums[c] += x - m
        v = sum(u * u for u in sums) / (n * n) * (G / (G - 1.0)) if G > 1 else 0.0
        return (m / math.sqrt(v)) if v > 0 else 0.0

    obs = {nm: t_of(arms[nm]) for nm in names}
    rng = random.Random(seed)
    maxes = []
    for _ in range(draws):
        flips = [1.0 if rng.random() < 0.5 else -1.0 for _ in range(G)]
        best = None
        for nm in names:
            d = arms[nm]
            m = sum(x * flips[c] for x, c in zip(d, ci)) / n
            sums = [0.0] * G
            for x, c in zip(d, ci):
                sums[c] += x * flips[c] - m
            v = sum(u * u for u in sums) / (n * n) * (G / (G - 1.0)) if G > 1 else 0.0
            t = (m / math.sqrt(v)) if v > 0 else 0.0
            best = t if best is None or t > best else best
        maxes.append(best)
    p = {nm: sum(1 for mx in maxes if mx >= obs[nm]) / draws for nm in names}
    return {"t_obs": obs, "p_familywise": p, "draws": draws, "clusters": G}


def tie_set(values, g, leader=None, width=2.0):
    """values: {arm: list of per-row values (same rows)}. The leader is the arm with the highest mean
    (or the one given). Returns the tie set: arms whose paired difference to the leader is within
    `width` clustered SEs, plus the per-arm figures."""
    means = {a: mean(v) for a, v in values.items()}
    if leader is None:
        leader = max(means, key=lambda a: means[a])
    out = {}
    ties = []
    for a, v in values.items():
        if a == leader:
            out[a] = {"mean": means[a], "diff_to_leader": 0.0, "se": 0.0, "tied": True}
            ties.append(a); continue
        p = paired(values[leader], v, g)
        tied = p["se"] is None or p["mean"] <= width * p["se"]
        out[a] = {"mean": means[a], "diff_to_leader": p["mean"], "se": p["se"], "discordant": p["discordant"], "tied": tied}
        if tied:
            ties.append(a)
    return {"leader": leader, "tie_set": sorted(ties), "arms": out}


def per_entity_means(rows, ent_key, cluster_key, val_key):
    """rows: iterable of dicts. Returns {entity: mean of its per-cluster means} and {entity: set of clusters}."""
    acc = collections.defaultdict(lambda: collections.defaultdict(lambda: [0.0, 0]))
    for r in rows:
        c = acc[r[ent_key]][r[cluster_key]]
        c[0] += r[val_key]; c[1] += 1
    out = {}
    for e, d in acc.items():
        ms = [s / n for s, n in d.values()]
        out[e] = (sum(ms) / len(ms), len(ms))
    return out


def cluster_bootstrap(stat_fn, rows, cluster_key, draws=400, seed=1):
    """Resample clusters (e.g. mints) with replacement; stat_fn(rows_subset) -> float or None.
    Returns (point, se, draws_ok)."""
    by = collections.defaultdict(list)
    for r in rows:
        by[r[cluster_key]].append(r)
    keys = list(by)
    point = stat_fn(rows)
    rng = random.Random(seed)
    vals = []
    for _ in range(draws):
        sample = []
        for _ in range(len(keys)):
            sample.extend(by[keys[rng.randrange(len(keys))]])
        v = stat_fn(sample)
        if v is not None:
            vals.append(v)
    if len(vals) < 3:
        return point, None, len(vals)
    m = sum(vals) / len(vals)
    se = math.sqrt(sum((v - m) ** 2 for v in vals) / (len(vals) - 1))
    return point, se, len(vals)


def jackknife_blocks(stat_fn, rows, cluster_key, nblk=20):
    """Delete-one-block jackknife over clusters hashed into nblk blocks."""
    blk = {}
    for r in rows:
        c = r[cluster_key]
        if c not in blk:
            blk[c] = (hash(c) * 2654435761) % nblk
    vals = []
    for b in range(nblk):
        v = stat_fn([r for r in rows if blk[r[cluster_key]] != b])
        if v is not None:
            vals.append(v)
    B = len(vals)
    if B < 3:
        return None
    m = sum(vals) / B
    return math.sqrt((B - 1.0) / B * sum((v - m) ** 2 for v in vals))


# ---------------------------------------------------------------- pricing (study_v3.py definitions)
def buy_tokens(vs, vt, s_net):
    return vt - (vs * vt) // (vs + s_net) - 1


def sell_sol(vs, vt, t):
    return vs - (vs * vt) // (vt + t)


class Position:
    """Our fill of `size` SOL at reserves (fill_vs, fill_vt); every later price and sale is priced on the
    constant product with our own position in the pool (study_v3.py simulate, fix 4a)."""

    def __init__(self, fill_vs, fill_vt, size, vs_end, vt_end):
        self.size = size
        self.s_lam = int(size * LAM)
        self.s_net = int(self.s_lam / (1 + FEE))
        self.t_us = buy_tokens(fill_vs, fill_vt, self.s_net)
        self.ok = self.t_us > 0
        self.vs_end = vs_end; self.vt_end = vt_end
        self.remaining = self.t_us; self.sold = 0.0; self.n_sells = 0; self.out_gross = 0
        self.p_entry = ((fill_vs + self.s_net) / (fill_vt - self.t_us)) if self.ok and fill_vt > self.t_us else None

    def live(self, k):
        k = min(k, len(self.vs_end) - 1)
        vs = self.vs_end[k] + self.s_net - self.out_gross
        if vs <= 0:
            return 0, 0
        vt = (self.vs_end[k] * self.vt_end[k]) // vs
        return (vs, vt) if vt > 0 else (0, 0)

    def px(self, k):
        vs, vt = self.live(k)
        return (vs / vt) if vt > 0 else 0.0

    def sell(self, amt, k):
        amt = min(self.remaining, amt)
        if amt <= 0:
            return 0
        vs, vt = self.live(k)
        if vs <= 0 or vt <= 0:
            return 0
        gross = sell_sol(vs, vt, amt)
        self.out_gross += gross
        self.sold += gross * (1 - FEE) / LAM
        self.remaining -= amt
        self.n_sells += 1
        return gross

    def pnl(self):
        return self.sold - (self.size + TIP_BUY + BASE + self.n_sells * (TIP_SELL + BASE))

    def pnl_per_sol(self):
        return self.pnl() / self.size


def replay_hold(fill_vs, fill_vt, size, vs_end, vt_end, k):
    P = Position(fill_vs, fill_vt, size, vs_end, vt_end)
    if not P.ok:
        return None
    P.sell(P.t_us, k)
    return P.pnl_per_sol()


def fmt_pm(m, se, nd=4):
    if m is None:
        return "n/a"
    if se is None:
        return f"{m:+.{nd}f} ± n/a"
    return f"{m:+.{nd}f} ± {se:.{nd}f}"
