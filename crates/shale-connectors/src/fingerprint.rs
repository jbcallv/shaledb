use crate::sheet::{RawCell, RawSheet};

pub fn template_signature(sheet: &RawSheet) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(sheet.sheet_name.as_bytes());
    hasher.update(&sheet.col_count().to_le_bytes());

    let mut hashed_header_row = false;
    let sample_rows = sheet.rows.len().min(20);
    for (r_idx, row) in sheet.rows.iter().take(sample_rows).enumerate() {
        let pattern: Vec<u8> = row.iter().map(|c| c.kind_code()).collect();
        hasher.update(&(r_idx as u32).to_le_bytes());
        hasher.update(&pattern);

        if r_idx < 15 {
            hash_row_labels(&mut hasher, r_idx, row, &mut hashed_header_row);
        }
    }
    hasher.finalize().to_hex()[..16].to_string()
}

fn hash_row_labels(hasher: &mut blake3::Hasher, r_idx: usize, row: &[RawCell], hashed_header_row: &mut bool) {
    let mut plain_labels = Vec::new();
    let has_numeric = row.iter().any(|c| matches!(c, RawCell::Int(_) | RawCell::Float(_)));
    for (c_idx, cell) in row.iter().enumerate() {
        let RawCell::Str(s) = cell else { continue };
        let t = s.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((k, _)) = t.split_once(':') {
            hasher.update(b"kv");
            hasher.update(&(c_idx as u16).to_le_bytes());
            hasher.update(k.trim().to_ascii_lowercase().as_bytes());
        } else if !has_numeric && !t.contains('$') {
            plain_labels.push((c_idx, t.to_ascii_lowercase()));
        }
    }
    if !*hashed_header_row && plain_labels.len() >= 2 {
        hasher.update(b"hdr");
        hasher.update(&(r_idx as u16).to_le_bytes());
        for (c_idx, lbl) in plain_labels {
            hasher.update(&(c_idx as u16).to_le_bytes());
            hasher.update(lbl.as_bytes());
            hasher.update(&[0]);
        }
        *hashed_header_row = true;
    }
}
