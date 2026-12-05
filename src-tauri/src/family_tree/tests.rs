use super::*;

fn settings() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    seed_settings(&db);
    db
}

fn seed_settings(db: &Connection) {
    db.execute_batch(
        r#"CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT NOT NULL);
         INSERT INTO user_data VALUES
            ('openphoto.workspaces','[{"id":"one"},{"id":"two"}]'),
            ('openphoto.activeWorkspace','one');"#,
    )
    .unwrap();
}

fn switch(settings: &Connection, workspace: &str) {
    settings
        .execute(
            "UPDATE user_data SET value=?1 WHERE key='openphoto.activeWorkspace'",
            [workspace],
        )
        .unwrap();
}

#[test]
fn migrates_version_one_and_preserves_records_across_reopen() {
    let settings = settings();
    let path = std::env::temp_dir().join(format!(
        "open-photo-family-tree-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut db = Connection::open(&path).unwrap();
    db.execute_batch(include_str!("schema.sql")).unwrap();
    db.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    db.execute_batch(
        "INSERT INTO family_owner VALUES(1,'one');
         INSERT INTO datasets VALUES('original-tree','Fictional Family');
         INSERT INTO persons VALUES('original-tree','original-person','Avery');",
    )
    .unwrap();
    migrate(&mut db, &settings).unwrap();
    let dataset = create_dataset(&mut db, &settings, "Second Tree").unwrap();
    let person = create_person(&mut db, &settings, &dataset, "Casey").unwrap();
    assert!(create_person(&mut db, &settings, "another-dataset", "Casey").is_err());
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    migrate(&mut db, &settings).unwrap();
    let names: Vec<(String, i64)> = db
        .prepare(
            "SELECT display_name, archived FROM persons
         WHERE (dataset_id='original-tree' AND id='original-person')
            OR (dataset_id=?1 AND id=?2) ORDER BY display_name",
        )
        .unwrap()
        .query_map([dataset, person], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(names, [("Avery".into(), 0), ("Casey".into(), 0)]);
    drop(db);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn rejects_foreign_and_future_databases_without_reset() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE unrelated(value TEXT); INSERT INTO unrelated VALUES('keep');")
        .unwrap();
    assert!(migrate(&mut db, &settings).is_err());
    let retained: String = db
        .query_row("SELECT value FROM unrelated", [], |row| row.get(0))
        .unwrap();
    assert_eq!(retained, "keep");
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &settings).unwrap();
    db.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(migrate(&mut db, &settings).is_err());
    let version: i64 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION + 1);
}

#[test]
fn rejects_other_workspaces_and_discards_pending_writes_after_switch() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &settings).unwrap();
    let scope = WorkspaceScope::admit(&settings).unwrap();
    let tx = db.transaction().unwrap();
    tx.execute("INSERT INTO datasets(name) VALUES('Fictional')", [])
        .unwrap();
    switch(&settings, "two");
    assert!(scope.publish(tx, ()).is_err());
    assert!(migrate(&mut db, &settings).is_err());
    assert!(create_dataset(&mut db, &settings, "Wrong workspace").is_err());
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM datasets", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
    switch(&settings, "invented");
    assert!(WorkspaceScope::admit(&settings).is_err());
}

#[test]
fn independent_settings_writer_cannot_bypass_workspace_fence() {
    let path = std::env::temp_dir().join(format!(
        "open-photo-family-settings-{}.sqlite",
        crate::video_project::id()
    ));
    let settings = Connection::open(&path).unwrap();
    settings.busy_timeout(Duration::ZERO).unwrap();
    seed_settings(&settings);
    let writer = Connection::open(&path).unwrap();
    let mut family = Connection::open_in_memory().unwrap();
    migrate(&mut family, &settings).unwrap();

    let scope = WorkspaceScope::admit(&settings).unwrap();
    let pending = family.transaction().unwrap();
    pending
        .execute("INSERT INTO datasets(name) VALUES('Wrong generation')", [])
        .unwrap();
    switch(&writer, "two");
    switch(&writer, "one");
    assert!(scope.publish(pending, ()).is_err());

    let scope = WorkspaceScope::admit(&settings).unwrap();
    let pending = family.transaction().unwrap();
    pending
        .execute("INSERT INTO datasets(name) VALUES('No writer slot')", [])
        .unwrap();
    let settings_write =
        Transaction::new_unchecked(&writer, TransactionBehavior::Immediate).unwrap();
    assert!(scope.publish(pending, ()).is_err());
    settings_write.rollback().unwrap();

    let remaining: i64 = family
        .query_row("SELECT COUNT(*) FROM datasets", [], |row| row.get(0))
        .unwrap();
    assert_eq!(remaining, 0);
    assert!(create_dataset(&mut family, &settings, "Fresh operation").is_ok());
    drop(writer);
    drop(settings);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn writes_require_current_schema_and_foreign_key_enforcement() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &settings).unwrap();
    let dataset = create_dataset(&mut db, &settings, "Fictional").unwrap();
    db.pragma_update(None, "foreign_keys", false).unwrap();
    assert!(create_person(&mut db, &settings, &dataset, "No constraints").is_err());
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(create_dataset(&mut db, &settings, "Future schema").is_err());
    assert!(create_person(&mut db, &settings, &dataset, "Future schema").is_err());
}

#[test]
fn failed_migration_rolls_back_schema_changes() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("schema.sql")).unwrap();
    db.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=OFF;
         INSERT INTO family_owner VALUES(1,'one');
         INSERT INTO persons(dataset_id, display_name) VALUES('missing','Fictional');",
    )
    .unwrap();
    assert!(migrate(&mut db, &settings).is_err());
    let version: i64 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
    assert!(db.prepare("SELECT archived FROM persons").is_err());
}
