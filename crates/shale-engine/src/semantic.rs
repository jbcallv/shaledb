use datafusion::arrow::array::{Array, BooleanArray, StringArray, StringViewArray};
use datafusion::arrow::compute::filter_record_batch;
use datafusion::arrow::datatypes::DataType as ArrowType;
use datafusion::arrow::record_batch::RecordBatch;
use shale_types::{Result, ShaleError};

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
            .join(" ")
            .to_ascii_lowercase();

        let matches_all = predicates.iter().all(|pred| matches_terms(&row_text, pred));
        flags.push(matches_all);
    }
    BooleanArray::from(flags)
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

fn matches_terms(haystack: &str, predicate: &str) -> bool {
    let terms: Vec<String> = predicate
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|t| t.len() >= 3 && !matches!(t.as_str(), "the" | "and" | "for" | "with" | "about" | "mentions"))
        .collect();

    if terms.is_empty() {
        return true;
    }
    terms.iter().any(|t| haystack.contains(t))
}
