use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct CloudConfig {
    pub local_mode: bool,
    pub cache_dir: PathBuf,
    pub engine_url: String,
    pub engine_token: Option<String>,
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
        let dotenv = if local_mode {
            std::collections::HashMap::new()
        } else {
            load_dotenv_files(&[".env", ".env.local"])
        };
        let get_opt = |k: &str| {
            env_opt(k).or_else(|| dotenv.get(k).cloned().filter(|s| !s.trim().is_empty()))
        };
        let get_or = |k: &str, d: &str| get_opt(k).unwrap_or_else(|| d.to_string());
        Self {
            local_mode,
            cache_dir,
            engine_url,
            engine_token: get_opt("SHALE_ENGINE_TOKEN"),
            database_url: get_opt("DATABASE_URL"),
            public_dashboard_url: get_or(
                "PUBLIC_DASHBOARD_URL",
                if local_mode { "http://localhost:5173" } else { "https://dashboard.shaledb.com" },
            ),
            api_public_url: get_or(
                "API_PUBLIC_URL",
                if local_mode { "http://localhost:8787" } else { "https://api.shaledb.com" },
            ),
            token_enc_key: get_or("TOKEN_ENC_KEY", ""),
            session_secret: get_or("SESSION_SECRET", ""),
            google_client_id: get_opt("GOOGLE_CLIENT_ID"),
            google_client_secret: get_opt("GOOGLE_CLIENT_SECRET"),
            github_client_id: get_opt("GITHUB_CLIENT_ID"),
            github_client_secret: get_opt("GITHUB_CLIENT_SECRET"),
            dropbox_client_id: get_opt("DROPBOX_CLIENT_ID"),
            dropbox_client_secret: get_opt("DROPBOX_CLIENT_SECRET"),
            aws_account_id: get_or("AWS_ACCOUNT_ID", "000000000000"),
            aws_access_key_id: get_opt("AWS_ACCESS_KEY_ID"),
            aws_secret_access_key: get_opt("AWS_SECRET_ACCESS_KEY"),
            aws_region: get_or("AWS_REGION", "us-east-1"),
            stripe_secret_key: get_opt("STRIPE_SECRET_KEY"),
            stripe_webhook_secret: get_opt("STRIPE_WEBHOOK_SECRET"),
            stripe_cloud_price_id: get_opt("STRIPE_CLOUD_PRICE_ID"),
            resend_api_key: get_opt("RESEND_API_KEY"),
            email_from: get_or("EMAIL_FROM", "ShaleDB <login@shaledb.com>"),
            supabase_url: get_opt("SUPABASE_URL"),
            supabase_anon_key: get_opt("SUPABASE_ANON_KEY"),
        }
    }

    pub fn has_supabase_auth(&self) -> bool {
        self.supabase_url.is_some() && self.supabase_anon_key.is_some()
    }

    pub fn is_https(&self) -> bool {
        self.api_public_url.starts_with("https://")
    }
}

fn load_dotenv_files(paths: &[&str]) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for p in paths {
        let Ok(raw) = std::fs::read_to_string(p) else { continue };
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let stripped = trimmed.strip_prefix("export ").unwrap_or(trimmed);
            let Some((k, v)) = stripped.split_once('=') else { continue };
            let key = k.trim();
            if key.is_empty() {
                continue;
            }
            let val = v.trim();
            let unquoted = if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
                || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
            {
                &val[1..val.len() - 1]
            } else {
                val
            };
            map.insert(key.to_string(), unquoted.to_string());
        }
    }
    map
}

fn env_opt(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|s| !s.trim().is_empty())
}
