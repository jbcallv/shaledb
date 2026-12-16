from __future__ import annotations

import csv
import json
import urllib.request
from dataclasses import asdict, dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Iterable

STAGES = (
    "identified",
    "contacted",
    "convo_held",
    "poc_scoped",
    "paid_poc",
    "annual_contract",
    "closed_lost",
)

TARGETS = {
    "exec_convos": 25,
    "pocs_scoped": 6,
    "paid_pocs": 3,
    "annual_contracts": 1,
    "pipeline_usd": 300_000,
    "github_stars": 500,
}

FIELDNAMES = [
    "company",
    "industry",
    "buyer_name",
    "buyer_role",
    "email",
    "signal_source",
    "signal_evidence",
    "stage",
    "annual_value_usd",
    "last_touch_at",
    "notes",
]


@dataclass
class Deal:
    company: str
    industry: str
    buyer_name: str
    buyer_role: str
    email: str
    signal_source: str
    signal_evidence: str
    stage: str = "identified"
    annual_value_usd: int = 75_000
    last_touch_at: str = ""
    notes: str = ""


def load_pipeline(csv_path: Path) -> list[Deal]:
    if not csv_path.exists():
        return []
    with csv_path.open("r", newline="", encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh))
    deals: list[Deal] = []
    for r in rows:
        deals.append(
            Deal(
                company=r["company"],
                industry=r["industry"],
                buyer_name=r.get("buyer_name", ""),
                buyer_role=r.get("buyer_role", "CTO"),
                email=r.get("email", ""),
                signal_source=r.get("signal_source", ""),
                signal_evidence=r.get("signal_evidence", ""),
                stage=r.get("stage", "identified"),
                annual_value_usd=int(r.get("annual_value_usd") or 0),
                last_touch_at=r.get("last_touch_at", ""),
                notes=r.get("notes", ""),
            )
        )
    return deals


def save_pipeline(csv_path: Path, deals: Iterable[Deal]) -> None:
    csv_path.parent.mkdir(parents=True, exist_ok=True)
    with csv_path.open("w", newline="", encoding="utf-8") as fh:
        writer = csv.DictWriter(fh, fieldnames=FIELDNAMES)
        writer.writeheader()
        for deal in deals:
            writer.writerow(asdict(deal))


def upsert_deal(csv_path: Path, deal: Deal) -> None:
    if deal.stage not in STAGES:
        raise ValueError(f"invalid stage '{deal.stage}'; expected one of {', '.join(STAGES)}")
    deals = load_pipeline(csv_path)
    if not deal.last_touch_at:
        deal.last_touch_at = datetime.now(timezone.utc).strftime("%Y-%m-%d")
    for idx, existing in enumerate(deals):
        if existing.company.lower() == deal.company.lower() and existing.email.lower() == deal.email.lower():
            deals[idx] = deal
            save_pipeline(csv_path, deals)
            return
    deals.append(deal)
    save_pipeline(csv_path, deals)


def fetch_github_stars(repo: str = "jbcallv/shaledb") -> int | None:
    req = urllib.request.Request(
        f"https://api.github.com/repos/{repo}",
        headers={"User-Agent": "shaledb-gtm"},
    )
    try:
        with urllib.request.urlopen(req, timeout=8) as resp:
            data = json.loads(resp.read().decode("utf-8"))
            return int(data.get("stargazers_count", 0))
    except Exception:
        return None


def compute_scoreboard(deals: list[Deal], github_stars: int | None = None) -> dict[str, object]:
    convo_stages = {"convo_held", "poc_scoped", "paid_poc", "annual_contract"}
    scoped_stages = {"poc_scoped", "paid_poc", "annual_contract"}
    paid_stages = {"paid_poc", "annual_contract"}

    exec_convos = sum(1 for d in deals if d.stage in convo_stages)
    pocs_scoped = sum(1 for d in deals if d.stage in scoped_stages)
    paid_pocs = sum(1 for d in deals if d.stage in paid_stages)
    annual_contracts = sum(1 for d in deals if d.stage == "annual_contract")
    pipeline_usd = sum(d.annual_value_usd for d in deals if d.stage in scoped_stages)

    return {
        "total_accounts": len(deals),
        "exec_convos": {"actual": exec_convos, "target": TARGETS["exec_convos"]},
        "pocs_scoped": {"actual": pocs_scoped, "target": TARGETS["pocs_scoped"]},
        "paid_pocs": {"actual": paid_pocs, "target": TARGETS["paid_pocs"]},
        "annual_contracts": {"actual": annual_contracts, "target": TARGETS["annual_contracts"]},
        "pipeline_usd": {"actual": pipeline_usd, "target": TARGETS["pipeline_usd"]},
        "github_stars": {"actual": github_stars, "target": TARGETS["github_stars"]},
    }
