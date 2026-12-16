export interface QueryPreset {
  label: string;
  query: string;
}

export const PRESETS: QueryPreset[] = [
  {
    label: 'Invoices (Date Range)',
    query: `FROM source("./test_data/invoice*.xlsx") AS inv
MODE STRICT
WHERE inv.details IS NOT NULL AND inv.amount > 0
EXTRACT {
  bill_to: STRING,
  start_date: DATE,
  end_date: DATE,
  details: STRING?,
  amount: CURRENCY
}
AGGREGATE SUM(inv.amount) AS total_billed, COUNT(*) AS items BY inv.bill_to, inv.start_date, inv.end_date
ORDER BY inv.start_date ASC`
  },
  {
    label: 'Timesheets (Metadata)',
    query: `FROM source("./test_data/timesheet_*.xlsx") AS ts
MODE STRICT
WHERE ts.mon IS NOT NULL
EXTRACT {
  consultant_name: STRING,
  week_ending: DATE,
  mon: FLOAT?,
  weekly_total: FLOAT
}
AGGREGATE SUM(ts.weekly_total) AS total_hours, COUNT(*) AS weeks BY ts.consultant_name, ts.week_ending
ORDER BY ts.week_ending ASC`
  },
  {
    label: 'PDF Semantic',
    query: `FROM source("./test_data/*.pdf") AS docs
MODE SEMANTIC
WHERE SEMANTIC("security agentic engineering")
EXTRACT { page: INT, line: INT, text: STRING }
LIMIT 25
WITH PROVENANCE`
  },
  {
    label: 'Multi-Modal CTE',
    query: `WITH
  inv AS (
    FROM source("./test_data/invoice*.xlsx")
    MODE STRICT
    WHERE details IS NOT NULL
    EXTRACT { bill_to: STRING, end_date: DATE, details: STRING?, amount: CURRENCY }
  ),
  ts AS (
    FROM source("./test_data/timesheet_*.xlsx")
    MODE STRICT
    WHERE mon IS NOT NULL
    EXTRACT { consultant_name: STRING, week_ending: DATE, mon: FLOAT?, weekly_total: FLOAT }
  )
FROM inv
JOIN ts ON inv.end_date = ts.week_ending
EXTRACT { bill_to: STRING, consultant_name: STRING, end_date: DATE, amount: CURRENCY, weekly_total: FLOAT }
AGGREGATE SUM(inv.amount) AS billed, SUM(ts.weekly_total) AS hours BY inv.bill_to, ts.consultant_name`
  }
];

export const SOURCE_EXAMPLES: Record<string, string> = {
  local: './test_data/*.xlsx',
  gdrive: 'gdrive://<folder_or_file_id>',
  dropbox: 'dropbox:///finance',
  postgres: 'postgres://user:pass@localhost:5432/db?table=orders',
  http: 'https://example.com/report.csv'
};
