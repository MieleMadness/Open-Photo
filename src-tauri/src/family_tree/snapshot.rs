//! Verified, no-overwrite copies for the test-gated genealogy store.
use super::{
    check_integrity, check_owner, check_schema, WorkspaceScope, APPLICATION_ID, SCHEMA_VERSION,
};
use crate::safe_output::StagedOutput;
use rusqlite::{Connection, OpenFlags};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

pub(super) fn backup(
    db: &Connection,
    settings: &Connection,
    output: &Path,
) -> Result<PathBuf, String> {
    stage_snapshot(db, WorkspaceScope::admit(settings)?, output)?.publish()
}

pub(super) fn restore(
    snapshot: &Path,
    settings: &Connection,
    output: &Path,
) -> Result<PathBuf, String> {
    stage_restore(snapshot, settings, output)?.publish()
}

pub(super) fn stage_restore<'a>(
    snapshot: &Path,
    settings: &'a Connection,
    output: &Path,
) -> Result<PendingSnapshot<'a>, String> {
    let scope = WorkspaceScope::admit(settings)?;
    let source = open_read_only(snapshot)?;
    stage_snapshot(&source, scope, output)
}

// A snapshot is one complete database. Never interpret a recovery file as a
// snapshot, or publish a new database alongside another store's pending state.
fn check_snapshot_path(path: &Path) -> Result<(), String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid snapshot filename")?
        .to_ascii_lowercase();
    for suffix in ["-wal", "-shm", "-journal"] {
        if name.ends_with(suffix) {
            return Err("Choose a database filename without a SQLite recovery suffix.".into());
        }
        let mut sidecar = path.as_os_str().to_owned();
        sidecar.push(suffix);
        match fs::symlink_metadata(&sidecar) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
            Ok(_) => return Err("SQLite recovery files are present. Keep them and choose a standalone snapshot or a fresh destination.".into()),
        }
    }
    Ok(())
}

fn open_read_only(path: &Path) -> Result<Connection, String> {
    check_snapshot_path(path)?;
    // Opening a WAL database can create companions even on a read-only
    // connection. Accept only the standalone rollback format from VACUUM INTO.
    let mut header = [0u8; 20];
    fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .map_err(|error| error.to_string())?;
    if &header[..16] != b"SQLite format 3\0" || header[18..20] != [1, 1] {
        return Err("Choose a standalone Family Tree snapshot.".into());
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    db.pragma_update(None, "trusted_schema", false)
        .map_err(|error| error.to_string())?;
    Ok(db)
}

pub(super) struct PendingSnapshot<'a> {
    scope: WorkspaceScope<'a>,
    staged: StagedOutput,
    destination: PathBuf,
}

impl PendingSnapshot<'_> {
    pub(super) fn publish(self) -> Result<PathBuf, String> {
        self.scope.publish_checked(|| {
            check_snapshot_path(&self.destination)?;
            self.staged.commit()
        })
    }
}

fn stage_snapshot<'a>(
    source: &Connection,
    scope: WorkspaceScope<'a>,
    output: &Path,
) -> Result<PendingSnapshot<'a>, String> {
    validate(source, &scope).map_err(|error| error.to_string())?;
    check_snapshot_path(output)?;
    let mut staged = StagedOutput::new(output)?;
    let destination = staged
        .temporary_path()
        .with_file_name(output.file_name().ok_or("Invalid snapshot filename")?);
    check_snapshot_path(staged.temporary_path())?;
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
    Ok(PendingSnapshot {
        scope,
        staged,
        destination,
    })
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
