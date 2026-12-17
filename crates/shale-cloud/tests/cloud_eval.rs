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
        r#"FROM source("s3://acme-finance/invoices/2026") EXTRACT { vendor: string, total: float } INTO postgres("postgres://u:p@93.184.216.34/db", table = "inv", mode = "sync")"#,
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

#[test]
fn stripe_period_end_reads_legacy_and_item_level() {
    use shale_cloud::billing::extract_period_end;
    let legacy = json!({ "current_period_end": 1800000000 });
    let modern = json!({ "items": { "data": [{ "current_period_end": 1800000000 }] } });
    assert!(extract_period_end(&legacy).is_some());
    assert_eq!(extract_period_end(&legacy), extract_period_end(&modern));
}

#[test]
fn ssrf_and_traversal_guards_block_internal_hosts_and_dotdot() {
    use shale_cloud::syncer::{validate_public_pg_target, validate_query_sources};
    for bad in [
        "postgres://u:p@127.0.0.1:5432/db",
        "postgres://u:p@10.0.1.5:5432/db",
        "postgres://u:p@169.254.169.254:5432/db",
        "postgres://u:p@192.168.1.10:5432/db",
        "postgres://u:p@172.16.0.4:5432/db",
        "postgres://u:p@localhost:5432/db",
        "postgres://u:p@[::1]:5432/db",
        "postgres://u:p@93.184.216.34:5432/db?hostaddr=127.0.0.1",
        "postgres://u@127.0.0.1@93.184.216.34:5432/db",
        "postgres://u:p@nonexistent.invalid:5432/db",
        "host=127.0.0.1 port=5432 dbname=db",
    ] {
        assert!(validate_public_pg_target(bad, false).is_err(), "expected {bad} blocked");
    }
    assert!(validate_public_pg_target("postgres://u:p@93.184.216.34:5432/db?sslmode=require", false).is_ok());
    assert!(validate_public_pg_target("postgres://u:p@localhost:5432/db", true).is_ok());

    let sources = vec![Source {
        id: "s1".into(),
        connection_id: "c1".into(),
        provider: "dropbox".into(),
        name: "Fin".into(),
        uri: "dropbox:///finance".into(),
        include_subfolders: true,
        schedule: "hourly".into(),
        file_count: 1,
        quarantined_count: 0,
        last_sync_at: None,
        status: "ok".into(),
    }];
    assert!(validate_query_sources(r#"FROM source("dropbox:///finance/../secret") EXTRACT { a: string }"#, &sources, false).is_err());
    assert!(validate_query_sources(r#"FROM source("dropbox:///finance/%2e%2e/secret") EXTRACT { a: string }"#, &sources, false).is_err());
    assert!(validate_query_sources(
        r#"FROM source("dropbox:///finance/q1") EXTRACT { a: string } INTO postgres("postgres://u:p@10.0.0.2:5432/db", table = "t", mode = "sync")"#,
        &sources,
        false,
    ).is_err());
}

#[tokio::test]
async fn stale_subscription_delete_does_not_lock_out_active_workspace() {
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
    store
        .upsert_user_identity("u1", "w1", "ext1", "id1", "a@acme.com", None, "email", "a@acme.com")
        .await
        .unwrap();
    store
        .update_workspace_billing("w1", "cloud", Some("sub_active_new"), None, false)
        .await
        .unwrap();

    let state = AppState::new(cfg, store, crypto);

    // Checkout blocked when already on active plan
    assert!(shale_cloud::billing::create_checkout_session(
        &state.cfg,
        &state.store,
        &state.billing_cache,
        &state.store.upsert_user_identity("u1", "w1", "ext1", "id1", "a@acme.com", None, "email", "a@acme.com").await.map(|(u, w)| shale_cloud::models::Me { user: u, workspace: w }).unwrap(),
    ).await.is_err());

    // Old cancelled sub deleted webhook must NOT downgrade sub_active_new
    let body = serde_json::to_vec(&json!({
        "type": "customer.subscription.deleted",
        "data": { "object": { "id": "sub_old_cancelled", "metadata": { "workspace_id": "w1" } } }
    }))
    .unwrap();
    let ts = chrono::Utc::now().timestamp();
    let msg = format!("{ts}.{}", String::from_utf8_lossy(&body));
    let key = hmac::Key::new(hmac::HMAC_SHA256, b"whsec_test");
    let tag = hmac::sign(&key, msg.as_bytes());
    let hex_tag: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let sig_hdr = format!("t={ts},v1={hex_tag}");

    shale_cloud::billing::handle_stripe_webhook(
        &state.cfg,
        &state.store,
        &state.billing_cache,
        &sig_hdr,
        &body,
    )
    .await
    .unwrap();

    assert_eq!(state.store.get_workspace_subscription_id("w1").await.unwrap().as_deref(), Some("sub_active_new"));
}

#[tokio::test]
async fn router_validates_queries_sources_and_pg_table_identifiers() {
    let dir = tempdir().unwrap();
    let cfg = CloudConfig::from_env(dir.path().to_path_buf(), "http://127.0.0.1:18080".into(), true);
    let crypto = Crypto::from_config(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "000102030405060708090a0b0c0d0e0f",
        dir.path(),
        true,
    )
    .unwrap();
    let store = CloudStore::open(None, dir.path()).await.unwrap();
    let state = AppState::new(cfg, store, crypto);

    // Empty and >32KB queries rejected before touching the engine.
    let (st, _) = dispatch_test(&state, "POST", "/api/query", None, br#"{"query":"   "}"#).await;
    assert_eq!(st, 400);
    let huge = json!({ "query": "a".repeat(33_000) }).to_string();
    let (st, _) = dispatch_test(&state, "POST", "/api/query", None, huge.as_bytes()).await;
    assert_eq!(st, 400);

    // Malformed source URI (quotes/control chars) rejected cleanly.
    let (st, _) = dispatch_test(
        &state,
        "POST",
        "/api/sources",
        None,
        br#"{"connection_id":"local","uri":"./bad\") INTO","name":"bad","include_subfolders":true,"schedule":"hourly"}"#,
    )
    .await;
    assert_eq!(st, 400);

    // Malformed Postgres destination table identifier rejected before connecting.
    let sq = serde_json::to_vec(&json!({ "name": "q1", "query": "FROM source(\"./a.xlsx\") EXTRACT *" })).unwrap();
    let (st, sq_res) = dispatch_test(&state, "POST", "/api/saved-queries", None, &sq).await;
    assert_eq!(st, 200);
    let sq_id = sq_res["id"].as_str().unwrap();

    for bad_tbl in ["", "fin.inv; DROP TABLE x", "bad\"table", "1starts_num", "a.b.c"] {
        let body = serde_json::to_vec(&json!({
            "saved_query_id": sq_id,
            "kind": "postgres",
            "connection_string": "postgres://u:p@localhost:5432/db",
            "table": bad_tbl,
            "mode": "sync",
            "schedule": "hourly"
        }))
        .unwrap();
        let (st, _) = dispatch_test(&state, "POST", "/api/destinations", None, &body).await;
        assert_eq!(st, 400, "expected 400 for bad table {bad_tbl:?}");
    }

    // Hosted mode enforces tenant allowlist on /schemas, /inspect, and /verify too.
    let hosted_dir = tempdir().unwrap();
    let hosted_cfg = CloudConfig::from_env(hosted_dir.path().to_path_buf(), "http://127.0.0.1:18080".into(), false);
    let hosted_crypto = Crypto::from_config(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "000102030405060708090a0b0c0d0e0f",
        hosted_dir.path(),
        false,
    )
    .unwrap();
    let hosted_store = CloudStore::open(None, hosted_dir.path()).await.unwrap();
    let (user, _) = hosted_store
        .upsert_user_identity("u_t", "w_t", "ext_t", "id_t", "t@acme.com", None, "email", "t@acme.com")
        .await
        .unwrap();
    hosted_store
        .update_workspace_billing("w_t", "cloud", Some("sub_t"), None, false)
        .await
        .unwrap();
    let raw_sess = hosted_crypto.random_token(32).unwrap();
    let exp = (chrono::Utc::now() + chrono::Duration::days(1)).to_rfc3339();
    hosted_store
        .create_session(&hosted_crypto.hash_token(&raw_sess), &user.id, "w_t", &exp)
        .await
        .unwrap();
    let cookie = format!("shale_session={raw_sess}");
    let hosted = AppState::new(hosted_cfg, hosted_store, hosted_crypto);

    for ep in ["/api/schemas", "/api/inspect"] {
        let (st, v) = dispatch_test(&hosted, "POST", ep, Some(&cookie), br#"{"uri":"./secret.xlsx"}"#).await;
        assert_eq!(st, 400);
        assert!(v["error"].as_str().unwrap().contains("disabled in hosted mode"));

        let (st2, v2) = dispatch_test(&hosted, "POST", ep, Some(&cookie), br#"{"uri":"gdrive://unconnected"}"#).await;
        assert_eq!(st2, 400);
        assert!(v2["error"].as_str().unwrap().contains("not in this workspace"));
    }

    let (st_v, _) = dispatch_test(&hosted, "POST", "/api/verify", Some(&cookie), br#"{"uri":"gdrive://unconnected","schema":""}"#).await;
    assert_eq!(st_v, 400);
    let (st_v2, v_v2) = dispatch_test(&hosted, "POST", "/api/verify", Some(&cookie), br#"{"uri":"gdrive://unconnected","schema":"a:STRING"}"#).await;
    assert_eq!(st_v2, 400);
    assert!(v_v2["error"].as_str().unwrap().contains("not in this workspace"));
}

#[tokio::test]
async fn local_store_persists_secrets_across_restarts_without_exposing_to_http() {
    use shale_cloud::models::{Connection, Destination, QuarantineItem};

    let dir = tempdir().unwrap();
    let crypto = Crypto::from_config("", "", dir.path(), true).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("local.key")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "local.key must be owner-read-only 0600");
    }

    let store = CloudStore::open(None, dir.path()).await.unwrap();
    let me = store.ensure_local_me().unwrap().unwrap();
    store.set_workspace_stripe_customer(&me.workspace.id, "cus_persist").await.unwrap();
    store.update_workspace_billing(&me.workspace.id, "cloud", Some("sub_persist"), Some("2027-01-01T00:00:00Z"), false).await.unwrap();

    let ref_enc = crypto.encrypt("refresh_secret_tok").unwrap();
    let acc_enc = crypto.encrypt("access_secret_tok").unwrap();
    store
        .upsert_connection(&Connection {
            id: "conn_p1".into(),
            provider: "gdrive".into(),
            status: "connected".into(),
            account_label: "fin@acme.com".into(),
            created_at: "2026-12-01T00:00:00Z".into(),
            workspace_id: me.workspace.id.clone(),
            refresh_token_enc: Some(ref_enc.clone()),
            access_token_enc: Some(acc_enc.clone()),
            expires_at: Some("2027-01-01T00:00:00Z".into()),
            role_arn: None,
            region: None,
        })
        .await
        .unwrap();

    let sq = shale_cloud::models::SavedQuery {
        id: "sq_1".into(),
        name: "Q".into(),
        query: "FROM source(\"./a.xlsx\") EXTRACT *".into(),
        updated_at: "2026-12-01T00:00:00Z".into(),
    };
    store.save_query(&me.workspace.id, &sq).await.unwrap();
    let dsn_enc = crypto.encrypt("postgres://user:pass@localhost:5432/db").unwrap();
    store
        .create_destination(
            &me.workspace.id,
            &Destination {
                id: "dst_p1".into(),
                kind: "postgres".into(),
                label: "postgres · inv".into(),
                saved_query_id: "sq_1".into(),
                saved_query_name: "Q".into(),
                mode: "sync".into(),
                schedule: "manual".into(),
                last_run_at: None,
                last_result: None,
                status: "ok".into(),
                connection_string_enc: dsn_enc.clone(),
                table_name: "inv".into(),
            },
        )
        .await
        .unwrap();

    let src = Source {
        id: "src_p1".into(),
        connection_id: "conn_p1".into(),
        provider: "gdrive".into(),
        name: "Fin".into(),
        uri: "gdrive://f1".into(),
        include_subfolders: false,
        schedule: "manual".into(),
        file_count: 0,
        quarantined_count: 1,
        last_sync_at: None,
        status: "warning".into(),
    };
    store.add_source(&me.workspace.id, &src).await.unwrap();
    store
        .add_quarantine(
            &me.workspace.id,
            &QuarantineItem {
                id: "quar_p1".into(),
                source_id: "src_p1".into(),
                file: "bad.xlsx".into(),
                source_uri: "gdrive://f1/bad.xlsx".into(),
                reason: "bad".into(),
                seen_at: "2026-12-01T00:00:00Z".into(),
            },
        )
        .await
        .unwrap();
    drop(store);

    // Reopen persisted redb and verify encrypted fields + workspace subscription survived restart
    let reopened = CloudStore::open(None, dir.path()).await.unwrap();
    let me2 = reopened.ensure_local_me().unwrap().unwrap();
    assert_eq!(me2.workspace.stripe_customer_id.as_deref(), Some("cus_persist"));
    assert_eq!(me2.workspace.stripe_subscription_id.as_deref(), Some("sub_persist"));
    assert_eq!(me2.workspace.s3_external_id, "shale-local-ext");

    let conn2 = reopened.get_connection(&me.workspace.id, "conn_p1").await.unwrap().unwrap();
    assert_eq!(conn2.workspace_id, me.workspace.id);
    assert_eq!(conn2.refresh_token_enc.as_deref(), Some(ref_enc.as_str()));
    assert_eq!(conn2.access_token_enc.as_deref(), Some(acc_enc.as_str()));

    let dst2 = reopened.get_destination(&me.workspace.id, "dst_p1").await.unwrap().unwrap();
    assert_eq!(dst2.connection_string_enc, dsn_enc);
    assert_eq!(dst2.table_name, "inv");

    // Verify HTTP responses strip internal/secret fields and source deletion clears quarantine
    let state = AppState::new(
        CloudConfig::from_env(dir.path().to_path_buf(), "http://127.0.0.1:18080".into(), true),
        reopened,
        crypto,
    );
    let (st, conns_json) = dispatch_test(&state, "GET", "/api/connections", None, b"").await;
    assert_eq!(st, 200);
    assert!(conns_json[0].get("refresh_token_enc").is_none());
    assert!(conns_json[0].get("access_token_enc").is_none());

    let (st, dsts_json) = dispatch_test(&state, "GET", "/api/destinations", None, b"").await;
    assert_eq!(st, 200);
    assert!(dsts_json[0].get("connection_string_enc").is_none());

    assert_eq!(state.store.list_quarantine(&me.workspace.id).await.unwrap().len(), 1);
    let (st, _) = dispatch_test(&state, "DELETE", "/api/sources/src_p1", None, b"").await;
    assert_eq!(st, 204);
    assert!(state.store.list_quarantine(&me.workspace.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn oauth_callbacks_require_matching_session_and_login_bind() {
    use shale_cloud::models::OAuthState;

    let dir = tempdir().unwrap();
    let cfg = CloudConfig::from_env(dir.path().to_path_buf(), "http://127.0.0.1:18080".into(), false);
    let crypto = Crypto::from_config(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "000102030405060708090a0b0c0d0e0f",
        dir.path(),
        false,
    )
    .unwrap();
    let store = CloudStore::open(None, dir.path()).await.unwrap();
    let (u1, _) = store
        .upsert_user_identity("u1", "w1", "ext1", "id1", "a@acme.com", None, "email", "a@acme.com")
        .await
        .unwrap();
    let raw_sess = crypto.random_token(24).unwrap();
    store
        .create_session(
            &crypto.hash_token(&raw_sess),
            &u1.id,
            "w1",
            &(chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339(),
        )
        .await
        .unwrap();
    store
        .put_oauth_state(&OAuthState {
            state: "st_other_ws".into(),
            kind: "connect".into(),
            provider: "gdrive".into(),
            workspace_id: Some("w_other".into()),
            pkce_verifier: None,
            expires_at: (chrono::Utc::now() + chrono::Duration::minutes(10)).to_rfc3339(),
        })
        .await
        .unwrap();

    let state = AppState::new(cfg, store, crypto);
    let cookie = format!("shale_session={raw_sess}");

    // Connection OAuth callback without session fails
    let (st, _) = dispatch_test(&state, "GET", "/api/connections/gdrive/callback?code=c&state=st_other_ws", None, b"").await;
    assert_eq!(st, 302);

    // Login callback without matching shale_oauth_bind cookie fails
    let (st, _) = dispatch_test(&state, "GET", "/api/auth/google/callback?code=c&state=badst", None, b"").await;
    assert_eq!(st, 302);

    // Connection OAuth callback with session belonging to a different workspace rejects state
    let res = shale_cloud::oauth::finish_connection_oauth(
        &state.cfg,
        &state.store,
        &state.crypto,
        "gdrive",
        "c",
        "st_other_ws",
        Some("w1"),
    )
    .await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("does not belong"));
    let _ = cookie;
}
