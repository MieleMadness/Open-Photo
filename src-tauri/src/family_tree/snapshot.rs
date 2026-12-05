//! Verified, no-overwrite copies for the test-gated genealogy store.
use super::{
    check_integrity, check_owner, WorkspaceScope, APPLICATION_ID, ARCHIVE_PERSONS, SCHEMA_VERSION,
};
use crate::safe_output::StagedOutput;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

pub(super) fn backup(
    db: &Connection,
    settings: &Connection,
    output: &Path,
) -> Result<PathBuf, String> {
    write_snapshot(db, WorkspaceScope::admit(settings)?, output)
}

pub(super) fn restore(
    snapshot: &Path,
    settings: &Connection,
    output: &Path,
) -> Result<PathBuf, String> {
    let scope = WorkspaceScope::admit(settings)?;
    let source = open_read_only(snapshot)?;
    write_snapshot(&source, scope, output)
}

fn open_read_only(path: &Path) -> Result<Connection, String> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    db.pragma_update(None, "trusted_schema", false)
        .map_err(|error| error.to_string())?;
    Ok(db)
}

fn write_snapshot(
    source: &Connection,
    scope: WorkspaceScope<'_>,
    output: &Path,
) -> Result<PathBuf, String> {
    validate(source, &scope).map_err(|error| error.to_string())?;
    let mut staged = StagedOutput::new(output)?;
    let temporary = staged
        .temporary_path()
        .to_str()
        .ok_or("Invalid snapshot path")?;
    source
        .execute("VACUUM INTO ?1", [temporary])
        .map_err(|error| error.to_string())?;
    staged.verify_closed(|path| {
        validate(&open_read_only(path)?, &scope).map_err(|error| error.to_string())
    })?;
    scope.publish_checked(|| staged.commit())
}

type SchemaEntry = (String, String, String, Option<String>);

fn schema(db: &Connection) -> rusqlite::Result<Vec<SchemaEntry>> {
    let mut statement =
        db.prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY type,name")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    rows.collect()
}

fn validate(db: &Connection, scope: &WorkspaceScope<'_>) -> rusqlite::Result<()> {
    let application: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if (application, version) != (APPLICATION_ID, SCHEMA_VERSION) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    // Only the known genealogy schema may enter this copy path. Extra tables,
    // views, and triggers would make a portable copy an unintended export.
    let expected = Connection::open_in_memory()?;
    expected.execute_batch(include_str!("schema.sql"))?;
    expected.execute_batch(ARCHIVE_PERSONS)?;
    if schema(db)? != schema(&expected)? {
        return Err(rusqlite::Error::InvalidQuery);
    }
    check_owner(db, scope)?;
    check_integrity(db)
}
