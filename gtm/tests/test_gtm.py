from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from drafts import BOOKING_URL, build_cold_email
from pipeline import Deal, compute_scoreboard, load_pipeline, upsert_deal
from signals import score_posting


class GtmAutomationTests(unittest.TestCase):
    def test_pipeline_upsert_and_scoreboard(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            csv_path = Path(tmp) / "pipeline.csv"
            upsert_deal(
                csv_path,
                Deal(
                    company="Northwind MGA",
                    industry="insurance",
                    buyer_name="Jane Doe",
                    buyer_role="CFO",
                    email="jane@northwind.example",
                    signal_source="greenhouse",
                    signal_evidence="hiring data analyst for bordereaux",
                    stage="convo_held",
                    annual_value_usd=90_000,
                ),
            )
            upsert_deal(
                csv_path,
                Deal(
                    company="Meridian CRE",
                    industry="cre",
                    buyer_name="Sam Lee",
                    buyer_role="COO",
                    email="sam@meridian.example",
                    signal_source="warm_intro",
                    signal_evidence="rent roll audit backlog",
                    stage="paid_poc",
                    annual_value_usd=120_000,
                ),
            )
            deals = load_pipeline(csv_path)
            self.assertEqual(len(deals), 2)
            board = compute_scoreboard(deals, github_stars=42)
            self.assertEqual(board["exec_convos"]["actual"], 2)
            self.assertEqual(board["pocs_scoped"]["actual"], 1)
            self.assertEqual(board["paid_pocs"]["actual"], 1)
            self.assertEqual(board["pipeline_usd"]["actual"], 120_000)
            self.assertEqual(board["github_stars"]["actual"], 42)

    def test_signal_scorer_detects_pain_and_ignores_noise(self) -> None:
        sig = score_posting(
            board="exampleco",
            title="Operations Data Analyst",
            text="Looking for someone to consolidate monthly carrier invoice spreadsheets and rate confirmations.",
            url="https://example.com/jobs/1",
        )
        self.assertIsNotNone(sig)
        assert sig is not None
        self.assertEqual(sig.inferred_vertical, "logistics")
        self.assertGreaterEqual(sig.score, 4)

        noise = score_posting(
            board="exampleco",
            title="Office Receptionist",
            text="Manage front desk visitors and conference room schedules.",
            url="https://example.com/jobs/2",
        )
        self.assertIsNone(noise)

    def test_cold_email_draft_contains_hook_booking_and_unsubscribe(self) -> None:
        draft = build_cold_email(
            company="Summit Re",
            industry="insurance",
            buyer_name="Alex Rivera",
            buyer_role="CFO",
            signal_evidence="your posting for a Bordereaux Data Engineer",
        )
        self.assertIn("loss ratio by program", draft.body)
        self.assertIn(BOOKING_URL, draft.body)
        self.assertIn("unsubscribe", draft.body.lower())
        self.assertIn("tryshaledb.com", draft.body)


if __name__ == "__main__":
    unittest.main()
