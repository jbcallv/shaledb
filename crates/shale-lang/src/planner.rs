use crate::ast::{AggFunc, QueryAst, SortDir};
use shale_types::{ExecutionMode, Schema};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPlan {
    pub primary_uri: String,
    pub primary_alias: String,
    pub joins: Vec<(String, String, String)>,
    pub mode: ExecutionMode,
    pub extract: Schema,
    pub semantic_predicates: Vec<String>,
    pub sql_where: Option<String>,
    pub sql_query: String,
    pub with_provenance: bool,
}

pub fn plan_query(ast: &QueryAst) -> QueryPlan {
    let primary_alias = ast.source.alias.clone().unwrap_or_else(|| "src".into());
    let joins: Vec<(String, String, String)> = ast
        .joins
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let alias = j.source.alias.clone().unwrap_or_else(|| format!("j{i}"));
            (j.source.uri.clone(), alias, j.on_expr.clone())
        })
        .collect();

    let (semantic_predicates, sql_where) = split_where(ast.where_clause.as_deref());
    let sql_query = build_sql(ast, &primary_alias, &joins, sql_where.as_deref());

    QueryPlan {
        primary_uri: ast.source.uri.clone(),
        primary_alias,
        joins,
        mode: ast.mode,
        extract: ast.extract.clone(),
        semantic_predicates,
        sql_where,
        sql_query,
        with_provenance: ast.with_provenance,
    }
}

fn split_where(raw: Option<&str>) -> (Vec<String>, Option<String>) {
    let Some(expr) = raw else { return (Vec::new(), None) };
    let mut semantics = Vec::new();
    let mut sql_parts = Vec::new();

    for clause in expr.split(" AND ") {
        let trimmed = clause.trim();
        if let Some(inner) = extract_semantic_call(trimmed) {
            semantics.push(inner);
        } else if !trimmed.is_empty() {
            sql_parts.push(trimmed.to_string());
        }
    }

    let sql_where = (!sql_parts.is_empty()).then(|| sql_parts.join(" AND "));
    (semantics, sql_where)
}

fn extract_semantic_call(clause: &str) -> Option<String> {
    let upper = clause.to_ascii_uppercase();
    if !upper.starts_with("SEMANTIC") {
        return None;
    }
    let open = clause.find('(')?;
    let close = clause.rfind(')')?;
    let inner = clause[open + 1..close].trim();
    Some(inner.trim_matches('\'').trim_matches('"').to_string())
}

fn build_sql(
    ast: &QueryAst,
    primary_alias: &str,
    joins: &[(String, String, String)],
    sql_where: Option<&str>,
) -> String {
    let select_list = if ast.aggregates.is_empty() {
        let mut cols: Vec<String> = ast
            .extract
            .columns
            .iter()
            .map(|c| format!("{primary_alias}.{}", c.name))
            .collect();
        if ast.with_provenance {
            cols.push(format!("{primary_alias}._provenance"));
        }
        cols.join(", ")
    } else {
        let mut items: Vec<String> = ast.group_by.clone();
        for agg in &ast.aggregates {
            let fn_str = match agg.func {
                AggFunc::Sum => "SUM",
                AggFunc::Count => "COUNT",
                AggFunc::Avg => "AVG",
                AggFunc::Min => "MIN",
                AggFunc::Max => "MAX",
            };
            items.push(format!("{fn_str}({}) AS {}", agg.arg, agg.alias));
        }
        items.join(", ")
    };

    let mut sql = format!("SELECT {select_list} FROM {primary_alias}");
    for (_, alias, on_expr) in joins {
        sql.push_str(&format!(" JOIN {alias} ON {on_expr}"));
    }
    if let Some(w) = sql_where {
        sql.push_str(&format!(" WHERE {w}"));
    }
    if !ast.group_by.is_empty() {
        sql.push_str(&format!(" GROUP BY {}", ast.group_by.join(", ")));
    }
    if let Some(h) = &ast.having {
        sql.push_str(&format!(" HAVING {h}"));
    }
    if !ast.order_by.is_empty() {
        let ord: Vec<String> = ast
            .order_by
            .iter()
            .map(|o| format!("{} {}", o.expr, if o.dir == SortDir::Desc { "DESC" } else { "ASC" }))
            .collect();
        sql.push_str(&format!(" ORDER BY {}", ord.join(", ")));
    }
    if let Some(lim) = ast.limit {
        sql.push_str(&format!(" LIMIT {lim}"));
    }
    sql
}
