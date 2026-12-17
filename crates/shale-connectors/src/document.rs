use crate::discover::SourceFile;
use crate::pdf_spatial::extract_spatial_tables;
use crate::sheet::{RawCell, RawSheet};
use base64::Engine;
use image::imageops::FilterType;
use quick_xml::events::Event;
use quick_xml::Reader as XmlReader;
use serde_json::{json, Value as JsonVal};
use shale_types::{Result, ShaleError};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use zip::ZipArchive;

const MAX_PDF_BYTES: u64 = 100 * 1024 * 1024;
const MAX_PDF_PAGES: usize = 1_000;
const MAX_IMAGE_PIXELS: u64 = 40_000_000;

pub fn read_pdf(source: &SourceFile) -> Result<Vec<RawSheet>> {
    if fs::metadata(&source.path)?.len() > MAX_PDF_BYTES {
        return Err(ShaleError::Connector(format!("pdf exceeds {MAX_PDF_BYTES} bytes limit")));
    }
    let bytes = fs::read(&source.path)?;
    let mut sheets = extract_spatial_tables(&bytes, &source.path.display().to_string(), &source.content_hash);

    let pages = pdf_extract::extract_text_from_mem_by_pages(&bytes)
        .map_err(|e| ShaleError::Connector(format!("pdf read failed: {e}")))?;
    if pages.len() > MAX_PDF_PAGES {
        return Err(ShaleError::Connector(format!("pdf exceeds page limit ({MAX_PDF_PAGES})")));
    }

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

    sheets.push(RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "pdf".into(),
        rows,
    });
    Ok(sheets)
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

pub fn read_pptx(source: &SourceFile) -> Result<Vec<RawSheet>> {
    let file = File::open(&source.path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| ShaleError::Connector(e.to_string()))?;

    let mut slide_names: Vec<(usize, String)> = archive
        .file_names()
        .filter_map(|name_res| {
            let name = name_res.ok()?;
            let num_str = name.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?;
            let num = num_str.parse::<usize>().ok()?;
            Some((num, name.to_string()))
        })
        .collect();
    slide_names.sort_by_key(|(n, _)| *n);

    let mut rows = vec![vec![
        RawCell::Str("slide".into()),
        RawCell::Str("line".into()),
        RawCell::Str("text".into()),
    ]];
    for (num, name) in slide_names {
        let mut xml = String::new();
        archive
            .by_name(&name)
            .map_err(|e| ShaleError::Connector(e.to_string()))?
            .read_to_string(&mut xml)?;
        for (l_idx, text) in extract_xml_paragraphs(&xml)?.into_iter().enumerate() {
            rows.push(vec![
                RawCell::Int(num as i64),
                RawCell::Int((l_idx + 1) as i64),
                RawCell::Str(text),
            ]);
        }
    }

    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "slides".into(),
        rows,
    }])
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
    let (w, h) = image::image_dimensions(&source.path)
        .map_err(|e| ShaleError::Connector(format!("image header: {e}")))?;
    if u64::from(w).saturating_mul(u64::from(h)) > MAX_IMAGE_PIXELS {
        return Err(ShaleError::Connector(format!(
            "image dimensions {w}x{h} exceed pixel limit ({MAX_IMAGE_PIXELS})"
        )));
    }
    let img = image::open(&source.path).map_err(|e| ShaleError::Connector(format!("image decode: {e}")))?;
    let width = img.width() as i64;
    let height = img.height() as i64;
    let dhash = compute_dhash(&img);
    let ocr_text = run_configured_ocr(&source.path)?.unwrap_or_default();
    let file_name = source
        .path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let rows = vec![
        vec![
            RawCell::Str("file".into()),
            RawCell::Str("width".into()),
            RawCell::Str("height".into()),
            RawCell::Str("dhash".into()),
            RawCell::Str("text".into()),
        ],
        vec![
            RawCell::Str(file_name),
            RawCell::Int(width),
            RawCell::Int(height),
            RawCell::Str(dhash),
            RawCell::Str(ocr_text.trim().to_string()),
        ],
    ];

    Ok(vec![RawSheet {
        source_uri: source.path.display().to_string(),
        content_hash: source.content_hash.clone(),
        sheet_name: "image".into(),
        rows,
    }])
}

pub fn compute_dhash(img: &image::DynamicImage) -> String {
    let small = img.grayscale().resize_exact(9, 8, FilterType::Triangle).to_luma8();
    let mut bits: u64 = 0;
    for y in 0..8 {
        for x in 0..8 {
            let left = small.get_pixel(x, y)[0];
            let right = small.get_pixel(x + 1, y)[0];
            if left > right {
                bits |= 1 << (y * 8 + x);
            }
        }
    }
    format!("{bits:016x}")
}

fn run_configured_ocr(path: &Path) -> Result<Option<String>> {
    let mode = std::env::var("SHALE_OCR").unwrap_or_else(|_| "auto".into());
    match mode.to_ascii_lowercase().as_str() {
        "none" => Ok(None),
        "tesseract" => try_cmd_ocr("tesseract", &[path.to_str().unwrap_or(""), "stdout"]),
        "vision" => try_vision_llm(path),
        custom if custom.starts_with("cmd:") => {
            let bin = custom.trim_start_matches("cmd:");
            try_cmd_ocr(bin, &[path.to_str().unwrap_or("")])
        }
        _ => {
            if let Some(txt) = try_cmd_ocr("tesseract", &[path.to_str().unwrap_or(""), "stdout"])? {
                return Ok(Some(txt));
            }
            try_vision_llm(path)
        }
    }
}

fn try_cmd_ocr(bin: &str, args: &[&str]) -> Result<Option<String>> {
    let out = match Command::new(bin).args(args).output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ShaleError::Connector(e.to_string())),
    };
    if !out.status.success() {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&out.stdout).into_owned()))
}

fn try_vision_llm(path: &Path) -> Result<Option<String>> {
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
        .unwrap_or("");
    Ok(Some(text.to_string()))
}

fn extract_xml_paragraphs(xml: &str) -> Result<Vec<String>> {
    let mut reader = XmlReader::from_str(xml);
    let mut paragraphs = Vec::new();
    let mut cur = String::new();
    let mut in_text = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.local_name().as_ref() == "p" => cur.clear(),
            Ok(Event::Start(e)) if e.local_name().as_ref() == "t" => in_text = true,
            Ok(Event::Text(t)) if in_text => cur.push_str(t.as_ref()),
            Ok(Event::End(e)) if e.local_name().as_ref() == "t" => in_text = false,
            Ok(Event::End(e)) if e.local_name().as_ref() == "p" => {
                if !cur.trim().is_empty() {
                    paragraphs.push(cur.trim().to_string());
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ShaleError::Connector(e.to_string())),
            _ => {}
        }
    }
    Ok(paragraphs)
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
