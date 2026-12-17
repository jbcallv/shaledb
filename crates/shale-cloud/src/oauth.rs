use crate::config::CloudConfig;
use crate::crypto::{pkce_s256, Crypto};
use crate::models::{BrowseItem, Connection, MagicLink, OAuthState, S3Setup};
use crate::store::CloudStore;
use chrono::{Duration, Utc};
use serde_json::{json, Value as JsonVal};
use shale_connectors::{browse_s3, sts_assume_role, CloudAuth, S3Auth};
use shale_types::{Result, ShaleError};
use url::Url;

pub async fn start_login_oauth(cfg: &CloudConfig, store: &CloudStore, crypto: &Crypto, provider: &str) -> Result<String> {
    if let Some(sb_url) = cfg.supabase_url.as_deref().filter(|_| cfg.has_supabase_auth()) {
        if !matches!(provider, "google" | "github") {
            return Err(ShaleError::Engine(format!("Unsupported login provider: {provider}")));
        }
        let redirect = format!(
            "{}/api/auth/supabase/callback",
            cfg.api_public_url.trim_end_matches('/')
        );
        return build_url(
            &format!("{}/auth/v1/authorize", sb_url.trim_end_matches('/')),
            &[("provider", provider), ("redirect_to", &redirect)],
        );
    }
    let state = crypto.random_token(24)?;
    store
        .put_oauth_state(&OAuthState {
            state: state.clone(),
            kind: "login".into(),
            provider: provider.into(),
            workspace_id: None,
            pkce_verifier: None,
            expires_at: (Utc::now() + Duration::minutes(10)).to_rfc3339(),
        })
        .await?;
    let redirect = format!("{}/api/auth/{provider}/callback", cfg.api_public_url.trim_end_matches('/'));
    match provider {
        "google" => {
            let cid = cfg.google_client_id.as_deref().ok_or_else(|| misconfigured("Google sign-in"))?;
            build_url(
                "https://accounts.google.com/o/oauth2/v2/auth",
                &[
                    ("client_id", cid),
                    ("redirect_uri", &redirect),
                    ("response_type", "code"),
                    ("scope", "openid email profile"),
                    ("state", &state),
                    ("prompt", "select_account"),
                ],
            )
        }
        "github" => {
            let cid = cfg.github_client_id.as_deref().ok_or_else(|| misconfigured("GitHub sign-in"))?;
            build_url(
                "https://github.com/login/oauth/authorize",
                &[
                    ("client_id", cid),
                    ("redirect_uri", &redirect),
                    ("scope", "read:user user:email"),
                    ("state", &state),
                ],
            )
        }
        _ => Err(ShaleError::Engine(format!("Unsupported login provider: {provider}"))),
    }
}

pub async fn finish_login_oauth(
    cfg: &CloudConfig,
    store: &CloudStore,
    provider: &str,
    code: &str,
    state: &str,
) -> Result<(String, Option<String>, String)> {
    let st = store
        .consume_oauth_state(state)
        .await?
        .filter(|s| s.kind == "login" && s.provider == provider)
        .ok_or_else(|| ShaleError::Engine("Invalid or expired login state".into()))?;
    let _ = st;
    let redirect = format!("{}/api/auth/{provider}/callback", cfg.api_public_url.trim_end_matches('/'));
    let cfg_c = cfg.clone();
    let code_s = code.to_string();
    let prov_s = provider.to_string();
    tokio::task::spawn_blocking(move || exchange_login_code(&cfg_c, &prov_s, &code_s, &redirect))
        .await
        .map_err(|e| ShaleError::Engine(e.to_string()))?
}

fn exchange_login_code(
    cfg: &CloudConfig,
    provider: &str,
    code: &str,
    redirect: &str,
) -> Result<(String, Option<String>, String)> {
    match provider {
        "google" => {
            let cid = cfg.google_client_id.as_deref().ok_or_else(|| misconfigured("Google sign-in"))?;
            let sec = cfg.google_client_secret.as_deref().ok_or_else(|| misconfigured("Google sign-in"))?;
            let tok = http_post_form(
                "https://oauth2.googleapis.com/token",
                &[
                    ("code", code),
                    ("client_id", cid),
                    ("client_secret", sec),
                    ("redirect_uri", redirect),
                    ("grant_type", "authorization_code"),
                ],
                None,
            )?;
            let access = req_str(&tok, "access_token")?;
            let info = http_get_json("https://openidconnect.googleapis.com/v1/userinfo", access)?;
            let email = req_str(&info, "email")?.to_string();
            let sub = req_str(&info, "sub")?.to_string();
            let name = info.get("name").and_then(|v| v.as_str()).map(str::to_string);
            Ok((email, name, sub))
        }
        "github" => {
            let cid = cfg.github_client_id.as_deref().ok_or_else(|| misconfigured("GitHub sign-in"))?;
            let sec = cfg.github_client_secret.as_deref().ok_or_else(|| misconfigured("GitHub sign-in"))?;
            let tok = http_post_form(
                "https://github.com/login/oauth/access_token",
                &[("client_id", cid), ("client_secret", sec), ("code", code), ("redirect_uri", redirect)],
                Some("application/json"),
            )?;
            let access = req_str(&tok, "access_token")?;
            let user = http_get_json_ua("https://api.github.com/user", access)?;
            let sub = user
                .get("id")
                .and_then(|v| v.as_i64())
                .map(|id| id.to_string())
                .ok_or_else(|| ShaleError::Engine("Missing GitHub user id".into()))?;
            let name = user.get("name").and_then(|v| v.as_str()).map(str::to_string);
            let email = match user.get("email").and_then(|v| v.as_str()).filter(|e| !e.is_empty()) {
                Some(e) => e.to_string(),
                None => github_primary_email(access)?,
            };
            Ok((email, name, sub))
        }
        _ => Err(ShaleError::Engine(format!("Unsupported login provider: {provider}"))),
    }
}

fn github_primary_email(access: &str) -> Result<String> {
    let emails = http_get_json_ua("https://api.github.com/user/emails", access)?;
    let arr = emails.as_array().ok_or_else(|| ShaleError::Engine("Missing GitHub emails".into()))?;
    arr.iter()
        .find(|e| e.get("primary").and_then(|v| v.as_bool()).unwrap_or(false))
        .or_else(|| arr.first())
        .and_then(|e| e.get("email").and_then(|v| v.as_str()))
        .map(str::to_string)
        .ok_or_else(|| ShaleError::Engine("No verified email on GitHub account".into()))
}

pub async fn send_magic_link(cfg: &CloudConfig, store: &CloudStore, crypto: &Crypto, email: &str) -> Result<()> {
    if let (Some(sb_url), Some(anon)) = (cfg.supabase_url.clone(), cfg.supabase_anon_key.clone()) {
        let redirect = format!(
            "{}/api/auth/supabase/callback",
            cfg.api_public_url.trim_end_matches('/')
        );
        let to = email.trim().to_lowercase();
        tokio::task::spawn_blocking(move || send_supabase_magic_link(&sb_url, &anon, &to, &redirect))
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))??;
        return Ok(());
    }
    let raw = crypto.random_token(32)?;
    let hash = crypto.hash_token(&raw);
    store
        .put_magic_link(&MagicLink {
            token_hash: hash,
            email: email.trim().to_lowercase(),
            expires_at: (Utc::now() + Duration::minutes(15)).to_rfc3339(),
            used_at: None,
        })
        .await?;
    let verify_url = format!("{}/api/auth/magic-link/verify?token={raw}", cfg.api_public_url.trim_end_matches('/'));
    if let Some(key) = cfg.resend_api_key.clone() {
        let from = cfg.email_from.clone();
        let to = email.trim().to_string();
        tokio::task::spawn_blocking(move || send_resend_email(&key, &from, &to, &verify_url))
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))??;
    } else if cfg.local_mode {
        eprintln!("[local magic-link] {email} -> {verify_url}");
    } else {
        return Err(misconfigured("Email delivery"));
    }
    Ok(())
}

fn send_supabase_magic_link(sb_url: &str, anon_key: &str, email: &str, redirect_to: &str) -> Result<()> {
    let url = build_url(
        &format!("{}/auth/v1/otp", sb_url.trim_end_matches('/')),
        &[("redirect_to", redirect_to)],
    )?;
    let resp = ureq::post(&url)
        .header("apikey", anon_key)
        .header("Authorization", &format!("Bearer {anon_key}"))
        .send_json(json!({ "email": email, "create_user": true }))
        .map_err(|e| ShaleError::Engine(format!("Supabase magic link failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(ShaleError::Engine(format!("Supabase Auth error: {}", resp.status())));
    }
    Ok(())
}

pub async fn verify_supabase_token(cfg: &CloudConfig, access_token: &str) -> Result<(String, Option<String>, String)> {
    let sb_url = cfg.supabase_url.clone().ok_or_else(|| misconfigured("Supabase Auth"))?;
    let anon = cfg.supabase_anon_key.clone().ok_or_else(|| misconfigured("Supabase Auth"))?;
    let tok = access_token.to_string();
    tokio::task::spawn_blocking(move || {
        let url = format!("{}/auth/v1/user", sb_url.trim_end_matches('/'));
        let mut resp = ureq::get(&url)
            .header("apikey", &anon)
            .header("Authorization", &format!("Bearer {tok}"))
            .call()
            .map_err(|e| ShaleError::Engine(format!("Invalid Supabase session: {e}")))?;
        let user: JsonVal = resp.body_mut().read_json().map_err(|e| ShaleError::Engine(e.to_string()))?;
        let id = req_str(&user, "id")?.to_string();
        let email = req_str(&user, "email")?.to_string();
        let name = user
            .get("user_metadata")
            .and_then(|m| m.get("full_name").or_else(|| m.get("name")))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        Ok((email, name, id))
    })
    .await
    .map_err(|e| ShaleError::Engine(e.to_string()))?
}

fn send_resend_email(api_key: &str, from: &str, to: &str, verify_url: &str) -> Result<()> {
    let body = json!({
        "from": from,
        "to": [to],
        "subject": "Sign in to ShaleDB",
        "text": format!("Sign in to ShaleDB (link expires in 15 minutes):\n\n{verify_url}\n"),
    });
    let resp = ureq::post("https://api.resend.com/emails")
        .header("Authorization", &format!("Bearer {api_key}"))
        .send_json(&body)
        .map_err(|e| ShaleError::Engine(format!("Email send failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(ShaleError::Engine(format!("Email provider error: {}", resp.status())));
    }
    Ok(())
}

pub async fn start_connection_oauth(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    provider: &str,
) -> Result<String> {
    let state = crypto.random_token(24)?;
    let pkce = if provider == "dropbox" { Some(crypto.random_token(32)?) } else { None };
    store
        .put_oauth_state(&OAuthState {
            state: state.clone(),
            kind: "connect".into(),
            provider: provider.into(),
            workspace_id: Some(ws_id.into()),
            pkce_verifier: pkce.clone(),
            expires_at: (Utc::now() + Duration::minutes(10)).to_rfc3339(),
        })
        .await?;
    let redirect = format!(
        "{}/api/connections/{provider}/callback",
        cfg.api_public_url.trim_end_matches('/')
    );
    match provider {
        "gdrive" | "gcs" => {
            let cid = cfg.google_client_id.as_deref().ok_or_else(|| misconfigured("Google OAuth"))?;
            let scope = if provider == "gdrive" {
                "https://www.googleapis.com/auth/drive.readonly https://www.googleapis.com/auth/userinfo.email"
            } else {
                "https://www.googleapis.com/auth/devstorage.read_only https://www.googleapis.com/auth/userinfo.email"
            };
            build_url(
                "https://accounts.google.com/o/oauth2/v2/auth",
                &[
                    ("client_id", cid),
                    ("redirect_uri", &redirect),
                    ("response_type", "code"),
                    ("scope", scope),
                    ("access_type", "offline"),
                    ("prompt", "consent"),
                    ("state", &state),
                ],
            )
        }
        "dropbox" => {
            let cid = cfg.dropbox_client_id.as_deref().ok_or_else(|| misconfigured("Dropbox OAuth"))?;
            let challenge = pkce_s256(pkce.as_deref().unwrap_or_default());
            build_url(
                "https://www.dropbox.com/oauth2/authorize",
                &[
                    ("client_id", cid),
                    ("redirect_uri", &redirect),
                    ("response_type", "code"),
                    ("token_access_type", "offline"),
                    ("scope", "files.metadata.read files.content.read account_info.read"),
                    ("code_challenge", &challenge),
                    ("code_challenge_method", "S256"),
                    ("state", &state),
                ],
            )
        }
        _ => Err(ShaleError::Engine(format!("Unsupported connector: {provider}"))),
    }
}

pub async fn finish_connection_oauth(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    provider: &str,
    code: &str,
    state: &str,
    expected_ws_id: Option<&str>,
) -> Result<Connection> {
    let st = store
        .consume_oauth_state(state)
        .await?
        .filter(|s| s.kind == "connect" && s.provider == provider)
        .ok_or_else(|| ShaleError::Engine("Invalid or expired OAuth state".into()))?;
    let ws_id = st.workspace_id.ok_or_else(|| ShaleError::Engine("Missing workspace in OAuth state".into()))?;
    if let Some(exp_ws) = expected_ws_id
        && ws_id != exp_ws
    {
        return Err(ShaleError::Engine("OAuth state does not belong to the signed-in workspace".into()));
    }
    let redirect = format!(
        "{}/api/connections/{provider}/callback",
        cfg.api_public_url.trim_end_matches('/')
    );
    let cfg_c = cfg.clone();
    let prov = provider.to_string();
    let code_s = code.to_string();
    let verifier = st.pkce_verifier;
    let (label, access, refresh, exp) = tokio::task::spawn_blocking(move || {
        exchange_connector_code(&cfg_c, &prov, &code_s, &redirect, verifier.as_deref())
    })
    .await
    .map_err(|e| ShaleError::Engine(e.to_string()))??;

    let conn = Connection {
        id: crypto.random_id("conn")?,
        provider: provider.into(),
        status: "connected".into(),
        account_label: label,
        created_at: Utc::now().to_rfc3339(),
        workspace_id: ws_id,
        refresh_token_enc: refresh.as_deref().map(|r| crypto.encrypt(r)).transpose()?,
        access_token_enc: Some(crypto.encrypt(&access)?),
        expires_at: exp,
        role_arn: None,
        region: None,
    };
    store.upsert_connection(&conn).await
}

fn exchange_connector_code(
    cfg: &CloudConfig,
    provider: &str,
    code: &str,
    redirect: &str,
    verifier: Option<&str>,
) -> Result<(String, String, Option<String>, Option<String>)> {
    match provider {
        "gdrive" | "gcs" => {
            let cid = cfg.google_client_id.as_deref().ok_or_else(|| misconfigured("Google OAuth"))?;
            let sec = cfg.google_client_secret.as_deref().ok_or_else(|| misconfigured("Google OAuth"))?;
            let tok = http_post_form(
                "https://oauth2.googleapis.com/token",
                &[
                    ("code", code),
                    ("client_id", cid),
                    ("client_secret", sec),
                    ("redirect_uri", redirect),
                    ("grant_type", "authorization_code"),
                ],
                None,
            )?;
            let access = req_str(&tok, "access_token")?.to_string();
            let refresh = tok.get("refresh_token").and_then(|v| v.as_str()).map(str::to_string);
            let exp = expires_from_json(&tok);
            let info = http_get_json("https://openidconnect.googleapis.com/v1/userinfo", &access).ok();
            let label = info
                .as_ref()
                .and_then(|v| v.get("email").and_then(|e| e.as_str()))
                .unwrap_or(if provider == "gdrive" { "Google Drive" } else { "Google Cloud Storage" })
                .to_string();
            Ok((label, access, refresh, exp))
        }
        "dropbox" => {
            let cid = cfg.dropbox_client_id.as_deref().ok_or_else(|| misconfigured("Dropbox OAuth"))?;
            let sec = cfg.dropbox_client_secret.as_deref().ok_or_else(|| misconfigured("Dropbox OAuth"))?;
            let ver = verifier.ok_or_else(|| ShaleError::Engine("Missing PKCE verifier".into()))?;
            let tok = http_post_form(
                "https://api.dropboxapi.com/oauth2/token",
                &[
                    ("code", code),
                    ("grant_type", "authorization_code"),
                    ("client_id", cid),
                    ("client_secret", sec),
                    ("redirect_uri", redirect),
                    ("code_verifier", ver),
                ],
                None,
            )?;
            let access = req_str(&tok, "access_token")?.to_string();
            let refresh = tok.get("refresh_token").and_then(|v| v.as_str()).map(str::to_string);
            let exp = expires_from_json(&tok);
            let acct = http_post_json("https://api.dropboxapi.com/2/users/get_current_account", &access, json!(null)).ok();
            let label = acct
                .as_ref()
                .and_then(|v| v.get("email").and_then(|e| e.as_str()))
                .unwrap_or("Dropbox")
                .to_string();
            Ok((label, access, refresh, exp))
        }
        _ => Err(ShaleError::Engine(format!("Unsupported connector: {provider}"))),
    }
}

pub fn s3_setup_payload(cfg: &CloudConfig, external_id: &str) -> S3Setup {
    let aws_id = &cfg.aws_account_id;
    let trust = serde_json::to_string_pretty(&json!({
        "Version": "2012-10-17",
        "Statement": [{
            "Effect": "Allow",
            "Principal": { "AWS": format!("arn:aws:iam::{aws_id}:root") },
            "Action": "sts:AssumeRole",
            "Condition": { "StringEquals": { "sts:ExternalId": external_id } }
        }]
    }))
    .unwrap_or_default();
    let perms = serde_json::to_string_pretty(&json!({
        "Version": "2012-10-17",
        "Statement": [{
            "Effect": "Allow",
            "Action": ["s3:GetObject", "s3:ListBucket", "s3:ListAllMyBuckets"],
            "Resource": ["arn:aws:s3:::*"]
        }]
    }))
    .unwrap_or_default();
    S3Setup {
        external_id: external_id.into(),
        aws_account_id: aws_id.clone(),
        trust_policy: trust,
        permissions_policy: perms,
    }
}

pub async fn connect_s3_role(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    external_id: &str,
    role_arn: &str,
    region: &str,
) -> Result<Connection> {
    let ak = cfg.aws_access_key_id.clone().ok_or_else(|| misconfigured("AWS STS credentials"))?;
    let sk = cfg.aws_secret_access_key.clone().ok_or_else(|| misconfigured("AWS STS credentials"))?;
    let role = role_arn.trim().to_string();
    let reg = if region.trim().is_empty() { cfg.aws_region.clone() } else { region.trim().to_string() };
    let ext = external_id.to_string();
    tokio::task::spawn_blocking(move || sts_assume_role(&ak, &sk, &reg, &role, &ext))
        .await
        .map_err(|e| ShaleError::Engine(e.to_string()))?
        .map_err(|e| ShaleError::Engine(format!("Could not assume IAM role: {e}")))?;

    let label = role_arn.rsplit('/').next().unwrap_or(role_arn).to_string();
    let conn = Connection {
        id: crypto.random_id("conn")?,
        provider: "s3".into(),
        status: "connected".into(),
        account_label: format!("{label} ({})", if region.trim().is_empty() { &cfg.aws_region } else { region.trim() }),
        created_at: Utc::now().to_rfc3339(),
        workspace_id: ws_id.into(),
        refresh_token_enc: None,
        access_token_enc: None,
        expires_at: None,
        role_arn: Some(role_arn.trim().into()),
        region: Some(if region.trim().is_empty() { cfg.aws_region.clone() } else { region.trim().into() }),
    };
    store.upsert_connection(&conn).await
}

pub async fn revoke_connection_token(cfg: &CloudConfig, crypto: &Crypto, conn: &Connection) {
    let tok = conn
        .refresh_token_enc
        .as_deref()
        .or(conn.access_token_enc.as_deref())
        .and_then(|e| crypto.decrypt(e).ok());
    let Some(token) = tok else { return };
    let prov = conn.provider.clone();
    let _ = cfg;
    let _ = tokio::task::spawn_blocking(move || match prov.as_str() {
        "gdrive" | "gcs" => {
            let _ = ureq::post("https://oauth2.googleapis.com/revoke")
                .send_form([("token", token.as_str())]);
        }
        "dropbox" => {
            let _ = ureq::post("https://api.dropboxapi.com/2/auth/token/revoke")
                .header("Authorization", &format!("Bearer {token}"))
                .send_empty();
        }
        _ => {}
    })
    .await;
}

pub async fn fresh_cloud_auth(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    external_id: &str,
    providers: &[&str],
) -> Result<CloudAuth> {
    let conns = store.list_connections(ws_id).await?;
    let mut auth = CloudAuth::default();
    for prov in providers {
        let Some(conn) = conns.iter().find(|c| c.provider == *prov) else { continue };
        match *prov {
            "gdrive" => auth.gdrive_token = Some(fresh_oauth_token(cfg, store, crypto, conn).await?),
            "dropbox" => auth.dropbox_token = Some(fresh_oauth_token(cfg, store, crypto, conn).await?),
            "gcs" => auth.gcs_token = Some(fresh_oauth_token(cfg, store, crypto, conn).await?),
            "s3" => auth.s3_auth = Some(fresh_s3_auth(cfg, conn, external_id).await?),
            _ => {}
        }
    }
    Ok(auth)
}

async fn fresh_s3_auth(cfg: &CloudConfig, conn: &Connection, external_id: &str) -> Result<S3Auth> {
    let ak = cfg.aws_access_key_id.clone().ok_or_else(|| misconfigured("AWS STS credentials"))?;
    let sk = cfg.aws_secret_access_key.clone().ok_or_else(|| misconfigured("AWS STS credentials"))?;
    let role = conn.role_arn.clone().ok_or_else(|| ShaleError::Engine("S3 role ARN missing".into()))?;
    let reg = conn.region.clone().unwrap_or_else(|| cfg.aws_region.clone());
    let ext = external_id.to_string();
    tokio::task::spawn_blocking(move || sts_assume_role(&ak, &sk, &reg, &role, &ext))
        .await
        .map_err(|e| ShaleError::Engine(e.to_string()))?
}

async fn fresh_oauth_token(cfg: &CloudConfig, store: &CloudStore, crypto: &Crypto, conn: &Connection) -> Result<String> {
    let still_valid = conn
        .expires_at
        .as_deref()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t > Utc::now() + Duration::seconds(120))
        .unwrap_or(false);
    if still_valid && let Some(enc) = conn.access_token_enc.as_deref() {
        return crypto.decrypt(enc);
    }
    let Some(ref_enc) = conn.refresh_token_enc.as_deref() else {
        if let Some(enc) = conn.access_token_enc.as_deref() {
            return crypto.decrypt(enc);
        }
        return Err(ShaleError::Engine(format!("{} connection needs reconnect", conn.provider)));
    };
    let refresh = crypto.decrypt(ref_enc)?;
    let cfg_c = cfg.clone();
    let prov = conn.provider.clone();
    let refreshed = tokio::task::spawn_blocking(move || refresh_oauth(&cfg_c, &prov, &refresh))
        .await
        .map_err(|e| ShaleError::Engine(e.to_string()))?;
    match refreshed {
        Ok((access, exp)) => {
            let enc = crypto.encrypt(&access)?;
            store
                .update_connection_tokens(&conn.workspace_id, &conn.id, Some(&enc), exp.as_deref(), "connected")
                .await?;
            Ok(access)
        }
        Err(e) => {
            let _ = store.update_connection_tokens(&conn.workspace_id, &conn.id, None, None, "error").await;
            Err(ShaleError::Engine(format!("{} connection expired — reconnect in Connections ({e})", conn.provider)))
        }
    }
}

fn refresh_oauth(cfg: &CloudConfig, provider: &str, refresh: &str) -> Result<(String, Option<String>)> {
    let (url, cid, sec) = match provider {
        "gdrive" | "gcs" => (
            "https://oauth2.googleapis.com/token",
            cfg.google_client_id.as_deref().ok_or_else(|| misconfigured("Google OAuth"))?,
            cfg.google_client_secret.as_deref().ok_or_else(|| misconfigured("Google OAuth"))?,
        ),
        "dropbox" => (
            "https://api.dropboxapi.com/oauth2/token",
            cfg.dropbox_client_id.as_deref().ok_or_else(|| misconfigured("Dropbox OAuth"))?,
            cfg.dropbox_client_secret.as_deref().ok_or_else(|| misconfigured("Dropbox OAuth"))?,
        ),
        _ => return Err(ShaleError::Engine(format!("Cannot refresh {provider}"))),
    };
    let tok = http_post_form(
        url,
        &[
            ("client_id", cid),
            ("client_secret", sec),
            ("refresh_token", refresh),
            ("grant_type", "refresh_token"),
        ],
        None,
    )?;
    let access = req_str(&tok, "access_token")?.to_string();
    Ok((access, expires_from_json(&tok)))
}

pub async fn browse_connection(
    cfg: &CloudConfig,
    store: &CloudStore,
    crypto: &Crypto,
    ws_id: &str,
    external_id: &str,
    conn_id: &str,
    parent: Option<&str>,
) -> Result<Vec<BrowseItem>> {
    if conn_id == "local" && cfg.local_mode {
        let root = parent.filter(|s| !s.trim().is_empty()).unwrap_or(".").to_string();
        return tokio::task::spawn_blocking(move || browse_local_fs(&root))
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
    }
    let conn = store
        .get_connection(ws_id, conn_id)
        .await?
        .ok_or_else(|| ShaleError::Engine("Connection not found".into()))?;
    match conn.provider.as_str() {
        "gdrive" => {
            let tok = fresh_oauth_token(cfg, store, crypto, &conn).await?;
            let p = parent.map(str::to_string);
            tokio::task::spawn_blocking(move || browse_gdrive(&tok, p.as_deref()))
                .await
                .map_err(|e| ShaleError::Engine(e.to_string()))?
        }
        "dropbox" => {
            let tok = fresh_oauth_token(cfg, store, crypto, &conn).await?;
            let p = parent.map(str::to_string);
            tokio::task::spawn_blocking(move || browse_dropbox(&tok, p.as_deref()))
                .await
                .map_err(|e| ShaleError::Engine(e.to_string()))?
        }
        "gcs" => {
            let tok = fresh_oauth_token(cfg, store, crypto, &conn).await?;
            let p = parent.map(str::to_string);
            tokio::task::spawn_blocking(move || browse_gcs(&tok, p.as_deref()))
                .await
                .map_err(|e| ShaleError::Engine(e.to_string()))?
        }
        "s3" => {
            let s3 = fresh_s3_auth(cfg, &conn, external_id).await?;
            let p = parent.map(str::to_string);
            let entries = tokio::task::spawn_blocking(move || browse_s3(&s3, p.as_deref()))
                .await
                .map_err(|e| ShaleError::Engine(e.to_string()))??;
            Ok(entries
                .into_iter()
                .map(|e| BrowseItem { id: e.id, name: e.name, uri: e.uri, has_children: e.has_children })
                .collect())
        }
        p => Err(ShaleError::Engine(format!("Unsupported provider: {p}"))),
    }
}

fn browse_gdrive(token: &str, parent: Option<&str>) -> Result<Vec<BrowseItem>> {
    let pid = parent.filter(|s| !s.is_empty()).unwrap_or("root");
    let q = format!("'{}' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false", pid.replace('\'', "\\'"));
    let url = build_url(
        "https://www.googleapis.com/drive/v3/files",
        &[
            ("q", &q),
            ("fields", "files(id,name)"),
            ("orderBy", "name"),
            ("pageSize", "100"),
            ("supportsAllDrives", "true"),
            ("includeItemsFromAllDrives", "true"),
        ],
    )?;
    let data = http_get_json(&url, token)?;
    let files = data.get("files").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    Ok(files
        .into_iter()
        .filter_map(|f| {
            let id = f.get("id")?.as_str()?.to_string();
            let name = f.get("name")?.as_str()?.to_string();
            Some(BrowseItem { uri: format!("gdrive://{id}"), id, name, has_children: true })
        })
        .collect())
}

fn browse_dropbox(token: &str, parent: Option<&str>) -> Result<Vec<BrowseItem>> {
    let path = match parent.map(|s| s.trim_matches('/')) {
        None | Some("") => String::new(),
        Some(p) => format!("/{p}"),
    };
    let data = http_post_json(
        "https://api.dropboxapi.com/2/files/list_folder",
        token,
        json!({ "path": path, "recursive": false }),
    )?;
    let entries = data.get("entries").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    Ok(entries
        .into_iter()
        .filter(|e| e.get(".tag").and_then(|v| v.as_str()) == Some("folder"))
        .filter_map(|e| {
            let name = e.get("name")?.as_str()?.to_string();
            let disp = e.get("path_display")?.as_str()?;
            let clean = disp.trim_start_matches('/');
            Some(BrowseItem {
                id: clean.into(),
                name,
                uri: format!("dropbox:///{clean}"),
                has_children: true,
            })
        })
        .collect())
}

fn browse_gcs(token: &str, parent: Option<&str>) -> Result<Vec<BrowseItem>> {
    let clean = parent.unwrap_or("").trim_start_matches("gs://").trim_matches('/');
    if clean.is_empty() {
        let project = gcs_project_hint();
        let mut items = Vec::new();
        if let Some(proj) = project {
            let url = build_url("https://storage.googleapis.com/storage/v1/b", &[("project", &proj), ("maxResults", "100")])?;
            if let Ok(data) = http_get_json(&url, token) {
                for b in data.get("items").and_then(|v| v.as_array()).into_iter().flatten() {
                    if let Some(name) = b.get("name").and_then(|v| v.as_str()) {
                        items.push(BrowseItem {
                            id: name.into(),
                            name: name.into(),
                            uri: format!("gs://{name}/"),
                            has_children: true,
                        });
                    }
                }
            }
        }
        return Ok(items);
    }
    let (bucket, prefix) = match clean.split_once('/') {
        Some((b, p)) => (b, format!("{}/", p.trim_matches('/'))),
        None => (clean, String::new()),
    };
    let url = build_url(
        &format!("https://storage.googleapis.com/storage/v1/b/{bucket}/o"),
        &[("prefix", &prefix), ("delimiter", "/"), ("maxResults", "200")],
    )?;
    let data = http_get_json(&url, token)?;
    Ok(data
        .get("prefixes")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str())
        .map(|pfx| {
            let trimmed = pfx.trim_end_matches('/');
            let name = trimmed.rsplit('/').next().unwrap_or(trimmed).to_string();
            let id = format!("{bucket}/{trimmed}");
            BrowseItem { uri: format!("gs://{bucket}/{pfx}"), id, name, has_children: true }
        })
        .collect())
}

fn gcs_project_hint() -> Option<String> {
    std::env::var("GCS_PROJECT_ID").ok().filter(|s| !s.trim().is_empty())
}

fn browse_local_fs(root: &str) -> Result<Vec<BrowseItem>> {
    let base = std::fs::canonicalize(root).unwrap_or_else(|_| std::path::PathBuf::from(root));
    let mut dirs = Vec::new();
    for entry in std::fs::read_dir(&base)? {
        let Ok(ent) = entry else { continue };
        let path = ent.path();
        if !path.is_dir() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        let s = path.to_string_lossy().to_string();
        dirs.push(BrowseItem { id: s.clone(), name, uri: s, has_children: true });
    }
    dirs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(dirs)
}

fn build_url(base: &str, params: &[(&str, &str)]) -> Result<String> {
    let mut url = Url::parse(base).map_err(|e| ShaleError::Engine(e.to_string()))?;
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in params {
            q.append_pair(k, v);
        }
    }
    Ok(url.to_string())
}

fn http_get_json(url: &str, bearer: &str) -> Result<JsonVal> {
    let mut resp = ureq::get(url)
        .header("Authorization", &format!("Bearer {bearer}"))
        .call()
        .map_err(|e| ShaleError::Engine(format!("HTTP error: {e}")))?;
    resp.body_mut().read_json().map_err(|e| ShaleError::Engine(e.to_string()))
}

fn http_get_json_ua(url: &str, bearer: &str) -> Result<JsonVal> {
    let mut resp = ureq::get(url)
        .header("Authorization", &format!("Bearer {bearer}"))
        .header("User-Agent", "shaledb-cloud")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| ShaleError::Engine(format!("GitHub HTTP error: {e}")))?;
    resp.body_mut().read_json().map_err(|e| ShaleError::Engine(e.to_string()))
}

fn http_post_json(url: &str, bearer: &str, body: JsonVal) -> Result<JsonVal> {
    let mut resp = ureq::post(url)
        .header("Authorization", &format!("Bearer {bearer}"))
        .send_json(&body)
        .map_err(|e| ShaleError::Engine(format!("HTTP POST error: {e}")))?;
    resp.body_mut().read_json().map_err(|e| ShaleError::Engine(e.to_string()))
}

fn http_post_form(url: &str, form: &[(&str, &str)], accept: Option<&str>) -> Result<JsonVal> {
    let mut req = ureq::post(url);
    if let Some(a) = accept {
        req = req.header("Accept", a);
    }
    let mut resp = req
        .send_form(form.iter().copied())
        .map_err(|e| ShaleError::Engine(format!("OAuth exchange failed: {e}")))?;
    resp.body_mut().read_json().map_err(|e| ShaleError::Engine(e.to_string()))
}

fn req_str<'a>(val: &'a JsonVal, key: &str) -> Result<&'a str> {
    val.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| ShaleError::Engine(format!("Missing field `{key}` in OAuth response")))
}

fn expires_from_json(tok: &JsonVal) -> Option<String> {
    tok.get("expires_in")
        .and_then(|v| v.as_i64())
        .map(|s| (Utc::now() + Duration::seconds(s)).to_rfc3339())
}

fn misconfigured(what: &str) -> ShaleError {
    ShaleError::Engine(format!("{what} is not configured on this server"))
}
