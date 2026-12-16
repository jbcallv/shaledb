use crate::ast::{AggFunc, IntoSink, QueryAst, SortDir, SourceRef, SourceTarget};
use shale_types::{ExecutionMode, Schema};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPlan {
    pub ctes: Vec<(String, QueryPlan)>,
    pub primary_target: SourceTarget,
    pub primary_alias: String,
    pub joins: Vec<(SourceTarget, String, String)>,
    pub mode: ExecutionMode,
    pub extract: Schema,
    pub auto_extract: bool,
    pub semantic_predicates: Vec<String>,
    pub sql_where: Option<String>,
    pub sql_query: String,
    pub with_provenance: bool,
    pub into_sink: Option<IntoSink>,
}

pub fn plan_query(ast: &QueryAst) -> QueryPlan {
    let ctes: Vec<(String, QueryPlan)> = ast
        .ctes
        .iter()
        .map(|c| (c.name.clone(), plan_with_ctes(&c.query, &HashMap::new())))
        .collect();
    let cte_schemas: HashMap<String, Schema> = ctes
        .iter()
        .map(|(n, p)| (n.clone(), p.extract.clone()))
        .collect();
    let mut plan = plan_with_ctes(ast, &cte_schemas);
    plan.ctes = ctes;
    plan
}

fn plan_with_ctes(ast: &QueryAst, cte_schemas: &HashMap<String, Schema>) -> QueryPlan {
    let primary_alias = default_alias(&ast.source, "src");
    let joins: Vec<(SourceTarget, String, String)> = ast
        .joins
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let fallback = format!("j{i}");
            let alias = default_alias(&j.source, &fallback);
            (j.source.clone().target, alias, j.on_expr.clone())
        })
        .collect();

    let (semantic_predicates, sql_where) = split_where(ast.where_clause.as_deref());
    let sql_query = build_sql(ast, &primary_alias, &joins, sql_where.as_deref(), cte_schemas);

    QueryPlan {
        ctes: Vec::new(),
        primary_target: ast.source.target.clone(),
        primary_alias,
        joins,
        mode: ast.mode,
        extract: ast.extract.clone(),
        auto_extract: ast.auto_extract,
        semantic_predicates,
        sql_where,
        sql_query,
        with_provenance: ast.with_provenance,
        into_sink: ast.into_sink.clone(),
    }
}

fn default_alias(src: &SourceRef, fallback: &str) -> String {
    if let Some(a) = &src.alias {
        return a.clone();
    }
    match &src.target {
        SourceTarget::Cte(name) => name.clone(),
        SourceTarget::Uri(_) => fallback.to_string(),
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
    if !clause.to_ascii_uppercase().starts_with("SEMANTIC") {
        return None;
    }
    let open = clause.find('(')?;
    let close = clause.rfind(')')?;
    Some(clause[open + 1..close].trim().trim_matches('\'').trim_matches('"').to_string())
}

fn build_sql(
    ast: &QueryAst,
    primary_alias: &str,
    joins: &[(SourceTarget, String, String)],
    sql_where: Option<&str>,
    cte_schemas: &HashMap<String, Schema>,
) -> String {
    let select_list = if ast.aggregates.is_empty() {
        if ast.extract.columns.is_empty() {
            format!("{primary_alias}.*")
        } else {
            let mut cols: Vec<String> = ast
                .extract
                .columns
                .iter()
                .map(|c| resolve_col_ref(&c.name, &ast.source.target, primary_alias, joins, cte_schemas))
                .collect();
            if ast.with_provenance {
                cols.push(format!("{primary_alias}._provenance"));
            }
            cols.join(", ")
        }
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

fn resolve_col_ref(
    col: &str,
    primary_target: &SourceTarget,
    primary_alias: &str,
    joins: &[(SourceTarget, String, String)],
    cte_schemas: &HashMap<String, Schema>,
) -> String {
    if matches!(primary_target, SourceTarget::Uri(_)) || joins.is_empty() {
        return format!("{primary_alias}.{col}");
    }
    if let SourceTarget::Cte(name) = primary_target
        && cte_schemas.get(name).is_some_and(|s| s.columns.iter().any(|c| c.name == col))
    {
        return format!("{primary_alias}.{col}");
    }
    for (target, alias, _) in joins {
        if let SourceTarget::Cte(name) = target
            && cte_schemas.get(name).is_some_and(|s| s.columns.iter().any(|c| c.name == col))
        {
            return format!("{alias}.{col}");
        }
    }
    col.to_string()
}
