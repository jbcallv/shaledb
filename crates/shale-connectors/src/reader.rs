use crate::discover::{SourceFile, SourceFormat};
use crate::document::{read_docx, read_image, read_pdf, read_pptx, read_text};
use crate::postgres::read_postgres_async;
use crate::sheet::{RawCell, RawSheet};
use calamine::{open_workbook_auto, Data, Reader};
use serde_json::Value as JsonVal;
use shale_types::{Result, ShaleError};
use std::collections::BTreeSet;
use std::fs;

pub fn read_sheets(source: &SourceFile) -> Result<Vec<RawSheet>> {
    match source.format {
        SourceFormat::Xlsx => read_xlsx(source),
        SourceFormat::Csv => read_csv(source),
        SourceFormat::Json => read_json(source),
        SourceFormat::Pdf => read_pdf(source),
        SourceFormat::Docx => read_docx(source),
        SourceFormat::Pptx => read_pptx(source),
        SourceFormat::Text => read_text(source),
        SourceFormat::Image => read_image(source),
        SourceFormat::Postgres => {
            let handle = tokio::runtime::Handle::try_current()
                .map_err(|e| ShaleError::Connector(format!("postgres requires tokio runtime: {e}")))?;
            tokio::task::block_in_place(|| handle.block_on(read_postgres_async(source)))
        }
    }
}

fn read_xlsx(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let mut wb = open_workbook_auto(&source.path).map_err(|e| ShaleError::Connector(e.to_string()))?;
    let names = wb.sheet_names();
    let mut sheets = Vec::with_capacity(names.len());
    for name in names {
        let range = wb.worksheet_range(&name).map_err(|e| ShaleError::Connector(e.to_string()))?;
        let rows = range
            .rows()
            .map(|r| r.iter().map(map_calamine).collect())
            .collect();
        sheets.push(RawSheet {
            source_uri: source.path.display().to_string(),
            content_hash: source.content_hash.clone(),
            sheet_name: name,
            rows,
        });
    }
    Ok(sheets)
}

fn map_calamine(cell: &Data) -> RawCell {
    match cell {
        Data::Empty => RawCell::Empty,
        Data::String(s) => RawCell::Str(s.clone()),
        Data::Float(f) => RawCell::Float(*f),
        Data::Int(i) => RawCell::Int(*i),
        Data::Bool(b) => RawCell::Bool(*b),
        Data::DateTime(dt) => dt.as_datetime().map_or_else(
            || RawCell::Str(dt.to_string()),
            |d| RawCell::Str(d.format("%Y-%m-%d").to_string()),
        ),
        Data::DateTimeIso(s) | Data::DurationIso(s) => RawCell::Str(s.clone()),
        Data::Error(e) => RawCell::Str(format!("#ERR:{e:?}")),
    }
}

fn read_csv(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_path(&source.path)
        .map_err(|e| ShaleError::Connector(e.to_string()))?;

    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| ShaleError::Connector(e.to_string()))?;
        rows.push(rec.iter().map(|s| RawCell::Str(s.to_string())).collect());
    }
    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "csv".into(),
        rows,
    }])
}

fn read_json(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let raw = fs::read_to_string(&source.path)?;
    let items: Vec<JsonVal> = match serde_json::from_str::<JsonVal>(&raw) {
        Ok(JsonVal::Array(arr)) => arr,
        Ok(obj @ JsonVal::Object(_)) => vec![obj],
        Ok(_) => return Err(ShaleError::Connector("json root must be array or object".into())),
        Err(_) => raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(serde_json::from_str)
            .collect::<std::result::Result<Vec<JsonVal>, _>>()
            .map_err(|e| ShaleError::Connector(e.to_string()))?,
    };

    let mut keys = BTreeSet::new();
    for item in &items {
        if let Some(map) = item.as_object() {
            for k in map.keys() {
                keys.insert(k.clone());
            }
        }
    }
    let headers: Vec<String> = keys.into_iter().collect();
    let mut rows = Vec::with_capacity(items.len() + 1);
    rows.push(headers.iter().cloned().map(RawCell::Str).collect());
    for item in items {
        let row = headers
            .iter()
            .map(|h| match item.get(h) {
                Some(JsonVal::String(s)) => RawCell::Str(s.clone()),
                Some(JsonVal::Number(n)) => n.as_i64().map(RawCell::Int).unwrap_or_else(|| {
                    n.as_f64().map_or(RawCell::Empty, RawCell::Float)
                }),
                Some(JsonVal::Bool(b)) => RawCell::Bool(*b),
                _ => RawCell::Empty,
            })
            .collect();
        rows.push(row);
    }

    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "json".into(),
        rows,
    }])
}
