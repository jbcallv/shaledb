use crate::discover::SourceFile;
use crate::sheet::{RawCell, RawSheet};
use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader as XmlReader;
use serde_json::{json, Value as JsonVal};
use shale_types::{Result, ShaleError};
use std::fs::{self, File};
use std::io::Read;
use std::process::Command;
use zip::ZipArchive;

pub fn read_pdf(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let bytes = fs::read(&source.path)?;
    let pages = pdf_extract::extract_text_from_mem_by_pages(&bytes)
        .map_err(|e| ShaleError::Connector(format!("pdf read failed: {e}")))?;

    let mut rows = vec![vec![
        RawCell::Str("page".into()),
        RawCell::Str("line".into()),
        RawCell::Str("text".into()),
    ]];
    for (p_idx, text) in pages.iter().enumerate() {
        for (l_idx, line) in text.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate() {
            rows.push(vec![
                RawCell::Int((p_idx + 1) as i64),
                RawCell::Int((l_idx + 1) as i64),
                RawCell::Str(line.to_string()),
            ]);
        }
    }

    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "pdf".into(),
        rows,
    }])
}

pub fn read_docx(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let file = File::open(&source.path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| ShaleError::Connector(e.to_string()))?;
    let mut doc_xml = String::new();
    archive
        .by_name("word/document.xml")
        .map_err(|e| ShaleError::Connector(format!("invalid docx: {e}")))?
        .read_to_string(&mut doc_xml)?;

    let (paragraphs, tables) = parse_docx_xml(&doc_xml)?;
    let mut sheets = Vec::new();

    if !paragraphs.is_empty() {
        let mut rows = vec![vec![RawCell::Str("line".into()), RawCell::Str("text".into())]];
        for (i, p) in paragraphs.into_iter().enumerate() {
            rows.push(vec![RawCell::Int((i + 1) as i64), RawCell::Str(p)]);
        }
        sheets.push(RawSheet {
            source_uri: source.path.display().to_string(),
            content_hash: source.content_hash.clone(),
            sheet_name: "document".into(),
            rows,
        });
    }

    for (i, tbl) in tables.into_iter().enumerate() {
        if !tbl.is_empty() {
            sheets.push(RawSheet {
                source_uri: source.path.display().to_string(),
                content_hash: source.content_hash.clone(),
                sheet_name: format!("table_{}", i + 1),
                rows: tbl,
            });
        }
    }
    Ok(sheets)
}

pub fn read_text(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let raw = fs::read_to_string(&source.path)?;
    let mut rows = vec![vec![RawCell::Str("line".into()), RawCell::Str("text".into())]];
    for (i, line) in raw.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        rows.push(vec![RawCell::Int((i + 1) as i64), RawCell::Str(line.to_string())]);
    }
    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "text".into(),
        rows,
    }])
}

pub fn read_image(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let text = if let Some(ocr) = try_tesseract(&source.path)? {
        ocr
    } else if let Some(vlm) = try_vision_llm(&source.path)? {
        vlm
    } else {
        return Err(ShaleError::Connector(
            "image OCR requires `tesseract` on PATH or SHALE_LLM_KEY for vision extraction".into(),
        ));
    };

    let mut rows = vec![vec![RawCell::Str("line".into()), RawCell::Str("text".into())]];
    for (i, line) in text.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate() {
        rows.push(vec![RawCell::Int((i + 1) as i64), RawCell::Str(line.to_string())]);
    }
    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "image_ocr".into(),
        rows,
    }])
}

fn try_tesseract(path: &std::path::Path) -> Result<Option<String>> {
    let out = match Command::new("tesseract").arg(path).arg("stdout").output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ShaleError::Connector(e.to_string())),
    };
    if !out.status.success() {
        return Err(ShaleError::Connector(String::from_utf8_lossy(&out.stderr).into_owned()));
    }
    Ok(Some(String::from_utf8_lossy(&out.stdout).into_owned()))
}

fn try_vision_llm(path: &std::path::Path) -> Result<Option<String>> {
    let Ok(api_key) = std::env::var("SHALE_LLM_KEY") else { return Ok(None) };
    let endpoint = std::env::var("SHALE_LLM_URL")
        .unwrap_or_else(|_| "https://api.openai.com/v1/chat/completions".into());
    let model = std::env::var("SHALE_LLM_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into());

    let bytes = fs::read(path)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("png");
    let body = json!({
        "model": model,
        "temperature": 0.0,
        "messages": [{
            "role": "user",
            "content": [
                { "type": "text", "text": "Transcribe all text and tables verbatim line by line." },
                { "type": "image_url", "image_url": { "url": format!("data:image/{ext};base64,{b64}") } }
            ]
        }]
    });

    let resp: JsonVal = ureq::post(&endpoint)
        .header("Authorization", &format!("Bearer {api_key}"))
        .send_json(&body)
        .map_err(|e| ShaleError::Connector(e.to_string()))?
        .body_mut()
        .read_json()
        .map_err(|e| ShaleError::Connector(e.to_string()))?;

    let text = resp
        .pointer("/choices/0/message/content")
        .and_then(JsonVal::as_str)
        .ok_or_else(|| ShaleError::Connector("empty vision response".into()))?;
    Ok(Some(text.to_string()))
}

type DocxTable = Vec<Vec<RawCell>>;

fn parse_docx_xml(xml: &str) -> Result<(Vec<String>, Vec<DocxTable>)> {
    let mut reader = XmlReader::from_str(xml);
    let mut paragraphs = Vec::new();
    let mut tables = Vec::new();
    let mut cur_table: Option<Vec<Vec<RawCell>>> = None;
    let mut cur_row: Option<Vec<RawCell>> = None;
    let mut cur_cell = String::new();
    let mut cur_para = String::new();
    let mut in_text = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                "tbl" => cur_table = Some(Vec::new()),
                "tr" if cur_table.is_some() => cur_row = Some(Vec::new()),
                "tc" if cur_row.is_some() => cur_cell.clear(),
                "p" => cur_para.clear(),
                "t" => in_text = true,
                _ => {}
            },
            Ok(Event::Text(t)) if in_text => {
                let s: &str = t.as_ref();
                if cur_row.is_some() {
                    cur_cell.push_str(s);
                } else {
                    cur_para.push_str(s);
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                "t" => in_text = false,
                "p" => {
                    if cur_row.is_some() {
                        if !cur_cell.is_empty() && !cur_cell.ends_with('\n') {
                            cur_cell.push(' ');
                        }
                    } else if !cur_para.trim().is_empty() {
                        paragraphs.push(cur_para.trim().to_string());
                    }
                }
                "tc" => {
                    if let Some(row) = cur_row.as_mut() {
                        row.push(RawCell::Str(cur_cell.trim().to_string()));
                    }
                }
                "tr" => {
                    if let (Some(tbl), Some(row)) = (cur_table.as_mut(), cur_row.take()) {
                        tbl.push(row);
                    }
                }
                "tbl" => {
                    if let Some(tbl) = cur_table.take() {
                        tables.push(tbl);
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(ShaleError::Connector(e.to_string())),
            _ => {}
        }
    }
    Ok((paragraphs, tables))
}
