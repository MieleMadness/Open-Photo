use super::*;

fn settings() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    seed_settings(&db);
    db
}

pub(super) fn seed_settings(db: &Connection) {
    db.execute_batch(
        r#"CREATE TABLE IF NOT EXISTS user_data(key TEXT PRIMARY KEY,value TEXT NOT NULL);
         INSERT INTO user_data VALUES
            ('openphoto.workspaces','[{"id":"one"},{"id":"two"}]'),
            ('openphoto.activeWorkspace','one');"#,
    )
    .unwrap();
}

// Most fixtures issue requests for the workspace that is active at that moment.
pub(super) fn admit(settings: &Connection) -> WorkspaceScope<'_> {
    WorkspaceScope::admit(settings, &WorkspaceScope::active(settings).unwrap()).unwrap()
}

pub(super) fn switch(settings: &Connection, workspace: &str) {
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
    migrate(&mut db, &admit(&settings)).unwrap();
    let dataset = create_dataset(&mut db, &admit(&settings), "Second Tree").unwrap();
    let person = create_person(&mut db, &admit(&settings), &dataset, "Casey").unwrap();
    assert!(create_person(&mut db, &admit(&settings), "another-dataset", "Casey").is_err());
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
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
    assert!(migrate(&mut db, &admit(&settings)).is_err());
    let retained: String = db
        .query_row("SELECT value FROM unrelated", [], |row| row.get(0))
        .unwrap();
    assert_eq!(retained, "keep");
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    db.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(migrate(&mut db, &admit(&settings)).is_err());
    let version: i64 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION + 1);
}

#[test]
fn rejects_other_workspaces_and_discards_pending_writes_after_switch() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    let scope = admit(&settings);
    let tx = db.transaction().unwrap();
    tx.execute("INSERT INTO datasets(name) VALUES('Fictional')", [])
        .unwrap();
    switch(&settings, "two");
    assert!(scope.publish(tx, ()).is_err());
    assert!(migrate(&mut db, &admit(&settings)).is_err());
    assert!(create_dataset(&mut db, &admit(&settings), "Wrong workspace").is_err());
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM datasets", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
    switch(&settings, "invented");
    assert!(WorkspaceScope::admit(&settings, "invented").is_err());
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
    migrate(&mut family, &admit(&settings)).unwrap();

    let scope = admit(&settings);
    let pending = family.transaction().unwrap();
    pending
        .execute("INSERT INTO datasets(name) VALUES('Wrong generation')", [])
        .unwrap();
    switch(&writer, "two");
    switch(&writer, "one");
    assert!(scope.publish(pending, ()).is_err());

    let scope = admit(&settings);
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
    assert!(create_dataset(&mut family, &admit(&settings), "Fresh operation").is_ok());
    drop(writer);
    drop(settings);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn writes_require_current_schema_and_foreign_key_enforcement() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    let dataset = create_dataset(&mut db, &admit(&settings), "Fictional").unwrap();
    db.pragma_update(None, "foreign_keys", false).unwrap();
    assert!(create_person(&mut db, &admit(&settings), &dataset, "No constraints").is_err());
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(create_dataset(&mut db, &admit(&settings), "Future schema").is_err());
    assert!(create_person(&mut db, &admit(&settings), &dataset, "Future schema").is_err());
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
    assert!(migrate(&mut db, &admit(&settings)).is_err());
    let version: i64 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
    assert!(db.prepare("SELECT archived FROM persons").is_err());
}

#[test]
fn unexpected_schema_objects_block_migration_and_writes() {
    let settings = settings();
    let mut old = Connection::open_in_memory().unwrap();
    old.execute_batch(include_str!("schema.sql")).unwrap();
    old.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    old.pragma_update(None, "user_version", 1).unwrap();
    old.execute_batch(
        "INSERT INTO family_owner VALUES(1, 'one');
         CREATE VIEW unexpected AS SELECT display_name FROM persons;",
    )
    .unwrap();
    assert!(migrate(&mut old, &admit(&settings)).is_err());
    let version: i64 = old
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
    assert!(old.prepare("SELECT archived FROM persons").is_err());
    assert!(old.prepare("SELECT * FROM unexpected").is_ok());

    let mut current = Connection::open_in_memory().unwrap();
    migrate(&mut current, &admit(&settings)).unwrap();
    let dataset = create_dataset(&mut current, &admit(&settings), "Fictional").unwrap();
    current
        .execute_batch(
            "CREATE TRIGGER rewrite_person AFTER INSERT ON persons
             BEGIN UPDATE persons SET display_name = 'Unexpected'; END;",
        )
        .unwrap();
    assert!(migrate(&mut current, &admit(&settings)).is_err());
    assert!(create_person(&mut current, &admit(&settings), &dataset, "Avery").is_err());
    let people: i64 = current
        .query_row("SELECT COUNT(*) FROM persons", [], |row| row.get(0))
        .unwrap();
    assert_eq!(people, 0);
}

#[test]
fn snapshots_restore_earlier_ids_and_data_without_overwrite() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    let dataset = create_dataset(&mut db, &admit(&settings), "Fictional Tree").unwrap();
    let person = create_person(&mut db, &admit(&settings), &dataset, "Avery").unwrap();
    let directory = std::env::temp_dir().join(format!(
        "open-photo-family-snapshot-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let backup = directory.join("Family's été.sqlite");
    let restored = directory.join("restored.sqlite");

    snapshot::backup(&db, &admit(&settings), &backup).unwrap();
    let backup_bytes = std::fs::read(&backup).unwrap();
    db.execute("UPDATE persons SET display_name='Changed'", [])
        .unwrap();
    assert!(snapshot::backup(&db, &admit(&settings), &backup).is_err());
    assert_eq!(std::fs::read(&backup).unwrap(), backup_bytes);
    snapshot::restore(&backup, &admit(&settings), &restored).unwrap();
    let restored_bytes = std::fs::read(&restored).unwrap();
    let copy = Connection::open(&restored).unwrap();
    let row: (String, String, String) = copy
        .query_row(
            "SELECT dataset_id,id,display_name FROM persons",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(row, (dataset, person, "Avery".into()));
    assert!(snapshot::restore(&backup, &admit(&settings), &restored).is_err());
    assert_eq!(std::fs::read(&restored).unwrap(), restored_bytes);
    drop(copy);
    let denied = directory.join("denied.sqlite");
    switch(&settings, "two");
    assert!(snapshot::restore(&backup, &admit(&settings), &denied).is_err());
    assert!(!denied.exists());
    assert_eq!(std::fs::read(&backup).unwrap(), backup_bytes);
    std::fs::remove_file(backup).unwrap();
    std::fs::remove_file(restored).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn corrupt_or_modified_snapshots_leave_sources_and_destinations_intact() {
    let settings = settings();
    let directory = std::env::temp_dir().join(format!(
        "open-photo-family-snapshot-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let backup = directory.join("modified.sqlite");
    let restored = directory.join("restore.sqlite");
    let corrupt = directory.join("corrupt.sqlite");
    let mut db = Connection::open(&backup).unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    db.execute_batch("CREATE TABLE extra(value TEXT); INSERT INTO extra VALUES('unexpected');")
        .unwrap();
    drop(db);
    let modified_bytes = std::fs::read(&backup).unwrap();
    std::fs::write(&corrupt, b"Invalid SQLite file").unwrap();
    assert!(snapshot::restore(&backup, &admit(&settings), &restored).is_err());
    assert!(snapshot::restore(&corrupt, &admit(&settings), &restored).is_err());
    assert!(!restored.exists());
    assert_eq!(std::fs::read(&backup).unwrap(), modified_bytes);
    assert_eq!(std::fs::read(&corrupt).unwrap(), b"Invalid SQLite file");
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
    std::fs::remove_file(backup).unwrap();
    std::fs::remove_file(corrupt).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn file_backed_snapshot_includes_committed_wal_rows_only() {
    let settings = settings();
    let directory = std::env::temp_dir().join(format!(
        "open-photo-family-snapshot-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let live = directory.join("live.sqlite");
    let destination = directory.join("backup.sqlite");
    let mut writer = Connection::open(&live).unwrap();
    migrate(&mut writer, &admit(&settings)).unwrap();
    writer.pragma_update(None, "journal_mode", "WAL").unwrap();
    let reader = Connection::open(&live).unwrap();
    create_dataset(&mut writer, &admit(&settings), "Committed").unwrap();
    let tx = writer.transaction().unwrap();
    tx.execute("INSERT INTO datasets(name) VALUES('Pending')", [])
        .unwrap();
    snapshot::backup(&reader, &admit(&settings), &destination).unwrap();
    let backup = Connection::open(&destination).unwrap();
    let names: String = backup
        .query_row("SELECT group_concat(name) FROM datasets", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(names, "Committed");
    tx.rollback().unwrap();
    drop(backup);
    drop(reader);
    drop(writer);
    std::fs::remove_file(destination).unwrap();
    std::fs::remove_file(live).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn migration_accepts_the_same_schema_with_windows_or_unix_line_endings() {
    let settings = settings();
    for newline in ["\r\n", "\n"] {
        let mut db = Connection::open_in_memory().unwrap();
        let ddl = include_str!("schema.sql")
            .replace("\r\n", "\n")
            .replace('\n', newline);
        db.execute_batch(&ddl).unwrap();
        db.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        db.execute_batch(
            "INSERT INTO family_owner VALUES(1,'one');
            INSERT INTO datasets VALUES('original','Original');",
        )
        .unwrap();
        migrate(&mut db, &admit(&settings)).unwrap();
        create_person(&mut db, &admit(&settings), "original", "Avery").unwrap();
        migrate(&mut db, &admit(&settings)).unwrap();
    }
}

#[test]
fn snapshot_destinations_must_not_reuse_sqlite_recovery_files() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    let directory = std::env::temp_dir().join(format!(
        "open-photo-family-recovery-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let backup = directory.join("source.sqlite");
    snapshot::backup(&db, &admit(&settings), &backup).unwrap();
    let output = directory.join("new.sqlite");
    for suffix in ["-wal", "-shm", "-journal"] {
        let sidecar = directory.join(format!("new.sqlite{suffix}"));
        std::fs::write(&sidecar, b"pending recovery").unwrap();
        assert!(snapshot::backup(&db, &admit(&settings), &output).is_err());
        assert!(snapshot::restore(&backup, &admit(&settings), &output).is_err());
        assert!(!output.exists());
        assert_eq!(std::fs::read(&sidecar).unwrap(), b"pending recovery");
        std::fs::remove_file(sidecar).unwrap();
    }
    for name in ["db.sqlite-WAL", "db.sqlite-shm", "db.sqlite-journal"] {
        let sidecar = directory.join(name);
        assert!(snapshot::backup(&db, &admit(&settings), &sidecar).is_err());
        assert!(snapshot::restore(&backup, &admit(&settings), &sidecar).is_err());
        assert!(!sidecar.exists());
    }
    std::fs::remove_file(backup).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn restore_requires_a_standalone_snapshot() {
    let settings = settings();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    let directory = std::env::temp_dir().join(format!(
        "open-photo-family-standalone-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let backup = directory.join("backup.sqlite");
    snapshot::backup(&db, &admit(&settings), &backup).unwrap();
    let bytes = std::fs::read(&backup).unwrap();
    let output = directory.join("restore.sqlite");
    for suffix in ["-shm", "-wal", "-journal"] {
        let sidecar = directory.join(format!("backup.sqlite{suffix}"));
        std::fs::write(&sidecar, b"pending recovery").unwrap();
        assert!(snapshot::restore(&backup, &admit(&settings), &output).is_err());
        assert!(!output.exists());
        assert_eq!(std::fs::read(&sidecar).unwrap(), b"pending recovery");
        assert_eq!(std::fs::read(&backup).unwrap(), bytes);
        std::fs::remove_file(sidecar).unwrap();
    }
    snapshot::restore(&backup, &admit(&settings), &output).unwrap();
    std::fs::remove_file(output).unwrap();
    std::fs::remove_file(backup).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn restore_does_not_open_a_wal_database_as_a_portable_snapshot() {
    let settings = settings();
    let directory = std::env::temp_dir().join(format!(
        "open-photo-family-wal-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let live = directory.join("live.sqlite");
    let output = directory.join("restored.sqlite");
    let mut db = Connection::open(&live).unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    db.pragma_update(None, "journal_mode", "WAL").unwrap();
    create_dataset(&mut db, &admit(&settings), "Live data").unwrap();
    drop(db);
    let bytes = std::fs::read(&live).unwrap();
    assert!(snapshot::restore(&live, &admit(&settings), &output).is_err());
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    assert_eq!(std::fs::read(&live).unwrap(), bytes);
    std::fs::remove_file(live).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

// Stage in the parent and run a competing process to completion before
// publication. The ordering is deterministic even on a slow filesystem.
#[test]
fn competing_restore_process() {
    let Some(folder) = std::env::var_os("OPENPHOTO_FAMILY_RESTORE_FIXTURE") else {
        return;
    };
    let directory = std::path::PathBuf::from(folder);
    assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
    assert!(directory
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("open-photo-family-race-"));
    let settings = Connection::open_with_flags(
        directory.join("settings.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .unwrap();
    match std::env::var("OPENPHOTO_FAMILY_RESTORE_STEP")
        .unwrap()
        .as_str()
    {
        "publish" => {
            snapshot::restore(
                &directory.join("new.sqlite"),
                &admit(&settings),
                &directory.join("winner.sqlite"),
            )
            .unwrap();
            std::fs::File::create_new(directory.join("pending.sqlite-journal")).unwrap();
        }
        "switch" => {
            switch(&settings, "two");
            switch(&settings, "one");
        }
        _ => panic!("Unknown test step"),
    }
}

#[test]
fn restore_rechecks_workspace_and_destination_after_another_process_commits() {
    let directory = std::env::temp_dir().join(format!(
        "open-photo-family-race-{}",
        crate::video_project::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let settings = Connection::open(directory.join("settings.sqlite")).unwrap();
    seed_settings(&settings);
    let run = |step: &str| {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "family_tree::tests::competing_restore_process"])
            .env("OPENPHOTO_FAMILY_RESTORE_FIXTURE", &directory)
            .env("OPENPHOTO_FAMILY_RESTORE_STEP", step)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    let old = directory.join("old.sqlite");
    let new = directory.join("new.sqlite");
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &admit(&settings)).unwrap();
    let dataset = create_dataset(&mut db, &admit(&settings), "Before").unwrap();
    snapshot::backup(&db, &admit(&settings), &old).unwrap();
    let person = create_person(&mut db, &admit(&settings), &dataset, "Avery").unwrap();
    snapshot::backup(&db, &admit(&settings), &new).unwrap();

    let winner = directory.join("winner.sqlite");
    let pending = directory.join("pending.sqlite");
    let scope = admit(&settings);
    let stale = snapshot::stage_restore(&old, &scope, &winner).unwrap();
    let interrupted = snapshot::stage_restore(&old, &scope, &pending).unwrap();
    run("publish");
    let winner_bytes = std::fs::read(&winner).unwrap();
    assert!(stale.publish().is_err());
    assert_eq!(std::fs::read(&winner).unwrap(), winner_bytes);
    assert!(interrupted.publish().is_err());
    assert!(!pending.exists());
    let journal = directory.join("pending.sqlite-journal");
    assert!(journal.exists());
    let restored =
        Connection::open_with_flags(&winner, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let id: String = restored
        .query_row(
            "SELECT id FROM persons WHERE dataset_id=?1",
            [&dataset],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(id, person);
    drop(restored);

    let other = directory.join("stale.sqlite");
    let scope = admit(&settings);
    let stale = snapshot::stage_restore(&old, &scope, &other).unwrap();
    run("switch");
    assert!(stale.publish().is_err());
    assert!(!other.exists());
    snapshot::restore(&old, &admit(&settings), &other).unwrap();
    drop(settings);
    for path in [
        old,
        new,
        winner,
        journal,
        other,
        directory.join("settings.sqlite"),
    ] {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(directory).unwrap();
}
