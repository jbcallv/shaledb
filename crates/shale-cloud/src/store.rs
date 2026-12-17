use crate::models::{
    default_workspace_name, BillingUsage, Connection, Destination, MagicLink, Me, OAuthState,
    QuarantineItem, SavedQuery, Session, Source, SyncSummary, User, Workspace,
};
use crate::store_pg::PgStore;
use chrono::Utc;
use redb::{Database, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};
use shale_types::{Result, ShaleError};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

const STATE_TABLE: TableDefinition<&str, &str> = TableDefinition::new("cloud_state");

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredWorkspace {
    id: String,
    name: String,
    plan: String,
    #[serde(default)]
    stripe_customer_id: Option<String>,
    #[serde(default)]
    stripe_subscription_id: Option<String>,
    #[serde(default)]
    current_period_end: Option<String>,
    #[serde(default)]
    cancel_at_period_end: bool,
    #[serde(default)]
    s3_external_id: String,
}

impl From<&Workspace> for StoredWorkspace {
    fn from(w: &Workspace) -> Self {
        Self {
            id: w.id.clone(),
            name: w.name.clone(),
            plan: w.plan.clone(),
            stripe_customer_id: w.stripe_customer_id.clone(),
            stripe_subscription_id: w.stripe_subscription_id.clone(),
            current_period_end: w.current_period_end.clone(),
            cancel_at_period_end: w.cancel_at_period_end,
            s3_external_id: w.s3_external_id.clone(),
        }
    }
}

impl From<StoredWorkspace> for Workspace {
    fn from(w: StoredWorkspace) -> Self {
        Self {
            id: w.id,
            name: w.name,
            plan: w.plan,
            stripe_customer_id: w.stripe_customer_id,
            stripe_subscription_id: w.stripe_subscription_id,
            current_period_end: w.current_period_end,
            cancel_at_period_end: w.cancel_at_period_end,
            s3_external_id: w.s3_external_id,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredConnection {
    id: String,
    provider: String,
    status: String,
    account_label: String,
    created_at: String,
    #[serde(default)]
    workspace_id: String,
    #[serde(default)]
    refresh_token_enc: Option<String>,
    #[serde(default)]
    access_token_enc: Option<String>,
    #[serde(default)]
    expires_at: Option<String>,
    #[serde(default)]
    role_arn: Option<String>,
    #[serde(default)]
    region: Option<String>,
}

impl From<&Connection> for StoredConnection {
    fn from(c: &Connection) -> Self {
        Self {
            id: c.id.clone(),
            provider: c.provider.clone(),
            status: c.status.clone(),
            account_label: c.account_label.clone(),
            created_at: c.created_at.clone(),
            workspace_id: c.workspace_id.clone(),
            refresh_token_enc: c.refresh_token_enc.clone(),
            access_token_enc: c.access_token_enc.clone(),
            expires_at: c.expires_at.clone(),
            role_arn: c.role_arn.clone(),
            region: c.region.clone(),
        }
    }
}

impl From<StoredConnection> for Connection {
    fn from(c: StoredConnection) -> Self {
        Self {
            id: c.id,
            provider: c.provider,
            status: c.status,
            account_label: c.account_label,
            created_at: c.created_at,
            workspace_id: c.workspace_id,
            refresh_token_enc: c.refresh_token_enc,
            access_token_enc: c.access_token_enc,
            expires_at: c.expires_at,
            role_arn: c.role_arn,
            region: c.region,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredDestination {
    id: String,
    kind: String,
    label: String,
    saved_query_id: String,
    saved_query_name: String,
    mode: String,
    schedule: String,
    #[serde(default)]
    last_run_at: Option<String>,
    #[serde(default)]
    last_result: Option<String>,
    status: String,
    #[serde(default)]
    connection_string_enc: String,
    #[serde(default)]
    table_name: String,
}

impl From<&Destination> for StoredDestination {
    fn from(d: &Destination) -> Self {
        Self {
            id: d.id.clone(),
            kind: d.kind.clone(),
            label: d.label.clone(),
            saved_query_id: d.saved_query_id.clone(),
            saved_query_name: d.saved_query_name.clone(),
            mode: d.mode.clone(),
            schedule: d.schedule.clone(),
            last_run_at: d.last_run_at.clone(),
            last_result: d.last_result.clone(),
            status: d.status.clone(),
            connection_string_enc: d.connection_string_enc.clone(),
            table_name: d.table_name.clone(),
        }
    }
}

impl From<StoredDestination> for Destination {
    fn from(d: StoredDestination) -> Self {
        Self {
            id: d.id,
            kind: d.kind,
            label: d.label,
            saved_query_id: d.saved_query_id,
            saved_query_name: d.saved_query_name,
            mode: d.mode,
            schedule: d.schedule,
            last_run_at: d.last_run_at,
            last_result: d.last_result,
            status: d.status,
            connection_string_enc: d.connection_string_enc,
            table_name: d.table_name,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredData {
    #[serde(default)]
    users: HashMap<String, User>,
    #[serde(default)]
    workspaces: HashMap<String, StoredWorkspace>,
    #[serde(default)]
    memberships: HashMap<String, String>,
    #[serde(default)]
    sessions: HashMap<String, Session>,
    #[serde(default)]
    magic_links: HashMap<String, MagicLink>,
    #[serde(default)]
    oauth_states: HashMap<String, OAuthState>,
    #[serde(default)]
    connections: Vec<StoredConnection>,
    #[serde(default)]
    sources: Vec<(String, Source)>,
    #[serde(default)]
    saved_queries: Vec<(String, SavedQuery)>,
    #[serde(default)]
    quarantine: Vec<(String, QuarantineItem)>,
    #[serde(default)]
    destinations: Vec<(String, StoredDestination)>,
    #[serde(default)]
    usage: Vec<(String, String, i64, String)>,
}

#[derive(Debug, Default)]
struct LocalData {
    users: HashMap<String, User>,
    workspaces: HashMap<String, Workspace>,
    memberships: HashMap<String, String>,
    sessions: HashMap<String, Session>,
    magic_links: HashMap<String, MagicLink>,
    oauth_states: HashMap<String, OAuthState>,
    connections: Vec<Connection>,
    sources: Vec<(String, Source)>,
    saved_queries: Vec<(String, SavedQuery)>,
    quarantine: Vec<(String, QuarantineItem)>,
    destinations: Vec<(String, Destination)>,
    usage: Vec<(String, String, i64, String)>,
}

impl LocalData {
    fn to_stored(&self) -> StoredData {
        StoredData {
            users: self.users.clone(),
            workspaces: self.workspaces.iter().map(|(k, v)| (k.clone(), v.into())).collect(),
            memberships: self.memberships.clone(),
            sessions: self.sessions.clone(),
            magic_links: self.magic_links.clone(),
            oauth_states: self.oauth_states.clone(),
            connections: self.connections.iter().map(Into::into).collect(),
            sources: self.sources.clone(),
            saved_queries: self.saved_queries.clone(),
            quarantine: self.quarantine.clone(),
            destinations: self.destinations.iter().map(|(w, d)| (w.clone(), d.into())).collect(),
            usage: self.usage.clone(),
        }
    }

    fn from_stored(s: StoredData) -> Self {
        Self {
            users: s.users,
            workspaces: s.workspaces.into_iter().map(|(k, v)| (k, v.into())).collect(),
            memberships: s.memberships,
            sessions: s.sessions,
            magic_links: s.magic_links,
            oauth_states: s.oauth_states,
            connections: s.connections.into_iter().map(Into::into).collect(),
            sources: s.sources,
            saved_queries: s.saved_queries,
            quarantine: s.quarantine,
            destinations: s.destinations.into_iter().map(|(w, d)| (w, d.into())).collect(),
            usage: s.usage,
        }
    }
}

pub struct LocalStore {
    db: Database,
    mem: Mutex<LocalData>,
}

impl LocalStore {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        let db = Database::create(path).map_err(|e| ShaleError::Cache(e.to_string()))?;
        let data = {
            let txn = db.begin_write().map_err(|e| ShaleError::Cache(e.to_string()))?;
            let loaded = {
                let tbl = txn.open_table(STATE_TABLE).map_err(|e| ShaleError::Cache(e.to_string()))?;
                match tbl.get("root").map_err(|e| ShaleError::Cache(e.to_string()))? {
                    Some(g) => {
                        let stored: StoredData = serde_json::from_str(g.value())
                            .map_err(|e| ShaleError::Cache(format!("corrupt local store: {e}")))?;
                        LocalData::from_stored(stored)
                    }
                    None => LocalData::default(),
                }
            };
            txn.commit().map_err(|e| ShaleError::Cache(e.to_string()))?;
            loaded
        };
        Ok(Self { db, mem: Mutex::new(data) })
    }

    pub fn ensure_local_workspace(&self) -> Result<Me> {
        let mut d = self.mem.lock().unwrap();
        let uid = "u_local".to_string();
        let wid = "w_local".to_string();
        let user = d
            .users
            .entry(uid.clone())
            .or_insert_with(|| User {
                id: uid.clone(),
                email: "local@shaledb.local".into(),
                name: Some("Local User".into()),
            })
            .clone();
        let workspace = d
            .workspaces
            .entry(wid.clone())
            .or_insert_with(|| Workspace {
                id: wid.clone(),
                name: "Local Workspace".into(),
                plan: "cloud".into(),
                stripe_customer_id: None,
                stripe_subscription_id: None,
                current_period_end: None,
                cancel_at_period_end: false,
                s3_external_id: "shale-local-ext".into(),
            })
            .clone();
        d.memberships.entry(uid).or_insert(wid);
        self.persist(&d)?;
        Ok(Me { user, workspace })
    }

    fn persist(&self, data: &LocalData) -> Result<()> {
        let json = serde_json::to_string(&data.to_stored()).map_err(|e| ShaleError::Cache(e.to_string()))?;
        let txn = self.db.begin_write().map_err(|e| ShaleError::Cache(e.to_string()))?;
        {
            let mut tbl = txn.open_table(STATE_TABLE).map_err(|e| ShaleError::Cache(e.to_string()))?;
            tbl.insert("root", json.as_str()).map_err(|e| ShaleError::Cache(e.to_string()))?;
        }
        txn.commit().map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(())
    }
}

pub enum CloudStore {
    Pg(Box<PgStore>),
    Local(Box<LocalStore>),
}

impl CloudStore {
    pub async fn open(database_url: Option<&str>, cache_dir: &Path) -> Result<Self> {
        match database_url {
            Some(dsn) => Ok(Self::Pg(Box::new(PgStore::connect(dsn.to_string()).await?))),
            None => Ok(Self::Local(Box::new(LocalStore::open(&cache_dir.join("cloud.redb"))?))),
        }
    }

    pub fn ensure_local_me(&self) -> Result<Option<Me>> {
        match self {
            Self::Local(s) => Ok(Some(s.ensure_local_workspace()?)),
            Self::Pg(_) => Ok(None),
        }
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
        match self {
            Self::Pg(pg) => {
                pg.upsert_user_identity(user_id, ws_id, ext_id, ident_id, email, name, provider, subject)
                    .await
            }
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                let found_uid = d.users.values().find(|u| u.email == email).map(|u| u.id.clone());
                let uid = found_uid.unwrap_or_else(|| {
                    let u = User { id: user_id.into(), email: email.into(), name: name.map(str::to_string) };
                    d.users.insert(u.id.clone(), u);
                    let wname = default_workspace_name(email, name);
                    let w = Workspace {
                        id: ws_id.into(),
                        name: wname,
                        plan: "none".into(),
                        stripe_customer_id: None,
                        stripe_subscription_id: None,
                        current_period_end: None,
                        cancel_at_period_end: false,
                        s3_external_id: ext_id.into(),
                    };
                    d.workspaces.insert(w.id.clone(), w);
                    d.memberships.insert(user_id.into(), ws_id.into());
                    user_id.into()
                });
                let u = d.users.get(&uid).cloned().unwrap();
                let wid = d.memberships.get(&uid).cloned().unwrap();
                let w = d.workspaces.get(&wid).cloned().unwrap();
                l.persist(&d)?;
                Ok((u, w))
            }
        }
    }

    pub async fn create_session(&self, id_hash: &str, user_id: &str, ws_id: &str, expires_at: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.create_session(id_hash, user_id, ws_id, expires_at).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.sessions.insert(
                    id_hash.into(),
                    Session {
                        id_hash: id_hash.into(),
                        user_id: user_id.into(),
                        workspace_id: ws_id.into(),
                        expires_at: expires_at.into(),
                    },
                );
                l.persist(&d)
            }
        }
    }

    pub async fn get_session_me(&self, id_hash: &str) -> Result<Option<Me>> {
        match self {
            Self::Pg(pg) => pg.get_session_me(id_hash).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                let now = Utc::now().to_rfc3339();
                let Some(s) = d.sessions.get(id_hash) else { return Ok(None) };
                if s.expires_at <= now {
                    return Ok(None);
                }
                let Some(u) = d.users.get(&s.user_id).cloned() else { return Ok(None) };
                let Some(w) = d.workspaces.get(&s.workspace_id).cloned() else { return Ok(None) };
                Ok(Some(Me { user: u, workspace: w }))
            }
        }
    }

    pub async fn delete_session(&self, id_hash: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.delete_session(id_hash).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.sessions.remove(id_hash);
                l.persist(&d)
            }
        }
    }

    pub async fn put_magic_link(&self, link: &MagicLink) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.put_magic_link(link).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.magic_links.insert(link.token_hash.clone(), link.clone());
                l.persist(&d)
            }
        }
    }

    pub async fn consume_magic_link(&self, token_hash: &str) -> Result<Option<String>> {
        match self {
            Self::Pg(pg) => pg.consume_magic_link(token_hash).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                let now = Utc::now().to_rfc3339();
                let email = match d.magic_links.get_mut(token_hash) {
                    Some(m) if m.used_at.is_none() && m.expires_at > now => {
                        m.used_at = Some(now);
                        Some(m.email.clone())
                    }
                    _ => None,
                };
                if email.is_some() {
                    l.persist(&d)?;
                }
                Ok(email)
            }
        }
    }

    pub async fn put_oauth_state(&self, st: &OAuthState) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.put_oauth_state(st).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.oauth_states.insert(st.state.clone(), st.clone());
                l.persist(&d)
            }
        }
    }

    pub async fn consume_oauth_state(&self, state: &str) -> Result<Option<OAuthState>> {
        match self {
            Self::Pg(pg) => pg.consume_oauth_state(state).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                let now = Utc::now().to_rfc3339();
                let res = d.oauth_states.remove(state).filter(|s| s.expires_at > now);
                l.persist(&d)?;
                Ok(res)
            }
        }
    }

    pub async fn set_workspace_stripe_customer(&self, ws_id: &str, cust_id: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.set_workspace_stripe_customer(ws_id, cust_id).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                if let Some(w) = d.workspaces.get_mut(ws_id) {
                    w.stripe_customer_id = Some(cust_id.into());
                }
                l.persist(&d)
            }
        }
    }

    pub async fn update_workspace_billing(
        &self,
        ws_id: &str,
        plan: &str,
        sub_id: Option<&str>,
        period_end: Option<&str>,
        cancel_at_end: bool,
    ) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.update_workspace_billing(ws_id, plan, sub_id, period_end, cancel_at_end).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                if let Some(w) = d.workspaces.get_mut(ws_id) {
                    w.plan = plan.into();
                    if let Some(s) = sub_id {
                        w.stripe_subscription_id = Some(s.into());
                    }
                    w.current_period_end = period_end.map(str::to_string);
                    w.cancel_at_period_end = cancel_at_end;
                }
                l.persist(&d)
            }
        }
    }

    pub async fn find_workspace_id_by_customer(&self, cust_id: &str) -> Result<Option<String>> {
        match self {
            Self::Pg(pg) => pg.find_workspace_id_by_customer(cust_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.workspaces
                    .values()
                    .find(|w| w.stripe_customer_id.as_deref() == Some(cust_id))
                    .map(|w| w.id.clone()))
            }
        }
    }

    pub async fn get_workspace_subscription_id(&self, ws_id: &str) -> Result<Option<String>> {
        match self {
            Self::Pg(pg) => pg.get_workspace_subscription_id(ws_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.workspaces.get(ws_id).and_then(|w| w.stripe_subscription_id.clone()))
            }
        }
    }

    pub async fn list_connections(&self, ws_id: &str) -> Result<Vec<Connection>> {
        match self {
            Self::Pg(pg) => pg.list_connections(ws_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.connections.iter().filter(|c| c.workspace_id == ws_id).cloned().collect())
            }
        }
    }

    pub async fn get_connection(&self, ws_id: &str, id: &str) -> Result<Option<Connection>> {
        match self {
            Self::Pg(pg) => pg.get_connection(ws_id, id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.connections.iter().find(|c| c.workspace_id == ws_id && c.id == id).cloned())
            }
        }
    }

    pub async fn upsert_connection(&self, conn: &Connection) -> Result<Connection> {
        match self {
            Self::Pg(pg) => pg.upsert_connection(conn).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.connections
                    .retain(|c| !(c.workspace_id == conn.workspace_id && c.provider == conn.provider));
                d.connections.insert(0, conn.clone());
                l.persist(&d)?;
                Ok(conn.clone())
            }
        }
    }

    pub async fn update_connection_tokens(
        &self,
        ws_id: &str,
        id: &str,
        access_enc: Option<&str>,
        expires_at: Option<&str>,
        status: &str,
    ) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.update_connection_tokens(ws_id, id, access_enc, expires_at, status).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                if let Some(c) = d.connections.iter_mut().find(|c| c.workspace_id == ws_id && c.id == id) {
                    if let Some(a) = access_enc {
                        c.access_token_enc = Some(a.into());
                    }
                    if let Some(e) = expires_at {
                        c.expires_at = Some(e.into());
                    }
                    c.status = status.into();
                }
                l.persist(&d)
            }
        }
    }

    pub async fn delete_connection(&self, ws_id: &str, id: &str) -> Result<Vec<Source>> {
        match self {
            Self::Pg(pg) => pg.delete_connection(ws_id, id).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                let removed: Vec<Source> = d
                    .sources
                    .iter()
                    .filter(|(w, s)| w == ws_id && s.connection_id == id)
                    .map(|(_, s)| s.clone())
                    .collect();
                let rm_ids: Vec<String> = removed.iter().map(|s| s.id.clone()).collect();
                d.quarantine.retain(|(w, q)| !(w == ws_id && rm_ids.contains(&q.source_id)));
                d.sources.retain(|(w, s)| !(w == ws_id && s.connection_id == id));
                d.connections.retain(|c| !(c.workspace_id == ws_id && c.id == id));
                l.persist(&d)?;
                Ok(removed)
            }
        }
    }

    pub async fn list_sources(&self, ws_id: &str) -> Result<Vec<Source>> {
        match self {
            Self::Pg(pg) => pg.list_sources(ws_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.sources.iter().filter(|(w, _)| w == ws_id).map(|(_, s)| s.clone()).collect())
            }
        }
    }

    pub async fn add_source(&self, ws_id: &str, s: &Source) -> Result<Source> {
        match self {
            Self::Pg(pg) => pg.add_source(ws_id, s).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.sources.insert(0, (ws_id.into(), s.clone()));
                l.persist(&d)?;
                Ok(s.clone())
            }
        }
    }

    pub async fn update_source_sync(&self, ws_id: &str, id: &str, file_count: i64, quar_count: i64, last_sync_at: &str, status: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.update_source_sync(ws_id, id, file_count, quar_count, last_sync_at, status).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                if let Some((_, s)) = d.sources.iter_mut().find(|(w, s)| w == ws_id && s.id == id) {
                    s.file_count = file_count;
                    s.quarantined_count = quar_count;
                    s.last_sync_at = Some(last_sync_at.into());
                    s.status = status.into();
                }
                l.persist(&d)
            }
        }
    }

    pub async fn delete_source(&self, ws_id: &str, id: &str) -> Result<bool> {
        match self {
            Self::Pg(pg) => pg.delete_source(ws_id, id).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                let before = d.sources.len();
                d.quarantine.retain(|(w, q)| !(w == ws_id && q.source_id == id));
                d.sources.retain(|(w, s)| !(w == ws_id && s.id == id));
                let changed = d.sources.len() != before;
                l.persist(&d)?;
                Ok(changed)
            }
        }
    }

    pub async fn list_saved_queries(&self, ws_id: &str) -> Result<Vec<SavedQuery>> {
        match self {
            Self::Pg(pg) => pg.list_saved_queries(ws_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.saved_queries.iter().filter(|(w, _)| w == ws_id).map(|(_, q)| q.clone()).collect())
            }
        }
    }

    pub async fn save_query(&self, ws_id: &str, q: &SavedQuery) -> Result<SavedQuery> {
        match self {
            Self::Pg(pg) => pg.save_query(ws_id, q).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.saved_queries.retain(|(w, sq)| !(w == ws_id && sq.id == q.id));
                d.saved_queries.insert(0, (ws_id.into(), q.clone()));
                l.persist(&d)?;
                Ok(q.clone())
            }
        }
    }

    pub async fn get_saved_query(&self, ws_id: &str, id: &str) -> Result<Option<SavedQuery>> {
        match self {
            Self::Pg(pg) => pg.get_saved_query(ws_id, id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.saved_queries.iter().find(|(w, q)| w == ws_id && q.id == id).map(|(_, q)| q.clone()))
            }
        }
    }

    pub async fn list_quarantine(&self, ws_id: &str) -> Result<Vec<QuarantineItem>> {
        match self {
            Self::Pg(pg) => pg.list_quarantine(ws_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.quarantine.iter().filter(|(w, _)| w == ws_id).map(|(_, q)| q.clone()).collect())
            }
        }
    }

    pub async fn get_quarantine(&self, ws_id: &str, id: &str) -> Result<Option<QuarantineItem>> {
        match self {
            Self::Pg(pg) => pg.get_quarantine(ws_id, id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.quarantine.iter().find(|(w, q)| w == ws_id && q.id == id).map(|(_, q)| q.clone()))
            }
        }
    }

    pub async fn add_quarantine(&self, ws_id: &str, item: &QuarantineItem) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.add_quarantine(ws_id, item).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.quarantine
                    .retain(|(w, q)| !(w == ws_id && q.source_uri == item.source_uri));
                d.quarantine.insert(0, (ws_id.into(), item.clone()));
                l.persist(&d)
            }
        }
    }

    pub async fn resolve_quarantine(&self, ws_id: &str, id: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.resolve_quarantine(ws_id, id).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.quarantine.retain(|(w, q)| !(w == ws_id && q.id == id));
                l.persist(&d)
            }
        }
    }

    pub async fn resolve_quarantine_for_source(&self, ws_id: &str, source_id: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.resolve_quarantine_for_source(ws_id, source_id).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.quarantine.retain(|(w, q)| !(w == ws_id && q.source_id == source_id));
                l.persist(&d)
            }
        }
    }

    pub async fn list_destinations(&self, ws_id: &str) -> Result<Vec<Destination>> {
        match self {
            Self::Pg(pg) => pg.list_destinations(ws_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.destinations.iter().filter(|(w, _)| w == ws_id).map(|(_, dest)| dest.clone()).collect())
            }
        }
    }

    pub async fn get_destination(&self, ws_id: &str, id: &str) -> Result<Option<Destination>> {
        match self {
            Self::Pg(pg) => pg.get_destination(ws_id, id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.destinations.iter().find(|(w, dest)| w == ws_id && dest.id == id).map(|(_, dest)| dest.clone()))
            }
        }
    }

    pub async fn create_destination(&self, ws_id: &str, dest: &Destination) -> Result<Destination> {
        match self {
            Self::Pg(pg) => pg.create_destination(ws_id, dest).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.destinations.insert(0, (ws_id.into(), dest.clone()));
                l.persist(&d)?;
                Ok(dest.clone())
            }
        }
    }

    pub async fn update_destination_run(&self, ws_id: &str, id: &str, last_run_at: &str, last_result: &str, status: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.update_destination_run(ws_id, id, last_run_at, last_result, status).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                if let Some((_, dest)) = d.destinations.iter_mut().find(|(w, dest)| w == ws_id && dest.id == id) {
                    dest.last_run_at = Some(last_run_at.into());
                    dest.last_result = Some(last_result.into());
                    dest.status = status.into();
                }
                l.persist(&d)
            }
        }
    }

    pub async fn delete_destination(&self, ws_id: &str, id: &str) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.delete_destination(ws_id, id).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.destinations.retain(|(w, dest)| !(w == ws_id && dest.id == id));
                l.persist(&d)
            }
        }
    }

    pub async fn record_usage(&self, ws_id: &str, kind: &str, count: i64) -> Result<()> {
        match self {
            Self::Pg(pg) => pg.record_usage(ws_id, kind, count).await,
            Self::Local(l) => {
                let mut d = l.mem.lock().unwrap();
                d.usage.push((ws_id.into(), kind.into(), count, Utc::now().to_rfc3339()));
                l.persist(&d)
            }
        }
    }

    pub async fn get_billing_usage(&self, ws_id: &str) -> Result<BillingUsage> {
        match self {
            Self::Pg(pg) => pg.get_billing_usage(ws_id).await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                let month = Utc::now().format("%Y-%m-").to_string();
                let files = d.usage.iter().filter(|(w, k, _, at)| w == ws_id && k == "file_processed" && at.starts_with(&month)).map(|(_, _, c, _)| *c).sum();
                let queries = d.usage.iter().filter(|(w, k, _, at)| w == ws_id && k == "query" && at.starts_with(&month)).map(|(_, _, c, _)| *c).sum();
                let sources = d.sources.iter().filter(|(w, _)| w == ws_id).count() as i64;
                let members = d.memberships.values().filter(|w| w.as_str() == ws_id).count().max(1) as i64;
                Ok(BillingUsage { files_processed: files, queries_run: queries, sources, members })
            }
        }
    }

    pub async fn get_sync_summary(&self, ws_id: &str) -> Result<SyncSummary> {
        match self {
            Self::Pg(pg) => pg.get_sync_summary(ws_id).await,
            Self::Local(l) => {
                let srcs = self.list_sources(ws_id).await?;
                let quar = self.list_quarantine(ws_id).await?;
                let _ = l;
                Ok(SyncSummary {
                    files_synced: srcs.iter().map(|s| s.file_count).sum(),
                    source_count: srcs.len() as i64,
                    quarantined: quar.len() as i64,
                    last_run_at: srcs.iter().filter_map(|s| s.last_sync_at.clone()).max(),
                    next_run_at: Some((Utc::now() + chrono::Duration::hours(1)).to_rfc3339()),
                })
            }
        }
    }

    pub async fn list_all_workspace_ids(&self) -> Result<Vec<(String, String)>> {
        match self {
            Self::Pg(pg) => pg.list_all_workspace_ids().await,
            Self::Local(l) => {
                let d = l.mem.lock().unwrap();
                Ok(d.workspaces
                    .values()
                    .filter(|w| w.plan != "none")
                    .map(|w| (w.id.clone(), w.s3_external_id.clone()))
                    .collect())
            }
        }
    }
}
