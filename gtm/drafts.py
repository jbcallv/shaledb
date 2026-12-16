from __future__ import annotations

from dataclasses import dataclass

BOOKING_URL = "https://eximotech.zohobookings.com/4939300000000042045"

INDUSTRY_HOOKS: dict[str, dict[str, str]] = {
    "insurance": {
        "files": "partner loss runs, bordereaux, and claims exports",
        "question": "your loss ratio by program across every partner this quarter",
    },
    "cre": {
        "files": "borrower rent rolls and monthly operating statements",
        "question": "which properties' rent rolls don't match their operating statements",
    },
    "pe": {
        "files": "monthly reporting packs from every portfolio company",
        "question": "EBITDA and cash across every portco without a 2-week consolidation",
    },
    "logistics": {
        "files": "carrier invoices, rate confirmations, and POD spreadsheets",
        "question": "which carriers billed above contract rates last month",
    },
    "defense": {
        "files": "parts, inventory, and maintenance spreadsheets across every site",
        "question": "where you're about to run short across every site's sheets",
    },
}

ROLE_ANGLES: dict[str, str] = {
    "CFO": "Every number traces back to the exact source spreadsheet cell for audit, and out-of-balance totals stop instead of slipping through.",
    "COO": "Live answers across every partner format without manual rekeying — and broken uploads get flagged automatically.",
    "CTO": "Self-hosted inside your VPC with read-only access and zero SaaS uploads, so your team stops building one-off ingestion parsers.",
}


@dataclass
class EmailDraft:
    subject: str
    body: str


def build_cold_email(
    *,
    company: str,
    industry: str,
    buyer_name: str,
    buyer_role: str,
    signal_evidence: str = "",
    sender_name: str = "Joseph Call",
    physical_address: str = "[YOUR_PHYSICAL_ADDRESS]",
) -> EmailDraft:
    hook = INDUSTRY_HOOKS.get(industry.lower(), INDUSTRY_HOOKS["insurance"])
    role_note = ROLE_ANGLES.get(buyer_role.upper(), ROLE_ANGLES["CTO"])
    first = buyer_name.split()[0] if buyer_name.strip() else "there"

    signal_line = f"Noticed {signal_evidence.strip()} at {company}. " if signal_evidence.strip() else ""
    subject = f"{company}: querying {hook['files']} without custom parsers"

    body = (
        f"Hi {first},\n\n"
        f"{signal_line}Teams in your space usually juggle dozens of partner formats across {hook['files']}, "
        f"making it surprisingly painful to answer {hook['question']} without custom ETL scripts or manual cleanup.\n\n"
        f"I built ShaleDB (open-source, Rust) to query those messy spreadsheets directly where they live in milliseconds — no pipeline project required. "
        f"{role_note}\n\n"
        f"Happy to run a quick 20-minute walkthrough on anonymized sample sheets or send a 30-min slot: {BOOKING_URL}\n\n"
        f"— {sender_name}, Founder at ShaleDB\n\n"
        f"---\n"
        f"Sent from tryshaledb.com · {physical_address}\n"
        f"Reply 'unsubscribe' to opt out of future emails.\n"
    )
    return EmailDraft(subject=subject, body=body)
