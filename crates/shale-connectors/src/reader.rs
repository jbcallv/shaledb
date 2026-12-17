use crate::discover::{SourceFile, SourceFormat};
use crate::document::{read_docx, read_image, read_pdf, read_pptx, read_text};
use crate::postgres::read_postgres_async;
use crate::sheet::{RawCell, RawSheet};
use calamine::{open_workbook_auto, Data, Reader, SheetVisible};
use serde_json::Value as JsonVal;
use shale_types::{Result, ShaleError};
use std::collections::BTreeSet;
use std::fs;

const MAX_SHEET_CELLS: usize = 2_000_000;
const MAX_SHEET_COLS: usize = 2_048;
const MAX_JSON_BYTES: u64 = 64 * 1024 * 1024;
const MAX_JSON_KEYS: usize = 1_024;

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
    match open_workbook_auto(&source.path) {
        Ok(mut wb) => {
            let meta = wb.sheets_metadata().to_vec();
            let visible_names: Vec<String> = if meta.is_empty() {
                wb.sheet_names()
            } else {
                meta.into_iter()
                    .filter(|s| s.visible == SheetVisible::Visible)
                    .map(|s| s.name)
                    .collect()
            };
            let mut sheets = Vec::with_capacity(visible_names.len());
            for name in visible_names {
                let range = wb.worksheet_range(&name).map_err(|e| ShaleError::Connector(e.to_string()))?;
                if range.width() > MAX_SHEET_COLS || range.height().saturating_mul(range.width()) > MAX_SHEET_CELLS {
                    return Err(ShaleError::Connector(format!(
                        "sheet '{name}' exceeds decode bounds ({}x{})",
                        range.height(),
                        range.width()
                    )));
                }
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
        Err(cal_err) => {
            if let Ok(raw) = fs::read_to_string(&source.path) {
                let lower = raw.trim_start().to_ascii_lowercase();
                if lower.starts_with("<html") || lower.starts_with("<!doctype") || lower.starts_with("<table") {
                    return Ok(parse_html_tables(&raw, &source.path.display().to_string(), &source.content_hash));
                }
            }
            if source.path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("xls")) {
                return Err(ShaleError::Connector(format!(
                    "could not read legacy .xls '{}' ({cal_err}) — re-save as .xlsx or .csv",
                    source.path.display()
                )));
            }
            Err(ShaleError::Connector(cal_err.to_string()))
        }
    }
}

fn parse_html_tables(html: &str, source_uri: &str, content_hash: &str) -> Vec<RawSheet> {
    let mut rows = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(tr_start) = lower[pos..].find("<tr") {
        let abs_start = pos + tr_start;
        let Some(tr_end) = lower[abs_start..].find("</tr>") else { break };
        let row_slice = &html[abs_start..abs_start + tr_end];
        let row_lower = &lower[abs_start..abs_start + tr_end];
        let mut cells = Vec::new();
        let mut cpos = 0usize;
        while let Some(td_off) = row_lower[cpos..].find("<td").or_else(|| row_lower[cpos..].find("<th")) {
            let tag_start = cpos + td_off;
            let Some(gt) = row_lower[tag_start..].find('>') else { break };
            let val_start = tag_start + gt + 1;
            let end_rel = row_lower[val_start..]
                .find("</td>")
                .or_else(|| row_lower[val_start..].find("</th>"));
            let Some(end_off) = end_rel else { break };
            cells.push(RawCell::Str(strip_html_tags(&row_slice[val_start..val_start + end_off])));
            cpos = val_start + end_off + 5;
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        pos = abs_start + tr_end + 5;
    }
    vec![RawSheet {
        source_uri: source_uri.to_string(),
        content_hash: content_hash.to_string(),
        sheet_name: "html_table".into(),
        rows,
    }]
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&amp;", "&").trim().to_string()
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
    let meta_len = fs::metadata(&source.path)?.len();
    if meta_len > MAX_JSON_BYTES {
        return Err(ShaleError::Connector(format!("json file exceeds {MAX_JSON_BYTES} bytes limit")));
    }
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
                if keys.len() > MAX_JSON_KEYS {
                    return Err(ShaleError::Connector(format!(
                        "json distinct keys exceed limit ({MAX_JSON_KEYS})"
                    )));
                }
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
