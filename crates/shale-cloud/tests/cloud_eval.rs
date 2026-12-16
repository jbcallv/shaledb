use ring::hmac;
use serde_json::json;
use shale_cloud::config::CloudConfig;
use shale_cloud::crypto::{pkce_s256, verify_stripe_signature, Crypto};
use shale_cloud::models::Source;
use shale_cloud::router::{dispatch_test, AppState};
use shale_cloud::store::CloudStore;
use shale_cloud::syncer::validate_query_sources;
use tempfile::tempdir;

#[test]
fn crypto_aes_gcm_pkce_and_stripe_sig() {
    let dir = tempdir().unwrap();
    let crypto = Crypto::from_config("", "", dir.path(), true).unwrap();

    let a = crypto.encrypt("postgres://user:pass@host/db").unwrap();
    let b = crypto.encrypt("postgres://user:pass@host/db").unwrap();
    assert_ne!(a, b);
    assert_eq!(crypto.decrypt(&a).unwrap(), "postgres://user:pass@host/db");
    assert!(crypto.decrypt("bad:payload").is_err());

    let challenge = pkce_s256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk");
    assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");

    let secret = "whsec_test_123";
    let body = br#"{"type":"checkout.session.completed"}"#;
    let ts = chrono::Utc::now().timestamp();
    let msg = format!("{ts}.{}", String::from_utf8_lossy(body));
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    let tag = hmac::sign(&key, msg.as_bytes());
    let hex_tag: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let hdr = format!("t={ts},v1={hex_tag}");
    assert!(verify_stripe_signature(secret, &hdr, body, 300));
    assert!(!verify_stripe_signature(secret, &hdr, b"{}", 300));
}

#[test]
fn query_source_allowlist_enforces_tenant_isolation() {
    let sources = vec![
        Source {
            id: "s1".into(),
            connection_id: "c1".into(),
            provider: "s3".into(),
            name: "Invoices".into(),
            uri: "s3://acme-finance/invoices".into(),
            include_subfolders: true,
            schedule: "hourly".into(),
            file_count: 10,
            quarantined_count: 0,
            last_sync_at: None,
            status: "ok".into(),
        },
        Source {
            id: "s2".into(),
            connection_id: "c2".into(),
            provider: "gdrive".into(),
            name: "Receipts".into(),
            uri: "gdrive://folder123".into(),
            include_subfolders: false,
            schedule: "manual".into(),
            file_count: 3,
            quarantined_count: 0,
            last_sync_at: None,
            status: "ok".into(),
        },
    ];

    let (provs, has_sink) = validate_query_sources(
        r#"FROM source("s3://acme-finance/invoices/2026") EXTRACT { vendor: string, total: float } INTO postgres("postgres://u:p@h/db", table = "inv", mode = "sync")"#,
        &sources,
        false,
    )
    .unwrap();
    assert_eq!(provs, vec!["s3"]);
    assert!(has_sink);

    assert!(validate_query_sources(r#"FROM source("/etc/passwd") EXTRACT { line: string }"#, &sources, false).is_err());
    assert!(validate_query_sources(r#"FROM source("s3://other-tenant/secret") EXTRACT { a: string }"#, &sources, false).is_err());
    assert!(validate_query_sources(r#"FROM source("postgres://u:p@h/db") EXTRACT { a: string }"#, &sources, false).is_err());

    // Local mode permits local filesystem paths.
    let (local_provs, _) = validate_query_sources(
        r#"FROM source("./test_data/*.xlsx") EXTRACT { total: float }"#,
        &sources,
        true,
    )
    .unwrap();
    assert!(local_provs.is_empty());
}

#[tokio::test]
async fn local_mode_router_roundtrip() {
    let dir = tempdir().unwrap();
    let cfg = CloudConfig::from_env(dir.path().to_path_buf(), "http://127.0.0.1:18080".into(), true);
    let crypto = Crypto::from_config("", "", dir.path(), true).unwrap();
    let store = CloudStore::open(None, dir.path()).await.unwrap();
    let state = AppState::new(cfg, store, crypto);

    let (st, health) = dispatch_test(&state, "GET", "/health", None, b"").await;
    assert_eq!(st, 200);
    assert_eq!(health["ok"], true);

    let (st, me) = dispatch_test(&state, "GET", "/api/me", None, b"").await;
    assert_eq!(st, 200);
    assert_eq!(me["workspace"]["plan"], "cloud");

    let sq_body = serde_json::to_vec(&json!({
        "name": "All invoices",
        "query": "FROM \"./invoices/*.xlsx\" EXTRACT amount: float"
    }))
    .unwrap();
    let (st, sq) = dispatch_test(&state, "POST", "/api/saved-queries", None, &sq_body).await;
    assert_eq!(st, 200);
    assert_eq!(sq["name"], "All invoices");

    let (st, list) = dispatch_test(&state, "GET", "/api/saved-queries", None, b"").await;
    assert_eq!(st, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);

    let src_body = serde_json::to_vec(&json!({
        "connection_id": "local",
        "uri": dir.path().to_string_lossy(),
        "name": "Local Folder",
        "include_subfolders": true,
        "schedule": "manual"
    }))
    .unwrap();
    let (st, src) = dispatch_test(&state, "POST", "/api/sources", None, &src_body).await;
    assert_eq!(st, 200);
    let src_id = src["id"].as_str().unwrap();

    let (st, sum) = dispatch_test(&state, "GET", "/api/syncs/summary", None, b"").await;
    assert_eq!(st, 200);
    assert_eq!(sum["source_count"], 1);

    let sub = dir.path().join("invoices");
    std::fs::create_dir_all(&sub).unwrap();
    let (st, items) = dispatch_test(
        &state,
        "GET",
        &format!("/api/connections/local/browse?parent={}", dir.path().to_string_lossy()),
        None,
        b"",
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(items.as_array().unwrap()[0]["name"], "invoices");

    let (st, _) = dispatch_test(&state, "DELETE", &format!("/api/sources/{src_id}"), None, b"").await;
    assert_eq!(st, 204);
}

#[tokio::test]
async fn hosted_mode_enforces_auth_and_plan_gate() {
    let dir = tempdir().unwrap();
    let mut cfg = CloudConfig::from_env(dir.path().to_path_buf(), "http://127.0.0.1:18080".into(), false);
    cfg.stripe_webhook_secret = Some("whsec_test".into());
    let crypto = Crypto::from_config(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "000102030405060708090a0b0c0d0e0f",
        dir.path(),
        false,
    )
    .unwrap();
    let store = CloudStore::open(None, dir.path()).await.unwrap();

    let (_, ws) = store
        .upsert_user_identity("u1", "w1", "ext1", "id1", "founder@acme.com", Some("Ada"), "email", "founder@acme.com")
        .await
        .unwrap();
    assert_eq!(ws.plan, "none");
    let raw_tok = crypto.random_token(24).unwrap();
    let tok_hash = crypto.hash_token(&raw_tok);
    let exp = (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339();
    store.create_session(&tok_hash, "u1", "w1", &exp).await.unwrap();

    let state = AppState::new(cfg, store, crypto);
    let cookie = format!("shale_session={raw_tok}");

    // Unauthenticated returns 401
    let (st, _) = dispatch_test(&state, "GET", "/api/me", None, b"").await;
    assert_eq!(st, 401);

    // Authenticated on plan=none gets /me and /billing, blocked on /sources (402)
    let (st, me) = dispatch_test(&state, "GET", "/api/me", Some(&cookie), b"").await;
    assert_eq!(st, 200);
    assert_eq!(me["workspace"]["plan"], "none");

    let (st, _) = dispatch_test(&state, "GET", "/api/billing", Some(&cookie), b"").await;
    assert_eq!(st, 200);

    let (st, _) = dispatch_test(&state, "GET", "/api/sources", Some(&cookie), b"").await;
    assert_eq!(st, 402);

    // Stripe webhook with real HMAC signature flips plan from "none" to "cloud"
    let webhook_body = serde_json::to_vec(&json!({
        "type": "checkout.session.completed",
        "data": { "object": { "customer": "cus_123", "subscription": "sub_123", "client_reference_id": "w1" } }
    }))
    .unwrap();
    let ts = chrono::Utc::now().timestamp();
    let msg = format!("{ts}.{}", String::from_utf8_lossy(&webhook_body));
    let key = hmac::Key::new(hmac::HMAC_SHA256, b"whsec_test");
    let tag = hmac::sign(&key, msg.as_bytes());
    let sig_hex: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let sig_hdr = format!("t={ts},v1={sig_hex}");
    state.store.set_workspace_stripe_customer("w1", "cus_123").await.unwrap();
    shale_cloud::billing::handle_stripe_webhook(
        &state.cfg,
        &state.store,
        &state.billing_cache,
        &sig_hdr,
        &webhook_body,
    )
    .await
    .unwrap();

    let (st, _) = dispatch_test(&state, "GET", "/api/sources", Some(&cookie), b"").await;
    assert_eq!(st, 200);
}

#[tokio::test]
async fn supabase_auth_builds_authorize_url_when_configured() {
    let dir = tempdir().unwrap();
    let mut cfg = CloudConfig::from_env(dir.path().to_path_buf(), "http://127.0.0.1:18080".into(), false);
    cfg.api_public_url = "https://dashboard.shaledb.com".into();
    cfg.supabase_url = Some("https://demo.supabase.co".into());
    cfg.supabase_anon_key = Some("sb_anon_demo".into());
    let crypto = Crypto::from_config(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "000102030405060708090a0b0c0d0e0f",
        dir.path(),
        false,
    )
    .unwrap();
    let store = CloudStore::open(None, dir.path()).await.unwrap();
    let url = shale_cloud::oauth::start_login_oauth(&cfg, &store, &crypto, "github")
        .await
        .unwrap();
    assert!(url.starts_with("https://demo.supabase.co/auth/v1/authorize?"));
    assert!(url.contains("provider=github"));
    assert!(url.contains("redirect_to=https%3A%2F%2Fdashboard.shaledb.com%2Fapi%2Fauth%2Fsupabase%2Fcallback"));
}

#[test]
fn postgres_schema_enforces_rls_on_all_tables() {
    let sql = shale_cloud::store_pg::rls_migrations_sql();
    for tbl in [
        "users",
        "auth_identities",
        "sessions",
        "magic_links",
        "oauth_states",
        "workspaces",
        "memberships",
        "cloud_connections",
        "sources",
        "saved_queries",
        "destinations",
        "quarantine",
        "usage_events",
    ] {
        assert!(sql.contains(&format!("ALTER TABLE {tbl} ENABLE ROW LEVEL SECURITY;")), "missing ENABLE RLS for {tbl}");
        assert!(sql.contains(&format!("ALTER TABLE {tbl} FORCE ROW LEVEL SECURITY;")), "missing FORCE RLS for {tbl}");
    }
}

#[test]
fn friendly_workspace_names_avoid_webmail_domains() {
    use shale_cloud::models::default_workspace_name;
    assert_eq!(default_workspace_name("jbcallv@gmail.com", Some("Joseph Call")), "Joseph's Workspace");
    assert_eq!(default_workspace_name("alex@yahoo.com", None), "alex's Workspace");
    assert_eq!(default_workspace_name("ada@acme.com", Some("Ada Lovelace")), "acme.com");
}
