use crate::discover::SourceFile;
use crate::sheet::{RawCell, RawSheet};
use bytes::Bytes;
use futures_util::{pin_mut, SinkExt};
use rustls::{ClientConfig, RootCertStore};
use shale_types::{Result, ShaleError};
use std::sync::Arc;
use std::time::Duration;
use tokio_postgres::{config::ChannelBinding, types::Type, Client, Config, NoTls, Row};
use tokio_postgres_rustls::MakeRustlsConnect;

const PG_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PG_QUERY_TIMEOUT: Duration = Duration::from_secs(30);

pub async fn connect_postgres(dsn: &str) -> Result<Client> {
    let mut pg_cfg: Config = dsn
        .parse()
        .map_err(|e| ShaleError::Connector(format!("postgres dsn parse: {e}")))?;
    pg_cfg.connect_timeout(PG_CONNECT_TIMEOUT);
    if pg_cfg.get_channel_binding() == ChannelBinding::Require {
        pg_cfg.channel_binding(ChannelBinding::Prefer);
    }

    if !should_use_tls(dsn) {
        let (client, connection) = tokio::time::timeout(PG_CONNECT_TIMEOUT, pg_cfg.connect(NoTls))
            .await
            .map_err(|_| ShaleError::Connector("postgres connect timed out".into()))?
            .map_err(|e| ShaleError::Connector(format!("postgres connect: {e:?}")))?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        return Ok(client);
    }

    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| ShaleError::Connector(format!("postgres tls config: {e}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = MakeRustlsConnect::new(cfg);

    let (client, connection) = tokio::time::timeout(PG_CONNECT_TIMEOUT, pg_cfg.connect(connector))
        .await
        .map_err(|_| ShaleError::Connector("postgres tls connect timed out".into()))?
        .map_err(|e| ShaleError::Connector(format!("postgres tls connect: {e:?}")))?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

fn should_use_tls(dsn: &str) -> bool {
    let lower = dsn.to_ascii_lowercase();
    if lower.contains("sslmode=disable") {
        return false;
    }
    if lower.contains("sslmode=require")
        || lower.contains("sslmode=verify-ca")
        || lower.contains("sslmode=verify-full")
    {
        return true;
    }
    let after_scheme = lower.split_once("://").map(|(_, rest)| rest).unwrap_or(&lower);
    let host_port = after_scheme.rsplit_once('@').map(|(_, h)| h).unwrap_or(after_scheme);
    let host = host_port.split([':', '/', '?']).next().unwrap_or("");
    !matches!(host, "localhost" | "127.0.0.1" | "::1" | "")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PgColType {
    Text,
    BigInt,
    Double,
    Boolean,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgColumn {
    pub name: String,
    pub kind: PgColType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PgWriteMode {
    Replace,
    Append,
}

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
    let client = connect_postgres(&spec.conn_str).await?;

    let pg_rows = tokio::time::timeout(PG_QUERY_TIMEOUT, client.query(&spec.sql, &[]))
        .await
        .map_err(|_| ShaleError::Connector("postgres query timed out".into()))?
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

pub fn quote_pg_ident(ident: &str) -> Result<String> {
    if ident.is_empty() {
        return Err(ShaleError::Connector("empty Postgres identifier".into()));
    }
    let mut parts = Vec::new();
    for seg in ident.split('.') {
        let valid = !seg.is_empty()
            && (seg.as_bytes()[0].is_ascii_alphabetic() || seg.starts_with('_'))
            && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !valid {
            return Err(ShaleError::Connector(format!("invalid Postgres identifier '{ident}'")));
        }
        parts.push(format!("\"{seg}\""));
    }
    Ok(parts.join("."))
}

pub fn build_create_table_sql(table: &str, columns: &[PgColumn]) -> Result<String> {
    if columns.is_empty() {
        return Err(ShaleError::Connector("cannot create Postgres table with zero columns".into()));
    }
    let tbl = quote_pg_ident(table)?;
    let mut defs = Vec::with_capacity(columns.len());
    for col in columns {
        let cname = quote_pg_ident(&col.name)?;
        let sql_ty = match col.kind {
            PgColType::Text => "TEXT",
            PgColType::BigInt => "BIGINT",
            PgColType::Double => "DOUBLE PRECISION",
            PgColType::Boolean => "BOOLEAN",
        };
        defs.push(format!("{cname} {sql_ty}"));
    }
    Ok(format!("CREATE TABLE IF NOT EXISTS {tbl} ({})", defs.join(", ")))
}

pub fn build_copy_in_sql(table: &str, columns: &[PgColumn]) -> Result<String> {
    let tbl = quote_pg_ident(table)?;
    let cols: Vec<String> = columns
        .iter()
        .map(|c| quote_pg_ident(&c.name))
        .collect::<Result<_>>()?;
    Ok(format!("COPY {tbl} ({}) FROM STDIN (FORMAT csv)", cols.join(", ")))
}

pub async fn write_postgres_csv(
    conn_str: &str,
    table: &str,
    columns: &[PgColumn],
    csv_chunks: Vec<Bytes>,
    mode: PgWriteMode,
) -> Result<usize> {
    let tbl_sql = quote_pg_ident(table)?;
    let create_sql = build_create_table_sql(table, columns)?;
    let copy_sql = build_copy_in_sql(table, columns)?;

    let client = connect_postgres(conn_str).await?;

    tokio::time::timeout(PG_QUERY_TIMEOUT, async {
        let mut prep = format!("BEGIN; {create_sql};");
        if mode == PgWriteMode::Replace {
            prep.push_str(&format!(" TRUNCATE TABLE {tbl_sql};"));
        }
        client
            .batch_execute(&prep)
            .await
            .map_err(|e| ShaleError::Connector(format!("postgres prepare: {e}")))?;

        let sink = client
            .copy_in(&copy_sql)
            .await
            .map_err(|e| ShaleError::Connector(format!("postgres copy_in: {e}")))?;
        pin_mut!(sink);
        for chunk in csv_chunks {
            if !chunk.is_empty() {
                sink.send(chunk)
                    .await
                    .map_err(|e| ShaleError::Connector(format!("postgres copy stream: {e}")))?;
            }
        }
        let rows = sink
            .finish()
            .await
            .map_err(|e| ShaleError::Connector(format!("postgres copy finish: {e}")))?;

        client
            .batch_execute("COMMIT")
            .await
            .map_err(|e| ShaleError::Connector(format!("postgres commit: {e}")))?;

        Ok::<usize, ShaleError>(rows as usize)
    })
    .await
    .map_err(|_| ShaleError::Connector("postgres write timed out".into()))?
}

#[cfg(test)]
mod tests {
    use super::should_use_tls;

    #[test]
    fn postgres_tls_detection() {
        assert!(should_use_tls("postgresql://postgres.ref:pw@aws-0-us-east-1.pooler.supabase.com:5432/postgres"));
        assert!(should_use_tls("postgres://u:p@localhost:5432/db?sslmode=require"));
        assert!(!should_use_tls("postgres://u:p@localhost:5432/db"));
        assert!(!should_use_tls("postgres://u:p@db.internal:5432/db?sslmode=disable"));
    }
}
