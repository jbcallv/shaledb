from __future__ import annotations

import json
import urllib.request
from dataclasses import dataclass
from typing import Iterable

PAIN_KEYWORDS: dict[str, tuple[int, str]] = {
    "bordereaux": (4, "insurance"),
    "loss run": (4, "insurance"),
    "loss runs": (4, "insurance"),
    "rent roll": (4, "cre"),
    "operating statement": (3, "cre"),
    "portfolio company": (3, "pe"),
    "consolidat": (2, "pe"),
    "carrier invoice": (4, "logistics"),
    "rate confirmation": (4, "logistics"),
    "excel": (2, "ops"),
    "spreadsheet": (3, "ops"),
    "ingestion pipeline": (3, "engineering"),
    "custom parser": (4, "engineering"),
    "reconciliation": (2, "finance"),
    "etl": (1, "engineering"),
}


@dataclass
class JobSignal:
    board: str
    title: str
    url: str
    score: int
    matched_terms: list[str]
    inferred_vertical: str


def score_posting(board: str, title: str, text: str, url: str) -> JobSignal | None:
    haystack = f"{title}\n{text}".lower()
    matched: list[str] = []
    score = 0
    vertical_counts: dict[str, int] = {}

    for term, (weight, vertical) in PAIN_KEYWORDS.items():
        if term in haystack:
            matched.append(term)
            score += weight
            vertical_counts[vertical] = vertical_counts.get(vertical, 0) + weight

    if score < 3:
        return None
    inferred = max(vertical_counts.items(), key=lambda kv: kv[1])[0]
    return JobSignal(
        board=board,
        title=title,
        url=url,
        score=score,
        matched_terms=matched,
        inferred_vertical=inferred,
    )


def scan_greenhouse_board(slug: str) -> list[JobSignal]:
    url = f"https://boards-api.greenhouse.io/v1/boards/{slug}/jobs?content=true"
    req = urllib.request.Request(url, headers={"User-Agent": "shaledb-gtm"})
    with urllib.request.urlopen(req, timeout=12) as resp:
        data = json.loads(resp.read().decode("utf-8"))

    signals: list[JobSignal] = []
    for job in data.get("jobs", []):
        sig = score_posting(
            board=slug,
            title=job.get("title", ""),
            text=job.get("content", ""),
            url=job.get("absolute_url", ""),
        )
        if sig:
            signals.append(sig)
    return sorted(signals, key=lambda s: s.score, reverse=True)


def scan_boards(slugs: Iterable[str]) -> list[JobSignal]:
    all_signals: list[JobSignal] = []
    for slug in slugs:
        clean = slug.strip()
        if not clean:
            continue
        try:
            all_signals.extend(scan_greenhouse_board(clean))
        except Exception:
            continue
    return sorted(all_signals, key=lambda s: s.score, reverse=True)
