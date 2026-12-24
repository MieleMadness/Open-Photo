//! Read-only admission of saved stores. Absence, damage and presence stay distinct.
use super::{readonly, Blocker};
use crate::recycle_impact::{StoreKind, Stores};
use rusqlite::Connection;
use std::{
    fs,
    io::ErrorKind,
    path::Path,
    sync::mpsc::{channel, RecvTimeoutError},
    time::Duration,
};

/// The reference scan reads at most this much. A damaged page can hide rows from it
/// without an error, so every store it can read gets a complete page check first.
const PAGE_CHECK_BYTES: u64 = 16 * 1024 * 1024 * 1024;
/// How often a running page check looks for a cancelled review.
const POLL: Duration = Duration::from_millis(10);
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

fn open_checked(path: &Path, check: &dyn Fn() -> Result<(), String>) -> Result<Store, String> {
    let connection = match open(path) {
        Store::Present(connection) => connection,
        other => return Ok(other),
    };
    match fs::metadata(path) {
        Ok(meta) if meta.len() > PAGE_CHECK_BYTES => {
            return Err("A saved store is larger than the 16 GiB this review can check".into())
        }
        Ok(_) => (),
        Err(_) => return Ok(Store::Unreadable),
    }
    let (connection, intact) = pages_intact(connection, check)?;
    Ok(if intact {
        Store::Present(connection)
    } else {
        Store::Unreadable
    })
}

/// Reads the whole file, which can take minutes for a very large store. It has its
/// own thread so that cancelling the review can interrupt it.
fn pages_intact(
    connection: Connection,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<(Connection, bool), String> {
    check()?;
    let running = connection.get_interrupt_handle();
    let (finish, finished) = channel::<()>();
    std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            let _finish = finish;
            let intact = connection
                .query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
                .is_ok_and(|result| result == "ok");
            (connection, intact)
        });
        let mut wanted = Ok(());
        while finished.recv_timeout(POLL) == Err(RecvTimeoutError::Timeout) {
            wanted = wanted.and_then(|()| check());
            if wanted.is_err() {
                running.interrupt();
            }
        }
        let result = worker
            .join()
            .map_err(|_| "A saved store could not be checked")?;
        // A fast check may finish between polls, even on a large store.
        wanted?;
        check()?;
        Ok(result)
    })
}

/// The review cannot validate a selection without these stores, so it stops here.
pub(super) fn required(
    path: &Path,
    name: &str,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Connection, String> {
    admit(open_checked(path, check)?, name)
}
/// Open again for the second pass. The first pass checked the pages, and every row
/// it read is compared.
pub(super) fn required_again(path: &Path, name: &str) -> Result<Connection, String> {
    admit(open(path), name)
}
fn admit(store: Store, name: &str) -> Result<Connection, String> {
    match store {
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
        Self::open_each(directory, check, &|path| open_checked(path, check))
    }
    /// For the second pass, which compares every row with the first.
    pub(super) fn open_again(
        &self,
        directory: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Self, String> {
        let damaged: Vec<_> = self.unreadable().map(|(kind, _)| kind).collect();
        let mut fresh = Self::open_each(directory, check, &|path| Ok(open(path)))?;
        for (kind, _, store) in &mut fresh.0 {
            // Only the page check of the first pass can see some damage.
            if damaged.contains(kind) && matches!(store, Store::Present(_)) {
                *store = Store::Unreadable;
            }
        }
        Ok(fresh)
    }
    fn open_each(
        directory: &Path,
        check: &dyn Fn() -> Result<(), String>,
        open: &dyn Fn(&Path) -> Result<Store, String>,
    ) -> Result<Self, String> {
        let mut stores = vec![];
        for (kind, file, blocker) in OPTIONAL {
            check()?;
            stores.push((kind, blocker, open(&directory.join(file))?));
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_during_a_page_check_is_observed_even_between_polls() {
        let db = Connection::open_in_memory().unwrap();
        let started = std::cell::Cell::new(false);
        let error = pages_intact(db, &|| {
            if started.replace(true) {
                Err("cancelled".into())
            } else {
                Ok(())
            }
        })
        .err();
        assert_eq!(error.as_deref(), Some("cancelled"));
        let db = Connection::open_in_memory().unwrap();
        assert!(pages_intact(db, &|| Ok(())).unwrap().1);
    }
}
