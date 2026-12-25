//! App-private live genealogy stores, one database for each saved workspace.
//!
//! Every operation names the workspace it was issued for. A request that was
//! queued before a workspace switch is refused instead of reaching the tree
//! that happens to be active when it runs. Connections last for one operation,
//! so SQLite coordinates separate app instances and recovers interrupted writes.
use super::{
    check_store, configure, create_dataset, create_person, gedcom_export, gedcom_import, migrate,
    photos, profiles, sealed, snapshot, Code, Error, WorkspaceScope, APPLICATION_ID,
    SCHEMA_VERSION,
};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

const NO_TREE: Error = Error::new(
    Code::NoTree,
    "Create a family tree in this workspace first.",
);

/// The live location. Nothing is created here until a person starts a tree.
pub(super) fn default_root() -> Result<PathBuf, Error> {
    Ok(dirs::data_local_dir()
        .filter(|path| path.is_absolute())
        .ok_or(Error::FAILED)?
        .join("Open-Photo")
        .join("family-tree-v1"))
}

/// A result labelled with its workspace, so a view can drop a late reply.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Delivery<T> {
    pub(super) workspace: String,
    pub(super) value: T,
}

/// Reads the excluded folders of the admitted workspace when they are needed.
pub(super) trait Excluded: FnOnce() -> Result<photos::Exclusions, String> {}
impl<F: FnOnce() -> Result<photos::Exclusions, String>> Excluded for F {}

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

    fn admit(&self) -> Result<WorkspaceScope<'a>, Error> {
        WorkspaceScope::admit(self.settings, self.workspace)
    }

    fn exists(&self) -> Result<bool, Error> {
        match fs::symlink_metadata(self.root) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
            Ok(root) if !root.is_dir() => {
                return Err(Error::new(
                    Code::UnreadableDatabase,
                    "The Family Tree folder must be a regular folder, not a link.",
                ))
            }
            Ok(_) => {}
        }
        let path = self.path();
        match fs::symlink_metadata(&path) {
            Ok(file) if file.is_file() => Ok(true),
            Ok(_) => Err(Error::new(
                Code::UnreadableDatabase,
                "The Family Tree database must be a regular file, not a link.",
            )),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                // Recovery files without their database need a person's attention.
                // A new database beside them could absorb or erase that state.
                snapshot::check_snapshot_path(&path)?;
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Publish a complete database or nothing. An existing tree is never replaced.
    fn publish_new<T>(&self, publish: impl FnOnce(&Path) -> Result<T, Error>) -> Result<T, Error> {
        const KEPT: Error = Error::new(
            Code::TreeExists,
            "This workspace already has a family tree. It was kept.",
        );
        fs::create_dir_all(self.root)?;
        // The folder that is checked here is the one that receives the tree.
        let pinned = sealed::pin(self.root);
        if self.exists()? {
            return Err(KEPT);
        }
        let _pinned = pinned.ok_or(Error::FAILED)?;
        match publish(&self.path()) {
            Ok(done) => Ok(done),
            // Nobody chose this destination. Another window may have filled it.
            Err(error) if error.code == Code::DestinationUnavailable => {
                Err(if self.exists()? { KEPT } else { Error::FAILED })
            }
            Err(error) => Err(error),
        }
    }

    fn open(&self, scope: &WorkspaceScope) -> Result<Option<Connection>, Error> {
        if !self.exists()? {
            return Ok(None);
        }
        // Read-write access lets SQLite roll back a write interrupted by a crash.
        let mut db = Connection::open_with_flags(
            self.path(),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        configure(&db)?;
        let application: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
        let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if application != APPLICATION_ID {
            return Err(Error::new(
                Code::UnreadableDatabase,
                "This file is not a Family Tree database. It was left unchanged.",
            ));
        }
        if version > SCHEMA_VERSION {
            return Err(Error::new(
                Code::NewerDatabase,
                "A newer version of Open-Photo saved this family tree. Update the app to open it.",
            ));
        }
        if version < SCHEMA_VERSION {
            migrate(&mut db, scope)?;
        }
        Ok(Some(db))
    }

    fn require(&self, scope: &WorkspaceScope) -> Result<Connection, Error> {
        self.open(scope)?.ok_or(NO_TREE)
    }

    fn deliver<T>(&self, value: T) -> Delivery<T> {
        Delivery {
            workspace: self.workspace.into(),
            value,
        }
    }

    /// Safe to repeat. Two app instances may both ask for the first tree.
    pub(super) fn create(&self) -> Result<Delivery<()>, Error> {
        let scope = self.admit()?;
        if !self.exists()? {
            let mut db = Connection::open_in_memory()?;
            configure(&db)?;
            migrate(&mut db, &scope)?;
            let created = self.publish_new(|path| snapshot::backup(&db, &scope, path));
            if created.is_err() && !self.exists()? {
                created?;
            }
        }
        self.read(|_| Ok(()))?.ok_or(Error::FAILED)
    }

    /// Whether this workspace has a tree that this version can open.
    pub(super) fn status(&self) -> Result<Delivery<bool>, Error> {
        let found = self.read(|_| Ok(()))?.is_some();
        Ok(self.deliver(found))
    }

    /// Return `None` when this workspace has no tree, without creating files.
    pub(super) fn read<T>(
        &self,
        query: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<Option<Delivery<T>>, Error> {
        let scope = self.admit()?;
        self.look(&scope, query)?
            .map(|value| self.answer(&scope, value))
            .transpose()
    }

    /// The last workspace check. Everything an answer needs must be read before it.
    fn answer<T>(&self, scope: &WorkspaceScope, value: T) -> Result<Delivery<T>, Error> {
        scope
            .publish_checked(|| Ok(value))
            .map(|value| self.deliver(value))
    }

    /// Reads for a caller that still has to use `answer`.
    fn look<T>(
        &self,
        scope: &WorkspaceScope,
        query: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<Option<T>, Error> {
        let Some(mut db) = self.open(scope)? else {
            return Ok(None);
        };
        db.pragma_update(None, "query_only", true)?;
        let tx = db.transaction()?;
        check_store(&tx, scope)?;
        let value = query(&tx)?;
        // A writer may hold the settings lock while waiting for tree readers
        // to leave. Release our read-only snapshot before acquiring that lock.
        // The answer still passes the workspace check before delivery.
        tx.commit()?;
        Ok(Some(value))
    }

    pub(super) fn add_dataset(&self, name: &str) -> Result<Delivery<String>, Error> {
        let scope = self.admit()?;
        create_dataset(&mut self.require(&scope)?, &scope, name).map(|id| self.deliver(id))
    }

    pub(super) fn add_person(&self, dataset: &str, name: &str) -> Result<Delivery<String>, Error> {
        let scope = self.admit()?;
        create_person(&mut self.require(&scope)?, &scope, dataset, name).map(|id| self.deliver(id))
    }

    /// Like `read`, for views that need a tree to exist.
    pub(super) fn query<T>(
        &self,
        query: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<Delivery<T>, Error> {
        self.read(query)?.ok_or(NO_TREE)
    }

    pub(super) fn change(
        &self,
        dataset: &str,
        change: &profiles::Change,
    ) -> Result<Delivery<String>, Error> {
        let scope = self.admit()?;
        profiles::apply(&mut self.require(&scope)?, &scope, dataset, change)
            .map(|id| self.deliver(id))
    }

    /// `excluded` finds the folders that this workspace leaves out. Only call this after
    /// admission, so that a folder excluded later refuses the request. Finish the request
    /// with the scope's own `answer` or `publish`, which notice other app processes too.
    fn media(&self, excluded: impl Excluded) -> Result<photos::Scope, Error> {
        let folders = crate::user_data::workspace_roots_from(self.settings, self.workspace)?;
        Ok(photos::Scope::new(folders, excluded()?))
    }

    pub(super) fn link_photo(
        &self,
        excluded: impl Excluded,
        dataset: &str,
        owner: &photos::Owner,
        file: &str,
        shown: Option<&str>,
    ) -> Result<Delivery<String>, Error> {
        let scope = self.admit()?;
        let mut db = self.require(&scope)?;
        let media = self.media(excluded)?;
        photos::link(&mut db, &scope, &media, dataset, owner, file, shown)
            .map(|id| self.deliver(id))
    }

    /// An answer that named a file can be old by the time someone looks at it. So this makes
    /// every check again, before and after `render`. It needs no family tree.
    pub(super) fn preview(
        &self,
        excluded: impl Excluded,
        folder: &str,
        path: &str,
        version: Option<&str>,
        render: impl FnOnce(&str, &str, &str) -> Result<String, String>,
    ) -> Result<Delivery<photos::Preview>, Error> {
        let scope = self.admit()?;
        let media = self.media(excluded)?;
        let shown = media.preview(folder, path, version, render)?;
        media.answer(&scope, self.deliver(shown))
    }

    pub(super) fn relink_photos(
        &self,
        excluded: impl Excluded,
        dataset: &str,
        file: &str,
        to: &str,
    ) -> Result<Delivery<photos::Moved>, Error> {
        let scope = self.admit()?;
        let mut db = self.require(&scope)?;
        let media = self.media(excluded)?;
        photos::relink(&mut db, &scope, &media, dataset, file, to).map(|all| self.deliver(all))
    }

    pub(super) fn photos(
        &self,
        excluded: impl Excluded,
        dataset: &str,
        owner: &photos::Owner,
        archived: bool,
        offset: usize,
    ) -> Result<Delivery<photos::Photos>, Error> {
        let scope = self.admit()?;
        let mut found = self
            .look(&scope, |db| {
                photos::photos(db, dataset, owner, archived, offset)
            })?
            .ok_or(NO_TREE)?;
        let media = self.media(excluded)?;
        photos::resolve(&mut found.photos, &media);
        media.answer(&scope, self.deliver(found))
    }

    /// Without a family tree there is nobody to show, which is not an error here.
    pub(super) fn people_in(
        &self,
        excluded: impl Excluded,
        file: &str,
    ) -> Result<Delivery<Vec<photos::Shown>>, Error> {
        let scope = self.admit()?;
        let media = self.media(excluded)?;
        let found = self.look(&scope, |db| photos::people_in(db, &media, file))?;
        media.answer(&scope, self.deliver(found.unwrap_or_default()))
    }

    pub(super) fn portraits(
        &self,
        excluded: impl Excluded,
        dataset: &str,
        people: &[String],
    ) -> Result<Delivery<Vec<photos::Portrait>>, Error> {
        let scope = self.admit()?;
        let mut found = self
            .look(&scope, |db| photos::portraits(db, dataset, people))?
            .ok_or(NO_TREE)?;
        let all = found.iter_mut().map(|portrait| &mut portrait.photo);
        let media = self.media(excluded)?;
        photos::resolve(all, &media);
        media.answer(&scope, self.deliver(found))
    }

    /// Reads the chosen file and saves nothing.
    pub(super) fn preview_gedcom(
        &self,
        source: &Path,
    ) -> Result<Delivery<gedcom_import::Preview>, Error> {
        let scope = self.admit()?;
        let preview = gedcom_import::read(source)?.preview();
        scope.publish_checked(|| Ok(self.deliver(preview)))
    }

    /// Adds the file as a family of its own. `fingerprint` is from the preview.
    pub(super) fn import_gedcom(
        &self,
        source: &Path,
        fingerprint: &str,
        name: &str,
    ) -> Result<Delivery<String>, Error> {
        let scope = self.admit()?;
        let mut db = self.require(&scope)?;
        gedcom_import::read(source)?
            .save(&mut db, &scope, fingerprint, name)
            .map(|id| self.deliver(id))
    }

    pub(super) fn export_gedcom(
        &self,
        dataset: &str,
        destination: &Path,
        withhold: bool,
    ) -> Result<Delivery<gedcom_export::Exported>, Error> {
        let scope = self.admit()?;
        let tree = self
            .query(|db| gedcom_export::Tree::load(db, dataset))?
            .value;
        let (text, exported) = tree.text(withhold)?;
        gedcom_export::save(&text, &scope, destination)?;
        Ok(self.deliver(exported))
    }

    pub(super) fn backup(&self, output: &Path) -> Result<Delivery<()>, Error> {
        let scope = self.admit()?;
        let db = self.require(&scope)?;
        match snapshot::backup(&db, &scope, output) {
            Ok(_) => Ok(self.deliver(())),
            // These lie beside the chosen file. The live tree already opened.
            Err(error) if error.code == Code::RecoveryFiles => Err(Error::DESTINATION),
            Err(error) => Err(error),
        }
    }

    /// Bring a verified snapshot back into a workspace that has no tree. A backup from another
    /// workspace is only described at first. `reviewed` is the fingerprint that someone
    /// confirmed after that, and any other content is refused.
    pub(super) fn restore(
        &self,
        source: &Path,
        reviewed: Option<&str>,
    ) -> Result<Delivery<Option<snapshot::Review>>, Error> {
        let scope = self.admit()?;
        self.publish_new(|path| {
            let source = snapshot::Source::open(source, &scope)?;
            if reviewed.is_none() {
                if let Some(review) = source.review(&scope) {
                    return scope.publish_checked(|| Ok(Some(review)));
                }
            }
            source.stage(&scope, path, reviewed)?.publish()?;
            Ok(None)
        })
        .map(|review| self.deliver(review))
    }
}
