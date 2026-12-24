//! Bounded saved-reference candidates. Never a complete inventory or execution grant.
use crate::recycle_review::Selection;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_ROW: usize = 2 * 1024 * 1024;
const MAX_DOCUMENTS: usize = 1000;
const MAX_REFERENCES: usize = 256;
/// Tables with a row for every library file or tag save grow with the library. Every row is
/// still read, validated and fingerprinted, one at a time, but it does not use up the limits
/// above, which protect what a review keeps in memory and returns.
const MAX_LIBRARY_ROWS: usize = 5_000_000;
const MAX_LIBRARY_BYTES: u64 = 16 * 1024 * 1024 * 1024;
#[path = "recycle_impact_ai_work.rs"]
mod ai_work;
#[path = "recycle_impact_annotations.rs"]
mod annotations;
#[path = "recycle_impact_image_cache.rs"]
mod image_cache;
#[path = "recycle_impact_legacy.rs"]
mod legacy;
#[cfg(test)]
#[path = "recycle_impact_limits_tests.rs"]
mod limits_tests;
#[path = "recycle_impact_ocr_cache.rs"]
mod ocr_cache;
#[path = "recycle_impact_people_cache.rs"]
mod people_cache;
#[cfg(test)]
#[path = "recycle_impact_people_names_tests.rs"]
mod people_names_tests;
#[path = "recycle_impact_project_migrations.rs"]
mod project_migrations;
#[path = "recycle_impact_smart_rules.rs"]
mod smart_rules;
#[path = "recycle_impact_transitions.rs"]
mod transitions;
#[path = "recycle_impact_video_cache.rs"]
mod video_cache;
#[path = "recycle_impact_xmp.rs"]
mod xmp;
#[path = "recycle_impact_xmp_folders.rs"]
mod xmp_folders;
#[path = "recycle_impact_xmp_stages.rs"]
mod xmp_stages;

#[derive(Debug, Serialize)]
pub(crate) struct Reference {
    kind: &'static str,
    workspace_id: Option<String>,
    workspace_name: Option<String>,
    name: String,
    id: String,
    revision: Option<u64>,
    history_id: Option<i64>,
    source_snapshot: Option<String>,
}
#[derive(Debug, Serialize)]
pub(crate) struct Item {
    root: String,
    path: String,
    references: Vec<Reference>,
}
#[derive(Debug, Serialize)]
pub(crate) struct Impact {
    complete: bool,
    items: Vec<Item>,
    limitations: Vec<String>,
}
impl Default for Impact {
    fn default() -> Self {
        Self {
            complete: false,
            items: vec![],
            limitations: vec!["Saved references have not been inspected".into()],
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct ContentIdentity {
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
    pub(crate) recorded_xmp_identity: Option<String>,
    pub(crate) recorded_root_identity: Option<String>,
    /// Other spellings of the selected path, such as its short name.
    pub(crate) spellings: Vec<String>,
}
impl ContentIdentity {
    pub(crate) fn verified_version(value: &str) -> Option<Self> {
        let fields = value.split(':').collect::<Vec<_>>();
        if fields.len() != 5
            || fields[0] != "source-v1"
            || fields[2].parse::<u64>().is_err()
            || fields[3].parse::<u32>().ok()? >= 1_000_000_000
            || fields[4].len() != 64
            || !fields[4].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        Some(Self {
            bytes: fields[1].parse().ok()?,
            sha256: fields[4].to_ascii_lowercase(),
            recorded_xmp_identity: None,
            recorded_root_identity: None,
            spellings: vec![],
        })
    }
}
struct Scan<'a> {
    remaining: usize,
    references: usize,
    documents: usize,
    library_rows: usize,
    library_bytes: u64,
    roots: usize,
    paths: usize,
    workspaces: usize,
    names: BTreeMap<String, String>,
    stamp: Sha256,
    report: Impact,
    keys: Vec<PathKeys>,
    content: Vec<Option<ContentIdentity>>,
    xmp_paths: BTreeMap<i64, XmpJournalPath>,
    check: &'a dyn Fn() -> Result<(), String>,
}
struct XmpJournalPath {
    workspace: String,
    selected: Vec<usize>,
}
#[derive(Deserialize)]
struct Workspace {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    root: String,
    #[serde(default)]
    roots: Vec<String>,
}
#[derive(Deserialize)]
struct Collection {
    id: String,
    #[serde(rename = "workspaceId")]
    workspace: String,
    name: String,
    paths: Vec<String>,
}

/// One selected original under every spelling the review resolved.
struct PathKeys(Vec<String>);
impl PathKeys {
    fn new(path: &str, spellings: &[String]) -> Result<Self, String> {
        let mut keys = vec![key(path)?];
        for spelling in spellings {
            let next = key(spelling)?;
            if !keys.contains(&next) {
                keys.push(next);
            }
        }
        Ok(Self(keys))
    }
    fn is(&self, path_key: &str) -> bool {
        self.0.iter().any(|key| key == path_key)
    }
    fn inside(&self, root_key: &str) -> bool {
        self.0.iter().any(|key| within(key, root_key))
    }
}
/// Windows compares names without case one character at a time, accented letters included.
fn fold(letter: char) -> char {
    if letter.is_ascii() {
        return letter.to_ascii_lowercase();
    }
    let single =
        |mut letters: std::char::ToUppercase| letters.next().filter(|_| letters.next().is_none());
    // Letters that would expand or become plain ASCII are different names to Windows.
    single(letter.to_uppercase())
        .filter(|upper| !upper.is_ascii())
        .unwrap_or(letter)
}
/// No filesystem traversal: these are lexical saved-path candidates only.
pub(crate) fn key(path: &str) -> Result<String, String> {
    if path.len() > 4096 || path.contains('\0') || !std::path::Path::new(path).is_absolute() {
        return Err("Saved reference contains an invalid absolute path".into());
    }
    let normalized = path
        .replace('\\', "/")
        .chars()
        .map(fold)
        .collect::<String>();
    let normalized = if let Some(unc) = normalized.strip_prefix("//?/unc/") {
        format!("//{unc}")
    } else {
        normalized
            .strip_prefix("//?/")
            .unwrap_or(&normalized)
            .to_string()
    };
    if normalized.split('/').any(|part| matches!(part, "." | "..")) {
        return Err("Saved reference contains an ambiguous path".into());
    }
    Ok(normalized.trim_end_matches('/').to_string())
}
fn bindings_from_record(raw: &str) -> Result<BTreeMap<String, String>, String> {
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("unique saved source bindings")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> Result<Self::Value, M::Error> {
            let mut values = BTreeMap::new();
            while let Some((id, root)) = map.next_entry::<String, String>()? {
                if values.insert(id, root).is_some() {
                    return Err(serde::de::Error::custom("Duplicate source binding"));
                }
            }
            Ok(values)
        }
    }
    let mut reader = serde_json::Deserializer::from_str(raw);
    let result = serde::de::Deserializer::deserialize_map(&mut reader, Unique)
        .map_err(|_| "Saved project bindings need repair")?;
    reader
        .end()
        .map_err(|_| "Saved project bindings need repair")?;
    Ok(result)
}
fn within(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|suffix| suffix.starts_with('/'))
}
fn decode_setting(raw: &str) -> Result<serde_json::Value, String> {
    let mut value: serde_json::Value =
        serde_json::from_str(raw).map_err(|_| "Saved reference settings need repair")?;
    if value.get("schemaVersion").is_some() {
        if value["schemaVersion"] != 1 {
            return Err("Unsupported saved reference settings version".into());
        }
        value = value
            .get("value")
            .cloned()
            .ok_or("Saved reference settings need repair")?;
    }
    Ok(value)
}
fn label(value: &str, max: usize) -> Result<(), String> {
    if value.is_empty() || value.len() > max || value.chars().any(char::is_control) {
        return Err("Saved reference identity or name needs repair".into());
    }
    Ok(())
}
/// Duplicate check for rows in key order, without keeping every key in memory.
fn repeated<T: PartialEq>(previous: &mut Option<T>, next: T) -> bool {
    let same = previous.as_ref() == Some(&next);
    *previous = Some(next);
    same
}
impl Scan<'_> {
    fn table_present(&mut self, db: &Connection, name: &str) -> Result<bool, String> {
        (self.check)()?;
        self.record(name.as_bytes())?;
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
                [name],
                |r| r.get(0),
            )
            .map_err(|_| "Saved reference schema is unavailable")?;
        self.record(if exists { b"present" } else { b"absent" })?;
        if !exists {
            self.note(&format!(
                "{name} is unavailable; that saved-reference format was not checked"
            ));
        }
        Ok(exists)
    }
    /// Fingerprint why a store was skipped. Only absence is a standing limitation.
    fn skipped_store(&mut self, unreadable: bool, stamp: &[u8], note: &str) -> Result<(), String> {
        if unreadable {
            return self.record(b"store unreadable");
        }
        self.record(stamp)?;
        self.note(note);
        Ok(())
    }
    fn note(&mut self, note: &str) {
        if !self.report.limitations.iter().any(|value| value == note) {
            self.report.limitations.push(note.into());
        }
    }
    fn entry(&mut self) -> Result<(), String> {
        (self.check)()?;
        self.documents += 1;
        if self.documents > MAX_DOCUMENTS {
            return Err("Saved reference inventory exceeds 1000 saved records".into());
        }
        Ok(())
    }
    /// Admit one row of a table that grows with the library.
    fn library_row(&mut self, size: usize, max: usize, too_large: &str) -> Result<(), String> {
        (self.check)()?;
        self.library_rows += 1;
        if self.library_rows > MAX_LIBRARY_ROWS {
            return Err("Saved library records exceed the 5,000,000 row review limit".into());
        }
        if size > max {
            return Err(too_large.into());
        }
        Ok(())
    }
    /// Fingerprint part of a library row without retaining it.
    fn stream(&mut self, value: &[u8]) -> Result<(), String> {
        self.library_bytes += value.len() as u64;
        if self.library_bytes > MAX_LIBRARY_BYTES {
            return Err("Saved library records exceed the 16 GiB review byte budget".into());
        }
        self.stamp.update((value.len() as u64).to_le_bytes());
        self.stamp.update(value);
        Ok(())
    }
    fn record(&mut self, value: &[u8]) -> Result<(), String> {
        (self.check)()?;
        self.remaining = self
            .remaining
            .checked_sub(value.len())
            .ok_or("Saved reference inventory exceeds the 8 MiB scan budget")?;
        self.stamp.update((value.len() as u64).to_le_bytes());
        self.stamp.update(value);
        Ok(())
    }
    fn add(&mut self, selected: usize, reference: Reference) -> Result<(), String> {
        (self.check)()?;
        self.references += 1;
        if self.references > MAX_REFERENCES {
            return Err(
                "Saved reference inventory exceeds 256 candidates. Select fewer files; indexed videos and photos with many faces use the most"
                    .into(),
            );
        }
        self.report.items[selected].references.push(reference);
        Ok(())
    }
    fn setting(&mut self, db: &Connection, name: &str) -> Result<Option<String>, String> {
        self.setting_bounded(db, name, self.remaining)
    }
    fn setting_bounded(
        &mut self,
        db: &Connection,
        name: &str,
        limit: usize,
    ) -> Result<Option<String>, String> {
        let value: Option<(usize, Option<String>)> = db.query_row(
            "SELECT length(CAST(value AS BLOB)),CASE WHEN length(CAST(value AS BLOB))<=?1 THEN value END FROM user_data WHERE key=?2",
            rusqlite::params![limit.min(self.remaining), name], |r| Ok((r.get(0)?, r.get(1)?)),
        ).optional().map_err(|_| "Saved reference settings are unavailable")?;
        self.record(name.as_bytes())?;
        match value {
            Some((size, Some(raw))) if size <= self.remaining => {
                self.record(raw.as_bytes())?;
                Ok(Some(raw))
            }
            Some(_) => Err("Saved reference settings exceed the scan budget".into()),
            None => {
                self.record(b"missing")?;
                Ok(None)
            }
        }
    }
    fn settings(&mut self, db: &Connection) -> Result<(), String> {
        let raw = self
            .setting(db, "openphoto.workspaces")?
            .ok_or("Saved workspace references are unavailable")?;
        self.workspace_value(&raw, None)?;
        let raw = self
            .setting(db, "openphoto.collections")?
            .unwrap_or_else(|| "[]".into());
        self.collection_value(&raw, None)?;
        for name in ["openphoto.ratings", "openphoto.duplicateReview"] {
            let raw = self
                .setting_bounded(db, name, MAX_ROW)?
                .unwrap_or_else(|| "{}".into());
            self.annotation_value(name, &raw, None)?;
        }
        if let Some(value) = self.setting_bounded(db, "openphoto.ai.optin", 256)? {
            if !matches!(value.as_str(), "true" | "false") {
                return Err("Saved AI preference is unsupported".into());
            }
        }
        if let Some(value) = self.setting_bounded(db, "openphoto.ai.device", 256)? {
            label(&value, 128)?;
        }
        let names = self
            .setting_bounded(db, "openphoto.peopleNames", MAX_ROW)?
            .unwrap_or_else(|| "{}".into());
        self.people_names_value(&names)?;
        let rules = self
            .setting_bounded(db, "openphoto.smartRules", MAX_ROW)?
            .unwrap_or_else(|| "[]".into());
        self.smart_rule_values(&rules)?;
        self.settings_history(db)
    }
    fn workspace_value(&mut self, raw: &str, history: Option<i64>) -> Result<(), String> {
        let workspaces: Vec<Workspace> = serde_json::from_value(decode_setting(raw)?)
            .map_err(|_| "Saved workspace references need repair")?;
        self.workspaces += workspaces.len();
        if self.workspaces > 1000 {
            return Err("Too many saved workspaces for this review".into());
        }
        let mut ids = HashSet::new();
        for workspace in &workspaces {
            (self.check)()?;
            label(&workspace.id, 120)?;
            if !ids.insert(&workspace.id) {
                return Err("Saved workspace identities are ambiguous".into());
            }
            if !workspace.name.is_empty() {
                label(&workspace.name, 1024)?;
            }
            if history.is_none() {
                self.names
                    .insert(workspace.id.clone(), workspace.name.clone());
            }
            let folders = if workspace.roots.is_empty() {
                vec![workspace.root.clone()]
            } else {
                workspace.roots.clone()
            };
            for root in folders.into_iter().filter(|root| !root.is_empty()) {
                self.roots += 1;
                if self.roots > 5000 {
                    return Err("Too many saved folder references for this review".into());
                }
                let root_key = key(&root)?;
                for selected in 0..self.keys.len() {
                    if self.keys[selected].inside(&root_key) {
                        self.add(
                            selected,
                            Reference {
                                kind: if history.is_some() {
                                    "workspace_history"
                                } else {
                                    "workspace_folder"
                                },
                                workspace_id: Some(workspace.id.clone()),
                                workspace_name: (!workspace.name.is_empty())
                                    .then(|| workspace.name.clone()),
                                name: if workspace.name.is_empty() {
                                    workspace.id.clone()
                                } else {
                                    workspace.name.clone()
                                },
                                id: root.clone(),
                                revision: None,
                                history_id: history,
                                source_snapshot: None,
                            },
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
    fn collection_value(&mut self, raw: &str, history: Option<i64>) -> Result<(), String> {
        let value = decode_setting(raw)?;
        let collections: Vec<Collection> =
            serde_json::from_value(value).map_err(|_| "Saved collection references need repair")?;
        let mut ids = HashSet::new();
        for collection in collections {
            label(&collection.id, 120)?;
            label(&collection.workspace, 120)?;
            label(&collection.name, 1024)?;
            if !ids.insert(collection.id.clone()) {
                return Err("Saved collection identities are ambiguous".into());
            }
            let mut matched = HashSet::new();
            for path in collection.paths {
                (self.check)()?;
                self.paths += 1;
                if self.paths > 50_000 {
                    return Err("Too many saved collection paths for this review".into());
                }
                let candidate = key(&path)?;
                for selected in 0..self.keys.len() {
                    if self.keys[selected].is(&candidate) && matched.insert(selected) {
                        self.add(
                            selected,
                            Reference {
                                kind: if history.is_some() {
                                    "collection_history"
                                } else {
                                    "collection"
                                },
                                workspace_id: Some(collection.workspace.clone()),
                                workspace_name: if history.is_some() {
                                    None
                                } else {
                                    self.names
                                        .get(&collection.workspace)
                                        .filter(|s| !s.is_empty())
                                        .cloned()
                                },
                                name: collection.name.clone(),
                                id: collection.id.clone(),
                                revision: None,
                                history_id: history,
                                source_snapshot: None,
                            },
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
    fn projects(&mut self, db: &Connection) -> Result<(), String> {
        for (table, kind, identity, revision, history) in [
            (
                "workspace_video_projects",
                "project",
                "id",
                "revision",
                "NULL",
            ),
            (
                "workspace_video_history",
                "project_history",
                "project_id",
                "revision",
                "id",
            ),
        ] {
            (self.check)()?;
            self.record(table.as_bytes())?;
            let exists: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
                    [table],
                    |r| r.get(0),
                )
                .map_err(|_| "Project reference store is unavailable")?;
            if !exists {
                self.record(b"missing table")?;
                self.report.limitations.push(format!(
                    "{kind} reference table is unavailable; those references were not checked"
                ));
                continue;
            }
            // Names above are fixed constants. Gate text extraction before allocating Rust strings.
            let size = format!("length(CAST(workspace AS BLOB))+length(CAST({identity} AS BLOB))+length(CAST(data AS BLOB))+length(CAST(bindings AS BLOB))");
            let bounded = |column: &str| format!("CASE WHEN {size}<=?1 THEN {column} END");
            let sql=format!("SELECT {size},{},{},{revision},{history},{},{} FROM {table} ORDER BY rowid LIMIT 1001",bounded("workspace"),bounded(identity),bounded("data"),bounded("bindings"));
            let mut statement = db
                .prepare(&sql)
                .map_err(|_| "Project reference schema is unsupported")?;
            let mut rows = statement
                .query([MAX_ROW])
                .map_err(|_| "Project reference store is unavailable")?;
            while let Some(row) = rows
                .next()
                .map_err(|_| "Project reference row is unavailable")?
            {
                (self.check)()?;
                self.documents += 1;
                if self.documents > MAX_DOCUMENTS {
                    return Err(
                        "Saved reference inventory exceeds 1000 project/history records".into(),
                    );
                }
                let size: usize = row.get(0).map_err(|_| "Invalid project reference size")?;
                if size > MAX_ROW || size > self.remaining {
                    return Err("Project references exceed the bounded scan budget".into());
                }
                let workspace: String = row.get(1).map_err(|_| "Invalid project workspace")?;
                let id: String = row.get(2).map_err(|_| "Invalid project identity")?;
                let revision: Option<u64> =
                    row.get(3).map_err(|_| "Invalid saved project revision")?;
                let history_id: Option<i64> = row
                    .get(4)
                    .map_err(|_| "Invalid recovery snapshot identity")?;
                let data: String = row.get(5).map_err(|_| "Invalid saved project document")?;
                let bindings: String = row.get(6).map_err(|_| "Invalid saved source bindings")?;
                label(&workspace, 120)?;
                label(&id, 120)?;
                if history_id.is_some_and(|id| id <= 0) {
                    return Err("Invalid recovery snapshot identity".into());
                }
                self.record(
                    &serde_json::to_vec(&(&workspace, &id, revision, history_id, &data, &bindings))
                        .map_err(|e| e.to_string())?,
                )?;
                let project=crate::video_sequence::parse(data.as_bytes()).map_err(|_| "A saved project or recovery document cannot be inventoried; review it before cleanup")?;
                label(&project.title, 1024)?;
                if revision.is_some_and(|n| n == 0 || n > 9_007_199_254_740_991)
                    || (kind == "project" && revision.is_none())
                {
                    return Err("Invalid saved project revision".into());
                }
                if project.id != id {
                    return Err("Saved project identity does not match its document".into());
                }
                let bindings = bindings_from_record(&bindings)?;
                let assets = project
                    .assets
                    .iter()
                    .map(|a| (&a.id, &a.relative_path))
                    .chain(
                        project
                            .audio_sources
                            .iter()
                            .map(|a| (&a.id, &a.relative_path)),
                    )
                    .collect::<Vec<_>>();
                if bindings
                    .keys()
                    .any(|id| !assets.iter().any(|(asset, _)| *asset == id))
                {
                    return Err("Saved source bindings reference an unknown asset".into());
                }
                let mut matched = HashSet::new();
                for (asset, path) in assets {
                    (self.check)()?;
                    let Some(root) = bindings.get(asset) else {
                        let note="Some saved project sources are unbound; their locations are unresolved".to_string();
                        if !self.report.limitations.contains(&note) {
                            self.report.limitations.push(note);
                        }
                        continue;
                    };
                    if path.len() > 4096
                        || path.contains([':', '\0'])
                        || std::path::Path::new(path).is_absolute()
                        || path
                            .replace('\\', "/")
                            .split('/')
                            .any(|part| matches!(part, ".." | ".") || part.is_empty())
                    {
                        return Err("Saved project source path is ambiguous".into());
                    }
                    let candidate = key(&format!("{root}/{path}"))?;
                    for selected in 0..self.keys.len() {
                        if self.keys[selected].is(&candidate) && matched.insert(selected) {
                            self.add(
                                selected,
                                Reference {
                                    kind,
                                    workspace_id: Some(workspace.clone()),
                                    workspace_name: self
                                        .names
                                        .get(&workspace)
                                        .filter(|s| !s.is_empty())
                                        .cloned(),
                                    name: project.title.clone(),
                                    id: id.clone(),
                                    revision,
                                    history_id,
                                    source_snapshot: None,
                                },
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn scan(
    settings: &Connection,
    projects: Option<&Connection>,
    selection: &[Selection],
    check: &dyn Fn() -> Result<(), String>,
) -> Result<(Impact, String), String> {
    scan_with_content(
        settings,
        projects,
        selection,
        &vec![None; selection.len()],
        check,
    )
}
#[cfg(test)]
pub(crate) fn scan_with_content(
    settings: &Connection,
    projects: Option<&Connection>,
    selection: &[Selection],
    content: &[Option<ContentIdentity>],
    check: &dyn Fn() -> Result<(), String>,
) -> Result<(Impact, String), String> {
    scan_with_ai_work(settings, projects, None, selection, content, check)
}
#[cfg(test)]
pub(crate) fn scan_with_ai_work(
    settings: &Connection,
    projects: Option<&Connection>,
    ai_work: Option<&Connection>,
    selection: &[Selection],
    content: &[Option<ContentIdentity>],
    check: &dyn Fn() -> Result<(), String>,
) -> Result<(Impact, String), String> {
    scan_with_stores(
        settings,
        Stores {
            projects,
            ai_work,
            ..Stores::default()
        },
        selection,
        content,
        check,
    )
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoreKind {
    Projects,
    AiWork,
    ImageSearch,
    GemmaSearch,
    TextRecognition,
    People,
}
#[derive(Default)]
pub(crate) struct Stores<'a> {
    pub(crate) projects: Option<&'a Connection>,
    pub(crate) ai_work: Option<&'a Connection>,
    pub(crate) image_cache: Option<&'a Connection>,
    pub(crate) gemma_cache: Option<&'a Connection>,
    pub(crate) ocr_cache: Option<&'a Connection>,
    pub(crate) people_cache: Option<&'a Connection>,
    /// Stores that exist but could not be read. The caller reports these as
    /// blockers; every other missing connection means the store is absent.
    pub(crate) unreadable: Vec<StoreKind>,
}
pub(crate) fn scan_with_stores(
    settings: &Connection,
    stores: Stores<'_>,
    selection: &[Selection],
    content: &[Option<ContentIdentity>],
    check: &dyn Fn() -> Result<(), String>,
) -> Result<(Impact, String), String> {
    if content.len() != selection.len() {
        return Err("Verified content identities do not match this selection".into());
    }
    check()?;
    if selection.is_empty() || selection.len() > 20 {
        return Err("Review 1–20 selected library files".into());
    }
    let mut scan=Scan{remaining:MAX_BYTES,references:0,documents:0,library_rows:0,library_bytes:0,roots:0,paths:0,workspaces:0,names:BTreeMap::new(),stamp:Sha256::new(),content:content.to_vec(),xmp_paths:BTreeMap::new(),keys:selection.iter().zip(content).map(|(s,c)|PathKeys::new(&s.path,c.as_ref().map_or(&[],|c|c.spellings.as_slice()))).collect::<Result<_,_>>()?,check,report:Impact{complete:false,items:selection.iter().map(|s|Item{root:s.root.clone(),path:s.path.clone(),references:vec![]}).collect(),limitations:vec![
        "Saved paths are compared by name, including the short name and resolved location of each verified original; symbolic links, references saved through another mapped drive and partly shortened paths are not resolved".into(),
        "Unsaved editor/organizational changes and unindexed companions are not inventoried".into(),
        "These references do not prove a complete impact inventory or permission to remove originals".into(),
    ]}};
    let settings_tx = settings
        .unchecked_transaction()
        .map_err(|_| "Saved settings snapshot is unavailable")?;
    scan.settings(&settings_tx)?;
    scan.xmp_folder_references(&settings_tx)?;
    scan.xmp_references(&settings_tx)?;
    scan.xmp_stage_references(&settings_tx)?;
    // Scanning the other stores of a large library takes longer than a save waits.
    drop(settings_tx);
    if let Some(projects) = stores.projects {
        let tx = projects
            .unchecked_transaction()
            .map_err(|_| "Project reference snapshot is unavailable")?;
        scan.projects(&tx)?;
        scan.legacy_projects(&tx)?;
        scan.project_migrations(&tx)?;
        scan.transition_references(&tx)?;
    } else {
        scan.skipped_store(stores.unreadable.contains(&StoreKind::Projects), b"project store unavailable", "Project reference store is unavailable; projects and recovery snapshots were not checked")?;
    }
    if let Some(ai_work) = stores.ai_work {
        let tx = ai_work
            .unchecked_transaction()
            .map_err(|_| "AI work snapshot is unavailable")?;
        scan.ai_work_references(&tx)?;
    } else {
        scan.skipped_store(stores.unreadable.contains(&StoreKind::AiWork), b"AI work store unavailable", "AI work store is unavailable; saved indexing jobs and folder exclusions were not checked")?;
    }
    scan.record(b"image search cache")?;
    if let Some(cache) = stores.image_cache {
        let tx = cache
            .unchecked_transaction()
            .map_err(|_| "Image search cache snapshot is unavailable")?;
        scan.image_cache_references(&tx)?;
    } else {
        scan.skipped_store(stores.unreadable.contains(&StoreKind::ImageSearch), b"unavailable", "Image/video search cache store is unavailable; saved embeddings, video index/frame work and source-version bindings were not checked")?;
    }
    scan.record(b"Gemma image search cache")?;
    if let Some(cache) = stores.gemma_cache {
        let tx = cache
            .unchecked_transaction()
            .map_err(|_| "Gemma search cache snapshot is unavailable")?;
        scan.image_cache_references(&tx)?;
    } else {
        scan.skipped_store(stores.unreadable.contains(&StoreKind::GemmaSearch), b"unavailable", "Gemma image/video cache store is unavailable; its saved embeddings and source-version bindings were not checked")?;
    }
    scan.record(b"OCR cache")?;
    if let Some(cache) = stores.ocr_cache {
        let tx = cache
            .unchecked_transaction()
            .map_err(|_| "Text-recognition cache snapshot is unavailable")?;
        scan.ocr_cache_references(&tx)?;
    } else {
        scan.skipped_store(stores.unreadable.contains(&StoreKind::TextRecognition), b"unavailable", "Text-recognition cache store is unavailable; saved OCR results and source-version bindings were not checked")?;
    }
    scan.record(b"People cache")?;
    if let Some(cache) = stores.people_cache {
        let tx = cache
            .unchecked_transaction()
            .map_err(|_| "People cache snapshot is unavailable")?;
        scan.people_cache_references(&tx)?;
    } else {
        scan.skipped_store(stores.unreadable.contains(&StoreKind::People), b"unavailable", "People cache store is unavailable; saved face records, people, assignments and source-version bindings were not checked")?;
    }
    scan.note("Other windows/processes, People grouping, AI work started by hand and other AI result stores remain unchecked");
    scan.report.limitations.sort();
    scan.report.limitations.dedup();
    check()?;
    Ok((scan.report, format!("{:x}", scan.stamp.finalize())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    pub(super) const ROOT: &str = "C:\\Media";
    pub(super) fn selection() -> Vec<Selection> {
        serde_json::from_value(serde_json::json!([{"root":ROOT,"path":format!("{ROOT}\\one.jpg"),"expected_source_version":"saved"}])).unwrap()
    }
    pub(super) fn settings() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT);")
            .unwrap();
        db.execute(
            "INSERT INTO user_data VALUES('openphoto.workspaces',?1)",
            [serde_json::json!([
                {"id":"one","name":"Library","roots":[ROOT]},
                {"id":"two","name":"Other workspace","roots":["c:/MEDIA", "C:/Media-old"]}
            ])
            .to_string()],
        )
        .unwrap();
        db
    }
    fn projects() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE workspace_video_projects(workspace TEXT,id TEXT,revision INTEGER,data TEXT,bindings TEXT);CREATE TABLE workspace_video_history(id INTEGER PRIMARY KEY,workspace TEXT,project_id TEXT,revision INTEGER,data TEXT,bindings TEXT);").unwrap();
        db
    }
    fn document() -> String {
        serde_json::json!({"schema_version":3,"id":"project","title":"Saved edit","assets":[{"id":"asset","relative_path":"one.jpg","sha256":"0".repeat(64),"bytes":5,"media":{"kind":"photo","width":96,"height":64}}],"clips":[],"output":{"width":1920,"height":1080,"fit":"fit"},"frame_rate":30}).to_string()
    }
    fn insert(db: &Connection) {
        db.execute(
            "INSERT INTO workspace_video_projects VALUES('two','project',2,?1,?2)",
            params![document(), serde_json::json!({"asset":ROOT}).to_string()],
        )
        .unwrap();
    }
    #[test]
    fn saved_workspace_collection_project_and_history_references_are_candidates_only() {
        let settings = settings();
        let db = projects();
        insert(&db);
        db.execute(
            "INSERT INTO workspace_video_history VALUES(7,'two','project',1,?1,?2)",
            params![document(), serde_json::json!({"asset":ROOT}).to_string()],
        )
        .unwrap();
        settings.execute("INSERT INTO user_data VALUES('openphoto.collections',?1)",[serde_json::json!([{"id":"album","workspaceId":"removed-workspace","name":"Archive","paths":["C:/Media/one.jpg","c:/media/one.jpg"]}]).to_string()]).unwrap();
        let changes = (settings.total_changes(), db.total_changes());
        let (impact, stamp) = scan(&settings, Some(&db), &selection(), &|| Ok(())).unwrap();
        assert!(!impact.complete);
        let refs = &impact.items[0].references;
        assert_eq!(refs.len(), 5);
        assert_eq!(
            refs.iter().filter(|r| r.kind == "workspace_folder").count(),
            2
        );
        assert!(refs
            .iter()
            .any(|r| r.kind == "collection"
                && r.workspace_id.as_deref() == Some("removed-workspace")));
        assert!(refs
            .iter()
            .any(|r| r.kind == "project" && r.revision == Some(2)));
        assert!(refs.iter().any(|r| r.kind == "project_history"
            && r.history_id == Some(7)
            && r.revision == Some(1)));
        assert_eq!(
            stamp,
            scan(&settings, Some(&db), &selection(), &|| Ok(()))
                .unwrap()
                .1
        );
        assert_eq!(changes, (settings.total_changes(), db.total_changes()));
    }
    #[test]
    fn snapshot_stamp_detects_changes_outside_selected_references() {
        let settings = settings();
        let db = projects();
        insert(&db);
        let mut unrelated: serde_json::Value = serde_json::from_str(&document()).unwrap();
        unrelated["id"] = serde_json::json!("unrelated");
        db.execute(
            "INSERT INTO workspace_video_projects VALUES('two','unrelated',2,?1,?2)",
            params![
                unrelated.to_string(),
                serde_json::json!({"asset":"C:\\Unrelated"}).to_string()
            ],
        )
        .unwrap();
        let before = scan(&settings, Some(&db), &selection(), &|| Ok(()))
            .unwrap()
            .1;
        db.execute(
            "UPDATE workspace_video_projects SET revision=3 WHERE id='unrelated'",
            [],
        )
        .unwrap();
        assert_ne!(
            before,
            scan(&settings, Some(&db), &selection(), &|| Ok(()))
                .unwrap()
                .1
        );
        let before = scan(&settings, Some(&db), &selection(), &|| Ok(()))
            .unwrap()
            .1;
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.collections','[]')",
                [],
            )
            .unwrap();
        assert_ne!(
            before,
            scan(&settings, Some(&db), &selection(), &|| Ok(()))
                .unwrap()
                .1
        );
    }
    #[test]
    fn unavailable_store_and_missing_tables_never_mean_no_impact() {
        let settings = settings();
        let (impact, stamp) = scan(&settings, None, &selection(), &|| Ok(())).unwrap();
        assert!(!impact.complete);
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("store is unavailable")));
        let db = Connection::open_in_memory().unwrap();
        let (impact, new_stamp) = scan(&settings, Some(&db), &selection(), &|| Ok(())).unwrap();
        assert_ne!(stamp, new_stamp);
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("table is unavailable")));
        assert_eq!(
            db.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r
                .get::<_, u64>(0))
                .unwrap(),
            0
        );
    }
    #[test]
    fn damaged_or_future_documents_and_ambiguous_bindings_fail_closed() {
        let settings = settings();
        let db = projects();
        insert(&db);
        for data in [
            "{".to_string(),
            document().replace("\"schema_version\":3", "\"schema_version\":99"),
        ] {
            db.execute("UPDATE workspace_video_projects SET data=?1", [data])
                .unwrap();
            assert!(scan(&settings, Some(&db), &selection(), &|| Ok(())).is_err());
        }
        db.execute(
            "UPDATE workspace_video_projects SET data=?1,bindings=?2",
            params![document(), r#"{"asset":"C:\\Media","asset":"C:\\Other"}"#],
        )
        .unwrap();
        assert!(scan(&settings, Some(&db), &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn unbound_sources_are_disclosed_and_unknown_bindings_are_rejected() {
        let settings = settings();
        let db = projects();
        insert(&db);
        db.execute("UPDATE workspace_video_projects SET bindings='{}'", [])
            .unwrap();
        assert!(scan(&settings, Some(&db), &selection(), &|| Ok(()))
            .unwrap()
            .0
            .limitations
            .iter()
            .any(|s| s.contains("unbound")));
        db.execute(
            "UPDATE workspace_video_projects SET bindings=?1",
            [serde_json::json!({"unknown":ROOT}).to_string()],
        )
        .unwrap();
        assert!(scan(&settings, Some(&db), &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn case_separators_verbatim_prefix_and_folder_boundaries_are_handled_without_io() {
        assert_eq!(
            key(r"C:\Media\one.jpg").unwrap(),
            key(r"\\?\C:\Media\one.jpg").unwrap()
        );
        assert_eq!(
            key(r"\\server\share\one.jpg").unwrap(),
            key(r"\\?\UNC\server\share\one.jpg").unwrap()
        );
        assert!(!within("c:/media-old/one.jpg", "c:/media"));
        assert_eq!(
            key(r"C:\Média\ÉTÉ.jpg").unwrap(),
            key(r"c:\mÉdia\été.jpg").unwrap()
        );
        assert_ne!(
            key(r"C:\Media\straße.jpg").unwrap(),
            key(r"C:\Media\strasse.jpg").unwrap()
        );
        assert_ne!(
            key(r"C:\Media\ı.jpg").unwrap(),
            key(r"C:\Media\i.jpg").unwrap()
        );
        assert!(key(r"C:\Media\..\one.jpg").is_err());
    }
    #[test]
    fn malformed_collections_and_duplicate_workspaces_fail_instead_of_hiding_references() {
        let settings = settings();
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.collections','{}')",
                [],
            )
            .unwrap();
        assert!(scan(&settings, None, &selection(), &|| Ok(())).is_err());
        settings
            .execute(
                "DELETE FROM user_data WHERE key='openphoto.collections'",
                [],
            )
            .unwrap();
        settings
            .execute(
                "UPDATE user_data SET value=?1",
                [
                    serde_json::json!([{"id":"one","root":ROOT},{"id":"one","root":ROOT}])
                        .to_string(),
                ],
            )
            .unwrap();
        assert!(scan(&settings, None, &selection(), &|| Ok(())).is_err());
    }
    #[test]
    fn oversized_documents_and_candidate_counts_fail_with_explicit_bounds() {
        let settings = settings();
        let db = projects();
        insert(&db);
        db.execute(
            "UPDATE workspace_video_projects SET data=?1",
            [" ".repeat(MAX_ROW + 1)],
        )
        .unwrap();
        assert!(scan(&settings, Some(&db), &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("budget"));
        db.execute("DELETE FROM workspace_video_projects", [])
            .unwrap();
        settings.execute("INSERT INTO user_data VALUES('openphoto.collections',?1)",[serde_json::Value::Array((0..257).map(|i|serde_json::json!({"id":format!("collection-{i}"),"workspaceId":"one","name":"Album","paths":[format!("{ROOT}\\one.jpg")]})).collect()).to_string()]).unwrap();
        assert!(scan(&settings, Some(&db), &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("256"));
    }
    #[test]
    fn references_saved_under_another_spelling_of_the_original_are_found() {
        let settings = settings();
        settings.execute("INSERT INTO user_data VALUES('openphoto.collections',?1)",[serde_json::json!([{"id":"short","workspaceId":"one","name":"Album","paths":["C:/MEDIA~1/ONE~1.JPG"]}]).to_string()]).unwrap();
        let album = |content: Option<ContentIdentity>| {
            scan_with_ai_work(&settings, None, None, &selection(), &[content], &|| Ok(()))
                .unwrap()
                .0
                .items[0]
                .references
                .iter()
                .any(|reference| reference.kind == "collection")
        };
        assert!(!album(None));
        let mut content =
            ContentIdentity::verified_version(&format!("source-v1:1:1:0:{}", "a".repeat(64)))
                .unwrap();
        content.spellings = vec![r"C:\MEDIA~1\ONE~1.JPG".into()];
        assert!(album(Some(content)));
    }
    #[test]
    fn cancellation_returns_no_partial_inventory() {
        let settings = settings();
        let db = projects();
        insert(&db);
        let checks = std::cell::Cell::new(0);
        assert_eq!(
            scan(&settings, Some(&db), &selection(), &|| {
                checks.set(checks.get() + 1);
                if checks.get() >= 4 {
                    Err("cancelled".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err(),
            "cancelled"
        );
    }

    #[test]
    fn document_count_and_settings_size_are_bounded() {
        let settings = settings();
        let db = projects();
        let mut value: serde_json::Value = serde_json::from_str(&document()).unwrap();
        for i in 0..1001 {
            let id = format!("project-{i}");
            value["id"] = serde_json::json!(id);
            db.execute(
                "INSERT INTO workspace_video_projects VALUES('one',?1,1,?2,'{}')",
                params![id, value.to_string()],
            )
            .unwrap();
        }
        assert!(scan(&settings, Some(&db), &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("1000"));
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.collections',?1)",
                [" ".repeat(MAX_BYTES + 1)],
            )
            .unwrap();
        assert!(scan(&settings, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("budget"));
    }
    #[test]
    fn standalone_audio_bindings_are_included_and_mismatched_ids_are_rejected() {
        let settings = settings();
        let db = projects();
        let mut value: serde_json::Value = serde_json::from_str(&document()).unwrap();
        value["audio_sources"] = serde_json::json!([{"id":"audio","relative_path":"one.mp4","sha256":"1".repeat(64),"bytes":7,"info":{"duration_seconds":2.0,"stream":0,"codec":"aac","channels":2,"sample_rate":48000}}]);
        db.execute(
            "INSERT INTO workspace_video_projects VALUES('two','project',1,?1,?2)",
            params![
                value.to_string(),
                serde_json::json!({"asset":ROOT,"audio":ROOT}).to_string()
            ],
        )
        .unwrap();
        let selected:Vec<Selection>=serde_json::from_value(serde_json::json!([{"root":ROOT,"path":format!("{ROOT}\\one.mp4"),"expected_source_version":"saved"}])).unwrap();
        assert!(scan(&settings, Some(&db), &selected, &|| Ok(()))
            .unwrap()
            .0
            .items[0]
            .references
            .iter()
            .any(|r| r.kind == "project"));
        db.execute("UPDATE workspace_video_projects SET id='different'", [])
            .unwrap();
        assert!(scan(&settings, Some(&db), &selected, &|| Ok(())).is_err());
    }
    #[test]
    fn supported_collection_envelope_preserves_removed_workspace_references() {
        let settings = settings();
        settings.execute("INSERT INTO user_data VALUES('openphoto.collections',?1)",[serde_json::json!({"schemaVersion":1,"value":[{"id":"album","name":"Archived album","workspaceId":"removed","paths":[format!("{ROOT}\\one.jpg")]}]}).to_string()]).unwrap();
        let (impact, _) = scan(&settings, None, &selection(), &|| Ok(())).unwrap();
        assert!(impact.items[0]
            .references
            .iter()
            .any(|r| r.kind == "collection" && r.workspace_name.is_none()));
        settings
            .execute(
                "UPDATE user_data SET value=?1 WHERE key='openphoto.collections'",
                [serde_json::json!({"schemaVersion":2,"value":[]}).to_string()],
            )
            .unwrap();
        assert!(scan(&settings, None, &selection(), &|| Ok(())).is_err());
    }
}
