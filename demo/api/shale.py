"""Tiny client for the local ShaleDB engine (`shale serve`).

The engine is the database: it reads the spreadsheets in ./data in place, learns
each layout once, verifies the values, caches them, and answers ShaleQL. This
module just sends the query text and times the round trip.
"""

from __future__ import annotations

import os
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import httpx

ENGINE_URL = os.environ.get("SHALE_ENGINE_URL", "http://127.0.0.1:8080")
QUERY_DIR = Path(__file__).resolve().parent.parent / "queries"

_client = httpx.Client(base_url=ENGINE_URL, timeout=120)


class ShaleError(RuntimeError):
    pass


@dataclass
class Result:
    rows: list[dict[str, Any]]
    columns: list[dict[str, str]]
    quarantined: list[dict[str, str]]
    stats: dict[str, Any]
    query: str
    roundtrip_ms: float
    verifications: list[dict[str, Any]] = field(default_factory=list)

    def meta(self) -> dict[str, Any]:
        """What the UI shows next to every chart: the ShaleQL, timings and checks."""
        return {
            "shaleql": self.query,
            "engine_ms": self.stats.get("elapsed_ms"),
            "roundtrip_ms": round(self.roundtrip_ms, 1),
            "files_scanned": self.stats.get("files_scanned"),
            "cache_hits": self.stats.get("cache_hits"),
            "plans_synthesized": self.stats.get("plans_synthesized"),
            "rows": len(self.rows),
            "quarantined": self.quarantined,
        }


def load(name: str) -> str:
    """Read queries/<name>.shql fresh on every call, so you can edit and refresh."""
    return (QUERY_DIR / f"{name}.shql").read_text()


def run(query: str) -> Result:
    start = time.perf_counter()
    try:
        resp = _client.post("/query", json={"query": query})
    except httpx.ConnectError as e:
        raise ShaleError(f"ShaleDB engine is not running at {ENGINE_URL}. Start it with ./run.sh") from e
    elapsed = (time.perf_counter() - start) * 1000
    body = resp.json()
    if resp.status_code != 200:
        raise ShaleError(body.get("error", f"engine returned {resp.status_code}"))
    return Result(
        rows=body.get("rows", []),
        columns=body.get("columns", []),
        quarantined=body.get("quarantined", []),
        stats=body.get("stats", {}),
        verifications=body.get("verifications", []),
        query=query,
        roundtrip_ms=elapsed,
    )


def run_named(name: str) -> Result:
    return run(load(name))


def schemas(pattern: str) -> dict[str, Any]:
    resp = _client.post("/schemas", json={"pattern": pattern})
    body = resp.json()
    if resp.status_code != 200:
        raise ShaleError(body.get("error", "schema discovery failed"))
    return body


def inspect(pattern: str) -> dict[str, Any]:
    resp = _client.post("/inspect", json={"pattern": pattern})
    body = resp.json()
    if resp.status_code != 200:
        raise ShaleError(body.get("error", "inspect failed"))
    return body


def health() -> dict[str, Any]:
    try:
        return _client.get("/health", timeout=2).json()
    except httpx.HTTPError:
        return {"status": "down"}
