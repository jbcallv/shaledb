use shale_lang::{parse_query, plan_query, AggFunc, SinkKind, SinkMode, SortDir};
use shale_types::{DataType, ExecutionMode};

#[test]
fn parses_and_plans_full_shaleql_query() {
    let q = r#"
        FROM source("./invoices/*.xlsx") AS inv
        MODE STRICT
        WHERE inv.amount_due > 500 AND SEMANTIC("mentions delayed freight")
        EXTRACT {
            vendor: STRING,
            amount_due: CURRENCY,
            due_date: DATE?
        }
        AGGREGATE SUM(inv.amount_due) AS total_due BY inv.vendor
        HAVING total_due > 1000
        ORDER BY total_due DESC
        LIMIT 10
        WITH PROVENANCE;
    "#;

    let ast = parse_query(q).expect("valid query");
    assert_eq!(ast.mode, ExecutionMode::Strict);
    assert_eq!(ast.extract.columns.len(), 3);
    assert_eq!(ast.extract.columns[1].dtype, DataType::Currency);
    assert!(ast.extract.columns[2].nullable);
    assert_eq!(ast.aggregates[0].func, AggFunc::Sum);
    assert_eq!(ast.order_by[0].dir, SortDir::Desc);
    assert_eq!(ast.limit, Some(10));
    assert!(ast.with_provenance);

    let plan = plan_query(&ast);
    assert_eq!(plan.semantic_predicates, vec!["mentions delayed freight"]);
    assert_eq!(plan.sql_where.as_deref(), Some("inv.amount_due > 500"));
    assert!(plan.sql_query.contains("SUM(inv.amount_due) AS total_due"));
    assert!(plan.sql_query.contains("GROUP BY inv.vendor"));
    assert!(plan.sql_query.contains("LIMIT 10"));
}

#[test]
fn parses_multi_source_join() {
    let q = r#"
        FROM source("./a.xlsx") AS a
        JOIN source("./b.csv") AS b ON a.vendor = b.name
        EXTRACT { vendor: STRING, total: CURRENCY }
    "#;
    let ast = parse_query(q).expect("join query");
    let plan = plan_query(&ast);
    assert_eq!(plan.joins.len(), 1);
    assert_eq!(plan.joins[0].1, "b");
    assert!(plan.sql_query.contains("JOIN b ON a.vendor = b.name"));
}

#[test]
fn rejects_empty_extract_and_trailing_garbage() {
    assert!(parse_query("FROM source('a.csv') EXTRACT {}").is_err());
    assert!(parse_query("FROM source('a.csv') EXTRACT { a: INT } BOGUS").is_err());
}

#[test]
fn parses_and_plans_multi_cte_join() {
    let q = r#"
        WITH
          inv AS (FROM source("./inv*.xlsx") EXTRACT { bill_to: STRING, amount: CURRENCY }),
          ts  AS (FROM source("./ts*.xlsx")  EXTRACT { consultant_name: STRING, weekly_total: FLOAT })
        FROM inv
        JOIN ts ON FUZZY_MATCH(inv.bill_to, ts.consultant_name, 0.8)
        EXTRACT { bill_to: STRING, consultant_name: STRING, amount: CURRENCY, weekly_total: FLOAT }
    "#;
    let ast = parse_query(q).expect("cte query");
    assert_eq!(ast.ctes.len(), 2);
    let plan = plan_query(&ast);
    assert_eq!(plan.ctes.len(), 2);
    assert!(plan.sql_query.contains("inv.bill_to, ts.consultant_name"));
    assert!(plan.sql_query.contains("JOIN ts ON FUZZY_MATCH"));
}

#[test]
fn parses_and_plans_into_postgres_and_parquet_with_values() {
    let pg = r#"
        FROM source("./invoices/*.xlsx")
        EXTRACT { bill_to: STRING, details: STRING, amount: CURRENCY }
        WITH PROVENANCE
        INTO postgres("postgres://localhost:5432/app", table = "invoices", mode = "sync")
        VALUES (bill_to, amount, _provenance);
    "#;
    let ast = parse_query(pg).expect("pg sink query");
    let sink = ast.into_sink.as_ref().expect("into_sink");
    assert_eq!(sink.kind, SinkKind::Postgres);
    assert_eq!(sink.target, "postgres://localhost:5432/app");
    assert_eq!(sink.table.as_deref(), Some("invoices"));
    assert_eq!(sink.mode, SinkMode::Sync);
    assert_eq!(sink.values, vec!["bill_to", "amount", "_provenance"]);

    let plan = plan_query(&ast);
    assert_eq!(plan.into_sink.as_ref(), Some(sink));

    let pq = r#"
        FROM source("./receipts/*.jpg")
        EXTRACT { vendor: STRING, total: CURRENCY }
        HAVING total > 10
        INTO parquet("./out/receipts.parquet", mode = "append")
    "#;
    let ast2 = parse_query(pq).expect("parquet sink query");
    let sink2 = ast2.into_sink.expect("into_sink");
    assert_eq!(sink2.kind, SinkKind::Parquet);
    assert_eq!(sink2.mode, SinkMode::Append);
    assert!(sink2.values.is_empty());

    assert!(parse_query(r#"FROM source("a.csv") EXTRACT { a: INT } INTO postgres("postgres://h/db")"#).is_err());
    assert!(parse_query(r#"FROM source("a.csv") EXTRACT { a: INT } INTO csv("o.csv") VALUES ()"#).is_err());
    assert!(parse_query(r#"FROM source("a.csv") EXTRACT { a: INT } INTO parquet("o.parquet", mode = "bad")"#).is_err());
}

#[test]
fn parses_auto_extract_quarantine_and_from_hints() {
    let q1 = r#"FROM source("./folder") MODE QUARANTINE EXTRACT * LIMIT 5"#;
    let ast1 = parse_query(q1).expect("extract star");
    assert!(ast1.auto_extract);
    assert_eq!(ast1.mode, ExecutionMode::Quarantine);
    let plan1 = plan_query(&ast1);
    assert!(plan1.auto_extract);
    assert!(plan1.sql_query.contains("SELECT src.* FROM src"));

    let q2 = r#"FROM source("a.xlsx") EXTRACT { customer: STRING FROM "BILL TO", amount: CURRENCY? }"#;
    let ast2 = parse_query(q2).expect("from hint");
    assert_eq!(ast2.extract.columns[0].source_hint.as_deref(), Some("BILL TO"));
    assert_eq!(ast2.extract.columns[1].source_hint, None);

    let q3 = r#"FROM source("a.xlsx") MODE EXPLORE EXTRACT *"#;
    assert_eq!(parse_query(q3).expect("explore mode").mode, ExecutionMode::Semantic);

    let q4 = r#"FROM source("a.csv") WHERE "status" <> 'void' EXTRACT { status: STRING, amount: CURRENCY }"#;
    let plan4 = plan_query(&parse_query(q4).expect("quoted col"));
    assert_eq!(plan4.sql_where.as_deref(), Some("\"status\" <> 'void'"));
}
