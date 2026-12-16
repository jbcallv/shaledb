mod commands;
mod format;
mod mcp;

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
    Inspect {
        pattern: String,
    },
    Verify {
        pattern: String,
        #[arg(long)]
        schema: String,
    },
    Mcp,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let res = match cli.cmd {
        Command::Query { query, format } => commands::run_query(&cli.cache_dir, &query, format).await,
        Command::Inspect { pattern } => commands::run_inspect(&pattern),
        Command::Verify { pattern, schema } => commands::run_verify(&pattern, &schema),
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
