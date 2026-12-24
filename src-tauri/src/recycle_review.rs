//! Read-only cleanup review. A report is advisory, never a file-operation grant.
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path},
};

#[path = "recycle_companions.rs"]
mod companions;
#[path = "recycle_stores.rs"]
mod stores;

const MAX_SELECTION: usize = 20;
/// Originals are read once, in cancellable steps. Large enough for a selection of long videos.
const HASH_BUDGET: u64 = 64 * 1024 * 1024 * 1024;
const MAX_COMPANIONS: usize = 100;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub(crate) root: String,
    pub(crate) path: String,
    expected_source_version: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Current,
    Changed,
    Unavailable,
    Unverified,
}

/// Evidence that could not be collected this time. Codes are a stable interface;
/// standing limits of the review belong in `limitations` instead.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
struct Blocker {
    code: &'static str,
    message: &'static str,
}
const SOURCE_NOT_CURRENT: Blocker = Blocker {
    code: "source_not_current",
    message: "A selected original was not verified against the saved library snapshot",
};

const HARD_LINKS_INCOMPLETE: Blocker = Blocker {
    code: "hard_links_incomplete",
    message: "Other names of a selected original could not all be listed",
};

#[derive(Debug, Serialize)]
struct Related {
    path: String,
    kind: &'static str,
}

#[derive(Debug, Serialize)]
struct Item {
    root: String,
    path: String,
    status: Status,
    notes: Vec<String>,
    related: Vec<Related>,
    /// Merged into the review; never repeated per item in the response.
    #[serde(skip)]
    blockers: Vec<Blocker>,
    /// The path passed admission, so its own folder may be listed.
    #[serde(skip)]
    admitted: bool,
}

#[derive(Debug, Serialize)]
struct AliasPath {
    root: String,
    path: String,
}

#[derive(Debug, Serialize)]
pub struct Review {
    read_only: bool,
    selected_aliases: Vec<Vec<AliasPath>>,
    impact: crate::recycle_impact::Impact,
    items: Vec<Item>,
    /// True exactly when `blockers` is not empty. False never means safe to remove.
    blocked: bool,
    blockers: Vec<Blocker>,
    limitations: Vec<&'static str>,
}
impl Review {
    fn block(&mut self, blockers: impl IntoIterator<Item = Blocker>) {
        for blocker in blockers {
            if !self.blockers.contains(&blocker) {
                self.blockers.push(blocker);
            }
        }
        self.blocked = !self.blockers.is_empty();
    }
}

fn readonly(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Saved library is unavailable: {e}"))
}

/// Reject link/reparse components rather than canonicalizing away their presence.
fn ordinary(path: &Path, file: bool) -> Result<(), String> {
    ordinary_checked(path, file, &|| Ok(()))
}
pub(crate) fn ordinary_checked(
    path: &Path,
    file: bool,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<(), String> {
    check()?;
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err("An absolute ordinary library path is required".into());
    }
    for ancestor in path.ancestors() {
        check()?;
        let meta = fs::symlink_metadata(ancestor).map_err(|e| e.to_string())?;
        let linked = meta.file_type().is_symlink();
        #[cfg(windows)]
        let linked = {
            use std::os::windows::fs::MetadataExt;
            linked || meta.file_attributes() & 0x400 != 0
        };
        if linked || (ancestor != path && !meta.is_dir()) {
            return Err("Linked library paths require separate review".into());
        }
        if ancestor == path
            && if file {
                !meta.is_file()
            } else {
                !meta.is_dir()
            }
        {
            return Err("Library file or folder is unavailable".into());
        }
    }
    check()
}

#[derive(Debug, PartialEq, Eq)]
struct SavedRow {
    bytes: u64,
    source_version: Option<String>,
    live_asset_id: Option<String>,
}
fn saved_row(db: &Connection, selected: &Selection) -> Result<Option<SavedRow>, String> {
    db.query_row(
        "SELECT bytes,source_version,live_asset_id FROM media WHERE root=?1 AND path=?2",
        params![selected.root, selected.path],
        |r| {
            Ok(SavedRow {
                bytes: r.get(0)?,
                source_version: r.get(1)?,
                live_asset_id: r.get(2)?,
            })
        },
    )
    .optional()
    .map_err(|e| format!("Saved media snapshot needs repair: {e}"))
}
/// One more than the display limit, so an incomplete list is detectable.
fn live_matches(db: &Connection, selected: &Selection, live: &str) -> Result<Vec<String>, String> {
    let mut statement = db.prepare("SELECT path FROM media WHERE root=?1 AND live_asset_id=?2 AND path!=?3 ORDER BY path LIMIT 101").map_err(|e| e.to_string())?;
    let paths = statement
        .query_map(params![selected.root, live, selected.path], |r| {
            r.get::<_, String>(0)
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(paths)
}

#[cfg(test)]
fn inspect(db: &Connection, selected: &Selection, budget: &mut u64) -> Result<Item, String> {
    inspect_checked(db, selected, budget, &|| Ok(()))
}

#[cfg(test)]
fn inspect_checked(
    db: &Connection,
    selected: &Selection,
    budget: &mut u64,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Item, String> {
    inspect_observed_checked(db, selected, budget, check).map(|(item, _)| item)
}

fn inspect_observed_checked(
    db: &Connection,
    selected: &Selection,
    budget: &mut u64,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<(Item, Option<crate::recycle_source::Observation>), String> {
    check()?;
    let SavedRow {
        bytes,
        source_version: version,
        live_asset_id: live,
    } = saved_row(db, selected)?
        .ok_or("Selection is not in the saved library snapshot; Sync and select it again")?;
    let mut item = Item {
        root: selected.root.clone(),
        path: selected.path.clone(),
        status: Status::Unverified,
        notes: vec![],
        related: vec![],
        blockers: vec![],
        admitted: false,
    };
    let mut observed = None;
    if version.as_deref().is_none_or(str::is_empty) || selected.expected_source_version.is_empty() {
        item.notes.push(
            "Source fingerprint is missing; Sync and select the file again before review".into(),
        );
        return Ok((item, observed));
    }
    if version.as_deref() != Some(&selected.expected_source_version) {
        item.status = Status::Changed;
        item.notes.push(
            "Selection no longer matches the saved snapshot; Sync and select it again".into(),
        );
        return Ok((item, observed));
    }
    let source = Path::new(&selected.path);
    let admission = || -> Result<(), String> {
        ordinary(Path::new(&selected.root), false)?;
        ordinary(source, true)?;
        crate::safe_media_path(&selected.root, &selected.path)?;
        Ok(())
    };
    if let Err(e) = admission() {
        item.status = Status::Unavailable;
        item.notes.push(e);
        return Ok((item, observed));
    }
    let current = fs::metadata(source).map_err(|e| e.to_string())?;
    if current.len() != bytes {
        item.status = Status::Changed;
        item.notes
            .push("Original size changed; Sync before reviewing cleanup".into());
    } else if bytes > *budget {
        item.notes.push(
            "Content verification deferred: this review reads at most 64 GiB; select fewer files"
                .into(),
        );
    } else {
        let allowance = *budget;
        *budget -= bytes;
        let content = crate::recycle_source::read(source, allowance, check);
        check()?;
        match content {
            Ok(actual) if Some(actual.version.as_str()) == version.as_deref() => {
                item.status = Status::Current;
                observed = Some(actual);
            }
            Ok(_) => {
                item.status = Status::Changed;
                item.notes.push(
                    "Original content or timestamp changed; Sync before reviewing cleanup".into(),
                );
            }
            Err(e) => {
                *budget = 0;
                item.status = Status::Unavailable;
                item.notes.push(e);
            }
        }
    }
    if let Err(e) = admission() {
        item.status = Status::Unavailable;
        item.notes.push(e);
        observed = None;
    } else {
        item.admitted = true;
    }
    check()?;
    // Related files are reported, never auto-selected, read, renamed or removed.
    if let Some(live) = live.filter(|id| !id.is_empty()) {
        let paths = live_matches(db, selected, &live)?;
        if paths.len() > MAX_COMPANIONS {
            item.blockers.push(companions::INCOMPLETE);
            item.notes
                .push("Live-image companion list is incomplete; separate review required".into());
        }
        item.related
            .extend(paths.into_iter().take(MAX_COMPANIONS).map(|path| Related {
                path,
                kind: "live_asset_id_match",
            }));
        item.notes.push(
            "Live-image identifier matches are candidates, not proof of a complete pair".into(),
        );
    }
    let mut sidecars = vec![source.with_extension("xmp"), source.with_extension("XMP")];
    for suffix in [".xmp", ".XMP"] {
        let mut name = source.as_os_str().to_owned();
        name.push(suffix);
        sidecars.push(name.into());
    }
    let mut seen = HashSet::new();
    for path in sidecars {
        check()?;
        match fs::symlink_metadata(&path) {
            Ok(_) => {
                // Canonical identity deduplicates case aliases; linked candidates remain warnings.
                let regular = ordinary(&path, true).is_ok();
                if !regular {
                    item.blockers.push(companions::UNREADABLE);
                    item.notes.push("An XMP candidate is linked or not a regular file; separate review required".into());
                }
                let identity = if regular {
                    fs::canonicalize(&path).unwrap_or_else(|_| path.clone())
                } else {
                    path.clone()
                };
                if seen.insert(identity) {
                    item.related.push(Related {
                        path: path.to_string_lossy().into_owned(),
                        kind: "xmp_candidate",
                    });
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => {
                item.blockers.push(companions::UNREADABLE);
                item.notes.push(
                    "An XMP candidate could not be inspected; sidecar inventory is incomplete"
                        .into(),
                );
            }
        }
    }
    Ok((item, observed))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture {
        settings: Connection,
        index: Connection,
        root: std::path::PathBuf,
        selection: Selection,
    }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "openphoto-recycle-review-{}",
                crate::video_project::id()
            ));
            fs::create_dir(&root).unwrap();
            let path = root.join("photo.jpg");
            fs::write(&path, b"synthetic original").unwrap();
            let version = crate::source_version::read(&path).unwrap();
            let settings = Connection::open_in_memory().unwrap();
            settings
                .execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT);")
                .unwrap();
            settings
                .execute(
                    "INSERT INTO user_data VALUES('openphoto.workspaces',?1)",
                    [
                        serde_json::json!([{"id":"one","roots":[root.to_str().unwrap()]}])
                            .to_string(),
                    ],
                )
                .unwrap();
            let index = Connection::open_in_memory().unwrap();
            index.execute_batch("CREATE TABLE media(root TEXT,path TEXT,bytes INTEGER,source_version TEXT,live_asset_id TEXT,PRIMARY KEY(root,path));").unwrap();
            let selection = Selection {
                root: root.to_string_lossy().into_owned(),
                path: path.to_string_lossy().into_owned(),
                expected_source_version: version,
            };
            index
                .execute(
                    "INSERT INTO media VALUES(?1,?2,18,?3,NULL)",
                    params![
                        selection.root,
                        selection.path,
                        selection.expected_source_version
                    ],
                )
                .unwrap();
            Self {
                settings,
                index,
                root,
                selection,
            }
        }
        fn review(&self) -> Review {
            review(
                &self.settings,
                &self.index,
                "one",
                vec![self.selection.clone()],
            )
            .unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.root).unwrap();
        }
    }

    #[test]
    fn cancelled_review_returns_no_partial_report_and_preserves_source_and_index() {
        use std::cell::Cell;
        let f = Fixture::new();
        let changes = f.index.total_changes();
        let checkpoints = Cell::new(0);
        let error = review_checked(
            &f.settings,
            &f.index,
            "one",
            vec![f.selection.clone()],
            &|| {
                checkpoints.set(checkpoints.get() + 1);
                if checkpoints.get() >= 5 {
                    Err("synthetic cancellation".into())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        assert_eq!(error, "synthetic cancellation");
        assert_eq!(f.index.total_changes(), changes);
        assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
        assert!(f.review().read_only);
    }
    #[test]
    fn transition_content_identity_requires_a_current_native_source_result() {
        let f = Fixture::new();
        let report = f.review();
        assert!(verified_content(std::slice::from_ref(&f.selection), &report)[0].is_some());
        let mut selected = f.selection.clone();
        selected.expected_source_version = format!("source-v1:18:1:2:{}", "0".repeat(64));
        let report = review(&f.settings, &f.index, "one", vec![selected.clone()]).unwrap();
        assert_eq!(report.items[0].status, Status::Changed);
        assert!(verified_content(&[selected], &report)[0].is_none());
        for status in [Status::Changed, Status::Unavailable, Status::Unverified] {
            let mut report = f.review();
            report.items[0].status = status;
            assert!(verified_content(std::slice::from_ref(&f.selection), &report)[0].is_none());
        }
    }
    #[test]
    fn review_is_advisory_and_preserves_original_and_snapshot() {
        let f = Fixture::new();
        let changes = f.index.total_changes();
        let report = f.review();
        assert!(report.read_only);
        assert_eq!(report.items[0].status, Status::Current);
        assert_eq!(f.index.total_changes(), changes);
        assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
        assert!(report.limitations.iter().any(|s| s.contains("not enabled")));
    }
    #[test]
    fn stale_selection_missing_fingerprint_and_unindexed_paths_are_rejected() {
        let f = Fixture::new();
        let mut selection = f.selection.clone();
        selection.expected_source_version = "old".into();
        assert_eq!(
            review(&f.settings, &f.index, "one", vec![selection])
                .unwrap()
                .items[0]
                .status,
            Status::Changed
        );
        f.index
            .execute("UPDATE media SET source_version=NULL", [])
            .unwrap();
        assert_eq!(f.review().items[0].status, Status::Unverified);
        f.index.execute("DELETE FROM media", []).unwrap();
        assert!(review(&f.settings, &f.index, "one", vec![f.selection.clone()]).is_err());
    }
    #[test]
    fn missing_selection_fingerprint_is_unverified_without_reading_original() {
        let f = Fixture::new();
        let mut selected = f.selection.clone();
        selected.expected_source_version.clear();
        let mut budget = HASH_BUDGET;
        let item = inspect(&f.index, &selected, &mut budget).unwrap();
        assert_eq!(item.status, Status::Unverified);
        assert_eq!(budget, HASH_BUDGET);
        assert!(item.notes.iter().any(|note| note.contains("fingerprint")));
        assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
    }
    #[test]
    fn same_size_same_timestamp_replacement_is_changed() {
        let f = Fixture::new();
        let path = Path::new(&f.selection.path);
        let time = path.metadata().unwrap().modified().unwrap();
        fs::write(path, b"different original").unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(time))
            .unwrap();
        assert_eq!(f.review().items[0].status, Status::Changed);
    }
    #[test]
    fn unavailable_original_does_not_remove_index_entry() {
        let f = Fixture::new();
        fs::remove_file(&f.selection.path).unwrap();
        assert_eq!(f.review().items[0].status, Status::Unavailable);
        assert_eq!(
            f.index
                .query_row("SELECT count(*) FROM media", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
    #[test]
    fn hard_linked_original_is_current_content_with_explicit_unresolved_aliases() {
        let f = Fixture::new();
        let alias = f.root.join("unindexed-alias.jpg");
        fs::hard_link(&f.selection.path, &alias).unwrap();
        let changes = f.index.total_changes();
        let result = f.review();
        assert_eq!(result.items[0].status, Status::Current);
        assert!(result.items[0]
            .notes
            .iter()
            .any(|note| note.contains("multiple hard links")));
        assert_eq!(
            serde_json::to_value(&result.impact).unwrap()["complete"],
            false
        );
        assert_eq!(f.index.total_changes(), changes);
        assert_eq!(fs::read(&alias).unwrap(), b"synthetic original");
        assert_eq!(fs::read(&f.selection.path).unwrap(), b"synthetic original");
        let listed: Vec<_> = result.items[0]
            .related
            .iter()
            .filter(|related| related.kind == "hard_link")
            .collect();
        #[cfg(windows)]
        {
            assert_eq!(listed.len(), 1);
            assert_eq!(
                fs::canonicalize(&listed[0].path).unwrap(),
                fs::canonicalize(&alias).unwrap()
            );
            assert!(!result.blockers.contains(&HARD_LINKS_INCOMPLETE));
        }
        #[cfg(not(windows))]
        {
            assert!(listed.is_empty());
            assert!(result.blockers.contains(&HARD_LINKS_INCOMPLETE));
        }
    }
    #[cfg(windows)]
    #[test]
    fn too_many_hard_links_block_the_review_instead_of_a_partial_list() {
        let f = Fixture::new();
        for number in 0..64 {
            fs::hard_link(&f.selection.path, f.root.join(format!("link-{number}.jpg"))).unwrap();
        }
        let result = f.review();
        assert!(result.blocked && result.blockers.contains(&HARD_LINKS_INCOMPLETE));
        assert!(result.items[0]
            .related
            .iter()
            .all(|related| related.kind != "hard_link"));
    }
    fn alias_selection(f: &Fixture, name: &str, linked: bool) -> Selection {
        let path = f.root.join(name);
        if linked {
            fs::hard_link(&f.selection.path, &path).unwrap();
        } else {
            fs::copy(&f.selection.path, &path).unwrap();
        }
        let version = crate::source_version::read(&path).unwrap();
        let selection = Selection {
            root: f.selection.root.clone(),
            path: path.to_string_lossy().into_owned(),
            expected_source_version: version,
        };
        f.index
            .execute(
                "INSERT INTO media VALUES(?1,?2,18,?3,NULL)",
                params![
                    selection.root,
                    selection.path,
                    selection.expected_source_version
                ],
            )
            .unwrap();
        selection
    }
    #[test]
    fn selected_hard_links_group_without_equal_content_copies_or_unselected_aliases() {
        let f = Fixture::new();
        let alias = alias_selection(&f, "alias.jpg", true);
        let copy = alias_selection(&f, "copy.jpg", false);
        let outside = alias_selection(&f, "unselected.jpg", true);
        let report = review(
            &f.settings,
            &f.index,
            "one",
            vec![f.selection.clone(), copy, alias.clone()],
        )
        .unwrap();
        assert_eq!(report.selected_aliases.len(), 1);
        let members = &report.selected_aliases[0];
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].path, f.selection.path);
        assert_eq!(members[1].path, alias.path);
        assert!(members.iter().all(|member| member.path != outside.path));
        assert_eq!(report.items.len(), 3);
        assert!(report
            .items
            .iter()
            .all(|item| item.status == Status::Current));
        assert_eq!(fs::read(&outside.path).unwrap(), b"synthetic original");
    }
    #[test]
    fn noncurrent_selected_aliases_cannot_enter_a_group() {
        let f = Fixture::new();
        let mut alias = alias_selection(&f, "alias.jpg", true);
        alias.expected_source_version = "stale".into();
        let report = review(
            &f.settings,
            &f.index,
            "one",
            vec![f.selection.clone(), alias.clone()],
        )
        .unwrap();
        assert!(report.selected_aliases.is_empty());
        assert_eq!(report.items[1].status, Status::Changed);
        alias.expected_source_version = f.selection.expected_source_version.clone();
        f.index
            .execute(
                "UPDATE media SET source_version=NULL WHERE path=?1",
                [&alias.path],
            )
            .unwrap();
        let report = review(
            &f.settings,
            &f.index,
            "one",
            vec![f.selection.clone(), alias],
        )
        .unwrap();
        assert!(report.selected_aliases.is_empty());
        assert_eq!(report.items[1].status, Status::Unverified);
    }
    #[test]
    fn selected_alias_groups_respect_the_full_twenty_item_bound() {
        let f = Fixture::new();
        let mut selected = vec![f.selection.clone()];
        for number in 1..20 {
            selected.push(alias_selection(&f, &format!("alias-{number}.jpg"), true));
        }
        let changes = f.index.total_changes();
        let report = review(&f.settings, &f.index, "one", selected.clone()).unwrap();
        assert_eq!(report.selected_aliases.len(), 1);
        assert_eq!(report.selected_aliases[0].len(), 20);
        assert_eq!(f.index.total_changes(), changes);
        selected.push(alias_selection(&f, "too-many.jpg", true));
        assert!(review(&f.settings, &f.index, "one", selected).is_err());
    }
    #[test]
    fn selected_aliases_preserve_cross_root_entry_ownership() {
        let f = Fixture::new();
        let nested = f.root.join("nested");
        fs::create_dir(&nested).unwrap();
        let mut alias = alias_selection(&f, "nested/alias.jpg", true);
        let old_root = alias.root.clone();
        alias.root = nested.to_string_lossy().into_owned();
        f.index
            .execute(
                "UPDATE media SET root=?1 WHERE root=?2 AND path=?3",
                params![alias.root, old_root, alias.path],
            )
            .unwrap();
        f.settings
            .execute(
                "UPDATE user_data SET value=?1 WHERE key='openphoto.workspaces'",
                [
                    serde_json::json!([{"id":"one","roots":[f.selection.root,alias.root]}])
                        .to_string(),
                ],
            )
            .unwrap();
        let report = review(
            &f.settings,
            &f.index,
            "one",
            vec![f.selection.clone(), alias.clone()],
        )
        .unwrap();
        assert_eq!(report.selected_aliases[0][0].root, f.selection.root);
        assert_eq!(report.selected_aliases[0][1].root, alias.root);
    }
    #[test]
    fn workspace_membership_and_selection_bounds_are_enforced() {
        let f = Fixture::new();
        assert!(review(&f.settings, &f.index, "foreign", vec![f.selection.clone()]).is_err());
        assert!(review(&f.settings, &f.index, "one", vec![]).is_err());
        assert!(review(&f.settings, &f.index, "one", vec![f.selection.clone(); 21]).is_err());
        assert!(review(&f.settings, &f.index, "one", vec![f.selection.clone(); 2]).is_err());
        f.settings
            .execute("UPDATE user_data SET value='[]'", [])
            .unwrap();
        assert!(review(&f.settings, &f.index, "one", vec![f.selection.clone()]).is_err());
    }
    #[test]
    fn sidecars_and_live_candidates_are_reported_but_preserved() {
        let f = Fixture::new();
        fs::write(f.root.join("photo.xmp"), b"foreign sidecar").unwrap();
        fs::write(f.root.join("photo.jpg.xmp"), b"owned or unknown").unwrap();
        let companion = f.root.join("motion.mov").to_string_lossy().into_owned();
        f.index
            .execute("UPDATE media SET live_asset_id='pair'", [])
            .unwrap();
        f.index
            .execute(
                "INSERT INTO media VALUES(?1,?2,0,NULL,'pair')",
                params![f.selection.root, companion],
            )
            .unwrap();
        let report = f.review();
        let related = &report.items[0].related;
        assert_eq!(
            related.iter().filter(|r| r.kind == "xmp_candidate").count(),
            2
        );
        assert!(related.iter().any(|r| r.path == companion));
        assert_eq!(
            fs::read(f.root.join("photo.xmp")).unwrap(),
            b"foreign sidecar"
        );
    }
    #[test]
    fn companion_inventory_is_bounded_and_marked_incomplete() {
        let f = Fixture::new();
        f.index
            .execute("UPDATE media SET live_asset_id='pair'", [])
            .unwrap();
        for n in 0..102 {
            f.index
                .execute(
                    "INSERT INTO media VALUES(?1,?2,0,NULL,'pair')",
                    params![f.selection.root, format!("companion-{n}")],
                )
                .unwrap();
        }
        let report = f.review();
        assert_eq!(report.items[0].related.len(), 100);
        assert!(report.items[0]
            .notes
            .iter()
            .any(|s| s.contains("incomplete")));
    }
    #[test]
    fn read_budget_defers_verification_and_bounded_reader_refuses_large_sources() {
        let f = Fixture::new();
        let item = inspect(&f.index, &f.selection, &mut 0).unwrap();
        assert_eq!(item.status, Status::Unverified);
        assert!(crate::source_version::read_limited(Path::new(&f.selection.path), 17).is_err());
        assert_eq!(
            crate::source_version::read_limited(Path::new(&f.selection.path), 18).unwrap(),
            f.selection.expected_source_version
        );
    }
    #[test]
    fn readonly_open_neither_creates_database_nor_allows_index_writes() {
        let f = Fixture::new();
        let path = f.root.join("review.sqlite");
        assert!(readonly(&path).is_err());
        assert!(!path.exists());
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE sample(value TEXT);")
            .unwrap();
        drop(db);
        let db = readonly(&path).unwrap();
        assert!(db.execute("INSERT INTO sample VALUES('no')", []).is_err());
    }
    #[test]
    fn directory_replacement_and_parent_traversal_are_not_admitted() {
        let f = Fixture::new();
        assert!(ordinary(
            &f.root
                .join("..")
                .join(f.root.file_name().unwrap())
                .join("photo.jpg"),
            true
        )
        .is_err());
        fs::remove_file(&f.selection.path).unwrap();
        fs::create_dir(&f.selection.path).unwrap();
        assert_eq!(f.review().items[0].status, Status::Unavailable);
    }
    include!("recycle_review_observation_tests.rs");
}

#[cfg(test)]
fn review(
    settings: &Connection,
    index: &Connection,
    workspace: &str,
    selection: Vec<Selection>,
) -> Result<Review, String> {
    review_checked(settings, index, workspace, selection, &|| Ok(()))
}

#[cfg(test)]
fn review_checked(
    settings: &Connection,
    index: &Connection,
    workspace: &str,
    selection: Vec<Selection>,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Review, String> {
    Ok(review_observed_checked(settings, index, workspace, selection, check)?.report)
}

struct ObservedReview {
    report: Review,
    observations: Vec<Option<crate::recycle_source::Observation>>,
    folders: std::collections::BTreeMap<String, Option<crate::recycle_source::FolderObservation>>,
    parents: crate::recycle_source::ParentObservations,
    companions: companions::Evidence,
}
impl ObservedReview {
    fn recheck_with_waveform(
        &mut self,
        selection: &[Selection],
        waveform: &crate::waveform_cache::observation::Observation,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        waveform.recheck(check)?;
        self.recheck(selection, check)?;
        check()?;
        self.report.limitations.push(waveform.limitation());
        Ok(())
    }
    fn content(
        &self,
        selection: &[Selection],
    ) -> Result<Vec<Option<crate::recycle_impact::ContentIdentity>>, String> {
        if selection.len() != self.observations.len() || selection.len() != self.report.items.len()
        {
            return Err("Held source observations do not match this review".into());
        }
        let mut content = verified_content(selection, &self.report);
        for ((content, observation), selected) in
            content.iter_mut().zip(&self.observations).zip(selection)
        {
            if let Some(content) = content {
                content.recorded_xmp_identity = observation
                    .as_ref()
                    .ok_or("Current source has no held observation")?
                    .recorded_xmp_identity();
                content.recorded_root_identity = self
                    .folders
                    .get(&selected.root)
                    .ok_or("Current source has no selected-folder observation")?
                    .as_ref()
                    .and_then(|folder| folder.recorded_xmp_identity());
                content.spellings = crate::recycle_source::spellings(Path::new(&selected.path))?;
            }
        }
        Ok(content)
    }
    fn recheck(
        &self,
        selection: &[Selection],
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        if selection.len() != self.observations.len() || selection.len() != self.report.items.len()
        {
            return Err("Held source observations do not match this review".into());
        }
        self.parents.recheck(check)?;
        for (root, folder) in &self.folders {
            check()?;
            ordinary(Path::new(root), false)?;
            if let Some(folder) = folder {
                folder.recheck(Path::new(root))?;
            }
        }
        for ((selected, observed), item) in selection
            .iter()
            .zip(&self.observations)
            .zip(&self.report.items)
        {
            check()?;
            if selected.root != item.root || selected.path != item.path {
                return Err("Held source observations do not match this review".into());
            }
            if let Some(observed) = observed {
                ordinary(Path::new(&selected.root), false)?;
                ordinary(Path::new(&selected.path), true)?;
                crate::safe_media_path(&selected.root, &selected.path)?;
                observed.recheck(Path::new(&selected.path))?;
            }
        }
        self.companions.recheck(selection, check)?;
        check()
    }
}

fn review_observed_checked(
    settings: &Connection,
    index: &Connection,
    workspace: &str,
    selection: Vec<Selection>,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<ObservedReview, String> {
    check()?;
    if selection.is_empty() || selection.len() > MAX_SELECTION {
        return Err("Review 1–20 selected library files at a time".into());
    }
    let roots = crate::user_data::workspace_roots_from(settings, workspace)?;
    let mut seen = HashSet::new();
    for item in &selection {
        if !roots.contains(&item.root)
            || item.root.len() > 4096
            || item.path.len() > 4096
            || item.path.contains('\0')
            || item.expected_source_version.len() > 256
        {
            return Err("Selection is outside this workspace or invalid".into());
        }
        if !seen.insert((&item.root, &item.path)) {
            return Err("Selection contains duplicate library entries".into());
        }
    }
    let mut budget = HASH_BUDGET;
    let mut inspected = selection
        .iter()
        .map(|s| inspect_observed_checked(index, s, &mut budget, check))
        .collect::<Result<Vec<_>, _>>()?;
    let chosen = selection
        .iter()
        .map(|selected| crate::recycle_impact::key(&selected.path))
        .collect::<Result<HashSet<_>, _>>()?;
    for ((item, observed), selected) in inspected.iter_mut().zip(&selection) {
        let Some(observed) = observed.as_ref().filter(|observed| observed.links > 1) else {
            continue;
        };
        let names = observed.hard_links(Path::new(&selected.path), check);
        check()?;
        let Ok(names) = names else {
            item.blockers.push(HARD_LINKS_INCOMPLETE);
            item.notes
                .push("Original has multiple hard links that could not all be listed".into());
            continue;
        };
        for name in names {
            let path = name.to_string_lossy().into_owned();
            if !chosen.contains(&crate::recycle_impact::key(&path)?) {
                item.related.push(Related {
                    path,
                    kind: "hard_link",
                });
            }
        }
        item.notes.push("Original has multiple hard links. The other names keep the content; saved references to them were not checked".into());
    }
    let companions = companions::observe(
        index,
        &roots,
        &selection,
        inspected.iter_mut().map(|(item, _)| item).collect(),
        check,
    )?;
    // Keep every verified original handle alive together: IDs cannot be compared
    // safely across independently released observations when files may disappear.
    let mut groups: Vec<Vec<usize>> = vec![];
    for (position, (_, observed)) in inspected.iter().enumerate() {
        check()?;
        let Some(observed) = observed else { continue };
        ordinary(Path::new(&selection[position].root), false)?;
        ordinary(Path::new(&selection[position].path), true)?;
        crate::safe_media_path(&selection[position].root, &selection[position].path)?;
        observed.recheck(Path::new(&selection[position].path))?;
        if let Some(group) = groups.iter_mut().find(|group| {
            inspected[group[0]]
                .1
                .as_ref()
                .is_some_and(|other| observed.same_file(other))
        }) {
            group.push(position);
        } else {
            groups.push(vec![position]);
        }
    }
    let selected_aliases = groups
        .into_iter()
        .filter(|group| group.len() > 1)
        .map(|group| {
            group
                .into_iter()
                .map(|position| AliasPath {
                    root: selection[position].root.clone(),
                    path: selection[position].path.clone(),
                })
                .collect()
        })
        .collect();
    let mut folders = std::collections::BTreeMap::new();
    for (selected, (_, source)) in selection.iter().zip(&inspected) {
        check()?;
        if source.is_some() && !folders.contains_key(&selected.root) {
            ordinary(Path::new(&selected.root), false)?;
            let folder =
                crate::recycle_source::FolderObservation::observe(Path::new(&selected.root))?;
            ordinary(Path::new(&selected.root), false)?;
            folders.insert(selected.root.clone(), folder);
        }
    }
    let parents = crate::recycle_source::ParentObservations::observe(
        selection
            .iter()
            .zip(&inspected)
            .filter(|(_, (_, observed))| observed.is_some())
            .map(|(selected, _)| Path::new(&selected.path)),
        folders.keys().map(Path::new),
        check,
    )?;
    let (items, observations): (Vec<Item>, Vec<_>) = inspected.into_iter().unzip();
    let mut blockers: Vec<Blocker> = vec![];
    for item in &items {
        blockers.extend(&item.blockers);
        if item.status != Status::Current {
            blockers.push(SOURCE_NOT_CURRENT);
        }
    }
    check()?;
    let mut observed = ObservedReview { observations, folders, parents, companions, report: Review {
        read_only: true,
        selected_aliases,
        impact: crate::recycle_impact::Impact::default(),
        items,
        blocked: false,
        blockers: vec![],
        limitations: vec![
            "No files or index records were moved, deleted or changed",
            "This report is not authorization to recycle; all checks must be repeated at execution",
            "Saved-path reference candidates are advisory; see the incomplete impact inventory",
            "XMP candidates are preserved; ownership is not inferred from names",
            "Same-folder companions are matched by file name only: Live Photo pairs, RAW and JPEG pairs, AAE edits and XMP sidecars; renamed companions and companions in other folders are not found",
            "Alias groups cover current verified selected paths only; other hard links are listed, but their saved references are not checked",
            "Selected Windows parent paths have bounded metadata observations; names and contents are not locked and may change after a check",
            "Parent observation limits are 20 selected paths, 64 parent directories per path and 128 retained directory handles including selected roots",
            "Windows Recycle Bin execution and undo are not enabled",
            "Previews, exports, vault imports and AI indexing must be idle when a review starts and ends; later work and other processes are not locked",
        ],
    }};
    observed.report.block(blockers);
    observed.recheck(&selection, check)?;
    Ok(observed)
}

fn verified_content(
    selection: &[Selection],
    review: &Review,
) -> Vec<Option<crate::recycle_impact::ContentIdentity>> {
    selection
        .iter()
        .zip(&review.items)
        .map(|(selected, item)| {
            if item.status != Status::Current
                || selected.root != item.root
                || selected.path != item.path
            {
                return None;
            }
            crate::recycle_impact::ContentIdentity::verified_version(
                &selected.expected_source_version,
            )
        })
        .collect()
}

/// Review one selection against the stores in `directory`, opened read-only.
fn review_stores(
    directory: &Path,
    workspace_id: &str,
    selection: &[Selection],
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Review, String> {
    const SETTINGS: &str = "Saved settings store";
    const INDEX: &str = "Saved library index";
    let settings_path = directory.join("user-data.sqlite");
    let index_path = directory.join("media-index.sqlite");
    // Open existing stores read-only: review cannot create, migrate or reconcile them.
    let settings = stores::required(&settings_path, SETTINGS, check)?;
    let index = stores::required(&index_path, INDEX, check)?;
    let before = crate::user_data::workspace_roots_from(&settings, workspace_id)?;
    let tx = index.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut observed =
        review_observed_checked(&settings, &tx, workspace_id, selection.to_vec(), check)?;
    // End the snapshot here: while it is open a Sync cannot commit, so the final
    // index check could never see the change it is looking for.
    drop(tx);
    let content = observed.content(selection)?;
    let waveform =
        crate::waveform_cache::observation::observe(&directory.join("audio-waveforms-v1"), check)?;
    let saved = stores::OptionalStores::open(directory, check)?;
    let (impact, stamp) = crate::recycle_impact::scan_with_stores(
        &settings,
        saved.connections(),
        selection,
        &content,
        check,
    )?;
    let fresh = stores::required_again(&settings_path, SETTINGS)?;
    if before != crate::user_data::workspace_roots_from(&fresh, workspace_id)? {
        return Err("Workspace folders changed during review; retry".into());
    }
    let fresh_saved = saved.open_again(directory, check)?;
    let (_, fresh_stamp) = crate::recycle_impact::scan_with_stores(
        &fresh,
        fresh_saved.connections(),
        selection,
        &content,
        check,
    )?;
    if stamp != fresh_stamp {
        return Err("Saved reference inventory changed during review; refresh it".into());
    }
    let fresh_index = stores::required_again(&index_path, INDEX)?;
    observed
        .companions
        .recheck_index(&fresh_index, &before, selection, check)?;
    observed.recheck_with_waveform(selection, &waveform, check)?;
    observed.report.block(saved.blockers());
    observed.report.impact = impact;
    Ok(observed.report)
}

/// The complete review: this app's own workers must be idle before and after it.
pub(crate) fn review_when_idle(
    directory: &Path,
    workspace_id: &str,
    selection: &[Selection],
    render_work: &crate::render_work::Work,
    indexing: &crate::ai_index::AiIndexState,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Review, String> {
    check()?;
    let render_stamp = render_work.idle_stamp()?;
    let indexing_stamp = indexing.idle_stamp()?;
    let report = review_stores(directory, workspace_id, selection, check)?;
    render_work.recheck(render_stamp)?;
    indexing.recheck_idle(&indexing_stamp)?;
    check()?;
    Ok(report)
}

#[tauri::command]
pub async fn review_library_recycle(
    jobs: tauri::State<'_, crate::recycle_review_jobs::ReviewJobs>,
    previews: tauri::State<'_, crate::video_preview::PreviewJobs>,
    indexing: tauri::State<'_, crate::ai_index::AiIndexState>,
    job_id: String,
    workspace_id: String,
    selection: Vec<Selection>,
) -> Result<Review, String> {
    // Reserve the only worker before enqueueing; cancelled workers keep their slot
    // until the blocking closure exits, including across slow OS reads.
    let lease = jobs.claim(&job_id)?;
    let render_work = previews.render_work.clone();
    let indexing = indexing.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let directory = dirs::data_local_dir()
            .ok_or("Local data directory unavailable")?
            .join("Open-Photo");
        review_when_idle(
            &directory,
            &workspace_id,
            &selection,
            &render_work,
            &indexing,
            &|| lease.check(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
