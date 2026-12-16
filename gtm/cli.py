from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from drafts import build_cold_email
from pipeline import Deal, compute_scoreboard, fetch_github_stars, load_pipeline, upsert_deal
from signals import scan_boards

DEFAULT_CSV = Path(__file__).resolve().parent / "pipeline.csv"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="shale-gtm", description="ShaleDB 60-day enterprise GTM CLI")
    sub = parser.add_subparsers(dest="cmd", required=True)

    sb = sub.add_parser("scoreboard", help="Print Monday executive scoreboard vs Day-60 targets")
    sb.add_argument("--csv", type=Path, default=DEFAULT_CSV)
    sb.add_argument("--live-stars", action="store_true")

    add = sub.add_parser("add", help="Add or update a target account in pipeline.csv")
    add.add_argument("--csv", type=Path, default=DEFAULT_CSV)
    add.add_argument("--company", required=True)
    add.add_argument("--industry", required=True, choices=["insurance", "cre", "pe", "logistics", "defense"])
    add.add_argument("--buyer-name", default="")
    add.add_argument("--buyer-role", default="CFO", choices=["CFO", "COO", "CTO"])
    add.add_argument("--email", default="")
    add.add_argument("--signal-source", default="")
    add.add_argument("--signal-evidence", default="")
    add.add_argument("--stage", default="identified")
    add.add_argument("--value", type=int, default=75_000)

    sig = sub.add_parser("signals", help="Scan public Greenhouse job boards for spreadsheet/parser pain")
    sig.add_argument("boards", nargs="+", help="Greenhouse board slugs")

    dr = sub.add_parser("draft", help="Generate a cold email draft in Joseph's voice")
    dr.add_argument("--company", required=True)
    dr.add_argument("--industry", required=True, choices=["insurance", "cre", "pe", "logistics", "defense"])
    dr.add_argument("--buyer-name", default="")
    dr.add_argument("--buyer-role", default="CFO", choices=["CFO", "COO", "CTO"])
    dr.add_argument("--signal-evidence", default="")
    dr.add_argument("--address", default="[YOUR_PHYSICAL_ADDRESS]")

    args = parser.parse_args(argv)
    if args.cmd == "scoreboard":
        stars = fetch_github_stars() if args.live_stars else None
        deals = load_pipeline(args.csv)
        print(json.dumps(compute_scoreboard(deals, github_stars=stars), indent=2))
        return 0
    if args.cmd == "add":
        upsert_deal(
            args.csv,
            Deal(
                company=args.company,
                industry=args.industry,
                buyer_name=args.buyer_name,
                buyer_role=args.buyer_role,
                email=args.email,
                signal_source=args.signal_source,
                signal_evidence=args.signal_evidence,
                stage=args.stage,
                annual_value_usd=args.value,
            ),
        )
        print(f"Saved {args.company} ({args.stage}) -> {args.csv}")
        return 0
    if args.cmd == "signals":
        matches = scan_boards(args.boards)
        print(json.dumps([m.__dict__ for m in matches], indent=2))
        return 0
    if args.cmd == "draft":
        draft = build_cold_email(
            company=args.company,
            industry=args.industry,
            buyer_name=args.buyer_name,
            buyer_role=args.buyer_role,
            signal_evidence=args.signal_evidence,
            physical_address=args.address,
        )
        print(f"Subject: {draft.subject}\n\n{draft.body}")
        return 0
    return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
