//! Same-folder companions and selected media-index rows. Names and metadata only:
//! companions are reported, never read, selected, renamed or removed.
use super::{live_matches, ordinary, ordinary_checked, saved_row, SavedRow};
use super::{Blocker, Item, Related, Selection, MAX_COMPANIONS};
use crate::recycle_source::UnreadObservation;
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Directory entries examined by one pass, across every selected folder.
const MAX_ENTRIES: usize = 50_000;
// The Library pairs Live Photos with these sets (livePhotoPairing in src/App.tsx).
const LIVE_IMAGES: &[&str] = &["heic", "heif", "jpg", "jpeg"];
const LIVE_ID_VIDEOS: &[&str] = &["mov", "mp4", "m4v"];
const LIVE_STEM_VIDEO: &str = "mov";
const JPEG: &[&str] = &["jpg", "jpeg"];
// Library formats first, then common camera formats the Library does not index.
const RAW: &[&str] = &[
    "dng", "cr2", "cr3", "nef", "arw", "raf", "iiq", "crw", "nrw", "orf", "pef", "rw2", "srw",
];

pub(super) const UNREADABLE: Blocker = Blocker {
    code: "companion_unreadable",
    message: "A companion file is linked, unavailable or could not be inspected",
};
pub(super) const INCOMPLETE: Blocker = Blocker {
    code: "companion_inventory_incomplete",
    message:
        "There are too many files or companions to list, so the companion inventory is incomplete",
};
const FOLDER_UNREADABLE: Blocker = Blocker {
    code: "companion_folder_unreadable",
    message: "A selected file's folder could not be listed, so its companions are unknown",
};
const COMPANIONS_CHANGED: &str = "Companion files changed, review again";
const INDEX_CHANGED: &str = "The media index changed, review again";

#[derive(Debug, PartialEq, Eq)]
struct Member {
    path: PathBuf,
    /// Lowercase name, for the case-insensitive rules used by the Library.
    name: String,
    regular: bool,
    bytes: u64,
    modified: Option<SystemTime>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Problem {
    Unreadable,
    TooMany,
}
#[derive(Debug, Default, PartialEq, Eq)]
struct Found {
    members: Vec<Member>,
    problem: Option<Problem>,
}
#[derive(Debug, PartialEq, Eq)]
struct IndexEvidence {
    row: Option<SavedRow>,
    live_matches: Vec<String>,
    /// Same-name candidates and whether the index already pairs them by identifier.
    paired: Vec<(String, bool)>,
}
pub(super) struct Evidence {
    limit: usize,
    /// None marks a selection whose path was not admitted; its folder is never listed.
    found: Vec<Option<Found>>,
    held: Vec<(PathBuf, UnreadObservation)>,
    index: Vec<IndexEvidence>,
}

fn split(name: &str) -> (&str, &str) {
    name.rsplit_once('.').unwrap_or((name, ""))
}
fn lower_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}
fn is_media(extension: &str) -> bool {
    crate::SUPPORTED.contains(&extension) || RAW.contains(&extension)
}

/// List each selected folder once. Only cancellation is an error; other failures
/// stay in the result so that they can be reported as blockers.
fn find(
    selection: &[Selection],
    admitted: &[bool],
    limit: usize,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Vec<Option<Found>>, String> {
    let mut folders: BTreeMap<&Path, Vec<usize>> = BTreeMap::new();
    for (position, (selected, admitted)) in selection.iter().zip(admitted).enumerate() {
        if let Some(folder) = Path::new(&selected.path).parent().filter(|_| *admitted) {
            folders.entry(folder).or_default().push(position);
        }
    }
    let mut remaining = limit;
    let mut result: Vec<Option<Found>> = selection.iter().map(|_| None).collect();
    for (folder, positions) in folders {
        check()?;
        let mut found: Vec<Found> = positions.iter().map(|_| Found::default()).collect();
        let sources: Vec<&Path> = positions
            .iter()
            .map(|position| Path::new(&selection[*position].path))
            .collect();
        let problem = list(folder, &sources, &mut found, &mut remaining, check)?;
        for (position, mut found) in positions.into_iter().zip(found) {
            found.problem = found.problem.or(problem);
            found.members.sort_by(|a, b| a.path.cmp(&b.path));
            result[position] = Some(found);
        }
    }
    Ok(result)
}
fn list(
    folder: &Path,
    sources: &[&Path],
    found: &mut [Found],
    remaining: &mut usize,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Option<Problem>, String> {
    let names: Vec<String> = sources.iter().map(|source| lower_name(source)).collect();
    let folder_ok = ordinary_checked(folder, false, check).is_ok();
    check()?;
    if !folder_ok {
        return Ok(Some(Problem::Unreadable));
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return Ok(Some(Problem::Unreadable));
    };
    for entry in entries {
        check()?;
        if *remaining == 0 {
            return Ok(Some(Problem::TooMany));
        }
        *remaining -= 1;
        let Ok(entry) = entry else {
            return Ok(Some(Problem::Unreadable));
        };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let (stem, extension) = split(&name);
        let sidecar = matches!(extension, "xmp" | "aae");
        if !sidecar && !is_media(extension) {
            continue;
        }
        for ((source, source_name), found) in sources.iter().zip(&names).zip(found.iter_mut()) {
            let related =
                stem == split(source_name).0 || (extension == "xmp" && stem == source_name);
            // The index can hold an older letter case than the disk.
            let selected = if cfg!(windows) {
                name == *source_name
            } else {
                source.file_name() == Some(entry.file_name().as_os_str())
            };
            if !related || selected {
                continue;
            }
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            if found.members.len() >= MAX_COMPANIONS {
                found.problem = Some(Problem::TooMany);
                continue;
            }
            let path = folder.join(entry.file_name());
            // Directory listings can hold stale sizes and times; ask for the file itself.
            let Ok(meta) = fs::symlink_metadata(&path) else {
                found.problem = Some(Problem::Unreadable);
                continue;
            };
            found.members.push(Member {
                regular: ordinary(&path, true).is_ok(),
                name: name.clone(),
                bytes: meta.len(),
                modified: meta.modified().ok(),
                path,
            });
        }
    }
    Ok(None)
}

/// The Library pairs by identifier first, but only one image with one video.
fn paired_by_identifier(
    db: &Connection,
    roots: &[String],
    path: &str,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<bool, String> {
    let mut identifier = None;
    for root in roots {
        check()?;
        let saved: Option<Option<String>> = db
            .query_row(
                "SELECT live_asset_id FROM media WHERE root=?1 AND path=?2",
                params![root, path],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        identifier = saved
            .flatten()
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        if identifier.is_some() {
            break;
        }
    }
    let Some(identifier) = identifier else {
        return Ok(false);
    };
    let (mut images, mut videos) = (BTreeSet::new(), BTreeSet::new());
    let mut statement = db
        .prepare("SELECT path FROM media WHERE root=?1 AND trim(live_asset_id)=?2 LIMIT 101")
        .map_err(|e| e.to_string())?;
    for root in roots {
        check()?;
        let paths = statement
            .query_map(params![root, identifier], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        for path in paths {
            let name = path.to_lowercase();
            let extension = split(&name).1;
            if LIVE_IMAGES.contains(&extension) {
                images.insert(path);
            } else if LIVE_ID_VIDEOS.contains(&extension) {
                videos.insert(path);
            }
        }
    }
    Ok(images.len() == 1 && videos.len() == 1)
}

fn live_extension(extension: &str) -> bool {
    extension == LIVE_STEM_VIDEO || LIVE_IMAGES.contains(&extension)
}
/// The selected file and its same-name Live Photo candidates, or nothing to pair.
fn live_candidates(selected: &Selection, found: &Found) -> Vec<String> {
    let source = lower_name(Path::new(&selected.path));
    if !live_extension(split(&source).1) {
        return vec![];
    }
    let others: Vec<String> = found
        .members
        .iter()
        .filter(|member| {
            let (stem, extension) = split(&member.name);
            member.regular && stem == split(&source).0 && live_extension(extension)
        })
        .map(|member| member.path.to_string_lossy().into_owned())
        .collect();
    if others.is_empty() {
        return vec![];
    }
    std::iter::once(selected.path.clone())
        .chain(others)
        .collect()
}
fn index_evidence(
    db: &Connection,
    roots: &[String],
    selected: &Selection,
    candidates: &[String],
    check: &dyn Fn() -> Result<(), String>,
) -> Result<IndexEvidence, String> {
    check()?;
    let row = saved_row(db, selected)?;
    let live_matches = match row.as_ref().and_then(|row| row.live_asset_id.as_deref()) {
        Some(live) if !live.is_empty() => live_matches(db, selected, live)?,
        _ => vec![],
    };
    let paired = candidates
        .iter()
        .map(|path| Ok((path.clone(), paired_by_identifier(db, roots, path, check)?)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(IndexEvidence {
        row,
        live_matches,
        paired,
    })
}

/// Slash and case differences must not list one companion twice.
fn path_key(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}
fn relate(item: &mut Item, path: &Path, kind: &'static str) {
    let path = path.to_string_lossy().into_owned();
    if !item
        .related
        .iter()
        .any(|related| path_key(&related.path) == path_key(&path))
    {
        item.related.push(Related { path, kind });
    }
}
fn report(item: &mut Item, found: &Found, paired: &[(String, bool)]) {
    match found.problem {
        Some(Problem::Unreadable) => {
            item.blockers.push(FOLDER_UNREADABLE);
            item.notes.push(
                "This file's folder could not be listed completely; companions are unknown".into(),
            );
        }
        Some(Problem::TooMany) => {
            item.blockers.push(INCOMPLETE);
            item.notes.push(
                "This file's folder exceeds the companion listing limit; the companion list is incomplete".into(),
            );
        }
        None => (),
    }
    let source = lower_name(Path::new(&item.path));
    let (stem, extension) = split(&source);
    let mut other_media = false;
    for member in &found.members {
        let (member_stem, member_extension) = split(&member.name);
        let same_stem = member_stem == stem;
        if member_extension == "xmp" {
            // Usually listed already; this also covers mixed-case names.
            relate(item, &member.path, "xmp_candidate");
        }
        if !member.regular {
            if !item.blockers.contains(&UNREADABLE) {
                item.blockers.push(UNREADABLE);
            }
            if member_extension != "xmp" {
                item.notes.push(
                    "A same-name companion is linked or not a regular file; separate review required"
                        .into(),
                );
            }
        }
        if same_stem && is_media(member_extension) {
            other_media = true;
        }
        if !member.regular || !same_stem {
            continue;
        }
        if member_extension == "aae" {
            relate(item, &member.path, "aae_sidecar");
        } else if (JPEG.contains(&extension) && RAW.contains(&member_extension))
            || (RAW.contains(&extension) && JPEG.contains(&member_extension))
        {
            relate(item, &member.path, "raw_jpeg_match");
        }
    }
    if other_media {
        let shared = format!("{stem}.xmp");
        let mut unclear = false;
        for related in &mut item.related {
            if related.kind == "xmp_candidate" && lower_name(Path::new(&related.path)) == shared {
                related.kind = "xmp_shared_candidate";
                unclear = true;
            }
        }
        if unclear {
            item.notes.push(
                "An XMP sidecar matches more than one same-name file; its owner is unclear".into(),
            );
        }
    }
    // The first entry is the selected file. Files already paired by identifier leave
    // the same-name group, exactly as they do in the Library.
    if paired
        .first()
        .is_none_or(|(_, by_identifier)| *by_identifier)
    {
        return;
    }
    let (videos, images): (Vec<_>, Vec<_>) = paired
        .iter()
        .filter(|(_, by_identifier)| !by_identifier)
        .map(|(path, _)| path)
        .partition(|path| split(&path.to_lowercase()).1 == LIVE_STEM_VIDEO);
    if videos.len() == 1 && images.len() == 1 {
        for path in videos.into_iter().chain(images) {
            if *path != item.path {
                relate(item, Path::new(path), "live_stem_match");
            }
        }
    } else if !videos.is_empty() && !images.is_empty() {
        item.notes.push(
            "Several same-name images or videos could form a Live Photo; the Library does not pair them"
                .into(),
        );
    }
}

/// Add companions to admitted items and retain the evidence behind them.
pub(super) fn observe(
    db: &Connection,
    roots: &[String],
    selection: &[Selection],
    items: Vec<&mut Item>,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Evidence, String> {
    observe_limited(db, roots, selection, items, MAX_ENTRIES, check)
}
pub(super) fn observe_limited(
    db: &Connection,
    roots: &[String],
    selection: &[Selection],
    items: Vec<&mut Item>,
    limit: usize,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Evidence, String> {
    let admitted: Vec<bool> = items.iter().map(|item| item.admitted).collect();
    let found = find(selection, &admitted, limit, check)?;
    let (mut held, mut index) = (vec![], vec![]);
    for ((selected, item), found) in selection.iter().zip(items).zip(&found) {
        let candidates = found
            .as_ref()
            .map(|found| live_candidates(selected, found))
            .unwrap_or_default();
        let evidence = index_evidence(db, roots, selected, &candidates, check)?;
        if let Some(found) = found {
            report(item, found, &evidence.paired);
            for member in found.members.iter().filter(|member| member.regular) {
                check()?;
                match UnreadObservation::observe(&member.path) {
                    Ok(observed) => held.push((member.path.clone(), observed)),
                    Err(_) if item.blockers.contains(&UNREADABLE) => (),
                    Err(_) => item.blockers.push(UNREADABLE),
                }
            }
        }
        index.push(evidence);
    }
    Ok(Evidence {
        limit,
        found,
        held,
        index,
    })
}
impl Evidence {
    /// Added, removed, replaced or modified companions all invalidate the review.
    pub(super) fn recheck(
        &self,
        selection: &[Selection],
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        let admitted: Vec<bool> = self.found.iter().map(Option::is_some).collect();
        if find(selection, &admitted, self.limit, check)? != self.found {
            return Err(COMPANIONS_CHANGED.into());
        }
        for (path, observed) in &self.held {
            check()?;
            observed
                .recheck(path)
                .map_err(|_| COMPANIONS_CHANGED.to_string())?;
        }
        Ok(())
    }
    /// Compare the rows this review used with a fresh connection's view of them.
    pub(super) fn recheck_index(
        &self,
        db: &Connection,
        roots: &[String],
        selection: &[Selection],
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        if selection.len() != self.index.len() {
            return Err("Held index evidence does not match this review".into());
        }
        for (selected, before) in selection.iter().zip(&self.index) {
            let candidates: Vec<String> =
                before.paired.iter().map(|(path, _)| path.clone()).collect();
            if index_evidence(db, roots, selected, &candidates, check)? != *before {
                return Err(INDEX_CHANGED.into());
            }
        }
        Ok(())
    }
}
