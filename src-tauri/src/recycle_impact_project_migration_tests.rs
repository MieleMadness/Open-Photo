use super::*;
use crate::recycle_impact::tests::selection;
use rusqlite::{params, types::Value};

fn settings() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT)")
        .unwrap();
    db.execute(
        "INSERT INTO user_data VALUES('openphoto.workspaces','[]')",
        [],
    )
    .unwrap();
    db
}
fn mappings() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    // Missing constraints permit explicit ambiguity/type tests without repairing fixtures.
    db.execute_batch("CREATE TABLE workspace_video_migrations(workspace TEXT,kind TEXT,legacy_id TEXT,project_id TEXT)").unwrap();
    db
}
fn insert(db: &Connection, workspace: &str, kind: &str, legacy: &str, project: &str) {
    db.execute(
        "INSERT INTO workspace_video_migrations VALUES(?1,?2,?3,?4)",
        params![workspace, kind, legacy, project],
    )
    .unwrap();
}
fn inspect(settings: &Connection, projects: &Connection) -> Result<(Impact, String), String> {
    scan(settings, Some(projects), &selection(), &|| Ok(()))
}
fn bounded_scan<'a>(
    remaining: usize,
    documents: usize,
    check: &'a dyn Fn() -> Result<(), String>,
) -> Scan<'a> {
    Scan {
        remaining,
        documents,
        library_rows: 0,
        library_bytes: 0,
        references: 0,
        roots: 0,
        paths: 0,
        workspaces: 0,
        names: BTreeMap::new(),
        stamp: Sha256::new(),
        report: Impact::default(),
        keys: vec![],
        content: vec![],
        xmp_paths: BTreeMap::new(),
        check,
    }
}
#[test]
fn mappings_are_private_metadata_without_source_target_or_media_ownership_claims() {
    let settings = settings();
    let db = mappings();
    let baseline = inspect(&settings, &db).unwrap().0.items[0].references.len();
    insert(
        &db,
        "private-removed-workspace",
        "single",
        "private-legacy-id",
        "private-target-id",
    );
    insert(
        &db,
        "private-other-workspace",
        "sequence",
        &selection()[0].path,
        "private-target-id",
    );
    let changes = db.total_changes();
    let (impact, _) = inspect(&settings, &db).unwrap();
    assert!(!impact.complete);
    assert_eq!(impact.items[0].references.len(), baseline);
    let json = serde_json::to_string(&impact).unwrap();
    for private in [
        "private-removed-workspace",
        "private-legacy-id",
        "private-target-id",
        "private-other-workspace",
    ] {
        assert!(!json.contains(private));
    }
    assert!(json.contains("mappings do not establish media paths"));
    assert!(json.contains("copied projects still exist"));
    assert_eq!(db.total_changes(), changes);
    assert!(db.is_autocommit());
}
#[test]
fn absent_empty_and_deleted_mapping_tables_have_distinct_observations_without_creation() {
    let settings = settings();
    let db = Connection::open_in_memory().unwrap();
    let absent = inspect(&settings, &db).unwrap();
    assert!(absent
        .0
        .limitations
        .iter()
        .any(|note| note.contains("workspace_video_migrations is unavailable")));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='workspace_video_migrations'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    db.execute_batch("CREATE TABLE workspace_video_migrations(workspace TEXT,kind TEXT,legacy_id TEXT,project_id TEXT)").unwrap();
    let empty = inspect(&settings, &db).unwrap().1;
    assert_ne!(absent.1, empty);
    insert(&db, "removed", "single", "old", "copy");
    assert_ne!(empty, inspect(&settings, &db).unwrap().1);
    db.execute("DELETE FROM workspace_video_migrations", [])
        .unwrap();
    assert_eq!(empty, inspect(&settings, &db).unwrap().1);
    db.execute_batch("DROP TABLE workspace_video_migrations")
        .unwrap();
    assert_eq!(absent.1, inspect(&settings, &db).unwrap().1);
}
#[test]
fn changes_to_every_mapping_field_change_the_fresh_fingerprint() {
    let settings = settings();
    let db = mappings();
    insert(&db, "workspace", "single", "old", "copy");
    let mut previous = inspect(&settings, &db).unwrap().1;
    for sql in [
        "UPDATE workspace_video_migrations SET workspace='removed'",
        "UPDATE workspace_video_migrations SET kind='sequence'",
        "UPDATE workspace_video_migrations SET legacy_id='older'",
        "UPDATE workspace_video_migrations SET project_id='replacement'",
    ] {
        db.execute(sql, []).unwrap();
        let fresh = inspect(&settings, &db).unwrap().1;
        assert_ne!(previous, fresh);
        previous = fresh;
    }
}
#[test]
fn logical_order_is_stable_across_physical_reinsertion_and_shared_targets_are_allowed() {
    let settings = settings();
    let db = mappings();
    insert(&db, "w", "sequence", "same-old", "copy");
    insert(&db, "w", "single", "same-old", "copy");
    insert(&db, "other", "single", "same-old", "copy");
    let first = inspect(&settings, &db).unwrap().1;
    db.execute("DELETE FROM workspace_video_migrations", [])
        .unwrap();
    insert(&db, "other", "single", "same-old", "copy");
    insert(&db, "w", "single", "same-old", "copy");
    insert(&db, "w", "sequence", "same-old", "copy");
    assert_eq!(first, inspect(&settings, &db).unwrap().1);
}
#[test]
fn duplicate_source_mapping_keys_fail_even_when_the_targets_agree() {
    for target in ["copy", "different-copy"] {
        let settings = settings();
        let db = mappings();
        insert(&db, "w", "single", "old", "copy");
        insert(&db, "w", "single", "old", target);
        let changes = db.total_changes();
        assert!(inspect(&settings, &db)
            .unwrap_err()
            .contains("Ambiguous project migration"));
        assert_eq!(db.total_changes(), changes);
    }
}
#[test]
fn null_binary_empty_control_and_oversized_identities_fail_without_repair() {
    for column in ["workspace", "legacy_id", "project_id"] {
        for invalid in [
            Value::Null,
            Value::Blob(vec![b'x'; 3]),
            Value::Text("".into()),
            Value::Text("line\nvalue".into()),
            Value::Text("x".repeat(121)),
        ] {
            let settings = settings();
            let db = mappings();
            insert(&db, "w", "single", "old", "copy");
            db.execute(
                &format!("UPDATE workspace_video_migrations SET {column}=?1"),
                [invalid],
            )
            .unwrap();
            let changes = db.total_changes();
            assert!(inspect(&settings, &db).is_err(), "{column}");
            assert_eq!(db.total_changes(), changes);
            assert!(db.is_autocommit());
        }
    }
}
#[test]
fn unknown_nontext_and_oversized_kinds_are_not_silently_skipped() {
    for invalid in [
        Value::Null,
        Value::Blob(b"single".to_vec()),
        Value::Text("future".into()),
        Value::Text("".into()),
        Value::Text("sequence ".into()),
        Value::Text("x".repeat(1_000_000)),
    ] {
        let settings = settings();
        let db = mappings();
        insert(&db, "w", "single", "old", "copy");
        db.execute("UPDATE workspace_video_migrations SET kind=?1", [invalid])
            .unwrap();
        let changes = db.total_changes();
        assert!(inspect(&settings, &db).is_err());
        assert_eq!(db.total_changes(), changes);
    }
}
#[test]
fn byte_limits_use_utf8_and_accept_the_exact_supported_row_boundary() {
    let settings = settings();
    let db = mappings();
    insert(
        &db,
        &"é".repeat(60),
        "sequence",
        &"a".repeat(120),
        &"z".repeat(120),
    );
    inspect(&settings, &db).unwrap();
    db.execute(
        "UPDATE workspace_video_migrations SET workspace=?1",
        ["é".repeat(61)],
    )
    .unwrap();
    assert!(inspect(&settings, &db).is_err());
    db.execute(
        "UPDATE workspace_video_migrations SET project_id=?1",
        ["z".repeat(1_000_000)],
    )
    .unwrap();
    assert!(inspect(&settings, &db).unwrap_err().contains("byte budget"));
}
#[test]
fn migration_rows_share_the_global_record_budget_with_other_metadata() {
    let settings = settings();
    let db = mappings();
    for n in 0..1000 {
        insert(&db, "w", "single", &format!("old-{n}"), "copy");
    }
    inspect(&settings, &db).unwrap();
    settings
        .execute(
            "INSERT INTO user_data VALUES('openphoto.peopleNames','{\"person\":\"Name\"}')",
            [],
        )
        .unwrap();
    assert!(inspect(&settings, &db)
        .unwrap_err()
        .contains("1000 saved records"));
    settings
        .execute(
            "DELETE FROM user_data WHERE key='openphoto.peopleNames'",
            [],
        )
        .unwrap();
    insert(&db, "w", "single", "overflow", "copy");
    assert!(inspect(&settings, &db)
        .unwrap_err()
        .contains("1000 saved records"));
}
#[test]
fn raw_and_encoded_metadata_consume_the_shared_byte_budget() {
    let db = mappings();
    insert(
        &db,
        &"\\".repeat(120),
        "sequence",
        &"\\".repeat(120),
        &"\\".repeat(120),
    );
    // Namespace/schema markers fit; the raw row does not fit the remaining byte allowance.
    assert!(bounded_scan(400, 0, &|| Ok(()))
        .project_migrations(&db)
        .unwrap_err()
        .contains("byte budget"));
    // Raw fields fit, but JSON escaping also counts against the shared 8 MiB allowance.
    assert!(bounded_scan(600, 0, &|| Ok(()))
        .project_migrations(&db)
        .unwrap_err()
        .contains("8 MiB"));
    bounded_scan(MAX_BYTES, 0, &|| Ok(()))
        .project_migrations(&db)
        .unwrap();
}
#[test]
fn missing_required_columns_fail_without_schema_repair() {
    let settings = settings();
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE workspace_video_migrations(workspace TEXT,kind TEXT,legacy_id TEXT)",
    )
    .unwrap();
    let changes = db.total_changes();
    assert!(inspect(&settings, &db)
        .unwrap_err()
        .contains("schema is unsupported"));
    assert_eq!(db.total_changes(), changes);
}
#[test]
fn cancellation_releases_the_transaction_without_migrating_or_reconciling() {
    use std::cell::Cell;
    let settings = settings();
    let db = mappings();
    for n in 0..100 {
        insert(&db, "w", "single", &format!("old-{n}"), "copy");
    }
    let changes = db.total_changes();
    let calls = Cell::new(0);
    let error = scan(&settings, Some(&db), &selection(), &|| {
        calls.set(calls.get() + 1);
        if calls.get() > 100 {
            Err("migration fixture cancelled".into())
        } else {
            Ok(())
        }
    })
    .unwrap_err();
    assert_eq!(error, "migration fixture cancelled");
    assert_eq!(db.total_changes(), changes);
    assert!(db.is_autocommit());
    inspect(&settings, &db).unwrap();
}
