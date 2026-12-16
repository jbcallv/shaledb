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
        Command::Serve { addr } => server::serve_http(&cli.cache_dir, &addr).await,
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
