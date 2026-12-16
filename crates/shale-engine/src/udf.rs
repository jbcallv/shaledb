use datafusion::arrow::array::{Array, ArrayRef, BooleanBuilder, Float64Builder, Int64Builder, StringArray};
use datafusion::arrow::datatypes::DataType as ArrowType;
use datafusion::common::Result as DfResult;
use datafusion::logical_expr::{create_udf, ColumnarValue, ScalarUDF, Volatility};
use datafusion::prelude::SessionContext;
use std::sync::Arc;
use strsim::jaro_winkler;

pub fn build_udfs() -> Vec<ScalarUDF> {
    vec![similarity_udf(), fuzzy_match_udf(), hamming_dist_udf()]
}

pub fn register_udfs(ctx: &SessionContext) {
    for udf in build_udfs() {
        ctx.register_udf(udf);
    }
}

fn similarity_udf() -> ScalarUDF {
    let fun = Arc::new(|args: &[ColumnarValue]| -> DfResult<ColumnarValue> {
        let arrays = ColumnarValue::values_to_arrays(args)?;
        let a = arrays[0].as_any().downcast_ref::<StringArray>().unwrap();
        let b = arrays[1].as_any().downcast_ref::<StringArray>().unwrap();
        let mut out = Float64Builder::with_capacity(a.len());
        for i in 0..a.len() {
            if a.is_null(i) || b.is_null(i) {
                out.append_null();
            } else {
                out.append_value(score_similarity(a.value(i), b.value(i)));
            }
        }
        Ok(ColumnarValue::Array(Arc::new(out.finish()) as ArrayRef))
    });
    create_udf(
        "similarity",
        vec![ArrowType::Utf8, ArrowType::Utf8],
        ArrowType::Float64,
        Volatility::Immutable,
        fun,
    )
}

fn fuzzy_match_udf() -> ScalarUDF {
    let fun = Arc::new(|args: &[ColumnarValue]| -> DfResult<ColumnarValue> {
        let arrays = ColumnarValue::values_to_arrays(args)?;
        let a = arrays[0].as_any().downcast_ref::<StringArray>().unwrap();
        let b = arrays[1].as_any().downcast_ref::<StringArray>().unwrap();
        let thresh = arrays[2]
            .as_any()
            .downcast_ref::<datafusion::arrow::array::Float64Array>()
            .unwrap();
        let mut out = BooleanBuilder::with_capacity(a.len());
        for i in 0..a.len() {
            if a.is_null(i) || b.is_null(i) || thresh.is_null(i) {
                out.append_null();
            } else {
                out.append_value(score_similarity(a.value(i), b.value(i)) >= thresh.value(i));
            }
        }
        Ok(ColumnarValue::Array(Arc::new(out.finish()) as ArrayRef))
    });
    create_udf(
        "fuzzy_match",
        vec![ArrowType::Utf8, ArrowType::Utf8, ArrowType::Float64],
        ArrowType::Boolean,
        Volatility::Immutable,
        fun,
    )
}

fn hamming_dist_udf() -> ScalarUDF {
    let fun = Arc::new(|args: &[ColumnarValue]| -> DfResult<ColumnarValue> {
        let arrays = ColumnarValue::values_to_arrays(args)?;
        let a = arrays[0].as_any().downcast_ref::<StringArray>().unwrap();
        let b = arrays[1].as_any().downcast_ref::<StringArray>().unwrap();
        let mut out = Int64Builder::with_capacity(a.len());
        for i in 0..a.len() {
            if a.is_null(i) || b.is_null(i) {
                out.append_null();
            } else {
                let va = u64::from_str_radix(a.value(i).trim(), 16).unwrap_or(0);
                let vb = u64::from_str_radix(b.value(i).trim(), 16).unwrap_or(0);
                out.append_value((va ^ vb).count_ones() as i64);
            }
        }
        Ok(ColumnarValue::Array(Arc::new(out.finish()) as ArrayRef))
    });
    create_udf(
        "hamming_dist",
        vec![ArrowType::Utf8, ArrowType::Utf8],
        ArrowType::Int64,
        Volatility::Immutable,
        fun,
    )
}

fn score_similarity(a: &str, b: &str) -> f64 {
    let na = norm(a);
    let nb = norm(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    jaro_winkler(&na, &nb)
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
