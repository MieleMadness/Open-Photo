//! Verified, no-overwrite copies for the test-gated genealogy store.
use super::{
    check_integrity, check_owner, check_schema, Code, Error, WorkspaceScope, APPLICATION_ID,
    SCHEMA_VERSION,
};
use crate::safe_output::StagedOutput;
use rusqlite::{Connection, OpenFlags};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

pub(super) const REJECTED: Error = Error::new(
    Code::InvalidSnapshot,
    "Choose a complete Family Tree backup.",
);
const ELSEWHERE: Error = Error::new(
    Code::OtherWorkspace,
    "This backup is from another workspace or computer. Confirm before restoring it here.",
);
const NEWER: Error = Error::new(
    Code::NewerDatabase,
    "A newer version of Open-Photo saved this backup. Update the app to restore it.",
);

pub(super) fn backup(
    db: &Connection,
    scope: &WorkspaceScope,
    output: &Path,
) -> Result<PathBuf, Error> {
    validate(db, scope)?;
    stage_snapshot(db, scope, output, false)?.publish()
}

pub(super) fn restore(
    snapshot: &Path,
    scope: &WorkspaceScope,
    output: &Path,
) -> Result<PathBuf, Error> {
    stage_restore(snapshot, scope, output)?.publish()
}

/// As `restore`, after someone confirmed a backup from another workspace. Only the
/// restored copy gets this workspace as its owner.
pub(super) fn adopt(
    snapshot: &Path,
    scope: &WorkspaceScope,
    output: &Path,
) -> Result<PathBuf, Error> {
    stage_from(snapshot, scope, output, true)?.publish()
}

pub(super) fn stage_restore<'a>(
    snapshot: &Path,
    scope: &'a WorkspaceScope<'a>,
    output: &Path,
) -> Result<PendingSnapshot<'a>, Error> {
    stage_from(snapshot, scope, output, false)
}

fn stage_from<'a>(
    snapshot: &Path,
    scope: &'a WorkspaceScope<'a>,
    output: &Path,
    adopt: bool,
) -> Result<PendingSnapshot<'a>, Error> {
    // Name the chosen file as the problem, not the live tree or its folder.
    let source = open_read_only(snapshot)
        .and_then(|source| {
            let version = version(&source)?;
            if version > SCHEMA_VERSION {
                return Err(NEWER);
            }
            validate_as(&source, version)?;
            if !adopt && owner(&source)? != scope.id {
                return Err(ELSEWHERE);
            }
            Ok(source)
        })
        .map_err(|error| match error.code {
            Code::Busy | Code::NewerDatabase | Code::OtherWorkspace => error,
            _ => REJECTED,
        })?;
    stage_snapshot(&source, scope, output, adopt)
}

// A snapshot is one complete database. Never interpret a recovery file as a
// snapshot, or publish a new database alongside another store's pending state.
pub(super) fn check_snapshot_path(path: &Path) -> Result<(), Error> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(Error::DESTINATION)?
        .to_ascii_lowercase();
    for suffix in ["-wal", "-shm", "-journal"] {
        if name.ends_with(suffix) {
            return Err(Error::DESTINATION);
        }
        let mut sidecar = path.as_os_str().to_owned();
        sidecar.push(suffix);
        match fs::symlink_metadata(&sidecar) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
            Ok(_) => {
                return Err(Error::new(
                    Code::RecoveryFiles,
                    "SQLite recovery files are present without their database. They were kept and need attention first.",
                ))
            }
        }
    }
    Ok(())
}

fn open_read_only(path: &Path) -> Result<Connection, Error> {
    check_snapshot_path(path)?;
    // Opening a WAL database can create companions even on a read-only
    // connection. Accept only the standalone rollback format from VACUUM INTO.
    let mut header = [0u8; 20];
    fs::File::open(path)?.read_exact(&mut header)?;
    if &header[..16] != b"SQLite format 3\0" || header[18..20] != [1, 1] {
        return Err(REJECTED);
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.pragma_update(None, "trusted_schema", false)?;
    Ok(db)
}

pub(super) struct PendingSnapshot<'a> {
    scope: &'a WorkspaceScope<'a>,
    staged: StagedOutput,
    destination: PathBuf,
}

impl PendingSnapshot<'_> {
    pub(super) fn publish(self) -> Result<PathBuf, Error> {
        self.scope.publish_checked(|| {
            check_snapshot_path(&self.destination)?;
            self.staged.commit().map_err(|_| Error::DESTINATION)
        })
    }
}

fn stage_snapshot<'a>(
    source: &Connection,
    scope: &'a WorkspaceScope<'a>,
    output: &Path,
    adopt: bool,
) -> Result<PendingSnapshot<'a>, Error> {
    check_snapshot_path(output)?;
    let mut staged = StagedOutput::new(output).map_err(|_| Error::DESTINATION)?;
    let destination = staged
        .temporary_path()
        .with_file_name(output.file_name().ok_or(Error::DESTINATION)?);
    check_snapshot_path(staged.temporary_path())?;
    let temporary = staged.temporary_path().to_str().ok_or(Error::DESTINATION)?;
    source.execute("VACUUM INTO ?1", [temporary])?;
    if adopt || version(source)? < SCHEMA_VERSION {
        // Only the copy is updated. The chosen backup stays as it was.
        let mut copy = Connection::open_with_flags(temporary, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        if adopt {
            copy.execute(
                "UPDATE main.family_owner SET workspace_id=?1 WHERE singleton=1",
                [&scope.id],
            )?;
        }
        super::migrate(&mut copy, scope)?;
    }
    staged.verify_closed(|path| {
        open_read_only(path)
            .and_then(|copy| validate(&copy, scope).map_err(Error::from))
            .map_err(|error| error.message.into())
    })?;
    Ok(PendingSnapshot {
        scope,
        staged,
        destination,
    })
}

/// The schema version of a Family Tree database.
fn version(db: &Connection) -> rusqlite::Result<i64> {
    let application: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
    if application != APPLICATION_ID {
        return Err(rusqlite::Error::InvalidQuery);
    }
    db.pragma_query_value(None, "user_version", |row| row.get(0))
}

fn validate(db: &Connection, scope: &WorkspaceScope<'_>) -> rusqlite::Result<()> {
    validate_as(db, SCHEMA_VERSION)?;
    check_owner(db, scope)
}

fn owner(db: &Connection) -> rusqlite::Result<String> {
    db.query_row(
        "SELECT workspace_id FROM main.family_owner WHERE singleton=1",
        [],
        |row| row.get(0),
    )
}

/// Everything except whose tree it is.
fn validate_as(db: &Connection, expected: i64) -> rusqlite::Result<()> {
    let version = version(db)?;
    if version != expected || version < 1 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    // Only the known genealogy schema may enter this copy path. Extra tables,
    // views, and triggers would make a portable copy an unintended export.
    check_schema(db, version)?;
    check_integrity(db)
}
