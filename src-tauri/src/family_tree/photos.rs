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
use crate::ai_index::{allowed, exclusions_from, normalized};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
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
const UNLINKED: Error = Error::new(
    Code::InvalidRecord,
    "Link this photo to the person before using it as their portrait.",
);
const NEW_FOLDER: Error = Error::new(
    Code::InvalidRecord,
    "Choose a folder inside this workspace. If it is not there yet, add it to the workspace first.",
);
const UNREAD: Error = Error::new(
    Code::InvalidRecord,
    "This file could not be read, or it changed while it was being read. Nothing was saved.",
);

const NOT_SHOWN: Error = Error::new(
    Code::InvalidRecord,
    "This file cannot be shown. It may be missing, changed, excluded or of a kind without a preview.",
);
const NOT_THE_SHOWN: Error = Error::new(
    Code::RecordChanged,
    "This is no longer the file that was shown, so it was not linked. Check it again.",
);

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Size and time still match. `Scope::preview` checks the content itself.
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

/// What someone sees of one file, and which content it is.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Preview {
    pub(super) version: String,
    /// An image address, or the encoded file itself for HEIC, which the view decodes.
    pub(super) image: String,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Portrait {
    /// The person as shown. The photo may have been linked to someone merged into them.
    pub(super) person: String,
    pub(super) photo: Photo,
}

/// The excluded folders that one request relies on. Another app process can change them
/// without touching the settings or this process's policy number, so they are compared
/// once more before the request ends. Other work in the same database does not matter.
/// The same list can also start to mean other files, when a drive returns or a folder
/// link gets another target. So the real locations are compared as well.
pub(super) struct Exclusions {
    queue: Connection,
    workspace: String,
    folders: Vec<String>,
    /// Where each folder really is. `None` while it cannot be found.
    real: Vec<Option<PathBuf>>,
}

impl Exclusions {
    pub(super) fn read(queue: Connection, workspace: &str) -> Result<Self, String> {
        let folders = exclusions_from(&queue, workspace)?;
        Ok(Self {
            real: Self::locate(&folders),
            folders,
            workspace: workspace.into(),
            queue,
        })
    }

    fn locate(folders: &[String]) -> Vec<Option<PathBuf>> {
        folders.iter().map(|it| fs::canonicalize(it).ok()).collect()
    }

    /// Call this after the last look at a file, and before taking the settings lock,
    /// because a drive that does not answer can take a long time.
    fn check_places(&self) -> Result<(), Error> {
        if Self::locate(&self.folders) != self.real {
            return Err(Error::CHANGED);
        }
        Ok(())
    }

    /// By name as well as by location, so a folder that could not be found when the
    /// request started still counts once a file in it can be read.
    fn contain(&self, chosen: &str, real: &Path) -> bool {
        !allowed(chosen, &self.folders)
            || !allowed(&real.to_string_lossy(), &self.folders)
            || self.real.iter().flatten().any(|it| real.starts_with(it))
    }

    pub(super) fn check(&self) -> Result<(), Error> {
        if exclusions_from(&self.queue, &self.workspace)? != self.folders {
            return Err(Error::CHANGED);
        }
        Ok(())
    }

    /// As `check`, and nobody can exclude a folder until the result is dropped.
    pub(super) fn hold(&self) -> Result<Transaction<'_>, Error> {
        let held = Transaction::new_unchecked(&self.queue, TransactionBehavior::Immediate)?;
        self.check()?;
        Ok(held)
    }
}

/// What this workspace may show at the moment.
pub(super) struct Scope {
    folders: Vec<String>,
    seen: Exclusions,
    /// Where each workspace folder was at its first use in this request. `None` if it
    /// could not be found. Folders that no file needed are never looked up.
    used: RefCell<HashMap<String, Option<PathBuf>>>,
}

impl Scope {
    pub(super) fn new(folders: Vec<String>, seen: Exclusions) -> Self {
        Self {
            folders,
            seen,
            used: RefCell::default(),
        }
    }

    /// The whole request relies on the first location, also after a folder link got
    /// another target. `check_places` then refuses the request.
    fn place(&self, folder: &str) -> Option<PathBuf> {
        let mut used = self.used.borrow_mut();
        let place = used
            .entry(folder.into())
            .or_insert_with(|| fs::canonicalize(folder).ok());
        place.clone()
    }

    /// An answer names files by their workspace folder. If that leads elsewhere now, the
    /// same path is another file, perhaps an excluded one. Call this when
    /// `Exclusions::check_places` says.
    fn check_places(&self) -> Result<(), Error> {
        self.seen.check_places()?;
        let used = self.used.borrow();
        if used
            .iter()
            .any(|(folder, place)| fs::canonicalize(folder).ok() != *place)
        {
            return Err(Error::CHANGED);
        }
        Ok(())
    }

    /// The last check of an answer about files, after they were looked at.
    pub(super) fn answer<T>(&self, workspace: &WorkspaceScope, value: T) -> Result<T, Error> {
        self.check_places()?;
        workspace.publish_checked(|| {
            self.seen.check()?;
            Ok(value)
        })
    }

    /// Save, unless the excluded folders, or the location of any folder that the request
    /// used, changed meanwhile. A folder that is excluded at this moment comes after the commit.
    fn publish<T>(
        &self,
        workspace: &WorkspaceScope,
        tx: Transaction<'_>,
        value: T,
    ) -> Result<T, Error> {
        self.check_places()?;
        workspace.publish_checked(|| {
            let _held = self.seen.hold()?;
            tx.commit()?;
            Ok(value)
        })
    }

    /// The innermost workspace folder with this file, and the path inside it.
    fn locate(&self, chosen: &str) -> Result<(String, String, PathBuf), Error> {
        let file = fs::canonicalize(chosen).map_err(|_| OUTSIDE)?;
        let (folder, real) = self
            .folders
            .iter()
            .filter_map(|folder| Some((folder, self.place(folder)?)))
            .filter(|(_, real)| file.starts_with(real))
            .max_by_key(|(_, real)| real.components().count())
            .ok_or(OUTSIDE)?;
        // Also refuses private vault storage and files that are not media.
        let file = crate::safe_media_path(&real.to_string_lossy(), chosen).map_err(|_| OUTSIDE)?;
        if self.seen.contain(chosen, &file) {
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

    /// The real workspace folder and the file in it, if this workspace may show it.
    fn find(&self, folder: &str, path: &str) -> Result<(PathBuf, PathBuf), State> {
        let same = |known: &String| normalized(known) == normalized(folder);
        if !self.folders.iter().any(same) {
            return Err(State::FolderRemoved);
        }
        let real = self.place(folder).ok_or(State::Missing)?;
        // A stored path that leads out of its folder counts as missing.
        let file =
            crate::safe_media_path(&real.to_string_lossy(), path).map_err(|_| State::Missing)?;
        if self.seen.contain(path, &file) {
            return Err(State::Excluded);
        }
        Ok((real, file))
    }

    fn state(&self, folder: &str, path: &str, version: &str) -> State {
        let (real, file) = match self.find(folder, path) {
            Ok(found) => found,
            Err(state) => return state,
        };
        let (real, file) = (real.to_string_lossy(), file.to_string_lossy());
        match crate::source_version::same_stamp(&real, &file, version) {
            Ok(true) => State::Available,
            Ok(false) => State::Changed,
            Err(_) => State::Missing,
        }
    }

    /// `render` gets the real folder, the real file and the only version it may show, so a
    /// folder link cannot lead it elsewhere. Without `wanted`, that is the current content.
    /// Finish the request with `answer`.
    pub(super) fn preview(
        &self,
        folder: &str,
        path: &str,
        wanted: Option<&str>,
        render: impl FnOnce(&str, &str, &str) -> Result<String, String>,
    ) -> Result<Preview, Error> {
        let found = self.find(folder, path).map_err(|_| NOT_SHOWN)?;
        let (real, file) = (found.0.to_string_lossy(), found.1.to_string_lossy());
        let version = match wanted {
            Some(version) => version.into(),
            None => crate::source_version::read(&found.1).map_err(|_| NOT_SHOWN)?,
        };
        let image = render(&real, &file, &version).map_err(|_| NOT_SHOWN)?;
        // A link below the workspace folder can get another target as well.
        if self.find(folder, path).as_ref() != Ok(&found) {
            return Err(Error::CHANGED);
        }
        Ok(Preview { version, image })
    }
}

/// Link the file as it is now. Choosing it again confirms its current content and
/// brings back a removed link. `shown` is the version of a preview that someone judged by.
/// Any other content is refused.
pub(super) fn link(
    db: &mut Connection,
    workspace: &WorkspaceScope,
    scope: &Scope,
    dataset: &str,
    owner: &Owner,
    chosen: &str,
    shown: Option<&str>,
) -> Result<String, Error> {
    let (folder, path, file) = scope.locate(chosen)?;
    // A large video takes a while, so no transaction is open yet.
    let version = crate::source_version::read(&file).map_err(|_| UNREAD)?;
    if shown.is_some_and(|shown| shown != version) {
        return Err(NOT_THE_SHOWN);
    }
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
    scope.publish(workspace, tx, id)
}

/// How many links now point to the new place, and how many unresolved ones do not.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Moved {
    pub(super) moved: usize,
    /// No file at the matching place.
    pub(super) not_found: usize,
    /// A file is there, but it is not the linked one, or it is already linked.
    pub(super) kept: usize,
}

struct Unresolved {
    table: &'static str,
    id: String,
    revision: i64,
    version: String,
    inside: String,
}

/// Point unresolved links to the place their folder moved to. `file` is one linked file
/// and `to` is the folder that holds it now. Equal folder names above both also count
/// as moved, so its neighbours are found as well. Only a file with the same content is
/// accepted. The record keeps its ID, so a portrait stays.
pub(super) fn relink(
    db: &mut Connection,
    workspace: &WorkspaceScope,
    scope: &Scope,
    dataset: &str,
    file: &str,
    to: &str,
) -> Result<Moved, Error> {
    let target = fs::canonicalize(to).map_err(|_| NEW_FOLDER)?;
    let known = |folder: &String| scope.place(folder).is_some_and(|it| target.starts_with(it));
    if !target.is_dir() || !scope.folders.iter().any(known) {
        return Err(NEW_FOLDER);
    }
    if scope.seen.contain(to, &target) {
        return Err(EXCLUDED);
    }
    let file = file.replace('\\', "/");
    let mut from = file.rsplit_once('/').ok_or(NEW_FOLDER)?.0;
    let to = to.replace('\\', "/");
    let mut to = to.trim_end_matches('/');
    while let (Some((above, name)), Some((new_above, new_name))) =
        (from.rsplit_once('/'), to.rsplit_once('/'))
    {
        if name.is_empty() || normalized(name) != normalized(new_name) {
            break;
        }
        (from, to) = (above, new_above);
    }

    let mut links = Vec::new();
    for table in ["photo_links", "event_photos"] {
        let mut statement = db.prepare(&format!(
            "SELECT id,revision,version,folder,path FROM main.{table} WHERE dataset_id=?1"
        ))?;
        let mut rows = statement.query([dataset])?;
        while let Some(row) = rows.next()? {
            let (folder, path): (String, String) = (row.get(3)?, row.get(4)?);
            let whole = format!("{}/{path}", folder.replace('\\', "/").trim_end_matches('/'));
            let Some(inside) = below(&whole, from) else {
                continue;
            };
            let version: String = row.get(2)?;
            let whole = whole.replace('/', std::path::MAIN_SEPARATOR_STR);
            if matches!(
                scope.state(&folder, &whole, &version),
                State::Missing | State::FolderRemoved
            ) {
                links.push(Unresolved {
                    table,
                    id: row.get(0)?,
                    revision: row.get(1)?,
                    inside: inside.into(),
                    version,
                });
            }
        }
    }

    let mut result = Moved {
        moved: 0,
        not_found: 0,
        kept: 0,
    };
    let mut found = Vec::new();
    // Several people can share a file, so read each one once.
    let mut read = HashMap::<PathBuf, Option<String>>::new();
    for link in links {
        let new = format!("{to}/{}", link.inside).replace('/', std::path::MAIN_SEPARATOR_STR);
        let Ok((folder, path, file)) = scope.locate(&new) else {
            result.not_found += 1;
            continue;
        };
        // A different size is a different file, so it is not read.
        let bytes = link
            .version
            .split(':')
            .nth(1)
            .and_then(|it| it.parse().ok());
        if bytes != file.metadata().ok().map(|meta| meta.len()) {
            result.kept += 1;
            continue;
        }
        let version = read
            .entry(file)
            .or_insert_with_key(|file| crate::source_version::read(file).ok());
        let content = crate::source_version::content;
        match version {
            Some(new) if content(new).is_some() && content(new) == content(&link.version) => {
                found.push((link, folder, path, new.clone()));
            }
            _ => result.kept += 1,
        }
    }

    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    check_store(&tx, workspace)?;
    for (link, folder, path, version) in found {
        // Skips a link that changed meanwhile, or a place this owner is already linked to.
        let changed = tx.execute(
            &format!(
                "UPDATE OR IGNORE main.{} SET folder=?1,path=?2,version=?3,revision=revision+1
                 WHERE dataset_id=?4 AND id=?5 AND revision=?6",
                link.table
            ),
            rusqlite::params![folder, path, version, dataset, link.id, link.revision],
        )?;
        result.moved += changed;
        result.kept += 1 - changed;
    }
    scope.publish(workspace, tx, result)
}

/// The part of `path` below `folder`, compared as Windows does.
fn below<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let mut rest = path;
    for name in folder.split('/') {
        let (first, after) = rest.split_once('/')?;
        if first.to_lowercase() != name.to_lowercase() {
            return None;
        }
        rest = after;
    }
    Some(rest)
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

impl Editor<'_> {
    /// Keep the choice with the shown person, so undoing a merge returns the other one.
    pub(super) fn portrait(&self, person: &str, photo: Option<&str>) -> Result<String, Error> {
        self.require_person(&None, person)?;
        if let Some(photo) = photo {
            let members = serde_json::json!(Merges::load(self.tx, self.dataset)?.members(person));
            let linked: bool = self.tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM main.photo_links
                 WHERE dataset_id=?1 AND id=?2 AND archived=0
                 AND person_id IN (SELECT value FROM json_each(?3)))",
                [self.dataset, photo, &members.to_string()],
                |row| row.get(0),
            )?;
            if !linked {
                return Err(UNLINKED);
            }
        }
        self.tx.execute(
            "INSERT INTO main.portraits VALUES(?1,?2,?3)
             ON CONFLICT(dataset_id,person_id) DO UPDATE SET photo_id=excluded.photo_id",
            rusqlite::params![self.dataset, person, photo],
        )?;
        Ok(person.into())
    }
}

/// Portraits of the wanted people. Someone's own choice comes before one that a merge
/// brought along. A removed link shows no portrait. States are filled in later.
pub(super) fn portraits(
    db: &Connection,
    dataset: &str,
    wanted: &[String],
) -> rusqlite::Result<Vec<Portrait>> {
    let merges = Merges::load(db, dataset)?;
    let wanted: HashSet<&str> = wanted.iter().map(String::as_str).collect();
    let mut found = BTreeMap::<String, (bool, Option<Photo>)>::new();
    let mut statement = db.prepare(
        "SELECT p.person_id,l.id,l.person_id,l.folder,l.path,l.version,l.revision
         FROM main.portraits p LEFT JOIN main.photo_links l
           ON l.dataset_id=p.dataset_id AND l.id=p.photo_id AND l.archived=0
         WHERE p.dataset_id=?1 ORDER BY p.person_id",
    )?;
    let mut rows = statement.query([dataset])?;
    while let Some(row) = rows.next()? {
        let stored: String = row.get(0)?;
        let shown = merges.shown(&stored);
        if !wanted.contains(shown) {
            continue;
        }
        let photo = match row.get::<_, Option<String>>(1)? {
            Some(id) => Some(Photo {
                id,
                owner: row.get(2)?,
                folder: row.get(3)?,
                path: row.get(4)?,
                version: row.get(5)?,
                state: State::Missing,
                archived: false,
                revision: row.get(6)?,
            }),
            None => None,
        };
        let own = stored == shown;
        let entry = found.entry(shown.to_owned()).or_insert((false, None));
        if own || (!entry.0 && entry.1.is_none()) {
            *entry = (own, photo);
        }
    }
    Ok(found
        .into_iter()
        .filter_map(|(person, (_, photo))| {
            Some(Portrait {
                person,
                photo: photo?,
            })
        })
        .collect())
}

/// Someone in a family tree who is linked to one file.
#[derive(Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize)]
pub struct Shown {
    pub(super) family: String,
    pub(super) name: String,
    pub(super) dataset: String,
    pub(super) id: String,
}

/// Everyone linked to this file, in every family of the workspace. A link counts only
/// while the file is still the confirmed one.
pub(super) fn people_in(
    db: &Connection,
    scope: &Scope,
    file: &str,
) -> rusqlite::Result<Vec<Shown>> {
    let Ok((folder, path, _)) = scope.locate(file) else {
        return Ok(Vec::new());
    };
    let whole = |folder: &str, path: &str| normalized(&format!("{}/{path}", normalized(folder)));
    let wanted = whole(&folder, &path);
    let mut links = db.prepare(
        "SELECT l.dataset_id,l.person_id,l.folder,l.path,l.version,d.name
         FROM main.photo_links l JOIN main.datasets d ON d.id=l.dataset_id
         WHERE l.archived=0 ORDER BY l.dataset_id",
    )?;
    let mut name = db.prepare(
        "SELECT display_name FROM main.persons WHERE dataset_id=?1 AND id=?2 AND archived=0",
    )?;
    let mut merges = HashMap::<String, Merges>::new();
    let mut found = BTreeSet::new();
    let mut rows = links.query([])?;
    while let Some(row) = rows.next()? {
        let (stored, inside): (String, String) = (row.get(2)?, row.get(3)?);
        if whole(&stored, &inside) != wanted {
            continue;
        }
        let version: String = row.get(4)?;
        if scope.state(&folder, file, &version) != State::Available {
            continue;
        }
        let (dataset, person): (String, String) = (row.get(0)?, row.get(1)?);
        if !merges.contains_key(&dataset) {
            merges.insert(dataset.clone(), Merges::load(db, &dataset)?);
        }
        let id = merges[&dataset].shown(&person).to_owned();
        if let Some(name) = name
            .query_row([&dataset, &id], |row| row.get(0))
            .optional()?
        {
            found.insert(Shown {
                family: row.get(5)?,
                name,
                dataset,
                id,
            });
        }
    }
    Ok(found.into_iter().collect())
}

/// Look at the files after the database is released, because a drive can be slow.
pub(super) fn resolve<'a>(photos: impl IntoIterator<Item = &'a mut Photo>, scope: &Scope) {
    for photo in photos {
        photo.path = Path::new(&photo.folder)
            .join(photo.path.replace('/', std::path::MAIN_SEPARATOR_STR))
            .to_string_lossy()
            .into_owned();
        photo.state = scope.state(&photo.folder, &photo.path, &photo.version);
    }
}
