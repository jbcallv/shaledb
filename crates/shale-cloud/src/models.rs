use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub plan: String,
    #[serde(skip_serializing)]
    pub stripe_customer_id: Option<String>,
    #[serde(skip_serializing)]
    pub stripe_subscription_id: Option<String>,
    #[serde(skip_serializing)]
    pub current_period_end: Option<String>,
    #[serde(skip_serializing)]
    pub cancel_at_period_end: bool,
    #[serde(skip_serializing)]
    pub s3_external_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Me {
    pub user: User,
    pub workspace: Workspace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub provider: String,
    pub status: String,
    pub account_label: String,
    pub created_at: String,
    #[serde(skip_serializing)]
    pub workspace_id: String,
    #[serde(skip_serializing)]
    pub refresh_token_enc: Option<String>,
    #[serde(skip_serializing)]
    pub access_token_enc: Option<String>,
    #[serde(skip_serializing)]
    pub expires_at: Option<String>,
    #[serde(skip_serializing)]
    pub role_arn: Option<String>,
    #[serde(skip_serializing)]
    pub region: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowseItem {
    pub id: String,
    pub name: String,
    pub uri: String,
    pub has_children: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3Setup {
    pub external_id: String,
    pub aws_account_id: String,
    pub trust_policy: String,
    pub permissions_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub connection_id: String,
    pub provider: String,
    pub name: String,
    pub uri: String,
    pub include_subfolders: bool,
    pub schedule: String,
    pub file_count: i64,
    pub quarantined_count: i64,
    pub last_sync_at: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedQuery {
    pub id: String,
    pub name: String,
    pub query: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSummary {
    pub files_synced: i64,
    pub source_count: i64,
    pub quarantined: i64,
    pub last_run_at: Option<String>,
    pub next_run_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineItem {
    pub id: String,
    pub source_id: String,
    pub file: String,
    pub source_uri: String,
    pub reason: String,
    pub seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Destination {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub saved_query_id: String,
    pub saved_query_name: String,
    pub mode: String,
    pub schedule: String,
    pub last_run_at: Option<String>,
    pub last_result: Option<String>,
    pub status: String,
    #[serde(skip_serializing)]
    pub connection_string_enc: String,
    #[serde(skip_serializing)]
    pub table_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingUsage {
    pub files_processed: i64,
    pub queries_run: i64,
    pub sources: i64,
    pub members: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingCard {
    pub brand: String,
    pub last4: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingInvoice {
    pub id: String,
    pub date: String,
    pub amount_cents: i64,
    pub status: String,
    pub pdf_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Billing {
    pub plan: String,
    pub price_cents: i64,
    pub interval: String,
    pub renews_at: Option<String>,
    pub cancel_at_period_end: bool,
    pub card: Option<BillingCard>,
    pub usage: BillingUsage,
    pub invoices: Vec<BillingInvoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id_hash: String,
    pub user_id: String,
    pub workspace_id: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagicLink {
    pub token_hash: String,
    pub email: String,
    pub expires_at: String,
    pub used_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthState {
    pub state: String,
    pub kind: String,
    pub provider: String,
    pub workspace_id: Option<String>,
    pub pkce_verifier: Option<String>,
    pub expires_at: String,
}

pub fn default_workspace_name(email: &str, name: Option<&str>) -> String {
    let domain = email.split('@').nth(1).unwrap_or("").trim().to_ascii_lowercase();
    let personal = matches!(
        domain.as_str(),
        "" | "gmail.com"
            | "googlemail.com"
            | "yahoo.com"
            | "outlook.com"
            | "hotmail.com"
            | "live.com"
            | "icloud.com"
            | "me.com"
            | "proton.me"
            | "protonmail.com"
            | "aol.com"
    );
    if !personal {
        return domain;
    }
    let first = name
        .and_then(|n| n.split_whitespace().next())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match first {
        Some(n) => format!("{n}'s Workspace"),
        None => {
            let local = email.split('@').next().unwrap_or("My").trim();
            if local.is_empty() {
                "Personal Workspace".into()
            } else {
                format!("{local}'s Workspace")
            }
        }
    }
}

pub fn is_personal_domain(domain: &str) -> bool {
    matches!(
        domain.trim().to_ascii_lowercase().as_str(),
        "gmail.com"
            | "googlemail.com"
            | "yahoo.com"
            | "outlook.com"
            | "hotmail.com"
            | "live.com"
            | "icloud.com"
            | "me.com"
            | "proton.me"
            | "protonmail.com"
            | "aol.com"
    )
}
