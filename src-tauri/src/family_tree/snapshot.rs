//! Verified, no-overwrite copies for the test-gated genealogy store.
//!
//! A copy is made in memory. The chosen backup is read once, and those bytes are what gets
//! checked, reviewed, updated and saved. SQLite never opens the staging file, so it leaves no
//! recovery files beside it and cannot be led to another file there.
use super::{
    check_integrity, check_owner, check_schema, configure,
    sealed::{open_steady, Sealed},
    Code, Error, WorkspaceScope, APPLICATION_ID, SCHEMA_VERSION,
};
use rusqlite::{ffi, serialize::OwnedData, Connection, DatabaseName};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    ptr::NonNull,
};

/// SQLite keeps at most this much in memory by default.
const LIMIT: u64 = 1 << 30;

pub(super) const REJECTED: Error = Error::new(
    Code::InvalidSnapshot,
    "Choose a complete Family Tree backup.",
);
const NEWER: Error = Error::new(
    Code::NewerDatabase,
    "A newer version of Open-Photo saved this backup. Update the app to restore it.",
);
pub(super) const DIFFERENT: Error = Error::new(
    Code::RecordChanged,
    "This is not the backup that was reviewed. Nothing was restored. Choose the backup again.",
);
const TOO_LARGE: Error = Error::new(Code::Failed, "A Family Tree backup can hold up to 1 GB.");

/// What someone has to confirm before a backup from another workspace is restored.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Review {
    /// Stands for the exact content that was checked, in the workspace that asked.
    pub(super) fingerprint: String,
}

pub(super) fn backup(
    db: &Connection,
    scope: &WorkspaceScope,
    output: &Path,
) -> Result<PathBuf, Error> {
    let bytes = {
        // One read transaction, so the checked and the copied state are the same.
        let tx = db.unchecked_transaction()?;
        validate(&tx, scope)?;
        let pages: i64 = tx.pragma_query_value(None, "page_count", |row| row.get(0))?;
        let size: i64 = tx.pragma_query_value(None, "page_size", |row| row.get(0))?;
        if pages.saturating_mul(size) as u64 > LIMIT {
            return Err(TOO_LARGE);
        }
        let mut bytes = tx.serialize(DatabaseName::Main)?.to_vec();
        // The copy includes what a write-ahead log held. It is a standalone file itself.
        bytes
            .get_mut(18..20)
            .ok_or(Error::FAILED)?
            .copy_from_slice(&[1, 1]);
        bytes
    };
    stage(&in_memory(&bytes)?, scope, output)?.publish()
}

/// Restores a backup of this workspace. One from elsewhere needs a review first.
#[cfg(test)]
pub(super) fn restore(
    snapshot: &Path,
    scope: &WorkspaceScope,
    output: &Path,
) -> Result<PathBuf, Error> {
    stage_restore(snapshot, scope, output)?.publish()
}

#[cfg(test)]
pub(super) fn stage_restore<'a>(
    snapshot: &Path,
    scope: &'a WorkspaceScope<'a>,
    output: &Path,
) -> Result<PendingSnapshot<'a>, Error> {
    Source::open(snapshot, scope)?.stage(scope, output, None)
}

/// A chosen backup, read once and checked. The file is not opened again.
pub(super) struct Source {
    db: Connection,
    owner: String,
    fingerprint: String,
}

impl Source {
    pub(super) fn open(path: &Path, scope: &WorkspaceScope<'_>) -> Result<Self, Error> {
        // Name the chosen file as the problem, not the live tree or its folder.
        Self::read(path, scope, LIMIT).map_err(|error| match error.code {
            Code::Busy | Code::NewerDatabase => error,
            _ if error == TOO_LARGE => error,
            _ => REJECTED,
        })
    }

    pub(super) fn read(path: &Path, scope: &WorkspaceScope<'_>, limit: u64) -> Result<Self, Error> {
        const SHARING_VIOLATION: i32 = 32;
        let file = open_steady(path).map_err(|error| match error.raw_os_error() {
            Some(SHARING_VIOLATION) if cfg!(windows) => Error::BUSY,
            _ => error.into(),
        })?;
        // Nobody can start a write now, so this also covers an interrupted earlier one.
        check_snapshot_path(path)?;
        if file.metadata()?.len() > limit {
            return Err(TOO_LARGE);
        }
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(TOO_LARGE);
        }
        // Accept only the standalone rollback format that `backup` writes. A write-ahead log
        // database can have committed records outside this file.
        if !bytes.starts_with(b"SQLite format 3\0") || bytes.get(18..20) != Some(&[1, 1]) {
            return Err(REJECTED);
        }
        let mut hash = Sha256::new();
        hash.update(b"open-photo family tree review 1\0");
        hash.update((scope.id.len() as u64).to_le_bytes());
        hash.update(scope.id.as_bytes());
        hash.update(&bytes);
        let fingerprint = format!("{:x}", hash.finalize());
        let db = in_memory(&bytes)?;
        let version = version(&db)?;
        if version > SCHEMA_VERSION {
            return Err(NEWER);
        }
        validate_as(&db, version)?;
        Ok(Self {
            owner: owner(&db)?,
            db,
            fingerprint,
        })
    }

    /// `None` for a backup of this workspace, which needs no confirmation.
    pub(super) fn review(&self, scope: &WorkspaceScope<'_>) -> Option<Review> {
        (self.owner != scope.id).then(|| Review {
            fingerprint: self.fingerprint.clone(),
        })
    }

    /// `reviewed` is the fingerprint that someone confirmed. It must stand for exactly this
    /// content and workspace. Only the copy in memory gets the workspace as its owner.
    pub(super) fn stage<'a>(
        mut self,
        scope: &'a WorkspaceScope<'a>,
        output: &Path,
        reviewed: Option<&str>,
    ) -> Result<PendingSnapshot<'a>, Error> {
        if reviewed.map_or(self.owner != scope.id, |seen| seen != self.fingerprint) {
            return Err(DIFFERENT);
        }
        self.db.execute(
            "UPDATE main.family_owner SET workspace_id=?1 WHERE singleton=1 AND workspace_id<>?1",
            [&scope.id],
        )?;
        super::migrate(&mut self.db, scope)?;
        stage(&self.db, scope, output)
    }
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

/// A private copy of a standalone database file.
fn in_memory(bytes: &[u8]) -> Result<Connection, Error> {
    // SAFETY: SQLite allocated the buffer with room for every byte, and it does not overlap.
    // From then on SQLite owns and frees it.
    let data = unsafe {
        let buffer = NonNull::new(ffi::sqlite3_malloc64(bytes.len() as u64).cast::<u8>())
            .ok_or(Error::FAILED)?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.as_ptr(), bytes.len());
        OwnedData::from_raw_nonnull(buffer, bytes.len())
    };
    let mut db = Connection::open_in_memory()?;
    configure(&db)?;
    // Family details must not reach a temporary file while the copy is compacted.
    db.pragma_update(None, "temp_store", "MEMORY")?;
    db.deserialize(DatabaseName::Main, data, false)?;
    Ok(db)
}

/// A checked copy beside its destination. Dropping it cancels and removes only that copy.
pub(super) struct PendingSnapshot<'a> {
    scope: &'a WorkspaceScope<'a>,
    sealed: Sealed,
    destination: PathBuf,
}

impl PendingSnapshot<'_> {
    pub(super) fn publish(self) -> Result<PathBuf, Error> {
        self.scope.publish_checked(|| {
            check_snapshot_path(&self.destination)?;
            self.sealed.publish().map_err(|_| Error::DESTINATION)
        })
    }
}

/// `copy` is a private database in memory that is ready to be saved.
fn stage<'a>(
    copy: &Connection,
    scope: &'a WorkspaceScope<'a>,
    output: &Path,
) -> Result<PendingSnapshot<'a>, Error> {
    check_snapshot_path(output)?;
    // Leaves out what SQLite keeps of deleted records in free space.
    copy.execute_batch("VACUUM")?;
    validate(copy, scope)?;
    let sealed = Sealed::write(output, &copy.serialize(DatabaseName::Main)?)
        .map_err(|_| Error::DESTINATION)?;
    Ok(PendingSnapshot {
        scope,
        sealed,
        destination: output.to_owned(),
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
