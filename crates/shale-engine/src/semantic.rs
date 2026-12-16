use datafusion::arrow::array::{Array, BooleanArray, StringArray, StringViewArray};
use datafusion::arrow::compute::filter_record_batch;
use datafusion::arrow::datatypes::DataType as ArrowType;
use datafusion::arrow::record_batch::RecordBatch;
use shale_types::{Result, ShaleError};
use std::collections::HashSet;

pub fn filter_batches_semantically(
    batches: Vec<RecordBatch>,
    predicates: &[String],
) -> Result<Vec<RecordBatch>> {
    if predicates.is_empty() {
        return Ok(batches);
    }

    let mut out = Vec::with_capacity(batches.len());
    for batch in batches {
        let mask = build_mask(&batch, predicates);
        let filtered = filter_record_batch(&batch, &mask).map_err(|e| ShaleError::Engine(e.to_string()))?;
        if filtered.num_rows() > 0 {
            out.push(filtered);
        }
    }
    Ok(out)
}

fn build_mask(batch: &RecordBatch, predicates: &[String]) -> BooleanArray {
    let string_col_indices: Vec<usize> = batch
        .schema()
        .fields()
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            matches!(f.data_type(), ArrowType::Utf8 | ArrowType::Utf8View) && f.name() != "_provenance"
        })
        .map(|(i, _)| i)
        .collect();

    let mut flags = Vec::with_capacity(batch.num_rows());
    for row in 0..batch.num_rows() {
        let row_text = string_col_indices
            .iter()
            .filter_map(|&idx| read_str(batch.column(idx).as_ref(), row))
            .collect::<Vec<_>>()
            .join(" ");

        let matches_all = predicates.iter().all(|pred| semantic_score(&row_text, pred) >= 0.16);
        flags.push(matches_all);
    }
    BooleanArray::from(flags)
}

pub fn semantic_score(haystack: &str, query: &str) -> f64 {
    let h_lower = haystack.to_ascii_lowercase();
    let q_terms = tokenize_terms(query);
    if q_terms.is_empty() {
        return 1.0;
    }

    let term_hits = q_terms
        .iter()
        .filter(|t| h_lower.contains(t.as_str()))
        .count() as f64;
    let token_score = term_hits / q_terms.len() as f64;
    if token_score > 0.0 {
        return token_score.max(0.25);
    }

    let q_grams = trigrams(&q_terms.join(" "));
    let h_grams = trigrams(&h_lower);
    if q_grams.is_empty() || h_grams.is_empty() {
        return 0.0;
    }
    let overlap = q_grams.intersection(&h_grams).count() as f64;
    overlap / ((q_grams.len() as f64).sqrt() * (h_grams.len() as f64).sqrt())
}

fn tokenize_terms(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|t| t.len() >= 3 && !matches!(t.as_str(), "the" | "and" | "for" | "with" | "about" | "mentions"))
        .collect()
}

fn trigrams(s: &str) -> HashSet<[u8; 3]> {
    let bytes = s.as_bytes();
    if bytes.len() < 3 {
        return HashSet::new();
    }
    bytes.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
}

fn read_str(arr: &dyn Array, row: usize) -> Option<&str> {
    if arr.is_null(row) {
        return None;
    }
    if let Some(a) = arr.as_any().downcast_ref::<StringArray>() {
        return Some(a.value(row));
    }
    if let Some(a) = arr.as_any().downcast_ref::<StringViewArray>() {
        return Some(a.value(row));
    }
    None
}
