use crate::OutputFormat;
use datafusion::arrow::array::{Array, BooleanArray, Float64Array, Int64Array, StringArray, StringViewArray};
use datafusion::arrow::datatypes::DataType as ArrowType;
use datafusion::arrow::record_batch::RecordBatch;
use datafusion::arrow::util::pretty::pretty_format_batches;
use serde_json::{Map, Value as JsonVal};
use shale_engine::ResultSet;
use shale_types::{Result, ShaleError};

pub fn render_result_sets(sets: &[ResultSet], fallback: &[RecordBatch], format: OutputFormat) -> Result<String> {
    if sets.len() <= 1 {
        return render_batches(fallback, format);
    }
    match format {
        OutputFormat::Table => {
            let mut blocks = Vec::with_capacity(sets.len());
            for s in sets {
                let tbl = pretty_format_batches(&s.batches).map_err(|e| ShaleError::Engine(e.to_string()))?;
                blocks.push(format!("=== {} ===\n{tbl}", s.name));
            }
            Ok(blocks.join("\n\n"))
        }
        OutputFormat::Csv => {
            let mut blocks = Vec::with_capacity(sets.len());
            for s in sets {
                blocks.push(format!("# {}\n{}", s.name, render_csv(&s.batches)?));
            }
            Ok(blocks.join("\n\n"))
        }
        OutputFormat::Json => {
            let mut out = Vec::with_capacity(sets.len());
            for s in sets {
                let raw = render_json(&s.batches)?;
                let rows: JsonVal = serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!([]));
                out.push(serde_json::json!({ "name": s.name, "rows": rows }));
            }
            serde_json::to_string_pretty(&serde_json::json!({ "result_sets": out }))
                .map_err(|e| ShaleError::Engine(e.to_string()))
        }
    }
}

pub fn render_batches(batches: &[RecordBatch], format: OutputFormat) -> Result<String> {
    match format {
        OutputFormat::Table => pretty_format_batches(batches)
            .map(|d| d.to_string())
            .map_err(|e| ShaleError::Engine(e.to_string())),
        OutputFormat::Json => render_json(batches),
        OutputFormat::Csv => render_csv(batches),
    }
}

fn render_json(batches: &[RecordBatch]) -> Result<String> {
    let mut rows = Vec::new();
    for batch in batches {
        let schema = batch.schema();
        for r in 0..batch.num_rows() {
            let mut obj = Map::new();
            for (c, field) in schema.fields().iter().enumerate() {
                obj.insert(field.name().clone(), cell_to_json(batch, c, r));
            }
            rows.push(JsonVal::Object(obj));
        }
    }
    serde_json::to_string_pretty(&rows).map_err(|e| ShaleError::Engine(e.to_string()))
}

fn sanitize_csv_formula(s: &str) -> String {
    let trimmed = s.trim_start_matches([' ', '\t', '\r']);
    let dangerous = s.starts_with(['\t', '\r'])
        || trimmed.starts_with(['=', '+', '@'])
        || (trimmed.starts_with('-') && trimmed.parse::<f64>().is_err());
    if dangerous {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn render_csv(batches: &[RecordBatch]) -> Result<String> {
    let Some(first) = batches.first() else { return Ok(String::new()) };
    let mut lines = Vec::new();
    let header: Vec<String> = first.schema().fields().iter().map(|f| f.name().clone()).collect();
    lines.push(header.join(","));

    for batch in batches {
        for r in 0..batch.num_rows() {
            let vals: Vec<String> = (0..batch.num_columns())
                .map(|c| match cell_to_json(batch, c, r) {
                    JsonVal::Null => String::new(),
                    JsonVal::String(s) => format!("\"{}\"", sanitize_csv_formula(&s).replace('"', "\"\"")),
                    other => other.to_string(),
                })
                .collect();
            lines.push(vals.join(","));
        }
    }
    Ok(lines.join("\n"))
}

fn cell_to_json(batch: &RecordBatch, col: usize, row: usize) -> JsonVal {
    let arr = batch.column(col);
    if arr.is_null(row) {
        return JsonVal::Null;
    }
    match arr.data_type() {
        ArrowType::Utf8 => arr
            .as_any()
            .downcast_ref::<StringArray>()
            .map_or(JsonVal::Null, |a| JsonVal::String(a.value(row).to_string())),
        ArrowType::Utf8View => arr
            .as_any()
            .downcast_ref::<StringViewArray>()
            .map_or(JsonVal::Null, |a| JsonVal::String(a.value(row).to_string())),
        ArrowType::Int64 => arr
            .as_any()
            .downcast_ref::<Int64Array>()
            .map_or(JsonVal::Null, |a| JsonVal::from(a.value(row))),
        ArrowType::Float64 => arr
            .as_any()
            .downcast_ref::<Float64Array>()
            .and_then(|a| serde_json::Number::from_f64(a.value(row)).map(JsonVal::Number))
            .unwrap_or(JsonVal::Null),
        ArrowType::Boolean => arr
            .as_any()
            .downcast_ref::<BooleanArray>()
            .map_or(JsonVal::Null, |a| JsonVal::Bool(a.value(row))),
        _ => JsonVal::Null,
    }
}
