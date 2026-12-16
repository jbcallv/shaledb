"""Plain-Python statistics on top of verified ShaleDB rows. No pandas needed."""

from __future__ import annotations

import math
import statistics as st
from collections import Counter
from typing import Iterable, Sequence


def pct(part: float, whole: float) -> float | None:
    return None if not whole else part / whole * 100


def quantile(xs: Sequence[float], q: float) -> float | None:
    if not xs:
        return None
    s = sorted(xs)
    pos = (len(s) - 1) * q
    lo, hi = math.floor(pos), math.ceil(pos)
    return s[lo] + (s[hi] - s[lo]) * (pos - lo)


def summary(xs: Sequence[float]) -> dict[str, float | int | None]:
    xs = [x for x in xs if x is not None]
    if not xs:
        return {"n": 0}
    return {
        "n": len(xs),
        "total": sum(xs),
        "mean": st.fmean(xs),
        "median": st.median(xs),
        "p25": quantile(xs, 0.25),
        "p75": quantile(xs, 0.75),
        "p90": quantile(xs, 0.90),
        "min": min(xs),
        "max": max(xs),
        "stdev": st.stdev(xs) if len(xs) > 1 else 0.0,
    }


def _ranks(xs: Sequence[float]) -> list[float]:
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    ranks = [0.0] * len(xs)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and xs[order[j + 1]] == xs[order[i]]:
            j += 1
        avg = (i + j) / 2 + 1
        for k in range(i, j + 1):
            ranks[order[k]] = avg
        i = j + 1
    return ranks


def spearman(xs: Sequence[float], ys: Sequence[float]) -> float | None:
    """Rank correlation: robust to the huge size differences in financial data."""
    if len(xs) < 3:
        return None
    rx, ry = _ranks(xs), _ranks(ys)
    try:
        return st.correlation(rx, ry)
    except st.StatisticsError:
        return None


def iqr_outliers(xs: Sequence[float], k: float = 3.0) -> float | None:
    """Upper fence (Q3 + k*IQR). Values above it are unusually large."""
    q1, q3 = quantile(xs, 0.25), quantile(xs, 0.75)
    if q1 is None or q3 is None:
        return None
    return q3 + k * (q3 - q1)


BENFORD = {d: math.log10(1 + 1 / d) for d in range(1, 10)}


def benford(amounts: Iterable[float]) -> dict:
    """First-digit test used in audits. Natural payment data follows Benford's law;
    big deviations can point to made-up or threshold-dodging amounts."""
    digits = []
    for a in amounts:
        a = abs(a)
        if a >= 1:
            digits.append(int(str(int(a))[0]))
    n = len(digits)
    counts = Counter(digits)
    observed = {d: counts.get(d, 0) / n if n else 0 for d in range(1, 10)}
    mad = sum(abs(observed[d] - BENFORD[d]) for d in range(1, 10)) / 9 if n else None
    # Nigrini's first-digit MAD thresholds
    if mad is None:
        verdict = "not enough data"
    elif mad < 0.006:
        verdict = "close conformity"
    elif mad < 0.012:
        verdict = "acceptable conformity"
    elif mad < 0.015:
        verdict = "marginal conformity"
    else:
        verdict = "nonconformity"
    return {
        "n": n,
        "observed": observed,
        "expected": BENFORD,
        "mad": mad,
        "verdict": verdict,
    }


def concentration(values: Sequence[float], top: int = 5) -> dict:
    vals = sorted((v for v in values if v and v > 0), reverse=True)
    total = sum(vals)
    if not total:
        return {"top_share": None, "hhi": None, "gini": None}
    shares = [v / total for v in vals]
    hhi = sum((s * 100) ** 2 for s in shares)
    n = len(vals)
    asc = sorted(vals)
    gini = (2 * sum((i + 1) * v for i, v in enumerate(asc)) / (n * total)) - (n + 1) / n
    return {"top_share": sum(shares[:top]) * 100, "hhi": hhi, "gini": gini}


def histogram(xs: Sequence[float], edges: Sequence[float]) -> list[dict]:
    """Counts per [edge_i, edge_i+1) bucket; the last bucket is open-ended."""
    out = []
    for i, lo in enumerate(edges):
        hi = edges[i + 1] if i + 1 < len(edges) else math.inf
        out.append({"from": lo, "to": None if hi == math.inf else hi, "count": sum(1 for x in xs if lo <= x < hi)})
    return out
