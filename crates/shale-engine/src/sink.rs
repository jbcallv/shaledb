use bytes::Bytes;
use datafusion::arrow::array::{ArrayRef, LargeStringArray, StringArray, StringViewArray};
use datafusion::arrow::csv::WriterBuilder as CsvWriterBuilder;
use datafusion::arrow::datatypes::{DataType as ArrowType, SchemaRef};
use datafusion::arrow::ipc::writer::FileWriter as IpcWriter;
use datafusion::arrow::record_batch::RecordBatch;
use datafusion::parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use datafusion::parquet::arrow::ArrowWriter;
use datafusion::parquet::file::properties::WriterProperties;
use shale_cache::ShaleCache;
use shale_connectors::{write_postgres_csv, PgColType, PgColumn, PgWriteMode};
use shale_lang::{IntoSink, SinkKind, SinkMode};
use shale_types::{Result, ShaleError};
use std::borrow::Cow;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn project_batches(
    schema: &SchemaRef,
    batches: &[RecordBatch],
    values: &[String],
) -> Result<(SchemaRef, Vec<RecordBatch>)> {
    if values.is_empty() {
        return Ok((Arc::clone(schema), batches.to_vec()));
    }
    let indices: Vec<usize> = values
        .iter()
        .map(|name| {
            schema
                .index_of(name)
                .map_err(|_| ShaleError::Engine(format!("VALUES column '{name}' not found in query output")))
        })
        .collect::<Result<_>>()?;

    let projected_schema = Arc::new(
        schema
            .project(&indices)
            .map_err(|e| ShaleError::Engine(e.to_string()))?,
    );
    let projected = batches
        .iter()
        .map(|b| b.project(&indices).map_err(|e| ShaleError::Engine(e.to_string())))
        .collect::<Result<_>>()?;
    Ok((projected_schema, projected))
}

pub async fn execute_sink(
    cache: &ShaleCache,
    sink: &IntoSink,
    schema: &SchemaRef,
    batches: &[RecordBatch],
) -> Result<(usize, bool)> {
    let row_count: usize = batches.iter().map(RecordBatch::num_rows).sum();
    let (sink_key, sig) = sink_signature(sink, schema, batches)?;

    if sink.mode == SinkMode::Sync
        && cache.get_sink_state(&sink_key)?.as_deref() == Some(sig.as_str())
        && local_target_ready(sink)
    {
        return Ok((0, true));
    }

    let written = match sink.kind {
        SinkKind::Parquet => write_parquet_sink(Path::new(&sink.target), schema, batches, sink.mode)?,
        SinkKind::Csv => write_csv_sink(Path::new(&sink.target), schema, batches, sink.mode)?,
        SinkKind::Postgres => {
            let table = sink
                .table
                .as_deref()
                .ok_or_else(|| ShaleError::Engine("INTO postgres(...) missing table".into()))?;
            let pg_cols = to_pg_columns(schema);
            let chunks = batches_to_csv_chunks(batches)?;
            let pg_mode = match sink.mode {
                SinkMode::Append => PgWriteMode::Append,
                SinkMode::Replace | SinkMode::Sync => PgWriteMode::Replace,
            };
            write_postgres_csv(&sink.target, table, &pg_cols, chunks, pg_mode).await?
        }
    };

    if sink.mode == SinkMode::Sync {
        cache.put_sink_state(&sink_key, &sig)?;
    }

    let _ = row_count;
    Ok((written, false))
}

fn local_target_ready(sink: &IntoSink) -> bool {
    match sink.kind {
        SinkKind::Parquet | SinkKind::Csv => Path::new(&sink.target).exists(),
        SinkKind::Postgres => true,
    }
}

fn sink_signature(sink: &IntoSink, schema: &SchemaRef, batches: &[RecordBatch]) -> Result<(String, String)> {
    let key = format!("{:?}:{}:{}", sink.kind, sink.target, sink.table.as_deref().unwrap_or(""));
    let mut hasher = blake3::Hasher::new();
    let mut ipc = IpcWriter::try_new(&mut hasher, schema).map_err(|e| ShaleError::Engine(e.to_string()))?;
    for batch in batches {
        ipc.write(batch).map_err(|e| ShaleError::Engine(e.to_string()))?;
    }
    ipc.finish().map_err(|e| ShaleError::Engine(e.to_string()))?;
    Ok((key, hasher.finalize().to_hex().to_string()))
}

fn write_parquet_sink(
    path: &Path,
    schema: &SchemaRef,
    batches: &[RecordBatch],
    mode: SinkMode,
) -> Result<usize> {
    if mode == SinkMode::Append && batches.is_empty() && path.exists() {
        return Ok(0);
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    let tmp = tmp_path(path);
    let props = WriterProperties::builder().build();
    let file = File::create(&tmp)?;
    let mut writer = ArrowWriter::try_new(file, Arc::clone(schema), Some(props))
        .map_err(|e| ShaleError::Engine(e.to_string()))?;

    let mut written = 0usize;
    if mode == SinkMode::Append && path.exists() {
        let existing = File::open(path)?;
        let reader = ParquetRecordBatchReaderBuilder::try_new(existing)
            .map_err(|e| ShaleError::Engine(e.to_string()))?
            .build()
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        for res in reader {
            let b = res.map_err(|e| ShaleError::Engine(e.to_string()))?;
            writer.write(&b).map_err(|e| ShaleError::Engine(e.to_string()))?;
        }
    }

    for batch in batches {
        if batch.num_rows() > 0 {
            written += batch.num_rows();
            writer.write(batch).map_err(|e| ShaleError::Engine(e.to_string()))?;
        }
    }
    writer.close().map_err(|e| ShaleError::Engine(e.to_string()))?;
    fs::rename(&tmp, path)?;
    Ok(written)
}

fn sanitize_csv_str(s: &str) -> Cow<'_, str> {
    let trimmed = s.trim_start_matches([' ', '\t', '\r']);
    let dangerous = s.starts_with(['\t', '\r'])
        || trimmed.starts_with(['=', '+', '@'])
        || (trimmed.starts_with('-') && trimmed.parse::<f64>().is_err());
    if dangerous {
        Cow::Owned(format!("'{s}"))
    } else {
        Cow::Borrowed(s)
    }
}

fn sanitize_csv_batches(batches: &[RecordBatch]) -> Result<Vec<RecordBatch>> {
    let mut out = Vec::with_capacity(batches.len());
    for batch in batches {
        let mut cols: Vec<ArrayRef> = Vec::with_capacity(batch.num_columns());
        let mut changed = false;
        for col in batch.columns() {
            match col.data_type() {
                ArrowType::Utf8 => {
                    let arr = col.as_any().downcast_ref::<StringArray>().unwrap();
                    let rebuilt: StringArray = arr.iter().map(|opt| opt.map(sanitize_csv_str)).collect();
                    cols.push(Arc::new(rebuilt));
                    changed = true;
                }
                ArrowType::Utf8View => {
                    let arr = col.as_any().downcast_ref::<StringViewArray>().unwrap();
                    let rebuilt: StringArray = arr.iter().map(|opt| opt.map(sanitize_csv_str)).collect();
                    cols.push(Arc::new(rebuilt));
                    changed = true;
                }
                ArrowType::LargeUtf8 => {
                    let arr = col.as_any().downcast_ref::<LargeStringArray>().unwrap();
                    let rebuilt: LargeStringArray = arr.iter().map(|opt| opt.map(sanitize_csv_str)).collect();
                    cols.push(Arc::new(rebuilt));
                    changed = true;
                }
                _ => cols.push(Arc::clone(col)),
            }
        }
        if !changed {
            out.push(batch.clone());
        } else {
            let fields: Vec<_> = batch
                .schema()
                .fields()
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    if *f.data_type() == ArrowType::Utf8View {
                        Arc::new(f.as_ref().clone().with_data_type(ArrowType::Utf8))
                    } else {
                        Arc::clone(&batch.schema().fields()[i])
                    }
                })
                .collect();
            let sch = Arc::new(datafusion::arrow::datatypes::Schema::new(fields));
            out.push(RecordBatch::try_new(sch, cols).map_err(|e| ShaleError::Engine(e.to_string()))?);
        }
    }
    Ok(out)
}

fn write_csv_sink(
    path: &Path,
    schema: &SchemaRef,
    batches: &[RecordBatch],
    mode: SinkMode,
) -> Result<usize> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    let safe_batches = sanitize_csv_batches(batches)?;
    let append_existing = mode == SinkMode::Append
        && path.exists()
        && path.metadata().map(|m| m.len() > 0).unwrap_or(false);

    let written: usize = safe_batches.iter().map(RecordBatch::num_rows).sum();
    if append_existing {
        let file = OpenOptions::new().append(true).open(path)?;
        let mut writer = CsvWriterBuilder::new().with_header(false).build(file);
        for batch in &safe_batches {
            writer.write(batch).map_err(|e| ShaleError::Engine(e.to_string()))?;
        }
        return Ok(written);
    }

    let tmp = tmp_path(path);
    {
        let file = File::create(&tmp)?;
        let mut writer = CsvWriterBuilder::new().with_header(true).build(file);
        if safe_batches.is_empty() {
            let empty = RecordBatch::new_empty(Arc::clone(schema));
            writer.write(&empty).map_err(|e| ShaleError::Engine(e.to_string()))?;
        } else {
            for batch in &safe_batches {
                writer.write(batch).map_err(|e| ShaleError::Engine(e.to_string()))?;
            }
        }
    }
    fs::rename(&tmp, path)?;
    Ok(written)
}

fn batches_to_csv_chunks(batches: &[RecordBatch]) -> Result<Vec<Bytes>> {
    let mut chunks = Vec::with_capacity(batches.len());
    for batch in batches {
        if batch.num_rows() == 0 {
            continue;
        }
        let mut buf = Vec::new();
        {
            let mut writer = CsvWriterBuilder::new().with_header(false).build(&mut buf);
            writer.write(batch).map_err(|e| ShaleError::Engine(e.to_string()))?;
        }
        chunks.push(Bytes::from(buf));
    }
    Ok(chunks)
}

fn to_pg_columns(schema: &SchemaRef) -> Vec<PgColumn> {
    schema
        .fields()
        .iter()
        .map(|f| {
            let kind = match f.data_type() {
                ArrowType::Int8
                | ArrowType::Int16
                | ArrowType::Int32
                | ArrowType::Int64
                | ArrowType::UInt8
                | ArrowType::UInt16
                | ArrowType::UInt32
                | ArrowType::UInt64 => PgColType::BigInt,
                ArrowType::Float16 | ArrowType::Float32 | ArrowType::Float64 => PgColType::Double,
                ArrowType::Boolean => PgColType::Boolean,
                _ => PgColType::Text,
            };
            PgColumn { name: f.name().clone(), kind }
        })
        .collect()
}

fn tmp_path(path: &Path) -> PathBuf {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("out");
    path.with_file_name(format!(".{name}.tmp.{}", std::process::id()))
}
