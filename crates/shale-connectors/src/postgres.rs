use crate::discover::SourceFile;
use crate::sheet::{RawCell, RawSheet};
use shale_types::{Result, ShaleError};
use tokio_postgres::{types::Type, NoTls, Row};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgQuerySpec {
    pub conn_str: String,
    pub sql: String,
    pub label: String,
}

pub fn parse_pg_uri(uri: &str) -> Result<PgQuerySpec> {
    let (base, query_str) = uri
        .split_once('?')
        .ok_or_else(|| ShaleError::Connector("postgres URI requires ?table=<name> or ?query=<sql>".into()))?;

    let mut table = None;
    let mut query = None;
    for pair in query_str.split('&') {
        if let Some(t) = pair.strip_prefix("table=") {
            table = Some(t.to_string());
        } else if let Some(q) = pair.strip_prefix("query=") {
            query = Some(percent_decode(q));
        }
    }

    match (table, query) {
        (_, Some(sql)) => Ok(PgQuerySpec { conn_str: base.to_string(), sql, label: "pg_query".into() }),
        (Some(tbl), None) => Ok(PgQuerySpec {
            conn_str: base.to_string(),
            sql: format!("SELECT * FROM {tbl}"),
            label: tbl,
        }),
        _ => Err(ShaleError::Connector("postgres URI missing table= or query=".into())),
    }
}

pub async fn read_postgres_async(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let spec = parse_pg_uri(&source.path.to_string_lossy())?;
    let (client, connection) = tokio_postgres::connect(&spec.conn_str, NoTls)
        .await
        .map_err(|e| ShaleError::Connector(format!("postgres connect: {e}")))?;

    tokio::spawn(async move {
        let _ = connection.await;
    });

    let pg_rows = client
        .query(&spec.sql, &[])
        .await
        .map_err(|e| ShaleError::Connector(format!("postgres query: {e}")))?;

    let mut rows = Vec::with_capacity(pg_rows.len() + 1);
    if let Some(first) = pg_rows.first() {
        let headers: Vec<RawCell> = first
            .columns()
            .iter()
            .map(|c| RawCell::Str(c.name().to_string()))
            .collect();
        rows.push(headers);
        for row in &pg_rows {
            rows.push(map_pg_row(row));
        }
    }

    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: spec.label,
        rows,
    }])
}

fn map_pg_row(row: &Row) -> Vec<RawCell> {
    row.columns()
        .iter()
        .enumerate()
        .map(|(i, col)| match *col.type_() {
            Type::INT2 => row.try_get::<_, Option<i16>>(i).ok().flatten().map_or(RawCell::Empty, |v| RawCell::Int(v as i64)),
            Type::INT4 => row.try_get::<_, Option<i32>>(i).ok().flatten().map_or(RawCell::Empty, |v| RawCell::Int(v as i64)),
            Type::INT8 => row.try_get::<_, Option<i64>>(i).ok().flatten().map_or(RawCell::Empty, RawCell::Int),
            Type::FLOAT4 => row.try_get::<_, Option<f32>>(i).ok().flatten().map_or(RawCell::Empty, |v| RawCell::Float(v as f64)),
            Type::FLOAT8 => row.try_get::<_, Option<f64>>(i).ok().flatten().map_or(RawCell::Empty, RawCell::Float),
            Type::BOOL => row.try_get::<_, Option<bool>>(i).ok().flatten().map_or(RawCell::Empty, RawCell::Bool),
            _ => row.try_get::<_, Option<String>>(i).ok().flatten().map_or(RawCell::Empty, RawCell::Str),
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    s.replace("%20", " ").replace('+', " ")
}
