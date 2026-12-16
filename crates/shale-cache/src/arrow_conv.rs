use datafusion::arrow::array::{ArrayRef, BooleanBuilder, Float64Builder, Int64Builder, StringBuilder};
use datafusion::arrow::datatypes::{DataType as ArrowType, Field, Schema as ArrowSchema};
use datafusion::arrow::record_batch::RecordBatch;
use shale_types::{DataType, Result, ShaleError, Value};
use shale_verifier::VerifiedTable;
use std::sync::Arc;

pub fn to_record_batch(table: &VerifiedTable) -> Result<RecordBatch> {
    let mut fields: Vec<Field> = table
        .schema
        .columns
        .iter()
        .map(|c| Field::new(&c.name, map_arrow_type(c.dtype), c.nullable))
        .collect();
    fields.push(Field::new("_provenance", ArrowType::Utf8, false));

    let arrow_schema = Arc::new(ArrowSchema::new(fields));
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(table.schema.columns.len() + 1);

    for (col_idx, col) in table.schema.columns.iter().enumerate() {
        arrays.push(build_column_array(&table.rows, col_idx, col.dtype));
    }
    arrays.push(build_provenance_array(table));

    RecordBatch::try_new(arrow_schema, arrays).map_err(|e| ShaleError::Cache(e.to_string()))
}

fn map_arrow_type(dtype: DataType) -> ArrowType {
    match dtype {
        DataType::String | DataType::Date => ArrowType::Utf8,
        DataType::Int => ArrowType::Int64,
        DataType::Float | DataType::Currency => ArrowType::Float64,
        DataType::Bool => ArrowType::Boolean,
    }
}

fn build_column_array(rows: &[Vec<Value>], col_idx: usize, dtype: DataType) -> ArrayRef {
    match dtype {
        DataType::String | DataType::Date => {
            let mut b = StringBuilder::with_capacity(rows.len(), rows.len() * 16);
            for r in rows {
                match r.get(col_idx) {
                    Some(Value::Str(s)) => b.append_value(s),
                    _ => b.append_null(),
                }
            }
            Arc::new(b.finish())
        }
        DataType::Int => {
            let mut b = Int64Builder::with_capacity(rows.len());
            for r in rows {
                match r.get(col_idx) {
                    Some(Value::Int(v)) => b.append_value(*v),
                    _ => b.append_null(),
                }
            }
            Arc::new(b.finish())
        }
        DataType::Float | DataType::Currency => {
            let mut b = Float64Builder::with_capacity(rows.len());
            for r in rows {
                match r.get(col_idx).and_then(Value::as_f64) {
                    Some(v) => b.append_value(v),
                    None => b.append_null(),
                }
            }
            Arc::new(b.finish())
        }
        DataType::Bool => {
            let mut b = BooleanBuilder::with_capacity(rows.len());
            for r in rows {
                match r.get(col_idx) {
                    Some(Value::Bool(v)) => b.append_value(*v),
                    _ => b.append_null(),
                }
            }
            Arc::new(b.finish())
        }
    }
}

fn build_provenance_array(table: &VerifiedTable) -> ArrayRef {
    let mut b = StringBuilder::with_capacity(table.provenance.len(), table.provenance.len() * 32);
    for p in &table.provenance {
        b.append_value(format!("{}#{}:R{}", p.source_uri, p.sheet, p.row));
    }
    Arc::new(b.finish())
}
