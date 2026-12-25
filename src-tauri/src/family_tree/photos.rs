//! Links from people and events to library media.
//!
//! A link is made only when a person chooses a file. It keeps the workspace folder,
//! the path in it and the content version that was confirmed. When the file no longer
//! matches, the link says so and stays as it was. It never moves to another file.
use super::{
    check_store,
    profiles::{Editor, Merges, Record},
    Code, Error, WorkspaceScope,
};
use crate::ai_index::normalized;
use rusqlite::{Connection, TransactionBehavior};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PAGE: usize = 60;

const OUTSIDE: Error = Error::new(
    Code::InvalidRecord,
    "Choose a photo or video in one of this workspace's folders.",
);
const EXCLUDED: Error = Error::new(
    Code::InvalidRecord,
    "This file is in an excluded folder, so it was not linked.",
);
const EVENT: Error = Error::new(
    Code::InvalidRecord,
    "Choose an event from this family tree that was not removed.",
);
const UNREAD: Error = Error::new(
    Code::InvalidRecord,
    "This file could not be read, or it changed while it was being read. Nothing was saved.",
);

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Size and time still match. The preview checks the content itself.
    Available,
    Changed,
    Missing,
    Excluded,
    FolderRemoved,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Photo {
    pub(super) id: String,
    /// The person or event the link was made for. That person may be shown as
    /// someone else now.
    pub(super) owner: String,
    pub(super) folder: String,
    pub(super) path: String,
    pub(super) version: String,
    pub(super) state: State,
    pub(super) archived: bool,
    pub(super) revision: i64,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Photos {
    pub(super) total: usize,
    pub(super) photos: Vec<Photo>,
}

/// Whose photos these are.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    Person(String),
    Event(String),
}

impl Owner {
    fn table(&self) -> (&'static str, &'static str) {
        match self {
            Self::Person(_) => ("photo_links", "person_id"),
            Self::Event(_) => ("event_photos", "event_id"),
        }
    }
}

/// What this workspace may show at the moment.
pub(super) struct Scope {
    folders: Vec<String>,
    /// Real locations. A folder that is not there cannot contain a readable file.
    excluded: Vec<PathBuf>,
}

impl Scope {
    pub(super) fn new(folders: Vec<String>, excluded: &[String]) -> Self {
        Self {
            folders,
            excluded: excluded
                .iter()
                .filter_map(|folder| fs::canonicalize(folder).ok())
                .collect(),
        }
    }

    fn excludes(&self, file: &Path) -> bool {
        self.excluded.iter().any(|folder| file.starts_with(folder))
    }

    /// The innermost workspace folder with this file, and the path inside it.
    fn locate(&self, chosen: &str) -> Result<(String, String, PathBuf), Error> {
        let file = fs::canonicalize(chosen).map_err(|_| OUTSIDE)?;
        let (folder, real) = self
            .folders
            .iter()
            .filter_map(|folder| Some((folder, fs::canonicalize(folder).ok()?)))
            .filter(|(_, real)| file.starts_with(real))
            .max_by_key(|(_, real)| real.components().count())
            .ok_or(OUTSIDE)?;
        // Also refuses private vault storage and files that are not media.
        let file = crate::safe_media_path(folder, chosen).map_err(|_| OUTSIDE)?;
        if self.excludes(&file) {
            return Err(EXCLUDED);
        }
        let inside = file
            .strip_prefix(real)
            .ok()
            .and_then(Path::to_str)
            .ok_or(OUTSIDE)?
            .replace('\\', "/");
        Ok((folder.clone(), inside, file))
    }

    fn state(&self, folder: &str, path: &str, version: &str) -> State {
        let same = |known: &String| normalized(known) == normalized(folder);
        if !self.folders.iter().any(same) {
            return State::FolderRemoved;
        }
        // A stored path that leads out of its folder counts as missing.
        let Ok(file) = crate::safe_media_path(folder, path) else {
            return State::Missing;
        };
        if self.excludes(&file) {
            return State::Excluded;
        }
        match crate::source_version::same_stamp(folder, path, version) {
            Ok(true) => State::Available,
            Ok(false) => State::Changed,
            Err(_) => State::Missing,
        }
    }
}

/// Link the file as it is now. Choosing it again confirms its current content and
/// brings back a removed link.
pub(super) fn link(
    db: &mut Connection,
    workspace: &WorkspaceScope,
    scope: &Scope,
    dataset: &str,
    owner: &Owner,
    chosen: &str,
) -> Result<String, Error> {
    let (folder, path, file) = scope.locate(chosen)?;
    // A large video takes a while, so no transaction is open yet.
    let version = crate::source_version::read(&file).map_err(|_| UNREAD)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    check_store(&tx, workspace)?;
    let editor = Editor { tx: &tx, dataset };
    let id = match owner {
        Owner::Person(person) => {
            editor.require_person(&None, person)?;
            person
        }
        Owner::Event(event) if editor.is_open(Record::Event, event)? => event,
        Owner::Event(_) => return Err(EVENT),
    };
    let (table, column) = owner.table();
    let id = tx.query_row(
        &format!(
            "INSERT INTO main.{table}(dataset_id,{column},folder,path,version)
             VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(dataset_id,{column},folder,path) DO UPDATE
             SET version=excluded.version,archived=0,revision=revision+1 RETURNING id"
        ),
        [dataset, id, &folder, &path, &version],
        |row| row.get(0),
    )?;
    workspace.publish(tx, id)
}

/// Links of an event, or of a person and everyone shown as them. States are filled in later.
pub(super) fn photos(
    db: &Connection,
    dataset: &str,
    owner: &Owner,
    archived: bool,
    offset: usize,
) -> rusqlite::Result<Photos> {
    let merges = Merges::load(db, dataset)?;
    let members = match owner {
        Owner::Person(person) => merges.members(person),
        Owner::Event(event) => vec![event.as_str()],
    };
    let members = serde_json::json!(members).to_string();
    let (table, column) = owner.table();
    let from = format!(
        "FROM main.{table} WHERE dataset_id=?1 AND archived=?3
         AND {column} IN (SELECT value FROM json_each(?2))"
    );
    let total: i64 = db.query_row(
        &format!("SELECT COUNT(*) {from}"),
        rusqlite::params![dataset, members, archived],
        |row| row.get(0),
    )?;
    let photos = db
        .prepare(&format!(
            "SELECT id,{column},folder,path,version,archived,revision {from}
             ORDER BY folder,path,id LIMIT ?4 OFFSET ?5"
        ))?
        .query_map(
            rusqlite::params![
                dataset,
                members,
                archived,
                PAGE as i64,
                i64::try_from(offset).unwrap_or(i64::MAX)
            ],
            |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    owner: row.get(1)?,
                    folder: row.get(2)?,
                    path: row.get(3)?,
                    version: row.get(4)?,
                    state: State::Missing,
                    archived: row.get(5)?,
                    revision: row.get(6)?,
                })
            },
        )?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Photos {
        total: usize::try_from(total).unwrap_or_default(),
        photos,
    })
}

/// Look at the files after the database is released, because a drive can be slow.
pub(super) fn resolve(photos: &mut Photos, scope: &Scope) {
    for photo in &mut photos.photos {
        photo.path = Path::new(&photo.folder)
            .join(photo.path.replace('/', std::path::MAIN_SEPARATOR_STR))
            .to_string_lossy()
            .into_owned();
        photo.state = scope.state(&photo.folder, &photo.path, &photo.version);
    }
}
