from __future__ import annotations

import csv
from pathlib import Path
from xlsx_util import write_xlsx

ROOT = Path(__file__).resolve().parent


def build_insurance() -> None:
    base = ROOT / "insurance"
    write_xlsx(
        base / "data/mga_apex_bordereau.xlsx",
        [
            (
                "Q4_Bordereau",
                [
                    ["APEX MGA HOLDINGS — Q4 BORDEREAU EXPORT"],
                    ["Partner: Apex Specialty MGA", None, "Quarter: 2026-Q4"],
                    [],
                    ["Program", "Written Premium", "Incurred Losses"],
                    ["Commercial Auto", "$1,250,000.00", "$712,500.00"],
                    ["Cyber Liability", "$840,000.00", "$294,000.00"],
                    ["General Liability", "$960,000.00", "$528,000.00"],
                    ["Grand Total", "$3,050,000.00", "$1,534,500.00"],
                ],
            )
        ],
    )
    write_xlsx(
        base / "data/mga_beacon_claims.xlsx",
        [
            (
                "LossRun",
                [
                    [None, "BEACON UNDERWRITING LOSS RUN"],
                    [None, "Program Line", "Gross Premium", "Incurred Loss ($)", "Claim Count"],
                    [None, "Commercial Auto", 620000.0, 496000.0, 41],
                    [None, "Inland Marine", 410000.0, 143500.0, 12],
                    [None, "Total", 1030000.0, 639500.0, 53],
                ],
            )
        ],
    )
    write_xlsx(
        base / "data/mga_corrupt_upload.xlsx",
        [
            (
                "LossRun",
                [
                    ["Program", "Written Premium", "Incurred Losses"],
                    ["Commercial Auto", "$500,000.00", "$310,000.00"],
                    ["Grand Total", "$500,000.00", "$999,999.00"],
                ],
            )
        ],
    )
    (base / "loss_ratio_by_program.shql").write_text(
        """WITH programs AS (
  FROM source("./examples/industries/insurance/data")
  MODE QUARANTINE
  EXTRACT {
    program: STRING,
    written_premium: CURRENCY,
    incurred_losses: CURRENCY
  }
)
FROM programs
AGGREGATE SUM(written_premium) AS total_premium, SUM(incurred_losses) AS total_losses BY program
ORDER BY total_losses DESC
""",
        encoding="utf-8",
    )


def build_cre() -> None:
    base = ROOT / "commercial-real-estate"
    write_xlsx(
        base / "data/rent_rolls/oakridge_plaza.xlsx",
        [
            (
                "RentRoll",
                [
                    ["OAKRIDGE PLAZA — RENT ROLL", None, "Property: Oakridge Plaza"],
                    [],
                    ["Tenant", "Unit", "Monthly Rent"],
                    ["Harbor Coffee", "101", "$8,500.00"],
                    ["Meridian Dental", "201", "$14,000.00"],
                    ["Northstar Legal", "301", "$19,500.00"],
                    ["Grand Total", None, "$42,000.00"],
                ],
            )
        ],
    )
    write_xlsx(
        base / "data/rent_rolls/summit_center.xlsx",
        [
            (
                "RentRoll",
                [
                    ["Property: Summit Logistics Center"],
                    ["Tenant Name", "Suite", "Base Rent Monthly"],
                    ["Atlas 3PL", "A", "$30,000.00"],
                    ["Beacon Cold Storage", "B", "$25,000.00"],
                    ["Total", None, "$55,000.00"],
                ],
            )
        ],
    )
    write_xlsx(
        base / "data/operating_statements/q4_borrowers.xlsx",
        [
            (
                "OperatingStmt",
                [
                    ["BORROWER OPERATING SUMMARY — MONTHLY RUN RATE"],
                    ["Property Name", "Reported Monthly Rent", "Operating Expenses", "NOI"],
                    ["Oakridge Plaza", "$42,000.00", "$14,200.00", "$27,800.00"],
                    ["Summit Logistics Center", "$49,500.00", "$18,000.00", "$31,500.00"],
                ],
            )
        ],
    )
    (base / "rent_vs_operating.shql").write_text(
        """WITH
  rolls AS (
    FROM source("./examples/industries/commercial-real-estate/data/rent_rolls")
    EXTRACT { property: STRING, tenant: STRING, monthly_rent: CURRENCY }
  ),
  rolled AS (
    FROM rolls
    AGGREGATE SUM(monthly_rent) AS rent_roll_monthly BY property
  ),
  ops AS (
    FROM source("./examples/industries/commercial-real-estate/data/operating_statements")
    EXTRACT { property: STRING, reported_monthly_rent: CURRENCY, noi: CURRENCY }
  )
FROM rolled
JOIN ops ON rolled.property = ops.property
WHERE rolled.rent_roll_monthly != ops.reported_monthly_rent
""",
        encoding="utf-8",
    )


def build_pe() -> None:
    base = ROOT / "private-equity"
    write_xlsx(
        base / "data/northwind_ops.xlsx",
        [
            (
                "MonthlyPack",
                [
                    ["NORTHWIND INDUSTRIALS — NOV BOARD PACK"],
                    ["Portco: Northwind Industrials", "Month: 2026-11-30"],
                    [],
                    ["Segment", "Revenue", "EBITDA", "Ending Cash"],
                    ["Components", "$4,200,000.00", "$910,000.00", "$1,450,000.00"],
                    ["Aftermarket", "$1,800,000.00", "$490,000.00", "$620,000.00"],
                    ["Total", "$6,000,000.00", "$1,400,000.00", "$2,070,000.00"],
                ],
            )
        ],
    )
    write_xlsx(
        base / "data/summit_freight.xlsx",
        [
            (
                "Financials",
                [
                    [None, "Portco: Summit Cold Chain"],
                    [None, "Division", "Gross Sales", "Adj. EBITDA", "Cash Balance"],
                    [None, "Midwest", 3100000.0, 615000.0, 980000.0],
                    [None, "Southeast", 2450000.0, 505000.0, 740000.0],
                    [None, "Grand Total", 5550000.0, 1120000.0, 1720000.0],
                ],
            )
        ],
    )
    (base / "portco_consolidation.shql").write_text(
        """WITH raw_pack AS (
  FROM source("./examples/industries/private-equity/data")
  MODE STRICT
  EXTRACT {
    portco: STRING,
    ebitda: CURRENCY,
    ending_cash: CURRENCY
  }
)
FROM raw_pack
AGGREGATE SUM(ebitda) AS total_ebitda, SUM(ending_cash) AS total_cash BY portco
ORDER BY total_ebitda DESC
""",
        encoding="utf-8",
    )


def build_logistics() -> None:
    base = ROOT / "logistics-3pl"
    contracts_path = base / "data/contracts/carrier_rates.csv"
    contracts_path.parent.mkdir(parents=True, exist_ok=True)
    with contracts_path.open("w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)
        w.writerow(["carrier", "lane", "contract_rate"])
        w.writerow(["FastLane Freight", "CHI-DAL", "1850.00"])
        w.writerow(["Ridgeway Express", "ATL-EWR", "1420.00"])
        w.writerow(["Pacific Haulers", "LAX-SEA", "2100.00"])

    write_xlsx(
        base / "data/invoices/fastlane_inv.xlsx",
        [
            (
                "Invoice",
                [
                    ["FASTLANE FREIGHT — STATEMENT #FL-8821"],
                    ["Carrier: FastLane Freight"],
                    ["Lane", "Shipment ID", "Amount Billed"],
                    ["CHI-DAL", "SHP-101", "$1,850.00"],
                    ["CHI-DAL", "SHP-104", "$2,290.00"],
                    ["Total", None, "$4,140.00"],
                ],
            )
        ],
    )
    write_xlsx(
        base / "data/invoices/ridgeway_inv.xlsx",
        [
            (
                "Billing",
                [
                    ["Carrier: Ridgeway Express"],
                    ["Freight Lane", "Load #", "Freight Charge ($)", "Billed Date"],
                    ["ATL-EWR", "LD-501", 1420.0, "2026-11-18"],
                    ["ATL-EWR", "LD-509", 1685.0, "2026-11-24"],
                    ["Grand Total", None, 3105.0, None],
                ],
            )
        ],
    )
    (base / "rate_overbilling.shql").write_text(
        """WITH
  inv AS (
    FROM source("./examples/industries/logistics-3pl/data/invoices")
    EXTRACT {
      carrier: STRING,
      lane: STRING,
      billed_amount: CURRENCY
    }
    WITH PROVENANCE
  ),
  rates AS (
    FROM source("./examples/industries/logistics-3pl/data/contracts/*.csv")
    EXTRACT { carrier: STRING, lane: STRING, contract_rate: CURRENCY }
  )
FROM inv
JOIN rates ON inv.carrier = rates.carrier AND inv.lane = rates.lane
WHERE inv.billed_amount > rates.contract_rate
""",
        encoding="utf-8",
    )


def build_gov_defense() -> None:
    base = ROOT / "gov-defense"
    write_xlsx(
        base / "data/norfolk_depot.xlsx",
        [
            (
                "Inventory",
                [
                    ["NORFOLK DEPOT — WEEKLY PARTS COUNT"],
                    ["Site: Norfolk Depot"],
                    ["Part Number", "On Hand", "Reorder Point"],
                    ["NSN-4820-01", 18, 25],
                    ["NSN-5310-09", 140, 60],
                ],
            )
        ],
    )
    write_xlsx(
        base / "data/huntsville_plant.xlsx",
        [
            (
                "Stock",
                [
                    ["Site Name: Huntsville Plant"],
                    ["Part #", "Qty On Hand", "Min Reorder Level"],
                    ["NSN-4820-01", 9, 20],
                    ["NSN-6135-04", 4, 15],
                ],
            )
        ],
    )
    (base / "shortage_alerts.shql").write_text(
        """FROM source("./examples/industries/gov-defense/data")
MODE STRICT
WHERE on_hand < reorder_point
EXTRACT {
  site: STRING,
  part_number: STRING,
  on_hand: INT,
  reorder_point: INT
}
ORDER BY on_hand ASC
WITH PROVENANCE
""",
        encoding="utf-8",
    )


def main() -> None:
    build_insurance()
    build_cre()
    build_pe()
    build_logistics()
    build_gov_defense()
    print("Generated all 5 industry demo packs under examples/industries/")


if __name__ == "__main__":
    main()
