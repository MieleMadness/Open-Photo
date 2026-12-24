//! Read-only admission of saved stores. Absence, damage and presence stay distinct.
use super::{readonly, Blocker};
use crate::recycle_impact::{StoreKind, Stores};
use rusqlite::Connection;
use std::{fs, io::ErrorKind, path::Path};

/// Larger stores already exceed the reference scan budget and fail that scan.
const PAGE_CHECK_BYTES: u64 = 32 * 1024 * 1024;
const OPTIONAL: [(StoreKind, &str, Blocker); 6] = [
    (
        StoreKind::Projects,
        "video-projects.sqlite",
        Blocker {
            code: "projects_store_unreadable",
            message: "Saved projects exist but are locked, damaged or unreadable, so project use could not be checked",
        },
    ),
    (
        StoreKind::AiWork,
        "ai-work.sqlite",
        Blocker {
            code: "ai_work_store_unreadable",
            message: "Saved AI work exists but is locked, damaged or unreadable, so indexing jobs and folder exclusions could not be checked",
        },
    ),
    (
        StoreKind::ImageSearch,
        "ai-embeddings.sqlite",
        Blocker {
            code: "image_search_store_unreadable",
            message: "The saved image and video search cache exists but is locked, damaged or unreadable, so it could not be checked",
        },
    ),
    (
        StoreKind::GemmaSearch,
        "ai-embeddings-gemma2.sqlite",
        Blocker {
            code: "gemma_search_store_unreadable",
            message: "The saved Gemma search cache exists but is locked, damaged or unreadable, so it could not be checked",
        },
    ),
    (
        StoreKind::TextRecognition,
        "ai-ocr.sqlite",
        Blocker {
            code: "text_recognition_store_unreadable",
            message: "Saved text-recognition results exist but are locked, damaged or unreadable, so they could not be checked",
        },
    ),
    (
        StoreKind::People,
        "ai-faces.sqlite",
        Blocker {
            code: "people_store_unreadable",
            message: "Saved People data exists but is locked, damaged or unreadable, so faces and names could not be checked",
        },
    ),
];

enum Store {
    Absent,
    Unreadable,
    Present(Connection),
}

/// SQLite opens lazily: only reading the schema shows a locked or damaged file.
fn open(path: &Path) -> Store {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Store::Absent,
        Err(_) => return Store::Unreadable,
        // SQLite accepts an empty file as a new database; here it is lost content.
        Ok(meta) if meta.is_file() && meta.len() == 0 => return Store::Unreadable,
        Ok(_) => (),
    }
    let Ok(connection) = readonly(path) else {
        return Store::Unreadable;
    };
    match connection.query_row("SELECT count(*) FROM sqlite_schema", [], |r| {
        r.get::<_, i64>(0)
    }) {
        Ok(_) => Store::Present(connection),
        Err(_) => Store::Unreadable,
    }
}

fn open_checked(path: &Path) -> Store {
    let store = open(path);
    let Store::Present(connection) = &store else {
        return store;
    };
    match fs::metadata(path) {
        Ok(meta) if meta.len() > PAGE_CHECK_BYTES => return store,
        Ok(_) => (),
        Err(_) => return Store::Unreadable,
    }
    let intact = connection
        .query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
        .is_ok_and(|result| result == "ok");
    if intact {
        store
    } else {
        Store::Unreadable
    }
}

/// The review cannot validate a selection without these stores, so it stops here.
pub(super) fn required(path: &Path, name: &str) -> Result<Connection, String> {
    match open(path) {
        Store::Present(connection) => Ok(connection),
        Store::Absent => Err(format!(
            "{name} not found; Sync the library before reviewing cleanup"
        )),
        Store::Unreadable => Err(format!(
            "{name} exists but is locked, damaged or unreadable; cleanup review cannot start"
        )),
    }
}

pub(super) struct OptionalStores(Vec<(StoreKind, Blocker, Store)>);
impl OptionalStores {
    pub(super) fn open(
        directory: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Self, String> {
        let mut stores = vec![];
        for (kind, file, blocker) in OPTIONAL {
            check()?;
            stores.push((kind, blocker, open_checked(&directory.join(file))));
        }
        Ok(Self(stores))
    }
    fn present(&self, wanted: StoreKind) -> Option<&Connection> {
        self.0.iter().find_map(|(kind, _, store)| match store {
            Store::Present(connection) if *kind == wanted => Some(connection),
            _ => None,
        })
    }
    fn unreadable(&self) -> impl Iterator<Item = (StoreKind, Blocker)> + '_ {
        self.0
            .iter()
            .filter(|(_, _, store)| matches!(store, Store::Unreadable))
            .map(|(kind, blocker, _)| (*kind, *blocker))
    }
    pub(super) fn blockers(&self) -> Vec<Blocker> {
        self.unreadable().map(|(_, blocker)| blocker).collect()
    }
    pub(super) fn connections(&self) -> Stores<'_> {
        Stores {
            projects: self.present(StoreKind::Projects),
            ai_work: self.present(StoreKind::AiWork),
            image_cache: self.present(StoreKind::ImageSearch),
            gemma_cache: self.present(StoreKind::GemmaSearch),
            ocr_cache: self.present(StoreKind::TextRecognition),
            people_cache: self.present(StoreKind::People),
            unreadable: self.unreadable().map(|(kind, _)| kind).collect(),
        }
    }
}
