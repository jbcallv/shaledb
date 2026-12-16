use shale_cache::{to_record_batch, ShaleCache};
use shale_connectors::{RawCell, RawSheet};
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{ColumnSpec, DataType, ExecutionMode, Schema};
use shale_verifier::verify_and_extract;
use tempfile::tempdir;

#[test]
fn caches_plan_and_parquet_and_invalidates_on_hash_change() {
    let dir = tempdir().unwrap();
    let cache = ShaleCache::new(dir.path()).unwrap();

    let sheet = RawSheet {
        source_uri: "test.xlsx".into(),
        content_hash: "hash_v1".into(),
        sheet_name: "S1".into(),
        rows: vec![
            vec![RawCell::Str("vendor".into()), RawCell::Str("amount".into())],
            vec![RawCell::Str("Acme".into()), RawCell::Str("$200.00".into())],
        ],
    };
    let schema = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::required("amount", DataType::Currency),
    ]);

    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    let pkey = ShaleCache::plan_key(&plan.template_id, &schema.signature());
    cache.put_plan(&pkey, &plan).unwrap();
    assert_eq!(cache.get_plan(&pkey).unwrap().unwrap(), plan);

    let verified = verify_and_extract(&sheet, &plan, ExecutionMode::Strict).unwrap();
    let batch = to_record_batch(&verified).unwrap();
    assert_eq!(batch.num_rows(), 1);
    assert_eq!(batch.num_columns(), 3);

    let dkey_v1 = ShaleCache::data_key(&sheet.content_hash, &sheet.sheet_name, &schema.signature());
    let pq_path = cache.put_parquet(&dkey_v1, &batch).unwrap();
    assert!(pq_path.exists());
    assert!(cache.get_parquet(&dkey_v1).is_some());

    let dkey_v2 = ShaleCache::data_key("hash_v2", &sheet.sheet_name, &schema.signature());
    assert!(cache.get_parquet(&dkey_v2).is_none());

    assert_eq!(cache.get_sink_state("pg:invoices").unwrap(), None);
    cache.put_sink_state("pg:invoices", "sig_v1").unwrap();
    assert_eq!(cache.get_sink_state("pg:invoices").unwrap().as_deref(), Some("sig_v1"));
    cache.put_sink_state("pg:invoices", "sig_v2").unwrap();
    assert_eq!(cache.get_sink_state("pg:invoices").unwrap().as_deref(), Some("sig_v2"));
}
