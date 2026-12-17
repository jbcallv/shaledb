use crate::config::CloudConfig;
use crate::crypto::Crypto;
use crate::models::{Destination, Me, QuarantineItem, Source};
use crate::oauth::fresh_cloud_auth;
use crate::store::CloudStore;
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value as JsonVal};
use shale_connectors::{is_remote_uri, CloudAuth};
use shale_lang::{parse_query, QueryAst, SinkKind, SourceTarget};
use shale_types::{Result, ShaleError};
use std::collections::BTreeSet;
use std::fs;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration as StdDuration;

fn engine_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(StdDuration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .into()
    })
}

pub fn has_parent_traversal(uri: &str) -> bool {
    uri.split(['/', '\\', '?'])
        .any(|seg| matches!(seg.to_ascii_lowercase().as_str(), ".." | "%2e%2e" | ".%2e" | "%2e."))
}

pub fn validate_public_pg_target(dsn: &str, local_mode: bool) -> Result<()> {
    if local_mode {
        return Ok(());
    }
    if dsn.chars().any(|c| c.is_control() || c == '\\') {
        return Err(ShaleError::Engine("Invalid characters in Postgres connection string".into()));
    }
    if has_kv_param(dsn, "hostaddr") {
        return Err(ShaleError::Engine(
            "Postgres hostaddr parameter is disabled in hosted mode".into(),
        ));
    }
    let hosts = extract_pg_hosts(dsn)?;
    if hosts.is_empty() {
        return Err(ShaleError::Engine("Postgres destination URI missing host".into()));
    }
    for host in hosts {
        let lower = host.trim().trim_matches(['[', ']']).to_ascii_lowercase();
        let host_nodot = lower.trim_end_matches('.');
        if host_nodot.is_empty()
            || host_nodot.contains(',')
            || host_nodot == "localhost"
            || host_nodot.ends_with(".local")
            || host_nodot.ends_with(".internal")
            || host_nodot.ends_with(".localhost")
            || host_nodot.ends_with(".arpa")
        {
            return Err(ShaleError::Engine(format!(
                "Private or loopback Postgres host is not allowed in hosted mode: '{host}'"
            )));
        }
        if let Ok(ip) = host_nodot.parse::<IpAddr>() {
            if is_non_public_ip(ip) {
                return Err(ShaleError::Engine(format!(
                    "Private or loopback Postgres address is not allowed in hosted mode: '{host}'"
                )));
            }
        } else {
            let addrs: Vec<_> = (host_nodot, 5432)
                .to_socket_addrs()
                .map_err(|_| ShaleError::Engine(format!("Could not resolve Postgres host '{host}'")))?
                .collect();
            if addrs.is_empty() {
                return Err(ShaleError::Engine(format!("Postgres host '{host}' resolved to no addresses")));
            }
            if addrs.iter().any(|sa| is_non_public_ip(sa.ip())) {
                return Err(ShaleError::Engine(format!(
                    "Postgres host '{host}' resolves to a private or loopback address"
                )));
            }
        }
    }
    Ok(())
}

fn has_kv_param(dsn: &str, key: &str) -> bool {
    let lower = dsn.to_ascii_lowercase();
    if let Some((_, query)) = lower.split_once('?') {
        for pair in query.split('&') {
            if let Some((k, _)) = pair.split_once('=')
                && k.trim() == key
            {
                return true;
            }
        }
    }
    for tok in lower.split_whitespace() {
        if let Some((k, _)) = tok.split_once('=')
            && k.trim() == key
        {
            return true;
        }
    }
    false
}

fn extract_pg_hosts(dsn: &str) -> Result<Vec<String>> {
    if let Some((_, rest)) = dsn.split_once("://") {
        let authority = rest.split(['/', '?']).next().unwrap_or("");
        if authority.matches('@').count() > 1 {
            return Err(ShaleError::Engine("Ambiguous '@' in Postgres URI authority".into()));
        }
        let u = url::Url::parse(dsn).map_err(|e| ShaleError::Engine(format!("Invalid Postgres URI: {e}")))?;
        let mut hosts = Vec::new();
        if let Some(h) = u.host_str() {
            for s in h.split(',') {
                let hpart = if s.starts_with('[') { s } else { s.split(':').next().unwrap_or("") };
                let t = hpart.trim();
                if !t.is_empty() {
                    hosts.push(t.to_string());
                }
            }
        }
        for (k, v) in u.query_pairs() {
            if k.eq_ignore_ascii_case("host") {
                for s in v.split(',') {
                    let t = s.trim();
                    if !t.is_empty() {
                        hosts.push(t.to_string());
                    }
                }
            }
        }
        return Ok(hosts);
    }
    let mut hosts = Vec::new();
    for part in dsn.split_whitespace() {
        if let Some((k, val)) = part.split_once('=')
            && k.eq_ignore_ascii_case("host")
        {
            let clean = val.trim_matches(['\'', '"']);
            for s in clean.split(',') {
                let t = s.trim();
                if !t.is_empty() {
                    hosts.push(t.to_string());
                }
            }
        }
    }
    Ok(hosts)
}

fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, _, _] = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (a == 100 && (64..=127).contains(&b)) // CGNAT 100.64.0.0/10
                || a == 0
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_non_public_ip(IpAddr::V4(v4));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00 // ULA fc00::/7
                || (seg0 & 0xffc0) == 0xfe80 // Link-local fe80::/10
        }
    }
}

pub fn validate_query_sources(query: &str, sources: &[Source], local_mode: bool) -> Result<(Vec<&'static str>, bool)> {
    let ast = parse_query(query)?;
    if let Some(sink) = &ast.into_sink
        && sink.kind == SinkKind::Postgres
    {
        validate_public_pg_target(&sink.target, local_mode)?;
    }

    let mut uris = Vec::new();
    collect_uris(&ast, &mut uris);
    let providers = validate_uris_list(&uris, sources, local_mode)?;
    Ok((providers, ast.into_sink.is_some()))
}

fn validate_uris_list(uris: &[String], sources: &[Source], local_mode: bool) -> Result<Vec<&'static str>> {
    let mut providers = BTreeSet::new();
    for uri in uris {
        if (!local_mode || is_remote_uri(uri)) && has_parent_traversal(uri) {
            return Err(ShaleError::Engine(format!(
                "Source URI cannot contain '..' path segments: '{uri}'"
            )));
        }
        let lower = uri.to_ascii_lowercase();
        if lower.starts_with("postgres://") || lower.starts_with("postgresql://") {
            return Err(ShaleError::Engine(
                "postgres:// cannot be queried as a source directly; use it in INTO postgres(...)".into(),
            ));
        }
        if is_remote_uri(uri) {
            if let Some(p) = provider_for_uri(uri) {
                if !uri_matches_sources(uri, sources) {
                    return Err(ShaleError::Engine(format!(
                        "Source '{uri}' is not in this workspace's connected sources"
                    )));
                }
                providers.insert(p);
            } else if !local_mode {
                return Err(ShaleError::Engine(format!("Unsupported URI scheme in '{uri}'")));
            }
        } else if !local_mode {
            return Err(ShaleError::Engine(format!(
                "Local paths are disabled in hosted mode: '{uri}'"
            )));
        }
    }
    Ok(providers.into_iter().collect())
}

fn collect_uris(ast: &QueryAst, out: &mut Vec<String>) {
    for cte in &ast.ctes {
        collect_uris(&cte.query, out);
    }
    if let SourceTarget::Uri(u) = &ast.source.target {
        out.push(u.clone());
    }
    for j in &ast.joins {
        if let SourceTarget::Uri(u) = &j.source.target {
            out.push(u.clone());
        }
    }
}

pub fn provider_for_uri(uri: &str) -> Option<&'static str> {
    if uri.starts_with("gdrive://") {
        Some("gdrive")
    } else if uri.starts_with("dropbox://") {
        Some("dropbox")
    } else if uri.starts_with("gs://") {
        Some("gcs")
    } else if uri.starts_with("s3://") {
        Some("s3")
    } else {
        None
    }
}

fn uri_matches_sources(uri: &str, sources: &[Source]) -> bool {
    let req = clean_uri(uri);
    sources.iter().any(|s| {
        let root = clean_uri(&s.uri);
        if req == root {
            return true;
        }
        if !s.include_subfolders {
            return false;
        }
        if req.starts_with("gdrive://") {
            false
        } else {
            req.starts_with(&format!("{root}/"))
        }
    })
}

fn clean_uri(u: &str) -> String {
    let mut s = u.trim().to_string();
    for suffix in ["/**", "/*"] {
        if s.ends_with(suffix) {
            s.truncate(s.len() - suffix.len());
        }
    }
    s.trim_end_matches('/').to_string()
}

pub async fn execute_user_query(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    me: &Me,
    query: &str,
) -> Result<JsonVal> {
    let sources = store.list_sources(&me.workspace.id).await?;
    let (providers, has_sink) = validate_query_sources(query, &sources, cfg.local_mode)?;
    let auth = fresh_cloud_auth(
        cfg,
        store,
        crypto,
        &me.workspace.id,
        &me.workspace.s3_external_id,
        &providers,
    )
    .await?;

    let val = post_engine_query(cfg, &me.workspace.id, query, &auth).await?;

    if !has_sink {
        let row_count = val.get("rows").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
        if row_count > 10_000 {
            return Err(ShaleError::Engine(format!(
                "Query returned {row_count} rows, exceeding the 10,000-row browser limit — add LIMIT or INTO postgres(...)"
            )));
        }
    }

    let _ = store.record_usage(&me.workspace.id, "query", 1).await;
    let scanned = val
        .get("stats")
        .and_then(|s| s.get("files_scanned"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if scanned > 0 {
        let _ = store.record_usage(&me.workspace.id, "file_processed", scanned).await;
    }

    record_quarantined_from_result(store, crypto, &me.workspace.id, &sources, &val).await;
    Ok(val)
}

pub async fn execute_workspace_tool(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    me: &Me,
    endpoint: &str,
    uri: &str,
    schema: Option<&str>,
) -> Result<JsonVal> {
    let sources = store.list_sources(&me.workspace.id).await?;
    let uris = vec![uri.to_string()];
    let providers = validate_uris_list(&uris, &sources, cfg.local_mode)?;
    let auth = fresh_cloud_auth(
        cfg,
        store,
        crypto,
        &me.workspace.id,
        &me.workspace.s3_external_id,
        &providers,
    )
    .await?;

    let mut payload = json!({
        "pattern": uri,
        "workspace": &me.workspace.id,
        "gdrive_token": auth.gdrive_token,
        "dropbox_token": auth.dropbox_token,
        "gcs_token": auth.gcs_token,
        "s3_auth": auth.s3_auth,
    });
    if let Some(s) = schema {
        payload["schema"] = json!(s);
    }
    post_engine_json(cfg, endpoint, payload).await
}

async fn post_engine_query(
    cfg: &CloudConfig,
    ws_id: &str,
    query: &str,
    auth: &CloudAuth,
) -> Result<JsonVal> {
    let payload = json!({
        "query": query,
        "workspace": ws_id,
        "gdrive_token": auth.gdrive_token,
        "dropbox_token": auth.dropbox_token,
        "gcs_token": auth.gcs_token,
        "s3_auth": auth.s3_auth,
    });
    post_engine_json(cfg, "/query", payload).await
}

async fn post_engine_json(cfg: &CloudConfig, endpoint: &str, payload: JsonVal) -> Result<JsonVal> {
    let url = format!("{}{endpoint}", cfg.engine_url.trim_end_matches('/'));
    let token = cfg.engine_token.clone();
    let fut = tokio::task::spawn_blocking(move || -> Result<(u16, JsonVal)> {
        let mut req = engine_http_agent().post(&url);
        if let Some(tok) = token.as_deref() {
            req = req.header("Authorization", &format!("Bearer {tok}"));
        }
        let resp = req
            .send_json(&payload)
            .map_err(|e| ShaleError::Engine(format!("Engine connection failed: {e}")))?;
        let status = resp.status().as_u16();
        let mut r = resp;
        let val: JsonVal = r
            .body_mut()
            .read_json()
            .unwrap_or_else(|e| json!({"error": e.to_string()}));
        Ok((status, val))
    });

    let (status, val) = tokio::time::timeout(StdDuration::from_secs(60), fut)
        .await
        .map_err(|_| ShaleError::Engine("Engine request timed out after 60s".into()))?
        .map_err(|e| ShaleError::Engine(e.to_string()))??;

    if status >= 400 {
        let msg = val
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Engine request failed");
        return Err(ShaleError::Engine(msg.into()));
    }
    Ok(val)
}

pub async fn sync_workspace_source(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    external_id: &str,
    src: &Source,
) -> Result<()> {
    let mut providers = Vec::new();
    if let Some(p) = provider_for_uri(&src.uri) {
        providers.push(p);
    }
    let auth = match fresh_cloud_auth(cfg, store, crypto, ws_id, external_id, &providers).await {
        Ok(a) => a,
        Err(e) => {
            let now = Utc::now().to_rfc3339();
            let _ = store.update_source_sync(ws_id, &src.id, src.file_count, src.quarantined_count, &now, "error").await;
            return Err(e);
        }
    };

    let escaped_uri = src.uri.replace('\\', "\\\\").replace('"', "\\\"");
    let query = format!("FROM source(\"{escaped_uri}\") MODE QUARANTINE EXTRACT * LIMIT 1");
    let now = Utc::now().to_rfc3339();
    match post_engine_query(cfg, ws_id, &query, &auth).await {
        Ok(val) => {
            let _ = store.resolve_quarantine_for_source(ws_id, &src.id).await;
            let quar = val.get("quarantined").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            for q in &quar {
                let uri = q.get("source_uri").and_then(|v| v.as_str()).unwrap_or(&src.uri);
                let reason = q.get("reason").and_then(|v| v.as_str()).unwrap_or("Validation error");
                let file = Path::new(uri)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(uri)
                    .to_string();
                let item = QuarantineItem {
                    id: crypto.random_id("quar")?,
                    source_id: src.id.clone(),
                    file,
                    source_uri: uri.into(),
                    reason: reason.into(),
                    seen_at: now.clone(),
                };
                let _ = store.add_quarantine(ws_id, &item).await;
            }
            let files_scanned = val
                .get("stats")
                .and_then(|s| s.get("files_scanned"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let quar_count = quar.len() as i64;
            let status = if quar_count > 0 { "warning" } else { "ok" };
            store
                .update_source_sync(ws_id, &src.id, files_scanned, quar_count, &now, status)
                .await?;
            if files_scanned > 0 {
                let _ = store.record_usage(ws_id, "file_processed", files_scanned).await;
            }
            Ok(())
        }
        Err(e) => {
            let _ = store
                .update_source_sync(ws_id, &src.id, src.file_count, src.quarantined_count, &now, "error")
                .await;
            Err(e)
        }
    }
}

pub async fn rerun_quarantine_item(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    me: &Me,
    item: &QuarantineItem,
) -> Result<std::result::Result<(), String>> {
    let sources = store.list_sources(&me.workspace.id).await?;
    let mut providers = Vec::new();
    if let Some(p) = provider_for_uri(&item.source_uri) {
        providers.push(p);
    } else if let Some(src) = sources.iter().find(|s| s.id == item.source_id)
        && let Some(p) = provider_for_uri(&src.uri)
    {
        providers.push(p);
    }
    let auth = fresh_cloud_auth(
        cfg,
        store,
        crypto,
        &me.workspace.id,
        &me.workspace.s3_external_id,
        &providers,
    )
    .await?;

    let escaped = item.source_uri.replace('\\', "\\\\").replace('"', "\\\"");
    let query = format!("FROM source(\"{escaped}\") MODE STRICT EXTRACT * LIMIT 1");
    match post_engine_query(cfg, &me.workspace.id, &query, &auth).await {
        Ok(val) => {
            let quar = val.get("quarantined").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if let Some(first) = quar.first() {
                let reason = first.get("reason").and_then(|v| v.as_str()).unwrap_or("Check failed");
                Ok(Err(reason.into()))
            } else {
                store.resolve_quarantine(&me.workspace.id, &item.id).await?;
                Ok(Ok(()))
            }
        }
        Err(e) => Ok(Err(e.to_string())),
    }
}

pub async fn test_postgres_connection(dsn: &str, local_mode: bool) -> Result<()> {
    validate_public_pg_target(dsn, local_mode)?;
    let fut = async {
        let client = shale_connectors::connect_postgres(dsn)
            .await
            .map_err(|e| ShaleError::Engine(format!("Postgres connection failed: {e}")))?;
        client
            .simple_query("SELECT 1")
            .await
            .map_err(|e| ShaleError::Engine(format!("Postgres connection failed: {e}")))?;
        Ok::<(), ShaleError>(())
    };
    tokio::time::timeout(StdDuration::from_secs(15), fut)
        .await
        .map_err(|_| ShaleError::Engine("Postgres connection timed out after 15s".into()))??;
    Ok(())
}

pub async fn run_destination(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    external_id: &str,
    dest: &Destination,
) -> Result<Destination> {
    let sq = store
        .get_saved_query(ws_id, &dest.saved_query_id)
        .await?
        .ok_or_else(|| ShaleError::Engine("Saved query for destination no longer exists".into()))?;
    let sources = store.list_sources(ws_id).await?;
    let (providers, _) = validate_query_sources(&sq.query, &sources, cfg.local_mode)?;
    let auth = fresh_cloud_auth(cfg, store, crypto, ws_id, external_id, &providers).await?;

    let conn_str = crypto.decrypt(&dest.connection_string_enc)?;
    validate_public_pg_target(&conn_str, cfg.local_mode)?;
    let base_q = sq.query.trim().trim_end_matches(';').trim();
    let esc_conn = conn_str.replace('\\', "\\\\").replace('"', "\\\"");
    let esc_tbl = dest.table_name.replace('\\', "\\\\").replace('"', "\\\"");
    let full_q = format!(
        "{base_q} INTO postgres(\"{esc_conn}\", table = \"{esc_tbl}\", mode = \"{}\")",
        dest.mode
    );

    let now = Utc::now().to_rfc3339();
    match post_engine_query(cfg, ws_id, &full_q, &auth).await {
        Ok(val) => {
            record_quarantined_from_result(store, crypto, ws_id, &sources, &val).await;
            let stats = val.get("stats").cloned().unwrap_or(JsonVal::Null);
            let written = stats.get("rows_written").and_then(|v| v.as_i64()).unwrap_or(0);
            let skipped = stats.get("sink_skipped").and_then(|v| v.as_bool()).unwrap_or(false);
            let quar = stats.get("quarantined_count").and_then(|v| v.as_i64()).unwrap_or(0);
            let summary = if skipped {
                format!("{written} rows, unchanged")
            } else if quar > 0 {
                format!("{written} rows, {quar} quarantined")
            } else {
                format!("{written} rows written")
            };
            let status = if quar > 0 { "warning" } else { "ok" };
            store.update_destination_run(ws_id, &dest.id, &now, &summary, status).await?;
            let mut out = dest.clone();
            out.last_run_at = Some(now);
            out.last_result = Some(summary);
            out.status = status.into();
            Ok(out)
        }
        Err(e) => {
            let summary = e.to_string();
            store.update_destination_run(ws_id, &dest.id, &now, &summary, "error").await?;
            Err(e)
        }
    }
}

pub fn delete_source_cache(cache_dir: &Path, ws_id: &str, uri: &str) {
    let hash_bytes = blake3::hash(uri.as_bytes()).to_hex();
    let short = &hash_bytes[..16];
    let dir = cache_dir.join("workspaces").join(ws_id).join("remote").join(short);
    if dir.exists() {
        let _ = fs::remove_dir_all(dir);
    }
}

async fn record_quarantined_from_result(
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    sources: &[Source],
    val: &JsonVal,
) {
    let Some(quar) = val.get("quarantined").and_then(|v| v.as_array()) else { return };
    let now = Utc::now().to_rfc3339();
    for q in quar {
        let uri = q.get("source_uri").and_then(|v| v.as_str()).unwrap_or("");
        let reason = q.get("reason").and_then(|v| v.as_str()).unwrap_or("Validation error");
        let src_id = sources
            .iter()
            .find(|s| uri.starts_with(&clean_uri(&s.uri)))
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let file = Path::new(uri)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(uri)
            .to_string();
        if let Ok(id) = crypto.random_id("quar") {
            let item = QuarantineItem { id, source_id: src_id, file, source_uri: uri.into(), reason: reason.into(), seen_at: now.clone() };
            let _ = store.add_quarantine(ws_id, &item).await;
        }
    }
}

pub async fn run_workspace_sync_all(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    external_id: &str,
) {
    if let Ok(sources) = store.list_sources(ws_id).await {
        for s in sources {
            let _ = sync_workspace_source(cfg, store, crypto, ws_id, external_id, &s).await;
        }
    }
    if let Ok(dests) = store.list_destinations(ws_id).await {
        for d in dests {
            let _ = run_destination(cfg, store, crypto, ws_id, external_id, &d).await;
        }
    }
}

pub fn spawn_scheduler(
    cfg: Arc<CloudConfig>,
    store: Arc<CloudStore>,
    crypto: Arc<Crypto>,
) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(StdDuration::from_secs(60));
        loop {
            interval.tick().await;
            let Ok(workspaces) = store.list_all_workspace_ids().await else { continue };
            for (ws_id, ext) in workspaces {
                if let Ok(sources) = store.list_sources(&ws_id).await {
                    for src in sources {
                        if schedule_due(&src.schedule, src.last_sync_at.as_deref()) {
                            let _ = sync_workspace_source(&cfg, &store, &crypto, &ws_id, &ext, &src).await;
                        }
                    }
                }
                if let Ok(dests) = store.list_destinations(&ws_id).await {
                    for dest in dests {
                        if schedule_due(&dest.schedule, dest.last_run_at.as_deref()) {
                            let _ = run_destination(&cfg, &store, &crypto, &ws_id, &ext, &dest).await;
                        }
                    }
                }
            }
        }
    });
}

fn schedule_due(schedule: &str, last_at: Option<&str>) -> bool {
    let wait = match schedule {
        "hourly" => Duration::hours(1),
        "daily" => Duration::days(1),
        _ => return false,
    };
    let Some(last) = last_at.and_then(|s| DateTime::parse_from_rfc3339(s).ok()) else {
        return true;
    };
    Utc::now().signed_duration_since(last.with_timezone(&Utc)) >= wait
}
