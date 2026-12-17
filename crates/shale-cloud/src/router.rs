use crate::billing::{create_checkout_session, create_portal_session, get_billing, handle_stripe_webhook, sync_plan_from_stripe, BillingCache};
use crate::config::CloudConfig;
use crate::crypto::Crypto;
use crate::models::{Destination, Me, SavedQuery, Source};
use crate::oauth::{
    browse_connection, connect_s3_role, finish_connection_oauth, finish_login_oauth,
    revoke_connection_token, s3_setup_payload, send_magic_link, start_connection_oauth,
    start_login_oauth, verify_supabase_token,
};
use crate::store::CloudStore;
use crate::syncer::{
    delete_source_cache, execute_user_query, execute_workspace_tool, has_parent_traversal,
    provider_for_uri, rerun_quarantine_item, run_destination, run_workspace_sync_all,
    sync_workspace_source, test_postgres_connection,
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value as JsonVal};
use shale_types::{Result, ShaleError};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration as StdDuration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url::Url;

const SESSION_COOKIE: &str = "shale_session";
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

pub struct AppState {
    pub cfg: Arc<CloudConfig>,
    pub store: Arc<CloudStore>,
    pub crypto: Arc<Crypto>,
    pub billing_cache: BillingCache,
    rate: RateLimiter,
}

impl AppState {
    pub fn new(cfg: CloudConfig, store: CloudStore, crypto: Crypto) -> Self {
        Self {
            cfg: Arc::new(cfg),
            store: Arc::new(store),
            crypto: Arc::new(crypto),
            billing_cache: BillingCache::default(),
            rate: RateLimiter::default(),
        }
    }
}

#[derive(Default)]
struct RateLimiter {
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    fn allow(&self, key: &str, max_hits: usize, window: StdDuration) -> bool {
        let now = Instant::now();
        let mut g = self.buckets.lock().unwrap();
        if g.len() > 512 {
            g.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) <= window));
        }
        let q = g.entry(key.to_string()).or_default();
        while let Some(&front) = q.front() {
            if now.duration_since(front) > window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= max_hits {
            return false;
        }
        q.push_back(now);
        true
    }
}

struct HttpReq {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct HttpResp {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl HttpResp {
    fn json(status: u16, val: &JsonVal) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec()),
        }
    }

    fn err(status: u16, msg: &str) -> Self {
        Self::json(status, &json!({ "error": msg }))
    }

    fn no_content() -> Self {
        Self { status: 204, headers: Vec::new(), body: Vec::new() }
    }

    fn redirect(loc: &str) -> Self {
        Self {
            status: 302,
            headers: vec![("Location".into(), loc.into())],
            body: Vec::new(),
        }
    }

    fn html(status: u16, markup: String) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), "text/html; charset=utf-8".into())],
            body: markup.into_bytes(),
        }
    }

    fn with_cookie(mut self, cookie: String) -> Self {
        self.headers.push(("Set-Cookie".into(), cookie));
        self
    }
}

fn host_header_is_local(host: Option<&str>) -> bool {
    let Some(raw) = host.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let name = if raw.starts_with('[') {
        raw.split(']').next().unwrap_or("").trim_start_matches('[')
    } else {
        raw.split(':').next().unwrap_or("")
    };
    matches!(name.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1")
}

pub async fn handle_tcp(mut stream: TcpStream, state: Arc<AppState>) {
    let Ok(Ok(Some(req))) = tokio::time::timeout(StdDuration::from_secs(15), read_http(&mut stream)).await else { return };
    let origin = req.headers.get("origin").cloned();
    if state.cfg.local_mode && !host_header_is_local(req.headers.get("host").map(String::as_str)) {
        let _ = write_http(&mut stream, &state.cfg, origin.as_deref(), HttpResp::err(400, "Invalid Host header")).await;
        return;
    }
    let resp = dispatch(&state, req).await;
    let _ = write_http(&mut stream, &state.cfg, origin.as_deref(), resp).await;
}

pub async fn dispatch_test(
    state: &AppState,
    method: &str,
    target: &str,
    cookie: Option<&str>,
    body: &[u8],
) -> (u16, JsonVal) {
    let (path, query) = split_target(target);
    let mut headers = HashMap::new();
    if let Some(c) = cookie {
        headers.insert("cookie".into(), c.into());
    }
    if !body.is_empty() {
        headers.insert("content-type".into(), "application/json".into());
    }
    let req = HttpReq { method: method.into(), path, query, headers, body: body.to_vec() };
    let resp = dispatch(state, req).await;
    let val = if resp.body.is_empty() {
        JsonVal::Null
    } else {
        serde_json::from_slice(&resp.body).unwrap_or(JsonVal::Null)
    };
    (resp.status, val)
}

async fn dispatch(state: &AppState, req: HttpReq) -> HttpResp {
    if req.method == "OPTIONS" {
        return HttpResp::no_content();
    }
    if req.method == "GET" && req.path == "/health" {
        return HttpResp::json(200, &json!({ "ok": true }));
    }
    if !req.path.starts_with("/api/") {
        return HttpResp::err(404, "Not found");
    }

    // Stripe webhook bypasses CSRF/cookie checks and verifies Stripe-Signature.
    if req.method == "POST" && req.path == "/api/stripe/webhook" {
        let sig = req.headers.get("stripe-signature").map(String::as_str).unwrap_or("");
        return match handle_stripe_webhook(&state.cfg, &state.store, &state.billing_cache, sig, &req.body).await {
            Ok(()) => HttpResp::json(200, &json!({ "received": true })),
            Err(e) => {
                eprintln!("[stripe-webhook] rejected: {e}");
                HttpResp::err(400, &e.to_string())
            }
        };
    }

    if let Err(msg) = check_csrf(state, &req) {
        return HttpResp::err(400, msg);
    }

    let sub = &req.path["/api".len()..];

    // Public auth routes
    match (req.method.as_str(), sub) {
        ("POST", "/auth/magic-link") => return handle_magic_link(state, &req).await,
        ("GET", "/auth/magic-link/verify") => return handle_magic_verify(state, &req).await,
        ("GET", "/auth/google/start") => return handle_login_start(state, "google").await,
        ("GET", "/auth/github/start") => return handle_login_start(state, "github").await,
        ("GET", "/auth/google/callback") => return handle_login_callback(state, &req, "google").await,
        ("GET", "/auth/github/callback") => return handle_login_callback(state, &req, "github").await,
        ("GET", "/auth/supabase/callback") => return handle_supabase_callback(state, &req),
        ("POST", "/auth/supabase/session") => return handle_supabase_session(state, &req).await,
        ("POST", "/auth/logout") => return handle_logout(state, &req).await,
        _ => {}
    }

    if req.method == "GET" && sub.starts_with("/connections/") && sub.ends_with("/callback") {
        let prov = sub.trim_start_matches("/connections/").trim_end_matches("/callback");
        let dash = state.cfg.public_dashboard_url.trim_end_matches('/');
        let expected_ws = match authenticate(state, &req).await {
            Ok(Some(me)) => me.workspace.id,
            Ok(None) => return conn_err_redirect(dash, "Sign in required before completing cloud connection"),
            Err(_) => return conn_err_redirect(dash, "Internal authentication error"),
        };
        return handle_conn_callback(state, &req, prov, Some(&expected_ws)).await;
    }

    let mut me = match authenticate(state, &req).await {
        Ok(Some(m)) => m,
        Ok(None) => return HttpResp::err(401, "Sign in required"),
        Err(e) => {
            eprintln!("[auth] backend error: {e}");
            return HttpResp::err(500, "Internal authentication error");
        }
    };

    if req.method == "GET" && (sub == "/me" || sub == "/billing") {
        sync_plan_from_stripe(&state.cfg, &state.store, &state.billing_cache, &mut me).await;
    }

    if req.method == "GET" && sub == "/me" {
        return HttpResp::json(200, &serde_json::to_value(&me).unwrap_or(JsonVal::Null));
    }

    // Billing endpoints allowed when workspace.plan == "none"
    match (req.method.as_str(), sub) {
        ("GET", "/billing") => {
            return match get_billing(&state.cfg, &state.store, &state.billing_cache, &me).await {
                Ok(b) => HttpResp::json(200, &serde_json::to_value(&b).unwrap_or(JsonVal::Null)),
                Err(e) => HttpResp::err(400, &e.to_string()),
            };
        }
        ("POST", "/billing/checkout") => {
            return match create_checkout_session(&state.cfg, &state.store, &state.billing_cache, &me).await {
                Ok(url) => HttpResp::json(200, &json!({ "url": url })),
                Err(e) => HttpResp::err(400, &e.to_string()),
            };
        }
        ("POST", "/billing/portal") => {
            return match create_portal_session(&state.cfg, &state.store, &me).await {
                Ok(url) => HttpResp::json(200, &json!({ "url": url })),
                Err(e) => HttpResp::err(400, &e.to_string()),
            };
        }
        _ => {}
    }

    // Plan gate for all other endpoints
    if me.workspace.plan == "none" {
        return HttpResp::err(402, "Active Shale Cloud plan required");
    }

    match (req.method.as_str(), sub) {
        ("GET", "/connections") => {
            match state.store.list_connections(&me.workspace.id).await {
                Ok(list) => HttpResp::json(200, &serde_json::to_value(&list).unwrap_or(JsonVal::Null)),
                Err(e) => HttpResp::err(500, &e.to_string()),
            }
        }
        ("GET", "/connections/gdrive/start") => handle_conn_start(state, &me, "gdrive").await,
        ("GET", "/connections/dropbox/start") => handle_conn_start(state, &me, "dropbox").await,
        ("GET", "/connections/gcs/start") => handle_conn_start(state, &me, "gcs").await,
        ("GET", "/connections/s3/setup") => {
            let setup = s3_setup_payload(&state.cfg, &me.workspace.s3_external_id);
            HttpResp::json(200, &serde_json::to_value(&setup).unwrap_or(JsonVal::Null))
        }
        ("POST", "/connections/s3") => handle_conn_s3(state, &me, &req).await,
        ("DELETE", p) if p.starts_with("/connections/") => {
            let id = &p["/connections/".len()..];
            handle_delete_connection(state, &me, id).await
        }
        ("GET", p) if p.starts_with("/connections/") && p.ends_with("/browse") => {
            let id = p.trim_start_matches("/connections/").trim_end_matches("/browse");
            let parent = req.query.get("parent").map(String::as_str);
            match browse_connection(
                &state.cfg,
                &state.store,
                &state.crypto,
                &me.workspace.id,
                &me.workspace.s3_external_id,
                id,
                parent,
            )
            .await
            {
                Ok(items) => HttpResp::json(200, &serde_json::to_value(&items).unwrap_or(JsonVal::Null)),
                Err(e) => HttpResp::err(400, &e.to_string()),
            }
        }
        ("GET", "/sources") => match state.store.list_sources(&me.workspace.id).await {
            Ok(list) => HttpResp::json(200, &serde_json::to_value(&list).unwrap_or(JsonVal::Null)),
            Err(e) => HttpResp::err(500, &e.to_string()),
        },
        ("POST", "/sources") => handle_add_source(state, &me, &req).await,
        ("DELETE", p) if p.starts_with("/sources/") => {
            let id = &p["/sources/".len()..];
            handle_delete_source(state, &me, id).await
        }
        ("POST", "/query") => handle_query(state, &me, &req).await,
        ("POST", "/schemas") => handle_source_tool(state, &me, &req, "/schemas", false).await,
        ("POST", "/inspect") => handle_source_tool(state, &me, &req, "/inspect", false).await,
        ("POST", "/verify") => handle_source_tool(state, &me, &req, "/verify", true).await,
        ("GET", "/saved-queries") => match state.store.list_saved_queries(&me.workspace.id).await {
            Ok(list) => HttpResp::json(200, &serde_json::to_value(&list).unwrap_or(JsonVal::Null)),
            Err(e) => HttpResp::err(500, &e.to_string()),
        },
        ("POST", "/saved-queries") => handle_save_query(state, &me, None, &req).await,
        ("PUT", p) if p.starts_with("/saved-queries/") => {
            let id = &p["/saved-queries/".len()..];
            handle_save_query(state, &me, Some(id), &req).await
        }
        ("GET", "/syncs/summary") => match state.store.get_sync_summary(&me.workspace.id).await {
            Ok(s) => HttpResp::json(200, &serde_json::to_value(&s).unwrap_or(JsonVal::Null)),
            Err(e) => HttpResp::err(500, &e.to_string()),
        },
        ("POST", "/syncs/run") => {
            if !state.rate.allow(&format!("sync_all:{}", me.workspace.id), 6, StdDuration::from_secs(60)) {
                return HttpResp::err(429, "Too many sync runs triggered — wait a minute");
            }
            let cfg = Arc::clone(&state.cfg);
            let store = Arc::clone(&state.store);
            let crypto = Arc::clone(&state.crypto);
            let ws_id = me.workspace.id.clone();
            let ext_id = me.workspace.s3_external_id.clone();
            tokio::spawn(async move {
                run_workspace_sync_all(&cfg, &store, &crypto, &ws_id, &ext_id).await;
            });
            HttpResp::no_content()
        }
        ("GET", "/quarantine") => match state.store.list_quarantine(&me.workspace.id).await {
            Ok(list) => HttpResp::json(200, &serde_json::to_value(&list).unwrap_or(JsonVal::Null)),
            Err(e) => HttpResp::err(500, &e.to_string()),
        },
        ("POST", p) if p.starts_with("/quarantine/") && p.ends_with("/rerun") => {
            let id = p.trim_start_matches("/quarantine/").trim_end_matches("/rerun");
            handle_quarantine_rerun(state, &me, id).await
        }
        ("GET", "/destinations") => match state.store.list_destinations(&me.workspace.id).await {
            Ok(list) => HttpResp::json(200, &serde_json::to_value(&list).unwrap_or(JsonVal::Null)),
            Err(e) => HttpResp::err(500, &e.to_string()),
        },
        ("POST", "/destinations") => handle_create_destination(state, &me, &req).await,
        ("POST", p) if p.starts_with("/destinations/") && p.ends_with("/run") => {
            let id = p.trim_start_matches("/destinations/").trim_end_matches("/run");
            handle_run_destination(state, &me, id).await
        }
        ("DELETE", p) if p.starts_with("/destinations/") => {
            let id = &p["/destinations/".len()..];
            match state.store.delete_destination(&me.workspace.id, id).await {
                Ok(()) => HttpResp::no_content(),
                Err(e) => HttpResp::err(500, &e.to_string()),
            }
        }
        _ => HttpResp::err(404, "Endpoint not found"),
    }
}

async fn authenticate(state: &AppState, req: &HttpReq) -> Result<Option<Me>> {
    if state.cfg.local_mode {
        return state.store.ensure_local_me();
    }
    let Some(raw_tok) = extract_cookie(req.headers.get("cookie").map(String::as_str), SESSION_COOKIE) else {
        return Ok(None);
    };
    let hash = state.crypto.hash_token(raw_tok);
    state.store.get_session_me(&hash).await
}

fn check_csrf(state: &AppState, req: &HttpReq) -> std::result::Result<(), &'static str> {
    if matches!(req.method.as_str(), "GET" | "HEAD" | "OPTIONS") {
        return Ok(());
    }
    if !req.body.is_empty() {
        let ct = req.headers.get("content-type").map(String::as_str).unwrap_or("");
        if !ct.to_ascii_lowercase().starts_with("application/json") {
            return Err("Content-Type: application/json required");
        }
    }
    if let Some(origin) = req.headers.get("origin")
        && !origin_allowed(origin, &state.cfg)
    {
        return Err("Origin not allowed");
    }
    Ok(())
}

fn origin_allowed(origin: &str, cfg: &CloudConfig) -> bool {
    let orig = origin.trim_end_matches('/');
    if orig.eq_ignore_ascii_case(cfg.public_dashboard_url.trim_end_matches('/'))
        || orig.eq_ignore_ascii_case(cfg.api_public_url.trim_end_matches('/'))
    {
        return true;
    }
    cfg.local_mode && (orig.starts_with("http://localhost:") || orig.starts_with("http://127.0.0.1:"))
}

#[derive(Deserialize)]
struct MagicReq {
    email: String,
}

async fn handle_magic_link(state: &AppState, req: &HttpReq) -> HttpResp {
    let Ok(body) = serde_json::from_slice::<MagicReq>(&req.body) else {
        return HttpResp::err(400, "Valid email required");
    };
    let email = body.email.trim().to_lowercase();
    if !email.contains('@') || !email.contains('.') {
        return HttpResp::err(400, "Enter a valid email address");
    }
    let rl_key = format!("magic:{email}");
    if !state.rate.allow(&rl_key, 5, StdDuration::from_secs(600)) {
        return HttpResp::err(429, "Too many sign-in links requested — wait a few minutes");
    }
    match send_magic_link(&state.cfg, &state.store, &state.crypto, &email).await {
        Ok(()) => HttpResp::no_content(),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

async fn handle_magic_verify(state: &AppState, req: &HttpReq) -> HttpResp {
    let dash = state.cfg.public_dashboard_url.trim_end_matches('/');
    let Some(raw) = req.query.get("token") else {
        return HttpResp::redirect(&format!("{dash}/login?error=Missing%20token"));
    };
    let hash = state.crypto.hash_token(raw);
    let email = match state.store.consume_magic_link(&hash).await {
        Ok(Some(e)) => e,
        _ => return HttpResp::redirect(&format!("{dash}/login?error=Link%20expired%20or%20already%20used")),
    };
    match issue_session_redirect(state, &email, None, "email", &email, dash).await {
        Ok(r) => r,
        Err(e) => login_err_redirect(dash, &e.to_string()),
    }
}

async fn handle_login_start(state: &AppState, provider: &str) -> HttpResp {
    let dash = state.cfg.public_dashboard_url.trim_end_matches('/');
    match start_login_oauth(&state.cfg, &state.store, &state.crypto, provider).await {
        Ok(url) => {
            let mut resp = HttpResp::redirect(&url);
            if let Ok(parsed) = Url::parse(&url)
                && let Some((_, st)) = parsed.query_pairs().find(|(k, _)| k == "state")
                && let Ok(sealed) = state.crypto.encrypt(&format!("login:{st}"))
            {
                let sec = if state.cfg.is_https() { "; Secure" } else { "" };
                resp = resp.with_cookie(format!(
                    "shale_oauth_bind={sealed}; HttpOnly; Path=/api/auth; SameSite=Lax; Max-Age=600{sec}"
                ));
            }
            resp
        }
        Err(e) => login_err_redirect(dash, &e.to_string()),
    }
}

async fn handle_login_callback(state: &AppState, req: &HttpReq, provider: &str) -> HttpResp {
    let dash = state.cfg.public_dashboard_url.trim_end_matches('/');
    let clear_bind = format!(
        "shale_oauth_bind=; HttpOnly; Path=/api/auth; SameSite=Lax; Max-Age=0{}",
        if state.cfg.is_https() { "; Secure" } else { "" }
    );
    if let Some(err) = req.query.get("error") {
        return login_err_redirect(dash, err).with_cookie(clear_bind);
    }
    let (Some(code), Some(st)) = (req.query.get("code"), req.query.get("state")) else {
        return login_err_redirect(dash, "Missing OAuth code or state").with_cookie(clear_bind);
    };
    let cookie_hdr = req.headers.get("cookie").map(String::as_str);
    let bound_ok = extract_cookie(cookie_hdr, "shale_oauth_bind")
        .and_then(|c| state.crypto.decrypt(c).ok())
        .is_some_and(|plain| plain == format!("login:{st}"));
    if !bound_ok {
        return login_err_redirect(dash, "OAuth sign-in session expired or mismatched — please retry").with_cookie(clear_bind);
    }
    match finish_login_oauth(&state.cfg, &state.store, provider, code, st).await {
        Ok((email, name, sub)) => match issue_session_redirect(state, &email, name.as_deref(), provider, &sub, dash).await {
            Ok(r) => r.with_cookie(clear_bind),
            Err(e) => login_err_redirect(dash, &e.to_string()).with_cookie(clear_bind),
        },
        Err(e) => login_err_redirect(dash, &e.to_string()).with_cookie(clear_bind),
    }
}

async fn create_session_cookie(
    state: &AppState,
    email: &str,
    name: Option<&str>,
    provider: &str,
    subject: &str,
) -> Result<String> {
    let uid = state.crypto.random_id("usr")?;
    let wid = state.crypto.random_id("ws")?;
    let ext_id = state.crypto.random_id("shale")?;
    let iid = state.crypto.random_id("idn")?;
    let (user, ws) = state
        .store
        .upsert_user_identity(&uid, &wid, &ext_id, &iid, email, name, provider, subject)
        .await?;
    let raw_sess = state.crypto.random_token(32)?;
    let sess_hash = state.crypto.hash_token(&raw_sess);
    let exp = (Utc::now() + Duration::days(30)).to_rfc3339();
    state.store.create_session(&sess_hash, &user.id, &ws.id, &exp).await?;
    Ok(format_session_cookie(&raw_sess, 2_592_000, state.cfg.is_https()))
}

async fn issue_session_redirect(
    state: &AppState,
    email: &str,
    name: Option<&str>,
    provider: &str,
    subject: &str,
    dash: &str,
) -> Result<HttpResp> {
    let cookie = create_session_cookie(state, email, name, provider, subject).await?;
    Ok(HttpResp::redirect(&format!("{dash}/")).with_cookie(cookie))
}

fn handle_supabase_callback(state: &AppState, req: &HttpReq) -> HttpResp {
    let dash = state.cfg.public_dashboard_url.trim_end_matches('/');
    if let Some(err) = req.query.get("error_description").or_else(|| req.query.get("error")) {
        return login_err_redirect(dash, err);
    }
    let dash_js = serde_json::to_string(dash).unwrap_or_else(|_| "\"/\"".into());
    let html = format!(
        r#"<!doctype html><meta charset="utf-8"><title>Signing in…</title>
<body style="background:#0B0C0E;color:#ECEDEE;font-family:system-ui,sans-serif;display:grid;place-items:center;height:100vh;margin:0">
<p>Completing sign-in…</p>
<script>(async()=>{{
  const d={dash_js};
  const h=new URLSearchParams(location.hash.slice(1));
  const err=h.get('error_description')||h.get('error');
  const tok=h.get('access_token');
  if(err){{location.replace(d+'/login?error='+encodeURIComponent(err));return;}}
  if(!tok){{location.replace(d+'/login?error='+encodeURIComponent('Missing sign-in token'));return;}}
  const r=await fetch('/api/auth/supabase/session',{{method:'POST',credentials:'include',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{access_token:tok}})}});
  if(r.ok){{location.replace(d+'/');}}
  else{{const j=await r.json().catch(()=>({{}}));location.replace(d+'/login?error='+encodeURIComponent(j.error||'Sign-in failed'));}}
}})();</script></body>"#
    );
    HttpResp::html(200, html)
}

#[derive(Deserialize)]
struct SupabaseSessionReq {
    access_token: String,
}

async fn handle_supabase_session(state: &AppState, req: &HttpReq) -> HttpResp {
    let Ok(body) = serde_json::from_slice::<SupabaseSessionReq>(&req.body) else {
        return HttpResp::err(400, "access_token required");
    };
    let (email, name, sub) = match verify_supabase_token(&state.cfg, &body.access_token).await {
        Ok(u) => u,
        Err(e) => return HttpResp::err(401, &e.to_string()),
    };
    match create_session_cookie(state, &email, name.as_deref(), "supabase", &sub).await {
        Ok(cookie) => HttpResp::json(200, &json!({ "ok": true })).with_cookie(cookie),
        Err(e) => HttpResp::err(500, &e.to_string()),
    }
}

async fn handle_logout(state: &AppState, req: &HttpReq) -> HttpResp {
    if let Some(tok) = extract_cookie(req.headers.get("cookie").map(String::as_str), SESSION_COOKIE) {
        let hash = state.crypto.hash_token(tok);
        let _ = state.store.delete_session(&hash).await;
    }
    HttpResp::no_content().with_cookie(format_session_cookie("", 0, state.cfg.is_https()))
}

async fn handle_conn_start(state: &AppState, me: &Me, provider: &str) -> HttpResp {
    let dash = state.cfg.public_dashboard_url.trim_end_matches('/');
    match start_connection_oauth(&state.cfg, &state.store, &state.crypto, &me.workspace.id, provider).await {
        Ok(url) => HttpResp::redirect(&url),
        Err(e) => conn_err_redirect(dash, &e.to_string()),
    }
}

async fn handle_conn_callback(
    state: &AppState,
    req: &HttpReq,
    provider: &str,
    expected_ws_id: Option<&str>,
) -> HttpResp {
    let dash = state.cfg.public_dashboard_url.trim_end_matches('/');
    if let Some(err) = req.query.get("error") {
        return conn_err_redirect(dash, err);
    }
    let (Some(code), Some(st)) = (req.query.get("code"), req.query.get("state")) else {
        return conn_err_redirect(dash, "Missing OAuth code or state");
    };
    match finish_connection_oauth(
        &state.cfg,
        &state.store,
        &state.crypto,
        provider,
        code,
        st,
        expected_ws_id,
    )
    .await
    {
        Ok(_) => HttpResp::redirect(&format!("{dash}/connections")),
        Err(e) => conn_err_redirect(dash, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct S3ConnectReq {
    role_arn: String,
    region: String,
}

async fn handle_conn_s3(state: &AppState, me: &Me, req: &HttpReq) -> HttpResp {
    let Ok(body) = serde_json::from_slice::<S3ConnectReq>(&req.body) else {
        return HttpResp::err(400, "role_arn and region required");
    };
    match connect_s3_role(
        &state.cfg,
        &state.store,
        &state.crypto,
        &me.workspace.id,
        &me.workspace.s3_external_id,
        &body.role_arn,
        &body.region,
    )
    .await
    {
        Ok(conn) => HttpResp::json(200, &serde_json::to_value(&conn).unwrap_or(JsonVal::Null)),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

async fn handle_delete_connection(state: &AppState, me: &Me, id: &str) -> HttpResp {
    if let Ok(Some(conn)) = state.store.get_connection(&me.workspace.id, id).await {
        revoke_connection_token(&state.cfg, &state.crypto, &conn).await;
    }
    match state.store.delete_connection(&me.workspace.id, id).await {
        Ok(removed_sources) => {
            for s in removed_sources {
                delete_source_cache(&state.cfg.cache_dir, &me.workspace.id, &s.uri);
            }
            HttpResp::no_content()
        }
        Err(e) => HttpResp::err(500, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct AddSourceReq {
    connection_id: String,
    uri: String,
    name: String,
    include_subfolders: bool,
    schedule: String,
}

async fn handle_add_source(state: &AppState, me: &Me, req: &HttpReq) -> HttpResp {
    let Ok(body) = serde_json::from_slice::<AddSourceReq>(&req.body) else {
        return HttpResp::err(400, "connection_id, uri, name, include_subfolders, schedule required");
    };
    if !matches!(body.schedule.as_str(), "manual" | "hourly" | "daily") {
        return HttpResp::err(400, "Invalid schedule");
    }
    let uri = body.uri.trim();
    if uri.is_empty() || uri.len() > 1024 || uri.chars().any(|c| c.is_control() || matches!(c, '"' | '\'' | '\n' | '\r')) {
        return HttpResp::err(400, "Invalid source URI");
    }
    let name = body.name.trim();
    if name.is_empty() || name.len() > 160 {
        return HttpResp::err(400, "Source name must be 1 to 160 characters");
    }
    if (!state.cfg.local_mode || shale_connectors::is_remote_uri(uri)) && has_parent_traversal(uri) {
        return HttpResp::err(400, "Source URI cannot contain '..' path segments");
    }
    let provider = if let Some(p) = provider_for_uri(uri) {
        let Ok(Some(conn)) = state.store.get_connection(&me.workspace.id, &body.connection_id).await else {
            return HttpResp::err(400, "Connection not found in this workspace");
        };
        if conn.provider != p {
            return HttpResp::err(400, "Source URI scheme does not match selected connection");
        }
        conn.provider
    } else if state.cfg.local_mode {
        "local".to_string()
    } else {
        return HttpResp::err(400, "Local sources are disabled in hosted mode");
    };

    let Ok(id) = state.crypto.random_id("src") else {
        return HttpResp::err(500, "ID generation failed");
    };
    let src = Source {
        id,
        connection_id: body.connection_id,
        provider,
        name: name.into(),
        uri: uri.into(),
        include_subfolders: body.include_subfolders,
        schedule: body.schedule,
        file_count: 0,
        quarantined_count: 0,
        last_sync_at: None,
        status: "ok".into(),
    };
    match state.store.add_source(&me.workspace.id, &src).await {
        Ok(saved) => {
            let cfg = Arc::clone(&state.cfg);
            let store = Arc::clone(&state.store);
            let crypto = Arc::clone(&state.crypto);
            let ws_id = me.workspace.id.clone();
            let ext_id = me.workspace.s3_external_id.clone();
            let src_c = saved.clone();
            tokio::spawn(async move {
                let _ = sync_workspace_source(&cfg, &store, &crypto, &ws_id, &ext_id, &src_c).await;
            });
            HttpResp::json(200, &serde_json::to_value(&saved).unwrap_or(JsonVal::Null))
        }
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

async fn handle_delete_source(state: &AppState, me: &Me, id: &str) -> HttpResp {
    let uri = state
        .store
        .list_sources(&me.workspace.id)
        .await
        .ok()
        .and_then(|v| v.into_iter().find(|s| s.id == id).map(|s| s.uri));
    match state.store.delete_source(&me.workspace.id, id).await {
        Ok(true) => {
            if let Some(u) = uri {
                delete_source_cache(&state.cfg.cache_dir, &me.workspace.id, &u);
            }
            HttpResp::no_content()
        }
        Ok(false) => HttpResp::err(404, "Source not found"),
        Err(e) => HttpResp::err(500, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct QueryReq {
    query: String,
}

async fn handle_query(state: &AppState, me: &Me, req: &HttpReq) -> HttpResp {
    let rl_key = format!("query:{}", me.user.id);
    if !state.rate.allow(&rl_key, 60, StdDuration::from_secs(60)) {
        return HttpResp::err(429, "Query rate limit exceeded (60/min)");
    }
    let Ok(body) = serde_json::from_slice::<QueryReq>(&req.body) else {
        return HttpResp::err(400, "Expected { query }");
    };
    let trimmed_q = body.query.trim();
    if trimmed_q.is_empty() {
        return HttpResp::err(400, "Query cannot be empty");
    }
    if body.query.len() > 32_768 {
        return HttpResp::err(400, "Query exceeds 32 KB size limit");
    }
    match execute_user_query(&state.cfg, &state.store, &state.crypto, me, &body.query).await {
        Ok(val) => HttpResp::json(200, &val),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct SourceToolReq {
    uri: String,
    schema: Option<String>,
}

async fn handle_source_tool(
    state: &AppState,
    me: &Me,
    req: &HttpReq,
    endpoint: &str,
    needs_schema: bool,
) -> HttpResp {
    let rl_key = format!("query:{}", me.user.id);
    if !state.rate.allow(&rl_key, 60, StdDuration::from_secs(60)) {
        return HttpResp::err(429, "Rate limit exceeded (60/min)");
    }
    let Ok(body) = serde_json::from_slice::<SourceToolReq>(&req.body) else {
        return HttpResp::err(400, "Expected { uri }");
    };
    let uri = body.uri.trim();
    if uri.is_empty() || uri.len() > 1024 || uri.chars().any(|c| c.is_control() || matches!(c, '"' | '\'' | '\n' | '\r')) {
        return HttpResp::err(400, "Invalid source URI");
    }
    let schema = if needs_schema {
        let s = body.schema.as_deref().map(str::trim).unwrap_or("");
        if s.is_empty() || s.len() > 4096 {
            return HttpResp::err(400, "Verification schema is required (1 to 4096 chars)");
        }
        Some(s)
    } else {
        None
    };
    match execute_workspace_tool(&state.cfg, &state.store, &state.crypto, me, endpoint, uri, schema).await {
        Ok(val) => HttpResp::json(200, &val),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct SaveQueryReq {
    name: String,
    query: String,
}

async fn handle_save_query(state: &AppState, me: &Me, id: Option<&str>, req: &HttpReq) -> HttpResp {
    let Ok(body) = serde_json::from_slice::<SaveQueryReq>(&req.body) else {
        return HttpResp::err(400, "Expected { name, query }");
    };
    let qid = match id {
        Some(existing) => existing.to_string(),
        None => match state.crypto.random_id("sq") {
            Ok(i) => i,
            Err(e) => return HttpResp::err(500, &e.to_string()),
        },
    };
    let sq = SavedQuery {
        id: qid,
        name: body.name.trim().to_string(),
        query: body.query,
        updated_at: Utc::now().to_rfc3339(),
    };
    match state.store.save_query(&me.workspace.id, &sq).await {
        Ok(saved) => HttpResp::json(200, &serde_json::to_value(&saved).unwrap_or(JsonVal::Null)),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

async fn handle_quarantine_rerun(state: &AppState, me: &Me, id: &str) -> HttpResp {
    let Ok(Some(item)) = state.store.get_quarantine(&me.workspace.id, id).await else {
        return HttpResp::err(404, "Quarantine item not found");
    };
    match rerun_quarantine_item(&state.cfg, &state.store, &state.crypto, me, &item).await {
        Ok(Ok(())) => HttpResp::json(200, &json!({ "ok": true })),
        Ok(Err(reason)) => HttpResp::json(200, &json!({ "ok": false, "reason": reason })),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct CreateDestReq {
    saved_query_id: String,
    kind: String,
    connection_string: String,
    table: String,
    mode: String,
    schedule: String,
}

fn is_valid_pg_table(table: &str) -> bool {
    if table.is_empty() || table.len() > 128 {
        return false;
    }
    let mut parts = table.split('.');
    let Some(first) = parts.next() else { return false };
    let rest: Vec<&str> = parts.collect();
    if rest.len() > 1 {
        return false;
    }
    std::iter::once(first).chain(rest).all(|seg| {
        let mut chars = seg.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

async fn handle_create_destination(state: &AppState, me: &Me, req: &HttpReq) -> HttpResp {
    let Ok(body) = serde_json::from_slice::<CreateDestReq>(&req.body) else {
        return HttpResp::err(400, "Expected saved_query_id, kind, connection_string, table, mode, schedule");
    };
    if body.kind != "postgres" {
        return HttpResp::err(400, "Only postgres destinations are supported");
    }
    if !matches!(body.mode.as_str(), "replace" | "append" | "sync") {
        return HttpResp::err(400, "mode must be replace, append, or sync");
    }
    if !matches!(body.schedule.as_str(), "manual" | "hourly" | "daily") {
        return HttpResp::err(400, "Invalid schedule");
    }
    let table = body.table.trim().to_string();
    if !is_valid_pg_table(&table) {
        return HttpResp::err(400, "Table name must be 1-128 chars matching [a-zA-Z_][a-zA-Z0-9_.]*");
    }
    let Ok(Some(sq)) = state.store.get_saved_query(&me.workspace.id, &body.saved_query_id).await else {
        return HttpResp::err(400, "Saved query not found");
    };
    if let Ok(ast) = shale_lang::parse_query(&sq.query)
        && ast.into_sink.is_some()
    {
        return HttpResp::err(400, "Saved query already contains an INTO clause; remove INTO to attach a Postgres destination");
    }
    if let Err(e) = test_postgres_connection(&body.connection_string, state.cfg.local_mode).await {
        return HttpResp::err(400, &e.to_string());
    }
    let Ok(enc) = state.crypto.encrypt(&body.connection_string) else {
        return HttpResp::err(500, "Encryption error");
    };
    let Ok(id) = state.crypto.random_id("dst") else {
        return HttpResp::err(500, "ID generation failed");
    };
    let dest = Destination {
        id,
        kind: "postgres".into(),
        label: format!("postgres · {table}"),
        saved_query_id: sq.id,
        saved_query_name: sq.name,
        mode: body.mode,
        schedule: body.schedule,
        last_run_at: None,
        last_result: None,
        status: "ok".into(),
        connection_string_enc: enc,
        table_name: table,
    };
    match state.store.create_destination(&me.workspace.id, &dest).await {
        Ok(saved) => HttpResp::json(200, &serde_json::to_value(&saved).unwrap_or(JsonVal::Null)),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

async fn handle_run_destination(state: &AppState, me: &Me, id: &str) -> HttpResp {
    let Ok(Some(dest)) = state.store.get_destination(&me.workspace.id, id).await else {
        return HttpResp::err(404, "Destination not found");
    };
    match run_destination(
        &state.cfg,
        &state.store,
        &state.crypto,
        &me.workspace.id,
        &me.workspace.s3_external_id,
        &dest,
    )
    .await
    {
        Ok(updated) => HttpResp::json(200, &serde_json::to_value(&updated).unwrap_or(JsonVal::Null)),
        Err(e) => HttpResp::err(400, &e.to_string()),
    }
}

fn login_err_redirect(dash: &str, msg: &str) -> HttpResp {
    let mut u = Url::parse(&format!("{dash}/login")).unwrap();
    u.query_pairs_mut().append_pair("error", msg);
    HttpResp::redirect(u.as_str())
}

fn conn_err_redirect(dash: &str, msg: &str) -> HttpResp {
    let mut u = Url::parse(&format!("{dash}/connections")).unwrap();
    u.query_pairs_mut().append_pair("error", msg);
    HttpResp::redirect(u.as_str())
}

fn format_session_cookie(val: &str, max_age: i64, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{SESSION_COOKIE}={val}; HttpOnly; Path=/; SameSite=Lax; Max-Age={max_age}{sec}")
}

fn extract_cookie<'a>(cookie_header: Option<&'a str>, name: &str) -> Option<&'a str> {
    let raw = cookie_header?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == name
        {
            return Some(v.trim());
        }
    }
    None
}

async fn read_http(stream: &mut TcpStream) -> Result<Option<HttpReq>> {
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 4096];
    let head_end;
    loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            head_end = pos + 4;
            break;
        }
        if buf.len() > 32_768 {
            return Err(ShaleError::Engine("Request headers too large".into()));
        }
    }

    let head = String::from_utf8_lossy(&buf[..head_end]);
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let target = parts.next().unwrap_or("/");
    let (path, query) = split_target(target);

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
        .min(MAX_BODY_BYTES);
    let mut body = buf[head_end..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_len);

    Ok(Some(HttpReq { method, path, query, headers, body }))
}

fn split_target(target: &str) -> (String, HashMap<String, String>) {
    let url = Url::parse(&format!("http://localhost{target}")).ok();
    match url {
        Some(u) => {
            let path = u.path().to_string();
            let query = u.query_pairs().into_owned().collect();
            (path, query)
        }
        None => (target.split('?').next().unwrap_or("/").into(), HashMap::new()),
    }
}

async fn write_http(
    stream: &mut TcpStream,
    cfg: &CloudConfig,
    req_origin: Option<&str>,
    resp: HttpResp,
) -> Result<()> {
    let reason = match resp.status {
        200 => "OK",
        204 => "No Content",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        404 => "Not Found",
        429 => "Too Many Requests",
        _ => "Internal Server Error",
    };
    let mut head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\n",
        resp.status,
        resp.body.len()
    );
    if let Some(orig) = req_origin.filter(|o| origin_allowed(o, cfg)) {
        head.push_str(&format!(
            "Access-Control-Allow-Origin: {orig}\r\nAccess-Control-Allow-Credentials: true\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET,POST,PUT,DELETE,OPTIONS\r\n"
        ));
    }
    for (k, v) in &resp.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).await?;
    if !resp.body.is_empty() {
        stream.write_all(&resp.body).await?;
    }
    Ok(())
}
