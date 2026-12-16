use crate::format::render_result_sets;
use crate::OutputFormat;
use serde_json::json;
use shale_connectors::{discover_sources, read_sheets, template_signature, CloudAuth};
use shale_engine::ShaleEngine;
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{ColumnSpec, DataType, ExecutionMode, Result, Schema, ShaleError};
use shale_verifier::verify_and_extract;
use std::path::Path;

pub async fn run_shql_file(cache_dir: &Path, file: &Path, format: OutputFormat) -> Result<()> {
    let query = std::fs::read_to_string(file)?;
    run_query(cache_dir, &query, format).await
}

pub async fn run_query(cache_dir: &Path, query: &str, format: OutputFormat) -> Result<()> {
    let trimmed = query.trim();
    let owned_query = if !trimmed.contains('\n') && trimmed.ends_with(".shql") && Path::new(trimmed).is_file() {
        Some(std::fs::read_to_string(trimmed)?)
    } else {
        None
    };
    let sql = owned_query.as_deref().unwrap_or(query);
    let engine = ShaleEngine::new(cache_dir)?;
    let result = engine.execute(sql).await?;
    println!("{}", render_result_sets(&result.result_sets, &result.batches, format)?);
    eprintln!(
        "[shale] files={} hits={} synthesized={} written={} skipped={} quarantined={} elapsed={}ms",
        result.stats.files_scanned,
        result.stats.cache_hits,
        result.stats.plans_synthesized,
        result.stats.rows_written,
        result.stats.sink_skipped,
        result.stats.quarantined_count,
        result.stats.elapsed_ms
    );
    for q in &result.quarantined {
        eprintln!("[quarantine] {} -> {}", q.source_uri, q.reason);
    }
    for v in &result.verifications {
        for w in &v.warnings {
            eprintln!("[warning] {} [{}]: {w}", v.source_uri, v.sheet_name);
        }
    }
    Ok(())
}

pub fn run_schemas(cache_dir: &Path, pattern: &str, format: OutputFormat) -> Result<()> {
    let engine = ShaleEngine::new(cache_dir)?;
    let clusters = engine.discover_schemas(pattern, &CloudAuth::from_env())?;
    if matches!(format, OutputFormat::Json) {
        println!("{}", serde_json::to_string_pretty(&json!({ "clusters": clusters })).unwrap_or_default());
        return Ok(());
    }
    for c in clusters {
        let cols: Vec<String> = c
            .columns
            .iter()
            .map(|col| format!("{}:{:?}{}", col.name, col.dtype, if col.nullable { "?" } else { "" }))
            .collect();
        println!(
            "template={} files={} sheet='{}' sample='{}'\n  columns: [{}]",
            &c.template_id[..c.template_id.len().min(12)],
            c.file_count,
            c.sheet_name,
            c.sample_file,
            cols.join(", ")
        );
    }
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
            "INT" | "INTEGER" => DataType::Int,
            "FLOAT" | "NUMBER" => DataType::Float,
            "CURRENCY" | "MONEY" => DataType::Currency,
            "DATE" => DataType::Date,
            "BOOL" | "BOOLEAN" => DataType::Bool,
            _ => return Err(ShaleError::Syntax { pos: 0, msg: format!("unknown type '{ty_clean}'") }),
        };
        cols.push(ColumnSpec { name: name.trim().to_string(), dtype, nullable, source_hint: None });
    }
    Ok(Schema::new(cols))
}
