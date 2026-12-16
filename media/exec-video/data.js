const D={
 "schemas": [
  "template=031e713beca4 files=1 sheet='LossRun' sample='./examples/industries/insurance/data/mga_beacon_claims.xlsx'",
  "  columns: [program_line:String, gross_premium:Int, incurred_loss:Int, claim_count:Int]",
  "template=5b3a61958b9f files=1 sheet='LossRun' sample='./examples/industries/insurance/data/mga_corrupt_upload.xlsx'",
  "  columns: [program:String, written_premium:Currency, incurred_losses:Currency]",
  "template=efd15b8bfb45 files=1 sheet='Q4_Bordereau' sample='./examples/industries/insurance/data/mga_apex_bordereau.xlsx'",
  "  columns: [program:String, written_premium:Currency, incurred_losses:Currency]"
 ],
 "lossShql": "WITH programs AS (\n  FROM source(\"./examples/industries/insurance/data\")\n  MODE QUARANTINE\n  EXTRACT {\n    program: STRING,\n    written_premium: CURRENCY,\n    incurred_losses: CURRENCY\n  }\n)\nFROM programs\nAGGREGATE SUM(written_premium) AS total_premium, SUM(incurred_losses) AS total_losses BY program\nORDER BY total_losses DESC",
 "lossOut1": [
  "+-------------------+---------------+--------------+",
  "| program           | total_premium | total_losses |",
  "+-------------------+---------------+--------------+",
  "| Commercial Auto   | 1870000.0     | 1208500.0    |",
  "| General Liability | 960000.0      | 528000.0     |",
  "| Cyber Liability   | 840000.0      | 294000.0     |",
  "| Inland Marine     | 410000.0      | 143500.0     |",
  "+-------------------+---------------+--------------+",
  "[shale] files=3 hits=0 synthesized=3 written=0 skipped=false quarantined=1 elapsed=10ms",
  "[quarantine] ./examples/industries/insurance/data/mga_corrupt_upload.xlsx -> verification failed: ./examples/industries/insurance/data/mga_corrupt_upload.xlsx [LossRun R3C3]: column 'incurred_losses' sums to 310000.00, expected 999999.00 (delta 689999.00)"
 ],
 "lossOut2": [
  "+-------------------+---------------+--------------+",
  "| program           | total_premium | total_losses |",
  "+-------------------+---------------+--------------+",
  "| Commercial Auto   | 1870000.0     | 1208500.0    |",
  "| General Liability | 960000.0      | 528000.0     |",
  "| Cyber Liability   | 840000.0      | 294000.0     |",
  "| Inland Marine     | 410000.0      | 143500.0     |",
  "+-------------------+---------------+--------------+",
  "[shale] files=3 hits=3 synthesized=0 written=0 skipped=false quarantined=1 elapsed=6ms",
  "[quarantine] ./examples/industries/insurance/data/mga_corrupt_upload.xlsx -> verification failed: ./examples/industries/insurance/data/mga_corrupt_upload.xlsx [LossRun R3C3]: column 'incurred_losses' sums to 310000.00, expected 999999.00 (delta 689999.00)"
 ],
 "obOut": [
  "+------------------+---------+---------------+---------------+--------------------------------------------------------------------------------+",
  "| carrier          | lane    | contract_rate | billed_amount | _provenance                                                                    |",
  "+------------------+---------+---------------+---------------+--------------------------------------------------------------------------------+",
  "| FastLane Freight | CHI-DAL | 1850.0        | 2290.0        | ./examples/industries/logistics-3pl/data/invoices/fastlane_inv.xlsx#Invoice:R5 |",
  "| Ridgeway Express | ATL-EWR | 1420.0        | 1685.0        | ./examples/industries/logistics-3pl/data/invoices/ridgeway_inv.xlsx#Billing:R4 |",
  "+------------------+---------+---------------+---------------+--------------------------------------------------------------------------------+",
  "[shale] files=3 hits=0 synthesized=3 written=0 skipped=false quarantined=0 elapsed=11ms"
 ],
 "coldMs": 10,
 "warmMs": 6,
 "lossRows": [
  [
   "Commercial Auto",
   1870000.0,
   1208500.0
  ],
  [
   "General Liability",
   960000.0,
   528000.0
  ],
  [
   "Cyber Liability",
   840000.0,
   294000.0
  ],
  [
   "Inland Marine",
   410000.0,
   143500.0
  ]
 ],
 "charW": 0
};
