use crate::models::{
    default_workspace_name, is_personal_domain, BillingUsage, Connection, Destination, MagicLink,
    Me, OAuthState, QuarantineItem, SavedQuery, Source, SyncSummary, User, Workspace,
};
use chrono::Utc;
use shale_connectors::connect_postgres;
use shale_types::{Result, ShaleError};
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::{Client, Transaction};

const MIGRATIONS: &str = r#"
CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY,
  email TEXT UNIQUE NOT NULL,
  name TEXT,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS auth_identities (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  provider TEXT NOT NULL,
  subject TEXT NOT NULL,
  UNIQUE(provider, subject)
);
CREATE TABLE IF NOT EXISTS sessions (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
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
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role TEXT NOT NULL,
  PRIMARY KEY(workspace_id, user_id)
);
CREATE TABLE IF NOT EXISTS cloud_connections (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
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
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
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
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  query TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS destinations (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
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
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  source_id TEXT NOT NULL,
  file TEXT NOT NULL,
  source_uri TEXT NOT NULL,
  reason TEXT NOT NULL,
  seen_at TEXT NOT NULL,
  resolved_at TEXT
);
CREATE TABLE IF NOT EXISTS usage_events (
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  count BIGINT NOT NULL,
  at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);
CREATE INDEX IF NOT EXISTS idx_conns_ws ON cloud_connections(workspace_id);
CREATE INDEX IF NOT EXISTS idx_sources_ws ON sources(workspace_id);
CREATE INDEX IF NOT EXISTS idx_sq_ws ON saved_queries(workspace_id);
CREATE INDEX IF NOT EXISTS idx_dest_ws ON destinations(workspace_id);
CREATE INDEX IF NOT EXISTS idx_quar_ws ON quarantine(workspace_id);
CREATE INDEX IF NOT EXISTS idx_usage_ws ON usage_events(workspace_id, kind, at);

ALTER TABLE users ENABLE ROW LEVEL SECURITY;
ALTER TABLE users FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_sys_users ON users;
CREATE POLICY p_sys_users ON users
  USING (current_setting('app.bypass_rls', true) = 'system')
  WITH CHECK (current_setting('app.bypass_rls', true) = 'system');

ALTER TABLE auth_identities ENABLE ROW LEVEL SECURITY;
ALTER TABLE auth_identities FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_sys_auth_identities ON auth_identities;
CREATE POLICY p_sys_auth_identities ON auth_identities
  USING (current_setting('app.bypass_rls', true) = 'system')
  WITH CHECK (current_setting('app.bypass_rls', true) = 'system');

ALTER TABLE sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE sessions FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_sys_sessions ON sessions;
CREATE POLICY p_sys_sessions ON sessions
  USING (current_setting('app.bypass_rls', true) = 'system')
  WITH CHECK (current_setting('app.bypass_rls', true) = 'system');

ALTER TABLE magic_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE magic_links FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_sys_magic_links ON magic_links;
CREATE POLICY p_sys_magic_links ON magic_links
  USING (current_setting('app.bypass_rls', true) = 'system')
  WITH CHECK (current_setting('app.bypass_rls', true) = 'system');

ALTER TABLE oauth_states ENABLE ROW LEVEL SECURITY;
ALTER TABLE oauth_states FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_sys_oauth_states ON oauth_states;
CREATE POLICY p_sys_oauth_states ON oauth_states
  USING (current_setting('app.bypass_rls', true) = 'system')
  WITH CHECK (current_setting('app.bypass_rls', true) = 'system');

ALTER TABLE workspaces ENABLE ROW LEVEL SECURITY;
ALTER TABLE workspaces FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_workspaces ON workspaces;
CREATE POLICY p_ws_workspaces ON workspaces
  USING (id = current_setting('app.workspace_id', true) OR current_setting('app.bypass_rls', true) = 'system')
  WITH CHECK (id = current_setting('app.workspace_id', true) OR current_setting('app.bypass_rls', true) = 'system');

ALTER TABLE memberships ENABLE ROW LEVEL SECURITY;
ALTER TABLE memberships FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_memberships ON memberships;
CREATE POLICY p_ws_memberships ON memberships
  USING (workspace_id = current_setting('app.workspace_id', true) OR current_setting('app.bypass_rls', true) = 'system')
  WITH CHECK (workspace_id = current_setting('app.workspace_id', true) OR current_setting('app.bypass_rls', true) = 'system');

ALTER TABLE cloud_connections ENABLE ROW LEVEL SECURITY;
ALTER TABLE cloud_connections FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_cloud_connections ON cloud_connections;
CREATE POLICY p_ws_cloud_connections ON cloud_connections
  USING (workspace_id = current_setting('app.workspace_id', true))
  WITH CHECK (workspace_id = current_setting('app.workspace_id', true));

ALTER TABLE sources ENABLE ROW LEVEL SECURITY;
ALTER TABLE sources FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_sources ON sources;
CREATE POLICY p_ws_sources ON sources
  USING (workspace_id = current_setting('app.workspace_id', true))
  WITH CHECK (workspace_id = current_setting('app.workspace_id', true));

ALTER TABLE saved_queries ENABLE ROW LEVEL SECURITY;
ALTER TABLE saved_queries FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_saved_queries ON saved_queries;
CREATE POLICY p_ws_saved_queries ON saved_queries
  USING (workspace_id = current_setting('app.workspace_id', true))
  WITH CHECK (workspace_id = current_setting('app.workspace_id', true));

ALTER TABLE destinations ENABLE ROW LEVEL SECURITY;
ALTER TABLE destinations FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_destinations ON destinations;
CREATE POLICY p_ws_destinations ON destinations
  USING (workspace_id = current_setting('app.workspace_id', true))
  WITH CHECK (workspace_id = current_setting('app.workspace_id', true));

ALTER TABLE quarantine ENABLE ROW LEVEL SECURITY;
ALTER TABLE quarantine FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_quarantine ON quarantine;
CREATE POLICY p_ws_quarantine ON quarantine
  USING (workspace_id = current_setting('app.workspace_id', true))
  WITH CHECK (workspace_id = current_setting('app.workspace_id', true));

ALTER TABLE usage_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE usage_events FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS p_ws_usage_events ON usage_events;
CREATE POLICY p_ws_usage_events ON usage_events
  USING (workspace_id = current_setting('app.workspace_id', true))
  WITH CHECK (workspace_id = current_setting('app.workspace_id', true));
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

    async fn client(&self) -> Result<MutexGuard<'_, Option<Client>>> {
        let mut guard = self.client.lock().await;
        let need_conn = match guard.as_ref() {
            Some(c) => c.is_closed(),
            None => true,
        };
        if need_conn {
            let c = connect_postgres(&self.dsn)
                .await
                .map_err(|e| ShaleError::Engine(format!("control-plane pg connect: {e}")))?;
            *guard = Some(c);
        }
        Ok(guard)
    }

    async fn ws_tx<'a>(
        &self,
        guard: &'a mut MutexGuard<'_, Option<Client>>,
        ws_id: &str,
    ) -> Result<Transaction<'a>> {
        let c = guard.as_mut().unwrap();
        let tx = c.transaction().await.map_err(pg_err)?;
        tx.execute("SELECT set_config('app.workspace_id', $1, true)", &[&ws_id])
            .await
            .map_err(pg_err)?;
        Ok(tx)
    }

    async fn sys_tx<'a>(
        &self,
        guard: &'a mut MutexGuard<'_, Option<Client>>,
    ) -> Result<Transaction<'a>> {
        let c = guard.as_mut().unwrap();
        let tx = c.transaction().await.map_err(pg_err)?;
        tx.execute("SELECT set_config('app.bypass_rls', 'system', true)", &[])
            .await
            .map_err(pg_err)?;
        Ok(tx)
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
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        let now = Utc::now().to_rfc3339();

        let existing = tx
            .query_opt("SELECT id, email, name FROM users WHERE email = $1", &[&email])
            .await
            .map_err(pg_err)?;

        let uid = if let Some(row) = existing {
            row.get::<_, String>(0)
        } else {
            tx.execute(
                "INSERT INTO users (id, email, name, created_at) VALUES ($1, $2, $3, $4)",
                &[&user_id, &email, &name, &now],
            )
            .await
            .map_err(pg_err)?;
            let ws_name = default_workspace_name(email, name);
            tx.execute(
                "INSERT INTO workspaces (id, name, plan, s3_external_id, created_at) VALUES ($1, $2, 'none', $3, $4)",
                &[&ws_id, &ws_name, &ext_id, &now],
            )
            .await
            .map_err(pg_err)?;
            tx.execute(
                "INSERT INTO memberships (workspace_id, user_id, role) VALUES ($1, $2, 'owner')",
                &[&ws_id, &user_id],
            )
            .await
            .map_err(pg_err)?;
            user_id.to_string()
        };

        let _ = tx
            .execute(
                "INSERT INTO auth_identities (id, user_id, provider, subject) VALUES ($1, $2, $3, $4) ON CONFLICT (provider, subject) DO NOTHING",
                &[&ident_id, &uid, &provider, &subject],
            )
            .await;

        let urow = tx
            .query_one("SELECT id, email, name FROM users WHERE id = $1", &[&uid])
            .await
            .map_err(pg_err)?;
        let wrow = tx
            .query_one(
                "SELECT w.id, w.name, w.plan, w.stripe_customer_id, w.stripe_subscription_id, w.current_period_end, w.cancel_at_period_end, w.s3_external_id
                 FROM workspaces w JOIN memberships m ON m.workspace_id = w.id WHERE m.user_id = $1 LIMIT 1",
                &[&uid],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;

        Ok((map_user(&urow), map_workspace(&wrow)))
    }

    pub async fn create_session(&self, id_hash: &str, user_id: &str, ws_id: &str, expires_at: &str) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO sessions (id, user_id, workspace_id, expires_at, created_at) VALUES ($1, $2, $3, $4, $5)",
            &[&id_hash, &user_id, &ws_id, &expires_at, &now],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn get_session_me(&self, id_hash: &str) -> Result<Option<Me>> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        let now = Utc::now().to_rfc3339();
        let row = tx
            .query_opt(
                "SELECT u.id, u.email, u.name, w.id, w.name, w.plan, w.stripe_customer_id, w.stripe_subscription_id, w.current_period_end, w.cancel_at_period_end, w.s3_external_id
                 FROM sessions s JOIN users u ON u.id = s.user_id JOIN workspaces w ON w.id = s.workspace_id
                 WHERE s.id = $1 AND s.expires_at > $2",
                &[&id_hash, &now],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.map(|r| {
            let u_email: String = r.get(1);
            let u_name: Option<String> = r.get(2);
            let raw_ws_name: String = r.get(4);
            let ws_name = if is_personal_domain(&raw_ws_name) {
                default_workspace_name(&u_email, u_name.as_deref())
            } else {
                raw_ws_name
            };
            Me {
                user: User { id: r.get(0), email: u_email, name: u_name },
                workspace: Workspace {
                    id: r.get(3),
                    name: ws_name,
                    plan: r.get(5),
                    stripe_customer_id: r.get(6),
                    stripe_subscription_id: r.get(7),
                    current_period_end: r.get(8),
                    cancel_at_period_end: r.get(9),
                    s3_external_id: r.get(10),
                },
            }
        }))
    }

    pub async fn delete_session(&self, id_hash: &str) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        tx.execute("DELETE FROM sessions WHERE id = $1", &[&id_hash])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn put_magic_link(&self, link: &MagicLink) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        tx.execute(
            "INSERT INTO magic_links (token_hash, email, expires_at, used_at) VALUES ($1, $2, $3, NULL)",
            &[&link.token_hash, &link.email, &link.expires_at],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn consume_magic_link(&self, token_hash: &str) -> Result<Option<String>> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        let now = Utc::now().to_rfc3339();
        let row = tx
            .query_opt(
                "UPDATE magic_links SET used_at = $2 WHERE token_hash = $1 AND used_at IS NULL AND expires_at > $2 RETURNING email",
                &[&token_hash, &now],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.map(|r| r.get(0)))
    }

    pub async fn put_oauth_state(&self, st: &OAuthState) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        tx.execute(
            "INSERT INTO oauth_states (state, kind, provider, workspace_id, pkce_verifier, expires_at) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&st.state, &st.kind, &st.provider, &st.workspace_id, &st.pkce_verifier, &st.expires_at],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn consume_oauth_state(&self, state: &str) -> Result<Option<OAuthState>> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        let now = Utc::now().to_rfc3339();
        let row = tx
            .query_opt(
                "DELETE FROM oauth_states WHERE state = $1 AND expires_at > $2 RETURNING state, kind, provider, workspace_id, pkce_verifier, expires_at",
                &[&state, &now],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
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
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute("UPDATE workspaces SET stripe_customer_id = $2 WHERE id = $1", &[&ws_id, &cust_id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn get_workspace_subscription_id(&self, ws_id: &str) -> Result<Option<String>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let row = tx
            .query_opt("SELECT stripe_subscription_id FROM workspaces WHERE id = $1", &[&ws_id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.and_then(|r| r.get(0)))
    }

    pub async fn update_workspace_billing(
        &self,
        ws_id: &str,
        plan: &str,
        sub_id: Option<&str>,
        period_end: Option<&str>,
        cancel_at_end: bool,
    ) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute(
            "UPDATE workspaces SET plan = $2, stripe_subscription_id = COALESCE($3, stripe_subscription_id), current_period_end = $4, cancel_at_period_end = $5 WHERE id = $1",
            &[&ws_id, &plan, &sub_id, &period_end, &cancel_at_end],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn find_workspace_id_by_customer(&self, cust_id: &str) -> Result<Option<String>> {
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        let row = tx
            .query_opt("SELECT id FROM workspaces WHERE stripe_customer_id = $1", &[&cust_id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.map(|r| r.get(0)))
    }

    pub async fn list_connections(&self, ws_id: &str) -> Result<Vec<Connection>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let rows = tx
            .query(
                "SELECT id, workspace_id, provider, account_email_or_label, refresh_token_enc, access_token_enc, expires_at, role_arn, region, status, created_at
                 FROM cloud_connections WHERE workspace_id = $1 ORDER BY created_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(rows.iter().map(map_conn).collect())
    }

    pub async fn get_connection(&self, ws_id: &str, id: &str) -> Result<Option<Connection>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let row = tx
            .query_opt(
                "SELECT id, workspace_id, provider, account_email_or_label, refresh_token_enc, access_token_enc, expires_at, role_arn, region, status, created_at
                 FROM cloud_connections WHERE workspace_id = $1 AND id = $2",
                &[&ws_id, &id],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.as_ref().map(map_conn))
    }

    pub async fn upsert_connection(&self, conn: &Connection) -> Result<Connection> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, &conn.workspace_id).await?;
        tx.execute(
            "DELETE FROM cloud_connections WHERE workspace_id = $1 AND provider = $2",
            &[&conn.workspace_id, &conn.provider],
        )
        .await
        .map_err(pg_err)?;
        tx.execute(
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
        tx.commit().await.map_err(pg_err)?;
        Ok(conn.clone())
    }

    pub async fn update_connection_tokens(
        &self,
        ws_id: &str,
        id: &str,
        access_enc: Option<&str>,
        expires_at: Option<&str>,
        status: &str,
    ) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute(
            "UPDATE cloud_connections SET access_token_enc = COALESCE($2, access_token_enc), expires_at = COALESCE($3, expires_at), status = $4 WHERE id = $1 AND workspace_id = $5",
            &[&id, &access_enc, &expires_at, &status, &ws_id],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn delete_connection(&self, ws_id: &str, id: &str) -> Result<Vec<Source>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let src_rows = tx
            .query(
                "SELECT id, connection_id, provider, name, uri, include_subfolders, schedule, file_count, quarantined_count, last_sync_at, status FROM sources WHERE workspace_id = $1 AND connection_id = $2",
                &[&ws_id, &id],
            )
            .await
            .map_err(pg_err)?;
        let removed: Vec<Source> = src_rows.iter().map(map_source).collect();
        tx.execute("DELETE FROM quarantine WHERE workspace_id = $1 AND source_id IN (SELECT id FROM sources WHERE workspace_id = $1 AND connection_id = $2)", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        tx.execute("DELETE FROM sources WHERE workspace_id = $1 AND connection_id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        tx.execute("DELETE FROM cloud_connections WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(removed)
    }

    pub async fn list_sources(&self, ws_id: &str) -> Result<Vec<Source>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let rows = tx
            .query(
                "SELECT id, connection_id, provider, name, uri, include_subfolders, schedule, file_count, quarantined_count, last_sync_at, status
                 FROM sources WHERE workspace_id = $1 ORDER BY created_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(rows.iter().map(map_source).collect())
    }

    pub async fn add_source(&self, ws_id: &str, s: &Source) -> Result<Source> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO sources (id, workspace_id, connection_id, provider, name, uri, include_subfolders, schedule, file_count, quarantined_count, last_sync_at, status, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            &[&s.id, &ws_id, &s.connection_id, &s.provider, &s.name, &s.uri, &s.include_subfolders, &s.schedule, &s.file_count, &s.quarantined_count, &s.last_sync_at, &s.status, &now],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(s.clone())
    }

    pub async fn update_source_sync(&self, ws_id: &str, id: &str, file_count: i64, quar_count: i64, last_sync_at: &str, status: &str) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute(
            "UPDATE sources SET file_count = $2, quarantined_count = $3, last_sync_at = $4, status = $5 WHERE id = $1 AND workspace_id = $6",
            &[&id, &file_count, &quar_count, &last_sync_at, &status, &ws_id],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn delete_source(&self, ws_id: &str, id: &str) -> Result<bool> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute("DELETE FROM quarantine WHERE workspace_id = $1 AND source_id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        let n = tx
            .execute("DELETE FROM sources WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(n > 0)
    }

    pub async fn list_saved_queries(&self, ws_id: &str) -> Result<Vec<SavedQuery>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let rows = tx
            .query("SELECT id, name, query, updated_at FROM saved_queries WHERE workspace_id = $1 ORDER BY updated_at DESC", &[&ws_id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(rows.iter().map(|r| SavedQuery { id: r.get(0), name: r.get(1), query: r.get(2), updated_at: r.get(3) }).collect())
    }

    pub async fn save_query(&self, ws_id: &str, q: &SavedQuery) -> Result<SavedQuery> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute(
            "INSERT INTO saved_queries (id, workspace_id, name, query, updated_at) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, query = EXCLUDED.query, updated_at = EXCLUDED.updated_at",
            &[&q.id, &ws_id, &q.name, &q.query, &q.updated_at],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(q.clone())
    }

    pub async fn get_saved_query(&self, ws_id: &str, id: &str) -> Result<Option<SavedQuery>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let row = tx
            .query_opt("SELECT id, name, query, updated_at FROM saved_queries WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.map(|r| SavedQuery { id: r.get(0), name: r.get(1), query: r.get(2), updated_at: r.get(3) }))
    }

    pub async fn list_quarantine(&self, ws_id: &str) -> Result<Vec<QuarantineItem>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let rows = tx
            .query(
                "SELECT id, source_id, file, source_uri, reason, seen_at FROM quarantine WHERE workspace_id = $1 AND resolved_at IS NULL ORDER BY seen_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(rows.iter().map(map_quar).collect())
    }

    pub async fn get_quarantine(&self, ws_id: &str, id: &str) -> Result<Option<QuarantineItem>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let row = tx
            .query_opt("SELECT id, source_id, file, source_uri, reason, seen_at FROM quarantine WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.as_ref().map(map_quar))
    }

    pub async fn add_quarantine(&self, ws_id: &str, item: &QuarantineItem) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute(
            "DELETE FROM quarantine WHERE workspace_id = $1 AND source_uri = $2 AND resolved_at IS NULL",
            &[&ws_id, &item.source_uri],
        )
        .await
        .map_err(pg_err)?;
        tx.execute(
            "INSERT INTO quarantine (id, workspace_id, source_id, file, source_uri, reason, seen_at, resolved_at) VALUES ($1, $2, $3, $4, $5, $6, $7, NULL)",
            &[&item.id, &ws_id, &item.source_id, &item.file, &item.source_uri, &item.reason, &item.seen_at],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn resolve_quarantine(&self, ws_id: &str, id: &str) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let now = Utc::now().to_rfc3339();
        tx.execute("UPDATE quarantine SET resolved_at = $3 WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id, &now])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn resolve_quarantine_for_source(&self, ws_id: &str, source_id: &str) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let now = Utc::now().to_rfc3339();
        tx.execute("UPDATE quarantine SET resolved_at = $3 WHERE workspace_id = $1 AND source_id = $2 AND resolved_at IS NULL", &[&ws_id, &source_id, &now])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn list_destinations(&self, ws_id: &str) -> Result<Vec<Destination>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let rows = tx
            .query(
                "SELECT id, kind, target_label, saved_query_id, saved_query_name, mode, schedule, last_run_at, last_result, status, connection_string_enc, table_name
                 FROM destinations WHERE workspace_id = $1 ORDER BY created_at DESC",
                &[&ws_id],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(rows.iter().map(map_dest).collect())
    }

    pub async fn get_destination(&self, ws_id: &str, id: &str) -> Result<Option<Destination>> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let row = tx
            .query_opt(
                "SELECT id, kind, target_label, saved_query_id, saved_query_name, mode, schedule, last_run_at, last_result, status, connection_string_enc, table_name
                 FROM destinations WHERE workspace_id = $1 AND id = $2",
                &[&ws_id, &id],
            )
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(row.as_ref().map(map_dest))
    }

    pub async fn create_destination(&self, ws_id: &str, d: &Destination) -> Result<Destination> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO destinations (id, workspace_id, saved_query_id, saved_query_name, kind, target_label, connection_string_enc, table_name, mode, schedule, last_run_at, last_result, status, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
            &[&d.id, &ws_id, &d.saved_query_id, &d.saved_query_name, &d.kind, &d.label, &d.connection_string_enc, &d.table_name, &d.mode, &d.schedule, &d.last_run_at, &d.last_result, &d.status, &now],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(d.clone())
    }

    pub async fn update_destination_run(&self, ws_id: &str, id: &str, last_run_at: &str, last_result: &str, status: &str) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute(
            "UPDATE destinations SET last_run_at = $2, last_result = $3, status = $4 WHERE id = $1 AND workspace_id = $5",
            &[&id, &last_run_at, &last_result, &status, &ws_id],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn delete_destination(&self, ws_id: &str, id: &str) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        tx.execute("DELETE FROM destinations WHERE workspace_id = $1 AND id = $2", &[&ws_id, &id])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn record_usage(&self, ws_id: &str, kind: &str, count: i64) -> Result<()> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO usage_events (workspace_id, kind, count, at) VALUES ($1, $2, $3, $4)",
            &[&ws_id, &kind, &count, &now],
        )
        .await
        .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(())
    }

    pub async fn get_billing_usage(&self, ws_id: &str) -> Result<BillingUsage> {
        let mut guard = self.client().await?;
        let tx = self.ws_tx(&mut guard, ws_id).await?;
        let month_prefix = Utc::now().format("%Y-%m-").to_string() + "%";
        let files: i64 = tx
            .query_one("SELECT COALESCE(SUM(count), 0)::BIGINT FROM usage_events WHERE workspace_id = $1 AND kind = 'file_processed' AND at LIKE $2", &[&ws_id, &month_prefix])
            .await
            .map_err(pg_err)?
            .get(0);
        let queries: i64 = tx
            .query_one("SELECT COALESCE(SUM(count), 0)::BIGINT FROM usage_events WHERE workspace_id = $1 AND kind = 'query' AND at LIKE $2", &[&ws_id, &month_prefix])
            .await
            .map_err(pg_err)?
            .get(0);
        let sources: i64 = tx
            .query_one("SELECT COUNT(*)::BIGINT FROM sources WHERE workspace_id = $1", &[&ws_id])
            .await
            .map_err(pg_err)?
            .get(0);
        let members: i64 = tx
            .query_one("SELECT COUNT(*)::BIGINT FROM memberships WHERE workspace_id = $1", &[&ws_id])
            .await
            .map_err(pg_err)?
            .get(0);
        tx.commit().await.map_err(pg_err)?;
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
        let mut guard = self.client().await?;
        let tx = self.sys_tx(&mut guard).await?;
        let rows = tx
            .query("SELECT id, s3_external_id FROM workspaces WHERE plan != 'none'", &[])
            .await
            .map_err(pg_err)?;
        tx.commit().await.map_err(pg_err)?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }
}

pub fn rls_migrations_sql() -> &'static str {
    MIGRATIONS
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
