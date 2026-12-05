//! Verified, no-overwrite copies for the test-gated genealogy store.
use super::{
    check_integrity, check_owner, check_schema, WorkspaceScope, APPLICATION_ID, SCHEMA_VERSION,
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

fn validate(db: &Connection, scope: &WorkspaceScope<'_>) -> rusqlite::Result<()> {
    let application: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if (application, version) != (APPLICATION_ID, SCHEMA_VERSION) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    // Only the known genealogy schema may enter this copy path. Extra tables,
    // views, and triggers would make a portable copy an unintended export.
    check_schema(db, version)?;
    check_owner(db, scope)?;
    check_integrity(db)
}
