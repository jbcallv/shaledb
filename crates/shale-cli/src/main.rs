mod commands;
mod format;
mod mcp;
mod server;

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "shale", version, about = "Zero-ETL neuro-symbolic query engine for messy files")]
struct Cli {
    #[arg(long, default_value = ".shale_cache")]
    cache_dir: PathBuf,

    #[command(subcommand)]
    cmd: Command,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Csv,
}

#[derive(Subcommand)]
enum Command {
    Query {
        query: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
        format: OutputFormat,
    },
    Run {
        file: PathBuf,
        #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
        format: OutputFormat,
    },
    Inspect {
        pattern: String,
    },
    Schemas {
        pattern: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
        format: OutputFormat,
    },
    Verify {
        pattern: String,
        #[arg(long)]
        schema: String,
    },
    Serve {
        #[arg(long, default_value = "127.0.0.1:8080")]
        addr: String,
        #[arg(long, default_value_t = false)]
        cloud_only: bool,
    },
    Cloud {
        #[arg(long, default_value = "0.0.0.0:8787")]
        addr: String,
        #[arg(long)]
        engine_url: Option<String>,
        #[arg(long, default_value_t = false)]
        local: bool,
    },
    Mcp,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let res = match cli.cmd {
        Command::Query { query, format } => commands::run_query(&cli.cache_dir, &query, format).await,
        Command::Run { file, format } => commands::run_shql_file(&cli.cache_dir, &file, format).await,
        Command::Inspect { pattern } => commands::run_inspect(&pattern),
        Command::Schemas { pattern, format } => commands::run_schemas(&cli.cache_dir, &pattern, format),
        Command::Verify { pattern, schema } => commands::run_verify(&pattern, &schema),
        Command::Serve { addr, cloud_only } => server::serve_http(&cli.cache_dir, &addr, cloud_only).await,
        Command::Cloud { addr, engine_url, local } => run_cloud(&cli.cache_dir, &addr, engine_url, local).await,
        Command::Mcp => mcp::serve(&cli.cache_dir).await,
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run_cloud(
    cache_dir: &std::path::Path,
    addr: &str,
    engine_url: Option<String>,
    local: bool,
) -> shale_types::Result<()> {
    let default_host = if local { "127.0.0.1" } else { "0.0.0.0" };
    let resolved_addr = if addr == "0.0.0.0:8787" {
        std::env::var("CLOUD_ADDR")
            .ok()
            .filter(|a| !a.trim().is_empty())
            .or_else(|| {
                std::env::var("PORT")
                    .ok()
                    .filter(|p| !p.trim().is_empty())
                    .map(|p| format!("{default_host}:{p}"))
            })
            .unwrap_or_else(|| format!("{default_host}:8787"))
    } else {
        addr.to_string()
    };

    let env_engine = engine_url.or_else(|| std::env::var("SHALE_ENGINE_URL").ok().filter(|u| !u.trim().is_empty()));
    let resolved_engine = match env_engine {
        Some(u) => u,
        None if local => {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let bound = listener.local_addr()?;
            let dir = cache_dir.to_path_buf();
            tokio::spawn(async move {
                let _ = server::serve_listener(&dir, listener, false).await;
            });
            format!("http://{bound}")
        }
        None => "http://127.0.0.1:8080".into(),
    };

    let cfg = shale_cloud::config::CloudConfig::from_env(
        cache_dir.to_path_buf(),
        resolved_engine,
        local,
    );
    shale_cloud::serve_cloud(cfg, &resolved_addr).await
}
