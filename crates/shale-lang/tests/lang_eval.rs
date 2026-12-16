use shale_lang::{parse_query, plan_query, AggFunc, SortDir};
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
