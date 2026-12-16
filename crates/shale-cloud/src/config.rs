use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct CloudConfig {
    pub local_mode: bool,
    pub cache_dir: PathBuf,
    pub engine_url: String,
    pub database_url: Option<String>,
    pub public_dashboard_url: String,
    pub api_public_url: String,
    pub token_enc_key: String,
    pub session_secret: String,
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    pub dropbox_client_id: Option<String>,
    pub dropbox_client_secret: Option<String>,
    pub aws_account_id: String,
    pub aws_access_key_id: Option<String>,
    pub aws_secret_access_key: Option<String>,
    pub aws_region: String,
    pub stripe_secret_key: Option<String>,
    pub stripe_webhook_secret: Option<String>,
    pub stripe_cloud_price_id: Option<String>,
    pub resend_api_key: Option<String>,
    pub email_from: String,
    pub supabase_url: Option<String>,
    pub supabase_anon_key: Option<String>,
}

impl CloudConfig {
    pub fn from_env(cache_dir: PathBuf, engine_url: String, local_mode: bool) -> Self {
        Self {
            local_mode,
            cache_dir,
            engine_url,
            database_url: env_opt("DATABASE_URL"),
            public_dashboard_url: env_or(
                "PUBLIC_DASHBOARD_URL",
                if local_mode { "http://localhost:5173" } else { "https://dashboard.shaledb.com" },
            ),
            api_public_url: env_or(
                "API_PUBLIC_URL",
                if local_mode { "http://localhost:8787" } else { "https://api.shaledb.com" },
            ),
            token_enc_key: env_or("TOKEN_ENC_KEY", ""),
            session_secret: env_or("SESSION_SECRET", ""),
            google_client_id: env_opt("GOOGLE_CLIENT_ID"),
            google_client_secret: env_opt("GOOGLE_CLIENT_SECRET"),
            github_client_id: env_opt("GITHUB_CLIENT_ID"),
            github_client_secret: env_opt("GITHUB_CLIENT_SECRET"),
            dropbox_client_id: env_opt("DROPBOX_CLIENT_ID"),
            dropbox_client_secret: env_opt("DROPBOX_CLIENT_SECRET"),
            aws_account_id: env_or("AWS_ACCOUNT_ID", "000000000000"),
            aws_access_key_id: env_opt("AWS_ACCESS_KEY_ID"),
            aws_secret_access_key: env_opt("AWS_SECRET_ACCESS_KEY"),
            aws_region: env_or("AWS_REGION", "us-east-1"),
            stripe_secret_key: env_opt("STRIPE_SECRET_KEY"),
            stripe_webhook_secret: env_opt("STRIPE_WEBHOOK_SECRET"),
            stripe_cloud_price_id: env_opt("STRIPE_CLOUD_PRICE_ID"),
            resend_api_key: env_opt("RESEND_API_KEY"),
            email_from: env_or("EMAIL_FROM", "ShaleDB <login@shaledb.com>"),
            supabase_url: env_opt("SUPABASE_URL"),
            supabase_anon_key: env_opt("SUPABASE_ANON_KEY"),
        }
    }

    pub fn has_supabase_auth(&self) -> bool {
        self.supabase_url.is_some() && self.supabase_anon_key.is_some()
    }

    pub fn is_https(&self) -> bool {
        self.api_public_url.starts_with("https://")
    }
}

fn env_opt(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|s| !s.trim().is_empty())
}

fn env_or(k: &str, default: &str) -> String {
    env_opt(k).unwrap_or_else(|| default.to_string())
}
