//! App-private live genealogy stores, one database for each saved workspace.
//!
//! Every operation names the workspace it was issued for. A request that was
//! queued before a workspace switch is refused instead of reaching the tree
//! that happens to be active when it runs. Connections last for one operation,
//! so SQLite coordinates separate app instances and recovers interrupted writes.
use super::{
    check_store, configure, create_dataset, create_person, migrate, snapshot, WorkspaceScope,
    APPLICATION_ID, SCHEMA_VERSION,
};
use rusqlite::{Connection, ErrorCode, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

/// The live location. Nothing is created here until a person starts a tree.
pub(super) fn default_root() -> Result<PathBuf, String> {
    Ok(dirs::data_local_dir()
        .filter(|path| path.is_absolute())
        .ok_or("Local data directory unavailable")?
        .join("Open-Photo")
        .join("family-tree-v1"))
}

/// A result labelled with its workspace, so a view can drop a late reply.
#[derive(Debug, PartialEq, serde::Serialize)]
pub(super) struct Delivery<T> {
    pub(super) workspace: String,
    pub(super) value: T,
}

pub(super) struct Store<'a> {
    root: &'a Path,
    settings: &'a Connection,
    workspace: &'a str,
}

impl<'a> Store<'a> {
    pub(super) fn new(root: &'a Path, settings: &'a Connection, workspace: &'a str) -> Self {
        Self {
            root,
            settings,
            workspace,
        }
    }

    /// Saved workspace IDs are arbitrary text. Hashing keeps separators, device
    /// names and case variants from selecting another path or another tree.
    pub(super) fn path(&self) -> PathBuf {
        self.root.join(format!(
            "{:x}.sqlite",
            Sha256::digest(self.workspace.as_bytes())
        ))
    }

    fn admit(&self) -> Result<WorkspaceScope<'a>, String> {
        WorkspaceScope::admit(self.settings, self.workspace)
    }

    fn exists(&self) -> Result<bool, String> {
        match fs::symlink_metadata(self.root) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.to_string()),
            Ok(root) if !root.is_dir() => {
                return Err("The Family Tree folder must be a regular folder, not a link.".into())
            }
            Ok(_) => {}
        }
        let path = self.path();
        match fs::symlink_metadata(&path) {
            Ok(file) if file.is_file() => Ok(true),
            Ok(_) => Err("The Family Tree database must be a regular file, not a link.".into()),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                // Recovery files without their database need a person's attention.
                // A new database beside them could absorb or erase that state.
                snapshot::check_snapshot_path(&path)?;
                Ok(false)
            }
            Err(error) => Err(error.to_string()),
        }
    }

    /// Publish a complete database or nothing. An existing tree is never replaced.
    fn publish_new(
        &self,
        publish: impl FnOnce(&Path) -> Result<PathBuf, String>,
    ) -> Result<(), String> {
        fs::create_dir_all(self.root).map_err(|error| error.to_string())?;
        if self.exists()? {
            return Err("This workspace already has a family tree. It was kept.".into());
        }
        publish(&self.path()).map(|_| ())
    }

    fn open(&self, scope: &WorkspaceScope) -> Result<Option<Connection>, String> {
        if !self.exists()? {
            return Ok(None);
        }
        // Read-write access lets SQLite roll back a write interrupted by a crash.
        let mut db = Connection::open_with_flags(
            self.path(),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(open_error)?;
        configure(&db).map_err(open_error)?;
        let application: i64 = db
            .pragma_query_value(None, "application_id", |row| row.get(0))
            .map_err(open_error)?;
        let version: i64 = db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(open_error)?;
        if application != APPLICATION_ID {
            return Err("This file is not a Family Tree database. It was left unchanged.".into());
        }
        if version > SCHEMA_VERSION {
            return Err(
                "A newer version of Open-Photo saved this family tree. Update the app to open it."
                    .into(),
            );
        }
        if version < SCHEMA_VERSION {
            migrate(&mut db, scope)?;
        }
        Ok(Some(db))
    }

    fn require(&self, scope: &WorkspaceScope) -> Result<Connection, String> {
        self.open(scope)?
            .ok_or_else(|| "Create a family tree in this workspace first.".into())
    }

    fn deliver<T>(&self, value: T) -> Delivery<T> {
        Delivery {
            workspace: self.workspace.into(),
            value,
        }
    }

    /// Safe to repeat. Two app instances may both ask for the first tree.
    pub(super) fn create(&self) -> Result<Delivery<()>, String> {
        let scope = self.admit()?;
        if !self.exists()? {
            let mut db = Connection::open_in_memory().map_err(|error| error.to_string())?;
            configure(&db).map_err(|error| error.to_string())?;
            migrate(&mut db, &scope)?;
            let created = self.publish_new(|path| snapshot::backup(&db, &scope, path));
            if created.is_err() && !self.exists()? {
                created?;
            }
        }
        self.read(|_| Ok(()))?
            .ok_or_else(|| "The new family tree is unavailable.".into())
    }

    /// Return `None` when this workspace has no tree, without creating files.
    pub(super) fn read<T>(
        &self,
        query: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<Option<Delivery<T>>, String> {
        let scope = self.admit()?;
        let Some(mut db) = self.open(&scope)? else {
            return Ok(None);
        };
        db.pragma_update(None, "query_only", true)
            .map_err(|error| error.to_string())?;
        let tx = db.transaction().map_err(|error| error.to_string())?;
        check_store(&tx, &scope)?;
        let value = query(&tx).map_err(|error| error.to_string())?;
        // Withhold the answer if the workspace changed while it was prepared.
        scope
            .publish(tx, value)
            .map(|value| Some(self.deliver(value)))
    }

    pub(super) fn add_dataset(&self, name: &str) -> Result<Delivery<String>, String> {
        let scope = self.admit()?;
        create_dataset(&mut self.require(&scope)?, &scope, name).map(|id| self.deliver(id))
    }

    pub(super) fn add_person(&self, dataset: &str, name: &str) -> Result<Delivery<String>, String> {
        let scope = self.admit()?;
        create_person(&mut self.require(&scope)?, &scope, dataset, name).map(|id| self.deliver(id))
    }

    pub(super) fn backup(&self, output: &Path) -> Result<Delivery<PathBuf>, String> {
        let scope = self.admit()?;
        snapshot::backup(&self.require(&scope)?, &scope, output).map(|path| self.deliver(path))
    }

    /// Bring a verified snapshot back into a workspace that has no tree.
    pub(super) fn restore(&self, source: &Path) -> Result<Delivery<()>, String> {
        let scope = self.admit()?;
        self.publish_new(|path| snapshot::restore(source, &scope, path))?;
        Ok(self.deliver(()))
    }
}

fn open_error(error: rusqlite::Error) -> String {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
            "This family tree could not be read. The file was kept. Move it aside before restoring a snapshot."
                .into()
        }
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
            "Another Open-Photo window is using this family tree. Try again shortly.".into()
        }
        _ => error.to_string(),
    }
}
