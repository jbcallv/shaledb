use crate::format::render_batches;
use crate::OutputFormat;
use shale_connectors::{discover_sources, read_sheets, template_signature};
use shale_engine::ShaleEngine;
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{ColumnSpec, DataType, ExecutionMode, Result, Schema, ShaleError};
use shale_verifier::verify_and_extract;
use std::path::Path;

pub async fn run_query(cache_dir: &Path, query: &str, format: OutputFormat) -> Result<()> {
    let engine = ShaleEngine::new(cache_dir)?;
    let result = engine.execute(query).await?;
    println!("{}", render_batches(&result.batches, format)?);
    eprintln!(
        "[shale] files={} hits={} synthesized={} written={} skipped={} elapsed={}ms",
        result.stats.files_scanned,
        result.stats.cache_hits,
        result.stats.plans_synthesized,
        result.stats.rows_written,
        result.stats.sink_skipped,
        result.stats.elapsed_ms
    );
    Ok(())
}

pub fn run_inspect(pattern: &str) -> Result<()> {
    let sources = discover_sources(pattern)?;
    for src in sources {
        let sheets = read_sheets(&src)?;
        println!("{} ({:?}, hash={})", src.path.display(), src.format, &src.content_hash[..12]);
        for sheet in sheets {
            let sig = template_signature(&sheet);
            println!("  sheet='{}' rows={} cols={} template={}", sheet.sheet_name, sheet.rows.len(), sheet.col_count(), sig);
            for (r, row) in sheet.rows.iter().take(6).enumerate() {
                let preview: Vec<String> = row.iter().map(|c| c.as_text()).collect();
                println!("    R{}: {:?}", r + 1, preview);
            }
        }
    }
    Ok(())
}

pub fn run_verify(pattern: &str, schema_str: &str) -> Result<()> {
    let schema = parse_cli_schema(schema_str)?;
    let sources = discover_sources(pattern)?;
    for src in sources {
        for sheet in read_sheets(&src)? {
            if sheet.rows.is_empty() {
                continue;
            }
            let plan = StructuralSynthesizer.synthesize(&sheet, &schema)?;
            let verified = verify_and_extract(&sheet, &plan, ExecutionMode::Strict)?;
            println!(
                "PASS {} [{}]: rows={} skipped={} total_checks={}",
                verified.report.source_uri,
                verified.report.sheet_name,
                verified.report.rows_extracted,
                verified.report.rows_skipped,
                verified.report.checks_passed
            );
        }
    }
    Ok(())
}

pub fn parse_cli_schema(raw: &str) -> Result<Schema> {
    let mut cols = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, ty) = part
            .split_once(':')
            .ok_or_else(|| ShaleError::Syntax { pos: 0, msg: format!("invalid field '{part}', use name:TYPE") })?;
        let nullable = ty.ends_with('?');
        let ty_clean = ty.trim_end_matches('?').trim().to_ascii_uppercase();
        let dtype = match ty_clean.as_str() {
            "STRING" | "TEXT" => DataType::String,
            "INT" => DataType::Int,
            "FLOAT" => DataType::Float,
            "CURRENCY" => DataType::Currency,
            "DATE" => DataType::Date,
            "BOOL" => DataType::Bool,
            _ => return Err(ShaleError::Syntax { pos: 0, msg: format!("unknown type '{ty_clean}'") }),
        };
        cols.push(ColumnSpec { name: name.trim().to_string(), dtype, nullable });
    }
    Ok(Schema::new(cols))
}
