use crate::sheet::RawSheet;

pub fn template_signature(sheet: &RawSheet) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(sheet.sheet_name.as_bytes());
    hasher.update(&sheet.col_count().to_le_bytes());

    let sample_rows = sheet.rows.len().min(20);
    for (r_idx, row) in sheet.rows.iter().take(sample_rows).enumerate() {
        let pattern: Vec<u8> = row.iter().map(|c| c.kind_code()).collect();
        hasher.update(&(r_idx as u32).to_le_bytes());
        hasher.update(&pattern);
    }
    hasher.finalize().to_hex()[..16].to_string()
}
