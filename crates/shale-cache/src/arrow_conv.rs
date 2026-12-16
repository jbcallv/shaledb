use datafusion::arrow::array::{new_null_array, ArrayRef, BooleanBuilder, Float64Builder, Int64Builder, StringBuilder};
use datafusion::arrow::compute::cast;
use datafusion::arrow::datatypes::{DataType as ArrowType, Field, Schema as ArrowSchema, SchemaRef};
use datafusion::arrow::record_batch::RecordBatch;
use shale_types::{DataType, Result, Schema, ShaleError, Value};
use shale_verifier::VerifiedTable;
use std::collections::HashMap;
use std::sync::Arc;

pub fn arrow_schema_for(schema: &Schema) -> SchemaRef {
    let mut fields: Vec<Field> = schema
        .columns
        .iter()
        .map(|c| Field::new(&c.name, map_arrow_type(c.dtype), c.nullable))
        .collect();
    fields.push(Field::new("_provenance", ArrowType::Utf8, false));
    Arc::new(ArrowSchema::new(fields))
}

pub fn empty_record_batch(schema: &Schema) -> Result<RecordBatch> {
    Ok(RecordBatch::new_empty(arrow_schema_for(schema)))
}

pub fn merge_arrow_schemas(batches: &[RecordBatch]) -> SchemaRef {
    let mut fields: Vec<Field> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();

    for batch in batches {
        for f in batch.schema().fields() {
            if let Some(&pos) = index.get(f.name()) {
                let existing = &fields[pos];
                let widened = widen_arrow_type(existing.data_type(), f.data_type());
                fields[pos] = Field::new(existing.name(), widened, true);
            } else {
                index.insert(f.name().clone(), fields.len());
                fields.push(Field::new(f.name(), f.data_type().clone(), true));
            }
        }
    }
    Arc::new(ArrowSchema::new(fields))
}

pub fn align_batch_to_schema(batch: &RecordBatch, target: &SchemaRef) -> Result<RecordBatch> {
    let n = batch.num_rows();
    let mut cols = Vec::with_capacity(target.fields().len());
    for f in target.fields() {
        if let Ok(idx) = batch.schema().index_of(f.name()) {
            let arr = batch.column(idx);
            if arr.data_type() == f.data_type() {
                cols.push(Arc::clone(arr));
            } else {
                let casted = cast(arr, f.data_type()).map_err(|e| ShaleError::Cache(e.to_string()))?;
                cols.push(casted);
            }
        } else {
            cols.push(new_null_array(f.data_type(), n));
        }
    }
    RecordBatch::try_new(Arc::clone(target), cols).map_err(|e| ShaleError::Cache(e.to_string()))
}

fn widen_arrow_type(a: &ArrowType, b: &ArrowType) -> ArrowType {
    if a == b {
        return a.clone();
    }
    match (a, b) {
        (ArrowType::Int64, ArrowType::Float64) | (ArrowType::Float64, ArrowType::Int64) => ArrowType::Float64,
        _ => ArrowType::Utf8,
    }
}

pub fn to_record_batch(table: &VerifiedTable) -> Result<RecordBatch> {
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(table.schema.columns.len() + 1);
    let mut fields: Vec<Field> = Vec::with_capacity(table.schema.columns.len() + 1);

    for (col_idx, col) in table.schema.columns.iter().enumerate() {
        let arr = build_column_array(&table.rows, col_idx, col.dtype);
        let nullable = col.nullable || arr.null_count() > 0;
        fields.push(Field::new(&col.name, map_arrow_type(col.dtype), nullable));
        arrays.push(arr);
    }
    fields.push(Field::new("_provenance", ArrowType::Utf8, false));
    arrays.push(build_provenance_array(table));

    let arrow_schema = Arc::new(ArrowSchema::new(fields));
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
