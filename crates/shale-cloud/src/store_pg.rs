use crate::models::{
    BillingUsage, Connection, Destination, MagicLink, Me, OAuthState, QuarantineItem, SavedQuery,
    Source, SyncSummary, User, Workspace,
};
use chrono::Utc;
use shale_types::{Result, ShaleError};
use tokio::sync::Mutex;
use tokio_postgres::{Client, NoTls};

const MIGRATIONS: &str = r#"
CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY,
  email TEXT UNIQUE NOT NULL,
  name TEXT,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS auth_identities (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL,
  provider TEXT NOT NULL,
  subject TEXT NOT NULL,
  UNIQUE(provider, subject)
);
CREATE TABLE IF NOT EXISTS sessions (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL,
  workspace_id TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS magic_links (
  token_hash TEXT PRIMARY KEY,
  email TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  used_at TEXT
);
CREATE TABLE IF NOT EXISTS oauth_states (
  state TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  provider TEXT NOT NULL,
  workspace_id TEXT,
  pkce_verifier TEXT,
  expires_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS workspaces (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  plan TEXT NOT NULL,
  stripe_customer_id TEXT,
  stripe_subscription_id TEXT,
  current_period_end TEXT,
  cancel_at_period_end BOOLEAN NOT NULL DEFAULT FALSE,
  s3_external_id TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS memberships (
  workspace_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  role TEXT NOT NULL,
  PRIMARY KEY(workspace_id, user_id)
);
CREATE TABLE IF NOT EXISTS cloud_connections (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL,
  provider TEXT NOT NULL,
  account_email_or_label TEXT NOT NULL,
  refresh_token_enc TEXT,
  access_token_enc TEXT,
  expires_at TEXT,
  role_arn TEXT,
  region TEXT,
  status TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sources (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL,
  connection_id TEXT NOT NULL,
  provider TEXT NOT NULL,
  name TEXT NOT NULL,
  uri TEXT NOT NULL,
  include_subfolders BOOLEAN NOT NULL,
  schedule TEXT NOT NULL,
  file_count BIGINT NOT NULL DEFAULT 0,
  quarantined_count BIGINT NOT NULL DEFAULT 0,
  last_sync_at TEXT,
  status TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS saved_queries (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL,
  name TEXT NOT NULL,
  query TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS destinations (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL,
  saved_query_id TEXT NOT NULL,
  saved_query_name TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL,
  target_label TEXT NOT NULL,
  connection_string_enc TEXT NOT NULL,
  table_name TEXT NOT NULL,
  mode TEXT NOT NULL,
  schedule TEXT NOT NULL,
  last_run_at TEXT,
  last_result TEXT,
  status TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS quarantine (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL,
  source_id TEXT NOT NULL,
  file TEXT NOT NULL,
  source_uri TEXT NOT NULL,
  reason TEXT NOT NULL,
  seen_at TEXT NOT NULL,
  resolved_at TEXT
);
CREATE TABLE IF NOT EXISTS usage_events (
  workspace_id TEXT NOT NULL,
  kind TEXT NOT NULL,
  count BIGINT NOT NULL,
  at TEXT NOT NULL
);
"#;

pub struct PgStore {
    dsn: String,
    client: Mutex<Option<Client>>,
}

impl PgStore {
    pub async fn connect(dsn: String) -> Result<Self> {
        let store = Self { dsn, client: Mutex::new(None) };
        let guard = store.client().await?;
        guard
            .as_ref()
            .unwrap()
            .batch_execute(MIGRATIONS)
            .await
            .map_err(|e| ShaleError::Engine(format!("pg migrate: {e}")))?;
        drop(guard);
        Ok(store)
    }

    async fn client(&self) -> Result<tokio::sync::MutexGuard<'_, Option<Client>>> {
        let mut guard = self.client.lock().await;
        let need_conn = match guard.as_ref() {
            Some(c) => c.is_closed(),
            None => true,
        };
        if need_conn {
            let (c, conn) = tokio_postgres::connect(&self.dsn, NoTls)
                .await
                .map_err(|e| ShaleError::Engine(format!("control-plane pg connect: {e}")))?;
            tokio::spawn(async move {
                let _ = conn.await;
            });
            *guard = Some(c);
        }
        Ok(guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_user_identity(
        &self,
        user_id: &str,
        ws_id: &str,
        ext_id: &str,
        ident_id: &str,
        email: &str,
        name: Option<&str>,
        provider: &str,
        subject: &str,
    ) -> Result<(User, Workspace)> {
        let guard = self.client().await?;
        let c = guard.as_ref().unwrap();
        let now = Utc::now().to_rfc3339();

        let existing = c
            .query_opt("SELECT id, email, name FROM users WHERE email = $1", &[&email])
            .await
            .map_err(pg_err)?;

        let uid = if let Some(row) = existing {
            row.get::<_, String>(0)
        } else {
            c.execute(
                "INSERT INTO users (id, email, name, created_at) VALUES ($1, $2, $3, $4)",
                &[&user_id, &email, &name, &now],
            )
            .await
            .map_err(pg_err)?;
            let ws_name = email.split('@').nth(1).unwrap_or("Workspace").to_string();
            c.execute(
                "INSERT INTO workspaces (id, name, plan, s3_external_id, created_at) VALUES ($1, $2, 'none', $3, $4)",
                &[&ws_id, &ws_name, &ext_id, &now],
            )
            .await
            .map_err(pg_err)?;
            c.execute(
                "INSERT INTO memberships (workspace_id, user_id, role) VALUES ($1, $2, 'owner')",
                &[&ws_id, &user_id],
            )
            .await
            .map_err(pg_err)?;
            user_id.to_string()
        };

        let _ = c
            .execute(
                "INSERT INTO auth_identities (id, user_id, provider, subject) VALUES ($1, $2, $3, $4) ON CONFLICT (provider, subject) DO NOTHING",
                &[&ident_id, &uid, &provider, &subject],
            )
            .await;

        let urow = c
            .query_one("SELECT id, email, name FROM users WHERE id = $1", &[&uid])
            .await
            .map_err(pg_err)?;
        let wrow = c
            .query_one(
                "SELECT w.id, w.name, w.plan, w.stripe_customer_id, w.stripe_subscription_id, w.current_period_end, w.cancel_at_period_end, w.s3_external_id
                 FROM workspaces w JOIN memberships m ON m.workspace_id = w.id WHERE m.user_id = $1 LIMIT 1",
                &[&uid],
            )
            .await
            .map_err(pg_err)?;

        Ok((map_user(&urow), map_workspace(&wrow)))
    }

    pub async fn create_session(&self, id_hash: &str, user_id: &str, ws_id: &str, expires_at: &str) -> Result<()> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO sessions (id, user_id, workspace_id, expires_at, created_at) VALUES ($1, $2, $3, $4, $5)",
                &[&id_hash, &user_id, &ws_id, &expires_at, &now],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn get_session_me(&self, id_hash: &str) -> Result<Option<Me>> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt(
                "SELECT u.id, u.email, u.name, w.id, w.name, w.plan, w.stripe_customer_id, w.stripe_subscription_id, w.current_period_end, w.cancel_at_period_end, w.s3_external_id
                 FROM sessions s JOIN users u ON u.id = s.user_id JOIN workspaces w ON w.id = s.workspace_id
                 WHERE s.id = $1 AND s.expires_at > $2",
                &[&id_hash, &now],
            )
            .await
            .map_err(pg_err)?;
        Ok(row.map(|r| Me {
            user: User { id: r.get(0), email: r.get(1), name: r.get(2) },
            workspace: Workspace {
                id: r.get(3),
                name: r.get(4),
                plan: r.get(5),
                stripe_customer_id: r.get(6),
                stripe_subscription_id: r.get(7),
                current_period_end: r.get(8),
                cancel_at_period_end: r.get(9),
                s3_external_id: r.get(10),
            },
        }))
    }

    pub async fn delete_session(&self, id_hash: &str) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute("DELETE FROM sessions WHERE id = $1", &[&id_hash])
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn put_magic_link(&self, link: &MagicLink) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO magic_links (token_hash, email, expires_at, used_at) VALUES ($1, $2, $3, NULL)",
                &[&link.token_hash, &link.email, &link.expires_at],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn consume_magic_link(&self, token_hash: &str) -> Result<Option<String>> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt(
                "UPDATE magic_links SET used_at = $2 WHERE token_hash = $1 AND used_at IS NULL AND expires_at > $2 RETURNING email",
                &[&token_hash, &now],
            )
            .await
            .map_err(pg_err)?;
        Ok(row.map(|r| r.get(0)))
    }

    pub async fn put_oauth_state(&self, st: &OAuthState) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO oauth_states (state, kind, provider, workspace_id, pkce_verifier, expires_at) VALUES ($1, $2, $3, $4, $5, $6)",
                &[&st.state, &st.kind, &st.provider, &st.workspace_id, &st.pkce_verifier, &st.expires_at],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn consume_oauth_state(&self, state: &str) -> Result<Option<OAuthState>> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt(
                "DELETE FROM oauth_states WHERE state = $1 AND expires_at > $2 RETURNING state, kind, provider, workspace_id, pkce_verifier, expires_at",
                &[&state, &now],
            )
            .await
            .map_err(pg_err)?;
        Ok(row.map(|r| OAuthState {
            state: r.get(0),
            kind: r.get(1),
            provider: r.get(2),
            workspace_id: r.get(3),
            pkce_verifier: r.get(4),
            expires_at: r.get(5),
        }))
    }

    pub async fn set_workspace_stripe_customer(&self, ws_id: &str, cust_id: &str) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute("UPDATE workspaces SET stripe_customer_id = $2 WHERE id = $1", &[&ws_id, &cust_id])
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn update_workspace_billing(
        &self,
        ws_id: &str,
        plan: &str,
        sub_id: Option<&str>,
        period_end: Option<&str>,
        cancel_at_end: bool,
    ) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute(
                "UPDATE workspaces SET plan = $2, stripe_subscription_id = COALESCE($3, stripe_subscription_id), current_period_end = $4, cancel_at_period_end = $5 WHERE id = $1",
                &[&ws_id, &plan, &sub_id, &period_end, &cancel_at_end],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn find_workspace_id_by_customer(&self, cust_id: &str) -> Result<Option<String>> {
        let guard = self.client().await?;
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt("SELECT id FROM workspaces WHERE stripe_customer_id = $1", &[&cust_id])
            .await
            .map_err(pg_err)?;
        Ok(row.map(|r| r.get(0)))
    }

    pub async fn list_connections(&self, ws_id: &str) -> Result<Vec<Connection>> {
        let guard = self.client().await?;
        let rows = guard
            .as_ref()
            .unwrap()
            .query(
                "SELECT id, workspace_id, provider, account_email_or_label, refresh_token_enc, access_token_enc, expires_at, role_arn, region, status, created_at
                 FROM cloud_connections WHERE workspace_id = $1 ORDER BY created_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        Ok(rows.iter().map(map_conn).collect())
    }

    pub async fn get_connection(&self, ws_id: &str, id: &str) -> Result<Option<Connection>> {
        let guard = self.client().await?;
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt(
                "SELECT id, workspace_id, provider, account_email_or_label, refresh_token_enc, access_token_enc, expires_at, role_arn, region, status, created_at
                 FROM cloud_connections WHERE workspace_id = $1 AND id = $2",
                &[&ws_id, &id],
            )
            .await
            .map_err(pg_err)?;
        Ok(row.as_ref().map(map_conn))
    }

    pub async fn upsert_connection(&self, conn: &Connection) -> Result<Connection> {
        let guard = self.client().await?;
        let c = guard.as_ref().unwrap();
        c.execute(
            "DELETE FROM cloud_connections WHERE workspace_id = $1 AND provider = $2",
            &[&conn.workspace_id, &conn.provider],
        )
        .await
        .map_err(pg_err)?;
        c.execute(
            "INSERT INTO cloud_connections (id, workspace_id, provider, account_email_or_label, refresh_token_enc, access_token_enc, expires_at, role_arn, region, status, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            &[
                &conn.id,
                &conn.workspace_id,
                &conn.provider,
                &conn.account_label,
                &conn.refresh_token_enc,
                &conn.access_token_enc,
                &conn.expires_at,
                &conn.role_arn,
                &conn.region,
                &conn.status,
                &conn.created_at,
            ],
        )
        .await
        .map_err(pg_err)?;
        Ok(conn.clone())
    }

    pub async fn update_connection_tokens(
        &self,
        id: &str,
        access_enc: Option<&str>,
        expires_at: Option<&str>,
        status: &str,
    ) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute(
                "UPDATE cloud_connections SET access_token_enc = COALESCE($2, access_token_enc), expires_at = COALESCE($3, expires_at), status = $4 WHERE id = $1",
                &[&id, &access_enc, &expires_at, &status],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn delete_connection(&self, ws_id: &str, id: &str) -> Result<Vec<Source>> {
        let guard = self.client().await?;
        let c = guard.as_ref().unwrap();
        let src_rows = c
            .query(
                "SELECT id, connection_id, provider, name, uri, include_subfolders, schedule, file_count, quarantined_count, last_sync_at, status FROM sources WHERE workspace_id = $1 AND connection_id = $2",
                &[&ws_id, &id],
            )
            .await
            .map_err(pg_err)?;
        let removed: Vec<Source> = src_rows.iter().map(map_source).collect();
        c.execute("DELETE FROM quarantine WHERE workspace_id = $1 AND source_id IN (SELECT id FROM sources WHERE workspace_id = $1 AND connection_id = $2)", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        c.execute("DELETE FROM sources WHERE workspace_id = $1 AND connection_id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        c.execute("DELETE FROM cloud_connections WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        Ok(removed)
    }

    pub async fn list_sources(&self, ws_id: &str) -> Result<Vec<Source>> {
        let guard = self.client().await?;
        let rows = guard
            .as_ref()
            .unwrap()
            .query(
                "SELECT id, connection_id, provider, name, uri, include_subfolders, schedule, file_count, quarantined_count, last_sync_at, status
                 FROM sources WHERE workspace_id = $1 ORDER BY created_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        Ok(rows.iter().map(map_source).collect())
    }

    pub async fn add_source(&self, ws_id: &str, s: &Source) -> Result<Source> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO sources (id, workspace_id, connection_id, provider, name, uri, include_subfolders, schedule, file_count, quarantined_count, last_sync_at, status, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
                &[&s.id, &ws_id, &s.connection_id, &s.provider, &s.name, &s.uri, &s.include_subfolders, &s.schedule, &s.file_count, &s.quarantined_count, &s.last_sync_at, &s.status, &now],
            )
            .await
            .map_err(pg_err)?;
        Ok(s.clone())
    }

    pub async fn update_source_sync(&self, id: &str, file_count: i64, quar_count: i64, last_sync_at: &str, status: &str) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute(
                "UPDATE sources SET file_count = $2, quarantined_count = $3, last_sync_at = $4, status = $5 WHERE id = $1",
                &[&id, &file_count, &quar_count, &last_sync_at, &status],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn delete_source(&self, ws_id: &str, id: &str) -> Result<bool> {
        let guard = self.client().await?;
        let c = guard.as_ref().unwrap();
        c.execute("DELETE FROM quarantine WHERE workspace_id = $1 AND source_id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        let n = c
            .execute("DELETE FROM sources WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        Ok(n > 0)
    }

    pub async fn list_saved_queries(&self, ws_id: &str) -> Result<Vec<SavedQuery>> {
        let guard = self.client().await?;
        let rows = guard
            .as_ref()
            .unwrap()
            .query("SELECT id, name, query, updated_at FROM saved_queries WHERE workspace_id = $1 ORDER BY updated_at DESC", &[&ws_id])
            .await
            .map_err(pg_err)?;
        Ok(rows.iter().map(|r| SavedQuery { id: r.get(0), name: r.get(1), query: r.get(2), updated_at: r.get(3) }).collect())
    }

    pub async fn save_query(&self, ws_id: &str, q: &SavedQuery) -> Result<SavedQuery> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO saved_queries (id, workspace_id, name, query, updated_at) VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, query = EXCLUDED.query, updated_at = EXCLUDED.updated_at",
                &[&q.id, &ws_id, &q.name, &q.query, &q.updated_at],
            )
            .await
            .map_err(pg_err)?;
        Ok(q.clone())
    }

    pub async fn get_saved_query(&self, ws_id: &str, id: &str) -> Result<Option<SavedQuery>> {
        let guard = self.client().await?;
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt("SELECT id, name, query, updated_at FROM saved_queries WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        Ok(row.map(|r| SavedQuery { id: r.get(0), name: r.get(1), query: r.get(2), updated_at: r.get(3) }))
    }

    pub async fn list_quarantine(&self, ws_id: &str) -> Result<Vec<QuarantineItem>> {
        let guard = self.client().await?;
        let rows = guard
            .as_ref()
            .unwrap()
            .query(
                "SELECT id, source_id, file, source_uri, reason, seen_at FROM quarantine WHERE workspace_id = $1 AND resolved_at IS NULL ORDER BY seen_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        Ok(rows.iter().map(map_quar).collect())
    }

    pub async fn get_quarantine(&self, ws_id: &str, id: &str) -> Result<Option<QuarantineItem>> {
        let guard = self.client().await?;
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt("SELECT id, source_id, file, source_uri, reason, seen_at FROM quarantine WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        Ok(row.as_ref().map(map_quar))
    }

    pub async fn add_quarantine(&self, ws_id: &str, item: &QuarantineItem) -> Result<()> {
        let guard = self.client().await?;
        let c = guard.as_ref().unwrap();
        c.execute(
            "DELETE FROM quarantine WHERE workspace_id = $1 AND source_uri = $2 AND resolved_at IS NULL",
            &[&ws_id, &item.source_uri],
        )
        .await
        .map_err(pg_err)?;
        c.execute(
            "INSERT INTO quarantine (id, workspace_id, source_id, file, source_uri, reason, seen_at, resolved_at) VALUES ($1, $2, $3, $4, $5, $6, $7, NULL)",
            &[&item.id, &ws_id, &item.source_id, &item.file, &item.source_uri, &item.reason, &item.seen_at],
        )
        .await
        .map_err(pg_err)?;
        Ok(())
    }

    pub async fn resolve_quarantine(&self, ws_id: &str, id: &str) -> Result<()> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        guard
            .as_ref()
            .unwrap()
            .execute("UPDATE quarantine SET resolved_at = $3 WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id, &now])
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn resolve_quarantine_for_source(&self, ws_id: &str, source_id: &str) -> Result<()> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        guard
            .as_ref()
            .unwrap()
            .execute("UPDATE quarantine SET resolved_at = $3 WHERE workspace_id = $1 AND source_id = $2 AND resolved_at IS NULL", &[&ws_id, &source_id, &now])
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn list_destinations(&self, ws_id: &str) -> Result<Vec<Destination>> {
        let guard = self.client().await?;
        let rows = guard
            .as_ref()
            .unwrap()
            .query(
                "SELECT id, kind, target_label, saved_query_id, saved_query_name, mode, schedule, last_run_at, last_result, status, connection_string_enc, table_name
                 FROM destinations WHERE workspace_id = $1 ORDER BY created_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        Ok(rows.iter().map(map_dest).collect())
    }

    pub async fn get_destination(&self, ws_id: &str, id: &str) -> Result<Option<Destination>> {
        let guard = self.client().await?;
        let row = guard
            .as_ref()
            .unwrap()
            .query_opt(
                "SELECT id, kind, target_label, saved_query_id, saved_query_name, mode, schedule, last_run_at, last_result, status, connection_string_enc, table_name
                 FROM destinations WHERE workspace_id = $1 AND id = $2",
                &[&ws_id, &id],
            )
            .await
            .map_err(pg_err)?;
        Ok(row.as_ref().map(map_dest))
    }

    pub async fn create_destination(&self, ws_id: &str, d: &Destination) -> Result<Destination> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO destinations (id, workspace_id, saved_query_id, saved_query_name, kind, target_label, connection_string_enc, table_name, mode, schedule, last_run_at, last_result, status, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
                &[&d.id, &ws_id, &d.saved_query_id, &d.saved_query_name, &d.kind, &d.label, &d.connection_string_enc, &d.table_name, &d.mode, &d.schedule, &d.last_run_at, &d.last_result, &d.status, &now],
            )
            .await
            .map_err(pg_err)?;
        Ok(d.clone())
    }

    pub async fn update_destination_run(&self, id: &str, last_run_at: &str, last_result: &str, status: &str) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute(
                "UPDATE destinations SET last_run_at = $2, last_result = $3, status = $4 WHERE id = $1",
                &[&id, &last_run_at, &last_result, &status],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn delete_destination(&self, ws_id: &str, id: &str) -> Result<()> {
        let guard = self.client().await?;
        guard
            .as_ref()
            .unwrap()
            .execute("DELETE FROM destinations WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn record_usage(&self, ws_id: &str, kind: &str, count: i64) -> Result<()> {
        let guard = self.client().await?;
        let now = Utc::now().to_rfc3339();
        guard
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO usage_events (workspace_id, kind, count, at) VALUES ($1, $2, $3, $4)",
                &[&ws_id, &kind, &count, &now],
            )
            .await
            .map_err(pg_err)?;
        Ok(())
    }

    pub async fn get_billing_usage(&self, ws_id: &str) -> Result<BillingUsage> {
        let guard = self.client().await?;
        let c = guard.as_ref().unwrap();
        let month_prefix = Utc::now().format("%Y-%m-").to_string() + "%";
        let files: i64 = c
            .query_one("SELECT COALESCE(SUM(count), 0)::BIGINT FROM usage_events WHERE workspace_id = $1 AND kind = 'file_processed' AND at LIKE $2", &[&ws_id, &month_prefix])
            .await
            .map_err(pg_err)?
            .get(0);
        let queries: i64 = c
            .query_one("SELECT COALESCE(SUM(count), 0)::BIGINT FROM usage_events WHERE workspace_id = $1 AND kind = 'query' AND at LIKE $2", &[&ws_id, &month_prefix])
            .await
            .map_err(pg_err)?
            .get(0);
        let sources: i64 = c
            .query_one("SELECT COUNT(*)::BIGINT FROM sources WHERE workspace_id = $1", &[&ws_id])
            .await
            .map_err(pg_err)?
            .get(0);
        let members: i64 = c
            .query_one("SELECT COUNT(*)::BIGINT FROM memberships WHERE workspace_id = $1", &[&ws_id])
            .await
            .map_err(pg_err)?
            .get(0);
        Ok(BillingUsage { files_processed: files, queries_run: queries, sources, members })
    }

    pub async fn get_sync_summary(&self, ws_id: &str) -> Result<SyncSummary> {
        let sources = self.list_sources(ws_id).await?;
        let quarantine = self.list_quarantine(ws_id).await?;
        let files_synced = sources.iter().map(|s| s.file_count).sum();
        let last_run_at = sources.iter().filter_map(|s| s.last_sync_at.clone()).max();
        Ok(SyncSummary {
            files_synced,
            source_count: sources.len() as i64,
            quarantined: quarantine.len() as i64,
            last_run_at,
            next_run_at: Some((Utc::now() + chrono::Duration::hours(1)).to_rfc3339()),
        })
    }

    pub async fn list_all_workspace_ids(&self) -> Result<Vec<(String, String)>> {
        let guard = self.client().await?;
        let rows = guard
            .as_ref()
            .unwrap()
            .query("SELECT id, s3_external_id FROM workspaces WHERE plan != 'none'", &[])
            .await
            .map_err(pg_err)?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }
}

fn pg_err(e: tokio_postgres::Error) -> ShaleError {
    ShaleError::Engine(format!("control-plane db: {e}"))
}

fn map_user(r: &tokio_postgres::Row) -> User {
    User { id: r.get(0), email: r.get(1), name: r.get(2) }
}

fn map_workspace(r: &tokio_postgres::Row) -> Workspace {
    Workspace {
        id: r.get(0),
        name: r.get(1),
        plan: r.get(2),
        stripe_customer_id: r.get(3),
        stripe_subscription_id: r.get(4),
        current_period_end: r.get(5),
        cancel_at_period_end: r.get(6),
        s3_external_id: r.get(7),
    }
}

fn map_conn(r: &tokio_postgres::Row) -> Connection {
    Connection {
        id: r.get(0),
        workspace_id: r.get(1),
        provider: r.get(2),
        account_label: r.get(3),
        refresh_token_enc: r.get(4),
        access_token_enc: r.get(5),
        expires_at: r.get(6),
        role_arn: r.get(7),
        region: r.get(8),
        status: r.get(9),
        created_at: r.get(10),
    }
}

fn map_source(r: &tokio_postgres::Row) -> Source {
    Source {
        id: r.get(0),
        connection_id: r.get(1),
        provider: r.get(2),
        name: r.get(3),
        uri: r.get(4),
        include_subfolders: r.get(5),
        schedule: r.get(6),
        file_count: r.get(7),
        quarantined_count: r.get(8),
        last_sync_at: r.get(9),
        status: r.get(10),
    }
}

fn map_quar(r: &tokio_postgres::Row) -> QuarantineItem {
    QuarantineItem {
        id: r.get(0),
        source_id: r.get(1),
        file: r.get(2),
        source_uri: r.get(3),
        reason: r.get(4),
        seen_at: r.get(5),
    }
}

fn map_dest(r: &tokio_postgres::Row) -> Destination {
    Destination {
        id: r.get(0),
        kind: r.get(1),
        label: r.get(2),
        saved_query_id: r.get(3),
        saved_query_name: r.get(4),
        mode: r.get(5),
        schedule: r.get(6),
        last_run_at: r.get(7),
        last_result: r.get(8),
        status: r.get(9),
        connection_string_enc: r.get(10),
        table_name: r.get(11),
    }
}
